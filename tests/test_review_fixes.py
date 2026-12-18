"""Regression tests for the issues found in the Codex / Gemini review."""
import base64
import os
import subprocess
import sys

import pytest

from fuwafuwapdf import cli
from fuwafuwapdf.image import IMAGE_BOOL

weasyprint = pytest.importorskip('weasyprint')

PNG = base64.b64decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==')


# --- command line ---------------------------------------------------------

def test_image_flags_do_not_eat_the_input():
    # What KnpLabs\Snappy\Image builds for ['transparent' => true, 'width' => 800]
    argv = ['--transparent', '--width', '800', '--disable-smart-width', 'in.html', 'out.png']
    opts, _, pos = cli.parse_args(argv, extra_bool=IMAGE_BOOL)
    assert pos == ['in.html', 'out.png']
    assert opts['transparent'] is True and opts['width'] == '800'


def test_double_dash_ends_options():
    _, _, pos = cli.parse_args(['-q', '--', '--odd-name.html', 'out.pdf'])
    assert pos == ['--odd-name.html', 'out.pdf']


def test_pair_option_without_values_is_a_usage_error():
    with pytest.raises(cli.UsageError):
        cli.parse_args(['--cookie', 'a'])


def test_cover_is_an_input_page():
    _, _, pos = cli.parse_args(['cover', 'cover.html', 'body.html', 'out.pdf'])
    assert pos == ['cover.html', 'body.html', 'out.pdf']


def test_brackets_that_are_not_variables_stay():
    content = cli.header_content('[社外秘] [page]/[topage] [v1]', 'T')
    assert '社外秘' in content and '[v1]' in content
    assert 'counter(page)' in content and 'counter(pages)' in content


def test_custom_size_with_orientation_is_valid_css():
    css = cli.build_page_css({'page-width': '100', 'page-height': '200',
                              'orientation': 'Landscape'}, '', print)
    assert 'size: 200mm 100mm !important' in css


def test_font_cannot_break_out_of_style():
    css = cli.default_css('x</style><script>alert(1)</script>')
    assert css.count('</style>') == 1 and '<script>' not in css


def test_stdin_uses_meta_charset(monkeypatch):
    data = '<meta charset="shift_jis"><p>請求書</p>'.encode('shift_jis')

    class Stdin:
        buffer = __import__('io').BytesIO(data)
    monkeypatch.setattr(sys, 'stdin', Stdin)
    text, _ = cli.read_input('-', None)
    assert '請求書' in text


def test_bom_is_removed():
    assert cli.decode('﻿<p>x</p>'.encode('utf-8')) == '<p>x</p>'


def test_errors_are_one_line(tmp_path, capsys):
    status = cli.main([str(tmp_path / 'missing.html'), str(tmp_path / 'out.pdf')])
    err = capsys.readouterr().err
    assert status == 1 and err.startswith('fuwafuwapdf: error:') and 'Traceback' not in err


# --- local files (wkhtmltopdf 0.12.6 rules) -------------------------------

def _pdf_has_image(pdf):
    return b'/Subtype /Image' in pdf or b'/Subtype/Image' in pdf


@pytest.fixture
def page_with_local_image(tmp_path):
    (tmp_path / 'logo.png').write_bytes(PNG)
    html = tmp_path / 'in.html'
    html.write_text('<img src="logo.png" style="width:50px">')
    return tmp_path, html


def test_local_files_blocked_by_default(page_with_local_image):
    folder, html = page_with_local_image
    assert cli.main(['-q', str(html), str(folder / 'a.pdf')]) == 0
    assert not _pdf_has_image((folder / 'a.pdf').read_bytes())


def test_local_files_with_enable_or_allow(page_with_local_image):
    folder, html = page_with_local_image
    cli.main(['-q', '--enable-local-file-access', str(html), str(folder / 'b.pdf')])
    assert _pdf_has_image((folder / 'b.pdf').read_bytes())
    cli.main(['-q', '--allow', str(folder), str(html), str(folder / 'c.pdf')])
    assert _pdf_has_image((folder / 'c.pdf').read_bytes())


# --- layout patches -------------------------------------------------------

def _run(code):
    return subprocess.run([sys.executable, '-c', code], capture_output=True, text=True,
                          timeout=60, env={**os.environ})


def test_flex_item_taller_than_a_page_terminates():
    # An empty flex item taller than the page must not loop or vanish.
    code = '''
import weasyprint
from fuwafuwapdf.patches import apply
apply()
html = ('<style>@page{size:300px 300px;margin:0}</style>'
        '<div style="display:flex;flex-wrap:wrap">'
        '<i style="display:block;width:100px;height:100px"></i>'
        '<i style="display:block;width:100px;height:2000px"></i>'
        '<i style="display:block;width:100px;height:100px"></i></div>')
print(len(weasyprint.HTML(string=html).render().pages))
'''
    r = _run(code)
    assert r.returncode == 0, r.stderr
    assert int(r.stdout) >= 1


def test_auto_fill_leaves_room_for_fixed_tracks():
    from fuwafuwapdf.patches import apply
    apply()
    html = ('<style>@page{size:640px 300px;margin:0} body{margin:0}</style>'
            '<div style="width:600px;display:grid;'
            'grid-template-columns:200px repeat(auto-fill,100px)">'
            + '<i style="display:block;height:10px"></i>' * 8 + '</div>')
    page = weasyprint.HTML(string=html).render().pages[0]
    xs = set()

    def walk(box):
        for child in getattr(box, 'children', ()):
            if child.element_tag == 'i':
                xs.add(round(child.position_x))
            walk(child)
    walk(page._page_box)
    assert len(xs) == 5  # 200px + 4 x 100px = 600px
    assert max(xs) < 600


# --- HTML presentational attributes (old wkhtmltopdf templates) -----------

def test_html_attributes_are_applied(tmp_path):
    import pypdfium2
    html = tmp_path / 'in.html'
    html.write_text('<table><tr><td bgcolor="#ff0000" width="200" height="100">x</td></tr></table>')
    pdf = tmp_path / 'out.pdf'
    assert cli.main(['-q', str(html), str(pdf)]) == 0
    image = pypdfium2.PdfDocument(str(pdf))[0].render(scale=96 / 72).to_pil().convert('RGB')
    # 10 mm margin ~ 38 px; the cell starts just inside it.
    assert image.getpixel((38 + 100, 38 + 50)) == (255, 0, 0)


# --- Rendering fixes found with real-world templates ----------------------

def _pdf_text(path):
    import pypdfium2
    pdf = pypdfium2.PdfDocument(str(path))
    return ''.join(page.get_textpage().get_text_range() for page in pdf)


def test_hidden_inputs_are_not_printed(tmp_path):
    html = tmp_path / 'in.html'
    html.write_text('<form><input type="hidden" name="_token" value="SECRET123">'
                    '<input type="radio" checked> A <input type="checkbox"> B</form>')
    pdf = tmp_path / 'out.pdf'
    assert cli.main(['-q', str(html), str(pdf)]) == 0
    assert 'SECRET123' not in _pdf_text(pdf)


def test_ruby_with_several_pairs_is_split():
    assert cli.split_ruby('<ruby>漢<rt>かん</rt>字<rt>じ</rt></ruby>') == \
        '<ruby>漢<rt>かん</rt></ruby><ruby>字<rt>じ</rt></ruby>'
    one = '<ruby>漢字<rp>(</rp><rt>かんじ</rt><rp>)</rp></ruby>'
    assert cli.split_ruby(one) == one


def test_bold_is_synthesized_for_a_font_without_bold(tmp_path):
    import shutil
    if not shutil.which('fc-match'):
        pytest.skip('fc-match not available')
    font = subprocess.run(['fc-match', '-f', '%{file}', 'sans-serif:weight=regular'],
                          capture_output=True, text=True).stdout
    if not font.endswith(('.ttf', '.otf')):
        pytest.skip('no plain TrueType/OpenType font')
    html = tmp_path / 'in.html'
    html.write_text(f'<style>@font-face{{font-family:OnlyRegular;src:url("file://{font}")}}'
                    'p{font-family:OnlyRegular}</style><p>thin <b>bold</b> thin</p>')
    pdf = tmp_path / 'out.pdf'
    # At full size (no 0.8 shrinking), as the thresholds below were set.
    assert cli.main(['-q', '--enable-local-file-access', '--disable-smart-shrinking',
                     str(html), str(pdf)]) == 0
    import pypdfium2
    image = pypdfium2.PdfDocument(str(pdf))[0].render(scale=3).to_pil().convert('L')
    dark = [x for x in range(image.width) if min(image.getpixel((x, y)) for y in range(0, 150)) < 128]
    assert 'bold' in _pdf_text(pdf)
    # The stroke must stay inside q ... Q: count dark columns per word.
    words, start = [], dark[0]
    for a, b in zip(dark, dark[1:]):
        if b - a > 12:
            words.append((start, a))
            start = b
    words.append((start, dark[-1]))
    ink = [sum(1 for x in range(s, e + 1) for y in range(150) if image.getpixel((x, y)) < 128)
           / len(range(s, e + 1)) for s, e in words]
    thin1, bold, thin2 = ink[0], ink[1], ink[-1]
    assert bold > thin1 * 1.2 and abs(thin2 - thin1) < thin1 * 0.15


def test_three_cards_that_fill_the_line_stay_on_one_row():
    import weasyprint
    from fuwafuwapdf.patches import apply
    apply()
    cards = '<div class="c"></div>' * 3
    doc = weasyprint.HTML(string=(
        '<style>@page{size:A4;margin:12mm} body{margin:0} .f{display:flex;flex-wrap:wrap;gap:4mm}'
        '.c{width:calc((100% - 8mm)/3);height:10mm;border:1px solid;box-sizing:border-box}</style>'
        f'<div class="f">{cards}</div>')).render()
    flex = doc.pages[0]._page_box.children[0].children[0].children[0]
    assert len({round(c.position_y) for c in flex.children}) == 1


def test_literal_header_without_page_number():
    assert cli.header_content('[社外秘]', '') == '"[社外秘]"'


def test_relative_resources_use_final_url(monkeypatch):
    from email.message import Message
    from io import BytesIO

    response = BytesIO(b'<img src="logo.png">')
    response.headers = Message()
    response.geturl = lambda: 'https://example.org/reports/invoice.html'
    monkeypatch.setattr('urllib.request.urlopen', lambda url, timeout: response)
    _, base = cli.read_input('https://example.org/latest', None)
    assert base == response.geturl()


def test_user_stylesheet_import_respects_local_access(tmp_path):
    html = tmp_path / 'in.html'
    html.write_text('<p>body</p>')
    sheet = tmp_path / 'main.css'
    sheet.write_text('@import "extra.css"; p::after { content: "main" }')
    (tmp_path / 'extra.css').write_text('p::before { content: "imported" }')
    pdf = tmp_path / 'out.pdf'
    args = ['--user-style-sheet', str(sheet), str(html), str(pdf)]
    assert cli.main(['--enable-local-file-access', '--disable-local-file-access', *args]) == 0
    text = _pdf_text(pdf)
    assert 'main' in text and 'imported' not in text
    assert cli.main([f'--allow={tmp_path}', '--allow', str(tmp_path / 'other'), *args]) == 0
    assert 'imported' in _pdf_text(pdf)


def test_local_access_flags_are_unambiguous():
    for option in ('--allow=', '--enable-local-file-access=false'):
        with pytest.raises(cli.UsageError):
            cli.parse_args([option])
    opts, _, _ = cli.parse_args(['--disable-local-file-access', '--enable-local-file-access'])
    assert opts == {'enable-local-file-access': True}


def test_only_chart_type_triggers_renderer():
    from fuwafuwapdf.charts import has_charts, render_charts
    ordinary = '<script data-type="application/x-echarts">ignore()</script>'
    assert not has_charts(ordinary)
    assert render_charts(ordinary) == ordinary
    assert has_charts('<script id="plot" TYPE="application/x-echarts">{}</script>')


@pytest.mark.parametrize('value', ['0', '-1', 'nan', 'inf', 'bad'])
def test_bad_zoom_fails_before_reading_input(value, capsys):
    from fuwafuwapdf import image
    for main in (cli.main, image.main):
        assert main(['--zoom', value, 'missing.html', '-']) == 1
        assert '--zoom' in capsys.readouterr().err


@pytest.mark.parametrize('zoom, w, h', [('1', 42, 31), ('1.3', 0, 200), ('1.7', 53, 29)])
def test_image_render_crop_matches_full_pixels(tmp_path, zoom, w, h):
    from PIL import Image
    from fuwafuwapdf import image
    html = tmp_path / 'in.html'
    html.write_text('<div style="width:41px;height:32px;background:red"></div>')
    full, cropped = tmp_path / 'full.png', tmp_path / 'cropped.png'
    args = ['--width', '101', '--height', '80', '--transparent', '--zoom', zoom]
    assert image.main([*args, str(html), str(full)]) == 0
    crop = ['--crop-x', '23', '--crop-y', '15', '--crop-w', str(w), '--crop-h', str(h)]
    assert image.main([*args, *crop, str(html), str(cropped)]) == 0
    with Image.open(full) as source, Image.open(cropped) as result:
        expected = source.crop((23, 15, min(23 + w, source.width) if w else source.width,
                                min(15 + h, source.height)))
        assert result.size == expected.size
        assert result.tobytes() == expected.tobytes()


def test_outside_crop_rejected_before_render(tmp_path, monkeypatch, capsys):
    import pypdfium2
    from fuwafuwapdf import image
    html = tmp_path / 'in.html'
    html.write_text('<p>test</p>')
    monkeypatch.setattr(pypdfium2.PdfPage, 'render', lambda *a, **kw: pytest.fail('rendered'))
    assert image.main(['--width', '100', '--crop-x', '100', str(html), '-']) == 1
    assert 'outside the image' in capsys.readouterr().err


@pytest.mark.parametrize('zoom', ['1', '3', '2.5'])
def test_image_width_height_are_output_pixels(tmp_path, zoom):
    # wkhtmltoimage: --width/--height are the image size; --zoom scales content.
    from PIL import Image
    from fuwafuwapdf import image
    html = tmp_path / 'in.html'
    html.write_text('<p>x</p>')
    out = tmp_path / 'out.png'
    assert image.main(['--width', '847', '--height', '595', '--zoom', zoom,
                       str(html), str(out)]) == 0
    with Image.open(out) as result:
        assert result.size == (847, 595)


def test_image_user_style_sheet(tmp_path):
    from PIL import Image
    from fuwafuwapdf import image
    html, css, out = tmp_path / 'in.html', tmp_path / 'u.css', tmp_path / 'out.png'
    html.write_text('<body style="background:#fff">x</body>')
    css.write_text('body { background: #f00 !important }')
    assert image.main(['--user-style-sheet', str(css), '--width', '40', '--height', '40',
                       str(html), str(out)]) == 0
    with Image.open(out) as result:
        assert result.convert('RGB').getpixel((2, 2)) == (255, 0, 0)


def test_transparent_black_pixels_do_not_darken_scaled_edges(tmp_path):
    # PNGs often store transparent pixels as (0,0,0,0); scaled down, that
    # black must not show as a grey line around the opaque part.
    from PIL import Image, ImageDraw
    from fuwafuwapdf import image
    gem = Image.new('RGBA', (400, 400), (0, 0, 0, 0))
    ImageDraw.Draw(gem).ellipse((40, 40, 360, 360), fill=(240, 245, 255, 255))
    gem.save(tmp_path / 'gem.png')
    html, out = tmp_path / 'in.html', tmp_path / 'out.png'
    html.write_text('<body style="margin:0;background:#fff">'
                    '<img src="gem.png" style="width:100px;height:100px;margin:10px">')
    assert image.main(['--enable-local-file-access', '--width', '120', '--height', '120',
                       str(html), str(out)]) == 0
    with Image.open(out) as result:
        assert result.convert('L').getextrema()[0] >= 235


def test_lang_does_not_change_latin_font():
    # wkhtmltopdf picks fonts without looking at lang: Latin text in a
    # lang="ja" document must be laid out exactly as without lang.
    from fuwafuwapdf.patches import apply
    apply()
    from weasyprint import HTML

    def width(lang):
        doc = HTML(string=f'<html{lang}><p style="font-family:sans-serif;font-size:40px">'
                          '<span>請求書 No.12345</span></p>').render()
        line = doc.pages[0]._page_box.children[0].children[0].children[0].children[0].children[0]
        return line.width

    assert width(' lang="ja"') == width('')


def test_fallback_font_does_not_grow_fixed_line_height():
    # Latin text in the first font, kanji in a fallback font: with a fixed
    # line-height every line must be exactly that tall, as in WebKit, or
    # rows of a long table drift down.
    from fuwafuwapdf.patches import apply
    apply()
    from weasyprint import HTML
    rows = ''.join(f'<p>品番 A-{1000 + i} 鑑定 0.52ct</p>' for i in range(10))
    doc = HTML(string='<html><body style="margin:0;font:16px/1.5 sans-serif">'
                      f'<style>p{{margin:0}}</style>{rows}</body></html>').render()
    body = doc.pages[0]._page_box.children[0].children[0]
    assert [round(p.height, 3) for p in body.children] == [24] * 10


# --- second review: cases from real wkhtmltopdf templates -------------------

def _image_pixel(tmp_path, html_text, args, xy=(2, 2), css=None):
    from PIL import Image
    from fuwafuwapdf import image
    html, out = tmp_path / 'in.html', tmp_path / 'out.png'
    html.write_text(html_text)
    extra = []
    if css is not None:
        (tmp_path / 'u.css').write_text(css)
        extra = ['--user-style-sheet', str(tmp_path / 'u.css')]
    assert image.main([*extra, *args, str(html), str(out)]) == 0
    with Image.open(out) as result:
        return result.convert('RGB').getpixel(xy)


MQ_PAGE = ('<style>body{margin:0;background:#00f}'
           '@media (min-width: 768px) { body { background: #f00 } }'
           '@media screen and (max-width: 767.98px) { body { background: #0f0 } }'
           '</style>x')


@pytest.mark.parametrize('args, color', [
    (['--width', '1024', '--height', '20'], (255, 0, 0)),
    (['--width', '500', '--height', '20'], (0, 255, 0)),
    # The official wkhtmltoimage compares with the image width, zoom or not.
    (['--width', '1024', '--height', '20', '--zoom', '2'], (255, 0, 0)),
    (['--width', '847', '--height', '20', '--zoom', '3'], (255, 0, 0)),
])
def test_image_width_media_queries(tmp_path, args, color):
    # Bootstrap's grid: wkhtmltoimage applies min-width rules by window width.
    assert _image_pixel(tmp_path, MQ_PAGE, args) == color


def test_image_link_media_attribute(tmp_path):
    (tmp_path / 'wide.css').write_text('body { background: #f00 }')
    page = ('<link rel="stylesheet" media="screen and (min-width: 768px)" href="wide.css">'
            '<body style="margin:0">x</body>')
    assert _image_pixel(tmp_path, page, ['--enable-local-file-access', '--width', '1024',
                                         '--height', '20']) == (255, 0, 0)


def test_image_user_style_sheet_is_screen_media(tmp_path):
    css = '@media screen { body { background: #f00 !important } }'
    assert _image_pixel(tmp_path, '<body>x</body>', ['--width', '40', '--height', '40'],
                        css=css) == (255, 0, 0)


def test_image_user_style_sheet_loses_to_document_css(tmp_path):
    # wkhtmltoimage loads it as a user stylesheet: the document's rules win.
    page = '<style>body{background:#00f}</style><body>x</body>'
    assert _image_pixel(tmp_path, page, ['--width', '40', '--height', '40'],
                        css='body { background: #f00 }') == (0, 0, 255)


def test_pdf_ignores_width_media_queries(tmp_path):
    # wkhtmltopdf matched no width condition in our tests: keep PDFs as they were.
    from fuwafuwapdf.patches import apply
    apply()
    from weasyprint import HTML
    doc = HTML(string='<style>@media (min-width: 1px) { p { display: none } }</style>'
                      '<p>x</p>').render()
    body = doc.pages[0]._page_box.children[0].children[0]
    assert len(body.children) == 1


def test_image_bottom_border_of_float_is_kept(tmp_path):
    from PIL import Image
    from fuwafuwapdf import image
    html, out = tmp_path / 'in.html', tmp_path / 'out.png'
    html.write_text('<body style="margin:0;background:#fff"><div>'
                    '<div style="float:left;width:50px;height:20px;padding:10px;'
                    'border:5px solid #f00"></div></div></body>')
    assert image.main(['--width', '100', str(html), str(out)]) == 0
    with Image.open(out) as result:
        assert result.height == 50
        assert result.convert('RGB').getpixel((30, 48)) == (255, 0, 0)


def test_pdf_zoom_keeps_paper_size(tmp_path):
    import pypdfium2
    html, out = tmp_path / 'in.html', tmp_path / 'out.pdf'
    html.write_text('<style>@page{size:A4;margin:10mm}body{margin:0}</style>'
                    '<div style="width:50mm;height:10mm;background:#000"></div>')
    for args, scale in (([], 2 * 0.8), (['--disable-smart-shrinking'], 2)):
        assert cli.main(['-q', '--zoom', '2', *args, str(html), str(out)]) == 0
        page = pypdfium2.PdfDocument(str(out))[0]
        assert [round(v) for v in page.get_size()] == [595, 842]
        box = [o for o in page.get_objects() if o.type == 2][0].get_bounds()
        assert round(box[0]) == 28  # the margin is not zoomed
        # The content is, and shrunk by 0.8 as wkhtmltopdf prints it.
        assert round(box[2] - box[0]) == round(50 / 25.4 * 72 * scale)


def test_pdf_ignores_the_documents_page_size_and_margins(tmp_path):
    # As wkhtmltopdf: the paper and margins come from the options only.
    import pypdfium2
    html, out = tmp_path / 'in.html', tmp_path / 'out.pdf'
    html.write_text('<style>@page{size:A5 landscape;margin:30mm}body{margin:0}</style>'
                    '<div style="width:100px;height:10px;background:#000"></div>')
    assert cli.main(['-q', str(html), str(out)]) == 0
    page = pypdfium2.PdfDocument(str(out))[0]
    assert [round(v) for v in page.get_size()] == [595, 842]
    box = [o for o in page.get_objects() if o.type == 2][0].get_bounds()
    assert round(box[0]) == 28
    assert round(box[2] - box[0]) == 60  # 100px at 0.6pt


def test_footer_line_spans_the_page():
    # The three boxes draw it side by side, over the footer's spacing.
    css = cli.build_page_css({'footer-center': '[page]', 'footer-line': True,
                              'footer-spacing': '3'}, '', print)
    for hpos in ('left', 'center', 'right'):
        box = css.split(f'@bottom-{hpos} {{')[1].split('}')[0]
        assert 'border-top: 0.5pt solid black' in box
        assert 'margin-top: 3mm' in box
    assert 'content: ""' in css.split('@bottom-left {')[1]


def test_body_font_skips_commented_rules():
    source = '/* body { font-family: serif } */ body { font-family: "IPAexGothic" }'
    assert cli.body_font(source) == '"IPAexGothic"'


def test_line_height_patch_does_not_depend_on_lang_fonts():
    code = '''
from fuwafuwapdf.patches import apply
print('|'.join(apply()))
'''
    r = subprocess.run([sys.executable, '-c', code], capture_output=True, text=True,
                       timeout=60, env={**os.environ, 'FUWAFUWAPDF_LANG_FONTS': '1'})
    assert r.returncode == 0, r.stderr
    applied = r.stdout.strip().split('|')
    assert 'primary-font line height' in applied and 'lang-fonts' not in applied


def test_long_mixed_table_does_not_drift():
    # 100 rows of Latin + kanji at 16px/1.5: row 100 starts at 99 * 24 px.
    from fuwafuwapdf.patches import apply
    apply()
    from weasyprint import HTML
    rows = ''.join(f'<tr><td>鑑定品 A-{1000 + i}</td><td>0.52ct</td><td>12,345円</td></tr>'
                   for i in range(100))
    doc = HTML(string='<style>@page{size:400px 3000px;margin:0}body{margin:0;'
                      'font:16px/1.5 sans-serif}table{border-collapse:collapse;'
                      f'border-spacing:0}}td{{padding:0}}</style><table>{rows}</table>'
               ).render()
    assert len(doc.pages) == 1
    found = []

    def walk(box):
        if type(box).__name__ == 'TableRowBox':
            found.append(box.position_y)
        for child in getattr(box, 'children', ()):
            walk(child)
    walk(doc.pages[0]._page_box)
    assert len(found) == 100
    assert round(found[-1] - found[0], 3) == 99 * 24


def test_pdf_zoom_keeps_footer_size(tmp_path):
    import pypdfium2
    html = tmp_path / 'in.html'
    html.write_text('<p>x</p>')
    bounds = []
    for zoom in ('1', '2'):
        out = tmp_path / f'z{zoom}.pdf'
        assert cli.main(['-q', '--zoom', zoom, '--footer-center', '[page] / [topage]',
                         '--footer-line', str(html), str(out)]) == 0
        page = pypdfium2.PdfDocument(str(out))[0]
        bounds.append(sorted(tuple(round(v, 1) for v in o.get_bounds())
                             for o in page.get_objects() if o.get_bounds()[3] < 40))
    assert bounds[0] == bounds[1]


def test_pdf_viewport_size_enables_width_media_queries(tmp_path):
    # wkhtmltopdf matches width conditions only with --viewport-size.
    import pypdfium2
    html = tmp_path / 'in.html'
    html.write_text('<style>@page{margin:0}body{margin:0;background:#00f}'
                    '@media (min-width: 1200px) { body { background: #f00 } }</style>x')
    colors = []
    for extra in ([], ['--viewport-size', '1280x1024']):
        out = tmp_path / f'o{len(extra)}.pdf'
        assert cli.main(['-q', *extra, str(html), str(out)]) == 0
        image = pypdfium2.PdfDocument(str(out))[0].render(scale=0.2).to_pil()
        colors.append(image.convert('RGB').getpixel((50, 50)))
    assert colors == [(0, 0, 255), (255, 0, 0)]


def test_letter_spacing_survives_font_changes(tmp_path):
    # "12時30分" mixes a Latin and a Japanese font. PDFium skipped the
    # spacing at the start of each font run, so the text came out narrower
    # than in wkhtmltoimage.
    from PIL import Image
    from fuwafuwapdf import image
    ends = []
    for spacing in (0, 10):
        html, out = tmp_path / f'{spacing}.html', tmp_path / f'{spacing}.png'
        html.write_text('<body style="margin:0;background:#fff">'
                        '<p style="margin:0;font:28px sans-serif;white-space:nowrap;'
                        f'letter-spacing:{spacing}px">12時30分</p></body>')
        assert image.main(['--width', '300', '--height', '40', str(html), str(out)]) == 0
        with Image.open(out) as result:
            ends.append(result.convert('L').point(lambda v: 255 if v < 128 else 0)
                        .getbbox()[2])
    assert abs(ends[1] - ends[0] - 50) <= 1  # 5 gaps of 10px


def test_space_at_element_boundary_uses_first_font():
    # Pango kept the Japanese font for a space after kana when the space
    # ended a text box; WebKit takes spaces from the first font. With
    # IPAGothic (half-em space) the name line of a certificate grew by
    # 0.2 em per boundary.
    from fuwafuwapdf.patches import apply
    apply()
    from weasyprint import HTML

    def right(inner):
        doc = HTML(string='<p style="margin:0;font:40px sans-serif;white-space:nowrap">'
                          f'{inner}</p>').render()
        return max(b.position_x + b.width for b in doc.pages[0]._page_box.descendants()
                   if type(b).__name__ == 'TextBox')

    plain = right('さま (女)')
    for inner in ('さま <span> </span> (女)', 'さま <span></span> (女)', 'さま <b> </b> (女)'):
        assert abs(right(inner) - plain) < 0.01, inner


def test_spaces_do_not_leak_onto_other_text():
    # The no-fallback ranges are per text: a reused layout must not apply
    # them to the kanji of the next text (they would become boxes).
    from fuwafuwapdf.patches import apply
    apply()
    from weasyprint import HTML
    doc = HTML(string='<p style="font:20px sans-serif">a b c d e f</p>'
                      '<p style="font:20px sans-serif">鑑定評価証明書</p>').render()
    widths = [b.width for b in doc.pages[0]._page_box.descendants()
              if type(b).__name__ == 'TextBox']
    alone = HTML(string='<p style="font:20px sans-serif">鑑定評価証明書</p>').render()
    expected = [b.width for b in alone.pages[0]._page_box.descendants()
                if type(b).__name__ == 'TextBox']
    assert widths[-1] == expected[-1]


def _boxes(html, kind):
    from fuwafuwapdf.patches import apply
    apply()
    from weasyprint import HTML
    doc = HTML(string='<style>@page{margin:0}body{margin:0}</style>' + html).render(
        presentational_hints=True)
    return [b for b in doc.pages[0]._page_box.descendants() if type(b).__name__ == kind]


def test_th_is_centred_unless_it_inherits_an_alignment():
    def text_x(row):
        tb, = _boxes('<table style="width:400px;border-collapse:collapse">'
                     f'{row}</table>', 'TextBox')
        return tb.position_x
    assert 150 < text_x('<tr><th>A</th></tr>') < 250
    assert text_x('<tr align="right"><th>A</th></tr>') > 350
    assert text_x('<tr><th style="text-align:left">A</th></tr>') < 20


def test_align_attribute_moves_nested_tables():
    def table_x(html):
        return min(b.position_x for b in _boxes(html, 'TableBox')
                   if b.width < 300)
    inner = '<table style="width:100px;margin:0"><tr><td>x</td></tr></table>'
    assert table_x(f'<table style="width:400px"><tr><td align="right">{inner}</td></tr></table>') > 250
    assert table_x(f'<table style="width:400px"><tr><td align="right"><div>{inner}</div></td></tr></table>') > 250
    assert 100 < table_x(f'<div align="center" style="width:400px">{inner}</div>') < 200
    assert table_x(f'<div align="right" style="width:400px"><div style="text-align:left">{inner}</div></div>') < 20
    assert table_x(f'<table style="width:400px"><tr><td>{inner}</td></tr></table>') < 20


@pytest.mark.parametrize('size', [10.667, 13, 40])
def test_normal_line_height_is_whole_pixels(size):
    # WebKit rounds the ascent and the descent up to whole pixels; a table
    # of 8pt text without line-height came out 10 % shorter than in
    # wkhtmltopdf.
    lines = _boxes(f'<p style="font:{size}px sans-serif;margin:0">あAg<br>あAg<br>あAg</p>', 'LineBox')
    assert len(lines) == 3
    for line in lines:
        assert abs(line.height - round(line.height)) < 1e-6
        assert line.height >= size

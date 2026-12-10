"""Regression tests for the issues found in the Codex / Gemini review."""
import base64
import os
import subprocess
import sys

import pytest

from pdflite import cli
from pdflite.image import IMAGE_BOOL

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
    assert status == 1 and err.startswith('pdflite: error:') and 'Traceback' not in err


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
from pdflite.patches import apply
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
    from pdflite.patches import apply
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

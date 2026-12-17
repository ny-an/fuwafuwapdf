from fuwafuwapdf.cli import build_page_css, body_font, header_content, inject_defaults, parse_args


def test_parse_snappy_style_args():
    argv = ['--lowquality', '--page-size', 'A4', '--orientation', 'Landscape',
            '--margin-top', '20', '--custom-header', 'X-A', 'b', 'toc',
            '--footer-center', '[page]/[topage]', 'in.html', 'out.pdf']
    opts, multi, pos = parse_args(argv)
    assert opts['page-size'] == 'A4' and opts['orientation'] == 'Landscape'
    assert opts['lowquality'] is True and opts['toc'] is True
    assert multi['custom-header'] == [('X-A', 'b')]
    assert pos == ['in.html', 'out.pdf']


def test_page_css_wins_over_document():
    css = build_page_css({'orientation': 'Landscape', 'margin-top': '20'}, '', print)
    assert 'size: A4 landscape !important' in css
    assert 'margin-top: 20mm !important' in css


def test_footer_tokens():
    assert header_content('[page] / [topage]', '') == 'counter(page) " / " counter(pages)'


def test_defaults_are_overridable():
    out = inject_defaults('<html><head><style>@page{size:A5}</style></head></html>', 'X')
    assert out.index('size:A4') < out.index('size:A5')  # document CSS comes later


def test_body_font():
    assert body_font('<style>body { color: red; font-family: "IPAexGothic", sans-serif; }</style>') \
        == '"IPAexGothic", sans-serif'

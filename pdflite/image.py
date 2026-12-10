"""wkhtmltoimage-compatible command line.

    pdflite-image [OPTIONS] <input.html|URL|-> <output.png|jpg|bmp|->

Accepts the options KnpLabs/snappy's Image class can pass, so its `binary`
can point at this command. Like wkhtmltoimage, the page is laid out
`--width` pixels wide (default 1024) and the image is as tall as the
content, unless `--height` is given. Screen CSS is used, as in a browser.

The HTML is laid out by WeasyPrint as a single PDF page and that page is
rasterised with PDFium (pypdfium2).
"""

import os
import sys

from . import __version__
from .charts import ChartError
from .cli import SILENT, parse_args, prepare_inputs

# Measuring pass: a page this tall holds any realistic screenshot.
MEASURE_HEIGHT = 30000

FORMATS = {'png': 'PNG', 'jpg': 'JPEG', 'jpeg': 'JPEG', 'bmp': 'BMP'}

# wkhtmltoimage options that only make sense in a browser.
IMAGE_SILENT = SILENT | {'disable-smart-width', 'enable-smart-width', 'quality',
                         'width', 'height', 'format', 'crop-h', 'crop-w', 'crop-x',
                         'crop-y', 'transparent', 'zoom', 'pdflite-font', 'quiet'}


def _content_height(page):
    """Bottom of the document content on a laid-out page, in CSS px."""
    root = page._page_box.children[0]  # the <html> box
    bottom = 0
    for child in [root, *getattr(root, 'children', ())]:
        if child is root and len(getattr(root, 'children', ())):
            continue  # the root may be stretched to the page; use its children
        bottom = max(bottom, child.position_y + child.margin_height())
    # Content that overflows its parent (floats, positioned boxes).
    for box in root.descendants():
        y, h = getattr(box, 'position_y', None), getattr(box, 'height', None)
        if isinstance(y, (int, float)) and isinstance(h, (int, float)):
            bottom = max(bottom, y + h)
    return bottom


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    opts, multi, pos = parse_args(argv)
    if opts.get('version'):
        print(f'pdflite-image {__version__} (wkhtmltoimage-compatible CLI)')
        return 0
    if opts.get('help') or len(pos) != 2:
        print(__doc__, file=sys.stdout if opts.get('help') else sys.stderr)
        return 0 if opts.get('help') else 1
    quiet = bool(opts.get('quiet'))
    for name in list(opts) + list(multi):
        if name not in IMAGE_SILENT and not quiet:
            print(f'pdflite-image: warning: --{name} is not supported (ignored)',
                  file=sys.stderr)

    src, output = pos
    fmt = (opts.get('format') or os.path.splitext(output)[1][1:] or 'png').lower()
    if fmt not in FORMATS:
        print(f'pdflite-image: error: unsupported format "{fmt}" '
              f'(use {", ".join(sorted(FORMATS))})', file=sys.stderr)
        return 1
    width = int(opts.get('width') or 1024)
    fixed_height = int(opts['height']) if opts.get('height') else None
    zoom = float(opts.get('zoom') or 1)
    font = opts.get('pdflite-font') or os.environ.get('PDFLITE_FONT')

    # Phase 1: charts (Node runs and exits before WeasyPrint is imported).
    try:
        (html, base_url, _), = prepare_inputs([src], opts, font)
    except ChartError as e:
        print(f'pdflite-image: error: {e}', file=sys.stderr)
        return 1

    # Phase 2: layout with WeasyPrint.
    import logging
    if quiet:
        logging.getLogger('weasyprint').setLevel(logging.ERROR)
    from weasyprint import CSS, HTML

    from .patches import apply as apply_patches
    apply_patches()

    def page_css(height):
        # Screenshots ignore the document's @page rules, as browsers do.
        # Forced page breaks are ignored too: a screenshot is one long page.
        return CSS(string=f'@page {{ size: {width}px {height}px !important; '
                          'margin: 0 !important } '
                          '* { break-before: auto !important; break-after: auto !important; '
                          'page-break-before: auto !important; '
                          'page-break-after: auto !important }')

    document = HTML(string=html, base_url=base_url, media_type='screen')
    if fixed_height:
        rendered = document.render(stylesheets=[page_css(fixed_height)])
    else:
        # Lay out once on a very tall page, then shrink the page to the
        # content: no second layout pass.
        rendered = document.render(stylesheets=[page_css(MEASURE_HEIGHT)])
        rendered.pages[0].height = max(1, -(-_content_height(rendered.pages[0]) // 1))
    pdf = rendered.copy(rendered.pages[:1]).write_pdf()
    del rendered, document

    # Phase 3: rasterise the single page with PDFium.
    import pypdfium2

    page = pypdfium2.PdfDocument(pdf)[0]
    scale = zoom * 96 / 72  # PDF points -> CSS px
    fill = (0, 0, 0, 0) if opts.get('transparent') and fmt == 'png' else (255, 255, 255, 255)
    image = page.render(scale=scale, fill_color=fill).to_pil()
    if opts.get('crop-w') or opts.get('crop-h') or opts.get('crop-x') or opts.get('crop-y'):
        x, y = int(opts.get('crop-x') or 0), int(opts.get('crop-y') or 0)
        w = int(opts.get('crop-w') or image.width - x)
        h = int(opts.get('crop-h') or image.height - y)
        image = image.crop((x, y, x + w, y + h))
    if FORMATS[fmt] in ('JPEG', 'BMP') and image.mode != 'RGB':
        image = image.convert('RGB')
    save = {'quality': int(opts.get('quality') or 94)} if FORMATS[fmt] == 'JPEG' else {}
    target = sys.stdout.buffer if output == '-' else output
    image.save(target, FORMATS[fmt], **save)
    return 0


if __name__ == '__main__':
    sys.exit(main())

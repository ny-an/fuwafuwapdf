"""wkhtmltoimage-compatible command line.

    fuwafuwapdf-image [OPTIONS] <input.html|URL|-> <output.png|jpg|bmp|->

Accepts the options KnpLabs/snappy's Image class can pass, so its `binary`
can point at this command. Like wkhtmltoimage, the image is `--width`
pixels wide (default 1024) and as tall as the content, unless `--height` is
given. `--zoom` enlarges the content inside that size: with `--width 900
--zoom 3` the page is laid out 300 CSS px wide and the image is 900 px wide.
Screen CSS is used, as in a browser.

The HTML is laid out by WeasyPrint as a single PDF page and that page is
rasterised with PDFium (pypdfium2).
"""

import math
import os
import sys

from . import __version__
from .cli import SILENT, UsageError, fetcher_for, parse_args, prepare_inputs, run_cli, zoom_factor

# Measuring pass: a page this tall holds any realistic screenshot.
MEASURE_HEIGHT = 30000

FORMATS = {'png': 'PNG', 'jpg': 'JPEG', 'jpeg': 'JPEG', 'bmp': 'BMP'}

# wkhtmltoimage options without a value.
IMAGE_BOOL = {'transparent', 'disable-smart-width', 'enable-smart-width'}

# wkhtmltoimage options handled here or meaningless without a browser.
IMAGE_SILENT = SILENT | {'disable-smart-width', 'enable-smart-width', 'quality',
                         'width', 'height', 'format', 'crop-h', 'crop-w', 'crop-x',
                         'crop-y', 'transparent', 'zoom', 'fuwafuwapdf-font', 'quiet',
                         'user-style-sheet',
                         'allow'}


def _content_height(page):
    """Bottom of the document content on a laid-out page, in CSS px."""
    if not page._page_box.children:
        return 1
    root = page._page_box.children[0]  # the <html> box
    bottom = 0
    for child in [root, *getattr(root, 'children', ())]:
        if child is root and len(getattr(root, 'children', ())):
            continue  # the root may be stretched to the page; use its children
        bottom = max(bottom, child.position_y + child.margin_height())
    # Content that overflows its parent (floats, positioned boxes).
    for box in root.descendants():
        try:
            y, h = box.border_box_y(), box.border_height()
        except (AttributeError, TypeError):
            continue  # not laid out (or no size yet)
        if isinstance(y, (int, float)) and isinstance(h, (int, float)):
            bottom = max(bottom, y + h)
    return bottom


def main(argv=None):
    return run_cli('fuwafuwapdf-image', _main, argv)


def _int(opts, name, default=None, minimum=0):
    value = opts.get(name)
    if value is None or value is True:
        return default
    try:
        number = int(float(value))
    except (ValueError, OverflowError):
        raise UsageError(f'--{name} needs a number, not "{value}"') from None
    if number < minimum:
        raise UsageError(f'--{name} must be at least {minimum}')
    return number


def _render_crop(page, scale, opts):
    """Convert an output-pixel rectangle to PDFium's four crop margins."""
    x, y = _int(opts, 'crop-x', 0), _int(opts, 'crop-y', 0)
    w, h = _int(opts, 'crop-w', 0), _int(opts, 'crop-h', 0)
    width = math.ceil(page.get_width() * scale)
    height = math.ceil(page.get_height() * scale)
    if x >= width or y >= height:
        raise UsageError('the crop area is outside the image')
    right = max(0, width - x - w) if w else 0
    bottom = max(0, height - y - h) if h else 0
    # PDFium's wrapper rounds each margin up after scaling. Aim inside
    # that pixel so fractional zoom cannot add a pixel by rounding error.
    return tuple((n - 0.5) / scale if n else 0 for n in (x, bottom, right, y))


def _main(argv):
    opts, multi, pos = parse_args(argv, extra_bool=IMAGE_BOOL)
    if opts.get('extended-help'):
        opts['help'] = True
    if opts.get('version'):
        print(f'fuwafuwapdf-image {__version__} (wkhtmltoimage-compatible CLI)')
        return 0
    if opts.get('help') or len(pos) != 2:
        print(__doc__, file=sys.stdout if opts.get('help') else sys.stderr)
        return 0 if opts.get('help') else 1
    quiet = bool(opts.get('quiet'))
    for name in list(opts) + list(multi):
        if name not in IMAGE_SILENT and not quiet:
            print(f'fuwafuwapdf-image: warning: --{name} is not supported (ignored)',
                  file=sys.stderr)

    src, output = pos
    fmt = (opts.get('format') or os.path.splitext(output)[1][1:] or 'png').lower()
    if fmt not in FORMATS:
        print(f'fuwafuwapdf-image: error: unsupported format "{fmt}" '
              f'(use {", ".join(sorted(FORMATS))})', file=sys.stderr)
        return 1
    zoom = zoom_factor(opts)
    # wkhtmltoimage's --width and --height are output pixels; the page is
    # laid out at that size divided by the zoom.
    out_width = _int(opts, 'width', 1024, minimum=1)
    out_height = _int(opts, 'height', None, minimum=0) or None
    width = out_width / zoom
    fixed_height = out_height / zoom if out_height else None
    font = opts.get('fuwafuwapdf-font') or os.environ.get('FUWAFUWAPDF_FONT')

    # Phase 1: charts (Node runs and exits before WeasyPrint is imported).
    (html, base_url, _), = prepare_inputs([src], opts, font)

    # Phase 2: layout with WeasyPrint.
    import logging
    if quiet:
        logging.getLogger('weasyprint').setLevel(logging.ERROR)
    from weasyprint import CSS, HTML
    from weasyprint.text.fonts import FontConfiguration

    from .patches import apply as apply_patches, media_viewport, metric_scale
    apply_patches()

    def page_css(height):
        # Screenshots ignore the document's @page rules, as browsers do.
        # Forced page breaks are ignored too: a screenshot is one long page.
        return CSS(string=f'@page {{ size: {width}px {height}px !important; '
                          'margin: 0 !important } '
                          '* { break-before: auto !important; break-after: auto !important; '
                          'page-break-before: auto !important; '
                          'page-break-after: auto !important }')

    fetcher = fetcher_for(opts, multi)
    font_config = FontConfiguration()
    # Width media queries (Bootstrap's grid) see the image width, zoom or
    # not: measured with the official wkhtmltoimage 0.12.6.1 (patched Qt).
    with media_viewport(out_width, out_height), metric_scale(zoom):
        user_css = []
        if opts.get('user-style-sheet'):
            # As in wkhtmltoimage: a user stylesheet, so the document's own
            # rules win unless the caller's use !important. Screen media and
            # its @font-face rules count.
            user_css.append(CSS(filename=opts['user-style-sheet'], url_fetcher=fetcher,
                                media_type='screen', font_config=font_config))
        document = HTML(string=html, base_url=base_url, media_type='screen',
                        url_fetcher=fetcher)
        height = fixed_height or MEASURE_HEIGHT
        # Without --height: lay out once on a very tall page, then shrink the
        # page to the content (no second layout pass).
        rendered = document.render(stylesheets=[page_css(height), *user_css],
                                   presentational_hints=True, font_config=font_config)
    if not fixed_height:
        if len(rendered.pages) > 1:
            raise UsageError(f'the content is taller than {MEASURE_HEIGHT}px; '
                             'give --height to cut it, or split the page')
        rendered.pages[0].height = max(1, -(-_content_height(rendered.pages[0]) // 1))
    pdf = rendered.copy(rendered.pages[:1]).write_pdf()
    del rendered, document

    # Phase 3: rasterise the single page with PDFium.
    import pypdfium2

    page = pypdfium2.PdfDocument(pdf)[0]
    scale = zoom * 96 / 72  # PDF points -> CSS px
    fill = (0, 0, 0, 0) if opts.get('transparent') and fmt == 'png' else (255, 255, 255, 255)
    crop = _render_crop(page, scale, opts)
    image = page.render(scale=scale, fill_color=fill, crop=crop).to_pil()
    # A fractional zoom can round the page up by a pixel: keep the image
    # inside the requested size (and the crop inside that).
    x, y = _int(opts, 'crop-x', 0), _int(opts, 'crop-y', 0)
    limit_w = out_width - x
    limit_h = (out_height - y) if out_height else image.height
    image = image.crop((0, 0, max(1, min(image.width, limit_w)),
                        max(1, min(image.height, limit_h))))
    if FORMATS[fmt] in ('JPEG', 'BMP') and image.mode != 'RGB':
        image = image.convert('RGB')
    save = {'quality': _int(opts, 'quality', 94)} if FORMATS[fmt] == 'JPEG' else {}
    target = sys.stdout.buffer if output == '-' else output
    image.save(target, FORMATS[fmt], **save)
    return 0


if __name__ == '__main__':
    sys.exit(main())

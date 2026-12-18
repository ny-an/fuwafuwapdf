"""wkhtmltopdf-compatible command line.

    fuwafuwapdf [OPTIONS] <input.html|URL|-> [more inputs...] <output.pdf|->

Accepts the options KnpLabs/snappy (and so barryvdh/laravel-snappy) can pass,
so the snappy `binary` can point at this command. Options that have a
WeasyPrint equivalent are mapped; the rest are accepted and ignored with a
warning (JavaScript-related ones silently, since no JavaScript ever runs).
"""

import datetime
import html as htmlmod
import math
import os
import re
import sys
import time

from . import __version__
from .charts import ChartError, has_charts, render_charts

# wkhtmltopdf options without a value (snappy emits them as `--name`).
BOOL_OPTS = set('''
collate no-collate extended-help grayscale help htmldoc license manpage
no-pdf-compression quiet read-args-from-stdin readme use-xserver version
dump-default-toc-xsl outline no-outline background no-background
custom-header-propagation no-custom-header-propagation debug-javascript
no-debug-javascript default-header disable-external-links enable-external-links
disable-forms enable-forms images no-images disable-internal-links
enable-internal-links disable-javascript enable-javascript keep-relative-links
disable-local-file-access enable-local-file-access exclude-from-outline
include-in-outline disable-plugins enable-plugins print-media-type
no-print-media-type proxy-hostname-lookup resolve-relative-links
disable-smart-shrinking enable-smart-shrinking stop-slow-scripts
no-stop-slow-scripts disable-toc-back-links enable-toc-back-links footer-line
no-footer-line header-line no-header-line disable-dotted-lines
disable-toc-links lowquality toc
'''.split())
# Options taking two values (`--name key value`).
PAIR_OPTS = {'cookie', 'custom-header', 'replace', 'post', 'post-file'}
REPEAT_OPTS = {'allow', 'run-script', 'bypass-proxy-for'}
SHORT = {'-q': 'quiet', '-O': 'orientation', '-s': 'page-size', '-T': 'margin-top',
         '-B': 'margin-bottom', '-L': 'margin-left', '-R': 'margin-right',
         '-g': 'grayscale', '-l': 'lowquality', '-d': 'dpi', '-n': 'disable-javascript',
         '-V': 'version', '-h': 'help'}
# Accepted without any warning: meaningless here (no JS engine, no X server...).
SILENT = set('''
disable-javascript enable-javascript javascript-delay no-stop-slow-scripts
stop-slow-scripts debug-javascript no-debug-javascript window-status
enable-local-file-access disable-local-file-access load-error-handling
load-media-error-handling print-media-type no-print-media-type
disable-smart-shrinking enable-smart-shrinking use-xserver quiet
images enable-external-links enable-internal-links outline background
no-pdf-compression lowquality collate no-collate encoding log-level
enable-plugins disable-plugins viewport-size outline-depth
fuwafuwapdf-chart-font fuwafuwapdf-font fuwafuwapdf-timing
'''.split())

# Our own extras (not in wkhtmltopdf).
EXTRA_VALUE_OPTS = {'fuwafuwapdf-chart-font', 'fuwafuwapdf-font'}
EXTRA_BOOL_OPTS = {'fuwafuwapdf-timing'}

USAGE = __doc__


class UsageError(Exception):
    """Bad command line or input: reported as one line, exit status 1."""


def parse_args(argv, extra_bool=()):
    """Split argv into (options, repeatable options, positional arguments).

    `extra_bool` names more options without a value (fuwafuwapdf-image uses it
    for wkhtmltoimage's own flags).
    """
    opts, multi, positional = {}, {}, []
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == '--':  # end of options
            positional.extend(argv[i + 1:])
            break
        if a in SHORT:
            name = SHORT[a]
        elif a.startswith('--') and len(a) > 2:
            name = a[2:]
        elif a in ('toc', 'cover'):  # wkhtml page objects (snappy: no dashes)
            name = a
        else:
            positional.append(a)
            i += 1
            continue
        if '=' in name:
            name, val = name.split('=', 1)
            i += 1
        elif name in BOOL_OPTS or name in EXTRA_BOOL_OPTS or name in extra_bool:
            val = True
            i += 1
        elif name in PAIR_OPTS:
            if i + 2 >= len(argv):
                raise UsageError(f'option --{name} needs two values')
            multi.setdefault(name, []).append((argv[i + 1], argv[i + 2]))
            i += 3
            continue
        elif name == 'cover':
            # `cover <page>`: an input page of its own, placed where it appears.
            if i + 1 >= len(argv):
                raise UsageError('cover needs a page')
            positional.append(argv[i + 1])
            i += 2
            continue
        else:
            if i + 1 >= len(argv):
                raise UsageError(f'option --{name} needs a value')
            val = argv[i + 1]
            i += 2
        if name == 'allow' and not val:
            raise UsageError('--allow needs a path')
        if name in ('enable-local-file-access', 'disable-local-file-access'):
            # Flags take no value. In particular, "false" is a truthy string.
            if val is not True:
                raise UsageError(f'--{name} takes no value')
            opts.pop('enable-local-file-access', None)
            opts.pop('disable-local-file-access', None)
        if name in REPEAT_OPTS:
            multi.setdefault(name, []).append(val)
        else:
            opts[name] = val
    return opts, multi, positional


# How much wkhtmltopdf shrinks the page when printing (WebKit's
# printingMinimumShrinkFactor), unless --disable-smart-shrinking.
SMART_SHRINK = 0.8


def zoom_factor(opts):
    try:
        zoom = float(opts.get('zoom', 1))
    except ValueError:
        raise UsageError('--zoom needs a positive number') from None
    if not math.isfinite(zoom) or zoom <= 0:
        raise UsageError('--zoom needs a positive number')
    return zoom


def length(value, default_unit='mm'):
    """wkhtmltopdf lengths default to millimetres when no unit is given."""
    v = str(value).strip()
    return v + default_unit if re.fullmatch(r'-?[\d.]+', v) else v


def css_string(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\A ') + '"'


# wkhtmltopdf's header/footer variables. Other [text] is kept as it is.
HEADER_VARS = re.compile(r'(\[(?:page|frompage|topage|webpage|section|subsection|'
                         r'subsubsection|date|isodate|time|title|doctitle|'
                         r'sitepage|sitepages)\])')


def header_content(text, title):
    """Turn wkhtml header/footer text ('[page] / [topage]') into CSS content."""
    now = datetime.datetime.now()
    subst = {'date': now.strftime('%x'), 'isodate': now.strftime('%Y-%m-%d'),
             'time': now.strftime('%X'), 'title': title or '',
             'doctitle': title or ''}
    parts = []
    for tok in re.split(HEADER_VARS, text):
        if not tok:
            continue
        key = tok[1:-1] if HEADER_VARS.fullmatch(tok) else None
        if key == 'page':
            parts.append('counter(page)')
        elif key in ('topage', 'sitepages'):
            parts.append('counter(pages)')
        elif key == 'sitepage':
            parts.append('counter(page)')
        elif key == 'frompage':
            parts.append('"1"')
        elif key in subst:
            parts.append(css_string(subst[key]))
        elif key is not None:  # [section], [webpage] ... unknown here
            parts.append('""')
        else:
            parts.append(css_string(tok))
    return ' '.join(parts) or '""'


def _unzoom(value, zoom):
    """A CSS length divided by the zoom (page boxes are laid out zoomed)."""
    m = re.fullmatch(r'(-?[\d.]+)([a-z%]*)', value.strip())
    return f'{float(m[1]) / zoom:g}{m[2]}' if m and zoom != 1 else value


def build_page_css(opts, title, warn, zoom=1):
    """@page CSS from the command-line options.

    With --zoom the page is laid out divided by the zoom and enlarged when
    written, so the header and footer are divided here to keep their size,
    as in wkhtmltopdf.
    """
    rules = []
    size = None
    orientation = (opts.get('orientation') or '').lower()
    if opts.get('page-width') and opts.get('page-height'):
        # CSS `size` takes two lengths *or* a keyword: apply the orientation
        # by putting the longer side where it belongs.
        w, h = length(opts['page-width']), length(opts['page-height'])
        size = f'{w} {h}'
        if orientation in ('landscape', 'portrait'):
            size = _orient(w, h, orientation)
    else:
        if opts.get('page-size'):
            size = opts['page-size']
        if orientation:
            size = f"{size or 'A4'} {orientation}"
    # wkhtmltopdf takes the paper and its margins from the options alone (A4
    # and 10mm unless given): the document's own @page size and margins do
    # not count. Its @page margin boxes do.
    rules.append(f"size: {size or 'A4'}")
    for side in ('top', 'right', 'bottom', 'left'):
        value = opts.get(f'margin-{side}')
        rules.append(f"margin-{side}: {length(value) if value is not None else '10mm'}")

    boxes = []
    for where, vpos in (('header', 'top'), ('footer', 'bottom')):
        font = []
        if opts.get(f'{where}-font-size'):
            font.append('font-size: ' +
                        _unzoom(length(opts[f'{where}-font-size'], 'pt'), zoom))
        elif zoom != 1:
            font.append(f'font-size: {12 / zoom:g}pt')
        if opts.get(f'{where}-font-name'):
            font.append(f"font-family: {css_string(opts[f'{where}-font-name'])}")
        line = opts.get(f'{where}-line') and not opts.get(f'no-{where}-line')
        texts = [opts.get(f'{where}-{hpos}') for hpos in ('left', 'center', 'right')]
        # wkhtmltopdf's line runs under the header (over the footer) across
        # the page area, --*-spacing away from it, whichever boxes have text:
        # the three boxes side by side draw it.
        line = line and any(texts)
        inner = 'bottom' if vpos == 'top' else 'top'
        for hpos, text in zip(('left', 'center', 'right'), texts):
            if not text and not line:
                continue
            content = header_content(text, title) if text else '""'
            decl = [f'content: {content}', *font, f'vertical-align: {inner}']
            if opts.get(f'{where}-spacing'):
                decl.append(f'margin-{inner}: ' +
                            _unzoom(length(opts[f'{where}-spacing']), zoom))
            if line:
                # Each a third, so that the three meet whatever their text.
                decl += [f'border-{inner}: {0.5 / zoom:g}pt solid black', 'width: 33.3333%']
            boxes.append(f'@{vpos}-{hpos} {{ {imp(decl)} }}')
        if opts.get(f'{where}-html'):
            warn(f'--{where}-html is not supported; use @page margin boxes or '
                 f'--{where}-left/center/right instead (ignored)')
    return '@page { ' + imp(rules) + ' ' + ' '.join(boxes) + ' }'


def _orient(w, h, orientation):
    """'W H' for two CSS lengths, swapped to match the orientation."""
    def mm(value):
        m = re.fullmatch(r'([\d.]+)(mm|cm|in|pt|px|pc)', value)
        if not m:
            return None
        factor = {'mm': 1, 'cm': 10, 'in': 25.4, 'pt': 25.4 / 72, 'px': 25.4 / 96,
                  'pc': 25.4 / 6}[m.group(2)]
        return float(m.group(1)) * factor
    a, b = mm(w), mm(h)
    if a is not None and b is not None and (a > b) != (orientation == 'landscape'):
        w, h = h, w
    return f'{w} {h}'


def imp(decls):
    # WeasyPrint treats extra stylesheets as *user* origin, which loses to the
    # document's CSS; `!important` makes the command-line options win, as in
    # wkhtmltopdf.
    return ''.join(f'{d} !important; ' for d in decls)


# Defaults that mimic wkhtmltopdf. Inserted at the very start of the document,
# so the document's own CSS (e.g. its @page rule) overrides them.
# Page margin boxes (footers) inherit their font from @page, not from <body>:
# without a font-family they fall back to *serif*, which on a typical Linux
# server pulls in a second large CJK font (+tens of MB). Default to the
# --fuwafuwapdf-font list, or sans-serif.
def clean_font(font):
    """A font-family list safe to put into a <style> or an SVG attribute."""
    if not font:
        return None
    font = re.sub(r'!\s*important', '', font)
    font = re.sub(r'[^\w\s,\'"\-.]', '', font).strip().strip(',')
    return font or None


def default_css(font):
    font = clean_font(font) or 'sans-serif'
    return (f'<style>@page{{size:A4;margin:10mm;font-family:{font}}}'
            f'html{{font-family:{font}}}'
            '.fuwafuwapdf-chart svg{display:block}'
            # WeasyPrint 70 shows hidden inputs (a CSRF token would be printed)
            # and puts each radio button / checkbox on its own line.
            'input{display:inline-block}input[type=hidden i]{display:none}'
            # Ruby text above its base (WeasyPrint puts it on the same line).
            'ruby{display:inline-table;vertical-align:bottom;line-height:1.1;text-align:center}'
            'rt{display:table-header-group;font-size:50%;line-height:1}</style>')


RUBY_RE = re.compile(r'<ruby\b([^>]*)>(.*?)</ruby>', re.I | re.S)
RUBY_PAIR_RE = re.compile(r'(.*?)((?:<rp\b[^>]*>.*?</rp>\s*)?<rt\b[^>]*>.*?</rt>(?:\s*<rp\b[^>]*>.*?</rp>)?)',
                          re.I | re.S)


def split_ruby(source):
    """<ruby>漢<rt>かん</rt>字<rt>じ</rt></ruby> -> one <ruby> per pair.

    The ruby layout above handles one base and one annotation per element.
    """
    def split(m):
        attrs, inner = m.groups()
        pairs = RUBY_PAIR_RE.findall(inner)
        if len(pairs) < 2 or ''.join(a + b for a, b in pairs) != inner.rstrip() \
                or re.search(r'<r[bt]c\b', inner, re.I):
            return m.group(0)
        return ''.join(f'<ruby{attrs}>{base}{rt}</ruby>' for base, rt in pairs)
    return RUBY_RE.sub(split, source) if '<ruby' in source.lower() else source


def inject_defaults(source, font=None):
    DEFAULT_CSS = default_css(font)
    m = re.search(r'<head\b[^>]*>', source, re.I)
    if m:
        return source[:m.end()] + DEFAULT_CSS + source[m.end():]
    m = re.search(r'<html\b[^>]*>', source, re.I)
    if m:
        return source[:m.end()] + '<head>' + DEFAULT_CSS + '</head>' + source[m.end():]
    return DEFAULT_CSS + source


def read_input(src, encoding):
    """Return (html text, base_url)."""
    if src == '-':
        return decode(sys.stdin.buffer.read(), encoding), None
    if re.match(r'https?://', src, re.I):
        from urllib.request import urlopen  # noqa: S310 (user-given input URL)
        with urlopen(src, timeout=URL_TIMEOUT) as r:  # noqa: S310
            data = r.read(MAX_INPUT + 1)
            if len(data) > MAX_INPUT:
                raise UsageError(f'{src}: larger than {MAX_INPUT // 2**20} MB')
            return decode(data, encoding or r.headers.get_content_charset()), r.geturl()
    path = src
    if src.lower().startswith('file:'):
        from urllib.parse import urlparse
        from urllib.request import url2pathname
        path = url2pathname(urlparse(src).path)
    with open(path, 'rb') as f:
        data = f.read()
    return decode(data, encoding), path


URL_TIMEOUT = 30          # seconds, for an input given as a URL
MAX_INPUT = 64 * 2**20    # bytes, for an input given as a URL


def decode(data, encoding=None):
    """Bytes -> text: explicit encoding, else BOM, else <meta charset>, else UTF-8."""
    if not encoding:
        if data.startswith(b'\xef\xbb\xbf'):
            encoding = 'utf-8-sig'
        elif data[:2] in (b'\xff\xfe', b'\xfe\xff'):
            encoding = 'utf-16'
        else:
            encoding = sniff_charset(data)
    try:
        return data.decode(encoding)
    except (LookupError, UnicodeDecodeError) as e:
        raise UsageError(f'cannot decode the input as {encoding} ({e}); '
                         'use --encoding') from e


def sniff_charset(data):
    head = re.sub(rb'<!--.*?-->', b'', data[:4096], flags=re.S)
    m = re.search(rb'<meta[^>]+charset\s*=\s*["\']?([\w-]+)', head, re.I)
    return m.group(1).decode() if m else 'utf-8'


def body_font(source):
    """font-family of the document's `body`/`html` rule, if it has one.

    Used as the default font of charts and page margin boxes, so they match
    the text and no extra font file has to be loaded.
    """
    source = re.sub(r'/\*.*?\*/', ' ', source, flags=re.S)  # commented-out rules
    m = re.search(r'(?:^|[\s},>])(?:html|body)\s*\{[^}]*?font-family\s*:\s*([^;}]+)',
                  source, re.I)
    return clean_font(m.group(1)) if m else None


def title_of(source):
    m = re.search(r'<title[^>]*>(.*?)</title>', source, re.I | re.S)
    return htmlmod.unescape(m.group(1).strip()) if m else ''


def prepare_inputs(inputs, opts, font):
    """Read the inputs and turn their charts into SVG.

    Returns [(html, base_url, title)]. Runs before WeasyPrint is imported.
    """
    docs = []
    for src in inputs:
        source, base_url = read_input(src, opts.get('encoding'))
        doc_font = font or body_font(source)
        if has_charts(source):
            source = render_charts(source, opts.get('fuwafuwapdf-chart-font') or doc_font)
        source = split_ruby(source)
        docs.append((inject_defaults(source, doc_font), base_url, title_of(source)))
    return docs


def main(argv=None):
    return run_cli('fuwafuwapdf', _main, argv)


def run_cli(prog, func, argv=None):
    """Run `func(argv)`; report failures as one `prog: error:` line, exit 1.

    snappy shows the command's stderr in its exception, so a short message
    is more useful there than a Python traceback (FUWAFUWAPDF_DEBUG=1 keeps it).
    """
    argv = sys.argv[1:] if argv is None else argv
    try:
        return func(argv)
    except (UsageError, ChartError) as e:
        print(f'{prog}: error: {e}', file=sys.stderr)
    except OSError as e:
        print(f'{prog}: error: {e.filename or ""}: {e.strerror or e}'.replace(': : ', ': '),
              file=sys.stderr)
    except Exception as e:  # noqa: BLE001
        if os.environ.get('FUWAFUWAPDF_DEBUG'):
            raise
        print(f'{prog}: error: {type(e).__name__}: {e}', file=sys.stderr)
    return 1


def fetcher_for(opts, multi):
    from .fetch import make_fetcher
    return make_fetcher(enable_local=bool(opts.get('enable-local-file-access')),
                        allow=multi.get('allow', ()))


def _main(argv):
    opts, multi, pos = parse_args(argv)
    if opts.get('extended-help'):
        opts['help'] = True
    if opts.get('version'):
        print(f'fuwafuwapdf {__version__} (wkhtmltopdf-compatible CLI, WeasyPrint backend)')
        return 0
    if opts.get('help') or opts.get('extended-help') or len(pos) < 2:
        print(USAGE, file=sys.stderr if len(pos) < 2 and not opts.get('help') else sys.stdout)
        return 0 if opts.get('help') else 1

    quiet = bool(opts.get('quiet'))

    def warn(msg):
        if not quiet:
            print(f'fuwafuwapdf: warning: {msg}', file=sys.stderr)

    for name in list(opts) + list(multi):
        if name in SILENT:
            continue
        if name in ('toc', 'cover', 'grayscale', 'cookie', 'custom-header', 'post',
                    'post-file', 'replace', 'run-script', 'username', 'password',
                    'proxy', 'header-html', 'footer-html', 'minimum-font-size',
                    'page-offset', 'copies', 'no-images', 'disable-forms',
                    'enable-forms', 'cache-dir', 'cookie-jar'):
            if name not in ('header-html', 'footer-html'):  # warned in build_page_css
                warn(f'--{name} is not supported (ignored)')

    *inputs, output = pos
    zoom = zoom_factor(opts)
    # wkhtmltopdf prints the page at 0.8 times its size (WebKit's smart
    # shrinking: 1 CSS px is 0.6 pt, not 0.75), unless told not to. The pages
    # are laid out 1.25 times larger and shrunk on writing, as for --zoom.
    pdf_zoom = zoom * (1 if opts.get('disable-smart-shrinking') else SMART_SHRINK)
    viewport = (None, None)
    if opts.get('viewport-size'):
        m = re.fullmatch(r'\s*(\d+)\s*(?:[xX]\s*(\d+))?\s*', str(opts['viewport-size']))
        if not m:
            raise UsageError('--viewport-size needs WIDTHxHEIGHT, e.g. 1280x1024')
        viewport = (int(m[1]), int(m[2]) if m[2] else None)
    # Font list used for page margin boxes, unstyled text and charts.
    font = opts.get('fuwafuwapdf-font') or os.environ.get('FUWAFUWAPDF_FONT')
    timing = opts.get('fuwafuwapdf-timing')
    t0 = time.perf_counter()

    # Phase 1: read inputs and render charts (Node runs, then exits).
    docs = prepare_inputs(inputs, opts, font)
    t1 = time.perf_counter()

    # Phase 2: HTML -> PDF. WeasyPrint is imported only now, after Node exited.
    import logging
    if quiet:
        logging.getLogger('weasyprint').setLevel(logging.ERROR)
    from weasyprint import CSS, HTML
    from weasyprint.text.fonts import FontConfiguration

    from .patches import apply as apply_patches, media_viewport, metric_scale, page_zoom
    apply_patches()

    title = opts.get('title') or (docs[0][2] if docs else '')
    fetcher = fetcher_for(opts, multi)
    stylesheets = []
    page_css = build_page_css(opts, title, warn, pdf_zoom)
    if page_css:
        stylesheets.append(CSS(string=page_css, url_fetcher=fetcher))
    # HTML attributes such as <img width>, <td bgcolor align valign> count, as
    # in a browser: old wkhtmltopdf templates use them a lot.
    render_opts = {'stylesheets': stylesheets, 'presentational_hints': True}
    if opts.get('dpi') or opts.get('image-dpi'):
        render_opts['dpi'] = int(opts.get('image-dpi') or opts.get('dpi'))
        render_opts['optimize_images'] = True
    if opts.get('image-quality'):
        render_opts['jpeg_quality'] = int(opts['image-quality'])
        render_opts['optimize_images'] = True

    rendered = []
    for s, b, _ in docs:
        font_config = FontConfiguration()
        sheets = list(stylesheets)
        if opts.get('user-style-sheet'):
            # The caller selects this file. Its @imports follow the document's
            # rules; its @font-face rules count.
            sheets.append(CSS(filename=opts['user-style-sheet'], url_fetcher=fetcher,
                              font_config=font_config))
        # --zoom enlarges the content on paper of the same size. Width media
        # queries match only with --viewport-size, as in wkhtmltopdf.
        with page_zoom(pdf_zoom), media_viewport(*viewport), metric_scale(zoom):
            rendered.append(HTML(string=s, base_url=b, url_fetcher=fetcher).render(
                **{**render_opts, 'stylesheets': sheets}, font_config=font_config))
    document = rendered[0]
    if len(rendered) > 1:
        document = document.copy([p for d in rendered for p in d.pages])
    if opts.get('title'):
        document.metadata.title = opts['title']
    if output == '-':
        target = sys.stdout.buffer
    else:
        # Write next to the output, then rename: no half-written PDF on failure.
        target = output + '.fuwafuwapdf-tmp'
    try:
        document.write_pdf(target, zoom=pdf_zoom, **{k: v for k, v in render_opts.items()
                                                  if k != 'stylesheets'})
        if output != '-':
            os.replace(target, output)
    finally:
        if output != '-' and os.path.exists(target):
            os.remove(target)
    t2 = time.perf_counter()
    if timing:
        print(f'fuwafuwapdf: charts {t1 - t0:.3f}s, pdf {t2 - t1:.3f}s, '
              f'pages {len(document.pages)}', file=sys.stderr)
    return 0


if __name__ == '__main__':
    sys.exit(main())

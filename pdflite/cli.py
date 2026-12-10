"""wkhtmltopdf-compatible command line.

    pdflite [OPTIONS] <input.html|URL|-> [more inputs...] <output.pdf|->

Accepts the options KnpLabs/snappy (and so barryvdh/laravel-snappy) can pass,
so the snappy `binary` can point at this command. Options that have a
WeasyPrint equivalent are mapped; the rest are accepted and ignored with a
warning (JavaScript-related ones silently, since no JavaScript ever runs).
"""

import datetime
import os
import html as htmlmod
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
pdflite-chart-font pdflite-font pdflite-timing
'''.split())

# Our own extras (not in wkhtmltopdf).
EXTRA_VALUE_OPTS = {'pdflite-chart-font', 'pdflite-font'}
EXTRA_BOOL_OPTS = {'pdflite-timing'}

USAGE = __doc__


def parse_args(argv):
    opts, multi, positional = {}, {}, []
    i = 0
    while i < len(argv):
        a = argv[i]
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
            opts[name] = val
            i += 1
        elif name in BOOL_OPTS or name in EXTRA_BOOL_OPTS:
            opts[name] = True
            i += 1
        elif name in PAIR_OPTS:
            multi.setdefault(name, []).append((argv[i + 1], argv[i + 2]))
            i += 3
        else:
            if i + 1 >= len(argv):
                raise SystemExit(f'pdflite: option --{name} needs a value')
            if name in ('allow', 'run-script', 'bypass-proxy-for'):
                multi.setdefault(name, []).append(argv[i + 1])
            else:
                opts[name] = argv[i + 1]
            i += 2
    return opts, multi, positional


def length(value, default_unit='mm'):
    """wkhtmltopdf lengths default to millimetres when no unit is given."""
    v = str(value).strip()
    return v + default_unit if re.fullmatch(r'-?[\d.]+', v) else v


def css_string(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\A ') + '"'


def header_content(text, title):
    """Turn wkhtml header/footer text ('[page] / [topage]') into CSS content."""
    now = datetime.datetime.now()
    subst = {'date': now.strftime('%x'), 'isodate': now.strftime('%Y-%m-%d'),
             'time': now.strftime('%X'), 'title': title or '',
             'doctitle': title or ''}
    parts = []
    for tok in re.split(r'(\[\w+\])', text):
        if not tok:
            continue
        key = tok[1:-1] if tok.startswith('[') and tok.endswith(']') else None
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


def build_page_css(opts, title, warn):
    """@page CSS from the command-line options."""
    rules = []
    size = None
    if opts.get('page-width') and opts.get('page-height'):
        size = f"{length(opts['page-width'])} {length(opts['page-height'])}"
    elif opts.get('page-size'):
        size = opts['page-size']
    if opts.get('orientation'):
        size = f"{size or 'A4'} {opts['orientation'].lower()}"
    if size:
        rules.append(f'size: {size}')
    for side in ('top', 'right', 'bottom', 'left'):
        if opts.get(f'margin-{side}') is not None:
            rules.append(f"margin-{side}: {length(opts[f'margin-{side}'])}")

    boxes = []
    for where, vpos in (('header', 'top'), ('footer', 'bottom')):
        font = []
        if opts.get(f'{where}-font-size'):
            font.append(f"font-size: {length(opts[f'{where}-font-size'], 'pt')}")
        if opts.get(f'{where}-font-name'):
            font.append(f"font-family: {css_string(opts[f'{where}-font-name'])}")
        line = opts.get(f'{where}-line') and not opts.get(f'no-{where}-line')
        for hpos in ('left', 'center', 'right'):
            text = opts.get(f'{where}-{hpos}')
            if not text:
                continue
            decl = [f'content: {header_content(text, title)}', *font]
            if line:
                edge = 'bottom' if vpos == 'top' else 'top'
                decl.append(f'border-{edge}: 0.5pt solid black')
            decl.append('vertical-align: ' + ('bottom' if vpos == 'top' else 'top'))
            if opts.get(f'{where}-spacing'):
                pad = 'bottom' if vpos == 'top' else 'top'
                decl.append(f"padding-{pad}: {length(opts[f'{where}-spacing'])}")
            boxes.append(f'@{vpos}-{hpos} {{ {imp(decl)} }}')
        if opts.get(f'{where}-html'):
            warn(f'--{where}-html is not supported; use @page margin boxes or '
                 f'--{where}-left/center/right instead (ignored)')
    if not rules and not boxes:
        return None
    return '@page { ' + imp(rules) + ' ' + ' '.join(boxes) + ' }'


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
# --pdflite-font list, or sans-serif.
def default_css(font):
    font = font or 'sans-serif'
    return (f'<style>@page{{size:A4;margin:10mm;font-family:{font}}}'
            f'html{{font-family:{font}}}'
            '.pdflite-chart svg{display:block}</style>')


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
        return sys.stdin.buffer.read().decode(encoding or 'utf-8'), None
    if re.match(r'https?://', src):
        from urllib.request import urlopen  # noqa: S310 (user-given input URL)
        with urlopen(src) as r:  # noqa: S310
            charset = encoding or r.headers.get_content_charset() or 'utf-8'
            return r.read().decode(charset), src
    path = src[7:] if src.startswith('file://') else src
    with open(path, 'rb') as f:
        data = f.read()
    return data.decode(encoding or sniff_charset(data)), path


def sniff_charset(data):
    m = re.search(rb'<meta[^>]+charset\s*=\s*["\']?([\w-]+)', data[:2048], re.I)
    return m.group(1).decode() if m else 'utf-8'


def body_font(source):
    """font-family of the document's `body`/`html` rule, if it has one.

    Used as the default font of charts and page margin boxes, so they match
    the text and no extra font file has to be loaded.
    """
    m = re.search(r'(?:^|[\s},>])(?:html|body)\s*\{[^}]*?font-family\s*:\s*([^;}]+)',
                  source, re.I)
    return m.group(1).strip() if m else None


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
            source = render_charts(source, opts.get('pdflite-chart-font') or doc_font)
        docs.append((inject_defaults(source, doc_font), base_url, title_of(source)))
    return docs


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    opts, multi, pos = parse_args(argv)
    if opts.get('version'):
        print(f'pdflite {__version__} (wkhtmltopdf-compatible CLI, WeasyPrint backend)')
        return 0
    if opts.get('help') or opts.get('extended-help') or len(pos) < 2:
        print(USAGE, file=sys.stderr if len(pos) < 2 and not opts.get('help') else sys.stdout)
        return 0 if opts.get('help') else 1

    quiet = bool(opts.get('quiet'))

    def warn(msg):
        if not quiet:
            print(f'pdflite: warning: {msg}', file=sys.stderr)

    for name in list(opts) + list(multi):
        if name in SILENT:
            continue
        if name in ('toc', 'cover', 'grayscale', 'cookie', 'custom-header', 'post',
                    'post-file', 'replace', 'run-script', 'username', 'password',
                    'proxy', 'header-html', 'footer-html', 'minimum-font-size',
                    'page-offset', 'copies', 'no-images', 'disable-forms',
                    'enable-forms', 'cache-dir', 'cookie-jar', 'allow'):
            if name not in ('header-html', 'footer-html'):  # warned in build_page_css
                warn(f'--{name} is not supported (ignored)')

    *inputs, output = pos
    # Font list used for page margin boxes, unstyled text and charts.
    font = opts.get('pdflite-font') or os.environ.get('PDFLITE_FONT')
    timing = opts.get('pdflite-timing')
    t0 = time.perf_counter()

    # Phase 1: read inputs and render charts (Node runs, then exits).
    try:
        docs = prepare_inputs(inputs, opts, font)
    except ChartError as e:
        print(f'pdflite: error: {e}', file=sys.stderr)
        return 1
    t1 = time.perf_counter()

    # Phase 2: HTML -> PDF. WeasyPrint is imported only now, after Node exited.
    import logging
    if quiet:
        logging.getLogger('weasyprint').setLevel(logging.ERROR)
    from weasyprint import CSS, HTML

    from .patches import apply as apply_patches
    apply_patches()

    title = opts.get('title') or (docs[0][2] if docs else '')
    stylesheets = []
    page_css = build_page_css(opts, title, warn)
    if page_css:
        stylesheets.append(CSS(string=page_css))
    if opts.get('user-style-sheet'):
        stylesheets.append(CSS(filename=opts['user-style-sheet']))
    render_opts = {'stylesheets': stylesheets}
    if opts.get('dpi') or opts.get('image-dpi'):
        render_opts['dpi'] = int(opts.get('image-dpi') or opts.get('dpi'))
        render_opts['optimize_images'] = True
    if opts.get('image-quality'):
        render_opts['jpeg_quality'] = int(opts['image-quality'])
        render_opts['optimize_images'] = True

    rendered = [HTML(string=s, base_url=b).render(**render_opts) for s, b, _ in docs]
    document = rendered[0]
    if len(rendered) > 1:
        document = document.copy([p for d in rendered for p in d.pages])
    if opts.get('title'):
        document.metadata.title = opts['title']
    zoom = float(opts.get('zoom', 1))
    target = sys.stdout.buffer if output == '-' else output
    document.write_pdf(target, zoom=zoom, **{k: v for k, v in render_opts.items()
                                              if k != 'stylesheets'})
    t2 = time.perf_counter()
    if timing:
        print(f'pdflite: charts {t1 - t0:.3f}s, pdf {t2 - t1:.3f}s, '
              f'pages {len(document.pages)}', file=sys.stderr)
    return 0


if __name__ == '__main__':
    sys.exit(main())

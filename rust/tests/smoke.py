"""Smoke test of installed fuwafuwapdf commands (from a wheel).

    python3 rust/tests/smoke.py

Needs pypdfium2 and the commands on PATH, plus, on Linux, fontconfig and a
Japanese font (e.g. fonts-ipaexfont). Renders the real-world cases of tests/real
and checks the page counts the official wkhtmltopdf 0.12.6.1 gives, then a
screenshot, the local-file rules, pipes, Japanese file names and, on Windows,
its paths and fonts. Exits non-zero on the first failure.
"""

import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile

import pypdfium2

HERE = os.path.dirname(os.path.abspath(__file__))
REAL = os.path.join(HERE, 'real')
# Pages of the official wkhtmltopdf. r06 (ECharts) and r09 (flex) break
# there, so they only have to render.
PAGES = {'r01-seikyusho': 1, 'r02-nouhinsho-long': 2, 'r03-hacchusho-attrs': 1,
         'r04-kintai-landscape': 1, 'r05-keiyakusho': 4, 'r07-label-absolute': 2,
         'r08-mitsumori-quirks': 1, 'r09-ringi-flex': 1, 'r10-invoice-en': 1}


def run(*args):
    r = subprocess.run(args, capture_output=True, text=True)
    if r.returncode != 0 or 'panicked' in r.stderr:
        sys.exit(f'FAIL {shlex.join(args)}\n{r.stderr}')
    return r


def is_red(page):
    rgb = page.render(scale=0.5).to_pil().convert('RGB').tobytes()
    return any(rgb[i] > 200 and rgb[i + 1] < 50 for i in range(0, len(rgb), 3))


def main():
    out = tempfile.mkdtemp()
    for cmd in ('fuwafuwapdf', 'fuwafuwapdf-image'):
        if not shutil.which(cmd):
            sys.exit(f'FAIL {cmd} is not on PATH')
    with open(os.path.join(REAL, 'cases.tsv'), encoding='utf-8') as f:
        cases = [line.rstrip('\n').split('\t', 1) for line in f if line.strip()]
    for name, opts in cases:
        pdf = os.path.join(out, name + '.pdf')
        run('fuwafuwapdf', '-q', '--enable-local-file-access', *shlex.split(opts),
            os.path.join(REAL, name + '.html'), pdf)
        doc = pypdfium2.PdfDocument(pdf)
        text = ''.join(page.get_textpage().get_text_range() for page in doc)
        want = PAGES.get(name) if os.environ.get('SMOKE_PAGES', '1') == '1' else None
        ok = len(text.strip()) > 50 and (want is None or len(doc) == want)
        print(f"{'ok  ' if ok else 'FAIL'} {name}: {len(doc)} pages (wkhtmltopdf {want}), "
              f'{len(text)} characters')
        if not ok:
            sys.exit(1)

    png = os.path.join(out, 'shot.png')
    run('fuwafuwapdf-image', '-q', '--width', '800',
        os.path.join(REAL, 'r01-seikyusho.html'), png)
    with open(png, 'rb') as f:
        head = f.read(24)
    width, height = int.from_bytes(head[16:20], 'big'), int.from_bytes(head[20:24], 'big')
    if not (head.startswith(b'\x89PNG') and width == 800 and height > 300):
        sys.exit(f'FAIL screenshot {width}x{height}')
    print(f'ok   screenshot {width}x{height}')

    # A local image: refused unless allowed (wkhtmltopdf 0.12.6).
    img = os.path.join(out, 'dot.svg')
    with open(img, 'w') as f:
        f.write('<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">'
                '<rect width="200" height="200" fill="red"/></svg>')
    html = os.path.join(out, 'img.html')
    with open(html, 'w') as f:
        f.write(f'<html><body><img src="file://{img}"></body></html>')

    def red(*flags):
        pdf = os.path.join(out, 'img.pdf')
        run('fuwafuwapdf', '-q', *flags, html, pdf)
        return is_red(pypdfium2.PdfDocument(pdf)[0])
    if red() or not red('--enable-local-file-access') or not red('--allow', out):
        sys.exit('FAIL local-file rules')
    print('ok   local-file rules')

    # Japanese names, and the same page through pipes.
    folder = os.path.join(out, '帳票 フォルダ')
    os.mkdir(folder)
    shutil.copy(img, os.path.join(folder, '印 影.svg'))
    page = os.path.join(folder, '請求書.html')
    with open(page, 'w', encoding='utf-8') as f:
        f.write('<html><head><meta charset="utf-8"></head><body><p>請求書 ①〜③、㈱</p>'
                '<img src="印 影.svg"></body></html>')
    pdf = os.path.join(folder, '請求書.pdf')
    run('fuwafuwapdf', '-q', '--enable-local-file-access', '--footer-center', '控え [page]', page, pdf)
    with open(page, 'rb') as f:
        piped = subprocess.run(['fuwafuwapdf', '-q', '--enable-local-file-access', '--footer-center', '控え [page]', '-', '-'],
                               stdin=f, capture_output=True, cwd=folder).stdout
    for name, source in ((page, pdf), ('stdin and stdout', piped)):
        doc = pypdfium2.PdfDocument(source)
        text = ''.join(doc[0].get_textpage().get_text_range().split())
        # Kanji without a font of their own are lost on GitHub's macOS (as in
        # 0.3.0), so there only the footer is looked for.
        wanted = ('え1',) if sys.platform == 'darwin' else ('請求書', '①', '③', '㈱', '控え1')
        if not all(part in text for part in wanted) or not is_red(doc[0]):
            sys.exit(f'FAIL {ascii(name)}: {ascii(text)}')
    print('ok   Japanese names, pipes')

    if os.name == 'nt':
        windows(out, img)


def windows(out, img):
    # Paths as they are written on Windows.
    html, pdf = os.path.join(out, 'win.html'), os.path.join(out, 'win.pdf')
    for src in (img, img.replace('\\', '/'), 'file:///' + img, 'file:///' + img.replace('\\', '/')):
        with open(html, 'w') as f:
            f.write(f'<html><body><img src="{src}"></body></html>')
        run('fuwafuwapdf', '-q', '--enable-local-file-access', html, pdf)
        if not is_red(pypdfium2.PdfDocument(pdf)[0]):
            sys.exit(f'FAIL image {src}')
        run('fuwafuwapdf', '-q', html, pdf)
        if is_red(pypdfium2.PdfDocument(pdf)[0]):
            sys.exit(f'FAIL image {src} without --enable-local-file-access')
    print('ok   Windows paths')

    # The fonts wkhtmltopdf 0.12.6 has for the same names there.
    for css, wanted in (('', {'TimesNewRomanPSMT', 'MS-UIGothic'}), ('font-family:sans-serif', {'ArialMT', 'MS-UIGothic'}),
                        ('font-family:monospace', {'CourierNewPSMT', 'MS-UIGothic'}), ('font-family:Helvetica', {'ArialMT', 'MS-UIGothic'}),
                        ("font-family:'Yu Gothic Medium'", {'YuGothic-Medium'}), ("font-family:'游ゴシック Medium'", {'YuGothic-Medium'}),
                        ("font-family:'ＭＳ Ｐゴシック'", {'MS-PGothic'})):
        with open(html, 'w', encoding='utf-8') as f:
            f.write(f'<html><head><meta charset="utf-8"></head><body style="{css}">ABC 日本語 ①〜</body></html>')
        run('fuwafuwapdf', '-q', html, pdf)
        with open(pdf, 'rb') as f:
            used = {name.decode() for name in re.findall(rb'/FontName\s*/[A-Z]{6}\+([\w-]+)', f.read())}
        if used != wanted:
            sys.exit(f'FAIL {ascii(css)}: {used}, not {wanted}')
    print('ok   Windows fonts')


if __name__ == '__main__':
    main()

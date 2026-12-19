"""Smoke test of installed fuwafuwapdf commands (from a wheel).

    python3 rust/tests/smoke.py

Needs pypdfium2 and the commands on PATH, plus fontconfig and a Japanese
font (e.g. fonts-ipaexfont). Renders the real-world cases of tests/real
and checks the page counts the official wkhtmltopdf 0.12.6.1 gives, then a
screenshot and the local-file rules. Exits non-zero on the first failure.
"""

import os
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
        bitmap = pypdfium2.PdfDocument(pdf)[0].render(scale=0.5).to_pil().convert('RGB')
        rgb = bitmap.tobytes()
        return any(rgb[i] > 200 and rgb[i + 1] < 50 for i in range(0, len(rgb), 3))
    if red() or not red('--enable-local-file-access') or not red('--allow', out):
        sys.exit('FAIL local-file rules')
    print('ok   local-file rules')


if __name__ == '__main__':
    main()

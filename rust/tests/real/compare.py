"""Score each case's pages against the official wkhtmltopdf.

    python compare.py OUT

For every <case>-wk.pdf in OUT, renders the pages of it and of -rs.pdf (and
-py.pdf if there) at 96 dpi and prints, per page, the share of the inked
pixels (dark in either image) that differ clearly. 0 is identical. Also
writes OUT/<case>-p<N>.png: the official page left, the Rust one right.
"""
import os
import sys

import pypdfium2
from PIL import Image, ImageChops

out = sys.argv[1]


def pages(path):
    if not os.path.exists(path):
        return []
    doc = pypdfium2.PdfDocument(path)
    return [doc[i].render(scale=96 / 72).to_pil().convert('L') for i in range(len(doc))]


def score(a, b):
    w, h = max(a.width, b.width), max(a.height, b.height)
    A = Image.new('L', (w, h), 255); A.paste(a)
    B = Image.new('L', (w, h), 255); B.paste(b)
    diff = sum(ImageChops.difference(A, B).histogram()[65:])
    ink = sum(ImageChops.darker(A, B).histogram()[:192])
    return diff / max(ink, 1)


print(f'{"case":24s} {"pages wk/rs/py":>15s}   per-page score rs (py)')
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'cases.tsv'),
          encoding='utf-8') as f:
    cases = [line.split('\t')[0] for line in f if line.strip()]
for case in cases:
    wk_pdf = os.path.join(out, f'{case}-wk.pdf')
    if not os.path.exists(wk_pdf):
        continue
    wk = pages(wk_pdf)
    rs = pages(os.path.join(out, f'{case}-rs.pdf'))
    py = pages(os.path.join(out, f'{case}-py.pdf'))
    scores = []
    for i, w in enumerate(wk):
        r = f'{score(w, rs[i]):.2f}' if i < len(rs) else '-'
        p = f' ({score(w, py[i]):.2f})' if i < len(py) else ''
        scores.append(r + p)
        if i < len(rs):
            pair = Image.new('L', (w.width + rs[i].width + 10, max(w.height, rs[i].height)), 128)
            pair.paste(w, (0, 0)); pair.paste(rs[i], (w.width + 10, 0))
            pair.save(os.path.join(out, f'{case}-p{i + 1}.png'))
    counts = f'{len(wk)}/{len(rs)}/{len(py) if py else "-"}'
    print(f'{case:24s} {counts:>15s}   ' + '  '.join(scores))

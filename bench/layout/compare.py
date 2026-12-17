"""Render every layout case with fuwafuwapdf and Chromium and compare pixels.

    python bench/layout/compare.py CASEDIR OUTDIR

Writes OUTDIR/<case>-{fuwafuwapdf,chromium,diff}.png and prints a score per case:
the share of pixels that differ. 0 = identical layout.
"""
import json
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageChops

cases, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
only = set(sys.argv[3:])
results = {}
for html in sorted(cases.glob('*.html')):
    name = html.stem
    if only and name not in only:
        continue
    imgs = {}
    for tool, cmd in (('fuwafuwapdf', ['fuwafuwapdf', '-q', '--enable-local-file-access', str(html)]),
                      ('chromium', ['node', '/app/bench/chromium_pdf.mjs', str(html.resolve())])):
        pdf = out / f'{name}-{tool}.pdf'
        subprocess.run(cmd + [str(pdf)], check=True, capture_output=True)
        # All pages, stacked vertically (page breaks are part of the layout).
        for old in out.glob(f'{name}-{tool}-*.png'):
            old.unlink()
        subprocess.run(['pdftoppm', '-r', '96', '-png', str(pdf), str(out / f'{name}-{tool}')],
                       check=True)
        pages = [Image.open(p).convert('RGB') for p in sorted(out.glob(f'{name}-{tool}-*.png'))]
        sheet = Image.new('RGB', (pages[0].size[0], sum(p.size[1] for p in pages)), 'white')
        y = 0
        for p in pages:
            sheet.paste(p, (0, y))
            y += p.size[1]
        sheet.save(out / f'{name}-{tool}.png')
        imgs[tool] = sheet
    a, b = imgs['fuwafuwapdf'], imgs['chromium']
    if a.size != b.size:  # different page count: compare on the larger canvas
        size = (max(a.size[0], b.size[0]), max(a.size[1], b.size[1]))
        a2, b2 = Image.new('RGB', size, 'white'), Image.new('RGB', size, 'white')
        a2.paste(a, (0, 0))
        b2.paste(b, (0, 0))
        a, b = a2, b2
    diff = ImageChops.difference(a, b).convert('L').point(lambda v: 255 if v > 40 else 0)
    score = diff.histogram()[255] / (a.size[0] * a.size[1])
    diff.save(out / f'{name}-diff.png')
    results[name] = round(score, 4)
    print(f'{score:7.4f}  {name}', flush=True)
(out / 'scores.json').write_text(json.dumps(results, indent=1))

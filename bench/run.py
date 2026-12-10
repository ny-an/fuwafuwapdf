"""Benchmark pdflite vs wkhtmltopdf vs headless Chromium (puppeteer) in the container.

    docker build -t pdflite-bench -f bench/Dockerfile .
    docker run --rm -v "$PWD/out:/out" pdflite-bench python3 bench/run.py

1 warm-up run (fontconfig cache etc.) + N measured runs; the median is reported.
"""
import json
import os
import shutil
import statistics
import subprocess
import sys

RUNS = int(os.environ.get('RUNS', 5))
OUT = '/out'
os.makedirs(OUT, exist_ok=True)
B = '/app/bench'
shutil.copy('/app/bench/echarts.min.js', f'{OUT}/echarts.min.js')


def gen(name, rows, mode):
    path = f'{OUT}/{name}.html'
    with open(path, 'w') as f:
        subprocess.run([sys.executable, f'{B}/make_report.py', str(rows), mode, 'echarts.min.js'],
                       stdout=f, check=True)
    return path


shutil.copy('/app/examples/invoice.html', f'{OUT}/invoice.html')
# Same invoice, but with the pan-CJK Noto collection (.ttc, ~19 MB per weight)
# instead of the JP-only IPAex font (~4 MB): shows how much the font file costs.
with open('/app/examples/invoice.html') as f:
    noto = f.read().replace('"IPAexGothic", ', '')
with open(f'{OUT}/invoice-noto.html', 'w') as f:
    f.write(noto)
cases = [('invoice 1p (IPAex font)', f'{OUT}/invoice.html', f'{OUT}/invoice.html'),
         ('invoice 1p (Noto Sans CJK font)', f'{OUT}/invoice-noto.html', f'{OUT}/invoice-noto.html')]
for rows in (100, 300, 1000):
    cases.append((f'report {rows} rows + 4 charts',
                   gen(f'report{rows}', rows, 'pdflite'), gen(f'report{rows}-js', rows, 'browser')))

tools = {
    'pdflite': lambda src, js, out: ['pdflite', '-q', src, out],
    'wkhtmltopdf': lambda src, js, out: ['wkhtmltopdf', '-q', '--enable-local-file-access',
                                         '--javascript-delay', '300', '-s', 'A4', js, out],
    'chromium (puppeteer)': lambda src, js, out: ['node', f'{B}/chromium_pdf.mjs', js, out],
}


def pages(pdf):
    r = subprocess.run(['pdfinfo', pdf], capture_output=True, text=True)
    return next((l.split()[-1] for l in r.stdout.splitlines() if l.startswith('Pages')), '?')


results = []
for label, src, js in cases:
    for tool, mk in tools.items():
        out = f'{OUT}/{os.path.basename(src)[:-5]}-{tool.split()[0]}.pdf'
        cmd = mk(src, js, out)
        samples = []
        for i in range(RUNS + 1):
            r = subprocess.run([sys.executable, f'{B}/measure.py', '--', *cmd],
                               capture_output=True, text=True)
            m = json.loads(r.stdout)
            if m['exit'] != 0:
                print(f'!! {tool} {label} failed: {m["stderr"]}', file=sys.stderr)
            if i:
                samples.append(m)
        row = {'case': label, 'tool': tool, 'pages': pages(out),
               'seconds': statistics.median(s['seconds'] for s in samples),
               'peak_tree_mb': statistics.median(s['peak_tree_rss_mb'] for s in samples),
               'peak_single_mb': statistics.median(s['peak_single_rss_mb'] for s in samples),
               'peak_pss_mb': statistics.median(s['peak_tree_pss_mb'] or 0 for s in samples)}
        if tool == 'pdflite':
            fonts = subprocess.run(['pdffonts', out], capture_output=True, text=True).stdout
            row['fonts'] = sorted({l.split()[0].split('+')[-1] for l in fonts.splitlines()[2:]})
        results.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)

# ---- Images (wkhtmltoimage / snappy Image), 1024 px wide, full height
image_tools = {
    'pdflite': lambda src, js, out: ['pdflite-image', '-q', src, out],
    'wkhtmltopdf': lambda src, js, out: ['wkhtmltoimage', '-q', '--enable-local-file-access',
                                         '--javascript-delay', '300', '--width', '1024', js, out],
    'chromium (puppeteer)': lambda src, js, out: ['node', f'{B}/chromium_image.mjs', js, out],
}
for label, src, js in [cases[0], cases[2]]:
    for tool, mk in image_tools.items():
        out = f'{OUT}/{os.path.basename(src)[:-5]}-{tool.split()[0]}.png'
        cmd = mk(src, js, out)
        samples = []
        for i in range(RUNS + 1):
            r = subprocess.run([sys.executable, f'{B}/measure.py', '--', *cmd],
                               capture_output=True, text=True)
            m = json.loads(r.stdout)
            if m['exit'] != 0:
                print(f'!! {tool} image {label} failed: {m["stderr"]}', file=sys.stderr)
            if i:
                samples.append(m)
        row = {'case': 'PNG: ' + label, 'tool': tool, 'pages': '-',
               'seconds': statistics.median(s['seconds'] for s in samples),
               'peak_tree_mb': statistics.median(s['peak_tree_rss_mb'] for s in samples),
               'peak_single_mb': statistics.median(s['peak_single_rss_mb'] for s in samples),
               'peak_pss_mb': statistics.median(s['peak_tree_pss_mb'] or 0 for s in samples)}
        results.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)

with open(f'{OUT}/results.json', 'w') as f:
    json.dump(results, f, ensure_ascii=False, indent=1)
print('\n| case | tool | pages | time (s) | peak PSS, all processes (MB) | peak RSS, all processes (MB) | largest process RSS (MB) |')
print('|---|---|---|---|---|---|---|')
for r in results:
    print(f"| {r['case']} | {r['tool']} | {r['pages']} | {r['seconds']:.2f} | {r['peak_pss_mb']:.0f} | {r['peak_tree_mb']:.0f} | {r['peak_single_mb']:.0f} |")

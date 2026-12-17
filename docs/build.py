"""Build docs/index.html (the explainer page) from benchmark results.

    python docs/build.py bench-results.json > docs/index.html
    python docs/build.py bench-results.json en > docs/en.html   (English page)

The comparison charts are drawn with fuwafuwapdf's own server-side ECharts
renderer, so the page has no JavaScript at all.
"""
import html
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from fuwafuwapdf.charts import render_charts  # noqa: E402

results = json.load(open(sys.argv[1]))
LANG = sys.argv[2] if len(sys.argv) > 2 else 'ja'
EN = LANG == 'en'
TOOLS = ['fuwafuwapdf', 'wkhtmltopdf', 'chromium (puppeteer)']
NAME = 'fuwafuwapdf'
LABEL = {'fuwafuwapdf': NAME, 'wkhtmltopdf': 'wkhtmltopdf', 'chromium (puppeteer)': 'Chromium（Browsershot 相当）'}
COLOR = {'fuwafuwapdf': '#2a9d8f', 'wkhtmltopdf': '#e9a23b', 'chromium (puppeteer)': '#9aa5b1'}
CASE_JA = {
    'invoice 1p (IPAex font)': '請求書 1枚（IPAex）',
    'invoice 1p (Noto Sans CJK font)': '請求書 1枚（Noto CJK）',
    'report 100 rows + 4 charts': 'レポート 明細100行＋グラフ4',
    'report 300 rows + 4 charts': 'レポート 明細300行＋グラフ4',
    'report 1000 rows + 4 charts': 'レポート 明細1000行＋グラフ4',
    'PNG: invoice 1p (IPAex font)': '画像（PNG） 請求書',
    'PNG: report 100 rows + 4 charts': '画像（PNG） レポート100行',
}
CASE_EN = {
    'invoice 1p (IPAex font)': 'Invoice, 1 page (IPAex)',
    'invoice 1p (Noto Sans CJK font)': 'Invoice, 1 page (Noto CJK)',
    'report 100 rows + 4 charts': 'Report, 100 rows + 4 charts',
    'report 300 rows + 4 charts': 'Report, 300 rows + 4 charts',
    'report 1000 rows + 4 charts': 'Report, 1000 rows + 4 charts',
    'PNG: invoice 1p (IPAex font)': 'PNG, invoice',
    'PNG: report 100 rows + 4 charts': 'PNG, report 100 rows',
}
if EN:
    CASE_JA = CASE_EN
    LABEL['chromium (puppeteer)'] = 'Chromium (Browsershot-style)'
cases = list(dict.fromkeys(r['case'] for r in results))
get = {(r['case'], r['tool']): r for r in results}
FONT = '"Hiragino Sans", "Noto Sans JP", "IPAexGothic", "Yu Gothic", sans-serif'


def bar_chart(metric, title, unit, cap=None):
    series = []
    for t in TOOLS:
        data = []
        for c in cases:
            v = get[(c, t)][metric]
            data.append(round(v, 2 if metric == 'seconds' else 0))
        series.append({'name': LABEL[t], 'type': 'bar', 'data': data, 'itemStyle': {'color': COLOR[t]},
                       'label': {'show': True, 'position': 'right', 'fontSize': 11,
                                 'formatter': '{c}' + unit}})
    opt = {'title': {'text': title, 'left': 0, 'top': 0, 'textStyle': {'fontSize': 15}},
           # SSR estimates text widths, so leave generous gaps between legend items.
           'legend': {'top': 30, 'left': 0, 'itemGap': 36},
           'grid': {'left': 190, 'right': 70, 'top': 64, 'bottom': 30},
           'xAxis': {'type': 'value', 'name': unit, 'axisLabel': {'formatter': '{value}'}},
           'yAxis': {'type': 'category', 'inverse': True,
                     'data': [CASE_JA.get(c, c) for c in cases]},
           'series': series}
    if cap:
        opt['series'][0]['markLine'] = {
            'symbol': 'none', 'label': {'formatter': f'{cap}{unit}', 'position': 'end'},
            'lineStyle': {'color': '#d62828', 'type': 'dashed'}, 'data': [{'xAxis': cap}]}
    return (f'<script type="application/x-echarts" data-width="820" data-height="{120 + 70 * len(cases)}">'
            f'{json.dumps(opt, ensure_ascii=False)}</script>')


def table():
    rows = []
    for c in cases:
        for i, t in enumerate(TOOLS):
            r = get[(c, t)]
            first = f'<th rowspan="3">{html.escape(CASE_JA.get(c, c))}</th>' if i == 0 else ''
            cls = ' class="me"' if t == 'fuwafuwapdf' else ''
            name = 'wkhtmltoimage' if t == 'wkhtmltopdf' and c.startswith('PNG') else LABEL[t]
            rows.append(f'<tr{cls}>{first}<td>{name}</td><td class="n">{r["pages"]}</td>'
                        f'<td class="n">{r["peak_pss_mb"]:.0f}</td><td class="n">{r["peak_single_mb"]:.0f}</td>'
                        f'<td class="n">{r["seconds"]:.2f}</td></tr>')
    return '\n'.join(rows)


page = (Path(__file__).parent / ('template-en.html' if EN else 'template.html')).read_text()
page = page.replace('{{MEM_CHART}}', bar_chart('peak_pss_mb', 'Peak memory (total PSS of all processes)' if EN else 'ピークメモリ（全プロセスの合計 PSS）', 'MB', cap=100))
page = page.replace('{{TIME_CHART}}', bar_chart('seconds', 'Time', 's') if EN else bar_chart('seconds', '処理時間', '秒'))
page = page.replace('{{TABLE}}', table())
def mb(case, tool):
    return f"{get[(case, tool)]['peak_pss_mb']:.0f}MB"


for key, case in (('INVOICE', 'invoice 1p (IPAex font)'), ('REPORT', 'report 100 rows + 4 charts')):
    page = page.replace('{{KPI_%s}}' % key, mb(case, 'fuwafuwapdf'))
    page = page.replace('{{KPI_%s_WK}}' % key, mb(case, 'wkhtmltopdf'))
    top = get[(case, 'chromium (puppeteer)')]['peak_pss_mb']
    for suffix, tool in (('', 'fuwafuwapdf'), ('_WK', 'wkhtmltopdf')):
        page = page.replace('{{KPI_%s%s_PCT}}' % (key, suffix), f"{get[(case, tool)]['peak_pss_mb'] / top * 100:.1f}")
    page = page.replace('{{KPI_%s_CR}}' % key, mb(case, 'chromium (puppeteer)'))
# Grid / Flexbox comparison with Chromium (bench/layout), before/after patches.
layout = json.load(open(Path(__file__).resolve().parent.parent / 'bench' / 'layout-scores.json'))
MATCH = 0.03
page = page.replace('{{LAYOUT_TOTAL}}', str(len(layout['after'])))
page = page.replace('{{LAYOUT_BEFORE}}', str(sum(v < MATCH for v in layout['before'].values())))
page = page.replace('{{LAYOUT_AFTER}}', str(sum(v < MATCH for v in layout['after'].values())))

# {{V:case-key:tool-key:metric}} and {{X:case-key:tool:tool}} (ratio), used by the English page.
import re  # noqa: E402
CKEY = {'inv': 'invoice 1p (IPAex font)', 'noto': 'invoice 1p (Noto Sans CJK font)', 'r100': 'report 100 rows + 4 charts',
        'r300': 'report 300 rows + 4 charts', 'r1000': 'report 1000 rows + 4 charts'}
TKEY = {'fw': 'fuwafuwapdf', 'wk': 'wkhtmltopdf', 'cr': 'chromium (puppeteer)'}
def _v(m):
    v = get[(CKEY[m[1]], TKEY[m[2]])]['peak_pss_mb' if m[3] == 'mb' else 'seconds']
    return f'{v:.0f}' if m[3] == 'mb' else f'{v:.2f}'
page = re.sub(r'\{\{V:(\w+):(\w+):(\w+)\}\}', _v, page)
page = re.sub(r'\{\{X:(\w+):(\w+):(\w+)\}\}', lambda m: f"{get[(CKEY[m[1]], TKEY[m[2]])]['peak_pss_mb'] / get[(CKEY[m[1]], TKEY[m[3]])]['peak_pss_mb']:.1f}", page)

# Repository link: filled in once the repository is public.
import os  # noqa: E402
page = page.replace('{{REPO_URL}}', os.environ.get('REPO_URL', 'https://github.com/ny-an/fuwafuwapdf'))

# Inline the sample image so index.html is a single self-contained file.
import base64  # noqa: E402
png = base64.b64encode((Path(__file__).parent / 'sample-report.png').read_bytes()).decode()
page = page.replace('src="sample-report.png"', f'src="data:image/png;base64,{png}"')
print(render_charts(page, FONT))

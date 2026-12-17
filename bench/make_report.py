"""Generate a sample monthly report: 4 charts + a long detail table.

    python bench/make_report.py ROWS > report.html

Two variants of each chart are written:
  - fuwafuwapdf: <script type="application/x-echarts"> (rendered server-side)
  - browser: ECharts loaded in the page and drawn by JavaScript
             (for wkhtmltopdf / Chromium comparisons)
"""
import json
import os
import random
import sys

rows = int(sys.argv[1]) if len(sys.argv) > 1 else 300
mode = sys.argv[2] if len(sys.argv) > 2 else 'fuwafuwapdf'
echarts_src = sys.argv[3] if len(sys.argv) > 3 else 'echarts.min.js'
rnd = random.Random(42)
FONT = os.environ.get('REPORT_FONT', '"IPAexGothic", "Noto Sans CJK JP", "Hiragino Kaku Gothic ProN", sans-serif')
months = [f'{m}月' for m in range(1, 13)]
stores = ['東京本店', '大阪支店', '名古屋支店', '福岡支店', '札幌支店']

charts = [
    (700, 280, {'title': {'text': '月別売上（万円）'}, 'legend': {'top': 0, 'right': 0},
                'xAxis': {'type': 'category', 'data': months}, 'yAxis': {'type': 'value'},
                'series': [{'name': '2026年', 'type': 'bar', 'data': [rnd.randint(80, 220) for _ in months],
                            'label': {'show': True, 'position': 'top'}},
                           {'name': '2025年', 'type': 'bar', 'data': [rnd.randint(80, 220) for _ in months]}]}),
    (340, 260, {'title': {'text': '店舗別構成比'},
                'series': [{'type': 'pie', 'radius': ['28%', '50%'], 'center': ['50%', '58%'],
                            'label': {'formatter': '{b}\n{d}%', 'overflow': 'none'},
                            'data': [{'name': s, 'value': rnd.randint(10, 60)} for s in stores]}]}),
    (340, 260, {'title': {'text': '客数の推移'}, 'xAxis': {'type': 'category', 'data': months},
                'yAxis': {}, 'series': [{'type': 'line', 'smooth': True, 'areaStyle': {},
                                         'data': [rnd.randint(300, 900) for _ in months]}]}),
    (700, 240, {'title': {'text': '店舗別 前年比（%）'}, 'grid': {'left': 90},
                'xAxis': {'type': 'value'}, 'yAxis': {'type': 'category', 'data': stores},
                'series': [{'type': 'bar', 'data': [rnd.randint(85, 130) for _ in stores],
                            'label': {'show': True, 'position': 'right'}}]}),
]


def chart_html(i, w, h, opt):
    if mode == 'fuwafuwapdf':
        return (f'<script type="application/x-echarts" data-width="{w}" data-height="{h}">'
                f'{json.dumps(opt, ensure_ascii=False)}</script>')
    return (f'<div id="c{i}" style="width:{w}px;height:{h}px"></div><script>'
            f'echarts.init(document.getElementById("c{i}"),null,{{renderer:"svg"}})'
            f'.setOption(Object.assign({{animation:false}},{json.dumps(opt, ensure_ascii=False)}));</script>')


head_js = '' if mode == 'fuwafuwapdf' else f'<script src="{echarts_src}"></script>'
out = [f'''<!DOCTYPE html><html lang="ja"><head><meta charset="utf-8"><title>月次売上レポート</title>{head_js}
<style>
@page {{ size: A4; margin: 12mm; @bottom-center {{ content: counter(page) " / " counter(pages); font-size: 8pt; font-family: {FONT}; }} }}
body {{ font-family: {FONT}; font-size: 9pt; }}
h1 {{ color: #1f4e79; border-left: 6px solid #1f4e79; padding-left: 8px; }}
.kpis {{ display: flex; gap: 4mm; margin: 4mm 0; }}
.kpi {{ flex: 1; border: 1px solid #cdd; border-radius: 2mm; padding: 3mm; }}
.kpi b {{ display: block; font-size: 16pt; color: #1f4e79; }}
.row {{ display: flex; gap: 4mm; }}
table {{ width: 100%; border-collapse: collapse; }}
thead {{ display: table-header-group; }}
tr {{ page-break-inside: avoid; }}
th {{ background: #1f4e79; color: #fff; font-weight: normal; padding: 1.5mm; }}
td {{ border-bottom: 1px solid #dde; padding: 1.2mm 1.5mm; }}
td.n {{ text-align: right; }}
tr:nth-child(even) td {{ background: #f6f8fa; }}
</style></head><body>
<h1>月次売上レポート 2026年</h1>
<div class="kpis"><div class="kpi">売上合計<b>¥18,420万</b></div><div class="kpi">前年比<b>108.4%</b></div>
<div class="kpi">客数<b>7,412人</b></div><div class="kpi">客単価<b>¥24,850</b></div></div>
{chart_html(0, *charts[0])}
<div class="row">{chart_html(1, *charts[1])}{chart_html(2, *charts[2])}</div>
{chart_html(3, *charts[3])}
<h2 style="page-break-before: always">明細</h2>
<table><thead><tr><th>No</th><th>日付</th><th>店舗</th><th>商品</th><th>数量</th><th>単価</th><th>金額</th></tr></thead><tbody>''']
for i in range(1, rows + 1):
    q, p = rnd.randint(1, 20), rnd.randint(5, 300) * 100
    out.append(f'<tr><td class="n">{i}</td><td>2026-{rnd.randint(1,12):02d}-{rnd.randint(1,28):02d}</td>'
               f'<td>{rnd.choice(stores)}</td><td>サンプル商品{rnd.randint(1,500):03d}</td>'
               f'<td class="n">{q}</td><td class="n">{p:,}</td><td class="n">{q*p:,}</td></tr>')
out.append('</tbody></table></body></html>')
print('\n'.join(out))

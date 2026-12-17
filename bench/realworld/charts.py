"""いろいろな種類の ECharts を 1 種類 1 ファイルで書き出す（fuwafuwapdf の書き方）。

    python make_charts.py OUTDIR

出力：OUTDIR/src/<name>.html（x-echarts の原稿）と OUTDIR/<name>.html（Node で SVG にした後）。
後者を Chromium と fuwafuwapdf に渡し、「同じ SVG をどう描くか」を比べる。
"""
import json
import random
import sys
from pathlib import Path

from fuwafuwapdf.charts import render_charts

out = Path(sys.argv[1])
(out / 'src').mkdir(parents=True, exist_ok=True)
rnd = random.Random(7)
M = [f'{m}月' for m in range(1, 13)]
S = ['東京本店', '大阪支店', '名古屋支店', '福岡支店', '札幌支店']
r = lambda a, b, n=12: [rnd.randint(a, b) for _ in range(n)]  # noqa: E731
CHARTS = {
    'bar-stacked': {'title': {'text': '積み上げ棒'}, 'legend': {'bottom': 0}, 'tooltip': {},
                    'xAxis': {'type': 'category', 'data': M}, 'yAxis': {'type': 'value'},
                    'series': [{'name': s, 'type': 'bar', 'stack': 'a', 'data': r(10, 60)} for s in S[:3]]},
    'bar-label-halo': {'title': {'text': 'ラベル付き横棒', 'subtext': '単位：万円'}, 'grid': {'left': 90},
                       'xAxis': {'type': 'value'}, 'yAxis': {'type': 'category', 'data': S},
                       'series': [{'type': 'bar', 'data': r(50, 200, 5), 'itemStyle': {'borderRadius': [0, 6, 6, 0]},
                                   'label': {'show': True, 'position': 'insideRight', 'textBorderColor': '#fff', 'textBorderWidth': 2}}]},
    'line-multi-markline': {'title': {'text': '折れ線と平均線'}, 'legend': {'top': 24},
                            'xAxis': {'type': 'category', 'data': M, 'boundaryGap': False}, 'yAxis': {'type': 'value', 'name': '件数'},
                            'series': [{'name': s, 'type': 'line', 'data': r(100, 400), 'symbol': 'circle',
                                        'markLine': {'data': [{'type': 'average', 'name': '平均'}]},
                                        'lineStyle': {'type': ['solid', 'dashed', 'dotted'][i]}} for i, s in enumerate(S[:3])]},
    'area-gradient': {'title': {'text': '面グラフ（グラデーション）'}, 'xAxis': {'type': 'category', 'data': M}, 'yAxis': {},
                      'series': [{'type': 'line', 'smooth': True, 'data': r(200, 900),
                                  'areaStyle': {'color': {'type': 'linear', 'x': 0, 'y': 0, 'x2': 0, 'y2': 1,
                                                          'colorStops': [{'offset': 0, 'color': 'rgba(31,78,121,0.8)'},
                                                                         {'offset': 1, 'color': 'rgba(31,78,121,0.05)'}]}}}]},
    'pie-labels': {'title': {'text': '円グラフ', 'left': 'center'}, 'legend': {'orient': 'vertical', 'left': 0, 'top': 30},
                   'series': [{'type': 'pie', 'radius': '60%', 'center': ['58%', '55%'], 'label': {'formatter': '{b}: {d}%'},
                               'data': [{'name': s, 'value': v} for s, v in zip(S, r(10, 60, 5))]}]},
    'donut-rose': {'title': {'text': 'ローズ型'},
                   'series': [{'type': 'pie', 'roseType': 'area', 'radius': ['20%', '70%'], 'itemStyle': {'borderRadius': 6},
                               'data': [{'name': s, 'value': v} for s, v in zip(S, r(10, 60, 5))]}]},
    'scatter': {'title': {'text': '散布図'}, 'xAxis': {'name': '客単価'}, 'yAxis': {'name': '来店数'},
                'series': [{'type': 'scatter', 'symbolSize': 10, 'data': [[rnd.uniform(1, 9), rnd.uniform(10, 90)] for _ in range(60)]},
                           {'type': 'scatter', 'symbol': 'triangle', 'symbolSize': 12, 'itemStyle': {'opacity': 0.6},
                            'data': [[rnd.uniform(3, 12), rnd.uniform(30, 120)] for _ in range(40)]}]},
    'radar': {'title': {'text': 'レーダー'}, 'legend': {'bottom': 0},
              'radar': {'indicator': [{'name': n, 'max': 100} for n in ['品質', '価格', '納期', '対応', '提案', '保守']]},
              'series': [{'type': 'radar', 'areaStyle': {'opacity': 0.2},
                          'data': [{'name': 'A社', 'value': r(40, 95, 6)}, {'name': 'B社', 'value': r(40, 95, 6)}]}]},
    'heatmap': {'title': {'text': 'ヒートマップ'}, 'grid': {'top': 50, 'bottom': 70},
                'xAxis': {'type': 'category', 'data': M}, 'yAxis': {'type': 'category', 'data': S},
                'visualMap': {'min': 0, 'max': 100, 'orient': 'horizontal', 'left': 'center', 'bottom': 5},
                'series': [{'type': 'heatmap', 'label': {'show': True},
                            'data': [[x, y, rnd.randint(0, 100)] for x in range(12) for y in range(5)]}]},
    'gauge': {'series': [{'type': 'gauge', 'progress': {'show': True}, 'detail': {'formatter': '{value}%'},
                          'data': [{'value': 72, 'name': '達成率'}]}]},
    'funnel': {'title': {'text': 'ファネル'}, 'series': [{'type': 'funnel', 'left': '10%', 'width': '80%', 'label': {'position': 'inside'},
                                                      'data': [{'name': n, 'value': v} for n, v in
                                                               zip(['表示', 'クリック', '問い合わせ', '見積', '受注'], [100, 70, 45, 25, 10])]}]},
    'treemap': {'title': {'text': 'ツリーマップ'},
                'series': [{'type': 'treemap', 'breadcrumb': {'show': False}, 'roam': False,
                            'data': [{'name': s, 'value': v, 'children': [{'name': f'{s}{k}', 'value': rnd.randint(3, 20)} for k in 'ABC']}
                                     for s, v in zip(S, r(20, 60, 5))]}]},
    'candlestick': {'title': {'text': 'ローソク足'}, 'xAxis': {'type': 'category', 'data': [f'12/{d}' for d in range(1, 21)]},
                    'yAxis': {'scale': True},
                    'series': [{'type': 'candlestick', 'data': [sorted(r(100, 200, 4))[::rnd.choice([1, -1])] for _ in range(20)]}]},
    'mixed-dual-axis': {'title': {'text': '棒＋折れ線（2軸）'}, 'legend': {'top': 24}, 'xAxis': {'type': 'category', 'data': M},
                        'yAxis': [{'type': 'value', 'name': '売上'}, {'type': 'value', 'name': '前年比', 'axisLabel': {'formatter': '{value}%'}}],
                        'series': [{'name': '売上', 'type': 'bar', 'data': r(80, 220)},
                                   {'name': '前年比', 'type': 'line', 'yAxisIndex': 1, 'data': r(85, 130),
                                    'label': {'show': True, 'formatter': '{c}%'}}]},
    'sankey': {'title': {'text': 'サンキー'},
               'series': [{'type': 'sankey', 'data': [{'name': n} for n in ['広告', '検索', '紹介', 'サイト', '資料請求', '受注', '離脱']],
                           'links': [{'source': a, 'target': b, 'value': v} for a, b, v in
                                     [('広告', 'サイト', 40), ('検索', 'サイト', 60), ('紹介', '資料請求', 15), ('サイト', '資料請求', 35),
                                      ('サイト', '離脱', 65), ('資料請求', '受注', 20), ('資料請求', '離脱', 30)]]}]},
    'boxplot': {'title': {'text': '箱ひげ'}, 'xAxis': {'type': 'category', 'data': S}, 'yAxis': {},
                'series': [{'type': 'boxplot', 'data': [sorted(r(10, 100, 5)) for _ in S]}]},
}
PAGE = ('<!DOCTYPE html><html lang="ja"><head><meta charset="utf-8"><title>%s</title><style>'
        '@page{size:180mm 110mm;margin:6mm} body{margin:0;font-family:"IPAexGothic",sans-serif}'
        '</style></head><body>%s</body></html>')
for name, opt in CHARTS.items():
    src = PAGE % (name, f'<script type="application/x-echarts" data-width="620" data-height="340">'
                        f'{json.dumps(opt, ensure_ascii=False)}</script>')
    (out / 'src' / f'{name}.html').write_text(src)
    (out / f'{name}.html').write_text(render_charts(src, '"IPAexGothic", sans-serif'))
print(len(CHARTS), 'charts')

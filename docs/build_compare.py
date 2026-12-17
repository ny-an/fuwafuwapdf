"""Build docs/compare.html (side-by-side images against Chromium).

    python docs/build_compare.py OUTDIR > docs/compare.html

OUTDIR is what bench/compare_page.sh renders into:
  OUTDIR/before/lcmp, OUTDIR/after/lcmp   layout cases without / with the patches
  OUTDIR/rw/rw/{tpl,charts}-cmp           business templates and chart types
The PDFs there are rasterized again with pdfium (as in Chrome): poppler, which
the bench uses, does not draw WeasyPrint's gradients. Images go to
docs/compare/ as WebP.
"""
import html
import json
import re
import sys
from pathlib import Path

import pypdfium2
from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent.parent
OUT = Path(sys.argv[1])
IMG = ROOT / 'docs' / 'compare'
IMG.mkdir(exist_ok=True)
NAME = 'fuwafuwapdf'
MATCH = 0.03
MAX_PAGES = 3


def raster(pdf):
    """All pages (up to MAX_PAGES) stacked vertically, at 96 dpi."""
    doc = pypdfium2.PdfDocument(str(pdf))
    pages = [doc[i].render(scale=96 / 72).to_pil().convert('RGB') for i in range(min(len(doc), MAX_PAGES))]
    sheet = Image.new('RGB', (max(p.width for p in pages), sum(p.height for p in pages) + 6 * (len(pages) - 1)),
                      '#c8d0d8')
    y = 0
    for p in pages:
        sheet.paste(p, (0, y))
        y += p.height + 6
    return sheet, len(doc)


def score(a, b):
    size = (max(a.width, b.width), max(a.height, b.height))
    a2, b2 = Image.new('RGB', size, 'white'), Image.new('RGB', size, 'white')
    a2.paste(a, (0, 0))
    b2.paste(b, (0, 0))
    diff = ImageChops.difference(a2, b2).convert('L').point(lambda v: 255 if v > 40 else 0)
    return diff.histogram()[255] / (size[0] * size[1])


def save(img, name, width):
    if img.width > width:
        img = img.resize((width, round(img.height * width / img.width)), Image.LANCZOS)
    path = IMG / f'{name}.webp'
    img.save(path, 'WEBP', quality=78, method=6)
    return f'compare/{name}.webp'


def figure(src, label, pages=1):
    more = f'（全 {pages} ページ中 {MAX_PAGES} ページ）' if pages > MAX_PAGES else ''
    return (f'<figure><figcaption>{label}{more}</figcaption>'
            f'<a href="{src}"><img src="{src}" loading="lazy" alt="{html.escape(label)}"></a></figure>')


def badge(v):
    return (f'<span class="b ok">一致 {v * 100:.1f}%</span>' if v < MATCH
            else f'<span class="b ng">差 {v * 100:.1f}%</span>')


# ---- 1. Grid / Flexbox cases --------------------------------------------
src = (ROOT / 'bench' / 'layout' / 'cases.py').read_text()
CSS = {m.group(1): m.group(2) for m in re.finditer(r"^    '([a-z-]+)': \(['\"](.*?)['\"],", src, re.M)}
CSS['inline-grid'] = 'display:inline-grid;grid-template-columns:80px 80px;gap:6px（後ろに inline-block の箱）'
groups, n_before, n_after = {'fixed': [], 'left': [], 'same': []}, 0, 0
cases = sorted(p.name[:-len('-fuwafuwapdf.pdf')] for p in (OUT / 'after' / 'lcmp').glob('*-fuwafuwapdf.pdf'))
for name in cases:
    before, _ = raster(OUT / 'before' / 'lcmp' / f'{name}-fuwafuwapdf.pdf')
    after, _ = raster(OUT / 'after' / 'lcmp' / f'{name}-fuwafuwapdf.pdf')
    chrome, _ = raster(OUT / 'after' / 'lcmp' / f'{name}-chromium.pdf')
    sb, sa = score(before, chrome), score(after, chrome)
    n_before += sb < MATCH
    n_after += sa < MATCH
    changed = abs(sb - sa) > 0.001
    figs = ''.join([
        figure(save(before, f'layout-{name}-weasyprint', 640), '素の WeasyPrint') if changed else '',
        figure(save(after, f'layout-{name}-fuwafuwapdf', 640), NAME),
        figure(save(chrome, f'layout-{name}-chromium', 640), 'Chromium'),
    ])
    note = f'素の WeasyPrint {badge(sb)} → ' if changed else ''
    group = 'fixed' if changed and sa < sb else 'left' if sa >= MATCH else 'same'
    groups[group].append(
        f'<div class="case{" fixed" if changed else ""}"><h3>{name}</h3>'
        f'<p class="css"><code>{html.escape(CSS.get(name, ""))}</code></p>'
        f'<p>{note}{NAME} {badge(sa)}</p><div class="figs{"" if changed else " two"}">{figs}</div></div>')

# ---- 2. Business templates ----------------------------------------------
tsrc = (ROOT / 'bench' / 'realworld' / 'templates.py').read_text()
DESC = {}
for m in re.finditer(r'^# ([0-9/]+)\. (.*)$', tsrc, re.M):
    for num in m.group(1).split('/'):
        DESC[int(num)] = m.group(2)


def realworld(kind, width, title_of):
    rows = []
    d = OUT / 'rw' / 'rw' / f'{kind}-cmp'
    for pdf in sorted(d.glob('*-fuwafuwapdf.pdf')):
        name = pdf.name[:-len('-fuwafuwapdf.pdf')]
        ours, pages = raster(pdf)
        chrome, cpages = raster(d / f'{name}-chromium.pdf')
        s = score(ours, chrome)
        page_note = '' if pages == cpages else f'（ページ数 {NAME} {pages}・Chromium {cpages}）'
        figs = (figure(save(ours, f'{kind}-{name}-fuwafuwapdf', width), NAME, pages)
                + figure(save(chrome, f'{kind}-{name}-chromium', width), 'Chromium', cpages))
        rows.append(f'<div class="case"><h3>{html.escape(title_of(name))}</h3>'
                    f'<p>画素の差 {s * 100:.1f}%{page_note}</p><div class="figs two">{figs}</div></div>')
    return rows


def template_title(name):
    num = int(re.match(r't(\d+)', name).group(1))
    return f'{num}. {DESC.get(num, name)}'


csrc = (ROOT / 'bench' / 'realworld' / 'charts.py').read_text()
CHART_TITLE = dict(re.findall(r"^    '([a-z-]+)': \{'title': \{'text': '([^']+)'", csrc, re.M))
tpl_rows = realworld('tpl', 760, template_title)
chart_rows = realworld('charts', 640, lambda n: f'{CHART_TITLE.get(n, n)}（{n}）')

print(f'''<!DOCTYPE html>
<html lang="ja"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<link rel="icon" href="icon.svg" type="image/svg+xml">
<title>{NAME} と Chromium の見比べ</title>
<style>
  :root {{ --ink:#1d2731; --sub:#5b6b7a; --line:#e3e8ee; --accent:#2a9d8f; --bg:#f7f9fb; }}
  * {{ box-sizing:border-box; }}
  body {{ margin:0; font-family:"Hiragino Sans","Noto Sans JP","Yu Gothic",sans-serif; color:var(--ink); line-height:1.7; }}
  .wrap {{ max-width:1100px; margin:0 auto; padding:0 24px; }}
  header {{ background:linear-gradient(135deg,#16324f,#2a9d8f); color:#fff; padding:36px 0 32px; }}
  header a {{ color:#fff; }}
  header h1 {{ margin:6px 0 8px; font-size:30px; }}
  nav a {{ display:inline-block; background:#fff; color:#16324f; border-radius:6px; padding:4px 12px; margin:8px 8px 0 0;
           font-weight:700; font-size:14px; text-decoration:none; }}
  section {{ padding:36px 0; border-bottom:1px solid var(--line); }}
  h2 {{ font-size:24px; margin:0 0 12px; }}
  .note {{ color:var(--sub); font-size:14px; }}
  .case {{ border:1px solid var(--line); border-radius:10px; padding:14px 16px; margin:14px 0; }}
  .case.fixed {{ border-left:4px solid var(--accent); }}
  .case h3 {{ margin:0 0 4px; font-size:17px; }}
  .case p {{ margin:2px 0 8px; font-size:14px; }}
  .css code {{ font-family:ui-monospace,Menlo,Consolas,monospace; font-size:12.5px; color:var(--sub); word-break:break-all; }}
  .figs {{ display:grid; grid-template-columns:repeat(3,1fr); gap:12px; }}
  .figs.two {{ grid-template-columns:repeat(2,1fr); }}
  figure {{ margin:0; }}
  figcaption {{ font-size:13px; font-weight:700; color:var(--sub); }}
  figure img {{ width:100%; height:auto; border:1px solid var(--line); background:#fff; }}
  h3.g {{ font-size:19px; margin:28px 0 4px; }}
  details summary {{ cursor:pointer; font-weight:700; margin:28px 0 8px; font-size:17px; color:var(--accent); }}
  .b {{ display:inline-block; border-radius:999px; padding:0 10px; font-size:13px; font-weight:700; }}
  .b.ok {{ background:#eaf6f4; color:#1b7f5f; }} .b.ng {{ background:#fdf1ef; color:#c53030; }}
  @media (max-width:720px) {{ .figs, .figs.two {{ grid-template-columns:1fr; }} }}
</style></head><body>
<header><div class="wrap">
  <a href="index.html">← {NAME} の説明に戻る</a>
  <h1>{NAME} と Chromium の見比べ</h1>
  <p>同じ HTML を {NAME} とヘッドレス Chromium で PDF にし、並べた画像です。</p>
  <nav><a href="#layout">Grid・Flexbox {len(cases)} 例</a><a href="#tpl">帳票 {len(tpl_rows)} 種類</a><a href="#charts">グラフ {len(chart_rows)} 種類</a></nav>
</div></header>
<main class="wrap">
<section>
  <p class="note">画像は PDF を 96 dpi の画像にしたものです（Chrome と同じ pdfium で描画）。「画素の差」は、両方の画像で色が大きく違う画素の割合です。
  レイアウトの例は文字を使わない箱だけなので、差は並び方の違いを表します。3% 未満を「一致」としています。
  帳票とグラフは文字が多く、フォントの字幅や文字の描き方の違いでも画素がずれるため、数字より画像で見比べてください。
  画像を押すと大きく表示します。作り直しは <code>sh bench/compare_page.sh</code>（Docker）です。</p>
</section>
<section id="layout">
  <h2>Grid・Flexbox {len(cases)} 例</h2>
  <p>Chromium と一致：素の WeasyPrint {n_before} 例 → {NAME} {n_after} 例。{NAME} の補正で変わった例は、素の WeasyPrint・{NAME}・Chromium の 3 枚を並べています。</p>
  <h3 class="g">補正で直った例（{len(groups['fixed'])} 例）</h3>
  {''.join(groups['fixed'])}
  <h3 class="g">差が残る例（{len(groups['left'])} 例）</h3>
  {''.join(groups['left'])}
  <details><summary>最初から一致していた例（{len(groups['same'])} 例）を開く</summary>
  {''.join(groups['same'])}
  </details>
</section>
<section id="tpl">
  <h2>実務に近い帳票 {len(tpl_rows)} 種類</h2>
  <p class="note">入れ子の表・float・絶対配置・フォーム部品・長い表など、wkhtmltopdf 時代のテンプレートによくある書き方を集めたものです（<code>bench/realworld/templates.py</code>）。
  フォントは IPAex ゴシックです。4・5 番（Bootstrap 3・5）は CSS ファイルを同梱していないので外しています。</p>
  {''.join(tpl_rows)}
</section>
<section id="charts">
  <h2>グラフ {len(chart_rows)} 種類</h2>
  <p class="note">ECharts の設定をサーバー側で SVG にして埋め込んだものです。どちらも同じ SVG を描いています（<code>bench/realworld/charts.py</code>）。</p>
  {''.join(chart_rows)}
</section>
</main></body></html>''')
print(f'layout match: before {n_before}, after {n_after} / {len(cases)}', file=sys.stderr)

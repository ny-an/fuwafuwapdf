"""Build docs/legacy.html: the same explainer page in a 2000s homepage style.

    python docs/build_legacy.py   (run after docs/build.py)

It restyles docs/index.html instead of keeping a second template, so the text
and the numbers always match the main page.
"""
from pathlib import Path

DOCS = Path(__file__).parent
page = (DOCS / 'index.html').read_text()

LEGACY_CSS = '''
/* ---- legacy look (overrides the main page styles) ---- */
body { background:#d8dfe8 url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='8' height='8'%3E%3Crect width='8' height='8' fill='%23d8dfe8'/%3E%3Crect width='4' height='4' fill='%23ced6e1'/%3E%3Crect x='4' y='4' width='4' height='4' fill='%23ced6e1'/%3E%3C/svg%3E");
  font-family:"MS PGothic","ＭＳ Ｐゴシック","Osaka",sans-serif; font-size:13px; line-height:1.6; color:#000; }
.wrap { max-width:760px; padding:0 12px; }
body > header, body > section, body > footer, body > .marquee { max-width:784px; margin:0 auto; background:#fff;
  border-left:2px solid #6b7f99; border-right:2px solid #6b7f99; }
a { color:#0000ee; } a:visited { color:#551a8b; }
header { background:linear-gradient(#ffffff,#dbe6f5) !important; color:#000 !important; padding:14px 0 10px !important;
  border-top:2px solid #6b7f99; border-bottom:3px double #6b7f99; }
header .brand { color:#003399; font-size:26px !important; font-family:"Times New Roman",serif; font-style:italic; margin:0 0 6px !important; }
header .brand span { color:#cc0000; border:1px solid #cc0000 !important; font-style:normal; font-family:inherit; }
header .brand span::after { content:" NEW!"; font-weight:700; }
header h1 { font-size:22px !important; color:#003399; text-shadow:1px 1px 0 #bcc9dc; margin:4px 0 !important; }
header h1::before { content:"★"; color:#ff9900; margin-right:4px; }
header p.lead { font-size:13px !important; opacity:1 !important; margin:6px 0 10px !important; }
header .cta a { background:linear-gradient(#ffffff,#c8d3e3) !important; color:#000 !important; border:2px outset #e3e9f2 !important;
  border-radius:0 !important; padding:3px 12px !important; font-size:12px !important; font-weight:400 !important; }
header .cta a:active { border-style:inset !important; }
header .cta a.main { color:#cc0000 !important; font-weight:700 !important; }
.marquee { overflow:hidden; background:#000080 !important; color:#ffff00; font-size:12px; padding:3px 0; border-bottom:1px solid #6b7f99; }
.marquee span { display:inline-block; white-space:nowrap; padding-left:100%; animation:mq 22s linear infinite; }
@keyframes mq { to { transform:translateX(-100%); } }
section { padding:14px 0 !important; border-bottom:1px dashed #9aa9bd !important; }
h2 { font-size:15px !important; color:#fff; background:linear-gradient(90deg,#003399,#6699cc); padding:3px 8px;
  margin:0 0 10px !important; border-left:6px solid #ff9900; }
h2::before { content:"■ "; }
h3 { font-size:13px !important; color:#003399; border-bottom:1px dotted #003399; margin:14px 0 6px !important; }
h3::before { content:"◆"; color:#ff9900; margin-right:3px; }
.card3 h3::before, .mem h2::before, .cols h3::before { content:none; }
.mem, .card3, .kpi, .step, .ok, .ng { border-radius:0 !important; border:2px ridge #c4cfdf !important; background:#f5f8fc !important; box-shadow:none !important; }
.mem h2 { background:none !important; color:#003399 !important; border:0 !important; padding:0 !important; font-size:14px !important; }
.bar i { border-radius:0 !important; background:repeating-linear-gradient(45deg,#999,#999 3px,#bbb 3px,#bbb 6px) !important; }
.bar.me i { background:repeating-linear-gradient(45deg,#cc0000,#cc0000 3px,#ff6666 3px,#ff6666 6px) !important; }
.card3 { border-top:2px ridge #c4cfdf !important; }
.fig { background:#fff !important; }
.card3 h3 { border:0 !important; color:#cc0000 !important; text-decoration:underline; }
pre { background:#000 !important; color:#00ff00 !important; border-radius:0 !important; font-size:12px !important; border:2px inset #888; }
p code, li code, td code { background:#ffffcc !important; border-radius:0 !important; border:1px solid #cccc99; }
table { font-size:12px !important; border:2px outset #c4cfdf; }
th, td { border:1px solid #9aa9bd !important; padding:3px 6px !important; }
thead th { background:#336699 !important; }
tbody tr:nth-child(even) td { background:#eef3fa !important; }
tr.me td { background:#ffffcc !important; }
.note, .fitnote { font-size:11px !important; color:#555 !important; }
.ok { background:#f0fff0 !important; } .ng { background:#fff0f0 !important; }
.sample img { border:3px double #6b7f99 !important; box-shadow:none !important; }
footer { text-align:center; font-size:11px !important; border-top:3px double #6b7f99; border-bottom:2px solid #6b7f99; padding:12px 0 16px !important; }
footer::before { content:"Copyright (C) 2026 fuwafuwapdf contributors. All Rights Reserved."; display:block; font-family:"Times New Roman",serif; }
.card3 h3 { margin:10px 12px 6px !important; font-size:13px !important; }
.card3 p { font-size:12px !important; margin:0 12px 6px !important; }
.fig.diff { font-size:11px !important; }
footer .legacy-nav { display:block; margin-top:8px; }
'''

MARQUEE = ('<div class="marquee"><span>【お知らせ】fuwafuwapdf 試作版 v0.1 を公開しました。'
           'snappy の binary を書き換えるだけで試せます。ご意見・ご感想は GitHub の Issue までお寄せください。</span></div>\n')

page = page.replace('</style>', LEGACY_CSS + '</style>', 1)
page = page.replace('</header>\n', '</header>\n' + MARQUEE, 1)
page = page.replace('</footer>', '<span class="legacy-nav">[ <a href="index.html">今の見た目のページ</a> ｜ '
                    '<a href="compare.html">Chromium との見比べ</a> ｜ <a href="#">ページの先頭へ</a> ]</span></footer>', 1)
page = page.replace('<title>', '<title>【レガシー風】', 1)
(DOCS / 'legacy.html').write_text(page)

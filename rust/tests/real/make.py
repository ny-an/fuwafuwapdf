"""Write the real-world test documents of this folder.

    python3 make.py

Each case is what a Laravel app might send through snappy: an HTML page
and the wkhtmltopdf options for it (cases.tsv). They are compared with the
official wkhtmltopdf 0.12.6.1 by compare.sh.
"""
import os
import random

HERE = os.path.dirname(os.path.abspath(__file__))
rnd = random.Random(7)
JP = '"IPAexGothic", "IPAGothic", sans-serif'
# The comparison image has no Mincho. With none of the families it names,
# wkhtmltopdf takes the font its fontconfig matches (here DejaVu Sans for
# Latin, IPAGothic for kana and kanji) and fuwafuwapdf its own generic serif:
# a difference of the fonts installed, not of the layout. The Gothic before
# `serif` keeps the comparison on the layout.
MINCHO = '"IPAexMincho", "IPAMincho", "IPAexGothic", serif'
items = ['Webサイト保守（月額）', 'サーバー利用料', 'ドメイン更新（.jp）', 'SSL証明書',
         '機能追加：帳票出力', '打ち合わせ（2時間）', 'デザイン修正', 'データ移行作業',
         'API連携開発', 'テスト・検証', '操作説明会', '出張交通費']
cases = []


def write(name, html, opts=''):
    with open(os.path.join(HERE, f'{name}.html'), 'w', encoding='utf-8') as f:
        f.write(html)
    cases.append((name, opts))


def yen(n):
    return f'{n:,}'


# r01 請求書: Bootstrap 3 風の float グリッド、小計・税・合計、振込先。
rows = [(items[i], rnd.randint(1, 5), rnd.choice([5000, 12000, 30000, 48000, 150000]))
        for i in range(8)]
sub = sum(q * p for _, q, p in rows)
tax = sub // 10
trs = ''.join(f'<tr><td>{i + 1}</td><td>{n}</td><td class="text-right">{q}</td>'
              f'<td class="text-right">{yen(p)}</td><td class="text-right">{yen(q * p)}</td></tr>'
              for i, (n, q, p) in enumerate(rows))
write('r01-seikyusho', f'''<!DOCTYPE html>
<html lang="ja"><head><meta charset="utf-8"><title>請求書 INV-2026-0042</title>
<style>
* {{ box-sizing: border-box; }}
body {{ font-family: {JP}; font-size: 12px; color: #333; margin: 0; }}
.container {{ width: 100%; padding: 0 15px; }}
.row:after {{ content: ""; display: table; clear: both; }}
.row {{ margin: 0 -15px; }}
.col-xs-6 {{ float: left; width: 50%; padding: 0 15px; }}
.col-xs-12 {{ float: left; width: 100%; padding: 0 15px; }}
.text-right {{ text-align: right; }}
h1 {{ font-size: 28px; letter-spacing: 8px; text-align: center; border-bottom: 3px double #333;
      padding-bottom: 6px; margin: 0 0 20px; }}
.to {{ font-size: 18px; border-bottom: 1px solid #333; padding-bottom: 4px; margin: 10px 0; }}
.total {{ font-size: 20px; border: 2px solid #333; padding: 8px 12px; margin: 14px 0; }}
.total b {{ float: right; }}
.table {{ width: 100%; border-collapse: collapse; margin-top: 10px; }}
.table th {{ background: #f5f5f5; border-bottom: 2px solid #ddd; padding: 6px 8px; text-align: left; }}
.table td {{ border-top: 1px solid #ddd; padding: 6px 8px; }}
.table tfoot td {{ border-top: 2px solid #ddd; }}
.stamp {{ position: relative; }}
.stamp .inkan {{ position: absolute; right: 10px; top: 20px; width: 60px; height: 60px;
      border: 2px solid #c33; border-radius: 50%; color: #c33; text-align: center;
      line-height: 56px; font-weight: bold; }}
.bank {{ border: 1px solid #ccc; padding: 10px; margin-top: 20px; background: #fafafa; }}
.label {{ display: inline-block; padding: 2px 6px; background: #337ab7; color: #fff;
      border-radius: 3px; font-size: 10px; }}
</style></head><body><div class="container">
<h1>請求書</h1>
<div class="row">
 <div class="col-xs-6"><div class="to">株式会社サンプル商事　御中</div>
  <p>下記のとおりご請求申し上げます。</p>
  <div class="total">ご請求金額（税込）<b>¥{yen(sub + tax)}-</b></div>
  <p>お支払期限：2027年1月31日 <span class="label">要確認</span></p></div>
 <div class="col-xs-6 text-right stamp"><p>請求日：2026年12月18日<br>請求番号：INV-2026-0042</p>
  <p><strong>試作システム株式会社</strong><br>〒100-0001 東京都千代田区千代田1-1<br>
  TEL 03-0000-0000 / FAX 03-0000-0001<br>登録番号 T1234567890123</p>
  <div class="inkan">試作</div></div>
</div>
<table class="table"><thead><tr><th style="width:5%">No.</th><th>品目</th>
<th class="text-right" style="width:10%">数量</th><th class="text-right" style="width:15%">単価</th>
<th class="text-right" style="width:18%">金額</th></tr></thead><tbody>{trs}</tbody>
<tfoot><tr><td colspan="3"></td><td>小計</td><td class="text-right">{yen(sub)}</td></tr>
<tr><td colspan="3"></td><td>消費税(10%)</td><td class="text-right">{yen(tax)}</td></tr>
<tr><td colspan="3"></td><td><strong>合計</strong></td><td class="text-right"><strong>{yen(sub + tax)}</strong></td></tr></tfoot></table>
<div class="bank"><strong>お振込先</strong><br>サンプル銀行 本店営業部 普通 1234567 シサクシステム（カ<br>
※振込手数料は貴社にてご負担願います。</div>
</div></body></html>''', '--page-size A4 --margin-top 15mm --margin-bottom 15mm --margin-left 15mm --margin-right 15mm')

# r02 納品書（複数ページ）: thead の繰り返し、行の途中で切らない、フッターにページ番号。
trs = ''.join(f'<tr><td>{i + 1:03d}</td><td>{rnd.choice(items)}</td><td>SKU-{rnd.randint(10000, 99999)}</td>'
              f'<td class="n">{rnd.randint(1, 30)}</td><td class="n">{yen(rnd.randint(1, 90) * 500)}</td>'
              f'<td>{rnd.choice(["", "分納", "返品不可", ""])}</td></tr>' for i in range(90))
write('r02-nouhinsho-long', f'''<!DOCTYPE html>
<html lang="ja"><head><meta charset="utf-8"><title>納品書 DN-8812</title>
<style>
body {{ font-family: {JP}; font-size: 10pt; margin: 0; }}
h1 {{ font-size: 18pt; margin: 0 0 4mm; }}
.head {{ overflow: hidden; margin-bottom: 4mm; }}
.head .l {{ float: left; width: 60%; }} .head .r {{ float: right; width: 38%; text-align: right; }}
table {{ width: 100%; border-collapse: collapse; }}
thead {{ display: table-header-group; }}
tr {{ page-break-inside: avoid; }}
th {{ background: #333; color: #fff; padding: 4px; font-weight: normal; }}
td {{ border-bottom: 1px solid #ccc; padding: 4px; }}
tr:nth-child(even) td {{ background: #f7f7f7; }}
td.n {{ text-align: right; }}
.sign {{ page-break-inside: avoid; margin-top: 8mm; }}
.sign table td {{ border: 1px solid #333; height: 18mm; width: 25mm; text-align: center; vertical-align: top; }}
</style></head><body>
<h1>納品書</h1>
<div class="head"><div class="l">株式会社サンプル商事 物流センター 御中<br>納品日：2026年12月18日</div>
<div class="r">納品書番号 DN-8812<br>試作システム株式会社</div></div>
<table><thead><tr><th>No</th><th>品名</th><th>品番</th><th>数量</th><th>単価</th><th>備考</th></tr></thead>
<tbody>{trs}</tbody></table>
<div class="sign"><table style="width:auto;margin-left:auto"><tr><td>受領印</td><td>検品</td><td>担当</td></tr></table></div>
</body></html>''', '--page-size A4 --margin-top 12mm --margin-bottom 18mm --footer-center "[page] / [topage]" --footer-font-size 8 --footer-spacing 4')

# r03 発注書: HTML 4 の属性だらけの表（border, cellpadding, bgcolor, width, align, valign）。
trs = ''.join(f'<tr><td align="center">{i + 1}</td><td>{items[i]}</td><td align="right">{rnd.randint(1, 9)}</td>'
              f'<td align="center">式</td><td align="right">{yen(rnd.randint(2, 60) * 1000)}</td></tr>'
              for i in range(6))
write('r03-hacchusho-attrs', f'''<!DOCTYPE html PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">
<html><head><meta http-equiv="Content-Type" content="text/html; charset=utf-8"><title>発注書</title>
<style>body {{ font-family: {JP}; font-size: 11pt; }}</style></head><body>
<center><font size="6"><b>発　注　書</b></font></center><br>
<table width="100%" border="0" cellpadding="0" cellspacing="0"><tr>
<td width="55%" valign="top"><font size="4"><u>株式会社サンプル製作所　御中</u></font><br><br>
下記の通り発注いたします。<br><br>
<table border="1" cellpadding="6" cellspacing="0" width="90%"><tr><td bgcolor="#dddddd" width="35%">納期</td><td>2027年1月15日</td></tr>
<tr><td bgcolor="#dddddd">納品場所</td><td>弊社 東京倉庫</td></tr><tr><td bgcolor="#dddddd">支払条件</td><td>月末締め翌月末払い</td></tr></table></td>
<td width="45%" valign="top" align="right">発注日 2026年12月18日<br>発注番号 PO-2026-118<br><br>
試作システム株式会社<br>購買部　山田<br>TEL 03-0000-0000</td></tr></table><br>
<table border="1" cellpadding="5" cellspacing="0" width="100%">
<tr bgcolor="#336699"><th width="6%"><font color="#ffffff">No</font></th><th><font color="#ffffff">品名</font></th>
<th width="10%"><font color="#ffffff">数量</font></th><th width="8%"><font color="#ffffff">単位</font></th><th width="18%"><font color="#ffffff">金額</font></th></tr>
{trs}
<tr><td colspan="4" align="right"><b>合計（税抜）</b></td><td align="right"><b>{yen(123000)}</b></td></tr></table>
<br><table border="1" cellpadding="8" cellspacing="0" width="100%"><tr><td height="80" valign="top">備考：<br>・納品書を同梱してください。<br>・不明点は購買部までご連絡ください。</td></tr></table>
<p align="right"><font size="2" color="#666666">以上</font></p>
</body></html>''', '--page-size A4 --margin-top 20mm --margin-bottom 20mm --margin-left 20mm --margin-right 20mm')

# r04 勤怠表: 横向き A4、31 日の細い列、rowspan/colspan、土日の色。
days = range(1, 32)
head = ''.join(f'<th class="{"we" if d % 7 in (5, 6) else ""}">{d}</th>' for d in days)
body = ''
for name in ['佐藤 一郎', '鈴木 花子', '高橋 健', '田中 美咲', '伊藤 誠', '渡辺 優', '山本 翔', '中村 彩']:
    marks = ''.join(f'<td class="{"we" if d % 7 in (5, 6) else ""}">'
                    f'{"" if d % 7 in (5, 6) else rnd.choice(["○", "○", "○", "有", "遅", "○"])}</td>' for d in days)
    hours = ''.join(f'<td class="{"we" if d % 7 in (5, 6) else ""} h">'
                    f'{"" if d % 7 in (5, 6) else rnd.choice(["8.0", "8.0", "9.5", "7.5", "10.0"])}</td>' for d in days)
    body += (f'<tr><td rowspan="2" class="nm">{name}</td><td class="k">出欠</td>{marks}<td rowspan="2" class="sum">'
             f'{rnd.randint(150, 190)}.0</td></tr><tr><td class="k">時間</td>{hours}</tr>')
write('r04-kintai-landscape', f'''<!DOCTYPE html>
<html lang="ja"><head><meta charset="utf-8"><title>勤怠表 2026年12月</title>
<style>
body {{ font-family: {JP}; font-size: 8pt; margin: 0; }}
h1 {{ font-size: 13pt; margin: 0 0 3mm; }} h1 small {{ font-size: 9pt; color: #666; margin-left: 4mm; }}
table {{ border-collapse: collapse; width: 100%; table-layout: fixed; }}
th, td {{ border: 1px solid #999; text-align: center; padding: 1px 0; }}
th {{ background: #e8eef5; }}
.we {{ background: #fde9e9; }}
.nm {{ width: 22mm; text-align: left; padding-left: 2mm; }} .k {{ width: 9mm; }} .sum {{ width: 12mm; font-weight: bold; }}
.h {{ font-size: 6.5pt; color: #444; }}
.note {{ margin-top: 3mm; font-size: 7.5pt; color: #555; }}
</style></head><body>
<h1>勤怠表 2026年12月<small>開発部 第一課</small></h1>
<table><thead><tr><th class="nm">氏名</th><th class="k">区分</th>{head}<th class="sum">合計</th></tr></thead><tbody>{body}</tbody></table>
<p class="note">○ 出勤　有 有給休暇　遅 遅刻・早退　／　時間は実労働時間（休憩を除く）</p>
</body></html>''', '--page-size A4 --orientation Landscape --margin-top 10mm --margin-bottom 10mm --margin-left 8mm --margin-right 8mm')

# r05 契約書: 明朝、条文（ol と字下げ）、改ページで署名欄、ヘッダー。
arts = ''
for i in range(1, 15):
    paras = ''.join(f'<li>{"甲及び乙は、" if j == 0 else "前項の規定にかかわらず、"}本契約に基づく業務の遂行にあたり、'
                    f'相手方から開示を受けた技術上又は営業上の情報を善良なる管理者の注意をもって管理し、'
                    f'第三者に開示又は漏洩してはならない。ただし、事前に相手方の書面による承諾を得た場合はこの限りでない。</li>'
                    for j in range(rnd.randint(1, 3)))
    arts += f'<h2>第{i}条（{rnd.choice(["目的", "業務内容", "委託料", "秘密保持", "再委託", "検収", "知的財産権", "損害賠償", "契約期間", "解除"])}）</h2><ol>{paras}</ol>'
write('r05-keiyakusho', f'''<!DOCTYPE html>
<html lang="ja"><head><meta charset="utf-8"><title>業務委託契約書</title>
<style>
body {{ font-family: {MINCHO}; font-size: 10.5pt; line-height: 1.8; margin: 0; }}
h1 {{ text-align: center; font-size: 16pt; letter-spacing: 4pt; margin: 0 0 8mm; }}
h2 {{ font-size: 10.5pt; margin: 4mm 0 0; }}
ol {{ margin: 0; padding-left: 2em; }}
p.lead {{ text-indent: 1em; }}
.sig {{ page-break-before: always; }}
.sig table {{ width: 100%; margin-top: 15mm; }}
.sig td {{ width: 50%; vertical-align: top; padding: 4mm; line-height: 2.2; }}
.seal {{ display: inline-block; width: 15mm; height: 15mm; border: 1px solid #999; border-radius: 50%;
        vertical-align: middle; margin-left: 4mm; }}
</style></head><body>
<h1>業務委託契約書</h1>
<p class="lead">株式会社サンプル商事（以下「甲」という。）と試作システム株式会社（以下「乙」という。）は、甲が乙に委託する業務に関し、次のとおり契約（以下「本契約」という。）を締結する。</p>
{arts}
<div class="sig"><p class="lead">本契約締結の証として本書2通を作成し、甲乙記名押印の上、各1通を保有する。</p>
<p style="text-align:right">2026年12月18日</p>
<table><tr><td>甲<br>東京都港区サンプル1-2-3<br>株式会社サンプル商事<br>代表取締役　見本 太郎<span class="seal"></span></td>
<td>乙<br>東京都千代田区千代田1-1<br>試作システム株式会社<br>代表取締役　試作 花子<span class="seal"></span></td></tr></table></div>
</body></html>''', '--page-size A4 --margin-top 25mm --margin-bottom 20mm --margin-left 25mm --margin-right 25mm --header-right "業務委託契約書" --header-font-size 8 --header-line --header-spacing 5 --footer-center "- [page] -" --footer-font-size 8')

# r06 月次レポート（グラフ入り）は bench/make_report.py のものを使う（compare.sh が作る）。

# r07 宛名ラベル: mm 単位の絶対配置、シートごとに改ページ。
labels = ''
for sheet in range(2):
    cells = ''
    for i in range(12):
        x, y = 8 + (i % 2) * 99, 12 + (i // 2) * 45
        n = sheet * 12 + i + 1
        cells += (f'<div class="lb" style="left:{x}mm;top:{y}mm"><div class="zip">〒{100 + n:03d}-{n * 37 % 10000:04d}</div>'
                  f'<div class="ad">東京都千代田区サンプル町{n}-{n % 7 + 1}-{n % 5 + 1}<br>試作ビル{n % 9 + 1}階</div>'
                  f'<div class="nm">見本 {["太郎", "花子", "次郎", "三郎"][n % 4]} 様</div></div>')
    labels += f'<div class="sheet">{cells}</div>'
write('r07-label-absolute', f'''<!DOCTYPE html>
<html lang="ja"><head><meta charset="utf-8"><title>宛名ラベル</title>
<style>
@page {{ size: A4; margin: 0; }}
body {{ font-family: {JP}; margin: 0; }}
.sheet {{ position: relative; width: 210mm; height: 296mm; page-break-after: always; }}
.sheet:last-child {{ page-break-after: auto; }}
.lb {{ position: absolute; width: 95mm; height: 42mm; border: 1px dashed #bbb; padding: 4mm 6mm; box-sizing: border-box; }}
.zip {{ font-size: 10pt; }} .ad {{ font-size: 10pt; margin-top: 2mm; }}
.nm {{ font-size: 15pt; margin-top: 3mm; text-align: center; }}
</style></head><body>{labels}</body></html>''', '--page-size A4 --margin-top 0 --margin-bottom 0 --margin-left 0 --margin-right 0')

# r08 見積書（DOCTYPE なし＝quirks、font タグ、center、表の属性、全角スペース）。
trs = ''.join(f'<tr><td>{items[i]}</td><td align=right>{rnd.randint(1, 4)}</td><td align=right>{yen(rnd.randint(5, 80) * 1000)}</td></tr>'
              for i in range(5))
write('r08-mitsumori-quirks', f'''<html><head><meta charset="utf-8"><title>御見積書</title></head>
<body style="font-family:{JP.replace('"', "'")}">
<center><font size=5>御　見　積　書</font></center>
<p><font size=4>株式会社サンプル　御中</font></p>
<p>平素は格別のお引き立てを賜り、厚く御礼申し上げます。<br>下記の通りお見積り申し上げます。</p>
<table border=1 cellspacing=0 cellpadding=4 width=100%>
<tr bgcolor=#eeeeee><th>項目</th><th width=15%>数量</th><th width=25%>金額</th></tr>
{trs}
<tr><td colspan=2 align=right>合計</td><td align=right><b>¥{yen(456000)}</b></td></tr>
</table>
<p>有効期限：発行日より30日<br>納期：ご発注後 約3週間</p>
<div align=right>試作システム株式会社<br>営業部　試作</div>
</body></html>''', '')

# r09 稟議書: flex と -webkit-box、チェックボックス、角丸、承認欄。
write('r09-ringi-flex', f'''<!DOCTYPE html>
<html lang="ja"><head><meta charset="utf-8"><title>稟議書</title>
<style>
body {{ font-family: {JP}; font-size: 10pt; margin: 0; }}
.top {{ display: -webkit-box; display: flex; -webkit-box-pack: justify; justify-content: space-between; align-items: flex-start; }}
h1 {{ font-size: 20pt; margin: 0; }}
.stamps {{ display: -webkit-box; display: flex; }}
.stamps div {{ width: 18mm; border: 1px solid #333; margin-left: -1px; text-align: center; }}
.stamps div span {{ display: block; border-bottom: 1px solid #333; font-size: 8pt; background: #eee; }}
.stamps div i {{ display: block; height: 16mm; }}
.box {{ border: 1px solid #aaa; border-radius: 4px; padding: 3mm 4mm; margin-top: 4mm; }}
.box h3 {{ margin: 0 0 2mm; font-size: 10pt; color: #1f4e79; }}
dl {{ display: flex; flex-wrap: wrap; margin: 0; }}
dt {{ width: 28%; font-weight: bold; padding: 1.5mm 0; border-bottom: 1px dotted #ccc; }}
dd {{ width: 72%; margin: 0; padding: 1.5mm 0; border-bottom: 1px dotted #ccc; }}
.cb {{ margin-right: 6mm; }}
.cost {{ display: flex; }} .cost div {{ flex: 1; text-align: center; border-right: 1px solid #ddd; }}
.cost div:last-child {{ border-right: 0; }} .cost b {{ display: block; font-size: 14pt; }}
</style></head><body>
<div class="top"><div><h1>稟議書</h1><div>起案日 2026年12月18日　起案者 開発部 試作</div></div>
<div class="stamps"><div><span>社長</span><i></i></div><div><span>部長</span><i></i></div><div><span>課長</span><i></i></div><div><span>起案</span><i></i></div></div></div>
<div class="box"><h3>件名</h3>帳票出力基盤の更新について</div>
<div class="box"><h3>概要</h3><dl><dt>区分</dt><dd><label class="cb"><input type="checkbox" checked> 新規</label>
<label class="cb"><input type="checkbox"> 更新</label><label class="cb"><input type="checkbox"> 廃止</label></dd>
<dt>目的</dt><dd>PDF 出力に使う wkhtmltopdf の後継を導入し、保守が止まった部品をなくす。</dd>
<dt>期間</dt><dd>2027年1月〜2027年3月</dd><dt>関係部署</dt><dd>開発部、情報システム部、経理部</dd></dl></div>
<div class="box"><h3>費用</h3><div class="cost"><div>初期費用<b>¥0</b></div><div>月額<b>¥0</b></div><div>工数<b>12人日</b></div></div></div>
<div class="box"><h3>理由</h3>現行の wkhtmltopdf は 2023 年に開発が終了しており、脆弱性の修正が出ない。互換の後継に切り替え、帳票の見た目を変えずに移行する。</div>
</body></html>''', '--page-size A4 --margin-top 15mm --margin-bottom 15mm --margin-left 15mm --margin-right 15mm')

# r10 英語の請求書: 欧文フォント（Arial/Helvetica 指定）、通貨、ゼブラ表。
trs = ''.join(f'<tr><td>{d}</td><td class="r">{q}</td><td class="r">${p:,.2f}</td><td class="r">${q * p:,.2f}</td></tr>'
              for d, q, p in [('Consulting services', 12, 150.0), ('Hosting (annual)', 1, 1200.0),
                              ('License — Pro plan', 5, 49.0), ('Support hours', 8, 95.5), ('Training workshop', 1, 800.0)])
write('r10-invoice-en', f'''<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>Invoice #1042</title>
<style>
body {{ font-family: Arial, Helvetica, sans-serif; font-size: 11pt; color: #222; margin: 0; }}
.hd {{ overflow: hidden; border-bottom: 4px solid #2a6ebb; padding-bottom: 4mm; }}
.hd h1 {{ float: left; margin: 0; font-size: 26pt; color: #2a6ebb; text-transform: uppercase; letter-spacing: 1px; }}
.hd .meta {{ float: right; text-align: right; line-height: 1.5; }}
.addr {{ overflow: hidden; margin: 6mm 0; }} .addr div {{ float: left; width: 50%; line-height: 1.5; }}
.addr h4 {{ margin: 0 0 1mm; font-size: 9pt; color: #888; text-transform: uppercase; }}
table {{ width: 100%; border-collapse: collapse; }}
th {{ text-align: left; border-bottom: 2px solid #2a6ebb; padding: 6px; font-size: 9pt; text-transform: uppercase; color: #555; }}
td {{ padding: 6px; }} tbody tr:nth-child(odd) td {{ background: #f2f6fb; }}
.r {{ text-align: right; }}
.totals {{ width: 45%; margin-left: auto; margin-top: 4mm; }} .totals td {{ background: none !important; }}
.totals tr.grand td {{ font-size: 14pt; font-weight: bold; border-top: 2px solid #222; }}
.foot {{ margin-top: 12mm; font-size: 9pt; color: #666; border-top: 1px solid #ddd; padding-top: 3mm; }}
</style></head><body>
<div class="hd"><h1>Invoice</h1><div class="meta"><b>#1042</b><br>Date: Dec 18, 2026<br>Due: Jan 17, 2027</div></div>
<div class="addr"><div><h4>From</h4><b>Prototype Systems Inc.</b><br>1-1 Chiyoda, Chiyoda-ku<br>Tokyo 100-0001, Japan</div>
<div><h4>Bill to</h4><b>Example Trading LLC</b><br>500 Market Street, Suite 12<br>San Francisco, CA 94105</div></div>
<table><thead><tr><th>Description</th><th class="r">Qty</th><th class="r">Unit price</th><th class="r">Amount</th></tr></thead><tbody>{trs}</tbody></table>
<table class="totals"><tr><td>Subtotal</td><td class="r">$4,973.00</td></tr><tr><td>Tax (8.625%)</td><td class="r">$428.92</td></tr>
<tr class="grand"><td>Total</td><td class="r">$5,401.92</td></tr></table>
<div class="foot">Payment by wire transfer within 30 days. Please include the invoice number with your payment. Thank you for your business!</div>
</body></html>''', '--page-size Letter --margin-top 0.6in --margin-bottom 0.6in --margin-left 0.6in --margin-right 0.6in')

with open(os.path.join(HERE, 'cases.tsv'), 'w', encoding='utf-8') as f:
    for name, opts in cases:
        f.write(f'{name}\t{opts}\n')

"""実務に近い帳票の例を書き出す（snappy＋Blade で作られがちな書き方を集めたもの）。

    python make_templates.py OUTDIR

入れ子の表・float・絶対配置・Bootstrap 3/5・フォーム部品・長い表・固定ヘッダーなど、
Grid・Flexbox 以外の「昔からの書き方」を中心にしている。
"""
import random
import shutil
import sys
from pathlib import Path

from PIL import Image, ImageDraw

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
rnd = random.Random(3)
FONT = '"IPAexGothic", sans-serif'

# 画像（ロゴ・写真）
logo = Image.new('RGB', (240, 80), '#1f4e79')
d = ImageDraw.Draw(logo)
d.rectangle((8, 8, 72, 72), fill='#f4a261')
d.ellipse((90, 20, 130, 60), fill='#e9c46a')
d.rectangle((150, 30, 230, 50), fill='#ffffff')
logo.save(out / 'logo.png')
for i in range(4):
    ph = Image.new('RGB', (400, 300))
    px = ph.load()
    for y in range(300):
        for x in range(400):
            px[x, y] = ((x * (i + 2)) % 256, (y + 40 * i) % 256, (x + y) // 3 % 256)
    ph.save(out / f'photo{i}.jpg', quality=80)
shutil.copy('/usr/share/fonts/opentype/ipaexfont-gothic/ipaexg.ttf', out / 'myfont.ttf')
STAMP = ('<svg xmlns="http://www.w3.org/2000/svg" width="70" height="70" viewBox="0 0 70 70"><circle cx="35" cy="35" r="32" '
         'fill="none" stroke="#c33" stroke-width="3"/><text x="35" y="42" font-size="18" text-anchor="middle" fill="#c33" '
         'font-family="IPAexGothic">試作</text></svg>')
ITEMS = [('帳票システム保守（12月分）', 1, 300000), ('PDF出力機能 改修', 40, 12000), ('サーバー監視', 1, 50000),
         ('ドメイン更新', 2, 3000), ('打ち合わせ（オンライン）', 6, 20000), ('交通費', 1, 16600)]


def rows(n=None, cls=''):
    its = ITEMS if n is None else [(f'サンプル商品{rnd.randint(1, 500):03d}', rnd.randint(1, 20), rnd.randint(5, 300) * 100) for _ in range(n)]
    return ''.join(f'<tr{cls}><td>{a}</td><td class="r">{q}</td><td class="r">{p:,}</td><td class="r">{q * p:,}</td></tr>' for a, q, p in its)


def page(name, css, body, head=''):
    (out / f'{name}.html').write_text(
        f'<!DOCTYPE html><html lang="ja"><head><meta charset="utf-8"><title>{name}</title>{head}<style>'
        f'@page{{size:A4;margin:12mm}} body{{font-family:{FONT};font-size:10pt;color:#222;margin:0}} .r{{text-align:right}} {css}'
        f'</style></head><body>{body}</body></html>')


# 1. 見積書：入れ子の表だけで組む（昔ながら）
page('t01-mitsumori-table', '''
table{border-collapse:collapse} .outer{width:100%} .outer>tbody>tr>td{vertical-align:top;padding:0}
.items{width:100%;margin-top:14px} .items th{background:#444;color:#fff;border:1px solid #444;padding:5px}
.items td{border:1px solid #999;padding:5px} .box td{border:1px solid #000;padding:4px 10px;font-size:9pt}
h1{text-align:center;font-size:20pt;letter-spacing:12px;border-bottom:3px double #000;padding-bottom:6px}
.total td{border:2px solid #000;padding:8px 14px;font-size:13pt}''', f'''
<h1>御見積書</h1>
<table class="outer"><tr><td width="55%"><p style="font-size:13pt;border-bottom:1px solid #000;display:inline-block;padding-right:40px">
株式会社サンプル商事 御中</p><p>下記のとおりお見積り申し上げます。</p>
<table class="total"><tr><td bgcolor="#eeeeee">御見積金額</td><td><b>¥1,234,200-</b></td></tr></table></td>
<td width="45%" align="right"><table class="box"><tr><td>見積番号</td><td>Q-2026-0123</td></tr><tr><td>発行日</td><td>2026年12月10日</td></tr>
<tr><td>有効期限</td><td>発行より30日</td></tr></table><p align="right">試作株式会社<br>〒100-0000 東京都千代田区サンプル1-2-3<br>TEL 03-0000-0000</p></td></tr></table>
<table class="items"><tr><th width="50%">品名</th><th>数量</th><th>単価</th><th>金額</th></tr>{rows()}
<tr><td colspan="2" rowspan="3" valign="top">備考：納期はご発注後2週間です。</td><td>小計</td><td class="r">1,122,000</td></tr>
<tr><td>消費税(10%)</td><td class="r">112,200</td></tr><tr><td><b>合計</b></td><td class="r"><b>1,234,200</b></td></tr></table>''')

# 2. 納品書：float と clearfix、inline-block、絶対配置の印、画像のロゴ
page('t02-nouhin-float', '''
.clearfix:after{content:"";display:table;clear:both} .left{float:left;width:58%} .right{float:right;width:38%;position:relative}
.stamp{position:absolute;right:4px;top:38px;opacity:.85} .tag{display:inline-block;background:#1f4e79;color:#fff;padding:2px 10px;border-radius:3px;margin-right:4px}
table{width:100%;border-collapse:collapse;margin-top:10px} th{border-top:2px solid #1f4e79;border-bottom:1px solid #1f4e79;padding:6px;text-align:left}
td{border-bottom:1px dotted #888;padding:6px} h1{font-size:18pt;margin:0 0 8px} .note{float:right;width:45%;border:1px solid #999;padding:8px;margin-top:12px;font-size:9pt}
.sig{float:left;width:45%;margin-top:12px} .sig span{display:inline-block;width:60px;height:60px;border:1px solid #666;margin-right:-1px;text-align:center;font-size:8pt}''', f'''
<div class="clearfix"><div class="left"><img src="logo.png" width="120" height="40" alt=""><h1>納品書</h1>
<p><span class="tag">至急</span><span class="tag" style="background:#c33">要冷蔵</span></p><p>株式会社サンプル商事 御中</p></div>
<div class="right"><p>試作株式会社<br>〒100-0000 東京都千代田区サンプル1-2-3<br>登録番号 T0000000000000</p><div class="stamp">{STAMP}</div></div></div>
<table><tr><th>品名</th><th class="r">数量</th><th class="r">単価</th><th class="r">金額</th></tr>{rows()}</table>
<div class="clearfix"><div class="sig"><span>承認</span><span>確認</span><span>担当</span></div>
<div class="note">受領後、内容をご確認ください。<br>不足・破損があれば7日以内にご連絡ください。</div></div>''')

# 3. 領収書：1 ページに控えと本紙、切り取り線、印紙の枠
ry = '''<div class="rc"><div class="inshi">収入<br>印紙</div><h2>領 収 書</h2><p class="to">株式会社サンプル商事 <small>様</small></p>
<p class="amt">金額 <b>¥1,234,200-</b></p><p class="tadashi">但し　システム保守料として<br>上記正に領収いたしました。</p>
<p class="from">2026年12月10日<br>試作株式会社　<u>担当：試作 太郎</u></p></div>'''
page('t03-ryoshu', '''
.rc{position:relative;border:3px double #333;padding:14px 20px;height:95mm;box-sizing:border-box}
.inshi{position:absolute;left:20px;bottom:18px;width:22mm;height:26mm;border:1px dashed #888;text-align:center;line-height:1.6;padding-top:7mm;box-sizing:border-box;color:#888;font-size:9pt}
h2{text-align:center;letter-spacing:.8em;font-size:20pt;margin:0 0 10px} .to{font-size:14pt;border-bottom:1px solid #333;width:60%}
.amt{font-size:16pt;background:#eee;padding:8px 16px;text-align:center;margin:10px 15%} .tadashi{margin-left:20%} .from{text-align:right}
.cut{border-top:1px dashed #666;margin:10mm 0;text-align:center;font-size:8pt;color:#666;line-height:0}.cut span{background:#fff;padding:0 8px}''',
     ry + '<div class="cut"><span>✂ 切り取り線</span></div>' + ry.replace('領 収 書', '領収書（控）'))

# 4/5. Bootstrap 3（float グリッド）と Bootstrap 5（flex グリッド、CSS 変数）
bs_body = f'''<div class="container-fluid"><div class="row"><div class="{{c}}8"><h2>請求書 <small class="text-muted">INV-2026-0123</small></h2>
<address><strong>株式会社サンプル商事</strong><br>〒100-0000 東京都千代田区サンプル1-2-3</address></div>
<div class="{{c}}4 text-right text-end"><p class="lead">2026年12月10日</p><span class="label label-danger badge bg-danger">未払い</span></div></div>
<div class="panel panel-default card"><div class="panel-heading card-header">明細</div>
<table class="table table-striped table-bordered"><thead><tr><th>品名</th><th>数量</th><th>単価</th><th>金額</th></tr></thead><tbody>{rows()}</tbody></table></div>
<div class="row"><div class="{{c}}6"><div class="alert alert-info">お振込先：サンプル銀行 本店営業部 普通 0000000</div></div>
<div class="{{c}}6"><table class="table table-condensed table-sm"><tr><th>小計</th><td class="text-right text-end">¥1,122,000</td></tr>
<tr><th>消費税</th><td class="text-right text-end">¥112,200</td></tr><tr class="info table-info"><th>合計</th><td class="text-right text-end"><b>¥1,234,200</b></td></tr></table></div></div>
<p><button class="btn btn-primary">支払う</button> <button class="btn btn-default btn-secondary">印刷</button></p></div>'''
if (out / 'bootstrap3.min.css').exists():
    page('t04-bootstrap3', f'body{{font-family:{FONT}}}', bs_body.replace('{c}', 'col-xs-'), '<link rel="stylesheet" href="bootstrap3.min.css">')
if (out / 'bootstrap5.min.css').exists():
    page('t05-bootstrap5', f'body{{font-family:{FONT}}}', bs_body.replace('{c}', 'col-'), '<link rel="stylesheet" href="bootstrap5.min.css">')

# 6. 給与明細：細かい表を横に並べる
def kv(title, pairs):
    return (f'<table class="k"><tr><th colspan="{len(pairs)}" class="h">{title}</th></tr><tr>' + ''.join(f'<th>{a}</th>' for a, _ in pairs)
            + '</tr><tr>' + ''.join(f'<td class="r">{b}</td>' for _, b in pairs) + '</tr></table>')
page('t06-kyuyo', '''
table.k{border-collapse:collapse;width:100%;margin-bottom:6px;table-layout:fixed} .k th,.k td{border:1px solid #333;padding:3px 4px;font-size:8pt}
.k th{background:#dfe8f1;font-weight:normal} .k th.h{background:#1f4e79;color:#fff;text-align:left} h1{font-size:14pt;margin:0 0 6px}
.wrap{display:table;width:100%} .col{display:table-cell;vertical-align:top;padding-right:6px} .col:last-child{padding-right:0}''', f'''
<h1>給与明細書　2026年12月分</h1><div class="wrap"><div class="col" style="width:35%">{kv('社員', [('社員番号', '00123'), ('氏名', '試作 太郎')])}</div>
<div class="col">{kv('勤怠', [('出勤', '20日'), ('有休', '1日'), ('残業', '12.5h'), ('深夜', '0h'), ('遅早', '0')])}</div></div>
{kv('支給', [('基本給', '300,000'), ('役職手当', '20,000'), ('残業手当', '29,300'), ('通勤手当', '12,000'), ('住宅手当', '15,000'), ('総支給額', '376,300')])}
{kv('控除', [('健康保険', '18,500'), ('厚生年金', '34,770'), ('雇用保険', '2,258'), ('所得税', '8,420'), ('住民税', '17,300'), ('控除合計', '81,248')])}
<div class="wrap"><div class="col" style="width:70%">{kv('備考', [('年末調整還付', '12,400'), ('振込口座', 'サンプル銀行 普通 0000000')])}</div>
<div class="col">{kv('差引支給額', [('', '<b style="font-size:13pt">¥307,452</b>')])}</div></div>''')

# 7. 契約書：長い文章、入れ子の番号、カウンター、両端揃え、署名欄は分けない
arts = ''.join(f'<h2>（{t}）</h2><ol><li>甲は、乙に対し、本契約に定める条件に従い、{t}に関する業務を委託し、乙はこれを受託する。'
               f'{"乙は、善良な管理者の注意をもって本件業務を遂行するものとする。" * 3}</li><li>前項の定めにかかわらず、次の各号のいずれかに該当する場合はこの限りでない。'
               f'<ol><li>法令の定めによる場合</li><li>相手方の書面による事前の承諾がある場合</li><li>その他、甲乙協議のうえ別途定める場合</li></ol></li></ol>'
               for t in ['目的', '委託業務', '契約期間', '委託料', '再委託', '秘密保持', '個人情報', '知的財産権', '損害賠償', '解除', '反社会的勢力の排除', '協議'])
page('t07-keiyaku', '''
body{font-size:10.5pt;line-height:1.8;text-align:justify;counter-reset:art} h1{text-align:center;font-size:16pt}
h2{font-size:10.5pt;margin:1em 0 0;counter-increment:art;break-after:avoid} h2:before{content:"第" counter(art) "条"}
ol{margin:0;padding-left:2em} ol ol{list-style-type:lower-alpha} p{text-indent:1em;margin:0;orphans:2;widows:2}
.sign{break-inside:avoid;margin-top:2em} .sign div{display:inline-block;width:48%;vertical-align:top}''', f'''
<h1>業務委託契約書</h1><p>株式会社サンプル商事（以下「甲」という。）と試作株式会社（以下「乙」という。）は、以下のとおり業務委託契約（以下「本契約」という。）を締結する。</p>
{arts}<div class="sign"><p>本契約の成立を証するため、本書2通を作成し、甲乙記名押印のうえ、各1通を保有する。</p><p style="text-align:right">2026年12月10日</p>
<div>甲　東京都千代田区サンプル1-2-3<br>　　株式会社サンプル商事<br>　　代表取締役　見本 一郎　㊞</div><div>乙　東京都千代田区サンプル4-5-6<br>　　試作株式会社<br>　　代表取締役　試作 太郎　㊞</div></div>''')

# 8. 宛名ラベル：Grid で 3×8、2 ページ
labels = ''.join(f'<div class="l">〒{rnd.randint(100, 999)}-{rnd.randint(0, 9999):04d}<br>東京都サンプル区見本町{rnd.randint(1, 9)}-{rnd.randint(1, 30)}-{rnd.randint(1, 20)}'
                 f'<b>見本 {n} 様</b></div>' for n in '一二三四五六七八九十' * 4)
page('t08-labels-grid', '''
@page{size:A4;margin:8mm 6mm} .g{display:grid;grid-template-columns:repeat(3,1fr);gap:0}
.l{height:33.9mm;box-sizing:border-box;border:1px dotted #aaa;padding:4mm 5mm;font-size:9pt;break-inside:avoid} .l b{display:block;font-size:12pt;margin-top:2mm;text-align:center}''',
     f'<div class="g">{labels}</div>')

# 9. 写真入りカタログ：画像の回り込み、object-fit、flex の折り返し、背景画像
cards = ''.join(f'<div class="card"><img src="photo{i % 4}.jpg" alt=""><h3>商品 {i + 1}</h3><p>説明文がここに入ります。サイズ・色・素材などの情報。</p>'
                f'<span class="price">¥{rnd.randint(10, 99) * 100:,}</span></div>' for i in range(9))
page('t09-catalog-img', '''
.hero{background:#1f4e79 url(photo1.jpg) center/cover no-repeat;color:#fff;padding:14mm 8mm;border-radius:3mm;text-shadow:0 1px 3px #000}
.lead img{float:left;width:45mm;height:30mm;object-fit:cover;margin:0 4mm 2mm 0;border-radius:50%} .lead{margin:5mm 0;overflow:hidden}
.cards{display:flex;flex-wrap:wrap;gap:4mm} .card{width:calc((100% - 8mm)/3);border:1px solid #ccc;border-radius:2mm;overflow:hidden;box-sizing:border-box;break-inside:avoid}
.card img{width:100%;height:32mm;object-fit:cover;display:block} .card h3{margin:2mm 3mm 0;font-size:11pt} .card p{margin:1mm 3mm;font-size:8pt;color:#555}
.price{display:block;text-align:right;margin:0 3mm 2mm;color:#c33;font-weight:bold}''', f'''
<div class="hero"><h1 style="margin:0">2026年 冬のカタログ</h1><p style="margin:0">新商品のご案内</p></div>
<div class="lead"><img src="photo2.jpg" alt="">{"今季のおすすめ商品をご紹介します。写真の左に文章が回り込み、写真より長くなると下に続きます。" * 4}</div>
<div class="cards">{cards}</div>''')

# 10. 文字まわり：外字、絵文字、長い URL、pre、省略記号、等幅数字、ルビ、上付き
page('t10-text-mix', '''
td,th{border:1px solid #999;padding:4px} table{border-collapse:collapse;width:100%;table-layout:fixed} .el{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.num{font-variant-numeric:tabular-nums;text-align:right} pre{background:#f4f4f4;padding:6px;white-space:pre-wrap;font-size:8pt} .wb{overflow-wrap:anywhere}
.sp{letter-spacing:.3em} .ind{text-indent:-1em;padding-left:1em} mark{background:#ffe08a}''', '''
<h2>文字の表示</h2><p>人名の外字：髙橋 﨑山 德永 濵田 𠮷野（サロゲート）。記号：①②③ ㈱ ㍻ ℡ 〒 ※ → ⇒ ～ ―。絵文字：😀🎉✅。</p>
<p>English mixed with 日本語 and numbers 1,234,567.89 — “quotes”, ‘single’, ellipsis… <sup>注1</sup> H<sub>2</sub>O
<u>下線</u> <s>取り消し</s> <em>強調</em> <strong>太字</strong> <mark>マーカー</mark> <small>小さい字</small> <code>code()</code></p>
<p><ruby>帳票<rt>ちょうひょう</rt></ruby>を<ruby>出力<rt>しゅつりょく</rt></ruby>する。<span class="sp">字間を広げた文字</span></p>
<p class="wb">長いURL：https://example.com/very/long/path/that/does/not/have/any/break/opportunity/0123456789012345678901234567890123456789?query=1</p>
<p class="ind">※ぶら下げインデントの注記です。2行目以降は1文字ぶん下がって始まります。注記が長くなったときの折り返しを確かめるための文章です。</p>
<table><tr><th style="width:30%">省略</th><th>等幅数字</th><th>折り返し</th></tr>
<tr><td class="el">とても長い品名が入ったときに末尾を省略記号にする例です</td><td class="num">1,111,111</td><td>禁則処理（句読点、）が行頭に来ないこと。</td></tr>
<tr><td class="el">short</td><td class="num">98,765</td><td>「かぎ括弧」や（丸括弧）の前後、ー長音、ゃゅょ小書き。</td></tr></table>
<pre>function total(items) {
    return items.reduce((a, b) =&gt; a + b.price * b.qty, 0);   // 桁を そろえた    空白
}</pre>''')

# 11. フォーム部品（申込書をそのまま印刷する使い方）
page('t11-form', '''
label{display:inline-block;width:28mm} .f{margin:3mm 0} input[type=text],select,textarea{border:1px solid #666;padding:3px;font:inherit;width:70mm}
fieldset{border:1px solid #999;margin:4mm 0;padding:3mm} legend{padding:0 2mm;font-weight:bold} .box{display:inline-block;width:4mm;height:4mm;border:1px solid #000;vertical-align:middle}''', '''
<h2>利用申込書</h2><form><fieldset><legend>お客様情報</legend>
<div class="f"><label>お名前</label><input type="text" value="試作 太郎"></div>
<div class="f"><label>会社名</label><input type="text" value="試作株式会社"></div>
<div class="f"><label>プラン</label><select><option>ライト</option><option selected>スタンダード</option></select></div>
<div class="f"><label>連絡方法</label><input type="radio" name="c" checked> メール　<input type="radio" name="c"> 電話</div>
<div class="f"><label>オプション</label><input type="checkbox" checked> 保守　<input type="checkbox"> 研修　<input type="checkbox" checked> 移行支援</div>
<div class="f"><label style="vertical-align:top">ご要望</label><textarea rows="3">月末締めの請求書を
PDFで受け取りたい。</textarea></div></fieldset>
<fieldset><legend>確認事項（手書き用）</legend><p><span class="box"></span> 利用規約に同意します　<span class="box"></span> 個人情報の取り扱いに同意します</p>
<p>署名：<span style="display:inline-block;width:60mm;border-bottom:1px solid #000">&nbsp;</span>　日付：<span style="display:inline-block;width:35mm;border-bottom:1px solid #000">&nbsp;</span></p></fieldset>
<p><button type="button">送信</button> <input type="submit" value="確認"></p></form>''')

# 12. 長い表：見出しとフッターの繰り返し、caption、colgroup、行の結合がページをまたぐ
grp = ''
for g in range(8):
    n = rnd.randint(8, 22)
    for i in range(n):
        first = f'<td rowspan="{n}" class="g">グループ{g + 1}<br>（{n}件）</td>' if i == 0 else ''
        q, p = rnd.randint(1, 20), rnd.randint(5, 300) * 100
        grp += f'<tr>{first}<td>サンプル商品{rnd.randint(1, 500):03d}</td><td class="r">{q}</td><td class="r">{p:,}</td><td class="r">{q * p:,}</td></tr>'
page('t12-longtable', '''
table{width:100%;border-collapse:collapse} caption{font-size:13pt;font-weight:bold;padding:4px;caption-side:top} th,td{border:1px solid #888;padding:4px 6px}
thead th{background:#1f4e79;color:#fff} tfoot td{background:#eee;font-size:8pt;text-align:center} tr{break-inside:avoid} td.g{background:#f6f8fa;vertical-align:top;width:22mm}''',
     f'<table><caption>グループ別 明細</caption><colgroup><col style="width:22mm"><col><col style="width:14mm"><col style="width:22mm"><col style="width:26mm"></colgroup>'
     f'<thead><tr><th>分類</th><th>品名</th><th>数量</th><th>単価</th><th>金額</th></tr></thead>'
     f'<tfoot><tr><td colspan="5">次ページへ続く／金額は税抜</td></tr></tfoot><tbody>{grp}</tbody></table>')

# 13. position: fixed のヘッダー・フッター（wkhtmltopdf 時代によくある書き方）
page('t13-fixed-header', '''
@page{size:A4;margin:25mm 12mm 20mm} .hd{position:fixed;top:-18mm;left:0;right:0;height:12mm;border-bottom:2px solid #1f4e79;color:#1f4e79;font-size:12pt}
.ft{position:fixed;bottom:-14mm;left:0;right:0;text-align:center;font-size:8pt;color:#666;border-top:1px solid #999;padding-top:2mm}
.wm{position:fixed;top:90mm;left:20mm;font-size:70pt;color:rgba(200,0,0,.12);transform:rotate(-30deg);letter-spacing:.2em}
table{width:100%;border-collapse:collapse} td,th{border-bottom:1px solid #ccc;padding:5px}''',
     f'<div class="hd">試作株式会社　月次報告書</div><div class="ft">社外秘　無断転載を禁じます</div><div class="wm">SAMPLE</div>'
     f'<table><thead><tr><th>品名</th><th>数量</th><th>単価</th><th>金額</th></tr></thead><tbody>{rows(70)}</tbody></table>')

# 14. 段組みと装飾：column-count、罫線の種類、影、グラデーション、透明度
page('t14-multicol-deco', '''
.cols{column-count:2;column-gap:8mm;column-rule:1px solid #999;text-align:justify} .cols h3{column-span:all;border-left:5px solid #1f4e79;padding-left:6px}
.b{display:inline-block;width:26mm;height:14mm;margin:2mm;text-align:center;line-height:14mm;font-size:8pt}
blockquote{border-left:4px solid #999;margin:4mm 0;padding:2mm 4mm;background:#f6f6f6;font-style:italic} hr{border:0;border-top:3px double #333;margin:5mm 0}''', f'''
<div class="cols"><h3>段組みの見出し（全段にまたがる）</h3><p>{"段組みの本文です。2段に流し込まれ、段の間に罫線が入ります。" * 14}</p><blockquote>引用文はここに入ります。</blockquote>
<p>{"続きの本文です。" * 30}</p></div><hr>
<div><span class="b" style="border:1px solid #000">solid</span><span class="b" style="border:2px dashed #c33">dashed</span><span class="b" style="border:2px dotted #2a9d8f">dotted</span>
<span class="b" style="border:4px double #264653">double</span><span class="b" style="border:3px groove #999">groove</span><span class="b" style="border-radius:7mm;background:#e9c46a">radius</span>
<span class="b" style="box-shadow:2mm 2mm 3mm rgba(0,0,0,.4)">shadow</span><span class="b" style="background:linear-gradient(90deg,#1f4e79,#8ab17d);color:#fff">gradient</span>
<span class="b" style="background:#c33;color:#fff;opacity:.4">opacity</span><span class="b" style="background:repeating-linear-gradient(45deg,#ddd 0 3px,#fff 3px 6px)">stripe</span>
<span class="b" style="border:1px solid #000;transform:rotate(-8deg)">rotate</span><span class="b" style="outline:2px solid #457b9d;outline-offset:2px">outline</span></div>''')

# 15. @font-face で読み込むフォント、太さの指定（太字ファイルなし）
page('t15-webfont', '''
@font-face{font-family:"MyFont";src:url("myfont.ttf") format("truetype")} .w{font-family:"MyFont",serif;font-size:14pt;margin:2mm 0}
.fb{font-family:"NoSuchFont","MyFont";} .gen span{display:inline-block;width:45mm}''', '''
<h2 style="font-family:MyFont">@font-face で読み込んだフォントの見出し</h2>''' + ''.join(
    f'<p class="w" style="font-weight:{w}">太さ {w}：帳票の文字 ABC abc 0123</p>' for w in (100, 400, 500, 700, 900)) + '''
<p class="w" style="font-style:italic">斜体：帳票の文字 ABC abc 0123</p><p class="w fb">存在しないフォントからの代替：帳票 ABC</p>
<p class="gen"><span style="font-family:serif">serif 明朝 Abc</span><span style="font-family:sans-serif">sans-serif ゴシック Abc</span><span style="font-family:monospace">monospace 等幅 Abc</span></p>''')

# 16. 稟議書：結合だらけの表、線の太さ違い、高さ指定のセル
page('t16-ringi-grid', '''
table{width:100%;border-collapse:collapse;table-layout:fixed} td,th{border:1px solid #000;padding:4px;font-size:9pt;vertical-align:middle}
th{background:#e8e8e8;font-weight:normal;width:24mm} .thick{border:3px solid #000} .han td{height:18mm;text-align:center;vertical-align:top;font-size:7pt;width:16mm}
.tall{height:45mm;vertical-align:top} h1{text-align:center;letter-spacing:1em;font-size:16pt}''', '''
<h1>稟議書</h1><table class="han" style="width:auto;margin-left:auto;margin-bottom:4mm"><tr><td>社長</td><td>専務</td><td>部長</td><td>課長</td><td>起案</td></tr></table>
<table class="thick"><tr><th>起案日</th><td>2026年12月10日</td><th>稟議番号</th><td>R-2026-045</td></tr>
<tr><th>起案部署</th><td>情報システム部</td><th>起案者</th><td>試作 太郎</td></tr><tr><th>件名</th><td colspan="3"><b>帳票出力サーバーの更新について</b></td></tr>
<tr><th rowspan="2">金額</th><td colspan="2" style="font-size:13pt;text-align:right">¥1,234,200</td><td>予算内 ☑　予算外 ☐</td></tr>
<tr><td colspan="3" style="border-top:1px dashed #000">内訳：機器 800,000／作業 322,000／消費税 112,200</td></tr>
<tr><th>目的・理由</th><td colspan="3" class="tall">現行サーバーの保守期限が2027年3月に切れるため、後継機に更新する。あわせて PDF 出力の方式を見直し、メモリ使用量を削減する。</td></tr>
<tr><th>添付書類</th><td colspan="3">見積書（2社）、構成図、移行計画</td></tr><tr><th>決裁</th><td style="border-right:3px double #000">承認　・　条件付承認　・　否認</td><th>決裁日</th><td>　　年　　月　　日</td></tr></table>''')
print(len(list(out.glob('*.html'))), 'templates')

# fuwafuwapdf

**Laravel の snappy から wkhtmltopdf の代わりに呼び出せる、HTML を PDF と画像に変換するコマンド**

1. **snappy の `binary` を差し替えて使う**：引数は wkhtmltopdf と同じ形です。`PDF::loadView()` や `setOption('footer-center', '[page] / [topage]')` はそのまま通ります。対応していないオプション（`--header-html` など）は警告を出して無視します（[オプションの対応](#オプションの対応)）。
2. **Grid・Flexbox・`:has()` が使える**：wkhtmltopdf で効かない CSS Grid、Flexbox の `gap`、`:has()`、表の見出しの繰り返し、CSS のページ番号（`counter(pages)`）が使えます。Grid・Flexbox は、WeasyPrint が崩れるところを補正し、47 例中 44 例で Chromium と画像の差が 3% 未満です（[Grid・Flexbox の補正](#gridflexbox-の補正)）。
3. **PNG・JPG・BMP にも変換できる**：`fuwafuwapdf-image` は wkhtmltoimage と同じ引数で PNG・JPG・BMP を作ります。snappy の `SnappyImage` も `binary` の差し替えで使えます（[画像にする](#画像にするwkhtmltoimage-の代わり)）。

しくみは、グラフを **サーバー側で SVG にしてから** 埋め込み（[ECharts](https://echarts.apache.org/) の SSR）、PDF 化はブラウザを使わない **[WeasyPrint](https://weasyprint.org/)** に任せる、というものです。文書の JavaScript は実行しません。ヘッドレス Chromium（Browsershot・Gotenberg など）より少ないメモリで動きます。

## wkhtmltoimage と並べると

同じ HTML を、公式版の wkhtmltoimage 0.12.6.1（Debian bookworm）と fuwafuwapdf-image で、幅 800px の画像にしたものです。左が wkhtmltoimage、右が fuwafuwapdf です。どちらも入れ子の表と `<td align="right">` で組んだ、昔ながらの帳票です。

![見積書：左が wkhtmltoimage、右が fuwafuwapdf](https://raw.githubusercontent.com/ny-an/fuwafuwapdf/main/docs/readme/mitsumori.webp)

![給与明細：左が wkhtmltoimage、右が fuwafuwapdf](https://raw.githubusercontent.com/ny-an/fuwafuwapdf/main/docs/readme/kyuyo.webp)

文字の形は少し違います（字詰めとヒンティング）。表の列の幅は、内容から自動で決めるときに数 px ずれることがあります。

呼び出す側のコードは、コマンドの名前を替えるだけです。

<table>
<tr><th>wkhtmltopdf</th><th>fuwafuwapdf</th></tr>
<tr><td>

```sh
wkhtmltopdf --page-size A4 \
  --margin-top 10 \
  --footer-center "[page] / [topage]" \
  invoice.html invoice.pdf

wkhtmltoimage --width 800 \
  card.html card.png
```

</td><td>

```sh
fuwafuwapdf --page-size A4 \
  --margin-top 10 \
  --footer-center "[page] / [topage]" \
  invoice.html invoice.pdf

fuwafuwapdf-image --width 800 \
  card.html card.png
```

</td></tr>
<tr><td>

```php
// config/snappy.php
'pdf' => [
    'binary' => '/usr/local/bin/wkhtmltopdf',
],
'image' => [
    'binary' => '/usr/local/bin/wkhtmltoimage',
],
```

</td><td>

```php
// config/snappy.php
'pdf' => [
    'binary' => '/path/to/.venv/bin/fuwafuwapdf',
],
'image' => [
    'binary' => '/path/to/.venv/bin/fuwafuwapdf-image',
],
```

</td></tr>
</table>

`PDF::loadView('invoice', $data)->download()` などの Laravel 側のコードは変えません。

## 向いているもの・向いていないもの

| 向いている | 向いていない |
|---|---|
| 請求書・見積書・納品書・月次レポートなどの帳票 | JavaScript で画面を組み立てるページ（SPA） |
| JavaScript はグラフ描画だけ | ECharts 以外のグラフライブラリ（Chart.js など）をそのまま使いたい |
| サーバーのメモリが限られている | CSS Grid / Flexbox を多用した Web 画面をそのまま PDF にしたい |

## 仕組み

```
HTML ─┬─ <script type="application/x-echarts"> を探す
      │      ↓ 見つかったら
      │   Node.js（ECharts SSR）を 1 回だけ起動 → SVG に変換 → 終了
      │      ↓
      └─ SVG を埋め込んだ HTML を WeasyPrint で PDF に（ここで初めて WeasyPrint を読み込む）
```

グラフが無い HTML では Node.js は起動しません。

## インストール

必要なもの：Python 3.10 以上、Pango（WeasyPrint が使う）、グラフを使う場合は Node.js 18 以上。

```bash
# Debian / Ubuntu
sudo apt install python3-venv libpango-1.0-0 libpangoft2-1.0-0 libharfbuzz-subset0 fonts-ipaexfont-gothic

sudo python3 -m venv /opt/fuwafuwapdf/.venv
sudo /opt/fuwafuwapdf/.venv/bin/pip install "fuwafuwapdf[image]"   # 画像出力が要らなければ [image] は不要
cd /opt/fuwafuwapdf
# グラフを使う場合（ECharts を入れる）
(cd "$(.venv/bin/python -I -c 'import fuwafuwapdf, os; print(os.path.dirname(fuwafuwapdf.__file__))')/js" && sudo npm ci --omit=dev)

.venv/bin/fuwafuwapdf --version
```

## 使い方

```bash
fuwafuwapdf [wkhtmltopdf と同じオプション] input.html output.pdf
fuwafuwapdf --page-size A4 --orientation Landscape --margin-top 15 in.html out.pdf
fuwafuwapdf --footer-center "[page] / [topage]" --footer-font-size 8 in.html out.pdf
cat in.html | fuwafuwapdf - - > out.pdf      # 標準入力・標準出力
```

### 画像にする（wkhtmltoimage の代わり）

```bash
pip install ".[image]"          # 画像用に pypdfium2 を入れる
fuwafuwapdf-image in.html out.png                       # 幅 1024px、高さは中身に合わせる
fuwafuwapdf-image --width 800 --format jpg --quality 80 in.html out.jpg
fuwafuwapdf-image --height 600 --crop-w 500 in.html out.png
```

wkhtmltoimage と同じ引数（`--width` `--height` `--format` `--quality` `--crop-x/y/w/h` `--zoom` `--transparent` `--user-style-sheet`）です。画面用の CSS（`screen`）で組み、`@page` の指定や改ページは無視して 1 枚の長い画像にします。WeasyPrint で 1 ページの PDF に組んでから、PDFium で画像にしています。

- `--width` と `--height` は、wkhtmltoimage と同じく**出来上がる画像の大きさ**です。`--zoom` は中身だけを拡大します。`--width 900 --zoom 3` なら、幅 300px として組んで、幅 900px の画像になります。
- `@media (min-width: 768px)` のような幅の条件は、wkhtmltoimage と同じく画像の幅で判定します。Bootstrap の `col-sm-*` や `hidden-xs` もそのまま効きます。`--zoom` があっても、判定に使うのは画像の幅です（公式版 wkhtmltoimage 0.12.6.1 で確かめた動きです）。
- `--user-style-sheet` の CSS は、wkhtmltoimage と同じく文書の CSS より弱い扱いです。文書の指定を上書きしたいときは `!important` を付けてください。
- 透明な部分を黒 `(0,0,0,0)` で持つ PNG を縮小して貼ると、PDF のしくみ上、縁に灰色の線が出ます。fuwafuwapdf は読み込むときに透明な画素の色を隣の色で埋めて、線が出ないようにしています（見た目の透明さは変わりません）。
- 時間は wkhtmltoimage の 2〜5 倍かかります（ベンチマークの請求書で 0.47 秒と 0.09 秒）。メモリは画像によって前後し、ベンチマークの請求書では少なめ（64MB と 79MB）、ある実案件の大きな画像（2541×1785）では多め（170〜200MB と約 150MB）でした。ヘッドレス Chromium よりはどちらも少なく済みます。

### Laravel（barryvdh/laravel-snappy）から使う

`config/snappy.php` の `binary` を差し替えます。

```php
'pdf' => [
    'enabled' => true,
    'binary'  => '/path/to/fuwafuwapdf/.venv/bin/fuwafuwapdf',
    'timeout' => false,
    'options' => [],
    'env'     => ['FUWAFUWAPDF_FONT' => '"IPAexGothic", sans-serif'],
],
```

`PDF::loadView('invoice', $data)->setPaper('a4')->setOption('margin-top', 10)->download()` などは、そのまま動きます。画像（`SnappyImage`）は `'image'` の `binary` に `fuwafuwapdf-image` を指定します。

### グラフの書き方

ECharts の option を **JSON で** 書きます。幅と高さは px で指定します。

```html
<script type="application/x-echarts" data-width="600" data-height="300">
{
  "title": { "text": "月別売上" },
  "xAxis": { "type": "category", "data": ["1月", "2月", "3月"] },
  "yAxis": { "type": "value" },
  "series": [{ "type": "bar", "data": [120, 200, 150], "label": { "show": true } }]
}
</script>
```

Blade なら `{!! json_encode($option, JSON_UNESCAPED_UNICODE) !!}` で書き出せます。

- option は JSON なので **関数は書けません**（`formatter: function...` は不可）。`"formatter": "{b}: {c}件"` のような文字列テンプレートを使ってください。
- 変換後は `<div class="fuwafuwapdf-chart">` で包まれた `<svg>` になります。`class` と `id` は引き継がれます。
- アニメーションは自動で切ります（option に `animation: true` があっても切ります）。
- 画面用に `echarts.init()` を JavaScript で呼んでいる既存のコードは、この書き方に直す必要があります。

## フォント（メモリに一番効く）

**PDF に埋め込むフォントファイルの大きさが、ピークメモリを大きく左右します。** WeasyPrint は使うフォントファイルを丸ごと読み込んでから必要な文字だけを取り出すためです。太字を使えば太字のファイルも読み込みます。

| フォント | ファイルの大きさ | 請求書 1 枚のピークメモリ |
|---|---|---|
| IPAex ゴシック（`fonts-ipaexfont-gothic`） | 約 4 MB | **約 70 MB** |
| Noto Sans CJK（`fonts-noto-cjk` の .ttc） | 1 ウェイト約 19 MB | 約 135 MB |

- 日本語だけなら、**日本語専用の小さいフォント**（IPAex ゴシックなど）を使ってください。
- `FUWAFUWAPDF_FONT`（または `--fuwafuwapdf-font`）にフォント名を指定すると、ヘッダー・フッター・グラフ・フォント指定のない部分に使われます。文書の CSS が `body` などにフォントを指定しているときは、そちらが優先されます。
- 文書のフォント指定を上書きしたいときは、`--user-style-sheet` で CSS を足してください（PDF・画像の両方で使えます）。例：`body { font-family: "DejaVu Sans", "IPAexGothic", sans-serif !important }`
- フォントは wkhtmltopdf と同じ選び方をします。`<html lang="ja">` の文書でも、数字や英字は欧文フォント（Debian なら DejaVu Sans）、漢字やかなは和文フォントで描きます。行の高さも wkhtmltopdf と揃います（`line-height` を指定した行は、漢字に別のフォントが使われても、最初のフォントの寸法だけで高さを決めます。WebKit と同じで、長い表でも行の位置がずれません。`line-height` を指定していない行と、上付き文字や大きさの違う文字が混ざった行は、この対象外です）。WeasyPrint 本来の選び方（`lang` に合わせて和文フォントで英数字も描く）に戻すときは、環境変数 `FUWAFUWAPDF_LANG_FONTS=1` を付けてください（行の高さの補正はそのまま残ります）。
- **ページのフッター（`@page` の余白ボックス）は `body` のフォントを継承しません。** 何も指定しないと明朝体になり、別の大きなフォントを読み込んでメモリが増えます。fuwafuwapdf は `@page` に既定のフォントを付けていますが、自分で `@page { @bottom-center { ... } }` を書くときは `font-family` も書いてください。

## wkhtmltopdf との違い・制約

### CSS（WeasyPrint の対応状況）

詳しくは [WeasyPrint の CSS 対応表](https://doc.courtbouillon.org/weasyprint/stable/api_reference.html#supported-features) を見てください。帳票で気をつける点：

- **CSS Grid・Flexbox**：WeasyPrint の対応は「簡単な用途向け」です。fuwafuwapdf は、帳票でよく使う並べ方で WeasyPrint が崩れるところに補正を当てています（下の「Grid・Flexbox の補正」）。それでも `subgrid`、`align-items: baseline` の細かい位置、ページの切れ目での `gap` の扱いなどは Chromium と異なります。迷ったら **`<table>` で組むと崩れにくい** です。
- **縦書き（`writing-mode`）は未対応** です。
- **JavaScript は一切実行しません**（グラフも上の書き方でサーバー側描画）。
- 逆に、wkhtmltopdf（古い WebKit）より強いところ：`@page`、ページ番号（`counter(page)` / `counter(pages)`）、余白ボックス、`page-break-*` / `break-*`、表のヘッダーの繰り返し、`:has()`、Flexbox の `gap` など（CSS 変数と `calc()` は wkhtmltopdf でも使えます）。

### Grid・Flexbox の補正

帳票でよく使う並べ方を 47 例（`bench/layout/`）用意し、Chromium の出力と画素単位で比べています。WeasyPrint で崩れたものは、実行時に WeasyPrint のレイアウト処理（`weasyprint.layout.grid` / `flex`）へ小さな補正を当てて直しています（`fuwafuwapdf/patches.py`）。

| 直したもの | 素の WeasyPrint での症状 |
|---|---|
| `repeat(auto-fill, …)`・`repeat(auto-fit, …)` | 全部が 1 列に並ぶ |
| `grid-column: 1 / -1`（負の線番号） | 全幅にならない |
| 幅（`width`・`max-width`）を指定したグリッド項目、`margin: auto` | セルいっぱいに伸びる |
| `display: inline-grid` | 幅が 0 になり後ろと重なる（補正後も、縦位置に少し差が残る） |
| 中身のない箱の Flexbox がページをまたぐ | 2 ページ目以降の箱が消える |
| 幅をちょうど割り切ったカードの並び（`flex-wrap` と `width: calc((100% - 8mm) / 3)` など） | 端数の誤差で 3 枚目が次の行に落ちる |

実務に近い帳票 14 種類（入れ子の表・float・絶対配置・フォーム部品・長い表など）とグラフ 16 種類も `bench/realworld/` に置き、Chromium と見比べられるようにしています（`docker run --rm -v "$PWD/out:/out" fuwafuwapdf-bench sh /app/bench/realworld/run.sh`）。文字の多い帳票はフォントの字幅の差で画素がずれるので、こちらは数字より画像で見比べる用途です。

古い帳票テンプレートで目立つ崩れも、既定の CSS と補正で直しています。

| 直したもの | 素の WeasyPrint での症状 |
|---|---|
| 太字のファイルがないフォント（IPAex など）の太字 | 太字にならない（ブラウザと同じように字の輪郭を太らせて描きます。SVG の中の文字は対象外） |
| ラジオボタン・チェックボックス | 1 つずつ改行される |
| `<input type="hidden">` | 値（CSRF トークンなど）がそのまま印刷される |
| ルビ（`<ruby>`・`<rt>`） | ふりがなが横に並ぶ（1 つの `<ruby>` に複数の組があるときは組ごとに分けて組みます。`<rtc>` は未対応） |
| `<img width>`・`<td bgcolor align valign>` などの HTML の属性 | 効かない |

補正は WeasyPrint のソースの決まった箇所を書き換える方式です。WeasyPrint の版が変わって箇所が見つからないときは、その補正だけを外して警告を出し、WeasyPrint 本来の動きに戻ります。`FUWAFUWAPDF_NO_PATCHES=1` で全部外せます。

```bash
# 比較を自分で回す（Docker）
docker run --rm -v "$PWD/out:/out" fuwafuwapdf-bench sh /app/bench/layout/run.sh
```

### 見た目の違い

- wkhtmltopdf は既定で画面の CSS（`screen`）を使い、「smart shrinking」で縮小します。fuwafuwapdf は印刷用の CSS（`print`）で、縮小はしません。**px で組んだレイアウトは大きさが同じにはなりません。** `mm` / `pt` で指定するのがおすすめです。
- PDF では、`@media (min-width: …)` のような幅の条件は効きません。`--viewport-size 1280x1024` を付けたときだけ、その幅で判定します。公式版 wkhtmltopdf 0.12.6.1 と同じ動きです。
- `--zoom` は中身だけを拡大し、用紙の大きさと余白、ヘッダー・フッターの大きさは変えません（v0.1.3 までは用紙ごと拡大していました）。
- `--header-line` / `--footer-line` の線は、文字がある位置にかかわらず、左右の余白の内側いっぱいに引きます。
- `<html lang="zh-CN">` などの中国語・韓国語の文書でも、フォントは `lang` を見ずに選ぶので、漢字がその言語に合った字形にならないことがあります。言語ごとに字形を変えたいときは `:lang(zh-CN) { font-family: "Noto Sans CJK SC" }` のように指定するか、`FUWAFUWAPDF_LANG_FONTS=1` を付けてください。
- グラデーション（CSS の `linear-gradient` や、グラフの面の塗り）は、PDF の中では WeasyPrint の書き方で入ります。Chrome（pdfium）と macOS のプレビューでは表示されることを確かめていますが、**poppler を使うビューア（Linux の Evince・Okular、`pdftoppm` で作るサムネイル）では表示されないことがあります。**
- `line-height` を指定しない文字の行の高さは、WebKit と同じく最初のフォントの高さを 1px 単位に切り上げます（v0.1.7 までは端数のままで、8pt の表が 1 割ほど詰まっていました）。
- `<th>` は中央に寄せ、`<td align="right">` や `<div align="center">`、`<center>` の中の表も文字と一緒に右・中央へ寄せます（ブラウザと同じ）。
- 既定の用紙と余白は wkhtmltopdf に合わせて A4・10mm です。文書の `@page` があればそちらが優先され、コマンドラインのオプションはさらにそれより優先されます（wkhtmltopdf と同じ）。

### オプションの対応

snappy が渡すオプションは受け付けます（知らないオプションは警告を出して無視し、エラーにはしません）。ただし `--header-html` `--footer-html` `--toc` などは**効きません**。これらを使っている帳票は、CSS の `@page` か `--footer-*` に書き換えが要ります。

| 対応 | オプション |
|---|---|
| 使える | `--page-size` `--page-width` `--page-height` `--orientation` `--margin-*` `--header-left/center/right` `--footer-left/center/right`（`[page]` `[topage]` `[date]` `[time]` `[title]`）`--header-font-size/name` `--footer-font-size/name` `--header-line` `--footer-line` `--header-spacing` `--footer-spacing` `--title` `--encoding` `--zoom` `--viewport-size`（幅のメディアクエリだけに使う） `--dpi` `--image-dpi` `--image-quality` `--user-style-sheet` `--quiet` `--enable-local-file-access` `--allow` `cover` 複数の入力ファイルの連結（ページ番号は入力ごとに数えます） |
| 黙って無視（意味がない） | `--javascript-delay` `--enable-javascript` `--no-stop-slow-scripts` `--print-media-type` `--disable-smart-shrinking` など |
| 警告を出して無視 | `--header-html` `--footer-html`（代わりに CSS の [running elements](https://www.w3.org/TR/css-gcpm-3/#running-elements) か上の `--footer-*` を使う）`--toc` `--grayscale` `--cookie` `--custom-header` など |

### ローカルファイルの読み込み

wkhtmltopdf 0.12.6 と同じく、**文書からローカルのファイル（画像・CSS・フォント）は既定では読みません**。読ませるときは `--enable-local-file-access`（laravel-snappy の設定によくある指定）か、`--allow <フォルダ>`（そのフォルダの中だけ）を付けます。`data:` URL と http(s) はいつでも読めます。

利用者が書いた HTML のような**信頼できない入力**を変換するときは、これだけでは足りません。http(s) で社内のサーバーにも届きますし、大きな表で CPU とメモリを使い切ることもできます。コンテナなどでネットワークとメモリを絞った環境で動かしてください。

### メモリの目安

WeasyPrint はすべてのページを組んでから PDF を書くので、**ページ数に比例してメモリが増えます**。明細表がぎっしりの A4 帳票で 1 ページあたり約 6.5 MB です（IPAex ゴシック使用時）。100 MB 以内に収まるのは **およそ 6 ページまで** です。

## ベンチマーク

<!-- BENCH -->

`bench/` に計測用の一式があります（Docker で Debian 12 上の fuwafuwapdf・wkhtmltopdf・Chromium を同じ条件で比べます）。

```bash
docker build -t fuwafuwapdf-bench -f bench/Dockerfile .
docker run --rm -v "$PWD/out:/out" fuwafuwapdf-bench python3 bench/run.py
```

## 環境変数

| 変数 | 意味 |
|---|---|
| `FUWAFUWAPDF_FONT` | 既定のフォント（CSS の font-family の書き方）。`--fuwafuwapdf-font` と同じ |
| `FUWAFUWAPDF_LANG_FONTS` | `1` にすると、`lang` 属性に合わせてフォントを選ぶ WeasyPrint 本来の動きに戻す |
| `FUWAFUWAPDF_CHART_FONT` | グラフだけのフォント。`--fuwafuwapdf-chart-font` と同じ |
| `FUWAFUWAPDF_NODE` | Node.js のパス（既定は `node`） |
| `FUWAFUWAPDF_NODE_PATH` | ECharts を別の場所に入れたときの `node_modules` の場所 |
| `FUWAFUWAPDF_NO_PATCHES` | `1` で WeasyPrint への補正（Grid・Flexbox、フォントの選び方、行の高さ、幅のメディアクエリ、`--zoom`、文字間隔、空白のフォント、`<th>` と `align` 属性、疑似太字）をすべて使わない |

## ライセンス

MIT ライセンスです（[LICENSE](LICENSE)）。WeasyPrint は BSD、Apache ECharts は Apache License 2.0 です。

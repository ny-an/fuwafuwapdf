# fuwafuwapdf

**Laravel の snappy から wkhtmltopdf の代わりに呼び出せる、HTML を PDF と画像に変換するコマンド**

1. **snappy の `binary` を差し替えるだけ**：引数は wkhtmltopdf と同じ形です。`PDF::loadView()` や `setOption('footer-center', '[page] / [topage]')` はそのまま通ります。対応していないオプション（`--header-html` など）は警告を出して無視します（[オプションの対応](#オプションの対応)）。
2. **wkhtmltopdf と同じ見た目**：0.8 倍の縮小（smart shrinking）、画面用 CSS（`screen`）、ページ上端の余白の切り詰め、古い HTML の属性（`bgcolor` `align` `cellpadding` など）まで、公式版 wkhtmltopdf 0.12.6.1 に合わせています。実務の帳票 10 種で並べて比べ、比べられる 8 種すべてで文字の位置の 95% が 1.5mm 以内に収まりました（[公式版との比較](#公式版との比較)）。
3. **1 つの実行ファイルで速く、軽く**：Python・Node.js・ブラウザは要りません。帳票 1 枚が 0.04〜0.13 秒、メモリ 28〜42 MB です（同じ条件の wkhtmltopdf は 0.22〜0.43 秒、40〜44 MB）。
4. **PNG・JPG・BMP にも変換できる**：`fuwafuwapdf-image` は wkhtmltoimage と同じ引数で画像を作ります。snappy の `SnappyImage` も `binary` の差し替えで使えます。

レイアウトは Rust 製のエンジン [Raikiri](https://github.com/fulgur-rs/fulgur)（fulgur の新しいバックエンド）で組みます。文書の JavaScript は実行しませんが、ECharts のグラフだけは実行ファイルの中で SVG に描きます（[グラフの書き方](#グラフの書き方)）。

## インストール

```bash
pip install fuwafuwapdf
```

`fuwafuwapdf` と `fuwafuwapdf-image` の 2 つのコマンドが入ります。Python のコードは含まず、中身は実行ファイルだけです（Python は入れるためだけに使います）。

| 動く環境 | |
|---|---|
| Linux x86_64（glibc 2.17 以上。Amazon Linux 2・Ubuntu 18.04 以降・Debian 10 以降など）・arm64（glibc 2.28 以上。Amazon Linux 2023・Ubuntu 20.04 以降・Debian 10 以降など） | フォントを読むために **fontconfig とフォントが要ります**。例：`sudo apt install fontconfig fonts-ipaexfont`。fontconfig が無いと、入れ方を警告して文字なしで出力します |
| macOS（Intel・Apple シリコン） | 追加で入れるものはありません |
| Alpine など musl の Linux（x86_64・arm64） | glibc の Linux と同じく fontconfig とフォントが要ります。例：`apk add fontconfig font-noto-cjk` |
| Windows | 実行ファイルを配っていないため、pip は Python 版の最終版（0.1.9）を入れます |

サーバーに専用の場所を作るなら、次のようにします。

```bash
sudo python3 -m venv /opt/fuwafuwapdf
sudo /opt/fuwafuwapdf/bin/pip install fuwafuwapdf
# → /opt/fuwafuwapdf/bin/fuwafuwapdf と /opt/fuwafuwapdf/bin/fuwafuwapdf-image
```

v0.1.x（Python 版。WeasyPrint と Node.js を使っていました）からは、同じ `pip install -U fuwafuwapdf` で入れ替わります。コマンドの名前と引数は変わりません。`pip install "fuwafuwapdf[image]"` もそのまま使えます（画像のコマンドはいつでも入っています）。

## 使い方

```bash
fuwafuwapdf [wkhtmltopdf と同じオプション] input.html output.pdf
fuwafuwapdf --page-size A4 --orientation Landscape --margin-top 15 in.html out.pdf
fuwafuwapdf --footer-center "[page] / [topage]" --footer-font-size 8 in.html out.pdf
fuwafuwapdf https://example.com/invoice/1 out.pdf   # URL も読めます
cat in.html | fuwafuwapdf - - > out.pdf              # 標準入力・標準出力
```

### Laravel（barryvdh/laravel-snappy）から使う

`config/snappy.php` の `binary` を差し替えます。

```php
'pdf' => [
    'enabled' => true,
    'binary'  => '/opt/fuwafuwapdf/bin/fuwafuwapdf',
    'timeout' => false,
    'options' => ['enable-local-file-access' => true],
    'env'     => [],
],
'image' => [
    'enabled' => true,
    'binary'  => '/opt/fuwafuwapdf/bin/fuwafuwapdf-image',
    'timeout' => false,
    'options' => ['enable-local-file-access' => true],
    'env'     => [],
],
```

`PDF::loadView('invoice', $data)->setPaper('a4')->setOption('margin-top', 10)->download()` などは、そのまま動きます。`public_path()` の画像を読む帳票では、wkhtmltopdf と同じく `enable-local-file-access` が要ります（[ローカルファイルの読み込み](#ローカルファイルの読み込み)）。

### 画像にする（wkhtmltoimage の代わり）

```bash
fuwafuwapdf-image in.html out.png                       # 幅 1024px、高さは中身に合わせる
fuwafuwapdf-image --width 800 --format jpg --quality 80 in.html out.jpg
fuwafuwapdf-image --height 600 --crop-w 500 in.html out.png
```

wkhtmltoimage と同じ引数（`--width` `--height` `--format` `--quality` `--crop-x/y/w/h` `--zoom` `--transparent` `--user-style-sheet`）です。画面用の CSS（`screen`）で組み、`@page` の指定や改ページは無視して 1 枚の長い画像にします。

- `--width` と `--height` は、wkhtmltoimage と同じく**出来上がる画像の大きさ**です。`--zoom` は中身だけを拡大します。
- `@media (min-width: 768px)` のような幅の条件は、画像の幅で判定します。Bootstrap の `col-sm-*` や `hidden-xs` もそのまま効きます。
- wkhtmltoimage と同じく、`var()` を使った指定は無視します（色や幅は指定が無いときのものになります）。効かせたいときは `--fuwafuwapdf-css-var`（または `--fuwafuwapdf-modern`）を付けます。PDF の `fuwafuwapdf` は `var()` をそのまま使います。
- 罫線や背景の端は、wkhtmltoimage と同じく画像の画素の境目にそろえて描きます（`--zoom` で拡大しても線がにじみません）。
- 帳票 14 種で 1 枚 0.08〜0.27 秒、メモリ 35〜66 MB でした。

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
- アニメーションは自動で切ります。
- 画面用に `echarts.init()` を JavaScript で呼んでいる既存のコードは、この書き方に直す必要があります。

## 公式版との比較

実務でよく作る帳票を 10 種（請求書、長い納品書、古い HTML 属性の発注書、横向きの勤怠表、4 ページの契約書、ラベル、quirks モードの見積書、英文請求書など）用意し、公式版 wkhtmltopdf 0.12.6.1 と同じオプションで PDF にして、文字ごとの位置を突き合わせています（`rust/tests/real/`）。

- 8 種：ページ数が同じで、文字の 95% が公式版の位置から 1.5mm 以内。
- 2 種（グラフ入りの月次レポート、Flexbox の稟議書）：公式版のほうが `display:flex` と JavaScript のグラフに対応しておらず崩れるため、比べる対象から外しています。

```bash
# 比較を自分で回す（Docker。公式版 wkhtmltopdf が入ったイメージで）
docker run --rm -v "$PWD:/code" -v "$PWD/out:/out" -e WK=wkhtmltopdf -e RS=fuwafuwapdf <image> sh /code/rust/tests/real/compare.sh
```

## wkhtmltopdf との違い・制約

### オプションの対応

snappy が渡すオプションは受け付けます（知らないオプションは警告を出して無視し、エラーにはしません）。

| 対応 | オプション |
|---|---|
| 使える | `--page-size` `--page-width` `--page-height` `--orientation` `--margin-*` `--header-left/center/right` `--footer-left/center/right`（`[page]` `[topage]` `[date]` `[time]` `[title]` など）`--header-font-size/name` `--footer-font-size/name` `--header-line` `--footer-line` `--header-spacing` `--footer-spacing` `--title` `--zoom` `--disable-smart-shrinking` `--print-media-type` `--viewport-size` `--encoding` `--user-style-sheet` `--enable-local-file-access` `--allow` `--quiet` `cover` 複数の入力ファイルの連結 |
| 黙って無視（意味がない） | `--javascript-delay` `--enable-javascript` `--no-stop-slow-scripts` `--dpi` `--image-dpi` `--image-quality`（画像は元のまま埋め込みます）など |
| 警告を出して無視 | `--header-html` `--footer-html`（代わりに `--footer-*` か CSS の `@page` を使う）`--toc` `--grayscale` `--cookie` `--custom-header` など |

### ローカルファイルの読み込み

wkhtmltopdf 0.12.6 と同じく、**文書からローカルのファイル（画像・CSS・フォント）は既定では読みません**。HTML と同じフォルダのファイルもです。読ませるときは `--enable-local-file-access`（laravel-snappy の設定によくある指定）か、`--allow <フォルダ>`（そのフォルダの中だけ）を付けます。`data:` URL と http(s) はいつでも読めます。

利用者が書いた HTML のような**信頼できない入力**を変換するときは、これだけでは足りません。http(s) で社内のサーバーにも届きますし、大きな表で CPU とメモリを使い切ることもできます。コンテナなどでネットワークとメモリを絞った環境で動かしてください。

### 見た目について

- **JavaScript は実行しません**（ECharts のグラフだけは上の書き方で描きます）。
- wkhtmltopdf と同じく、PDF は 0.8 倍に縮めて出します（smart shrinking）。等倍にするときは `--disable-smart-shrinking` を付けます。
- 用紙と余白はオプションで決まります（指定がなければ A4・10mm）。wkhtmltopdf と同じく、文書の `@page` の用紙・余白は使いません。
- メディアクエリは wkhtmltopdf と同じく画面用（`screen`）で判定し、PDF の幅の条件（`min-width` など）は `--viewport-size` を付けたときだけ効きます。`--print-media-type` で印刷用（`print`）になります。
- wkhtmltopdf（2012 年の WebKit）に無い CSS も使えます：Flexbox・Grid、`@page` の余白ボックス、`counter(pages)`、`:has()` など。ただしこれらは公式版では崩れるので、wkhtmltopdf と見比べる帳票では使わないでください。
- 文字の形（字詰め・ヒンティング）は少し違います。表の列の幅は、内容から自動で決めるときに数 px ずれることがあります。

### wkhtmltopdf に合わせるのをやめる（`--fuwafuwapdf-modern`）

既定では、見た目を wkhtmltopdf に近づけるために、今の CSS の仕様とは違う 2012 年の WebKit の動きにいくつか合わせています。新しく作る帳票を今の仕様どおりに組みたいときは、`--fuwafuwapdf-modern` を付けるか、環境変数 `FUWAFUWAPDF_MODERN=1` を設定します（snappy のようにオプション名を決め打ちする呼び出し元では、環境変数を使ってください）。PDF と画像の両方に効きます。

やめる合わせ込みは次のとおりです。

- 行の高さの端数の切り捨て（`line-height: 1.8` の 14px が 25px でなく 25.2px になります）
- 和文と和文のあいだの改行を空白として残すこと（今の仕様どおり空白なしでつながります）
- 表のセルの `max-width` を無視すること、表の列幅とセルの padding の WebKit 流の計算
- PDF でページ上端に接する余白を詰めること
- 画像で `var()` を無視すること

オプションの意味（用紙・余白、0.8 倍の縮小、メディアクエリの判定、`--zoom`・`--width`・`--height`、ローカルファイルの扱い）は wkhtmltopdf のままです。0.8 倍の縮小をやめるには、これまでどおり `--disable-smart-shrinking` を付けます。

## フォント

- フォントは wkhtmltopdf と同じく fontconfig で選びます（Linux）。文書が指定したフォントが無ければ、欧文は DejaVu Sans、和文は IPA ゴシックなど、入っているものに置き換わります。
- 日本語の帳票には `fonts-ipaexfont`（IPAex ゴシック・明朝）を入れておくのがおすすめです。
- `FUWAFUWAPDF_FONT`（または `--fuwafuwapdf-font`）にフォント名を指定すると、ヘッダー・フッターとフォント指定のない部分に使われます。文書の CSS の指定が優先されます。
- 文書のフォント指定を上書きしたいときは、`--user-style-sheet` で CSS を足してください（`!important` を付けると文書の指定に勝ちます）。

## 環境変数

| 変数 | 意味 |
|---|---|
| `FUWAFUWAPDF_FONT` | 既定のフォント（CSS の font-family の書き方）。`--fuwafuwapdf-font` と同じ |
| `FUWAFUWAPDF_CHART_FONT` | グラフだけのフォント。`--fuwafuwapdf-chart-font` と同じ |
| `FUWAFUWAPDF_MODERN` | `1` などにすると、wkhtmltopdf に合わせる動きをやめて今の CSS の仕様どおりに組みます。`--fuwafuwapdf-modern` と同じ |

## ソースから作る

```bash
cd rust
cargo build --release      # target/release/fuwafuwapdf と fuwafuwapdf-image
```

Rust 1.89 以上が要ります。v0.1.x の Python 版のソースは `fuwafuwapdf/` に残しています（今後は手を入れません）。

## 変更履歴

| 版 | 内容 |
|---|---|
| 0.2.3 | `--fuwafuwapdf-modern`（環境変数 `FUWAFUWAPDF_MODERN`）を追加：wkhtmltopdf に合わせる動きをやめて今の CSS の仕様どおりに組みます。画像で罫線や背景の端を画素にそろえ、線のにじみと交点のすき間をなくしました |
| 0.2.2 | 画像：セルの % の padding、セルの px の `max-width`、ページ下端までの描画、`--zoom` での行の高さ、`var()` の無視（`--fuwafuwapdf-css-var` で効かせられます）を wkhtmltoimage に合わせました。大きな画像を、描く大きさに縮めてから持つようにしてメモリを減らしました |
| 0.2.1 | 画像：`@media` の幅の判定を `--zoom` で割らずに画像の幅で行い、表のセル（`display: table-cell`）の `max-width` を WebKit と同じく無視するようにして、Bootstrap の段組みが崩れるのを直しました。和文と和文のあいだの改行を空白として残すようにしました。Alpine など musl の Linux 向けの wheel を追加しました |
| 0.2.0 | Rust 製のエンジン（Raikiri）に作り直し、1 つの実行ファイルにしました。Python・WeasyPrint・Node.js は要らなくなりました |
| 0.1.x | Python 版（WeasyPrint と Node.js を使用）。Windows では pip がこの最終版 0.1.9 を入れます |

## ライセンス

MIT ライセンスです（[LICENSE](LICENSE)）。実行ファイルに入っているクレートと Apache ECharts（Apache License 2.0）のライセンスは [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) にまとめています。Raikiri（fulgur）・shodo には wkhtmltopdf に合わせるための変更を加えており、変更したソースは `rust/vendor/` にあります。

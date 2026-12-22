# fuwafuwapdf

**wkhtmltopdf をそのまま置き換えて、Chromium より 18 倍軽い。HTML → PDF・画像の変換コマンド。**

- **snappy の `binary` を差し替えるだけ。** 引数は wkhtmltopdf と同じです。
- **見た目も wkhtmltopdf と同じ。** 公式版 0.12.6.1 と実務の帳票で突き合わせ、文字の 95% が 1.5mm 以内に収まります。
- **ブラウザなしで軽い。** 請求書 1 枚のメモリは 28MB（Chromium は 519MB、wkhtmltopdf は 38MB）。Python も Node.js も要りません。
- **画像も作れる。** `fuwafuwapdf-image` が wkhtmltoimage の代わりになります。

## インストール

```bash
pip install fuwafuwapdf
```

Linux では fontconfig とフォントを入れておきます。

```bash
sudo apt install fontconfig fonts-ipaexfont   # Alpine なら apk add fontconfig font-noto-cjk
```

対応：Linux（x86_64・arm64、glibc・musl）、macOS（Intel・Apple シリコン）。Windows では Python 版の 0.1.9 が入ります。

## Laravel（snappy）で使う

```bash
sudo python3 -m venv /opt/fuwafuwapdf
sudo /opt/fuwafuwapdf/bin/pip install fuwafuwapdf
```

```php
// config/snappy.php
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

`PDF::loadView()` も `setOption()` も、今のコードのまま動きます。

## コマンドで使う

```bash
fuwafuwapdf in.html out.pdf
fuwafuwapdf --page-size A4 --orientation Landscape --footer-center "[page] / [topage]" in.html out.pdf
fuwafuwapdf-image --width 800 --format jpg in.html out.jpg
```

## グラフ（ECharts）

文書の JavaScript は実行しません。グラフは ECharts の option を JSON で書けば、SVG にして埋め込みます。

```html
<script type="application/x-echarts" data-width="600" data-height="300">
{
  "xAxis": { "type": "category", "data": ["1月", "2月", "3月"] },
  "yAxis": { "type": "value" },
  "series": [{ "type": "bar", "data": [120, 200, 150] }]
}
</script>
```

Blade なら `{!! json_encode($option, JSON_UNESCAPED_UNICODE) !!}` で書けます。JSON なので `formatter` には関数でなく `"{b}: {c}件"` のような文字列を使います。

## wkhtmltopdf との違い

- `--header-html`・`--footer-html`・`--toc` は使えません（警告を出して無視します）。ヘッダーとフッターは `--header-center` などの文字の指定で書きます。
- ローカルの画像や CSS は、wkhtmltopdf と同じく `--enable-local-file-access` か `--allow <フォルダ>` を付けたときだけ読みます。
- Flexbox・Grid・`:has()` なども使えます。ただし公式版では崩れるので、両方で出す帳票には使わないでください。
- 縦書き（`writing-mode`）には対応していません。

信頼できない HTML を変換するときは、ネットワークとメモリを絞ったコンテナで動かしてください。

### 今の CSS どおりに組む

`--fuwafuwapdf-modern`（または環境変数 `FUWAFUWAPDF_MODERN=1`）を付けると、行の高さの切り捨てや表の列幅の計算など、wkhtmltopdf に合わせている動きをやめます。新しく作る帳票向けです。

## 環境変数

| 変数 | 意味 |
|---|---|
| `FUWAFUWAPDF_FONT` | 既定のフォント（例：`"IPAexGothic", sans-serif`） |
| `FUWAFUWAPDF_CHART_FONT` | グラフのフォント |
| `FUWAFUWAPDF_MODERN` | `1` で `--fuwafuwapdf-modern` と同じ |

## ソースから作る

```bash
cd rust && cargo build --release
```

Rust 1.89 以上が要ります。帳票の見た目の比較は `rust/tests/real/compare.sh` で回せます。

## 変更履歴

- **0.2.3** `--fuwafuwapdf-modern` を追加。画像の罫線がにじまないようにした
- **0.2.2** 画像の表・行の高さ・`var()` を wkhtmltoimage に合わせた。大きな画像のメモリを減らした
- **0.2.1** 画像で Bootstrap の段組みが崩れるのを直した。Alpine 向けの wheel を追加
- **0.2.0** Rust で作り直し、1 つの実行ファイルにした
- **0.1.x** Python 版（WeasyPrint・Node.js を使用）

## ライセンス

MIT（[LICENSE](LICENSE)）。同梱しているライブラリのライセンスは [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) に、wkhtmltopdf に合わせるために手を入れたソースは `rust/vendor/` にあります。

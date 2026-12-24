# fuwafuwapdf

[English](README.md) · [説明ページ](https://ny-an.github.io/fuwafuwapdf/)

**wkhtmltopdf をそのまま置き換えて、Chromium より 19 倍軽い。HTML → PDF・画像の変換コマンド。**

今の帳票は `binary` を差し替えるだけで同じ見た目のまま出ます。そのうえで、wkhtmltopdf では崩れる Flexbox や Grid が使えます。

| | wkhtmltopdf | fuwafuwapdf |
|---|:-:|:-:|
| snappy から呼ぶ・今のテンプレートを使う | ○ | ○ |
| Flexbox・Grid | × | ○ |
| CSS 変数・`calc()`・`:has()`・`transform` | × | ○ |
| PNG・JPG・BMP に変換 | ○ | ○ |
| 請求書 1 枚のメモリ（Chromium は 531MB） | 40MB | **27MB** |
| 開発 | 2023 年に終了 | 継続中 |
| JavaScript の実行 | ○ | ×（グラフは [ECharts](#グラフecharts) で描けます） |
| `--header-html`・`--footer-html` | ○ | ○ |
| 目次（`toc`）・しおり | ○ | ○ |

見た目は wkhtmltopdf 0.12.6.1 と実務の帳票 8 種で突き合わせ、どれも文字の 95% が 1.5mm 以内に収まっています。

## インストール

```bash
pip install fuwafuwapdf
```

Linux では fontconfig とフォントを入れておきます。

```bash
sudo apt install fontconfig fonts-ipaexfont   # Alpine なら apk add fontconfig font-noto-cjk
```

対応：Linux（x86_64・arm64、glibc・musl）、macOS（Intel・Apple シリコン）、Windows（x86_64）。

Windows で追加に入れるものはありません。フォントの指定がない文字は、Windows 用の wkhtmltopdf と同じく Times New Roman と MS UI Gothic で出ます。

### Docker

2 つのコマンドと、欧文・日本語のフォントが入ったイメージです（x86_64・arm64）。

```bash
docker run --rm -i ghcr.io/ny-an/fuwafuwapdf - - < in.html > out.pdf
docker run --rm -u "$(id -u):$(id -g)" -v "$PWD:/work" ghcr.io/ny-an/fuwafuwapdf in.html out.pdf
```

自分の Debian・Ubuntu のイメージに足すなら、コマンドをコピーして、fontconfig とフォントを入れます。

```dockerfile
COPY --from=ghcr.io/ny-an/fuwafuwapdf /usr/local/bin/ /usr/local/bin/
```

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

Windows では `py -m venv C:\fuwafuwapdf` と `C:\fuwafuwapdf\Scripts\pip install fuwafuwapdf` で入れ、`binary` に `C:\fuwafuwapdf\Scripts\fuwafuwapdf.exe` と `fuwafuwapdf-image.exe` を指定します。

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

## 今の CSS で組む

Flexbox・Grid・`:has()` は、何も付けなくても使えます。画像で CSS 変数を使うときは `--fuwafuwapdf-css-var` を付けます。

新しく作る帳票には `--fuwafuwapdf-modern`（または環境変数 `FUWAFUWAPDF_MODERN=1`）がおすすめです。行の高さや表の列幅も、古い WebKit ではなく今の CSS の仕様どおりに組み、`position: fixed` は全ページに出ます。

## 移行するときに

- `--header-html`・`--footer-html` はそのまま使えます。ページ番号や日付は、クラスが `page`・`topage`・`date` などの要素に入ります。ほかのスクリプトは動きません。
- 目次（`toc`）、しおり、`--cookie`、`--custom-header`、`--page-offset`、`--copies`、`--grayscale` なども使えます。目次の見た目を変える `--xsl-style-sheet` には対応していません。対応していないオプションは、警告を出して無視します。
- ローカルの画像や CSS を読むには、wkhtmltopdf と同じく `--enable-local-file-access` か `--allow <フォルダ>` を付けます。
- 信頼できない HTML は、ネットワークとメモリを絞ったコンテナで変換してください。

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

- **0.4.1** 長い表を区切って組み、できたページから書き出すようにした。5000 行の表のメモリは約 3 分の 1 に、数ページの帳票は約 8% 速くなった。長い表では、ページの下端にちょうど収まる行で改ページが 1 行変わることがある
- **0.4.0** 64 bit の Windows に対応し、見た目を Windows 用の wkhtmltopdf に合わせた。数ページの帳票は約 1 割速く、長い表のメモリは約 2 割減った
- **0.3.0** 目次（`toc`）、複数の入力のしおり、`--cookie`・`--copies` などのオプションに対応。用紙より広い表は wkhtmltopdf と同じ割合で縮む。入力欄・箇条書き・斜体の見た目を合わせた。長い表のメモリを約 1 割減らした。Docker イメージを追加
- **0.2.4** `--header-html`・`--footer-html` に対応。`position: fixed` を wkhtmltopdf と同じく 1 回だけ出すようにした。リンクの範囲を文字に合わせた。長い表の時間を半分にした
- **0.2.3** `--fuwafuwapdf-modern` を追加。画像の罫線がにじまないようにした
- **0.2.2** 画像の表・行の高さ・`var()` を wkhtmltoimage に合わせた。大きな画像のメモリを減らした
- **0.2.1** 画像で Bootstrap の段組みが崩れるのを直した。Alpine 向けの wheel を追加
- **0.2.0** Rust で作り直し、1 つの実行ファイルにした
- **0.1.x** Python 版（WeasyPrint・Node.js を使用）

## ライセンス

MIT（[LICENSE](LICENSE)）。同梱しているライブラリのライセンスは [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) に、wkhtmltopdf に合わせるために手を入れたソースは `rust/vendor/` にあります。

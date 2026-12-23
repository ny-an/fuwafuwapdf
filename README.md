# fuwafuwapdf

[日本語](https://github.com/ny-an/fuwafuwapdf/blob/main/README.ja.md) · [Website](https://ny-an.github.io/fuwafuwapdf/en.html)

**Replaces wkhtmltopdf as is, with 18x less memory than Chromium. A command that turns HTML into PDF and images.**

Swap the `binary` and your current documents come out looking the same. On top of that, you can use the Flexbox and Grid that wkhtmltopdf breaks.

| | wkhtmltopdf | fuwafuwapdf |
|---|:-:|:-:|
| Works with Laravel snappy and your current templates | ✓ | ✓ |
| Flexbox, Grid | ✗ | ✓ |
| CSS variables, `calc()`, `:has()`, `transform` | ✗ | ✓ |
| PNG, JPG, BMP output | ✓ | ✓ |
| Memory for a one-page invoice (Chromium: 519 MB) | 38 MB | **28 MB** |
| Development | Ended in 2023 | Active |
| Runs JavaScript | ✓ | ✗ (charts work through [ECharts](#charts-echarts)) |
| `--header-html`, `--footer-html` | ✓ | ✓ |
| Table of contents (`toc`), bookmarks | ✓ | ✓ |

We compared 8 real-world business documents with the official wkhtmltopdf 0.12.6.1. In every one, 95% of the characters land within 1.5 mm of the original.

## Install

```bash
pip install fuwafuwapdf
```

On Linux, also install fontconfig and a font.

```bash
sudo apt install fontconfig fonts-dejavu   # Alpine: apk add fontconfig font-dejavu
```

For Japanese, Chinese or Korean text, add `fonts-noto-cjk` (Alpine: `font-noto-cjk`).

Runs on Linux (x86_64 and arm64, glibc and musl), macOS (Intel and Apple silicon) and Windows (x86_64).

On Windows there is nothing else to install. Text without a font of its own comes out in Times New Roman and MS UI Gothic, as in wkhtmltopdf for Windows.

### Docker

The image has both commands and fonts for Latin and Japanese text (x86_64 and arm64).

```bash
docker run --rm -i ghcr.io/ny-an/fuwafuwapdf - - < in.html > out.pdf
docker run --rm -u "$(id -u):$(id -g)" -v "$PWD:/work" ghcr.io/ny-an/fuwafuwapdf in.html out.pdf
```

To add the commands to your own Debian or Ubuntu image, copy them and install fontconfig and fonts there.

```dockerfile
COPY --from=ghcr.io/ny-an/fuwafuwapdf /usr/local/bin/ /usr/local/bin/
```

## Use it with Laravel snappy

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

On Windows, `py -m venv C:\fuwafuwapdf` and `C:\fuwafuwapdf\Scripts\pip install fuwafuwapdf` put the commands at `C:\fuwafuwapdf\Scripts\fuwafuwapdf.exe` and `fuwafuwapdf-image.exe`.

`PDF::loadView()`, `setOption()` and the rest of your code stay as they are.

## Use it from the command line

```bash
fuwafuwapdf in.html out.pdf
fuwafuwapdf --page-size A4 --orientation Landscape --footer-center "[page] / [topage]" in.html out.pdf
fuwafuwapdf-image --width 800 --format jpg in.html out.jpg
```

## Charts (ECharts)

fuwafuwapdf does not run the page's JavaScript. For charts, write the ECharts option as JSON and it is embedded as SVG.

```html
<script type="application/x-echarts" data-width="600" data-height="300">
{
  "xAxis": { "type": "category", "data": ["Jan", "Feb", "Mar"] },
  "yAxis": { "type": "value" },
  "series": [{ "type": "bar", "data": [120, 200, 150] }]
}
</script>
```

In Blade, write `{!! json_encode($option, JSON_UNESCAPED_UNICODE) !!}`. Because it is JSON, `formatter` takes a string such as `"{b}: {c}"`, not a function.

## Modern CSS

Flexbox, Grid and `:has()` work with no extra options. To use CSS variables in images, add `--fuwafuwapdf-css-var`.

For new documents, use `--fuwafuwapdf-modern` (or set `FUWAFUWAPDF_MODERN=1`). Line heights and table columns then follow today's CSS instead of wkhtmltopdf's old WebKit, and `position: fixed` appears on every page.

## Moving from wkhtmltopdf

- `--header-html` and `--footer-html` work as they are. Page numbers and dates go into elements of class `page`, `topage`, `date` and so on; other scripts do not run.
- The table of contents (`toc`), bookmarks, `--cookie`, `--custom-header`, `--page-offset`, `--copies`, `--grayscale` and others work too. `--xsl-style-sheet`, which restyles the table of contents, does not. Options that are not supported are ignored with a warning.
- To read local images and CSS, add `--enable-local-file-access` or `--allow <folder>`, as in wkhtmltopdf.
- Convert untrusted HTML in a container with limited network and memory.

## Environment variables

| Variable | Meaning |
|---|---|
| `FUWAFUWAPDF_FONT` | Default font, e.g. `"DejaVu Sans", sans-serif` |
| `FUWAFUWAPDF_CHART_FONT` | Font for charts |
| `FUWAFUWAPDF_MODERN` | `1` is the same as `--fuwafuwapdf-modern` |

## Build from source

```bash
cd rust && cargo build --release
```

Needs Rust 1.89 or later. `rust/tests/real/compare.sh` runs the comparison with wkhtmltopdf.

## Changelog

- **0.4.1** Long tables are laid out and written a part at a time: a table of 5000 rows takes about a third of the memory. Documents of a few pages take about 8% less time. In long tables, a page break can move by one row where a row just fits the page
- **0.4.0** Added a wheel for 64-bit Windows, whose pages match wkhtmltopdf for Windows. Documents of a few pages take about 10% less time, and long tables about 20% less memory
- **0.3.0** Added `toc`, bookmarks across several inputs, and options such as `--cookie` and `--copies`. Tables wider than the page shrink as in wkhtmltopdf. Form fields, lists and italics look the same too. Long tables take about 10% less memory. Added a Docker image
- **0.2.4** Added `--header-html` and `--footer-html`. `position: fixed` appears once, as in wkhtmltopdf. Link areas fit their text. Long tables take half the time
- **0.2.3** Added `--fuwafuwapdf-modern`. Borders in images are no longer blurred
- **0.2.2** Tables, line heights and `var()` in images now match wkhtmltoimage. Large pictures use less memory
- **0.2.1** Fixed Bootstrap grids breaking in images. Added wheels for Alpine
- **0.2.0** Rewritten in Rust as a single binary
- **0.1.x** Python version (WeasyPrint and Node.js)

## License

MIT ([LICENSE](https://github.com/ny-an/fuwafuwapdf/blob/main/LICENSE)). Licenses of the bundled libraries are in [THIRD-PARTY-NOTICES.md](https://github.com/ny-an/fuwafuwapdf/blob/main/THIRD-PARTY-NOTICES.md). The sources we changed to match wkhtmltopdf are in `rust/vendor/`.

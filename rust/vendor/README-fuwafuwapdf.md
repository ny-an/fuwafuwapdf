# Vendored crates

`fulgur-raikiri/` is fulgur's Raikiri backend (https://github.com/fulgur-rs/fulgur,
MIT OR Apache-2.0) at rev 66336b11e023e6be10082b1280fad951430c1d00, with these
changes, to be proposed upstream:

- `Cargo.toml`: workspace fields written out, `fulgur-core` from git.
- `src/paint/mod.rs` `paint_glyph_run`: draw synthetic bold (stroke the
  outlines) when Raikiri reports `synthesis.embolden`.

`shodo/` is shodo 0.0.50 from crates.io, with this change:

- `src/font/metrics.rs` `rounded`: whole-pixel ascent and descent are
  measured at the nearest whole font size and rounded up, as WebKit in
  wkhtmltopdf (Qt) does (Blink rounds to the nearest at the exact size).

- `fulgur-raikiri/src/paint/mod.rs` `paint_box`: the borders of a cell of a
  table with `border-collapse: collapse` are centred on the cell's edges
  (its grid lines) instead of painted inside the cell, so the border between
  two cells is one width, not two, as in WebKit.

`../assets/echarts/echarts.min.js` is ECharts 6.1.0 (Apache-2.0, with its
`LICENSE` and `NOTICE` beside it), unchanged. It is built into the binary and
run in QuickJS (rquickjs) to draw `<script type="application/x-echarts">`
charts as SVG, as the Python version does with Node.js.

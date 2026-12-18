# Vendored crates

`fulgur-raikiri/` is fulgur's Raikiri backend (https://github.com/fulgur-rs/fulgur,
MIT OR Apache-2.0) at rev 66336b11e023e6be10082b1280fad951430c1d00, with these
changes, to be proposed upstream:

- `Cargo.toml`: workspace fields written out, `fulgur-core` from git.
- `src/paint/mod.rs` `paint_glyph_run`: draw synthetic bold (stroke the
  outlines) when Raikiri reports `synthesis.embolden`.

`shodo/` is shodo 0.0.50 from crates.io, with this change:

- `src/font/metrics.rs` `rounded`: whole-pixel ascent and descent round up,
  as WebKit does (Blink rounds to the nearest).

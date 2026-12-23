# Vendored crates

`fulgur-raikiri/` is fulgur's Raikiri backend (https://github.com/fulgur-rs/fulgur,
MIT OR Apache-2.0) at rev 66336b11e023e6be10082b1280fad951430c1d00, with these
changes, to be proposed upstream:

- `Cargo.toml`: workspace fields written out, `fulgur-core` from git.
- `src/paint/mod.rs` `paint_glyph_run`: draw synthetic bold (stroke the
  outlines) when Raikiri reports `synthesis.embolden`.

- `src/web.rs` (new, with `ureq`), `src/bundle.rs` `Sandbox::fetch_one_hop`
  and `Source::Remote` / `render_html_at_url` in `src/lib.rs`: `http:` and
  `https:` resources are fetched (30 s, 64 MiB each, redirects one hop at a
  time through Raikiri), and a document fetched from a URL resolves its
  references against it with no local file readable, as in wkhtmltopdf.

- `src/web.rs` `LOCAL_FILES` / `fetch_local`: when set, `file:` resources
  follow wkhtmltopdf's `--enable-local-file-access` / `--allow` rules
  instead of fulgur's "the document's own directory" rule.

`raikiri-style/` is raikiri-style 0.0.11 from crates.io, without its tests and
benches. Changed:

- `src/lib.rs`: `pub static WK_MEDIA` (OnceLock<MediaContext>).
- `src/media.rs` `MediaCondition::matches`: when `WK_MEDIA` is set, media
  queries are evaluated against it instead of the layout's (print) context.
  wkhtmltopdf uses screen media and a zero-sized viewport for PDFs (or
  `--viewport-size`), print media with `--print-media-type`.

`shodo/` is shodo 0.0.50 from crates.io, with this change:

- `src/font/metrics.rs` `rounded`: whole-pixel ascent and descent are
  measured at the nearest whole font size and rounded up, as WebKit in
  wkhtmltopdf (Qt) does (Blink rounds to the nearest at the exact size).

- `fulgur-raikiri/src/paint/mod.rs` `paint_box`: the borders of a cell of a
  table with `border-collapse: collapse` are centred on the cell's edges
  (its grid lines) instead of painted inside the cell, so the border between
  two cells is one width, not two, as in WebKit.

- `src/lib.rs` `WK_INTEGER_LINE_HEIGHT`, read in `src/line/metrics.rs`
  `font_extents`: a `line-height` other than `normal` is cut to whole CSS
  pixels, as WebKit 2012 did (`1.8` at 14px gives 25px lines). Off unless
  the binary turns it on.

`raikiri-dom/` is raikiri-dom 0.0.11 from crates.io (MIT OR Apache-2.0),
without its tests, benches and examples, with these changes, each behind a
switch in `src/lib.rs` that only fuwafuwapdf's binaries turn on:

- `WK_PAGE_TOP_MARGINS` (PDF only): the block-start margins that touch the
  top of a page are truncated at the start of the document
  (`layout/page_pipeline/leading_margins.rs`) and after a forced break
  (`layout/page_pipeline/pagination_state.rs`, `landing_top` and the
  `TransitionLanding`), not only after an unforced break, as wkhtmltopdf does.
- `WK_FIXED_TABLE_WIDTHS` (PDF and image): in a `table-layout: fixed` table a
  cell's `width` is its whole width, padding and border included
  (`layout/table.rs` `normalize_fixed_cells`), as in WebKit 2012.

`raikiri-style` also has `WK_CELL_MAX_WIDTH`: a percentage `max-width` on a
table cell computes as `none` (`specified.rs`), as WebKit ignores it, and a
length one limits what the cell asks of its column but not its content
(`raikiri-dom` `layout/table.rs` `layout_capped_cell_contents`). And
`WK_IGNORE_VAR` (image only, unless `--fuwafuwapdf-css-var`): a declaration
that uses `var()` is dropped as invalid (`rule.rs`
`parse_declaration_value_in_context`), as WebKit 2012 does. `shodo` also has
`WK_KEEP_WIDE_BREAK`: a segment break between two wide characters stays a
space (`analysis/whitespace_context.rs`), as in WebKit, and `WK_PIXEL_SCALE`
(image: the `--zoom`): `WK_INTEGER_LINE_HEIGHT` cuts to whole device pixels,
as wkhtmltoimage lays a zoomed page out in device pixels.

`raikiri-dom` also has `WK_CELL_PADDING_BASIS` (PDF and image): the
percentage padding of a table cell resolves against the table's width
(`layout/table.rs` `wk_cell_padding_overrides`), its containing block in
WebKit 2012, not the cell's; and `WK_VIEWPORT_HEIGHT` (image with
`--height`): the initial containing block, `position: fixed` and the
quirks-mode body take that height while the one page is laid out longer
(`layout/page_pipeline.rs` `prepare_page_root`), so a box across the foot of
the image is cut there, not split onto another page.

`fulgur-raikiri` also has `WK_IMAGE_SCALE` (image: the `--zoom`): a raster
picture larger than it is drawn is reduced to the pixels it covers in the
output, by area average, before it goes into the page
(`src/paint/raster.rs` `RasterCache::reduced`), so the full picture is not
converted and rasterised again.

In an image, `fulgur-raikiri` puts the edges of each box (background and
border) on the image's pixel grid (`paint/mod.rs` `wk_snap`, while
`WK_IMAGE_SCALE` is set), as WebKit 2012 paints boxes: borders stay whole
device pixels and touching boxes leave no seam.

`WK_FIXED_ONCE` (PDF): `raikiri-dom` draws a `position: fixed` box once, where
it lies in the document, as WebKit 2012 cuts one long page into sheets
(`layout/page_pipeline/source_walk.rs`), and gives the boxes placed against the
initial containing block, fixed or absolute, the height of the whole document
(`layout/page_pipeline.rs` `document_height_for_positioned`). That height is
known once the pages are laid out, so a document with such a box placed by
`bottom` or a percentage is laid out twice. A fixed box below the end of
the document adds no page (`in_wk_fixed_box`).

Switches for wkhtmltopdf's own options, off unless the option is given:

- `raikiri-style` `WK_MIN_FONT_SIZE` (`--minimum-font-size`): no computed
  font size is smaller, zero aside (`specified.rs`).
- `fulgur-raikiri` `GRAYSCALE` (`--grayscale`): every colour and picture is
  drawn in the grey Qt makes of it (`paint/mod.rs` `drawn`); `NO_IMAGES`
  (`--no-images`): no picture is loaded (`bundle.rs`); `REQUEST_OPTIONS`
  (`web.rs`): cookies, headers, login, POST fields and proxy.

Changes that no switch controls:

- Links (`raikiri-dom` `layout/page_pipeline/link_events.rs`,
  `page_projection.rs` `place_inline_links`, `page_projection/text_runs.rs`
  `inline_box_rects`): the area of a link in a line of text is its own part of
  each line, not the whole width of the paragraph, and a link that is a box
  (a block, an inline-block, a block inside the anchor) is clickable all over.
  `fulgur-raikiri` (`paint/navigation.rs` `links`) writes one annotation per
  line.
- Fixed boxes (`page_projection/text_runs.rs` `paint_shift`,
  `layout/page_pipeline/source_walk.rs`): the text of a `position: fixed` box
  placed by a percentage, or by neither inset of an axis, is drawn where its
  box is, not left out; a box with neither `top` nor `bottom` whose place in
  the flow is past the first page takes its place on that page.
- Boxes placed by their insets (`layout/page_pipeline.rs`
  `placed_against_another`): such a box stays where it is when the lines of
  the paragraph it stands in move to a later page.
- Long tables (`layout/page_pipeline.rs` `any_nearest_box_before`,
  `paint_rules/negative_levels.rs`): no walk over all the rows before each
  cell, nor over the whole document for each page when no `z-index` is
  negative.
- `fulgur-raikiri` `WK_SLANT` and `paint/mod.rs` `paint_glyph_run`: a font
  without an italic is slanted when it is painted, by 0.3 as Qt does when
  the flag is on, and by the angle the shaper reports otherwise.
- Memory of long tables: `shodo` `line/range.rs` and
  `line/spacing_summary.rs` allocate their tables at their exact size, with
  positions as `u32`; `raikiri-dom` `page_projection/paint_order/structure.rs`
  keeps at most `KEPT_STRUCTURES` paint structures.
- `fulgur-raikiri` `paint/extent.rs` and `CONTENT_WIDTH`: how wide the content
  of the pages is against the page area, found while they are painted, for
  smart shrinking, and `WK_PAGE_AREA`: cut at the sides of the page area.
  `raikiri-style` `ComputedValues::is_fixed` serves it.
- `fulgur-raikiri` `src/lib.rs` `Renderer::render_html_measured`: also gives
  the height of the body, for the margin a `--header-html` page needs.

- Speed and memory, with the same result:
  - `raikiri-style` `cascade/inherit.rs` `SHARED_PARENTS`: each depth keeps the
    children of the last eight parents, not of one, to share computed values
    with, so the text of a table with a few kinds of columns shares them.
  - `raikiri-style` `SKIP_ELEMENT_CASCADE`, set by `fulgur-raikiri`
    (`src/lib.rs` `with_layout`) while a document is parsed: raikiri-html
    cascades it then and again when it is laid out, and only the second is
    used.
  - `raikiri-dom` `layout/ifc/assign.rs` `BUILD_BATCH`: paragraphs are built
    512 at a time, not all their builders before the first is shaped.
  - `shodo` `line/range.rs` `WidthIndex`, `Paragraph::release_line_tables`,
    called by `raikiri-dom` (`layout/dispatch.rs`, `layout/ifc/boxes.rs`): the
    tables for breaking a paragraph into lines are there only meanwhile.
  - `shodo` `mapping.rs` `text_to_dom`: a paragraph of a few parts is looked
    through without an index.

`raikiri-html/` is raikiri-html 0.0.11 from crates.io (MIT OR Apache-2.0),
without its tests, benches and examples. Changed, for long tables drawn a
window of rows at a time:

- `src/render/row_windows.rs` (new): a document with a table of many rows is
  cascaded whole, then laid out some 2,000 cells at a time. A window is a copy
  of the part of the document it lays out. The next one begins with the row
  that the one before has at the top of a page, and both lay that page out: if
  they do not place everything on it alike, or something in the document could
  depend on rows left out, the document is laid out whole as before.
- `src/document_layout/row_windows.rs` (new) `layout_in_row_windows` hands the
  pages of each window to a `PageSink`, and `document_layout/streaming.rs`
  `deliver_window`, `StreamSummary::of_windows` do so with what streaming has.
- `src/render/first_page.rs` `probe_first_window`: the first page's `@page`
  context is found with the first window.
- `raikiri-dom` `layout/table.rs` `TableColumnMeasurements`,
  `MeasuredTableColumns`, `FixedTableColumns` and `Document::window_columns`:
  the columns of a window are as wide as those of the whole table, which are
  measured before, a window at a time too.
- `fulgur-raikiri` `src/stream.rs` `render_in_row_windows` paints them with the
  sink of its streaming renderer, for documents with `RenderOptions::row_windows`
  cells in long tables (6,000, or none for images).

`fontique/` is fontique 0.11.1 from crates.io (Apache-2.0 OR MIT), without its
examples, with this change: with fontconfig, the fonts of a generic family are
looked up when a document first asks for that family, not those of all eight
at the start (`backend/fontconfig.rs` `generic`, `collection/mod.rs`).

Only on Windows, to match wkhtmltopdf for Windows (Qt 4 on GDI). Without
`shodo::windows::FONTS`, which `../src/windows.rs` sets there, nothing changes:

- `shodo` `src/windows.rs` (new) and `font/matching.rs`: fonts for characters
  that the element's fonts lack, tried before and after the one DirectWrite
  proposes (it proposes none for `①` or `〜`); what `monospace`, `Helvetica`,
  `Times` and `Courier` are; and GDI's family names (`Yu Gothic Medium`,
  `Arial Black`), which DirectWrite does not know as families.
- `shodo` `font/metrics.rs`: line heights from the `OS/2` Windows metrics and
  the `VDMX` table, as GDI's `GetTextMetrics` gives them, and
  `shape/window.rs`: glyphs a whole number of pixels apart.
- `fulgur-raikiri` `WK_GDI_BOLD` and `paint/mod.rs` `paint_glyph_run`: a
  synthetic bold widens the glyphs to the left only.
- `fulgur-raikiri` `src/bundle.rs` `drive_file`: `C:\a.png` and `C:/a.png` in
  a document are local files, not URLs of a scheme `c`.

`../assets/echarts/echarts.min.js` is ECharts 6.1.0 (Apache-2.0, with its
`LICENSE` and `NOTICE` beside it), unchanged. It is built into the binary and
run in QuickJS (rquickjs) to draw `<script type="application/x-echarts">`
charts as SVG, as the Python version does with Node.js.

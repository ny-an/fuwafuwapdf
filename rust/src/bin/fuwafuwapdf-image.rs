//! fuwafuwapdf-image (Rust): a wkhtmltoimage-compatible command line.
//!
//!     fuwafuwapdf-image [OPTIONS] <input.html|-> <output.png|jpg|bmp|->
//!
//! Like wkhtmltoimage, the image is `--width` pixels wide (default 1024) and
//! as tall as the content, unless `--height` is given. `--zoom` enlarges the
//! content inside that size.
//!
//! The HTML is laid out by Raikiri as one tall PDF page, and that page is
//! rasterised with hayro, all in this binary. To find where the content
//! ends without a layout API, a coloured block is put after `<body>`
//! (`html::after`): the image ends where that block starts.

use std::io::Write;
use std::process::ExitCode;

use fuwafuwapdf::options::{self, UsageError};
use fuwafuwapdf::{config, inject_head, page_css, read_input, title_of, warner};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::page::Page;
use hayro::vello_cpu::color::{AlphaColor, Srgb};
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::{TRANSPARENT, WHITE};
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings, render_into};

/// Measuring page: a page this tall holds any realistic screenshot.
const MEASURE_HEIGHT: f32 = 30000.0;
/// The end marker: a block of this colour and height after the body.
const MARK: [u8; 3] = [0x13, 0xfe, 0x31];
const MARK_PX: u32 = 24;
/// The measuring raster is this many times smaller than the image.
const COARSE: f32 = 8.0;

const IMAGE_OPTS: &[&str] = &[
    "width", "height", "format", "quality", "zoom", "crop-x", "crop-y", "crop-w", "crop-h",
    "transparent", "disable-smart-width", "enable-smart-width", "fuwafuwapdf-css-var",
];

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // Fixed table columns as wkhtmltoimage sizes them.
    raikiri_dom::WK_FIXED_TABLE_WIDTHS.store(true, std::sync::atomic::Ordering::Relaxed);
    raikiri_dom::WK_CELL_PADDING_BASIS.store(true, std::sync::atomic::Ordering::Relaxed);
    raikiri_style::WK_CELL_MAX_WIDTH.store(true, std::sync::atomic::Ordering::Relaxed);
    shodo::WK_INTEGER_LINE_HEIGHT.store(true, std::sync::atomic::Ordering::Relaxed);
    shodo::WK_KEEP_WIDE_BREAK.store(true, std::sync::atomic::Ordering::Relaxed);
    match run(&argv) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fuwafuwapdf-image: {e}");
            ExitCode::from(1)
        }
    }
}

fn int(opts: &options::Opts, name: &str, default: u32, minimum: u32) -> Result<u32, UsageError> {
    let Some(v) = opts.value(name) else { return Ok(default) };
    let n: u32 = v
        .trim()
        .parse()
        .map_err(|_| UsageError(format!("--{name} needs a number, not \"{v}\"")))?;
    if n < minimum {
        return Err(UsageError(format!("--{name} must be at least {minimum}")));
    }
    Ok(n)
}

fn run(argv: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let opts = options::parse(argv)?;
    if opts.flag("version") {
        println!("fuwafuwapdf-image {} (Raikiri)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if opts.flag("help") || opts.flag("extended-help") {
        println!("usage: fuwafuwapdf-image [OPTIONS] <input.html|-> <output.png|jpg|bmp|->");
        return Ok(());
    }
    if opts.positional.len() != 2 {
        return Err(UsageError("needs an input and an output".into()).into());
    }
    // wkhtmltoimage (WebKit 2012) drops declarations that use var();
    // --fuwafuwapdf-css-var keeps them.
    fuwafuwapdf::set_css_var(opts.flag("fuwafuwapdf-css-var"));
    let warn = warner(opts.flag("quiet"), "fuwafuwapdf-image");
    for name in opts.unsupported_except(IMAGE_OPTS) {
        warn(&format!("--{name} is not supported (ignored)"));
    }
    let (input, output) = (&opts.positional[0], &opts.positional[1]);
    let ext = std::path::Path::new(output)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    let format = opts.value("format").unwrap_or(if ext.is_empty() { "png" } else { ext }).to_lowercase();
    if !matches!(format.as_str(), "png" | "jpg" | "jpeg" | "bmp") {
        return Err(UsageError(format!("unsupported format \"{format}\" (use bmp, jpeg, jpg, png)")).into());
    }
    let zoom: f32 = match opts.value("zoom") {
        Some(z) => z
            .trim()
            .parse()
            .ok()
            .filter(|z: &f32| z.is_finite() && *z > 0.0)
            .ok_or_else(|| UsageError(format!("--zoom needs a positive number, not \"{z}\"")))?,
        None => 1.0,
    };
    // --width and --height are output pixels; the page is laid out at that
    // size divided by the zoom.
    let out_width = int(&opts, "width", 1024, 1)?;
    let out_height = int(&opts, "height", 0, 0)?;
    let transparent = opts.flag("transparent") && format == "png";

    let (source, base) = read_input(input, opts.value("encoding"))?;
    let source = fuwafuwapdf::with_charts(source, opts.value("fuwafuwapdf-chart-font"))?;
    let (source, legacy) = fuwafuwapdf::legacy::rewrite(&source);
    let title = title_of(&source);
    if let Some(why) = fuwafuwapdf::missing_fonts() {
        warn(why);
    }
    fuwafuwapdf::set_local_file_access(&opts);
    // wkhtmltoimage judges width media queries by the output width, zoom or not.
    fuwafuwapdf::set_image_media(out_width as f32, out_height as f32);
    let font_css = fuwafuwapdf::default_font_css(&opts);
    let user_css = fuwafuwapdf::user_style_sheet(opts.value("user-style-sheet"))?;
    // A zoomed page is laid out in device pixels, so whole-pixel line heights
    // and font metrics are whole device pixels.
    shodo::WK_PIXEL_SCALE.store(zoom.to_bits(), std::sync::atomic::Ordering::Relaxed);
    // A picture larger than it is drawn goes into the page at the size it
    // covers in the image, so the full one is not held twice more.
    fulgur_raikiri::WK_IMAGE_SCALE.store(zoom.to_bits(), std::sync::atomic::Ordering::Relaxed);
    // With --height, the viewport is that tall, but the page is laid out
    // longer, so that a box across the foot of the image is cut there as in
    // wkhtmltoimage rather than split onto another page.
    if out_height > 0 {
        raikiri_dom::WK_VIEWPORT_HEIGHT.store(
            (out_height as f32 / zoom).to_bits(),
            std::sync::atomic::Ordering::Relaxed,
        );
    }
    let layout_height = MEASURE_HEIGHT.max(out_height as f32 / zoom);
    // `fix`: a second try for documents in quirks mode, where the root box
    // fills the page and the marker after it goes to the page's foot.
    // `shown`: whether the marker is painted. A marker that starts partway
    // down a pixel row tints that row, so the image is painted again from a
    // layout with the marker in place but not shown.
    let layout = |fix: bool, shown: bool| -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mark = if out_height > 0 {
            String::new()
        } else {
            let color = if shown {
                format!("rgb({},{},{})", MARK[0], MARK[1], MARK[2])
            } else {
                "transparent".to_owned()
            };
            format!(
                "html::after{{content:\"\";display:block;clear:both;height:{MARK_PX}px;\
                 background:{color}}}{}",
                if fix { "html{height:0 !important}" } else { "" }
            )
        };
        // Screenshots ignore the document's @page rules and forced breaks,
        // as browsers do: a screenshot is one long page.
        let css = format!(
            "{}{font_css}{legacy}@page{{size:{}px {}px !important;margin:0 !important}}\
             *{{break-before:auto !important;break-after:auto !important;\
             page-break-before:auto !important;page-break-after:auto !important}}{mark}",
            page_css::DEFAULT_CSS,
            out_width as f32 / zoom,
            layout_height,
        );
        let html = inject_head(&source, &format!("<style>{css}</style>"));
        Ok(fuwafuwapdf::render(&html, &base, &config(title.as_deref()), user_css.as_deref())?)
    };

    let scale = zoom * 96.0 / 72.0; // PDF points -> output px
    let bg = if transparent { TRANSPARENT } else { WHITE };
    let mut fix = false;
    let mut bytes = layout(fix, true)?;
    let mut end = None;
    if out_height == 0 {
        end = content_end(bytes.clone(), scale, out_width)?;
        if end.is_none() {
            fix = true;
            bytes = layout(fix, true)?;
            end = content_end(bytes.clone(), scale, out_width)?;
        }
        if let Some((_, true)) = end {
            bytes = layout(fix, false)?;
        }
        if end.is_none() {
            // The marker went to a later page.
            return Err(UsageError(format!(
                "the content is taller than {MEASURE_HEIGHT}px; give --height to cut it, or split the page"
            ))
            .into());
        }
    }
    let pdf = Pdf::new(bytes).map_err(|e| format!("cannot read the laid-out page: {e:?}"))?;
    let pages = pdf.pages();
    let page = &pages[0];
    let cache = RenderCache::new();
    let (pw, ph) = page.render_dimensions();
    let full_w = ((pw * scale).round() as u32).min(out_width).max(1);
    let height = end.map(|(y, _)| y).unwrap_or_else(|| ((ph * scale).round() as u32).min(out_height).max(1));
    let image = raster(page, &cache, scale, full_w, height, bg);
    let (cx, cy) = (int(&opts, "crop-x", 0, 0)?, int(&opts, "crop-y", 0, 0)?);
    let (cw, ch) = (int(&opts, "crop-w", 0, 0)?, int(&opts, "crop-h", 0, 0)?);
    if cx >= full_w || cy >= height {
        return Err(UsageError("the crop area is outside the image".into()).into());
    }
    let w = if cw > 0 { cw.min(full_w - cx) } else { full_w - cx };
    let h = if ch > 0 { ch.min(height - cy) } else { height - cy };
    // Straight into the encoder's layout, RGBA only for a transparent PNG.
    let channels = if transparent { 4 } else { 3 };
    let mut pixels = Vec::with_capacity((w * h) as usize * channels);
    for y in cy..cy + h {
        for x in cx..cx + w {
            pixels.extend_from_slice(&pixel(&image, x, y)[..channels]);
        }
    }
    drop(image);

    let bytes = encode(&format, &pixels, w, h, transparent, int(&opts, "quality", 94, 0)?.min(100) as u8)?;
    if output == "-" {
        std::io::stdout().write_all(&bytes)?;
    } else {
        std::fs::write(output, bytes)?;
    }
    Ok(())
}

fn raster<'a>(page: &'a Page<'a>, cache: &RenderCache<'a>, s: f32, w: u32, h: u32, bg: AlphaColor<Srgb>) -> Pixmap {
    let mut ctx = RenderContext::new(w as u16, h as u16);
    let transform = Affine::scale(s as f64) * page.initial_transform(true).to_kurbo();
    let settings = InterpreterSettings::default();
    render_into(page, cache, &settings, &RenderSettings::default(), &mut ctx, transform);
    ctx.flush();
    let mut pixmap = Pixmap::new(ctx.width(), ctx.height());
    ctx.render_with(
        &mut pixmap,
        &mut Resources::default(),
        RasterizerSettings { target_init: TargetInit::Clear(bg), ..Default::default() },
    );
    pixmap
}

/// Where the end marker starts on the first page, in output px: a coarse
/// raster finds it roughly, a full-size one of the strip above it exactly.
/// Also whether the row above it is tinted by the marker.
fn content_end(pdf: Vec<u8>, scale: f32, out_width: u32) -> Result<Option<(u32, bool)>, Box<dyn std::error::Error>> {
    let pdf = Pdf::new(pdf).map_err(|e| format!("cannot read the laid-out page: {e:?}"))?;
    let pages = pdf.pages();
    let page = &pages[0];
    let cache = RenderCache::new();
    let (pw, ph) = page.render_dimensions();
    let cs = scale / COARSE;
    let (cw, ch) = (((pw * cs).ceil() as u32).max(1), ((ph * cs).ceil() as u32).max(1));
    let coarse = raster(page, &cache, cs, cw, ch, WHITE);
    let near = |p: [u8; 4]| p.iter().zip(MARK).all(|(a, b)| a.abs_diff(b) < 24);
    let Some(row) = (0..ch).rev().find(|&y| near(pixel(&coarse, cw / 2, y))) else {
        return Ok(None);
    };
    drop(coarse);
    let full_w = ((pw * scale).round() as u32).min(out_width).max(1);
    let limit = (((row + 1) as f32 * COARSE) as u32 + 2 * MARK_PX).min(u16::MAX as u32);
    let probe = raster(page, &cache, scale, full_w, limit, WHITE);
    let xm = full_w / 2;
    let exact = |p: [u8; 4]| p[..3] == MARK && p[3] == 255;
    let Some(mut y) = (0..limit).rev().find(|&y| exact(pixel(&probe, xm, y))) else {
        return Ok(None);
    };
    while y > 0 && exact(pixel(&probe, xm, y - 1)) {
        y -= 1;
    }
    let y = y.max(1);
    // Green over red and blue, unlike the row above it: some of the marker.
    let greenish = |p: [u8; 4]| p[1] > p[0].saturating_add(60) && p[1] > p[2].saturating_add(60);
    let tinted = (0..8).map(|i| (full_w * (2 * i + 1) / 16).min(full_w - 1)).any(|x| {
        let p = pixel(&probe, x, y - 1);
        greenish(p) && (y < 2 || pixel(&probe, x, y - 2) != p)
    });
    Ok(Some((y, tinted)))
}

/// Unpremultiplied RGBA of one pixel.
fn pixel(p: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    let c = p.sample(x as u16, y as u16);
    if c.a == 255 || c.a == 0 {
        return [c.r, c.g, c.b, c.a];
    }
    let un = |v: u8| ((v as u32 * 255 + c.a as u32 / 2) / c.a as u32).min(255) as u8;
    [un(c.r), un(c.g), un(c.b), c.a]
}

/// `pixels` is RGBA when `alpha` (a PNG only), else RGB.
fn encode(
    format: &str,
    pixels: &[u8],
    w: u32,
    h: u32,
    alpha: bool,
    quality: u8,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let rgb = pixels;
    let mut out = Vec::new();
    match format {
        "png" => {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(if alpha { png::ColorType::Rgba } else { png::ColorType::Rgb });
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()?.write_image_data(pixels)?;
        }
        "jpg" | "jpeg" => {
            let enc = jpeg_encoder::Encoder::new(&mut out, quality.max(1));
            enc.encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb)?;
        }
        _ => {
            // 24-bit BMP, bottom-up rows padded to 4 bytes.
            let stride = (w * 3).div_ceil(4) * 4;
            let size = 54 + stride * h;
            out.extend_from_slice(b"BM");
            for v in [size, 0, 54, 40] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&(w as i32).to_le_bytes());
            out.extend_from_slice(&(h as i32).to_le_bytes());
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&24u16.to_le_bytes());
            for v in [0u32, stride * h, 3780, 3780, 0, 0] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            for y in (0..h).rev() {
                let row = &rgb[(y * w * 3) as usize..((y + 1) * w * 3) as usize];
                for p in row.chunks_exact(3) {
                    out.extend_from_slice(&[p[2], p[1], p[0]]);
                }
                out.resize(out.len() + (stride - w * 3) as usize, 0);
            }
        }
    }
    Ok(out)
}

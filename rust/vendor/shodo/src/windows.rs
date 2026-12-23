//! fuwafuwapdf: the fonts of Windows as wkhtmltopdf (Qt 4 on GDI) picks and
//! measures them. Nothing here applies until [`FONTS`] is set, which only
//! fuwafuwapdf's Windows binaries do.

use skrifa::{FontRef, MetadataProvider, raw::TableProvider, raw::types::Tag, string::StringId};
use std::sync::OnceLock;

/// Which installed fonts stand in for those a document asks for.
#[derive(Clone, Debug)]
pub struct Fonts {
    /// Tried in order for a character that none of the element's fonts has,
    /// before the font the system proposes for its script.
    pub first: Vec<&'static str>,
    /// Tried after it. The system proposes nothing for characters of no
    /// script of their own, such as `①` and `〜`.
    pub last: Vec<&'static str>,
    /// What `font-family: monospace` is, when not the system's.
    pub monospace: Option<&'static str>,
    /// Glyphs are a whole number of pixels apart.
    pub whole_advances: bool,
}

pub static FONTS: OnceLock<Fonts> = OnceLock::new();

/// The font that Windows gives for a name it has no font of
/// (`FontSubstitutes` in the registry, and the bitmap font Courier).
pub fn substitute(name: &str) -> Option<&'static str> {
    [("Helvetica", "Arial"), ("Times", "Times New Roman"), ("Courier", "Courier New")]
        .into_iter()
        .find_map(|(from, to)| name.eq_ignore_ascii_case(from).then_some(to))
}

/// The names that the family of the GDI font `name` may have. DirectWrite
/// puts all weights and widths in one family (`Yu Gothic`), where GDI, and so
/// CSS written for it, has one for each (`Yu Gothic Medium`, `Arial Black`).
pub fn wider_families(name: &str) -> impl Iterator<Item = &str> {
    name.rmatch_indices(' ').take(3).map(|(at, _)| name[..at].trim_end())
}

/// Whether `font` is of the GDI family `name`, in any language.
pub(crate) fn is_gdi_family(font: &FontRef<'_>, name: &str) -> bool {
    font.localized_strings(StringId::FAMILY_NAME).any(|own| {
        own.chars().flat_map(char::to_lowercase).eq(name.chars().flat_map(char::to_lowercase))
    })
}

/// `advance` at `font_size`, in px, as GDI has it: the font at a whole size,
/// a whole number of pixels, and one more in a synthetic bold.
pub fn whole_advance(advance: f32, font_size: f32, embolden: bool) -> f32 {
    let pixel = crate::wk_pixel_scale();
    let device = font_size * pixel;
    if device < 1.0 || !device.is_finite() || advance == 0.0 {
        return advance;
    }
    let whole = (advance / font_size * device.round() + 0.5).floor();
    (whole + f32::from(u8::from(embolden))) / pixel
}

/// The ascent, descent and external leading of `font` in whole pixels at
/// `ppem` pixels per em, as GDI's `GetTextMetrics` gives them.
pub(crate) fn text_metrics(font: &FontRef<'_>, ppem: f32) -> Option<[f32; 3]> {
    let os2 = font.os2().ok()?;
    let hhea = font.hhea().ok()?;
    let scale = ppem / f32::from(font.head().ok()?.units_per_em());
    let (win_ascent, win_descent) = (f32::from(os2.us_win_ascent()), f32::from(os2.us_win_descent()));
    if win_ascent + win_descent <= 0.0 {
        return None;
    }
    // The heights the font's maker measured, or else the scaled ones.
    let (ascent, descent) = font
        .table_data(Tag::new(b"VDMX"))
        .and_then(|table| device_heights(table.as_bytes(), ppem as u16))
        .unwrap_or(((win_ascent * scale).round(), (win_descent * scale).round()));
    let natural = f32::from(hhea.ascender().to_i16()) - f32::from(hhea.descender().to_i16());
    let leading = f32::from(hhea.line_gap().to_i16()) - (win_ascent + win_descent - natural);
    Some([ascent, descent, (leading.max(0.0) * scale).round()])
}

/// The ascent and descent at `ppem` in a `VDMX` table, for square pixels.
pub fn device_heights(table: &[u8], ppem: u16) -> Option<(f32, f32)> {
    let u16_at = |at: usize| Some(u16::from_be_bytes(table.get(at..at + 2)?.try_into().ok()?));
    let i16_at = |at: usize| u16_at(at).map(|v| f32::from(v as i16));
    let ratios = usize::from(u16_at(4)?);
    let ratio = (0..ratios).find(|i| {
        // GDI passes over the records of character set 0, as Tahoma's.
        let Some(&[1, x, start, end]) = table.get(6 + i * 4..10 + i * 4) else {
            return false;
        };
        (x, start, end) == (0, 0, 0) || (x >= 1 && start <= x && x <= end)
    })?;
    let group = usize::from(u16_at(6 + ratios * 4 + ratio * 2)?);
    let entries = usize::from(u16_at(group)?);
    let entry = (0..entries).map(|i| group + 4 + i * 6).find(|&at| u16_at(at) == Some(ppem))?;
    Some((i16_at(entry + 2)?, -i16_at(entry + 4)?))
}

//! @page CSS from wkhtmltopdf's page, header and footer options.

use crate::options::Opts;

/// Defaults that mimic wkhtmltopdf, placed before the document's own CSS.
/// :where() keeps them weaker than any rule of the document.
pub const DEFAULT_CSS: &str = concat!(
    "@page{size:A4;margin:10mm}",
    // WebKit 2012 put no space between Latin letters or digits and kana.
    "html{text-autospace:no-autospace}",
    // Nor did it squeeze the blank half of adjacent full-width punctuation.
    "html{text-spacing-trim:space-all}",
    // Old HTML alignment attributes (Raikiri maps none of them).
    ":where(:is(p,div,td,th,tr,tbody,thead,tfoot,h1,h2,h3,h4,h5,h6)[align=right i]){text-align:right}",
    ":where(:is(p,div,td,th,tr,tbody,thead,tfoot,h1,h2,h3,h4,h5,h6)[align=center i]){text-align:center}",
    ":where(:is(p,div,td,th,tr,tbody,thead,tfoot,h1,h2,h3,h4,h5,h6)[align=left i]){text-align:left}",
    ":where(:is(td,th,tr,tbody,thead,tfoot)[valign=top i]){vertical-align:top}",
    ":where(:is(td,th,tr,tbody,thead,tfoot)[valign=bottom i]){vertical-align:bottom}",
    ":where(:is(td,th,tr,tbody,thead,tfoot)[valign=middle i]){vertical-align:middle}",
    // ...and a table inside follows them, as in browsers (-webkit-right).
    ":where(:is(td,th,tr,div,p)[align=right i] table){margin-left:auto}",
    ":where(:is(td,th,tr,div,p)[align=center i] table,center table){margin-left:auto;margin-right:auto}",
    "center{text-align:center}",
    // Lists as browsers lay them out: Raikiri's own sheet has `ul`, `ol` and
    // `li`, but not description lists nor what differs inside another list.
    ":where(dl,dt,dd,dir,menu){display:block}",
    ":where(dl,dir,menu){margin-block:1em}",
    ":where(dd){margin-inline-start:40px}",
    ":where(dir,menu){list-style-type:disc;padding-inline-start:40px}",
    ":where(:is(ol,ul,dir,menu) :is(ol,ul,dir,menu)){margin-block:0}",
    ":where(:is(ol,ul,dir,menu) :is(ul,dir,menu)){list-style-type:circle}",
    ":where(:is(ol,ul,dir,menu) :is(ol,ul,dir,menu) :is(ul,dir,menu)){list-style-type:square}",
    ":where(nobr){white-space:nowrap}",
    ":where(q){quotes:'\"' '\"' \"'\" \"'\"}",
    ":where(q)::before{content:open-quote}:where(q)::after{content:close-quote}",
    // Form controls: Raikiri sizes them but draws no value, check or
    // selection. Show them as browsers print them.
    ":where(input[type=hidden i]){display:none}",
    ":where(input)::before{content:attr(value);white-space:pre}",
    ":where(input[type=password i])::before{content:none}",
    ":where(input[type=checkbox i],input[type=radio i]){display:inline-block;width:13px;height:13px;",
    "border:1px solid #555;box-sizing:border-box;vertical-align:middle;margin:3px 3px 3px 4px;",
    "text-align:center;font-size:11px;line-height:11px;background:#fff}",
    ":where(input[type=radio i]){border-radius:50%}",
    ":where(input[type=checkbox i],input[type=radio i])::before{content:\"\"}",
    // A check mark glyph is missing from many fonts: WebKit's cross, drawn.
    ":where(input[type=checkbox i][checked]){background:#fff url(\"data:image/svg+xml,\
     %3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 11 11'%3E\
     %3Cpath d='M2 2L9 9M9 2L2 9' stroke='%23000' stroke-width='1.3'/%3E%3C/svg%3E\") \
     center/100% 100% no-repeat}",
    ":where(input[type=radio i][checked])::before{content:\"\\25CF\";font-size:8px}",
    ":where(select) option{display:none}",
    ":where(select) option[selected]{display:inline}",
    ":where(select:not(:has(option[selected]))) option:first-child{display:inline}",
    ":where(button,input[type=submit i],input[type=button i],input[type=reset i])",
    "{display:inline-block;border:1px solid #767676;background:#efefef;padding:1px 6px;text-align:center}",
);

/// The rest of WebKit 2012's default style sheet, where today's browsers
/// differ: headings in sections, and form controls as wkhtmltopdf draws them.
pub const WK_CSS: &str = concat!(
    ":where(:is(article,aside,nav,section) h1){font-size:1.5em;margin-block:.83em}",
    ":where(:is(article,aside,nav,section) :is(article,aside,nav,section) h1)",
    "{font-size:1.17em;margin-block:1em}",
    ":where(:is(article,aside,nav,section) :is(article,aside,nav,section) :is(article,aside,nav,section) h1)",
    "{font-size:1em;margin-block:1.33em}",
    ":where(input:not([type=checkbox i],[type=radio i]),textarea,select,button){font-family:inherit;font-size:inherit}",
    ":where(input:not([type=checkbox i],[type=radio i]),textarea,select,button){margin:2px}",
    ":where(input:not([type]),input:is([type=text i],[type=password i],[type=search i],[type=email i],\
     [type=url i],[type=tel i],[type=number i]))",
    "{border:1px solid #000;padding:0 1px;width:20ch}",
    ":where(input[placeholder]:is(:not([value]),[value=\"\"]))::before{content:attr(placeholder);color:#a9a9a9}",
    // The room at the right is that of the scroll bar.
    ":where(textarea){border:1px solid #000;padding:0 16px 0 0;width:20ch}",
    ":where(hr){border:1px solid;border-color:#9a9a9a #eee #eee #9a9a9a}",
    // An item outside a list keeps its marker inside.
    ":where(li:not(ul li,ol li)){list-style-position:inside}",
    ":where(button,input:is([type=submit i],[type=button i],[type=reset i]))",
    "{border:1px solid;border-color:#fff #000 #000 #fff;background:#d4d0c8;padding:4px}",
    // As wide as the widest option, with the chosen one on top.
    ":where(select){display:inline-grid;border:1px solid #000;padding:1px 22px 1px 3px;",
    "background:#fff url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 20'%3E\
     %3Cpath d='M0 0H16V20H0z' fill='%23d4d0c8'/%3E%3Cpath d='M4 8H12L8 12z'/%3E%3C/svg%3E\") right/16px 100% no-repeat}",
    ":where(select) option{display:block;grid-area:1/1;visibility:hidden}",
    ":where(select) option[selected]{display:block;visibility:visible}",
    ":where(select:not(:has(option[selected]))) option:first-child{display:block;visibility:visible}",
    ":where(select:is([multiple],[size]:not([size=\"1\"]))) option{grid-area:auto;visibility:visible}",
    ":where(select:is([multiple],[size]:not([size=\"1\"]))){padding:1px 3px;background:#fff}",
);

/// A length option in millimetres (`10`, `10mm`, `1in`, `0.5cm`, `20pt`...).
pub fn mm(value: &str) -> Option<f32> {
    let v = value.trim().to_ascii_lowercase();
    let split = v.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(v.len());
    let n: f32 = v[..split].parse().ok()?;
    let factor = match v[split..].trim() {
        "" | "mm" => 1.0,
        "cm" => 10.0,
        "in" => 25.4,
        "pt" => 25.4 / 72.0,
        "pc" => 25.4 / 6.0,
        "px" => 25.4 / 96.0,
        _ => return None,
    };
    Some(n * factor)
}

/// Paper sizes wkhtmltopdf (Qt's QPrinter) knows, in millimetres.
fn paper(name: &str) -> Option<(f32, f32)> {
    let n = name.trim().to_ascii_lowercase();
    let iso = |series: f32, k: i32| {
        // A0 = 841 x 1189, B0 = 1000 x 1414; each next size halves the long side.
        let (mut w, mut h) = if series == 0.0 { (841.0_f32, 1189.0_f32) } else { (1000.0, 1414.0) };
        for _ in 0..k {
            let half = (h / 2.0).floor();
            h = w;
            w = half;
        }
        (w, h)
    };
    Some(match n.as_str() {
        "letter" => (215.9, 279.4),
        "legal" => (215.9, 355.6),
        "executive" => (190.5, 254.0),
        "ledger" => (431.8, 279.4),
        "tabloid" => (279.4, 431.8),
        "folio" => (210.0, 330.0),
        "c5e" => (163.0, 229.0),
        "comm10e" => (105.0, 241.0),
        "dle" => (110.0, 220.0),
        _ => {
            let (series, k) = n.split_at(1);
            let k: i32 = k.parse().ok().filter(|k| (0..=10).contains(k))?;
            match series {
                "a" => iso(0.0, k),
                "b" => iso(1.0, k),
                _ => return None,
            }
        }
    })
}

/// The width and height of the paper, and its top, right, bottom and left
/// margins, in mm.
pub type PageBox = ((f32, f32), [f32; 4]);

/// The paper and margins of the options, in mm, as wkhtmltopdf uses them:
/// A4 portrait with 10 mm margins unless given. The document's own @page
/// size and margins are ignored, as wkhtmltopdf ignores them.
pub fn page_box(opts: &Opts, warn: &dyn Fn(&str)) -> PageBox {
    let orientation = opts.value("orientation").unwrap_or("").to_ascii_lowercase();
    let mut size = match (opts.value("page-width").and_then(mm), opts.value("page-height").and_then(mm)) {
        (Some(w), Some(h)) => (w, h),
        _ => {
            let name = opts.value("page-size").unwrap_or("A4");
            paper(name).unwrap_or_else(|| {
                warn(&format!("unknown page size \"{name}\", using A4"));
                (210.0, 297.0)
            })
        }
    };
    let long = size.0.max(size.1);
    let short = size.0.min(size.1);
    if orientation == "landscape" {
        size = (long, short);
    } else if orientation == "portrait" {
        size = (short, long);
    }
    let mut margins = [10.0; 4];
    for (i, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
        if let Some(v) = opts.value(&format!("margin-{side}")) {
            match mm(v) {
                Some(m) => margins[i] = m,
                None => warn(&format!("--margin-{side} {v} is not a length (ignored)")),
            }
        }
    }
    (size, margins)
}

/// How much smaller than CSS (0.75 pt per px) the PDF is printed: 0.8 for
/// wkhtmltopdf's smart shrinking, times `--zoom`.
pub fn print_scale(opts: &Opts) -> f32 {
    let zoom = opts.value("zoom").and_then(|z| z.trim().parse::<f32>().ok()).filter(|z| z.is_finite() && *z > 0.0);
    let smart = if opts.flag("disable-smart-shrinking") { 1.0 } else { crate::scale::SMART_SHRINK };
    zoom.unwrap_or(1.0) * smart
}

pub fn css_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\A "),
            '<' => out.push_str("\\3C "),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The time of the run, as headers and footers show it.
pub struct Now {
    pub date: String,
    pub isodate: String,
    pub time: String,
}

impl Now {
    pub fn read() -> Self {
        let now = chrono::Local::now();
        Self {
            date: crate::windows::date().unwrap_or_else(|| now.format("%x").to_string()),
            isodate: now.format("%Y-%m-%d").to_string(),
            time: crate::windows::time().unwrap_or_else(|| now.format("%X").to_string()),
        }
    }
}

/// What the text of a header or footer is made of.
pub enum Texts<'a> {
    /// Page numbers counted by the layout: one input, numbered from 1.
    Counted { title: &'a str, webpage: &'a str },
    /// Strings set on each page ([`string_name`]), for a page of its own.
    Set,
    /// None: they are drawn afterwards.
    Later,
}

/// The CSS string that holds the text of `--{place}-{side}` in [`Texts::Set`].
pub fn string_name(place: &str, side: &str) -> String {
    format!("fw-{place}-{side}")
}

/// `text` with each `[name]` that `value` knows replaced, whatever its case.
pub fn expand(text: &str, value: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let known = rest.find(']').and_then(|end| Some((end, value(&rest[1..end].to_ascii_lowercase())?)));
        match known {
            Some((end, value)) => {
                out.push_str(&value);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('[');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// wkhtml header/footer text ("[page] / [topage]") as CSS `content`.
fn header_content(text: &str, title: &str, webpage: &str) -> String {
    let now = Now::read();
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let next = rest.find('[').and_then(|s| rest[s..].find(']').map(|e| (s, s + e)));
        let Some((s, e)) = next else {
            parts.push(css_string(rest));
            break;
        };
        let key = rest[s + 1..e].to_ascii_lowercase();
        let var = match key.as_str() {
            "page" | "sitepage" => Some("counter(page)".to_owned()),
            "topage" | "sitepages" => Some("counter(pages)".to_owned()),
            "frompage" => Some("\"1\"".to_owned()),
            "date" => Some(css_string(&now.date)),
            "isodate" => Some(css_string(&now.isodate)),
            "time" => Some(css_string(&now.time)),
            "title" | "doctitle" => Some(css_string(title)),
            "webpage" => Some(css_string(webpage)),
            "section" | "subsection" | "subsubsection" => Some("\"\"".to_owned()),
            _ => None,
        };
        match var {
            Some(v) => {
                if s > 0 {
                    parts.push(css_string(&rest[..s]));
                }
                parts.push(v);
                rest = &rest[e + 1..];
            }
            None => {
                parts.push(css_string(&rest[..=s]));
                rest = &rest[s + 1..];
            }
        }
    }
    if parts.is_empty() { "\"\"".to_owned() } else { parts.join(" ") }
}

fn imp(decls: &[String]) -> String {
    decls.iter().map(|d| format!("{d} !important; ")).collect()
}

/// The @page rule for the options. The page is laid out `1 / scale` times
/// larger than the paper (scale::scale_pages shrinks it back), so all
/// physical sizes here are divided by `scale`.
///
/// `page` is the paper and the margins ([`page_box`]).
pub fn build(opts: &Opts, content: &Texts<'_>, ((w, h), [mt, mr, mb, ml]): PageBox, scale: f32) -> String {
    let k = 1.0 / scale;
    let rules = vec![
        format!("size: {}mm {}mm", w * k, h * k),
        page_margins((w, h), [mt, mr, mb, ml], k),
    ];

    let mut boxes = Vec::new();
    for (place, vpos) in [("header", "top"), ("footer", "bottom")] {
        let mut font = Vec::new();
        let pt = opts
            .value(&format!("{place}-font-size"))
            .and_then(|v| v.trim().trim_end_matches("pt").parse::<f32>().ok())
            .unwrap_or(12.0);
        font.push(format!("font-size: {}pt", pt * k));
        if let Some(v) = opts.value(&format!("{place}-font-name")) {
            font.push(format!("font-family: {}", css_string(v)));
        }
        let line = opts.flag(&format!("{place}-line")) && !opts.flag(&format!("no-{place}-line"));
        if matches!(content, Texts::Later) {
            continue;
        }
        let texts: Vec<Option<&str>> =
            ["left", "center", "right"].iter().map(|h| opts.value(&format!("{place}-{h}"))).collect();
        // The line runs under the header (over the footer) across the page
        // area, `--*-spacing` away from it: the three boxes side by side draw
        // it, so a line asks for all three.
        let line = line && texts.iter().any(Option::is_some);
        let inner = if vpos == "top" { "bottom" } else { "top" };
        for (hpos, text) in ["left", "center", "right"].iter().zip(&texts) {
            let content = match text {
                Some(text) => match content {
                    Texts::Counted { title, webpage } => header_content(text, title, webpage),
                    _ => format!("string({})", string_name(place, hpos)),
                },
                None if line => "\"\"".to_owned(),
                None => continue,
            };
            let mut decl = vec![format!("content: {content}")];
            decl.extend(font.iter().cloned());
            decl.push(format!("vertical-align: {inner}"));
            if let Some(sp) = opts.value(&format!("{place}-spacing")).and_then(mm) {
                decl.push(format!("margin-{inner}: {}mm", sp * k));
            }
            if line {
                decl.push(format!("border-{inner}: {}pt solid black", 0.5 * k));
            }
            boxes.push(format!("@{vpos}-{hpos} {{ {} }}", imp(&decl)));
        }
    }
    format!("@page {{ {} {} }}", imp(&rules), boxes.join(" "))
}

/// The `margin` of the page, `k` times the paper's: WebKit lays the page
/// area out in whole CSS pixels, so the right and bottom margins take what
/// is left over from a page area rounded to whole pixels (a line that just
/// fits the width breaks as in wkhtmltopdf).
fn page_margins((w, h): (f32, f32), [mt, mr, mb, ml]: [f32; 4], k: f32) -> String {
    let px = |mm: f32| mm * k * 96.0 / 25.4;
    let area_w = px(w - ml - mr).round();
    let area_h = px(h - mt - mb).round();
    let right = (px(w) - px(ml) - area_w).max(0.0);
    let bottom = (px(h) - px(mt) - area_h).max(0.0);
    format!("margin: {}px {}px {}px {}px", px(mt), right, bottom, px(ml))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_variables() {
        assert_eq!(header_content("[page] / [toPage]", "", ""), "counter(page) \" / \" counter(pages)");
        assert_eq!(header_content("[x] y", "", ""), "\"[\" \"x] y\"");
    }

    #[test]
    fn expanded_text() {
        let value = |name: &str| (name == "page").then(|| "3".to_owned());
        assert_eq!(expand("[[Page]] [x] [page", &value), "[3] [x] [page");
    }

    #[test]
    fn page_area_in_whole_pixels() {
        // A4, 25mm left and right: 160mm is 604.72px at 0.8, laid out 755.9px.
        let css = page_margins((210.0, 297.0), [25.0, 25.0, 20.0, 25.0], 1.25);
        let v: Vec<f32> = css[8..].split("px").filter_map(|x| x.trim().parse().ok()).collect();
        let width = 210.0 * 1.25 * 96.0 / 25.4 - v[1] - v[3];
        assert!((width - 756.0).abs() < 0.01, "{css}");
    }

    #[test]
    fn paper_sizes() {
        assert_eq!(paper("A4"), Some((210.0, 297.0)));
        assert_eq!(paper("a5"), Some((148.0, 210.0)));
        assert_eq!(paper("B5"), Some((176.0, 250.0)));
        assert_eq!(paper("Letter"), Some((215.9, 279.4)));
        assert_eq!(mm("1in"), Some(25.4));
        assert_eq!(mm("15"), Some(15.0));
    }

}

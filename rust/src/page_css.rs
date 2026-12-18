//! @page CSS from wkhtmltopdf's page, header and footer options.

use crate::options::Opts;

/// Defaults that mimic wkhtmltopdf, placed before the document's own CSS.
/// :where() keeps them weaker than any rule of the document.
pub const DEFAULT_CSS: &str = concat!(
    "@page{size:A4;margin:10mm}",
    // WebKit 2012 put no space between Latin letters or digits and kana.
    "html{text-autospace:no-autospace}",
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
    ":where(input[type=checkbox i][checked])::before{content:\"\\2713\"}",
    ":where(input[type=radio i][checked])::before{content:\"\\25CF\";font-size:8px}",
    ":where(select) option{display:none}",
    ":where(select) option[selected]{display:inline}",
    ":where(select:not(:has(option[selected]))) option:first-child{display:inline}",
    ":where(button,input[type=submit i],input[type=button i],input[type=reset i])",
    "{display:inline-block;border:1px solid #767676;background:#efefef;padding:1px 6px;text-align:center}",
);

/// wkhtmltopdf lengths default to millimetres when no unit is given.
fn length(value: &str, default_unit: &str) -> String {
    let v = value.trim();
    if !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
        format!("{v}{default_unit}")
    } else {
        v.to_owned()
    }
}

fn css_string(s: &str) -> String {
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

/// wkhtml header/footer text ("[page] / [topage]") as CSS `content`.
fn header_content(text: &str, title: &str) -> String {
    let now = chrono::Local::now();
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let next = rest.find('[').and_then(|s| rest[s..].find(']').map(|e| (s, s + e)));
        let Some((s, e)) = next else {
            parts.push(css_string(rest));
            break;
        };
        let key = &rest[s + 1..e];
        let var = match key {
            "page" | "sitepage" => Some("counter(page)".to_owned()),
            "topage" | "sitepages" => Some("counter(pages)".to_owned()),
            "frompage" => Some("\"1\"".to_owned()),
            "date" => Some(css_string(&now.format("%x").to_string())),
            "isodate" => Some(css_string(&now.format("%Y-%m-%d").to_string())),
            "time" => Some(css_string(&now.format("%X").to_string())),
            "title" | "doctitle" => Some(css_string(title)),
            "webpage" | "section" | "subsection" | "subsubsection" => Some("\"\"".to_owned()),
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

pub fn build(opts: &Opts, title: &str, warn: &dyn Fn(&str)) -> String {
    let mut rules = Vec::new();
    let orientation = opts.value("orientation").unwrap_or("").to_ascii_lowercase();
    let size = match (opts.value("page-width"), opts.value("page-height")) {
        (Some(w), Some(h)) => {
            let (w, h) = (length(w, "mm"), length(h, "mm"));
            Some(format!("{w} {h}"))
        }
        _ => {
            let base = opts.value("page-size").map(str::to_owned);
            if orientation.is_empty() {
                base
            } else {
                Some(format!("{} {orientation}", base.unwrap_or_else(|| "A4".into())))
            }
        }
    };
    if let Some(size) = size {
        rules.push(format!("size: {size}"));
    }
    for side in ["top", "right", "bottom", "left"] {
        if let Some(v) = opts.value(&format!("margin-{side}")) {
            rules.push(format!("margin-{side}: {}", length(v, "mm")));
        }
    }

    let mut boxes = Vec::new();
    for (place, vpos) in [("header", "top"), ("footer", "bottom")] {
        let mut font = Vec::new();
        if let Some(v) = opts.value(&format!("{place}-font-size")) {
            font.push(format!("font-size: {}", length(v, "pt")));
        } else {
            font.push("font-size: 12pt".to_owned());
        }
        if let Some(v) = opts.value(&format!("{place}-font-name")) {
            font.push(format!("font-family: {}", css_string(v)));
        }
        let line = opts.flag(&format!("{place}-line")) && !opts.flag(&format!("no-{place}-line"));
        let texts: Vec<Option<&str>> =
            ["left", "center", "right"].iter().map(|h| opts.value(&format!("{place}-{h}"))).collect();
        if line && texts.iter().any(Option::is_some) {
            rules.push(format!("border-{vpos}: 0.5pt solid black"));
        }
        for (hpos, text) in ["left", "center", "right"].iter().zip(&texts) {
            let Some(text) = text else { continue };
            let mut decl = vec![format!("content: {}", header_content(text, title))];
            decl.extend(font.iter().cloned());
            decl.push(format!("vertical-align: {}", if vpos == "top" { "bottom" } else { "top" }));
            if let Some(sp) = opts.value(&format!("{place}-spacing")) {
                let pad = if vpos == "top" { "bottom" } else { "top" };
                decl.push(format!("padding-{pad}: {}", length(sp, "mm")));
            }
            boxes.push(format!("@{vpos}-{hpos} {{ {} }}", imp(&decl)));
        }
        if opts.value(&format!("{place}-html")).is_some() {
            warn(&format!("--{place}-html is not supported; use @page margin boxes or --{place}-left/center/right instead (ignored)"));
        }
    }
    if rules.is_empty() && boxes.is_empty() {
        return String::new();
    }
    format!("@page {{ {} {} }}", imp(&rules), boxes.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_variables() {
        assert_eq!(header_content("[page] / [topage]", ""), "counter(page) \" / \" counter(pages)");
        assert_eq!(header_content("[x] y", ""), "\"[\" \"x] y\"");
    }

    #[test]
    fn lengths_default_to_mm() {
        assert_eq!(length("10", "mm"), "10mm");
        assert_eq!(length("1in", "mm"), "1in");
    }
}

//! HTML 4 presentational attributes (`width`, `bgcolor`, `<font size>`,
//! `cellpadding`...), which browsers map to CSS and Raikiri ignores.
//!
//! Each start tag with such attributes gets a `data-fwh="N"` attribute, and
//! a rule `:where([data-fwh="N"]){...}` holds its CSS: zero specificity, so
//! any rule of the document still wins, as with browsers' presentational
//! hints (HTML Standard, "Rendering").

use std::collections::HashMap;

/// The document with the marker attributes, and the CSS for them, after
/// WebKit 2012's own default styles when they are in use.
pub fn rewrite(source: &str) -> (String, String) {
    let mut out = String::with_capacity(source.len() + 64);
    let mut rules: HashMap<String, usize> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    // cellpadding of the open tables, innermost last.
    let mut tables: Vec<Option<String>> = Vec::new();
    let bytes = source.as_bytes();
    let mut i = 0;
    let mut copied = 0;
    while let Some(off) = source[i..].find('<') {
        let lt = i + off;
        let rest = &source[lt..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(source.len(), |e| lt + e + 3);
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            i = rest.find('>').map_or(source.len(), |e| lt + e + 1);
            continue;
        }
        if let Some(close) = rest.strip_prefix("</") {
            let name: String = close.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if name.eq_ignore_ascii_case("table") {
                tables.pop();
            }
            i = lt + 2;
            continue;
        }
        let name_len = rest[1..].find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len() - 1);
        if name_len == 0 || !bytes[lt + 1].is_ascii_alphabetic() {
            i = lt + 1;
            continue;
        }
        let name = rest[1..1 + name_len].to_ascii_lowercase();
        let (attrs, end) = parse_attrs(source, lt + 1 + name_len);
        let mut css = Vec::new();
        hints(&name, &attrs, tables.last().cloned().flatten(), &mut css);
        if name == "table" {
            tables.push(attr(&attrs, "cellpadding").and_then(px));
        }
        if !css.is_empty() && !attrs.iter().any(|(n, _)| n == "data-fwh") {
            let decl = css.join(";");
            let n = *rules.entry(decl.clone()).or_insert_with(|| {
                order.push(decl);
                order.len() - 1
            });
            let at = lt + 1 + name_len;
            out.push_str(&source[copied..at]);
            out.push_str(&format!(" data-fwh=\"{n}\""));
            copied = at;
        }
        i = end;
        // Raw text: skip to the end tag.
        if matches!(name.as_str(), "script" | "style" | "textarea" | "title" | "xmp") {
            let lower = source[i..].to_ascii_lowercase();
            i = lower.find(&format!("</{name}")).map_or(source.len(), |e| i + e);
        }
    }
    out.push_str(&source[copied..]);
    let defaults = if crate::WK_COMPAT.load(std::sync::atomic::Ordering::Relaxed) { crate::page_css::WK_CSS } else { "" };
    let rules = order.iter().enumerate().map(|(n, d)| format!(":where([data-fwh=\"{n}\"]){{{d}}}"));
    (out, std::iter::once(defaults.to_owned()).chain(rules).collect())
}

/// A start tag of [`Tags`].
pub struct Tag {
    /// In lower case.
    pub name: String,
    pub attrs: Vec<(String, String)>,
    /// The position after its `>`.
    pub end: usize,
}

impl Tag {
    pub fn attr(&self, name: &str) -> Option<&str> {
        attr(&self.attrs, name)
    }
}

/// The start tags of a document, in order, without those in comments and raw
/// text.
pub struct Tags<'a> {
    source: &'a str,
    at: usize,
}

impl<'a> Tags<'a> {
    pub fn new(source: &'a str) -> Self {
        Self { source, at: 0 }
    }

    pub fn skip_to(&mut self, at: usize) {
        self.at = at;
    }

    /// The next start tag, or the name of the next end tag and where it
    /// starts.
    fn step(&mut self) -> Option<Result<Tag, (String, usize)>> {
        let s = self.source;
        loop {
            let lt = self.at + s[self.at..].find('<')?;
            let rest = &s[lt..];
            let past = |end: &str| rest.find(end).map_or(s.len(), |e| lt + e + end.len());
            let word = |from: usize| -> String {
                rest[from..].chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase()
            };
            if rest.starts_with("<!--") {
                self.at = past("-->");
            } else if rest.starts_with("<!") || rest.starts_with("<?") {
                self.at = past(">");
            } else if rest.starts_with("</") {
                self.at = past(">");
                return Some(Err((word(2), lt)));
            } else if rest[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
                let name = word(1);
                let (attrs, end) = parse_attrs(s, lt + 1 + name.len());
                self.at = end;
                if matches!(name.as_str(), "script" | "style" | "textarea" | "title" | "xmp") {
                    self.at += s[end..].to_ascii_lowercase().find(&format!("</{name}")).unwrap_or(s.len() - end);
                }
                return Some(Ok(Tag { name, attrs, end }));
            } else {
                self.at = lt + 1;
            }
        }
    }

    /// Where the end tag of `tag`, which [`Iterator::next`] just gave, starts.
    pub fn end_of(&self, tag: &Tag) -> Option<usize> {
        let mut inside = Tags { source: self.source, at: tag.end };
        let mut open = 1;
        while let Some(next) = inside.step() {
            match next {
                Ok(start) if start.name == tag.name => open += 1,
                Err((name, at)) if name == tag.name => {
                    open -= 1;
                    if open == 0 {
                        return Some(at);
                    }
                }
                _ => {}
            }
        }
        None
    }
}

impl Iterator for Tags<'_> {
    type Item = Tag;

    fn next(&mut self) -> Option<Tag> {
        loop {
            if let Ok(tag) = self.step()? {
                return Some(tag);
            }
        }
    }
}

/// Attributes of a start tag from `pos` (just after its name), and the
/// position after its `>`.
fn parse_attrs(s: &str, mut pos: usize) -> (Vec<(String, String)>, usize) {
    let b = s.as_bytes();
    let mut attrs = Vec::new();
    loop {
        while pos < b.len() && (b[pos].is_ascii_whitespace() || b[pos] == b'/') {
            pos += 1;
        }
        if pos >= b.len() {
            return (attrs, pos);
        }
        if b[pos] == b'>' {
            return (attrs, pos + 1);
        }
        let start = pos;
        while pos < b.len() && !b[pos].is_ascii_whitespace() && !matches!(b[pos], b'=' | b'>' | b'/') {
            pos += 1;
        }
        let name = s[start..pos].to_ascii_lowercase();
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let mut value = String::new();
        if pos < b.len() && b[pos] == b'=' {
            pos += 1;
            while pos < b.len() && b[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if pos < b.len() && (b[pos] == b'"' || b[pos] == b'\'') {
                let q = b[pos];
                let vs = pos + 1;
                pos = s[vs..].find(q as char).map_or(b.len(), |e| vs + e);
                value = s[vs..pos.min(b.len())].to_owned();
                pos = (pos + 1).min(b.len());
            } else {
                let vs = pos;
                while pos < b.len() && !b[pos].is_ascii_whitespace() && b[pos] != b'>' {
                    pos += 1;
                }
                value = s[vs..pos].to_owned();
            }
        }
        if !name.is_empty() {
            attrs.push((name, unescape(&value)));
        }
    }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    s.replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// A non-negative pixel length: `12` -> 12px. None if not a number.
fn px(v: &str) -> Option<String> {
    let v = v.trim().trim_end_matches("px");
    let n: f32 = v.parse().ok()?;
    (n >= 0.0 && n.is_finite()).then(|| format!("{n}px"))
}

/// `width`/`height`: pixels or a percentage.
fn dim(v: &str) -> Option<String> {
    let t = v.trim();
    if let Some(p) = t.strip_suffix('%') {
        let n: f32 = p.trim().parse().ok()?;
        return (n >= 0.0).then(|| format!("{n}%"));
    }
    px(t).filter(|p| p != "0px")
}

/// A legacy colour: names and `#rgb` as CSS, bare hex digits get a `#`.
fn color(v: &str) -> Option<String> {
    let t = v.trim();
    if t.is_empty() || t.contains([';', '{', '}', '"', '\'', '<', '>', '\\']) {
        return None;
    }
    let hex = t.trim_start_matches('#');
    if (hex.len() == 3 || hex.len() == 6) && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(format!("#{hex}"));
    }
    t.chars().all(|c| c.is_ascii_alphanumeric() || "(),.% ".contains(c)).then(|| t.to_owned())
}

fn url(v: &str) -> Option<String> {
    let t = v.trim();
    (!t.is_empty() && !t.contains(['"', '\\', '\n'])).then(|| format!("url(\"{t}\")"))
}

/// `<font size>`: 1..7, or +n / -n from 3.
fn font_size(v: &str) -> Option<&'static str> {
    let t = v.trim();
    let n: i32 = if let Some(r) = t.strip_prefix('+') {
        3 + r.trim().parse::<i32>().ok()?
    } else if let Some(r) = t.strip_prefix('-') {
        3 - r.trim().parse::<i32>().ok()?
    } else {
        t.parse().ok()?
    };
    Some(["x-small", "small", "medium", "large", "x-large", "xx-large", "48px"][n.clamp(1, 7) as usize - 1])
}

/// `type` of a list or an item, where the case of a letter counts.
fn list_type(v: &str) -> Option<&'static str> {
    Some(match v.trim() {
        "1" => "decimal",
        "a" => "lower-alpha",
        "A" => "upper-alpha",
        "i" => "lower-roman",
        "I" => "upper-roman",
        t => ["disc", "circle", "square"].into_iter().find(|k| t.eq_ignore_ascii_case(k))?,
    })
}

fn attr<'a>(attrs: &'a [(String, String)], k: &str) -> Option<&'a str> {
    attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

fn hints(name: &str, attrs: &[(String, String)], cellpadding: Option<String>, css: &mut Vec<String>) {
    let get = |k: &str| attr(attrs, k);
    let mut add = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            css.push(format!("{k}:{v}"));
        }
    };
    let sized = matches!(name, "table" | "td" | "th" | "col" | "colgroup" | "img" | "hr" | "iframe" | "embed" | "object" | "video" | "canvas");
    if sized {
        add("width", get("width").and_then(dim));
    }
    if matches!(name, "table" | "td" | "th" | "tr" | "img" | "iframe" | "embed" | "object" | "video" | "canvas") {
        add("height", get("height").and_then(dim));
    }
    if matches!(name, "body" | "table" | "thead" | "tbody" | "tfoot" | "tr" | "td" | "th") {
        add("background-color", get("bgcolor").and_then(color));
        add("background-image", get("background").and_then(url));
    }
    match name {
        "body" => {
            add("color", get("text").and_then(color));
            for (side, own, both) in [
                ("margin-top", "topmargin", "marginheight"),
                ("margin-bottom", "bottommargin", "marginheight"),
                ("margin-left", "leftmargin", "marginwidth"),
                ("margin-right", "rightmargin", "marginwidth"),
            ] {
                add(side, get(own).or_else(|| get(both)).and_then(px));
            }
        }
        "ol" | "ul" | "li" => add("list-style-type", get("type").and_then(list_type).map(str::to_owned)),
        "textarea" => {
            let cols = get("cols").and_then(|v| v.trim().parse::<u16>().ok()).filter(|&n| n > 0);
            add("width", cols.map(|n| format!("{n}ch")));
        }
        "input" => {
            let text = get("type").is_none_or(|t| {
                ["text", "password", "search", "email", "url", "tel", "number"].iter().any(|k| t.trim().eq_ignore_ascii_case(k))
            });
            let size = get("size").and_then(|v| v.trim().parse::<u16>().ok()).filter(|&n| n > 0 && text);
            add("width", size.map(|n| format!("{n}ch")));
        }
        "font" | "basefont" => {
            add("font-size", get("size").and_then(font_size).map(str::to_owned));
            add("color", get("color").and_then(color));
            add(
                "font-family",
                get("face").filter(|f| !f.contains(['{', '}', ';', '<', '\\'])).map(str::to_owned),
            );
        }
        "table" => {
            add("border-spacing", get("cellspacing").and_then(px));
            match get("align").map(|a| a.trim().to_ascii_lowercase()).as_deref() {
                Some("left") => add("float", Some("left".into())),
                Some("right") => add("float", Some("right".into())),
                Some("center") => {
                    add("margin-left", Some("auto".into()));
                    add("margin-right", Some("auto".into()));
                }
                _ => {}
            }
        }
        "td" | "th" => {
            add("padding", cellpadding);
            if get("nowrap").is_some() {
                add("white-space", Some("nowrap".into()));
            }
        }
        "img" => {
            if let Some(b) = get("border").and_then(px) {
                add("border", Some(format!("{b} solid")));
            }
            add("margin-left", get("hspace").and_then(px));
            add("margin-right", get("hspace").and_then(px));
            add("margin-top", get("vspace").and_then(px));
            add("margin-bottom", get("vspace").and_then(px));
            match get("align").map(|a| a.trim().to_ascii_lowercase()).as_deref() {
                Some("left") => add("float", Some("left".into())),
                Some("right") => add("float", Some("right".into())),
                Some("middle" | "absmiddle" | "center") => add("vertical-align", Some("middle".into())),
                Some("top") => add("vertical-align", Some("top".into())),
                Some("bottom" | "baseline") => add("vertical-align", Some("baseline".into())),
                _ => {}
            }
        }
        "hr" => {
            // `size` counts the two borders of 1px.
            match get("size").and_then(|v| v.trim().trim_end_matches("px").parse::<f32>().ok()) {
                Some(size) if size > 1.0 => add("height", Some(format!("{}px", (size - 2.0).max(0.0)))),
                Some(_) => add("border-bottom-width", Some("0".into())),
                None => {}
            }
            if let Some(c) = get("color").and_then(color).or_else(|| get("noshade").map(|_| "gray".into())) {
                add("border-style", Some("solid".into()));
                add("border-color", Some(c.clone()));
                add("background-color", Some(c));
            }
            match get("align").map(|a| a.trim().to_ascii_lowercase()).as_deref() {
                Some("left") => add("margin-left", Some("0".into())),
                Some("right") => add("margin-right", Some("0".into())),
                _ => {}
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_become_weak_rules() {
        let (html, css) = rewrite(
            r#"<table width=100% cellpadding="5" bgcolor=eeeeee><tr><td width="30%">x</td><td>y</td></tr></table><font size=5 color=red>z</font>"#,
        );
        assert_eq!(
            html,
            r#"<table data-fwh="0" width=100% cellpadding="5" bgcolor=eeeeee><tr><td data-fwh="1" width="30%">x</td><td data-fwh="2">y</td></tr></table><font data-fwh="3" size=5 color=red>z</font>"#
        );
        assert!(css.contains(r#":where([data-fwh="0"]){width:100%;background-color:#eeeeee}"#), "{css}");
        assert!(css.contains(r#":where([data-fwh="1"]){width:30%;padding:5px}"#), "{css}");
        assert!(css.contains(r#":where([data-fwh="3"]){font-size:x-large;color:red}"#), "{css}");
    }

    #[test]
    fn scripts_comments_and_closed_tables_are_left_alone() {
        let src = r#"<!-- <td width=1> --><script>if (a<b) x = "<td width=2>";</script><table cellpadding=4></table><td>z</td>"#;
        let (html, css) = rewrite(src);
        assert_eq!(html, src);
        assert_eq!(css, "");
    }
}

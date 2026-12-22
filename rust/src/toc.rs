//! `toc`: a page that lists the headings of the document, as wkhtmltopdf's
//! default style sheet draws it.

use lopdf::{Document, Object, ObjectId, dictionary};

use crate::options::Opts;
use crate::outline::{Entry, escape, place};

/// What `[a href]` of line n starts with, until [`link`] makes it a jump.
const LINK: &str = "http://toc.fuwafuwapdf.invalid/";

/// Its heading (`--toc-header-text`).
pub fn heading(opts: &Opts) -> &str {
    opts.value("toc-header-text").unwrap_or("Table of Contents")
}

/// The page, listing `entries`; page numbers start after `offset`.
pub fn html(opts: &Opts, entries: &[Entry], offset: i64) -> String {
    let safe = |value: &&str| !value.contains(['<', '{', '}', ';']);
    let indent = opts.value("toc-level-indentation").filter(safe).unwrap_or("1em");
    let shrink = opts.value("toc-text-size-shrink").and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.8);
    let dots = if opts.flag("disable-dotted-lines") { "" } else { "div{border-bottom:1px dashed rgb(200,200,200)}" };
    let title = escape(heading(opts));
    let mut out = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>\
         h1{{text-align:center;font-size:20px;font-family:arial}}{dots}span{{float:right}}\
         li{{list-style:none}}ul{{font-size:20px;font-family:arial;padding-left:0}}\
         ul ul{{font-size:{}%;padding-left:{indent}}}a{{text-decoration:none;color:black}}\
         </style></head><body><h1>{title}</h1><ul>",
        shrink * 100.0
    );
    let links = !opts.flag("disable-toc-links");
    let mut open = 0;
    for (i, entry) in entries.iter().enumerate() {
        let depth = entry.depth.min(if i == 0 { 0 } else { open + 1 });
        if i > 0 {
            if depth > open {
                out.push_str("<ul>");
            } else {
                out.push_str(&"</li></ul>".repeat(open - depth));
                out.push_str("</li>");
            }
        }
        open = depth;
        let href = if links { format!(" href=\"{LINK}{i}\"") } else { String::new() };
        out.push_str(&format!(
            "<li><div><a{href}>{}</a> <span>{}</span></div>",
            escape(&entry.title),
            entry.page as i64 + 1 + offset
        ));
    }
    if !entries.is_empty() {
        out.push_str(&"</li></ul>".repeat(open));
        out.push_str("</li>");
    }
    out + "</ul></body></html>"
}

/// Make the links of every table of contents jump to `entries`.
pub fn link(doc: &mut Document, entries: &[Entry], pages: &[ObjectId]) {
    for object in doc.objects.values_mut() {
        let Ok(annotation) = object.as_dict_mut() else { continue };
        let line = annotation
            .get(b"A")
            .and_then(Object::as_dict)
            .and_then(|action| action.get(b"URI"))
            .and_then(Object::as_str)
            .ok()
            .and_then(|uri| std::str::from_utf8(uri).ok()?.strip_prefix(LINK)?.parse::<usize>().ok());
        if let Some(dest) = line.and_then(|i| place(entries.get(i)?, pages)) {
            annotation.set("A", dictionary! { "Type" => "Action", "S" => "GoTo", "D" => dest });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_nest_as_the_headings_do() {
        let entry = |title: &str, depth| Entry { title: title.into(), depth, page: 1, at: (0.0, 0.0) };
        let entries = [entry("a", 0), entry("b", 1), entry("c", 2), entry("d", 0), entry("e", 1)];
        let html = html(&Opts::default(), &entries, 5);
        for tag in ["ul", "li"] {
            let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
            assert_eq!(html.matches(&open).count(), html.matches(&close).count(), "{html}");
        }
        assert_eq!(html.matches("<span>7</span>").count(), 5);
        assert!(html.contains("c</a> <span>7</span></div></li></ul></li></ul></li><li><div><a href="), "{html}");
    }
}

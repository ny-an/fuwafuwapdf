//! `position: fixed` as wkhtmltopdf 0.12.6.1 prints it: once in the document,
//! placed against the whole of it. The switches hold for the whole process,
//! hence a file of its own.

use fuwafuwapdf::{Base, scale::scale_pages};
use lopdf::Document;

/// The pages that show the mark, of three pages 1000 px tall: two full ones
/// and one line of 30 px, 2030 px in all.
fn shown_on(mark: &str) -> Vec<usize> {
    let (count, pages) = marked(&format!(
        "<div style='{mark}'>WXYZ</div><div class=p>a</div><div class=p>b</div><div style='height:30px'>c</div>"
    ));
    assert_eq!(count, 3, "{mark}");
    pages
}

/// How many pages 1000 px tall `body` fills, and those that show the mark.
fn marked(body: &str) -> (usize, Vec<usize>) {
    fuwafuwapdf::set_wk_compat(false, true);
    let html = format!(
        "<!DOCTYPE html><html><head><style>@page{{size:800px 1000px;margin:0}}\
         body{{margin:0;font:20px/30px sans-serif}}.p{{height:1000px}}</style></head><body>{body}</body></html>"
    );
    let pdf = fuwafuwapdf::render(&html, &Base::Dir(None), &fuwafuwapdf::config(None), None).unwrap();
    let doc = Document::load_mem(&scale_pages(&pdf, 4.0 / 3.0).unwrap()).unwrap();
    let count = doc.get_pages().len();
    let texts: Vec<String> = (1..=count).map(|n| doc.extract_text(&[n as u32]).unwrap_or_default()).collect();
    (count, (1..=count).filter(|&n| texts[n - 1].contains("WXYZ")).collect())
}

#[test]
fn a_fixed_box_is_drawn_once_where_it_lies_in_the_document() {
    for (inset, page) in
        [("top:0", 1), ("left:0", 1), ("top:50%", 2), ("top:1500px", 2), ("bottom:0", 3), ("bottom:600px", 2)]
    {
        assert_eq!(shown_on(&format!("position:fixed;{inset}")), [page], "{inset}");
    }
    // The same containing block holds for an absolute box.
    assert_eq!(shown_on("position:absolute;bottom:0"), [3]);
}

#[test]
fn a_fixed_box_stays_when_bare_text_after_a_page_break_moves() {
    let mark = |style: &str| format!("<div style='{style}'>WXYZ</div>");
    let broken = "<div style='page-break-after:always'>a</div>";
    for (body, pages, page) in [
        (format!("{}{broken}c", mark("position:fixed;top:50px")), 2, 1),
        (format!("{broken}c{}", mark("position:fixed;top:50px")), 2, 1),
        (format!("{}{broken}c", mark("position:absolute;top:50px")), 2, 1),
        (format!("{}t{broken}<div>c</div>", mark("position:fixed;top:80px")), 2, 1),
        (format!("{}{broken}{broken}c", mark("position:fixed;bottom:0")), 3, 3),
        (format!("{}{broken}{broken}c", mark("position:fixed;bottom:100px")), 3, 2),
    ] {
        assert_eq!(marked(&body), (pages, vec![page]), "{body}");
    }
}

#[test]
fn a_fixed_box_below_the_document_adds_no_page() {
    assert_eq!(marked("<div style='position:fixed;top:1500px'>WXYZ</div><p>a</p>"), (1, vec![]));
}

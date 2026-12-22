//! What pages look like without CSS of their own, as wkhtmltopdf 0.12.6.1
//! draws them. The switches hold for the whole process, hence a file of its
//! own.

use fuwafuwapdf::{Base, inject_head, legacy, page_css};
use lopdf::content::Content;
use lopdf::{Document, Object};

fn page(body: &str) -> Document {
    fuwafuwapdf::set_wk_compat(false, true);
    let source = format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>");
    let (source, css) = legacy::rewrite(&source);
    let css = format!("<style>{}{css}@page{{margin:0}}body{{margin:0;font:20px/30px sans-serif}}</style>", page_css::DEFAULT_CSS);
    let pdf = fuwafuwapdf::render(&inject_head(&source, &css), &Base::Dir(None), &fuwafuwapdf::config(None), None).unwrap();
    Document::load_mem(&pdf).unwrap()
}

/// How far down the page a mark after `body` is, in CSS px.
fn height(body: &str) -> f32 {
    let doc = page(&format!("{body}<div style='width:7px;height:7px;background:#010203'></div>"));
    let id = doc.get_pages()[&1];
    let content = Content::decode(&doc.get_page_content(id)).unwrap();
    let mut y = None;
    let mut stack = vec![(1.0, 0.0)];
    let number = |o: &Object| o.as_float().unwrap();
    for op in &content.operations {
        let (scale, shift) = *stack.last().unwrap();
        match op.operator.as_str() {
            "q" => stack.push((scale, shift)),
            "Q" => drop(stack.pop()),
            "cm" => *stack.last_mut().unwrap() = (scale * number(&op.operands[3]), shift + scale * number(&op.operands[5])),
            "m" | "re" => y = Some(shift + scale * number(&op.operands[1])),
            _ => {}
        }
    }
    let paper = 841.89;
    (paper - y.expect("the mark")) * 96.0 / 72.0
}

fn assert_height(body: &str, expected: f32) {
    let got = height(body);
    assert!((got - expected).abs() < 1.5 || (got - 7.0 - expected).abs() < 1.5, "{body}: {got}, not {expected}");
}

#[test]
fn description_lists_are_blocks() {
    // A line for each and 20 below; a page cuts the margin at its top.
    assert_height("<dl><dt>a</dt><dd>b</dd></dl>", 80.0);
    assert_height("<div>a</div><dl><dt>b</dt></dl>", 100.0);
}

#[test]
fn lists_in_lists_have_no_margins() {
    assert_height("<ul><li>a<ul><li>b<ol><li>c</ol></ul></ul>", 110.0);
    assert_height("<div>a</div><menu><li>b</menu>", 100.0);
}

#[test]
fn headings_in_sections_are_smaller() {
    // 30 px, and .83 of it below.
    assert_height("<section><h1 style='line-height:1'>a</h1></section>", 30.0 + 24.9);
}

#[test]
fn attributes_of_lists_and_the_body() {
    let (_, css) = legacy::rewrite("<body topmargin=30 marginwidth=5><ol type=A><li type=i></ol><ul type=SQUARE></ul><input size=9><input type=checkbox size=9>");
    for rule in [
        "{margin-top:30px;margin-left:5px;margin-right:5px}",
        "{list-style-type:upper-alpha}",
        "{list-style-type:lower-roman}",
        "{list-style-type:square}",
        "{width:9ch}",
    ] {
        assert_eq!(css.matches(rule).count(), 1, "{rule}");
    }
}

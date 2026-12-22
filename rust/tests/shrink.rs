//! Smart shrinking, as wkhtmltopdf 0.12.6.1 does it: content wider than the
//! page makes the page wider, up to 1.6 times, and it is all drawn smaller.

use std::process::Command;

use lopdf::content::Content;
use lopdf::{Document, Object};

/// How wide 500 CSS px above `body` are on the page, in pt.
fn width(name: &str, body: &str, args: &[&str]) -> f32 {
    let dir = std::env::temp_dir().join(format!("fuwafuwapdf-shrink-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let html = format!(
        "<!DOCTYPE html><html><body style='margin:0'><div style='width:500px;height:20px;background:#ff0000'></div>{body}</body></html>"
    );
    std::fs::write(dir.join("a.html"), html).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_fuwafuwapdf")).current_dir(&dir).args(args).args(["a.html", "a.pdf"]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let doc = Document::load(dir.join("a.pdf")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let content = Content::decode(&doc.get_page_content(doc.get_pages()[&1])).unwrap();
    let number = |o: &Object| o.as_float().unwrap();
    let mut scales = vec![1.0];
    let mut red = false;
    let mut start = 0.0;
    for op in &content.operations {
        let scale = *scales.last().unwrap();
        match op.operator.as_str() {
            "q" => scales.push(scale),
            "Q" => drop(scales.pop()),
            "cm" => *scales.last_mut().unwrap() = scale * number(&op.operands[0]),
            "rg" | "scn" | "sc" => red = op.operands.len() == 3 && number(&op.operands[0]) == 1.0 && number(&op.operands[1]) == 0.0,
            "re" if red => return scale * number(&op.operands[2]),
            "m" => start = number(&op.operands[0]),
            "l" if red && number(&op.operands[0]) != start => return scale * (number(&op.operands[0]) - start).abs(),
            _ => {}
        }
    }
    panic!("no red box");
}

#[test]
fn wide_content_shrinks_the_page() {
    let plain = width("plain", "", &[]);
    // The page area of A4 is 896 px wide at first.
    let shrunk = |name: &str, body: &str| 896.0 * width(name, body, &[]) / plain;
    for (name, body, expected) in [
        ("fits", "<div style='width:890px'>x</div>", 896.0),
        ("block", "<div style='width:1200px'>x</div>", 669.0),
        ("absolute", "<div style='position:absolute;left:1100px;width:100px'>x</div>", 669.0),
        ("relative", "<div style='position:relative;left:1100px;width:100px'>x</div>", 669.0),
        ("transform", "<div style='transform:translate(1100px,0);width:100px'>x</div>", 669.0),
        ("limit", "<div style='width:3000px'>x</div>", 560.0),
        ("clipped", "<div style='overflow:hidden;width:100px'><div style='width:1200px'>x</div></div>", 896.0),
        ("fixed", "<div style='position:fixed;left:1100px;width:100px'>x</div>", 896.0),
    ] {
        let got = shrunk(name, body);
        assert!((got - expected).abs() < 3.0, "{name}: {got}, not {expected}");
    }
    let wide = "<div style='width:1200px'>x</div>";
    assert!((width("off", wide, &["--disable-smart-shrinking"]) - 375.0).abs() < 1.0);
}

/// The part of the content past the page area is not drawn over the margin.
#[test]
fn content_is_cut_at_the_page_area() {
    let dir = std::env::temp_dir().join(format!("fuwafuwapdf-cut-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.html"), "<body style='margin:0'><div style='width:3000px;background:red'>x</div></body>").unwrap();
    let clips = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_fuwafuwapdf")).current_dir(&dir).args(args).args(["a.html", "a.pdf"]).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let doc = Document::load(dir.join("a.pdf")).unwrap();
        let content = Content::decode(&doc.get_page_content(doc.get_pages()[&1])).unwrap();
        content.operations.iter().filter(|op| op.operator == "W").count()
    };
    let (compat, modern) = (clips(&[]), clips(&["--fuwafuwapdf-modern"]));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!((compat, modern), (1, 0));
}

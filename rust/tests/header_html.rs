//! `--header-html` and `--footer-html` through the command.

use std::path::PathBuf;
use std::process::Command;

use lopdf::{Document, Object};

/// A page of a PDF: the forms drawn on it, each with its left and top edge in
/// pt from the bottom left of the paper, and the page's own text.
#[derive(Debug)]
struct Drawn {
    forms: Vec<(String, f32, f32)>,
    text: String,
}

struct Case {
    dir: PathBuf,
}

const NUMBERED: &str = "<!DOCTYPE html><html><head><script>function subst(){/* location.search */}</script></head>\
    <body style='margin:0' onload='subst()'><div style='height:50px'>p <span class='page'></span>/<span class='topage'></span></div></body></html>";
const PLAIN: &str = "<!DOCTYPE html><html><body style='margin:0'><div style='height:50px'>plain</div></body></html>";

impl Case {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("fuwafuwapdf-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let case = Self { dir };
        case.write("numbered.html", NUMBERED);
        case.write("plain.html", PLAIN);
        case.write("body.html", &format!("<html><body>{}</body></html>", "<p>line</p>".repeat(100)));
        case.write("one.html", "<html><body><p>one</p></body></html>");
        case
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.dir.join(name), text).unwrap();
    }

    /// Run the command in the folder of the case; its PDF and its warnings.
    fn run(&self, args: &[&str]) -> (Document, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_fuwafuwapdf"))
            .current_dir(&self.dir)
            .args(args)
            .arg("out.pdf")
            .output()
            .unwrap();
        let messages = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(out.status.success(), "{args:?}: {messages}");
        (Document::load(self.dir.join("out.pdf")).unwrap(), messages)
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn pages(doc: &Document) -> Vec<Drawn> {
    doc.get_pages()
        .into_iter()
        .map(|(number, id)| {
            let content = String::from_utf8_lossy(&doc.get_page_content(id)).into_owned();
            let forms = content
                .lines()
                .filter_map(|line| {
                    let line = line.strip_prefix("q ")?.strip_suffix(" Do Q")?;
                    let words: Vec<&str> = line.split_whitespace().collect();
                    let name = words.last()?.strip_prefix('/')?;
                    let n = |i: usize| words[i].parse::<f32>().unwrap();
                    Some((name.to_owned(), n(4), n(5) + n(0) * form_height(doc, id, name)))
                })
                .collect();
            Drawn { forms, text: doc.extract_text(&[number]).unwrap_or_default() }
        })
        .collect()
}

/// The height of the page a form was laid out on.
fn form_height(doc: &Document, page: lopdf::ObjectId, name: &str) -> f32 {
    let page = doc.get_dictionary(page).unwrap();
    let forms = page.get(b"Resources").unwrap().as_dict().unwrap().get(b"XObject").unwrap().as_dict().unwrap();
    let form = doc.get_object(forms.get(name.as_bytes()).unwrap().as_reference().unwrap()).unwrap();
    let bbox = form.as_stream().unwrap().dict.get(b"BBox").unwrap().as_array().unwrap();
    bbox.last().map(Object::as_float).unwrap().unwrap() / 2.0
}

const A4: f32 = 297.0 * 72.0 / 25.4;
/// 50px at 0.6 pt.
const BAND: f32 = 30.0;

#[test]
fn without_margins_the_page_makes_room_for_both() {
    let case = Case::new("room");
    let (doc, messages) = case.run(&[
        "--header-html", "numbered.html", "--footer-html", "numbered.html", "--footer-spacing", "10", "body.html",
    ]);
    assert_eq!(messages, "");
    let pages = pages(&doc);
    assert!(pages.len() > 1);
    for page in &pages {
        let [header, footer] = &page.forms[..] else { panic!("{page:?}") };
        // The margin is 4/3 of the header, which ends at the page area.
        assert!((header.2 - (A4 - BAND / 3.0)).abs() < 1.0, "{header:?}");
        assert!((footer.2 - BAND * 4.0 / 3.0).abs() < 1.0, "{footer:?}");
        assert!((header.1 - 10.0 * 72.0 / 25.4).abs() < 0.1, "{header:?}");
    }
    // Every page has its own number.
    assert_ne!(pages[0].forms[0].0, pages[1].forms[0].0);
}

#[test]
fn a_given_margin_holds_the_header_and_its_spacing() {
    let case = Case::new("margin");
    let given = ["--margin-top", "40mm", "--header-spacing", "5", "--header-html", "plain.html"];
    let (alone, _) = case.run(&[&given[..], &["body.html"]].concat());
    let (both, _) = case.run(&[&given[..], &["--footer-html", "plain.html", "body.html"]].concat());
    // The header ends 5 mm above the page area, 40 mm down. When the footer
    // has no margin, the spacing adds to the margin of the header instead.
    for (doc, end) in [(alone, 35.0), (both, 40.0)] {
        let pages = pages(&doc);
        let foot = A4 - end * 72.0 / 25.4;
        for page in &pages {
            assert!((page.forms[0].2 - BAND - foot).abs() < 1.0, "{page:?}");
            // One drawing for all pages.
            assert_eq!(page.forms[0].0, pages[0].forms[0].0);
            assert!(page.text.contains("line"));
        }
    }
}

#[test]
fn a_side_without_a_page_gets_no_margin_when_the_other_is_measured() {
    let case = Case::new("side");
    let lines = |args: &[&str]| pages(&case.run(args).0)[0].text.matches("line").count();
    let alone = lines(&["--header-html", "plain.html", "body.html"]);
    assert_eq!(alone, lines(&["--header-html", "plain.html", "--margin-bottom", "60mm", "body.html"]));
    let top = ["--header-html", "plain.html", "--margin-top", "15mm"];
    assert!(lines(&[&top[..], &["body.html"]].concat()) > lines(&[&top[..], &["--margin-bottom", "60mm", "body.html"]].concat()));
}

#[test]
fn a_cover_has_no_header_and_counts_as_a_page() {
    let case = Case::new("cover");
    let (doc, _) = case.run(&["--header-html", "plain.html", "cover", "one.html", "one.html"]);
    let forms: Vec<usize> = pages(&doc).iter().map(|p| p.forms.len()).collect();
    assert_eq!(forms, [0, 1]);
}

#[test]
fn a_logo_on_every_page_is_stored_once() {
    let case = Case::new("logo");
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
    case.write("logo.html", &NUMBERED.replace("p <span", &format!("<img width=20 src='data:image/png;base64,{png}'><span")));
    let (doc, _) = case.run(&["--header-html", "logo.html", "body.html"]);
    let images = doc
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter(|s| s.dict.get(b"Subtype").is_ok_and(|t| t.as_name().is_ok_and(|n| n == b"Image")))
        .count();
    assert!(pages(&doc).len() > 1);
    // The picture and its mask.
    assert!((1..=2).contains(&images), "{images}");
}

#[test]
fn a_script_that_does_more_is_warned_about() {
    let case = Case::new("script");
    case.write(
        "hide.html",
        &NUMBERED.replace("/* location.search */", "document.getElementById('h').style.display='none'"),
    );
    let (_, messages) = case.run(&["--header-html", "hide.html", "one.html"]);
    assert!(messages.contains("JavaScript in --header-html is not run"), "{messages}");
    let (_, messages) = case.run(&["-q", "--header-html", "hide.html", "one.html"]);
    assert_eq!(messages, "");
}

#[test]
fn a_missing_file_is_an_error() {
    let case = Case::new("missing");
    let out = Command::new(env!("CARGO_BIN_EXE_fuwafuwapdf"))
        .current_dir(&case.dir)
        .args(["--footer-html", "none.html", "one.html", "out.pdf"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--footer-html"));
}

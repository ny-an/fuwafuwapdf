//! Regressions of things documents commonly do: links in a line of text,
//! boxes fixed to the page, long tables.

use fuwafuwapdf::{Base, scale::scale_pages};
use lopdf::{Dictionary, Document, Object};

/// The PDF of `body` as the command writes it, on a 800 x 1000 px page
/// without margins, one CSS px to one unit of [`Link`].
fn pdf(body: &str) -> Document {
    let html = format!(
        "<html><head><style>@page{{size:800px 1000px;margin:0}}body{{margin:0;font:20px/30px sans-serif}}p{{margin:0}}\
         </style></head><body>{body}</body></html>"
    );
    let bytes = fuwafuwapdf::render(&html, &Base::Dir(None), &fuwafuwapdf::config(None), None).unwrap();
    // One px prints as 0.75 pt: make it 1 pt, which also goes through the
    // scaling of the command.
    Document::load_mem(&scale_pages(&bytes, 4.0 / 3.0).unwrap()).unwrap()
}

#[derive(Debug)]
struct Link {
    page: usize,
    uri: String,
    /// Left, top, right, bottom in px from the top left of the page.
    rect: [f32; 4],
}

impl Link {
    fn width(&self) -> f32 {
        self.rect[2] - self.rect[0]
    }
}

fn dict<'a>(doc: &'a Document, object: &'a Object) -> &'a Dictionary {
    match object {
        Object::Reference(id) => doc.get_object(*id).unwrap().as_dict().unwrap(),
        _ => object.as_dict().unwrap(),
    }
}

fn annotations(doc: &Document) -> Vec<(usize, &Dictionary)> {
    let mut out = Vec::new();
    for (index, id) in doc.get_pages().into_values().enumerate() {
        let page = doc.get_object(id).unwrap().as_dict().unwrap();
        let Ok(annots) = page.get(b"Annots") else { continue };
        let annots = match annots {
            Object::Reference(id) => doc.get_object(*id).unwrap(),
            _ => annots,
        };
        out.extend(annots.as_array().unwrap().iter().map(|a| (index, dict(doc, a))));
    }
    out
}

fn links(doc: &Document) -> Vec<Link> {
    annotations(doc)
        .into_iter()
        .filter_map(|(page, annotation)| {
            let action = dict(doc, annotation.get(b"A").ok()?);
            let uri = String::from_utf8(action.get(b"URI").ok()?.as_str().ok()?.to_vec()).ok()?;
            let r: Vec<f32> =
                annotation.get(b"Rect").ok()?.as_array().ok()?.iter().map(|v| v.as_float().unwrap()).collect();
            Some(Link { page, uri, rect: [r[0], 1000.0 - r[3], r[2], 1000.0 - r[1]] })
        })
        .collect()
}

fn one<'a>(links: &'a [Link], uri: &str) -> &'a Link {
    let found: Vec<&Link> = links.iter().filter(|l| l.uri.contains(uri)).collect();
    assert_eq!(found.len(), 1, "{uri}: {links:?}");
    found[0]
}

#[test]
fn a_link_covers_its_own_text_not_the_line() {
    let doc = pdf("<p>Left <a href='http://x/a'>AAAA</a> and <a href='http://x/b'>BBBB</a></p>\
         <p style='text-align:right'><a href='http://x/r'>right</a></p>");
    let links = links(&doc);
    let (a, b, r) = (one(&links, "/a"), one(&links, "/b"), one(&links, "/r"));
    assert!(a.rect[0] > 20.0 && a.width() > 30.0 && a.width() < 100.0, "{a:?}");
    assert!(b.rect[0] > a.rect[2] + 10.0 && b.width() < 100.0, "{a:?} {b:?}");
    assert!(r.rect[0] > 700.0 && (r.rect[2] - 800.0).abs() < 1.0, "{r:?}");
}

#[test]
fn a_link_over_two_lines_has_an_area_on_each() {
    let words = "word ".repeat(12);
    let doc = pdf(&format!("<p style='width:400px'>{words}<a href='http://x/w'>{words}</a>tail</p>"));
    let links = links(&doc);
    assert!(links.len() >= 2, "{links:?}");
    for pair in links.windows(2) {
        assert!((pair[1].rect[1] - pair[0].rect[1] - 30.0).abs() < 1.0, "{links:?}");
    }
    // It starts in the middle of a line and ends in the middle of another.
    assert!(links[0].rect[0] > 50.0, "{links:?}");
    assert!(links.last().unwrap().rect[2] < 390.0, "{links:?}");
}

#[test]
fn a_link_that_is_a_box_is_clickable_all_over() {
    let doc = pdf("<p><a href='http://x/i' style='display:inline-block;padding:10px 20px'>button</a></p>\
         <a href='http://x/b' style='display:block;width:300px;padding:10px'>block</a>\
         <a href='http://x/c'><div style='width:200px;height:90px'>card<br>two</div></a>\
         <p><a href='http://x/p' style='padding:0 15px'>pad</a></p>");
    let links = links(&doc);
    let size = |uri| {
        let r = one(&links, uri).rect;
        (r[2] - r[0], r[3] - r[1])
    };
    assert_eq!(size("/i").1.round(), 50.0);
    assert_eq!((size("/b").0.round(), size("/b").1.round()), (320.0, 50.0));
    assert_eq!((size("/c").0.round(), size("/c").1.round()), (200.0, 90.0));
    assert_eq!(one(&links, "/p").rect[0].round(), 0.0);
}

#[test]
fn a_moved_link_moves_its_area() {
    let doc = pdf("<p><a href='http://x/m' style='position:relative;left:100px;top:40px'>moved</a></p>\
         <p style='columns:2;width:600px;column-gap:0'>one<br>two<br><a href='http://x/k'>three</a><br>four</p>");
    let links = links(&doc);
    assert_eq!(one(&links, "/m").rect[0].round(), 100.0);
    assert!(one(&links, "/m").rect[1] > 40.0);
    assert_eq!(one(&links, "/k").rect[0].round(), 300.0);
}

#[test]
fn a_link_in_a_repeated_table_head_is_on_every_page() {
    let rows = "<tr><td>row</td></tr>".repeat(60);
    let doc = pdf(&format!(
        "<table><thead><tr><th>see <a href='http://x/h'>here</a></th></tr></thead><tbody>{rows}</tbody></table>"
    ));
    let links = links(&doc);
    let pages: Vec<usize> = (0..doc.get_pages().len()).collect();
    assert!(pages.len() > 1);
    assert_eq!(links.iter().map(|l| l.page).collect::<Vec<_>>(), pages, "{links:?}");
    assert!((links[0].rect[1] - links[1].rect[1]).abs() < 3.0, "{links:?}");
}

#[test]
fn an_inner_link_jumps_to_its_target_on_a_scaled_page() {
    let doc = pdf("<p><a href='#t'>go</a></p><div style='height:600px'></div><h2 id='t' style='margin:0'>target</h2>");
    let annotation = annotations(&doc)[0].1;
    let destination = match annotation.get(b"A") {
        Ok(action) => dict(&doc, action).get(b"D").unwrap(),
        Err(_) => annotation.get(b"Dest").unwrap(),
    };
    let destination = match destination {
        Object::Reference(id) => doc.get_object(*id).unwrap(),
        _ => destination,
    };
    let y = destination.as_array().unwrap()[3].as_float().unwrap();
    assert!((1000.0 - y - 630.0).abs() < 2.0, "{destination:?}");
}

/// The text of each page.
fn texts(body: &str) -> Vec<String> {
    let doc = pdf(body);
    (1..=doc.get_pages().len() as u32).map(|n| doc.extract_text(&[n]).unwrap_or_default()).collect()
}

/// As the CSS specifications say, and with `--fuwafuwapdf-modern`; see
/// `fixed_once.rs` for what wkhtmltopdf does.
#[test]
fn text_fixed_to_the_page_is_on_every_page() {
    let flow = "<p>line</p>".repeat(60);
    for css in [
        "bottom:0",
        "top:0",
        "left:0",
        "top:50%;left:50%",
        "top:40%;left:20%;transform:rotate(-30deg)",
        "bottom:0;width:100%;text-align:center",
        "",
    ] {
        let mark = format!("<div style='position:fixed;{css}'>WXYZ</div>");
        for body in [format!("{mark}{flow}"), format!("{flow}{mark}")] {
            let pages = texts(&body);
            assert_eq!(pages.len(), 2, "{css}");
            assert!(pages.iter().all(|t| t.contains("WXYZ")), "{css}: {pages:?}");
        }
    }
}

/// The walk that decides the breaks of a table looks at the nearest rows
/// first; it must break where the full walk does.
#[test]
fn a_long_table_keeps_every_row_in_order() {
    let rows: String = (0..700).map(|i| format!("<tr><td>r{i}</td><td>x</td></tr>")).collect();
    let text = texts(&format!("<table>{rows}</table>")).join(" ");
    let found: Vec<usize> =
        text.split_whitespace().filter_map(|w| w.strip_prefix('r')?.parse().ok()).collect();
    assert_eq!(found, (0..700).collect::<Vec<_>>());
}

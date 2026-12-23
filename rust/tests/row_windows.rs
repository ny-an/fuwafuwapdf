//! Long tables drawn a window of rows at a time: the same pages as when the
//! whole document is laid out at once.

use fulgur_raikiri::{RenderOptions, render_html_in_row_windows, render_html_with_options};
use lopdf::{Document, Object, content::Content};

const ROWS: usize = 700;

/// The settings of the command, which bookmarks headings.
fn config() -> fulgur_core::config::Config {
    let mut config = fuwafuwapdf::config(None);
    config.bookmarks = true;
    config
}

fn whole(html: &str) -> Vec<u8> {
    let options = RenderOptions {
        row_windows: None,
        ..Default::default()
    };
    render_html_with_options(html, None, &config(), &options).unwrap()
}

fn in_windows(html: &str) -> Option<Vec<u8>> {
    render_html_in_row_windows(html, &config()).unwrap()
}

fn page(css: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><title>Long</title><style>\
         @page{{size:A4;margin:10mm}}body{{font:10pt sans-serif}}\
         table{{width:100%;border-collapse:collapse}}td,th{{border:1px solid #999;padding:3px 6px}}\
         {css}</style></head><body>{body}</body></html>"
    )
}

/// `count` rows of four cells, each with `more(i)` after it.
fn rows(count: usize, more: impl Fn(usize) -> String) -> String {
    (0..count)
        .map(|i| {
            let words = "words that may wrap ".repeat(1 + i * 7 % 5 * usize::from(i % 9 == 0) * 3);
            format!(
                "<tr><td>{i}</td><td>Item {} {words}</td><td>{}</td><td><b>{}</b></td></tr>\n{}",
                i * 7919 % 9973,
                i * 37 % 200,
                i * 104_729 % 1_000_000,
                more(i)
            )
        })
        .collect()
}

const HEAD: &str = "<thead><tr><th>No</th><th>Item</th><th>Count</th><th>Sum</th></tr></thead>";

fn table(rows: &str) -> String {
    format!("<table>{HEAD}<tbody>{rows}</tbody></table>")
}

fn close(a: &Object, b: &Object) -> bool {
    let number = |object: &Object| match object {
        Object::Integer(value) => Some(*value as f32),
        Object::Real(value) => Some(*value),
        _ => None,
    };
    match (a, b) {
        (Object::Array(a), Object::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b))
        }
        _ => match (number(a), number(b)) {
            // How far a box goes on past the page does not show.
            (Some(a), Some(b)) => (a.clamp(-50.0, 900.0) - b.clamp(-50.0, 900.0)).abs() < 0.02,
            _ => a == b,
        },
    }
}

/// Fails unless both PDFs draw the same on every page, but for the rounding
/// of places far down the document.
fn assert_draw_the_same(a: &[u8], b: &[u8]) {
    let (a, b) = (
        Document::load_mem(a).unwrap(),
        Document::load_mem(b).unwrap(),
    );
    let (pages_a, pages_b) = (a.get_pages(), b.get_pages());
    assert_eq!(pages_a.len(), pages_b.len());
    for (number, id) in &pages_a {
        let of = |doc: &Document, id| {
            Content::decode(&doc.get_page_content(id))
                .unwrap()
                .operations
        };
        let (a, b) = (of(&a, *id), of(&b, pages_b[number]));
        for (at, (a, b)) in a.iter().zip(&b).enumerate() {
            assert!(
                a.operator == b.operator
                    && a.operands.len() == b.operands.len()
                    && a.operands.iter().zip(&b.operands).all(|(a, b)| close(a, b)),
                "page {number}, operation {at}: {a:?} and {b:?}"
            );
        }
        assert_eq!(a.len(), b.len(), "page {number}");
    }
}

fn check(name: &str, html: &str) {
    let windows = in_windows(html).unwrap_or_else(|| panic!("{name}: laid out whole"));
    eprintln!("{name}");
    assert_draw_the_same(&whole(html), &windows);
}

#[test]
fn draws_the_pages_of_a_whole_layout() {
    let none = |_: usize| String::new();
    let plain = rows(ROWS, none);
    let intro = "<h1>Report</h1><p>Some words before the table.</p>";
    let outro = "<h2>Notes</h2><ul><li>One</li><li>Two</li></ul>";
    let around = |table: &str| format!("{intro}{table}{outro}");

    check("a header group", &page("", &around(&table(&plain))));
    check(
        "no groups",
        &page("", &around(&format!("<table>{plain}</table>"))),
    );
    check(
        "fixed columns",
        &page("table{table-layout:fixed}", &around(&table(&plain))),
    );
    check(
        "stripes",
        &page(
            "tr:nth-child(even){background:#eef}",
            &around(&table(&plain)),
        ),
    );
    let sums = |i: usize| match i % 20 {
        19 => format!(
            "<tr class=sum><td colspan=3>Sum {i}</td><td>{}</td></tr>",
            i * 31
        ),
        _ => String::new(),
    };
    check(
        "sums",
        &page(".sum{background:#eee}", &around(&table(&rows(ROWS, sums)))),
    );
    let rule = "tr:nth-child(7n+1) td{border-top:4px solid #c33}";
    check("thick borders", &page(rule, &around(&table(&plain))));
    let bottom = "<tfoot><tr><td colspan=3>Total</td><td>1</td></tr></tfoot>";
    let with_end =
        format!("<table><caption>Items</caption>{HEAD}{bottom}<tbody>{plain}</tbody></table>");
    check(
        "a caption and a footer group",
        &page("", &around(&with_end)),
    );
    let two = format!("{}<h2>More</h2>{}", table(&plain), table(&plain));
    check("two tables", &page("", &around(&two)));
}

#[test]
fn goes_on_counting_across_windows() {
    let counted = page(
        "tbody tr{counter-increment:row}td:first-child:before{content:counter(row) '. '}\
         .end:after{content:counter(row)}",
        &format!(
            "<ol><li>One</li><li>{}</li><li>Three</li></ol><p class=end>Rows: </p>",
            table(&rows(ROWS, |_| String::new()))
        ),
    );
    check("counters", &counted);
}

#[test]
fn works_inside_the_boxes_of_common_layouts() {
    let table = table(&rows(ROWS, |_| String::new()));
    let grid = "*{box-sizing:border-box}.row{margin:0 -15px}.row:after{content:'';display:table;clear:both}\
                .col{position:relative;min-height:1px;padding:0 15px}\
                .half{float:left;width:50%}";
    let columns = format!(
        "<div class=row><div class=half>Left</div><div class=half>Right</div></div>\
         <div class=row><div class=col>{table}</div></div><p>After</p>"
    );
    check("a grid", &page(grid, &columns));
    let sheet = ".sheet{min-height:277mm;overflow:hidden;position:relative;padding:5mm;border:1px solid}\
                 .stamp{position:absolute;top:0;right:0}";
    let stamped = format!("<div class=sheet><div class=stamp>Copy</div>{table}<p>After</p></div>");
    check("a sheet", &page(sheet, &stamped));
}

#[test]
fn lays_out_whole_what_windows_could_change() {
    let table = table(&rows(ROWS, |_| String::new()));
    let short = "<table><tr><td>One</td></tr></table>";
    for (name, html) in [
        ("no long table", page("", short)),
        (
            "a table in a cell",
            page("", &format!("<table><tr><td>{table}</td></tr></table>")),
        ),
        (
            "a table in a float",
            page("", &format!("<div style='float:left;width:100%'>{table}</div>")),
        ),
        (
            "a box pulled up",
            page("", &format!("{table}<p style='margin-top:-8px'>After</p>")),
        ),
        (
            "a box from the bottom",
            page(
                "",
                &format!("<p style='position:absolute;bottom:0'>End</p>{table}"),
            ),
        ),
        (
            "an inline block",
            page(
                "",
                &format!("<div style='display:inline-block'>{table}</div>"),
            ),
        ),
    ] {
        assert!(in_windows(&html).is_none(), "{name}");
    }
}

#[test]
fn keeps_links_and_bookmarks() {
    let linked: String = (0..ROWS)
        .map(|i| {
            format!(
                "<tr id=r{i}><td>{i}</td><td><a href='#r{}'>Row</a></td><td>\
                 <a href='https://example.com/{i}'>Out</a></td><td><h3>Head {i}</h3></td></tr>",
                i * 37 % ROWS
            )
        })
        .collect();
    let html = page("h3{font-size:10pt;margin:0}", &table(&linked));
    let windows = in_windows(&html).expect("in windows");
    let whole = whole(&html);
    assert_draw_the_same(&whole, &windows);
    assert_eq!(navigation(&whole), navigation(&windows));
}

/// Every link and bookmark: its page or title, and where it leads.
fn navigation(pdf: &[u8]) -> Vec<String> {
    let doc = Document::load_mem(pdf).unwrap();
    let pages: std::collections::HashMap<_, _> = doc
        .get_pages()
        .into_iter()
        .map(|(number, id)| (id, number))
        .collect();
    let place = |object: &Object| -> String {
        let object = doc.dereference(object).unwrap().1;
        let Object::Array(parts) = object else {
            return format!("{object:?}");
        };
        parts
            .iter()
            .map(|part| match part {
                Object::Reference(id) => format!("p{} ", pages[id]),
                Object::Real(value) => format!("{value:.1} "),
                other => format!("{other:?} "),
            })
            .collect()
    };
    let target = |dict: &lopdf::Dictionary| {
        let action = dict
            .get(b"A")
            .ok()
            .map(|a| doc.dereference(a).unwrap().1.as_dict().unwrap());
        let dest = dict.get(b"Dest").or_else(|_| action.unwrap().get(b"D"));
        match dest {
            Ok(dest) => place(dest),
            Err(_) => format!("{:?}", action.unwrap().get(b"URI").unwrap()),
        }
    };
    let mut found = Vec::new();
    for (id, number) in &pages {
        let page = doc.get_dictionary(*id).unwrap();
        let Ok(annotations) = page.get(b"Annots") else {
            continue;
        };
        for annotation in doc.dereference(annotations).unwrap().1.as_array().unwrap() {
            let annotation = doc.dereference(annotation).unwrap().1.as_dict().unwrap();
            let rect: Vec<_> = annotation
                .get(b"Rect")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|side| side.as_float().unwrap().round())
                .collect();
            found.push(format!("{number} {rect:?} {}", target(annotation)));
        }
    }
    for object in doc.objects.values() {
        if let Ok(dict) = object.as_dict()
            && let (Ok(title), true) = (dict.get(b"Title"), dict.has(b"Parent"))
        {
            found.push(format!("{title:?} {}", target(dict)));
        }
    }
    found.sort();
    assert!(found.len() >= 3 * ROWS, "{}", found.len());
    found
}

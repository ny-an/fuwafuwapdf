//! Options that change the finished PDF or how its inputs are loaded,
//! through the command.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use fuwafuwapdf::outline;
use lopdf::Document;

struct Case {
    dir: PathBuf,
}

impl Case {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("fuwafuwapdf-options-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let case = Self { dir };
        let page = |title: &str, body: &str| {
            format!("<!DOCTYPE html><html><head><title>{title}</title><style>.p{{height:900px}}</style></head><body>{body}</body></html>")
        };
        case.write("a.html", &page("A", "<h1>One</h1><h2>One.1</h2><div class=p></div><div class=p></div><h1>Two</h1>"));
        case.write("b.html", &page("B", "<h1>Three</h1><h4>Deep</h4>"));
        case
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.dir.join(name), text).unwrap();
    }

    fn output(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fuwafuwapdf"))
            .current_dir(&self.dir)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    /// The PDF the command makes with `args`.
    fn pdf(&self, args: &[&str]) -> Document {
        let out = self.output(&[args, &["out.pdf"]].concat());
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        Document::load(self.dir.join("out.pdf")).unwrap()
    }

    /// The outline and the number of pages with `args`.
    fn outline(&self, args: &[&str]) -> (Vec<String>, usize) {
        let doc = self.pdf(args);
        let lines = outline::read(&doc)
            .iter()
            .map(|e| format!("{}{} {}", "-".repeat(e.depth), e.title, e.page + 1))
            .collect();
        (lines, doc.get_pages().len())
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn the_outline_lists_the_headings_of_every_input() {
    let case = Case::new("outline");
    let a = ["One 1", "-One.1 1", "Two 2"];
    assert_eq!(case.outline(&["a.html"]), (a.map(String::from).to_vec(), 2));
    let both = ["One 1", "-One.1 1", "Two 2", "Three 3", "-Deep 3"];
    assert_eq!(case.outline(&["a.html", "b.html"]), (both.map(String::from).to_vec(), 3));
    assert_eq!(case.outline(&["--outline-depth", "1", "a.html"]).0, ["One 1", "Two 2"]);
    assert_eq!(case.outline(&["a.html", "--exclude-from-outline", "b.html"]).0, ["Three 3", "-Deep 3"]);
    assert!(case.outline(&["--no-outline", "a.html"]).0.is_empty());
    assert!(case.outline(&["--no-outline", "a.html", "b.html"]).0.is_empty());
}

#[test]
fn a_table_of_contents_takes_its_place() {
    let case = Case::new("toc");
    let expected = ["Contents 2", "One 3", "-One.1 3", "Two 4"];
    assert_eq!(
        case.outline(&["cover", "b.html", "toc", "--toc-header-text", "Contents", "a.html"]),
        (expected.map(String::from).to_vec(), 4)
    );
}

#[test]
fn the_first_page_after_a_table_of_contents_names_the_document() {
    let case = Case::new("title");
    let title = |args: &[&str]| {
        let doc = case.pdf(args);
        let info = doc.trailer.get(b"Info").and_then(lopdf::Object::as_reference).unwrap();
        lopdf::decode_text_string(doc.get_dictionary(info).unwrap().get(b"Title").unwrap()).unwrap()
    };
    assert_eq!(title(&["toc", "a.html", "b.html"]), "A");
    assert_eq!(title(&["cover", "b.html", "toc", "a.html"]), "B");
}

#[test]
fn a_long_table_of_contents_moves_the_pages_after_it() {
    let case = Case::new("longtoc");
    let headings: String = (0..120).map(|i| format!("<h1>H{i}</h1>")).collect();
    case.write("many.html", &format!("<html><body>{headings}</body></html>"));
    let (lines, pages) = case.outline(&["toc", "many.html"]);
    let alone = case.outline(&["many.html"]).1;
    assert!(pages > alone + 1, "{pages} pages, {alone} without");
    assert_eq!(lines[1], format!("H0 {}", pages - alone + 1));
}

#[test]
fn copies_repeat_the_document_or_each_page() {
    let case = Case::new("copies");
    let heights = |args: &[&str]| -> (Vec<Vec<u8>>, usize) {
        let doc = case.pdf(args);
        let pages: Vec<_> = doc.get_pages().into_values().collect();
        let distinct: std::collections::HashSet<_> = pages.iter().collect();
        (pages.iter().map(|id| doc.get_page_content(*id)).collect(), distinct.len())
    };
    let (together, distinct) = heights(&["--copies", "2", "a.html", "b.html"]);
    assert_eq!((together.len(), distinct), (6, 6));
    assert!(together[0] == together[3] && together[2] == together[5]);
    let (apart, _) = heights(&["--copies", "2", "--no-collate", "a.html", "b.html"]);
    assert!(apart.len() == 6 && apart[0] == apart[1] && apart[4] == apart[5]);
}

#[test]
fn an_input_that_does_not_load() {
    let case = Case::new("errors");
    let run = |args: &[&str]| {
        let _ = std::fs::remove_file(case.dir.join("out.pdf"));
        let out = case.output(&[args, &["out.pdf"]].concat());
        let pages = Document::load(case.dir.join("out.pdf")).ok().map(|doc| doc.get_pages().len());
        (out.status.code(), pages, out.stderr.is_empty())
    };
    assert_eq!(run(&["none.html", "b.html"]), (Some(1), None, false));
    assert_eq!(run(&["--log-level", "none", "none.html"]), (Some(1), None, true));
    assert_eq!(run(&["--load-error-handling", "skip", "none.html", "b.html"]), (Some(1), Some(1), false));
    assert_eq!(run(&["--load-error-handling", "ignore", "none.html", "b.html"]), (Some(1), Some(2), false));
}

#[test]
fn the_outline_as_xml() {
    let case = Case::new("dump");
    case.pdf(&["--dump-outline", "o.xml", "a.html", "b.html"]);
    let xml = std::fs::read_to_string(case.dir.join("o.xml")).unwrap();
    let titles: Vec<&str> = xml.split("title=\"").skip(1).map(|t| t.split('"').next().unwrap()).collect();
    assert_eq!(titles, ["A", "One", "One.1", "Two", "B", "Three", "Deep"]);
}

#[test]
fn a_run_for_each_line_of_the_input() {
    let case = Case::new("lines");
    let mut child = Command::new(env!("CARGO_BIN_EXE_fuwafuwapdf"))
        .current_dir(&case.dir)
        .args(["--read-args-from-stdin", "--no-outline"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"a.html 'one file.pdf'\nb.html two.pdf\n").unwrap();
    assert!(child.wait().unwrap().success());
    for (name, pages) in [("one file.pdf", 2), ("two.pdf", 1)] {
        assert_eq!(Document::load(case.dir.join(name)).unwrap().get_pages().len(), pages);
    }
}

/// Answer `count` requests; what each asked for and with which headers.
fn serve(count: usize) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = std::thread::spawn(move || {
        (0..count)
            .map(|_| {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut request = String::new();
                while reader.read_line(&mut request).unwrap() > 2 {}
                let lower = request.to_ascii_lowercase();
                let length = lower.split("content-length: ").nth(1).map_or(0, |v| v.lines().next().unwrap().parse().unwrap());
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                request.push_str(&String::from_utf8(body).unwrap());
                let refused = request.contains(" /login ") && !lower.contains("authorization:");
                let (status, kind, text) = if refused {
                    ("401 Unauthorized", "text/html", "")
                } else if request.contains(".css ") {
                    ("200 OK", "text/css", "p{color:red}")
                } else {
                    ("200 OK", "text/html", "<html><head><link rel=stylesheet href=/s.css></head><body><p>x</p></body></html>")
                };
                write!(
                    reader.into_inner(),
                    "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                )
                .unwrap();
                request
            })
            .collect()
    });
    (url, seen)
}

#[test]
fn requests_carry_cookies_headers_and_fields() {
    let case = Case::new("requests");
    let (url, seen) = serve(2);
    case.pdf(&["--cookie", "a", "b%20c", "--cookie", "d", "e", "--custom-header", "X-T", "v", "--post", "k", "v w&", &url]);
    let seen = seen.join().unwrap();
    assert!(seen[0].starts_with("POST / ") && seen[0].ends_with("k=v%20w%26"), "{}", seen[0]);
    let lower = seen.iter().map(|r| r.to_ascii_lowercase()).collect::<Vec<_>>();
    assert!(lower.iter().all(|r| r.contains("cookie: a=b%20c; d=e\r\n")), "{lower:?}");
    assert!(lower[0].contains("x-t: v\r\n") && !lower[1].contains("x-t:"), "{lower:?}");
    assert!(lower[1].starts_with("get /s.css "), "{lower:?}");
}

#[test]
fn a_login_is_given_when_asked_for() {
    let case = Case::new("login");
    let (url, seen) = serve(3);
    case.pdf(&["--username", "user", "--password", "pass", &format!("{url}/login")]);
    let seen: Vec<String> = seen.join().unwrap().iter().map(|r| r.to_ascii_lowercase()).collect();
    assert!(!seen[0].contains("authorization:"), "{seen:?}");
    // user:pass
    assert!(seen[1..].iter().all(|r| r.contains("authorization: basic dxnlcjpwyxnz")), "{seen:?}");
}

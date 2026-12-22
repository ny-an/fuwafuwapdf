//! wkhtmltopdf's command line, as snappy writes it.

use std::collections::HashMap;
use std::fmt;

#[derive(Debug)]
pub struct UsageError(pub String);

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UsageError {}

/// Options without a value (snappy emits them as `--name`).
const BOOL_OPTS: &[&str] = &[
    "collate", "no-collate", "extended-help", "grayscale", "help", "htmldoc", "license",
    "manpage", "no-pdf-compression", "quiet", "read-args-from-stdin", "readme", "use-xserver",
    "version", "dump-default-toc-xsl", "outline", "no-outline", "background", "no-background",
    "custom-header-propagation", "no-custom-header-propagation", "debug-javascript",
    "no-debug-javascript", "default-header", "disable-external-links", "enable-external-links",
    "disable-forms", "enable-forms", "images", "no-images", "disable-internal-links",
    "enable-internal-links", "disable-javascript", "enable-javascript", "keep-relative-links",
    "disable-local-file-access", "enable-local-file-access", "exclude-from-outline",
    "include-in-outline", "disable-plugins", "enable-plugins", "print-media-type",
    "no-print-media-type", "proxy-hostname-lookup", "resolve-relative-links",
    "disable-smart-shrinking", "enable-smart-shrinking", "stop-slow-scripts",
    "no-stop-slow-scripts", "disable-toc-back-links", "enable-toc-back-links", "footer-line",
    "no-footer-line", "header-line", "no-header-line", "disable-dotted-lines",
    "disable-toc-links", "lowquality",
    // wkhtmltoimage
    "transparent", "disable-smart-width", "enable-smart-width",
    // fuwafuwapdf's own
    "fuwafuwapdf-timing", "fuwafuwapdf-css-var", "fuwafuwapdf-modern",
];
/// Options taking two values (`--name key value`).
const PAIR_OPTS: &[&str] = &["cookie", "custom-header", "replace", "post", "post-file"];
const REPEAT_OPTS: &[&str] = &["allow", "run-script", "bypass-proxy-for"];
const SHORT: &[(&str, &str)] = &[
    ("-q", "quiet"), ("-O", "orientation"), ("-s", "page-size"), ("-T", "margin-top"),
    ("-B", "margin-bottom"), ("-L", "margin-left"), ("-R", "margin-right"),
    ("-g", "grayscale"), ("-l", "lowquality"), ("-d", "dpi"), ("-n", "disable-javascript"),
    ("-V", "version"), ("-h", "help"),
];
/// Accepted without a warning: meaningless here (no JS engine, no X server...).
const SILENT: &[&str] = &[
    "disable-javascript", "enable-javascript", "javascript-delay", "no-stop-slow-scripts",
    "stop-slow-scripts", "debug-javascript", "no-debug-javascript", "window-status",
    "enable-local-file-access", "disable-local-file-access", "load-error-handling",
    "load-media-error-handling", "print-media-type", "no-print-media-type",
    "disable-smart-shrinking", "enable-smart-shrinking", "use-xserver", "quiet", "images",
    "enable-external-links", "enable-internal-links", "outline", "background",
    "no-pdf-compression", "lowquality", "collate", "encoding",
    "enable-plugins", "disable-plugins", "viewport-size", "dpi", "disable-toc-back-links",
    "image-dpi", "image-quality", "version", "help",
];
/// Options this version maps to CSS or uses itself.
const HANDLED: &[&str] = &[
    "page-size", "page-width", "page-height", "orientation", "margin-top", "margin-right",
    "margin-bottom", "margin-left", "header-left", "header-center", "header-right",
    "footer-left", "footer-center", "footer-right", "header-font-size", "header-font-name",
    "footer-font-size", "footer-font-name", "header-line", "footer-line", "no-header-line",
    "no-footer-line", "header-spacing", "footer-spacing", "header-html", "footer-html", "title", "allow", "zoom",
    "user-style-sheet", "encoding", "viewport-size", "print-media-type", "fuwafuwapdf-font",
    "fuwafuwapdf-chart-font", "fuwafuwapdf-timing", "fuwafuwapdf-modern", "enable-local-file-access",
    "cookie", "custom-header", "custom-header-propagation", "no-custom-header-propagation",
    "username", "password", "post", "proxy", "bypass-proxy-for", "page-offset", "replace",
    "copies", "no-collate", "grayscale", "no-background", "no-images", "minimum-font-size",
    "default-header", "disable-external-links", "disable-internal-links", "outline",
    "no-outline", "outline-depth", "dump-outline", "exclude-from-outline", "include-in-outline",
    "toc-header-text", "toc-level-indentation", "toc-text-size-shrink", "disable-dotted-lines",
    "disable-toc-links", "load-error-handling", "log-level", "read-args-from-stdin",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Flag,
    Text(String),
}

#[derive(Debug, Default)]
pub struct Opts {
    pub values: HashMap<String, Value>,
    pub multi: HashMap<String, Vec<String>>,
    pub order: Vec<String>,
    pub positional: Vec<String>,
    /// Which of `positional` are covers: pages without header and footer.
    pub covers: Vec<usize>,
    /// Which of `positional` are tables of contents (`toc`).
    pub tocs: Vec<usize>,
    /// Which of `positional` stay out of the outline: the page before
    /// `--exclude-from-outline`, or every page when none is.
    pub unlisted: Vec<usize>,
    pub unlisted_by_default: bool,
}

impl Opts {
    pub fn flag(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        match self.values.get(name) {
            Some(Value::Text(v)) if !v.is_empty() => Some(v),
            _ => None,
        }
    }

    /// The value of a switch with an opposite: the one given last, or `default`.
    pub fn switch(&self, on: &str, off: &str, default: bool) -> bool {
        self.order.iter().rev().find(|n| *n == on || *n == off).map_or(default, |n| n == on)
    }

    /// The pairs of an option taking a name and a value.
    pub fn pairs(&self, name: &str) -> Vec<(String, String)> {
        let given = self.multi.get(name).into_iter().flatten();
        given.filter_map(|pair| pair.split_once('=')).map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
    }

    /// Whether input `index` is listed in the outline and the table of contents.
    pub fn listed(&self, index: usize) -> bool {
        !self.covers.contains(&index) && !self.unlisted.contains(&index)
    }

    /// Options given that this version neither handles nor ignores silently.
    pub fn unsupported(&self) -> Vec<&str> {
        self.unsupported_except(&[])
    }

    /// As [`Opts::unsupported`], also accepting `extra` (the image command's own).
    pub fn unsupported_except(&self, extra: &[&str]) -> Vec<&str> {
        self.order
            .iter()
            .map(String::as_str)
            .filter(|n| !SILENT.contains(n) && !HANDLED.contains(n) && !extra.contains(n))
            .collect()
    }
}

/// The arguments of a line of `--read-args-from-stdin`: words apart by
/// spaces, unless in quotes or after a backslash.
pub fn split_line(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut chars = line.trim_end_matches(['\r', '\n']).chars();
    while let Some(c) = chars.next() {
        match (c, quote) {
            ('\\', _) => word.get_or_insert_default().extend(chars.next()),
            (c, Some(q)) if c == q => quote = None,
            ('"' | '\'', None) => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (' ' | '\t', None) => words.extend(word.take()),
            (c, _) => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

pub fn parse(argv: &[String]) -> Result<Opts, UsageError> {
    let mut o = Opts::default();
    let mut i = 0;
    while i < argv.len() {
        let a = argv[i].as_str();
        let name: String = if a == "--" {
            o.positional.extend(argv[i + 1..].iter().cloned());
            break;
        } else if let Some((_, long)) = SHORT.iter().find(|(s, _)| *s == a) {
            (*long).to_owned()
        } else if a.len() > 2 && a.starts_with("--") {
            a[2..].to_owned()
        } else if a == "toc" {
            o.tocs.push(o.positional.len());
            if o.unlisted_by_default {
                o.unlisted.push(o.positional.len());
            }
            o.positional.push(a.to_owned());
            i += 1;
            continue;
        } else if a == "cover" {
            a.to_owned()
        } else {
            if o.unlisted_by_default {
                o.unlisted.push(o.positional.len());
            }
            o.positional.push(a.to_owned());
            i += 1;
            continue;
        };
        let (name, value) = if let Some((n, v)) = name.split_once('=') {
            i += 1;
            (n.to_owned(), Value::Text(v.to_owned()))
        } else if BOOL_OPTS.contains(&name.as_str()) {
            i += 1;
            (name, Value::Flag)
        } else if PAIR_OPTS.contains(&name.as_str()) {
            if i + 2 >= argv.len() {
                return Err(UsageError(format!("option --{name} needs two values")));
            }
            o.multi.entry(name.clone()).or_default().push(format!("{}={}", argv[i + 1], argv[i + 2]));
            o.order.push(name);
            i += 3;
            continue;
        } else if name == "cover" {
            // `cover <page>`: an input page of its own.
            let page = argv.get(i + 1).ok_or_else(|| UsageError("cover needs a page".into()))?;
            o.covers.push(o.positional.len());
            o.positional.push(page.clone());
            i += 2;
            continue;
        } else {
            let v = argv.get(i + 1).ok_or_else(|| UsageError(format!("option --{name} needs a value")))?;
            i += 2;
            (name, Value::Text(v.clone()))
        };
        if name == "enable-local-file-access" || name == "disable-local-file-access" {
            if value != Value::Flag {
                return Err(UsageError(format!("--{name} takes no value")));
            }
            // The later one wins.
            o.values.remove("enable-local-file-access");
            o.values.remove("disable-local-file-access");
        }
        match (name.as_str(), o.positional.len()) {
            ("exclude-from-outline", 0) => o.unlisted_by_default = true,
            ("include-in-outline", 0) => o.unlisted_by_default = false,
            ("exclude-from-outline", n) => o.unlisted.push(n - 1),
            ("include-in-outline", n) => o.unlisted.retain(|i| *i != n - 1),
            // Short for these, says wkhtmltopdf's manual.
            ("default-header", _) => {
                for (name, value) in
                    [("header-left", "[webpage]"), ("header-right", "[page]/[toPage]"), ("margin-top", "2cm")]
                {
                    o.values.insert(name.into(), Value::Text(value.into()));
                }
                o.values.insert("header-line".into(), Value::Flag);
            }
            _ => {}
        }
        if REPEAT_OPTS.contains(&name.as_str()) {
            if let Value::Text(v) = &value {
                o.multi.entry(name.clone()).or_default().push(v.clone());
            }
        } else {
            o.values.insert(name.clone(), value);
        }
        o.order.push(name);
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn snappy_style_command_line() {
        let o = parse(&args("--lowquality --page-size A4 -T 10 --footer-center [page] in.html out.pdf")).unwrap();
        assert!(o.flag("lowquality"));
        assert_eq!(o.value("page-size"), Some("A4"));
        assert_eq!(o.value("margin-top"), Some("10"));
        assert_eq!(o.value("footer-center"), Some("[page]"));
        assert_eq!(o.positional, ["in.html", "out.pdf"]);
    }

    #[test]
    fn flags_do_not_eat_the_input() {
        let o = parse(&args("--enable-local-file-access in.html out.pdf")).unwrap();
        assert_eq!(o.positional, ["in.html", "out.pdf"]);
    }

    #[test]
    fn objects_and_their_options() {
        let o = parse(&args("cover c.html toc a.html --exclude-from-outline b.html out.pdf")).unwrap();
        assert_eq!(o.positional, ["c.html", "toc", "a.html", "b.html", "out.pdf"]);
        assert_eq!((&o.covers[..], &o.tocs[..]), (&[0][..], &[1][..]));
        assert_eq!([0, 1, 2, 3].map(|i| o.listed(i)), [false, true, false, true]);
    }

    #[test]
    fn quoted_words_of_a_line() {
        assert_eq!(split_line("-q  --title 'a b' \"c \\\" d\" '' x\\ y\n"), ["-q", "--title", "a b", "c \" d", "", "x y"]);
    }

    #[test]
    fn missing_value_is_a_usage_error() {
        assert!(parse(&args("in.html out.pdf --margin-top")).is_err());
    }
}

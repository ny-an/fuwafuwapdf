//! fuwafuwapdf (Rust): a wkhtmltopdf-compatible command line on the Raikiri
//! layout engine, in one binary.
//!
//!     fuwafuwapdf [OPTIONS] <input.html|-> [more inputs...] <output.pdf|->
//!
//! Accepts the options KnpLabs/snappy (and so barryvdh/laravel-snappy) can
//! pass. Options with a CSS equivalent become an @page rule; the rest are
//! accepted and ignored, with a warning unless they are meaningless here.

use std::io::Write;
use std::process::ExitCode;

use fuwafuwapdf::header_html::{self, Bands, PageInfo, Variables};
use fuwafuwapdf::options::{self, Opts, UsageError};
use fuwafuwapdf::outline::{self, Entry};
use fuwafuwapdf::page_css::{self, Texts};
use fuwafuwapdf::{Base, config, find_ci, inject_head, merge, read_page, title_of, toc, warner};
use lopdf::Document;

type Error = Box<dyn std::error::Error>;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    fuwafuwapdf::set_wk_compat(fuwafuwapdf::modern(&argv), true);
    let opts = match options::parse(&argv) {
        Ok(opts) => opts,
        Err(e) => {
            eprintln!("fuwafuwapdf: {e}");
            return ExitCode::from(1);
        }
    };
    let result = if opts.flag("read-args-from-stdin") { run_lines(&argv) } else { run(&opts) };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            if opts.value("log-level") != Some("none") {
                eprintln!("fuwafuwapdf: {e}");
            }
            ExitCode::from(1)
        }
    }
}

/// `--read-args-from-stdin`: one run for each line of the standard input,
/// with the arguments of the command line before those of the line.
fn run_lines(argv: &[String]) -> Result<bool, Error> {
    let program = std::env::current_exe()?;
    let common: Vec<&String> = argv.iter().filter(|a| *a != "--read-args-from-stdin").collect();
    let mut good = true;
    for line in std::io::stdin().lines() {
        let args = options::split_line(&line?);
        if !args.is_empty() {
            let status = std::process::Command::new(&program)
                .args(&common)
                .args(args)
                .stdin(std::process::Stdio::null())
                .status()?;
            good &= status.success();
        }
    }
    Ok(good)
}

/// How the inputs are laid out.
struct Layout<'a> {
    opts: &'a Opts,
    page: page_css::PageBox,
    scale: f32,
    font_css: String,
    user_css: Option<String>,
}

/// An input laid out.
struct Part {
    pdf: Vec<u8>,
    title: String,
}

impl Layout<'_> {
    /// The PDF of a page. `counted`: its texts in the margins are laid out
    /// with it, as those of `webpage`.
    fn lay_out(&self, source: String, base: &Base, counted: Option<&str>, outline: bool) -> Result<Part, Error> {
        let source = fuwafuwapdf::with_charts(source, self.opts.value("fuwafuwapdf-chart-font"))?;
        let (source, legacy) = fuwafuwapdf::legacy::rewrite(&source);
        let title = self.opts.value("title").map(str::to_owned).or_else(|| title_of(&source));
        let texts = match counted {
            Some(webpage) => Texts::Counted { title: title.as_deref().unwrap_or(""), webpage },
            None => Texts::Later,
        };
        let mut config = config(title.as_deref());
        config.bookmarks = outline && (1..=6).any(|level| find_ci(&source, &format!("<h{level}")).is_some());
        let render = |scale: f32| -> Result<(Vec<u8>, f32), Error> {
            let page_css = page_css::build(self.opts, &texts, self.page, scale);
            let html = inject_head(&source, &format!("<style>{}{legacy}{page_css}</style>", self.base_css()));
            Ok(fuwafuwapdf::render_measured(&html, base, &config, self.user_css.as_deref())?)
        };
        let (mut pdf, width) = render(self.scale)?;
        let mut scale = self.scale;
        if width > 1.0 && !self.opts.flag("disable-smart-shrinking") {
            // Content wider than the page makes the page wider, and all of
            // it is drawn smaller.
            scale /= width.min(fuwafuwapdf::scale::MAX_WIDEN);
            pdf = render(scale)?.0;
        }
        let pdf = fuwafuwapdf::scale::scale_pages(&pdf, scale)?;
        Ok(Part { pdf, title: title.unwrap_or_default() })
    }

    fn base_css(&self) -> String {
        format!("{}{}", page_css::DEFAULT_CSS, self.font_css)
    }

    fn page_css(&self, texts: &Texts<'_>) -> String {
        page_css::build(self.opts, texts, self.page, self.scale)
    }
}

/// An input that is part of a longer document.
struct Input {
    /// Its index on the command line.
    index: usize,
    doc: Document,
    title: String,
    entries: Vec<Entry>,
    pages: usize,
}

/// Make the PDF. `false` when an input could not be loaded but the PDF was
/// made without it (`--load-error-handling`).
fn run(opts: &Opts) -> Result<bool, Error> {
    if opts.flag("version") {
        println!("fuwafuwapdf {} (Raikiri)", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    if opts.flag("help") {
        println!("usage: fuwafuwapdf [OPTIONS] <input.html|-> [more inputs...] <output.pdf|->");
        return Ok(true);
    }
    let Some((output, inputs)) = opts.positional.split_last().filter(|(_, inputs)| !inputs.is_empty()) else {
        return Err(UsageError("needs an input and an output".into()).into());
    };
    let quiet = opts.flag("quiet") || matches!(opts.value("log-level"), Some("none" | "error"));
    let warn = warner(quiet, "fuwafuwapdf");
    for name in opts.unsupported() {
        warn(&format!("--{name} is not supported (ignored)"));
    }
    let offset = number(opts, "page-offset", 0)?;
    let copies = number(opts, "copies", 1)?.max(1) as usize;
    let depth = number(opts, "outline-depth", outline::DEPTH as i64)?.max(0) as usize;
    if let Some(why) = fuwafuwapdf::missing_fonts() {
        warn(why);
    }
    fuwafuwapdf::set_local_file_access(opts);
    fuwafuwapdf::set_request_options(opts)?;
    fuwafuwapdf::set_pdf_media(opts)?;
    let drawing_css = fuwafuwapdf::set_drawing_options(opts)?;
    let user_css = fuwafuwapdf::user_style_sheet(opts.value("user-style-sheet"))?;
    let user_css = Some(user_css.unwrap_or_default() + &drawing_css).filter(|css| !css.is_empty());
    let scale = page_css::print_scale(opts);
    let font_css = fuwafuwapdf::default_font_css(opts);
    let mut page = page_css::page_box(opts, &warn);
    let bands = Bands::load(opts, &mut page, scale, &font_css, user_css.as_deref(), &warn)?;
    let layout = Layout { opts, page, scale, font_css, user_css };

    let mut sources = Vec::new();
    let mut good = true;
    for (index, input) in inputs.iter().enumerate() {
        if opts.tocs.contains(&index) {
            continue;
        }
        match read_page(input, opts.value("encoding")) {
            Ok((source, base)) => sources.push((index, source, base)),
            Err(e) => match opts.value("load-error-handling") {
                Some("ignore") => {
                    warn(&format!("{e} (ignored)"));
                    good = false;
                    sources.push((index, String::new(), Base::Dir(None)));
                }
                Some("skip") => {
                    warn(&format!("{e} (skipped)"));
                    good = false;
                }
                _ => return Err(e),
            },
        }
    }
    if sources.is_empty() && opts.tocs.is_empty() {
        sources.push((0, String::new(), Base::Dir(None)));
    }

    let listed = opts.switch("outline", "no-outline", true);
    let sections = header_html::texts(opts).any(|(_, _, text)| find_ci(text, "section]").is_some())
        || bands.as_ref().is_some_and(|bands| bands.shows("section"));
    let texts = header_html::has_texts(opts);
    // One input without anything to add to its PDF needs no second look at it.
    let deep = |source: &str| ["<h5", "<h6"].iter().any(|tag| find_ci(source, tag).is_some());
    let simple = matches!(&sources[..], [(index, source, _)]
            if opts.tocs.is_empty()
                && !(opts.covers.contains(index) && texts)
                && !(listed && (depth != outline::DEPTH || deep(source) || !opts.listed(*index))))
        && bands.is_none()
        && !(texts && (offset != 0 || sections || opts.multi.contains_key("replace")))
        && copies == 1
        && !opts.flag("disable-external-links")
        && !opts.flag("disable-internal-links")
        && !opts.flag("dump-outline");
    let pdf = if simple {
        let (index, source, base) = sources.pop().unwrap();
        layout.lay_out(source, &base, Some(&inputs[index]), listed)?.pdf
    } else {
        let want = listed || sections || !opts.tocs.is_empty() || opts.flag("dump-outline");
        let mut parts = Vec::new();
        for (index, source, base) in sources {
            let part = layout.lay_out(source, &base, None, want && opts.listed(index))?;
            parts.push(input(index, part)?);
        }
        let parts = add_tocs(&layout, parts, offset)?;
        let mut doc = join(&layout, parts, bands.as_ref(), Joined { offset, listed, depth })?;
        merge::remove_links(&mut doc, opts.flag("disable-external-links"), opts.flag("disable-internal-links"));
        if copies > 1 {
            merge::repeat(&mut doc, copies, opts.switch("collate", "no-collate", true))?;
        }
        doc.prune_objects();
        doc.renumber_objects();
        doc.compress();
        let mut pdf = Vec::new();
        doc.save_to(&mut pdf)?;
        pdf
    };
    if output == "-" {
        std::io::stdout().write_all(&pdf)?;
    } else {
        std::fs::write(output, pdf)?;
    }
    Ok(good)
}

fn number(opts: &Opts, name: &str, default: i64) -> Result<i64, UsageError> {
    opts.value(name).map_or(Ok(default), |v| {
        v.trim().parse().map_err(|_| UsageError(format!("--{name} needs a whole number")))
    })
}

fn input(index: usize, part: Part) -> Result<Input, Error> {
    let doc = Document::load_mem(&part.pdf)?;
    Ok(Input { index, title: part.title, entries: outline::read(&doc), pages: doc.get_pages().len(), doc })
}

/// The entries of all of `parts` with their pages in the whole document.
fn all_entries(parts: &[Input]) -> Vec<Entry> {
    let mut before = 0;
    let mut all = Vec::new();
    for part in parts {
        all.extend(part.entries.iter().map(|entry| Entry { page: entry.page + before, ..entry.clone() }));
        before += part.pages;
    }
    all
}

/// `parts` with the tables of contents in their places.
fn add_tocs(layout: &Layout<'_>, mut parts: Vec<Input>, offset: i64) -> Result<Vec<Input>, Error> {
    let opts = layout.opts;
    if opts.tocs.is_empty() {
        return Ok(parts);
    }
    let lay_out = |index: usize, entries: &[Entry]| -> Result<Input, Error> {
        let part = layout.lay_out(toc::html(opts, entries, offset), &Base::Dir(None), None, opts.listed(index))?;
        let mut part = input(index, part)?;
        part.title = toc::heading(opts).to_owned();
        Ok(part)
    };
    for &index in &opts.tocs {
        let at = parts.partition_point(|part| part.index < index);
        parts.insert(at, lay_out(index, &[])?);
    }
    // A longer table moves the pages after it: lay it out until it does not.
    for _ in 0..5 {
        let entries = all_entries(&parts);
        let mut moved = false;
        for &index in &opts.tocs {
            let at = parts.partition_point(|part| part.index < index);
            let part = lay_out(index, &entries)?;
            moved |= part.pages != parts[at].pages;
            parts[at] = part;
        }
        if !moved {
            break;
        }
    }
    Ok(parts)
}

struct Joined {
    offset: i64,
    listed: bool,
    depth: usize,
}

/// One document of `parts`, with its outline, header and footer.
fn join(layout: &Layout<'_>, parts: Vec<Input>, bands: Option<&Bands>, run: Joined) -> Result<Document, Error> {
    let opts = layout.opts;
    let entries = all_entries(&parts);
    let total: usize = parts.iter().map(|part| part.pages).sum();
    if let Some(path) = opts.value("dump-outline") {
        let mut first = 0;
        let mut lists = Vec::new();
        for part in &parts {
            let entries: Vec<Entry> =
                part.entries.iter().map(|e| Entry { page: e.page + first, ..e.clone() }).collect();
            lists.push((part.title.as_str(), first, entries));
            first += part.pages;
        }
        let lists: Vec<_> =
            lists.iter().map(|(title, page, entries)| outline::Part { title, page: *page, entries }).collect();
        std::fs::write(path, outline::xml(&lists, run.offset))?;
    }
    // The first input that is no `toc` names the document.
    let named = parts.iter().find(|part| !opts.tocs.contains(&part.index)).or(parts.first());
    let title = named.map(|part| part.title.clone()).unwrap_or_default();
    let mut sections = outline::sections(&entries, total).into_iter();
    let mut pages = Vec::new();
    for part in &parts {
        for sitepage in 1..=part.pages {
            pages.push(PageInfo {
                bare: opts.covers.contains(&part.index),
                webpage: opts.positional[part.index].clone(),
                title: part.title.clone(),
                sitepage,
                sitepages: part.pages,
                sections: sections.next().unwrap_or_default(),
            });
        }
    }
    let mut docs: Vec<Document> = parts.into_iter().map(|part| part.doc).collect();
    let mut doc = if docs.len() == 1 { docs.remove(0) } else { merge::merge(docs)? };
    let ids: Vec<_> = doc.get_pages().into_values().collect();
    if !opts.tocs.is_empty() {
        merge::set_title(&mut doc, &title);
        toc::link(&mut doc, &entries, &ids);
    }
    let shown: Vec<Entry> = entries.into_iter().filter(|entry| run.listed && entry.depth < run.depth).collect();
    outline::write(&mut doc, &shown)?;
    let variables =
        Variables { pages: &pages, title, offset: run.offset, replace: opts.pairs("replace"), now: page_css::Now::read() };
    if header_html::has_texts(opts) {
        let css = format!("{}{}", layout.base_css(), layout.page_css(&Texts::Set));
        header_html::draw_texts(&mut doc, opts, &variables, &css, layout.user_css.as_deref(), layout.scale)?;
    }
    if let Some(bands) = bands {
        bands.draw(&mut doc, &variables)?;
    }
    Ok(doc)
}

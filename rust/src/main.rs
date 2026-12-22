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

use fuwafuwapdf::header_html::{Bands, PageInfo};
use fuwafuwapdf::options::{self, UsageError};
use fuwafuwapdf::{config, inject_head, page_css, read_input, title_of, warner};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    fuwafuwapdf::set_wk_compat(fuwafuwapdf::modern(&argv), true);
    match run(&argv) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fuwafuwapdf: {e}");
            ExitCode::from(1)
        }
    }
}

fn run(argv: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let opts = options::parse(argv)?;
    if opts.flag("version") {
        println!("fuwafuwapdf {} (Raikiri)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if opts.flag("help") {
        println!("usage: fuwafuwapdf [OPTIONS] <input.html|-> [more inputs...] <output.pdf|->");
        return Ok(());
    }
    if opts.positional.len() < 2 {
        return Err(UsageError("needs an input and an output".into()).into());
    }
    let warn = warner(opts.flag("quiet"), "fuwafuwapdf");
    for name in opts.unsupported() {
        warn(&format!("--{name} is not supported (ignored)"));
    }

    let (inputs, output) = opts.positional.split_at(opts.positional.len() - 1);
    let scale = page_css::print_scale(&opts);
    if let Some(why) = fuwafuwapdf::missing_fonts() {
        warn(why);
    }
    fuwafuwapdf::set_local_file_access(&opts);
    fuwafuwapdf::set_pdf_media(&opts)?;
    let font_css = fuwafuwapdf::default_font_css(&opts);
    let user_css = fuwafuwapdf::user_style_sheet(opts.value("user-style-sheet"))?;
    let mut page = page_css::page_box(&opts, &warn);
    let bands = Bands::load(&opts, &mut page, scale, &font_css, user_css.as_deref(), &warn)?;
    let mut pages = Vec::new();
    let mut pdfs = Vec::new();
    for (index, input) in inputs.iter().enumerate() {
        let (source, base) = read_input(input, opts.value("encoding"))?;
        let source = fuwafuwapdf::with_charts(source, opts.value("fuwafuwapdf-chart-font"))?;
        let (source, legacy) = fuwafuwapdf::legacy::rewrite(&source);
        let title = opts.value("title").map(str::to_owned).or_else(|| title_of(&source));
        let css = page_css::build(&opts, title.as_deref().unwrap_or(""), page, scale);
        let html = inject_head(&source, &format!("<style>{}{font_css}{legacy}{}</style>", page_css::DEFAULT_CSS, css));
        let pdf = fuwafuwapdf::render(&html, &base, &config(title.as_deref()), user_css.as_deref())?;
        let pdf = fuwafuwapdf::scale::scale_pages(&pdf, scale)?;
        if bands.is_some() {
            let count = lopdf::Document::load_mem(&pdf)?.get_pages().len();
            pages.extend((1..=count).map(|sitepage| PageInfo {
                bare: opts.covers.contains(&index),
                webpage: input.clone(),
                title: title.clone().unwrap_or_default(),
                sitepage,
                sitepages: count,
            }));
        }
        pdfs.push(pdf);
    }
    let pdf = if pdfs.len() == 1 { pdfs.pop().unwrap() } else { fuwafuwapdf::merge::merge(&pdfs)? };
    let pdf = match bands {
        Some(bands) => bands.draw(&pdf, &pages)?,
        None => pdf,
    };
    if output[0] == "-" {
        std::io::stdout().write_all(&pdf)?;
    } else {
        std::fs::write(&output[0], pdf)?;
    }
    Ok(())
}

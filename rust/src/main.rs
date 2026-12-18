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

use fuwafuwapdf::options::{self, UsageError};
use fuwafuwapdf::{config, inject_head, page_css, read_input, title_of, warner};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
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
    let mut pdfs = Vec::new();
    for input in inputs {
        let (source, base_dir) = read_input(input)?;
        let source = fuwafuwapdf::with_charts(source)?;
        let title = opts.value("title").map(str::to_owned).or_else(|| title_of(&source));
        let css = page_css::build(&opts, title.as_deref().unwrap_or(""), &warn);
        let html = inject_head(&source, &format!("<style>{}{}</style>", page_css::DEFAULT_CSS, css));
        pdfs.push(fulgur_raikiri::render_html(&html, base_dir.as_deref(), &config(title.as_deref()))?);
    }
    let pdf = if pdfs.len() == 1 { pdfs.pop().unwrap() } else { fuwafuwapdf::merge::merge(&pdfs)? };
    if output[0] == "-" {
        std::io::stdout().write_all(&pdf)?;
    } else {
        std::fs::write(&output[0], pdf)?;
    }
    Ok(())
}

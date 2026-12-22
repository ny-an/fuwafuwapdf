//! `--header-html` and `--footer-html`: an HTML page of its own, drawn in the
//! margin of every page.
//!
//! wkhtmltopdf loads the page once for every page of the PDF, with the page
//! number and the like in its query string (`?page=1&topage=3...`), lays it
//! out as wide as the page area and puts the bottom of its body on the page
//! area (the top, for a footer), `--header-spacing` away. When a header or a
//! footer has no `--margin-top` (`--margin-bottom`), wkhtmltopdf works out both
//! margins: the height of the body stands in for a missing one, the spacing
//! adds to it, and a side without a page of its own gets no margin at all,
//! whatever its option says. With the margins given, it leaves them alone.
//!
//! The script that wkhtmltopdf's manual gives copies the query string into the
//! elements of class `page`, `topage`...; no script runs here, so those
//! elements are filled in directly when the page has a script at all.

use std::collections::HashMap;

use fulgur_raikiri::{RenderOptions, Renderer};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

use crate::options::{Opts, UsageError};
use crate::page_css::{self, Now, PageBox};
use crate::{Base, inject_head, read_input};

type Error = Box<dyn std::error::Error>;

/// The names wkhtmltopdf puts in the query string.
const VARIABLES: &[&str] = &[
    "page", "frompage", "topage", "webpage", "section", "subsection", "subsubsection", "date",
    "isodate", "time", "title", "doctitle", "sitepage", "sitepages",
];

/// The margin wkhtmltopdf 0.12.6.1 makes for a header or footer without a
/// given margin, in heights of its body: it reads a height in points at 72 dpi
/// as one at 96.
const AUTO_MARGIN: f32 = 96.0 / 72.0;

/// A header or a footer.
struct Band {
    footer: bool,
    /// The page, with the CSS that lays it out.
    html: String,
    base: Base,
    /// Whether it shows the page number or another variable.
    variable: bool,
    /// `--header-spacing`, in mm.
    spacing: f32,
    /// Height of its body, in pt on the paper.
    height: f32,
}

/// The header and footer of a run.
pub struct Bands {
    bands: Vec<Band>,
    /// The names of `--replace`, whose classes are filled in as well.
    names: Vec<String>,
    config: fulgur_core::config::Config,
    user_css: Option<String>,
    page: PageBox,
    scale: f32,
}

/// A page of the finished PDF, as its header sees it.
pub struct PageInfo {
    /// No header or footer (`cover`).
    pub bare: bool,
    /// The input it comes from, its title, and its number in it from 1.
    pub webpage: String,
    pub title: String,
    pub sitepage: usize,
    pub sitepages: usize,
    /// The section, subsection and subsubsection it ends in.
    pub sections: [String; 3],
}

/// What the variables of headers and footers stand for in a run.
pub struct Variables<'a> {
    pub pages: &'a [PageInfo],
    /// The title of the document: of its first input that is no `toc`.
    pub title: String,
    /// `--page-offset`.
    pub offset: i64,
    /// `--replace`.
    pub replace: Vec<(String, String)>,
    pub now: Now,
}

impl Variables<'_> {
    /// The value of `name` (in lower case) on page `index`, from 0.
    pub fn value(&self, index: usize, name: &str) -> Option<String> {
        let page = &self.pages[index];
        Some(match name {
            "page" => (index as i64 + 1 + self.offset).to_string(),
            "frompage" => (1 + self.offset).to_string(),
            "topage" => (self.pages.len() as i64 + self.offset).to_string(),
            "sitepage" => page.sitepage.to_string(),
            "sitepages" => page.sitepages.to_string(),
            "webpage" => page.webpage.clone(),
            "title" => page.title.clone(),
            "doctitle" => self.title.clone(),
            "section" => page.sections[0].clone(),
            "subsection" => page.sections[1].clone(),
            "subsubsection" => page.sections[2].clone(),
            "date" => self.now.date.clone(),
            "isodate" => self.now.isodate.clone(),
            "time" => self.now.time.clone(),
            _ => return self.replace.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone()),
        })
    }
}

impl Bands {
    /// Read `--header-html` and `--footer-html`, and set the margins they
    /// make room for in `page`. `None` without either option.
    pub fn load(
        opts: &Opts,
        page: &mut PageBox,
        scale: f32,
        font_css: &str,
        user_css: Option<&str>,
        warn: &dyn Fn(&str),
    ) -> Result<Option<Self>, Error> {
        let mut bands = Vec::new();
        let names: Vec<String> = opts.pairs("replace").into_iter().map(|(name, _)| name).collect();
        for (place, footer) in [("header", false), ("footer", true)] {
            let Some(src) = opts.value(&format!("{place}-html")) else { continue };
            let (source, base) = read_input(src, opts.value("encoding"))
                .map_err(|e| UsageError(format!("--{place}-html: {e}")))?;
            let scripted = crate::find_ci(&source, "<script").is_some();
            let (_, filled) = fill(&source, &names, &|_| None);
            if scripted && (filled == 0 || does_more_than_fill(&source)) {
                warn(&format!(
                    "JavaScript in --{place}-html is not run; only elements of class page, topage, date... are filled in"
                ));
            }
            let source = crate::with_charts(source, opts.value("fuwafuwapdf-chart-font"))?;
            let (source, legacy) = crate::legacy::rewrite(&source);
            let ((w, h), [_, mr, _, ml]) = *page;
            let px = |mm: f32| mm / scale * 96.0 / 25.4;
            // As wide as the page area, and as tall as the paper.
            let css = format!(
                "@page{{size:{}px {}px !important;margin:0 !important}}",
                px(w - ml - mr).round().max(1.0),
                px(h)
            );
            bands.push(Band {
                footer,
                html: inject_head(&source, &format!("<style>{}{font_css}{legacy}{css}</style>", page_css::DEFAULT_CSS)),
                base,
                variable: scripted && filled > 0,
                spacing: opts.value(&format!("{place}-spacing")).and_then(page_css::mm).unwrap_or(0.0),
                height: 0.0,
            });
        }
        if bands.is_empty() {
            return Ok(None);
        }
        let mut this =
            Self { bands, names, config: crate::config(None), user_css: user_css.map(str::to_owned), page: *page, scale };
        let given = |footer: bool| opts.value(if footer { "margin-bottom" } else { "margin-top" }).is_some();
        let measured = this.bands.iter().any(|band| !given(band.footer));
        for (side, footer) in [(0, false), (2, true)] {
            if measured && !this.bands.iter().any(|band| band.footer == footer) {
                page.1[side] = 0.0;
            }
        }
        for i in 0..this.bands.len() {
            let html = fill(&this.bands[i].html, &this.names, &|_| Some("1".into())).0;
            let (_, height) = this.render(&this.bands[i], &html)?;
            let band = &mut this.bands[i];
            band.height = height * scale * 0.75;
            let side = if band.footer { 2 } else { 0 };
            if !given(band.footer) {
                page.1[side] = band.height * AUTO_MARGIN * 25.4 / 72.0;
            }
            if measured {
                page.1[side] += band.spacing;
            }
        }
        this.page = *page;
        Ok(Some(this))
    }

    /// The PDF of `html`, one page of which is the band, and the height of
    /// its body in px.
    fn render(&self, band: &Band, html: &str) -> Result<(Vec<u8>, f32), Error> {
        let mut bundle = fulgur_core::AssetBundle::default();
        if let Some(css) = &self.user_css {
            bundle.add_css(css);
        }
        let renderer = Renderer::new(RenderOptions { assets: Some(&bundle), ..Default::default() })?;
        let (dir, url) = match &band.base {
            Base::Dir(dir) => (dir.as_deref(), None),
            Base::Url(url) => (None, Some(url)),
        };
        let (pdf, body) = renderer.render_html_measured(html, dir, url, &self.config)?;
        Ok((pdf, body.map_or(0.0, |(_, height)| height)))
    }

    /// Whether the value of `name` shows in a band.
    pub fn shows(&self, name: &str) -> bool {
        self.bands.iter().any(|band| band.variable && band.html.contains(name))
    }

    /// Draw the bands on every page of `doc`, which `variables` describes.
    pub fn draw(&self, doc: &mut Document, variables: &Variables<'_>) -> Result<(), Error> {
        let mut shared = Shared::default();
        // Bands drawn already, by their HTML: one that shows no page number
        // is laid out once.
        let mut drawn: HashMap<(bool, String), Drawing> = HashMap::new();
        let ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
        let pt = |mm: f32| mm * 72.0 / 25.4;
        let ((_, paper), [mt, _, mb, ml]) = self.page;
        for (index, (id, info)) in ids.iter().zip(variables.pages).enumerate() {
            if info.bare {
                continue;
            }
            for band in &self.bands {
                let value = |name: &str| Some(variables.value(index, name).unwrap_or_default());
                let html =
                    if band.variable { fill(&band.html, &self.names, &value).0 } else { band.html.clone() };
                let key = (band.footer, html);
                if !drawn.contains_key(&key) {
                    let (pdf, _) = self.render(band, &key.1)?;
                    let band = Document::load_mem(&pdf)?;
                    let page = *band.get_pages().values().next().ok_or(lopdf::Error::PageNumberNotFound(1))?;
                    shared.adopted.clear();
                    let drawing = shared.import(doc, &band, page)?;
                    drawn.insert(key.clone(), drawing);
                }
                let drawing = &drawn[&key];
                let top = if band.footer {
                    pt(mb) - pt(band.spacing)
                } else {
                    pt(paper) - pt(mt) + pt(band.spacing) + band.height
                };
                stamp(doc, *id, drawing, (pt(ml), top - drawing.height * self.scale), self.scale)?;
            }
        }
        Ok(())
    }
}

/// Whether the options ask for a header or footer of text.
pub fn has_texts(opts: &Opts) -> bool {
    texts(opts).next().is_some()
}

/// The places and texts of `--header-left` to `--footer-right`.
pub fn texts(opts: &Opts) -> impl Iterator<Item = (&'static str, &'static str, &str)> {
    ["header", "footer"]
        .into_iter()
        .flat_map(|place| ["left", "center", "right"].map(|side| (place, side)))
        .filter_map(|(place, side)| Some((place, side, opts.value(&format!("{place}-{side}"))?)))
}

/// Draw the texts of `--header-left` to `--footer-right` on `doc`: they are
/// laid out in the margins of a document of their own, page for page, with
/// `css` as its style.
pub fn draw_texts(
    doc: &mut Document,
    opts: &Opts,
    variables: &Variables<'_>,
    css: &str,
    user_css: Option<&str>,
    scale: f32,
) -> Result<(), Error> {
    let mut html = format!("<!DOCTYPE html><html><head><style>{css}div{{height:1px;break-after:page}}div:last-child{{break-after:auto}}");
    for index in 0..variables.pages.len() {
        let set: Vec<String> = texts(opts)
            .map(|(place, side, text)| {
                let text = page_css::expand(text, &|name| variables.value(index, name));
                format!("{} {}", page_css::string_name(place, side), page_css::css_string(&text))
            })
            .collect();
        html.push_str(&format!("#p{index}{{string-set:{}}}", set.join(",")));
    }
    html.push_str("</style></head><body>");
    for index in 0..variables.pages.len() {
        html.push_str(&format!("<div id=\"p{index}\"></div>"));
    }
    html.push_str("</body></html>");
    let pdf = crate::render(&html, &Base::Dir(None), &crate::config(None), user_css)?;
    let layer = Document::load_mem(&pdf)?;
    let mut shared = Shared::default();
    let ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for ((id, page), info) in ids.into_iter().zip(layer.get_pages().into_values()).zip(variables.pages) {
        if !info.bare {
            let drawing = shared.import(doc, &layer, page)?;
            stamp(doc, id, &drawing, (0.0, 0.0), scale)?;
        }
    }
    Ok(())
}

/// Draw `drawing` on the page `id` of `doc`, `s` times its size, with its
/// bottom left at `x`, `y`.
fn stamp(doc: &mut Document, id: ObjectId, drawing: &Drawing, (x, y): (f32, f32), s: f32) -> Result<(), Error> {
    let mut page = doc.get_object(id)?.as_dict()?.clone();

    let mut resources = inner(doc, &page, b"Resources");
    let mut xobjects = inner(doc, &resources, b"XObject");
    let name = format!("Fw{}", drawing.form.0);
    xobjects.set(name.as_str(), drawing.form);
    resources.set("XObject", xobjects);
    page.set("Resources", resources);

    let before = doc.add_object(Stream::new(dictionary! {}, b"q\n".to_vec()));
    let after = doc.add_object(Stream::new(
        dictionary! {},
        format!("\nQ\nq {s} 0 0 {s} {x} {y} cm /{name} Do Q\n").into_bytes(),
    ));
    let mut contents = vec![Object::Reference(before)];
    match page.get(b"Contents") {
        Ok(Object::Array(list)) => contents.extend(list.iter().cloned()),
        Ok(Object::Reference(stream)) => match doc.get_object(*stream) {
            Ok(Object::Array(list)) => contents.extend(list.iter().cloned()),
            _ => contents.push(Object::Reference(*stream)),
        },
        _ => {}
    }
    contents.push(Object::Reference(after));
    page.set("Contents", contents);

    if !drawing.links.is_empty() {
        let mut annotations = match page.get(b"Annots") {
            Ok(Object::Array(list)) => list.clone(),
            Ok(Object::Reference(list)) => doc.get_object(*list)?.as_array()?.clone(),
            _ => Vec::new(),
        };
        for link in &drawing.links {
            let mut link = link.clone();
            for key in ["Rect", "QuadPoints"] {
                if let Ok(Object::Array(points)) = link.get(key.as_bytes()) {
                    let moved: Vec<Object> = points
                        .iter()
                        .enumerate()
                        .map(|(i, v)| {
                            Object::Real(v.as_float().unwrap_or(0.0) * s + if i % 2 == 0 { x } else { y })
                        })
                        .collect();
                    link.set(key, moved);
                }
            }
            annotations.push(Object::Reference(doc.add_object(link)));
        }
        page.set("Annots", annotations);
    }
    doc.objects.insert(id, Object::Dictionary(page));
    Ok(())
}

/// A copy of the dictionary `key` of `dict`, empty when there is none.
fn inner(doc: &Document, dict: &Dictionary, key: &[u8]) -> Dictionary {
    match dict.get(key) {
        Ok(Object::Dictionary(d)) => d.clone(),
        Ok(Object::Reference(id)) => doc.get_dictionary(*id).cloned().unwrap_or_default(),
        _ => Dictionary::new(),
    }
}

/// A band as a form of the document.
struct Drawing {
    form: ObjectId,
    /// Height of the page it was laid out on, in pt.
    height: f32,
    /// The annotations of its links to other documents.
    links: Vec<Dictionary>,
}

/// The objects that came with the bands, by their contents: the same logo or
/// font in the header of every page is stored once.
#[derive(Default)]
struct Shared {
    objects: HashMap<Vec<u8>, ObjectId>,
    /// The objects of the band at hand taken over already.
    adopted: HashMap<ObjectId, ObjectId>,
}

impl Shared {
    /// Add the page `page_id` of `band` to `doc` as a form.
    fn import(&mut self, doc: &mut Document, band: &Document, page_id: ObjectId) -> Result<Drawing, Error> {
        let page = band.get_dictionary(page_id)?.clone();
        let size: Vec<f32> = match page.get(b"MediaBox")? {
            Object::Reference(id) => band.get_object(*id)?.as_array()?,
            array => array.as_array()?,
        }
        .iter()
        .filter_map(|v| v.as_float().ok())
        .collect();
        let [_, _, w, h] = size[..] else {
            return Err(lopdf::Error::PageNumberNotFound(1).into());
        };
        let content = band.get_page_content(page_id);
        let resources = inner(band, &page, b"Resources");
        let links = match page.get(b"Annots") {
            Ok(Object::Array(list)) => list.clone(),
            Ok(Object::Reference(id)) => band.get_object(*id)?.as_array()?.clone(),
            _ => Vec::new(),
        };
        let links = links.iter().filter_map(|link| external_link(band, link)).collect();

        let mut form = dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            // Room for what a negative margin moves out of the page area.
            "BBox" => vec![(-w).into(), (-h).into(), (2.0 * w).into(), (2.0 * h).into()],
            "Resources" => self.adopt(doc, band, &Object::Dictionary(resources)),
        };
        if let Ok(group) = page.get(b"Group") {
            form.set("Group", self.adopt(doc, band, group));
        }
        let mut form = Stream::new(form, content);
        form.compress()?;
        Ok(Drawing { form: doc.add_object(form), height: h, links })
    }

    /// `object` of `band` with everything it refers to added to `doc`.
    fn adopt(&mut self, doc: &mut Document, band: &Document, object: &Object) -> Object {
        match object {
            Object::Reference(id) => {
                if let Some(known) = self.adopted.get(id) {
                    return Object::Reference(*known);
                }
                let Ok(target) = band.get_object(*id) else { return Object::Null };
                let target = self.adopt(doc, band, target);
                let mut key = Vec::new();
                if let Object::Stream(stream) = &target {
                    key.extend(format!("{:?}", stream.dict).into_bytes());
                    key.extend(&stream.content);
                } else {
                    key.extend(format!("{target:?}").into_bytes());
                }
                let copy = *self.objects.entry(key).or_insert_with(|| doc.add_object(target));
                self.adopted.insert(*id, copy);
                Object::Reference(copy)
            }
            Object::Array(list) => list.iter().map(|item| self.adopt(doc, band, item)).collect::<Vec<_>>().into(),
            Object::Dictionary(dict) => Object::Dictionary(self.adopt_all(doc, band, dict)),
            Object::Stream(stream) => {
                let mut stream = stream.clone();
                stream.dict = self.adopt_all(doc, band, &stream.dict);
                Object::Stream(stream)
            }
            _ => object.clone(),
        }
    }

    fn adopt_all(&mut self, doc: &mut Document, band: &Document, dict: &Dictionary) -> Dictionary {
        let mut out = Dictionary::new();
        for (key, value) in dict {
            // The way back to the page and the structure tree stays behind.
            if !matches!(key.as_slice(), b"Parent" | b"StructParent" | b"StructParents") {
                out.set(key.clone(), self.adopt(doc, band, value));
            }
        }
        out
    }
}

/// The annotation of a link to a URL, without references.
fn external_link(band: &Document, link: &Object) -> Option<Dictionary> {
    let link = match link {
        Object::Reference(id) => band.get_dictionary(*id).ok()?,
        _ => link.as_dict().ok()?,
    };
    let action = inner(band, link, b"A");
    let uri = action.get(b"URI").ok()?.clone();
    let mut out = dictionary! {
        "Type" => "Annot",
        "Subtype" => "Link",
        "Border" => vec![0.into(), 0.into(), 0.into()],
        "Rect" => link.get(b"Rect").ok()?.clone(),
        "A" => dictionary! { "Type" => "Action", "S" => "URI", "URI" => uri },
    };
    if let Ok(points) = link.get(b"QuadPoints") {
        out.set("QuadPoints", points.clone());
    }
    Some(out)
}

/// Whether a script of the page does something [`fill`] does not stand for,
/// such as hiding the header on the first page.
fn does_more_than_fill(source: &str) -> bool {
    ["getelementbyid", ".style", ".display", "queryselector", ".hide(", ".remove", "innerhtml +="]
        .iter()
        .any(|used| crate::find_ci(source, used).is_some())
}

/// The page with the contents of each element of a class of [`VARIABLES`]
/// or of `names` replaced by its `value`, and how many there are.
fn fill(source: &str, names: &[String], value: &dyn Fn(&str) -> Option<String>) -> (String, usize) {
    let mut out = String::with_capacity(source.len());
    let mut copied = 0;
    let mut found = 0;
    let mut tags = crate::legacy::Tags::new(source);
    while let Some(tag) = tags.next() {
        let Some(class) = tag.attr("class") else { continue };
        // The script goes through the names in order, so the last one stays.
        let mut known = names.iter().map(String::as_str).rev().chain(VARIABLES.iter().rev().copied());
        let Some(name) = known.find(|v| class.split_ascii_whitespace().any(|c| c == *v)) else {
            continue;
        };
        let Some(close) = tags.end_of(&tag) else { continue };
        found += 1;
        if let Some(text) = value(name) {
            out.push_str(&source[copied..tag.end]);
            out.push_str(&text.replace('&', "&amp;").replace('<', "&lt;"));
            copied = close;
        }
        tags.skip_to(close);
    }
    out.push_str(&source[copied..]);
    (out, found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(source: &str) -> String {
        fill(source, &["foo".into()], &|name| Some(format!("<{name}>"))).0
    }

    #[test]
    fn elements_of_the_classes_are_filled() {
        assert_eq!(
            filled("<p>P <span class='page'></span>/<b class=\"x topage\">0</b></p>"),
            "<p>P <span class='page'>&lt;page></span>/<b class=\"x topage\">&lt;topage></b></p>"
        );
        assert_eq!(filled("<i class=foo>c</i>"), "<i class=foo>&lt;foo></i>");
        assert_eq!(
            filled("<div class=page><div>a</div>b</div><i class=pages>c</i>"),
            "<div class=page>&lt;page></div><i class=pages>c</i>"
        );
    }

    #[test]
    fn scripts_and_open_elements_are_left_alone() {
        let source = "<script>'<p class=page></p>'</script><!-- <p class=page></p> --><br class=page><p class=page>x";
        assert_eq!(filled(source), source);
    }
}

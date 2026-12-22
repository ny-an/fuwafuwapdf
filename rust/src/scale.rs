//! wkhtmltopdf's print scale.
//!
//! wkhtmltopdf (WebKit's printing) lays the document out on a page 1.25
//! times wider than the paper and shrinks it to fit: one CSS px prints as
//! 0.6 pt, not 0.75 pt ("smart shrinking", on unless
//! `--disable-smart-shrinking`). `--zoom` multiplies on top. Measured with
//! the official 0.12.6.1: a 100px box is 60 pt wide, a 100mm one 80 mm.
//!
//! fuwafuwapdf does the same in two steps: the page is laid out larger by
//! 1/scale (page_css), then every page of the PDF is scaled down here.

use lopdf::{Document, Object, ObjectId, Stream, dictionary};

/// WebKit's printingMinimumShrinkFactor.
pub const SMART_SHRINK: f32 = 1.0 / 1.25;

/// How much wider than that wide content makes a page at the most:
/// printingMaximumShrinkFactor (2) over printingMinimumShrinkFactor.
pub const MAX_WIDEN: f32 = 2.0 * SMART_SHRINK;

/// Scale every page of `pdf` by `s` around the origin: page boxes, contents,
/// annotation areas and the places links jump to.
pub fn scale_pages(pdf: &[u8], s: f32) -> Result<Vec<u8>, lopdf::Error> {
    if (s - 1.0).abs() < 1e-6 {
        return Ok(pdf.to_vec());
    }
    let mut doc = Document::load_mem(pdf)?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let pre = doc.add_object(Stream::new(dictionary! {}, format!("q {s} 0 0 {s} 0 0 cm\n").into_bytes()));
    let post = doc.add_object(Stream::new(dictionary! {}, b"\nQ\n".to_vec()));
    for id in pages {
        let page = doc.get_object(id)?.as_dict()?.clone();
        let mut page = page;
        for key in [&b"MediaBox"[..], b"CropBox", b"BleedBox", b"TrimBox", b"ArtBox"] {
            if let Ok(rect) = page.get(key).and_then(|o| resolve(&doc, o)).and_then(|o| o.as_array().cloned()) {
                page.set(key, scaled(&rect, s));
            }
        }
        let mut contents = vec![Object::Reference(pre)];
        match page.get(b"Contents").map(|o| resolve(&doc, o)) {
            Ok(Ok(Object::Array(a))) => contents.extend(a.iter().cloned()),
            Ok(Ok(_)) => contents.push(page.get(b"Contents")?.clone()),
            _ => {}
        }
        contents.push(Object::Reference(post));
        page.set("Contents", contents);
        if let Ok(annots) = page.get(b"Annots").and_then(|o| resolve(&doc, o)).and_then(|o| o.as_array().cloned()) {
            for a in annots {
                if let Ok(aid) = a.as_reference()
                    && let Ok(Object::Dictionary(d)) = doc.get_object_mut(aid)
                {
                    for key in ["Rect", "QuadPoints"] {
                        if let Ok(Object::Array(r)) = d.get(key.as_bytes()) {
                            let r = scaled(r, s);
                            d.set(key, r);
                        }
                    }
                }
            }
        }
        doc.objects.insert(id, Object::Dictionary(page));
    }
    for object in doc.objects.values_mut() {
        scale_destinations(object, s);
    }
    let mut out = Vec::new();
    doc.save_to(&mut out)?;
    Ok(out)
}

/// Scale the coordinates of every `[page /XYZ x y zoom]` in `object`.
fn scale_destinations(object: &mut Object, s: f32) {
    match object {
        Object::Array(items) => {
            if let [Object::Reference(_), Object::Name(kind), x, y, ..] = items.as_mut_slice()
                && kind.as_slice() == b"XYZ"
            {
                for v in [x, y] {
                    if let Ok(f) = v.as_float() {
                        *v = Object::Real(f * s);
                    }
                }
            } else {
                items.iter_mut().for_each(|item| scale_destinations(item, s));
            }
        }
        Object::Dictionary(dict) => dict.iter_mut().for_each(|(_, item)| scale_destinations(item, s)),
        _ => {}
    }
}

fn resolve<'a>(doc: &'a Document, o: &'a Object) -> Result<&'a Object, lopdf::Error> {
    match o {
        Object::Reference(id) => doc.get_object(*id),
        _ => Ok(o),
    }
}

fn scaled(rect: &[Object], s: f32) -> Vec<Object> {
    rect.iter()
        .map(|v| match v.as_float() {
            Ok(f) => Object::Real(f * s),
            Err(_) => v.clone(),
        })
        .collect()
}

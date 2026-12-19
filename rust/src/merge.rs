//! Join the PDFs of several inputs, in order (`fuwafuwapdf a.html b.html out.pdf`).

use std::collections::BTreeMap;

use lopdf::{Document, Object, ObjectId};

pub fn merge(pdfs: &[Vec<u8>]) -> Result<Vec<u8>, lopdf::Error> {
    let mut max_id = 1;
    let mut pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut page_order: Vec<ObjectId> = Vec::new();
    let mut objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut info = None;

    for bytes in pdfs {
        let mut doc = Document::load_mem(bytes)?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        if info.is_none() {
            info = doc.trailer.get(b"Info").ok().cloned();
        }
        for (_, id) in doc.get_pages() {
            page_order.push(id);
            pages.insert(id, doc.get_object(id)?.to_owned());
        }
        objects.extend(doc.objects);
    }

    let mut out = Document::with_version("1.7");
    let mut catalog: Option<(ObjectId, Object)> = None;
    let mut pages_root: Option<(ObjectId, Object)> = None;
    for (id, object) in objects {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => {
                catalog.get_or_insert((id, object));
            }
            b"Pages" => {
                if let Ok(dict) = object.as_dict() {
                    let mut dict = dict.clone();
                    if let Some((_, Object::Dictionary(old))) = &pages_root {
                        dict.extend(old);
                    }
                    pages_root = Some((pages_root.map_or(id, |(i, _)| i), Object::Dictionary(dict)));
                }
            }
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                out.objects.insert(id, object);
            }
        }
    }
    let (pages_id, pages_obj) = pages_root.ok_or(lopdf::Error::PageNumberNotFound(0))?;
    let (catalog_id, catalog_obj) = catalog.ok_or(lopdf::Error::PageNumberNotFound(0))?;

    for (id, object) in &pages {
        if let Ok(dict) = object.as_dict() {
            let mut dict = dict.clone();
            dict.set("Parent", pages_id);
            out.objects.insert(*id, Object::Dictionary(dict));
        }
    }
    if let Ok(dict) = pages_obj.as_dict() {
        let mut dict = dict.clone();
        dict.set("Count", page_order.len() as u32);
        dict.set("Kids", page_order.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>());
        out.objects.insert(pages_id, Object::Dictionary(dict));
    }
    if let Ok(dict) = catalog_obj.as_dict() {
        let mut dict = dict.clone();
        dict.set("Pages", pages_id);
        // Outlines and structure trees point into one input only.
        dict.remove(b"Outlines");
        dict.remove(b"StructTreeRoot");
        dict.remove(b"MarkInfo");
        out.objects.insert(catalog_id, Object::Dictionary(dict));
    }
    out.trailer.set("Root", catalog_id);
    if let Some(info) = info {
        out.trailer.set("Info", info);
    }
    out.max_id = out.objects.len() as u32;
    out.renumber_objects();
    out.compress();
    let mut buf = Vec::new();
    out.save_to(&mut buf)?;
    Ok(buf)
}

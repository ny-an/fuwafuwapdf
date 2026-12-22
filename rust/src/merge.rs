//! Join the PDFs of several inputs, in order (`fuwafuwapdf a.html b.html out.pdf`).

use std::collections::BTreeMap;

use lopdf::{Document, Object, ObjectId};

/// One document of all the pages of `docs`, without an outline.
pub fn merge(docs: Vec<Document>) -> Result<Document, lopdf::Error> {
    let mut max_id = 1;
    let mut pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut page_order: Vec<ObjectId> = Vec::new();
    let mut objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut info = None;

    for mut doc in docs {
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
    Ok(out)
}

/// Repeat the pages of `doc` until there are `copies` of each: the whole
/// document again and again, or with `collate` off each page in turn.
pub fn repeat(doc: &mut Document, copies: usize, collate: bool) -> Result<(), lopdf::Error> {
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let order: Vec<usize> = if collate {
        (0..copies * pages.len()).map(|i| i % pages.len()).collect()
    } else {
        (0..copies * pages.len()).map(|i| i / copies).collect()
    };
    let root = doc.catalog()?.get(b"Pages")?.as_reference()?;
    let mut used = vec![false; pages.len()];
    let mut kids: Vec<Object> = Vec::with_capacity(order.len());
    // The originals come last: links and the outline lead to the last copy.
    for &page in order.iter().rev() {
        let id = if std::mem::replace(&mut used[page], true) {
            let copy = doc.get_object(pages[page])?.clone();
            doc.add_object(copy)
        } else {
            pages[page]
        };
        doc.get_dictionary_mut(id)?.set("Parent", root);
        kids.push(id.into());
    }
    kids.reverse();
    let tree = doc.get_dictionary_mut(root)?;
    tree.set("Count", kids.len() as i64);
    tree.set("Kids", kids);
    Ok(())
}

/// Take the links out of `doc`: those to elsewhere, those within it, or both.
pub fn remove_links(doc: &mut Document, external: bool, internal: bool) {
    let gone: std::collections::HashSet<ObjectId> = doc
        .objects
        .iter()
        .filter(|(_, object)| is_link(doc, object, external, internal))
        .map(|(id, _)| *id)
        .collect();
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for page in pages {
        let Some(list) = doc.get_dictionary(page).ok().and_then(|p| p.get(b"Annots").ok()) else { continue };
        let list = match list {
            Object::Reference(id) => doc.get_object(*id).and_then(Object::as_array),
            list => list.as_array(),
        };
        let Ok(list) = list else { continue };
        let kept: Vec<Object> = list
            .iter()
            .filter(|link| match link {
                Object::Reference(id) => !gone.contains(id),
                link => !is_link(doc, link, external, internal),
            })
            .cloned()
            .collect();
        if let Ok(page) = doc.get_dictionary_mut(page) {
            page.set("Annots", kept);
        }
    }
    for id in gone {
        doc.objects.remove(&id);
    }
}

fn is_link(doc: &Document, object: &Object, external: bool, internal: bool) -> bool {
    let Ok(link) = object.as_dict() else { return false };
    if !link.get(b"Subtype").and_then(Object::as_name).is_ok_and(|kind| kind == b"Link") {
        return false;
    }
    let action = link.get(b"A").ok().and_then(|action| match action {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        action => action.as_dict().ok(),
    });
    if action.is_some_and(|action| action.has(b"URI")) { external } else { internal }
}

/// Give `doc` the title `title`.
pub fn set_title(doc: &mut Document, title: &str) {
    let id = doc.trailer.get(b"Info").and_then(Object::as_reference).ok();
    if let Some(info) = id.and_then(|id| doc.get_dictionary_mut(id).ok()) {
        info.set("Title", lopdf::text_string(title));
    }
}

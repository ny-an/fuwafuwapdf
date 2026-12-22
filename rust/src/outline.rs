//! The outline (bookmarks) of the PDF: read from each input's own, joined,
//! cut to `--outline-depth`, and written back. It also gives headers their
//! `[section]` and the table of contents its lines.

use std::collections::HashMap;

use lopdf::{Dictionary, Document, Object, ObjectId, dictionary};

/// A heading.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub title: String,
    /// How many headings it is inside of.
    pub depth: usize,
    /// Its page, from 0.
    pub page: usize,
    /// Where it is on the page, in pt from the bottom left.
    pub at: (f32, f32),
}

/// wkhtmltopdf's default for `--outline-depth`.
pub const DEPTH: usize = 4;

/// The outline of `doc`, in order.
pub fn read(doc: &Document) -> Vec<Entry> {
    let pages: HashMap<ObjectId, usize> = doc.get_pages().into_values().enumerate().map(|(i, id)| (id, i)).collect();
    let mut entries = Vec::new();
    let Some(root) = doc.catalog().ok().and_then(|c| c.get(b"Outlines").ok()).and_then(|o| dict(doc, o)) else {
        return entries;
    };
    // The items still to visit, the next one last. `seen` ends a loop.
    let mut pending: Vec<(ObjectId, usize)> = root.get(b"First").and_then(Object::as_reference).map(|id| (id, 0)).into_iter().collect();
    let mut seen = std::collections::HashSet::new();
    while let Some((id, depth)) = pending.pop() {
        let Ok(item) = doc.get_dictionary(id) else { continue };
        if !seen.insert(id) {
            continue;
        }
        if let Ok(next) = item.get(b"Next").and_then(Object::as_reference) {
            pending.push((next, depth));
        }
        if let Ok(first) = item.get(b"First").and_then(Object::as_reference) {
            pending.push((first, depth + 1));
        }
        let title = item.get(b"Title").ok().and_then(|t| lopdf::decode_text_string(t).ok()).unwrap_or_default();
        let place = item
            .get(b"Dest")
            .ok()
            .or_else(|| item.get(b"A").ok().and_then(|a| dict(doc, a)).and_then(|a| a.get(b"D").ok()))
            .and_then(|dest| destination(doc, dest, &pages));
        if let Some((page, at)) = place {
            entries.push(Entry { title, depth, page, at });
        }
    }
    entries
}

fn dict<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Dictionary> {
    match object {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => object.as_dict().ok(),
    }
}

fn destination(doc: &Document, dest: &Object, pages: &HashMap<ObjectId, usize>) -> Option<(usize, (f32, f32))> {
    let dest = match dest {
        Object::Reference(id) => doc.get_object(*id).ok()?,
        _ => dest,
    };
    let list = dest.as_array().ok()?;
    let page = *pages.get(&list.first()?.as_reference().ok()?)?;
    let number = |i: usize| list.get(i).and_then(|v| v.as_float().ok()).unwrap_or(0.0);
    Some((page, (number(2), number(3))))
}

/// The place of `entry` as a destination.
pub fn place(entry: &Entry, pages: &[ObjectId]) -> Option<Object> {
    let page = *pages.get(entry.page)?;
    Some(vec![page.into(), "XYZ".into(), entry.at.0.into(), entry.at.1.into(), 0.into()].into())
}

/// Make `entries` the outline of `doc`, all open; none removes it.
pub fn write(doc: &mut Document, entries: &[Entry]) -> Result<(), lopdf::Error> {
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let catalog = doc.trailer.get(b"Root")?.as_reference()?;
    if entries.is_empty() {
        doc.get_dictionary_mut(catalog)?.remove(b"Outlines");
        return Ok(());
    }
    let root = doc.new_object_id();
    let ids: Vec<ObjectId> = entries.iter().map(|_| doc.new_object_id()).collect();
    // The entry each one is inside of, and the children of each (the root last).
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); entries.len() + 1];
    let mut parents = Vec::with_capacity(entries.len());
    let mut open: Vec<usize> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        while open.last().is_some_and(|last| entries[*last].depth >= entry.depth) {
            open.pop();
        }
        let parent = open.last().copied().unwrap_or(entries.len());
        parents.push(parent);
        children[parent].push(i);
        open.push(i);
    }
    let mut below = vec![0_i64; entries.len() + 1];
    for i in (0..entries.len()).rev() {
        below[parents[i]] += 1 + below[i];
    }
    let family = |dict: &mut Dictionary, i: usize| {
        if let (Some(first), Some(last)) = (children[i].first(), children[i].last()) {
            dict.set("First", ids[*first]);
            dict.set("Last", ids[*last]);
            dict.set("Count", below[i]);
        }
    };
    for (i, entry) in entries.iter().enumerate() {
        let parent = parents[i];
        let mut item = dictionary! {
            "Title" => lopdf::text_string(&entry.title),
            "Parent" => ids.get(parent).copied().unwrap_or(root),
        };
        if let Some(dest) = place(entry, &pages) {
            item.set("Dest", dest);
        }
        let siblings = &children[parent];
        let at = siblings.partition_point(|s| *s < i);
        if at > 0 {
            item.set("Prev", ids[siblings[at - 1]]);
        }
        if let Some(next) = siblings.get(at + 1) {
            item.set("Next", ids[*next]);
        }
        family(&mut item, i);
        doc.objects.insert(ids[i], item.into());
    }
    let mut outlines = dictionary! { "Type" => "Outlines" };
    family(&mut outlines, entries.len());
    doc.objects.insert(root, outlines.into());
    doc.get_dictionary_mut(catalog)?.set("Outlines", root);
    Ok(())
}

/// The last heading of each of the first three depths as of the end of each
/// of `count` pages: `[section]`, `[subsection]` and `[subsubsection]`.
pub fn sections(entries: &[Entry], count: usize) -> Vec<[String; 3]> {
    let mut ordered: Vec<&Entry> = entries.iter().filter(|e| e.depth < 3).collect();
    ordered.sort_by_key(|e| e.page);
    let mut next = ordered.into_iter().peekable();
    let mut now: [String; 3] = Default::default();
    (0..count)
        .map(|page| {
            while let Some(entry) = next.next_if(|e| e.page <= page) {
                now[entry.depth].clone_from(&entry.title);
            }
            now.clone()
        })
        .collect()
}

/// An input in the XML of `--dump-outline`.
pub struct Part<'a> {
    pub title: &'a str,
    /// Its first page, from 0.
    pub page: usize,
    pub entries: &'a [Entry],
}

/// The outline as wkhtmltopdf's `--dump-outline` writes it; page numbers
/// start at `offset`.
pub fn xml(parts: &[Part<'_>], offset: i64) -> String {
    let item = |title: &str, page: usize| {
        format!("<item title=\"{}\" page=\"{}\" link=\"\" backLink=\"\"", escape(title), page as i64 + offset)
    };
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<outline xmlns=\"http://wkhtmltopdf.org/outline\">\n");
    for part in parts {
        out.push_str(&format!("  {}>\n", item(part.title, part.page)));
        let mut open = 0;
        for (i, entry) in part.entries.iter().enumerate() {
            let depth = entry.depth.min(open);
            while open > depth {
                open -= 1;
                out.push_str(&format!("{}</item>\n", "  ".repeat(open + 2)));
            }
            let parent = part.entries.get(i + 1).is_some_and(|next| next.depth > entry.depth);
            out.push_str(&format!("{}{}{}\n", "  ".repeat(depth + 2), item(&entry.title, entry.page), if parent { ">" } else { "/>" }));
            open += usize::from(parent);
        }
        while open > 0 {
            open -= 1;
            out.push_str(&format!("{}</item>\n", "  ".repeat(open + 2)));
        }
        out.push_str("  </item>\n");
    }
    out + "</outline>\n"
}

/// `text` for HTML and XML, in an element or a quoted attribute.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, depth: usize, page: usize) -> Entry {
        Entry { title: title.into(), depth, page, at: (10.0, 700.0) }
    }

    fn blank(count: usize) -> Document {
        let mut doc = Document::with_version("1.7");
        let pages = doc.new_object_id();
        let kids: Vec<Object> =
            (0..count).map(|_| doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages }).into()).collect();
        doc.objects.insert(pages, dictionary! { "Type" => "Pages", "Count" => count as i64, "Kids" => kids }.into());
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", catalog);
        doc
    }

    #[test]
    fn written_and_read_back() {
        let entries = [entry("One", 0, 0), entry("一の一", 1, 0), entry("Deep", 2, 1), entry("One.2", 1, 1), entry("Two", 0, 2)];
        let mut doc = blank(3);
        write(&mut doc, &entries).unwrap();
        assert_eq!(read(&doc), entries);
        write(&mut doc, &[]).unwrap();
        assert!(read(&doc).is_empty());
    }

    #[test]
    fn sections_hold_until_the_next() {
        let entries = [entry("One", 0, 0), entry("One.1", 1, 0), entry("Two", 0, 2)];
        let titles: Vec<String> = sections(&entries, 4).iter().map(|[a, b, _]| format!("{a}|{b}")).collect();
        assert_eq!(titles, ["One|One.1", "One|One.1", "Two|One.1", "Two|One.1"]);
    }

    #[test]
    fn dumped_items_nest_and_close() {
        let entries = [entry("A & B", 0, 0), entry("C", 1, 0), entry("D", 0, 1)];
        let xml = xml(&[Part { title: "T", page: 0, entries: &entries }], 0);
        assert_eq!(xml.matches("<item").count(), 4);
        assert_eq!(xml.matches("</item>").count(), 2);
        assert!(xml.contains("title=\"A &amp; B\" page=\"0\" link=\"\" backLink=\"\">"));
    }
}

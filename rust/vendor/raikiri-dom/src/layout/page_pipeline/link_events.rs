//! Page-local link events projected from page snapshots.

use super::{
    Document, HashMap, NodeId, NodeKind, PageFragment, PageFragmentEvent,
    PageFragmentItem, PageFragmentKind, PageFragmentLink, PageFragmentLinkEvent, find_body,
};

/// Collect deterministic page-local link events from page snapshots.
///
/// The event geometry is copied from the correlated `PageFragmentItem`, so a
/// consumer can join on `(placement_node_id, page_index)` without seeing the
/// layout engine's internal tree. `anchor_node_id` preserves the owning `<a>`
/// identity when a link wraps text or replaced descendants. Raw trimmed
/// `href` values, including empty and relative values, are not URL-parsed.
/// A link is represented by its outermost boxes that are not inline (the
/// anchor itself when it is a block), as browsers make a whole box clickable,
/// and by the text directly in its lines, whose placements
/// `Document::place_inline_links` then cuts to the anchor's part of each line.
pub(crate) fn page_fragment_events_from_pages(
    document: &Document,
    pages: &[PageFragment],
) -> Vec<PageFragmentEvent> {
    let Some(body_id) = find_body(document) else {
        return Vec::new();
    };

    let mut owners = HashMap::<usize, usize>::new();
    let mut hrefs = HashMap::<usize, String>::new();
    let mut stack = vec![(body_id, None::<usize>)];
    while let Some((node_id, inherited_owner)) = stack.pop() {
        let node = &document.nodes[node_id];
        if !node.is_in_document() || node.is_unrendered_html_element() || node.is_display_none() {
            continue;
        }
        let owner = if node.kind() == NodeKind::Element && node.tag_name() == Some("a") {
            node.attribute("href")
                .map(str::trim)
                .map(|href| {
                    hrefs.entry(node_id).or_insert_with(|| href.to_owned());
                    node_id
                })
                .or(inherited_owner)
        } else {
            inherited_owner
        };
        if let Some(owner) = owner {
            owners.insert(node_id, owner);
        }
        for &child_id in node.children.iter().rev() {
            stack.push((child_id, owner));
        }
    }

    let mut events = Vec::new();
    for page in pages {
        let linked_items: Vec<&PageFragmentItem> = page
            .items
            .iter()
            .filter(|item| {
                usize::try_from(item.node_id.0)
                    .ok()
                    .and_then(|node_id| owners.get(&node_id))
                    .and_then(|owner| hrefs.get(owner))
                    .is_some()
                    && item.rect.width > 0.0
                    && item.rect.height > 0.0
            })
            .collect();
        // The outermost boxes of the links on this page: a block, inline-block,
        // table or replaced box inside the anchor (or the anchor itself) is
        // clickable all over, so it stands for everything inside it.
        let placed_boxes: HashMap<usize, super::PageFragmentRect> = linked_items
            .iter()
            .filter(|item| item.kind != PageFragmentKind::Text)
            .filter_map(|item| Some((usize::try_from(item.node_id.0).ok()?, item.rect)))
            .filter(|(id, _)| !flows_inline(document, *id))
            .collect();
        for item in linked_items.iter().copied() {
            // `linked_items` has already validated all three lookups above.
            // Keeping the invariant explicit here avoids a second set of
            // impossible branches in the hot event projection loop.
            let placement_node_id = usize::try_from(item.node_id.0)
                .expect("linked item NodeId must fit the local arena index");
            let anchor_id = *owners
                .get(&placement_node_id)
                .expect("linked item must have an anchor owner");
            let href = hrefs
                .get(&anchor_id)
                .expect("anchor owner must retain its href");
            let covering = document
                .inclusive_ancestors(placement_node_id)
                .take_while(|id| owners.get(id) == Some(&anchor_id))
                .filter(|id| *id != placement_node_id)
                .filter_map(|id| placed_boxes.get(&id))
                .last();
            let own_box = placed_boxes.contains_key(&placement_node_id);
            let shown = match covering {
                Some(outer) => own_box && !contains(outer, &item.rect),
                // Text and inline elements in the anchor's own lines: the
                // text stands for them until the lines are known.
                None => own_box || item.kind == PageFragmentKind::Text,
            };
            if !shown {
                continue;
            }
            events.push(PageFragmentEvent::Link(PageFragmentLinkEvent::new(
                NodeId::new(anchor_id as u64),
                item.node_id,
                page.page_index,
                item.rect,
                item.fragment_index,
                item.fragment_count,
                item.is_repeat,
                item.line_range,
                PageFragmentLink::new(href.clone()),
            )));
        }
    }
    events.sort_by(|left, right| match (left, right) {
        (PageFragmentEvent::Link(left), PageFragmentEvent::Link(right)) => left
            .page_index
            .cmp(&right.page_index)
            .then_with(|| left.anchor_node_id.cmp(&right.anchor_node_id))
            .then_with(|| left.placement_node_id.cmp(&right.placement_node_id))
            .then_with(|| left.rect.y.total_cmp(&right.rect.y))
            .then_with(|| left.rect.x.total_cmp(&right.rect.x))
            .then_with(|| left.fragment_index.cmp(&right.fragment_index)),
    });
    events
}

/// Whether `id` is an inline element, whose box is a part of its lines.
fn flows_inline(document: &Document, id: usize) -> bool {
    document
        .get_node(id)
        .is_some_and(|node| node.display().is_inline_flow())
        && !crate::paint_rules::is_replaced_element(document, id)
}

/// Whether `outer` holds `inner`, but for rounding.
fn contains(outer: &super::PageFragmentRect, inner: &super::PageFragmentRect) -> bool {
    inner.x >= outer.x - 0.5
        && inner.y >= outer.y - 0.5
        && inner.x + inner.width <= outer.x + outer.width + 0.5
        && inner.y + inner.height <= outer.y + outer.height + 0.5
}

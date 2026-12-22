//! fuwafuwapdf: how wide the content of a page is, for wkhtmltopdf's smart
//! shrinking ([`crate::CONTENT_WIDTH`]).

use raikiri_html::{NodeId, Page, PaintClip, PaintRect, PaintTransform, PositionedGlyphRun};
use std::sync::atomic::Ordering::Relaxed;

pub(super) struct Extent<'p, 'a> {
    page: &'p Page<'a>,
    /// The left edge of the page area.
    left: f32,
    /// The furthest edge so far.
    right: f32,
    /// The right edge of each open clip, within those around it.
    clips: Vec<f32>,
}

impl<'p, 'a> Extent<'p, 'a> {
    pub(super) fn new(page: &'p Page<'a>) -> Self {
        let left = page.geometry().content_box.x;
        Self { page, left, right: left, clips: Vec::new() }
    }

    fn clip(&self) -> f32 {
        self.clips.last().copied().unwrap_or(f32::INFINITY)
    }

    pub(super) fn push_clip(&mut self, clip: &PaintClip, space: PaintTransform) {
        let edge = if clip.clip_x { right_of(clip.rect, space) } else { f32::INFINITY };
        self.clips.push(edge.min(self.clip()));
    }

    pub(super) fn pop_clip(&mut self) {
        self.clips.pop();
    }

    /// A box of `node` drawn in `space`.
    pub(super) fn include(&mut self, node: NodeId, rect: PaintRect, space: PaintTransform) {
        if rect.width <= 0.0 {
            return;
        }
        let right = right_of(rect, space).min(self.clip());
        if right > self.right && !self.is_fixed(node) {
            self.right = right;
        }
    }

    /// The text of `element`.
    pub(super) fn include_run(&mut self, run: &PositionedGlyphRun<'_>, element: Option<NodeId>) {
        let Some(element) = element else { return };
        let width = run.glyphs.iter().map(|glyph| glyph.advance).sum();
        self.include(element, PaintRect::new(run.origin.0, run.origin.1, width, 0.0), run.transform.unwrap_or(PaintTransform::IDENTITY));
    }

    fn is_fixed(&self, node: NodeId) -> bool {
        let dom = self.page.dom();
        std::iter::successors(Some(node), |&node| dom.parent(node))
            .any(|node| self.page.computed(node).is_some_and(|style| style.is_fixed()))
    }
}

impl Drop for Extent<'_, '_> {
    fn drop(&mut self) {
        let area = self.page.geometry().content_box.width;
        // WebKit measures a document in whole pixels.
        let width = (self.right - self.left + 0.01).floor();
        if area > 0.0 && width > 0.0 && crate::WK_PAGE_AREA.load(Relaxed) {
            // The bits of positive numbers are in the order of the numbers.
            crate::CONTENT_WIDTH.fetch_max((width / area).to_bits(), Relaxed);
        }
    }
}

/// The clip that cuts a page at the sides of its page area, when it is on.
pub(super) fn page_area(page: &Page<'_>) -> Option<krilla::geom::Path> {
    if !crate::WK_PAGE_AREA.load(Relaxed) {
        return None;
    }
    let geometry = page.geometry();
    let (area, sheet) = (geometry.content_box, geometry.page_box);
    let rect = krilla::geom::Rect::from_xywh(area.x, sheet.y, area.width, sheet.height)?;
    let mut path = krilla::geom::PathBuilder::new();
    path.push_rect(rect);
    path.finish()
}

fn right_of(rect: PaintRect, space: PaintTransform) -> f32 {
    let rect = if space == PaintTransform::IDENTITY { rect } else { super::transform::bounds(space, rect) };
    rect.x + rect.width
}

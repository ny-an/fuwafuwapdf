//! fuwafuwapdf: draw a document with long tables a window of rows at a time.

use super::streaming::{deliver_window, page_count_placeholder};
use super::{AnchorIndex, LayoutOptions, PageSink, StreamSummary, completed_layout};
use crate::HtmlDocument;
use crate::render::row_windows::may_hold_long_tables;
use crate::render::run_in_row_windows;
use raikiri_traits::{LayoutConfig, PageDefaults, RenderError};

/// Lay `doc` out as [`super::layout`] does, but a window of the rows of its
/// long tables at a time, and hand every page to `sink` once its window is
/// laid out. Only one window's layout is in memory at a time.
///
/// `None` when the long tables of the document do not have `least_cells` cells, when its pages could differ
/// from those of a layout of the whole document, or when the abort signal
/// fired: lay it out whole then. `sink` may have been given pages by then.
///
/// Of the options, the observer of the consumer properties is not used: the
/// sink gets their events with the pages.
///
/// # Errors
/// As [`super::layout`], and [`RenderError::Io`] when the sink fails.
pub fn layout_in_row_windows<S: PageSink>(
    doc: &HtmlDocument,
    least_cells: usize,
    defaults: PageDefaults,
    config: LayoutConfig,
    options: LayoutOptions<'_, '_>,
    mut sink: S,
) -> Result<Option<S::Output>, RenderError> {
    if !may_hold_long_tables(&doc.uncascaded.dom, least_cells) {
        return Ok(None);
    }
    let resources = options
        .resources
        .map(|resources| resources.sharing_budget(std::sync::Arc::clone(&doc.response_budget)));
    let placeholder = page_count_placeholder(&config);
    let mut anchors = AnchorIndex::default();
    let mut deferred_until = 0;
    let mut summary = None;
    let done = run_in_row_windows(
        doc,
        least_cells,
        defaults,
        &config,
        resources.as_ref(),
        options.consumer_properties,
        options.preload_background_images,
        &mut |window| {
            let mut out = window.out;
            out.svg = options.svg;
            let layout = completed_layout(out, options.max_running_layout_entries);
            deliver_window(
                &mut sink,
                &layout,
                window.events,
                window.first..window.until,
                (!window.last).then_some(placeholder),
            )?;
            anchors.insert_missing(layout.anchors(), window.until);
            if window.last {
                summary = StreamSummary::of_windows(&layout, deferred_until)?;
            } else {
                deferred_until = window.until;
            }
            Ok(())
        },
    )?;
    let (Some(true), Some(mut summary)) = (done, summary) else {
        return Ok(None);
    };
    summary.anchors = anchors;
    sink.finish(summary).map(Some).map_err(RenderError::Io)
}

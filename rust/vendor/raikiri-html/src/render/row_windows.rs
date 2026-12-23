//! fuwafuwapdf: long tables laid out a window of their rows at a time.
//!
//! A layout keeps the text, the boxes and the lines of everything it lays
//! out, several KiB for each table cell, until the last page is drawn. Here
//! the document is cascaded whole, and then laid out in windows: each lays
//! out some hundred rows of its long tables and leaves out everything before
//! and after them, as a layout that resumes at a page start does (see
//! [`super::left_out`]). Its complete pages are handed on before the next
//! window is laid out.
//!
//! The pages are those of a layout of the whole document:
//!
//! - the columns are as wide as all rows of the table make them, which are
//!   measured first, also in windows (see
//!   [`raikiri_dom::layout::TableColumnMeasurements`]);
//! - a window begins with the row that an earlier window has at the top of a
//!   page. A break is forced before it, and the row before it comes on the
//!   page before that, so that the table goes on across the break;
//! - the page the window begins with is laid out by the earlier window too.
//!   When the two do not place everything on it alike, something on the page
//!   depends on the rows left out, and the caller lays the document out
//!   whole.

use super::first_page::FirstPage;
use super::left_out::{has_content_height, skipped_after, skipped_before};
use super::left_out::{may_leave_content_out, paints_images_over_its_box};
use super::page_layout::PageLayout;
use super::stop::Stop;
use super::{
    PageCascader, PipelineOutput, Run, resolve_page_geometries, resolved_consumer_property_events,
};
use raikiri_dom::generated_content::{generated_node_id, generated_origin};
use raikiri_dom::layout::{FixedTableColumns, MeasuredTableColumns, TableColumnMeasurements};
use raikiri_dom::{
    Document, PageImageOptions, PageLayoutOptions, PageSlice, layout_pages_with_options,
};
use raikiri_style::CascadeResult;
use raikiri_style::computed::ComputedValues;
use raikiri_style::property::{
    BreakBetween, BreakInside, CaptionSideValue, ContentComponent, DisplayValue, FloatValue,
    OverflowValue, PageValue, PositionValue, TableLayoutValue, Visibility, WritingMode,
};
use raikiri_style::{
    ComputedLengthPercentageOrAuto, ComputedLengthPercentageOrCalc, ComputedPadding,
};
use raikiri_traits::{ConsumerPropertyEvent, NodeKind, RenderError};
use std::cell::RefCell;
use std::collections::HashSet;

/// The rows and the cells a table has at least to be laid out in windows, when
/// the document has as many cells in such tables as the caller asks for.
const LONG_ROWS: usize = 400;
const LONG_CELLS: usize = 1800;
/// The cells and the rows of one window.
const WINDOW_CELLS: usize = 2000;
const WINDOW_ROWS: usize = 160;
/// How far, in px, a box may lie from where the window before had it.
const TOLERANCE: f32 = 0.05;

/// Pages of one window, the last of a page range of the document.
pub(crate) struct Window {
    /// The window's layout. Its slices are those of every page up to its
    /// last; the ones before `first` have no content.
    pub(crate) out: Box<PipelineOutput>,
    /// The pages to draw from it.
    pub(crate) first: u32,
    pub(crate) until: u32,
    pub(crate) events: Vec<ConsumerPropertyEvent>,
    /// Whether the document ends with it.
    pub(crate) last: bool,
}

/// Whether `dom` may hold long tables with `least_cells` cells: the check that
/// costs nothing.
pub(crate) fn may_hold_long_tables(dom: &Document, least_cells: usize) -> bool {
    let (mut rows, mut cells) = (0, 0);
    (0..dom.node_count()).any(|id| {
        match dom.get_node(id).and_then(|node| node.tag_name()) {
            Some("tr") => rows += 1,
            Some("td" | "th") => cells += 1,
            _ => {}
        }
        rows >= LONG_ROWS && cells >= least_cells
    })
}

/// A row of a long table, by the table's index and its own.
type RowAt = (usize, usize);

struct Row {
    node: usize,
    cells: usize,
    /// Whether no cell of an earlier row reaches into this one.
    cut: bool,
}

struct LongTable {
    node: usize,
    /// Whether its first row alone gives the column widths.
    fixed: bool,
    /// The body rows that are shown.
    rows: Vec<Row>,
    /// The elements wholly before and after the table.
    before: Vec<usize>,
    after: Vec<usize>,
    /// Whether something stays with the end of the table: a footer group or
    /// a caption below it.
    has_end: bool,
}

/// The long tables of a document that can be laid out in windows.
pub(super) struct Plan {
    tables: Vec<LongTable>,
    /// The place of each node in the document.
    order: Vec<u32>,
    /// Whether a node, or one in it, has an effect on the counters and quotes
    /// after it.
    counts: Vec<bool>,
    /// The boxes around the first table with a least height, in px, which
    /// they are to have reached in the first window.
    least_heights: Vec<(usize, f32)>,
}

/// A copy of the part of a document that one window lays out.
pub(super) struct Part {
    pub(super) document: Document,
    pub(super) cascade: CascadeResult,
    /// The node of the document that each node of the copy stands for.
    nodes: Vec<usize>,
}

impl Part {
    /// The node of the copy that stands for `node`.
    fn local(&self, node: usize) -> Option<usize> {
        self.nodes.iter().position(|&kept| kept == node)
    }

    /// The nodes of the document on page `page`, without repeated copies.
    fn on_page(&self, page: u32) -> HashSet<usize> {
        self.document
            .page_fragments(page)
            .filter(|fragment| fragment.repeat().is_none())
            .filter_map(|fragment| self.nodes.get(fragment.node().0 as usize).copied())
            .collect()
    }

    /// Whether page `page` is as it is in the document though rows after it
    /// are left out: `table` and the boxes around it go on after it, since a
    /// box that ends there may end elsewhere in the document, and more than
    /// the last row does, which moves with the edges that close the table.
    fn is_settled(&self, page: u32, table: &LongTable, dom: &Document) -> bool {
        let (here, next) = (self.on_page(page), self.on_page(page + 1));
        std::iter::once(table.node)
            .chain(dom.ancestors(table.node))
            .all(|id| !here.contains(&id) || next.contains(&id))
            && table
                .rows
                .iter()
                .filter(|row| next.contains(&row.node))
                .nth(1)
                .is_some()
    }
}

/// Whether `computed`, of an element or of a pseudo-element, changes counters
/// or the quote depth.
fn changes_counts(computed: &ComputedValues) -> bool {
    computed.display == DisplayValue::ListItem
        || !computed.counter_reset.is_empty()
        || !computed.counter_increment.is_empty()
        || !computed.counter_set.is_empty()
        || computed
            .content
            .iter()
            .any(|part| matches!(part, ContentComponent::Quote(_)))
}

/// Holds the plan of a run while its first page is resolved.
#[derive(Default)]
pub(super) struct Windowing {
    /// The least number of cells in long tables, when the run may lay them
    /// out in windows.
    pub(super) least_cells: std::cell::Cell<Option<usize>>,
    pub(super) plan: RefCell<Option<Plan>>,
}

fn text_is_blank(dom: &Document, id: usize) -> bool {
    dom.get_node(id).is_none_or(|node| {
        node.kind() != NodeKind::Text
            || node.text_content().is_none_or(|text| {
                text.bytes()
                    .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0C))
            })
    })
}

/// Whether a table part is where the table puts it, and as tall and wide as
/// the table makes it.
fn is_plain_part(computed: &ComputedValues) -> bool {
    computed.position == PositionValue::Static
        && computed.float == FloatValue::None
        && computed.transform.is_empty()
        && computed.writing_mode == WritingMode::HorizontalTb
        && computed.visibility != Visibility::Collapse
        && !paints_images_over_its_box(computed)
}

fn is_plain_cell(computed: &ComputedValues) -> bool {
    let is_length = |padding: &ComputedPadding| {
        matches!(
            padding,
            ComputedPadding::Linear(ComputedLengthPercentageOrCalc::Px(_))
        )
    };
    let is_plain = |width: &ComputedLengthPercentageOrAuto| {
        matches!(
            width,
            ComputedLengthPercentageOrAuto::Px(_) | ComputedLengthPercentageOrAuto::Auto
        )
    };
    let padding = &computed.padding;
    computed.display == DisplayValue::TableCell
        && matches!(
            computed.position,
            PositionValue::Static | PositionValue::Relative
        )
        && computed.float == FloatValue::None
        && computed.writing_mode == WritingMode::HorizontalTb
        && [&padding.top, &padding.right, &padding.bottom, &padding.left]
            .into_iter()
            .all(is_length)
        && is_plain(&computed.min_width)
        && is_plain(&computed.max_width)
}

/// Whether every positioned box is laid out with what it is placed from: an
/// element that every window has whole or not at all, or the beginning of the
/// document, which the first window has with the box.
fn positioned_boxes_stay_near(
    dom: &Document,
    cascade: &CascadeResult,
    tables: &[LongTable],
    order: &[u32],
) -> bool {
    let wrappers: HashSet<usize> = tables
        .iter()
        .flat_map(|table| dom.ancestors(table.node))
        .collect();
    let first = tables
        .iter()
        .map(|table| order[table.node])
        .min()
        .unwrap_or(0);
    let is_containing = |id: usize| {
        cascade.computed.get(id).is_some_and(|computed| {
            computed.position != PositionValue::Static || !computed.transform.is_empty()
        })
    };
    // `from` are the elements the box may be placed from, nearest first.
    let near = |id: usize, mut from: &mut dyn Iterator<Item = usize>, computed: &ComputedValues| {
        let container = match computed.position {
            PositionValue::Absolute => Iterator::find(&mut from, |&id| is_containing(id)),
            PositionValue::Fixed => None,
            PositionValue::Sticky => return false,
            _ => return true,
        };
        container.is_some_and(|container| !wrappers.contains(&container))
            || order[id] < first
                && matches!(computed.bottom, ComputedLengthPercentageOrAuto::Auto)
                && matches!(
                    computed.height,
                    ComputedLengthPercentageOrAuto::Auto | ComputedLengthPercentageOrAuto::Px(_)
                )
    };
    cascade.computed.iter().enumerate().all(|(id, computed)| {
        order.get(id).is_none_or(|&order| order == u32::MAX)
            || computed.display == DisplayValue::None
            || near(id, &mut dom.ancestors(id), computed)
    }) && cascade.pseudo.iter().all(|((id, _), computed)| {
        let id = id.0 as usize;
        order.get(id).is_none_or(|&order| order == u32::MAX)
            || near(
                id,
                &mut std::iter::once(id).chain(dom.ancestors(id)),
                computed,
            )
    })
}

/// `cascade` with the boxes around `table` that leave its rows where they are
/// taken for plain blocks: those that are only positioned to place others from
/// them, that clip what does not reach out of them, that float in their whole
/// line, or, with `heights`, that are higher than their content at least.
fn with_plain_wrappers(
    dom: &Document,
    cascade: &CascadeResult,
    table: usize,
    heights: bool,
) -> CascadeResult {
    let mut plain = cascade.clone();
    let unset = |inset: &ComputedLengthPercentageOrAuto| {
        matches!(inset, ComputedLengthPercentageOrAuto::Auto)
            || matches!(inset, ComputedLengthPercentageOrAuto::Px(px) if *px == 0.0)
    };
    plain.computed.change_each(dom.ancestors(table), |computed| {
        if computed.position == PositionValue::Relative
            && [&computed.top, &computed.right, &computed.bottom, &computed.left]
                .into_iter()
                .all(unset)
        {
            computed.position = PositionValue::Static;
        }
        if matches!(computed.width, ComputedLengthPercentageOrAuto::Percent(width) if width >= 100.0) {
            computed.float = FloatValue::None;
        }
        computed.overflow.x = OverflowValue::Visible;
        computed.overflow.y = OverflowValue::Visible;
        if heights && matches!(computed.min_height, ComputedLengthPercentageOrAuto::Px(_)) {
            computed.min_height = ComputedLengthPercentageOrAuto::Auto;
        }
    });
    plain
}

impl LongTable {
    /// `table` as a long table; `first` when it is the first one.
    fn of(dom: &Document, cascade: &CascadeResult, table: usize, first: bool) -> Option<Self> {
        let computed = |id: usize| cascade.computed.get(id);
        let style = computed(table)?;
        if style.display != DisplayValue::Table
            || !is_plain_part(style)
            || !has_content_height(style)
            || style.break_inside != BreakInside::Auto
            || style.overflow.x != OverflowValue::Visible
            || style.overflow.y != OverflowValue::Visible
        {
            return None;
        }
        let mut found = Self {
            node: table,
            fixed: style.table_layout == TableLayoutValue::Fixed
                && !matches!(style.width, ComputedLengthPercentageOrAuto::Auto),
            rows: Vec::new(),
            before: Vec::new(),
            after: Vec::new(),
            has_end: false,
        };
        // The first row that no cell of the rows so far reaches.
        let mut free = 0;
        let mut header = false;
        for &child in &dom.get_node(table)?.children {
            let node = dom.get_node(child)?;
            if node.kind() != NodeKind::Element {
                if !text_is_blank(dom, child) {
                    return None;
                }
                continue;
            }
            let style = computed(child)?;
            match style.display {
                DisplayValue::None | DisplayValue::TableColumn | DisplayValue::TableColumnGroup => {
                }
                DisplayValue::TableCaption => {
                    found.has_end |= style.caption_side == CaptionSideValue::Bottom;
                }
                DisplayValue::TableHeaderGroup => {
                    if header || !found.rows.is_empty() {
                        return None;
                    }
                    header = true;
                }
                DisplayValue::TableFooterGroup => found.has_end = true,
                DisplayValue::TableRow => found.add_row(dom, cascade, child, &mut free)?,
                DisplayValue::TableRowGroup => {
                    if !is_plain_part(style) || style.break_inside != BreakInside::Auto {
                        return None;
                    }
                    for &row in &node.children {
                        if dom.get_node(row)?.kind() != NodeKind::Element {
                            if !text_is_blank(dom, row) {
                                return None;
                            }
                            continue;
                        }
                        found.add_row(dom, cascade, row, &mut free)?;
                    }
                }
                _ => return None,
            }
        }
        let cells: usize = found.rows.iter().map(|row| row.cells).sum();
        if found.rows.len() < LONG_ROWS || cells < LONG_CELLS {
            return None;
        }
        // Text beside the table cannot be left out with the elements there.
        let mut child = table;
        for parent in dom.ancestors(table) {
            let siblings = &dom.get_node(parent)?.children;
            if siblings
                .iter()
                .any(|&sibling| sibling != child && !text_is_blank(dom, sibling))
            {
                return None;
            }
            child = parent;
        }
        let plain = with_plain_wrappers(dom, cascade, table, first);
        found.before = skipped_before(dom, dom, &plain, table)?;
        found.after = skipped_after(dom, dom, &plain, table)?;
        Some(found)
    }

    fn add_row(
        &mut self,
        dom: &Document,
        cascade: &CascadeResult,
        row: usize,
        free: &mut usize,
    ) -> Option<()> {
        let style = cascade.computed.get(row)?;
        if style.display == DisplayValue::None {
            return Some(());
        }
        if style.display != DisplayValue::TableRow || !is_plain_part(style) {
            return None;
        }
        let index = self.rows.len();
        let cut = *free <= index;
        let mut cells = 0;
        for &cell in &dom.get_node(row)?.children {
            let node = dom.get_node(cell)?;
            if node.kind() != NodeKind::Element {
                if !text_is_blank(dom, cell) {
                    return None;
                }
                continue;
            }
            let style = cascade.computed.get(cell)?;
            if style.display == DisplayValue::None {
                continue;
            }
            if !is_plain_cell(style) {
                return None;
            }
            cells += 1;
            if let Some(span) = node.attribute("rowspan") {
                let span: usize = span.trim().parse().ok().filter(|span| *span > 0)?;
                *free = (*free).max(index.saturating_add(span));
            }
        }
        self.rows.push(Row {
            node: row,
            cells,
            cut,
        });
        Some(())
    }

    /// The rows that a window beginning with row `row` leaves out. It keeps
    /// the first row, whose border a repeated header group may share, and the
    /// row before `row`, whose border `row` may share.
    fn passed(&self, row: usize) -> &[Row] {
        let before = (0..row)
            .rev()
            .find(|&index| self.rows[index].cut)
            .unwrap_or(0);
        let first = (1..before)
            .find(|&index| self.rows[index].cut)
            .unwrap_or(before);
        &self.rows[first..before]
    }
}

impl Plan {
    /// The long tables of the document, or `None` when they do not have
    /// `least_cells` cells or cannot be laid out in windows.
    pub(super) fn new(dom: &Document, cascade: &CascadeResult, least_cells: usize) -> Option<Self> {
        let mut order = vec![u32::MAX; dom.node_count()];
        let mut tables = Vec::new();
        for (place, id) in dom.preorder(0).enumerate() {
            order[id] = place as u32;
            if dom
                .get_node(id)
                .is_some_and(|node| node.tag_name() == Some("table"))
            {
                tables.extend(LongTable::of(dom, cascade, id, tables.is_empty()));
            }
        }
        let cells: usize = tables
            .iter()
            .flat_map(|table: &LongTable| &table.rows)
            .map(|row| row.cells)
            .sum();
        if tables.is_empty()
            || cells < least_cells
            || !may_leave_content_out(dom, cascade)
            || !positioned_boxes_stay_near(dom, cascade, &tables, &order)
            || cascade
                .page_values
                .iter()
                .any(|page| *page != PageValue::Auto)
            || cascade
                .computed
                .iter()
                .any(|computed| !computed.string_set.is_empty())
        {
            return None;
        }
        // The least heights of the boxes around the first table, which end
        // some windows later.
        let mut least_heights = Vec::new();
        for id in dom.ancestors(tables[0].node) {
            if let Some(ComputedValues {
                min_height: ComputedLengthPercentageOrAuto::Px(height),
                ..
            }) = cascade.computed.get(id)
                && *height > 0.0
            {
                least_heights.push((id, *height));
            }
        }
        let mut counts = vec![false; dom.node_count()];
        let elements = cascade.computed.iter().enumerate();
        let pseudos = cascade
            .pseudo
            .iter()
            .map(|((id, _), computed)| (id.0 as usize, &**computed));
        for (id, computed) in elements.chain(pseudos) {
            if id < counts.len() && !counts[id] && changes_counts(computed) {
                counts[id] = true;
                for ancestor in dom.ancestors(id) {
                    if std::mem::replace(&mut counts[ancestor], true) {
                        break;
                    }
                }
            }
        }
        Some(Self {
            tables,
            order,
            counts,
            least_heights,
        })
    }

    /// The elements that a window from `start` to `end` leaves out. It has
    /// the document from its beginning without `start`, and to its end
    /// without `end`.
    fn left_out(&self, start: Option<RowAt>, end: Option<RowAt>) -> Vec<usize> {
        let mut left = Vec::new();
        if let Some((table, row)) = start {
            let table = &self.tables[table];
            left.extend_from_slice(&table.before);
            left.extend(table.passed(row).iter().map(|row| row.node));
        }
        if let Some((table, row)) = end {
            let table = &self.tables[table];
            left.extend_from_slice(&table.after);
            left.extend(table.rows[row..].iter().map(|row| row.node));
        }
        left
    }

    /// The first window.
    pub(super) fn first_part(&self, dom: &Document, cascade: &CascadeResult) -> Part {
        self.part(dom, cascade, &self.left_out(None, self.end_of(None, 1)))
    }

    /// A copy of `dom` without the elements `left`. Of those, it keeps what
    /// counters and quotes need, and does not lay it out.
    fn part(&self, dom: &Document, cascade: &CascadeResult, left: &[usize]) -> Part {
        let left: HashSet<usize> = left.iter().copied().collect();
        let mut nodes = Vec::new();
        let mut hidden = Vec::new();
        // Whether the node is in an element left out.
        let mut stack = vec![(dom.root_index(), false)];
        while let Some((id, inside)) = stack.pop() {
            let Some(node) = dom.get_node(id) else {
                continue;
            };
            let out = left.contains(&id);
            if (inside || out) && !self.counts[id] {
                continue;
            }
            if out && !inside {
                hidden.push(nodes.len());
            }
            nodes.push(id);
            // White space beside a row left out goes with it.
            let children = &node.children;
            let first = stack.len();
            stack.extend(children.iter().enumerate().filter_map(|(at, &child)| {
                let beside = at > 0
                    && left.contains(&children[at - 1])
                    && dom
                        .get_node(child)
                        .is_some_and(|node| node.kind() == NodeKind::Text)
                    && dom
                        .get_node(children[at - 1])
                        .is_some_and(|node| node.tag_name() == Some("tr"));
                (!beside).then_some((child, inside || out))
            }));
            stack[first..].reverse();
        }
        let mut document = dom.extract_nodes(&nodes);
        document.mark_in_document_flags();
        let mut cascade = cascade.extract(&nodes);
        document.skip_layout(&mut cascade, &hidden);
        for (id, _) in &self.least_heights {
            if let Some(local) = nodes.iter().position(|kept| kept == id) {
                // Not zero: a header group repeats only in boxes without one.
                cascade.computed[local].min_height = ComputedLengthPercentageOrAuto::Px(1.0);
            }
        }
        Part {
            document,
            cascade,
            nodes,
        }
    }

    /// Where a window of `size` times the usual rows from `start` ends;
    /// `None` for the end of the document.
    fn end_of(&self, start: Option<RowAt>, size: usize) -> Option<RowAt> {
        let (first, mut row) = start.unwrap_or((0, 0));
        let (mut cells, mut rows) = (0, 0);
        for (index, table) in self.tables.iter().enumerate().skip(first) {
            while row < table.rows.len() {
                if table.rows[row].cut && row > 0 {
                    let left = table.rows.len() - row;
                    let full = cells >= size * WINDOW_CELLS && rows >= size * WINDOW_ROWS;
                    if full && left * 3 >= rows {
                        return Some((index, row));
                    }
                }
                cells += table.rows[row].cells;
                rows += 1;
                row += 1;
            }
            row = 0;
        }
        None
    }

    /// The row that page `page` of `document` begins with, when it does and a
    /// window can begin with it.
    fn row_at_top(&self, dom: &Document, part: &Part, page: u32) -> Option<RowAt> {
        let mut owners = Vec::new();
        for fragment in part.document.page_fragments(page) {
            if fragment.repeat().is_none() {
                let id = fragment.node().0 as usize;
                let owner = generated_origin(id).map_or(id, |(element, _)| element);
                let owner = *part.nodes.get(owner)?;
                let order = self.order[owner];
                owners.push((order, owner, fragment.fragment_index()));
            }
        }
        owners.sort_unstable();
        // The boxes that hold the first row come before it.
        let (place, at, fragment) = owners.iter().find_map(|&(place, owner, fragment)| {
            let parent = dom.parent_of(owner)?;
            let holder = [parent, dom.parent_of(parent)?];
            let table = self
                .tables
                .iter()
                .position(|table| holder.contains(&table.node))?;
            let rows = &self.tables[table].rows;
            let row = rows
                .binary_search_by_key(&place, |row| self.order[row.node])
                .ok()?;
            Some((place, (table, row), fragment))
        })?;
        let row = &self.tables[at.0].rows[at.1];
        let begins = owners
            .iter()
            .take_while(|(before, _, _)| *before < place)
            .all(|&(_, owner, _)| dom.ancestors(row.node).any(|ancestor| ancestor == owner));
        (at.1 > 0 && row.cut && fragment == 0 && begins).then_some(at)
    }
}

/// A box or lines on a page, to compare two layouts of the page.
#[derive(Clone, Debug, PartialEq)]
struct Placed {
    /// The node, and which of the boxes its styles make.
    node: (usize, usize),
    lines: Option<(u32, u32)>,
    repeat: bool,
    rect: [f32; 4],
}

fn placed_on(part: &Part, page: u32) -> Vec<Placed> {
    let mut placed: Vec<Placed> = part
        .document
        .page_fragments(page)
        .map(|fragment| {
            let id = fragment.node().0 as usize;
            let rect = fragment.rect();
            let (owner, made) = match generated_origin(id) {
                Some((element, pseudo)) => (element, generated_node_id(0, pseudo)),
                None => (id, 0),
            };
            Placed {
                // Boxes that layout made are numbered anew in each layout.
                node: (part.nodes.get(owner).copied().unwrap_or(usize::MAX), made),
                lines: fragment.line_range().map(|lines| (lines.start, lines.end)),
                repeat: fragment.repeat().is_some(),
                rect: [rect.x, rect.y, rect.width, rect.height],
            }
        })
        .collect();
    placed.sort_by(|a, b| {
        (a.node, a.lines, a.repeat)
            .cmp(&(b.node, b.lines, b.repeat))
            .then_with(|| a.rect[1].total_cmp(&b.rect[1]))
            .then_with(|| a.rect[0].total_cmp(&b.rect[0]))
    });
    placed
}

fn placed_alike(a: &[Placed], b: &[Placed]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            (a.node, a.lines, a.repeat) == (b.node, b.lines, b.repeat)
                && a.rect
                    .iter()
                    .zip(b.rect)
                    .all(|(a, b)| (a - b).abs() <= TOLERANCE)
        })
}

/// What makes the columns of a long table as wide as all its rows do.
enum Columns {
    Fixed(FixedTableColumns),
    Measured(MeasuredTableColumns),
}

/// Where the next window begins.
struct Next {
    row: RowAt,
    page: u32,
    /// What the window before has on that page.
    placed: Vec<Placed>,
}

/// What every window of a run reads.
struct Windows<'w> {
    plan: &'w Plan,
    dom: &'w Document,
    cascade: &'w CascadeResult,
    columns: Vec<Columns>,
}

impl Windows<'_> {
    /// A copy of the document without `left`.
    fn part(&self, left: &[usize]) -> Part {
        self.plan.part(self.dom, self.cascade, left)
    }
}

impl Run<'_, '_> {
    /// Lay the document out in windows, when its long tables have
    /// `least_cells` cells, and hand each to `take`. `false` when
    /// it has to be laid out whole; `take` may have been given some windows
    /// by then.
    pub(super) fn lay_out_in_windows(
        &self,
        least_cells: usize,
        consumer_properties: &[raikiri_style::ConsumerPropertyRegistration],
        preload_background_images: bool,
        take: &mut dyn FnMut(Window) -> Result<(), RenderError>,
    ) -> Result<bool, Stop> {
        self.windowing.least_cells.set(Some(least_cells));
        let first = self.first_page(None);
        self.windowing.least_cells.set(None);
        let FirstPage {
            dom,
            first_cascade,
            page_box,
            mut preloads,
        } = first?;
        let Some(plan) = self.windowing.plan.take() else {
            return Ok(false);
        };
        let page_cascader =
            PageCascader::new(self.tree, &first_cascade, &self.config.media_context);
        let layout = PageLayout {
            run: self,
            first_cascade: &first_cascade,
            page_box,
            page_cascader: &page_cascader,
        };
        if layout.page_areas_can_differ() {
            return Ok(false);
        }
        let mut windows = Windows {
            plan: &plan,
            dom: &dom,
            cascade: &first_cascade,
            columns: Vec::new(),
        };
        for table in &plan.tables {
            let Some(columns) = self.columns_of(&windows, table, page_box)? else {
                return Ok(false);
            };
            windows.columns.push(columns);
        }

        let mut names: Vec<Option<String>> = Vec::new();
        let mut start: Option<Next> = None;
        let mut size = 1;
        loop {
            self.check_aborted()?;
            let first = start.as_ref().map_or(0, |next| next.page);
            let from = start.as_ref().map(|next| next.row);
            let end = plan.end_of(from, size);
            let mut part = windows.part(&plan.left_out(from, end));
            for (table, columns) in plan.tables.iter().zip(&windows.columns) {
                let Some(node) = part.local(table.node) else {
                    continue;
                };
                match columns {
                    Columns::Fixed(fixed) => fixed.apply_to_window(&mut part.document, node),
                    Columns::Measured(measured) => {
                        measured.apply_to_window(&mut part.document, node);
                    }
                }
            }
            if let Some((table, row)) = from
                && let Some(row) = part.local(plan.tables[table].rows[row].node)
            {
                part.cascade.computed[row].break_before = BreakBetween::Page;
            }
            let laid_out = layout_pages_with_options(
                &mut part.document,
                &part.cascade,
                page_box,
                PageLayoutOptions {
                    images: Some(PageImageOptions {
                        resolver: self.resolver,
                        base_url: self.base_url,
                    }),
                    control: Some(self.page_control),
                    ..Default::default()
                },
            )?;
            // The page before the first holds the rows before the break.
            let lead = u32::from(from.is_some());
            let mut slices: Vec<PageSlice> = names
                .iter()
                .take((first - lead) as usize)
                .enumerate()
                .map(|(index, name)| PageSlice {
                    page_index: index as u32,
                    content_origin_y: 0.0,
                    page_name: name.clone(),
                })
                .collect();
            slices.extend(
                laid_out
                    .into_iter()
                    .enumerate()
                    .map(|(index, slice)| PageSlice {
                        page_index: first - lead + index as u32,
                        ..slice
                    }),
            );
            let total = slices.len() as u32;
            if self
                .config
                .limits
                .max_document_pages
                .is_some_and(|limit| total > limit)
            {
                return Ok(false);
            }
            let (geometries, page_styles) =
                resolve_page_geometries(&page_cascader, self.defaults, &slices);
            let projected = &slices[(first - lead) as usize..];
            let boxes: Vec<_> = geometries[(first - lead) as usize..]
                .iter()
                .map(|geometry| (geometry.page_box, geometry.margins, geometry.content_insets))
                .collect();
            part.document.project_pages_with_control(
                &part.cascade,
                page_box,
                projected,
                &boxes,
                self.page_control,
            )?;
            if let Some(next) = &start
                && !placed_alike(&next.placed, &placed_on(&part, first))
            {
                return Ok(false);
            }
            let next = match end {
                None => None,
                Some((table, _)) => {
                    let whole = total - 1 - u32::from(plan.tables[table].has_end);
                    let next = (first + 1..whole).rev().find_map(|page| {
                        let row = plan.row_at_top(&dom, &part, page)?;
                        (part.is_settled(page, &plan.tables[row.0], &dom)
                            && from.is_none_or(|from| row > from))
                        .then_some((page, row))
                    });
                    let Some((page, row)) = next else {
                        // Too few pages in the window to go on from one.
                        // When one holds it whole, there is nothing to gain.
                        size *= 2;
                        if whole <= first + 1 || size > 4 {
                            return Ok(false);
                        }
                        for columns in &windows.columns {
                            if let (Columns::Fixed(fixed), None) = (columns, from) {
                                fixed.clear();
                            }
                        }
                        continue;
                    };
                    Some(Next {
                        row,
                        page,
                        placed: placed_on(&part, page),
                    })
                }
            };
            if from.is_none() {
                // The box reaches at least to the window's last full page.
                let pages = next.as_ref().map_or(1, |next| next.page) - 1;
                let reached: f32 = geometries
                    .iter()
                    .take(pages as usize)
                    .map(|geometry| geometry.content_box.height)
                    .sum();
                if plan
                    .least_heights
                    .iter()
                    .any(|(_, height)| *height > reached)
                {
                    return Ok(false);
                }
            }
            size = 1;
            let until = next.as_ref().map_or(total, |next| next.page);
            names = slices
                .iter()
                .take(until as usize)
                .map(|slice| slice.page_name.clone())
                .collect();

            let Part {
                mut document,
                cascade,
                nodes,
            } = part;
            if preload_background_images {
                let urls =
                    self.preload_page_background_images(&page_cascader, &slices, &mut preloads);
                if let Some(source) = self.resources.image_pixel_source_ref() {
                    document.prepare_margin_box_image_urls(&urls, source, self.base_url);
                    self.warn_about_unloaded_margin_box_images(&document, &urls);
                }
                self.check_aborted()?;
            }
            let mut events =
                resolved_consumer_property_events(&document, &cascade, consumer_properties);
            for event in &mut events {
                if let Some(&node) = nodes.get(event.node_id.0 as usize) {
                    event.source_order = plan.order[node];
                }
            }
            take(Window {
                out: Box::new(PipelineOutput {
                    document,
                    cascade,
                    continuations: Vec::new(),
                    slices,
                    geometries,
                    page_styles,
                    warnings: self.all_warnings(),
                    replaced_resources: self.resolver.take_outcomes(),
                    base_url: self.base_url.cloned(),
                    svg: crate::svg_rendering::SvgSettings::default(),
                }),
                first,
                until,
                events: events.into_iter().collect(),
                last: next.is_none(),
            })?;
            if next.is_none() {
                return Ok(true);
            }
            start = next;
        }
    }

    /// Measure the columns of `table`, a window of its rows at a time.
    fn columns_of(
        &self,
        windows: &Windows<'_>,
        table: &LongTable,
        page_box: raikiri_traits::PageBox,
    ) -> Result<Option<Columns>, Stop> {
        if table.fixed {
            return Ok(Some(Columns::Fixed(FixedTableColumns::default())));
        }
        let measurements = TableColumnMeasurements::default();
        let mut start = 0;
        while start < table.rows.len() {
            self.check_aborted()?;
            let mut end = start;
            let mut cells = 0;
            while end < table.rows.len() && (cells < WINDOW_CELLS || !table.rows[end].cut) {
                cells += table.rows[end].cells;
                end += 1;
            }
            let mut left = table.before.clone();
            left.extend_from_slice(&table.after);
            left.extend(table.rows[..start].iter().map(|row| row.node));
            left.extend(table.rows[end..].iter().map(|row| row.node));
            let mut part = windows.part(&left);
            let Some(node) = part.local(table.node) else {
                return Ok(None);
            };
            measurements.measure_window(&mut part.document, node);
            raikiri_dom::layout::measure_window_columns(
                part.document,
                &part.cascade,
                page_box,
                node,
            )?;
            start = end;
        }
        let measured = measurements.finish();
        Ok(measured
            .every_column_starts()
            .then_some(Columns::Measured(measured)))
    }
}

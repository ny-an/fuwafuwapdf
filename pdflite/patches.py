"""Small fixes to WeasyPrint's CSS Grid layout, applied at runtime.

WeasyPrint's grid support covers simple cases. These patches fix the gaps
that show up most in business documents, measured against Chromium with
bench/layout/compare.py:

1. repeat(auto-fill, ...) / repeat(auto-fit, ...) in grid-template-columns
   (WeasyPrint used a single repetition, so every item ended up in one column).
2. Negative line numbers such as `grid-column: 1 / -1` (full-width rows).
3. Grid items with an explicit `width` or `max-width`, or with `margin: auto`
   (WeasyPrint stretched them over the whole cell anyway).

The patches edit the source of weasyprint.layout.grid with exact-text
replacements. If a replacement no longer matches (another WeasyPrint version),
that patch is skipped with a warning and WeasyPrint's own behaviour is kept,
so a WeasyPrint upgrade can never break rendering, only lose a fix.
"""

import inspect
import logging
import math

LOGGER = logging.getLogger('pdflite')
APPLIED = []


def _auto_repeat_count(repeat_number, repeat_track_list, avail, gap, box):
    """Number of repetitions for repeat(auto-fill|auto-fit, tracks).

    https://drafts.csswg.org/css-grid/#auto-repeat
    Each track counts with its definite size: a length, or the definite one
    of minmax(min, max) (the max if it is definite, else the min).
    """
    from weasyprint.css.properties import Dimension

    def definite(size):
        if isinstance(size, Dimension) and size.unit.lower() == 'px':
            return size.value
        return None

    sizes = []
    for j, track in enumerate(repeat_track_list):
        if not j % 2:
            continue  # line names
        size = None
        if isinstance(track, tuple) and track and track[0] == 'minmax()':
            size = definite(track[2])
            if size is None:
                size = definite(track[1])
        elif isinstance(track, tuple) and track and track[0] == 'fit-content()':
            size = definite(track[1])
        else:
            size = definite(track)
        sizes.append(size or 0)
    one = sum(sizes) + gap * len(sizes)
    if avail is None or one <= 0:
        return 1
    count = max(1, math.floor((avail + gap) / one))
    if repeat_number == 'auto-fit':
        # Empty repeated tracks collapse. Approximation that is exact for the
        # usual "cards" layout: as many tracks as there are items.
        items = sum(1 for child in box.children if child.is_in_normal_flow())
        count = max(1, min(count, items))
    return count


def _available_width(box, containing_block):
    """Content width of the grid container, before its own layout."""
    from weasyprint.css.properties import Dimension

    width = box.style['width']
    if isinstance(width, Dimension) and width.unit == 'px':
        return width.value
    if box.width != 'auto' and isinstance(box.width, (int, float)):
        return box.width
    cb_width = getattr(containing_block, 'width', None)
    if not isinstance(cb_width, (int, float)):
        return None
    used = 0
    for side in ('left', 'right'):
        for prefix in ('margin', 'padding'):
            value = getattr(box, f'{prefix}_{side}', 0)
            if isinstance(value, (int, float)):
                used += value
        used += getattr(box, f'border_{side}_width', 0) or 0
    return cb_width - used


REPLACEMENTS = [
    # --- 1. auto-fill / auto-fit ---------------------------------------
    ('auto-fill / auto-fit',
     'def _get_template_tracks(tracks):',
     'def _get_template_tracks(tracks, _avail=None, _gap=0, _box=None):'),
    ('auto-fill / auto-fit',
     '''                if not isinstance(repeat_number, int):
                    # TODO: Respect auto-fit and auto-fill.
                    LOGGER.warning(
                        '"auto-fit" and "auto-fill" are unsupported in repeat()')
                    repeat_number = 1''',
     '''                if not isinstance(repeat_number, int):
                    repeat_number = _pdflite_auto_repeat_count(
                        repeat_number, repeat_track_list, _avail, _gap, _box)'''),
    ('auto-fill / auto-fit',
     "    columns = _get_template_tracks(box.style['grid_template_columns'])",
     "    columns = _get_template_tracks(\n"
     "        box.style['grid_template_columns'],\n"
     "        _pdflite_available_width(box, containing_block), column_gap, box)"),
    # --- 2. negative line numbers ----------------------------------------
    ('negative line numbers',
     '''        if ident is None:
            coord = number - 1''',
     '''        if ident is None:
            # Negative numbers count from the end of the explicit grid.
            coord = number - 1 if number > 0 else len(lines) + number'''),
    # --- 3. sized items and auto margins ---------------------------------
    ('sized grid items / auto margins',
     '''        # TODO: Apply auto margin.
        if child.margin_top == 'auto':''',
     '''        _auto_margins = {
            side: getattr(child, f'margin_{side}') == 'auto'
            for side in ('top', 'right', 'bottom', 'left')}
        _width_auto = child.style['width'] == 'auto'
        _height_auto = child.style['height'] == 'auto'
        if child.margin_top == 'auto':'''),
    ('sized grid items / auto margins',
     '''        if justify_self & {'normal', 'stretch'}:
            if child.style['width'] == 'auto':''',
     '''        if _auto_margins['left'] or _auto_margins['right']:
            # Auto margins disable stretching (css-grid §11.2).
            justify_self = {'start'}
        if justify_self & {'normal', 'stretch'}:
            if child.style['width'] == 'auto':'''),
    ('sized grid items / auto margins',
     '''        if align_self & {'normal', 'stretch'}:
            if child.style['height'] == 'auto':''',
     '''        if _auto_margins['top'] or _auto_margins['bottom']:
            align_self = {'start'}
        if align_self & {'normal', 'stretch'}:
            if child.style['height'] == 'auto':'''),
    ('sized grid items / auto margins',
     '''        if justify_self & {'normal', 'stretch'}:
            new_child.width = max(child_content_width, new_child.width)
        else:''',
     '''        if justify_self & {'normal', 'stretch'}:
            if _width_auto and child.style['max_width'] == Dimension(inf, 'px'):
                new_child.width = max(child_content_width, new_child.width)
        else:'''),
    ('sized grid items / auto margins',
     '''        # TODO: Apply auto margins.
        if align_self & {'normal', 'stretch'}:
            new_child.height = max(child_content_height, new_child.height)
        else:''',
     '''        # Vertical auto margins share the free space of the grid area
        # (horizontal ones are already resolved by the block layout).
        _free_y = child_border_height - new_child.border_height()
        if _auto_margins['top'] and _auto_margins['bottom']:
            new_child.translate(0, _free_y / 2)
        elif _auto_margins['top']:
            new_child.translate(0, _free_y)
        if align_self & {'normal', 'stretch'}:
            if _height_auto:
                new_child.height = max(child_content_height, new_child.height)
        else:'''),
    # --- 4. inline-grid with auto width ----------------------------------
    ('inline-grid width',
     '''        inline_block_width(box, context, containing_block)
    if box.width == 'auto':''',
     '''        inline_block_width(box, context, containing_block)
        # WeasyPrint's shrink-to-fit knows nothing about grids and gives 0:
        # size the tracks against the available width, then shrink to them.
        _shrink_inline_grid = box.style['width'] == 'auto'
        if _shrink_inline_grid:
            box.width = 'auto'
    if box.width == 'auto':'''),
    ('inline-grid width',
     '''    columns_sizes = _resolve_tracks_sizes(
        column_sizing_functions, box.width, children_positions, implicit_second_1,
        'x', column_gap, context, box)''',
     '''    columns_sizes = _resolve_tracks_sizes(
        column_sizing_functions, box.width, children_positions, implicit_second_1,
        'x', column_gap, context, box)
    if isinstance(box, boxes.InlineGridBox) and _shrink_inline_grid:
        box.width = (
            sum(size for size, _ in columns_sizes) +
            max(0, len(columns_sizes) - 1) * column_gap)'''),
]


FLEX_REPLACEMENTS = [
    # --- 5. flex items without content that do not fit on the page -------
    # An empty item with a fixed height never "breaks", so WeasyPrint laid
    # every remaining item out below the page bottom, where it was lost.
    ('flex items across pages',
     '''                if new_child is None:
                    if resume_at:''',
     '''                if (new_child is not None and child_resume_at is None and
                        any(c.is_flex_item for c in box.children) and
                        context.overflows_page(
                            bottom_space,
                            new_child.position_y + new_child.border_height())):
                    new_child = None
                if new_child is None:
                    if resume_at:'''),
]


def _patch_module(module, replacements, extra=None):
    source = inspect.getsource(module)
    failed = {name for name, old, _ in replacements if source.count(old) != 1}
    if failed:
        LOGGER.warning('WeasyPrint patches skipped (unexpected version): %s',
                       ', '.join(sorted(failed)))
    for name, old, new in replacements:
        if name not in failed:
            source = source.replace(old, new)
    namespace = dict(vars(module))
    namespace.update(extra or {})
    exec(compile(source, module.__file__, 'exec'), namespace)  # noqa: S102
    return namespace, sorted({n for n, _, _ in replacements} - failed)


def apply():
    """Patch WeasyPrint's grid and flex layout. Safe to call more than once."""
    if APPLIED:
        return APPLIED
    import os
    if os.environ.get('PDFLITE_NO_PATCHES'):
        return APPLIED
    from weasyprint.layout import absolute, block, flex, float as float_, grid, inline

    ns, done = _patch_module(grid, REPLACEMENTS, {
        '_pdflite_auto_repeat_count': _auto_repeat_count,
        '_pdflite_available_width': _available_width})
    APPLIED.extend(done)
    for attr in ('_get_line', '_get_template_tracks', 'grid_layout'):
        setattr(grid, attr, ns[attr])
    # Modules that imported the functions by name keep the old ones.
    for module in (block, inline, absolute, float_):
        if hasattr(module, 'grid_layout'):
            module.grid_layout = ns['grid_layout']

    ns, done = _patch_module(flex, FLEX_REPLACEMENTS)
    APPLIED.extend(done)
    flex.flex_layout = ns['flex_layout']
    for module in (block, inline, absolute, float_):
        if hasattr(module, 'flex_layout'):
            module.flex_layout = ns['flex_layout']
    return APPLIED

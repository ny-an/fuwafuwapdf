"""Small fixes to WeasyPrint's CSS Grid layout, applied at runtime.

WeasyPrint's grid support covers simple cases. These patches fix the gaps
that show up most in business documents, measured against Chromium with
bench/layout/compare.py:

1. repeat(auto-fill, ...) / repeat(auto-fit, ...) in grid-template-columns
   (WeasyPrint used a single repetition, so every item ended up in one column).
2. Negative line numbers such as `grid-column: 1 / -1` (full-width rows).
3. Grid items with an explicit `width` or `max-width`, or with `margin: auto`
   (WeasyPrint stretched them over the whole cell anyway).
4. `display: inline-grid` with an auto width (WeasyPrint gave it no width).
5. Flex items without content that do not fit on the page (they were lost).
6. Bold text in a font with no bold file (IPAex, many Japanese fonts): the
   regular glyphs are also stroked, as browsers do (WeasyPrint drew them thin).
   HTML text only; text inside SVG is left as is.
7. Flex items that fill a line exactly (three cards of calc((100% - gaps) / 3))
   no longer wrap because of a rounding error.

The patches edit the source of weasyprint.layout.grid / flex with exact-text
replacements and were written against WeasyPrint 70 (the version pinned in
pyproject.toml). If a replacement no longer matches, that patch is skipped
with a warning. If anything else goes wrong while patching, no patch at all
is applied and WeasyPrint's own behaviour is kept. Matching text does not
prove that the surrounding code still behaves the same, so test before
moving to another WeasyPrint version. FUWAFUWAPDF_NO_PATCHES=1 disables them.
"""

import inspect
import logging
import math
import re

LOGGER = logging.getLogger('fuwafuwapdf')
APPLIED = []
_TRIED = False


def _auto_repeat_count(repeat_number, repeat_track_list, avail, gap, box, tracks=()):
    """Number of repetitions for repeat(auto-fill|auto-fit, tracks).

    https://drafts.csswg.org/css-grid/#auto-repeat
    Each track counts with its definite size: its max sizing function if it
    is definite, else its min one (a length or a percentage). The other,
    non-repeated tracks of the template take their room first.
    """
    from weasyprint.css.properties import Dimension

    def definite(size):
        if isinstance(size, Dimension):
            if size.unit.lower() == 'px':
                return size.value
            if size.unit == '%' and avail is not None:
                return size.value * avail / 100
        return None

    def track_size(track):
        if isinstance(track, tuple) and track and track[0] == 'minmax()':
            # A definite maximum cannot shrink the track below its minimum.
            return max(definite(track[1]) or 0, definite(track[2]) or 0)
        if isinstance(track, tuple) and track and track[0] == 'fit-content()':
            return definite(track[1])
        return definite(track)

    sizes = [track_size(t) or 0 for j, t in enumerate(repeat_track_list) if j % 2]
    one = sum(sizes) + gap * len(sizes)
    if avail is None or one <= 0:
        return 1
    # Room taken by the tracks outside repeat(auto-..., ...).
    others = 0
    for track in tracks[1::2]:
        if isinstance(track, tuple) and track[0] == 'repeat()':
            _, count, group = track
            if not isinstance(count, int):
                continue  # the auto-repeat itself
            fixed = group[1::2]
        else:
            count, fixed = 1, (track,)
        others += count * len(fixed)
        avail -= count * sum((track_size(t) or 0) + gap for t in fixed)
    count = max(1, math.floor((avail + gap) / one))
    if repeat_number == 'auto-fit':
        # Empty repeated tracks collapse. Approximation that is exact for the
        # usual "cards" layout (auto-placed items, one track each): as many
        # tracks as there are items. Otherwise behave like auto-fill.
        items = [child for child in box.children if child.is_in_normal_flow()]
        simple = not others and len(sizes) == 1 and all(
            child.style['grid_column_start'] == 'auto' and
            child.style['grid_column_end'] == 'auto' for child in items)
        if simple:
            count = max(1, min(count, len(items)))
    return count


def _padding_border(box):
    used = 0
    for side in ('left', 'right'):
        value = getattr(box, f'padding_{side}', 0)
        if isinstance(value, (int, float)):
            used += value
        used += getattr(box, f'border_{side}_width', 0) or 0
    return used


def _available_width(box, containing_block):
    """Content width of the grid container, before its own layout."""
    from weasyprint.css.properties import Dimension

    width = box.style['width']
    if isinstance(width, Dimension) and width.unit == 'px':
        if box.style['box_sizing'] == 'border-box':
            return width.value - _padding_border(box)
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
                    repeat_number = _fuwafuwapdf_auto_repeat_count(
                        repeat_number, repeat_track_list, _avail, _gap, _box, tracks)'''),
    ('auto-fill / auto-fit',
     "    columns = _get_template_tracks(box.style['grid_template_columns'])",
     "    columns = _get_template_tracks(\n"
     "        box.style['grid_template_columns'],\n"
     "        _fuwafuwapdf_available_width(box, containing_block), column_gap, box)"),
    # --- 2. negative line numbers ----------------------------------------
    ('negative line numbers',
     '''        if ident is None:
            coord = number - 1''',
     '''        if ident is None:
            # Negative numbers count from the end of the explicit grid.
            # (Lines before the explicit grid are not supported: clamp.)
            coord = number - 1 if number > 0 else max(0, len(lines) + number)'''),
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
        _free_y = max(0, child_border_height - new_child.border_height())
        if _auto_margins['top'] and _auto_margins['bottom']:
            new_child.translate(0, _free_y / 2)
        elif _auto_margins['top']:
            new_child.translate(0, _free_y)
        if align_self & {'normal', 'stretch'}:
            if _height_auto and child.style['max_height'] == Dimension(inf, 'px'):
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
    # --- 7. rounding when flex items fill the line exactly ----------------
    # width: calc((100% - 2 * gap) / 3) adds up to the line width give or take
    # a rounding error, and WeasyPrint then wrapped the third item.
    ('flex line rounding',
     "if box.style['flex_wrap'] != 'nowrap' and line_size > main_size:",
     "if box.style['flex_wrap'] != 'nowrap' and line_size > main_size + 0.01:"),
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
    """Patched copy of `module`'s namespace. Does not touch the module."""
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
    """Patch WeasyPrint's grid and flex layout. Safe to call more than once.

    Both modules are patched or neither: if reading, compiling or running
    the patched source fails, WeasyPrint is left untouched.
    """
    global _TRIED
    if _TRIED:
        return APPLIED
    _TRIED = True
    import os
    if os.environ.get('FUWAFUWAPDF_NO_PATCHES'):
        return APPLIED
    from weasyprint.layout import absolute, block, flex, float as float_, grid, inline

    try:
        grid_ns, grid_done = _patch_module(grid, REPLACEMENTS, {
            '_fuwafuwapdf_auto_repeat_count': _auto_repeat_count,
            '_fuwafuwapdf_available_width': _available_width})
        flex_ns, flex_done = _patch_module(flex, FLEX_REPLACEMENTS)
    except Exception as e:  # noqa: BLE001 (any failure: keep WeasyPrint as is)
        LOGGER.warning('WeasyPrint patches not applied: %s', e)
        return APPLIED

    for attr in ('_get_line', '_get_template_tracks', 'grid_layout'):
        setattr(grid, attr, grid_ns[attr])
    flex.flex_layout = flex_ns['flex_layout']
    # Modules that imported the functions by name keep the old ones.
    for module in (block, inline, absolute, float_):
        if hasattr(module, 'grid_layout'):
            module.grid_layout = grid_ns['grid_layout']
        if hasattr(module, 'flex_layout'):
            module.flex_layout = flex_ns['flex_layout']
    APPLIED.extend(grid_done + flex_done)
    try:
        if not os.environ.get('FUWAFUWAPDF_LANG_FONTS'):
            _ignore_lang_for_fonts()
            APPLIED.append('lang-fonts')
    except Exception as e:  # noqa: BLE001
        LOGGER.warning('Font selection patch not applied: %s', e)
    try:
        _install_rounded_strut()
        APPLIED.append('rounded line height')
    except Exception as e:  # noqa: BLE001
        LOGGER.warning('Line height rounding not applied: %s', e)
    try:
        _primary_font_line_height()
        APPLIED.append('primary-font line height')
    except Exception as e:  # noqa: BLE001
        LOGGER.warning('Line height patch not applied: %s', e)
    try:
        _install_page_zoom()
        APPLIED.append('page-zoom')
    except Exception as e:  # noqa: BLE001
        LOGGER.warning('PDF zoom patch not applied: %s', e)
    try:
        _install_media_queries()
        APPLIED.append('media-queries')
    except Exception as e:  # noqa: BLE001
        LOGGER.warning('Media query patch not applied: %s', e)
    try:
        _install_legacy_align()
        APPLIED.append('legacy align')
    except Exception as e:  # noqa: BLE001
        LOGGER.warning('Align attribute patch not applied: %s', e)
    try:
        _install_primary_spaces()
        APPLIED.append('primary-font spaces')
    except Exception as e:  # noqa: BLE001
        LOGGER.warning('Space font patch not applied: %s', e)
    try:
        _install_text_runs()
        APPLIED.append('letter-spacing runs')
    except Exception as e:  # noqa: BLE001
        LOGGER.warning('Letter spacing patch not applied: %s', e)
    try:
        _install_fake_bold()
        APPLIED.append('fake-bold')
    except Exception as e:  # noqa: BLE001
        LOGGER.warning('Synthetic bold not applied: %s', e)
    return APPLIED


def _ignore_lang_for_fonts():
    """Choose fonts as wkhtmltopdf does, whatever the lang attribute says.

    WeasyPrint passes `lang` to Pango, and fontconfig then prefers a font for
    that language for the whole text. With lang="ja" and a generic family
    (sans-serif), digits and Latin letters come out in the Japanese font.
    wkhtmltopdf's WebKit does not do that: Latin text gets the Latin font
    (DejaVu Sans on Debian) and only kanji and kana fall back to the Japanese
    one, which also changes the line height. Hyphenation still uses `lang`;
    `font-language-override` still selects fonts by language.
    FUWAFUWAPDF_LANG_FONTS=1 restores WeasyPrint's behaviour.
    """
    from weasyprint.text import line_break

    ns, done = _patch_module(line_break, [(
        'Layout.setup',
        "        elif style['lang']:\n            lang_p, lang = unicode_to_char_p(style['lang'])\n",
        "        elif False:\n            lang_p, lang = None, None\n")])
    if not done:
        raise RuntimeError('unexpected WeasyPrint version')
    line_break.Layout.setup = ns['Layout'].setup


def _primary_metrics(style, height, baseline):
    """Height and baseline of the element's first font, as WebKit uses them.

    WeasyPrint sizes a text box from all the fonts Pango used for it. When
    Latin text uses DejaVu Sans and the kanji fall back to a Japanese font,
    the box gets the taller of both, and with a fixed line-height each line
    ends up a fraction of a pixel taller than in WebKit. In a long table that
    adds up. WebKit uses only the first available font's ascent and descent.
    """
    from weasyprint.text.line_break import Layout, _font_style_cache_key, first_line_metrics

    # Cached per document fonts (@font-face), like WeasyPrint's own struts.
    cache = style.font_config.__dict__.setdefault('_fuwafuwapdf_primary_metrics', {})
    key = _font_style_cache_key(style, include_size=True)
    if key not in cache:
        layout = Layout(style)
        layout.set_text(' ')
        line, _ = layout.get_first_line()
        _, _, _, _, h, b = first_line_metrics(
            line, '', layout, resume_at=None, space_collapse=False, style=style)
        cache[key] = (h, b) if h > 0 else None
    return cache[key] or (height, baseline)


# line-height: normal. WebKit (Qt) rounds the ascent and the descent of a
# font up to whole pixels and makes the line that tall; Pango keeps the
# fractions. IPAexGothic at 8pt: 12px lines in wkhtmltoimage, 10.7px here,
# so a table without line-height came out 10 % shorter. Only the first
# font counts (a fallback font for some characters does not make the line
# taller), as in wkhtmltoimage.
_METRIC_SCALE = 1  # device pixels per CSS px (the image command's --zoom)


def _round_metrics(height, baseline):
    scale = _METRIC_SCALE
    ascent = math.ceil(baseline * scale - 1e-3) / scale
    descent = math.ceil((height - baseline) * scale - 1e-3) / scale
    return ascent + descent, ascent


class metric_scale:
    """Round font metrics to device pixels at this zoom."""

    def __init__(self, scale):
        self.scale = scale

    def __enter__(self):
        global _METRIC_SCALE
        self._old, _METRIC_SCALE = _METRIC_SCALE, self.scale
        return self

    def __exit__(self, *exc):
        global _METRIC_SCALE
        _METRIC_SCALE = self._old


def _install_rounded_strut():
    from weasyprint.css import computed_values, units
    from weasyprint.layout import inline
    from weasyprint.text import line_break
    strut = line_break.strut

    def rounded_strut(style):
        height, baseline = strut(style)
        if style['line_height'] == 'normal' and height > 0:
            return _round_metrics(height, baseline)
        return height, baseline

    for module in (line_break, computed_values, units, inline):
        module.strut = rounded_strut


def _primary_font_line_height():
    from weasyprint.layout import inline

    ns, done = _patch_module(inline, [(
        'split_text_box',
        "        line_height, _ = strut(box.style)\n"
        "        half_leading = (line_height - height) / 2\n",
        "        line_height, _ = strut(box.style)\n"
        "        if box.style['line_height'] != 'normal':\n"
        "            height, baseline = _fuwafuwapdf_primary_metrics(box.style, height, baseline)\n"
        "            box.height = height\n"
        "        else:\n"
        "            box.height = height = line_height\n"
        "            baseline = _fuwafuwapdf_baseline(box.style)\n"
        "        half_leading = (line_height - height) / 2\n")],
        {'_fuwafuwapdf_primary_metrics': _primary_metrics,
         '_fuwafuwapdf_baseline': lambda style: inline.strut(style)[1]})
    if not done:
        raise RuntimeError('unexpected WeasyPrint version')
    inline.split_text_box = ns['split_text_box']


def _real_weight(font):
    """Weight of the font file itself (OS/2 usWeightClass), cached per font."""
    weight = getattr(font, '_fuwafuwapdf_real_weight', None)
    if weight is None:
        from io import BytesIO
        from fontTools.ttLib import TTFont
        weight = 400
        try:
            ttfont = TTFont(BytesIO(font.file_content), fontNumber=font.index, lazy=True)
            if 'fvar' in ttfont and any(a.axisTag == 'wght' for a in ttfont['fvar'].axes):
                weight = 1000  # variable weight: the real thing is available
            elif 'OS/2' in ttfont:
                weight = ttfont['OS/2'].usWeightClass
        except Exception:  # noqa: BLE001 (unreadable: do not synthesize)
            weight = 1000
        font._fuwafuwapdf_real_weight = weight
    return weight


def _install_fake_bold():
    from weasyprint import draw
    from weasyprint.draw import text
    from weasyprint.pdf.stream import Stream

    draw_text = text.draw_text
    add_font = Stream.add_font
    set_font_size = Stream.set_font_size

    def patched_add_font(self, pango_font):
        font, size = add_font(self, pango_font)
        self._fuwafuwapdf_font = font
        return font, size

    def patched_set_font_size(self, font, size):
        bold = getattr(self, '_fuwafuwapdf_bold', None)
        current = getattr(self, '_fuwafuwapdf_font', None)
        if bold is not None and current is not None and current.hash == font:
            if _real_weight(current) < 600:
                color, width = bold
                self.set_color(color, stroke=True)
                self.set_line_width(width)
                self.set_text_rendering(2)  # fill, then stroke
            else:
                self.set_text_rendering(0)
        set_font_size(self, font, size)

    def patched_draw_text(stream, textbox, *args, **kwargs):
        style = textbox.style
        if style['font_weight'] < 600 or style['visibility'] != 'visible':
            return draw_text(stream, textbox, *args, **kwargs)
        # q ... Q so that the stroke settings do not leak into what follows.
        with stream.stacked():
            stream.set_line_join(1)
            stream._fuwafuwapdf_bold = (style['color'], style['font_size'] / 28)
            try:
                return draw_text(stream, textbox, *args, **kwargs)
            finally:
                stream._fuwafuwapdf_bold = None

    Stream.add_font = patched_add_font
    Stream.set_font_size = patched_set_font_size
    text.draw_text = patched_draw_text
    draw.draw_text = patched_draw_text


# Media queries with width conditions. WeasyPrint 70 only knows media types
# and drops `@media (min-width: 768px)` and `screen and (...)` rules, so
# Bootstrap's grid and its hidden-*/visible-* classes collapse in
# screenshots. wkhtmltoimage evaluates them against its window width.
# The image command uses the image width; PDFs only with --viewport-size,
# as the official wkhtmltopdf 0.12.6.1 (patched Qt) does.
_VIEWPORT = None  # (width, height or None) in CSS px while a screenshot renders


class media_viewport:
    """Evaluate width/height media features against this viewport."""

    def __init__(self, width, height=None):
        self.size = (width, height) if width else None  # None: media types only

    def __enter__(self):
        global _VIEWPORT
        self._old, _VIEWPORT = _VIEWPORT, self.size
        return self

    def __exit__(self, *exc):
        global _VIEWPORT
        _VIEWPORT = self._old


_NEVER = ('query', False, 'not-a-media-type', ())


def _media_length(tokens):
    tokens = [t for t in tokens if t.type not in ('whitespace', 'comment')]
    if len(tokens) != 1:
        return None
    token = tokens[0]
    if token.type == 'number' and token.value == 0:
        return 0
    if token.type == 'dimension':
        unit = token.lower_unit
        if unit == 'px':
            return token.value
        if unit in ('em', 'rem'):
            return token.value * 16
        if unit == 'pt':
            return token.value * 4 / 3
    return None


def _parse_media_query(tokens, original):
    if _VIEWPORT is None:
        return original(tokens)
    from weasyprint.css.tokens import remove_whitespace, split_on_comma
    tokens = remove_whitespace(tokens)
    if not tokens:
        return ['all']
    queries = []
    for part in split_on_comma(tokens):
        part = [t for t in part if t.type not in ('whitespace', 'comment')]
        negate = False
        if part and part[0].type == 'ident' and part[0].lower_value in ('not', 'only'):
            negate = part[0].lower_value == 'not'
            part = part[1:]
        media_type, features, expect_and = 'all', [], False
        if part and part[0].type == 'ident':
            media_type, part, expect_and = part[0].lower_value, part[1:], True
        valid = True
        for token in part:
            if expect_and:
                if token.type == 'ident' and token.lower_value == 'and':
                    expect_and = False
                    continue
                valid = False
                break
            if token.type != '() block':
                valid = False
                break
            content = [t for t in token.content if t.type not in ('whitespace', 'comment')]
            if not content or content[0].type != 'ident':
                valid = False
                break
            name = content[0].lower_value
            value = None
            if len(content) > 1:
                if content[1].type != 'literal' or content[1].value != ':':
                    valid = False
                    break
                value = token.content[token.content.index(content[1]) + 1:]
            features.append((name, value))
            expect_and = True
        if not valid or (features and not expect_and):
            queries.append(_NEVER)  # a malformed query is "not all"
        elif not features and not negate:
            queries.append(media_type)
        else:
            queries.append(('query', negate, media_type, tuple(features)))
    return queries


def _media_feature(name, value):
    width, height = _VIEWPORT
    for prefix, compare in (('min-', lambda a, b: a >= b), ('max-', lambda a, b: a <= b),
                            ('', lambda a, b: abs(a - b) < 1e-6)):
        if name.startswith(prefix) and name[len(prefix):] in ('width', 'height'):
            size = width if name[len(prefix):] == 'width' else height
            length = _media_length(value) if value is not None else None
            if value is None and not prefix:
                return bool(size)
            return size is not None and length is not None and compare(size, length)
    if name == 'orientation' and value is not None and height:
        idents = [t.lower_value for t in value if t.type == 'ident']
        return idents == ['landscape' if width > height else 'portrait']
    if name in ('color', 'min-color') or (name == 'max-color' and value is not None):
        return True  # a colour device
    return False  # unknown features (hover, prefers-*, resolution...) do not match


def _evaluate_media_query(query_list, device_media_type, original):
    if _VIEWPORT is None:
        return original(query_list, device_media_type)
    import tinycss2
    for query in query_list:
        if isinstance(query, str):
            query = query.strip().lower()
            if query in ('all', device_media_type):
                return True
            if '(' not in query and ' ' not in query:
                continue
            # <link media="screen and (min-width: 768px)">
            parsed = _parse_media_query(
                tinycss2.parse_component_value_list(query), lambda t: None) or []
            if any(q in ('all', device_media_type) if isinstance(q, str)
                   else _media_match(q, device_media_type) for q in parsed):
                return True
        elif _media_match(query, device_media_type):
            return True
    return False


def _media_match(query, device_media_type):
    _, negate, media_type, features = query
    result = (media_type in ('all', device_media_type) and
              all(_media_feature(name, value) for name, value in features))
    return result != negate


def _install_media_queries():
    from weasyprint.css import media_queries
    parse, evaluate = media_queries.parse_media_query, media_queries.evaluate_media_query
    media_queries.parse_media_query = lambda tokens: _parse_media_query(tokens, parse)
    media_queries.evaluate_media_query = (
        lambda query_list, device: _evaluate_media_query(query_list, device, evaluate))


# wkhtmltopdf's --zoom enlarges the content, not the paper. WeasyPrint's
# write_pdf(zoom=) scales the whole page, so the page size and margins are
# laid out divided by the zoom and come back to their size in the PDF.
_PAGE_ZOOM = 1


class page_zoom:
    """Lay pages out for write_pdf(zoom=zoom) keeping the paper size."""

    def __init__(self, zoom):
        self.zoom = zoom

    def __enter__(self):
        global _PAGE_ZOOM
        self._old, _PAGE_ZOOM = _PAGE_ZOOM, self.zoom
        return self

    def __exit__(self, *exc):
        global _PAGE_ZOOM
        _PAGE_ZOOM = self._old


def _page_zoom():
    return _PAGE_ZOOM


def _install_page_zoom():
    from weasyprint.layout import page as page_module
    ns, done = _patch_module(page_module, [(
        'page-zoom',
        '''    device_size = page.style['size']

    resolve_percentages(page, device_size)
''',
        '''    device_size = page.style['size']
    zoom = _fuwafuwapdf_page_zoom()
    if zoom != 1:
        device_size = tuple(size / zoom for size in device_size)
    resolve_percentages(page, device_size)
    if zoom != 1:
        for side in ('top', 'right', 'bottom', 'left'):
            value = getattr(page, f'margin_{side}')
            if value != 'auto':
                setattr(page, f'margin_{side}', value / zoom)
''')], {'_fuwafuwapdf_page_zoom': _page_zoom})
    if not done:
        raise RuntimeError('unexpected WeasyPrint version')
    page_module.make_page = ns['make_page']


# Letter spacing between scripts. With letter-spacing, Pango starts each
# font run (Latin after kanji, say) with an empty glyph that carries half of
# the spacing. WeasyPrint writes it as an empty string `<>` followed by the
# move in the TJ array, and PDFium (the image command's rasteriser, and
# Chrome) skips that move when a run follows another font: "12時30分" came
# out narrower than in wkhtmltopdf. The move is also in the wrong unit
# (Pango units, not thousandths of an em). Write the move alone, converted.
def _install_text_runs():
    from weasyprint.draw import text
    from weasyprint.pdf.stream import Stream
    ns, done = _patch_module(text, [(
        'empty-glyph',
        "                string += f'>{-width / font_size}<'",
        "                string += f'>{-width * 1000 * FROM_UNITS / font_size}<'")])
    if not done:
        raise RuntimeError('unexpected WeasyPrint version')
    text.draw_first_line = ns['draw_first_line']
    show_text = Stream.show_text

    def patched_show_text(self, string):
        # `<>` is an empty string of glyphs: keep only the moves around it.
        string = string.replace('<>', ' ')
        if string.strip():
            show_text(self, string)

    Stream.show_text = patched_show_text


# Spaces in the first available font, as in WebKit. Pango keeps the font of
# the previous character for a space when that font has one, so a space
# that ends a text box after kana ("さま <span> </span>(女)") came out in the
# Japanese font. With IPAGothic, whose space is half an em, the line grew
# by about 0.2 em per such space. Disabling font fallback on spaces makes
# Pango take them from the first font, like WebKit does.
_SPACES = re.compile('[  ]+')


def _install_primary_spaces():
    from weasyprint.text import line_break
    from weasyprint.text.ffi import ffi, pango
    for name, declaration in (
            ('pango_attr_fallback_new',
             'PangoAttribute * pango_attr_fallback_new (gboolean enable_fallback);'),
            ('pango_attr_list_copy',
             'PangoAttrList * pango_attr_list_copy (PangoAttrList *list);')):
        try:
            getattr(pango, name)
        except AttributeError:
            ffi.cdef(declaration)
        getattr(pango, name)  # fail now if Pango lacks it
    set_text = line_break.Layout.set_text

    def patched_set_text(self, text, justify=False):
        # Start from the attributes as they were without ours: the layout
        # is reused for other text, and our ranges would cover other
        # characters (kanji without fallback would become boxes).
        clean = getattr(self, '_fuwafuwapdf_clean_attrs', False)
        if clean is not False:
            pango.pango_layout_set_attributes(
                self.layout, ffi.NULL if clean is None else clean)
        set_text(self, text, justify)
        current = pango.pango_layout_get_attributes(self.layout)
        self._fuwafuwapdf_clean_attrs = None if current == ffi.NULL else ffi.gc(
            pango.pango_attr_list_copy(current), pango.pango_attr_list_unref)
        if ' ' not in self.text and ' ' not in self.text:
            return
        attrs = ffi.gc(pango.pango_attr_list_copy(current) if current != ffi.NULL
                       else pango.pango_attr_list_new(), pango.pango_attr_list_unref)
        for match in _SPACES.finditer(self.text):
            start = len(self.text[:match.start()].encode())
            end = start + len(match.group().encode())
            attr = pango.pango_attr_fallback_new(False)
            attr.start_index, attr.end_index = start, end
            pango.pango_attr_list_insert(attrs, attr)
        pango.pango_layout_set_attributes(self.layout, attrs)

    line_break.Layout.set_text = patched_set_text



# Two old HTML alignments WeasyPrint's default stylesheet leaves out:
# - <th> is centred, unless it inherits another alignment (from <tr align>,
#   a table's text-align...): WebKit's "center-or-inherit".
# - align="right" / "center" on a cell, row, div or p (and <center>) also
#   moves the tables inside, at any depth, whatever their margins: WebKit's
#   -webkit-right / -webkit-center. WeasyPrint only aligns the text, so in
#   <td align="right"><table>...</table></td> the table stayed on the left.
#   An element with its own CSS text-align stops it, as in WebKit.
_ALIGN_TAGS = {'td', 'th', 'tr', 'tbody', 'thead', 'tfoot', 'div', 'p'}


def _install_legacy_align():
    from weasyprint.css import StyleFor
    set_computed_styles = StyleFor.set_computed_styles

    def patched(self, element, parent, root=None, pseudo_type=None, base_url=None,
                target_collector=None):
        set_computed_styles(self, element, parent, root, pseudo_type, base_url,
                            target_collector)
        tag = getattr(element, 'tag', None)
        if pseudo_type is not None or not isinstance(tag, str):
            return
        tag = tag.rsplit('}', 1)[-1].lower()
        aligns = self.__dict__.setdefault('_fuwafuwapdf_align', {})
        cascaded = self.get_cascaded_styles().get((element, None), {})
        style = self.get_computed_styles()[element, None]
        inherited = aligns.get(parent) if parent is not None else None

        if tag == 'table' and inherited and style['float'] == 'none':
            style['margin_left'] = 'auto'
            if inherited == 'center':
                style['margin_right'] = 'auto'

        own = (element.get('align') or '').strip().lower() if tag in _ALIGN_TAGS else ''
        if tag == 'center':
            own = 'center'
        if own in ('right', 'center'):
            aligns[element] = own
        elif own or 'text_align_all' in cascaded:
            aligns[element] = None
        elif inherited:
            aligns[element] = inherited

        if tag == 'th' and 'text_align_all' not in cascaded and parent is not None:
            if self.get_computed_styles()[parent, None]['text_align_all'] == 'start':
                style['text_align_all'] = 'center'

    StyleFor.set_computed_styles = patched

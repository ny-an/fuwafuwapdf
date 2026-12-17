"""The grid/flex patches must change layout the way Chromium does."""
import pytest

weasyprint = pytest.importorskip('weasyprint')
from fuwafuwapdf.patches import apply  # noqa: E402

apply()

PAGE = ('<style>@page{size:640px 300px;margin:0} body{margin:0}</style>'
        '<div style="width:600px;%s">%s</div>')


def boxes(html):
    page = weasyprint.HTML(string=html).render().pages
    found = []

    def walk(box):
        for child in getattr(box, 'children', ()):
            if child.element_tag == 'i':
                found.append((round(child.position_x), round(child.position_y),
                              round(child.border_width())))
            walk(child)
    for p in page:
        walk(p._page_box)
    return found


def test_auto_fill_makes_columns():
    html = PAGE % ('display:grid;grid-template-columns:repeat(auto-fill,minmax(120px,1fr));gap:10px',
                   '<i style="display:block;height:20px"></i>' * 7)
    xs = {x for x, y, w in boxes(html)}
    assert len(xs) == 4  # (600 + 10) // (120 + 10) = 4 columns


def test_negative_line_spans_all_columns():
    html = PAGE % ('display:grid;grid-template-columns:repeat(3,1fr)',
                   '<i style="display:block;grid-column:1 / -1;height:20px"></i>')
    (_, _, w), = boxes(html)
    assert w == 600


def test_sized_item_is_not_stretched():
    html = PAGE % ('display:grid;grid-template-columns:1fr 1fr',
                   '<i style="display:block;width:80px;height:20px"></i>')
    (_, _, w), = boxes(html)
    assert w == 80


def test_empty_flex_items_continue_on_next_page():
    html = PAGE % ('display:flex;flex-wrap:wrap;gap:10px',
                   '<i style="display:block;width:190px;height:60px"></i>' * 24)
    assert len(boxes(html)) == 24


@pytest.mark.parametrize('columns, count', [
    ('repeat(2, 100px) repeat(auto-fill, 100px)', 5),
    ('repeat(auto-fill, minmax(140px, 100px))', 4),
])
def test_auto_fill_respects_fixed_repeats_and_minimums(columns, count):
    html = PAGE % (f'display:grid;gap:10px;grid-template-columns:{columns}',
                   '<i style="display:block;height:10px"></i>' * 8)
    items = boxes(html)
    assert len({x for x, y, w in items}) == count
    assert max(x + w for x, y, w in items) <= 600

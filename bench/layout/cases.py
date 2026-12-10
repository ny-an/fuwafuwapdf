"""Grid / Flexbox layout cases. Boxes only (no text), so any pixel difference
against Chromium means a layout difference, not font rendering.

    python bench/layout/cases.py OUTDIR
"""
import sys
from pathlib import Path

COLORS = ['#e63946', '#2a9d8f', '#e9c46a', '#264653', '#f4a261', '#8ab17d', '#6d597a', '#457b9d']


def items(n, style=lambda i: '', inner=lambda i: ''):
    return ''.join(f'<div style="background:{COLORS[i % 8]};{style(i)}">{inner(i)}</div>' for i in range(n))


def box(w, h):
    return f'<div style="width:{w}px;height:{h}px"></div>'


H = lambda n: (lambda i: f'min-height:{n}px')
CASES = {
    # ---- Grid
    'grid-fr': ('grid-template-columns:1fr 2fr;gap:10px', items(4, H(40))),
    'grid-repeat': ('grid-template-columns:repeat(3,1fr);gap:10px', items(6, H(40))),
    'grid-areas': ("grid-template-areas:'a a' 'b c';grid-template-columns:150px 1fr;gap:8px",
                   items(3, lambda i: f'grid-area:{"abc"[i]};min-height:50px')),
    'grid-auto-fill': ('grid-template-columns:repeat(auto-fill,minmax(120px,1fr));gap:10px', items(7, H(40))),
    'grid-auto-fit': ('grid-template-columns:repeat(auto-fit,minmax(120px,1fr));gap:10px', items(3, H(40))),
    'grid-auto-fill-px': ('grid-template-columns:repeat(auto-fill,100px);gap:10px', items(7, H(40))),
    'grid-auto-fill-fixed': ('grid-template-columns:150px repeat(auto-fill,100px);gap:10px', items(9, H(40))),
    'grid-auto-fill-pct': ('grid-template-columns:repeat(auto-fill,25%)', items(6, H(40))),
    'grid-auto-fit-span': ('grid-template-columns:repeat(auto-fit,minmax(100px,1fr));gap:10px',
                           items(3, lambda i: 'grid-column:span 2;min-height:40px' if i == 0 else 'min-height:40px')),
    'grid-item-maxheight': ('grid-template-columns:1fr 1fr;grid-template-rows:120px',
                            items(2, lambda i: 'max-height:60px' if i == 0 else '')),
    'grid-span': ('grid-template-columns:repeat(4,1fr);gap:8px',
                  items(5, lambda i: 'grid-column:span 2;min-height:40px' if i in (0, 3) else 'min-height:40px')),
    'grid-row-span': ('grid-template-columns:repeat(3,1fr);grid-auto-rows:40px;gap:8px',
                      items(5, lambda i: 'grid-row:span 2' if i == 0 else '')),
    'grid-negative-line': ('grid-template-columns:repeat(3,1fr);gap:8px',
                           items(4, lambda i: 'grid-column:1 / -1;min-height:30px' if i == 0 else 'min-height:30px')),
    'grid-flow-column': ('grid-template-rows:repeat(2,40px);grid-auto-flow:column;grid-auto-columns:100px;gap:8px',
                         items(5)),
    'grid-dense': ('grid-template-columns:repeat(4,1fr);grid-auto-flow:dense;grid-auto-rows:40px;gap:6px',
                   items(6, lambda i: 'grid-column:span 3' if i == 1 else '')),
    'grid-auto-rows-content': ('grid-template-columns:1fr 1fr;gap:8px',
                               items(4, inner=lambda i: box(50, [30, 80, 50, 20][i]))),
    'grid-minmax-auto': ('grid-template-columns:minmax(100px,auto) 1fr;gap:8px',
                         items(2, inner=lambda i: box([180, 50][i], 40))),
    'grid-content-tracks': ('grid-template-columns:min-content max-content 1fr;gap:8px',
                            items(3, inner=lambda i: box([60, 140, 30][i], 40))),
    'grid-fit-content': ('grid-template-columns:fit-content(150px) 1fr;gap:8px',
                         items(2, inner=lambda i: box([300, 40][i], 40))),
    'grid-justify-items': ('grid-template-columns:repeat(3,1fr);justify-items:center;align-items:end;grid-auto-rows:80px;gap:8px',
                           items(3, inner=lambda i: box(60, 30 + 10 * i))),
    'grid-item-margin-auto': ('grid-template-columns:1fr 1fr;grid-auto-rows:80px;gap:8px',
                              items(2, lambda i: 'width:80px;height:40px;margin:auto')),
    'grid-item-maxwidth': ('grid-template-columns:1fr 1fr;gap:8px',
                           items(2, lambda i: 'max-width:120px;min-height:40px')),
    'grid-nested': ('grid-template-columns:1fr 2fr;gap:8px',
                    f'<div style="background:{COLORS[0]};min-height:60px"></div>'
                    f'<div style="display:grid;grid-template-columns:1fr 1fr;gap:4px">{items(4, H(28))}</div>'),
    'inline-grid': None,  # special-cased below
    # ---- Flexbox
    'flex-space-between': ('display:flex;justify-content:space-between', items(3, lambda i: 'width:100px;height:40px')),
    'flex-space-evenly': ('display:flex;justify-content:space-evenly', items(3, lambda i: 'width:100px;height:40px')),
    'flex-grow': ('display:flex;gap:10px', items(3, lambda i: f'flex-grow:{i + 1};height:40px')),
    'flex-basis-shrink': ('display:flex', items(3, lambda i: f'flex:0 {i + 1} 300px;height:40px')),
    'flex-wrap-gap': ('display:flex;flex-wrap:wrap;gap:10px 20px', items(7, lambda i: 'width:150px;height:30px')),
    'flex-column-center': ('display:flex;flex-direction:column;justify-content:center;align-items:center;height:200px;gap:6px',
                           items(3, lambda i: f'width:{80 + 40 * i}px;height:30px')),
    'flex-stretch': ('display:flex;gap:8px', items(3, inner=lambda i: box(60, [30, 90, 50][i]))),
    'flex-align-self': ('display:flex;align-items:flex-start;height:120px;gap:8px',
                        items(3, lambda i: f'width:80px;height:40px;align-self:{["flex-start", "center", "flex-end"][i]}')),
    'flex-order': ('display:flex;gap:8px', items(3, lambda i: f'width:80px;height:40px;order:{[3, 1, 2][i]}')),
    'flex-margin-auto': ('display:flex;gap:8px', items(3, lambda i: 'width:80px;height:40px' + (';margin-left:auto' if i == 2 else ''))),
    'flex-row-reverse': ('display:flex;flex-direction:row-reverse;gap:8px', items(3, lambda i: 'width:80px;height:40px')),
    'flex-align-content': ('display:flex;flex-wrap:wrap;align-content:space-between;height:200px;gap:8px',
                           items(6, lambda i: 'width:180px;height:40px')),
    'flex-column-wrap': ('display:flex;flex-direction:column;flex-wrap:wrap;height:130px;gap:8px',
                         items(6, lambda i: 'width:120px;height:35px')),
    'flex-percent': ('display:flex', items(3, lambda i: f'width:{[20, 30, 50][i]}%;height:40px')),
    'flex-equal-cols': ('display:flex;gap:8px', items(3, lambda i: 'flex:1 1 0;min-width:0', inner=lambda i: box([20, 200, 60][i], 40))),
    'flex-nested': ('display:flex;gap:8px',
                    f'<div style="flex:1;display:flex;flex-direction:column;gap:4px">{items(3, H(25))}</div>'
                    f'<div style="flex:2;background:{COLORS[5]};min-height:60px"></div>'),
    'flex-content-size': ('display:flex;gap:8px', items(3, inner=lambda i: box([50, 120, 80][i], 40))),
    # ---- With text (same font in both engines; small differences are glyph rasterizing)
    'flex-text-columns': ('display:flex;gap:16px;font:14px/1.5 IPAexGothic',
                          items(2, lambda i: 'flex:1;color:#fff;padding:6px',
                                inner=lambda i: 'あいうえおかきくけこ' * (3 + 4 * i))),
    'flex-baseline': ('display:flex;align-items:baseline;gap:10px;font-family:IPAexGothic',
                      items(3, lambda i: f'font-size:{12 + 10 * i}px;padding:{4 * i}px;color:#fff',
                            inner=lambda i: '帳票')),
    'flex-text-shrink': ('display:flex;gap:8px;font:14px/1.4 IPAexGothic',
                         items(3, lambda i: 'color:#fff;padding:4px',
                               inner=lambda i: ['短い', 'すこし長めの説明文がここに入ります' * 2, '中くらいの文'][i])),
    'grid-text-cells': ('grid-template-columns:120px 1fr 80px;gap:6px;font:13px/1.5 IPAexGothic',
                        items(6, lambda i: 'color:#fff;padding:4px',
                              inner=lambda i: ['品目', '説明', '金額', 'りんご', '青森県産のりんご。' * 4, '1,200'][i])),
    'flex-page-break': ('display:flex;flex-wrap:wrap;gap:10px',
                        items(24, lambda i: 'width:190px;height:60px')),
    'grid-page-break': ('grid-template-columns:repeat(3,1fr);gap:10px',
                        items(24, lambda i: 'height:60px')),
}

PAGE = ('<!DOCTYPE html><html><head><meta charset="utf-8"><style>'
        '@page{size:640px 300px;margin:0} html,body{margin:0} body{padding:20px}'
        '.c{width:600px;outline:none}</style></head><body>%s</body></html>')


def main(out):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    for name, spec in CASES.items():
        if spec is None:
            body = ('<div style="display:inline-grid;grid-template-columns:80px 80px;gap:6px">'
                    + items(4, H(30)) + '</div>'
                    + f'<div style="display:inline-block;width:100px;height:66px;background:{COLORS[7]};margin-left:10px"></div>')
        else:
            style, children = spec
            if 'display:' not in style:
                style = 'display:grid;' + style
            body = f'<div class="c" style="{style}">{children}</div>'
        (out / f'{name}.html').write_text(PAGE % body)
    print(len(CASES), 'cases')


if __name__ == '__main__':
    main(sys.argv[1])

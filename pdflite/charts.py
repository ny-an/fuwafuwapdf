"""Server-side chart rendering: ECharts option JSON -> inline SVG.

Charts are declared in the HTML as

    <script type="application/x-echarts" data-width="600" data-height="300">
      { ...ECharts option as JSON... }
    </script>

All charts of a document are rendered by ONE short-lived Node process, which
exits before WeasyPrint is imported, so the two never sit in memory together.
"""

import html
import json
import os
import re
import subprocess
from pathlib import Path

CHART_RE = re.compile(
    r'<script\b(?P<attrs>[^>]*\btype\s*=\s*["\']application/x-echarts["\'][^>]*)>'
    r'(?P<body>.*?)</script\s*>',
    re.IGNORECASE | re.DOTALL,
)
ATTR_RE = re.compile(r'([\w-]+)\s*=\s*(?:"([^"]*)"|\'([^\']*)\'|([^\s>]+))')

RENDER_JS = Path(__file__).parent / 'js' / 'render.mjs'
DEFAULT_FONT = os.environ.get(
    'PDFLITE_CHART_FONT', '"Noto Sans CJK JP", "Noto Sans JP", sans-serif')


class ChartError(RuntimeError):
    pass


def _attrs(text):
    out = {}
    for m in ATTR_RE.finditer(text):
        out[m.group(1).lower()] = html.unescape(
            next(g for g in m.groups()[1:] if g is not None))
    return out


def _px(value, default):
    if value is None:
        return default
    return int(float(str(value).strip().removesuffix('px')))


def has_charts(source):
    return CHART_RE.search(source) is not None


def render_charts(source, font_family=None, node=None):
    """Replace every chart <script> in `source` by its SVG. Returns new HTML."""
    matches = list(CHART_RE.finditer(source))
    if not matches:
        return source

    charts = []
    for i, m in enumerate(matches):
        a = _attrs(m.group('attrs'))
        try:
            option = json.loads(m.group('body'))
        except json.JSONDecodeError as e:
            raise ChartError(f'chart #{i + 1}: option is not valid JSON ({e})') from e
        charts.append({
            'option': option,
            'width': _px(a.get('data-width'), 600),
            'height': _px(a.get('data-height'), 400),
            'cls': a.get('class', ''),
            'id': a.get('id'),
        })

    request = json.dumps({
        'fontFamily': font_family or DEFAULT_FONT,
        'charts': [{k: c[k] for k in ('option', 'width', 'height')} for c in charts],
    })
    env = dict(os.environ)
    if os.environ.get('PDFLITE_NODE_PATH'):
        env['NODE_PATH'] = os.environ['PDFLITE_NODE_PATH']
    node = node or os.environ.get('PDFLITE_NODE', 'node')
    # --lite-mode / small semi-space: chart rendering is tiny and short-lived,
    # so trade JIT speed for ~10-20 MB less peak memory.
    cmd = [node, '--lite-mode', '--max-semi-space-size=1', str(RENDER_JS)]
    try:
        proc = subprocess.run(cmd, input=request.encode(), capture_output=True,
                              env=env, timeout=120)
    except FileNotFoundError as e:
        raise ChartError(f'Node.js not found ({node}); set PDFLITE_NODE') from e
    if proc.returncode != 0:
        raise ChartError('chart rendering failed:\n' + proc.stderr.decode(errors='replace'))
    svgs = json.loads(proc.stdout)

    parts, pos = [], 0
    for m, c, svg in zip(matches, charts, svgs):
        parts.append(source[pos:m.start()])
        id_attr = f' id="{html.escape(c["id"])}"' if c['id'] else ''
        cls = html.escape(('pdflite-chart ' + c['cls']).strip())
        # The SVG's own width/height keep its size; the wrapper takes classes/id.
        parts.append(f'<div class="{cls}"{id_attr}>{svg}</div>')
        pos = m.end()
    parts.append(source[pos:])
    return ''.join(parts)

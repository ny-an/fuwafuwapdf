// Render ECharts options to SVG strings (server-side, no DOM).
// stdin : {"fontFamily": "...", "charts": [{"option": {...}, "width": 600, "height": 400}, ...]}
// stdout: ["<svg ...>", ...]
import { createRequire } from 'node:module';
const echarts = createRequire(import.meta.url)('echarts');

const chunks = [];
for await (const c of process.stdin) chunks.push(c);
const req = JSON.parse(Buffer.concat(chunks).toString('utf8'));
// ECharts writes the font list into style="..." without escaping, so double
// quotes would end the attribute early: use single quotes.
const font = (req.fontFamily || 'sans-serif').replace(/"/g, "'");

const out = [];
for (const c of req.charts) {
  const chart = echarts.init(null, null, {
    renderer: 'svg', ssr: true, width: c.width || 600, height: c.height || 400,
  });
  // Animation is always off: a half-drawn first frame would be rendered.
  const option = { textStyle: { fontFamily: font }, ...c.option, animation: false };
  if (option.textStyle && !option.textStyle.fontFamily) option.textStyle.fontFamily = font;
  chart.setOption(option);
  out.push(fixPaintOrder(chart.renderToSVGString()));
  chart.dispose();
}
process.stdout.write(JSON.stringify(out));

// WeasyPrint ignores `paint-order`, so a white text outline (label halo) is
// painted over the glyphs and hides them. Split such <text> into two copies:
// first the outline only, then the fill only.
function fixPaintOrder(svg) {
  return svg.replace(/<text([^>]*?) paint-order="stroke"([^>]*)>([\s\S]*?)<\/text>/g,
    (m, a, b, body) => {
      const attrs = a + b;
      const strokeOnly = attrs.replace(/ fill="[^"]*"/, '') + ' fill="none"';
      const fillOnly = attrs.replace(/ stroke(-[a-z]+)?="[^"]*"/g, '');
      return `<text${strokeOnly}>${body}</text><text${fillOnly}>${body}</text>`;
    });
}

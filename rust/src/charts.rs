//! Server-side chart rendering: ECharts option JSON -> inline SVG.
//!
//! Charts are declared in the HTML as
//!
//! ```html
//! <script type="application/x-echarts" data-width="600" data-height="300">
//!   { ...ECharts option as JSON... }
//! </script>
//! ```
//!
//! ECharts runs in QuickJS inside this binary (no Node.js): the same
//! `echarts.min.js` as the Python version's Node renderer, with the same
//! server-side SVG renderer, so the charts come out the same.

use regex_lite::Regex;
use rquickjs::{Context, Function, Runtime};

/// ECharts 6.1.0 (Apache-2.0); see assets/echarts/LICENSE and NOTICE.
const ECHARTS: &str = include_str!("../assets/echarts/echarts.min.js");

/// What ECharts expects of its host: timers, which never fire here (with
/// animation off, nothing a timer would do changes the rendered SVG; Node's
/// process exits before they run, too).
const PRELUDE: &str = r#"
globalThis.setTimeout = function () { return 0; };
globalThis.clearTimeout = function () {};
globalThis.setInterval = function () { return 0; };
globalThis.clearInterval = function () {};
"#;

const RENDER: &str = r#"
globalThis.__fuwafuwapdf_render = function (text, width, height, font) {
  var option;
  try {
    option = JSON.parse(text);
  } catch (e) {
    throw new Error('option is not valid JSON (' + e.message + ')');
  }
  var chart = echarts.init(null, null, { renderer: 'svg', ssr: true, width: width, height: height });
  // Animation is always off: a half-drawn first frame would be rendered.
  var base = { textStyle: { fontFamily: font } };
  for (var k in option) base[k] = option[k];
  base.animation = false;
  if (base.textStyle && !base.textStyle.fontFamily) base.textStyle.fontFamily = font;
  chart.setOption(base);
  var svg = chart.renderToSVGString();
  chart.dispose();
  return svg;
};
"#;

const MAX_SIZE: u32 = 20000; // px, per chart side
const MAX_REQUEST: usize = 32 << 20; // bytes of chart JSON per document
const MEMORY_LIMIT: usize = 512 << 20;

fn chart_re() -> Regex {
    Regex::new(
        r#"(?is)<script(\s(?:[^>]*\s)?type\s*=\s*["']application/x-echarts["'][^>]*)>(.*?)</script\s*>"#,
    )
    .unwrap()
}

pub fn has_charts(source: &str) -> bool {
    chart_re().is_match(source)
}

fn attrs(text: &str) -> Vec<(String, String)> {
    let re = Regex::new(r#"([\w-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#).unwrap();
    re.captures_iter(text)
        .map(|c| {
            let v = c.get(2).or(c.get(3)).or(c.get(4)).map_or("", |m| m.as_str());
            (c[1].to_ascii_lowercase(), unescape(v))
        })
        .collect()
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

fn px(value: Option<&str>, default: u32) -> Result<u32, String> {
    let Some(v) = value else { return Ok(default) };
    let t = v.trim();
    let n: f64 = t
        .strip_suffix("px")
        .unwrap_or(t)
        .trim()
        .parse()
        .map_err(|_| format!("chart size must be a number of pixels, not \"{v}\""))?;
    let n = n.trunc();
    if !(n > 0.0 && n <= MAX_SIZE as f64) {
        return Err(format!("chart size {n} is outside 1..{MAX_SIZE} px"));
    }
    Ok(n as u32)
}

/// Replace every chart `<script>` in `source` by its SVG.
pub fn render_charts(source: &str, font_family: &str) -> Result<String, String> {
    let re = chart_re();
    let matches: Vec<_> = re.captures_iter(source).collect();
    if matches.is_empty() {
        return Ok(source.to_owned());
    }
    let total: usize = matches.iter().map(|m| m[2].len()).sum();
    if total > MAX_REQUEST {
        return Err(format!("chart data is larger than {} MB", MAX_REQUEST >> 20));
    }
    // ECharts writes the font list into style="..." without escaping, so
    // double quotes would end the attribute early: use single quotes.
    let font = font_family.replace('"', "'");

    let rt = Runtime::new().map_err(|e| format!("chart renderer: {e}"))?;
    rt.set_memory_limit(MEMORY_LIMIT);
    let ctx = Context::full(&rt).map_err(|e| format!("chart renderer: {e}"))?;
    let svgs: Vec<String> = ctx.with(|ctx| -> Result<Vec<String>, String> {
        let js_err = |ctx: &rquickjs::Ctx<'_>, e: rquickjs::Error| -> String {
            if e.is_exception() {
                let ex = ctx.catch();
                ex.as_exception()
                    .and_then(|x| x.message())
                    .unwrap_or_else(|| format!("{ex:?}"))
            } else {
                e.to_string()
            }
        };
        ctx.eval::<(), _>(PRELUDE).map_err(|e| js_err(&ctx, e))?;
        ctx.eval::<(), _>(ECHARTS).map_err(|e| format!("loading ECharts: {}", js_err(&ctx, e)))?;
        ctx.eval::<(), _>(RENDER).map_err(|e| js_err(&ctx, e))?;
        let render: Function = ctx
            .globals()
            .get("__fuwafuwapdf_render")
            .map_err(|e| js_err(&ctx, e))?;
        let mut out = Vec::new();
        for (i, m) in matches.iter().enumerate() {
            let a = attrs(&m[1]);
            let get = |k: &str| a.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
            let width = px(get("data-width"), 600).map_err(|e| format!("chart #{}: {e}", i + 1))?;
            let height = px(get("data-height"), 400).map_err(|e| format!("chart #{}: {e}", i + 1))?;
            let svg: String = render
                .call((m[2].to_owned(), width, height, font.clone()))
                .map_err(|e| format!("chart #{}: {}", i + 1, js_err(&ctx, e)))?;
            out.push(svg);
        }
        Ok(out)
    })?;

    let mut html = String::with_capacity(source.len());
    let mut pos = 0;
    for (m, svg) in matches.iter().zip(svgs) {
        let whole = m.get(0).unwrap();
        html.push_str(&source[pos..whole.start()]);
        let a = attrs(&m[1]);
        let get = |k: &str| a.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let id = get("id").map(|v| format!(" id=\"{}\"", escape(v))).unwrap_or_default();
        let cls = escape(format!("fuwafuwapdf-chart {}", get("class").unwrap_or("")).trim());
        // The SVG's own width/height keep its size; the wrapper takes classes/id.
        html.push_str(&format!("<div class=\"{cls}\"{id}>{svg}</div>"));
        pos = whole.end();
    }
    html.push_str(&source[pos..]);
    Ok(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_chart_becomes_svg() {
        let src = r#"<p>x</p><script type="application/x-echarts" data-width="300" data-height="200" class="c" id="k">
            {"xAxis":{"type":"category","data":["A","B"]},"yAxis":{},"series":[{"type":"bar","data":[1,2]}]}
        </script><p>y</p>"#;
        let out = render_charts(src, "sans-serif").unwrap();
        assert!(out.starts_with("<p>x</p><div class=\"fuwafuwapdf-chart c\" id=\"k\"><svg"), "{out}");
        assert!(out.contains("width=\"300\"") && out.ends_with("</div><p>y</p>"));
    }

    #[test]
    fn bad_json_names_the_chart() {
        let src = r#"<script type="application/x-echarts">{nope</script>"#;
        let err = render_charts(src, "sans-serif").unwrap_err();
        assert!(err.starts_with("chart #1: option is not valid JSON"), "{err}");
    }
}

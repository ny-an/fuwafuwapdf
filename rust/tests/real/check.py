"""Pass or fail each case against the official wkhtmltopdf, by its text.

    python check.py OUT [--strict]

For every case in cases.tsv with OUT/<case>-wk.pdf and -rs.pdf, the
characters of both PDFs (white space left out) are matched in reading
order, and each matched pair is compared: on the same page, and how far
apart on it (the distance between the centres of the two glyph boxes).

    PASS   same page count, every matched character on the same page, and
           95% of them within LIMIT_MM of where wkhtmltopdf puts them
    SHIFT  same pages, but text moves further: a line breaks elsewhere, a
           block sits lower...
    FAIL   another page count, characters on another page, or more than
           MISSING of wkhtmltopdf's text not found

Cases that wkhtmltopdf itself cannot render as written are listed in KNOWN
with the reason: their result is shown, but does not count. With --strict
the exit status is 1 if any other case is not PASS.
"""
import csv
import difflib
import os
import statistics
import sys
import unicodedata

import pypdfium2

LIMIT_MM = 2.0
MISSING = 0.02
PT_MM = 25.4 / 72

# What the official engine does not do, so that the two cannot match.
KNOWN = {
    'r06-report-charts': 'wkhtmltopdf (WebKit 2012) has no display:flex, and '
                         'its own JavaScript draws no ECharts chart',
    'r09-ringi-flex': 'wkhtmltopdf has no display:flex (the 費用 row)',
}


def chars(path):
    """[(char, page, x_mm, y_mm)] of a PDF, white space left out."""
    out = []
    doc = pypdfium2.PdfDocument(path)
    for page_no in range(len(doc)):
        page = doc[page_no]
        text = page.get_textpage()
        for i in range(text.count_chars()):
            # wkhtmltopdf maps some kanji to their Kangxi radical look-alikes
            # (U+2F00...), which NFKC folds back.
            c = unicodedata.normalize('NFKC', text.get_text_range(i, 1))
            if not c or c.isspace():
                continue
            left, bottom, right, top = text.get_charbox(i)
            out.append((c, page_no, (left + right) / 2 * PT_MM, (bottom + top) / 2 * PT_MM))
    return reading_order(out), len(doc)


def reading_order(chars):
    """The characters line by line from the top, each line from the left.

    The order of the text in the PDF follows the engine's painting, which
    differs between the two (floats, table cells, positioned boxes)."""
    lines = []
    for ch in sorted(chars, key=lambda c: (c[1], -c[3])):
        if lines and lines[-1][0][1] == ch[1] and abs(lines[-1][0][3] - ch[3]) <= 1.5:
            lines[-1].append(ch)
        else:
            lines.append([ch])
    return [ch for line in lines for ch in sorted(line, key=lambda c: c[2])]


def check(case, out):
    wk, wk_pages = chars(os.path.join(out, f'{case}-wk.pdf'))
    rs, rs_pages = chars(os.path.join(out, f'{case}-rs.pdf'))
    matcher = difflib.SequenceMatcher(None, [c[0] for c in wk], [c[0] for c in rs], autojunk=False)
    blocks = matcher.get_matching_blocks()
    pairs = [(wk[a + k], rs[b + k]) for a, b, n in blocks for k in range(n)]
    # Text that the reading order puts elsewhere (a cell centred over two
    # rows falls in one line or the other) matches the nearest same character
    # left over on the same page.
    used_wk = {a + k for a, _, n in blocks for k in range(n)}
    used_rs = {b + k for _, b, n in blocks for k in range(n)}
    left = [r for j, r in enumerate(rs) if j not in used_rs]
    for i, w in enumerate(wk):
        if i in used_wk:
            continue
        near = [(((w[2] - r[2]) ** 2 + (w[3] - r[3]) ** 2) ** 0.5, j)
                for j, r in enumerate(left) if r[0] == w[0] and r[1] == w[1]]
        if near:
            d, j = min(near)
            if d <= 10:
                pairs.append((w, left.pop(j)))
    missing = 1 - len(pairs) / max(len(wk), 1)
    other_page = sum(1 for w, r in pairs if w[1] != r[1])
    dist = sorted(((w[2] - r[2]) ** 2 + (w[3] - r[3]) ** 2) ** 0.5 for w, r in pairs if w[1] == r[1])
    p95 = dist[int(len(dist) * 0.95)] if dist else 0.0
    median = statistics.median(dist) if dist else 0.0
    if wk_pages != rs_pages or other_page or missing > MISSING:
        verdict = 'FAIL'
    elif p95 > LIMIT_MM:
        verdict = 'SHIFT'
    else:
        verdict = 'PASS'
    # The first character that moves more than the limit, to look at.
    first = next(((w, r) for w, r in pairs
                  if w[1] != r[1] or ((w[2] - r[2]) ** 2 + (w[3] - r[3]) ** 2) ** 0.5 > LIMIT_MM), None)
    return {
        'verdict': verdict, 'pages': f'{wk_pages}/{rs_pages}', 'chars': len(wk),
        'missing': missing, 'other_page': other_page, 'median': median, 'p95': p95,
        'first': first,
    }


def main():
    out = sys.argv[1]
    strict = '--strict' in sys.argv[2:]
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, 'cases.tsv'), encoding='utf-8') as f:
        cases = [row[0] for row in csv.reader(f, delimiter='\t') if row]
    print(f'{"case":24s} verdict pages  chars missing  median   p95  first moved character (wk -> rs, mm)')
    bad = []
    for case in cases:
        if not os.path.exists(os.path.join(out, f'{case}-wk.pdf')):
            continue
        r = check(case, out)
        first = ''
        if r['first']:
            w, s = r['first']
            first = f'{w[0]!r} p{w[1] + 1} ({w[2]:.0f},{w[3]:.0f}) -> p{s[1] + 1} ({s[2]:.0f},{s[3]:.0f})'
        print(f'{case:24s} {r["verdict"]:7s} {r["pages"]:5s} {r["chars"]:6d} {r["missing"]:6.1%} '
              f'{r["median"]:6.2f} {r["p95"]:6.2f}  {first}')
        if case in KNOWN:
            print(f'{"":24s} (known: {KNOWN[case]})')
        elif r['verdict'] != 'PASS':
            bad.append(case)
    if strict and bad:
        sys.exit(1)


main()

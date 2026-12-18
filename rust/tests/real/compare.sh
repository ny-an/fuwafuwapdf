#!/bin/sh
# Compare fuwafuwapdf (Rust) with the official wkhtmltopdf 0.12.6.1 on the
# real-world cases of this folder. Run inside the comparison image:
#
#   docker run --rm -v <repo>:/code -v <out>:/out -e WK=<wkhtmltopdf> \
#     -e RS=<fuwafuwapdf binary> <image> sh /code/rust/tests/real/compare.sh
#
# Writes /out/<case>-wk.pdf, -rs.pdf, -py.pdf (Python version, if PY is set)
# /out/report.txt with one score per page (compare.py) and /out/check.txt
# with a verdict per case (check.py: PASS, SHIFT or FAIL).
set -u
cd /code/rust/tests/real
OUT=${OUT:-/out}
mkdir -p "$OUT"
python3 make.py 2>/dev/null || /venv/bin/python3 make.py
# r06: the monthly report with charts (ECharts drawn by wkhtmltopdf's own JS
# engine for the official version, server-side for fuwafuwapdf).
/venv/bin/python3 /code/bench/make_report.py 60 fuwafuwapdf > r06-report-charts.html
/venv/bin/python3 /code/bench/make_report.py 60 browser /code/fuwafuwapdf/js/node_modules/echarts/dist/echarts.min.js > "$OUT/r06-browser.html"
printf 'r06-report-charts\t--page-size A4 --margin-top 12mm --margin-bottom 12mm --javascript-delay 1000\n' >> cases.tsv

while IFS="$(printf '\t')" read -r name opts; do
  src=$name.html
  wksrc=$src
  [ "$name" = r06-report-charts ] && wksrc=$OUT/r06-browser.html
  eval "set -- $opts"
  /usr/bin/time -f "$name wk %es %MKB" "$WK" -q --enable-local-file-access "$@" "$wksrc" "$OUT/$name-wk.pdf" 2>>"$OUT/time.txt" >/dev/null
  /usr/bin/time -f "$name rs %es %MKB" "$RS" -q --enable-local-file-access "$@" "$src" "$OUT/$name-rs.pdf" 2>>"$OUT/time.txt"
  if [ -n "${PY:-}" ]; then
    PYTHONPATH=/code /usr/bin/time -f "$name py %es %MKB" /venv/bin/python3 -m fuwafuwapdf.cli -q "$@" "$src" "$OUT/$name-py.pdf" 2>>"$OUT/time.txt"
  fi
done < cases.tsv
/venv/bin/python3 compare.py "$OUT" > "$OUT/report.txt"
cat "$OUT/report.txt"
echo
# Pass or fail by the text: page count, and where each character lands.
/venv/bin/python3 check.py "$OUT" | tee "$OUT/check.txt"

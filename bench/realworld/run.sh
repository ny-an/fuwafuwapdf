# Business-document templates (14) and chart types (16), compared with Chromium
# (inside the bench image). Templates use the old ways of laying out forms:
# nested tables, float, absolute positioning, form controls, long tables.
python3 /app/bench/realworld/templates.py /out/rw/tpl > /dev/null
python3 /app/bench/realworld/charts.py /out/rw/charts > /dev/null
for d in tpl charts; do
  python3 /app/bench/layout/compare.py /out/rw/$d /out/rw/$d-cmp > /dev/null
  echo "== $d"
  python3 - "$d" <<'PY'
import json, sys
d = json.load(open(f'/out/rw/{sys.argv[1]}-cmp/scores.json'))
for k, v in sorted(d.items(), key=lambda x: -x[1]):
    print(f'{v:.4f} {k}')
PY
done

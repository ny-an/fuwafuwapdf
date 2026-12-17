# Generate the layout cases and compare fuwafuwapdf with Chromium (inside the bench image).
python3 /app/bench/layout/cases.py /out/lc > /dev/null
python3 /app/bench/layout/compare.py /out/lc /out/lcmp "$@" > /dev/null
python3 - <<'EOF'
import json
d = json.load(open('/out/lcmp/scores.json'))
for k, v in sorted(d.items(), key=lambda x: -x[1]):
    print(f'{v:.4f} {k}')
EOF

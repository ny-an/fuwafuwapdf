# Run the layout comparison without and with the patches; writes bench/layout-scores.json.
# Usage (from the repo root): sh bench/layout/before_after.sh
set -e
IMG=fuwafuwapdf-bench
docker run --rm --env FUWAFUWAPDF_NO_PATCHES=1 --volume "$PWD/out:/out" "$IMG" sh /app/bench/layout/run.sh > /dev/null
cp out/lcmp/scores.json out/scores-before.json
docker run --rm --volume "$PWD/out:/out" "$IMG" sh /app/bench/layout/run.sh > /dev/null
cp out/lcmp/scores.json out/scores-after.json
python3 - <<'EOF'
import json
b = json.load(open('out/scores-before.json'))
a = json.load(open('out/scores-after.json'))
json.dump({'before': b, 'after': a}, open('bench/layout-scores.json', 'w'), indent=1, sort_keys=True)
print(len(a), 'cases; match before', sum(v < 0.03 for v in b.values()), 'after', sum(v < 0.03 for v in a.values()))
print('mismatch before:', sorted(k for k, v in b.items() if v >= 0.03))
print('mismatch after:', sorted(k for k, v in a.items() if v >= 0.03))
EOF

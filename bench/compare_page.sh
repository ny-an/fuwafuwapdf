# Render every comparison case and build docs/compare.html with its images.
# Usage (from the repo root, after building the fuwafuwapdf-bench image):
#   PYTHON=.venv/bin/python sh bench/compare_page.sh   (needs pypdfium2: pip install ".[image]")
set -e
IMG=fuwafuwapdf-bench
mkdir -p out/compare/before out/compare/after out/compare/rw
docker run --rm --env FUWAFUWAPDF_NO_PATCHES=1 --volume "$PWD/out/compare/before:/out" "$IMG" sh /app/bench/layout/run.sh > /dev/null
docker run --rm --volume "$PWD/out/compare/after:/out" "$IMG" sh /app/bench/layout/run.sh > /dev/null
docker run --rm --volume "$PWD/out/compare/rw:/out" "$IMG" sh /app/bench/realworld/run.sh > /dev/null
"${PYTHON:-python3}" docs/build_compare.py out/compare > docs/compare.html

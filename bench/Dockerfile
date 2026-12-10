# Benchmark image: pdflite, wkhtmltopdf and headless Chromium (puppeteer) side by side.
FROM node:24-bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
      python3 python3-venv libpango-1.0-0 libpangoft2-1.0-0 libharfbuzz-subset0 \
      fonts-noto-cjk fonts-ipaexfont-gothic wkhtmltopdf chromium poppler-utils procps ca-certificates \
    && apt-get clean
WORKDIR /app
COPY pyproject.toml README.md ./
COPY pdflite/__init__.py pdflite/__main__.py pdflite/cli.py pdflite/charts.py pdflite/patches.py pdflite/image.py pdflite/fetch.py ./pdflite/
COPY pdflite/js/render.mjs pdflite/js/package.json pdflite/js/package-lock.json ./pdflite/js/
RUN python3 -m venv /venv && /venv/bin/pip install --no-cache-dir psutil ".[image]" \
    && cd /venv/lib/python3*/site-packages/pdflite/js && npm ci --omit=dev --no-audit --no-fund
COPY examples ./examples
COPY bench/*.py bench/*.mjs ./bench/
COPY bench/features ./bench/features
COPY bench/layout ./bench/layout
COPY bench/realworld ./bench/realworld
RUN cd bench && npm init -y >/dev/null && npm install --no-audit --no-fund puppeteer-core@24 echarts@6 \
    && cp node_modules/echarts/dist/echarts.min.js /app/bench/
ENV PATH=/venv/bin:$PATH PUPPETEER_EXECUTABLE_PATH=/usr/bin/chromium

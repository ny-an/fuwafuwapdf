# Benchmark image: fuwafuwapdf, wkhtmltopdf and headless Chromium (puppeteer) side by side.
FROM node:24-bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
      python3 python3-venv libpango-1.0-0 libpangoft2-1.0-0 libharfbuzz-subset0 \
      fonts-noto-cjk fonts-ipaexfont-gothic wkhtmltopdf chromium poppler-utils procps ca-certificates \
    && apt-get clean
WORKDIR /app
COPY pyproject.toml README.md ./
COPY fuwafuwapdf/__init__.py fuwafuwapdf/__main__.py fuwafuwapdf/cli.py fuwafuwapdf/charts.py fuwafuwapdf/patches.py fuwafuwapdf/image.py fuwafuwapdf/fetch.py ./fuwafuwapdf/
COPY fuwafuwapdf/js/render.mjs fuwafuwapdf/js/package.json fuwafuwapdf/js/package-lock.json ./fuwafuwapdf/js/
RUN python3 -m venv /venv && /venv/bin/pip install --no-cache-dir psutil ".[image]" \
    && cd /venv/lib/python3*/site-packages/fuwafuwapdf/js && npm ci --omit=dev --no-audit --no-fund
COPY examples ./examples
COPY bench/*.py bench/*.mjs ./bench/
COPY bench/features ./bench/features
COPY bench/layout ./bench/layout
COPY bench/realworld ./bench/realworld
RUN cd bench && npm init -y >/dev/null && npm install --no-audit --no-fund puppeteer-core@24 echarts@6 \
    && cp node_modules/echarts/dist/echarts.min.js /app/bench/
ENV PATH=/venv/bin:$PATH PUPPETEER_EXECUTABLE_PATH=/usr/bin/chromium

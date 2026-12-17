# Render every feature test with the three tools; PNG of pages 1-2 into /out/feat.
set -u
mkdir -p /out/feat
cd /app/bench/features
for f in *.html; do
  id=${f%.html}
  fuwafuwapdf -q "$f" /out/feat/$id-fuwafuwapdf.pdf
  wkhtmltopdf -q --page-width 148mm --page-height 105mm -T 8 -B 8 -L 8 -R 8 --enable-local-file-access "$f" /out/feat/$id-wkhtmltopdf.pdf 2>/dev/null
  node /app/bench/chromium_pdf.mjs "$PWD/$f" /out/feat/$id-chromium.pdf
  for t in fuwafuwapdf wkhtmltopdf chromium; do
    pdftoppm -r 60 -png -f 1 -l 2 /out/feat/$id-$t.pdf /out/feat/$id-$t
  done
done

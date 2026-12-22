# fuwafuwapdf with fonts, ready to run (built by .github/workflows/publish.yml).
# The build context is the repository with the Linux wheels in dist/.
FROM python:3.12-slim-bookworm AS wheel
COPY dist /dist
RUN pip install --no-cache-dir --no-index --no-deps --find-links /dist --target /w fuwafuwapdf

FROM debian:bookworm-slim
# DejaVu for Latin text, IPAex for Japanese.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates fontconfig fonts-dejavu-core fonts-ipaexfont \
    && apt-get clean \
    && find /var/lib/apt/lists -type f -delete \
    && fc-cache -s
COPY --from=wheel /w/bin/ /usr/local/bin/
WORKDIR /work
USER nobody
ENTRYPOINT ["fuwafuwapdf"]
CMD ["--help"]

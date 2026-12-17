"""What a document may load: wkhtmltopdf's local-file rules for WeasyPrint.

Like wkhtmltopdf 0.12.6, a document may NOT read local files (images,
stylesheets, fonts given as paths or file:// URLs) unless
`--enable-local-file-access` is given, or the file is inside a folder named
with `--allow` (repeatable). `data:` URLs and http(s) are always allowed, as
in wkhtmltopdf. Other schemes (ftp...) are refused.

This is not a sandbox: http(s) URLs in an untrusted document can still reach
internal services. Convert untrusted HTML in an isolated environment.
"""

import os
from urllib.parse import urlparse
from urllib.request import url2pathname

ALWAYS = {'data', 'http', 'https'}


def make_fetcher(enable_local=False, allow=(), timeout=30):
    """A WeasyPrint url_fetcher applying the rules above."""
    from weasyprint.urls import URLFetcher

    roots = [os.path.realpath(p) for p in allow]

    def local_allowed(url):
        if enable_local:
            return True
        path = os.path.realpath(url2pathname(urlparse(url).path))
        return any(path == r or path.startswith(r.rstrip(os.sep) + os.sep) for r in roots)

    class Fetcher(URLFetcher):
        def fetch(self, url, headers=None):
            scheme = url.split(':', 1)[0].lower()
            if scheme == 'file':
                if not local_allowed(url):
                    raise PermissionError(
                        f'blocked local file {url} (use --enable-local-file-access '
                        'or --allow <folder>)')
            elif scheme not in ALWAYS:
                raise PermissionError(f'blocked URL scheme: {url}')
            return super().fetch(url, headers)

    return Fetcher(timeout=timeout)

"""What a document may load: wkhtmltopdf's local-file rules for WeasyPrint.

Like wkhtmltopdf 0.12.6, a document may NOT read local files (images,
stylesheets, fonts given as paths or file:// URLs) unless
`--enable-local-file-access` is given, or the file is inside a folder named
with `--allow` (repeatable). `data:` URLs and http(s) are always allowed, as
in wkhtmltopdf. Other schemes (ftp...) are refused.

This is not a sandbox: http(s) URLs in an untrusted document can still reach
internal services. Convert untrusted HTML in an isolated environment.
"""

import io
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
            response = super().fetch(url, headers)
            return _bleed_transparent_edges(response)

    return Fetcher(timeout=timeout)


# Image signatures that can carry an alpha channel.
_ALPHA_SIGS = (b'\x89PNG\r\n\x1a\n', b'RIFF', b'GIF8')


def _bleed_transparent_edges(response):
    """Give fully transparent pixels the colour of their opaque neighbours.

    Many PNGs store transparent pixels as black (0, 0, 0, 0). PDFium and PDF
    viewers scale images without premultiplying alpha, so that hidden black
    leaks into the edge of a scaled-down image as a grey line. Browsers do not
    show it. Copying the neighbouring colour into the transparent pixels
    (they stay transparent) removes the line.
    """
    from weasyprint.urls import URLFetcherResponse

    data = response.read()
    if not data.startswith(_ALPHA_SIGS):
        return URLFetcherResponse(response.url, data, response.headers, response.status)
    try:
        from PIL import Image, ImageChops, ImageFilter

        image = Image.open(io.BytesIO(data))
        if getattr(image, 'n_frames', 1) > 1 or image.mode not in ('RGBA', 'LA', 'P', 'PA'):
            raise ValueError('nothing to do')
        image = image.convert('RGBA')
        alpha = image.getchannel('A')
        if alpha.getextrema()[0] != 0:
            raise ValueError('no transparent pixel')
        hidden = alpha.point(lambda a: 255 if a == 0 else 0)
        premultiplied = image.convert('RGBa')
        filled = image
        # Spread colour outwards; a strongly scaled-down image samples far.
        for radius in (1, 2, 4, 8, 16, 32, 64):
            spread = premultiplied.filter(ImageFilter.BoxBlur(radius))
            reached = spread.getchannel('a').point(lambda a: 255 if a else 0)
            mask = ImageChops.multiply(hidden, reached)
            filled = Image.composite(spread.convert('RGBA'), filled, mask)
            hidden = ImageChops.subtract(hidden, mask)
            if not hidden.getbbox():
                break
        else:
            # Far from any opaque pixel: the image's average colour.
            average = premultiplied.resize((1, 1), Image.Resampling.BOX).convert('RGBA')
            average.putalpha(255)
            filled = Image.composite(average.resize(image.size), filled, hidden)
        filled.putalpha(alpha)
        out = io.BytesIO()
        filled.save(out, 'PNG')
        data = out.getvalue()
        del response.headers['Content-Type']
        response.headers['Content-Type'] = 'image/png'
    except Exception:  # not an image we can read, or nothing to fix
        return URLFetcherResponse(response.url, data, response.headers, response.status)

    class Changed(URLFetcherResponse):
        # WeasyPrint re-reads a local image from its path when it has one;
        # the changed bytes must be used instead.
        path = None

    return Changed(response.url, data, response.headers, response.status)

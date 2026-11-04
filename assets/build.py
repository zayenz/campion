"""Generate the Campion logo, icons and social preview.

Run from the repository root:

    uv run --with fonttools --with uharfbuzz python assets/build.py path/to/Inter-Bold.ttf

The script writes every SVG and PNG in assets/ except README.md. It needs
rsvg-convert and ImageMagick (magick) for the PNG and ICO exports.
"""

import math
import pathlib
import subprocess
import sys
import tempfile

import uharfbuzz as hb
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ASSETS = pathlib.Path(__file__).resolve().parent

CAMPION = '#e0307a'  # lit facet
WINE = '#a3174d'  # shaded facet
INK = '#11191f'
PAPER = '#f7f8f9'
MUTED = '#c9ced2'

# One petal, pointing up from the centre at (0, 0) with +y outward. The right
# facet runs from the claw at the centre to the shoulder, the lobe tip and the
# bottom of the notch on the centre line. The left facet mirrors it.
FACET = [(30, 0), (172, 92), (240, 44), (200, 0)]  # (outward, across) pairs
GAP = 6  # half the gap between the two facets of a petal


def facet_points(angle, side, gap):
    a = math.radians(angle)
    points = []
    for y, x in FACET:
        x = side * max(x, gap)
        # Rotate clockwise by `angle` in SVG coordinates (y grows downward).
        points.append((x * math.cos(a) + y * math.sin(a), x * math.sin(a) - y * math.cos(a)))
    return points


def mark_paths(gap=GAP):
    lit, shaded = [], []
    for k in range(5):
        lit.append(facet_points(72 * k, 1, gap))
        shaded.append(facet_points(72 * k, -1, gap))
    return lit, shaded


def bbox(polys):
    xs = [x for p in polys for x, _ in p]
    ys = [y for p in polys for _, y in p]
    return min(xs), min(ys), max(xs), max(ys)


def path_d(points, dx, dy, s):
    return 'M' + 'L'.join(f'{(x * s + dx):.1f} {(y * s + dy):.1f}' for x, y in points) + 'Z'


def mark_group(size, x=0.0, y=0.0, gap=GAP, margin=0.0):
    """The mark centred in a size x size box at (x, y)."""
    lit, shaded = mark_paths(gap)
    x0, y0, x1, y1 = bbox(lit + shaded)
    s = (size - 2 * margin) / max(x1 - x0, y1 - y0)
    dx = x + size / 2 - (x0 + x1) / 2 * s
    dy = y + size / 2 - (y0 + y1) / 2 * s
    lit_d = ''.join(path_d(p, dx, dy, s) for p in lit)
    shaded_d = ''.join(path_d(p, dx, dy, s) for p in shaded)
    return f'<path fill="{CAMPION}" d="{lit_d}"/><path fill="{WINE}" d="{shaded_d}"/>'


class Wordmark:
    def __init__(self, font_path):
        self.font = TTFont(font_path)
        blob = hb.Blob.from_file_path(font_path)
        self.hb_font = hb.Font(hb.Face(blob))
        self.upem = self.font['head'].unitsPerEm
        self.glyphs = self.font.getGlyphSet()
        self.order = self.font.getGlyphOrder()

    def path(self, text, size, x, baseline, tracking=0.0):
        """Outline `text` with kerning; return (path data, advance width)."""
        buf = hb.Buffer()
        buf.add_str(text)
        buf.guess_segment_properties()
        hb.shape(self.hb_font, buf, {'kern': True, 'liga': True})
        s = size / self.upem
        pen = SVGPathPen(self.glyphs, ntos=lambda v: f'{v:.1f}')
        cursor = 0.0
        for info, pos in zip(buf.glyph_infos, buf.glyph_positions):
            name = self.order[info.codepoint]
            t = TransformPen(pen, (s, 0, 0, -s, x + (cursor + pos.x_offset) * s, baseline))
            self.glyphs[name].draw(t)
            cursor += pos.x_advance + tracking * self.upem
        return pen.getCommands(), (cursor - tracking * self.upem) * s


def svg(view_w, view_h, title, desc, body, size=None):
    dims = f' width="{view_w}" height="{view_h}"' if size else ''
    return (f'<svg xmlns="http://www.w3.org/2000/svg"{dims} viewBox="0 0 {view_w} {view_h}" '
            f'role="img" aria-labelledby="title desc">\n'
            f'  <title id="title">{title}</title>\n  <desc id="desc">{desc}</desc>\n'
            f'  {body}\n</svg>\n')


def write(name, text):
    (ASSETS / name).write_text(text)


def run(*args):
    subprocess.run(args, check=True)


def main(font_path):
    words = Wordmark(font_path)
    desc_mark = ('A red campion flower with five notched petals. Each petal is split '
                 'into a bright pink facet and a deep wine facet.')
    write('campion-mark.svg', svg(512, 512, 'Campion', desc_mark, mark_group(512, margin=12)))

    # Lockups: mark beside the wordmark, 180 high like the sibling projects.
    word_d, word_w = words.path('Campion', 112, 202, 129, tracking=-0.01)
    width = math.ceil(202 + word_w + 10)
    for variant, colour, use in (('dark', INK, 'light backgrounds'), ('light', PAPER, 'dark backgrounds')):
        body = mark_group(180, margin=6) + f'<path fill="{colour}" d="{word_d}"/>'
        write(f'campion-logo-{variant}.svg', svg(
            width, 180, 'Campion',
            f'The Campion flower mark beside the Campion wordmark, for {use}.', body))

    # The favicon fills its box. Browsers draw it at 16 to 32 pixels, where a
    # narrower facet gap keeps the split visible without blurring the petals.
    favicon = svg(64, 64, 'Campion', desc_mark, mark_group(64, gap=4, margin=1))
    write('favicon.svg', favicon)

    # Social preview, 1280 x 640.
    title_d, _ = words.path('Campion', 150, 548, 300, tracking=-0.01)
    initials = [('C', 'ombinatorial '), ('A', 'lgorithms, '), ('M', 'odels, '), ('P', 'roofs,')]
    initials2 = [('I', 'nference, '), ('O', 'ptimisation and '), ('N', 'etworks')]

    def line(parts, y):
        spans = ''.join(f'<tspan fill="{CAMPION}" font-weight="700">{a}</tspan>{b}' for a, b in parts)
        return f'<text x="552" y="{y}" fill="{MUTED}" font-size="32">{spans}</text>'

    social = (f'<rect width="1280" height="640" fill="{INK}"/>'
              + mark_group(400, 84, 120)
              + f'<path fill="{PAPER}" d="{title_d}"/>'
              + '<g font-family="Inter, Arial, Helvetica, sans-serif">'
              + line(initials, 380) + line(initials2, 428)
              + f'<text x="552" y="530" fill="{CAMPION}" font-size="26">zayenz.se/campion</text></g>')
    write('github-social-preview.svg', svg(
        1280, 640, 'Campion — algorithms and solvers',
        'The Campion flower and name on a charcoal background, with the backronym: '
        'Combinatorial Algorithms, Models, Proofs, Inference, Optimisation and Networks.',
        social, size=True))

    # PNG and ICO exports.
    a = lambda n: str(ASSETS / n)
    run('rsvg-convert', '-w', '512', '-h', '512', a('campion-mark.svg'), '-o', a('campion-mark.png'))
    for variant in ('dark', 'light'):
        run('rsvg-convert', '-h', '360', a(f'campion-logo-{variant}.svg'), '-o', a(f'campion-logo-{variant}.png'))
    run('rsvg-convert', a('github-social-preview.svg'), '-o', a('github-social-preview.png'))

    with tempfile.TemporaryDirectory() as tmp:
        t = lambda n: str(pathlib.Path(tmp) / n)
        # At 16 pixels any facet gap blurs, so the smallest icon closes it.
        pathlib.Path(t('favicon-16.svg')).write_text(
            svg(64, 64, 'Campion', desc_mark, mark_group(64, gap=0, margin=1)))
        run('rsvg-convert', '-w', '16', '-h', '16', t('favicon-16.svg'), '-o', a('favicon-16.png'))
        run('rsvg-convert', '-w', '32', '-h', '32', a('favicon.svg'), '-o', a('favicon-32.png'))
        run('rsvg-convert', '-w', '48', '-h', '48', a('favicon.svg'), '-o', t('favicon-48.png'))
        run('magick', a('favicon-16.png'), a('favicon-32.png'), t('favicon-48.png'), a('favicon.ico'))
        # The touch icon puts the mark on white, since iOS fills transparency with black.
        pathlib.Path(t('touch.svg')).write_text(svg(
            180, 180, 'Campion', desc_mark,
            '<rect width="180" height="180" fill="#ffffff"/>' + mark_group(180, margin=22)))
        run('rsvg-convert', '-w', '180', '-h', '180', t('touch.svg'), '-o', a('apple-touch-icon.png'))


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])

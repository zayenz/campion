# Campion artwork

The mark is a red campion drawn as ten flat facets.
Each of the five notched petals is split down its centre line
into a campion-pink facet and a wine facet,
so every petal is one partition with two choices,
as in a PBQP variable.
The facets follow the cut-crystal style of Zincite's Z.

`build.py` generates every file here except this README.
SVG files are the editable outputs; PNGs have transparent backgrounds
except the touch icon and the social preview.

| Asset | Use |
| --- | --- |
| `campion-mark.svg`, `campion-mark.png` | Standalone mark, the same on light and dark backgrounds; PNG is 512×512 |
| `campion-logo-dark.svg`, `campion-logo-dark.png` | Ink lettering for light backgrounds |
| `campion-logo-light.svg`, `campion-logo-light.png` | Pale lettering for dark backgrounds |
| `favicon.svg` | Scalable favicon, tuned for 16–32 pixels |
| `favicon.ico` | Favicon with 16, 32 and 48 pixel images |
| `favicon-16.png`, `favicon-32.png` | Small favicon exports; the 16 pixel image closes the facet gaps |
| `apple-touch-icon.png` | 180×180 mark on white |
| `github-social-preview.svg`, `github-social-preview.png` | 1280×640 repository social preview and the site's Open Graph image |

The lockups are 180 units high, like the sibling projects'.
Their PNG exports are 360 pixels high.

## Colours

| Role | Colour | Notes |
| --- | --- | --- |
| Campion | `#e0307a` | Lit facets and graphic accents. 4.3:1 on white, 4.1:1 on ink; use for graphics and large text only. |
| Wine | `#a3174d` | Shaded facets. 7.5:1 on white. |
| Ink | `#11191f` | Lettering on light backgrounds and the dark page surface, shared with Zincite, Zirium and Zirql. |
| Paper | `#f7f8f9` | Lettering on dark backgrounds. |
| Site accent, light theme | `#b31b58` | Links and buttons; 6.4:1 on the light page `#fffdf9`. |
| Site accent, dark theme | `#ff6fa6` | Links and buttons; 7.3:1 on ink. |

Zincite pairs a bright orange `#f86708` with a darker rust `#c84b08`.
Campion uses the same structure, a bright tone with a deep tone of the same hue,
moved from orange to the magenta-pink of the flower.

## Typography

The wordmark is Inter Bold with −1% tracking, converted to outlines,
so the files need no fonts.
Inter is available under the SIL Open Font License.
Write the name as *Campion*, capitalised, in prose and in the wordmark.

The website follows the zayenz.se project sites:
Avenir Next for text, Georgia for display headings
and SFMono-Regular for code and metadata lines.

## Rules for use

- Use the mark at 16 pixels or more; below 48 pixels use the favicon files.
- Keep clear space around the mark of at least one petal's width.
- Do not recolour, rotate or rearrange the facets.
  The top petal points straight up, with its wine facet on the left.
- On dark backgrounds, use `campion-logo-light`; the mark itself does not change.

## README logo

For a light/dark logo in the repository README:

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/campion-logo-light.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/campion-logo-dark.svg">
  <img alt="Campion — a faceted red campion flower" src="assets/campion-logo-dark.svg" width="420">
</picture>
```

## Regenerating

`build.py` needs Inter Bold
(`Inter-Bold.ttf` from [rsms/inter](https://github.com/rsms/inter) or Google Fonts),
`uv`, `rsvg-convert` and ImageMagick. From the repository root:

```sh
uv run --with fonttools --with uharfbuzz python assets/build.py path/to/Inter-Bold.ttf
```

The social preview's backronym lines are live text in Inter,
so the PNG export needs Inter installed to match the SVG.

# Website

The Astro/Starlight site is Campion's reference page at
`https://zayenz.se/campion/`.
For now it is a single landing page in `src/content/docs/index.mdx`,
using Starlight's splash template.
Logos, icons and the social preview are generated in `../assets/`;
`scripts/prepare-content.mjs` copies the icons and social preview into the
ignored `public/` directory before each build.

The design follows the zayenz.se project sites:
restrained navigation, charcoal surfaces,
Avenir/Georgia typography and one accent colour.
Campion's accent is campion pink;
`../assets/README.md` lists the palette and its contrast ratios.

## Build and preview

Website work needs Node.js 22.12 or later and npm.
The package lock pins the same Astro and Starlight versions as Zirium's site.
From the repository root:

```sh
cd site
npm ci
npm run check
npm run build
npm run preview -- --host 127.0.0.1
```

Open the preview at `/campion/`.
`npm run dev` starts the local editing server.

## Site URL and base path

The defaults are `SITE_URL=https://zayenz.se` and `SITE_BASE=/campion`,
so a plain `npm run build` produces the publishable output.
Set both variables to build for another origin or path, for example
`SITE_URL=https://campion.example SITE_BASE=/ npm run build`.
Canonical URLs, the sitemap and the Open Graph image follow these values.

## Adding guides

Search is off while the site has one page.
When guides arrive, turn Pagefind back on by removing `pagefind: false`
in `astro.config.mjs`, add a sidebar,
and switch the landing page to the `doc` template if it should show navigation.
Zincite's and Zirium's sites generate guides from Markdown in `docs/`;
follow the same pattern so the guides stay readable on GitHub.

## Publication

Follow [the publication procedure](PUBLISHING.md).

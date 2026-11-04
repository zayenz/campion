# Publish Campion at zayenz.se/campion/

Campion's canonical site is `https://zayenz.se/campion/`.
Like Zincite, Zirium and Zirql,
it is built here and imported as static output into the personal site,
which publishes it through its Git-based Netlify deployment.

## Build

Use Node 22.12 or newer:

```sh
cd site
npm ci
npm run check
SITE_URL=https://zayenz.se SITE_BASE=/campion npm run build
SITE_URL=https://zayenz.se SITE_BASE=/campion npm run preview -- --host 127.0.0.1
```

Open the preview at `/campion/`.
Check the landing page in light and dark themes and at a narrow mobile width,
the favicon, and the link back to all projects.
`dist/` holds the contents of `/campion/`;
do not add another `campion` level when importing it.

## Register the project (first publication only)

The personal site's import command only accepts projects listed in its
`src/data/projects.ts` with `importedSite: true`.
Before the first import, add an entry and copy the logo
to `public/projects/campion-logo.svg`:

```ts
{
  slug: 'campion',
  name: 'Campion',
  summary: 'Combinatorial algorithms and solvers in Rust, with Python and C++ bindings.',
  description:
    'Optimisation, graphs and inference, with proofs to follow. The first solver is for PBQP. Early development; nothing is released yet.',
  site: '/campion/',
  importedSite: true,
  logo: '/projects/campion-logo.svg',
  logoWidth: 697,
  logoHeight: 180,
}
```

Copy `assets/campion-logo-dark.svg` as the project logo
unless the projects page needs the light variant.
Check `logoWidth` against the `viewBox` of the copied SVG.
Add `repository: 'https://github.com/zayenz/campion'` when the repository
becomes public.

## Import

From a clean publication checkout of the personal site:

```sh
npm run import:project -- --project campion --source /absolute/path/to/campion/site/dist --dry-run
npm run import:project -- --project campion --source /absolute/path/to/campion/site/dist
```

Add `--replace` for later updates, once `public/campion/` exists.
The command checks canonical URLs and sitemaps,
omits `404.html` because the personal site owns the error page,
and places the output in `public/campion/`.
Do not edit the imported HTML.

Commit the import with the Campion source commit in the message,
review the diff,
and publish through the personal site's normal Git-based route.
A ready production deployment is sufficient release assurance.

## Verify and roll back

After the deploy, check over HTTPS that `/campion` reaches `/campion/`,
the page, styles, logo and favicon load under `/campion/`,
and the canonical URL is `https://zayenz.se/campion/`.

To roll back, revert the import commit in the personal site
and publish the revert through the same route.
For a first publication this removes the directory.

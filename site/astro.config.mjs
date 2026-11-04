import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

const base = process.env.SITE_BASE || '/campion';
const site = process.env.SITE_URL || 'https://zayenz.se';
if (!/^\/(?:[a-zA-Z0-9_-]+\/)*[a-zA-Z0-9_-]*$/.test(base)) {
  throw new Error('SITE_BASE must be / or a path such as /campion');
}
const url = new URL(site);
if (!['https:', 'http:'].includes(url.protocol) || url.pathname !== '/' || url.search || url.hash) {
  throw new Error('SITE_URL must be an HTTP(S) origin; set its path with SITE_BASE');
}
const root = `${base.replace(/\/$/, '')}/`;
const socialImage = new URL(`${root}social-preview.png`, site).href;

export default defineConfig({
  site, base, trailingSlash: 'always',
  integrations: [starlight({
    title: 'Campion',
    description: 'Combinatorial algorithms and solvers in Rust, with Python and C++ bindings.',
    logo: { light: '../assets/campion-logo-dark.svg', dark: '../assets/campion-logo-light.svg', replacesTitle: true, alt: 'Campion' },
    favicon: '/favicon.svg',
    head: [
      { tag: 'link', attrs: { rel: 'icon', href: `${root}favicon.ico`, sizes: '32x32' } },
      { tag: 'link', attrs: { rel: 'apple-touch-icon', href: `${root}apple-touch-icon.png` } },
      { tag: 'meta', attrs: { property: 'og:image', content: socialImage } },
      { tag: 'meta', attrs: { property: 'og:image:width', content: '1280' } },
      { tag: 'meta', attrs: { property: 'og:image:height', content: '640' } },
      { tag: 'meta', attrs: { property: 'og:image:alt', content: 'The Campion flower mark and name, with the backronym.' } },
      { tag: 'meta', attrs: { name: 'twitter:card', content: 'summary_large_image' } },
    ],
    customCss: ['./src/styles/custom.css'],
    components: { Footer: './src/components/Footer.astro' },
    social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/zayenz/campion' }],
    // One page for now; enable search when guides arrive.
    pagefind: false,
  })],
});

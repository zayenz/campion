// Copy the icons and social preview from ../assets, which holds the originals.
import { copyFile, mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const site = fileURLToPath(new URL('../', import.meta.url));
const assets = resolve(site, '../assets');
const assetsToCopy = {
  'favicon.svg': 'favicon.svg',
  'favicon.ico': 'favicon.ico',
  'apple-touch-icon.png': 'apple-touch-icon.png',
  'github-social-preview.png': 'social-preview.png',
};

await mkdir(resolve(site, 'public'), { recursive: true });
for (const [source, target] of Object.entries(assetsToCopy)) {
  await copyFile(resolve(assets, source), resolve(site, 'public', target));
}

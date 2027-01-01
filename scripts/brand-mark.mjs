// Generates assets/mark.svg and assets/mark-ondark.svg from the palette: a block of stone: two rough sides,
// one corner hewn flat. Usage: node scripts/brand-mark.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export const loadPalette = () => JSON.parse(readFileSync(new URL('../assets/palette.json', import.meta.url), 'utf8'));

// Left side, right side with its corner taken off, top, and the new face where the corner was.
const LEFT = 'M6 21 L29.5 34 V60 L6 47 Z';
const RIGHT = 'M34.5 34 L40 31 L58 42.5 V47 L34.5 60 Z';
const TOP = 'M32 4 L46 11.7 L37.5 26.7 L32 29.8 L8.5 17 Z';
const FACE = 'M50.5 14.2 L58 18.3 V36.8 L42 26.6 Z';

export function markBody({ stone, face }) {
  return [
    ...[LEFT, RIGHT, TOP].map((d) => `<path d="${d}" fill="${stone}"/>`),
    `<path d="${FACE}" fill="${face}"/>`,
  ].join('\n  ');
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const p = loadPalette();
  for (const [file, colours] of [['mark.svg', p.mark.light], ['mark-ondark.svg', p.mark.dark]]) {
    writeFileSync(
      new URL(`../assets/${file}`, import.meta.url),
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64" role="img" aria-label="${p.name}">\n  <title>${p.name}</title>\n  ${markBody(colours)}\n</svg>\n`,
    );
  }
  console.log('wrote assets/mark.svg and assets/mark-ondark.svg');
}

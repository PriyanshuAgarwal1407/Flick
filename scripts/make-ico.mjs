// Resize packages/brand/flick.png into packages/brand/flick.ico (16/32/48/256).
// Windows Explorer reads .ico from the PE, not PNG.
// Usage: node scripts/make-ico.mjs
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const pngPath = path.join(root, 'packages', 'brand', 'flick.png');
const outPath = path.join(root, 'packages', 'brand', 'flick.ico');
const tmp = path.join(root, 'vendor', 'tmp-ico');

mkdirSync(tmp, { recursive: true });

const requireFromTmp = createRequire(path.join(tmp, 'package.json'));
function load(pkg) {
  try {
    return requireFromTmp(pkg);
  } catch {
    console.log(`Installing ${pkg}…`);
    execFileSync('npm', ['install', '--no-save', '--prefix', tmp, pkg], {
      stdio: 'inherit',
      shell: process.platform === 'win32',
    });
    return requireFromTmp(pkg);
  }
}

const sizes = [16, 32, 48, 256];
const resizePy = `
from pathlib import Path
from PIL import Image
src = Image.open(r'''${pngPath.replace(/\\/g, '/')}''').convert('RGBA')
tmp = Path(r'''${tmp.replace(/\\/g, '/')}''')
for size in ${JSON.stringify(sizes)}:
    canvas = Image.new('RGBA', (size, size), (0, 0, 0, 0))
    mark = src.resize((size, size), Image.Resampling.LANCZOS)
    canvas.alpha_composite(mark)
    canvas.save(tmp / f'flick-{size}.png')
print('resized', ${JSON.stringify(sizes)})
`;

execFileSync('python', ['-c', resizePy], { stdio: 'inherit' });

const pngToIcoMod = load('png-to-ico');
const pngToIco = pngToIcoMod.default ?? pngToIcoMod;
const pngBuffers = sizes.map((size) =>
  readFileSync(path.join(tmp, `flick-${size}.png`)),
);

const ico = await pngToIco(pngBuffers);
writeFileSync(outPath, ico);
console.log('Wrote', outPath, `(${sizes.join('/')} px)`);

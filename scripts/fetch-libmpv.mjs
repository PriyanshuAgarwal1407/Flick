// Downloads the LGPL libmpv build for Windows x64 into vendor/libmpv/.
// Keep libmpv-2.dll next to flick.exe (or set FLICK_MPV_LIBRARY to its path).
import { execFileSync } from 'node:child_process';
import { createWriteStream, existsSync, mkdirSync, readdirSync, renameSync, rmSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const VERSION = 'v0.42.0';
const NAME = `libmpv-${VERSION}-x86_64-w64-mingw32-lgpl`;
const url = `https://github.com/mpv-player/mpv/releases/download/${VERSION}/${NAME}.zip`;
const out = path.join(root, 'vendor', 'libmpv');
const tmp = path.join(root, 'vendor', 'tmp');

if (existsSync(path.join(out, 'libmpv-2.dll')) && !process.argv.includes('--force')) {
  console.log('libmpv-2.dll already present in', out);
  process.exit(0);
}

rmSync(tmp, { recursive: true, force: true });
mkdirSync(tmp, { recursive: true });
mkdirSync(out, { recursive: true });

console.log('Downloading', url);
const res = await fetch(url);
if (!res.ok) throw new Error(`Download failed: ${res.status} ${res.statusText}`);
const zip = path.join(tmp, 'libmpv.zip');
await pipeline(Readable.fromWeb(res.body), createWriteStream(zip));

// Windows 10+ ships bsdtar; elsewhere use unzip.
if (process.platform === 'win32') {
  execFileSync('C:\\Windows\\System32\\tar.exe', ['-xf', zip, '-C', tmp]);
} else {
  execFileSync('unzip', ['-q', zip, '-d', tmp]);
}

renameSync(path.join(tmp, 'libmpv-2.dll'), path.join(out, 'libmpv-2.dll'));
const license = readdirSync(tmp).find((f) => f.toLowerCase().startsWith('license'));
if (license) renameSync(path.join(tmp, license), path.join(out, 'LICENSE.LGPL'));
rmSync(tmp, { recursive: true, force: true });
console.log('libmpv', VERSION, 'ready in', out);
console.log('Copy vendor/libmpv/libmpv-2.dll next to flick.exe when running on Windows.');

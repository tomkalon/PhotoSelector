// Obrazki paczki do Sklepu Microsoft z ikony programu. Uruchamiać po zmianie ikony:
//   $env:NODE_PATH = 'target\tools\node_modules'; target\tools\node\node.exe store\images.cjs
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');

const out = path.join(__dirname, 'images');
const ico = fs.readFileSync(path.join(__dirname, '../app/icons/icon.ico'));
/** Obrazki PNG z pliku ikony, według boku. */
const icons = new Map();
for (let i = 0; i < ico.readUInt16LE(4); i++) {
  const at = 6 + 16 * i, from = ico.readUInt32LE(at + 12);
  icons.set(ico[at] || 256, ico.subarray(from, from + ico.readUInt32LE(at + 8)));
}
/** Pliki do narysowania: nazwa, szerokość, wysokość i bok znaku. */
const drawn = [];
for (const [scale, k] of [[100, 1], [125, 1.25], [150, 1.5], [200, 2], [400, 4]]) {
  const px = n => Math.round(n * k);
  drawn.push([`Square44x44Logo.scale-${scale}`, px(44), px(44), px(44)], [`StoreLogo.scale-${scale}`, px(50), px(50), px(50)]);
  // znak ma 256 px, więc większych kafelków nie robimy, żeby nie był rozmyty
  if (k <= 2) drawn.push([`Square150x150Logo.scale-${scale}`, px(150), px(150), px(96)], [`Wide310x150Logo.scale-${scale}`, px(310), px(150), px(96)]);
}
(async () => {
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out);
  // te rozmiary są w ikonie, więc trafiają do paczki bez zmian
  for (const n of [16, 20, 24, 32, 40, 48, 64, 256]) for (const kind of ['', '_altform-unplated', '_altform-lightunplated']) fs.writeFileSync(path.join(out, `Square44x44Logo.targetsize-${n}${kind}.png`), icons.get(n));
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage();
  for (const [name, w, h, side] of drawn) {
    const b64 = await page.evaluate(async ([src, w, h, side]) => {
      const img = new Image();
      img.src = src;
      await img.decode();
      const c = new OffscreenCanvas(w, h), g = c.getContext('2d');
      g.imageSmoothingQuality = 'high';
      g.drawImage(img, Math.round((w - side) / 2), Math.round((h - side) / 2), side, side);
      const bytes = new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer());
      return btoa(Array.from(bytes, b => String.fromCharCode(b)).join(''));
    }, ['data:image/png;base64,' + icons.get(256).toString('base64'), w, h, side]);
    fs.writeFileSync(path.join(out, name + '.png'), Buffer.from(b64, 'base64'));
  }
  await browser.close();
  console.log(`Obrazki: ${fs.readdirSync(out).length}`);
})();

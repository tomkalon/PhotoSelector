// Udawany telefon: prawdziwy serwer, strona w widoku telefonu i pliki testowe.
// `node tests/phone.cjs odbior`: strona z programu, wymaga `odbior.exe` (cargo build --release -p photoselector-phone --example odbior).
// `node tests/phone.cjs proba`: program do prób, wymaga `proba-telefonu.exe`. Bez nazwy: oba po kolei.
const { chromium } = require('playwright'), assert = require('node:assert/strict'), fs = require('node:fs'), os = require('node:os'), path = require('node:path'), { spawn } = require('node:child_process'), sharp = require('sharp');
const release = process.env.PHOTOSELECTOR_TARGET ?? 'target/release', exe = path.resolve(release, 'proba-telefonu.exe'), dir = path.join(path.dirname(exe), '..', 'proba-telefonu-test');

/** Strona z programu: wybór, wysyłanie, pominięte pliki, przerwa i dokończenie, ponowne wysłanie, kod z klawiatury. */
async function odbior() {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'ps-odbior-')), place = path.join(tmp, 'Zdjęcia'), src = path.join(tmp, 'telefon');
  fs.mkdirSync(place); fs.mkdirSync(src);
  const run = spawn(path.resolve(release, 'examples/odbior.exe'), [place, 'Wigilia <2026>'.replace(/[<>]/g, '')], { stdio: ['pipe', 'pipe', 'pipe'] }), lines = [], waiting = [];
  let rest = '', browser;
  run.stdout.on('data', d => { rest += d; for (let i; (i = rest.indexOf('\n')) >= 0; rest = rest.slice(i + 1)) { const v = JSON.parse(rest.slice(0, i)); waiting.length ? waiting.shift()(v) : lines.push(v); } });
  const ask = what => new Promise((ok, bad) => { waiting.push(ok); run.stdin.write(what + '\n'); setTimeout(() => bad(new Error('Brak odpowiedzi: ' + what)), 8000).unref(); });
  const until = async (what, f) => { for (let i = 0; i < 80; i++) { const v = await ask('stan'); if (f(v)) return v; await new Promise(r => setTimeout(r, 100)); } throw new Error('Nie doczekałem się: ' + what); };
  try {
    // zdjęcia duże jak z telefonu, żeby wysyłanie trochę trwało
    const noise = Buffer.alloc(1200 * 900 * 3); for (let i = 0; i < noise.length; i++) noise[i] = Math.random() * 256;
    const photo = (n, date) => sharp(noise, { raw: { width: 1200, height: 900, channels: 3 } }).tint({ r: n * 25 % 255, g: 120, b: 200 - n * 9 }).withExif(date ? { IFD0: { Model: 'Pixel 9' }, IFD2: { DateTimeOriginal: date } } : {}).jpeg({ quality: 95 }).toFile(path.join(src, `${1000014300 + n}.jpg`));
    await Promise.all(Array.from({ length: 12 }, (_, n) => photo(n, n === 11 ? null : `2026:12:24 18:0${n >> 1}:05`)));
    await sharp({ create: { width: 90, height: 90, channels: 3, background: '#456' } }).png().toFile(path.join(src, '1000014399.png'));
    const files = fs.readdirSync(src).map(f => path.join(src, f)), folder = path.join(place, 'Wigilia 2026');
    const v = await ask('open'); assert.ok(v.on && !v.ready && v.qr.includes('<svg'));
    await ask('code'); const { at, code } = await ask('stan');
    browser = await chromium.launch({ channel: 'chrome' });
    const context = await browser.newContext({ viewport: { width: 390, height: 800 }, isMobile: true, hasTouch: true, userAgent: 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Mobile Safari/537.36' });
    const phone = await context.newPage(), errors = [], shot = async n => { if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await phone.waitForTimeout(500); await phone.screenshot({ path: `target/telefon-${n}.png` }); } };
    phone.setDefaultTimeout(15000); phone.on('pageerror', e => errors.push(e.message));
    const button = t => phone.locator('button', { hasText: t }), head = () => phone.locator('h1').textContent();
    const pick = async files => { const [c] = await Promise.all([phone.waitForEvent('filechooser'), phone.click('button[data-a=pick]')]); await c.setFiles(files); };
    // bez aparatu: adres i cztery cyfry z ekranu komputera
    await phone.goto(`http://${at}/`); await shot('kod');
    await phone.fill('input', code); await phone.click('button');
    await phone.waitForSelector('#m h1');
    assert.ok(await button('Wybierz zdjęcia').isDisabled());
    await ask('aim');
    await phone.waitForFunction(() => document.querySelector('h1').textContent === 'Wyślij zdjęcia do sesji Wigilia 2026');
    assert.ok(await phone.evaluate(() => document.fonts.ready.then(() => document.fonts.check('700 16px Manrope') && document.documentElement.scrollWidth <= innerWidth)));
    await shot('1');
    await pick(files);
    assert.equal(await head(), '12 zdjęć');
    assert.ok((await phone.locator('p[role=status]').textContent()).includes('1 plik pominięty'));
    await phone.waitForFunction(() => document.querySelectorAll('.pics canvas').length >= 9);
    await shot('2');
    // wolne Wi-Fi, przerwa w połowie i dokończenie
    const net = await context.newCDPSession(phone); await net.send('Network.enable');
    const speed = n => net.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: n });
    await speed(2.5e6);
    await button('Wyślij 12 zdjęć').click();
    await phone.waitForFunction(() => +document.querySelector('#n')?.textContent >= 5); await shot('3');
    let t = (await ask('stan')).trip; assert.ok(t.run === 'going' && t.total === 12 && t.phones[0][0] === 'Android' && t.skipped === 1 && t.tape.some(x => x[2] === 'now'));
    await button('Przerwij').click(); await button('Wyślij resztę').waitFor(); await shot('4');
    t = (await until('przerwa', v => v.trip.run === 'halted')).trip; const half = t.got;
    assert.ok(half >= 5 && half < 12, half);
    await until('sprzątnięcie niepełnego pliku', () => fs.readdirSync(folder).every(f => f.endsWith('.jpg')));
    // strona odświeżona, te same zdjęcia wybrane od nowa: idą tylko brakujące
    let sent = 0; phone.on('request', r => { if (r.url().includes('/plik?')) sent++; });
    await speed(-1);
    await phone.reload(); await phone.waitForSelector('button:enabled');
    await pick(files); await button('Wyślij 12 zdjęć').click();
    await phone.waitForFunction(() => document.querySelector('h1')?.textContent === 'Wysłano 12 zdjęć'); await shot('5');
    assert.equal(sent, 12 - half);
    t = (await ask('stan')).trip; assert.deepEqual([t.run, t.got, t.total, t.had, t.failed], ['done', 12, 12, 0, 0]);
    const names = fs.readdirSync(folder).sort();
    assert.deepEqual([names.length, names[0], names[1], names[2]], [12, '1000014311.jpg', '2026-12-24_18-00-05.jpg', '2026-12-24_18-00-05_2.jpg']);
    const same = d => fs.readdirSync(d).filter(f => f.endsWith('jpg')).map(f => fs.readFileSync(path.join(d, f)).toString('base64')).sort();
    assert.deepEqual(same(folder), same(src));
    // koniec na komputerze: telefon mówi o tym wprost, a w nowym odbieraniu nic się nie powiela
    await ask('end'); await pick(files); await button('Wyślij 12 zdjęć').click();
    await button('Wyślij resztę').waitFor(); assert.ok((await phone.locator('p[role=status]').textContent()).includes('Brak połączenia z komputerem'));
    await ask('clear'); await ask('open'); await ask('aim'); await phone.waitForTimeout(300);
    await button('Wyślij resztę').click(); await phone.waitForFunction(() => document.querySelector('h1')?.textContent === 'Wysłano 12 zdjęć');
    assert.ok((await phone.locator('p[role=status]').textContent()).includes('12 zdjęć było tam już wcześniej') && (await ask('stan')).trip.had === 12 && fs.readdirSync(folder).length === 12);
    // komputer znika w trakcie i wraca: strona sama wysyła dalej
    await pick(files.slice(12)); assert.equal(await head(), 'Wyślij zdjęcia do sesji Wigilia 2026');
    assert.ok((await phone.locator('p[role=status]').textContent()).includes('przyjmuje tylko'));
    assert.deepEqual(errors, []);
    console.log('OK: odbieranie z telefonu (udawanego)');
  } finally { await browser?.close(); run.stdin.end(); await new Promise(r => run.exitCode !== null ? r() : run.on('exit', r)); fs.rmSync(tmp, { recursive: true, force: true }); }
}

async function proba() {
  fs.rmSync(dir, { recursive: true, force: true });
  const run = spawn(exe, ['--test'], { stdio: ['ignore', 'pipe', 'inherit'] }), tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'ps-telefon-'));
  let browser;
  try {
    let out = '';
    const link = await new Promise((ok, bad) => { run.stdout.on('data', d => { out += d; const m = out.match(/LINK (\S+)/); if (m) ok(m[1]); }); run.on('exit', () => bad(new Error('Próba nie wystartowała: ' + out))); setTimeout(() => bad(new Error('Brak adresu: ' + out)), 30000).unref(); });
    const port = new URL(link).port, home = `http://127.0.0.1:${port}/`;
    const photo = (n, exif) => sharp({ create: { width: 600, height: 400, channels: 3, background: { r: n * 40 % 255, g: 90, b: 120 } } }).withExif(exif).jpeg().toFile(path.join(tmp, `PXL_2026122${n}_żółw.jpg`));
    await photo(1, { IFD0: { Model: 'Pixel 9' }, IFD2: { DateTimeOriginal: '2026:12:24 18:05:00' }, IFD3: { GPSLatitudeRef: 'N', GPSLatitude: '52/1 13/1 0/1' } });
    await photo(2, { IFD0: { Model: 'Pixel 9' } });
    fs.writeFileSync(path.join(tmp, 'IMG_3.HEIC'), Buffer.concat([Buffer.from('\0\0\0\x18ftypheic\0\0\0\0', 'latin1'), Buffer.alloc(5e6, 7)]));
    const files = fs.readdirSync(tmp).map(f => path.join(tmp, f));
    browser = await chromium.launch({ channel: 'chrome' });
    const pc = await browser.newPage({ viewport: { width: 1400, height: 900 } }), errors = [];
    pc.on('pageerror', e => errors.push(e.message));
    await pc.goto(home); assert.ok(await pc.locator('.qr svg').isVisible() && (await pc.locator('.addr').textContent()) === link);
    // obcy adres i zgadywany kod nie dają nic
    assert.equal((await fetch(link.replace(/\/[^/]+\/$/, '/'))).status, 404);
    assert.equal((await fetch(link.replace(/.\/$/, 'g/'))).status, 404);
    const phone = await browser.newPage({ viewport: { width: 390, height: 800 }, isMobile: true, hasTouch: true });
    phone.on('pageerror', e => errors.push(e.message));
    await phone.goto(link);
    assert.equal(await phone.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    for (const way of [0, 1]) {
      await phone.locator('input').nth(way).setInputFiles(files);
      await phone.waitForFunction(w => document.querySelectorAll('section')[w].classList.contains('full'), way);
    }
    await pc.waitForFunction(() => document.querySelectorAll('tbody tr').length === 6);
    if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await pc.screenshot({ path: 'target/telefon-ekran.png', fullPage: true }); await phone.screenshot({ path: 'target/telefon-strona.png', fullPage: true }); }
    for (const f of files) assert.ok(fs.readFileSync(f).equals(fs.readFileSync(path.join(dir, 'zdjecia', '1', path.basename(f)))));
    // komputer znika w trakcie: strona mówi o tym wprost
    const gone = new Promise(ok => run.on('exit', ok));
    await pc.click('#end'); await gone;
    assert.ok((await pc.locator('#sum').textContent()).startsWith('Próba zakończona'));
    await phone.locator('input').first().setInputFiles(files.slice(0, 1));
    await phone.waitForSelector('.say.bad', { timeout: 20000 });
    const report = fs.readFileSync(path.join(dir, 'raport.txt'), 'utf8');
    assert.ok(report.includes('PXL_20261221_żółw.jpg: JPG') && report.includes('data w pliku: 2026-12-24 18:05') && report.includes('aparat: Pixel 9') && report.includes('IMG_3.HEIC: HEIC'), report);
    assert.ok(report.includes('zwykły wybór: 3 plików') && report.includes('z miejscem 1'), report);
    assert.ok(!report.includes(new URL(link).hostname) && !report.includes(new URL(link).pathname) && !report.includes('52/'));
    assert.deepEqual(errors, []);
    console.log('OK: próba z telefonem (udawanym)');
  } finally { await browser?.close(); if (run.exitCode === null) run.kill(); fs.rmSync(tmp, { recursive: true, force: true }); }
}
(async () => { for (const [k, f] of Object.entries({ odbior, proba })) if (!process.argv[2] || process.argv[2] === k) await f(); })().catch(e => { console.error(e); process.exit(1); });

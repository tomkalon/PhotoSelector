// Test biblioteki na zmyślonych danych, bez dostępu do zdjęć. Wymaga Node.js, Playwright i Chrome.
const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');
const path = require('node:path');

const ROOT = 'C:\\Zdjęcia';
/** Atrapa programu: działa w przeglądarce, więc nie korzysta z niczego spoza siebie. */
function fake({ kind }) {
  const ROOT = 'C:\\Zdjęcia', DISK = 'E:\\Archiwum';
  const plan = [['Wesele\\Ania i Marek', '2026-07-18', 340, .4, 0], ['Rodzina\\Urodziny Zosi', '2026-07-04', 96, 1, 1], ['Wyjazdy\\Bieszczady', '2026-06-12', 410, 0, 0], ['Wyjazdy\\Gdańsk nocą', '2026-05-30', 74, .7, 1],
    ['Koncert w parku', '2026-05-09', 210, .2, 0], ['Rodzina\\Wielkanoc', '2026-04-05', 58, 1, 0], ['Zima w mieście i bardzo długa nazwa folderu, która się nie mieści', '2025-12-20', 120, 0, 0], ['Portrety', '2025-11-08', 40, .5, 1]];
  const sessions = [], shots = [], cams = ['X-S20', 'NIKON Z5_2', ''], lenses = ['XF35mmF1.4 R', 'NIKKOR Z 40mm f/2', ''];
  const places = kind === 'empty' ? [] : [{ path: ROOT, offline: false }];
  if (kind === 'offline') places.push({ path: DISK, offline: true });
  const marks = {};
  const fill = (root, place, date, n, done, star) => {
    const s = sessions.length, t = Date.parse(date + 'T14:00:00Z') / 1000;
    sessions.push({ id: 100000 + s, root, place, star: !!star, opened: s === 0 ? 50 : s === 3 ? 40 : 0 });
    for (let i = 0; i < n; i++) {
      const id = shots.length + 1, m = i < n * done ? ['keep', 'drop', 'drop', 'edit', 'keep'][i % 5] : null;
      shots.push([id, 'DSCF' + (1000 + i), s, t + i * 40, i % 4 === 2 ? 2 / 3 : 1.5, s % 3 === 1 ? 1 : 0, s % 3 === 1 ? 1 : 0, m, i % 17 === 3, i % 3 ? 40 + i * 7 % 60 : null, 4e7, 3]);
    }
  };
  if (kind === 'many') for (let i = 0; i < 300; i++) fill(`${ROOT}\\Rok ${2016 + i % 10}\\Sesja ${i + 1}`, 0, `${2016 + i % 10}-${String(1 + i % 12).padStart(2, '0')}-10`, 100, i % 3 / 2, i % 40 === 0);
  else if (kind !== 'empty' && kind !== 'loading') plan.forEach(([n, ...x]) => fill(ROOT + '\\' + n, 0, ...x));
  if (kind === 'offline') fill(DISK + '\\Stare lata', 1, '2024-08-01', 60, .3, 0);
  let rev = 1, moved = null, job = null, scan = null, turn = 0, open = null;
  Object.assign(window, { calls: [], T: { sessions, shots, places, bump: () => rev++, job: j => job = j, scan: s => scan = s, moved: m => moved = m } });
  if (kind === 'loading') { places.length = 0; places.push({ path: ROOT, offline: false }); scan = [340, 1200]; }
  const rel = i => ({ rel: 'JPG\\' + shots[i][1] + '.JPG', size: 1e7 });
  window.__TAURI__ = { core: { invoke: async (method, args) => {
    window.calls.push({ method, args });
    if (window.failNext === method) { window.failNext = null; throw new Error('test błędu ' + method); }
    switch (method) {
      case 'initial': return null;
      case 'version': return '0.3.0';
      case 'library': if (!(Number.isInteger(args.rev) && args.rev >= 0)) throw 'zły numer listy: ' + args.rev; return JSON.parse(JSON.stringify({ rev, stamp: 7, data: args.rev !== rev ? { places, sessions, cams, lenses, shots, errors: [] } : null, scan, refreshing: !!scan, job, moved }));
      case 'pick': return window.picked ?? null;
      case 'library_add': { if (places.some(p => p.path === args.path)) return false; places.push({ path: args.path, offline: false }); fill(args.path + '\\Nowa', places.length - 1, '2026-08-01', 12, 0, 0); rev++; return true; }
      case 'library_remove': { places.splice(places.findIndex(p => p.path === args.path), 1); if (!places.length) { sessions.length = shots.length = 0; } rev++; return; }
      case 'library_heart': shots[args.id - 1][8] = args.on; return;
      case 'library_star': sessions.find(s => s.id === args.id).star = args.on; return;
      case 'library_shot': { const x = shots[args.id - 1]; return { session: sessions[x[2]].root, shot: { id: 0, name: x[1], jpg: rel(args.id - 1), raw: { rel: 'RAW\\' + x[1] + '.RAF', size: 3e7 }, settings: { focal: 35, aperture: 1.4, exposure: .004, iso: 400 } } }; }
      case 'library_adopt': { const n = moved.shots; moved = null; rev++; return n; }
      case 'library_forget': moved = null; return;
      case 'transfer_check': { if (args.order.name === 'Portrety') throw 'Taki folder już tu jest. Wybierz go w zakładce „Istniejący folder”.'; const skip = args.order.target == null ? 0 : args.order.ids.filter(id => sessions[shots[id - 1][2]].id === args.order.target).length; return { go: args.order.ids.length - skip, skip, need: args.order.move ? 0 : 4e7 * args.order.ids.length, free: 5e11 }; }
      case 'transfer': {
        const o = args.order, total = o.ids.length; let to = o.target;
        if (to == null) { sessions.push({ id: to = 200000 + sessions.length, root: o.place + '\\' + o.name, place: 0, star: false, opened: 0 }); }
        const at = sessions.findIndex(s => s.id === to);
        job = { name: o.name || 'folder', move: o.move, undo: false, done: 0, total, ended: false, stopped: false, failed: 0, error: null, to, can_undo: false };
        const old = o.ids.map(id => shots[id - 1][2]);
        window.finish = () => { o.ids.forEach(id => { shots[id - 1][2] = at; }); rev++; job = { ...job, done: total, ended: true, can_undo: true }; window.back = () => o.ids.forEach((id, i) => { shots[id - 1][2] = old[i]; }); };
        return;
      }
      case 'transfer_undo': window.back(); rev++; job = { ...job, undo: true, ended: true, can_undo: false }; return;
      case 'transfer_close': job = null; return;
      case 'open': { open = sessions.findIndex(s => s.root === args.path); const list = shots.filter(x => x[2] === open).slice(0, 12).map((x, id) => ({ id, name: x[1], camera: 'X-S20', time: x[3], copies: [], jpg: rel(x[0] - 1), raw: null })); window.list = list; return { root: args.path, shots: list, turn: ++turn, errors: [], marks: {}, legacy: [], gone: [] }; }
      case 'snapshot': return { turn, info: window.list.map(() => ({ sharp: 70, expo: 80, total: 72, noise: 1, clarity: 80, width: 6000, height: 4000, blown: 0, crushed: 0 })), failed: {}, series: window.list.map(x => [x.id]) };
      case 'charts': return { hist: [], map: [], cols: 0 };
      case 'fullscreen': return args.on;
    }
  } } };
}
async function start(browser, kind, size = { width: 1440, height: 900 }) {
  const page = await browser.newPage({ viewport: size }), errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(5000);
  // przy tysiącach zdjęć prawdziwe JPG, jak w programie: SVG przeglądarka rysuje w głównym wątku i strona staje
  const jpgs = kind !== 'many' ? null : (await page.evaluate(() => Array.from({ length: 12 }, (_, i) => {
    const c = document.createElement('canvas'), g = c.getContext('2d'); [c.width, c.height] = i % 4 === 2 ? [600, 900] : [900, 600];
    for (let n = 0; n < 400; n++) { g.fillStyle = `hsl(${i * 30 + n % 40} 35% ${20 + n * 7 % 60}%)`; g.fillRect(n * 97 % c.width, n * 61 % c.height, 160, 120); }
    return c.toDataURL('image/jpeg', .85).split(',')[1];
  }))).map(x => Buffer.from(x, 'base64'));
  await page.route('http://photo.localhost/**', route => {
    const id = +route.request().url().match(/(\d+)(\?\d+)?$/)[1], tall = (id - 1) % 4 === 2 && kind !== 'offline', [w, h] = tall ? [600, 900] : [900, 600], hue = id * 47 % 360;
    if (jpgs) return route.fulfill({ contentType: 'image/jpeg', body: jpgs[(id - 1) % 12] });
    route.fulfill({ contentType: 'image/svg+xml', body: `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><defs><linearGradient id="a" x2="0" y2="1"><stop stop-color="hsl(${hue} 34% 66%)"/><stop offset="1" stop-color="hsl(${(hue + 40) % 360} 30% 26%)"/></linearGradient></defs><rect width="100%" height="100%" fill="url(#a)"/><circle cx="${w * .62}" cy="${h * .4}" r="${h * .16}" fill="hsl(${hue} 50% 80%)"/></svg>` });
  });
  await page.addInitScript(fake, { kind });
  await page.goto(pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href);
  return { page, errors, key: k => page.keyboard.press(k), text: s => page.locator(s).textContent(),
    calls: m => page.evaluate(m => window.calls.filter(c => c.method === m).map(c => c.args), m), at: (f, a) => page.evaluate(f, a),
    shot: async name => { if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.waitForTimeout(450); await page.screenshot({ path: 'target/lib-' + name + '.png' }); } },
    end: async () => { assert.deepEqual(errors, []); await page.close(); } };
}
const go = name => `#library [data-a="${name}"]`;

/** Sesje, wejście do selekcji i powrót, filtry, kolejność, układy i ulubione. */
async function browse(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t;
  await page.waitForSelector('#library .stage h1');
  assert.equal(await text('#library .stage h1'), 'Ania i Marek');
  assert.ok((await text('#library .stage')).includes('Ostatnia selekcja') && (await text('#library .stage')).includes('Zostało 204'));
  assert.ok(await page.locator('header').isHidden() && await page.locator('#work').isHidden());
  await shot('scena');
  // taśma i strzałki zmieniają scenę, Enter otwiera
  assert.deepEqual(await page.locator('#library .t b').first().textContent(), 'Ania i Marek');
  await key('ArrowRight');
  assert.equal(await text('#library .stage h1'), 'Urodziny Zosi');
  await key('ArrowLeft');
  await page.click('#library .stage .main');
  await page.waitForSelector('#strip,#stage .photo');
  assert.deepEqual((await calls('open')).at(-1), { path: ROOT + '\\Wesele\\Ania i Marek', session: true });
  assert.ok(await page.locator('#library').isHidden() && await page.locator('header').isVisible());
  assert.equal(await text('#folder'), 'Ania i Marek');
  const before = (await calls('library_star')).length;
  await key('h');
  assert.equal((await calls('library_star')).length, before);
  await key('k');
  await key('Escape');
  await page.waitForSelector('#library .stage h1');
  assert.equal((await calls('mark')).length, 1);
  // skróty selekcji nie działają w bibliotece
  await key('k'); await key('Delete');
  assert.equal((await calls('mark')).length, 1);

  // serduszko na sesji i kolejność
  await page.click('#library .stage .heart');
  assert.deepEqual((await calls('library_star')).at(-1), { id: 100000, on: true });
  await page.click(go('menu:sort'));
  await shot('kolejnosc');
  await page.click(go('sort:name'));
  assert.deepEqual((await page.locator('#library .t b').allTextContents()).slice(0, 3), ['Ania i Marek', 'Bieszczady', 'Gdańsk nocą']);
  await page.click(go('menu:sort')); await page.click(go('way:1'));
  assert.ok((await page.locator('#library .t b').first().textContent()).startsWith('Zima'));
  await page.click(go('menu:sort')); await page.click(go('sort:date'));
  // filtry: włączony widać i da się wyłączyć jednym kliknięciem
  await page.click(go('menu:cam')); await page.click(go('filter:cam:NIKON Z5_2'));
  assert.equal(await page.locator('#library .t').count(), 3);
  await page.click(go('filter:open:1'));
  assert.equal(await page.locator('#library .t').count(), 2);
  await shot('filtry');
  await page.click(go('wipe'));
  assert.equal(await page.locator('#library .t').count(), 8);
  await page.click(go('menu:more')); await shot('wiecej');
  await page.click(go('filter:date:2025-'));
  assert.equal(await page.locator('#library .t').count(), 2);
  await page.click(go('filter:open:1')); await page.click(go('menu:mark')); await page.click(go('filter:mark:edit')); await page.click(go('menu:cam')); await page.click(go('filter:cam:X-S20'));
  assert.ok((await text('#library .lempty')).includes('Nic nie pasuje'));
  await shot('brak');
  await page.click('#library .lempty .main');

  // oś czasu: miesiące, nazwy, foldery
  await page.click(go('layout:wall'));
  assert.equal(await page.locator('#library .k').count(), 8);
  await shot('os');
  assert.equal(await page.locator('#library .rail [data-m]').count(), 6);
  await page.click(go('month:2025-12'));
  assert.ok(await page.locator('#library .k[data-id="100006"]').isVisible());
  await page.click(go('rail:names')); await shot('nazwy');
  assert.equal(await page.locator('#library .n').count(), 8);
  await page.click(go('rail:dirs')); await shot('foldery');
  await page.click(go(`filter:dir:${ROOT}\\\\Wyjazdy`.replace(ROOT, 'C:\\\\Zdjęcia')));
  assert.equal(await page.locator('#library .k').count(), 2);
  await page.click(go('wipe'));
  await at(() => { document.activeElement.blur(); document.querySelector('#library .scroll').scrollTop = 0; });
  await key('ArrowDown'); await key('ArrowRight');
  assert.ok(await at(() => document.activeElement.matches('.k>.hit')));

  // ulubione: zdjęcia i sesje; odznaczone zostaje na miejscu do wyjścia z widoku
  await key('3');
  await shot('ulubione');
  assert.equal(await page.locator('#library .duo .k').count(), 4);
  const favs = await at(() => B.shown.length);
  await page.locator('#library .ph .fv').first().click();
  assert.equal(await at(() => B.shown.length), favs);
  assert.equal((await calls('library_heart')).at(-1).on, false);
  await key('1'); await key('3');
  assert.equal(await at(() => B.shown.length), favs - 1);
  // nieudany zapis cofa serduszko i widać dlaczego
  await at(() => { window.failNext = 'library_heart'; });
  await page.locator('#library .ph .fv').first().click();
  await page.waitForFunction(() => document.querySelector('#message').textContent.includes('test błędu library_heart'));
  assert.ok(await page.locator('#library .ph .fv').first().evaluate(e => e.classList.contains('on')));
  await page.click('#dismiss');
  // wybrany układ zostaje po ponownym uruchomieniu
  await page.reload();
  await page.waitForSelector('#library .k');
  assert.deepEqual(await at(() => [B.layout, B.rail, B.view]), ['wall', 'dirs', 'sessions']);
  // ustawienia: foldery biblioteki
  await page.click(go('tools'));
  await shot('ustawienia');
  await at(() => { window.picked = 'D:\\Karta'; });
  await page.click(go('add'));
  await page.waitForFunction(() => B.sessions.length === 9);
  await page.click(go('tools'));
  await page.click('[data-place="D:\\\\Karta"]');
  await page.waitForFunction(() => B.places.length === 1);
  // błąd otwierania sesji zostawia bibliotekę na ekranie
  await key('Escape');
  await at(() => { window.failNext = 'open'; });
  await page.locator('#library .hero .main').click();
  await page.waitForFunction(() => document.querySelector('#message').textContent.includes('test błędu open'));
  assert.ok(await page.locator('#library').isVisible());
  await t.end();
}

/** Zdjęcia: wirtualna lista, podgląd, zaznaczanie i dodawanie do folderu. */
async function photos(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t;
  await page.waitForSelector('#library .stage h1');
  await key('2');
  await page.waitForSelector('#library .ph');
  assert.ok(await page.locator('#library .ph').count() < 120);
  await shot('zdjecia');
  // rzędy mają pełną szerokość i nic nie nachodzi
  assert.ok(await at(() => F.items.every(i => i.rows.slice(0, -1).every(r => Math.abs(r.photos.reduce((w, p) => w + p.ratio * r.h, i.gap * (r.photos.length - 1)) - flowBox.clientWidth) < 1))));
  // skok do miesiąca, podgląd, strzałki, powrót w to samo miejsce
  await page.click(go('month:2026-05'));
  const top = await at(() => scroller.scrollTop);
  assert.ok(top > 1000);
  const first = await at(() => [...document.querySelectorAll('#library .ph')].find(c => c.getBoundingClientRect().top > 200).dataset.p);
  await page.click(`#library .ph[data-p="${first}"] .hit`);
  assert.ok(await page.locator('#look').isVisible());
  await page.waitForFunction(() => document.querySelector('#look .who').textContent.includes('f/1,4'));
  await shot('podglad');
  await key('ArrowRight');
  assert.equal(await at(() => B.look.id), +first + 1);
  await key('h');
  assert.equal((await calls('library_heart')).at(-1).id, +first + 1);
  await key(' ');
  await page.waitForFunction(() => document.querySelector('#look .exact')?.style.width === '900px' || document.querySelector('#look .exact')?.style.width === '600px');
  await key(' ');
  // szybkie zamknięcie i otwarcie nie może zostawić pustego podglądu
  await at(() => { const id = B.look.id; look.close(); openLook(id); });
  await page.waitForTimeout(100);
  assert.equal(await page.locator('#look .fine').count(), 1);
  await key('ArrowLeft'); await key('Escape');
  assert.ok(await page.locator('#look').isHidden());
  assert.equal(await at(() => scroller.scrollTop), top);
  assert.equal(await at(() => document.activeElement.closest('.ph')?.dataset.p), first);
  // z podglądu do selekcji tego zdjęcia i z powrotem w to samo miejsce
  await key('Enter');
  await key('Enter');
  await page.waitForSelector('#stage .photo');
  const name = await at(id => B.byId.get(+id).name, first);
  assert.ok((await text('#stage .cap')).includes(name));
  await page.click('#pick');
  await page.waitForSelector('#library .ph');
  assert.equal(await at(() => scroller.scrollTop), top);

  // zaznaczanie: spacja, Shift i kliknięcie zakresu, cała sesja
  await at(id => focusPhoto(+id), first);
  await key(' ');
  assert.equal(await at(() => B.picked.size), 1);
  await page.locator(`#library .ph[data-p="${+first + 3}"] .hit`).click({ modifiers: ['Shift'] });
  assert.equal(await at(() => B.picked.size), 4);
  await shot('zaznaczone');
  await key('Control+a');
  assert.equal(await at(() => B.picked.size), 1348);
  await key('Escape');
  assert.equal(await at(() => B.picked.size), 0);
  await page.locator('#library .many').first().click();
  const n = await at(() => B.picked.size);
  assert.ok(n > 50);
  // okno: domyślnie nowy folder i przenoszenie
  await page.click(go('into'));
  assert.ok(await page.locator('#intoGo').isDisabled());
  await page.fill('#intoName', 'Portrety');
  await page.waitForFunction(() => document.querySelector('#intoSaid').textContent.includes('już tu jest'));
  assert.ok(await page.locator('#intoGo').isDisabled());
  await page.fill('#intoName', 'Najlepsze');
  await page.waitForSelector('#intoGo:enabled');
  await shot('okno');
  assert.ok((await text('#intoGo')).startsWith('Przenieś ' + n));
  await page.click('#intoCopy');
  await page.waitForFunction(() => document.querySelector('#intoSaid').textContent.includes('Zajmą'));
  await page.click('#intoOld');
  assert.ok(await page.locator('#intoGo').isDisabled());
  await shot('okno2');
  await page.click('#intoNew'); await page.click('#intoMove');
  await page.click('#intoPlaces button >> nth=1');
  await page.waitForSelector('#intoGo:enabled');
  await key('2'); // skróty biblioteki nie działają pod oknem
  await page.click('#intoGo');
  const sent = (await calls('transfer')).at(-1).order;
  assert.deepEqual([sent.move, sent.name, sent.place, sent.ids.length, sent.target], [true, 'Najlepsze', ROOT + '\\Rodzina', n, null]);
  await page.waitForFunction(() => document.querySelector('#library .slot')?.textContent.includes('Przenoszenie'));
  await at(() => T.job({ ...B.job, done: 40 }));
  await shot('trwa');
  // w trakcie można dalej pracować
  await key('1'); await key('2');
  await at(() => window.finish());
  await page.waitForFunction(() => document.querySelector('#library .slot')?.textContent.includes('Przeniesiono'));
  await shot('gotowe');
  await page.click(go('undojob'));
  await page.waitForFunction(() => document.querySelector('#library .slot')?.textContent.includes('Cofnięto'));
  await page.click(go('closejob'));
  assert.equal(await page.locator('#library .slot').count(), 0);
  await t.end();
}

/** Trudne stany i małe okno. */
async function states(browser) {
  let t = await start(browser, 'empty');
  await t.page.waitForSelector('#library .lempty h2');
  assert.ok((await t.text('#library .lempty')).includes('Dodaj folder ze zdjęciami'));
  await t.shot('pusta');
  await t.at(() => { window.picked = 'D:\\Zdjęcia'; });
  await t.page.click('#library .lempty .main');
  await t.page.waitForSelector('#library .stage h1');
  await t.end();
  t = await start(browser, 'loading');
  await t.page.waitForFunction(() => document.querySelector('#library .lempty')?.textContent.includes('340 z 1200'));
  await t.shot('wczytywanie');
  await t.at(() => T.scan(null));
  await t.page.waitForFunction(() => document.querySelector('#library .lempty')?.textContent.includes('Nie ma tu zdjęć'));
  await t.end();
  t = await start(browser, 'offline');
  await t.page.waitForSelector('#library .stage h1');
  await t.page.locator('#library .t', { hasText: 'Stare lata' }).click();
  assert.ok(await t.page.locator('#library .stage .main').isDisabled());
  await t.key('Enter');
  assert.equal((await t.calls('open')).length, 0);
  assert.ok((await t.text('#library .stage .main')).includes('Dysk odłączony'));
  await t.shot('odlaczony');
  // dysk jest, ale folderu na nim nie ma
  await t.at(async () => { T.places[1].gone = true; T.bump(); await again(); });
  assert.ok((await t.text('#library .stage .main')).includes('Brak folderu') && await t.page.locator('#library .stage .main').isDisabled());
  assert.ok(!(await t.text('#library')).includes('Dysk odłączony'));
  await t.shot('brak');
  await t.end();
}
/** Zdjęcia przeniesione w Eksploratorze: ostrzeżenie, lista i zgoda. */
async function moved(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t;
  await page.waitForSelector('#library .stage h1');
  assert.ok(await page.locator('#moved').isHidden());
  const tell = async (shots, places = []) => { await at(a => T.moved({ shots: a.shots, rows: [['C:\\Zdjęcia\\Las', 'C:\\Zdjęcia\\Wyjazdy\\Las 2026', a.shots - 2], ['C:\\Zdjęcia\\Koncert w parku', 'C:\\Zdjęcia\\Koncerty\\W parku', 2]], unclear: 3, places: a.places }), { shots, places }); await page.click(go('tools')); await page.click('#libRefresh'); await page.waitForSelector('#moved:visible'); await key('Escape'); };
  await tell(14);
  assert.ok((await text('#movedText')).includes('14') && (await text('#movedText')).includes('Pliki zostaną tam, gdzie są'));
  await shot('przeniesione');
  await page.click('#movedShow');
  assert.ok((await text('#movesList')).includes('Zdjęcia › Wyjazdy › Las 2026') && (await text('#movesMore')).includes('3'));
  await shot('przeniesione2');
  await key('2'); // skróty biblioteki nie działają pod oknem
  await key('Escape');
  assert.ok(await page.locator('#moves').isHidden() && await at(() => B.view) === 'sessions');
  // „Nie teraz” chowa tylko to samo pytanie, a bez zgody nic się nie dzieje
  await page.click('#movedLater');
  assert.ok(await page.locator('#moved').isHidden());
  assert.deepEqual([await calls('library_adopt'), await calls('library_forget')], [[], []]);
  await tell(20, ['D:\\Stare']);
  await at(() => { window.failNext = 'library_adopt'; });
  await page.click('#movedYes');
  await page.waitForFunction(() => $('message').textContent.includes('test błędu library_adopt'));
  assert.ok(await page.locator('#moved').isVisible());
  await page.click('#movedShow');
  assert.ok((await text('#movesMore')).includes('D:\\Stare'));
  await page.click('#movesYes');
  await page.waitForFunction(() => $('message').textContent.includes('Zaktualizowano'));
  assert.ok(await page.locator('#moved').isHidden() && await page.locator('#moves').isHidden());
  await tell(5);
  await page.click('#movedShow'); await page.click('#movesForget');
  await page.waitForSelector('#moved', { state: 'hidden' });
  assert.equal((await calls('library_forget')).length, 1);
  await page.setViewportSize({ width: 900, height: 600 });
  await tell(15); await shot('male-przeniesione');
  const apart = () => at(() => document.querySelector('#library .stage h1').getBoundingClientRect().top >= document.querySelector('#library nav.bar').getBoundingClientRect().bottom);
  assert.ok(await apart());
  await page.click('#dismiss'); await shot('male-przeniesione2'); assert.ok(await apart());
  assert.ok(await at(() => document.body.scrollWidth <= 900 && $('moved').getBoundingClientRect().bottom <= document.querySelector('#library').getBoundingClientRect().top + 1));
  await t.end();
}
async function small(browser) {
  const t = await start(browser, 'normal', { width: 900, height: 600 }), { page, key, at, shot } = t;
  await page.waitForSelector('#library .stage h1');
  const fits = async what => {
    const out = await at(() => [...document.querySelectorAll('#library button,#into[open] button,#into[open] input,#look[open] button')].filter(b => b.offsetParent && !b.closest('.tape,.scroll,.years,.scale,.pickl') && getComputedStyle(b).visibility !== 'hidden').map(b => [b.getBoundingClientRect(), b.textContent || b.title]).filter(([r]) => r.left < -1 || r.top < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1).map(x => x[1]));
    assert.deepEqual(out, [], what);
    // paski nie mogą zachodzić na siebie
    const hit = await at(() => { const b = [...document.querySelectorAll('#library .bar,#library .stage h1,#library .stage .main')].filter(x => x.offsetParent && !x.closest('.scroll')), out = []; b.forEach((x, i) => b.slice(i + 1).forEach(y => { const p = x.getBoundingClientRect(), q = y.getBoundingClientRect(); if (!x.contains(y) && !y.contains(x) && Math.min(p.right, q.right) - Math.max(p.left, q.left) > 2 && Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top) > 2) out.push(x.textContent.slice(0, 30) + ' / ' + y.textContent.slice(0, 30)); })); return out; });
    assert.deepEqual(hit, [], what);
  };
  for (const layout of ['scene', 'wall']) {
    await page.click(go('layout:' + layout));
    for (const [k, name] of [['1', 'sesje'], ['2', 'zdjecia'], ['3', 'ulubione']]) {
      if (layout === 'wall' && k === '3') continue;
      await key(k); await shot(`male-${layout}-${name}`); await fits(layout + ' ' + name);
      if (k === '3') await key('1');
    }
    await key('1');
  }
  await key('2'); await key('Control+a'); await shot('male-zaznaczone'); await fits('zaznaczone');
  await page.click(go('into')); await page.fill('#intoName', 'Nowy'); await shot('male-okno'); await fits('okno');
  await key('Escape'); await key('Escape');
  await page.locator('#library .ph .hit').first().click(); await shot('male-podglad'); await fits('podgląd');
  await t.end();
}
/** 30 tysięcy zdjęć: w oknie jest tylko to, co widać, a przewijanie nie przycina. */
async function many(browser) {
  const t = await start(browser, 'many'), { page, key, at, shot } = t;
  await page.waitForSelector('#library .stage h1', { timeout: 15000 });
  await key('2');
  await page.waitForSelector('#library .ph');
  await shot('duzo');
  const cost = await at(async () => {
    const out = {}, time = (n, f) => { const s = performance.now(); f(); out[n] = Math.round(performance.now() - s); };
    time('rysowanie', renderLib);
    time('filtr', () => { B.f = { fav: '1' }; renderLib(); });
    time('bez filtra', () => { B.f = {}; renderLib(); });
    time('wszystkie', () => { ACTS.all(); renderLib(); });
    B.picked.clear(); renderLib();
    let worst = 0;
    for (let i = 1; i <= 40; i++) { scroller.scrollTop = scroller.scrollHeight * i / 40; const s = performance.now(); fill(); worst = Math.max(worst, performance.now() - s); await new Promise(requestAnimationFrame); }
    return { ...out, przewijanie: Math.round(worst), kafelki: document.querySelectorAll('#library .ph').length };
  });
  console.log('30 000 zdjęć, w ms:', JSON.stringify(cost));
  assert.ok(cost.kafelki < 200 && Object.values(cost).every(v => v < 1000));
  await key('1');
  await page.click(go('layout:wall')); await shot('duzo-os');
  await t.end();
}

(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: true });
  const all = { browse, photos, states, moved, small, many }, wanted = process.argv.slice(2);
  try {
    const done = await Promise.allSettled(Object.entries(all).filter(([n]) => !wanted.length || wanted.includes(n)).map(async ([n, f]) => { try { await f(browser); } catch (e) { e.message = n + ': ' + e.message; throw e; } }));
    const bad = done.filter(d => d.status === 'rejected');
    for (const b of bad) console.error(b.reason.stack.split('\n').filter(l => !/^\s+[\[-]|waiting|retrying/.test(l)).slice(0, 14).join('\n') + '\n');
    if (bad.length) process.exitCode = 1; else console.log('OK: biblioteka (atrapa)');
  } finally { await browser.close(); }
})().catch(err => { console.error(err); process.exitCode = 1; });

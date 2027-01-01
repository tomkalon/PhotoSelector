// Test interfejsu bez dostępu do katalogu zdjęć. Wymaga Node.js, Playwright i Chrome.
// Zdjęcia bieżącej serii od najlepszego: w krótkiej serii wybrane jest duże, a reszta wokół niego.
const { chromium } = require('playwright');
const { runParts, visit, WAIT } = require('./parts.cjs');
const assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');
const path = require('node:path');
const fs = require('node:fs');

/** Foldery w pasku kafelków: zwijanie, przeciąganie, okno folderu, cofnięcie usunięcia i pamięć. */
async function onTheWeb(page, { key, text, calls, slide }) {
  const shot = async name => { if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.waitForTimeout(300); await page.screenshot({ path: `target/${name}.png` }); } };
  await key('b'); await page.click('[data-kind=fx]');
  // plamy: rodzaj i trzy suwaki, a siła presetu osłabia je bez zmiany ich liczby
  await page.click('[data-fx="fx:stain"]'); await page.click('[data-fxkind=water]'); await slide('fx-power', .8);
  assert.deepEqual(await page.evaluate(() => { const e = lookOf({ ...L, strength: .5 }).effects.stain; return [e.kind, e.amount, e.size, e.power]; }), ['water', .5, .5, .4]);
  assert.deepEqual(await page.locator('.modes.fit .h').evaluateAll(b => b.filter(x => x.scrollWidth > x.clientWidth).map(x => x.textContent)), []);
  await shot('plamy');
  await page.click('[data-fx="fx:dust"]'); await slide('fx-size', .9);
  assert.equal(await page.evaluate(() => looked().effects.dust.size), .9);
  await page.click('[data-tick=dust]');
  // menu obok „Zapisz kopię”: mówi, czy będzie co prześwitywać, i zamyka się klawiszem Esc albo klikiem obok
  await page.click('#webOpen');
  assert.ok((await text('#webNote')).includes('wypełnia cały'));
  await key('Escape'); assert.ok(await page.locator('#webMenu').isHidden() && await page.locator('#light').isVisible());
  await page.click('[data-fx="fx:frame"]'); await page.click('[data-fxkind=deckle]');
  for (const [w, h] of [[1440, 900], [900, 600]]) {
    await page.setViewportSize({ width: w, height: h });
    await page.click('#webOpen');
    assert.ok((await text('#webNote')).includes('będzie przezroczyste'));
    assert.ok(await page.evaluate(() => { const r = $('webMenu').getBoundingClientRect(), c = $('lightCopy'); return r.top >= 0 && r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && c.scrollWidth <= c.clientWidth && document.elementFromPoint(r.left + 40, r.top + 30).closest('#webMenu'); }), 'menu zapisu ' + w);
    await shot('na-strone-' + w);
    await page.click('#lightName'); assert.ok(await page.locator('#webMenu').isHidden());
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  // zapis idzie z tym, co widać, a korekta zostaje otwarta i zdjęcie się nie zmienia
  const other = (await calls('approve')).length + (await calls('set_edits')).length;
  await page.click('#webOpen'); await page.click('[data-side="1600"]');
  await page.evaluate(() => { window.hold = new Promise(r => { window.letGo = r; }); }); await page.click('[data-web=webp]');
  assert.ok((await text('#webSaid')).includes('Zapisuję plik WebP') && await page.locator('#lightKeep').isDisabled());
  await page.evaluate(() => window.letGo()); await page.waitForSelector('#webShow');
  const { format, side, edit } = (await calls('export')).at(-1).args ?? (await calls('export')).at(-1);
  assert.deepEqual([format, side, edit.effects.frame.kind, edit.effects.stain.kind, edit.effects.dust], ['webp', 1600, 'deckle', 'water', undefined]);
  assert.ok((await text('#webSaid')).includes('Zapisano A.webp: 1600 × 1090 px, 812 kB') || (await text('#webSaid')).includes('Zapisano A.webp: 1600 × 1090 px, 813 kB'));
  await shot('na-strone-zapisane');
  await page.click('#webShow'); assert.equal((await calls('export_show')).length, 1);
  // rezygnacja w oknie zapisu i błąd niczego nie psują, a rozmiar jest zapamiętany
  await page.evaluate(() => { window.cancel = true; }); await page.click('#webOpen'); await page.click('[data-web=png]');
  await page.waitForFunction(() => !L.wait); assert.ok(await page.locator('#webSaid').isHidden());
  await page.evaluate(() => { window.cancel = false; window.fail = true; }); await page.click('#webOpen'); await page.click('[data-web=png]');
  await page.waitForFunction(() => document.querySelector('#webSaid').textContent.includes('test pliku na stronę')); assert.ok(await page.locator('#webShow').isHidden());
  await page.evaluate(() => { window.fail = false; });
  assert.equal(await page.evaluate(() => JSON.parse(localStorage.getItem('settings')).side), 1600);
  assert.equal((await calls('approve')).length + (await calls('set_edits')).length, other);
  await page.click('[data-kind=lut]'); await key('Escape');
  // plamy i nowe style dochodzą raz do folderów ułożonych w starszej wersji
  const fresh = ['forest,meadow,golden', 'rust,noon'];
  assert.deepEqual(await page.evaluate(() => {
    const had = localStorage.getItem('settings'), now = S.folders, see = change => { const o = JSON.parse(had); change(o); localStorage.setItem('settings', JSON.stringify(o)); S.folders = structuredClone(FOLDERS); recall(); return [...S.folders.fx.list, ...S.folders.lut.list].map(f => f.ids.join()); };
    const old = [{ name: 'Moje', ids: ['fx:grain', 'fx:paper', 'fx:frame'] }], luts = [{ name: 'Moje', ids: ['film', 'mono'] }];
    const r = [undefined, 1, 2, 3, 4].map(met => see(o => { o.met = met; o.folders.fx.list = old; o.folders.lut.list = luts; }));
    localStorage.setItem('settings', had); S.folders = now; return r;
  }), [['fx:grain,fx:paper,fx:stain,fx:frame', 'film,negative,mono,plain,silver', ...fresh], ['fx:grain,fx:paper,fx:frame', 'film,negative,mono,plain,silver', ...fresh], ['fx:grain,fx:paper,fx:frame', 'film,mono,plain,silver', ...fresh], ['fx:grain,fx:paper,fx:frame', 'film,mono', ...fresh], ['fx:grain,fx:paper,fx:frame', 'film,mono']]);
  // dawne foldery presetów łączą się raz w „Retro”, a własny folder i własny kafelek zostają
  assert.deepEqual(await page.evaluate(() => {
    const had = localStorage.getItem('settings'), now = S.folders, was = [['Kolorowe', 'album,instant,own'], ['Moje', 'slide,rain'], ['Czarno-białe', 'drawer,report']].map(([name, ids]) => ({ name, ids: ids.split(',').map(i => 'preset:' + i) }));
    const see = (met, list) => { const o = JSON.parse(had); o.met = met; o.folders.preset.list = structuredClone(list); o.folders.lut.list = [{ name: 'Naturalne', ids: ['film'] }]; localStorage.setItem('settings', JSON.stringify(o)); S.folders = structuredClone(FOLDERS); recall(); return [...S.folders.preset.list, S.folders.lut.list[0]].map(f => f.name + ' ' + f.ids.join().replaceAll('preset:', '')); };
    const r = [see(3, was), see(3, was.slice(1, 2)), see(4, was.slice(0, 1))];
    localStorage.setItem('settings', had); S.folders = now; return r;
  }), [['Retro album,instant,own,lexicon,drawer,report', 'Moje slide,rain', 'Natura summer,sunset', 'Street depot,market', 'Na co dzień film'], ['Moje slide,rain', 'Natura summer,sunset', 'Street depot,market', 'Na co dzień film'], ['Kolorowe album,instant,own', 'Naturalne film']]);
}

async function folders(page, row, drag, usual) {
  const names = () => page.locator('.fold .tab span').allTextContents(), saved = () => page.evaluate(() => JSON.parse(localStorage.getItem('settings')).folders.lut), tall = async () => (await page.locator('#looks').boundingBox()).height;
  const before = await tall();
  // zwinięty folder pokazuje zawartość na jednym kafelku i nie rusza wysokości paska
  await page.click('.fold[data-n="1"] .tab [data-fold]');
  assert.deepEqual([await row(), await page.locator('.pile').count(), await page.locator('.pile [data-at]').count(), await tall()], [['', 'warm', 'retro', 'forest', 'meadow', 'golden', 'rust', 'noon', 'cool', 'faded', 'mono', 'plain', 'silver'], 1, 4, before]);
  assert.equal((await saved()).list[1].shut, true);
  // kafelek upuszczony na zwinięty folder trafia do środka, a w otwartym staje tam, gdzie kreska
  await drag('[data-look=warm]', '.pile');
  assert.deepEqual((await saved()).list.map(f => f.ids.length), [1, 5, 3, 2, 5]);
  await page.click('.pile');
  assert.deepEqual(await row(), ['', 'retro', 'film', 'negative', 'portrait', 'bold', 'warm', 'forest', 'meadow', 'golden', 'rust', 'noon', 'cool', 'faded', 'mono', 'plain', 'silver']);
  await drag('[data-look=warm]', '[data-look=retro]', -20);
  assert.deepEqual([await row(), await page.evaluate(() => L.c.style)], [usual, '']);
  await drag('.fold[data-n="2"] .tab [data-fold]', '.fold[data-n="0"]', -60);
  assert.deepEqual(await names(), ['Natura', 'Ciepłe', 'Na co dzień', 'Street', 'Stonowane']);
  // nowy folder: nazwa, zaznaczenie i kafelek zabrany z innego folderu
  await page.click('[data-strip=new]');
  await page.fill('#folderName', 'Moje <b>'); await page.click('[data-pick=film]'); await page.click('[data-pick=mono]');
  assert.equal(await page.locator('#folderCount').textContent(), 'Zaznaczone: 2');
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/folder.png' });
  await page.press('#folderName', 'Enter');
  assert.deepEqual([await names(), (await saved()).list.at(-1).ids, (await saved()).list[0].ids], [['Natura', 'Ciepłe', 'Na co dzień', 'Street', 'Stonowane', 'Moje <b>'], ['film', 'mono'], ['forest', 'meadow', 'golden']]);
  // usunięty folder oddaje kafelki, a „Cofnij” przywraca wszystko
  await page.hover('.fold[data-n="5"]'); await page.click('[data-foldedit="5"]'); await page.click('#folderDrop');
  assert.deepEqual([await names(), (await row()).slice(-2)], [['Natura', 'Ciepłe', 'Na co dzień', 'Street', 'Stonowane', 'Bez folderu'], ['film', 'mono']]);
  await page.click('#lutUndo');
  assert.equal((await names()).at(-1), 'Moje <b>');
  // sześć półek w dwóch rzędach, a obok cztery małe ikony; menu wczytywania mieści się w oknie
  const size = page.viewportSize();
  for (const low of [false, true]) for (const [w, h] of [[900, 600], [1440, 900]]) {
    await page.setViewportSize({ width: w, height: h }); await page.evaluate(l => { S.low = l; drawLight(); }, low);
    await page.click('#addOpen');
    assert.deepEqual(await page.evaluate(() => {
      const rows = s => { const by = new Map(); for (const b of document.querySelectorAll(s)) { const r = b.getBoundingClientRect(); by.set(r.top, [...by.get(r.top) ?? [], b.textContent.trim() || b.title]); } return [...by.values()].map(r => r.length); };
      const r = $('addMenu').getBoundingClientRect(), k = $('looks').getBoundingClientRect(), v = $('lookView').getBoundingClientRect(), n = $('lookKinds').getBoundingClientRect();
      return [rows('#lookKinds button'), rows('#lookView button'), r.top >= 0 && r.left >= 0 && r.right <= innerWidth, v.bottom <= k.bottom && v.right <= k.right && n.bottom <= k.bottom, !!document.elementFromPoint(r.left + 40, r.top + 30).closest('#addMenu')];
    }), [[3, 3], [2, 2], true, true, true], `półki ${w} ${low}`);
    if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: `target/dodaj-${w}-${low ? 'nisko' : 'wysoko'}.png` });
    await page.keyboard.press('Escape'); assert.ok(await page.locator('#addMenu').isHidden() && await page.locator('#light').isVisible());
  }
  await page.setViewportSize(size); await page.evaluate(() => { S.low = false; drawLight(); $('lookTiles').scrollLeft = 0; });
  assert.deepEqual(await page.locator('#lookKinds button span').allTextContents(), ['LUT-y', 'Presety', 'Efekty', 'Papier', 'Podpis', 'Tło']);
  // Esc zamyka samo okno folderu, a niższy pasek jest naprawdę niższy i zapamiętany
  await page.click('[data-strip=new]'); await page.keyboard.press('Escape');
  assert.ok(await page.locator('#folderBox').isHidden() && await page.locator('#light').isVisible());
  await page.click('[data-strip=low]');
  assert.ok(await tall() < before - 30 && await page.evaluate(() => JSON.parse(localStorage.getItem('settings')).low));
  await page.click('[data-strip=low]');
  // zepsute ustawienia nie psują paska, a przywrócenie domyślnych nie kasuje folderów
  assert.deepEqual(await page.evaluate(() => { const old = localStorage.getItem('settings'); localStorage.setItem('settings', JSON.stringify({ met: 4, folders: { lut: { list: [{ name: 'A', ids: ['warm', 'warm', 5] }, { ids: [] }, { name: 'B', ids: ['warm', 'x'] }] }, fx: 7 }, shelf: 'zle' })); recall(); const out = [S.folders.lut.list.map(f => f.ids), S.folders.fx.list.length, S.shelf]; localStorage.setItem('settings', old); recall(); return out; }), [[['warm'], ['x']], 2, 'lut']);
  await page.evaluate(() => { S.folders = structuredClone(FOLDERS); remember(); drawLight(); });
}

/** Historia zmian i powiększenie w Korekcie. */
async function history(page, key, slide) {
  const what = () => page.evaluate(() => { settleStep(); return [L.steps.map(s => s.what + (s.how && ': ' + s.how)), L.step]; }), look = () => page.evaluate(() => [L.c.style, L.c.warm]);
  await page.evaluate(() => { window.past = []; S.edits = {}; Object.assign(S, structuredClone(DEFAULTS)); });
  await key('b'); await page.waitForFunction(() => L.looks);
  await page.click('[data-look=retro]'); await what();
  // ruch jednego suwaka to jeden krok
  for (const v of [.1, .2, .3]) { await slide('color-warm', v); await what(); }
  await page.click('[data-look=cool]');
  assert.deepEqual(await what(), [['Oryginał: zdjęcie bez korekty', 'Styl: Retro', 'Ciepło: 0 → +30', 'Styl: Chłodny: zamiast: Retro'], 3]);
  await key('Control+z'); assert.deepEqual(await look(), ['retro', .3]);
  await page.click('#stepUndo'); assert.deepEqual(await look(), ['retro', 0]);
  assert.ok((await page.locator('#colorAbout').textContent()).includes('Cofnięto: Ciepło'));
  await key('Control+y'); assert.deepEqual(await look(), ['retro', .3]);
  // okno: powrót do dowolnego kroku od razu widać, a Esc zamyka tylko okno
  await page.click('#pastOpen');
  assert.deepEqual([await page.locator('#pastAll button').count(), await page.locator('#pastAll .later').count(), await page.locator('#pastAll b').first().textContent()], [4, 1, 'Styl: Chłodny']);
  await page.click('#pastAll [data-step="0"]'); assert.deepEqual(await look(), ['', 0]);
  await page.click('#pastAll [data-step="3"]'); assert.deepEqual(await look(), ['cool', .3]);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/historia.png' });
  await key('Escape');
  assert.ok(await page.locator('#past').isHidden() && await page.locator('#light').isVisible());
  // wyzerowanie też jest krokiem, a nowa zmiana po cofnięciu zastępuje cofnięte
  await page.click('#lightZero'); assert.equal((await what())[0].at(-1), 'Wyzerowany kolor');
  await key('Control+z'); await key('Control+z'); await page.click('[data-look=mono]');
  assert.deepEqual((await what())[0].slice(-2), ['Ciepło: 0 → +30', 'Styl: Czarno-biały: zamiast: Retro']);
  // powiększenie: klik w zdjęcie, przesuwanie, oryginał w tym samym miejscu i Esc
  const part = () => page.evaluate(() => window.calls.filter(c => c.method === 'light_part').at(-1).args), b = await page.locator('#lightArea').boundingBox();
  await page.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
  await page.waitForFunction(() => L.parts.edit);
  assert.deepEqual([await page.locator('#lightZoom [aria-pressed=true]').innerText(), (await part()).color.style, (await part()).bare], ['100%', 'mono', false]);
  const mid = [b.x + b.width / 2, b.y + b.height / 2];
  const hand = () => page.evaluate(() => getComputedStyle(document.querySelector('#lightArea')).cursor);
  assert.equal(await hand(), 'grab'); await page.keyboard.down('Control'); assert.equal(await hand(), 'zoom-in');
  await page.mouse.click(...mid); await page.keyboard.up('Control'); assert.deepEqual([await page.evaluate(() => L.zoom.k), await hand()], [2, 'grab']);
  await page.mouse.click(...mid); assert.equal(await page.evaluate(() => L.zoom), null); await page.mouse.click(...mid); await page.waitForFunction(() => L.parts.edit && L.zoom.k === 1);
  const from = await page.evaluate(() => L.zoom.x);
  await page.mouse.move(b.x + 200, b.y + 200); await page.mouse.down(); await page.mouse.move(b.x + 100, b.y + 200, { steps: 3 }); await page.mouse.up();
  assert.ok(Math.abs(await page.evaluate(() => L.zoom.x) - from - 100 / 6000) < .002);
  await page.focus('#light'); await page.keyboard.down(' '); await page.waitForFunction(() => L.parts.bare); await page.keyboard.up(' ');
  assert.equal((await part()).bare, true);
  await page.click('[data-scale="2"]'); await page.waitForFunction(() => !L.cutting);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/powiekszenie.png' });
  await slide('color-warm', .5); await page.waitForFunction(() => !L.cutting && window.calls.filter(c => c.method === 'light_part').at(-1).args.color.warm === .5);
  await key('Escape');
  assert.ok(await page.locator('#light').isVisible() && await page.locator('#lightExact').isHidden() && await page.evaluate(() => !L.zoom));
  // historia zapisuje się z ustawieniami i wraca po ponownym otwarciu
  await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' });
  assert.deepEqual(await page.evaluate(() => [window.past.length, 'state' in window.past[1], window.calls.some(c => c.method === 'light_end')]), [5, false, true]);
  await key('b'); await page.waitForFunction(() => L.steps.length === 5);
  assert.equal(await page.evaluate(() => L.step), 4);
  await page.click('#stepUndo'); assert.deepEqual(await look(), ['mono', .3]);
  await key('Escape');
  // zmiana spoza okna dochodzi jako osobny krok
  await page.evaluate(() => { S.edits[0].color.warm = -.2; });
  await key('b'); await page.waitForFunction(() => L.steps.length === 6);
  assert.equal((await what())[0].at(-1).split(':')[0], 'Zmienione poza korektą');
  await key('Escape');
  await page.evaluate(() => { S.edits = {}; window.past = []; });
}

/** Preset zapamiętany przy zdjęciu: po ponownym otwarciu nadal da się go zdjąć jednym klikiem. */
async function wornPreset(page, key, slide) {
  const now = () => page.evaluate(() => [L.preset, L.c.style, L.strength, active(), L.start === allNow()]), album = '[data-preset="preset:album"]';
  const save = async () => { await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' }); }, open = async () => { await key('b'); await page.waitForFunction(() => L?.ownRead && L.steps.length > 2); };
  await page.evaluate(() => { window.past = []; S.edits = {}; Object.assign(S, structuredClone(DEFAULTS), { grouped: false }); });
  await key('b'); await page.waitForFunction(() => L.looks);
  for (const b of ['[data-look=cool]', '[data-kind=fx]', '[data-fx="fx:grain"]', '[data-kind=preset]', album]) { await page.click(b); await page.evaluate(() => settleStep()); }
  await slide('preset-strength', .5); await page.evaluate(() => settleStep());
  const light = await page.evaluate(() => canon(takeStep()));
  await save();
  // stan okna ma tylko ostatni krok
  assert.deepEqual(await page.evaluate(() => window.past.map(s => 'state' in s)), await page.evaluate(() => window.past.map((_, i) => i === window.past.length - 1)));
  await open();
  assert.deepEqual([(await now()).slice(0, 3), (await now())[4], await page.evaluate(() => canon(takeStep()))], [['preset:album', 'retro', .5], true, light]);
  assert.equal(await page.locator(album).getAttribute('aria-pressed'), 'true');
  await page.click(album);
  assert.deepEqual((await now()).slice(0, 4), [null, 'cool', 1, ['grain']]);
  await key('Control+z'); assert.equal((await now())[0], 'preset:album');
  await key('Escape');
  // drugie otwarcie i zapis bez zmian niczego nie gubią
  await open(); await save(); await open(); assert.equal((await now())[0], 'preset:album'); await key('Escape');
  // zepsuty stan, stan od innego wyglądu i usunięty preset: zostaje sam wygląd
  const states = await page.evaluate(() => { const s = window.past.at(-1).state, o = JSON.parse(s); return ['{', JSON.stringify({ ...o, c: null }), JSON.stringify({ ...o, strength: .9 }), JSON.stringify({ ...o, preset: 'own-preset:Nie ma' })]; });
  for (const state of states) {
    await page.evaluate(v => { window.past.at(-1).state = v; }, state);
    await open(); await page.waitForTimeout(60);
    assert.deepEqual([(await now())[0], (await now())[4], await page.evaluate(() => canon(takeStep()))], [null, true, light], state.slice(0, 40));
    await key('Escape');
  }
  await page.evaluate(() => { S.edits = {}; window.past = []; });
}

/** Panel jako okno: przesuwanie, wielkość i przypięcie są zapamiętane, a treść jest zawsze w jednym miejscu. */
async function panel(page, key) {
  const box = () => page.locator('#side').boundingBox(), saved = () => page.evaluate(() => JSON.parse(localStorage.getItem('settings')).win);
  const near = (a, b) => assert.ok(Math.abs(a - b) <= 2, `${a} ≠ ${b}`);
  await page.setViewportSize({ width: 1400, height: 920 });
  const before = await page.locator('#stage .photo').boundingBox();
  await page.click('#winOpen');
  assert.ok(await page.locator('#side').isVisible() && await page.locator('#score').isHidden());
  assert.ok((await page.locator('#stage .photo').boundingBox()).width > before.width);
  assert.equal(await page.locator('.scores .note').count(), 1);
  assert.ok(await page.locator('#winSheet').evaluate(e => e.scrollHeight > e.clientHeight && e.scrollWidth <= e.clientWidth));
  const drag = async (from, to) => { await page.mouse.move(...from); await page.mouse.down(); await page.mouse.move(...to, { steps: 4 }); await page.mouse.up(); };
  let b = await box();
  await drag([b.x + 120, b.y + 28], [320, 128]);
  b = await box(); near(b.x, 200); near(b.y, 100);
  await drag([b.x + b.width - 5, b.y + b.height - 5], [b.x + b.width + 55, b.y + b.height + 35]);
  await page.waitForTimeout(400);
  const big = await box(); near(big.width, b.width + 60); near(big.height, b.height + 40);
  assert.deepEqual(await saved(), { open: true, x: 200, y: 100, w: Math.round(big.width), h: Math.round(big.height) });
  // poza ekran nie wyjedzie, a po zmniejszeniu programu wraca na swoje miejsce
  await drag([320, 128], [3000, 3000]);
  b = await box(); near(b.x + b.width, 1388); near(b.y + b.height, 908);
  await page.setViewportSize({ width: 900, height: 600 }); await page.waitForTimeout(100);
  b = await box(); assert.ok(b.x >= 12 && b.x + b.width <= 888.5 && b.y >= 12 && b.y + b.height <= 588.5);
  await page.setViewportSize({ width: 1400, height: 920 });
  await page.waitForTimeout(100);
  near((await box()).height, big.height);
  // zostaje w pełnym ekranie i po Esc
  await key('f');
  assert.ok(await page.evaluate(() => { const r = document.querySelector('#winBar').getBoundingClientRect(); return document.elementFromPoint(r.left + 60, r.top + 20).closest('#side') != null; }));
  await key('Escape');
  assert.ok(await page.locator('#side').isVisible());
  const own = await page.evaluate(() => { const old = structuredClone(S.win); S.win = structuredClone(DEFAULTS.win); recall(); const got = structuredClone(S.win); localStorage.setItem('settings', JSON.stringify({ win: { open: 'tak', x: 'a', y: null, w: 5, h: 1e9 } })); recall(); const bad = structuredClone(S.win); S.win = old; remember(); return [JSON.stringify(got) === JSON.stringify(old), bad]; });
  assert.deepEqual(own, [true, { open: false, x: null, y: null, w: 372, h: 560 }]);
  await page.click('#winPin');
  assert.ok(await page.locator('#side').isHidden() && await page.locator('#score').isVisible());
  assert.equal(await page.locator('#winSheet').textContent(), '');
  // „i” chowa napisy, a decyzja zostaje jako kółko
  await key('k'); await page.waitForSelector('#pick:enabled');
  await key('i');
  assert.ok(await page.locator('#stage .cap').isHidden() && await page.locator('#strip .foot').first().isHidden());
  const dot = await page.locator('#stage .tag.keep').boundingBox(); assert.ok(dot.width === 32 && dot.height === 32);
  // ikona stoi na środku kółka
  const mark = await page.locator('#stage .tag.keep svg').boundingBox(); assert.ok(Math.abs(mark.x + mark.width / 2 - dot.x - 16) < .6 && Math.abs(mark.y + mark.height / 2 - dot.y - 16) < .6, JSON.stringify([mark, dot]));
  assert.equal(await page.locator('#stage [data-tool=info]').getAttribute('aria-pressed'), 'false');
  await key('i');
  assert.ok(await page.locator('#stage .cap').isVisible());
  await key('z'); await page.waitForSelector('#pick:enabled');
}

/** Panel oceny z kompletem miar w wielu rozmiarach: nic nie jest ucięte bez możliwości przewinięcia, a nazwy i punkty się nie łamią. */
async function measures(page) {
  const [seen, bad] = await page.evaluate(() => {
    const old = [S.view, S.info, S.use, S.win], box = document.querySelector('#score'), bad = [];
    let seen = 0;
    S.info = S.info.map(a => ({ ...a, sharp: 71, expo: 99, clarity: 62, frame: 100, face: 88, faces: 1, tilt: 0, cut: 0, spot: [.5, .5] }));
    S.use = Object.fromEntries(Object.keys(S.use).map(k => [k, true])); S.win = { ...S.win, open: false };
    for (const v of ['one', 'two']) {
      S.view = v; render();
      for (const w of [250, 300, 340, 440, 570, 700, 860, 1300, 1590]) for (const h of [130, 150, 168, 200, 240, 300, 380, 450]) {
        box.style.cssText = `position:fixed;left:0;top:0;width:${w}px;height:${h}px`;
        const el = document.querySelector('#sheet'), rows = [...el.querySelectorAll('.bars>div')], at = el.getBoundingClientRect(), over = el.scrollHeight - el.clientHeight;
        el.scrollTop = 0;
        const first = rows[0].getBoundingClientRect().top - at.top, last = at.bottom - rows.at(-1).getBoundingClientRect().bottom, why = [];
        if (rows.length !== 6) why.push(`miar ${rows.length}`);
        if (first < 0) why.push('ucięta góra');
        if (over > 0 && getComputedStyle(el).overflowY !== 'auto') why.push('bez przewijania');
        if (v === 'two' && w >= 440 && h >= 150 && last < 0) why.push(`brakuje ${Math.round(-last)} px`);
        for (const x of rows.flatMap(r => [...r.children])) { const g = document.createRange(); g.selectNodeContents(x.matches('.what') ? x.firstChild : x); if (x.offsetWidth && x.textContent && g.getClientRects().length > 1) why.push('łamie się ' + x.textContent); if (x.offsetWidth && x.getBoundingClientRect().right > at.right) why.push('wystaje ' + x.textContent); }
        seen++; if (why.length) bad.push(`${v} ${w}×${h}: ${why.join(', ')}`);
      }
    }
    box.style.cssText = ''; [S.view, S.info, S.use, S.win] = old; render();
    return [seen, bad];
  });
  assert.deepEqual([seen, bad], [144, []]);
}
/** Porównanie: znaczek mówi, co jest oryginałem, a listę zdjęć da się wyjąć do okna. */
async function rack(page, shot) {
  const at = (f, a) => page.evaluate(f, a), tags = s => page.locator(s).evaluateAll(l => l.map(e => [e.textContent, e.className.split(' ').at(-1)]));
  const names = () => page.locator('#rackSheet .card').evaluateAll(c => c.map(x => S.shots[x.dataset.id].name)), stage = () => page.locator('#stage .photo').evaluateAll(p => p.map(x => S.shots[x.dataset.zoom].name));
  const saved = () => at(() => JSON.parse(localStorage.getItem('settings')).rack);
  assert.deepEqual(await tags('.sig .kind'), [['Korekta', 'copy'], ['Oryginał', 'orig']]);
  assert.deepEqual(await tags('#strip .kindbar'), [['Kadr', 'copy'], ['Oryginał', 'orig']]);
  // znaczek nad zdjęciem to zawsze sama ikona, a pasek na kafelku leży pod zdjęciem, z napisami i bez
  for (const caps of [true, false]) {
  if (!caps) await page.keyboard.press('i');
  for (const [s, size] of [['.sig .kind', 32]]) for (const r of await page.locator(s).evaluateAll(l => l.map(e => { const r = e.getBoundingClientRect(); return [r.width, r.height, getComputedStyle(e).fontSize]; }))) assert.deepEqual(r, [size, size, '0px'], s);
  }
  await shot('znaczek');
  assert.deepEqual(await page.locator('#strip .open').evaluateAll(l => l.map(e => e.title.split('\n')[1])), ['Kadr', 'Oryginał']);
  // okno: wszystkie zdjęcia na stałych miejscach, a duże zdjęcia biorą miejsce listy
  const small = await page.locator('#strip .card').first().boundingBox(), photo = await page.locator('#stage .photo').first().boundingBox();
  await page.click('#rackOpen');
  assert.deepEqual([await names(), await stage(), await page.locator('#strip .card').count()], [['A0', 'A0_kadr', 'A0_korekta', 'A1'], ['A0_korekta', 'A0'], 0]);
  assert.deepEqual(await page.locator('#rackSheet .ab').evaluateAll(l => l.map(e => e.textContent + S.shots[e.closest('.card').dataset.id].name)), ['BA0', 'AA0_korekta']);
  assert.ok(await page.locator('#rackOpen').isHidden() && await page.locator('#score').isVisible());
  assert.equal(await page.locator('#rackName').textContent(), '4 zdjęcia w serii');
  assert.ok((await page.locator('#stage .photo').first().boundingBox()).width >= photo.width - 1);
  // kliknięcie zmienia B, a zdjęcie A nie staje po obu stronach
  await page.click('#rackSheet .card:nth-child(4) .open');
  assert.deepEqual([await names(), await stage()], [['A0', 'A0_kadr', 'A0_korekta', 'A1'], ['A0_korekta', 'A1']]);
  await page.click('#rackSheet .card:nth-child(3) .open');
  assert.deepEqual(await stage(), ['A0_korekta', 'A1']);
  await page.click('#rackSheet .card:nth-child(1) .open');
  // większe okno to większe zdjęcia, a miejsce i wielkość są zapamiętane
  const drag = async (from, to) => { await page.mouse.move(...from); await page.mouse.down(); await page.mouse.move(...to, { steps: 4 }); await page.mouse.up(); };
  let b = await page.locator('#rack').boundingBox();
  await drag([b.x + 40, b.y + 28], [140, 120]);
  b = await page.locator('#rack').boundingBox();
  await drag([b.x + b.width - 5, b.y + b.height - 5], [b.x + b.width + 495, b.y + b.height + 35]);
  await page.waitForTimeout(400);
  const big = await page.locator('#rack').boundingBox(), tile = await page.locator('#rackSheet .card').first().boundingBox();
  assert.ok(tile.width > small.width * 1.3 && tile.width > 280, `${small.width} → ${tile.width}`);
  // zdjęcia nie nachodzą na siebie, a widać cały kadr, a pasek leży pod nim
  assert.deepEqual(await at(() => { const all = [...document.querySelectorAll('#rackSheet .card')], r = all.map(e => e.getBoundingClientRect()); return [r.some((a, i) => r.slice(i + 1).some(b => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1)), all.every(e => { const i = e.querySelector('img'), b = e.querySelector('.kindbar').getBoundingClientRect(); return Math.abs(i.clientWidth / i.clientHeight - 1.5) < .02 && b.top >= i.getBoundingClientRect().bottom - 1; })]; }), [false, true]);
  assert.deepEqual(await saved(), { open: true, x: 100, y: 92, w: Math.round(big.width), h: Math.round(big.height), cols: null, sort: 'kin' });
  await shot('lista-w-oknie');
  // suwak: od zdjęcia widocznego w całości do najmniejszych, na których wciąż nic na siebie nie wchodzi
  const dial = page.locator('#rackSize'), put = v => dial.evaluate((e, v) => { e.value = v === 'max' ? e.max : v; e.dispatchEvent(new Event('input')); e.dispatchEvent(new Event('change')); }, v);
  const sized = () => at(() => { const s = document.querySelector('#rackSheet'), all = [...s.querySelectorAll('.card')].map(e => e.getBoundingClientRect()); return { w: all[0].width, h: all[0].height, row: all.filter(r => r.top === all[0].top).length, room: s.clientHeight, over: s.scrollWidth > s.clientWidth }; });
  const hits = () => at(() => [...document.querySelectorAll('#rackSheet .card')].flatMap(c => { const box = c.getBoundingClientRect(), l = [...c.querySelectorAll('.badges>*,.quick>*,.num')].filter(e => e.offsetWidth).map(e => e.getBoundingClientRect()); return l.filter((a, i) => a.right > box.right || a.bottom > box.bottom || l.slice(i + 1).some(b => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1)); }).length);
  const steps = [];
  for (let v = 0; v <= +await dial.getAttribute('max'); v++) { await put(v); const z = await sized(); assert.ok(z.h <= z.room && z.w >= 130 && !z.over, JSON.stringify(z)); steps.push(z.w); }
  assert.ok(steps.length > 2 && steps.every((w, i) => !i || w > steps[i - 1] + 5), steps.join());
  assert.equal((await saved()).cols, 1);
  await shot('lista-najwieksze');
  await at(() => { S.marks = { 'A0_korekta.JPG': 'keep' }; S.rack = { ...S.rack, w: 330, h: 420 }; S.caps = true; render(); }); await put(0); await page.waitForTimeout(100);
  assert.deepEqual([await hits(), (await sized()).row], [0, 2]);
  await shot('lista-najmniejsze');
  // strzałki na suwaku zmieniają wielkość, a nie zdjęcie
  const cur = await at(() => S.cur); await dial.focus(); await page.keyboard.press('ArrowRight');
  assert.deepEqual([await at(() => S.cur), (await sized()).row], [cur, 1]);
  await dial.evaluate(e => e.blur());
  await at(([w, h]) => { S.marks = {}; S.rack = { ...S.rack, w, h, cols: null }; S.caps = false; remember(); render(); }, [Math.round(big.width), Math.round(big.height)]); await page.waitForTimeout(100);
  // kolejność: strzałki idą po tym, co widać, a wybór jest zapamiętany
  const orders = {};
  for (const k of await page.locator('#rackSort option').evaluateAll(l => l.map(e => e.value))) { await page.selectOption('#rackSort', k); orders[k] = (await names()).join(' '); }
  assert.deepEqual(orders, { kin: 'A0 A0_kadr A0_korekta A1', best: 'A0_korekta A0_kadr A0 A1', orig: 'A0 A1 A0_kadr A0_korekta', made: 'A0_kadr A0_korekta A0 A1', time: 'A0 A0_kadr A0_korekta A1', name: 'A0 A0_kadr A0_korekta A1' });
  await page.selectOption('#rackSort', 'best');
  assert.equal((await saved()).sort, 'best');
  await page.keyboard.press('ArrowRight'); assert.equal((await stage())[0], 'A0_kadr');
  await page.keyboard.press('ArrowLeft'); assert.equal((await stage())[0], 'A0_korekta');
  // pasek okna mieści wszystko w każdej szerokości
  for (const w of [300, 380, 460, 640, 960]) {
    await at(w => { S.rack = { ...S.rack, w }; render(); }, w); await page.waitForTimeout(40);
    assert.deepEqual(await at(() => { const bar = document.querySelector('#rackBar'), all = [...bar.children].map(e => e.getBoundingClientRect()), end = bar.getBoundingClientRect().right; return all.every((r, i) => r.right <= end && (!i || r.left >= all[i - 1].right - 1)) && all.slice(2).every(r => r.width >= 42); }), true, 'pasek ' + w);
    if (w === 460) await shot('lista-pasek');
  }
  await at(() => { S.rack = { ...S.rack, sort: 'kin' }; S.other = 0; remember(); render(); });
  // oba okna naraz: na wierzchu jest to, które ktoś dotknął
  await page.click('#winOpen');
  const top = () => at(() => [...document.querySelectorAll('.panel.front')].map(e => e.id));
  assert.deepEqual(await top(), ['side']);
  await page.mouse.click(big.x + 100, big.y + 28);
  assert.deepEqual(await top(), ['rack']);
  await shot('oba-okna');
  await page.setViewportSize({ width: 900, height: 600 }); await page.waitForTimeout(100);
  b = await page.locator('#rack').boundingBox();
  assert.ok(b.x >= 12 && b.x + b.width <= 888.5 && b.y >= 12 && b.y + b.height <= 588.5);
  await page.setViewportSize({ width: 1440, height: 900 });
  // w pełnym ekranie okno zostaje, a poza porównaniem go nie ma
  await page.keyboard.press('f');
  assert.ok(await at(() => { const r = document.querySelector('#rackBar').getBoundingClientRect(); return document.elementFromPoint(r.left + 60, r.top + 20).closest('#rack') != null; }));
  await page.keyboard.press('Escape');
  await page.click('[data-view=one]');
  assert.deepEqual([await page.locator('#rack').isHidden(), await page.locator('#strip .card').count(), await page.locator('.tag.kind').count()], [true, 1, 0]);
  await page.click('[data-view=two]');
  assert.ok(await page.locator('#rack').isVisible());
  // seria bez korekt nie ma znaczków, a dwa zdjęcia nie potrzebują listy
  assert.equal(await at(() => { const old = [S.shots, S.cur, S.other]; S.shots = S.shots.map(x => ({ ...x, name: x.name.replace('_', '-') })); render(); const n = document.querySelectorAll('.tag.kind').length; [S.shots, S.cur, S.other] = old; render(); return n; }), 0);
  assert.deepEqual(await at(() => { const old = S.cur; S.cur = 13; render(); const got = [document.querySelector('#rack').hidden, document.querySelector('#rackOpen').hidden]; S.cur = old; S.other = null; render(); return got; }), [true, true]);
  // zapisane ustawienia też są korektą, a zepsuty zapis okna wraca do domyślnego
  assert.deepEqual(await at(() => { S.edits = { 1: { light: {} } }; render(); const t = document.querySelector('#rackSheet [data-id="1"] .kindbar'); const got = [t.textContent, t.classList.contains('wait')]; S.edits = {}; render(); return got; }), ['Niezapisana korekta', true]);
  assert.deepEqual(await at(() => { const old = localStorage.getItem('settings'), was = S.rack; localStorage.setItem('settings', JSON.stringify({ rack: { open: 1, x: 'a', w: 5, h: 1e9, cols: -2, sort: 'toString' } })); recall(); const got = S.rack; localStorage.setItem('settings', old); S.rack = was; return got; }), { open: false, x: null, y: null, w: 460, h: 600, cols: null, sort: 'kin' });
  // po ponownym uruchomieniu wielkość i kolejność są te same
  await at(() => { S.rack = { ...S.rack, sort: 'name', cols: 1 }; remember(); });
  await page.reload(); await page.waitForSelector('#stage .photo');
  assert.deepEqual(await at(() => [S.rack.open, S.rack.sort, S.rack.cols, S.caps]), [true, 'name', 1, false]);
  await at(() => { S.rack = { ...S.rack, sort: 'kin', cols: null }; S.view = 'two'; render(); });
  await page.click('#winPin'); await page.click('#rackPin');
  assert.ok(await page.locator('#rack').isHidden() && await page.locator('#strip .card').count() === 2);
  await page.keyboard.press('i');
}

/** Porównanie: nic nie leży na zdjęciach ani na sobie, w różnych oknach i proporcjach. */
async function beside(page, shot) {
  await page.click('[data-view=two]');
  const lays = {};
  for (const [w, h] of [[1000, 640], [1240, 900], [1440, 900], [1920, 1040]]) for (const r of [.667, 1.5]) for (const open of [false, true]) for (const list of [false, true]) {
    await page.setViewportSize({ width: w, height: h });
    await page.evaluate(([r, open, list]) => { for (const a of S.info) { a.height = 4000; a.width = Math.round(4000 * r); } S.win.open = open; S.rack.open = list; render(); }, [r, open, list]);
    await page.waitForTimeout(60);
    const got = await page.evaluate(() => {
      const all = s => [...document.querySelectorAll(s)].filter(e => e.offsetWidth).map(e => [s, e.getBoundingClientRect()]), hits = [];
      const items = [...all('.sig'), ...all('.acts>*'), ...all('.half .photo'), ...all('#score'), ...all('#strip'), ...all('#dock>*')];
      items.forEach(([s, a], i) => { if (a.left < 0 || a.right > innerWidth + 1 || a.bottom > innerHeight + 1) hits.push(s + ' poza oknem'); for (const [t, b] of items.slice(i + 1)) if (a.left < b.right - 4 && b.left < a.right - 4 && a.top < b.bottom - 4 && b.top < a.bottom - 4) hits.push(s + ' na ' + t); });
      return [document.querySelector('#board').dataset.lay, hits, all('.half .photo')[0][1].height];
    });
    assert.deepEqual(got[1], [], `porównanie ${w}×${h}, proporcje ${r}, okno ${open}, lista ${list}`);
    assert.ok(got[2] > 120, `zdjęcie ma ${got[2]} px`);
    if (list) continue;
    lays[`${w} ${r} ${open}`] = got[0];
    if (w === 1440) await shot(`obok-${r}-${open}`);
  }
  assert.deepEqual([lays['1440 0.667 false'], lays['1440 1.5 false']], ['twoside', 'two']);
  // wspólne dane są raz, a różne w dwóch kolumnach
  const [same, diff] = await page.evaluate(() => ['.same', '.diff'].map(s => document.querySelector('#winSheet ' + s).textContent));
  assert.ok(same.includes('Wymiary') && !diff.includes('Wymiary') && diff.includes('RAW') && !same.includes('RAW'));
  await page.keyboard.press('i');
  assert.deepEqual(await page.locator('.sig').allTextContents(), ['AKorekta', 'BOryginał']);
  await page.keyboard.press('i');
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.evaluate(() => { for (const a of S.info) { a.width = 6000; a.height = 4000; } S.win.open = S.rack.open = false; remember(); render(); });
  await page.click('[data-view=one]');
}

async function check(browser) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 920 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(WAIT);
  const take = async name => {
    if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({path: 'target/' + name + '.png'});
  };
  await page.route('http://photo.localhost/**', route => route.fulfill({
    contentType: 'image/svg+xml',
    body: '<svg xmlns="http://www.w3.org/2000/svg" width="900" height="600"><rect width="900" height="600" fill="#435460"/><circle cx="450" cy="300" r="115" fill="#647b8a"/></svg>'
  }));
  await page.addInitScript(() => {
    const shots = [0,1,2,3].map(id => ({
      id, name: 'DSCF' + (1000 + id), camera: 'X-S20', time: 1718010500 + id, copies: [],
      jpg: { rel: 'JPG\\DSCF' + (1000 + id) + '.JPG', size: 5100100 },
      raw: { rel: 'RAW\\DSCF' + (1000 + id) + '.RAF', size: 36510100 },
    }));
    const info = shots.map(({id}) => ({
      sharp: 81 - id * 4, expo: 90, total: 83 - id * 3,
      noise: [10, 1, null, 4][id], clarity: [38, 86, null, 60][id], width: 6240, height: 4160, blown: .03, crushed: .004,
    }));
    let turn = 0;
    window.calls = [];
    window.__TAURI__ = { core: { invoke: async (method, args) => {
      window.calls.push({method, args});
      if (method === 'initial') return 'C:\\Zdjęcia\\Wyjazd';
      if (method === 'open') return { root: args.path, shots, turn: ++turn, errors: [], marks: {}, legacy: [] };
      if (method === 'snapshot') return { turn, info, failed: {}, series: args.level === 0 ? [[0],[1],[2],[3]] : [[0,1,2],[3]] };
      if (method === 'charts') return { hist: Array(64).fill(50), map: Array(96).fill(80), cols: 12 };
      if (method === 'mark') {
        await new Promise(resolve => setTimeout(resolve, 25));
        if (window.fail) throw new Error('test błędu zapisu');
      }
      if (method === 'purge') return { moved: [], failed: [], warnings: [] };
    } } };
  });
  await page.goto(pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href);
  const order = () => page.locator('#strip .card').evaluateAll(cards => cards.map(c => +c.dataset.id));
  const active = () => page.locator('#stage .photo').first().getAttribute('data-zoom');
  const key = k => page.keyboard.press(k);
  const waitSave = () => page.waitForSelector('#pick:enabled');
  await page.waitForSelector('#strip .card');
  assert.equal(await active(), '0');
  assert.deepEqual(await order(), [1,2]);
  // całe zdjęcie jest widoczne, bez przycinania
  const box = await page.locator('.photo .full').boundingBox(), under = await page.locator('.photo .kindbar').boundingBox();
  assert.ok(under.y >= box.y + box.height - 1 && under.height === 28, 'pasek zasłania zdjęcie');
  assert.ok(Math.abs(box.width / box.height - 1.5) < .02);
  assert.ok(await page.locator('#score path[fill="url(#hist)"]').count());
  await key('m');
  assert.equal(await page.locator('.over .map i').count(), 96);
  await key('m');
  await key('g');
  assert.equal(await page.locator('.over .thirds').count(), 1);
  await key('g');
  await page.click('#more');
  await take('selection');
  // każdą składową można wyłączyć, ale nie wszystkie naraz
  const total = () => page.evaluate(() => S.shots.map(x => { const v = score(x.id, 'total'); return v && +v.toFixed(6); }));
  assert.deepEqual(await total(), [83.25, 80.25, 77.25, 74.25]);
  await page.uncheck('#use-sharp');
  await page.uncheck('#use-face');
  assert.deepEqual(await total(), [90, 90, 90, 90]);
  assert.ok(await page.locator('#use-expo').isDisabled());
  assert.deepEqual(await page.locator('#score .bars .what').allTextContents(), ['Ekspozycja']);
  // sam szum: zdjęcia bez pomiaru nie dostają oceny i nie są odrzucane
  await page.check('#use-clarity');
  await page.uncheck('#use-expo');
  assert.deepEqual(await total(), [38, 86, null, 60]);
  assert.deepEqual(await page.evaluate(() => plan(current()).changes), [[1, 'keep'], [0, 'drop']]);
  assert.deepEqual(await page.evaluate(() => JSON.parse(localStorage.getItem('settings')).use), { sharp: false, face: false, expo: false, clarity: true, frame: false, comp: false });
  await page.check('#use-expo');
  await page.check('#use-sharp');
  await page.check('#use-face');
  assert.deepEqual(await page.evaluate(() => ranked(current())), [1,2,0]);
  await page.selectOption('#sort', 'noise');
  assert.deepEqual(await page.evaluate(() => ranked(current())), [1,0,2]);
  await page.click('[data-view="two"]');
  assert.deepEqual(await page.locator('#score .ring b').allTextContents(), ['74','81']);
  await take('compare');
  await page.setViewportSize({width:900,height:600});
  await take('small');
  assert.equal(await page.evaluate(() => document.body.scrollWidth), 900);
  assert.ok((await page.locator('.photo').first().boundingBox()).height > 130);
  await key('p');
  assert.equal(await page.locator('.photo.zoom').count(), 2);
  // oryginał wczytuje się dopiero w powiększeniu i ma rozmiar 1:1
  await page.waitForFunction(() => [...document.querySelectorAll('.photo .exact')].filter(i => i.naturalWidth && i.style.width === i.naturalWidth / devicePixelRatio + 'px').length === 2);
  assert.equal(await page.locator('.photo .state:visible').count(), 0);
  assert.ok(await page.evaluate(() => [...document.querySelectorAll('.photo .full')].every(i => i.src.includes('/view/'))));
  await key('p');
  assert.equal(await page.locator('.photo .exact:visible').count(), 0);
  // w porównaniu oba zdjęcia mają własne przyciski pod sobą, a po odrzuceniu B wchodzi następne
  assert.equal(await page.locator('#stage .acts button:visible').count(), 16);
  assert.equal(await page.locator('#stage .photo :is(button,.tag):visible').count(), 0);
  assert.ok(await page.locator('#acts').isHidden() && await page.locator('#view2').isVisible());
  await page.click('#stage [data-keep="1"]');
  await waitSave();
  assert.equal(await page.evaluate(() => markOf(1)), 'keep');
  assert.equal(await page.locator('.photo.zoom').count(), 0);
  await page.click('#stage [data-drop="1"]');
  await waitSave();
  assert.deepEqual(await page.evaluate(() => [markOf(1), S.cur]), ['drop', 0]);
  assert.equal(await page.locator('.photo').nth(1).getAttribute('data-zoom'), '2');
  assert.equal(await page.locator('#strip .quick').count(), 1);
  await key('z'); await waitSave();
  await key('z'); await waitSave();
  assert.equal(await page.evaluate(() => markOf(1)), undefined);
  // w porównaniu małe zdjęcie trafia na miejsce B
  await page.click('[data-pick="2"]');
  assert.equal(await page.locator('.photo').nth(1).getAttribute('data-zoom'), '2');
  await page.click('[data-view="one"]');
  await page.click('[data-pick="2"]');
  await panel(page, key);
  // ręczne „Zostaw” ma pierwszeństwo przed oceną; główny przycisk odrzuca resztę i przechodzi dalej
  await page.click('#strip .quick [data-drop="0"]');
  await waitSave();
  assert.equal(await active(), '2');
  await page.click('#acts [data-keep="2"]');
  assert.ok((await page.locator('#best').textContent()).startsWith('Zostaw wybrane'));
  await key('Enter');
  await waitSave();
  assert.equal(await active(), '3');
  assert.deepEqual(await page.evaluate(() => S.shots.map(x => markOf(x.id))), ['drop','drop','keep',undefined]);
  await key('z');
  await waitSave();
  // czerwony przycisk odrzuca całą serię razem z „Zostaje”, ale „Do edycji” zostaje; jedno cofnięcie przywraca wszystko
  const marks = () => page.evaluate(() => S.shots.map(x => markOf(x.id) ?? null));
  const old = await marks();
  await page.evaluate(() => { change([[0, 'edit'], [2, 'keep']]); render(); });
  await waitSave();
  await page.click('#all');
  await waitSave();
  assert.deepEqual(await marks(), ['edit', 'drop', 'drop', null]);
  assert.equal(await active(), '3');
  await key('z');
  await waitSave();
  assert.deepEqual(await marks(), ['edit', null, 'keep', null]);
  await key('x');
  await waitSave();
  assert.deepEqual(await marks(), ['edit', 'drop', 'drop', null]);
  await key('z'); await waitSave();
  await key('z'); await waitSave();
  assert.deepEqual(await marks(), old);
  await page.click('#strip .quick [data-drop="0"]');
  await waitSave();
  assert.equal(await active(), '2');
  await page.evaluate(() => { change([[1, 'drop']]); render(); });
  await waitSave();
  assert.equal(await page.locator('.card.drop').count(), 1);
  assert.ok(await page.locator('.card.drop[data-id="1"]').isVisible());
  await key('z');
  await waitSave();
  assert.equal(await page.locator('.card.drop').count(), 0);
  await page.click('#more');
  await page.check('#only');
  await page.click('[data-level="0"]');
  await page.waitForSelector('#showAll');
  assert.equal(await page.locator('#stage').count(), 0);
  await page.click('#showAll');
  await key('ArrowDown');
  assert.equal(await active(), '1');
  await key('Delete');
  await waitSave();
  await page.click('[data-view="drop"]');
  await page.click('#purge');
  await key('z');
  await key('Escape');
  assert.equal(await page.locator('.review .card').count(), 1);
  assert.ok((await page.locator('.review').textContent()).includes('RAW\\DSCF1001.RAF'));
  // bez usuwania par na liście i w poleceniu zostaje sam JPG
  const pairs = async on => { await page.click('#more'); await page.setChecked('#pairs', on); await page.keyboard.press('Escape'); };
  assert.ok(await page.evaluate(() => S.pairs && S.show === 'jpg'));
  await pairs(false);
  assert.ok(!(await page.locator('.review').textContent()).includes('.RAF'));
  assert.ok((await page.locator('#page .lead').textContent()).includes('JPG: 1, RAW: 0') && (await page.locator('#page .lead').textContent()).includes('zostaną na dysku'));
  await take('bez-raw');
  await page.click('#purge');
  assert.ok((await page.locator('#summary').textContent()).includes('RAW: 0'));
  await page.click('#confirmPurge');
  await page.waitForSelector('#busy', {state:'hidden'});
  await page.click('[data-view="one"]');
  await page.evaluate(() => { S.cur = 1; render(); });
  await key('Delete');
  await waitSave();
  await page.click('[data-view="drop"]');
  await pairs(true);
  await page.click('#purge');
  await page.click('#confirmPurge');
  await page.waitForSelector('#busy', {state:'hidden'});
  const purge = await page.evaluate(() => window.calls.filter(c => c.method === 'purge'));
  assert.deepEqual(purge.map(c => [c.args.ids, c.args.raw]), [[[1], false], [[1], true]]);
  await page.click('[data-view="one"]');
  await page.evaluate(() => window.fail = true);
  await key('Delete');
  await key('Delete');
  await waitSave();
  assert.equal(await page.locator('.card.drop').count(), 0);
  assert.ok((await page.locator('#message').textContent()).includes('test błędu zapisu'));
  // decyzja jednym przyciskiem w pojedynczym ujęciu, aż do końca listy
  await page.evaluate(() => window.fail = false);
  for (let i = 0; i < 5; i++) { await key('Enter'); await waitSave(); }
  assert.ok((await page.locator('#message').textContent()).includes('Wszystkie serie są przejrzane'));
  assert.deepEqual(errors, []);
}

// JPG przebrane wcześniej, RAW-y dograne później: osierocone RAW-y, „Do edycji”, remisy i dziennik.
async function late(browser) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 920 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(WAIT);
  await page.route('http://photo.localhost/**', route => route.fulfill({
    contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="900" height="600"><rect width="900" height="600" fill="#435460"/></svg>'
  }));
  await page.addInitScript(() => {
    const file = (rel, size) => ({ rel, size });
    // 0–3: seria par, 4: RAW po usuniętym JPG, 5: RAW nieznany, 6: RAW po usuniętym JPG
    const shots = [0,1,2,3,4,5,6].map(id => ({
      id, name: 'DSCF' + (2000 + id), camera: 'X-S20', time: 1718010500 + id, copies: [],
      jpg: id < 4 ? file('JPG\\DSCF' + (2000 + id) + '.JPG', 5e6) : null, raw: file('RAW\\DSCF' + (2000 + id) + '.RAF', 36e6),
    }));
    const total = [80, 78, 60, 40, 70, 70, 70];
    const info = shots.map(({id}) => ({ sharp: total[id], expo: 90, total: total[id], noise: 1, clarity: 86, width: 6240, height: 4160, blown: 0, crushed: 0,
      faces: id < 2 ? 3 : 0, face: [82, 77][id] ?? null, closed: id === 1 ? 2 : 0 }));
    let turn = 0;
    window.calls = [];
    window.__TAURI__ = { core: { invoke: async (method, args) => {
      window.calls.push({ method, args });
      if (method === 'initial') return 'C:\\Zdjęcia';
      if (method === 'open') return { root: args.path, shots, turn: ++turn, errors: [], marks: { 'RAW\\DSCF2006.RAF': 'edit' }, legacy: [], gone: [4, 6], grown: 0, crashed: true };
      if (method === 'snapshot') return { turn, info, failed: {}, series: [[0,1,2,3],[4],[5],[6]] };
      if (method === 'charts') return { hist: [], map: [], cols: 0 };
      if (method === 'reveal' && window.failReveal) throw new Error('test Eksploratora');
      if (method === 'reveal') return 0;
    } } };
  });
  await page.goto(pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href);
  const calls = method => page.evaluate(m => window.calls.filter(c => c.method === m).map(c => c.args), method);
  const ready = () => page.waitForSelector('#pick:enabled');
  const small = () => page.locator('#strip .foot>span').allTextContents();
  await page.waitForSelector('#strip .card');
  const message = await page.locator('#message').textContent();
  assert.ok(message.includes('nie zamknął się normalnie') && message.includes('RAW bez JPG'));
  // RAW bez JPG jest ukryty, chyba że ma „Do edycji”
  const seen = value => page.evaluate(v => { if (v) showOnly(v); return S.series.flat(); }, value);
  assert.deepEqual(await seen(), [0, 1, 2, 3, 6]);
  assert.deepEqual(await seen('all'), [0, 1, 2, 3, 4, 5, 6]);
  assert.deepEqual(await seen('jpg'), [0, 1, 2, 3, 6]);
  // 80 i 78 to remis, 60 i 40 są wyraźnie słabsze; „Do edycji” chroni 40
  assert.equal((await small())[0], 'Oczy 2/3, Równorzędne');
  assert.equal(await page.locator('#strip :is(.flag,.tied)').count(), 1);
  assert.ok((await page.locator('#score').textContent()).includes('Twarze ostre.'));
  // niżej w panelu są tylko pomiary, których nie ma w ocenie; w oknie jest to samo
  await page.setViewportSize({ width: 1900, height: 1300 }); await page.evaluate(() => render()); await page.waitForTimeout(80); await page.evaluate(() => render());
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/informacje.png' });
  const info = await page.locator('#sheet').textContent();
  assert.ok(info.split('Twarze ostre.').length === 2 && info.includes('Głęboka czerń'));
  assert.deepEqual(await page.locator('#sheet .scores .row>span:first-child').allTextContents(), ['Czystość', 'Kadr', 'Kompozycja', 'Szum σ ↓', 'Prześwietlenia', 'Głęboka czerń']);
  // recipe z aparatu jest tylko przy zdjęciach, które je mają
  assert.ok(!info.includes('Recipe'));
  await page.evaluate(() => { S.films.set(S.cur, [['Symulacja filmu', 'Classic Neg'], ['Balans bieli', 'Auto, R+4 B−5'], ['Ziarno', 'mocne, małe']]); render(); });
  assert.deepEqual(await page.locator('#sheet .film .row').allTextContents(), ['Symulacja filmuClassic Neg', 'Balans bieliAuto, R+4 B−5', 'Ziarnomocne, małe']);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.click('#winOpen'); await page.locator('#winSheet .film').scrollIntoViewIfNeeded(); await page.waitForTimeout(200); await page.screenshot({ path: 'target/recipe-panel.png' }); await page.evaluate(() => openWin('win', false)); }
  const films = await page.evaluate(() => { const other = S.shots.find(x => x.id !== S.cur && x.jpg).id; S.films.set(other, [['Symulacja filmu', 'Provia'], ['Ziarno', 'mocne, małe']]); const d = document.createElement('div'); d.innerHTML = sheetTwo([S.cur, other], []); S.films.delete(other); return ['.same', '.diff'].map(s => d.querySelector(s).textContent); });
  assert.ok(films[0].includes('Ziarnomocne, małe') && films[1].includes('Symulacja filmuClassic NegProvia') && films[1].includes('Balans bieliAuto, R+4 B−5–'));
  await page.evaluate(() => { S.films.delete(S.cur); render(); });
  await page.click('#winOpen'); assert.equal(await page.locator('#winSheet').textContent(), info); assert.equal(await page.locator('#sheet').textContent(), '');
  await page.setViewportSize({ width: 1400, height: 920 }); await page.evaluate(() => render());
  await page.keyboard.press('ArrowRight');
  assert.ok((await page.locator('#winSheet').textContent()).includes('2 z 3 twarzy'));
  // pełna ścieżka folderu i Eksplorator z zaznaczonym JPG, bez zmiany oznaczeń
  assert.deepEqual(await page.locator('#winSheet .where').allTextContents(), ['C:\\Zdjęcia\\JPG', 'C:\\Zdjęcia\\RAW']);
  assert.ok((await page.locator('#winSheet').textContent()).includes('DSCF2001.JPG'));
  assert.deepEqual(await page.evaluate(() => { const old = S.root, jpg = S.shots[0].jpg; S.root = 'D:\\'; S.shots[0].jpg = { rel: 'a.JPG', size: 1 }; const r = placesOf(0).map(x => x[0]); S.root = old; S.shots[0].jpg = jpg; return r; }), ['D:\\', 'D:\\RAW']);
  await page.click('#winSheet [data-show]');
  assert.deepEqual((await calls('reveal')).at(-1), { turn: 1, ids: [1], raw: false });
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.locator('#winSheet [data-show]').scrollIntoViewIfNeeded(); await page.screenshot({ path: 'target/faces.png' }); }
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  assert.ok((await page.locator('.scores').textContent()).includes('Liczy się: ostrość 75%, ekspozycja 25%.'));
  // przy samych twarzach zdjęcie bez twarzy nie może wygrać samą ekspozycją
  assert.ok(await page.evaluate(() => { S.use.sharp = false; const near = (a, b) => Math.abs(a - b) < 1e-9, ok = near(score(3, 'total'), .75 * 40 + .25 * 90) && near(score(0, 'total'), .75 * 82 + .25 * 90); S.use.sharp = true; return ok; }));
  await page.keyboard.press('e');
  await ready();
  await page.click('#winPin');
  await page.click('#weaker');
  await ready();
  assert.deepEqual([(await small()).filter(t => t.includes('Równorzędne')).length, await page.locator('#strip .card.drop').count()], [2, 1]);
  assert.ok(await page.locator('#stage .photo.edit').isVisible());
  assert.ok(await page.locator('#weaker').isHidden());
  // główny przycisk zostawia równorzędne i nie rusza „Do edycji”
  assert.ok((await page.locator('#best').textContent()).startsWith('Zostaw wszystkie (2)'));
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/ties.png' });
  // zbiorczo tylko RAW-y po usuniętych JPG i tylko bez wcześniejszej decyzji
  await page.click('[data-view="raw"]');
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/raw.png' });
  await page.click('[data-lonely="gone"]');
  await ready();
  assert.deepEqual((await calls('mark')).at(-1).changes, [[4, 'drop']]);
  await page.click('[data-view="edit"]');
  assert.equal(await page.locator('.review .card').count(), 2);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/edit.png' });
  await page.click('[data-open="3"]');
  await page.click('#revealAll');
  assert.deepEqual((await calls('edit')).map(a => a.id), [3]);
  assert.deepEqual((await calls('reveal')).slice(1).map(a => [a.ids, a.raw]), [[[3, 6], true]]);
  // błąd widać na ekranie i w dzienniku
  await page.evaluate(() => window.failReveal = true);
  await page.click('[data-reveal="6"]');
  await page.waitForFunction(() => window.calls.some(c => c.method === 'report' && c.args.text.includes('test Eksploratora')));
  assert.ok((await page.locator('#message').textContent()).includes('test Eksploratora'));
  await page.click('#more');
  await page.click('#log');
  await page.keyboard.press('Escape');
  // brak oryginału w powiększeniu musi być widoczny
  await page.route('**/full/**', route => route.fulfill({ status: 404 }));
  await page.click('[data-view="one"]');
  await page.keyboard.press('p');
  await page.waitForFunction(() => document.querySelector('.photo .state')?.textContent.includes('Nie udało się wczytać oryginału'));
  assert.equal(await page.evaluate(() => document.querySelector('.photo .full').style.width), 6240 / 1 + 'px');
  await page.keyboard.press('p');
  assert.equal(await page.locator('.photo .state:visible').count(), 0);
  // bez podglądu na ekranie jest oryginał, a bez obu miniatura z napisem, która też się powiększa
  const plain = () => page.locator('#stage .photo > img').evaluateAll(l => l.filter(i => i.getClientRects().length && getComputedStyle(i).visibility !== 'hidden' && i.naturalWidth).map(i => i.className + (i.src.includes('/full/') ? ' oryginał' : '')));
  // nowy adres, bo raz wczytany obrazek przeglądarka bierze z pamięci
  const again = () => page.evaluate(() => { for (const x of S.shots) x.edited = (x.edited ?? 0) + 1; render(); });
  await page.route('**/view/**', route => route.fulfill({ status: 404 }));
  await again(); await page.waitForSelector('#stage .photo.broken');
  assert.ok(await page.locator('#stage .unavailable').isVisible()); assert.deepEqual(await plain(), ['low']);
  await page.locator('#stage .photo').click({ position: { x: 200, y: 200 } });
  await page.waitForFunction(() => document.querySelector('.photo .low').style.width === '6240px' && document.querySelector('.photo .state').textContent.includes('Nie udało się wczytać oryginału'));
  assert.deepEqual(await plain(), ['low']); assert.ok(await page.locator('#stage .unavailable').isHidden());
  await page.keyboard.press('p'); assert.equal(await page.evaluate(() => document.querySelector('.photo .low').style.width), '');
  await page.unroute('**/full/**');
  await again(); await page.waitForFunction(() => { const i = document.querySelector('.photo .full'); return i.src.includes('/full/') && i.naturalWidth; });
  assert.equal(await page.locator('#stage .photo.broken').count(), 0);
  await page.keyboard.press('p'); await page.waitForFunction(() => document.querySelector('.photo .exact')?.naturalWidth);
  assert.ok((await plain()).some(x => x.startsWith('exact'))); await page.keyboard.press('p');
  await page.unroute('**/view/**'); await page.route('**/full/**', route => route.fulfill({ status: 404 }));
  await again();
  assert.equal((await calls('show_log')).length, 1);
  // Ctrl + klik idzie dalej, a zwykły klik wraca; małe zdjęcie od razu rośnie bardziej, bo w 100% byłoby mniejsze niż w oknie
  await page.unroute('**/full/**');
  const wide = () => page.evaluate(() => [S.zoom?.k ?? 0, Math.round(document.querySelector('.photo .full').getBoundingClientRect().width)]);
  const press = (...modifiers) => page.locator('#stage .photo').click({ position: { x: 200, y: 200 }, modifiers });
  const sizes = await page.evaluate(() => S.info.map(a => a && [a.width, a.height]));
  await page.evaluate(() => { for (const a of S.info) if (a) { a.width = 900; a.height = 600; } render(); });
  const whole = (await wide())[1], start = [1, 2, 4].find(k => 900 * k > whole * 1.1);
  await press(); assert.deepEqual(await wide(), [start, 900 * start]); assert.ok(900 * start > whole);
  // trzymany Ctrl pokazuje lupkę z plusem, a puszczony z minusem
  const cursor = () => page.evaluate(() => getComputedStyle(document.querySelector('#stage .photo')).cursor);
  assert.equal(await cursor(), 'zoom-out'); await page.keyboard.down('Control'); assert.equal(await cursor(), 'zoom-in'); await page.keyboard.up('Control'); assert.equal(await cursor(), 'zoom-out');
  await press('Control'); assert.deepEqual(await wide(), [start * 2, 1800 * start]);
  await page.mouse.move(700, 400); assert.equal((await wide())[0], start * 2);
  await press('Control'); await press('Control'); assert.deepEqual(await wide(), [4, 3600]);
  await page.keyboard.down('Control'); assert.equal(await cursor(), 'default'); await page.keyboard.up('Control');
  await press(); assert.deepEqual(await wide(), [0, whole]);
  await press('Control'); assert.equal((await wide())[0], start); await press();
  assert.ok((await page.locator('#stage .photo').getAttribute('title')).includes('Ctrl + klik'));
  await page.evaluate(l => { l.forEach((s, i) => { if (s) [S.info[i].width, S.info[i].height] = s; }); render(); }, sizes);
  await page.route('**/full/**', route => route.fulfill({ status: 404 }));
  await page.click('[data-view="drop"]');
  assert.equal(await page.locator('.review .card').count(), 2);
  await page.setViewportSize({ width: 900, height: 600 });
  await page.click('[data-view="two"]');
  assert.equal(await page.evaluate(() => document.body.scrollWidth), 900);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/small2.png' });
  assert.deepEqual(errors, []);
}

// Kadrowanie, własne skróty, zapamiętywanie ustawień i pełny ekran.
/** Trzy zdjęcia z RAW-ami i odpowiedzi programu na wszystko, o co pyta Korekta i kadrowanie. */
/** Okno ze wszystkimi seriami: kolejność, daty z boku, wielkość kafelków, przejście do serii i pamięć ustawień. */
async function hop(browser) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } }), errors = [];
  page.on('pageerror', e => errors.push(e.message)); page.setDefaultTimeout(WAIT);
  await page.route('http://photo.localhost/**', route => { const n = +/(\d+)(\?.*)?$/.exec(route.request().url())[1], h = n * 47 % 360, x = 150 + n * 97 % 600; route.fulfill({ contentType: 'image/svg+xml', body: `<svg xmlns="http://www.w3.org/2000/svg" width="900" height="600"><rect width="900" height="600" fill="hsl(${h} 35% 68%)"/><circle cx="${x}" cy="150" r="60" fill="#fff4d6"/><path d="M0 380 200 260 380 400 600 230 900 390V600H0z" fill="hsl(${h} 25% 45%)"/><path d="M0 470q400-80 900 10v120H0z" fill="hsl(${h} 30% 26%)"/></svg>` }); });
  // 40 serii po trzy zdjęcia: 20 pierwszego dnia, 12 drugiego i 8 trzeciego
  await page.addInitScript(() => {
    const at = s => new Date(2026, 9, s < 20 ? 10 : s < 32 ? 11 : 12, 9, 0).getTime() / 1000 + (s < 20 ? s : s < 32 ? s - 20 : s - 32) * 900;
    const shots = Array.from({ length: 120 }, (_, id) => { const s = Math.floor(id / 3), name = 'DSCF' + (990 + (s === 0 ? 900 + id : id)); return { id, name, camera: 'X-S20', time: at(s) + id % 3, copies: [], jpg: { rel: name + '.JPG', size: 5e6 }, raw: null }; });
    const info = shots.map(({ id }) => { const v = 60 + Math.floor(id / 3) * 7 % 37 - id % 3; return { sharp: v, expo: v, total: v, width: 6240, height: 4160, noise: 1, clarity: 80, blown: 0, crushed: 0 }; });
    const marks = Object.fromEntries(shots.slice(0, 45).map(x => [x.jpg.rel, x.id % 3 ? 'drop' : 'keep'])), series = Array.from({ length: 40 }, (_, s) => [s * 3, s * 3 + 1, s * 3 + 2]);
    window.calls = [];
    window.__TAURI__ = { core: { invoke: async (method, args) => {
      window.calls.push({ method, args });
      if (method === 'initial') return 'C:\\Zdjęcia\\Wyjazd';
      if (method === 'open') return { root: args.path, shots, turn: 1, errors: [], marks, legacy: [] };
      if (method === 'snapshot') return { turn: 1, info: info.map((x, i) => window.unrated === Math.floor(i / 3) ? null : x), failed: {}, series };
      if (method === 'charts') return { hist: Array(64).fill(50), map: Array(96).fill(80), cols: 12 };
    } } };
  });
  await visit(page, pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href); await page.waitForSelector('#series button');
  const at = f => page.evaluate(f), names = () => page.locator('#hopSheet button .under b').allTextContents(), saved = () => at(() => JSON.parse(localStorage.getItem('settings')).hop);
  const shot = async name => { if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.waitForTimeout(400); await page.screenshot({ path: `target/${name}.png` }); } };
  await page.evaluate(() => { S.cur = 75; render(); }); await shot('serie-przycisk');
  await page.click('#hopOpen');
  // domyślnie według czasu, z nagłówkami dni i bez paska z datami; bieżąca seria jest na ekranie
  assert.deepEqual([(await names()).length, await page.locator('#hopSheet h3').allTextContents(), await page.locator('#hopSide').isHidden()], [40, ['10 października 2026 20 serii', '11 października 2026 12 serii', '12 października 2026 8 serii'], true]);
  assert.ok(await at(() => { const b = document.querySelector('#hopSheet .sel').getBoundingClientRect(), s = $('hopSheet').getBoundingClientRect(); return b.top >= s.top && b.bottom <= s.bottom && document.querySelector('#hopSheet .sel').dataset.series === '75'; }));
  await shot('serie-okno');
  // daty z boku: ile serii i ile przejrzanych, a klik zostawia jeden dzień
  await page.click('#hopDays'); assert.deepEqual(await page.locator('#hopSide button').evaluateAll(l => l.map(b => [[...b.children].map(c => c.textContent).join(' ').replace(/\s+/g, ' ').trim(), b.title])), [['Wszystkie dni 40', 'Przejrzane serie: 15 z 40'], ['10 października 20', 'Przejrzane serie: 15 z 20'], ['11 października 12', 'Przejrzane serie: 0 z 12'], ['12 października 8', 'Przejrzane serie: 0 z 8']]);
  await shot('serie-daty');
  await page.click('#hopSide button:nth-child(3)'); assert.deepEqual([(await names()).length, await page.locator('#hopName').innerText()], [12, 'Serie 12 z 40']);
  await page.click('#hopSide button:nth-child(1)');
  // kolejność: nazwa liczbami, a nie literami; ocena i jej odwrócenie; najpierw nieprzejrzane
  await page.click('[data-hopsort=name]'); assert.deepEqual([(await names()).slice(0, 2), (await names()).at(-1), await page.locator('#hopSheet h3').count()], [['DSCF993', 'DSCF996'], 'DSCF1890', 0]);
  await page.click('[data-hopsort=best]');
  const points = () => page.locator('#hopSheet .under > span:first-child > span').allTextContents().then(l => l.map(Number)), high = await points();
  assert.ok(high.every(Number.isFinite)); assert.deepEqual(high, [...high].sort((a, b) => b - a)); await shot('serie-ocena');
  await page.click('#hopBack'); assert.deepEqual(await points(), [...high].reverse()); assert.equal(await page.locator('#hopBack').getAttribute('aria-pressed'), 'true');
  // seria bez oceny jest na końcu w obie strony
  await at(() => { window.kept = S.info.slice(9, 12); S.info.fill(null, 9, 12); S.dirty = true; render(); });
  assert.equal(await page.locator('#hopSheet button').last().getAttribute('data-series'), '9');
  await page.click('#hopBack'); assert.equal(await page.locator('#hopSheet button').last().getAttribute('data-series'), '9');
  await at(() => { S.info.splice(9, 3, ...window.kept); S.dirty = true; render(); });
  await page.click('[data-hopsort=todo]'); assert.equal(await page.locator('#hopSheet button').first().getAttribute('data-series'), '45');
  // wielkość: od trzech do dziesięciu w rzędzie, a na najmniejszych sama godzina
  const row = () => at(() => { const l = [...document.querySelectorAll('#hopSheet button')]; return l.filter(b => b.offsetTop === l[0].offsetTop).length; }), size = v => page.locator('#hopSize').evaluate((e, v) => { e.value = v === 'max' ? e.max : v; e.dispatchEvent(new Event('input')); e.dispatchEvent(new Event('change')); }, v);
  await page.click('#hopDays'); await size('max'); assert.equal(await row(), 3); await shot('serie-duze');
  await size('0'); assert.equal(await row(), 10); assert.ok(await page.locator('#hopSheet .under b').first().isHidden()); await shot('serie-male');
  assert.deepEqual(await saved(), { sort: 'todo', back: false, cols: 10, side: false });
  // strzałki chodzą po kafelkach, Enter otwiera serię i zamyka okno, a klawisz decyzji działa potem na zdjęcie
  await page.locator('#hopSheet button').first().focus(); await page.keyboard.press('ArrowRight'); await page.keyboard.press('ArrowDown');
  assert.equal(await at(() => [...document.querySelectorAll('#hopSheet button')].indexOf(document.activeElement)), 11);
  await page.keyboard.press('ArrowUp'); await page.keyboard.press('Enter');
  await page.locator('#hop').waitFor({ state: 'hidden' });
  // okno znika od razu, a fokus zwalnia dopiero jego zdarzenie `close`
  await page.waitForFunction(() => document.activeElement === document.body); assert.equal(await at(() => S.cur), 48);
  // Esc i klik obok zamykają bez zmiany serii i nie wychodzą z sesji
  await page.click('#hopOpen'); await page.keyboard.press('Escape'); await page.locator('#hop').waitFor({ state: 'hidden' });
  await page.click('#hopOpen'); await page.mouse.click(10, 10); await page.locator('#hop').waitFor({ state: 'hidden' });
  assert.deepEqual(await at(() => [S.cur, S.lib]), [48, false]);
  await page.click('#hopOpen'); await page.click('#hopSheet [data-series="90"]'); await page.locator('#hop').waitFor({ state: 'hidden' }); assert.equal(await at(() => S.cur), 90);
  // okno mieści się i nic się nie nakłada także w małym programie
  await page.click('#hopOpen'); await page.click('#hopDays');
  for (const [w, h] of [[900, 600], [1100, 700], [1920, 1080]]) {
    await page.setViewportSize({ width: w, height: h }); await page.waitForTimeout(80);
    assert.deepEqual(await at(() => { const top = $('hopTop'), l = [...top.children].map(e => e.getBoundingClientRect()), b = document.querySelector('#hopSheet button').getBoundingClientRect(); return [top.scrollWidth <= top.clientWidth, l.every((r, i) => !i || r.left >= l[i - 1].right), [...$('hopSort').children].every(e => e.scrollWidth <= e.clientWidth), b.width >= 85, $('listTop').scrollWidth <= $('listTop').clientWidth]; }), [true, true, true, true, true], 'okno serii ' + w);
    await shot('serie-' + w);
  }
  // po ponownym uruchomieniu zostaje kolejność, wielkość i pasek z datami, a zepsuty zapis wraca do domyślnych
  await page.setViewportSize({ width: 1440, height: 900 }); await page.reload(); await page.waitForSelector('#series button'); await page.click('#hopOpen');
  assert.deepEqual([await row() >= 8, await page.locator('#hopSide').isVisible(), await page.locator('[data-hopsort=todo]').getAttribute('aria-pressed')], [true, true, 'true']);
  assert.deepEqual(await at(() => { const o = JSON.parse(localStorage.getItem('settings')); localStorage.setItem('settings', JSON.stringify({ ...o, hop: { sort: 'x', cols: 99, back: 1, side: 'tak' } })); recall(); return S.hop; }), { sort: 'time', back: false, side: false, cols: 6 });
  // duża sesja: 2000 serii ma się otworzyć i przestawić bez zacięcia
  const slow = await at(() => { const n = 6000; for (let i = 120; i < n; i++) { const name = 'X' + i; S.shots[i] = { ...S.shots[i % 120], id: i, name, jpg: { rel: name + '.JPG', size: 5e6 } }; S.info[i] = S.info[i % 120]; } S.series = Array.from({ length: n / 3 }, (_, s) => [s * 3, s * 3 + 1, s * 3 + 2]); $('hop').close(); S.dirty = true; render(); const t = performance.now(); openHop(); const a = performance.now(); setHop({ sort: 'best' }); $('hopSheet').getBoundingClientRect(); const r = [a - t, performance.now() - a].map(Math.round); setHop({ sort: 'time' }); return r; });
  if (process.env.PART) console.log('2000 serii: otwarcie i zmiana kolejności, ms:', slow.join(', ')); assert.ok(slow.every(t => t < 1500), 'okno serii: ' + slow);
  // jeden dzień: pasek z datami nie ma sensu
  await at(() => { $('hop').close(); S.series = S.series.slice(0, 5); S.hop = { ...S.hop, side: true }; S.dirty = true; render(); }); await page.click('#hopOpen');
  assert.ok(await page.locator('#hopDays').isDisabled() && await page.locator('#hopSide').isHidden() && await page.locator('#hopSheet h3').count() === 0);
  assert.deepEqual(errors, []);
  await page.close();
}
/** Okno z twarzami: liczy dopiero po otwarciu, ta sama osoba jest w jednej kolumnie, a decyzje działają bez wychodzenia z okna. */
async function people(browser) {
  const { face, group } = require('./figures.cjs');
  // 0 otwarte, 1 może zamknięte, 2 zamknięte, null: nie ma tej osoby
  const EYES = [[0, 0, 0, 0], [0, 2, 0, 0], [0, 0, 1, null], [2, 0, 0, 2], []];
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } }), errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(WAIT);
  await page.route('http://photo.localhost/**', route => {
    const [, kind, , id, n] = new URL(route.request().url()).pathname.split('/'), eyes = EYES[+id];
    const who = eyes.map((s, p) => [s, p]).filter(x => x[0] != null)[+n];
    return route.fulfill({ contentType: 'image/svg+xml', body: kind === 'face' ? face(who[1], who[0], +id) : group(eyes, +id) });
  });
  await page.addInitScript(eyes => {
    const names = ['A', 'B', 'C', 'D', 'E'].map((_, i) => 'DSCF' + (2001 + i));
    const shots = names.map((name, id) => ({ id, name, camera: 'X-S20', time: 1718010500 + id, copies: [], jpg: { rel: name + '.JPG', size: 5e6 }, raw: null }));
    const total = [83, 81, 76, 68, 70];
    const info = shots.map(({ id }) => ({ sharp: total[id], expo: 90, total: total[id], noise: 1, clarity: 86, width: 6000, height: 4000, blown: 0, crushed: 0, faces: eyes[id].filter(e => e != null).length, face: null, closed: eyes[id].filter(e => e === 2).length }));
    window.calls = []; window.most = 0; let now = 0;
    window.__TAURI__ = { core: { invoke: async (method, args) => {
      window.calls.push({ method, args });
      if (method === 'initial') return 'C:\\Zdjęcia';
      if (method === 'open') return { root: args.path, shots, turn: (window.turn = (window.turn ?? 0) + 1), errors: [], marks: {}, legacy: [], gone: [], grown: 0 };
      if (method === 'snapshot') return { turn: window.turn, info, failed: {}, series: [[0, 1, 2, 3], [4]] };
      if (method === 'charts') return { hist: [], map: [], cols: 0 };
      if (method === 'people') {
        window.most = Math.max(window.most, ++now); await new Promise(r => setTimeout(r, 60)); if (window.stop) await window.stop; now--;
        if (args.id === window.broken) throw new Error('uszkodzony plik');
        // każde następne zdjęcie jest trochę przesunięte, jak z ręki
        return eyes[args.id].map((s, p) => s == null ? null : { spot: [.18 + p * .2 + args.id * .05, .4 + p % 2 * .06, .08], eyes: ['open', 'maybe', 'closed'][s] }).filter(Boolean);
      }
    } } };
  }, EYES);
  await page.goto(pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href);
  await page.waitForSelector('#strip .card');
  const asked = () => page.evaluate(() => window.calls.filter(c => c.method === 'people').map(c => c.args.id)), rows = () => page.locator('.mugrow').evaluateAll(l => l.map(r => [...r.querySelectorAll('.mugs>*')].map(e => e.className || (e.tagName === 'I' ? '–' : '?')).join()));
  const done = () => page.waitForFunction(() => document.querySelectorAll('.mugrow').length && !document.querySelector('.mugs .wait'));
  // nic się nie liczy, dopóki okno jest zamknięte
  await page.waitForTimeout(200);
  assert.deepEqual([await asked(), await page.locator('#mug').isHidden(), await page.locator('#mugOpen').getAttribute('class')], [[], true, 'bar round']);
  // odpowiedź czeka, aż test zobaczy napis, bo na wolnym komputerze byłaby szybsza
  await page.evaluate(() => { window.stop = new Promise(go => { window.go = go; }); });
  await page.click('#mugOpen');
  assert.ok((await page.locator('#mugName').textContent()).includes('Szukam'));
  await page.evaluate(() => { window.stop = null; window.go(); });
  await done();
  assert.deepEqual([(await asked()).toSorted(), await page.evaluate(() => window.most)], [[0, 1, 2, 3], 2]);
  assert.deepEqual(await rows(), ['open,open,open,open', 'open,closed,open,open', 'open,open,maybe,–', 'closed,open,open,closed']);
  assert.deepEqual(await page.locator('.mugnum span').evaluateAll(l => l.map(e => e.className + ' ' + e.textContent)), ['open Otwarte 4 z 4', 'closed Otwarte 3 z 4', 'maybe Otwarte 2 z 3', 'closed Otwarte 2 z 4']);
  assert.equal(await page.locator('#mugName').textContent(), 'Twarze 4 osoby, 4 zdjęcia');
  // klik w twarz pokazuje to zdjęcie, a kropka mówi o zamkniętych oczach
  await page.locator('.mugrow').nth(1).locator('.mugs button').nth(1).click();
  assert.deepEqual([await page.evaluate(() => S.cur), await page.locator('.mugrow.sel .mugnum small').textContent(), await page.locator('#mugOpen').getAttribute('class')], [1, 'DSCF2002', 'bar round dot']);
  await page.click('.mugrow [data-drop="3"]'); await page.click('.mugrow [data-keep="0"]');
  assert.deepEqual(await page.evaluate(() => [markOf(0), markOf(3), S.cur]), ['keep', 'drop', 1]);
  await page.evaluate(() => Promise.all([...document.images].map(i => i.decode().catch(() => 0))));
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.waitForTimeout(300); await page.screenshot({ path: 'target/twarze-1440.png' }); }
  // drugie otwarcie i powrót do serii niczego nie liczą od nowa
  await page.click('#mugShut'); assert.ok(await page.locator('#mug').isHidden());
  await page.click('#mugOpen'); await done(); assert.equal((await asked()).length, 4);
  // seria bez twarzy
  await page.evaluate(() => { S.cur = 4; render(); }); await done();
  assert.ok((await page.locator('#mugSheet').textContent()).includes('Nie widać twarzy'));
  await page.click('#mugShut'); assert.ok(await page.locator('#mugOpen').isDisabled());
  // błąd jednego zdjęcia nie psuje reszty; małe okno i rozmowa z siecią
  await page.evaluate(() => { window.broken = 2; S.people = new Map(); S.cur = 0; render(); }); await page.click('#mugOpen'); await done();
  assert.deepEqual(await page.locator('.mugrow .mugs p').allTextContents(), ['Nie udało się odczytać zdjęcia']);
  // twarze z zamkniętego katalogu nie trafiają do nowego
  await page.evaluate(() => { window.broken = null; S.people = new Map(); window.stop = new Promise(r => { window.letGo = r; }); render(); }); await page.waitForTimeout(100);
  await page.evaluate(() => { S.people = new Map(); window.stop = null; window.letGo(); render(); }); await done();
  assert.equal(await page.evaluate(() => [...S.people.values()].every(Array.isArray)), true);
  for (const [w, h] of [[900, 600], [1100, 700], [1440, 900]]) {
    await page.setViewportSize({ width: w, height: h }); await page.evaluate(() => render()); await page.waitForTimeout(120);
    assert.deepEqual(await page.evaluate(() => { const box = $('mug').getBoundingClientRect(), dock = [...document.querySelectorAll('#dock button')].filter(b => b.checkVisibility()).map(b => b.getBoundingClientRect()); return [box.left >= 0 && box.right <= innerWidth && box.top >= 0 && box.bottom <= innerHeight, dock.every(r => r.right <= innerWidth && r.left >= 0), dock.some((a, i) => dock.slice(i + 1).some(b => a.left < b.right - 1 && b.left < a.right - 1)), $('mugSheet').scrollWidth <= $('mugSheet').clientWidth, [...document.querySelectorAll('.mugrow')].every(r => { const m = r.querySelector('.mugs').getBoundingClientRect(), q = r.querySelector('.quick').getBoundingClientRect(); return q.left >= m.right && q.top < m.bottom; })]; }), [true, true, false, true, true], 'okno ' + w);
    if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: `target/twarze-${w}-b.png` });
  }
  // po ponownym uruchomieniu okno jest zamknięte, ale pamięta miejsce
  await page.evaluate(() => { S.mug = { ...S.mug, x: 40, y: 90 }; remember(); }); await page.reload(); await page.waitForSelector('#strip .card');
  assert.deepEqual(await page.evaluate(() => [S.mug.open, S.mug.x, S.mug.y]), [false, 40, 90]);
  // dobieranie osób: przesunięty kadr, zamiana wielkości, ktoś dochodzi z lewej, a obcy z daleka dostaje własną kolumnę
  assert.deepEqual(await page.evaluate(() => {
    const at = (...l) => l.map(([x, y = .4, w = .1]) => ({ spot: [x, y, w], eyes: 'open' }));
    return [samePeople([]), samePeople([at([.2], [.5], [.8]), at([.35], [.65], [.95])]), samePeople([at([.5], [.7]), at([.2], [.5], [.7])]), samePeople([at([.3]), at([.3, .4, .4])]), samePeople([at([.3], [.6]), [], at([.6], [.3])])];
  }), [[], [[0, 1, 2], [0, 1, 2]], [[null, 0, 1], [0, 1, 2]], [[0, null], [null, 0]], [[0, 1], [null, null], [1, 0]]]);
  // nowe LUT-y do RAW-ów dochodzą raz, a kafelek przeniesiony do własnego folderu tam zostaje
  assert.deepEqual(await page.evaluate(() => [4, 5].map(met => { const o = JSON.parse(localStorage.getItem('settings')); o.met = met; o.folders.raw.list = [{ name: 'Moje', ids: ['raw:asphalt', 'raw:dew'] }]; localStorage.setItem('settings', JSON.stringify(o)); recall(); return S.folders.raw.list.map(f => f.name + ' ' + f.ids.join()); })),
    [['Moje raw:asphalt,raw:dew', 'Natura raw:trail', 'Ludzie raw:honey,raw:keepsake,raw:graphite'], ['Moje raw:asphalt,raw:dew']]);
  assert.deepEqual(errors, []);
  await page.close();
}

async function bench(browser) {
  const page = await browser.newPage({ viewport: { width: 2560, height: 1360 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(WAIT);
  await page.route('http://photo.localhost/**', route => route.fulfill({
    contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="900" height="600"><rect width="900" height="600" fill="#435460"/></svg>'
  }));
  await page.addInitScript(() => {
    const shots = [0, 1, 2].map(id => ({ id, name: 'A' + id, camera: 'X', time: 1718010500 + id, copies: [], jpg: id < 2 ? { rel: 'A' + id + '.JPG', size: 5e6 } : null, raw: { rel: 'A' + id + '.RAF', size: 36e6 } }));
    // 0: temat na środku, 1: w mocnym punkcie trójpodziału, ale z uciętą twarzą
    const info = shots.map(({ id }) => ({ sharp: 80 - id * 10, expo: 90, total: 82.5 - id * 7.5, noise: 1, clarity: 86, width: 6000, height: 4000, blown: 0, crushed: 0, faces: 1, face: null, closed: 0,
      frame: [100, 40, 90][id], tilt: [0, 0, 2.5][id], cut: [0, 1, 0][id], spot: [[.5, .5], [1 / 3, 1 / 3], [.382, .618]][id] }));
    window.calls = [];
    window.__TAURI__ = { core: { invoke: async (method, args) => {
      window.calls.push({ method, args });
      if (method === 'initial') return 'C:\\Z';
      if (method === 'open') return { root: args.path, shots, turn: 1, errors: [], marks: {}, legacy: [], gone: [] };
      if (method === 'snapshot') return { turn: 1, info, failed: {}, series: args.level === 0 ? [[0], [1], [2]] : [window.grew ? [0, 3, 1, 2] : [0, 1, 2]] };
      if (method === 'charts') return { hist: [], map: [], cols: 0 };
      if (method === 'crop_ideas') {
        if (window.fail) throw new Error('test propozycji');
        while (window.hold) await new Promise(r => setTimeout(r, 20));
        const at = (kind, angle, x, y, w, h, spot = [.5, .5]) => ({ kind, crop: { angle, x, y, w, h }, spot });
        return { best: window.fine ? 'keep' : 'level', faces: 1, list: [at('level', -2, 0, 0, .9, .9), at('thirds', -2, .1, 0, .7, .7, [1 / 3, 1 / 3]), at('golden', -2, .05, 0, .75, .75, [.382, .45]), at('center', -2, 0, 0, .8, .8), at('close', -2, 0, .1, .4, .4), at('tall', -2, 0, 0, .4, .75), at('wide', -2, 0, 0, .9, .7594), at('keep', 0, 0, 0, 1, 1)] };
      }
      if (method === 'frame') return { crop: { angle: -2, x: 0, y: 0, w: .9, h: .9 }, faces: 3, kept: args.ratio === 1 ? 2 : 3 };
      if (method === 'light_plan') { if (window.slow) await new Promise(r => setTimeout(r, 150)); const e = args.exposure ?? .5, v = t => t.own ?? { plain: 0, keep: -.4, auto: .3 }[t]; return { exposure: e, faces: 2, light: { exposure: e, highlights: v(args.tones.highlights), shadows: v(args.tones.shadows) } }; }
      if (method === 'color_styles') return ['', 'warm', 'retro', 'film', 'negative', 'portrait', 'bold', 'forest', 'meadow', 'golden', 'rust', 'noon', 'cool', 'faded', 'mono', 'plain', 'silver', 'raw:asphalt', 'raw:plaster', 'raw:dew', 'raw:trail', 'raw:honey', 'raw:keepsake', 'raw:graphite', ...(window.luts ?? [])];
      if (method === 'preset_list') return { effects: window.ownFx ?? [], presets: window.ownPresets ?? [] };
      if (method === 'card_list') return window.cards ?? [];
      if (method === 'card_add') { window.cards = [{ id: 77, name: args.name }]; window.cardSize = args.data.length; return 77; }
      if (method === 'card_remove') { window.cards = []; return null; }
      if (method === 'card_undo') { window.cards = [{ id: 77, name: 'Stół' }]; return 77; }
      if (method === 'preset_use') return { ...window.ownPresets.find(p => p.name === args.name), lut: null };
      if (method === 'preset_save') {
        if (window.cancel) return null;
        const { kind, color, effects } = args, list = kind === 'effect' ? 'ownFx' : 'ownPresets';
        window[list] = [...(window[list] ?? []), { name: 'Mój <1>', color, effects }]; return 'Mój <1>';
      }
      if (method === 'preset_keep') { window.keptOld = window.ownPresets; window.ownPresets = window.ownPresets.map(p => p.name === args.name ? { ...p, color: args.color, effects: args.effects } : p); return null; }
      if (method === 'preset_unkeep') { window.ownPresets = window.keptOld; return null; }
      if (method === 'preset_copy') { if (args.name.includes('?')) throw 'Tej nazwy nie da się użyć.'; window.ownPresets = [...(window.ownPresets ?? []), { name: args.name, color: args.color, effects: args.effects }]; return args.name; }
      if (method === 'preset_file') return 'D:\\' + args.name + '.pspreset';
      if (method === 'preset_remove') { window.binned = window.ownPresets; window.ownPresets = []; return null; }
      if (method === 'preset_undo') { window.ownPresets = window.binned; return args.name; }
      if (method === 'color_sheet' || method === 'look_sheet') { if (window.fail) throw new Error('test miniatur'); return new TextEncoder().encode('style').buffer; }
      if (method === 'color_plan') return { style: '', power: 1, warm: -.2, tint: .1, red: 0, blue: 0, contrast: 0, saturation: 0, clarity: 0, vignette: 0 };
      if (method === 'look_load') { window.luts = ['lut:Kodak <2383>']; return { styles: window.luts, effects: [], presets: [], errors: ['zly.cube: Plik LUT jest niepełny albo uszkodzony.'] }; }
      if (method === 'lut_remove') { window.luts = []; return null; }
      if (method === 'lut_undo') { if (window.fail) throw new Error('test cofania'); window.luts = [args.style]; return args.style; }
      if (method === 'light_view' && args.color.style === 'faded') { await new Promise(r => setTimeout(r, 60)); throw new Error('test zepsutego stylu'); }
      if (method === 'light_part') { const at = args.at.map((v, i) => Math.round(v * [6000, 4000][i] - args.size[i] / 2)), head = [...at.map(v => Math.max(0, v)), ...args.size, 6000, 4000]; return new Uint8Array(new Uint32Array(head).buffer).buffer; }
      if (method === 'raw_open') { await window.hold; if (window.noRaw) throw new Error('test braku RAW'); return { name: 'A0.RAF', recipe: ['Classic Neg', 'R+4 B−5', 'Kolor +3'] }; }
      if (method === 'steps') return window.past ?? [];
      if (method === 'export') { if (window.fail) throw new Error('test pliku na stronę'); await window.hold; return window.cancel ? null : { name: 'A.' + args.format, bytes: 812345, size: [1600, 1090] }; }
      if (method === 'keep_steps') { window.past = args.steps; return null; }
      if (method === 'light_view') return new TextEncoder().encode('obraz').buffer;
      if (method === 'page_cut') return args.effects.caption.text?.length > 900 ? 'BĄK, ptak z' : null;
      if (method === 'set_edits') { if (window.fail) throw new Error('test zapisu poprawki'); return null; }
      if (method === 'approve') {
        if (window.fail) throw new Error('test zapisu zdjęcia');
        const [id] = args.jobs[0];
        if (args.over) { shots[id] = { ...shots[id], jpg: { ...shots[id].jpg, size: 7e6 } }; return [{ id, rel: shots[id].jpg.rel, shot: shots[id], error: null }]; }
        // kadr ma lepszą ocenę niż oryginał i trafia do jego serii
        const n = shots.length, shot = { id: n, name: 'A0_kadr', camera: 'X', time: shots[0].time, copies: [], jpg: { rel: 'A0_kadr.JPG', size: 4e6 }, raw: null };
        info.push({ ...info[0], sharp: 95, total: 93.75 });
        window.grew = true;
        return [{ id, rel: 'A0_kadr.JPG', shot, error: null }];
      }
      if (method === 'version') return window.ver ?? '0.1.0';
      if (method === 'from_store') return sessionStorage.getItem('shop') === '1';
      if (method === 'check_update') { if (args?.asked && window.offline) throw 'Brak połączenia'; return window.newest ? null : '0.2.0'; }
      if (method === 'install_update') throw new Error('test aktualizacji');
      if (method === 'fullscreen') return args.on;
    } } };
  });
  const open = async () => { await visit(page, pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href); await page.waitForSelector('#strip .card'); };
  await open();
  const key = k => page.keyboard.press(k), text = s => page.locator(s).textContent();
  const calls = m => page.evaluate(m => window.calls.filter(c => c.method === m).map(c => c.args), m);
  const slide = (id, v) => page.evaluate(([id, v]) => { const i = document.getElementById(id); i.value = v; i.dispatchEvent(new Event('input', { bubbles: true })); }, [id, v]);
  return { page, errors, open, key, text, calls, slide };
}
/** RAW w Korekcie: przełączniki, osobne ustawienia i LUT-y, granica, historia i zapis. */
async function raws(browser) {
  const { page, errors, open, key, text, calls, slide } = await bench(browser);
  await page.setViewportSize({ width: 1440, height: 900 });
  const shot = async name => { if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.waitForTimeout(300); await page.screenshot({ path: `target/${name}.png` }); } };
  const still = () => page.waitForFunction(() => L && !L.busy && !L.again && !L.wait && !L.cutting), last = async m => { await still(); return (await calls(m)).at(-1); };
  const modes = () => page.locator('#rawBar [aria-pressed=true]').evaluateAll(b => b.filter(x => x.offsetParent).map(x => x.textContent)), row = () => page.locator('#lookTiles [data-look]').evaluateAll(b => b.map(x => x.dataset.look));
  const RAW = { recipe: true, denoise: .5, sharp: .5 };
  await key('b'); await page.waitForFunction(() => L.looks);
  // JPG: przełącznik jest, a reszta wygląda jak dotąd i LUT-ów do RAW-ów nie widać
  assert.deepEqual([await modes(), (await row()).some(x => x.startsWith('raw:')), await text('#lightHold'), await page.locator('#lightOver').isVisible()], [['JPG'], false, 'Przytrzymaj, aby zobaczyć oryginał', true]);
  await page.click('[data-look=retro]'); await page.click('[data-kind=fx]'); await page.click('[data-fx="fx:grain"]'); await page.waitForTimeout(450);
  assert.equal((await last('light_view')).raw, null);
  // wczytanie trwa chwilę, a w tym czasie nic nie da się kliknąć
  await page.evaluate(() => { window.hold = new Promise(r => { window.letGo = r; }); }); await page.click('[data-rawmode=raw]');
  assert.ok(await page.locator('#rawWait').isVisible() && await page.locator('#lightKeep').isDisabled());
  await page.evaluate(() => { window.hold = null; window.letGo(); }); await still();
  // RAW zaczyna od czystej karty, z własnymi LUT-ami i bez efektów
  const seen = await last('light_view');
  assert.deepEqual([seen.raw, seen.color.style, seen.effects, await modes(), await row()], [RAW, '', null, ['RAW', 'Recipe z aparatu'], ['', 'raw:asphalt', 'raw:plaster', 'raw:dew', 'raw:trail', 'raw:honey', 'raw:keepsake', 'raw:graphite']]);
  assert.deepEqual(await page.locator('#lookKinds button').evaluateAll(b => b.map(x => x.disabled)), [false, true, true, true, true, true]);
  assert.equal(await text('#colorAbout'), 'Recipe z aparatu: Classic Neg, R+4 B−5, Kolor +3. LUT nakłada się na wierzch.');
  assert.deepEqual([await text('#lightCopy'), await text('#lightHold'), await page.locator('#lightOver').isVisible(), await page.locator('#lightPattern').isVisible(), await page.locator('#lightNote').isHidden()], ['Zapisz jako JPG', 'Przytrzymaj, aby zobaczyć JPG', false, false, true]);
  assert.equal((await last('color_sheet')).raw.recipe, true);
  await page.click('[data-look="raw:asphalt"]'); await page.waitForTimeout(450); await page.click('[data-rawstyle=clean]'); await page.waitForTimeout(450);
  assert.deepEqual([(await last('light_view')).raw, (await last('light_view')).color.style, await modes()], [{ ...RAW, recipe: false }, 'raw:asphalt', ['RAW', 'Czysty RAW']]);
  await shot('raw-kolor');
  // światło: szerszy zakres i dwa własne suwaki
  await page.click('[data-tab=light]'); await slide('light-exposure', 2.5); await slide('raw-denoise', .8); await page.waitForTimeout(450);
  const light = await last('light_view');
  assert.deepEqual([light.light.exposure, light.raw, (await last('light_plan')).raw.recipe], [2.5, { recipe: false, denoise: .8, sharp: .5 }, false]);
  await page.dblclick('#raw-denoise'); assert.equal(await page.evaluate(() => L.raw.denoise), .5);
  // znaki zapytania tłumaczą cztery sposoby na światła i cienie oraz trzy sposoby zapisu, a dymek mieści się w oknie
  for (const [k, word] of [['highlights', 'przepaliły'], ['shadows', 'wydobywa'], ['save', 'Zapisz jako JPG']]) {
    await page.hover(`#light [data-about=${k}]`); assert.ok((await text('#about')).includes(word), k);
    assert.ok(await page.evaluate(() => { const r = $('about').getBoundingClientRect(); return r.top >= 0 && r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; }), k);
    if (k !== 'shadows') await shot('dymek-' + k);
  }
  await page.mouse.move(5, 5);
  // obok siebie: JPG po lewej, granica daje się przeciągnąć myszą i strzałkami, a zdjęcie się wtedy nie powiększa
  await page.click('[data-rawmode=pair]'); await page.waitForSelector('#lightPair:not([hidden])');
  assert.deepEqual([await modes(), await page.locator('#lightPair .tag').allTextContents(), await text('#lightSaid')], [['Obok siebie', 'Czysty RAW'], ['JPG z aparatu', 'RAW'], 'Suwaki zmieniają teraz RAW, po prawej stronie granicy.']);
  const box = async s => page.locator(s).boundingBox(), pair = await box('#lightPair'), grip = await box('#pairGrip');
  assert.ok(Math.abs(grip.x + grip.width / 2 - pair.x - pair.width / 2) < 1.5 && Math.abs(pair.width / pair.height - 1.5) < .02);
  await page.mouse.move(grip.x + 24, grip.y + grip.height / 2); await page.mouse.down(); await page.mouse.move(pair.x + pair.width * .25, pair.y + 80, { steps: 4 }); await page.mouse.up();
  assert.deepEqual(await page.evaluate(() => [Math.round(L.border * 100), !!L.zoom]), [25, false]);
  await page.focus('#pairGrip'); await key('ArrowRight'); assert.equal(await page.locator('#pairGrip').getAttribute('aria-valuenow'), '27');
  await shot('raw-obok'); await page.setViewportSize({ width: 900, height: 600 });
  // na małym oknie przełączniki mieszczą się na zdjęciu i nie zasłaniają powiększenia
  for (const tab of ['light', 'color']) {
    await page.click(`[data-tab=${tab}]`);
    assert.ok(await page.evaluate(() => { const r = s => document.querySelector(s).getBoundingClientRect(), a = r('#lightArea'), b = r('#rawBar'), z = r('#lightZoom'); return b.left >= a.left && b.right <= a.right && b.bottom <= a.bottom && (b.right <= z.left || b.top >= z.bottom || b.bottom <= z.top) && [...document.querySelectorAll('#rawBar button')].every(x => x.scrollWidth <= x.clientWidth + 1); }), tab);
    await shot('raw-male-' + tab);
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  // przyciski chowają się do małej pigułki pod zdjęciem, a wybór zostaje zapamiętany
  await page.click('#rawTuck');
  assert.deepEqual([await text('#rawTuck'), await page.locator('#rawModes').isVisible(), await page.locator('#rawStyle').isVisible(), await page.evaluate(() => JSON.parse(localStorage.getItem('settings')).tucked)], ['Obok siebie', false, false, true]);
  assert.ok(await page.evaluate(() => $('rawTuck').getBoundingClientRect().top >= $('lightPhoto').getBoundingClientRect().bottom && !L.zoom));
  await shot('raw-schowane'); await page.click('#rawTuck'); assert.ok(await page.locator('#rawModes').isVisible() && await page.locator('#rawStyle').isVisible());
  // przytrzymanie pokazuje cały JPG, a powiększenie liczy wycinek z RAW-a i chowa granicę
  await page.evaluate(() => holdLight(true)); assert.ok(await page.locator('#lightPair').isHidden() && await text('#lightTag') === 'JPG z aparatu'); await page.evaluate(() => holdLight(false));
  await page.click('#lightZoom [data-scale="1"]'); assert.ok(await page.locator('#lightPair').isHidden()); assert.equal((await last('light_part')).raw.recipe, false);
  await page.click('[data-rawmode=pair]'); assert.ok(await page.evaluate(() => !L.zoom && L.pair));
  // powrót do JPG oddaje jego styl i efekty, a RAW czeka ze swoimi
  await page.waitForTimeout(450); await page.click('[data-rawmode=jpg]'); await page.waitForTimeout(450);
  const back = await last('light_view');
  assert.deepEqual([back.raw, back.color.style, !!back.effects.grain, await modes(), await page.locator('#lightOver').isVisible()], [null, 'retro', true, ['JPG'], true]);
  await page.click('[data-rawmode=raw]'); await page.waitForTimeout(450);
  assert.deepEqual(await page.evaluate(() => [L.c.style, L.v.exposure, L.raw.recipe, looked().effects ?? null]), ['raw:asphalt', 2.5, false, null]);
  assert.equal((await calls('raw_open')).length, 1);
  // każde przejście to krok, a cofanie wraca także między plikami
  assert.deepEqual(await page.evaluate(() => L.steps.map(s => s.what).filter(w => /RAW|JPG/.test(w))), ['Praca na RAW-ie', 'Czysty RAW', 'Powrót do JPG', 'Praca na RAW-ie']);
  await key('Control+z'); assert.deepEqual(await page.evaluate(() => [L.raw, L.c.style]), [null, 'retro']);
  await key('Control+y'); assert.deepEqual(await page.evaluate(() => [L.raw.recipe, L.c.style]), [false, 'raw:asphalt']);
  // ustawienia zapisują się razem z RAW-em, a po otwarciu wracają
  await page.click('#lightKeep'); await page.waitForFunction(() => !L);
  const kept = (await calls('set_edits')).at(-1).changes[0][1];
  assert.deepEqual([kept.raw, kept.color.style, kept.light.exposure, kept.effects], [{ recipe: false, denoise: .5, sharp: .5 }, 'raw:asphalt', 2.5, undefined]);
  assert.ok((await page.evaluate(() => fixWords(S.edits[S.cur]))).startsWith('Czysty RAW, światło'));
  assert.deepEqual((await calls('keep_steps')).at(-1).steps.at(-1).raw, { recipe: false, denoise: .5, sharp: .5 });
  await key('b'); await page.waitForFunction(() => L?.about); assert.deepEqual([await modes(), await page.evaluate(() => [L.kind, S.shelf])], [['RAW', 'Czysty RAW'], ['lut', 'fx']]);
  await page.click('[data-tab=color]'); await page.click('[data-rawstyle=recipe]'); await page.waitForTimeout(450); await page.click('#lightCopy'); await page.waitForFunction(() => !L);
  assert.deepEqual([(await calls('approve')).at(-1).jobs[0][1].raw, (await calls('approve')).at(-1).over], [RAW, false]);
  // bez pliku RAW zostaje JPG i jasny komunikat, a zdjęcie bez pary nie ma przełącznika
  await page.evaluate(() => { S.cur = 1; topVersion(1); S.edits[1] = { light: { exposure: 1, highlights: 0, shadows: 0 }, raw: { recipe: true, denoise: .5, sharp: .5 } }; window.noRaw = true; openLight(1); });
  await page.waitForFunction(() => L && !L.raw && !L.opening); await still();
  assert.ok((await text('#lightSaid')).includes('test braku RAW') && (await modes())[0] === 'JPG');
  await page.click('[data-rawmode=raw]'); await still(); assert.ok((await text('#lightSaid')).includes('Nie udało się otworzyć pliku RAW') && await page.evaluate(() => !L.raw));
  await key('Escape'); await page.evaluate(() => { S.shots[1].raw = null; openLight(1); }); await still();
  assert.ok(await page.locator('#rawBar').isHidden() && (await text('#lightSaid')).includes('Nie ma już pliku RAW'));
  await key('Escape');
  // pasek wraca tam, gdzie się skończyło: po zmianie półki, w następnym zdjęciu i po ponownym uruchomieniu
  await page.setViewportSize({ width: 900, height: 600 });
  const at = () => page.evaluate(() => Math.round($('lookTiles').scrollLeft)), roll = x => page.evaluate(x => { L.aim = null; $('lookTiles').scrollLeft = x; }, x), begin = id => page.evaluate(id => { S.edits = {}; openLight(id, 'color'); }, id);
  await begin(1); await page.click('[data-kind=lut]'); await roll(300); await page.click('[data-kind=fx]'); await roll(120);
  await page.click('[data-kind=lut]'); assert.equal(await at(), 300); await page.click('[data-kind=fx]'); assert.equal(await at(), 120);
  await page.click('[data-tab=light]'); await page.click('[data-tab=color]'); assert.equal(await at(), 120);
  await key('Escape'); await begin(0); await page.waitForFunction(() => L.looks || L.kind !== 'lut'); assert.equal(await at(), 120); await page.click('[data-kind=lut]'); assert.equal(await at(), 300);
  await key('Escape'); await open(); await begin(0); await page.waitForFunction(() => L.looks); assert.equal(await at(), 300);
  // styl, który zdjęcie już ma, jest jednak widoczny od razu
  await key('Escape'); await page.evaluate(() => { S.edits[0] = { light: { ...FLAT }, color: { ...DULL, style: 'warm' } }; openLight(0, 'color'); }); await page.waitForFunction(() => L.looks); await still();
  assert.ok(await page.evaluate(() => { const r = document.querySelector('[data-look=warm]').getBoundingClientRect(), s = $('lookTiles').getBoundingClientRect(); return r.left >= s.left - 1 && r.right <= s.right + 1; }));
  await key('Escape'); await page.setViewportSize({ width: 1440, height: 900 });
  // foldery LUT-ów do RAW-ów są osobne i zostają po ponownym otwarciu
  await page.evaluate(() => { window.noRaw = false; S.folders.raw.list = [{ name: 'Moje', ids: ['raw:plaster'] }]; remember(); }); await open();
  assert.deepEqual(await page.evaluate(() => [S.folders.raw.list[0].name, S.folders.lut.list[0].name]), ['Moje', 'Ciepłe']);
  assert.deepEqual(errors, []);
  await page.close();
}

async function extras(browser) {
  const { page, errors, open, key, text, calls } = await bench(browser);
  // trzecie zdjęcie to sam RAW, domyślnie ukryty
  await page.evaluate(() => showOnly('all'));
  const near = (a, b, d = .01) => assert.ok(Math.abs(a - b) < d, `${a} zamiast ${b}`);

  // kompozycja według wzorca
  const comp = p => page.evaluate(p => S.shots.map(x => Math.round(composition(S.info[x.id], p))), p);
  assert.deepEqual((await comp('center'))[0], 100);
  assert.deepEqual((await comp('thirds'))[1], 100);
  assert.deepEqual((await comp('golden'))[2], 100);
  assert.ok((await comp('thirds'))[0] < 20 && (await comp('auto'))[0] === 100 && (await comp('auto'))[1] === 100);
  assert.ok((await page.evaluate(() => why(1, [0, 1, 2]))).includes('Twarz ucięta') && (await page.evaluate(() => why(2, [0, 1, 2]))).includes('2,5°'));
  const total = () => page.evaluate(() => score(1, 'total'));
  const before = await total();
  await page.check('#use-frame');
  assert.ok(await total() < before);
  await page.check('#use-comp');
  await page.selectOption('#pattern', 'golden');
  await page.selectOption('#sort', 'sharp');
  await page.click('[data-level="2"]');
  await page.click('#more');

  // własny skrót; zajęty klawisz zamienia się miejscami
  await page.click('[data-ask=drop]');
  await key('F5');
  assert.ok((await text('#keyhelp')).includes('odrzuć'));
  await key('k');
  assert.deepEqual(await page.evaluate(() => [S.keys.drop, S.keys.keep]), ['k', 'delete']);
  assert.ok((await text('#keyhelp')).includes('zostaw'));
  await page.click('[data-ask=edit]');
  await key('Escape');
  assert.equal(await page.evaluate(() => S.keys.edit), 'e');
  // strzałki też: nowy klawisz przejmuje ruch, dawna strzałka nic nie robi, a zajęta zamienia się miejscami
  assert.deepEqual(await page.evaluate(() => ['right', 'left', 'down', 'up'].map(hint)), ['→', '←', '↓', '↑']);
  await page.click('[data-ask=right]'); await key('j');
  await page.click('[data-ask=left]'); await key('ArrowUp');
  assert.deepEqual(await page.evaluate(() => ['right', 'left', 'down', 'up'].map(a => S.keys[a])), ['j', 'arrowup', 'arrowdown', 'arrowleft']);
  assert.ok((await text('#keyhelp')).includes('poprzednia seria'));
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.locator('[data-ask=up]').scrollIntoViewIfNeeded(); await page.screenshot({ path: 'target/klawisze.png' }); }
  await page.click('#more');
  const place = () => page.evaluate(() => S.cur), from = await place();
  await key('ArrowRight'); assert.equal(await place(), from);
  await key('j'); assert.notEqual(await place(), from);
  await key('ArrowUp'); assert.equal(await place(), from);
  // po ponownym wczytaniu ustawień zostają, a ustawienia sprzed tej zmiany dostają zwykłe strzałki
  assert.deepEqual(await page.evaluate(() => {
    const now = S.keys, saved = localStorage.getItem('settings'), { right, left, down, up, ...old } = DEFAULTS.keys, seen = [];
    S.keys = { ...DEFAULTS.keys }; recall(); seen.push(S.keys.right, S.keys.left);
    localStorage.setItem('settings', JSON.stringify({ keys: { ...old, drop: 'j' } })); S.keys = { ...DEFAULTS.keys }; recall(); seen.push(S.keys.drop, S.keys.right, S.keys.left);
    localStorage.setItem('settings', saved); S.keys = now; return seen;
  }), ['j', 'arrowup', 'j', 'arrowright', 'arrowleft']);
  await page.click('#more');
  await page.click('[data-ask=right]'); await key('ArrowRight');
  await page.click('[data-ask=left]'); await key('ArrowLeft');
  assert.deepEqual(await page.evaluate(() => ['right', 'left', 'down', 'up'].map(hint)), ['→', '←', '↓', '↑']);
  await page.click('#more');
  await key('k');
  await page.waitForSelector('#pick:enabled');
  assert.deepEqual((await calls('mark')).at(-1).changes, [[0, 'drop']]);
  await key('z');
  await page.waitForSelector('#pick:enabled');

  // wszystko zostaje po ponownym uruchomieniu
  await key('F11');
  await key('g');
  await open();
  assert.deepEqual(await page.evaluate(() => [S.sort, S.level, S.pattern, S.use.frame, S.use.comp, S.keys.drop, S.full, S.over]), ['sharp', 2, 'golden', true, true, 'k', true, 'grid']);
  assert.deepEqual(await calls('fullscreen'), [{ on: true }]);
  assert.equal(await page.locator('.over .spot').count(), 1);
  await page.click('#more');
  // foldery to praca użytkownika, więc zostają
  await page.evaluate(() => { S.folders.lut.list[0].name = 'Mój'; });
  await page.click('#reset');
  assert.equal(await page.evaluate(() => S.folders.lut.list[0].name), 'Mój');
  await page.waitForFunction(() => !S.full);
  assert.ok(await page.evaluate(() => Object.keys(DEFAULTS).every(k => k === 'folders' || JSON.stringify(S[k]) === JSON.stringify(DEFAULTS[k]))));
  await page.evaluate(() => localStorage.setItem('settings', '{"sort":"zło","level":9,"use":5,"keys":{"drop":"k"}}'));
  await open();
  assert.ok(await page.evaluate(() => S.sort === 'total' && S.level === 1 && S.keys.drop === 'k' && S.keys.keep !== 'k' && S.use.sharp));

  // skrót dodany w nowej wersji ustępuje klawiszowi przypisanemu wcześniej
  await page.evaluate(() => localStorage.setItem('settings', '{"keys":{"drop":"x","keep":"q"}}'));
  await open();
  assert.ok(await page.evaluate(() => S.keys.drop === 'x' && S.keys.keep === 'q' && S.keys.all !== 'x' && new Set(Object.values(S.keys)).size === Object.keys(S.keys).length));
  await page.evaluate(() => localStorage.clear());
  await open();
  // trzecie zdjęcie to sam RAW, domyślnie ukryty
  await page.evaluate(() => showOnly('all'));

  // kadrowanie: propozycja, ręczna zmiana, granice zdjęcia i zapis
  await key('c');
  await page.waitForFunction(() => document.querySelector('#cropSaid').textContent.includes('Wyprostowano o 2,0°'));
  const crop = () => page.evaluate(() => ({ ...C.r, ok: inside(C.r) }));
  let c = await crop();
  near(c.a, -2); near(c.w / c.h, 1.5); assert.ok(c.ok);
  // pasek propozycji: polecana jest wybrana, a klik ustawia ramkę, linie i proporcje
  const idea = k => page.locator(`#cropIdeas [data-idea=${k}]`), picked = () => page.evaluate(() => [...document.querySelectorAll('#cropIdeas [aria-pressed=true]')].map(b => b.dataset.idea).join());
  assert.deepEqual(await page.locator('#cropIdeas button').allTextContents(), ['Wyprostowane', 'Trójpodział', 'Złoty podział', 'Centralna', 'Bliżej', 'Pion 4:5', 'Szeroki 16:9', 'Bez zmian']);
  assert.deepEqual([await picked(), await text('#cropPick'), await page.locator('#cropBest').isVisible(), await idea('level').getAttribute('aria-label')], ['level', 'Wyprostowane', true, 'Wyprostowane, polecany']);
  await idea('thirds').click();
  c = await crop();
  near(c.w, 4200, 1); near(c.x, 600, 1); assert.ok(c.ok);
  assert.deepEqual([await picked(), await text('#cropSaid'), await page.locator('#cropBest').isVisible()], ['thirds', 'Twarz jest na przecięciu linii trójpodziału. Wyprostowano o 2,0°.', false]);
  // miniatura pokazuje dokładnie to, co ramka: zdjęcie w tej samej skali i miejscu
  const mini = await page.evaluate(() => { const s = document.querySelector('[data-idea=thirds] .shot'), i = s.firstElementChild, k = s.clientWidth / C.r.w; return [i.offsetWidth / (C.W * k), i.offsetHeight / (C.H * k), i.offsetLeft / k, i.offsetTop / k]; });
  near(mini[0], 1, .02); near(mini[1], 1, .02); near(mini[2], 4200 / 2 - 600, 40); near(mini[3], 2800 / 2, 40);
  await idea('golden').click();
  assert.ok((await text('#cropSaid')).startsWith('Twarz jest na linii złotego podziału') && await page.locator('#cropFrame').getAttribute('data-rule') === 'golden');
  await idea('tall').click();
  c = await crop();
  near(c.w / c.h, .8);
  assert.deepEqual([await page.locator('[data-ratio="1.25"]').getAttribute('aria-pressed'), await text('[data-ratio="1.25"]')], ['true', '4:5']);
  await idea('wide').click();
  assert.deepEqual([await page.locator('#cropRatios [aria-pressed=true]').textContent(), (await crop()).h < 3100], ['16:9', true]);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/crop-ideas.png' });
  // klawisz A wraca do polecanego kadru
  await key('a');
  assert.equal(await picked(), 'level');
  const frame = async () => page.locator('#cropFrame').boundingBox();
  const f = await frame();
  // ramka na ekranie jest prosta i ma proporcje kadru, a zdjęcie jest obrócone
  near(f.width / f.height, 1.5);
  assert.ok((await page.locator('#cropPhoto').getAttribute('style')).includes('rotate(-2deg)'));
  await page.mouse.move(f.x + f.width / 2, f.y + f.height / 2);
  await page.mouse.down(); await page.mouse.move(f.x + 3000, f.y + 3000); await page.mouse.up();
  c = await crop();
  assert.ok(c.ok && c.x > 50 && c.y > 50);
  assert.deepEqual([await picked(), await text('#cropPick')], ['', 'Twój kadr']);
  near(c.w, 5400, 1);
  const g = await frame();
  await page.mouse.move(g.x, g.y);
  await page.mouse.down(); await page.mouse.move(g.x + 300, g.y + 40, { steps: 4 }); await page.mouse.up();
  const small = await crop();
  // róg po przekątnej stoi w miejscu, proporcje się nie zmieniają
  assert.ok(small.ok && small.w < c.w); near(small.w / small.h, 1.5); near(small.x + small.w / 2, c.x + c.w / 2, 1); near(small.y + small.h / 2, c.y + c.h / 2, 1);
  for (const a of [15, -15, 0, 7.3]) { await page.evaluate(a => rotate(a), a); assert.ok((await crop()).ok, 'obrót ' + a); }
  await page.evaluate(() => rotate(-2));
  near((await crop()).w, small.w, 1);
  await page.click('[data-ratio=free]');
  const h = await frame();
  await page.mouse.move(h.x + h.width / 2, h.y);
  await page.mouse.down(); await page.mouse.move(h.x + h.width / 2, h.y + 100); await page.mouse.up();
  c = await crop();
  near(c.w, small.w, 1); assert.ok(c.h < small.h && c.ok);
  // „Bez zmian” zamyka okno i nic nie zapisuje
  await idea('keep').click();
  assert.deepEqual([await text('#cropSave'), await text('#cropNote')], ['Zostaw, jak jest', 'Zdjęcie się nie zmieni.']);
  await page.click('#cropSave');
  assert.ok(await page.locator('#crop').isHidden());
  assert.equal((await calls('approve')).length + (await calls('set_edits')).length, 0);
  // spóźnione propozycje nie nadpisują ręcznej zmiany
  await page.evaluate(() => window.hold = true);
  await key('c');
  assert.ok(await page.locator('#cropIdeas button').first().isDisabled());
  await page.locator('#cropAngle').fill('5');
  await page.evaluate(() => window.hold = false);
  await page.waitForSelector('#cropIdeas [data-idea=keep]');
  near((await crop()).a, 5); assert.equal(await picked(), '');
  await key('Escape');
  // bez propozycji nadal można kadrować ręcznie
  await page.evaluate(() => window.fail = true);
  await key('c');
  await page.waitForFunction(() => document.querySelector('#cropSaid').textContent.includes('test propozycji'));
  assert.deepEqual(await page.locator('#cropIdeas button').allTextContents(), ['Bez zmian']);
  await key('Escape');
  // zdjęcie, w którym nie ma czego poprawiać
  await page.evaluate(() => { window.fail = false; window.fine = true; });
  await key('c');
  await idea('level').waitFor();
  assert.equal(await page.locator('#cropIdeas button').first().getAttribute('aria-label'), 'Bez zmian, polecany');
  assert.ok(await picked() === 'keep' && (await text('#cropSaid')).startsWith('Ten kadr jest już dobry'));
  await key('Enter');
  assert.ok(await page.locator('#crop').isHidden());
  await page.evaluate(() => window.fine = false);
  await key('c');
  await idea('level').waitFor();
  await page.click('[data-ratio="1"]');
  await page.waitForFunction(() => document.querySelector('#cropSaid').textContent.includes('2 z 3 twarzy'));
  assert.equal((await calls('frame')).at(-1).ratio, 1);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/crop.png' });
  // skróty głównego okna nie działają pod kadrowaniem
  const marks = (await calls('mark')).length;
  await key('Delete'); await key('k');
  assert.equal((await calls('mark')).length, marks);
  await page.evaluate(() => window.fail = true);
  await page.click('#cropSave');
  await page.waitForFunction(() => document.querySelector('#cropSaid').textContent.includes('test zapisu poprawki'));
  await page.evaluate(() => window.fail = false);
  // „Zapisz” zapamiętuje kadr: zdjęcie ma nowy kształt, a plik zostaje
  await page.click('#cropSave');
  await page.waitForSelector('#crop', { state: 'hidden' });
  assert.equal((await calls('approve')).length, 0);
  assert.ok((await text('#stage .kindbar')) === 'Niezapisana korekta' && (await text('#message')).includes('zapisany w ustawieniach'));
  assert.ok((await page.locator('.photo .full').getAttribute('src')).match(/\/view\/1\/0\?\d+$/));
  assert.equal(await text('[data-view=fix] b'), '1');
  // ponowne otwarcie zaczyna od tego kadru, a propozycje go nie ruszają
  const waiting = await page.evaluate(() => S.edits[0].crop);
  await key('c'); await idea('level').waitFor();
  c = await crop();
  near(c.w / 1, waiting.w * await page.evaluate(() => C.W), 2); assert.equal(await page.evaluate(() => C.ratio), '');
  assert.ok((await page.locator('#cropPhoto').getAttribute('src')).includes('/tview/'));
  await page.click('#cropCopy');
  await page.waitForSelector('#crop', { state: 'hidden' });
  const sent = (await calls('approve')).at(-1);
  assert.ok(sent.jobs[0][0] === 0 && sent.turn === 1 && !sent.over && sent.jobs[0][1].crop.w <= 1 && sent.jobs[0][1].crop.h <= 1);
  assert.deepEqual(await page.evaluate(() => S.edits), {});
  assert.ok((await text('#message')).includes('A0_kadr.JPG'));
  // kadr jest osobnym zdjęciem z oceną, od razu na ekranie
  assert.deepEqual(await page.evaluate(() => [S.shots.length, S.cur, S.shots[3].name, Math.round(score(3, 'total'))]), [4, 3, 'A0_kadr', 94]);
  assert.ok((await text('#stage .kindbar')) === 'Kadr');
  assert.equal(await page.locator('#strip .card').count(), 3);
  // lepiej oceniony kadr zostaje, ale nie odrzuca oryginału z RAW-em
  assert.deepEqual(await page.evaluate(() => [leaders(current()), plan(current()).changes, weakerIds(current())]), [[0], [[0, 'keep'], [3, 'keep'], [1, 'drop'], [2, 'drop']], [1, 2]]);
  assert.deepEqual(await page.evaluate(() => { S.marks[key(3)] = 'keep'; const p = plan(current()).changes; delete S.marks[key(3)]; return p; }), [[0, 'keep'], [1, 'drop'], [2, 'drop']]);
  assert.deepEqual(await page.evaluate(() => { [0, 1, 2].forEach(i => S.marks[key(i)] = 'drop'); const p = plan(current()).changes; S.marks = {}; return p; }), [[3, 'keep']]);
  await page.evaluate(() => { S.cur = 0; render(); });
  await key('c');
  assert.ok((await text('#cropNote')).includes('1 kadr'));
  await key('Escape');
  assert.ok(await page.locator('#crop').isHidden());
  // sam RAW: nie ma czego kadrować
  await page.evaluate(() => { S.cur = 2; render(); });
  assert.equal(await page.locator('[data-tool=crop]').count(), 0);
  await key('c');
  assert.ok(await page.locator('#crop').isHidden());
  assert.equal(await page.locator('[data-tool=light]').count(), 0);

  // światło: domyślnie sama ekspozycja, a światła i cienie zostają bez zmian po włączeniu
  await page.evaluate(() => { S.cur = 0; render(); });
  await key('l');
  const v = () => page.evaluate(() => L.v), slide = (id, v) => page.locator('#' + id).evaluate((e, v) => { e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); }, v);
  await page.waitForFunction(() => document.querySelector('#lightSaid').textContent.includes('Twarze będą jaśniejsze o 0,5 EV') && document.querySelector('#lightPhoto').src.startsWith('blob:'));
  assert.deepEqual(await v(), { exposure: .5, highlights: 0, shadows: 0 });
  assert.ok(await page.locator('#light-shadows').isHidden());
  await slide('light-exposure', .8);
  await page.waitForFunction(() => L.v.exposure === .8);
  const mode = (k, m) => page.click(`[data-tone=${k}] [data-mode=${m}]`);
  await mode('shadows', 'keep');
  await page.waitForFunction(() => L.v.shadows === -.4);
  await mode('shadows', 'auto');
  await page.waitForFunction(() => L.v.shadows === .3);
  assert.deepEqual(await v(), { exposure: .8, highlights: 0, shadows: .3 });
  assert.ok(await page.locator('#light-shadows').isHidden() && await page.locator('#light-highlights').isHidden());
  // „Ręcznie” zaczyna od tego, co było, i dopiero suwak coś zmienia
  await mode('shadows', 'own');
  assert.ok(await page.locator('#light-shadows').isVisible());
  await page.waitForFunction(() => document.querySelector('#light-shadows-text').textContent === '+30');
  await slide('light-shadows', -.2);
  await page.waitForFunction(() => L.v.shadows === -.2);
  await mode('highlights', 'keep');
  await page.waitForFunction(() => L.v.highlights === -.4);
  await page.waitForFunction(() => !L.busy);
  assert.deepEqual((await calls('light_view')).at(-1).light, { exposure: .8, highlights: -.4, shadows: -.2 });
  assert.deepEqual(await page.evaluate(() => JSON.parse(localStorage.getItem('settings')).tones), { highlights: 'keep', shadows: 'own' });
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/light.png' });
  // kolor: drugi panel tego samego okna, zapisywany razem ze światłem
  assert.ok(await page.locator('#looks').isHidden() && await page.locator('#color-warm').isHidden());
  await page.click('#lightTabs [data-tab=color]');
  assert.ok(await page.locator('#looks').isVisible() && await page.locator('#light-exposure').isHidden() && await page.locator('#color-power').isDisabled());
  await page.waitForFunction(() => L.tiles.size === 17 && [...document.querySelectorAll('#looks [data-at]')].every(s => s.style.background.includes('blob:')));
  assert.deepEqual((await calls('color_sheet')).at(-1).light, { exposure: .8, highlights: -.4, shadows: -.2 });
  await page.click('[data-look=warm]');
  assert.deepEqual([await text('#colorPick'), await page.locator('#lookTiles [aria-pressed=true]').count(), await page.locator('#color-power').isEnabled()], ['Ciepły', 1, true]);
  await slide('color-power', .6); await slide('color-tint', -.25);
  // R i B chodzą po całych krokach, jak w aparacie
  await slide('color-red', 3); await slide('color-blue', -4.4);
  assert.deepEqual(await page.evaluate(() => [L.c.red, L.c.blue]), [3, -4]);
  assert.deepEqual([await text('#color-power-text'), await text('#color-tint-text'), await text('#color-red-text'), await text('#color-blue-text')], ['60%', '−25', '+3', '−4']);
  // dwa rzadsze suwaki są pod „Więcej”, a program pamięta, że je pokazano
  assert.ok(await page.locator('#color-clarity').isHidden() && await page.locator('#color-vignette').isHidden());
  await page.click('#colorMore');
  await slide('color-clarity', .4); await slide('color-vignette', .3);
  assert.ok(await page.evaluate(() => JSON.parse(localStorage.getItem('settings')).more));
  await page.waitForFunction(() => !L.busy);
  assert.deepEqual((await calls('light_view')).at(-1).color, { style: 'warm', power: .6, second: '', mix: false, share: 1, more: [], warm: 0, tint: -.25, red: 3, blue: -4, contrast: 0, saturation: 0, clarity: .4, vignette: .3 });
  // w ruchu suwaka mały podgląd, a po chwili pełny
  await page.waitForFunction(() => { const v = window.calls.filter(c => c.method === 'light_view'); return v.some(c => c.args.quick) && !v.at(-1).args.quick; });
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/color.png' });
  await key('a');
  await page.waitForFunction(() => document.querySelector('#colorAbout').textContent === 'Zdjęcie będzie chłodniejsze i mniej zielone.');
  assert.deepEqual(await page.evaluate(() => [L.c.warm, L.c.tint, L.c.style, L.c.clarity]), [-.2, .1, 'warm', .4]);
  await page.locator('#color-clarity').dblclick();
  assert.equal(await page.evaluate(() => L.c.clarity), 0);
  // własny LUT od razu działa, błędny plik mówi dlaczego, a usunięty wraca do zdjęcia bez stylu
  await page.click('#addOpen'); await page.click('#lookLoad'); assert.ok(await page.locator('#addMenu').isHidden());
  await page.waitForFunction(() => L.c.style === 'lut:Kodak <2383>' && !L.wait && L.tiles.size === 18);
  assert.ok((await text('#colorAbout')).includes('zly.cube') && await text('#colorPick') === 'Kodak <2383>');
  await page.hover('[data-look^="lut:"]');
  await page.click('[data-forget]');
  await page.waitForFunction(() => L.c.style === '' && document.querySelectorAll('#looks [data-look]').length === 17);
  assert.equal((await calls('lut_remove')).at(-1).style, 'lut:Kodak <2383>');
  // usunięcie można przez chwilę cofnąć, przyciskiem albo Ctrl+Z, i wraca też wybór stylu
  const back = () => page.waitForFunction(() => L.c.style === 'lut:Kodak <2383>' && document.querySelectorAll('#looks [data-look]').length === 18);
  assert.equal(await text('#lutGone span'), 'Styl „Kodak <2383>” jest w Koszu');
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/undo.png' });
  // nieudane cofnięcie można powtórzyć
  await page.evaluate(() => window.fail = true); await page.click('#lutUndo');
  await page.waitForFunction(() => document.querySelector('#colorAbout').textContent.includes('test cofania'));
  await page.evaluate(() => window.fail = false);
  await page.click('#lutUndo'); await back();
  assert.ok(await page.locator('#lutUndo').isHidden());
  await page.hover('[data-look^="lut:"]'); await page.click('[data-forget]'); await page.waitForSelector('#lutUndo');
  await page.keyboard.press('Control+z'); await back();
  await page.hover('[data-look^="lut:"]'); await page.click('[data-forget]'); await page.waitForSelector('#lutUndo');
  await page.click('[data-look=mono]');
  await page.evaluate(() => hideGone());
  // po kliknięciu kafelka spacja od razu pokazuje oryginał
  await page.keyboard.down(' ');
  assert.ok(await page.locator('#lightTag').isVisible());
  await page.keyboard.up(' ');
  assert.equal(await page.evaluate(() => L.c.style), 'mono');
  // błąd jednego stylu nie zatrzymuje podglądu następnego
  await page.click('[data-look=faded]'); await page.click('[data-look=mono]');
  await page.waitForFunction(() => !L.busy);
  assert.equal((await calls('light_view')).at(-1).color.style, 'mono');
  assert.equal(await text('#colorAbout'), 'Bez koloru, z jasną skórą i wyraźnym światłem.');
  await key('l');
  assert.ok(await page.locator('#light-exposure').isVisible() && await page.locator('#looks').isHidden());
  assert.equal(await page.evaluate(() => L.c.style), 'mono');
  await page.waitForFunction(() => !L.busy);
  await page.focus('#light');
  await page.keyboard.down(' ');
  assert.ok((await page.locator('#lightPhoto').getAttribute('src')).includes('/cview/1/0') && await page.locator('#lightTag').isVisible());
  await page.keyboard.up(' ');
  assert.ok((await page.locator('#lightPhoto').getAttribute('src')).startsWith('blob:'));
  const kept = (await calls('mark')).length;
  await key('Delete'); await key('k'); await key('c');
  assert.ok((await calls('mark')).length === kept && await page.locator('#crop').isHidden());
  // pytanie pokazuje oryginał i wynik, a rezygnacja klawiszem Esc zostawia otwartą Korektę
  await page.click('#lightOver'); await page.waitForSelector('#overBox[open]');
  assert.ok((await text('#overKept')).startsWith('Ukryty i bezpieczny, ') && await page.locator('#overTo').evaluate(e => e.src.startsWith('blob:')));
  await key('Escape'); await page.waitForFunction(() => !L.wait); assert.ok(await page.locator('#overBox').isHidden() && await page.locator('#light').isVisible());
  await page.evaluate(() => window.fail = true);
  await page.click('#lightOver'); await page.click('#overYes');
  await page.waitForFunction(() => document.querySelector('#lightSaid').textContent.includes('test zapisu zdjęcia'));
  await page.evaluate(() => window.fail = false);
  await page.click('#lightOver'); await page.click('#overYes');
  await page.waitForSelector('#light', { state: 'hidden' });
  const { over, jobs: [[litId, lit]] } = (await calls('approve')).at(-1);
  assert.ok(over && litId === 0 && lit.light.exposure === .8 && lit.color.style === 'mono' && lit.color.tint === .1);
  assert.ok((await text('#message')).includes('Oryginał jest zachowany') && (await page.locator('.photo .full').getAttribute('src')).match(/\/view\/1\/0\?\d+$/));
  await key('l');
  await page.waitForFunction(() => L?.v.exposure === .5);
  await page.click('#lightZero');
  await page.waitForFunction(() => Object.values(L.v).every(v => !v) && S.tones.highlights === 'plain' && S.tones.shadows === 'plain');
  assert.ok(await page.locator('#lightCopy').isDisabled() && await page.locator('#lightOver').isDisabled());
  await key('Escape');
  assert.ok(await page.locator('#light').isHidden());
  // osobna ikona otwiera od razu kolor i nie zmienia światła
  const planned = (await calls('light_plan')).length;
  await page.evaluate(() => window.fail = true);
  await page.click('[data-tool=color]');
  assert.ok(await page.locator('#looks').isVisible() && await page.locator('#lightCopy').isDisabled());
  assert.equal((await calls('light_plan')).length, planned);
  await page.evaluate(() => window.fail = false);
  await page.click('[data-look=film]');
  assert.ok(await page.locator('#lightCopy').isEnabled());
  await slide('color-power', 0);
  assert.ok(await page.locator('#lightCopy').isDisabled());
  // drugi klik w styl go zdejmuje, a trzeci zakłada z tą samą siłą
  await slide('color-power', .6); await page.click('[data-look=film]');
  assert.deepEqual([await page.evaluate(() => L.c.style), await page.locator('[data-look=film]').getAttribute('aria-pressed')], ['', 'false']);
  await page.click('[data-look=film]');
  assert.deepEqual(await page.evaluate(() => [L.c.style, L.c.power]), ['film', .6]);
  await slide('color-power', 1); await page.click('#lightZero');
  assert.ok(await page.locator('#lightCopy').isDisabled() && await page.evaluate(() => L.c.style === '' && L.c.power === 1));
  await manyLuts(page, { calls, text, slide, key });
  await key('Escape');
  await key('b');
  assert.ok(await page.locator('#colorPick').isVisible());
  // kolejność: podobne barwy obok siebie, a przeciągnięcie przestawia kafelek i niczego nie wybiera
  const row = () => page.locator('#lookTiles .cell>:first-child').evaluateAll(b => b.map(x => x.dataset.look ?? x.dataset.preset));
  const drag = async (a, b, by = 0) => {
    const box = async s => { const r = await page.locator(s).boundingBox(); return [r.x + r.width / 2, r.y + r.height / 2]; };
    const [x, y] = await box(a), [to] = await box(b);
    await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move((x + to) / 2, y, { steps: 4 }); await page.mouse.move(to + by, y, { steps: 4 });
    if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/przeciaganie.png' });
    await page.mouse.up();
  };
  const usual = ['', 'warm', 'retro', 'film', 'negative', 'portrait', 'bold', 'forest', 'meadow', 'golden', 'rust', 'noon', 'cool', 'faded', 'mono', 'plain', 'silver'];
  await page.waitForFunction(() => L.looks);
  assert.deepEqual([await row(), await page.locator('.fold .tab span').allTextContents()], [usual, ['Ciepłe', 'Na co dzień', 'Natura', 'Street', 'Stonowane']]);
  await folders(page, row, drag, usual);
  await page.click('[data-strip=grouped]');
  assert.equal(await page.locator('.fold').count(), 0);
  assert.deepEqual(await row(), usual);
  await drag('[data-look=mono]', '[data-look=retro]', -20);
  assert.deepEqual([await row(), await page.evaluate(() => L.c.style)], [['', 'warm', 'mono', 'retro', 'film', 'negative', 'portrait', 'bold', 'forest', 'meadow', 'golden', 'rust', 'noon', 'cool', 'faded', 'plain', 'silver'], '']);
  // „Bez stylu” zostaje pierwszy, także gdy kafelek wyjedzie poza pasek
  await drag('[data-look=film]', '[data-look=""]', -60);
  assert.deepEqual((await row()).slice(0, 3), ['', 'film', 'warm']);
  assert.deepEqual(await page.evaluate(() => JSON.parse(localStorage.getItem('settings')).order.lut.slice(0, 2)), ['film', 'warm']);
  // nowy styl w programie staje za swoim sąsiadem, a wczytany na końcu
  assert.deepEqual(await page.evaluate(() => ordered([{ id: 'a' }, { id: 'n' }, { id: 'b' }, { id: 'x', own: ['lut', 'x'] }], ['b', 'a', 'dawny']).map(t => t.id)), ['b', 'a', 'n', 'x']);
  await page.click('[data-look=film]');
  assert.equal(await page.evaluate(() => L.c.style), 'film');
  await page.click('[data-kind=preset]');
  assert.equal((await row()).at(-1), 'preset:market');
  await drag('[data-preset="preset:report"]', '[data-preset="preset:album"]', -20);
  assert.deepEqual([(await row())[0], await page.evaluate(() => L.preset)], ['preset:report', null]);
  await page.evaluate(() => { S.order = structuredClone(DEFAULTS.order); remember(); });
  await page.click('[data-kind=lut]');
  assert.deepEqual(await row(), usual);
  await page.click('#lightZero');
  // efekty: klik włącza i pokazuje suwaki, a drugi klik albo ptaszek wyłącza bez utraty ustawień
  const shown = async () => { await page.waitForTimeout(200); await page.waitForFunction(() => !L.busy); return (await calls('light_view')).at(-1).effects; };
  await page.click('[data-kind=fx]');
  assert.deepEqual([await page.locator('[data-fx]').count(), await page.locator('#colorLut').isHidden(), await page.locator('#lightAuto').isHidden()], [8, true, true]);
  await page.waitForFunction(() => [...document.querySelectorAll('#lookTiles [data-at]')].every(s => s.style.background.includes('blob:')));
  await page.click('[data-fx="fx:grain"]');
  await slide('fx-amount', .8); await page.click('[data-fxkind=coarse]');
  assert.equal(await text('#fx-amount-text'), '80%');
  const seed = await page.evaluate(() => L.seed);
  assert.deepEqual(await shown(), { seed, grain: { kind: 'coarse', amount: .8, size: .4 } });
  await page.click('[data-fx="fx:chips"]');
  await page.click('#fxRandom'); await page.click('#fxRandom');
  assert.deepEqual((await shown()).chips, { amount: .55, size: .4, dark: .5, layout: 2 });
  assert.equal(await text('[data-kind=fx] i'), '2');
  await page.click('[data-tick=grain]');
  assert.deepEqual([Object.keys(await shown()), await page.locator('[data-tick=grain]').getAttribute('aria-checked')], [['seed', 'chips'], 'false']);
  await page.click('[data-tick=grain]');
  assert.equal((await shown()).grain.amount, .8);
  const grain = page.locator('[data-fx="fx:grain"]'), isOn = async t => [await t.getAttribute('aria-pressed'), await page.evaluate(() => L.fx.grain.on)];
  await grain.click();
  assert.deepEqual([await isOn(grain), Object.keys(await shown()), await page.locator('#fxOn').isChecked()], [['false', false], ['seed', 'chips'], false]);
  await grain.click();
  assert.deepEqual([await isOn(grain), (await shown()).grain.amount], [['true', true], .8]);
  // włączony, ale nie wybrany efekt najpierw pokazuje swoje suwaki
  await page.click('[data-fx="fx:chips"]'); await grain.click();
  assert.deepEqual([await isOn(grain), await page.evaluate(() => [L.pick, L.fx.chips.on])], [['true', true], ['grain', true]]);
  await page.locator('#fx-amount').dblclick();
  assert.equal(await page.evaluate(() => L.fx.grain.amount), .5);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/efekty.png' });
  // zapis do pliku: rezygnacja nic nie zmienia, a zapisany efekt dochodzi do paska
  await page.evaluate(() => window.cancel = true); await page.click('#addOpen'); await page.click('#fxSave');
  await page.evaluate(() => window.cancel = false); await page.click('#addOpen'); await page.click('#fxSave');
  await page.waitForSelector('[data-fx^="own-fx:"]');
  assert.deepEqual((await calls('preset_save')).at(-1).effects, { seed: 0, grain: { kind: 'coarse', amount: .5, size: .4 } });
  const mineFx = page.locator('[data-fx^="own-fx:"]');
  if ((await isOn(mineFx))[0] === 'false') await mineFx.click();
  assert.deepEqual(await isOn(mineFx), ['true', true]);
  await mineFx.click(); assert.deepEqual(await isOn(mineFx), ['false', false]);
  await mineFx.click(); assert.deepEqual(await isOn(mineFx), ['true', true]);
  // preset ustawia wszystko naraz, jego siła osłabia całość oprócz ramki, a zmiana jednego efektu zostawia resztę
  await page.click('[data-kind=preset]');
  assert.equal(await page.locator('[data-preset]').count(), 13);
  await page.click('[data-preset="preset:album"]');
  assert.deepEqual([await text('#colorPick'), await page.evaluate(() => L.c.style), await page.locator('.partsOf button').count()], ['Album 1974', 'retro', 5]);
  // drugi klik zdejmuje preset i wraca to, co było przed nim, także po przejściu przez inny preset i po cofnięciu
  const was = () => page.evaluate(() => [L.preset, L.c.style, active()]);
  await page.click('[data-preset="preset:slide"]'); await page.click('[data-preset="preset:slide"]');
  assert.deepEqual(await was(), [null, '', ['grain', 'chips']]);
  await page.click('[data-preset="preset:album"]'); await page.waitForTimeout(500);
  await page.click('[data-preset="preset:album"]'); await page.waitForTimeout(500);
  assert.deepEqual([await was(), await page.evaluate(() => L.steps[L.step].what)], [[null, '', ['grain', 'chips']], 'Bez presetu']);
  await key('Control+z');
  assert.deepEqual((await was()).slice(0, 2), ['preset:album', 'retro']);
  await page.click('[data-preset="preset:album"]');
  assert.deepEqual(await was(), [null, '', ['grain', 'chips']]);
  await page.click('[data-preset="preset:album"]');
  await slide('preset-strength', .5);
  const half = await shown();
  assert.deepEqual([half.grain.amount, half.leak.amount, half.frame.width, (await calls('light_view')).at(-1).color.power], [.21, .2, .4, .48]);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/presety.png' });
  await page.click('[data-go=leak]');
  await slide('fx-amount', .9);
  assert.deepEqual([(await shown()).grain.amount, (await shown()).leak.amount], [.21, .9]);
  // gotowego presetu nie da się nadpisać: zmiany idą do kopii, a „Cofnij zmiany” wraca do niego
  await page.click('[data-kind=preset]');
  assert.deepEqual([await page.isVisible('#colorNew'), await text('#presetKeep'), await page.locator('.cell.changed').getAttribute('data-cell')], [true, 'Zapisz jako mój preset…', 'preset:album']);
  const changedLook = JSON.stringify(await shown());
  await page.click('#presetBack'); assert.deepEqual([await page.isVisible('#colorNew'), await page.isVisible('#presetKeep'), await page.evaluate(() => [L.preset, L.fx.leak.amount])], [false, false, ['preset:album', .4]]);
  await page.waitForTimeout(500); await key('Control+z'); assert.equal(JSON.stringify(await shown()), changedLook); assert.ok(await page.isVisible('#colorNew'));
  await page.click('#presetKeep'); assert.equal(await page.inputValue('#copyName'), 'Album 1974 2');
  await page.fill('#copyName', 'co?'); await page.click('#copyYes'); assert.match(await text('#copySaid'), /nie da się użyć/);
  await page.fill('#copyName', 'Ciepłe lato'); await page.click('[data-copyto="-2"]'); await page.fill('#copyFolder', 'Wyjazdy');
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/preset-kopia.png' });
  await page.click('#copyYes'); await page.waitForSelector('#copyBox', { state: 'hidden' });
  assert.deepEqual(await page.evaluate(() => [L.preset, folderOf(L.preset), presetChanged(), JSON.stringify(L.own.presets.at(-1).effects.leak.amount)]), ['own-preset:Ciepłe lato', 'Wyjazdy', false, '0.9']);
  assert.equal(JSON.stringify(await shown()), changedLook);
  // zmiany w swoim presecie zapisuje jeden przycisk, a „Cofnij” oddaje poprzednie ustawienia; zdjęcie zostaje
  await page.click('[data-go=leak]'); await slide('fx-amount', .7); await page.click('[data-kind=preset]');
  assert.deepEqual([await text('#presetKeep'), await page.isVisible('#colorNew')], ['Zapisz zmiany w presecie', true]); assert.match(await text('#colorAbout'), /folder „Wyjazdy”/);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/preset-zmiana.png' });
  await page.click('#presetKeep'); await page.waitForFunction(() => !presetChanged());
  assert.deepEqual([(await calls('preset_keep')).at(-1).name, (await calls('preset_keep')).at(-1).effects.leak.amount, await text('#lutGone span')], ['Ciepłe lato', .7, 'Preset „Ciepłe lato” ma nowe ustawienia']);
  await page.click('#lutUndo'); await page.waitForFunction(() => presetChanged()); assert.deepEqual([await page.evaluate(() => window.ownPresets.at(-1).effects.leak.amount), (await shown()).leak.amount], [.9, .7]);
  // kopia z plikiem na dysku
  await page.click('#presetCopy'); assert.equal(await page.inputValue('#copyName'), 'Ciepłe lato 2'); await page.click('#copyFile');
  await page.waitForFunction(() => document.querySelector('#colorAbout').textContent.includes('D:\\')); assert.deepEqual((await calls('preset_file')).at(-1), { name: 'Ciepłe lato 2' });
  await page.evaluate(() => { window.ownPresets = []; S.folders = { ...S.folders, preset: { list: [], rest: false } }; S.grouped = false; remember(); return readOwn(); });
  await page.click('[data-preset="preset:album"]'); await page.click('[data-go=leak]'); await slide('fx-amount', .9); await page.evaluate(() => { L.fx.grain.amount = .21; drawLight(); previewLight(); });
  // własny preset: zapis, usunięcie i cofnięcie
  await page.click('[data-kind=preset]'); await page.click('#addOpen'); await page.click('#presetSave');
  await page.waitForSelector('[data-preset^="own-preset:"]');
  assert.ok((await text('#colorAbout')).includes('„Mój <1>”'));
  // zapisany preset jest od razu wybrany, więc pierwszy klik go zdejmuje
  await page.click('[data-preset^="own-preset:"]');
  assert.equal(await page.evaluate(() => L.preset), null);
  await page.click('[data-preset^="own-preset:"]');
  await page.waitForFunction(() => !L.wait && document.querySelector('#colorPick').textContent === 'Mój <1>');
  await page.hover('[data-preset^="own-preset:"]'); await page.click('[data-what=preset]');
  await page.waitForFunction(() => !document.querySelector('[data-preset^="own-preset:"]'));
  assert.ok((await text('#lutGone span')).includes('Preset „Mój <1>”') && (await shown()).leak.amount === .9);
  await page.click('#lutUndo'); await page.waitForSelector('[data-preset^="own-preset:"]');
  // zapis przy zdjęciu, ponowne otwarcie i powrót do zdjęcia bez niczego
  await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' });
  const fixed = (await calls('set_edits')).at(-1).changes[0][1];
  assert.deepEqual([fixed.effects.seed, fixed.effects.leak.amount, fixed.effects.frame.color], [seed, .9, 'cream']);
  // ramka zmienia proporcje, więc znaki policzone dla całego pliku znikają
  near(await page.evaluate(() => aspect(0)), (1.5 + 2 * .049) / (1 + 2 * .049), .001);
  assert.ok((await page.evaluate(() => fixWords(S.edits[0]))).includes('ramka') && await page.evaluate(() => reshaped(0)));
  near(await page.evaluate(() => unframe(0, aspect(0))), 1.5, .001);
  await key('b');
  assert.deepEqual(await page.evaluate(() => [active().length, L.fx.leak.amount]), [4, .9]);
  await page.click('#lightZero');
  assert.deepEqual(await page.evaluate(() => [active().length, untouched()]), [0, true]);
  await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' });
  assert.ok(!await page.evaluate(() => S.edits[0]?.effects));
  await levels(page, { calls, text, slide, key });
  await notes(page, { calls, text, slide, key });
  await leaves(page, { calls, text, key });
  await history(page, key, slide);
  await wornPreset(page, key, slide);
  await onTheWeb(page, { key, text, calls, slide });
  // pytajnik przy ocenie tłumaczy miarę i mówi o tym zdjęciu, a skróty klawiszowe pod oknem nie działają
  await page.evaluate(() => { S.use.comp = true; S.pattern = 'thirds'; render(); });
  await page.locator('[data-tell=comp]').first().click();
  assert.deepEqual([await text('#tellTitle'), (await text('#tellText')).includes('Temat leży w 50% szerokości i 50% wysokości')], ['Kompozycja', true]);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/pytajnik.png' });
  await key('c'); assert.ok(await page.locator('#crop').isHidden());
  await page.click('#tellClose');
  for (const by of await page.evaluate(() => Object.keys(TELL))) { await page.evaluate(by => tell(by), by); assert.ok((await text('#tellText')).length > 60); await key('Escape'); }
  // korekta koloru nie zmienia kadru, więc kopia ma tyle samo punktów za kompozycję co oryginał
  assert.deepEqual(await page.evaluate(() => {
    const old = [S.shots, S.info], a = { ...S.info[0], spot: [.46, .39], steady: false };
    S.shots = ['X', 'X_korekta', 'X_korekta_korekta', 'X_kadr'].map((name, id) => ({ ...old[0][0], id, name, raw: null }));
    S.info = [a, { ...a, spot: [.47, .39] }, { ...a, spot: [.48, .4] }, { ...a, width: 100, spot: [.5, .5] }];
    const r = S.shots.map(x => Math.round(score(x.id, 'comp')));
    [S.shots, S.info] = old; return [r[1] - r[0], r[2] - r[0], r[3] === r[0]];
  }), [0, 0, false]);
  // ramka i rysy nie robią zdjęcia ostrzejszym ani czystszym: dawna kopia nie wygrywa z oryginałem, a nowa mówi, gdzie leży zdjęcie
  assert.deepEqual(await page.evaluate(() => {
    const old = [S.shots, S.info], a = { ...S.info[0], width: 600, height: 400, sharp: 54, face: null, clarity: 72, noise: 2.3, spot: [.46, .39], steady: false };
    const framed = { ...a, width: 700, height: 500, sharp: 58, clarity: 98, noise: .1, spot: [.4, .33] };
    S.shots = ['X', 'X_korekta', 'X_korekta2'].map((name, id) => ({ ...old[0][0], id, name, raw: null }));
    S.info = [a, framed, { ...framed, sharp: 53, clarity: 50, noise: 6, photo: [50, 20, 600, 400] }];
    const all = [1, 2].map(i => ['sharp', 'clarity', 'noise'].map(by => score(i, by)).concat(score(i, 'comp') === score(0, 'comp')));
    const at = document.createElement('div'); at.innerHTML = guides(2); const spot = at.querySelector('.spot').style.left;
    [S.shots, S.info] = old; return [...all, Math.round(parseFloat(spot))];
  }), [[54, 72, 2.3, true], [53, 50, 6, true], 47]);
  await page.evaluate(() => { S.use.comp = false; render(); });
  // wybór stylu, zanim program dobierze światło, niczego nie gubi, a zapis czeka na światło
  await page.evaluate(() => { window.slow = true; window.fail = true; });
  await key('l'); await key('b');
  await page.click('[data-look=film]'); await key('Enter');
  await page.waitForFunction(() => document.querySelector('#colorAbout').textContent.includes('test zapisu poprawki'));
  const [, both] = (await calls('set_edits')).at(-1).changes[0];
  assert.deepEqual([both.light.exposure, both.color.style], [.5, 'film']);
  await page.evaluate(() => { window.slow = false; window.fail = false; });
  await key('Escape');
  // powiadomienie o nowej wersji; nieudana aktualizacja niczego nie psuje
  assert.ok((await text('#update')).includes('0.2.0'));
  assert.equal(await text('#version'), 'Gemma PhotoSelector 0.1.0');
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/update.png' });
  const before2 = await page.evaluate(() => localStorage.getItem('settings'));
  await page.click('#install');
  await page.waitForFunction(() => document.querySelector('#message').textContent.includes('test aktualizacji'));
  assert.ok(await page.locator('#busy').isHidden());
  assert.equal(await page.evaluate(() => localStorage.getItem('settings')), before2);
  await page.click('#later');
  assert.ok(await page.locator('#update').isHidden());
  // sprawdzenie na życzenie zawsze coś odpowiada
  await page.evaluate(() => { window.newest = true; });
  await page.click('#more'); await page.click('#check');
  await page.waitForFunction(() => document.querySelector('#checkSaid').textContent === 'Masz najnowszą wersję (0.1.0).');
  await page.evaluate(() => { window.offline = true; });
  await page.click('#check');
  await page.waitForFunction(() => document.querySelector('#checkSaid').textContent.includes('Brak połączenia'));
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/sprawdz.png' });
  await page.evaluate(() => { window.offline = window.newest = false; });
  await page.click('#check');
  await page.waitForSelector('#update');
  assert.ok(await page.locator('#tools').isHidden());
  await page.click('#later');
  // po aktualizacji jest o tym informacja, a przy wyłączonym sprawdzaniu nie ma zapytania
  await page.evaluate(() => { localStorage.setItem('version', '0.0.9'); S.updates = false; remember(); });
  await open();
  await page.waitForFunction(() => document.querySelector('#message').textContent.includes('w wersji 0.1.0'));
  assert.deepEqual(await calls('check_update'), []);
  await shop(page, { open });
  await news(page, { open, key, text });
  assert.deepEqual(errors, []);
}

/** Program ze Sklepu Microsoft aktualizuje Sklep, a odinstalowanie zabiera oznaczenia. */
async function shop(page, { open }) {
  const shown = () => page.evaluate(() => ['updatesRow', 'checkRow', 'shopNew', 'shopData'].map(id => !$(id).hidden));
  assert.deepEqual(await shown(), [true, true, false, false]);
  await page.evaluate(() => { S.updates = true; remember(); sessionStorage.setItem('shop', '1'); });
  await open(); await page.waitForFunction(() => S.shop);
  assert.deepEqual(await shown(), [false, false, true, true]);
  assert.equal(await page.evaluate(() => window.calls.filter(c => c.method === 'check_update').length), 0);
  assert.ok(await page.locator('#update').isHidden());
  await page.click('#more');
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/sklep.png' });
  await page.click('#more');
  await page.evaluate(() => { S.updates = false; remember(); sessionStorage.removeItem('shop'); });
  await open();
}

/** Okienko „Co nowego”: raz po aktualizacji, nigdy przy pierwszej instalacji. */
async function news(page, { open, key, text }) {
  const seen = () => page.locator('#newsBox').isVisible();
  assert.equal(await seen(), false);
  await page.addInitScript(v => { window.ver = v; }, await page.evaluate(() => NEWS.version));
  await page.evaluate(() => localStorage.setItem('version', '0.11.1')); await open(); await page.waitForSelector('#newsBox[open]');
  for (const [w, h] of [[900, 600], [1440, 900]]) {
    await page.setViewportSize({ width: w, height: h });
    await page.waitForFunction(() => [...document.querySelectorAll('#newsBox img')].every(i => i.complete && i.naturalWidth));
    if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: `target/nowosci-${w}.png` });
    assert.ok(await page.evaluate(() => { const r = $('newsBox').getBoundingClientRect(), b = $('newsClose').getBoundingClientRect(), a = $('newsAll'); a.scrollTop = 1e6; const end = a.lastElementChild.getBoundingClientRect().bottom <= a.getBoundingClientRect().bottom + 1; a.scrollTop = 0; return end && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && b.bottom <= r.bottom && a.scrollWidth <= a.clientWidth; }), 'co nowego ' + w);
  }
  assert.ok((await text('#newsTitle')).includes('Co nowego w '));
  await key('Escape'); assert.equal(await seen(), false);
  await open(); await page.waitForTimeout(150); assert.equal(await seen(), false);
  // pierwsza instalacja: nie ma z czym porównać
  await page.evaluate(() => { localStorage.removeItem('version'); localStorage.removeItem('news'); }); await open(); await page.waitForTimeout(150); assert.equal(await seen(), false);
}

// Oryginał i jego kopie: wspólna ramka, zwijanie do stosu i zapamiętany wybór.
async function versions(browser) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(WAIT);
  await page.route('http://photo.localhost/**', route => { const n = +/(\d+)$/.exec(route.request().url())[1] * 47 % 360; route.fulfill({ contentType: 'image/svg+xml', body: `<svg xmlns="http://www.w3.org/2000/svg" width="900" height="600"><rect width="900" height="600" fill="hsl(${n} 25% 45%)"/></svg>` }); });
  await page.addInitScript(() => {
    // A0: para i dwie kopie, A1: sama para, A2: para z kopią w długiej serii, A3 bez oryginału
    const names = ['A0', 'A1', 'A0_kadr', 'A0_korekta', 'A2', 'A3_korekta', 'A2_korekta', ...Array.from({ length: 6 }, (_, i) => 'B' + i), 'C0', 'C0_kadr'];
    const points = [71, 60, 72, 74, 50, 60, 58, 81, 80, 79, 78, 77, 76, 66, 61];
    const shots = names.map((name, id) => ({ id, name, camera: 'X', time: 1718010500 + name.charCodeAt(1), copies: [], jpg: { rel: name + '.JPG', size: 5e6 }, raw: name.includes('_') ? null : { rel: name + '.RAF', size: 36e6 } }));
    const info = points.map(p => ({ sharp: p, expo: p, total: p, noise: 1, clarity: 86, width: 6000, height: 4000, blown: 0, crushed: 0, faces: 0, face: null, closed: 0, frame: 100, tilt: 0, cut: 0, spot: [.5, .5] }));
    const marks = {};
    window.calls = [];
    window.__TAURI__ = { core: { invoke: async (method, args) => {
      window.calls.push({ method, args });
      if (method === 'initial') return 'C:\\Z';
      if (method === 'open') return { root: args.path, shots, turn: 1, errors: [], marks, legacy: [], gone: [] };
      if (method === 'snapshot') return { turn: 1, info, failed: {}, series: [[0, 1, 2, 3], [4, 5, 6, 7, 8, 9, 10, 11, 12], [13, 14]] };
      if (method === 'charts') return { hist: [], map: [], cols: 0 };
      if (method === 'version') return '0.1.0';
    } } };
  });
  const open = async () => { await visit(page, pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href); await page.waitForSelector('#stage .photo'); };
  const at = f => page.evaluate(f), shot = async n => { if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.waitForTimeout(300); await page.screenshot({ path: `target/wersje-${n}.png` }); } };
  const strip = () => page.locator('#strip .card').evaluateAll(c => c.map(x => S.shots[x.dataset.id].name));
  await open();

  // rozłożone: oryginał i kopie obok siebie, najpierw oryginał, choć korekta ma więcej punktów
  assert.deepEqual(await at(() => ranked(S.series[0]).map(i => S.shots[i].name)), ['A0', 'A0_kadr', 'A0_korekta', 'A1']);
  assert.equal(await at(() => S.shots[S.cur].name), 'A0');
  assert.deepEqual(await strip(), ['A0_kadr', 'A0_korekta', 'A1']);
  assert.equal(await page.locator('#strip .card.kin').count(), 2);
  assert.deepEqual(await page.locator('.kinbar .vers button').allTextContents(), ['Oryginał71', 'Kadr72', 'Korekta74']);
  assert.ok((await page.locator('#strip .card').nth(1).textContent()).includes('+3'));
  await shot('seria');

  // ogniwo zwija do jednego kafelka, a decyzja zbiorcza nie rusza schowanego oryginału
  await page.click('.kinbar [data-fold]');
  assert.deepEqual(await strip(), ['A1']);
  await page.click('.kinbar [data-ver="3"]');
  assert.equal(await at(() => S.cur), 3);
  assert.deepEqual(await strip(), ['A1']);
  await shot('seria-stos');
  assert.deepEqual(await at(() => { const p = plan(current()).changes, w = weakerIds(current()); return [p.filter(c => c[1] === 'drop'), w]; }), [[[1, 'drop']], [1]]);
  // strzałki przechodzą też przez wersje schowane w stosie i nie wychodzą z serii
  const name = () => at(() => S.shots[S.cur].name), first = await at(() => current()), seen = [];
  for (let i = 0; i < 4; i++) { seen.push(await name()); await page.keyboard.press('ArrowRight'); }
  assert.deepEqual([seen[0], [...seen].sort(), await name(), await at(() => current())], ['A0_korekta', ['A0', 'A0_kadr', 'A0_korekta', 'A1'], 'A0_korekta', first]);
  await page.keyboard.press('ArrowLeft'); assert.equal(await name(), 'A1');
  await page.keyboard.press('ArrowRight'); assert.equal(await name(), 'A0_korekta');
  // samo zdjęcie na całym ekranie: strzałki działają, a Esc wraca do tego samego miejsca
  await page.keyboard.press('f');
  assert.deepEqual(await at(() => { const r = document.querySelector('#stage').getBoundingClientRect(); return [document.body.classList.contains('solo'), r.width === innerWidth && r.height === innerHeight, document.elementFromPoint(innerWidth / 2, 5).closest('#stage') != null]; }), [true, true, true]);
  await shot('samo-zdjecie');
  await page.keyboard.press('ArrowRight'); assert.notEqual(await name(), 'A0_korekta'); await page.keyboard.press('ArrowLeft');
  await page.waitForFunction(() => !document.body.classList.contains('awake')); await page.waitForFunction(() => +getComputedStyle(document.querySelector('.photo .tools')).opacity === 0);
  await page.keyboard.press('Escape');
  assert.deepEqual([await at(() => [document.body.classList.contains('solo'), S.lib, S.view]), await name()], [[false, false, 'one'], 'A0_korekta']);
  // spacja idzie tylko po zdjęciach bez decyzji i przechodzi do następnych serii, a strzałki po wszystkich
  const free = await at(() => {
    const cur = S.cur, marks = S.marks, l = shown().flatMap(route), went = [];
    S.marks = {}; S.marks[key(l[1])] = 'keep'; S.marks[key(l[2])] = 'edit'; S.cur = l[0];
    for (let i = 1; i < l.length; i++) { document.body.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true })); went.push(S.cur); }
    const want = [...l.slice(3), l[0], l[3] ?? l[0]].slice(0, went.length);
    for (const i of l) S.marks[key(i)] = 'keep';
    nextFree(); const note = S.note, stay = S.cur === went.at(-1);
    // spacja z dawnego układu klawiszy przechodzi na nową czynność, a własny wybór zostaje
    const keys = [], saved = localStorage.getItem('settings'), now = S.keys;
    const { next, ...old } = DEFAULTS.keys;
    for (const k of [{ ...old, zoom: ' ' }, { ...old, zoom: 'v', best: ' ' }]) { localStorage.setItem('settings', JSON.stringify({ keys: k })); S.keys = { ...DEFAULTS.keys }; recall(); keys.push([S.keys.next, S.keys.zoom, S.keys.best]); }
    if (saved) localStorage.setItem('settings', saved); else localStorage.removeItem('settings');
    Object.assign(S, { keys: now, marks, cur, note: '' }); render();
    return { went, want, note, stay, keys };
  });
  assert.deepEqual(free.went, free.want);
  assert.deepEqual([free.note, free.stay], ['Wszystkie zdjęcia mają już decyzję.', true]);
  assert.deepEqual([free.keys[0], free.keys[1].slice(1)], [[' ', 'p', 'enter'], ['v', ' ']]);
  // odrzucenie kopii odsłania następną wersję i oznacza tylko tę jedną
  await page.keyboard.press('Delete');
  assert.deepEqual(await at(() => [S.shots[S.cur].name, S.marks]), ['A0_kadr', { 'A0_korekta.JPG': 'drop' }]);
  await page.click('#dock [data-undo]');
  assert.deepEqual(await at(() => [S.shots[S.cur].name, S.marks]), ['A0_korekta', {}]);
  // w porównaniu wersje są osobno, a obok kopii jest jej oryginał
  await page.click('[data-view=two]');
  assert.deepEqual(await page.locator('#stage .photo').evaluateAll(p => p.map(x => S.shots[x.dataset.zoom].name)), ['A0_korekta', 'A0']);
  assert.equal(await page.locator('.kinbar').count(), 0);
  await shot('porownanie');
  await rack(page, shot);
  // każde zdjęcie ma swoje poprawki: przycisk pod B otwiera B
  await page.click('#stage .half:nth-child(2) [data-tool=crop]');
  assert.equal(await at(() => C.id === S.other || C.id === +document.querySelectorAll('#stage .photo')[1].dataset.zoom), true);
  await page.keyboard.press('Escape');
  await page.click('[data-view=one]');
  // najdłuższy napis nie wchodzi pod pasek narzędzi
  for (const w of [1000, 1180, 1440, 1680, 2200]) {
    await page.setViewportSize({ width: w, height: 900 }); await at(() => render()); await page.waitForTimeout(80);
    assert.deepEqual(await at(() => { const t = document.querySelector('#stage .tools').getBoundingClientRect(), b = document.querySelector('#stage .photo:has(.tools) .badges'); b.insertAdjacentHTML('beforeend', '<span class="tag proba">Równorzędne najlepsze</span>'); const under = [...b.children].filter(x => { const r = x.getBoundingClientRect(); return r.right > t.left && r.left < t.right && r.bottom > t.top && r.top < t.bottom; }).map(x => x.textContent); b.querySelector('.proba').remove(); return under; }), [], 'okno ' + w);
  }
  await page.setViewportSize({ width: 1440, height: 900 }); await at(() => render());
  await beside(page, shot);
  await measures(page);

  // serie też można przełączać własnymi klawiszami
  const row = () => at(() => shown().indexOf(current())), start = await row();
  await at(() => { S.keys = { ...S.keys, down: 'n', up: 'arrowdown' }; });
  await page.keyboard.press('n'); assert.equal(await row(), start + 1);
  await page.keyboard.press('ArrowDown'); assert.equal(await row(), start);
  await at(() => { S.keys = { ...DEFAULTS.keys }; });
  // długa seria: kopia bez oryginału jest zwykłym zdjęciem
  await page.keyboard.press('ArrowDown');
  assert.deepEqual((await strip()).slice(-3), ['A3_korekta', 'A2', 'A2_korekta']);
  assert.equal(await page.locator('#strip .card.kin').count(), 2);
  await page.locator('#strip .card.kin').first().scrollIntoViewIfNeeded(); await shot('dluga');
  await page.locator('#strip .kin .knot').first().click();
  assert.deepEqual((await strip()).slice(-2), ['A3_korekta', 'A2_korekta']);
  await page.locator('#strip .pile').scrollIntoViewIfNeeded(); await shot('dluga-stos');

  // wszystkie zdjęcia: wybór zostaje po ponownym otwarciu
  await open();
  await page.click('[data-view=all]');
  assert.equal(await page.locator('.join').count(), 1);
  assert.deepEqual(await page.locator('.card.pile').evaluateAll(c => c.map(x => x.querySelector('[aria-pressed=true]').textContent)), ['Korekta74', 'Korekta58']);
  await shot('wszystkie');
  await page.locator('.join .knot').click();
  assert.equal(await page.locator('.card.pile').count(), 3);
  await page.locator('.card.pile').first().locator('[data-ver="0"]').click();
  assert.equal(await page.locator('.card.pile').first().locator('[aria-pressed=true]').textContent(), 'Oryginał71');
  await page.locator('.card.pile').first().locator('.pilebtn').click();
  assert.equal(await page.locator('.join').count(), 1);
  const menu = async text => { await page.click('#verMenu'); await page.click(`.verpick .pop >> text=${text}`); };
  await menu('Rozwiń wszystko');
  assert.deepEqual([await page.locator('.join').count(), await page.locator('.card.pile').count(), await page.locator('.verpick .pop').count()], [3, 0, 0]);
  await page.click('#verMenu');
  assert.equal(await page.locator('.verpick [data-foldall=""]').getAttribute('aria-pressed'), 'true');
  await shot('rozwiniete');
  // Esc i kliknięcie obok zamykają listę
  await page.keyboard.press('Escape'); assert.equal(await page.locator('.verpick .pop').count(), 0);
  await page.click('#verMenu'); await page.click('.head h1'); assert.equal(await page.locator('.verpick .pop').count(), 0);
  // tylko oryginały albo tylko korekty: zdjęcie z zapisanymi ustawieniami też jest korektą, a liczby się zgadzają
  const tiles = () => page.locator('.all .card').evaluateAll(c => c.map(x => S.shots[x.dataset.id ?? x.querySelector('[data-pick]').dataset.pick].name).sort());
  const names = k => page.evaluate(k => shown().flat().filter(id => suits(k, S.shots[id], S.edits[id])).map(id => S.shots[id].name).sort(), k), every = await names('');
  await page.click('#verMenu');
  assert.deepEqual(await page.locator('.verpick [data-vers] em').allTextContents(), [every.length, (await names('orig')).length, (await names('copy')).length].map(String));
  await page.keyboard.press('Escape');
  await menu('Tylko oryginały'); await shot('tylko-oryginaly');
  assert.deepEqual([await tiles(), await page.locator('.join,.card.pile').count(), await page.textContent('#verMenu')], [every.filter(n => !/_(kadr|korekta|znak)/.test(n)), 0, 'Tylko oryginały']);
  await menu('Tylko korekty'); await shot('tylko-korekty');
  assert.deepEqual(await tiles(), every.filter(n => /_(kadr|korekta|znak)/.test(n)));
  await at(() => { S.edits[S.shots.findIndex(x => x.name === 'A2')] = { x: 0 }; render(); });
  assert.ok((await tiles()).includes('A2') && !(await tiles()).includes('A1'));
  await at(() => { delete S.edits[S.shots.findIndex(x => x.name === 'A2')]; });
  await page.click('.verpick .x');
  assert.deepEqual([await tiles(), await page.textContent('#verMenu')], [every, 'Wersje']);
  // wąskie okno: przełącznik na dużym zdjęciu nie wychodzi poza nie i nie zasłania nazwy
  await page.click('[data-view=one]');
  for (const [w, h] of [[1000, 640], [1180, 760], [2200, 1200]]) {
    await page.setViewportSize({ width: w, height: h }); await page.waitForTimeout(80); await shot('okno-' + w);
    assert.ok(await at(() => { const p = document.querySelector('#stage .photo').getBoundingClientRect(), k = document.querySelector('.kinbar').getBoundingClientRect(), n = document.querySelector('.cap>span>b').getBoundingClientRect(), t = document.createRange(); t.selectNodeContents(document.querySelector('.cap>span>b')); const r = Math.min(t.getBoundingClientRect().right, n.right); return k.left >= p.left && k.right <= p.right && k.bottom <= p.bottom && (r <= k.left || n.bottom <= k.top + 1); }), 'przełącznik wersji w oknie ' + w);
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.click('[data-view=all]');
  await menu('Zwiń wszystko');
  assert.deepEqual([await page.locator('.join').count(), await page.locator('.card.pile').count()], [0, 3]);
  await open();
  assert.deepEqual([await at(() => V.all), await strip()], [true, ['A1']]);
  assert.deepEqual(errors, []);
  await page.close();
}

/** Kopia, która pamięta swoje suwaki: Korekta i kadrowanie od oryginału, powroty, historia i ostrzeżenia. */
/** Kilka LUT-ów naraz: zwykły klik zamienia, a następny dochodzi tylko po „Nałóż kolejny” albo „Miksuj”. */
async function manyLuts(page, { calls, text, slide, key }) {
  const c = () => page.evaluate(() => [lutsOf(L.c).map(l => l.style + ' ' + l.power).join(', '), L.c.mix]), pick = id => page.click(`[data-look="${id}"]`);
  const last = () => page.evaluate(() => { settleStep(); const s = L.steps[L.step]; return [s.what, s.how]; });
  const rows = () => page.locator('.layer').evaluateAll(a => a.map(x => x.querySelector('strong').textContent + (x.classList.contains('on') ? '*' : '')));
  const next = page.locator('[data-join=over]'), mix = page.locator('[data-join=mix]');
  assert.ok(await next.isDisabled() && await mix.isDisabled() && await page.locator('#layers').isHidden() && await page.locator('#color-share').isHidden());
  await pick('film'); await pick('retro');
  assert.deepEqual(await c(), ['retro 1', false]);
  await pick('film'); await last();
  // przycisk sam niczego nie zmienia na zdjęciu, a kafelki pokazują już oba LUT-y
  const sheets = (await calls('look_sheet')).length, steps = await page.evaluate(() => L.steps.length);
  await next.click();
  assert.deepEqual([await text('#colorAbout'), await rows()], ['Wybierz na pasku LUT do nałożenia na „Klisza”.', ['Klisza', 'Wybierz na pasku*']]);
  await page.waitForFunction(() => L.tiles.get('retro')?.now.includes('"second":"retro"'));
  const { tiles } = (await calls('look_sheet')).at(-1);
  assert.ok((await calls('look_sheet')).length > sheets && tiles.length === 18);
  assert.deepEqual(tiles.slice(0, 3).map(t => [t.color.style, t.color.second, t.color.share]), [['film', '', 1], ['film', 'warm', 1], ['film', 'retro', 1]]);
  await last(); assert.equal(await page.evaluate(() => L.steps.length), steps);
  await pick('retro');
  assert.deepEqual([await c(), await last(), await text('#colorPick'), await rows()], [['film 1, retro 1', false], ['Nałożony LUT: Retro', 'na: Klisza'], 'Klisza + Retro', ['Klisza', 'Retro*']]);
  assert.deepEqual(await page.locator('#lookTiles .cell:not([data-nth=""])').evaluateAll(a => a.map(x => [x.dataset.cell, x.dataset.nth])), [['retro', '2'], ['film', '1']]);
  await page.waitForFunction(() => !L.busy);
  assert.deepEqual([(await calls('light_view')).at(-1).color].map(x => [x.style, x.second, x.mix, x.more]), [['film', 'retro', false, []]]);
  // suwak i klik w pasku zmieniają ten LUT, który jest podświetlony
  await slide('color-power', .6); assert.deepEqual([await last(), await text('label[for=color-power] span')], [['Siła: Retro', '100% → 60%'], 'Siła: Retro']);
  await page.click('[data-slot="0"]'); await pick('cool');
  assert.deepEqual([await c(), await last()], [['cool 1, retro 0.6', false], ['LUT 1: Chłodny', 'zamiast: Klisza']]);
  // trzeci i następne, najwyżej pięć
  await next.click(); await pick('faded'); await slide('color-power', .5);
  assert.deepEqual([await c(), await rows(), await mix.isDisabled(), await text('[data-kind=lut] i')], [['cool 1, retro 0.6, faded 0.5', false], ['Chłodny', 'Retro', 'Wyblakły*'], true, '3']);
  assert.deepEqual(await page.evaluate(() => [L.c.more, fixWords({ light: FLAT, color: L.c }), lookOf({ ...L, strength: .5 }).color.more[0].power]), [[{ style: 'faded', power: .5 }], 'LUT-y „Chłodny + Retro + Wyblakły”', .25]);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/luty.png' });
  await next.click(); await pick('mono'); await next.click(); await pick('warm');
  assert.ok(await next.isDisabled());
  await page.click('[data-unslot="4"]'); await page.click('[data-unslot="3"]'); await last();
  assert.deepEqual([await c(), await rows()], [['cool 1, retro 0.6, faded 0.5', false], ['Chłodny', 'Retro', 'Wyblakły*']]);
  // przeciągnięcie i Alt ze strzałką zmieniają kolejność razem z siłą
  const at = async i => { const r = await page.locator(`[data-slot="${i}"]`).boundingBox(); return [r.x + 90, r.y + r.height / 2]; }, [x, y] = await at(2), [, to] = await at(0);
  await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x, y - 20, { steps: 3 }); await page.mouse.move(x, to, { steps: 3 }); await page.mouse.up();
  assert.deepEqual([await c(), await rows(), await last()], [['faded 0.5, cool 1, retro 0.6', false], ['Wyblakły*', 'Chłodny', 'Retro'], ['Zamieniona kolejność LUT-ów', 'Wyblakły + Chłodny + Retro']]);
  await page.focus('[data-slot="0"]'); await page.keyboard.press('Alt+ArrowDown');
  assert.deepEqual([await rows(), await page.evaluate(() => document.activeElement.dataset.slot)], [['Chłodny', 'Wyblakły*', 'Retro'], '1']);
  await page.click('[data-unslot="1"]');
  assert.deepEqual([await c(), await last()], [['cool 1, retro 0.6', false], ['Zdjęty LUT: Wyblakły', 'zostaje: Chłodny + Retro']]);
  // mieszanka zaczyna od połowy i nie ma kolejności
  await mix.click();
  assert.deepEqual([await c(), await last(), await next.isDisabled()], [['cool 1, retro 0.5', true], ['Miksowanie LUT-ów', 'Chłodny + Retro'], true]);
  await slide('color-share', .3);
  assert.deepEqual([await text('#colorAbout'), await last()], ['Chłodny 70% i Retro 30%.', ['Proporcje LUT-ów', '50% → 30%']]);
  assert.deepEqual(await page.evaluate(() => [lookOf({ ...L, strength: .5 }).color.power, lookOf({ ...L, strength: .5 }).color.share]), [.5, .3]);
  // drugi klik w „Miksuj” kładzie jeden na drugim, a cofnięcie wraca do mieszanki
  await mix.click();
  assert.deepEqual([await c(), await last()], [['cool 1, retro 1', false], ['Nakładanie LUT-ów', 'Chłodny + Retro']]);
  await key('Control+z');
  assert.deepEqual(await c(), ['cool 1, retro 0.3', true]);
  // zdjęty pierwszy ustępuje miejsca drugiemu, a z jednym wierszy już nie ma
  await page.click('[data-unslot="0"]');
  assert.deepEqual([(await c())[1], await page.evaluate(() => L.c.style), await page.locator('#layers').isHidden()], [false, 'retro', true]);
  // usunięty z programu LUT znika tylko ze swojego miejsca i razem z nim wraca
  await page.evaluate(() => tint(withLuts([{ style: 'film', power: 1 }, { style: 'lut:x', power: .4 }, { style: 'cool', power: .7 }])));
  await page.evaluate(() => forgetOwn('lut', 'lut:x'));
  assert.deepEqual(await c(), ['film 1, cool 0.7', false]);
  await page.evaluate(() => undoLut());
  assert.match((await c())[0], /^film 1, lut:.* 0\.4, cool 0\.7$/);
  await page.evaluate(() => { window.luts = []; return drawSheet(); });
  await page.click('#lightZero');
  assert.deepEqual(await page.evaluate(() => [L.c.style, L.c.second, L.c.more.length, untouched()]), ['', '', 0, true]);
}
/** Efekty na efektach i kartka pod zdjęciem. */
async function levels(page, { calls, text, slide, key }) {
  const shown = async () => { await page.waitForTimeout(200); await page.waitForFunction(() => !L.busy); return (await calls('light_view')).at(-1).effects; };
  const last = () => page.evaluate(() => { settleStep(); const s = L.steps[L.step]; return [s.what, s.how]; });
  const rows = () => page.locator('.layer').evaluateAll(a => a.map(x => x.querySelector('strong').textContent + (x.classList.contains('on') ? '*' : '')));
  await key('b'); await page.click('[data-kind=fx]');
  assert.deepEqual([await page.locator('#levelNew').count(), await page.locator('#layers').isHidden()], [0, true]);
  await page.click('[data-fx="fx:grain"]'); await page.click('[data-fx="fx:frame"]'); await page.click('[data-fxkind=instant]'); await last();
  // „Nałóż kolejny” sam niczego nie zmienia, a następne efekty trafiają na wierzch
  const steps = await page.evaluate(() => L.steps.length);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/nakladanie-1.png' });
  await page.click('#levelNew');
  assert.deepEqual([await rows(), await page.locator('#levelNew').count(), await page.locator('#lookTiles .tick[aria-checked=true]').count()], [['Ramka i 1 inny', 'Bez efektów*'], 0, 0]);
  await last(); assert.equal(await page.evaluate(() => L.steps.length), steps);
  await page.click('[data-fx="fx:frame"]'); await page.click('[data-fxcolor=cream]');
  const seed = await page.evaluate(() => L.seed), two = await shown();
  assert.deepEqual([two.seed, two.frame.kind, two.grain.amount, two.over], [seed, 'instant', .5, { frame: { kind: 'print', color: 'cream', width: .45, yellow: 0, rim: 0 } }]);
  assert.deepEqual([await rows(), await text('#colorAbout'), await last(), await text('[data-kind=fx] i')], [['Ramka i 1 inny', 'Ramka*'], 'Otacza wszystko, co jest w numerze 1.', ['Ramka (numer 2)', 'włączone'], '3']);
  // stara ramka: suwaki są tam, gdzie widać żółknięcie
  await last(); await slide('fx-yellow', .6); await last(); await slide('fx-rim', .4); assert.deepEqual([(await shown()).over.frame.yellow, (await shown()).over.frame.rim, await last()], [.6, .4, ['Ramka (numer 2): pożółkłe brzegi', '0% → 40%']]);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/stara-ramka.png' });
  await page.click('[data-fxcolor=black]'); assert.deepEqual([await page.locator('#fx-yellow').isHidden(), await page.locator('#fx-width').isVisible()], [true, true]);
  await page.click('[data-fxcolor=cream]'); await page.locator('#fx-yellow').dblclick(); await page.locator('#fx-rim').dblclick();
  assert.deepEqual((await shown()).over, two.over); await last();
  assert.deepEqual(await page.locator('#lookTiles .cell:not([data-nth=""])').evaluateAll(a => a.map(x => [x.dataset.cell, x.dataset.nth])), [['fx:frame', '2']]);
  // kafelek pokazuje efekt na numerze 1, a powiększone ziarno samo
  assert.deepEqual(await page.evaluate(() => lookTiles().filter(t => ['fx:paper', 'fx:grain'].includes(t.id)).map(t => Object.keys(t.tile.effects))), [['seed', 'grain'], ['seed', 'grain', 'frame', 'over']]);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/nakladanie-2.png' });
  await page.click('#levelSwap');
  assert.deepEqual([await rows(), await last(), Object.keys((await shown()).over)], [['Ramka*', 'Ramka i 1 inny'], ['Zamieniona kolejność efektów', ''], ['grain', 'frame']]);
  await page.click('[data-slot="1"]');
  assert.deepEqual([await rows(), await page.locator('[data-fxkind=instant]').getAttribute('aria-pressed')], [['Ramka', 'Ramka i 1 inny*'], 'true']);
  await key('Control+z');
  assert.deepEqual([await rows(), (await shown()).over], [['Ramka i 1 inny', 'Ramka*'], two.over]);
  // tło ma własne ustawienia i wady, a efekty zostają takie same
  await page.click('[data-kind=back]');
  assert.deepEqual([await page.locator('[data-back]').count(), await text('#colorPick'), await page.locator('#layers').isHidden()], [5, 'Tło', true]);
  // kartki w linie nie ma na pasku, ale zdjęcie zapisane na niej wcześniej nadal ma jej nazwę
  assert.deepEqual(await page.evaluate(() => [cardName({ kind: 'notebook' }), fixWords({ effects: { seed: 1, back: { kind: 'notebook' } } })]), ['Zeszyt', 'Tło: zeszyt']);
  await page.click('[data-back=cardboard]');
  const { back, ...rest } = await shown();
  assert.deepEqual([back, rest], [{ kind: 'cardboard', shape: 'photo', size: .75, turn: 0, shade: .55 }, two]);
  assert.deepEqual([await last(), await text('#colorPick'), await text('[data-kind=back] i')], [['Tło: Karton', 'włączone'], 'Szary karton', '1']);
  await slide('back-turn', -3); assert.deepEqual([await text('#back-turn-text'), await last()], ['−3°', ['Tło: obrót', '0° → −3°']]);
  // czysta kartka nie ma czego losować, a jej wady to trzy suwaki od zera
  assert.ok(await page.locator('#backRandom').isDisabled());
  await page.click('[data-backshape=square]'); await slide('back-yellow', .45); await slide('back-texture', .6); await page.click('#backRandom'); await slide('back-wear', .2);
  assert.deepEqual((await shown()).back, { kind: 'cardboard', shape: 'square', size: .75, turn: -3, shade: .55, old: { yellow: .45, rim: 0, texture: .6, wear: .2, layout: 1 } });
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/tlo.png' });
  await page.click('#webOpen'); assert.ok((await text('#webNote')).includes('pod sobą papier albo tło')); await key('Escape');
  await page.locator('#back-wear').dblclick(); assert.equal(await page.evaluate(() => L.card.old.wear), 0); await slide('back-wear', .2);
  // drugi klik zdejmuje kartkę, a trzeci zakłada ją z tymi samymi ustawieniami
  await page.click('[data-back=cardboard]'); assert.deepEqual([(await shown()).back, await last()], [undefined, ['Bez tła', 'zamiast: Karton']]);
  await page.click('[data-back=cardboard]'); assert.equal((await shown()).back.turn, -3);
  // własny obrazek: dodanie od razu kładzie na nim zdjęcie, a usunięcie da się cofnąć
  const before = await shown();
  const png = Buffer.from(await page.evaluate(() => { const c = document.createElement('canvas'); c.width = 60; c.height = 40; c.getContext('2d').fillRect(0, 0, 30, 40); return c.toDataURL('image/png').split(',')[1]; }), 'base64');
  await page.setInputFiles('#cardFile', { name: 'Stół.png', mimeType: 'image/png', buffer: png });
  await page.waitForSelector('[data-back="card:77"][aria-pressed=true]');
  assert.deepEqual([(await shown()).back, await text('#colorPick'), await page.evaluate(() => window.cardSize > 100)], [{ ...before.back, kind: 'own', own: 77 }, 'Stół', true]);
  assert.deepEqual(await last(), ['Tło: Stół', 'zamiast: Karton']);
  await page.hover('[data-back="card:77"]'); await page.click('[data-what=card]'); await page.waitForSelector('[data-back="card:77"]', { state: 'detached' });
  assert.deepEqual([(await shown()).back, await text('#lutGone span')], [undefined, 'Tło „Stół” jest w Koszu']);
  await page.click('#lutUndo'); await page.waitForSelector('[data-back="card:77"][aria-pressed=true]');
  await page.setInputFiles('#cardFile', { name: 'tekst.txt', mimeType: 'text/plain', buffer: Buffer.from('abc') });
  await page.waitForFunction(() => document.querySelector('#colorAbout').textContent.includes('nie da się otworzyć'));
  await page.click('[data-back=cardboard]'); assert.deepEqual((await shown()).back, before.back);
  // papier: zdjęcie jest na nim wydrukowane, więc nie ma cienia ani obrotu, a cała strona leży na tle
  await last(); await page.click('[data-kind=page]');
  assert.deepEqual([await page.locator('[data-page]').evaluateAll(a => a.map(b => b.textContent)), await text('#colorPick')], [['Bez papieru', 'Kredowy', 'Zwykły', 'Kremowy', 'Drzewny'], 'Papier']);
  await page.click('[data-page=cream]');
  assert.deepEqual([(await shown()).page, (await shown()).back, await last()], [{ kind: 'cream', shape: 'photo', size: .75, turn: 0 }, before.back, ['Papier: Kremowy', 'włączony']]);
  assert.deepEqual([await page.locator('#page-shade').count(), await text('#colorPick')], [0, 'Kremowy papier']);
  // na papierze zdjęcie leży najwyżej trochę krzywo
  assert.deepEqual(await page.evaluate(() => ['min', 'max'].map(k => $('page-turn')[k])), ['-5', '5']);
  await slide('page-turn', 1.5); assert.deepEqual([(await shown()).page.turn, await last()], [1.5, ['Papier: obrót', '0° → +1,5°']]); await page.locator('#page-turn').dblclick();
  await slide('page-yellow', .5); await last(); await slide('page-size', .6); assert.deepEqual(await last(), ['Papier: wielkość zdjęcia', '75% → 60%']);
  await page.click('#backRandom'); assert.deepEqual((await shown()).page, { kind: 'cream', shape: 'photo', size: .6, turn: 0, old: { yellow: .5, rim: 0, texture: 0, wear: 0, layout: 1 } });
  await page.locator('#page-size').dblclick(); assert.equal((await shown()).page.size, .75);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/papier.png' });
  await page.click('[data-kind=back]'); assert.ok((await text('#colorAbout')).startsWith('Cała strona leży') && (await text('#colorAbout')).includes('kremowy papier'));
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/zdejmij-papier.png' });
  await last(); await page.click('#pageOff'); assert.equal(await page.locator('#pageOff').count(), 0);
  assert.deepEqual([(await shown()).page, (await shown()).back, await last()], [undefined, before.back, ['Bez papieru', 'zamiast: Kremowy']]);
  // preset zamienia efekty, a kartka zostaje
  await page.click('[data-kind=preset]'); await page.click('[data-preset="preset:slide"]');
  assert.deepEqual([(await shown()).over, (await shown()).back.kind], [undefined, 'cardboard']);
  await page.click('[data-preset="preset:slide"]'); assert.deepEqual((await shown()).over, two.over);
  assert.deepEqual(await page.locator('.partsOf button').allTextContents(), ['1. Ziarno', '1. Ramka', '2. Ramka', 'Tło: Karton']);
  await page.click('.partsOf [data-go=grain]'); assert.deepEqual([await rows(), await text('#colorPick')], [['Ramka i 1 inny*', 'Ramka'], 'Ziarno']);
  // zapis, proporcje kartki i ponowne otwarcie
  await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' });
  const fixed = (await calls('set_edits')).at(-1).changes[0][1].effects;
  assert.deepEqual([fixed.over, fixed.back.old.layout], [two.over, 1]);
  assert.deepEqual(await page.evaluate(() => [Math.round(aspect(0) * 1e6) / 1e6, reshaped(0), fixWords(S.edits[0])]), [1, true, 'Efekty: ziarno, ramka, na nich: ramka, tło: karton']);
  const grown2 = await page.evaluate(() => { const e = S.edits[0].effects; e.back.shape = 'photo'; const out = [.6, .98, 1.5].map(r => { const q = grown(r, e); return q; }); const back = out.map(q => unframe(0, q)); e.back.shape = 'portrait'; const p = aspect(0); e.back.shape = 'square'; return [back, p]; });
  grown2[0].forEach((r, i) => assert.ok(Math.abs(r - [.6, .98, 1.5][i]) < .002, String(grown2)));
  assert.ok(Math.abs(grown2[1] - .8) < 1e-9);
  await key('b'); await page.click('[data-kind=fx]');
  assert.deepEqual([await rows(), await page.evaluate(() => L.card.on && L.steps.length > 0)], [['Ramka i 1 inny', 'Ramka*'], true]);
  await page.click('[data-unslot="0"]');
  assert.deepEqual([await rows(), await last(), (await shown()).frame.color], [[], ['Zdjęte efekty numer 1', ''], 'cream']);
  await page.click('#lightZero');
  assert.ok(await page.evaluate(() => untouched() && !L.card.on && !L.rest));
  await page.click('[data-kind=lut]');
  await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' });
}
/** Podpis pod zdjęciem: układy, pisanie, autor na następne zdjęcia i miejsce na ramce. */
async function notes(page, { calls, text, slide, key }) {
  const shown = async () => { await page.waitForTimeout(200); await page.waitForFunction(() => !L.busy); return (await calls('light_view')).at(-1).effects; };
  const last = () => page.evaluate(() => { settleStep(); const s = L.steps[L.step]; return [s.what, s.how]; });
  await key('b'); await page.click('[data-kind=note]');
  assert.deepEqual([await page.locator('[data-note]').evaluateAll(a => a.map(b => b.textContent)), await page.locator('#note-title').count()], [['Bez podpisu', 'Książka', 'Tablica', 'Pocztówka', 'Rycina', 'Magazyn', 'Leksykon'], 0]);
  // bez papieru i ramki od razu go dostaje, a pusty podpis niczego nie drukuje
  await page.click('[data-note=book]');
  const clean = await shown();
  assert.deepEqual([clean.page.kind, clean.back, clean.caption, await page.evaluate(() => document.activeElement.id)], ['plain', undefined, undefined, 'note-title']);
  assert.ok((await text('#colorAbout')).includes('zwykły papier'));
  // skróty jednoliterowe i spacja piszą, a nie sterują programem
  await page.keyboard.type('Santa Croce, wek'); await page.fill('#note-author', 'fot. Jan Kowalski');
  await page.keyboard.press('Escape');
  assert.deepEqual([(await shown()).caption, await page.evaluate(() => [document.activeElement.id, S.author, JSON.parse(localStorage.getItem('settings')).author])], [{ title: 'Santa Croce, wek', author: 'fot. Jan Kowalski', form: 'book', size: .4, gap: .35 }, ['', 'fot. Jan Kowalski', 'fot. Jan Kowalski']]);
  await last();
  await page.click('[data-note=plate]'); assert.deepEqual(await last(), ['Podpis', 'Książka → Tablica']);
  await slide('note-gap', .7); assert.deepEqual([await last(), (await shown()).caption.gap], [['Podpis: odstęp od zdjęcia', '35% → 70%'], .7]);
  await page.locator('#note-gap').dblclick(); assert.equal((await shown()).caption.gap, .35);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/podpis.png' });
  await styles(page, { shown, last });
  // drugi klik zdejmuje podpis, a trzeci oddaje te same słowa
  await page.click('[data-note=plate]'); assert.deepEqual([(await shown()).caption, await last()], [undefined, ['Podpis', 'wyłączony']]);
  await page.click('[data-note=plate]'); assert.equal((await shown()).caption.title, 'Santa Croce, wek');
  // gotowy preset nie rusza podpisu, a zapisany bierze z niego sam układ
  await page.click('[data-kind=preset]'); await page.click('[data-preset="preset:slide"]'); assert.equal((await shown()).caption.title, 'Santa Croce, wek');
  await page.click('[data-preset="preset:slide"]');
  // zdjęty papier zabiera miejsce, a ramka je oddaje; na kliszy jest perforacja
  await page.click('[data-kind=page]'); await page.click('[data-page=plain]');
  // odbitka na tle nie jest stroną, więc nie ma na niej druku
  await page.click('[data-kind=back]'); await page.click('[data-back=cardboard]'); await page.click('[data-kind=note]');
  assert.ok((await text('#colorAbout')).startsWith('Nie ma go gdzie wydrukować'));
  await page.click('[data-kind=fx]'); await page.click('[data-fx="fx:frame"]'); await page.click('[data-kind=note]');
  assert.ok(!(await text('#colorAbout')).startsWith('Nie ma go'));
  // ramka z podpisem ma szerszy dół, a okno liczy jej kształt tak samo w obie strony
  const shapes = await page.evaluate(() => { const e = looked().effects, bare = { ...e, caption: undefined }; return [.6, 1, 1.5].map(r => [grown(r, e), grown(r, bare)]); });
  for (const [with_, bare] of shapes) assert.ok(with_ < bare, String(shapes));
  await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' });
  assert.equal((await calls('set_edits')).at(-1).changes[0][1].effects.caption.form, 'plate');
  assert.ok((await page.evaluate(() => fixWords(S.edits[0]))).includes('podpis'));
  // następne zdjęcie dostaje autora, ale nie cudzy tytuł
  assert.deepEqual(await page.evaluate(() => { const n = noteState(undefined); return [n.on, n.title, n.author, fxFor(1, S.edits[0].effects).effects.caption.title]; }), [false, '', 'fot. Jan Kowalski', '']);
  await key('b'); assert.equal(await page.evaluate(() => L.note.title), 'Santa Croce, wek');
  await page.click('#lightZero'); assert.ok(await page.evaluate(() => untouched() && !L.note.on));
  await page.click('[data-kind=lut]'); await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' });
}
/** Nowe linie, pogrubienie i kursywa w polach podpisu. Na końcu wraca zwykły tytuł i autor. */
async function styles(page, { shown, last }) {
  const B = '\uE001', I = '\uE002', SMALL = '\uE003', LARGE = '\uE004', type = t => page.keyboard.type(t), press = k => page.keyboard.press(k), note = async () => (await shown()).caption;
  // nowa treść w miejscu pogrubionej też jest pogrubiona, jak w edytorach, więc test zaczyna od pustego pola
  const fresh = async t => { await page.evaluate(() => { const e = $('note-title'); e.innerHTML = ''; e.dispatchEvent(new Event('input', { bubbles: true })); }); await page.fill('#note-title', t); };
  const pressed = id => page.evaluate(id => [...document.querySelectorAll(`[data-for=${id}]`)].map(b => b.getAttribute('aria-pressed')).join(), id);
  await last();
  // nazwa pogrubiona, a pod nią łacińska kursywą
  await page.fill('#note-title', ''); await page.click('#note-title');
  assert.ok(await page.evaluate(() => $('note-title').classList.contains('blank')));
  await press('Control+b'); await type('Konik pospolity'); await press('Control+b'); await press('Enter');
  await page.click('[data-for=note-title][data-style=italic]'); assert.equal(await pressed('note-title'), 'false,true,false,false');
  await type('Chorthippus brunneus');
  const title = `${B}Konik pospolity\n${I}Chorthippus brunneus`;
  assert.deepEqual([(await note()).title, await page.evaluate(() => [L.note.title, document.activeElement.id, $('light').hidden])], [title, [title, 'note-title', false]]);
  await press('Escape'); assert.deepEqual(await last(), ['Podpis: tytuł', 'Konik pospolity / Chorthippus brunneus']);
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/podpis-kroje.png' });
  // po powrocie do pola wygląda tak samo, a okno liczy na niego więcej miejsca
  assert.ok(await page.evaluate(t => { const e = $('note-title'), was = readRich(e); e.innerHTML = ''; writeRich(e, t); return was === t && readRich(e) === t && noteEdges(L.note)[1] > noteEdges({ ...L.note, title: 'Konik' })[1] + .03; }, title));
  // część wyrazu i zaznaczenie, a krój wraca po drugim kliknięciu
  await fresh('Konik mały'); await press('End'); for (let i = 0; i < 4; i++) await press('Shift+ArrowLeft');
  await press('Control+b'); await press('Control+i'); assert.equal((await note()).title, `Konik ${B}${I}mały`);
  await press('Control+i'); assert.equal((await note()).title, `Konik ${B}mały`);
  await press('Control+z'); assert.equal((await note()).title, `Konik ${B}${I}mały`);
  await press('Control+u'); assert.equal((await note()).title, `Konik ${B}${I}mały`);
  // przycisk bez zaznaczenia w polu zmienia całą treść; autor jest pochyły sam z siebie, więc kursywa go prostuje
  await press('Escape'); await page.click('[data-for=note-author][data-style=italic]');
  assert.equal((await note()).author, `${I}fot. Jan Kowalski`);
  await page.click('[data-for=note-author][data-style=italic]'); assert.equal((await note()).author, 'fot. Jan Kowalski');
  await page.click('[data-for=note-author][data-style=bold]'); assert.equal((await note()).author, `${B}fot. Jan Kowalski`);
  await page.click('[data-for=note-author][data-style=bold]');
  // trzy wielkości: mniejsze i większe wykluczają się, a drugi klik wraca do zwykłych
  const size = (id, k) => page.click(`[data-for=${id}][data-style=${k}]`);
  await fresh('Konik mały'); await press('End'); for (let i = 0; i < 4; i++) await press('Shift+ArrowLeft');
  await size('note-title', 'small'); assert.equal((await note()).title, `Konik ${SMALL}mały`); assert.equal(await pressed('note-title'), 'false,false,true,false');
  await size('note-title', 'large'); await press('Control+b'); assert.equal((await note()).title, `Konik ${B}${LARGE}mały`); assert.equal(await pressed('note-title'), 'true,false,false,true');
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/podpis-wielkosci.png' });
  await press('Control+b'); await size('note-title', 'large'); assert.equal((await note()).title, 'Konik mały');
  await press('Escape'); await size('note-author', 'small'); assert.equal((await note()).author, `${SMALL}fot. Jan Kowalski`);
  await size('note-author', 'small'); assert.equal((await note()).author, 'fot. Jan Kowalski');
  // zapis wraca do pola taki sam, a w hasłach wielkości nie ma
  assert.ok(await page.evaluate(t => { const e = $('note-title'), was = e.innerHTML; e.innerHTML = ''; writeRich(e, t); const same = readRich(e) === t; e.innerHTML = was; return same && !/small|large/.test(leafFields()); }, `${LARGE}Konik ${B}po${LARGE}spolity\n${I}${SMALL}mały ${LARGE}duży`));
  // odstęp między wierszami: zwykłego nie ma w zapisie
  assert.equal((await note()).lead, undefined); await page.evaluate(() => { const e = $('note-lead'); e.value = .8; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); });
  assert.deepEqual([(await note()).lead, await last()], [.8, ['Podpis: odstęp między wierszami', '30% → 80%']]);
  await page.locator('#note-lead').dblclick(); assert.equal((await note()).lead, undefined);
  // te same brzegi ramki liczy silnik (`the_window_knows_the_same_margin`)
  const edges = await page.evaluate(([S, G, B]) => ['book', 'plate', 'postcard', 'etching', 'press'].map(form => noteEdges({ form, size: .6, gap: .5, lead: .7, title: `${G}Konik ${B}pospolity\nmały\n${S}Chorthippus`, author: `fot. ${G}Jan\n${S}Kraków` })), [SMALL, LARGE, B]);
  [[0, .38618], [0, .38618], [0, .28273], [0, .35835], [.09139, .28273]].forEach((want, i) => { want.forEach((v, j) => { assert.ok(Math.abs(edges[i][j] - v) < .0001, JSON.stringify(edges)); }); });
  // najwyżej sześć wierszy i 160 znaków, a wklejony tekst traci obce kroje
  const paste = (id, t) => page.evaluate(([id, t]) => { const d = new DataTransfer(); d.setData('text/plain', t); d.setData('text/html', `<h1>${t}</h1>`); $(id).focus(); getSelection().selectAllChildren($(id)); $(id).dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); }, [id, t]);
  await fresh('a'); for (let i = 0; i < 8; i++) { await press('Enter'); await type('b'); }
  assert.equal((await note()).title, 'a\nb\nb\nb\nb\nbbbb');
  await paste('note-title', '1\r\n2\n\n3\n4\n5\n6\n7'); assert.equal((await note()).title, '1\n2\n3\n4\n5\n6 7');
  await paste('note-title', '<b>ż</b>'.repeat(40)); assert.equal((await note()).title, '<b>ż</b>'.repeat(20));
  await press('End'); await type('x'); assert.equal((await note()).title.length, 160);
  await fresh('Santa Croce, wek'); await press('Escape'); await note();
}
/** Hasła na próbę. Te same ma test `the_window_knows_the_same_shape` w silniku. */
const ENTRIES = 'BAZYLIKA (gr. basilike, królewska), w starożytnym Rzymie obszerna hala publiczna, miejsce sądów i handlu, podzielona rzędami kolumn na nawy. U chrześcijan typ kościoła o nawie środkowej wyższej od bocznych i oświetlonej własnymi oknami.\nBAZYLISZEK, w podaniach potwór o ciele węża i głowie koguta, zabijający wzrokiem. Według legendy warszawskiej mieszkał w piwnicach Starego Miasta i zginął, ujrzawszy własne odbicie w lustrze.\n\nBĄK, ptak z rodziny czaplowatych, zamieszkuje trzcinowiska. Głos samca, niski i donośny, słychać wiosną z odległości kilku kilometrów.';
/** Strona leksykonu: wklejanie, nagłówek, numer, ostrzeżenie o nadmiarze i to, co zostaje przy zdjęciu. */
async function leaves(page, { calls, text, key }) {
  const shown = async () => { await page.waitForTimeout(200); await page.waitForFunction(() => !L.busy); return (await calls('light_view')).at(-1).effects; };
  const last = () => page.evaluate(() => { settleStep(); const s = L.steps[L.step]; return [s.what, s.how]; });
  // wklejony tekst: przypisy, przeniesione słowa, wiersze złamane w PDF i osobne hasła
  const tidy = t => page.evaluate(t => tidyText(t), t);
  assert.equal(await tidy('BAZYLIKA[1], w staro\u00adżytnym\u00a0Rzymie hala.[potrzebny przypis]\r\n\r\nBĄK, ptak.'), 'BAZYLIKA, w starożytnym Rzymie hala.\nBĄK, ptak.');
  assert.equal(await tidy('BAZYLIKA, w starożytnym Rzy-\nmie obszerna hala publiczna,\nmiejsce sądów i handlu. Miała\nnawy.\nBĄK, ptak z rodziny czaplo-\nwatych.'), 'BAZYLIKA, w starożytnym Rzymie obszerna hala publiczna, miejsce sądów i handlu. Miała nawy.\nBĄK, ptak z rodziny czaplowatych.');
  assert.equal(await tidy('Pierwsze zdanie jednego akapitu, trochę dłuższe.\nDrugi akapit.\nTrzeci.'), 'Pierwsze zdanie jednego akapitu, trochę dłuższe.\nDrugi akapit.\nTrzeci.');
  assert.deepEqual(await page.evaluate(() => ['BAZYLIKA SANTA CROCE, kościół', 'W Rzymie', 'BĄK (ptak)', 'Bąk, ptak', 'KOPUŁA ŚW. PIOTRA, nad', 'BĄK. W lasach', 'ULICA W MIEŚCIE, droga'].map(leafName)), ['BAZYLIKA SANTA CROCE', '', 'BĄK', '', 'KOPUŁA ŚW. PIOTRA', 'BĄK', 'ULICA W MIEŚCIE']);
  // okno liczy taki sam kształt strony jak silnik
  const shapes = await page.evaluate(T => [['', 1.5, .75], [T, 1.5, .75], [T, 1, .5], ['BĄK, ptak.', .8, .95], [T, .667, .75]].map(([text, r, size]) => {
    const e = { page: { kind: 'plain', shape: 'photo', size }, caption: { title: 'Santa Croce', author: 'fot. Jan', form: 'lexicon', size: .4, gap: .35, text, number: 117 } };
    return [grown(r, e), r];
  }), ENTRIES);
  [1.1846, 1.0064, .7723, .7107, .6667].forEach((v, i) => assert.ok(Math.abs(shapes[i][0] - v) < .001, String(shapes)));
  const more = await page.evaluate(text => grown(1.5, { page: { kind: 'plain', shape: 'photo', size: .75 }, caption: { title: 'Konik\nChorthippus', author: 'fot. Jan\nKraków', form: 'lexicon', size: .4, gap: .35, text, number: 117 } }), ENTRIES);
  assert.ok(Math.abs(more - .9564) < .001, String(more));

  await key('b'); await page.click('[data-kind=note]'); await page.click('[data-note=lexicon]');
  // bez papieru dostaje drzewny, trochę pożółkły, a pisać można od razu
  const clean = await shown();
  assert.deepEqual([clean.page.kind, clean.page.old.yellow, clean.caption.form, clean.caption.text, await page.evaluate(() => document.activeElement.id)], ['pulp', .25, 'lexicon', undefined, 'note-title']);
  await page.fill('#note-title', 'Santa Croce'); await last();
  await page.focus('#note-text');
  await page.evaluate(t => { const d = new DataTransfer(); d.setData('text/plain', t); document.activeElement.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); }, ENTRIES.replace('hala publiczna', 'hala[2] publiczna'));
  assert.equal(await page.evaluate(() => readRich($('note-text'))), ENTRIES.replace('\n\n', '\n'));
  assert.deepEqual([(await shown()).caption.text, await page.getAttribute('#note-head', 'placeholder'), await last()], [ENTRIES.replace('\n\n', '\n'), 'BAZYLIKA — BĄK', ['Podpis: hasła', '3 hasła']]);
  // litery, spacja i Enter piszą, a nie sterują programem
  await page.keyboard.press('Control+End'); await page.keyboard.press('Enter'); await page.keyboard.type('BEZ, krzew ab');
  assert.ok((await page.evaluate(() => readRich($('note-text')))).endsWith('\nBEZ, krzew ab'));
  assert.equal(await page.getAttribute('#note-head', 'placeholder'), 'BAZYLIKA — BEZ');
  await page.keyboard.press('Escape'); assert.ok(await page.evaluate(() => !$('light').hidden && document.activeElement.id !== 'note-text'));
  await page.fill('#note-number', '1a17'); await page.fill('#note-head', 'Kościoły');
  const full = (await shown()).caption; assert.deepEqual([full.number, full.head, await page.inputValue('#note-number')], [117, 'Kościoły', '117']);
  // nadmiar nie znika po cichu
  assert.equal(await page.isVisible('#note-cut'), false);
  await page.fill('#note-text', ENTRIES + '\n' + ENTRIES); await page.waitForFunction(() => !$('note-cut').hidden);
  assert.ok((await text('#note-cut')).includes('BĄK, ptak z…'));
  await page.fill('#note-text', ENTRIES); await page.waitForFunction(() => $('note-cut').hidden);
  await page.evaluate(n => { const d = new DataTransfer(); d.setData('text/plain', 'słowo '.repeat(n)); $('note-text').focus(); document.activeElement.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); }, 1200);
  assert.ok((await text('#colorAbout')).includes('najwyżej 6000'));
  await page.fill('#note-text', ENTRIES);
  // pola są tak szerokie jak panel
  assert.ok(await page.evaluate(() => { const w = id => $(id).getBoundingClientRect().width; return ['note-title', 'note-author', 'note-text'].every(id => Math.abs(w(id) - w('note-size')) < 3) && w('note-text') > 200; }));
  if (process.env.PHOTOSELECTOR_SCREENSHOTS) await page.screenshot({ path: 'target/leksykon.png' });
  // inny układ przechowuje hasła, a powrót je oddaje
  await page.click('[data-note=book]'); assert.equal(await page.locator('#note-text').count(), 0);
  await page.click('[data-note=lexicon]'); assert.equal(await page.evaluate(() => readRich($('note-text'))), ENTRIES);
  // na papierze kształt nazywa się jak strona, a bez papieru program mówi, czego brakuje
  await page.click('[data-kind=page]'); assert.equal(await text('[data-backshape=photo]'), 'Jak książka');
  await page.click('[data-page=pulp]'); await page.click('[data-kind=note]'); assert.ok((await text('#colorAbout')).includes('potrzebuje papieru'));
  // gotowy preset przynosi stronę, ale nie słowa
  await page.click('[data-kind=preset]'); await page.click('[data-preset="preset:lexicon"]');
  const dressed = await shown(); assert.deepEqual([dressed.page.kind, dressed.caption.text, dressed.caption.title], ['pulp', ENTRIES, 'Santa Croce']);
  assert.deepEqual(await page.evaluate(() => [presetLook().effects.caption, presetChanged()]), [{ form: 'lexicon', size: .4, gap: .35 }, false]);
  await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' });
  assert.equal((await calls('set_edits')).at(-1).changes[0][1].effects.caption.text, ENTRIES);
  // wzór nie przenosi haseł na inne zdjęcie
  assert.deepEqual(await page.evaluate(() => { const c = fxFor(1, S.edits[0].effects).effects.caption; return [c.form, c.text, c.head, c.number]; }), ['lexicon', undefined, undefined, undefined]);
  await key('b'); assert.deepEqual(await page.evaluate(() => [L.note.text, L.note.number]), [ENTRIES, 117]);
  await page.click('#lightZero'); assert.ok(await page.evaluate(() => untouched() && !L.note.on));
  await page.click('[data-kind=lut]'); await key('Enter'); await page.waitForSelector('#light', { state: 'hidden' });
}
async function recipes(browser) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } }), errors = [];
  page.on('pageerror', e => errors.push(e.message)); page.setDefaultTimeout(WAIT);
  await page.route('http://photo.localhost/**', route => route.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="900" height="600"><rect width="900" height="600" fill="#435460"/></svg>' }));
  await page.addInitScript(() => {
    const shot = (id, name, recipe) => ({ id, name, camera: 'X', time: 1718010500 + id, copies: [], recipe, jpg: { rel: name + '.JPG', size: 5e6 }, raw: null });
    const shots = [shot(0, 'A', false), shot(1, 'A_korekta', true), shot(2, 'B_korekta', true)];
    // kopia jest mniejsza od oryginału, bo ma kadr
    const info = shots.map(({ id }) => ({ sharp: 80, expo: 90, total: 82, noise: 1, clarity: 86, width: id === 1 ? 3000 : 6000, height: 4000, blown: 0, crushed: 0, faces: 0, face: null, closed: 0, frame: 90, tilt: 0, cut: 0, spot: [.5, .5] }));
    const edit = { crop: { angle: 0, x: 0, y: 0, w: .5, h: 1 }, light: { exposure: .4, highlights: 0, shadows: 0 }, color: { style: 'warm', power: 1, warm: 0, tint: 0, red: 0, blue: 0, contrast: 0, saturation: 0, clarity: 0, vignette: 0 }, effects: { seed: 7, grain: { amount: .3, size: .5 } }, sign: null, origin: true };
    window.calls = []; window.edits = {};
    window.__TAURI__ = { core: { invoke: async (method, args) => {
      window.calls.push({ method, args });
      if (method === 'initial') return 'C:\\Z';
      if (method === 'open') return { root: args.path, shots, turn: 1, errors: [], marks: window.marks ?? {}, legacy: [], gone: [], edits: window.edits, from: window.edits[1] ? { 1: [6000, 4000] } : {} };
      if (method === 'snapshot') return { turn: 1, info, failed: {}, series: [[0, 1], [2]] };
      if (method === 'charts') return { hist: [], map: [], cols: 0 };
      if (method === 'recipe') return { name: args.id === 1 ? 'A.JPG' : 'B.JPG', size: args.id === 1 ? [6000, 4000] : null, edit: window.signed ? { origin: true, sign: window.signed } : edit, cuts: args.id === 2, lacks: null, hidden: args.id === window.hiddenId };
      if (method === 'film') return args.id ? [] : [['Symulacja filmu', 'Provia']];
      if (method === 'photo_size') return window.pixels ?? [6240, 4160];
      if (method === 'photo_save') return window.nowhere ? null : { name: 'A.' + args.kind, folder: 'Pulpit', bytes: 24e6 };
      if (method === 'original_back') { window.hiddenId = null; return { shot: { ...shots[args.id], recipe: false, jpg: { rel: shots[args.id].jpg.rel, size: 7e6 } }, copy: args.keep ? { ...shot(shots.length, 'A_korekta2', true) } : null, copy_rel: args.keep ? 'A_korekta2.JPG' : null }; }
      if (method === 'copies') return args.ids.includes(0) ? 1 : 0;
      if (method === 'crop_ideas') return { best: 'keep', faces: 0, list: [{ kind: 'keep', crop: { angle: 0, x: 0, y: 0, w: 1, h: 1 }, spot: [.5, .5] }] };
      if (method === 'light_plan') return { exposure: args.exposure ?? .5, faces: 0, light: { exposure: args.exposure ?? .5, highlights: 0, shadows: 0 } };
      if (method === 'color_styles') return ['', 'warm', 'retro', 'film', 'mono'];
      if (method === 'preset_list') return { effects: [], presets: [] };
      if (method === 'card_list') return [];
      if (method === 'steps') return [];
      if (['light_view', 'look_sheet', 'color_sheet'].includes(method)) return new TextEncoder().encode('obraz').buffer;
      if (method === 'approve') return [{ id: args.jobs[0][0], rel: '', shot: null, error: 'test zapisu' }];
      if (method === 'version') return '0.1.0';
      return null;
    } } };
  });
  const open = async () => { await visit(page, pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href); await page.waitForSelector('#strip .card'); };
  await open();
  const at = (f, x) => page.evaluate(f, x), key = k => page.keyboard.press(k), text = s => page.locator(s).textContent(), last = m => at(m => window.calls.filter(c => c.method === m).at(-1)?.args, m);
  const show = async id => { await at(id => { S.view = 'one'; S.cur = id; render(); }, id); }, now = () => at(() => [L.v.exposure, L.c.style, Object.keys(L.fx).filter(k => L.fx[k].on).join()]);
  const shot = async name => { if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.waitForTimeout(300); await page.screenshot({ path: `target/${name}.png` }); } };
  // znaczek tylko wtedy, gdy jest od czego dalej zmieniać
  await show(1); await page.waitForSelector('.tag.again'); await shot('kopia');
  await show(2); await page.waitForFunction(() => S.recipes.get(2)); assert.equal(await page.locator('.tag.again').count(), 0);
  // recipe z aparatu czyta się raz i dopiero dla zdjęcia, które już widać
  await show(0); await page.waitForFunction(() => S.films.get(0)?.length);
  await show(1); await show(0); assert.ok((await page.locator('#sheet .film').textContent()).includes('Provia'));
  assert.deepEqual(await at(() => window.calls.filter(c => c.method === 'film' && c.args.id === 0).length), 1);
  // zapis jako plik: tylko rozmiary mniejsze od zdjęcia
  await page.click('#stage [data-tool=file]'); await page.waitForSelector('#fileGo:enabled');
  const sides = () => page.locator('#fileSide button').allTextContents();
  assert.deepEqual([await sides(), await text('#fileSize')], [['Oryginalny', '3840', '2560', '1920', '1280'], '6240 × 4160 px']);
  await page.click('#fileKind [data-kind=webp]'); await page.click('#fileSide [data-side="2560"]'); assert.equal(await text('#fileSize'), '2560 × 1707 px'); await shot('zapis-plik');
  await page.click('#fileGo'); await page.waitForSelector('#noteAct:visible');
  assert.deepEqual(await last('photo_save'), { turn: 1, id: 0, kind: 'webp', side: 2560 });
  assert.equal(await text('#message'), 'Zapisano A.webp, 24,0 MB. Folder: Pulpit.');
  await page.click('#noteAct'); assert.ok(await last('export_show') !== undefined || await at(() => window.calls.some(c => c.method === 'export_show')));
  // małe zdjęcie: tylko oryginalny, a wybór dla dużych zostaje; bez wskazanego miejsca nic się nie zapisuje
  await at(() => { window.pixels = [1200, 800]; window.nowhere = true; S.note = ''; render(); }); await key('d'); await page.waitForSelector('#fileGo:enabled');
  assert.deepEqual([await page.locator('#fileSide').isHidden(), await text('#fileSize')], [true, '1200 × 800 px, oryginalny']); await shot('zapis-plik-maly');
  await key('x'); assert.equal(await at(() => S.marks['A.JPG'] ?? null), null);
  await page.click('#fileGo'); assert.deepEqual(await last('photo_save'), { turn: 1, id: 0, kind: 'webp', side: 0 }); assert.equal(await at(() => S.note), '');
  assert.equal(await at(() => S.fileSide), 2560);
  await at(() => { S.note = ''; window.pixels = null; render(); });
  // zwykłe zdjęcie otwiera się tak jak dotąd
  await show(0); await key('b'); assert.equal(await page.locator('#light').isVisible(), true);
  assert.ok((await at(() => L.original)).includes('/cview/') && !await at(() => window.calls.some(c => c.method === 'recipe' && c.args.id === 0)));
  await page.click('#zeroOpen'); assert.deepEqual(await page.locator('#zeroMenu b').allTextContents(), ['Wyzeruj światło', 'Wyzeruj kolor', 'Wróć do oryginału']);
  await key('Escape'); assert.ok(await page.locator('#zeroMenu').isHidden() && await page.locator('#light').isVisible()); await key('Escape');
  // kopia zaczyna od swoich suwaków, na oryginale i w proporcjach swojego kadru
  await show(1); await key('b'); await page.waitForFunction(() => L);
  assert.deepEqual([await now(), await at(() => [photoAspect(1), L.steps.map(s => s.what), L.step])], [[.4, 'warm', 'grain'], [.75, ['Oryginał', 'Zapisana kopia'], 1]]);
  assert.ok((await at(() => L.original)).includes('/rcview/') && (await text('#lightNote')).includes('kopia zdjęcia A.JPG'));
  // bez zmian nie ma czego zapisywać
  assert.deepEqual([await page.locator('#lightCopy').isDisabled(), await page.locator('#lightKeep').isDisabled()], [true, true]);
  await page.click('#zeroOpen'); await shot('wyzeruj');
  assert.deepEqual(await page.locator('#zeroMenu b').allTextContents(), ['Wyzeruj światło', 'Wyzeruj kolor', 'Wróć do oryginału', 'Wróć do zapisanej kopii']);
  for (const [w, h] of [[900, 600], [1440, 900]]) {
    await page.setViewportSize({ width: w, height: h });
    await shot('wyzeruj-' + w);
    assert.deepEqual(await at(() => { const r = $('zeroMenu').getBoundingClientRect(), z = $('lightZero'); return [r.left >= 0 && r.right <= innerWidth, r.bottom <= innerHeight, z.scrollWidth <= z.clientWidth, !!document.elementFromPoint(r.left + 40, r.bottom - 30)?.closest('#zeroMenu')]; }), [true, true, true, true], 'menu powrotów ' + w);
  }
  await page.click('[data-zero=all]'); assert.deepEqual(await now(), [0, '', '']);
  assert.ok(await page.locator('#lightCopy').isEnabled());
  await page.click('#zeroOpen'); await page.click('[data-zero=copy]'); assert.deepEqual(await now(), [.4, 'warm', 'grain']);
  assert.deepEqual(await at(() => { settleStep(); return L.steps.map(s => s.what); }), ['Oryginał', 'Zapisana kopia', 'Powrót do oryginału', 'Powrót do zapisanej kopii']);
  await key('Control+z'); assert.deepEqual(await now(), [0, '', '']); await key('Control+z'); assert.deepEqual(await now(), [.4, 'warm', 'grain']);
  // zapis idzie od oryginału, z tym samym kadrem
  await page.click('[data-look=retro]'); await page.click('#lightCopy'); await page.waitForFunction(() => L.said.includes('test zapisu'));
  const [id, sent] = (await last('approve')).jobs[0];
  assert.deepEqual([id, sent.origin, sent.crop.w, sent.color.style, sent.effects.grain.amount], [1, true, .5, 'retro', .3]);
  await page.click('#lightKeep'); await page.waitForFunction(() => !L);
  assert.deepEqual([(await last('set_edits')).changes[0][1].origin, await at(() => S.work), await at(() => photoAspect(1))], [true, null, .75]);
  // powrót do kopii i zapis usuwa poprawkę, zamiast zostawiać taką samą
  await key('b'); await page.waitForFunction(() => L); assert.deepEqual(await at(() => L.steps.map(s => s.what)), ['Oryginał', 'Zapisana kopia', 'Zapisane ustawienia']);
  await page.click('#zeroOpen'); await page.click('[data-zero=copy]'); await page.click('#lightKeep'); await page.waitForFunction(() => !L);
  assert.deepEqual([(await last('set_edits')).changes, await at(() => S.edits)], [[[1, null]], {}]);
  // kadr kopii też da się zmienić od całego zdjęcia
  await key('c'); await page.waitForFunction(() => C?.ideas);
  assert.deepEqual([await at(() => [C.W, C.r.w]), await page.locator('#cropCopy').isDisabled(), (await last('crop_ideas')).work], [[6000, 3000], true, true]);
  assert.ok((await page.locator('#cropPhoto').getAttribute('src')).includes('/rtview/'));
  await page.click('[data-idea=keep]'); await page.click('#cropSave'); await page.waitForFunction(() => !C);
  const whole = (await last('set_edits')).changes[0][1];
  assert.deepEqual([whole.crop, whole.origin, whole.color.style, await at(() => photoAspect(1))], [null, true, 'warm', 1.5]);
  // poprawka kopii bez oryginału: widać plik, a Korekta mówi, czego brakuje
  await show(2); await key('b'); await page.waitForFunction(() => L); await page.waitForFunction(() => !L.said.includes('Sprawdzam'));
  assert.ok((await text('#lightNote')).includes('Nie ma już oryginału (B.JPG)') && (await at(() => L.original)).includes('/cview/') && !await at(() => lightEdit().origin));
  await page.click('#webOpen'); assert.ok((await text('#webNote')).includes('będzie przezroczyste')); await key('Escape'); await key('Escape');
  // nadpisanie kopii: jej oryginał jest osobnym plikiem, a „Zapisz jako kopię” w pytaniu naprawdę zapisuje kopię
  await show(1); await key('b'); await page.waitForFunction(() => L); assert.ok(await page.locator('#keptCard').isHidden());
  await page.click('[data-look=retro]'); await page.click('#lightOver'); await page.waitForSelector('#overBox[open]');
  assert.ok((await text('#overKept')).includes('A.JPG') && (await page.locator('#overFrom').getAttribute('src')).includes('/rothumb/'));
  await page.click('#overCopy'); await page.waitForFunction(() => L.said.includes('test zapisu')); assert.equal((await last('approve')).over, false); await key('Escape');
  // nadpisane zdjęcie ma w Korekcie kartę z powrotem do oryginału
  await at(() => { window.hiddenId = 1; S.recipes.clear(); });
  for (const [w, h] of [[900, 600], [1440, 900]]) {
    await page.setViewportSize({ width: w, height: h }); await show(1); await page.waitForSelector('.tag.again'); assert.equal(await text('.tag.again'), 'Nadpisane');
    await key('b'); await page.waitForFunction(() => L); assert.ok(await page.locator('#keptBack').isVisible()); await shot('nadpisane-' + w);
    await page.click('[data-look=film]'); await page.click('#lightOver'); await page.waitForSelector('#overBox[open]'); await shot('nadpisz-' + w);
    const fits = id => at(id => { const e = $(id), r = e.getBoundingClientRect(); return r.top >= 0 && r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && e.scrollHeight <= e.clientHeight + 1 && e.scrollWidth <= e.clientWidth + 1; }, id);
    assert.ok(await fits('overBox'), 'okno nadpisania ' + w); await page.click('#overNo'); await page.waitForFunction(() => !L.wait);
    await page.click('#keptBack'); await shot('przywroc-' + w); assert.ok(await fits('backBox'), 'okno przywracania ' + w);
    assert.equal(await page.locator('[data-way=keep]').getAttribute('aria-checked'), 'true');
    await key('Escape'); assert.ok(await page.locator('#backBox').isHidden() && await page.locator('#light').isVisible()); await key('Escape'); await page.waitForFunction(() => !L);
  }
  await key('b'); await page.waitForFunction(() => L); await page.click('#keptBack'); await page.click('[data-way=drop]'); await page.click('[data-way=keep]'); await page.click('#backYes');
  await page.waitForFunction(() => document.querySelector('#message').textContent.includes('Przywrócono oryginał A_korekta. Poprzedni wygląd jest w pliku A_korekta2.JPG'));
  assert.deepEqual([await last('original_back'), await at(() => [S.shots.length, S.shots[1].jpg.size, S.shots[1].recipe, S.cur, !!L])], [{ turn: 1, id: 1, keep: true }, [4, 7e6, false, 1, false]]);
  await at(() => { S.shots.pop(); S.shots[1].recipe = true; S.recipes.clear(); });
  // kopia z samym znakiem wodnym: podgląd i powiększenie pokazują znak, tak jak zapisany plik
  await at(() => { window.signed = { name: 'Logo', x: 1, y: 1, size: .2, power: .8, back: 'none' }; window.calls = []; S.recipes.clear(); });
  await show(1); await key('b'); await page.waitForFunction(() => L?.src && !L.busy);
  assert.deepEqual([(await last('light_view')).sign, await at(() => lightEdit().sign?.name)], [await at(() => window.signed), 'Logo']);
  await at(() => zoomTo(1)); await page.waitForFunction(() => window.calls.some(c => c.method === 'light_part')); assert.equal((await last('light_part')).sign.name, 'Logo');
  await key('Escape'); await key('Escape'); await page.waitForFunction(() => !L);
  await at(() => { window.signed = null; S.recipes.clear(); });
  // usunięcie oryginału, z którego są kopie
  await at(() => { S.marks = { 'A.JPG': 'drop' }; confirmPurge(); }); await page.waitForSelector('#copiesNote:not([hidden])');
  assert.equal(await text('#copiesNote'), 'Z jednego z tych zdjęć masz kopie. Zostaną, ale nie zmienisz już w nich suwaków.'); await shot('usuwanie-kopie'); await key('Escape');
  // poprawka kopii po ponownym otwarciu katalogu, a potem bez oryginału
  await page.addInitScript(() => { window.edits = { 1: { crop: null, light: { exposure: 1 }, origin: true } }; }); await open();
  assert.deepEqual(await at(() => { const a = photoAspect(1); delete S.from[1]; return [a, photoAspect(1)]; }), [1.5, .75]);
  assert.deepEqual(errors, []);
  await page.close();
}

// skrypty okna mają wspólne nazwy, a druga funkcja o tej samej nazwie po cichu zastąpiłaby pierwszą
{
  const ui = path.join(__dirname, '../ui'), seen = new Map(), ids = [...fs.readFileSync(path.join(ui, 'index.html'), 'utf8').matchAll(/ id="(\w+)"/g)].map(m => m[1]);
  assert.deepEqual(ids.filter((id, i) => ids.indexOf(id) !== i), []);
  for (const f of fs.readdirSync(ui).filter(f => f.endsWith('.js'))) for (const [, name] of fs.readFileSync(path.join(ui, f), 'utf8').matchAll(/^(?:async )?function (\w+)/gm)) {
    assert.ok(!seen.has(name), `${name}: ${seen.get(name)} i ${f}`); seen.set(name, f);
  }
}
/** Treść okienka „Co nowego” jako rozdział wersji w `upgrades.md`. `NEWS_WRITE=1` zapisuje go od nowa razem z obrazkami, a starszych nie rusza. */
{
  const ui = path.join(__dirname, '../ui'), NEWS = new Function(/const NEWS = [\s\S]*?\n};/.exec(fs.readFileSync(path.join(ui, 'news.js'), 'utf8'))[0] + 'return NEWS;')(), v = NEWS.version;
  const file = path.join(__dirname, '../upgrades.md'), dir = path.join(__dirname, '../upgrades', v), pic = ([f, t], x) => `![${t || x.title}](upgrades/${v}/${f}.webp)`;
  const row = c => `| ${c.join(' | ')} |`, md = `## ${v}\n` + NEWS.items.map(x => `\n### ${x.title}\n\n${x.text}\n${x.pics.length ? '\n' + (x.pics.length > 1 ? [row(x.pics.map(p => p[1])), row(x.pics.map(() => '---')), row(x.pics.map(p => pic(p, x)))].join('\n') : pic(x.pics[0], x)) : ''}\n`).join('');
  const names = NEWS.items.flatMap(x => x.pics.map(p => p[0] + '.webp')).sort();
  const parts = () => fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n').split(/\n(?=## )/);
  if (process.env.NEWS_WRITE) {
    const [head, ...all] = parts(), old = all.filter(p => !p.startsWith(`## ${v}\n`));
    fs.writeFileSync(file, [head, md, ...old].join('\n'));
    fs.mkdirSync(dir, { recursive: true });
    for (const n of names) fs.copyFileSync(path.join(ui, 'news', n), path.join(dir, n));
  }
  // najnowsza wersja jest na górze
  assert.equal(parts()[1].trimEnd(), md.trimEnd());
  for (const d of [path.join(ui, 'news'), dir]) assert.deepEqual(fs.readdirSync(d).sort(), names);
  for (const n of names) { const b = fs.readFileSync(path.join(ui, 'news', n)); assert.ok(b.length < 120e3 && b.equals(fs.readFileSync(path.join(dir, n))), n); }
}
(async () => {
  const browser = await chromium.launch({channel: 'chrome', headless: true});
  try {
    const bad = await runParts(Object.entries({ check, late, people, hop, extras, raws, versions, recipes }).filter(([n]) => !process.env.PART || process.env.PART.split(',').includes(n)).map(([n, f]) => [n, () => f(browser)]));
    for (const b of bad) console.error(b.stack.split('\n').filter(l => !/^\s+[[-]|waiting|retrying/.test(l)).slice(0, 14).join('\n') + '\n');
    if (bad.length) process.exitCode = 1; else console.log('OK: selekcja, oceny, porównanie, filtry, zapis, Kosz, dograne RAW-y, edycja i dziennik (atrapa)');
  }
  finally { await browser.close(); }
})().catch(err => { console.error(err); process.exitCode = 1; });

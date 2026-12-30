// Poprawki do zatwierdzenia, dopasowanie do wzoru, kadrowanie wielu zdjęć i znak wodny. Atrapa zamiast programu.
const { chromium } = require('playwright');
const { runParts, visit, tellsAll, WAIT } = require('./parts.cjs');
const assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');
const path = require('node:path');


async function start(browser) {
  const page = await browser.newPage({ viewport: { width: 1500, height: 940 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(WAIT);
  // zdjęcie 3 jest jasne, reszta ciemna; obraz oryginału ma inny kolor niż z poprawką
  const body = u => { const [, kind, , id] = u.pathname.split('/'), tall = id === '4'; return `<svg xmlns="http://www.w3.org/2000/svg" width="${tall ? 400 : 600}" height="${tall ? 600 : 400}"><rect width="600" height="600" fill="${kind.startsWith('o') ? '#6b4540' : id === '3' ? '#dfe6ea' : '#3b4c56'}"/><circle cx="300" cy="200" r="90" fill="#8fa3ae"/></svg>`; };
  await page.route('http://photo.localhost/**', r => r.fulfill({ contentType: 'image/svg+xml', body: body(new URL(r.request().url())) }));
  await page.addInitScript(() => {
    const at = [0, 0, 0, 100, 200, 300, 400];
    const shots = at.map((t, id) => ({ id, name: 'A' + id, camera: 'X', time: 1718010500 + t + id, copies: [], jpg: { rel: `A${id}.JPG`, size: 5e6 }, raw: null }));
    // zdjęcie A6 ma już zapisaną korektę
    shots.push({ ...shots[6], id: 7, name: 'A6_korekta', jpg: { rel: 'A6_korekta.JPG', size: 5e6 } });
    const info = shots.map((_, id) => ({ sharp: 80 - id, expo: 90, total: 80 - id, faces: 1, closed: 0, noise: 1, clarity: 80, width: id === 4 ? 4000 : 6000, height: id === 4 ? 6000 : 4000, blown: 0, crushed: 0, frame: 90, tilt: 0, cut: 0, spot: [.5, .5] }));
    window.calls = []; window.fail = {}; window.pngs = {}; Object.defineProperty(window, 'kept', { get: () => JSON.parse(sessionStorage.getItem('kept') ?? '{}') });
    const wait = ms => new Promise(r => setTimeout(r, ms));
    window.__TAURI__ = { core: { invoke: async (m, a) => {
      window.calls.push({ m, a: a && JSON.parse(JSON.stringify(a)) });
      if (window.fail[m]) throw 'próba błędu: ' + m;
      if (m === 'initial') return 'C:\\Sesja';
      if (m === 'open') return { root: a.path, shots: shots.map(s => ({ ...s })), turn: 1, errors: [], marks: { 'A1.JPG': 'keep', 'A3.JPG': 'keep' }, edits: window.kept, legacy: [], gone: [] };
      if (m === 'snapshot') return { turn: 1, info: [...info], failed: {}, series: [[0, 1, 2], [3], [4], [5], [6, 7], ...shots.slice(8).map(s => [s.id])] };
      if (m === 'charts') return null;
      if (m === 'set_edits') { const kept = window.kept; for (const [id, e] of a.changes) if (e) kept[id] = e; else delete kept[id]; sessionStorage.setItem('kept', JSON.stringify(kept)); return null; }
      if (m === 'match_plan') { await wait(5); return a.ids.map(id => id === 5 ? { light: { exposure: 0, highlights: 0, shadows: 0 }, color: { style: '', power: 1, warm: 0, tint: 0, red: 0, blue: 0, contrast: 0, saturation: 0, clarity: 0, vignette: 0 } } : { light: { exposure: a.parts.light ? -.1 * id * a.power : 0, highlights: 0, shadows: 0 }, color: { ...a.look.color, warm: a.parts.warm ? -.2 : 0 } }); }
      if (m === 'edit_view') return Uint8Array.from(atob('/9j/4AAQSkZJRgABAQEAYABgAAD/2wBDAAMCAgICAgMCAgIDAwMDBAYEBAQEBAgGBgUGCQgKCgkICQkKDA8MCgsOCwkJDRENDg8QEBEQCgwSExIQEw8QEBD/wAALCAABAAEBAREA/8QAFAABAAAAAAAAAAAAAAAAAAAACf/EABQQAQAAAAAAAAAAAAAAAAAAAAD/2gAIAQEAAD8AVN//2Q=='), c => c.charCodeAt(0)).buffer;
      if (m === 'crop_ideas') { await wait(5); return { best: a.id === 5 ? 'keep' : 'thirds', faces: 1, list: [{ kind: 'thirds', crop: { angle: a.id, x: .05, y: 0, w: .8, h: .8 }, spot: [.3, .3] }, ...(a.id === 3 ? [] : [{ kind: 'wide', crop: { angle: 0, x: 0, y: 0, w: 1, h: .8 }, spot: [.3, .3] }]), { kind: 'keep', crop: { angle: 0, x: 0, y: 0, w: 1, h: 1 }, spot: [.3, .3] }] }; }
      if (m === 'recipe') return window.recipes?.[a.id] ?? null;
      if (m === 'sign_list') return Object.keys(window.pngs);
      if (m === 'sign_file') return Uint8Array.from(window.pngs[a.name]).buffer;
      if (m === 'sign_add') { window.pngs[a.name] = a.data; return a.name; }
      if (m === 'sign_remove') { window.lost = window.pngs[a.name]; delete window.pngs[a.name]; return null; }
      if (m === 'sign_undo') { window.pngs[a.name] = window.lost; return a.name; }
      if (m === 'sign_ground') return a.ids.map(id => Array(576).fill(id === 3 ? 220 : 60));
      if (m === 'approve_check') return true;
      if (m === 'approve_state') return [1, 3];
      if (m === 'approve') {
        while (window.slow) await wait(20);
        // zapis kończy się w dowolnej kolejności, a jedno zdjęcie się nie udaje
        const out = a.jobs.map(([id]) => {
          if (window.broken === id) return { id, rel: '', shot: null, error: 'uszkodzony plik' };
          if (a.over) return { id, rel: shots[id].jpg.rel, shot: { ...shots[id], jpg: { ...shots[id].jpg, size: 6e6 } }, error: null };
          const shot = { ...shots[id], id: shots.length, name: shots[id].name + '_korekta', jpg: { rel: shots[id].name + '_korekta.JPG', size: 5e6 } };
          shots.push(shot); info.push({ ...info[id] });
          return { id, rel: shot.jpg.rel, shot, error: null };
        });
        return out.reverse();
      }
      if (m === 'light_plan') { const e = a.exposure ?? .5; return { exposure: e, faces: 1, light: { exposure: e, highlights: 0, shadows: 0 } }; }
      if (m === 'light_view') return new TextEncoder().encode('obraz').buffer;
      if (m === 'color_styles') return ['', 'warm', 'retro', 'film', 'negative', 'portrait', 'faded', 'bold', 'forest', 'meadow', 'golden', 'rust', 'noon', 'cool', 'mono', 'plain', 'silver'];
      if (m === 'preset_list') return { effects: [], presets: [] };
      if (m === 'color_sheet' || m === 'look_sheet') return new TextEncoder().encode('style').buffer;
      if (m === 'version') return '0.8.0';
      if (m === 'mark') return null;
      return null;
    } } };
  });
  const open = async () => { await visit(page, pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href); await page.waitForSelector('#strip .card'); };
  await open();
  const text = s => page.locator(s).textContent(), at = (f, x) => page.evaluate(f, x);
  const calls = m => at(m => window.calls.filter(c => c.m === m).map(c => c.a), m);
  const shot = async name => { if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.waitForTimeout(250); await page.screenshot({ path: `target/${name}.png` }); } };
  const ready = () => page.waitForFunction(() => document.querySelector('#manyGo').textContent.startsWith('Zastosuj'));
  const tiles = () => page.locator('.mt').evaluateAll(t => t.map(x => [x.querySelector('b').textContent, x.querySelector('p span').textContent, x.querySelector('.tick').ariaChecked === 'true']));
  const gone = () => page.waitForSelector('#many', { state: 'hidden' });
  return { page, errors, open, text, at, calls, shot, ready, tiles, gone };
}

// Korekta zostaje do zatwierdzenia, a strona „Poprawki” zapisuje wiele naraz.
async function pending(browser) {
  const { page, errors, open, text, at, calls, shot } = await start(browser);
  assert.equal(await page.locator('[data-view=fix]').count(), 0);
  await page.keyboard.press('l');
  await page.waitForFunction(() => L?.v.exposure === .5);
  await page.keyboard.press('Enter');
  await page.waitForSelector('#light', { state: 'hidden' });
  assert.deepEqual([(await calls('approve')).length, await at(() => S.edits[0].light.exposure), await text('[data-view=fix] b')], [0, .5, '1']);
  // cofnięcie z komunikatu wraca do stanu z pliku i znika razem z nim
  await page.click('#noteAct');
  await page.waitForFunction(() => !S.edits[0]);
  assert.ok(await page.locator('#noteAct').isHidden() && !await page.locator('[data-view=fix]').count());
  // poprawka przeżywa ponowne otwarcie, a okno zaczyna od niej, bez dobierania na nowo
  await at(() => setEdits([[0, { crop: { angle: 0, x: 0, y: 0, w: .5, h: 1 }, light: { exposure: .3, highlights: -.4, shadows: 0 }, color: { ...DULL, style: 'warm', power: .8 } }], [3, { sign: { name: 'Logo', x: 1, y: 1, size: .2, power: 1 } }], [4, { light: { exposure: -.8, highlights: 0, shadows: 0 }, color: { ...DULL } }]]));
  await open();
  assert.equal(await text('[data-view=fix] b'), '3');
  assert.ok((await text('#stage .kindbar')) === 'Niezapisana korekta' && await at(() => aspect(0)) === .75);
  const planned = (await calls('light_plan')).length;
  await page.keyboard.press('l');
  assert.deepEqual(await at(() => [L.v, L.c.style, L.tones, L.original.includes('/cview/')]), [{ exposure: .3, highlights: -.4, shadows: 0 }, 'warm', { highlights: 'own', shadows: 'plain' }, true]);
  assert.equal((await calls('light_plan')).length, planned);
  await page.click('#lightZero');
  await page.waitForFunction(() => L.v.exposure === 0);
  await page.click('[data-tab=color]'); await page.click('#lightZero');
  // samo cofnięcie korekty też można zastosować, a kadr zostaje
  assert.ok(await page.locator('#lightKeep').isEnabled());
  await page.click('#lightKeep');
  await page.waitForSelector('#light', { state: 'hidden' });
  assert.deepEqual(await at(() => [hasLook(S.edits[0]), hasCrop(S.edits[0])]), [false, true]);
  await page.click('#noteAct'); await page.waitForFunction(() => hasLook(S.edits[0]));

  await page.click('[data-view=fix]');
  assert.deepEqual(await page.locator('.fixes .dim').allTextContents(), ['Kadr, światło +0,3 EV, styl „Ciepły”', 'Znak wodny', 'Światło −0,8 EV']);
  await page.hover('.fixes .duo2 >> nth=0'); await shot('poprawki');
  await page.locator('[data-fix=tick]').nth(2).click();
  assert.equal(await text('[data-fix=copies]'), 'Zapisz jako kopie (2)');
  // ustawienia mogą zostać bez zapisywania plików
  await page.click('[data-fix=stay]'); assert.deepEqual([await at(() => [S.view, Object.keys(S.edits).length]), (await calls('approve')).length], [['all', 3], 0]);
  await page.click('[data-view=fix]');
  // nadpisanie ostrzega o znaku i mówi, że oryginały zostają, a odmowa niczego nie zmienia
  await page.click('[data-fix=over]');
  await page.waitForSelector('#ask[open]');
  assert.deepEqual([await text('#askTitle'), await page.locator('#askText .hot').count(), await page.locator('#askYes').getAttribute('class')], ['Nadpisać 2 oryginały?', 1, 'warn']);
  assert.match(await text('#askText'), /Oryginały zostaną w ukrytym folderze/);
  await shot('poprawki-pytanie');
  await page.click('#askNo');
  assert.equal((await calls('approve')).length, 0);
  // przy błędzie jednego zdjęcia zostaje ono na liście, a reszta jest zapisana
  await at(() => { window.broken = 3; window.slow = true; });
  await page.click('[data-fix=copies]');
  // zapis trwa, dopóki test nie obejrzy okienka, więc szybkość komputera nie ma znaczenia
  await page.waitForFunction(() => document.querySelector('#busytext').textContent.includes('1 z 3') && document.querySelector('#busyStop').checkVisibility()); await shot('poprawki-zapis');
  await at(() => { window.slow = false; });
  await page.waitForFunction(() => document.querySelector('#message').textContent.includes('uszkodzony plik'));
  assert.deepEqual((await calls('approve')).at(-1).jobs.map(j => j[0]), [0, 3]);
  assert.deepEqual(await at(() => [Object.keys(S.edits), S.shots.length, S.shots.every((s, i) => s.id === i), S.view]), [['3', '4'], 9, true, 'fix']);
  await at(() => { window.broken = null; });
  await page.locator('[data-fix=undo]').first().click();
  await page.waitForFunction(() => !S.edits[3]);
  await page.click('[data-fix=tick]');
  await page.click('[data-fix=over]'); await page.click('#askYes');
  await page.waitForFunction(() => document.querySelector('#message').textContent.startsWith('Nadpisano zdjęcia: 1.'));
  assert.deepEqual(await at(() => [S.edits, S.shots[4].jpg.size, S.view]), [{}, 6e6, 'all']);
  // błąd całego zapisu niczego nie gubi
  await at(() => applyEdits([[5, { light: { ...FLAT, exposure: 1 } }]], '').then(() => { S.view = 'fix'; render(); }));
  await at(() => { window.fail.approve = true; });
  await page.click('[data-fix=copies]');
  await page.waitForFunction(() => document.querySelector('#message').textContent.includes('próba błędu'));
  assert.ok(await at(() => !!S.edits[5]) && await page.locator('#busy').isHidden());
  await page.click('[data-fix=none]'); await page.click('#askYes');
  await page.waitForFunction(() => document.querySelector('#page h1').textContent.startsWith('Nie ma'));
  assert.deepEqual(errors, []);
  await page.close();
}

async function match(browser) {
  const { page, errors, open, text, at, calls, shot, ready, tiles, gone } = await start(browser);
  await at(() => setEdits([[0, { light: { exposure: .4, highlights: 0, shadows: 0 }, color: { ...DULL, style: 'warm', power: .8 } }], [4, { light: { exposure: 1, highlights: 0, shadows: 0 }, color: { ...DULL } }]]));
  await page.click('[data-view=all]');
  await page.click('[data-many=match]');
  // bez wzoru najpierw trzeba go wskazać
  assert.ok(await page.locator('#manyGo').isDisabled() && (await text('#manyHint')).startsWith('Kliknij zdjęcie'));
  await page.click('[data-scope=all]'); await shot('wzor-wybor');
  await page.locator('.mt[data-id="0"] .pic').click();
  await ready();
  assert.ok((await text('#manyLeft')).includes('Wzór: A0') && (await text('#manyLeft')).includes('styl „Ciepły”'));
  // wzór nie jest na liście, a zdjęcia z własną albo zapisaną korektą nie są zaznaczone
  assert.deepEqual(await tiles(), [['A1', '−0,1 EV, chłodniej', true], ['A2', '−0,2 EV, chłodniej', true], ['A3', '−0,3 EV, chłodniej', true], ['A4', 'ma już Twoją korektę', false], ['A5', 'bez zmian', true], ['A6', 'ma już korektę', false]]);
  assert.equal(await text('#manyGo'), 'Zastosuj do 3 zdjęć');
  await page.waitForFunction(() => [...document.querySelectorAll('.mt:not(.off) img')].filter(i => i.src.startsWith('blob:')).length === 3);
  await shot('wzor');
  // zmiany i powrót do ustawień początkowych
  await page.uncheck('[data-part2=light]'); await page.locator('#manyPower').fill('0.5'); await page.locator('.mt[data-id="1"] .tick').click();
  await page.waitForFunction(() => { const c = window.calls.filter(c => c.m === 'match_plan').at(-1).a; return !c.parts.light && c.power === .5; });
  await ready();
  assert.equal(await text('#manyGo'), 'Zastosuj do 2 zdjęć');
  await page.click('#manyReset'); await ready();
  assert.deepEqual([await text('#manyGo'), await page.isChecked('[data-part2=light]'), await text('#manyPowerText')], ['Zastosuj do 3 zdjęć', true, '100%']);
  await page.click('[data-old="1"]');
  assert.ok((await page.locator('.mt[data-id="1"] img').getAttribute('src')).includes('/othumb/'));
  await page.click('[data-old=""]');
  await page.click('#manyGo'); await gone();
  assert.deepEqual(await at(() => [S.view, Object.keys(S.edits), S.edits[1].auto_look, S.edits[1].color.style, S.edits[4].light.exposure]), ['fix', ['0', '1', '2', '3', '4'], true, 'warm', 1]);
  assert.equal((await calls('approve')).length, 0);
  // wzór jest pamiętany; dobrane przez program można dobrać jeszcze raz albo cofnąć
  await open(); await page.click('[data-view=all]'); await page.click('[data-many=match]');
  await ready();
  assert.equal(await text('[data-scope][aria-pressed=true]'), 'Wybrane');
  // do ręcznego wyboru są wszystkie zdjęcia i kopie oprócz wzoru, a na początku nic nie jest zaznaczone
  assert.deepEqual((await tiles()).map(t => [t[0], t[2]]), ['A1', 'A2', 'A3', 'A4', 'A5', 'A6', 'A6_korekta'].map(n => [n, false]));
  assert.ok(await page.locator('#manyGo').isDisabled()); assert.equal(await text('#manyKept'), 'Zaznacz zostawione (2)');
  await page.click('#manyKept'); await ready(); assert.deepEqual((await tiles()).filter(t => t[2]).map(t => t[0]), ['A1', 'A3']);
  assert.ok(await page.locator('#manyKept').isHidden());
  assert.equal(await text('#manyClear'), 'Cofnij korektę z zaznaczonych (2)');
  await page.click('#manyClear');
  await page.waitForFunction(() => !S.edits[1] && !S.edits[3]);
  assert.ok(await at(() => !!S.edits[2]));
  // „Popraw wzór” otwiera Korektę z jego ustawieniami i wraca do dopasowania
  await page.click('#faceFix');
  assert.deepEqual(await at(() => [L.id, L.v.exposure, L.c.style]), [0, .4, 'warm']);
  assert.ok(await text('#lightPattern') === 'Popraw wzór' && await page.locator('#lightMatch').isHidden());
  await page.locator('#light-exposure').fill('0.6'); await page.waitForFunction(() => L.v.exposure === .6);
  await page.click('#lightPattern');
  await page.waitForSelector('#many:not([hidden])'); await ready();
  assert.deepEqual(await at(() => [M.pattern.light.exposure, S.edits[0].light.exposure]), [.6, .6]);
  await page.click('#faceDrop');
  assert.ok(await page.locator('#manyGo').isDisabled() && await at(() => patternOf()) === null);
  await page.locator('.mt[data-id="1"] .pic').click(); await ready();
  await page.keyboard.press('Escape'); await gone();
  // jedno zdjęcie: dopasowanie w Korekcie i jego cofnięcie
  await at(() => { S.view = 'one'; S.cur = 5; render(); openLight(3); });
  await page.waitForFunction(() => L.v.exposure === .5);
  await page.click('#lightMatch');
  await page.waitForFunction(() => L.c.warm === -.2);
  assert.equal(await text('#lightMatch'), 'Cofnij dopasowanie'); await shot('wzor-korekta');
  await page.click('#lightMatch');
  assert.deepEqual(await at(() => [L.v.exposure, L.c.warm]), [.5, 0]);
  await page.click('#lightCancel');
  // nadpisany wzór ma już swój wygląd w pliku
  await at(async () => { setPattern(1, { light: { exposure: 1, highlights: 0, shadows: 0 }, color: { ...DULL } }); await approve([[1, { light: { ...FLAT, exposure: 1 } }]], true, 'x'); });
  assert.equal(await at(() => patternOf().light.exposure), 0);
  assert.deepEqual(errors, []);
  await page.close();
}

async function crops(browser) {
  const { page, errors, text, at, shot, ready, tiles, gone } = await start(browser);
  await at(() => setEdits([[2, { crop: { angle: 0, x: 0, y: 0, w: .5, h: .5 } }]]));
  await page.click('[data-view=all]'); await page.click('[data-many=crop]'); await page.click('[data-scope=all]');
  await ready();
  assert.deepEqual(await tiles(), [['A0', 'Trójpodział', true], ['A1', 'Trójpodział, obrót +1,0°', true], ['A2', 'ma już Twój kadr', false], ['A3', 'Trójpodział, obrót +3,0°', true], ['A4', 'Trójpodział, obrót +4,0°', true], ['A5', 'bez zmian', true], ['A6_korekta', 'Trójpodział, obrót +7,0°', true]]);
  await shot('kadry');
  // zdjęcie bez takiego kadru zostaje w całości, a wybór dla jednego zdjęcia jest ważniejszy
  await page.click('[data-kind=wide]');
  assert.deepEqual((await tiles()).slice(3, 4), [['A3', 'bez zmian', true]]);
  await page.hover('.mt[data-id="3"]'); await page.click('.mt[data-id="3"] [data-next]');
  assert.deepEqual((await tiles()).slice(3, 4), [['A3', 'Trójpodział, obrót +3,0°', true]]);
  assert.equal(await text('#manyGo'), 'Zastosuj do 6 zdjęć');
  const q = await page.locator('.mt[data-id="0"] .shot').evaluate(e => e.clientWidth / e.clientHeight);
  assert.ok(Math.abs(q - 1.875) < .03, 'kształt kadru ' + q);
  await page.click('#manyReset'); await ready();
  assert.deepEqual((await tiles())[0], ['A0', 'Trójpodział', true]);
  await page.click('#manyNone'); assert.ok(await page.locator('#manyGo').isDisabled());
  await page.locator('.mt[data-id="0"] .tick').click(); await page.click('#manyGo'); await gone();
  assert.deepEqual(await at(() => [S.edits[0].crop.w, S.edits[0].auto_crop, Object.keys(S.edits)]), [.8, true, ['0', '2']]);
  // błąd propozycji to „bez zmian”, a okno działa dalej
  await at(() => { window.fail.crop_ideas = true; openMany('crop'); });
  await ready(); await page.waitForFunction(() => document.querySelectorAll('.mt').length === 8 && ![...document.querySelectorAll('.mt p span')].some(x => x.textContent.startsWith('dobieram')));
  assert.ok((await tiles()).filter(t => !['A0', 'A2', 'A6_korekta'].includes(t[0])).every(t => t[1] === 'bez zmian') && await page.locator('#manyGo').isDisabled());
  await page.click('#manyCancel'); await gone();
  assert.deepEqual(errors, []);
  await page.close();
}

/** Otwarte jest zdjęcie 1, które ma znak na stałe i nie ma oryginału. */
async function signSwaps(page) {
  const at = (f, a) => page.evaluate(f, a), text = q => page.locator(q).first().textContent(), said = () => text('.mt[data-id="1"] p span');
  await page.waitForFunction(() => M.redo.get(1) === null);
  assert.match(await text('#manyHint'), /nie da się podmienić, bo nie ma już oryginału/);
  assert.deepEqual([await said(), await page.isDisabled('#manyGo'), await page.isVisible('#signBox')], ['Nie da się podmienić', true, false]);
  // gdy jest oryginał, nowy znak liczy się od niego, więc starego nie ma ani na podglądzie, ani w poprawce
  await at(() => { closeMany(); window.recipes = { 1: { name: 'A1.JPG', size: [6000, 4000], hidden: false, cuts: false, lacks: null, edit: { origin: true, light: { exposure: .5, highlights: 0, shadows: 0 }, crop: { angle: 0, x: 0, y: 0, w: .5, h: 1 }, sign: { name: 'Stary', x: 0, y: 0, size: .3, power: 1 } } } }; S.shots[1].recipe = true; openMany('sign', 1); });
  await page.waitForFunction(() => document.querySelector('.mt[data-id="1"] p span')?.textContent === 'Będzie podmieniony');
  assert.ok((await page.getAttribute('#signImg', 'src')).includes('/rmview/1/1')); assert.equal(await page.isVisible('#signBox'), true);
  assert.deepEqual(await at(() => [photoAspect(1), editFor(1).origin, editFor(1).light.exposure, editFor(1).sign.name === signFor(1), wanted(1).name !== 'Stary']), [.75, true, .5, true, true]);
  assert.match(await text('#signSwap'), /To zdjęcie ma już znak.*Nigdy nie będą dwa/); await page.screenshot({ path: 'target/znak-podmiana.png' });
  await page.click('[data-swap2=""]'); assert.deepEqual([await said(), await page.isDisabled('#manyGo'), await page.isVisible('#signBox')], ['Zostanie stary znak', true, false]);
  assert.ok((await page.getAttribute('#signImg', 'src')).includes('/mview/1/1') && !(await page.getAttribute('#signImg', 'src')).includes('rmview'));
  await page.click('[data-swap2="1"]'); assert.equal(await said(), 'Będzie podmieniony');
  // ręczna poprawka zostaje po zmianie nazwy i folderu, a inne zdjęcia jej nie dostają
  await page.click('[data-has=""]'); assert.deepEqual([(await said()).startsWith('Będzie znak'), await at(() => [hasSign(1), hasSign(2)])], [true, [false, false]]);
  assert.equal(await at(() => { const x = S.shots[1], was = { name: x.name, jpg: x.jpg }; Object.assign(x, { name: 'Inna nazwa', jpg: { ...x.jpg, rel: 'Inny folder\\Inna nazwa.JPG' } }); signsSaid = null; const r = hasSign(1); Object.assign(x, was); return r; }), false);
  await page.click('[data-has="1"]'); assert.deepEqual(await at(() => [hasSign(1), hasSign(2)]), [true, false]);
  await at(() => { localStorage.removeItem('signsSaid'); signsSaid = null; S.shots[1].recipe = false; window.recipes = {}; closeMany(); openMany('sign', 1); });
  await page.waitForFunction(() => M.redo.get(1) === null);
}
async function signs(browser) {
  const { page, errors, open, text, at, calls, shot, ready, tiles, gone } = await start(browser);
  await page.keyboard.press('w');
  await page.waitForSelector('#signText');
  assert.ok(await page.locator('#manyGo').isDisabled() && await page.locator('#manyGrid').isHidden());
  // podpis powstaje od razu w dwóch wersjach
  await page.click('#signText'); await page.fill('#signWords', '© Jan / Test'); await page.click('[data-face=serif]'); await page.keyboard.press('Tab');
  assert.equal(await page.inputValue('#signWords'), '© Jan / Test');
  await page.click('#signForm > .soft');
  await page.waitForFunction(() => M.day && M.night && M.pics.size === 2);
  assert.deepEqual(await at(() => [M.day, M.night]), ['© Jan   Test, ciemny', '© Jan   Test, jasny']);
  await ready();
  // ciemne tło dostaje znak nocny, a wybór można zmienić
  assert.equal(await at(() => wanted(0).name), '© Jan   Test, jasny');
  assert.equal(await page.getAttribute('[data-slot=night]', 'aria-pressed'), 'true');
  await page.click('[data-tone2=day]');
  assert.equal(await at(() => wanted(0).name), '© Jan   Test, ciemny');
  // kliknięcie znaku też go wybiera, a wybór z listy od razu widać na zdjęciu
  await page.click('[data-slot=night]'); assert.deepEqual(await at(() => [wanted(0).name, M.tone]), ['© Jan   Test, jasny', 'night']);
  await page.click('[data-tone2=""]'); await page.click('[data-sign="© Jan   Test, ciemny"]'); assert.equal(await at(() => wanted(0).name), '© Jan   Test, ciemny');
  await page.click('[data-sign="© Jan   Test, jasny"]'); assert.deepEqual(await at(() => [M.day, M.night]), ['© Jan   Test, ciemny', '© Jan   Test, jasny']);
  // cień, obrys i tło rysuje silnik, a poprawka je pamięta
  for (const back of ['shadow', 'outline', 'plate']) {
    await page.click(`[data-back=${back}]`); await page.waitForFunction(b => M.sign.back === b && !M.wait, back);
    assert.deepEqual(await at(() => [editFor(0).sign.back, M.pics.has(M.night + '|' + M.sign.back)]), [back, true]);
  }
  assert.deepEqual((await calls('sign_file')).slice(-1)[0].back, 'plate');
  await page.click('[data-back=none]'); await page.waitForFunction(() => M.sign.back === 'none' && !M.wait);
  const box = () => page.evaluate(() => { const p = document.querySelector('#signPhoto').getBoundingClientRect(), b = document.querySelector('#signBox').getBoundingClientRect(); return { x: (b.left - p.left) / p.width, y: (b.top - p.top) / p.height, w: b.width / p.width, h: b.height / p.height, cx: b.left + b.width / 2, cy: b.top + b.height / 2, r: b.right, b: b.bottom, pw: p.width }; });
  const near = (a, b, d = .01) => assert.ok(Math.abs(a - b) < d, `${a} zamiast ${b}`);
  // to samo miejsce liczy silnik: szerokość to 0,22 boku kwadratu o polu zdjęcia
  const b = await box();
  near(b.w, .22 * Math.sqrt(1.5) / 1.5, .003); near(b.x, .97 * (1 - b.w), .003); near(b.y, .97 * (1 - b.h), .003);
  await shot('znak');
  await tellsAll(page, '#many', ['sign', 'signTwo', 'signPower', 'signBack', 'signSpots', 'signWrong']);
  // przesuwanie, brzeg zdjęcia i zmiana wielkości za róg
  await page.mouse.move(b.cx, b.cy); await page.mouse.down(); await page.mouse.move(b.cx - 300, b.cy - 200, { steps: 4 }); await page.mouse.up(); await page.waitForTimeout(60);
  const c = await box(); near(c.cx, b.cx - 300, 2); near(c.cy, b.cy - 200, 2);
  await page.mouse.move(c.r, c.b); await page.mouse.down(); await page.mouse.move(c.r + 120, c.b + 20, { steps: 4 }); await page.mouse.up(); await page.waitForTimeout(60);
  const d = await box(); near(d.w * d.pw, c.w * c.pw + 120, 3); near(d.x, c.x, .004); near(d.y, c.y, .004);
  await page.mouse.move(d.cx, d.cy); await page.mouse.down(); await page.mouse.move(5000, 5000, { steps: 3 }); await page.mouse.up(); await page.waitForTimeout(60);
  assert.deepEqual(await at(() => [M.sign.x, M.sign.y]), [1, 1]);
  await page.keyboard.press('ArrowLeft'); near(await at(() => M.sign.x), .995, .0001);
  await page.click('[data-spot="0 0"]'); near((await box()).x, .03 * (1 - d.w), .004);
  await page.click('#manyReset'); assert.deepEqual(await at(() => [M.sign.x, M.sign.size]), [.97, .22]);
  await page.click('#manyGo'); await gone();
  assert.deepEqual(await at(() => [S.view, S.edits[0].sign.name, (S.edits[0].sign.x)]), ['one', '© Jan   Test, jasny', .97]);
  // cała sesja: jasne zdjęcie dostaje znak dzienny, a znaki są pamiętane
  await open(); await at(n => { for (const [k, v] of n) window.pngs[k] = v; }, Object.entries((await at(async () => { const c = document.createElement('canvas'); c.width = 40; c.height = 10; c.getContext('2d').fillRect(0, 0, 40, 10); const b = await bytesOf(c); return { '© Jan   Test, ciemny': b, '© Jan   Test, jasny': b, 'Inny': b }; }))));
  await page.click('[data-view=all]'); await page.click('[data-many=sign]'); await page.click('[data-scope=all]'); await ready();
  assert.deepEqual((await tiles()).map(t => t[1]), ['Ma już znak', 'Będzie znak nocny', 'Będzie znak nocny', 'Będzie znak dzienny', 'Będzie znak nocny', 'Będzie znak nocny', 'Będzie znak nocny']);
  // jeden wybór dla wszystkich, a na kafelku drugi znak dla jednego zdjęcia
  const names = () => at(() => M.list.filter(x => M.on.has(x.id)).map(x => signFor(x.id) === M.day ? 'd' : 'n').join(''));
  await page.click('[data-tone2=day]'); assert.equal(await names(), 'dddddd');
  await page.hover('.mt[data-id="1"]'); await page.click('[data-swap="1"]'); assert.deepEqual([await names(), await at(() => M.cur)], ['nddddd', 1]);
  await page.click('[data-tone2=""]'); assert.equal(await names(), 'nndnnn');
  await page.locator('.mt[data-id="4"] .pic').click(); await shot('znak-sesja');
  assert.ok((await page.locator('#signImg').getAttribute('src')).includes('/mview/1/4'));
  // usunięcie znaku z programu da się cofnąć i wraca na swoje miejsce
  await page.hover('[data-sign="© Jan   Test, ciemny"]'); await page.click('[data-unsign="© Jan   Test, ciemny"]');
  await page.waitForSelector('#signUndo');
  assert.equal(await at(() => M.day), null);
  await page.click('#signUndo'); await page.waitForFunction(() => M.day === '© Jan   Test, ciemny' && !M.wait);
  await page.click('[data-slot=night]'); await page.click('[data-sign=Inny]'); await ready();
  assert.equal(await at(() => M.night), 'Inny');
  // wczytane logo: przycięte do rysunku i w pustym miejscu
  await page.click('[data-empty=night]');
  const [pick] = await Promise.all([page.waitForEvent('filechooser'), page.click('#signLoad')]);
  await pick.setFiles({ name: 'Moje logo.svg', mimeType: 'image/svg+xml', buffer: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect x="20" y="40" width="60" height="20" fill="#fff"/></svg>') });
  await page.waitForFunction(() => M.night === 'Moje logo' && M.pics.has('Moje logo'));
  near(await at(() => { const p = M.pics.get('Moje logo'); return p.w / p.h; }), 3, .05);
  const [bad] = await Promise.all([page.waitForEvent('filechooser'), page.click('#signLoad')]);
  await bad.setFiles({ name: 'zly.png', mimeType: 'image/png', buffer: Buffer.from('abc') });
  await page.waitForFunction(() => document.querySelector('#manySaid').textContent.includes('nie da się otworzyć'));
  await ready(); await page.click('#manyGo'); await gone();
  assert.deepEqual(await at(() => [S.view, Object.keys(S.edits).length, S.edits[3].sign.name, S.edits[2].sign.name]), ['fix', 7, '© Jan   Test, ciemny', 'Moje logo']);
  // zdjęcia, które mają już znak, są odznaczone i pokazują ten znak
  await at(() => setEdits([[1, null], [2, null]])); await page.click('[data-view=all]'); await page.click('[data-many=sign]'); await page.click('[data-scope=all]'); await ready();
  assert.deepEqual(await at(() => [[...M.on].sort(), M.cur, document.querySelector('#manyGo').textContent]), [[1, 2], await at(() => [...M.on][0]), 'Zastosuj do 2 zdjęć']);
  assert.deepEqual((await tiles()).map(t => t[1] === 'Ma już znak').filter(Boolean).length, 5);
  // kafelki zmieniają obraz dopiero, gdy przeglądarka zgłosi, że je widać
  await page.waitForFunction(() => M.list.every(({ id }) => { const s = document.querySelector(`.mt[data-id="${id}"] img`).getAttribute('src'); return !s || s.includes('/mthumb/') === M.on.has(id); }));
  assert.match(await page.textContent('#manyHint'), /^Zaznaczone: 2 z 7\. Znak pojawi się tylko na nich/); await shot('znak-kolejne');
  await page.click('#manyCancel'); await gone();
  // pojedyncze zdjęcie ze znakiem można dalej zmieniać, a po przejściu na więcej zdjęć znów jest odznaczone
  await at(() => { S.edits[3].sign.x = .4; S.edits[3].sign.back = 'plate'; openMany('sign', 3); }); await ready(); assert.deepEqual(await at(() => [M.scope, [...M.on], M.sign.x, M.sign.back, M.tone]), ['one', [3], .4, 'plate', 'day']);
  await page.click('[data-scope=all]'); await ready(); assert.deepEqual(await at(() => [M.on.has(3), M.on.has(M.cur)]), [false, true]);
  // plik ze znakiem na stałe: po nadpisaniu dalej wiadomo, że go ma, a kolejny znak wymaga zaznaczenia
  await page.click('#manyCancel'); await gone(); assert.equal(await at(() => [0, 3].every(hasSign) && !hasSign(1)), true);
  await at(() => { S.cur = 3; S.view = 'one'; render(); }); await page.waitForSelector('#stage .tag.signed'); assert.equal((await text('#stage .tag.signed')), 'Ze znakiem');
  await at(() => { S.view = 'all'; render(); }); await page.waitForSelector('.card .tag.signed'); await shot('znak-kafelki');
  assert.equal(await at(() => document.querySelectorAll('#page .card .tag.signed').length), 5);
  await at(() => { S.shots[1].signed = true; openMany('sign'); }); await page.click('[data-scope=all]'); await ready();
  assert.deepEqual(await at(() => [[...M.on], document.querySelectorAll('.mt.signed').length, document.querySelector('.mt[data-id="1"] p span').textContent]), [[2], 6, 'Ma już znak']);
  await page.click('#manyCancel'); await gone(); await at(() => openMany('sign', 1)); await ready(); await signSwaps(page);
  await page.click('[data-scope=all]'); await ready(); await at(() => { S.shots[1].signed = false; });
  // „To zdjęcie” to ta wersja, którą widać, a nie najnowsza kopia; cała seria nadal bierze jedną wersję
  await page.click('#manyCancel'); await gone(); await at(() => openMany('sign', 6)); await ready();
  assert.deepEqual(await at(() => [M.scope, M.list.map(x => x.id), M.cur]), ['one', [6], 6]);
  await page.click('[data-scope=series]'); await ready(); assert.deepEqual(await at(() => M.list.map(x => x.id)), [7]);
  await page.click('[data-scope=all]'); await ready();
  // zdjęcie znaku z całej sesji
  await page.click('#manyAll');
  await page.click('#manyClear'); await page.waitForFunction(() => !Object.keys(S.edits).length);
  await page.keyboard.press('Escape'); await gone();
  assert.ok((await calls('approve')).length === 0);
  // „Wybrane”: widać każdy plik, także bez oznaczenia i kopie, a znak tylko na zdjęciach klikniętych w tym oknie
  await at(() => { S.marks['A5.JPG'] = 'drop'; S.shots[1].signed = true; S.shots.push({ ...S.shots[4], id: 8, name: 'dograne', jpg: { rel: 'dograne.jpg', size: 4e6 } }); S.info.push(S.info[4]); S.groups = [...S.groups, [8]]; S.series = sift(S.groups); render(); openMany('sign'); });
  await ready(); await shot('znak-wybrane');
  const picked = () => at(() => [...M.on].sort());
  assert.deepEqual([await text('[data-scope][aria-pressed=true]'), await at(() => M.list.map(x => S.shots[x.id].name)), await picked()], ['Wybrane', ['A0', 'A1', 'A2', 'A3', 'A4', 'A6', 'A6_korekta', 'dograne'], []]);
  assert.deepEqual([await page.locator('.mt .mark').count(), await page.locator('#signBox').isVisible(), await page.locator('#manyGo').isDisabled()], [0, false, true]);
  assert.match(await text('#manyHint'), /Kliknij zdjęcia.*Odrzuconych nie widać \(1\)/);
  // klik pokazuje i zaznacza, klik w inne zaznaczone tylko pokazuje, a drugi klik odznacza
  await page.locator('.mt[data-id="8"] .pic').click(); await page.locator('.mt[data-id="3"] .pic').click();
  assert.deepEqual([await picked(), await at(() => M.cur), await page.locator('.mt .mark').count(), await page.locator('#signBox').isVisible()], [[3, 8], 3, 2, true]);
  await page.locator('.mt[data-id="8"] .pic').click(); assert.deepEqual([await picked(), await at(() => M.cur)], [[3, 8], 8]);
  await page.locator('.mt[data-id="8"] .pic').click(); assert.deepEqual([await picked(), await page.locator('#signBox').isVisible()], [[3], false]);
  // „Zaznacz wszystkie” bierze też zdjęcie ze znakiem, ale znaku bez oryginału nie da się podmienić, więc drugiego nie będzie
  await page.click('#manyAll'); await ready(); assert.deepEqual(await picked(), [0, 1, 2, 3, 4, 6, 7, 8]);
  await page.waitForFunction(() => document.querySelector('.mt[data-id="1"] p span').textContent === 'Nie da się podmienić');
  assert.deepEqual([await text('#manyGo'), await page.locator('.mt[data-id="1"] .mark').count()], ['Zastosuj do 7 zdjęć', 0]);
  await page.click('#manyNone'); assert.deepEqual(await picked(), []);
  await page.click('[data-scope=all]'); await ready(); assert.ok(!(await picked()).includes(1) && (await picked()).includes(8));
  await page.click('[data-scope=picked]'); assert.deepEqual(await picked(), []);
  await page.click('#manyCancel'); await gone(); assert.equal(await at(() => Object.keys(S.edits).length), 0);
  // małe okno: główny przycisk i zdjęcie są widoczne
  await page.setViewportSize({ width: 1000, height: 640 });
  await at(() => openMany('sign')); await ready(); await shot('znak-male');
  for (const k of ['signPower', 'signSpots']) { await page.locator(`[data-about=${k}]`).scrollIntoViewIfNeeded(); await page.hover(`[data-about=${k}]`); await page.waitForFunction(() => { const r = $('about').getBoundingClientRect(); return r.width && r.bottom <= innerHeight; }); }
  assert.ok(await at(() => { const b = document.querySelector('#manyGo').getBoundingClientRect(), p = document.querySelector('#signPhoto').getBoundingClientRect(); return b.bottom <= innerHeight && b.top >= 0 && p.height > 150; }));
  assert.deepEqual(errors, []);
  await page.close();
}

(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: true }), only = process.argv.slice(2), all = { pending, match, crops, signs };
  try {
    const bad = await runParts(Object.entries(all).filter(([k]) => !only.length || only.includes(k)).map(([k, f]) => [k, () => f(browser)]));
    for (const b of bad) console.error(b.stack.split('\n').filter(l => !/^\s+[[-]|waiting|retrying/.test(l)).slice(0, 14).join('\n') + '\n');
    if (bad.length) process.exitCode = 1; else console.log('OK: poprawki do zatwierdzenia, wzór, kadrowanie wielu, znak wodny (atrapa)');
  } finally { await browser.close(); }
})().catch(err => { console.error(err); process.exitCode = 1; });

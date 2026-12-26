'use strict';
/**
 * Efekty i presety w Korekcie. Efekt to ziarno, ramka albo stara kartka z własnymi suwakami, a preset łączy styl
 * z efektami. Obraz liczy silnik, więc podgląd jest taki jak zapisany plik.
 */
/** Efekt: nazwa, opis, rodzaje, kolory, suwaki [klucz, nazwa], czy układ jest losowy, ustawienia na start i powiększenie na kafelku. */
const FX = {
  grain: { name: 'Ziarno', about: 'Jak na kliszy: najmocniejsze w średnich tonach, słabsze w bieli i czerni.', kinds: { fine: 'Drobne', classic: 'Klasyczne', coarse: 'Grube', colour: 'Kolorowe', emulsion: 'Popękana emulsja' }, sliders: [['amount', 'Ilość'], ['size', 'Wielkość']], start: { kind: 'classic', amount: .5, size: .4 }, zoom: 3.3 },
  paper: { name: 'Stara kartka', about: 'Odbitka, która przeleżała lata w szufladzie. Obejmuje też ramkę.', sliders: [['yellow', 'Pożółknięcie'], ['texture', 'Plamy i faktura'], ['wear', 'Zagięcia i przetarcia']], random: true, start: { yellow: .6, texture: .5, wear: .45 } },
  stain: { name: 'Brud i plamy', about: 'Zacieki po wodzie i drobne rdzawe plamki, jak piasek. Leżą też na ramce.', kinds: { mixed: 'Mieszane', water: 'Zacieki', rust: 'Piasek' }, sliders: [['amount', 'Ilość'], ['size', 'Wielkość'], ['power', 'Siła']], random: true, start: { kind: 'mixed', amount: .5, size: .5, power: .6 } },
  chips: { name: 'Wykruszone brzegi', about: 'Emulsja odpada od brzegów, a rogi ciemnieją. Każde zdjęcie dostaje inny kształt.', sliders: [['amount', 'Wykruszenie'], ['size', 'Jak głęboko'], ['dark', 'Ciemne brzegi']], random: true, start: { amount: .55, size: .4, dark: .5 } },
  frame: { name: 'Ramka', about: 'Dokładana na zewnątrz, więc nie zasłania zdjęcia. Plik robi się trochę większy.', kinds: { print: 'Odbitka', instant: 'Natychmiastowa', deckle: 'Ząbkowana', film: 'Klisza' }, colors: { white: 'Biała', cream: 'Kremowa', black: 'Czarna' }, sliders: [['width', 'Szerokość']], start: { kind: 'print', color: 'white', width: .45 } },
  leak: { name: 'Zacieki światła', about: 'Światło, które wpadło do aparatu. Każde zdjęcie dostaje własny układ.', kinds: { orange: 'Pomarańcz', red: 'Czerwień', gold: 'Złoto' }, sliders: [['amount', 'Siła'], ['size', 'Szerokość']], random: true, start: { kind: 'orange', amount: .6, size: .5 } },
  glow: { name: 'Poświata', about: 'Jasne miejsca lekko się rozlewają. Filmowa ma czerwoną obwódkę, miękka działa jak filtr mgiełkowy.', kinds: { film: 'Filmowa', soft: 'Miękka' }, sliders: [['amount', 'Siła'], ['size', 'Zasięg']], start: { kind: 'film', amount: .55, size: .4 } },
  dust: { name: 'Kurz i rysy', about: 'Pyłki, włoski i rysy ze skanowanego negatywu.', kinds: { dust: 'Kurz', scratch: 'Rysy', both: 'Oba' }, sliders: [['amount', 'Ilość'], ['size', 'Wielkość']], random: true, start: { kind: 'both', amount: .45, size: .5 }, zoom: 1.8 },
};
/** Gotowe presety: skrót, nazwa, opis, kolor i efekty, od ciepłych do czarno-białych. Światła zdjęcia żaden z nich nie zmienia. */
const PRESETS = Object.fromEntries(/** @type {[string, string, string, object, object][]} */ ([
  ['album', 'Album 1974', 'Rodzinna odbitka: bursztyn, delikatne ziarno i kremowa ramka.', { style: 'retro', power: .95 }, { grain: { amount: .42, size: .35 }, leak: { amount: .4 }, paper: { yellow: .3, texture: .3, wear: 0 }, frame: { color: 'cream', width: .4 } }],
  ['instant', 'Natychmiastówka', 'Miękko i pastelowo, z szerokim dołem na podpis.', { style: 'faded', power: .75, warm: .18 }, { glow: { kind: 'soft', amount: .4, size: .5 }, leak: { kind: 'gold', amount: .3, size: .6 }, grain: { kind: 'fine', amount: .3 }, frame: { kind: 'instant', width: .5 } }],
  ['slide', 'Slajd z wakacji', 'Mocne kolory, czerwona poświata i perforacja kliszy.', { style: 'bold', power: .7, warm: .14 }, { glow: { amount: .5, size: .35 }, grain: { kind: 'fine', amount: .35 }, dust: { kind: 'dust', amount: .15 }, frame: { kind: 'film', width: .4 } }],
  ['portrait', 'Jasny portret', 'Bez postarzania: równa skóra, lekka mgiełka i ledwie widoczne ziarno.', { style: 'portrait' }, { glow: { kind: 'soft', amount: .35, size: .6 }, grain: { kind: 'fine', amount: .18, size: .3 } }],
  ['drawer', 'Z szuflady prababci', 'Pożółkła odbitka z ząbkowanym brzegiem, zagięciem i kurzem.', { style: 'mono', contrast: -.2, vignette: .3 }, { grain: { amount: .35, size: .5 }, dust: { amount: .35 }, paper: { yellow: .8, texture: .7, wear: .65 }, frame: { kind: 'deckle', width: .45 } }],
  ['attic', 'Znalezione na strychu', 'Ciemna, mocna odbitka z popękaną emulsją i wykruszonymi brzegami.', { style: 'mono', contrast: .25, clarity: .35, vignette: .2 }, { grain: { kind: 'emulsion', amount: .5, size: .4 }, dust: { kind: 'dust', amount: .22 }, paper: { yellow: .28, texture: .25, wear: 0 }, chips: { amount: .65, size: .4, dark: .6 } }],
  ['report', 'Fotoreportaż', 'Czerń i biel z grubym ziarnem, jak z forsowanego filmu.', { style: 'mono', contrast: .3, vignette: .35 }, { grain: { kind: 'coarse', amount: .55, size: .3 } }],
]).map(([id, name, about, color, fx]) => [id, { name, about, color: { ...DULL, ...color }, effects: fx }]));
Object.assign(ICONS, { fx: 'M11 4l1.800 5.200L18 11l-5.200 1.800L11 18l-1.800-5.200L4 11l5.200-1.800zM18.500 16v4M16.500 18h4', layers: 'M12 4l8 4-8 4-8-4zM4 12l8 4 8-4M4 16l8 4 8-4' });
const SHELVES = { lut: ['LUT-y', 'color', 'Style kolorów'], fx: ['Efekty', 'fx', 'Ziarno, ramki, stara kartka i inne'], preset: ['Presety', 'layers', 'Gotowe połączenia stylu i efektów'] };
const WHAT = { lut: ['Styl', 'styl'], effect: ['Efekt', 'efekt'], preset: ['Preset', 'preset'], folder: ['Folder', 'folder'] };

const near = v => Math.round(v * 100) / 100;
const fxOf = e => Object.keys(e?.effects ?? {}).filter(k => k in FX);
/** Numer zdjęcia: zawsze ten sam dla tego samego pliku, więc układ zagięć i kurzu się nie zmienia. */
function seedOf(id) { let h = 0x811c9dc5; for (const c of key(id)) h = Math.imul(h ^ c.charCodeAt(0), 0x01000193) >>> 0; return h; }
/** Efekty wzoru albo presetu z własnym układem zdjęcia. Bez efektów nic, żeby nie rósł zapis. */
const fxFor = (id, effects) => { const all = fxOf({ effects }); return all.length ? { effects: { seed: seedOf(id), ...Object.fromEntries(all.map(k => [k, effects[k]])) } } : { effects: undefined }; };
/** Efekty z zapisu jako stan okna: każdy z pełnymi ustawieniami i włączony. */
const fxState = effects => Object.fromEntries(fxOf({ effects }).map(k => [k, { on: true, ...FX[k].start, ...effects[k] }]));
/** Czy wybrany efekt ma dokładnie takie ustawienia jak ten zapisany. */
function wears(k, e) { const is = { layout: 0, ...L.fx[k] }; return L.pick === k && !!is.on && Object.entries({ layout: 0, ...FX[k].start, ...e }).every(([n, v]) => is[n] === v); }
const active = () => Object.keys(FX).filter(k => L.fx[k]?.on);

/** Kolor i efekty takie, jakie widać. Siła presetu osłabia wszystko naraz oprócz ramki. */
const looked = () => lookOf(L);
function lookOf({ strength: k, c: color, fx: all, seed }) {
  const c = { ...color }, fx = {};
  if (k < 1) for (const n in DULL) if (n !== 'style' && (n !== 'power' || c.style) && (!(n in ONE) || n === 'share' && c.second && !c.mix)) c[n] = isShift(n) ? Math.round(c[n] * k) : near(c[n] * k);
  if (k > 0) for (const n of Object.keys(FX).filter(n => all[n]?.on)) {
    const { on: _, ...e } = all[n];
    if (k < 1 && n !== 'frame') for (const a of n === 'stain' ? ['power'] : ['amount', 'yellow', 'texture', 'wear', 'dark']) if (a in e) e[a] = near(e[a] * k);
    fx[n] = e;
  }
  return { color: c, effects: Object.keys(fx).length ? { seed, ...fx } : undefined };
}
/** Zmiana czegoś w środku presetu: jego siła wchodzi w ustawienia, żeby zdjęcie nie skoczyło. */
function bake() {
  if (L.strength === 1) return;
  const { color, effects } = looked(), off = Object.fromEntries(Object.entries(L.fx).filter(e => !e[1].on));
  L.c = color; L.fx = { ...off, ...fxState(effects) }; L.strength = 1;
}

/** Kolejność ułożona przez użytkownika. Nowy kafelek z programu staje za swoim sąsiadem, a wczytany na końcu. */
function ordered(all, saved) {
  if (!saved.length) return all;
  const out = saved.map(id => all.find(t => t.id === id)).filter(Boolean);
  all.forEach((t, i) => { if (!out.includes(t)) out.splice(t.own ? out.length : i ? out.indexOf(all[i - 1]) + 1 : 0, 0, t); });
  return out;
}
/** Kafelki tego, co jest wybrane po prawej, w kolejności użytkownika. „Bez stylu” zawsze jest pierwszy. */
function lookTiles() {
  const [first, ...rest] = rawTiles();
  return L.kind === 'lut' ? [first, ...ordered(rest, S.order.lut)] : ordered([first, ...rest], S.order[L.kind]);
}
function rawTiles() {
  if (L.kind === 'lut') return lutTiles();
  if (L.kind === 'fx') {
    const color = looked().color, tile = (k, e) => { const { on: _, ...s } = { ...FX[k].start, ...e }; return { color, effects: { seed: L.seed, [k]: s }, zoom: FX[k].zoom ?? 1 }; };
    return [...Object.keys(FX).map(k => ({ id: 'fx:' + k, data: 'fx', name: FX[k].name, on: L.pick === k && !!L.fx[k]?.on, tick: k, tile: tile(k, L.fx[k]) })),
      ...L.own.effects.map(({ name, effects }) => { const [k] = fxOf({ effects }); return { id: 'own-fx:' + name, data: 'fx', name, on: wears(k, effects[k]), own: ['effect', name], tile: tile(k, effects[k]) }; })];
  }
  return [...Object.entries(PRESETS).map(([k, p]) => ({ id: 'preset:' + k, data: 'preset', name: p.name, on: L.preset === 'preset:' + k, tile: { color: p.color, effects: { seed: L.seed, ...p.effects }, zoom: 1 } })),
    ...L.own.presets.map(({ name, color, effects }) => ({ id: 'own-preset:' + name, data: 'preset', name, on: L.preset === 'own-preset:' + name, own: ['preset', name], tile: { color, effects: { ...effects, seed: L.seed }, preset: name, zoom: 1 } }))];
}
function drawTiles() {
  const all = lookTiles(), strip = $('lookTiles');
  drawView();
  strip.style.setProperty('--q', photoAspect(L.id).toFixed(4));
  put(strip, stripHtml(all));
  const n = active().length;
  put($('lookKinds'), `<button id="lookLoad" title="Wczytaj pliki .cube, .psfx albo .pspreset">${icon('plus')}<span>Wczytaj</span></button>` + Object.entries(SHELVES).map(([k, [t, i, tip]]) => `<button data-kind="${k}" title="${tip}">${icon(i)}<span>${t}</span>${k === 'lut' && L.c.style ? `<i title="${L.c.second ? 'Włączone są dwa LUT-y' : 'Styl jest włączony'}">${L.c.second ? 2 : 1}</i>` : k === 'fx' && n ? `<i title="Włączone efekty: ${n}">${n}</i>` : ''}</button>`).join(''));
  for (const b of $('lookKinds').querySelectorAll('[data-kind]')) b.setAttribute('aria-pressed', b.dataset.kind === L.kind);
  const by = new Map(all.map(t => [t.id, t]));
  for (const el of strip.querySelectorAll('.cell')) {
    const t = by.get(el.dataset.cell);
    el.firstElementChild.setAttribute('aria-pressed', t.on);
    el.dataset.nth = t.nth ?? '';
    if (t.tick) el.querySelector('.tick').setAttribute('aria-checked', lit(t));
  }
  // nowe kafelki dostają obrazek dopiero z następnym arkuszem
  for (const s of strip.querySelectorAll('[data-at]')) { const p = L.tiles.get(s.dataset.at); s.style.background = p ? shotOf(p) : ''; }
}

const fxSlider = (id, name, tip = '') => `<div class="slide" title="${tip}${tip && '. '}Dwa kliknięcia wracają do początku."><label for="${id}"><span>${name}</span><b id="${id}-text"></b></label><input id="${id}" class="zero" type="range" min="0" max="1" step="0.01"></div>`;
const fxChoice = (data, all, label) => `<div class="modes fit" role="group" aria-label="${label}">${Object.entries(all).map(([k, t]) => `<button class="h" data-${data}="${k}">${t}</button>`).join('')}</div>`;
/** Prawa strona dla efektu albo presetu. Najpierw stały układ, potem wartości, żeby suwak nie znikał spod kursora. */
function drawPanel() {
  const box = $('lookPanel'), lut = L.kind === 'lut';
  box.hidden = lut; $('colorLut').hidden = !lut;
  $('lightAuto').hidden = L.tab === 'color' && !lut;
  $('lightZero').title = L.tab === 'color' ? 'Usuń styl, wszystkie efekty i ustawienia koloru' : '';
  if (lut) return;
  const fx = L.kind === 'fx' && L.pick && FX[L.pick], e = L.fx[L.pick], set = (id, v) => { $(id).value = v; $(id + '-text').textContent = Math.round(v * 100) + '%'; };
  if (L.kind === 'fx') {
    $('colorPick').textContent = fx ? fx.name : 'Efekty';
    $('colorAbout').textContent = L.said || (fx ? fx.about : 'Kliknij efekt, żeby go włączyć i ustawić, a drugi raz, żeby go wyłączyć. Można łączyć kilka, a wyłączony pamięta swoje ustawienia.');
    if (!fx) return put(box, '');
    put(box, `<label class="fxOn"><span>Włączony</span><input id="fxOn" type="checkbox"></label><div id="fxAll">${fx.kinds ? fxChoice('fxkind', fx.kinds, 'Rodzaj') : ''}${fx.colors ? fxChoice('fxcolor', fx.colors, 'Kolor ramki') : ''}${fx.sliders.map(([k, t]) => fxSlider('fx-' + k, t)).join('')}<div class="${fx.random ? 'twin' : 'only'}">${fx.random ? '<button id="fxRandom" class="soft" title="Wylosuj inny układ. Każde zdjęcie i tak ma własny.">Inny układ</button>' : ''}<button id="fxSave" class="soft" title="Zapisz te ustawienia do pliku .psfx i dodaj do swoich efektów">Zapisz efekt</button></div></div>`);
    $('fxOn').checked = e.on; $('fxAll').inert = !e.on;
    for (const [k] of fx.sliders) set('fx-' + k, e[k]);
    for (const b of box.querySelectorAll('[data-fxkind]')) b.setAttribute('aria-pressed', b.dataset.fxkind === e.kind);
    for (const b of box.querySelectorAll('[data-fxcolor]')) { b.setAttribute('aria-pressed', b.dataset.fxcolor === e.color); b.parentElement.hidden = e.kind === 'film'; }
    return;
  }
  const p = presetOf(L.preset);
  $('colorPick').textContent = p ? p.name : 'Presety';
  $('colorAbout').textContent = L.said || (p ? p.about ?? 'Twój preset.' : 'Gotowe połączenia stylu i efektów. Kliknij jeden, a potem zmień w nim, co chcesz.');
  const any = L.c.style || active().length;
  put(box, `${p ? fxSlider('preset-strength', 'Siła presetu', 'Osłabia styl i efekty naraz, a ramka zostaje') : ''}${any ? `<p class="dim">Z czego się składa. Kliknij, żeby zmienić:</p><div class="partsOf">${L.c.style ? `<button data-go="lut">LUT: ${esc(lookNames(L.c))}</button>` : ''}${active().map(k => `<button data-go="${k}" title="${FX[k].kinds?.[L.fx[k].kind] ?? FX[k].name}">${FX[k].name}</button>`).join('')}</div>` : ''}
    <div class="only"><button id="presetSave" class="soft" title="Zapisz obecny styl i efekty do pliku .pspreset i dodaj do swoich presetów"${any || !dull(L.c) ? '' : ' disabled'}>Zapisz preset</button></div>`);
  if (p) set('preset-strength', L.strength);
}
/** Preset z paska: gotowy albo własny. */
const presetOf = id => !id ? null : id.startsWith('preset:') ? PRESETS[id.slice(7)] : L.own.presets.find(p => 'own-preset:' + p.name === id);

/** Pokazuje to, co zmienił klik, razem z miniaturami, które od tego zależą. */
function relook(said = '') { L.hues++; L.said = said; drawLight(); previewLight(); drawSheet(); }
function pickKind(kind) { showKind(kind); L.said = ''; L.gone && hideGone(); drawLight(); drawSheet(); showPicked(); }
/** Następne zdjęcie otworzy się na tej samej półce. */
function showKind(kind) { L.kind = kind; if (S.shelf !== kind) { S.shelf = kind; remember(); } }
/** Klik włącza efekt albo pokazuje suwaki włączonego, a klik w podświetlony go wyłącza. */
function pickFx(id) {
  bake();
  if (id.startsWith('own-fx:')) {
    const own = L.own.effects.find(e => 'own-fx:' + e.name === id), [k] = fxOf(own);
    if (wears(k, own.effects[k])) return tickFx(k, false);
    L.pick = k; L.fx[k] = { on: true, ...FX[k].start, ...own.effects[k] };
  } else if (L.pick === id.slice(3) && L.fx[L.pick]?.on) return tickFx(L.pick, false);
  else { L.pick = id.slice(3); L.fx[L.pick] = { ...FX[L.pick].start, ...L.fx[L.pick], on: true }; }
  relook();
}
function tickFx(k, on = !L.fx[k]?.on) {
  bake();
  L.fx[k] = { ...FX[k].start, ...L.fx[k], on };
  if (on || !L.pick) L.pick = k;
  relook();
}
function changeFx(change) { bake(); Object.assign(L.fx[L.pick], change); L.said = ''; drawLight(); previewLight(); }
/** Klik w podświetlony preset go zdejmuje i wraca to, co było przed nim. */
async function pickPreset(id) {
  const mine = L;
  if (L.preset === id) {
    Object.assign(L, { c: { ...DULL }, fx: {} }, structuredClone(L.under), { preset: null, under: null, strength: 1, pick: null, why: 'Bez presetu' });
    return relook();
  }
  let p = presetOf(id);
  if (!p) return;
  if (id.startsWith('own-preset:')) {
    // styl zapisany w presecie trafia przy tym do wczytanych LUT-ów
    L.wait = true;
    try { p = await invoke('preset_use', { name: p.name }); } catch (e) { if (L === mine) { L.wait = false; L.said = String(e); drawLight(); } return; }
    if (L !== mine) return;
    L.wait = false;
  }
  bake();
  Object.assign(L, { under: L.preset ? L.under : structuredClone({ c: L.c, fx: L.fx }), preset: id, strength: 1, arm: '', c: { ...DULL, ...p.color }, fx: fxState(p.effects), pick: null });
  relook();
}
/** Wczytuje pliki użytkownika i od razu używa ostatniego. */
async function loadLook() {
  const mine = L;
  L.wait = true; drawLight();
  try {
    const r = await invoke('look_load');
    if (L !== mine) return;
    L.wait = false;
    const said = r.errors.join(' ');
    if (r.effects.length || r.presets.length) await readOwn(mine);
    if (L !== mine) return;
    if (r.presets.length) { showKind('preset'); await pickPreset('own-preset:' + r.presets.at(-1)); }
    else if (r.effects.length) { showKind('fx'); pickFx('own-fx:' + r.effects.at(-1)); }
    else if (r.styles.length) { showKind('lut'); bake(); L.c = { ...L.c, ...(lutSlot() ? withSecond(r.styles.at(-1)) : { style: r.styles.at(-1), power: 1 }) }; relook(); }
    if (L === mine) { L.said ||= said; drawLight(); showPicked(); }
  } catch (e) { if (L !== mine) return; L.wait = false; L.said = String(e); drawLight(); }
}
/** Własne efekty i presety z danych programu. */
async function readOwn(mine = L) {
  try {
    const r = await invoke('preset_list');
    if (L === mine) L.own = { effects: r.effects.filter(e => fxOf(e).length), presets: r.presets };
  } catch (e) { report('lista presetów: ' + e); }
}
/** `kind`: „effect” zapisuje sam wybrany efekt, a „preset” styl i wszystkie włączone. */
async function saveLook(kind) {
  const mine = L, { color, effects } = looked(), one = kind === 'effect', { on: _, ...e } = L.fx[L.pick] ?? {};
  const name = one ? 'Moje: ' + FX[L.pick].name.toLowerCase() : presetOf(L.preset) ? presetOf(L.preset).name + ' (mój)' : 'Mój preset';
  L.wait = true;
  try {
    const got = await invoke('preset_save', { kind, name: name.replace(': ', ' '), color: one ? { ...DULL } : color, effects: one ? { seed: 0, [L.pick]: e } : effects ?? { seed: 0 } });
    if (L !== mine) return;
    L.wait = false;
    if (got == null) return drawLight();
    await readOwn(mine);
    if (L !== mine) return;
    if (!one) { bake(); if (!L.preset) L.under = null; L.preset = 'own-preset:' + got; }
    relook(`Zapisano ${WHAT[kind][1]} „${got}”. Jest ${S.grouped ? 'w „Bez folderu”' : 'na końcu paska'}, a plik możesz komuś wysłać.`);
  } catch (e) { if (L !== mine) return; report('zapis presetu: ' + e); L.wait = false; L.said = String(e); drawLight(); }
}
/** Kliknięcia w pasku i w panelu efektów. Zwraca prawdę, gdy to było coś stąd. */
function clickLook(b) {
  const d = b.dataset;
  if (clickStrip(b)) return true;
  if (d.kind) pickKind(d.kind);
  else if (d.fx) pickFx(d.fx);
  else if (d.tick) tickFx(d.tick);
  else if (d.preset) pickPreset(d.preset);
  else if (d.go) { bake(); showKind(d.go === 'lut' ? 'lut' : 'fx'); if (d.go !== 'lut') L.pick = d.go; L.said = ''; drawLight(); drawSheet(); showPicked(); }
  else if (d.fxkind) { changeFx({ kind: d.fxkind }); drawSheet(); }
  else if (d.fxcolor) { changeFx({ color: d.fxcolor }); drawSheet(); }
  else if (b.id === 'fxRandom') { changeFx({ layout: (L.fx[L.pick].layout ?? 0) + 1 }); drawSheet(); }
  else if (b.id === 'fxSave') saveLook('effect');
  else if (b.id === 'presetSave') saveLook('preset');
  else if (b.id === 'lookLoad') loadLook();
  else return false;
  return true;
}


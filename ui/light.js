'use strict';
/** Korekta JPG: światło i kolor w jednym oknie. „Zapisz” zapamiętuje poprawkę przy zdjęciu, a plik zostaje bez zmian. Obraz liczy silnik, więc podgląd jest taki jak zapisany plik. */
/** Co zrobić ze światłami i cieniami przy zmianie ekspozycji: [nazwa, opis]. */
const TONES = {
  highlights: { plain: ['Zwykłe', 'Zmieniają się razem z ekspozycją'], keep: ['Zostaw', 'Jasne miejsca zostają takie, jak były'], auto: ['Auto', 'Program chroni jasne miejsca przed przepaleniem'], own: ['Ręcznie', 'Pokaż suwak'] },
  shadows: { plain: ['Zwykłe', 'Zmieniają się razem z ekspozycją'], keep: ['Zostaw', 'Ciemne miejsca zostają takie, jak były'], auto: ['Auto', 'Program wydobywa szczegóły z ciemnych miejsc'], own: ['Ręcznie', 'Pokaż suwak'] },
};
const FLAT = { exposure: 0, highlights: 0, shadows: 0 };
/** Kolor bez zmian. */
const DULL = { style: '', power: 1, second: '', mix: false, share: 1, more: [], warm: 0, tint: 0, red: 0, blue: 0, contrast: 0, saturation: 0, clarity: 0, vignette: 0 };
/** Style od ciepłych, przez neutralne i chłodne, do czarno-białego, żeby podobne były obok siebie. */
const LOOKS = {
  '': ['Bez stylu', 'Kolory tak, jak zapisał je aparat.'],
  warm: ['Ciepły', 'Złote światło. Dobry na wieczór i wnętrza.'],
  retro: ['Retro', 'Bursztynowe światła, brązowe cienie i oliwkowa zieleń.'],
  film: ['Klisza', 'Lekko przygaszone barwy i cieplejsze światła, jak na odbitce.'],
  negative: ['Negatyw 90', 'Szmaragdowa zieleń, twardy kontrast i neutralne szarości, jak z amatorskiej kliszy.'],
  portrait: ['Portret', 'Jaśniejsza, równa skóra i spokojniejsze tło.'],
  bold: ['Wyrazisty', 'Mocniejszy kontrast i pełniejsze kolory.'],
  forest: ['Las', 'Głęboka, nasycona zieleń i ciemne tło. Dobry na liście i kwiaty.'],
  meadow: ['Łąka', 'Jasna, soczysta zieleń, miękkie cienie i ciepłe światło.'],
  golden: ['Złota godzina', 'Gęsty bursztyn i ciepłe cienie. Dobry na zachód słońca i jesień.'],
  rust: ['Rdza i stal', 'Chłodne, stalowe cienie, a z kolorów najmocniejszy pomarańcz.'],
  noon: ['Południe', 'Twarde słońce, kremowe światła i ziemiste cienie.'],
  cool: ['Chłodny', 'Czyste, chłodne światło. Dobry na zimę i miasto.'],
  faded: ['Wyblakły', 'Jasne cienie i delikatne kolory.'],
  mono: ['Czarno-biały', 'Bez koloru, z jasną skórą i wyraźnym światłem.'],
  plain: ['Monochrom', 'Czysta szarość bez dodatków, dobra do dalszej obróbki.'],
  silver: ['Srebrny', 'Głęboka czerń, twardy środek i miękkie światła, jak z drobnoziarnistej kliszy.'],
  'raw:asphalt': ['Asfalt', 'Do RAW-ów: chłodne cienie, mocny kontrast, a z kolorów zostaje pomarańcz.'],
  'raw:plaster': ['Tynk', 'Do RAW-ów: twarde słońce, ciepłe światła i pełne kolory ulicy.'],
  'raw:dew': ['Rosa', 'Do RAW-ów: czyste, świeże kolory i naturalna zieleń. Dobry na krajobraz i wyjazdy.'],
  'raw:trail': ['Szlak', 'Do RAW-ów: spokojna, oliwkowa zieleń i ciepła skóra. Dobry na ludzi w lesie i w górach.'],
  'raw:honey': ['Miód', 'Do RAW-ów: ciepłe światło i miękkie cienie. Dobry na ludzi i zachód słońca.'],
  'raw:keepsake': ['Pamiątka', 'Do RAW-ów: jaśniejsza czerń, kremowe światła i przygaszone kolory, jak na dawnej odbitce.'],
  'raw:graphite': ['Grafit', 'Do RAW-ów: czarno-biały, z jasną skórą i głęboką czernią.'],
};
/** Suwaki koloru: [nazwa, podpowiedź, czy pod „Więcej”]. */
const HUES = {
  power: ['Siła stylu', 'Jak mocno widać wybrany styl'], share: ['Udział drugiego LUT-u', 'Ile widać drugiego LUT-u w mieszance'], warm: ['Ciepło', 'W lewo chłodniej, w prawo cieplej'], tint: ['Odcień', 'W lewo bardziej zielono, w prawo bardziej różowo'],
  red: ['Czerwony (R)', 'Przesunięcie balansu bieli jak w Fuji: w prawo czerwony, w lewo cyjan'], blue: ['Niebieski (B)', 'Przesunięcie balansu bieli jak w Fuji: w prawo niebieski, w lewo żółty'],
  contrast: ['Kontrast', 'Różnica między jasnymi i ciemnymi miejscami'], saturation: ['Nasycenie', 'Mocne kolory zmieniają się słabiej'],
  clarity: ['Klarowność', 'W prawo wyraźniejsze szczegóły, w lewo miękkie zdjęcie', true], vignette: ['Winieta', 'W prawo ciemniejsze rogi, w lewo jaśniejsze', true],
};
Object.assign(ICONS, { wand: 'M5 19 15 9M13 7.500l3.500 3.500M18.500 3.500v4M16.500 5.500h4M19.500 14v3M18 15.500h3M9 4v3M7.500 5.500h3', eye: 'M3 12s3.300-6 9-6 9 6 9 6-3.300 6-9 6-9-6-9-6zM12 9.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z', mark: 'M7 4.500h10v15l-5-4-5 4z', over: 'M12 4v9.500M8 9.500l4 4 4-4M5 16v3.500h14V16', chevron: 'M6 9.500l6 6 6-6', plus: 'M12 5v14M5 12h14' });
let L = null;
for (const [id, i] of [['lightAuto', 'wand'], ['lightKeep', 'mark'], ['lightOver', 'over']]) $(id).insertAdjacentHTML('afterbegin', icon(i));

const sign = v => v > 0 ? '+' : v < 0 ? '−' : '';
const percent = v => sign(v) + Math.round(Math.abs(v) * 100);
/** Czerwień i błękit mają kroki od −9 do 9, tak jak w aparacie. */
const isShift = k => k === 'red' || k === 'blue';
/** Suwaki od zera do 100%. */
const isPart = k => k === 'power' || k === 'share';
const hueText = (k, v) => isPart(k) ? Math.round(v * 100) + '%' : isShift(k) ? sign(v) + Math.abs(v) : percent(v);
const lookName = id => LOOKS[id]?.[0] ?? id.slice(4);
/** Styl z siłą zero i zerowe suwaki to zdjęcie bez zmian. */
const dull = c => !styled(c) && Object.keys(DULL).every(k => k === 'style' || k === 'power' || k in ONE || !c[k]);
const untouched = () => { const { color, effects } = looked(); return !L.raw && Object.values(L.v).every(v => !v) && dull(color) && !effects; };
/** Znak wodny zdjęcia. Tu się go nie zmienia, ale podgląd ma wyglądać jak zapisany plik. */
const signNow = () => L.base?.sign ?? null;
const tones = () => Object.fromEntries(Object.keys(TONES).map(k => [k, L.tones[k] === 'own' ? { own: L.hand[k] } : L.tones[k]]));
const allNow = () => JSON.stringify([L.v, looked(), L.raw]);
/** Poprawka z tym, co jest teraz w oknie. Kadr i znak wodny zdjęcia zostają. */
function lightEdit() {
  const { effects: _, raw: _r, ...old } = L.base ?? {}, now = looked(), same = allNow() === L.start;
  return { ...old, light: { ...L.v }, color: now.color, ...(now.effects && { effects: now.effects }), ...(L.raw && { raw: { ...L.raw } }), auto_look: same ? !!old.auto_look : false };
}
function drawLight() {
  $('light-exposure').value = L.ev;
  $('light-exposure-text').textContent = `${sign(L.ev)}${Math.abs(L.ev).toFixed(2).replace('.', ',')} EV`;
  for (const b of $('lightTabs').children) { b.setAttribute('aria-pressed', b.dataset.tab === L.tab); b.title = `Klawisz ${hint(b.dataset.tab)}`; }
  for (const e of document.querySelectorAll('#light [data-part]')) e.hidden = e.dataset.part !== L.tab;
  $('looks').hidden = L.tab !== 'color';
  drawColor();
  for (const k in TONES) {
    put(document.querySelector(`[data-tone=${k}]`), Object.entries(TONES[k]).map(([m, [name, tip]]) => `<button class="h" data-mode="${m}" aria-pressed="${L.tones[k] === m}" title="${tip}">${name}</button>`).join(''));
    $('light-' + k).value = L.hand[k];
    $('light-' + k + '-text').textContent = percent(L.hand[k]);
    $('light-' + k).closest('.slide').hidden = L.tones[k] !== 'own';
  }
  // przy powiększeniu oryginał pokazuje sam wycinek
  $('lightPhoto').src = L.hold && !L.zoom || !L.src ? L.original : L.src;
  $('lightTag').hidden = !L.hold;
  $('lightSaid').textContent = L.said || (L.raw && L.pair ? 'Suwaki zmieniają teraz RAW, po prawej stronie granicy.' : '');
  const m = patternOf(), mine = m && key(L.id) === m.key;
  // kopia bez zmian byłaby drugim takim samym plikiem
  const edit = lightEdit(), same = !!L.recipe && sameEdit(edit, L.recipe.edit);
  $('lightCopy').disabled = $('lightOver').disabled = L.wait || same || emptyEdit(edit);
  drawWeb();
  // zdjęcie z poprawką można też przywrócić do stanu z pliku
  $('lightKeep').disabled = L.wait || (L.recipe ? same && !S.edits[L.id] : untouched() && !hasLook(S.edits[L.id]));
  drawZero();
  $('lightPattern').textContent = mine ? 'Popraw wzór' : 'Ustaw jako wzór';
  $('lightMatch').hidden = !m || mine;
  $('lightMatch').parentNode.style.gridTemplateColumns = $('lightMatch').hidden ? '1fr' : '';
  $('lightMatch').textContent = L.back ? 'Cofnij dopasowanie' : 'Dopasuj do wzoru';
  $('lightMatch').title = m ? (L.back ? 'Wróć do ustawień sprzed dopasowania' : `Niech wygląda podobnie do ${m.name}`) : '';
  drawPast();
  drawZoom();
  drawRaw();
}

function drawColor() {
  $('colorPick').textContent = lookNames(L.c);
  // komunikat zastępuje opis stylu, żeby suwaki nie skakały
  $('colorAbout').textContent = L.said || (L.raw && !L.arm && !lutsOf(L.c).length ? rawAbout() : lutAbout());
  $('colorAbout').classList.toggle('dim', !L.said);
  for (const k in HUES) {
    $('color-' + k).value = L.c[k];
    $('color-' + k + '-text').textContent = hueText(k, L.c[k]);
  }
  $('color-power').disabled = !L.c.style;
  drawLuts();
  put($('colorMore'), (S.more ? 'Mniej' : 'Więcej') + icon('chevron'));
  $('colorMore').setAttribute('aria-expanded', S.more);
  $('colorRest').hidden = !S.more;
  drawTiles();
  drawPanel();
}
/** Tyle stylów mieści jeden arkusz miniatur. Przy dużej kolekcji następne dochodzą po chwili. */
const SHEET = 24;
/** Miniatury stylów, efektów albo presetów na tym zdjęciu, z obecnym światłem. */
async function drawSheet() {
  const mine = L, light = { ...L.v }, { raw } = L, seq = ++L.sheets, now = t => JSON.stringify([light, raw, t.tile]);
  try {
    if (L.kind === 'lut') {
      const styles = await invoke('color_styles');
      if (L !== mine || seq !== L.sheets) return;
      L.looks = styles;
    }
    drawLight();
    // miniatury z tym samym światłem są nadal dobre
    const need = [...lookTiles(), ...layerTiles()].filter(t => L.tiles.get(t.id)?.now !== now(t));
    for (let at = 0; at < need.length; at += SHEET) {
      const part = need.slice(at, at + SHEET), b = await (part[0].tile ? invoke('look_sheet', { turn: S.turn, id: mine.id, raw, light, tiles: part.map(t => ({ preset: null, ...t.tile })) }) : invoke('color_sheet', { turn: S.turn, id: mine.id, raw, light, styles: part.map(t => t.id) }));
      if (L !== mine || seq !== L.sheets) return;
      const src = URL.createObjectURL(new Blob([b], { type: 'image/jpeg' })), img = new Image();
      img.src = src; await img.decode().catch(() => {});
      if (L !== mine || seq !== L.sheets) return URL.revokeObjectURL(src);
      const old = new Set([...L.tiles.values()].map(t => t.src));
      part.forEach((t, i) => L.tiles.set(t.id, { src, i, n: part.length, now: now(t) }));
      drawLight();
      for (const t of L.tiles.values()) old.delete(t.src);
      old.forEach(u => URL.revokeObjectURL(u));
    }
  } catch (e) {
    // bez miniatur style nadal działają
    report('miniatury stylów: ' + e);
  }
}
/** Zmienia kolor i od razu pokazuje go na zdjęciu. */
function tint(change, said = '') {
  bake();
  Object.assign(L.c, change);
  L.said = said;
  drawLight();
  previewLight();
}
async function planColor() {
  const mine = L, seq = ++L.hues;
  L.said = 'Sprawdzam kolory…'; drawLight();
  try {
    const { warm, tint: hue, contrast } = await invoke('color_plan', { turn: S.turn, id: L.id, raw: L.raw, light: { ...L.v } });
    if (L !== mine || seq !== L.hues) return;
    const now = [warm && (warm > 0 ? 'cieplejsze' : 'chłodniejsze'), hue && (hue > 0 ? 'mniej zielone' : 'mniej różowe'), contrast && 'bardziej kontrastowe'].filter(Boolean);
    L.why = 'Auto: kolory';
    tint({ warm, tint: hue, contrast }, now.length ? `Zdjęcie będzie ${now.join(', ').replace(/, ([^,]*)$/, ' i $1')}.` : 'Kolory i kontrast wyglądają dobrze.');
  } catch (e) {
    if (L !== mine || seq !== L.hues) return;
    report('dobór koloru: ' + e);
    L.said = 'Nie udało się dobrać ustawień. ' + e;
    drawLight();
  }
}
/** Usuwa z programu styl, efekt albo preset użytkownika. */
async function forgetOwn(what, name) {
  const mine = L;
  // do odpowiedzi nic więcej nie da się kliknąć, więc „Cofnij” zawsze dotyczy tego stylu, którego nazwę widać
  L.wait = true;
  try {
    await (what === 'lut' ? invoke('lut_remove', { style: name }) : what === 'card' ? invoke('card_remove', { id: +name }) : invoke('preset_remove', { kind: what, name }));
    if (L !== mine) return;
    L.wait = false;
    L.tiles.delete({ lut: '', effect: 'own-fx:', preset: 'own-preset:', card: 'card:' }[what] + name);
    const card = what === 'card' && L.card.on && L.card.own === +name ? L.card : null, label = what === 'card' ? L.own.cards.find(x => x.id === +name)?.name : what === 'lut' ? lookName(name) : name;
    const was = { ...L.c };
    const now = { ...was };
    if (what === 'lut') Object.assign(now, withLuts(lutsOf(was).filter(l => l.style !== name), was.mix));
    L.gone = { what, name, label, was, now, card, on: lutStep(was, now) !== null };
    keepGone();
    if (what !== 'lut') await readOwn(mine);
    if (L !== mine) return;
    // preset zniknął z paska, ale zdjęcie zostaje takie, jakie jest
    if (L.preset === 'own-preset:' + name) L.preset = null;
    if (L.gone.on) { L.arm = ''; tint(now); }
    if (card) pickBack('');
    drawGone();
    drawSheet();
  } catch (e) { report('usunięcie stylu: ' + e); if (L === mine) { L.wait = false; L.said = String(e); drawLight(); } }
}
/** Krótka informacja u góry zdjęcia, z której można cofnąć usunięcie stylu. */
function drawGone() {
  const box = $('lutGone').firstElementChild;
  box.hidden = !L?.gone;
  if (L?.gone) box.firstElementChild.textContent = `${WHAT[L.gone.what][0]} „${L.gone.label ?? L.gone.name}” ${{ folder: 'jest usunięty, a kafelki zostały', kept: 'ma nowe ustawienia' }[L.gone.what] ?? 'jest w Koszu'}`;
}
/** Napis znika sam po kilku sekundach. */
function keepGone() {
  const mine = L;
  clearTimeout(L.fade);
  L.fade = setTimeout(() => { if (L === mine) hideGone(); }, 8000);
}
function hideGone() { clearTimeout(L.fade); L.gone = null; drawGone(); }
async function undoLut() {
  const mine = L, { what, name, on, was, now, card } = L.gone;
  if (what === 'folder') { const { kind, was } = L.gone; S.folders = { ...S.folders, [kind]: { ...S.folders[kind], list: was } }; remember(); hideGone(); return drawLight(); }
  if (what === 'kept') return unkeepPreset();
  clearTimeout(L.fade);
  L.wait = true;
  try {
    const style = await (what === 'lut' ? invoke('lut_undo', { style: name }) : what === 'card' ? invoke('card_undo') : invoke('preset_undo', { kind: what, name }));
    if (what !== 'lut') await readOwn(mine);
    if (L !== mine) return;
    L.wait = false;
    hideGone();
    // jeśli w międzyczasie wybrano inny styl, zostaje ten nowy
    if (card && !L.card.on) { L.card = card; relook(); }
    if (on && !lutStep(L.c, now)) { tint(withLuts(lutsOf(was).map(l => ({ ...l, style: l.style === name ? style : l.style })), was.mix)); }
    drawSheet();
  } catch (e) { report('cofnięcie usunięcia stylu: ' + e); if (L === mine) { L.wait = false; L.said = String(e); keepGone(); drawLight(); } }
}
function showTab(tab) {
  if (L.tab === tab) return;
  keepStrip();
  L.tab = tab; L.said = '';
  drawLight();
  if (tab === 'color') { drawSheet(); openStrip(); }
}

/** Po każdej zmianie. Przy powiększeniu najpierw liczy się wycinek, a cały podgląd dopiero po chwili. */
function previewLight() {
  track();
  if (!L.zoom) return viewAll();
  const mine = L;
  clearTimeout(mine.fine);
  viewPart();
  clearTimeout(mine.full);
  mine.full = setTimeout(() => { if (L === mine) viewAll(); }, 500);
}
/** Zawsze liczy się najwyżej jeden podgląd, a po nim od razu ostatnie ustawienie. W ruchu suwaka mniejszy, żeby nadążał, a po chwili pełny. */
async function viewAll() {
  const mine = L;
  clearTimeout(mine.full);
  if (mine.busy) { mine.again = true; return; }
  mine.busy = true;
  do {
    try {
      mine.again = false;
      const quick = !!mine.quick; mine.quick = false;
      const flat = untouched() && !signNow(), { color, effects } = looked();
      const b = flat ? null : await invoke('light_view', { turn: S.turn, id: mine.id, raw: mine.raw, light: { ...mine.v }, color, effects: effects ?? null, sign: signNow(), quick });
      if (L !== mine) return;
      if (quick && !mine.again) mine.full = setTimeout(() => { if (L === mine) viewAll(); }, 150);
      const old = mine.src;
      mine.src = b && URL.createObjectURL(new Blob([b], { type: 'image/jpeg' }));
      // najpierw dekodujemy, żeby obraz nie mrugał przy przesuwaniu
      if (mine.src) { const i = new Image(); i.src = mine.src; await i.decode().catch(() => {}); }
      if (L !== mine) { if (mine.src) URL.revokeObjectURL(mine.src); return; }
      drawLight();
      if (old) URL.revokeObjectURL(old);
    } catch (e) {
      if (L !== mine) return;
      report('podgląd korekty: ' + e);
      // czeka nowsze ustawienie, więc błąd starego nikogo już nie dotyczy
      if (!mine.again) { mine.said = 'Nie udało się przygotować podglądu. ' + e; drawLight(); }
    }
  } while (mine.again);
  mine.busy = false;
}
/** Dobiera ustawienia do ekspozycji. `null` oznacza, że wybiera ją program. */
function planLight(ev) { return L.planned = findLight(ev); }
async function findLight(ev) {
  const mine = L, seq = ++L.seq;
  L.said = ev === null ? 'Sprawdzam światło…' : '';
  if (ev !== null) L.ev = ev;
  drawLight();
  try {
    const r = await invoke('light_plan', { turn: S.turn, id: L.id, raw: L.raw, exposure: ev, tones: tones() });
    if (L !== mine || seq !== L.seq) return;
    L.ev = r.exposure;
    L.v = r.light;
    if (ev === null) L.why = 'Auto: światło';
    if (ev === null && L.tab === 'light') {
      L.said = !L.ev ? (r.faces ? 'Twarze mają dobrą jasność.' : 'Zdjęcie ma dobrą jasność.')
        : `${r.faces ? 'Twarze' : 'Zdjęcie'} ${r.faces ? 'będą' : 'będzie'} ${L.ev > 0 ? 'jaśniejsze' : 'ciemniejsze'} o ${decimal(Math.abs(L.ev))} EV.`;
    }
    drawLight();
    previewLight();
    if (L.tab === 'color') drawSheet();
  } catch (e) {
    if (L !== mine || seq !== L.seq) return;
    report('dobór światła: ' + e);
    L.said = 'Nie udało się dobrać ustawień. ' + e;
    drawLight();
  }
}

/** `tab`: „light” albo „color”. Otwarcie koloru nie zmienia światła bez pytania. `look`: od jakich ustawień zacząć. */
function openLight(id, tab = 'light', look = undefined) {
  if (!S.shots[id]?.jpg) return;
  if (!S.shots[id].recipe) return startLight(id, tab, look, null);
  // kopia zaczyna od ustawień, z którymi ją zapisano
  recipeOf(id).then(r => { if (!L && !C && !M) startLight(id, tab, look, r); }).catch(showError);
}
function startLight(id, tab, look, r) {
  const x = S.shots[id], { base, recipe } = startOf(id, r);
  look ??= base;
  // zdjęcie, które ma już poprawkę, otwiera się z jej ustawieniami
  const old = hasLook(look) ? look : null, v = { ...FLAT, ...old?.light }, c = { ...DULL, ...old?.color };
  const own = k => v[k] ? 'own' : 'plain';
  const canRaw = hasRaw(id, recipe), raw = canRaw && old?.raw ? { ...RAW, ...old.raw } : null;
  L = { id, tab, v, c, base, recipe, raw, aim: null, canRaw, pair: false, border: .5, parked: null, about: null, opening: false, note0: r && copyNote(r, recipe) || '', found: r, zero: false, add: false, web: false, webSaid: '', webDone: false, ...lookState(old?.effects), seed: old?.effects?.seed ?? seedOf(id), kind: raw ? 'lut' : S.shelf, pick: null, arm: '', slot: 0, preset: null, clean: null, under: null, strength: 1, own: { effects: [], presets: [], cards: [] }, ownRead: false, start: '', tones: old ? { highlights: own('highlights'), shadows: own('shadows') } : { ...S.tones }, hues: 0, sheets: 0, tiles: new Map(), ev: v.exposure, hand: { highlights: v.highlights, shadows: v.shadows }, said: '', seq: 0, src: null, original: url(S.work ? 'rcview' : 'cview', id), zoom: null, parts: {}, steps: [], step: 0, shots: new Map(), why: '' };
  L.start = allNow();
  startPast(old);
  readOwn().then(() => L?.id === id && L.kind !== 'lut' && drawSheet());
  S.zoom = null;
  $('lightName').textContent = x.name;
  $('light').hidden = false;
  $('light').focus();
  if (tab === 'light' && !old && !recipe) planLight(null);
  else { drawLight(); if (old || signNow()) previewLight(); if (tab === 'color') { drawSheet(); openStrip(true); } }
  const mine = L;
  if (raw) readRaw().then(ok => { if (ok) drawLight(); else loseRaw(mine); });
  else if (old?.raw) { L.said = 'Nie ma już pliku RAW tego zdjęcia, więc zmieniasz JPG.'; drawLight(); }
}
function closeLight() {
  keepStrip();
  clearTimeout(L.full); clearTimeout(L.noting);
  for (const d of ['past', 'folderBox', 'overBox', 'backBox', 'copyBox']) if ($(d).open) $(d).close();
  if (L.zoom) { L.zoom = null; drawZoom(); }
  dropParts();
  // pełne zdjęcie zajmuje dużo pamięci, a przy następnym powiększeniu i tak wczyta się od nowa
  if (L.zoomed || L.about) invoke('light_end').catch(e => report('zwolnienie zdjęcia: ' + e));
  new Set([...L.shots.values()].map(t => t.src)).forEach(u => URL.revokeObjectURL(u));
  hideGone();
  if (L.src) URL.revokeObjectURL(L.src);
  new Set([...L.tiles.values()].map(t => t.src)).forEach(u => URL.revokeObjectURL(u));
  L = S.work = null;
  $('light').hidden = true;
  $('lightPair').hidden = true;
  $('lightPhoto').removeAttribute('src');
  render();
}
/** Plik na stronę: WebP albo PNG, przezroczysty tam, gdzie odbitki już nie ma. */
function drawWeb() {
  const e = /** @type {any} */ (looked().effects), cut = x => x?.chips?.amount > 0 || ['deckle', 'instant'].includes(x?.frame?.kind);
  // ramka na wierzchu i tło zakrywają dziury, które są pod nimi
  const holes = !e?.back && !e?.page && (cut(e?.over) || !e?.over?.frame && cut(e) || !L.recipe && !!L.found?.cuts);
  drawKept();
  $('webOpen').disabled = L.wait;
  $('webOpen').setAttribute('aria-expanded', L.web);
  $('webMenu').hidden = !L.web;
  $('webNote').textContent = e?.back || e?.page ? 'Zdjęcie ma pod sobą papier albo tło, więc plik nie będzie miał przezroczystych miejsc.' : holes ? 'Na podglądzie tło jest białe, a w pliku będzie przezroczyste.' : 'Teraz zdjęcie wypełnia cały prostokąt. Przezroczyste miejsca dają: wykruszone brzegi oraz ramka ząbkowana i natychmiastowa.';
  for (const b of $('webMenu').querySelectorAll('[data-side]')) b.setAttribute('aria-pressed', +b.dataset.side === S.side);
  $('webSaid').hidden = !L.webSaid; $('webSaid').firstElementChild.textContent = L.webSaid; $('webShow').hidden = !L.webDone;
}
function openWeb(on) { L.web = on; L.zero = L.add = false; if (on) { L.webSaid = ''; L.webDone = false; } drawWeb(); }
/** Zapisuje plik tam, gdzie wskaże użytkownik. Korekta zostaje otwarta, a zdjęcie i ustawienia się nie zmieniają. */
async function saveWeb(format) {
  if (L.wait) return;
  const mine = L;
  Object.assign(L, { wait: true, web: false, webDone: false, webSaid: `Zapisuję plik ${format === 'png' ? 'PNG' : 'WebP'}…` }); drawLight();
  try {
    await L.planned;
    if (L !== mine) return;
    const r = await invoke('export', { turn: S.turn, id: L.id, edit: lightEdit(), format, side: S.side });
    Object.assign(mine, r ? { webDone: true, webSaid: `Zapisano ${r.name}: ${r.size.join(' × ')} px, ${mb(r.bytes)}` } : { webSaid: '' });
  } catch (e) {
    report('plik na stronę: ' + e);
    mine.webSaid = String(e?.message ?? e);
  }
  mine.wait = false;
  if (L === mine) { drawLight(); if (mine.webDone) $('webShow').focus(); }
}
/** `over`: „keep” zostawia poprawkę do zatwierdzenia, `true` nadpisuje plik, `false` zapisuje kopię. */
async function saveLight(over) {
  if (L.wait || $(over === 'keep' ? 'lightKeep' : 'lightCopy').disabled) return;
  const mine = L;
  L.wait = true; drawLight();
  // światło może się jeszcze dobierać, a ma się zapisać to, co pokazują suwaki
  await L.planned;
  if (L !== mine) return;
  settleStep();
  try {
    if (over === 'keep') {
      const { name } = S.shots[L.id], off = untouched(), edit = lightEdit(), same = L.recipe && sameEdit(edit, L.recipe.edit);
      await applyEdits([[L.id, same ? null : edit]], same ? `Kopia ${name} jest znów taka, jak w pliku.` : off ? `Zdjęcie ${name} jest znów bez korekty.` : `Korekta jest zapisana w ustawieniach zdjęcia ${name}. Plik na dysku jest bez zmian.`);
    } else {
      if (over) {
        const way = await askOver(L.id);
        if (L !== mine) return;
        if (!way) { L.wait = false; return drawLight(); }
        over = way === 'over';
      }
      await saveOne(L.id, lightEdit(), over);
    }
    // nadpisany plik to nowe zdjęcie, więc zaczyna bez historii
    if (over !== true) await keepPast(mine);
    closeLight();
    return true;
  } catch (e) {
    report('zapis korekty: ' + e);
    L.wait = false; L.said = String(e); drawLight();
  }
}
/** Zapamiętuje to zdjęcie z obecnymi ustawieniami jako wzór i przechodzi do dopasowania pozostałych. */
async function makePattern() {
  const { id } = L;
  await L.planned;
  if (L?.id !== id) return;
  const look = { light: { ...L.v }, ...looked(), origin: !!L.recipe };
  if (!$('lightKeep').disabled) { if (!await saveLight('keep')) return; } else closeLight();
  setPattern(id, look);
  openMany('match', id);
}
/** Ustawia suwaki tak, żeby zdjęcie wyglądało jak wzór, a drugie kliknięcie wraca do poprzednich. */
async function matchOne() {
  const mine = L, m = patternOf(), from = m && idOf(m.key);
  const put2 = (v, c, look, tones) => { L.seq++; L.hues++; Object.assign(L, { v, c, ...look, arm: '', strength: 1, preset: null, tones, ev: v.exposure, hand: { highlights: v.highlights, shadows: v.shadows } }); drawLight(); previewLight(); if (L.tab === 'color') drawSheet(); };
  if (L.back) { const b = L.back; L.back = null; L.said = ''; L.why = 'Cofnięte dopasowanie'; return put2(b.v, b.c, b.look, b.tones); }
  if (from == null) return;
  L.said = 'Dopasowuję…'; drawLight();
  try {
    const [look] = await invoke('match_plan', { turn: S.turn, id: from, look: { light: m.light, color: m.color, effects: m.effects ?? { seed: 0 } }, ids: [L.id], parts: { light: true, warm: true, contrast: true, style: true }, power: 1, work: [L.id, ...(m.origin ? [from] : [])] });
    if (L !== mine) return;
    if (!look) throw new Error('Nie udało się odczytać zdjęcia.');
    bake();
    L.why = 'Dopasowanie do wzoru';
    L.back = { v: L.v, c: L.c, look: { fx: L.fx, rest: L.rest, level: L.level, card: L.card, page: L.page, note: L.note }, tones: L.tones };
    L.said = `Dopasowano do wzoru ${m.name}.`;
    const to = lookState(look.effects);
    // układ podpisu idzie za wzorem, a tytuł i hasła zostają
    to.note = to.note.on ? { ...to.note, ...ownWords(L.note) } : L.note;
    put2({ ...FLAT, ...look.light }, { ...DULL, ...look.color }, to, { highlights: look.light.highlights ? 'own' : 'plain', shadows: look.light.shadows ? 'own' : 'plain' });
  } catch (e) { if (L !== mine) return; report('dopasowanie: ' + e); L.said = 'Nie udało się dopasować. ' + e; drawLight(); }
}
/** Co można cofnąć jednym kliknięciem. Dwa ostatnie wracają do całego zdjęcia, a nie do jednej zakładki. */
const ZEROS = { light: ['Wyzeruj światło', 'Ekspozycja, światła i cienie'], color: ['Wyzeruj kolor', 'Style, kolor, efekty, tło, podpis'], all: ['Wróć do oryginału', 'Wszystkie zmiany naraz'], copy: ['Wróć do zapisanej kopii', 'Suwaki takie, jak w tej kopii'] };
function drawZero() {
  $('lightZero').textContent = ZEROS[L.tab][0];
  $('lightZero').title = ZEROS[L.tab][1];
  $('zeroOpen').setAttribute('aria-expanded', L.zero);
  $('zeroMenu').hidden = !L.zero;
  put($('zeroMenu'), Object.entries(ZEROS).filter(([k]) => k !== 'copy' || L.recipe).map(([k, [name, tip]]) => `<button data-zero="${k}" class="kind"><b>${name}</b><small>${tip}</small></button>`).join(''));
}
function openZero(on) { L.zero = on; L.web = L.add = false; drawLight(); if (on) $('zeroMenu').firstElementChild.focus(); }
/** Każdy powrót to jeden krok historii, więc da się go cofnąć. */
function zero(what) {
  L.zero = false;
  if (what === 'light' || what === 'color') { if (what !== L.tab) showTab(what); }
  if (what === 'color') { Object.assign(L, { ...lookState(), pick: null, preset: null, strength: 1, arm: '', why: 'Wyzerowany kolor' }); L.hues++; tint({ ...DULL }); return drawSheet(); }
  if (what === 'light') { L.seq++; Object.assign(L, { why: 'Wyzerowane światło', v: { ...FLAT }, hand: { highlights: 0, shadows: 0 } }); L.tones = { highlights: 'plain', shadows: 'plain' }; if (L.raw) L.raw = { ...RAW, recipe: L.raw.recipe }; else { S.tones = { ...L.tones }; remember(); } return planLight(0); }
  settleStep();
  takeState(stepState(what === 'copy' ? { ...L.recipe.edit, ...(!L.canRaw && { raw: null }) } : {}));
  L.why = what === 'copy' ? 'Powrót do zapisanej kopii' : 'Powrót do oryginału';
  L.seq++; L.hues++;
  drawLight(); previewLight();
  if (L.tab === 'color') drawSheet();
}
const autoLight = () => L.tab === 'light' ? planLight(null) : L.kind === 'lut' ? planColor() : undefined;
const holdLight = on => { if (L && !!L.hold !== on) { L.hold = on; drawLight(); if (on) viewPart(); } };

for (const rest of [false, true]) {
  put($(rest ? 'colorRest' : 'colorSlides'), Object.entries(HUES).filter(([, h]) => !!h[2] === rest).map(([k, [name, tip]]) => `<div class="slide" title="${tip}. Dwa kliknięcia wracają do początku."><label for="color-${k}"><span>${name}</span><b id="color-${k}-text"></b></label>
    <input id="color-${k}" type="range" min="${isPart(k) ? 0 : isShift(k) ? -9 : -1}" max="${isShift(k) ? 9 : 1}" step="${isShift(k) ? 1 : .01}"></div>`).join(''));
}
$('light').addEventListener('input', e => {
  if (!L || L.wait) return;
  const [part, k] = e.target.id.split('-');
  L.quick = true;
  if (part === 'color') { L.hues++; tint(k === 'power' ? lutPower(+e.target.value) : { [k]: +e.target.value }); }
  else if (part in LAYERS) slideCard(k, +e.target.value);
  else if (part === 'note') changeNote({ [k]: k in NOTE_SLIDES ? +e.target.value : k === 'number' ? Math.min(9999, parseInt(e.target.value.replace(/\D/g, ''), 10) || 0) : isRich(e.target) ? readRich(e.target) : e.target.value });
  else if (part === 'fx') changeFx({ [k]: +e.target.value });
  else if (part === 'raw') changeRaw({ [k]: +e.target.value });
  else if (part === 'preset') { L.strength = +e.target.value; drawLight(); previewLight(); }
  else if (e.target.id === 'fxOn') tickFx(L.pick, e.target.checked);
  else if (k === 'exposure') planLight(+e.target.value);
  else if (k) { L.hand[k] = +e.target.value; planLight(L.ev); }
});
// miniatury efektów pokazują nowe ustawienia dopiero po puszczeniu suwaka
$('light').addEventListener('change', e => { if (L && !L.wait && (e.target.id.startsWith('fx-') || e.target.id.startsWith('back-') || e.target.id.startsWith('page-') || L.kind === 'lut' && lutRows() && isPart(e.target.id.slice(6)))) drawSheet(); });
$('light').addEventListener('dblclick', e => {
  if (!L || L.wait || e.target.type !== 'range') return;
  const [part, k] = e.target.id.split('-');
  e.target.value = part === 'fx' ? FX[L.pick].start[k] : part === 'raw' ? RAW[k] : part in LAYERS ? cardStart(k) : part === 'note' ? NOTE[k] : part === 'preset' || k === 'power' ? 1 : k === 'share' ? L.c.mix ? .5 : 1 : 0;
  e.target.dispatchEvent(new Event('input', { bubbles: true }));
});
$('light').addEventListener('click', e => {
  e.stopPropagation(); // zdarzenia głównego okna nie dotyczą tej strony
  const b = e.target.closest('button'); if (!b || !L || L.wait) return;
  // po kliknięciu myszą spacja i Enter mają znów dotyczyć całego okna, a nie przycisku
  if (e.detail) b.blur();
  if (b.id === 'webOpen') return openWeb(!L.web);
  if (b.id === 'zeroOpen') return openZero(!L.zero);
  if (b.dataset.zero) return zero(b.dataset.zero);
  if ('side' in b.dataset) { S.side = +b.dataset.side; remember(); return drawWeb(); }
  if (b.dataset.web) return saveWeb(b.dataset.web);
  if (b.id === 'webShow') return invoke('export_show').catch(x => { L.webSaid = String(x); L.webDone = false; drawWeb(); });
  if ('mode' in b.dataset) {
    const k = b.parentNode.dataset.tone;
    // suwak zaczyna od tego, co widać, więc przejście na „Ręcznie” nie zmienia zdjęcia
    if (b.dataset.mode === 'own' && L.tones[k] !== 'own') L.hand[k] = L.v[k];
    L.tones = { ...L.tones, [k]: b.dataset.mode };
    if (!L.raw) { S.tones = { ...S.tones, [k]: b.dataset.mode }; remember(); }
    planLight(L.ev);
  }
  else if (b.dataset.tab) showTab(b.dataset.tab);
  else if (clickRaw(b)) return;
  else if (clickLook(b)) return;
  else if (clickLuts(b)) return;
  else if (b.dataset.forget) forgetOwn(b.dataset.what, b.dataset.forget);
  else if (b.id === 'lutUndo') undoLut();
  else if (b.id === 'colorMore') { S.more = !S.more; remember(); drawLight(); }
  else if (b.id === 'lightAuto') autoLight();
  else if (b.id === 'lightZero') zero(L.tab);
  else if (b.id === 'lightKeep') saveLight('keep');
  else if (b.id === 'lightPattern') makePattern();
  else if (b.id === 'lightMatch') matchOne();
  else if (b.id === 'lightCopy') saveLight(false);
  else if (b.id === 'lightOver') saveLight(true);
  else if (b.id === 'stepUndo') undoStep();
  else if (b.id === 'stepRedo') redoStep();
  else if (b.id === 'pastOpen') openPast();
  else if (b.id === 'lightCancel') closeLight();
});
// klik obok zamyka menu
document.addEventListener('pointerdown', e => {
  if (L?.web && !e.target.closest('#webMenu,#webOpen')) openWeb(false);
  if (L?.zero && !e.target.closest('#zeroMenu,#zeroOpen')) openZero(false);
  if (L?.add && !e.target.closest('#addMenu,#addOpen')) openAdd(false);
});
$('lightHold').addEventListener('pointerdown', e => { e.currentTarget.setPointerCapture(e.pointerId); holdLight(true); });
for (const t of ['pointerup', 'pointercancel']) $('lightHold').addEventListener(t, () => holdLight(false));
document.addEventListener('keydown', e => {
  // w oknie folderu Ctrl+Z dotyczy wpisywanej nazwy
  if (!L || $('folderBox').open || $('overBox').open || $('backBox').open || $('copyBox').open || e.target.type === 'text' || isRich(e.target)) return;
  const letter = e.key.toLowerCase();
  if (e.ctrlKey && !e.altKey && (letter === 'z' || letter === 'y')) {
    e.preventDefault();
    if (L.wait || L.sliding) return;
    const back = letter === 'z' && !e.shiftKey;
    return back && L.gone ? undoLut() : back ? undoStep() : redoStep();
  }
  if (L.wait || $('past').open || e.ctrlKey || e.altKey || e.metaKey) return;
  const k = e.key.toLowerCase(), act = { escape: () => L.add ? (openAdd(false), $('addOpen').focus()) : L.zero ? (openZero(false), $('zeroOpen').focus()) : L.web ? (openWeb(false), $('webOpen').focus()) : L.zoom ? zoomTo(0) : closeLight(), [S.keys.zoom]: zoomKey, enter: () => saveLight('keep'), a: autoLight, ' ': () => holdLight(true), [S.keys.light]: () => showTab('light'), [S.keys.color]: () => showTab('color') }[k];
  // strzałki przypisane do skrótów nie zabierają ich suwakom
  if (!act || k.startsWith('arrow') && e.target.tagName === 'INPUT' || k === 'enter' && e.target.closest('button') || k === ' ' && e.target.closest('button:not(#lightHold)')) return;
  e.preventDefault(); if (!e.repeat) act();
});
document.addEventListener('keyup', e => { if (e.key === ' ' && L?.hold) { e.preventDefault(); holdLight(false); } });
window.addEventListener('blur', () => holdLight(false));

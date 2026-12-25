'use strict';
/** Korekta JPG: światło i kolor w jednym oknie. „Zapisz ustawienia” zapamiętuje poprawkę przy zdjęciu, a plik zostaje bez zmian. Obraz liczy silnik, więc podgląd jest taki jak zapisany plik. */
/** Co zrobić ze światłami i cieniami przy zmianie ekspozycji: [nazwa, opis]. */
const TONES = {
  highlights: { plain: ['Zwykłe', 'Zmieniają się razem z ekspozycją'], keep: ['Zostaw', 'Jasne miejsca zostają takie, jak były'], auto: ['Auto', 'Program chroni jasne miejsca przed przepaleniem'], own: ['Ręcznie', 'Pokaż suwak'] },
  shadows: { plain: ['Zwykłe', 'Zmieniają się razem z ekspozycją'], keep: ['Zostaw', 'Ciemne miejsca zostają takie, jak były'], auto: ['Auto', 'Program wydobywa szczegóły z ciemnych miejsc'], own: ['Ręcznie', 'Pokaż suwak'] },
};
const FLAT = { exposure: 0, highlights: 0, shadows: 0 };
/** Kolor bez zmian. */
const DULL = { style: '', power: 1, warm: 0, tint: 0, contrast: 0, saturation: 0, clarity: 0, vignette: 0 };
const LOOKS = {
  '': ['Bez stylu', 'Kolory tak, jak zapisał je aparat.'], warm: ['Ciepły', 'Złote światło. Dobry na wieczór i wnętrza.'], film: ['Klisza', 'Lekko przygaszone barwy i cieplejsze światła, jak na odbitce.'],
  faded: ['Wyblakły', 'Jasne cienie i delikatne kolory.'], cool: ['Chłodny', 'Czyste, chłodne światło. Dobry na zimę i miasto.'], bold: ['Wyrazisty', 'Mocniejszy kontrast i pełniejsze kolory.'], mono: ['Czarno-biały', 'Bez koloru, z jasną skórą i wyraźnym światłem.'],
};
/** Suwaki koloru: [nazwa, podpowiedź, czy pod „Więcej”]. */
const HUES = {
  power: ['Siła stylu', 'Jak mocno widać wybrany styl'], warm: ['Ciepło', 'W lewo chłodniej, w prawo cieplej'], tint: ['Odcień', 'W lewo bardziej zielono, w prawo bardziej różowo'],
  contrast: ['Kontrast', 'Różnica między jasnymi i ciemnymi miejscami'], saturation: ['Nasycenie', 'Mocne kolory zmieniają się słabiej'],
  clarity: ['Klarowność', 'W prawo wyraźniejsze szczegóły, w lewo miękkie zdjęcie', true], vignette: ['Winieta', 'W prawo ciemniejsze rogi, w lewo jaśniejsze', true],
};
Object.assign(ICONS, { chevron: 'M6 9.500l6 6 6-6', plus: 'M12 5v14M5 12h14' });
let L = null;

const sign = v => v > 0 ? '+' : v < 0 ? '−' : '';
const percent = v => sign(v) + Math.round(Math.abs(v) * 100);
const lookName = id => LOOKS[id]?.[0] ?? id.slice(4);
/** Styl z siłą zero i zerowe suwaki to zdjęcie bez zmian. */
const dull = c => (!c.style || !c.power) && Object.keys(DULL).every(k => k === 'style' || k === 'power' || !c[k]);
const untouched = () => Object.values(L.v).every(v => !v) && dull(L.c);
const tones = () => Object.fromEntries(Object.keys(TONES).map(k => [k, L.tones[k] === 'own' ? { own: L.own[k] } : L.tones[k]]));
/** Poprawka z tym, co jest teraz w oknie. Kadr i znak wodny zdjęcia zostają. */
function lightEdit() {
  const old = S.edits[L.id], same = old && JSON.stringify([L.v, L.c]) === L.start;
  return { ...old, light: { ...L.v }, color: { ...L.c }, auto_look: same ? !!old.auto_look : false };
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
    $('light-' + k).value = L.own[k];
    $('light-' + k + '-text').textContent = percent(L.own[k]);
    $('light-' + k).closest('.slide').hidden = L.tones[k] !== 'own';
  }
  $('lightPhoto').src = L.hold || !L.src ? L.original : L.src;
  $('lightTag').hidden = !L.hold;
  $('lightSaid').textContent = L.said;
  const m = patternOf(), mine = m && key(L.id) === m.key;
  $('lightCopy').disabled = $('lightOver').disabled = L.wait || emptyEdit(lightEdit());
  // zdjęcie z poprawką można też przywrócić do stanu z pliku
  $('lightKeep').disabled = L.wait || untouched() && !hasLook(S.edits[L.id]);
  $('lightPattern').textContent = mine ? 'Popraw wzór' : 'Ustaw jako wzór';
  $('lightMatch').hidden = !m || mine;
  $('lightMatch').parentNode.style.gridTemplateColumns = $('lightMatch').hidden ? '1fr' : '';
  $('lightMatch').textContent = L.back ? 'Cofnij dopasowanie' : 'Dopasuj do wzoru';
  $('lightMatch').title = m ? (L.back ? 'Wróć do ustawień sprzed dopasowania' : `Niech wygląda podobnie do ${m.name}`) : '';
}

function drawColor() {
  $('colorPick').textContent = lookName(L.c.style);
  // komunikat zastępuje opis stylu, żeby suwaki nie skakały
  $('colorAbout').textContent = L.said || (LOOKS[L.c.style]?.[1] ?? 'Styl z wczytanego pliku LUT.');
  $('colorAbout').classList.toggle('dim', !L.said);
  for (const k in HUES) {
    $('color-' + k).value = L.c[k];
    $('color-' + k + '-text').textContent = k === 'power' ? Math.round(L.c.power * 100) + '%' : percent(L.c[k]);
  }
  $('color-power').disabled = !L.c.style;
  put($('colorMore'), (S.more ? 'Mniej' : 'Więcej') + icon('chevron'));
  $('colorMore').setAttribute('aria-expanded', S.more);
  $('colorRest').hidden = !S.more;
  const all = L.looks ?? Object.keys(LOOKS), q = `style="--q:${aspect(L.id).toFixed(4)}"`;
  put($('looks'), all.map((id, i) => `<span ${q}><button data-look="${esc(id)}" title="${esc(lookName(id))}"><span class="shot" data-at="${i}"></span><span class="name">${esc(lookName(id))}</span></button>${id in LOOKS ? '' : `<button data-forget="${esc(id)}" title="Usuń ten styl z programu" aria-label="Usuń styl ${esc(lookName(id))}">${icon('drop')}</button>`}</span>`).join('')
    + `<span ${q}><button id="lutLoad" title="Wczytaj style z plików .cube"><span class="shot">${icon('plus')}</span><span class="name">Wczytaj LUT</span></button></span>`);
  for (const b of $('looks').querySelectorAll('[data-look]')) b.setAttribute('aria-pressed', b.dataset.look === L.c.style);
  for (const s of $('looks').querySelectorAll('[data-at]')) {
    // nowe style dostają obrazek dopiero z następnym arkuszem
    const t = L.tiles.get(all[s.dataset.at]);
    s.style.background = t ? `0 ${t.n > 1 ? t.i / (t.n - 1) * 100 : 0}%/100% ${t.n * 100}% no-repeat url(${t.src})` : '';
  }
}
/** Tyle stylów mieści jeden arkusz miniatur. Przy dużej kolekcji następne dochodzą po chwili. */
const SHEET = 24;
/** Miniatury stylów na tym zdjęciu, z obecnym światłem. */
async function drawSheet() {
  const mine = L, light = { ...L.v }, seq = ++L.sheets, now = JSON.stringify(light);
  try {
    const styles = await invoke('color_styles');
    if (L !== mine || seq !== L.sheets) return;
    L.looks = styles;
    drawLight();
    // miniatury z tym samym światłem są nadal dobre
    const need = styles.filter(id => L.tiles.get(id)?.now !== now);
    for (let at = 0; at < need.length; at += SHEET) {
      const part = need.slice(at, at + SHEET), b = await invoke('color_sheet', { turn: S.turn, id: mine.id, light, styles: part });
      if (L !== mine || seq !== L.sheets) return;
      const src = URL.createObjectURL(new Blob([b], { type: 'image/jpeg' })), img = new Image();
      img.src = src; await img.decode().catch(() => {});
      if (L !== mine || seq !== L.sheets) return URL.revokeObjectURL(src);
      const old = new Set([...L.tiles.values()].map(t => t.src));
      part.forEach((id, i) => L.tiles.set(id, { src, i, n: part.length, now }));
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
  Object.assign(L.c, change);
  L.said = said;
  drawLight();
  previewLight();
}
async function planColor() {
  const mine = L, seq = ++L.hues;
  L.said = 'Sprawdzam kolory…'; drawLight();
  try {
    const { warm, tint: hue, contrast } = await invoke('color_plan', { turn: S.turn, id: L.id, light: { ...L.v } });
    if (L !== mine || seq !== L.hues) return;
    const now = [warm && (warm > 0 ? 'cieplejsze' : 'chłodniejsze'), hue && (hue > 0 ? 'mniej zielone' : 'mniej różowe'), contrast && 'bardziej kontrastowe'].filter(Boolean);
    tint({ warm, tint: hue, contrast }, now.length ? `Zdjęcie będzie ${now.join(', ').replace(/, ([^,]*)$/, ' i $1')}.` : 'Kolory i kontrast wyglądają dobrze.');
  } catch (e) {
    if (L !== mine || seq !== L.hues) return;
    report('dobór koloru: ' + e);
    L.said = 'Nie udało się dobrać ustawień. ' + e;
    drawLight();
  }
}
async function loadLut() {
  const mine = L;
  L.wait = true; drawLight();
  try {
    const r = await invoke('lut_load');
    if (L !== mine) return;
    L.wait = false;
    if (r.styles.length) { tint({ style: r.styles.at(-1), power: 1 }, r.errors.join(' ')); drawSheet(); }
    else { L.said = r.errors.join(' '); drawLight(); }
  } catch (e) { L.wait = false; L.said = String(e); drawLight(); }
}
async function forgetLut(style) {
  const mine = L;
  // do odpowiedzi nic więcej nie da się kliknąć, więc „Cofnij” zawsze dotyczy tego stylu, którego nazwę widać
  L.wait = true;
  try {
    await invoke('lut_remove', { style });
    if (L !== mine) return;
    L.wait = false;
    L.tiles.delete(style);
    L.gone = { style, on: L.c.style === style };
    keepGone();
    if (L.gone.on) tint({ style: '' });
    drawGone();
    drawSheet();
  } catch (e) { report('usunięcie stylu: ' + e); if (L === mine) { L.wait = false; L.said = String(e); drawLight(); } }
}
/** Krótka informacja u góry zdjęcia, z której można cofnąć usunięcie stylu. */
function drawGone() {
  const box = $('lutGone').firstElementChild;
  box.hidden = !L?.gone;
  if (L?.gone) box.firstElementChild.textContent = `Styl „${lookName(L.gone.style)}” jest w Koszu`;
}
/** Napis znika sam po kilku sekundach. */
function keepGone() {
  const mine = L;
  clearTimeout(L.fade);
  L.fade = setTimeout(() => { if (L === mine) hideGone(); }, 8000);
}
function hideGone() { clearTimeout(L.fade); L.gone = null; drawGone(); }
async function undoLut() {
  const mine = L, { on } = L.gone;
  clearTimeout(L.fade);
  L.wait = true;
  try {
    const style = await invoke('lut_undo', { style: L.gone.style });
    if (L !== mine) return;
    L.wait = false;
    hideGone();
    // jeśli w międzyczasie wybrano inny styl, zostaje ten nowy
    if (on && !L.c.style) tint({ style });
    drawSheet();
  } catch (e) { report('cofnięcie usunięcia stylu: ' + e); if (L === mine) { L.wait = false; L.said = String(e); keepGone(); drawLight(); } }
}
function showTab(tab) {
  if (L.tab === tab) return;
  L.tab = tab; L.said = '';
  drawLight();
  if (tab === 'color') drawSheet();
}

/** Zawsze liczy się najwyżej jeden podgląd, a po nim od razu ostatnie ustawienie. W ruchu suwaka mniejszy, żeby nadążał, a po chwili pełny. */
async function previewLight() {
  const mine = L;
  clearTimeout(mine.full);
  if (mine.busy) { mine.again = true; return; }
  mine.busy = true;
  do {
    try {
      mine.again = false;
      const quick = !!mine.quick; mine.quick = false;
      const flat = untouched();
      const b = flat ? null : await invoke('light_view', { turn: S.turn, id: mine.id, light: { ...mine.v }, color: { ...mine.c }, quick });
      if (L !== mine) return;
      if (quick && !mine.again) mine.full = setTimeout(() => { if (L === mine) previewLight(); }, 150);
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
    const r = await invoke('light_plan', { turn: S.turn, id: L.id, exposure: ev, tones: tones() });
    if (L !== mine || seq !== L.seq) return;
    L.ev = r.exposure;
    L.v = r.light;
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
function openLight(id, tab = 'light', look = S.edits[id]) {
  const x = S.shots[id];
  if (!x?.jpg) return;
  // zdjęcie, które ma już poprawkę, otwiera się z jej ustawieniami
  const old = hasLook(look) ? look : null, v = { ...FLAT, ...old?.light }, c = { ...DULL, ...old?.color };
  const own = k => v[k] ? 'own' : 'plain';
  L = { id, tab, v, c, start: JSON.stringify([v, c]), tones: old ? { highlights: own('highlights'), shadows: own('shadows') } : { ...S.tones }, hues: 0, sheets: 0, tiles: new Map(), ev: v.exposure, own: { highlights: v.highlights, shadows: v.shadows }, said: '', seq: 0, src: null, original: url('cview', id) };
  S.zoom = null;
  $('lightName').textContent = x.name;
  $('light').hidden = false;
  $('light').focus();
  if (tab === 'light' && !old) planLight(null);
  else { drawLight(); if (old) previewLight(); if (tab === 'color') drawSheet(); }
}
function closeLight() {
  clearTimeout(L.full);
  hideGone();
  if (L.src) URL.revokeObjectURL(L.src);
  new Set([...L.tiles.values()].map(t => t.src)).forEach(u => URL.revokeObjectURL(u));
  L = null;
  $('light').hidden = true;
  $('lightPhoto').removeAttribute('src');
  render();
}
/** `over`: „keep” zostawia poprawkę do zatwierdzenia, `true` nadpisuje plik, `false` zapisuje kopię. */
async function saveLight(over) {
  if (L.wait || $(over === 'keep' ? 'lightKeep' : 'lightCopy').disabled) return;
  const mine = L;
  L.wait = true; drawLight();
  // światło może się jeszcze dobierać, a ma się zapisać to, co pokazują suwaki
  await L.planned;
  if (L !== mine) return;
  try {
    if (over === 'keep') {
      const { name } = S.shots[L.id], off = untouched();
      await applyEdits([[L.id, lightEdit()]], off ? `Zdjęcie ${name} jest znów bez korekty.` : `Korekta jest zapisana w ustawieniach zdjęcia ${name}. Plik na dysku jest bez zmian.`);
    } else await saveOne(L.id, lightEdit(), over);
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
  const look = { light: { ...L.v }, color: { ...L.c } };
  if (!$('lightKeep').disabled) { if (!await saveLight('keep')) return; } else closeLight();
  setPattern(id, look);
  openMany('match', id);
}
/** Ustawia suwaki tak, żeby zdjęcie wyglądało jak wzór, a drugie kliknięcie wraca do poprzednich. */
async function matchOne() {
  const mine = L, m = patternOf(), from = m && idOf(m.key);
  const put2 = (v, c, tones) => { L.seq++; L.hues++; Object.assign(L, { v, c, tones, ev: v.exposure, own: { highlights: v.highlights, shadows: v.shadows } }); drawLight(); previewLight(); if (L.tab === 'color') drawSheet(); };
  if (L.back) { const b = L.back; L.back = null; L.said = ''; return put2(b.v, b.c, b.tones); }
  if (from == null) return;
  L.said = 'Dopasowuję…'; drawLight();
  try {
    const [look] = await invoke('match_plan', { turn: S.turn, id: from, look: { light: m.light, color: m.color }, ids: [L.id], parts: { light: true, warm: true, contrast: true, style: true }, power: 1 });
    if (L !== mine) return;
    if (!look) throw new Error('Nie udało się odczytać zdjęcia.');
    L.back = { v: L.v, c: L.c, tones: L.tones };
    L.said = `Dopasowano do wzoru ${m.name}.`;
    put2({ ...FLAT, ...look.light }, { ...DULL, ...look.color }, { highlights: look.light.highlights ? 'own' : 'plain', shadows: look.light.shadows ? 'own' : 'plain' });
  } catch (e) { if (L !== mine) return; report('dopasowanie: ' + e); L.said = 'Nie udało się dopasować. ' + e; drawLight(); }
}
const autoLight = () => L.tab === 'color' ? planColor() : planLight(null);
const holdLight = on => { if (L && !!L.hold !== on) { L.hold = on; drawLight(); } };

for (const rest of [false, true]) {
  put($(rest ? 'colorRest' : 'colorSlides'), Object.entries(HUES).filter(([, h]) => !!h[2] === rest).map(([k, [name, tip]]) => `<div class="slide" title="${tip}. Dwa kliknięcia wracają do początku."><label for="color-${k}"><span>${name}</span><b id="color-${k}-text"></b></label>
    <input id="color-${k}" type="range" min="${k === 'power' ? 0 : -1}" max="1" step="0.01"></div>`).join(''));
}
$('light').addEventListener('input', e => {
  if (!L || L.wait) return;
  const [part, k] = e.target.id.split('-');
  L.quick = true;
  if (part === 'color') { L.hues++; tint({ [k]: +e.target.value }); }
  else if (k === 'exposure') planLight(+e.target.value);
  else if (k) { L.own[k] = +e.target.value; planLight(L.ev); }
});
$('light').addEventListener('dblclick', e => {
  if (!L || L.wait || e.target.type !== 'range') return;
  e.target.value = e.target.id === 'color-power' ? 1 : 0;
  e.target.dispatchEvent(new Event('input', { bubbles: true }));
});
$('light').addEventListener('click', e => {
  e.stopPropagation(); // zdarzenia głównego okna nie dotyczą tej strony
  const b = e.target.closest('button'); if (!b || !L || L.wait) return;
  // po kliknięciu myszą spacja i Enter mają znów dotyczyć całego okna, a nie przycisku
  if (e.detail) b.blur();
  if ('mode' in b.dataset) {
    const k = b.parentNode.dataset.tone;
    // suwak zaczyna od tego, co widać, więc przejście na „Ręcznie” nie zmienia zdjęcia
    if (b.dataset.mode === 'own' && L.tones[k] !== 'own') L.own[k] = L.v[k];
    L.tones = { ...L.tones, [k]: b.dataset.mode };
    S.tones = { ...S.tones, [k]: b.dataset.mode };
    remember(); planLight(L.ev);
  }
  else if (b.dataset.tab) showTab(b.dataset.tab);
  else if ('look' in b.dataset) { L.hues++; tint({ style: b.dataset.look }); }
  else if (b.dataset.forget) forgetLut(b.dataset.forget);
  else if (b.id === 'lutLoad') loadLut();
  else if (b.id === 'lutUndo') undoLut();
  else if (b.id === 'colorMore') { S.more = !S.more; remember(); drawLight(); }
  else if (b.id === 'lightAuto') autoLight();
  else if (b.id === 'lightZero' && L.tab === 'color') { L.hues++; tint({ ...DULL }); }
  else if (b.id === 'lightZero') { L.seq++; Object.assign(L, { v: { ...FLAT }, own: { highlights: 0, shadows: 0 } }); L.tones = { highlights: 'plain', shadows: 'plain' }; S.tones = { ...L.tones }; remember(); planLight(0); }
  else if (b.id === 'lightKeep') saveLight('keep');
  else if (b.id === 'lightPattern') makePattern();
  else if (b.id === 'lightMatch') matchOne();
  else if (b.id === 'lightCopy') saveLight(false);
  else if (b.id === 'lightOver') saveLight(true);
  else if (b.id === 'lightCancel') closeLight();
});
$('lightHold').addEventListener('pointerdown', e => { e.currentTarget.setPointerCapture(e.pointerId); holdLight(true); });
for (const t of ['pointerup', 'pointercancel']) $('lightHold').addEventListener(t, () => holdLight(false));
document.addEventListener('keydown', e => {
  if (L?.gone && !L.wait && e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'z') { e.preventDefault(); return undoLut(); }
  if (!L || L.wait || e.ctrlKey || e.altKey || e.metaKey) return;
  const k = e.key.toLowerCase(), act = { escape: closeLight, enter: () => saveLight('keep'), a: autoLight, ' ': () => holdLight(true), [S.keys.light]: () => showTab('light'), [S.keys.color]: () => showTab('color') }[k];
  // strzałki przypisane do skrótów nie zabierają ich suwakom
  if (!act || k.startsWith('arrow') && e.target.tagName === 'INPUT' || k === 'enter' && e.target.closest('button') || k === ' ' && e.target.closest('button:not(#lightHold)')) return;
  e.preventDefault(); if (!e.repeat) act();
});
document.addEventListener('keyup', e => { if (e.key === ' ' && L?.hold) { e.preventDefault(); holdLight(false); } });
window.addEventListener('blur', () => holdLight(false));

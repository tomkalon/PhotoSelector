'use strict';
/**
 * Papier i tło w Korekcie. Na papierze zdjęcie jest wydrukowane, więc nie ma cienia, a na tle leży odbitka albo cała
 * ta strona. Wady jednego i drugiego nie zależą od efektów zdjęcia.
 */
/** Tło: [nazwa na pasku, pełna nazwa]. Z tych samych kartek korzysta kolaż. */
const CARDS = { white: ['Biała', 'Biała kartka'], cream: ['Kremowa', 'Kremowa kartka'], cardboard: ['Karton', 'Szary karton'], album: ['Album', 'Czarna karta albumu'] };
/** Kartka w linie, której nie da się już wybrać. Zostaje na zdjęciach i kolażach zapisanych przed 0.13.2. */
const OLD_CARDS = { notebook: ['Zeszyt', 'Kartka z zeszytu'] };
const cardNames = k => CARDS[k] ?? OLD_CARDS[k];
/** Papier do druku. */
const PAGES = { white: ['Kredowy', 'Papier kredowy'], plain: ['Zwykły', 'Zwykły papier'], cream: ['Kremowy', 'Kremowy papier'], pulp: ['Drzewny', 'Papier drzewny'] };
const CARD_SHAPES = { photo: 'Jak zdjęcie', square: 'Kwadrat', portrait: '4:5' };
/** Suwaki: [nazwa, od, do, krok, na start]. */
const CARD_SLIDES = { size: ['Wielkość zdjęcia', .4, .95, .01, .75], turn: ['Obrót', -15, 15, .5, 0], shade: ['Cień', 0, 1, .01, .55] };
/** Na papierze zdjęcie może leżeć tylko trochę krzywo. */
const PAGE_TURN = [-5, 5, .1];
const CARD_FLAWS = { yellow: ['Starość', 0], rim: ['Pożółkłe brzegi', 0], texture: ['Brud', 0], wear: ['Zagięcia', 0] };
const FLAW_TIPS = { yellow: 'Cały papier żółknie, a na starszym pojawiają się rdzawe plamki', rim: 'Brzegi ciemnieją, a środek zostaje jasny, jak w starej książce', texture: 'Nalot, smugi, pyłki i zacieki', wear: 'Zagięty róg, a od połowy suwaka także zgięcie w poprzek' };
/** Obie warstwy: pole w stanie okna, wybór, suwaki, nazwa w historii i napis, gdy jest wyłączona. */
const LAYERS = {
  page: { at: 'page', slides: ['size', 'turn'], name: 'Papier', off: 'Bez papieru' },
  back: { at: 'card', slides: Object.keys(CARD_SLIDES), name: 'Tło', off: 'Bez tła' },
};
/** Czy kartka nie jest nowa. */
const isWorn = c => Object.keys(CARD_FLAWS).some(k => c.old[k] > 0);
Object.assign(ICONS, { page: 'M6 4h12v11l-5 5H6zM18 15h-5v5', lies: 'M8 4h12v12H8zM4 8v12h12' });

/** Tło z zapisu jako stan okna. Wyłączone pamięta swoje ustawienia, tak jak efekty. */
const cardState = b => ({ on: !!b, own: 0, kind: 'white', shape: 'photo', size: .75, turn: 0, shade: .55, ...b, old: { yellow: 0, rim: 0, texture: 0, wear: 0, layout: 0, ...b?.old } });
/** Papier to ta sama kartka, tylko bez cienia i własnego obrazka. */
const pageState = p => ({ ...cardState(p), ...(!p && { kind: 'plain' }) });
const pageJson = ({ kind, shape, size, turn, old }) => ({ kind, shape, size, turn, ...(isWorn({ old }) && { old }) });
/** Tło tak, jak rozumie je silnik. */
const cardJson = ({ on: _, own, old, ...c }) => ({ ...c, ...(c.kind === 'own' && { own }), ...(isWorn({ old }) && { old }) });
const cardName = c => cardNames(c.kind)?.[0] ?? L?.own.cards.find(x => x.id === c.own)?.name ?? 'Moja kartka';
const pageName = p => PAGES[p.kind][0];
const cardText = (k, v) => k === 'turn' ? `${sign(v)}${String(Math.abs(v)).replace('.', ',')}°` : Math.round(v * 100) + '%';

function pageTiles() {
  const { color, effects } = looked(), { page: _, ...rest } = /** @type {any} */ (effects ?? { seed: L.seed }), p = L.page;
  const one = (id, name, on, more) => ({ id, data: 'page', name, on, own: null, tile: { color, effects: { ...rest, ...more }, zoom: 1 } });
  return [one('', 'Bez papieru', !p.on, {}), ...Object.entries(PAGES).map(([k, [name]]) => one(k, name, p.on && p.kind === k, { page: pageJson({ ...p, kind: k }) }))];
}
/** Klik drukuje zdjęcie na papierze, a w podświetlonym je z niego zdejmuje. */
function pickPage(kind) {
  const p = L.page;
  L.page = !kind || p.on && p.kind === kind ? { ...p, on: false } : { ...p, on: true, kind };
  relook();
}
/** Zdejmuje papier spod zdjęcia, które leży na tle. */
function dropPage() {
  L.page = { ...L.page, on: false };
  relook(L.note.on && !noteFrame(looked().effects) ? 'Papier zdjęty. Podpis potrzebuje papieru albo ramki, więc teraz go nie widać.' : '');
}
function backTiles() {
  const { color, effects } = looked(), { back: _, ...rest } = /** @type {any} */ (effects ?? { seed: L.seed });
  const c = L.card, one = (id, name, on, back, own = null) => ({ id, data: 'back', name, on, own, tile: { color, effects: { ...rest, ...back }, zoom: 1 } });
  return [one('', 'Bez tła', !c.on, {}), ...Object.entries(CARDS).map(([k, [name]]) => one(k, name, c.on && c.kind === k, { back: cardJson({ ...c, kind: k }) })),
    ...L.own.cards.map(({ id, name }) => one('card:' + id, name, c.on && c.kind === 'own' && c.own === id, { back: cardJson({ ...c, kind: 'own', own: id }) }, ['card', String(id)]))];
}
/** Kafelek, który dodaje obrazek użytkownika. */
const addCell = () => `<span class="cell add" data-cell=""><button id="cardNew" title="Dodaj swój obrazek jako tło, na przykład zdjęcie papieru albo stołu"><span class="shot">${icon('plus')}</span><span class="name">Moja kartka</span></button></span>`;
/** Klik kładzie zdjęcie na kartce, a w podświetloną je zdejmuje. */
function pickBack(id) {
  const own = id.startsWith('card:') ? +id.slice(5) : 0, kind = own ? 'own' : id, c = L.card;
  L.card = !id || c.on && c.kind === kind && c.own === own ? { ...c, on: false } : { ...c, on: true, kind, own };
  relook();
}
/** Najdłuższy bok własnego obrazka. Kartka jest pod zdjęciem i w cieniu, więc więcej punktów nic nie daje. */
const CARD_SIDE = 2800;
/** Zapisuje obrazek jako własną kartkę i oddaje jej numer. Z niego korzysta też kolaż. */
async function sendCard(file) {
  const src = URL.createObjectURL(file), i = new Image();
  try {
    i.src = src;
    await i.decode().catch(() => { throw new Error('Tego pliku nie da się otworzyć jako obrazu.'); });
    const w = i.naturalWidth || 1000, h = i.naturalHeight || 1000, k = Math.min(1, CARD_SIDE / Math.max(w, h)), c = document.createElement('canvas'), g = c.getContext('2d');
    c.width = Math.max(1, Math.round(w * k)); c.height = Math.max(1, Math.round(h * k));
    g.fillStyle = '#fff'; g.fillRect(0, 0, c.width, c.height); g.drawImage(i, 0, 0, c.width, c.height);
    const jpg = await new Promise((r, no) => c.toBlob(b => b ? r(b) : no(new Error('Nie udało się przygotować obrazka.')), 'image/jpeg', .92));
    return await invoke('card_add', { name: file.name.replace(/\.[^.]*$/, ''), data: [...new Uint8Array(await jpg.arrayBuffer())] });
  } finally { URL.revokeObjectURL(src); }
}
async function addCard(file) {
  const mine = L;
  L.wait = true; L.said = 'Dodaję tło…'; drawLight();
  try {
    const id = await sendCard(file);
    await readOwn(mine);
    if (L !== mine) return;
    L.wait = false; L.said = '';
    if (!(L.card.on && L.card.own === id)) pickBack('card:' + id); else drawLight();
    showPicked();
  } catch (e) { report('tło: ' + e); if (L === mine) { L.wait = false; L.said = String(e.message ?? e); drawLight(); } }
}
$('cardFile').addEventListener('change', e => { const f = e.target.files[0]; e.target.value = ''; if (f && L) addCard(f); });
/** Zmienia tę warstwę, która jest otwarta. */
function changeCard(change, sheet = true) { const { at } = LAYERS[L.kind]; L[at] = { ...L[at], ...change }; L.said = ''; drawLight(); previewLight(); if (sheet) drawSheet(); }
function slideCard(k, v) { changeCard(k in CARD_SLIDES ? { [k]: v } : { old: { ...L[LAYERS[L.kind].at].old, [k]: v } }, false); }
const cardStart = k => (CARD_SLIDES[k] ?? CARD_FLAWS[k]).at(-1);

function backPanel(box) {
  const at = L.kind, { slides, name: layer } = LAYERS[at], paper = at === 'page', c = L[LAYERS[at].at], slide = (k, name, a, b, step, tip = '') => `<div class="slide" title="${tip && tip + '. '}Dwa kliknięcia wracają do początku."><label for="${at}-${k}"><span>${name}</span><b id="${at}-${k}-text"></b></label><input id="${at}-${k}"${a < 0 ? '' : ' class="zero"'} type="range" min="${a}" max="${b}" step="${step}"></div>`;
  // na stronie leksykonu suwak zmienia szerokość druku, a kształt zależy od haseł
  const leaf = paper && L.note.on && L.note.form === 'lexicon', shapes = leaf ? { ...CARD_SHAPES, photo: 'Jak książka' } : CARD_SHAPES;
  const seg = (data, all, label) => `<div class="seg" role="group" aria-label="${label}">${Object.entries(all).map(([k, t]) => `<button data-${data}="${k}">${t}</button>`).join('')}</div>`;
  $('colorPick').textContent = !c.on ? layer : (paper ? PAGES[c.kind] : cardNames(c.kind))?.[1] ?? cardName(c);
  $('colorAbout').textContent = L.said || (paper ? c.on ? 'Zdjęcie jest wydrukowane na tej stronie, więc faktura i plamy papieru przechodzą przez farbę.' : 'Wydrukuj zdjęcie na papierze, jak w książce. Wybierz papier na pasku.'
    : c.on ? L.page.on ? `Cała strona leży na tle i rzuca na nie cień. Zdjęcie ma pod sobą ${PAGES[L.page.kind][1].toLowerCase()}.` : 'Zdjęcie leży na tle i rzuca na nie cień.' : 'Połóż na czymś zdjęcie albo całą zadrukowaną stronę. Wybierz tło na pasku.');
  if (!c.on) return put(box, '');
  put(box, `${!paper && L.page.on ? '<div class="only"><button id="pageOff" class="soft" title="Zostanie samo tło, a na nim zdjęcie">Zdejmij papier</button></div>' : ''}${seg('backshape', shapes, 'Kształt kartki')}${slides.filter(k => k !== 'turn' || !leaf).map(k => { const [t] = CARD_SLIDES[k], [a, b, s] = k === 'turn' && paper ? PAGE_TURN : CARD_SLIDES[k].slice(1); return slide(k, leaf ? 'Szerokość druku' : t, a, b, s); }).join('')}<hr>
    <div><h3>Niedoskonałości ${paper ? 'papieru' : 'tła'}</h3><p class="dim">${paper ? 'Widać je także na zdjęciu, bo jest częścią strony.' : 'Dotyczą tylko tła. Efekty zdjęcia ustawiasz osobno.'}</p></div>${Object.entries(CARD_FLAWS).map(([k, [t]]) => slide(k, t, 0, 1, .01, FLAW_TIPS[k])).join('')}<button id="backRandom" class="soft" title="Wylosuj inne plamy i zagięcia">${icon('again')}Inny układ</button>`);
  $('backRandom').disabled = !isWorn(c);
  for (const i of box.querySelectorAll('input')) { const k = i.id.slice(at.length + 1), v = c[k] ?? c.old[k]; i.value = v; $(i.id + '-text').textContent = cardText(k, v); }
  for (const b of box.querySelectorAll('[data-backshape]')) b.setAttribute('aria-pressed', b.dataset.backshape === c.shape);
}
/** Klik w panelu tła. Zwraca prawdę, gdy to było coś stąd. */
function clickBack(b) {
  const d = b.dataset;
  if ('back' in d) pickBack(d.back);
  else if ('page' in d) pickPage(d.page);
  else if (b.id === 'pageOff') dropPage();
  else if (b.id === 'cardNew') $('cardFile').click();
  else if (d.backshape) changeCard({ shape: d.backshape });
  else if (b.id === 'backRandom') { const { old } = L[LAYERS[L.kind].at]; changeCard({ old: { ...old, layout: old.layout + 1 } }); }
  else return false;
  return true;
}
/** Zmiany papieru albo tła jako kroki historii: [[nazwa, szczegół]]. */
function cardSteps(a, b, at) {
  const { name: layer, off, slides } = LAYERS[at], called = at === 'page' ? pageName : cardName;
  if (a.on !== b.on) return [[b.on ? `${layer}: ${called(b)}` : off, b.on ? at === 'page' ? 'włączony' : 'włączone' : 'zamiast: ' + called(a)]];
  if (!b.on) return [];
  const out = [], name = (all, x, y) => `${all[x]} → ${all[y]}`;
  if (a.kind !== b.kind || a.own !== b.own) out.push([`${layer}: ${called(b)}`, 'zamiast: ' + called(a)]);
  if (a.shape !== b.shape) out.push([at === 'page' ? 'Kształt papieru' : 'Kształt tła', name(CARD_SHAPES, a.shape, b.shape)]);
  for (const k of slides) if (a[k] !== b[k]) out.push([`${layer}: ${CARD_SLIDES[k][0].toLowerCase()}`, `${cardText(k, a[k])} → ${cardText(k, b[k])}`]);
  if (a.old.layout !== b.old.layout) out.push([layer, 'inny układ']);
  for (const k in CARD_FLAWS) if (a.old[k] !== b.old[k]) out.push([`${layer}: ${CARD_FLAWS[k][0].toLowerCase()}`, `${cardText(k, a.old[k])} → ${cardText(k, b.old[k])}`]);
  return out;
}

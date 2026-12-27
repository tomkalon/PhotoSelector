'use strict';
/** Tło w Korekcie: kartka, na której leży zdjęcie razem z ramką. Jej wady nie zależą od efektów zdjęcia. */
/** Kartka: [nazwa na pasku, pełna nazwa]. */
const CARDS = { white: ['Biała', 'Biała kartka'], cream: ['Kremowa', 'Kremowa kartka'], notebook: ['Zeszyt', 'Kartka z zeszytu'], cardboard: ['Karton', 'Szary karton'], album: ['Album', 'Czarna karta albumu'] };
const CARD_SHAPES = { photo: 'Jak zdjęcie', square: 'Kwadrat', portrait: '4:5' };
/** Suwaki: [nazwa, od, do, krok, na start]. */
const CARD_SLIDES = { size: ['Wielkość zdjęcia', .4, .95, .01, .75], turn: ['Obrót', -15, 15, .5, 0], shade: ['Cień', 0, 1, .01, .55] };
const CARD_FLAWS = { yellow: ['Pożółknięcie', .45], texture: ['Plamy i faktura', .6], wear: ['Zagięcia', .6] };
Object.assign(ICONS, { page: 'M6 4h12v11l-5 5H6zM18 15h-5v5' });

/** Tło z zapisu jako stan okna. Wyłączone pamięta swoje ustawienia, tak jak efekty. */
const cardState = b => ({ on: !!b, own: 0, kind: 'white', shape: 'photo', size: .75, turn: 0, shade: .55, ...b, worn: !!b?.old, old: { yellow: .45, texture: .6, wear: .6, layout: 0, ...b?.old } });
/** Tło tak, jak rozumie je silnik. */
const cardJson = ({ on: _, own, worn, old, ...c }) => ({ ...c, ...(c.kind === 'own' && { own }), ...(worn && { old }) });
const cardName = c => CARDS[c.kind]?.[0] ?? L?.own.cards.find(x => x.id === c.own)?.name ?? 'Moja kartka';
const cardText = (k, v) => k === 'turn' ? `${sign(v)}${String(Math.abs(v)).replace('.', ',')}°` : Math.round(v * 100) + '%';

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
function changeCard(change, sheet = true) { L.card = { ...L.card, ...change }; L.said = ''; drawLight(); previewLight(); if (sheet) drawSheet(); }
function slideCard(k, v) { changeCard(k in CARD_SLIDES ? { [k]: v } : { old: { ...L.card.old, [k]: v } }, false); }
const cardStart = k => (CARD_SLIDES[k] ?? CARD_FLAWS[k]).at(-1);

function backPanel(box) {
  const c = L.card, slide = (k, name, a, b, step) => `<div class="slide" title="Dwa kliknięcia wracają do początku."><label for="back-${k}"><span>${name}</span><b id="back-${k}-text"></b></label><input id="back-${k}"${a < 0 ? '' : ' class="zero"'} type="range" min="${a}" max="${b}" step="${step}"></div>`;
  const seg = (data, all, label) => `<div class="seg" role="group" aria-label="${label}">${Object.entries(all).map(([k, t]) => `<button data-${data}="${k}">${t}</button>`).join('')}</div>`;
  $('colorPick').textContent = !c.on ? 'Tło' : CARDS[c.kind]?.[1] ?? cardName(c);
  $('colorAbout').textContent = L.said || (c.on ? 'Zdjęcie leży na kartce i rzuca na nią cień.' : 'Połóż zdjęcie na kartce, razem z jego ramką i efektami. Wybierz kartkę na pasku.');
  if (!c.on) return put(box, '');
  put(box, `${seg('backshape', CARD_SHAPES, 'Kształt kartki')}${Object.entries(CARD_SLIDES).map(([k, [t, a, b, s]]) => slide(k, t, a, b, s)).join('')}<hr>
    <div><h3>Stan kartki</h3><p class="dim">Dotyczy tylko tła. Efekty zdjęcia ustawiasz osobno.</p></div>${seg('backworn', { clean: 'Czysta', worn: 'Z wadami' }, 'Stan kartki')}
    ${c.worn ? `${Object.entries(CARD_FLAWS).map(([k, [t]]) => slide(k, t, 0, 1, .01)).join('')}<button id="backRandom" class="soft" title="Wylosuj inne plamy i zagięcia">${icon('again')}Inny układ wad</button>` : ''}`);
  for (const i of box.querySelectorAll('input')) { const k = i.id.slice(5), v = c[k] ?? c.old[k]; i.value = v; $(i.id + '-text').textContent = cardText(k, v); }
  for (const b of box.querySelectorAll('[data-backshape]')) b.setAttribute('aria-pressed', b.dataset.backshape === c.shape);
  for (const b of box.querySelectorAll('[data-backworn]')) b.setAttribute('aria-pressed', (b.dataset.backworn === 'worn') === c.worn);
}
/** Klik w panelu tła. Zwraca prawdę, gdy to było coś stąd. */
function clickBack(b) {
  const d = b.dataset;
  if ('back' in d) pickBack(d.back);
  else if (b.id === 'cardNew') $('cardFile').click();
  else if (d.backshape) changeCard({ shape: d.backshape });
  else if (d.backworn) changeCard({ worn: d.backworn === 'worn' });
  else if (b.id === 'backRandom') changeCard({ old: { ...L.card.old, layout: L.card.old.layout + 1 } });
  else return false;
  return true;
}
/** Zmiany tła jako kroki historii: [[nazwa, szczegół]]. */
function cardSteps(a, b) {
  if (a.on !== b.on) return [[b.on ? 'Tło: ' + cardName(b) : 'Bez tła', b.on ? 'włączone' : 'zamiast: ' + cardName(a)]];
  if (!b.on) return [];
  const out = [], name = (all, x, y) => `${all[x]} → ${all[y]}`;
  if (a.kind !== b.kind || a.own !== b.own) out.push(['Tło: ' + cardName(b), 'zamiast: ' + cardName(a)]);
  if (a.shape !== b.shape) out.push(['Kształt tła', name(CARD_SHAPES, a.shape, b.shape)]);
  for (const k in CARD_SLIDES) if (a[k] !== b[k]) out.push([`Tło: ${CARD_SLIDES[k][0].toLowerCase()}`, `${cardText(k, a[k])} → ${cardText(k, b[k])}`]);
  if (a.worn !== b.worn) out.push(['Stan kartki', b.worn ? 'z wadami' : 'czysta']);
  else if (b.worn) {
    if (a.old.layout !== b.old.layout) out.push(['Tło', 'inny układ wad']);
    for (const k in CARD_FLAWS) if (a.old[k] !== b.old[k]) out.push([`Tło: ${CARD_FLAWS[k][0].toLowerCase()}`, `${cardText(k, a.old[k])} → ${cardText(k, b.old[k])}`]);
  }
  return out;
}

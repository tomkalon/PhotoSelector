'use strict';
/** Okna kolażu: wybór zdjęć z sesji i zapis gotowego pliku. */

/* Wybór zdjęć */
/** @type {any} */
let KP = null;
/** `one`: jedno zdjęcie zamiast innego. `use` dostaje wybrane zdjęcia. */
function openKolPick({ s, title, use, go = null, one = false }) {
  KP = { s: session(s?.id) ?? B.sessions.find(x => !x.offline), use, go, one, on: new Set() };
  if (!KP.s) return;
  $('kolPickTitle').textContent = title;
  $('kolPickFrom').innerHTML = [...B.sessions].filter(x => !x.offline).sort((a, b) => b.end - a.end).map(x => `<option value="${x.id}">${esc(x.name)}</option>`).join('');
  $('kolPickFrom').value = KP.s.id;
  fillKolPick();
  $('kolPick').showModal();
}
/** Zdjęcia, z których można zrobić kolaż: bez odrzuconych i bez innych kolaży. */
const fitForCollage = s => s.photos.filter(p => p.mark !== 'drop' && !p.collage);
function fillKolPick() {
  const list = fitForCollage(KP.s);
  $('kolPickList').innerHTML = list.map(p => `<button data-p="${p.id}" aria-pressed="false" aria-label="${esc(p.name)}" title="${esc(p.name)}"><img loading="lazy" decoding="async" alt="" src="${pic(p)}"><i>${icon('keep')}</i></button>`).join('') || '<p class="dim">W tej sesji nie ma zdjęć do kolażu.</p>';
  $('kolPickList').scrollTop = 0;
  drawKolPick();
}
function drawKolPick() {
  const n = KP.on.size;
  for (const b of $('kolPickList').querySelectorAll('[data-p]')) b.setAttribute('aria-pressed', KP.on.has(+b.dataset.p));
  $('kolPickOf').textContent = KP.one ? 'Kliknij zdjęcie, które ma zająć to miejsce.' : n ? `Zaznaczone: ${n}` : 'Kliknij zdjęcia w kolejności, w jakiej mają leżeć.';
  $('kolPickGo').hidden = KP.one;
  $('kolPickGo').disabled = !n;
  $('kolPickGo').textContent = KP.go && n ? KP.go(n) : 'Zrób kolaż';
}
$('kolPick').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b || !KP) return;
  if (b.id === 'kolPickClose') return $('kolPick').close();
  const done = ids => { const { use } = KP, list = ids.map(id => B.byId.get(id)).filter(Boolean); $('kolPick').close(); if (list.length) use(list); };
  if (b.id === 'kolPickGo') return done([...KP.on]);
  if (!b.dataset.p) return;
  const id = +b.dataset.p;
  if (KP.one) return done([id]);
  if (!KP.on.delete(id)) KP.on.add(id);
  drawKolPick();
});
$('kolPickFrom').addEventListener('change', e => { const s = session(e.target.value); if (s && KP) { KP.s = s; fillKolPick(); } });
$('kolPick').addEventListener('close', () => { if (!$('kolPick').open) KP = null; });
/** Kolaż ze zdjęć jednej sesji, wybranych w okienku. */
const collageFrom = s => openKolPick({ s, title: 'Zrób kolaż', go: n => `Zrób kolaż (${n})`, use: openCollage });

/* Zapis */
/** Wielkości: [nazwa, dłuższy bok, do czego]. */
const KOL_SIDES = { print: ['Do druku', 6000], middle: ['Średni', 3000], phone: ['Na telefon', 2048] };
/** @type {any} */
let KS = null;
function openKolSave() {
  const home = session(KO.home?.id), free = home && !home.offline, clear = KO.ground.kind === 'clear', places = reachable();
  KS = { to: KO.old ? 'replace' : clear || !free ? 'desktop' : 'session', name: KO.old ? KO.old.name : `Kolaż, ${KO.home?.name ?? 'moje zdjęcia'}`.slice(0, 100), kind: clear ? KO.kind : 'jpg', side: 'print', home: free ? home : null,
    fresh: false, target: null, folder: '', place: places.includes(B.lastPlace) ? B.lastPlace : places.includes(B.main) ? B.main : home?.dir || places[0] || null, spot: '', said: '', wait: false };
  $('kolName').value = KS.name;
  $('kolFolder').value = '';
  drawKolSave();
  $('kolSave').showModal();
  drawKolSmall().catch(e => report('podgląd kolażu: ' + e));
}
/** Podgląd w okienku to ta sama kartka, tylko mniejsza. */
async function drawKolSmall() {
  const box = $('kolSmall'), page = kol('.kSheet').cloneNode(true), k = Math.min(340 / KO.w, 260 / KO.h);
  page.style.cssText = `width:${KO.w}px;height:${KO.h}px;transform:scale(${k});transform-origin:0 0`;
  box.style.width = KO.w * k + 'px'; box.style.height = KO.h * k + 'px';
  box.replaceChildren(page);
}
const inSession = d => ['session', 'other', 'replace'].includes(d.to);
/** Rozmiar gotowego pliku. Przycięty do zdjęć ma inne proporcje, więc podajemy tylko dłuższy bok. */
function kolSize(d) {
  const long = KOL_SIDES[d.side][1], [w, h] = KO.ratio >= 1 ? [long, Math.round(long / KO.ratio)] : [Math.round(long * KO.ratio), long], cm = v => Math.floor(v / 300 * 2.54);
  if (KO.ground.kind === 'clear' && KO.ground.trim && !inSession(d) && d.kind !== 'jpg') return `Dłuższy bok ${long} px`;
  return `${w} × ${h} px${d.side === 'phone' ? ', w sam raz do wysłania' : `, wydruk do ${cm(w)} × ${cm(h)} cm`}`;
}
function drawKolSave() {
  const d = KS; if (!d) return;
  const clear = KO.ground.kind === 'clear', own = inSession(d), row = (to, i, title, text) => `<button data-to="${to}" aria-pressed="${d.to === to}">${icon(i)}<span><b>${esc(title)}</b><small>${esc(text)}</small></span>${d.to === to ? icon('keep') : ''}</button>`;
  $('kolSmall').classList.toggle('white', clear && (own || d.kind === 'jpg'));
  put($('kolWhere'), [KO.old && row('replace', 'turn2', 'Zastąp ten kolaż', 'Poprzednia wersja trafi do Kosza Windows'), d.home && row('session', 'collage', 'Ta sesja', d.home.name), row('other', 'dir', 'Inna sesja z biblioteki', 'Wybierz z listy albo załóż nową'), row('desktop', 'desk', 'Pulpit', 'Zwykły plik, na przykład do wysłania'), row('folder', 'add', 'Inne miejsce…', d.spot ? farName(d.spot) : 'Dowolny folder albo pendrive, przez okno Windows')].filter(Boolean).join(''));
  $('kolOther').hidden = d.to !== 'other';
  $('kolOld').setAttribute('aria-pressed', !d.fresh); $('kolNew').setAttribute('aria-pressed', d.fresh);
  $('kolFresh').hidden = !d.fresh;
  put($('kolTargets'), d.to !== 'other' ? '' : d.fresh ? placeButtons(d.place) : targetButtons(d.target));
  $('kolName').disabled = d.to === 'replace';
  for (const b of $('kolKind').children) { const jpg = b.dataset.kind === 'jpg'; b.setAttribute('aria-pressed', (own ? 'jpg' : d.kind) === b.dataset.kind); b.disabled = own && !jpg; }
  for (const b of $('kolSide').children) b.setAttribute('aria-pressed', b.dataset.kolside === d.side);
  $('kolSize').textContent = kolSize(d);
  const white = clear && (own || d.kind === 'jpg');
  $('kolText').textContent = white ? 'JPG nie ma przezroczystości, więc tło będzie białe. Przezroczyste zapiszesz jako PNG albo WebP na pulpicie lub w innym miejscu.' : own ? 'Oryginały się nie zmienią. W sesji kolaż jest zawsze plikiem JPG i możesz go później poprawić.' : 'Oryginały się nie zmienią. Kolaż spoza biblioteki jest zwykłym plikiem i program go nie pokaże.';
  $('kolSaid').textContent = d.said; $('kolSaid').hidden = !d.said;
  const name = $('kolName').value.trim(), ready = d.to === 'replace' || !!name && (d.to !== 'other' || (d.fresh ? !!d.folder.trim() && !!d.place : d.target != null)) && (d.to !== 'folder' || !!d.spot);
  $('kolGo').disabled = !ready || d.wait; $('kolClip').disabled = d.wait;
}
const kolAim = d => ({ session: () => ({ to: 'session', id: d.home.id }), other: () => d.fresh ? { to: 'fresh', place: d.place, folder: d.folder.trim() } : { to: 'session', id: d.target }, desktop: () => ({ to: 'desktop' }), folder: () => ({ to: 'folder', path: d.spot }), replace: () => ({ to: 'replace', id: KO.old.id }) })[d.to]();
async function pickKolSpot() {
  const d = KS;
  if (d.wait) return;
  d.wait = true;
  try { const path = await invoke('outside_pick', { title: 'Gdzie zapisać kolaż?' }); if (path) Object.assign(d, { spot: path, to: 'folder' }); } catch (e) { d.said = String(e?.message ?? e); } finally { d.wait = false; }
  if (KS === d) drawKolSave();
}
async function sendKolage() {
  const d = KS, ids = KO.prints.map(q => q.p.id), order = { collage: collageJson(), ids, aim: kolAim(d), name: $('kolName').value.trim(), kind: inSession(d) ? 'jpg' : d.kind, side: KOL_SIDES[d.side][1] };
  d.wait = true; d.said = ''; drawKolSave();
  try {
    const r = await overBox('kolSave', () => busyMany('Zapisuję kolaż, gotowe zdjęcia', ids.length, () => invoke('collage_save', { order })));
    d.wait = false; $('kolSave').close();
    if (d.to === 'other' && d.fresh) B.lastPlace = d.place;
    await leaveCollage(true);
    B.picked.clear();
    B.sent = { text: `Kolaż „${r.name}” jest ${r.listed ? `w sesji „${r.folder}”` : d.to === 'desktop' ? 'na pulpicie' : `w folderze „${r.folder}”`}, ${mb(r.bytes)}`, show: () => showKolage(r) };
    renderLib();
    if (r.listed) await again();
  } catch (e) { d.wait = false; d.said = String(e?.message ?? e); report('zapis kolażu: ' + d.said); if (KS === d) drawKolSave(); }
}
/** Kolaż z biblioteki otwiera się na całym oknie, a zwykły plik widać w jego folderze. */
function showKolage(r) {
  const p = r.listed && B.photos.filter(p => p.collage && stemOf(p.name) === stemOf(r.name) && p.s.name === r.folder).at(-1);
  if (!p) return invoke('collage_show').catch(showError);
  B.view = 'photos'; B.f = {}; renderLib(); jump(p.s); openLook(p.id);
}
async function clipKolage() {
  const d = KS, ids = KO.prints.map(q => q.p.id);
  d.wait = true; d.said = ''; drawKolSave();
  try {
    const bytes = await overBox('kolSave', () => busyMany('Przygotowuję kolaż, gotowe zdjęcia', ids.length, () => invoke('collage_clip', { collage: collageJson(), ids, name: $('kolName').value.trim(), kind: KO.ground.kind === 'clear' ? KO.kind : d.kind, side: KOL_SIDES[d.side][1] })));
    d.said = `Kolaż jest w schowku, ${mb(bytes)}. Wklej go klawiszami Ctrl+V.`;
  } catch (e) { d.said = String(e?.message ?? e); report('schowek: ' + d.said); }
  d.wait = false;
  if (KS === d) drawKolSave();
}
/** Postęp ma być widoczny nad otwartym okienkiem, a nie pod nim. */
async function overBox(id, f) {
  const box = $('busy'), home = box.parentNode;
  $(id).append(box);
  try { return await f(); } finally { home.append(box); }
}
$('kolSave').addEventListener('click', e => {
  const b = e.target.closest('button'), d = KS; if (!b || !d || b.disabled || b.id === 'busyStop') return;
  if (b.id === 'kolNo') return $('kolSave').close();
  if (b.id === 'kolGo') return sendKolage();
  if (b.id === 'kolClip') return clipKolage();
  d.said = '';
  if (b.dataset.to === 'folder') return pickKolSpot();
  if (b.dataset.to) d.to = b.dataset.to;
  else if (b.id === 'kolOld' || b.id === 'kolNew') d.fresh = b.id === 'kolNew';
  else if (b.dataset.target) d.target = +b.dataset.target;
  else if (b.dataset.into) d.place = b.dataset.into;
  else if (b.dataset.kind) { d.kind = b.dataset.kind; if (d.kind !== 'jpg') KO.kind = d.kind; }
  else if (b.dataset.kolside) d.side = b.dataset.kolside;
  drawKolSave();
});
$('kolSave').addEventListener('input', e => { if (!KS) return; if (e.target.id === 'kolFolder') KS.folder = e.target.value; KS.said = ''; drawKolSave(); });
$('kolSave').addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.tagName === 'INPUT') { e.preventDefault(); if (!$('kolGo').disabled) sendKolage(); } });
$('kolSave').addEventListener('cancel', e => { if (KS?.wait) e.preventDefault(); });
$('kolSave').addEventListener('close', () => { if ($('kolSave').open) return; if (KS?.wait) return $('kolSave').showModal(); KS = null; $('kolSmall').replaceChildren(); if (KO) drawKolPanel(); });

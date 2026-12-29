'use strict';
/**
 * Pasek kafelków w Korekcie: foldery, kolejność i wysokość. Folder to belka z nazwą nad swoimi kafelkami. Zwinięty
 * zajmuje miejsce jednego kafelka i pokazuje, co jest w środku. Bez folderów pasek jest jednym rzędem.
 */
Object.assign(ICONS, {
  folders: 'M4 8V6.500A1.500 1.500 0 0 1 5.500 5h4l2 2.500h7A1.500 1.500 0 0 1 20 9v8.500a1.500 1.500 0 0 1-1.500 1.500h-13A1.500 1.500 0 0 1 4 17.500z',
  folderNew: 'M4 8V6.500A1.500 1.500 0 0 1 5.500 5h4l2 2.500h7A1.500 1.500 0 0 1 20 9v8.500a1.500 1.500 0 0 1-1.500 1.500h-13A1.500 1.500 0 0 1 4 17.500zM12 10.500v5.500M9.250 13.250h5.500',
  shorter: 'M5 5h14M12 9v10M8 15l4 4 4-4', taller: 'M5 19h14M12 15V5M8 9l4-4 4 4', pencil: 'M5 19l1-4L16 5l3 3L9 18zM14 7l3 3',
});
const LOOSE = 'Bez folderu';

/** Kafelki w folderach: [{ n, name, shut, tiles }]. `n` -1 to te, które do żadnego nie należą. */
function folded(tiles) {
  const { list, rest } = S.folders[shelfKey()], by = new Map(tiles.map(t => [t.id, t]));
  const all = list.map((f, n) => ({ n, name: f.name, shut: !!f.shut, tiles: f.ids.map(id => by.get(id)).filter(Boolean) }));
  const taken = new Set(all.flatMap(f => f.tiles)), loose = tiles.filter(t => !taken.has(t));
  return loose.length ? [...all, { n: -1, name: LOOSE, shut: rest, tiles: loose }] : all;
}
const folderOf = id => S.folders[shelfKey()].list.find(f => f.ids.includes(id))?.name;
const lit = t => t.tick ? !!L.fx[t.tick]?.on : t.on;

/** Miniatura z arkusza. Na wysokość mieści się cała, a z boków może być przycięta. */
const shotOf = p => `50% ${p.n > 1 ? p.i / (p.n - 1) * 100 : 0}%/auto ${p.n * 100}% no-repeat url(${p.src})`;
const cellHtml = t => `<span class="cell" data-cell="${esc(t.id)}"><button data-${t.data}="${esc(t.id)}" title="${esc(t.name)}${t.id ? `${!S.grouped && folderOf(t.id) ? ` (folder ${esc(folderOf(t.id))})` : ''}. Przeciągnij, żeby zmienić miejsce` : ''}"><span class="shot" data-at="${esc(t.id)}"></span><span class="name">${esc(t.name)}</span></button>${t.own ? `<button data-forget="${esc(t.own[1])}" data-what="${t.own[0]}" title="Usuń ${WHAT[t.own[0]][1]} z programu" aria-label="Usuń ${WHAT[t.own[0]][1]} ${esc(t.name)}">${icon('drop')}</button>` : ''}${t.tick ? `<button class="tick" data-tick="${t.tick}" role="checkbox" aria-label="${esc(t.name)}" title="Włącz albo wyłącz, bez utraty ustawień">${icon('keep')}</button>` : ''}</span>`;
function foldHtml(f) {
  const n = f.tiles.length, on = f.tiles.filter(lit).length, open = !f.shut;
  const inside = !n ? '<p class="none">Przeciągnij tu kafelki</p>' : open ? f.tiles.map(cellHtml).join('')
    : `<button class="pile${on ? ' on' : ''}" data-fold="${f.n}" title="Otwórz folder: ${esc(f.tiles.map(t => t.name).join(', '))}"><span class="shots">${f.tiles.slice(0, 4).map(t => `<i data-at="${esc(t.id)}"></i>`).join('')}</span><span class="name">${pl(n, 'kafelek', 'kafelki', 'kafelków')}</span></button>`;
  return `<div class="fold${open ? '' : ' shut'}${n ? '' : ' empty'}" data-n="${f.n}" style="--n:${open && n || 1}"><div class="tab"><button data-fold="${f.n}" aria-expanded="${open}" title="${open ? 'Zwiń' : 'Rozwiń'} folder${f.n < 0 ? '' : '. Przeciągnij, żeby zmienić kolejność folderów'}">${icon('chevron')}<span>${esc(f.name)}</span></button>${f.n < 0 ? '' : `<button data-foldedit="${f.n}" title="Zmień nazwę i zawartość" aria-label="Zmień folder ${esc(f.name)}">${icon('pencil')}</button>`}</div><div class="in">${inside}</div></div>`;
}
/** „Bez stylu” i „Bez tła” stoją zawsze pierwsze, poza folderami. */
function stripHtml(all) {
  const last = L.kind === 'back' ? addCell() : '';
  if (!S.grouped) return all.map(cellHtml).join('') + last;
  const first = !all[0].id, out = first ? cellHtml(all[0]) : '', rest = folded(first ? all.slice(1) : all);
  // sama belka „Bez folderu” nic by nie mówiła
  return out + (rest.length === 1 && rest[0].n < 0 ? rest[0].tiles.map(cellHtml).join('') : rest.map(foldHtml).join('')) + last;
}
function drawView() {
  $('looks').classList.toggle('low', S.low); $('lookTiles').classList.toggle('grouped', S.grouped);
  put($('lookView'), `<button data-strip="grouped" aria-pressed="${S.grouped}" title="${S.grouped ? 'Pokaż wszystko w jednym rzędzie' : 'Pokaż w folderach'}">${icon('folders')}</button><button data-strip="new" title="Nowy folder">${icon('folderNew')}</button><button data-strip="low" title="${S.low ? 'Wyższy pasek' : 'Niższy pasek'}">${icon(S.low ? 'taller' : 'shorter')}</button><button id="addOpen" aria-expanded="${!!L.add}" aria-controls="addMenu" title="Wczytaj albo zapisz">${icon('plus')}</button>`);
  drawAdd();
}
/** Wybrany kafelek ma być widoczny po otwarciu paska i po zmianie widoku. */
function showPicked() { $('lookTiles').querySelector('[aria-pressed=true],.pile.on')?.scrollIntoView({ block: 'nearest', inline: 'nearest' }); }
/** Zapamiętuje, jak daleko przewinięto pasek. Każda półka ma własne miejsce, także po ponownym uruchomieniu. */
function keepStrip() {
  const strip = $('lookTiles'), kind = shelfKey();
  if (!strip.clientWidth) return;
  const x = L.aim?.kind === kind ? L.aim.x : Math.round(strip.scrollLeft);
  if ((S.strips[kind] ?? 0) !== x) { S.strips = { ...S.strips, [kind]: x }; remember(); }
}
/** Wraca do zapamiętanego miejsca. `show`: styl otwartego zdjęcia ma być widoczny, nawet gdy leży dalej. */
function openStrip(show = false) { L.aim = { kind: shelfKey(), x: S.strips[shelfKey()] ?? 0, show }; aimStrip(); }
/** Własne kafelki dochodzą chwilę później, więc pasek może jeszcze być za krótki. */
function aimStrip() {
  const { aim } = L, strip = $('lookTiles');
  if (!aim || aim.kind !== shelfKey() || !strip.clientWidth) return;
  strip.scrollLeft = aim.x;
  const there = Math.abs(strip.scrollLeft - aim.x) < 2;
  if (aim.show && strip.querySelector('.cell:not([data-cell=""]) [aria-pressed=true],.pile.on')) { showPicked(); L.aim = null; } else if (there) L.aim = null;
}
for (const t of ['wheel', 'pointerdown', 'keydown']) $('lookTiles').addEventListener(t, () => { if (L) L.aim = null; }, { passive: true });
function changeFolders(list, rest = S.folders[shelfKey()].rest) { S.folders = { ...S.folders, [shelfKey()]: { list, rest } }; remember(); drawLight(); }
function toggleFold(n) {
  const { list, rest } = S.folders[shelfKey()];
  if (n < 0) changeFolders(list, !rest); else changeFolders(list.map((f, i) => i === n ? { ...f, shut: !f.shut } : f));
  $('lookTiles').querySelector(`.fold[data-n="${n}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}
function clickStrip(b) {
  const d = b.dataset;
  if (d.fold) toggleFold(+d.fold);
  else if (d.foldedit) openFolder(+d.foldedit);
  else if (d.strip === 'new') openFolder(null);
  else if (d.strip) { S[d.strip] = !S[d.strip]; remember(); drawLight(); showPicked(); }
  else return false;
  return true;
}

/* Okno folderu: nazwa i zaznaczanie zawartości. To samo tworzy nowy folder. */
let FD = null;
function openFolder(n) {
  const f = S.folders[shelfKey()].list[n];
  FD = { n, picked: new Set(f?.ids ?? []) };
  $('folderTitle').textContent = f ? 'Folder' : 'Nowy folder';
  $('folderName').value = f?.name ?? '';
  $('folderDrop').hidden = !f;
  $('folderBox').showModal(); drawFolder();
  $('folderName').focus(); $('folderName').select();
}
const allTiles = () => lookTiles().filter(t => t.id);
function drawFolder() {
  const all = allTiles(), loose = all.filter(t => !folderOf(t.id)), own = S.folders[shelfKey()].list[FD.n];
  put($('folderAll'), all.map(t => { const at = folderOf(t.id); return `<button role="checkbox" data-pick="${esc(t.id)}" style="--q:${photoAspect(L.id).toFixed(4)}"><span class="shot"><i>${icon('keep')}</i></span><b>${esc(t.name)}</b><small>${at && at !== own?.name ? 'teraz: ' + esc(at) : ''}</small></button>`; }).join(''));
  for (const b of $('folderAll').children) {
    const p = L.tiles.get(b.dataset.pick);
    b.setAttribute('aria-checked', FD.picked.has(b.dataset.pick));
    b.querySelector('.shot').style.background = p ? shotOf(p) : '';
  }
  $('folderLoose').hidden = !loose.some(t => !FD.picked.has(t.id));
  $('folderLoose').textContent = `Zaznacz te bez folderu (${loose.length})`;
  $('folderCount').textContent = FD.picked.size ? `Zaznaczone: ${all.filter(t => FD.picked.has(t.id)).length}` : 'Kliknij kafelki, które mają w nim być.';
}
function saveFolder() {
  const { n, picked } = FD, list = S.folders[shelfKey()].list, was = list[n], name = $('folderName').value.trim().slice(0, 40) || was?.name || 'Nowy folder';
  // kafelki, których teraz nie ma, zostają na swoim miejscu, bo usunięty styl można jeszcze przywrócić
  const kept = (was?.ids ?? []).filter(id => picked.has(id)), ids = [...kept, ...allTiles().map(t => t.id).filter(id => picked.has(id) && !kept.includes(id))];
  const others = list.map((f, i) => i === n ? { ...f, name, ids } : { ...f, ids: f.ids.filter(id => !picked.has(id)) });
  S.grouped = true;
  $('folderBox').close();
  changeFolders(was ? others : [...others, { name, ids }]);
  $('lookTiles').querySelector(`.fold[data-n="${was ? n : list.length}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}
/** Usuwa sam folder. Kafelki zostają w pasku. */
function dropFolder() {
  const { list } = S.folders[shelfKey()], n = FD.n;
  $('folderBox').close();
  L.gone = { what: 'folder', name: list[n].name, kind: shelfKey(), was: list };
  changeFolders(list.filter((_, i) => i !== n));
  drawGone(); keepGone();
}
$('folderBox').addEventListener('click', e => {
  e.stopPropagation();
  const b = e.target.closest('button');
  if (e.target === $('folderBox') || b?.id === 'folderNo') return $('folderBox').close();
  if (!b) return;
  if (b.dataset.pick) { if (!FD.picked.delete(b.dataset.pick)) FD.picked.add(b.dataset.pick); drawFolder(); }
  else if (b.id === 'folderLoose') { for (const t of allTiles()) if (!folderOf(t.id)) FD.picked.add(t.id); drawFolder(); }
  else if (b.id === 'folderYes') saveFolder();
  else if (b.id === 'folderDrop') dropFolder();
});
$('folderName').addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); saveFolder(); } });

/** Lista z `id` wstawionym przed `next` albo na końcu. */
function placeIn(ids, id, next) {
  const out = ids.filter(i => i !== id), at = next == null ? -1 : out.indexOf(next);
  out.splice(at < 0 ? out.length : at, 0, id);
  return out;
}
function moveTile(id, n, next) {
  const { list } = S.folders[shelfKey()], all = allTiles().map(t => t.id);
  if (!S.grouped || n < 0) S.order = { ...S.order, [shelfKey()]: placeIn(all, id, next) };
  if (!S.grouped) { remember(); return drawLight(); }
  changeFolders(list.map((f, i) => i === n ? { ...f, ids: placeIn(f.ids, id, next) } : { ...f, ids: f.ids.filter(x => x !== id) }));
}
/** `to`: przed którym folderem stanie, licząc bez niego. */
function moveFolder(n, to) {
  const list = [...S.folders[shelfKey()].list], [f] = list.splice(n, 1);
  list.splice(to, 0, f);
  changeFolders(list);
}

/**
 * Przeciąganie kafelków i folderów. Kreska pokazuje, gdzie to stanie, a kolejność zmienia się dopiero po puszczeniu,
 * więc nowa miniatura ani odświeżenie paska niczego nie zepsują.
 */
$('looks').addEventListener('pointerdown', e => {
  const strip = $('lookTiles'), tab = e.target.closest('.tab [data-fold]'), cell = e.target.closest('.cell'), grip = e.target.closest('[data-look],[data-fx],[data-preset],[data-page],[data-note],[data-back]');
  if (e.button || e.pointerType === 'touch' || !L || L.wait) return;
  const mine = L, kind = L.kind, held = tab ? tab.closest('.fold') : grip && cell;
  if (!held || (tab ? held.dataset.n < 0 : !held.dataset.cell)) return;
  const begin = e.clientX + strip.scrollLeft, mark = document.createElement('i');
  mark.className = 'mark';
  let x = e.clientX, moving = false, frame = 0, drop = null;
  const mid = el => { const r = el.getBoundingClientRect(); return r.left + r.width / 2; };
  /** Pierwszy element za kursorem i miejsce kreski. */
  const among = els => {
    const next = els.find(el => mid(el) > x), last = els.at(-1);
    return [next, next ? next.getBoundingClientRect().left : last ? last.getBoundingClientRect().right : null, next ? -1 : 1];
  };
  const place = () => {
    held.style.translate = `${x + strip.scrollLeft - begin}px`;
    for (const f of strip.querySelectorAll('.into')) f.classList.remove('into');
    let at, side;
    if (tab) {
      const all = [...strip.querySelectorAll('.fold')].filter(f => f !== held && f.dataset.n >= 0), [next, px, s] = among(all);
      drop = { to: next ? all.indexOf(next) : all.length }; at = px; side = s;
    } else {
      const folds = [...strip.querySelectorAll('.fold')], far = f => { const r = f.getBoundingClientRect(); return Math.max(r.left - x, x - r.right, 0); };
      const fold = folds.sort((a, b) => far(a) - far(b))[0], n = fold ? +fold.dataset.n : -1;
      const cells = [...(fold ?? strip).querySelectorAll('.cell')].filter(c => c !== held && c.dataset.cell), [next, px, s] = among(cells);
      drop = { n, next: next?.dataset.cell ?? null }; at = px; side = s;
      if (fold && fold !== held.closest('.fold')) fold.classList.add('into');
      if (fold && !cells.length) at = null;
    }
    mark.hidden = at == null;
    if (at != null) mark.style.left = `${at - strip.getBoundingClientRect().left + strip.scrollLeft + side * 6 - 1.5}px`;
  };
  // przy brzegu pasek sam się przewija
  const roll = () => {
    const r = strip.getBoundingClientRect(), by = x < r.left + 40 ? -9 : x > r.right - 40 ? 9 : 0, max = strip.scrollWidth - strip.clientWidth;
    if (by && L === mine) { strip.scrollLeft = Math.max(0, Math.min(max, strip.scrollLeft + by)); place(); }
    frame = requestAnimationFrame(roll);
  };
  const move = e => {
    x = e.clientX;
    if (!moving) {
      if (Math.abs(x + strip.scrollLeft - begin) < 7) return;
      moving = true; strip.setPointerCapture(e.pointerId); strip.classList.add('drag'); held.classList.add('held'); strip.append(mark);
      frame = requestAnimationFrame(roll);
    }
    place();
  };
  const stop = e => {
    removeEventListener('pointermove', move); removeEventListener('pointerup', stop); removeEventListener('pointercancel', stop);
    if (!moving) return;
    cancelAnimationFrame(frame); mark.remove(); strip.classList.remove('drag'); held.classList.remove('held'); held.style.translate = '';
    for (const f of strip.querySelectorAll('.into')) f.classList.remove('into');
    // puszczenie kafelka to nie kliknięcie
    const hush = e => { e.stopPropagation(); e.preventDefault(); };
    addEventListener('click', hush, { capture: true, once: true }); setTimeout(() => removeEventListener('click', hush, true));
    if (e.type === 'pointercancel' || !drop || L !== mine || L.kind !== kind || !held.isConnected) return;
    if (tab) moveFolder(+held.dataset.n, drop.to); else moveTile(held.dataset.cell, drop.n, drop.next);
  };
  addEventListener('pointermove', move); addEventListener('pointerup', stop); addEventListener('pointercancel', stop);
});

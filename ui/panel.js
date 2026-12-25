'use strict';
/**
 * Panel oceny i informacji. Wysoki przewija się w miejscu, niski pokazuje skrót, a przycisk wyjmuje go do okna,
 * które można przesuwać i zmieniać mu wielkość. Treść jest zawsze tylko w jednym z tych miejsc.
 */
ICONS.out = 'M14 5h5v5M19 5l-8 8M18 14v3.500a1.500 1.500 0 0 1-1.500 1.500h-10A1.500 1.500 0 0 1 5 17.500v-10A1.500 1.500 0 0 1 6.500 6H10';
ICONS.pin = 'M5 5h14v14H5zM13 5v14';
ICONS.grip = 'M9 6v.010M15 6v.010M9 12v.010M15 12v.010M9 18v.010M15 18v.010';
$('winGrip').innerHTML = icon('grip');
$('winPin').innerHTML = icon('pin') + 'Przypnij';

const lines = rows => rows.map(([t, v]) => `<div class="row"><span>${t}</span><span>${v}</span></div>`).join('');
const share = v => v == null ? '–' : (v > 0 && v < .0005 ? '<0,1' : decimal(v * 100)) + '%';
const HELP = `<details id="help"><summary>Jak czytać oceny?</summary>
  <p>Im więcej punktów, tym lepiej. Ostrość zależy od detali w kontrastowych częściach kadru. Ekspozycja ma 100, gdy zdjęcia nie trzeba rozjaśniać ani przyciemniać. Liczy się głównie jasność twarzy oraz przepalenia i czernie.</p>
  <p>Twarze to średnia ostrość głównych osób. Gdy program je znajdzie, liczą się bardziej niż ostre tło. Zamknięte oczy są tylko ostrzeżeniem i nie zmieniają punktów.</p>
  <p>Szum σ to przybliżony poziom wahań jasności w skali 0–255. Mniej znaczy lepiej. Czystość przelicza go na punkty (σ 0 → 100, σ 6 → 50).</p>
  <p>Kadr traci punkty za twarze ucięte lub przy samym brzegu, twarze bardzo nisko i za przechył. Kompozycja mierzy, jak blisko linii wzorca leży temat: główne osoby, a bez nich miejsce skupiające szczegóły. To podpowiedź, nie zasada.</p>
  <p>Analizujemy JPG lub podgląd z RAW-a. Kompresja, odszumianie, faktura i ziarno wpływają na wynik.</p>
</details>`;
/** Pomiary, których nie ma wśród pasków oceny. */
/** @returns {any[][]} */
function readings(ids) {
  const seen = scales(ids).map(x => x[1]), faces = ids.some(i => S.info[i]?.face != null);
  return [...[['Ostrość', 'sharp'], ['Twarze', 'face'], ['Ekspozycja', 'expo'], ['Czystość', 'clarity'], ['Kadr', 'frame'], ['Kompozycja', 'comp']].filter(([, by]) => !seen.includes(by) && (by !== 'face' || faces)).map(([t, by]) => [t, id => metric(id, by)]),
    ['Szum σ ↓', id => metric(id, 'noise')], ['Prześwietlenia', id => share(S.info[id]?.blown)], ['Głęboka czerń', id => share(S.info[id]?.crushed)]];
}
const FORMULA = { sharp: 'ostrość', face: 'twarze', expo: 'ekspozycja', clarity: 'czystość', frame: 'kadr', comp: 'kompozycja' };
const formula = id => { const p = S.info[id] ? parts(S.info[id]) : []; return p.map(x => `${FORMULA[x[0]]} ${Math.round(x[1] / weigh(p) * 100)}%`).join(', '); };
const noisy = ids => S.use.clarity && ids.some(i => S.info[i] && S.info[i].clarity == null) ? '<p class="note">Brak dość jednolitych fragmentów do oceny szumu, więc nie wchodzi on do oceny.</p>' : '';
const facts = id => {
  const x = S.shots[id], a = S.info[id];
  return [['Data', x.time == null ? '' : `${day(x.time)}, ${hour(x.time)}`], ['Aparat', x.camera], ['Obiektyw', x.lens], ['Ustawienia', settings(x.settings)], ['Wymiary', a ? `${a.width} × ${a.height}` : '']];
};
const showButton = (id, t) => `<button class="soft" data-show="${id}" title="Otwórz ten folder w Eksploratorze z zaznaczonym zdjęciem">${t}</button>`;

/** Jedno zdjęcie: ocena, a niżej dane, pliki i pozostałe pomiary. */
function sheetOne(id, list) {
  const x = S.shots[id], h = S.charts.get(id)?.hist, f = formula(id);
  return `<div class="rate"><div class="top">${ring(id)}<div class="bars">${scales([id]).map(([t, by]) => `<div><span>${t}</span>${well(id, by)}<b>${metric(id, by)}</b></div>`).join('')}</div></div>
    <div class="why"><p title="${esc(why(id, list))}">${esc(why(id, list))}</p>${h?.length ? `<svg role="img" aria-label="Histogram jasności" viewBox="0 0 252 100" preserveAspectRatio="none"><defs><linearGradient id="hist"><stop stop-color="#7d8490"/><stop offset="1" stop-color="#fff"/></linearGradient></defs><path fill="url(#hist)" d="M0 100${h.map((v, i) => `L${i * 4} ${100 - v}`).join('')}L252 100Z"/></svg>` : ''}</div></div>
  <div class="extra"><div class="facts"><h2>Zdjęcie</h2>${lines(facts(id).filter(r => r[1]).map(([t, v]) => [t, esc(v)]))}</div>
    <div class="files"><h2>Pliki</h2>${placesOf(id).map(([dir, all]) => `<p class="where">${esc(dir)}</p>${lines(all.map(f => [esc(f.name), mb(f.size)]))}`).join('')}${showButton(id, 'Pokaż w folderze')}
      <p class="dim">${x.jpg && x.raw ? 'Oznaczenie obejmuje oba pliki.' : x.jpg ? 'Bez pliku RAW.' : 'Podgląd z RAW-a, bez JPG.'}</p>${x.warning ? `<p class="note">${esc(x.warning)}</p>` : ''}
      ${x.copies.length ? `<p class="where">Inne wersje, zostaną na dysku</p>${x.copies.map(c => `<div class="row"><span>${esc(c)}</span></div>`).join('')}` : ''}</div>
    <div class="scores"><h2>Pomiary poza oceną</h2>${lines(readings([id]).map(([t, v]) => [t, v(id)]))}${noisy([id])}${f ? `<p class="dim formula">Liczy się: ${f}.</p>` : ''}${HELP}</div></div>`;
}
/** Dwa zdjęcia: to, co wspólne, raz, a różnice w dwóch kolumnach. */
function sheetTwo(ids, list) {
  const [a, b] = ids, size = (id, k) => S.shots[id][k] ? mb(S.shots[id][k].size) : '', where = id => placesOf(id).map(p => p[0]).join('\n');
  const all = [...facts(a).map(([t, v], i) => [t, v, facts(b)[i][1]]), ['Folder', where(a), where(b)], ['JPG', size(a, 'jpg'), size(b, 'jpg')], ['RAW', size(a, 'raw'), size(b, 'raw')], ...readings(ids).map(([t, v]) => [t, v(a), v(b)])];
  const same = all.filter(r => r[1] && r[1] === r[2] && r[1] !== '–'), diff = all.filter(r => r[1] !== r[2]);
  const pic = (id, l) => `<div class="duo">${ring(id)}<span>${l}</span></div>`;
  return `<div class="versus">${pic(a, 'A')}${pic(b, 'B')}<div class="bars">${scales(ids).map(([t, by]) => `<div><b>${metric(a, by)}</b>${well(a, by)}<span>${t}</span>${well(b, by)}<b>${metric(b, by)}</b></div>`).join('')}</div><div class="both"><p><b>A.</b> ${esc(why(a, list))}</p><p><b>B.</b> ${esc(why(b, list))}</p></div></div>
  <div class="extra">${same.length ? `<div class="same"><h2>Wspólne</h2><div class="trio">${same.map(([t, v]) => `<span>${t}</span><span class="wide">${esc(v)}</span>`).join('')}</div></div>` : ''}
    <div class="diff"><h2>Różnice</h2><div class="trio"><span></span><b>A</b><b>B</b>${diff.map(([t, v, w]) => `<span>${t}</span><span>${esc(v || '–')}</span><span>${esc(w || '–')}</span>`).join('')}</div></div>
    <div class="files">${ids.map((id, i) => S.shots[id].warning ? `<p class="note">${'AB'[i]}. ${esc(S.shots[id].warning)}</p>` : '').join('')}<div class="twin">${showButton(a, 'Folder A')}${showButton(b, 'Folder B')}</div></div>
    <div class="scores">${noisy(ids)}<p class="dim formula">${ids.map((id, i) => formula(id) && `${'AB'[i]}: ${formula(id)}.`).filter(Boolean).join('<br>')}</p>${HELP}</div></div>`;
}
function renderPanel(ids, list) {
  const win = S.win.open, html = ids.length > 1 ? sheetTwo(ids, list) : sheetOne(ids[0], list);
  $('side').hidden = !win; $('score').hidden = win;
  put($(win ? 'sheet' : 'winSheet'), '');
  put($(win ? 'winSheet' : 'sheet'), win ? html : `<button id="winOpen" class="round" data-win="1" aria-label="Otwórz w oknie" title="Otwórz w oknie, które można przesuwać">${icon('out')}</button>${html}`);
  $('winName').textContent = ids.length > 1 ? 'Porównanie A i B' : S.shots[ids[0]].name;
  $('help').open = !!S.help;
  $('help').ontoggle = e => { if (e.target.isConnected) S.help = e.target.open; };
  if (win) placeWin();
}

/* Okno: całe zostaje na ekranie, także po zmniejszeniu programu, a zapamiętane miejsce się przy tym nie psuje. */

function placeWin() {
  const el = $('side'), w = Math.min(S.win.w, innerWidth - 24), h = Math.min(S.win.h, innerHeight - 24), hold = (v, m) => Math.max(12, Math.min(v, m - 12));
  // dopóki nikt go nie przesunął, staje na dużym zdjęciu z prawej, pod narzędziami
  const at = $('stage')?.getBoundingClientRect();
  const x = hold(S.win.x ?? (at?.right ?? innerWidth) - w - 14, innerWidth - w), y = hold(S.win.y ?? (at?.top ?? 84) + 72, innerHeight - h);
  Object.assign(el.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
  return [x, y];
}
function openWin(on) { S.win = { ...S.win, open: on }; remember(); render(); if (on) $('winSheet').scrollTop = 0; }
{
  const el = $('side'), bar = $('winBar');
  let from = null, wait = null;
  bar.addEventListener('pointerdown', e => {
    if (e.button || e.target.closest('button')) return;
    const [x, y] = placeWin();
    from = [e.clientX - x, e.clientY - y];
    bar.setPointerCapture(e.pointerId);
  });
  bar.addEventListener('pointermove', e => { if (from) { S.win = { ...S.win, x: Math.round(e.clientX - from[0]), y: Math.round(e.clientY - from[1]) }; placeWin(); } });
  const drop = () => { if (!from) return; from = null; [S.win.x, S.win.y] = placeWin(); remember(); };
  bar.addEventListener('pointerup', drop);
  bar.addEventListener('pointercancel', drop);
  // wielkość zmienia sama przeglądarka, a my ją tylko zapamiętujemy
  new ResizeObserver(() => {
    if (el.hidden || !el.offsetWidth) return;
    const w = el.offsetWidth, h = el.offsetHeight;
    if (w === Math.min(S.win.w, innerWidth - 24) && h === Math.min(S.win.h, innerHeight - 24)) return;
    S.win = { ...S.win, w, h };
    clearTimeout(wait); wait = setTimeout(remember, 300);
  }).observe(el);
}

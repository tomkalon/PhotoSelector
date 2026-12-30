'use strict';
/**
 * Panel oceny i informacji. Wysoki przewija się w miejscu, niski pokazuje skrót, a przycisk wyjmuje go do okna,
 * które można przesuwać i zmieniać mu wielkość. Treść jest zawsze tylko w jednym z tych miejsc.
 */
ICONS.out = 'M14 5h5v5M19 5l-8 8M18 14v3.500a1.500 1.500 0 0 1-1.500 1.500h-10A1.500 1.500 0 0 1 5 17.500v-10A1.500 1.500 0 0 1 6.500 6H10';
ICONS.pin = 'M5 5h14v14H5zM13 5v14';
ICONS.grip = 'M9 6v.010M15 6v.010M9 12v.010M15 12v.010M9 18v.010M15 18v.010';
for (const k of ['win', 'rack']) { $(k + 'Grip').innerHTML = icon('grip'); $(k + 'Pin').innerHTML = icon('pin') + 'Przypnij'; }

const lines = rows => rows.map(([t, v]) => `<div class="row"><span>${t}</span><span>${v}</span></div>`).join('');
const share = v => v == null ? '–' : (v > 0 && v < .0005 ? '<0,1' : decimal(v * 100)) + '%';
const HELP = `<details id="help"><summary>Jak czytać oceny?</summary>
  <p>Im więcej punktów, tym lepiej. Ostrość zależy od detali w kontrastowych częściach kadru. Ekspozycja ma 100, gdy zdjęcia nie trzeba rozjaśniać ani przyciemniać. Liczy się głównie jasność twarzy oraz przepalenia i czernie.</p>
  <p>Twarze to średnia ostrość głównych osób. Gdy program je znajdzie, liczą się bardziej niż ostre tło. Zamknięte oczy są tylko ostrzeżeniem i nie zmieniają punktów.</p>
  <p>Szum σ to przybliżony poziom wahań jasności w skali 0–255. Mniej znaczy lepiej. Czystość przelicza go na punkty (σ 0 → 100, σ 6 → 50).</p>
  <p>Kadr traci punkty za twarze ucięte lub przy samym brzegu, twarze bardzo nisko i za przechył. Kompozycja mierzy, jak blisko linii wzorca leży temat: główne osoby, a bez nich miejsce skupiające szczegóły. To podpowiedź, nie zasada.</p>
  <p>Analizujemy JPG lub podgląd z RAW-a. Kompresja, odszumianie i faktura wpływają na wynik. W kopiach z efektami oceniamy samo zdjęcie: ramka, kurz i rysy się nie liczą, a dodane ziarno obniża czystość.</p>
</details>`;
/** Pytajnik przy każdej ocenie: [tytuł, zdania]. */
const TELL = {
  total: ['Ocena łączna', 'Średnia z miar, które wybierzesz w ustawieniach. Nie wszystkie ważą tyle samo: najwięcej znaczy ostrość, a na zdjęciach z ludźmi ostrość twarzy.', 'Ocena pomaga porównać podobne zdjęcia z jednej serii. Nie mówi, czy zdjęcie jest ładne ani ważne.'],
  sharp: ['Ostrość', 'Ile drobnych, wyraźnych detali jest w kontrastowych miejscach kadru: na krawędziach, włosach, fakturach. Program odejmuje przy tym to, co wygląda na ziarno, a dodane ziarno, kurz i ramka nigdy nie podnoszą wyniku.', 'Liczy się najostrzejsza część zdjęcia, więc rozmyte tło nie szkodzi. Uwaga: ostre tło za nieostrym człowiekiem też podnosi wynik, dlatego twarze mają osobną ocenę.'],
  face: ['Twarze', 'Średnia ostrość twarzy głównych osób, najwyżej dwunastu. Małe twarze w tle się nie liczą.', 'Ta ocena pojawia się tylko wtedy, gdy program znajdzie dość duże twarze. Zamknięte oczy są osobnym ostrzeżeniem i nie odejmują punktów.'],
  expo: ['Ekspozycja', 'Czy zdjęcie jest dobrze naświetlone. 100 punktów oznacza, że nie trzeba go ani rozjaśniać, ani przyciemniać, a każde 1 EV za ciemno albo za jasno, czyli dwa razy mniej lub więcej światła, to 20 punktów mniej.', 'Dalsze punkty odejmują miejsca całkiem białe i całkiem czarne, bo nie da się z nich nic odzyskać. Gdy na zdjęciu są ludzie, liczy się głównie jasność twarzy.'],
  clarity: ['Czystość', 'Jak mało jest szumu, czyli drobnego ziarna widocznego na gładkich powierzchniach, na przykład na niebie albo ścianie. Szum rośnie przy wysokim ISO. Ziarno dodane jako efekt też nim jest, więc obniża ten wynik.', 'Program mierzy go tylko w jednolitych miejscach. Gdy ich nie ma, ta ocena się nie pojawia.'],
  noise: ['Szum σ', 'Przybliżona wielkość przypadkowych wahań jasności na gładkich powierzchniach, w skali od 0 do 255. Im mniej, tym lepiej.', 'To ten sam pomiar co czystość: szum 0 daje 100 punktów, a szum 6 daje 50.'],
  frame: ['Kadr', 'Czy w kadrze nie ma technicznych błędów. Zaczyna od 100 punktów i odejmuje je za przechył (5 za każdy stopień, najwyżej 25) oraz za twarze ucięte, przy samym brzegu albo bardzo nisko.', 'Przechył da się zmierzyć tylko wtedy, gdy na zdjęciu są wyraźne piony albo horyzont.'],
  comp: ['Kompozycja', 'Jak blisko linii wzorca leży główny temat, na przykład w trójpodziale w jednej trzeciej kadru. 100 punktów daje przecięcie dwóch linii, a leżenie na jednej z nich do 80. Temat to twarze, a gdy ich nie ma, miejsce, w którym skupiają się szczegóły.', 'Punkty spadają szybko: przesunięcie tematu o kilka procent szerokości potrafi zabrać kilkanaście punktów. To podpowiedź, a nie zasada, bo dobre zdjęcie może ją świadomie łamać.'],
  blown: ['Prześwietlenia', 'Jaka część zdjęcia jest całkiem biała. W tych miejscach nie ma już szczegółów i nie da się ich odzyskać z JPG.', 'Słońce, lampy i odbicia bywają białe zawsze, więc mały wynik nie jest błędem.'],
  crushed: ['Głęboka czerń', 'Jaka część zdjęcia jest całkiem czarna, czyli bez szczegółów w cieniach.', 'Przy zdjęciach nocnych i czarnym tle to normalne.'],
};
/** Dopowiedzenie o tym zdjęciu: z czego powstała ocena łączna i gdzie leży temat. */
function told(by, id) {
  const a = S.info[id], v = score(id, by);
  if (!a) return '';
  if (by === 'total') return formula(id) && `Tutaj liczy się: ${formula(id)}.`;
  if (by === 'frame' && a.tilt) return `Przechył: ${decimal(Math.abs(a.tilt))}°.`;
  if (by !== 'comp' || !a.spot) return '';
  const p = S.pattern === 'auto' ? composition(a, 'thirds') >= composition(a, 'center') ? 'thirds' : 'center' : S.pattern, at = v => Math.round(v * 100) + '%';
  return `Temat leży w ${at(a.spot[0])} szerokości i ${at(a.spot[1])} wysokości, a linie wzorca „${PATTERNS[p]}” w ${GUIDES[p].map(at).join(' i ')}. To daje ${Math.round(v)} punktów.`;
}
function tell(by) {
  const [title, ...text] = TELL[by], two = S.view === 'two' && S.other != null, now = (two ? [S.cur, S.other] : [S.cur]).map((id, i) => [two ? 'AB'[i] + '. ' : '', told(by, id)]).filter(x => x[1]);
  $('tellTitle').textContent = title;
  $('tellText').innerHTML = text.map(t => `<p>${t}</p>`).join('') + now.map(([l, t]) => `<p class="now">${l}${esc(t)}</p>`).join('');
  $('tell').showModal();
}
$('tellClose').onclick = () => $('tell').close();
// klik obok okna też je zamyka
$('tell').addEventListener('click', e => { if (e.target === $('tell')) $('tell').close(); });
const what = (by, t = '') => `<button class="what" data-tell="${by}" title="Co to znaczy?" aria-label="${t || 'Ocena łączna'}: co to znaczy?">${t}<em></em></button>`;
const total = id => ring(id).replace(/<\/div>$/, what('total') + '</div>');

/** Pomiary, których nie ma wśród pasków oceny. */
/** @returns {any[][]} */
function readings(ids) {
  const seen = scales(ids).map(x => x[1]), faces = ids.some(i => S.info[i]?.face != null);
  return [...[['Ostrość', 'sharp'], ['Twarze', 'face'], ['Ekspozycja', 'expo'], ['Czystość', 'clarity'], ['Kadr', 'frame'], ['Kompozycja', 'comp']].filter(([, by]) => !seen.includes(by) && (by !== 'face' || faces)).map(([t, by]) => [what(by, t), id => metric(id, by)]),
    [what('noise', 'Szum σ ↓'), id => metric(id, 'noise')], [what('blown', 'Prześwietlenia'), id => share(S.info[id]?.blown)], [what('crushed', 'Głęboka czerń'), id => share(S.info[id]?.crushed)]];
}
const FORMULA = { sharp: 'ostrość', face: 'twarze', expo: 'ekspozycja', clarity: 'czystość', frame: 'kadr', comp: 'kompozycja' };
const formula = id => { const p = S.info[id] ? parts(S.info[id]) : []; return p.map(x => `${FORMULA[x[0]]} ${Math.round(x[1] / weigh(p) * 100)}%`).join(', '); };
const noisy = ids => S.use.clarity && ids.some(i => S.info[i] && S.info[i].clarity == null) ? '<p class="note">Brak dość jednolitych fragmentów do oceny szumu, więc nie wchodzi on do oceny.</p>' : '';
const facts = id => {
  const x = S.shots[id], a = S.info[id];
  return [['Data', x.time == null ? '' : `${day(x.time)}, ${hour(x.time)}`], ['Aparat', x.camera], ['Obiektyw', x.lens], ['Ustawienia', settings(x.settings)], ['Wymiary', a ? `${a.width} × ${a.height}` : '']];
};
/** Recipe z aparatu Fujifilm, odczytane dopiero po otwarciu zdjęcia. Inne zdjęcia mają pustą listę. */
const filmOf = id => S.films.get(id) ?? [];
/** Dociąga recipe zdjęć z ekranu. Wołane, gdy obraz już widać, więc niczego nie opóźnia. */
function needFilms(ids) {
  const { films, turn } = S;
  for (const id of ids) {
    if (films.has(id)) continue;
    films.set(id, []);
    invoke('film', { turn, id }).then(rows => {
      if (!rows?.length || films !== S.films) return;
      films.set(id, rows);
      if ($('stage') && (S.cur === id || S.other === id)) render();
    }).catch(e => report('recipe z aparatu: ' + e));
  }
}
const showButton = (id, t) => `<button class="soft" data-show="${id}" title="Otwórz ten folder w Eksploratorze z zaznaczonym zdjęciem">${t}</button>`;

/** Jedno zdjęcie: ocena, a niżej dane, pliki i pozostałe pomiary. */
function sheetOne(id, list) {
  const x = S.shots[id], h = S.charts.get(id)?.hist, f = formula(id);
  return `<div class="rate"><div class="top">${total(id)}<div class="bars">${scales([id]).map(([t, by]) => `<div>${what(by, t)}${well(id, by)}<b>${metric(id, by)}</b></div>`).join('')}</div></div>
    <div class="why"><p title="${esc(why(id, list))}">${esc(why(id, list))}</p>${h?.length ? `<svg role="img" aria-label="Histogram jasności" viewBox="0 0 252 100" preserveAspectRatio="none"><defs><linearGradient id="hist"><stop stop-color="#7d8490"/><stop offset="1" stop-color="#fff"/></linearGradient></defs><path fill="url(#hist)" d="M0 100${h.map((v, i) => `L${i * 4} ${100 - v}`).join('')}L252 100Z"/></svg>` : ''}</div></div>
  <div class="extra"><div class="facts"><h2>Zdjęcie</h2>${lines(facts(id).filter(r => r[1]).map(([t, v]) => [t, esc(v)]))}</div>
    ${filmOf(id).length ? `<div class="facts film"><h2>Recipe z aparatu</h2>${lines(filmOf(id).map(([t, v]) => [t, esc(v)]))}</div>` : ''}
    <div class="files"><h2>Pliki</h2>${placesOf(id).map(([dir, all]) => `<p class="where">${esc(dir)}</p>${lines(all.map(f => [esc(f.name), mb(f.size)]))}`).join('')}${showButton(id, 'Pokaż w folderze')}
      <p class="dim">${x.jpg && x.raw ? 'Oznaczenie obejmuje oba pliki.' : x.jpg ? 'Bez pliku RAW.' : 'Podgląd z RAW-a, bez JPG.'}</p>${x.warning ? `<p class="note">${esc(x.warning)}</p>` : ''}
      ${x.copies.length ? `<p class="where">Inne wersje, zostaną na dysku</p>${x.copies.map(c => `<div class="row"><span>${esc(c)}</span></div>`).join('')}` : ''}</div>
    <div class="scores"><h2>Pomiary poza oceną</h2>${lines(readings([id]).map(([t, v]) => [t, v(id)]))}${noisy([id])}${f ? `<p class="dim formula">Liczy się: ${f}.</p>` : ''}${HELP}</div></div>`;
}
/** Dwa zdjęcia: to, co wspólne, raz, a różnice w dwóch kolumnach. */
function sheetTwo(ids, list) {
  const [a, b] = ids, size = (id, k) => S.shots[id][k] ? mb(S.shots[id][k].size) : '', where = id => placesOf(id).map(p => p[0]).join('\n');
  const film = [a, b].map(id => Object.fromEntries(filmOf(id)));
  const all = [...facts(a).map(([t, v], i) => [t, v, facts(b)[i][1]]), ...Object.keys({ ...film[0], ...film[1] }).map(t => [t, film[0][t] ?? '', film[1][t] ?? '']), ['Folder', where(a), where(b)], ['JPG', size(a, 'jpg'), size(b, 'jpg')], ['RAW', size(a, 'raw'), size(b, 'raw')], ...readings(ids).map(([t, v]) => [t, v(a), v(b)])];
  const same = all.filter(r => r[1] && r[1] === r[2] && r[1] !== '–'), diff = all.filter(r => r[1] !== r[2]);
  const pic = (id, l) => `<div class="duo">${total(id)}<span>${l}</span></div>`;
  return `<div class="versus">${pic(a, 'A')}${pic(b, 'B')}<div class="bars">${scales(ids).map(([t, by]) => `<div><b>${metric(a, by)}</b>${well(a, by)}${what(by, t)}${well(b, by)}<b>${metric(b, by)}</b></div>`).join('')}</div><div class="both"><p><b>A.</b> ${esc(why(a, list))}</p><p><b>B.</b> ${esc(why(b, list))}</p></div></div>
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
  if (win) placeWin('win');
}

/* Okno: całe zostaje na ekranie, także po zmniejszeniu programu, a zapamiętane miejsce się przy tym nie psuje. */

/** Okna: `win` to oceny i informacje, `rack` lista zdjęć do porównania, a `mug` twarze z `people.js`. Ich stan leży w `S` pod tą samą nazwą. */
const WINDOWS = { win: 'side', rack: 'rack', mug: 'mug' };
function placeWin(k) {
  const el = $(WINDOWS[k]), s = S[k], w = Math.min(s.w, innerWidth - 24), h = Math.min(s.h, innerHeight - 24), hold = (v, m) => Math.max(12, Math.min(v, m - 12));
  // dopóki nikt go nie przesunął, panel staje na dużym zdjęciu z prawej, pod narzędziami, a lista z lewej
  const at = $('stage')?.getBoundingClientRect();
  const x = hold(s.x ?? (k !== 'rack' ? (at?.right ?? innerWidth) - w - 14 : (at?.left ?? 0) + 14), innerWidth - w), y = hold(s.y ?? (at?.top ?? 84) + 72, innerHeight - h);
  Object.assign(el.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
  return [x, y];
}
const placeWins = () => { for (const k in WINDOWS) if (!$(WINDOWS[k]).hidden) placeWin(k); };
/** Okno dotknięte ostatnio leży na wierzchu. */
const raise = k => { for (const n in WINDOWS) $(WINDOWS[n]).classList.toggle('front', n === k); };
function openWin(k, on) { S[k] = { ...S[k], open: on }; raise(k); remember(); render(); if (on) $(k + 'Sheet').scrollTop = 0; }

/** Kolejność w oknie listy. Po niej idą też strzałki, dopóki okno jest otwarte. */
const made = id => +(isCopy(S.shots[id]) || !!S.edits[id]);
/** @type {Record<string, (a: number, b: number) => number>} */
const RANKS = {
  best: (a, b) => { const by = S.sort === 'time' ? 'total' : S.sort, d = (score(b, by) ?? -1) - (score(a, by) ?? -1); return by === 'noise' ? (score(a, by) ?? 1e9) - (score(b, by) ?? 1e9) : d; },
  orig: (a, b) => made(a) - made(b),
  made: (a, b) => made(b) - made(a),
  time: (a, b) => (S.shots[a].time ?? 0) - (S.shots[b].time ?? 0),
  name: (a, b) => S.shots[a].name.localeCompare(S.shots[b].name, 'pl', { numeric: true }),
};
const inRack = s => { const by = S.rack.open && RANKS[S.rack.sort]; return by ? ranked(s).sort(by) : ranked(s); };
$('rackSort').innerHTML = Object.entries(RACK).map(([k, t]) => `<option value="${k}">${t}</option>`).join('');
$('rackSort').onchange = e => { S.rack = { ...S.rack, sort: e.target.value }; remember(); e.target.blur(); render(); $('rackSheet').scrollTop = 0; };

/** Lista zdjęć do porównania: pod zdjęciami bez tych dwóch, które już widać, a w oknie wszystkie, na stałych miejscach. */
function renderRack(s, stage, { on, tall }) {
  const out = on && S.rack.open, o = { quick: true, apart: true, mixed: isMixed(s) };
  $('rack').hidden = !out;
  $('rackOpen').hidden = !on || out;
  if (!out) { sync($('rackSheet'), []); return on ? cards(s, o).flat().filter(c => !stage.includes(c.id)) : null; }
  const order = inRack(s), list = cards(s, { ...o, letters: stage }).flat().sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
  $('rackSort').value = S.rack.sort;
  $('rackName').textContent = pl(list.length, 'zdjęcie w serii', 'zdjęcia w serii', 'zdjęć w serii');
  $('rackSheet').classList.toggle('tall', tall);
  sync($('rackSheet'), list);
  placeWin('rack');
  sizeRack();
  return [];
}
/**
 * Wielkość zdjęć w oknie listy. Suwak zmienia, ile ich stoi obok siebie, więc każdy krok coś zmienia, a rząd zawsze jest pełny.
 * Najmniejsze mają 130 px, żeby zmieściły się przyciski, a największe widać w oknie w całości: 92 px zajmuje to, co jest pod zdjęciem.
 */
function sizeRack() {
  const el = $('rackSheet'), dial = $('rackSize'), n = el.childElementCount, w = el.clientWidth - 28, fit = Math.max(130, (el.clientHeight - 28 - 92) * (el.classList.contains('tall') ? 2 / 3 : 1.5) + 14);
  if (!n || w <= 0) return;
  const most = Math.max(1, Math.min(n, Math.floor((w + 12) / 142))), wide = c => (w - 12 * (c - 1)) / c;
  let least = 1;
  while (least < most && wide(least + 1) >= fit) least++;
  const cols = Math.max(least, Math.min(most, S.rack.cols ?? Math.min(n < 5 ? 2 : 3, Math.floor((w + 12) / 202))));
  el.style.gridTemplateColumns = `repeat(${cols},minmax(0,${Math.floor(fit)}px))`;
  Object.assign(dial, { max: String(most - least), value: String(most - cols), disabled: most === least });
  dial.dataset.most = String(most);
  dial.setAttribute('aria-valuetext', pl(cols, 'zdjęcie w rzędzie', 'zdjęcia w rzędzie', 'zdjęć w rzędzie'));
}
$('rackSize').oninput = e => {
  const el = $('rackSheet'), at = el.scrollTop / el.scrollHeight;
  S.rack = { ...S.rack, cols: e.target.dataset.most - e.target.value };
  sizeRack();
  el.scrollTop = at * el.scrollHeight;
};
$('rackSize').onchange = remember;
// po puszczeniu suwaka strzałki znowu zmieniają zdjęcia
$('rackSize').addEventListener('pointerup', e => e.target.blur());
for (const k in WINDOWS) {
  const el = $(WINDOWS[k]), bar = $(k + 'Bar');
  let from = null, wait = null;
  el.addEventListener('pointerdown', () => raise(k), true);
  bar.addEventListener('pointerdown', e => {
    if (e.button || e.target.closest('button,input,select')) return;
    const [x, y] = placeWin(k);
    from = [e.clientX - x, e.clientY - y];
    bar.setPointerCapture(e.pointerId);
  });
  bar.addEventListener('pointermove', e => { if (from) { S[k] = { ...S[k], x: Math.round(e.clientX - from[0]), y: Math.round(e.clientY - from[1]) }; placeWin(k); } });
  const drop = () => { if (!from) return; from = null; [S[k].x, S[k].y] = placeWin(k); remember(); };
  bar.addEventListener('pointerup', drop);
  bar.addEventListener('pointercancel', drop);
  // wielkość zmienia sama przeglądarka, a my ją tylko zapamiętujemy
  new ResizeObserver(() => {
    if (el.hidden || !el.offsetWidth) return;
    if (k === 'rack') sizeRack();
    const w = el.offsetWidth, h = el.offsetHeight;
    if (w === Math.min(S[k].w, innerWidth - 24) && h === Math.min(S[k].h, innerHeight - 24)) return;
    S[k] = { ...S[k], w, h };
    clearTimeout(wait); wait = setTimeout(remember, 300);
  }).observe(el);
}

'use strict';
const { invoke } = window.__TAURI__.core;
/** @type {(id: string) => any} */
const $ = id => document.getElementById(id);
const esc = v => String(v).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const decimal = n => n.toFixed(1).replace('.', ',');
const mb = n => n >= 1e9 ? decimal(n / 1e9) + ' GB' : n >= 1e6 ? decimal(n / 1e6) + ' MB' : Math.ceil(n / 1e3) + ' kB';
const pl = (n, a, b, c) => n + ' ' + (n === 1 ? a : n % 10 > 1 && n % 10 < 5 && (n % 100 < 12 || n % 100 > 14) ? b : c);

/** Dłuższy bok zapisywanego pliku, gdy nie ma to być pełny rozmiar. */
const FILE_SIDES = [3840, 2560, 1920, 1280];
/** Zapamiętywane między uruchomieniami. Pojedyncza wartość spoza listy nie psuje pozostałych. */
/** Foldery na start, w kolejności kafelków. Użytkownik może je zmienić albo usunąć. */
const FOLDERS = {
  lut: { list: [{ name: 'Ciepłe', ids: ['warm', 'retro'] }, { name: 'Na co dzień', ids: ['film', 'negative', 'portrait', 'bold'] }, { name: 'Natura', ids: ['forest', 'meadow', 'golden'] }, { name: 'Street', ids: ['rust', 'noon'] }, { name: 'Stonowane', ids: ['cool', 'faded', 'mono', 'plain', 'silver'] }], rest: false },
  raw: { list: [{ name: 'Street', ids: ['raw:asphalt', 'raw:plaster'] }, { name: 'Natura', ids: ['raw:dew', 'raw:trail'] }, { name: 'Ludzie', ids: ['raw:honey', 'raw:keepsake', 'raw:graphite'] }], rest: false },
  fx: { list: [{ name: 'Klisza', ids: ['fx:grain', 'fx:leak', 'fx:glow', 'fx:dust'] }, { name: 'Papier i brzegi', ids: ['fx:paper', 'fx:stain', 'fx:chips', 'fx:frame'] }], rest: false },
  page: { list: [], rest: false },
  back: { list: [], rest: false },
  note: { list: [], rest: false },
  preset: { list: [{ name: 'Retro', ids: ['preset:album', 'preset:instant', 'preset:slide', 'preset:portrait', 'preset:lexicon', 'preset:drawer', 'preset:attic', 'preset:report'] }, { name: 'Natura', ids: ['preset:rain', 'preset:summer', 'preset:sunset'] }, { name: 'Street', ids: ['preset:depot', 'preset:market'] }], rest: false },
};
/** Kolejność zdjęć w oknie listy. Jest tutaj, bo ustawienia wczytują się przed resztą okna. */
const RACK = { kin: 'wersje razem', best: 'najlepsza ocena', orig: 'najpierw oryginały', made: 'najpierw korekty', time: 'czas wykonania', name: 'nazwa' };
/** Kolejność w oknie ze wszystkimi seriami. */
const HOPS = { time: 'Czas', name: 'Nazwa', best: 'Najlepsza ocena', todo: 'Najpierw nieprzejrzane' };
const DEFAULTS = { folders: FOLDERS, side: 0, share: 2048, holes: 'jpg', fileKind: 'jpg', fileSide: 0, met: 5, grouped: true, low: false, tucked: false, strips: {}, shelf: 'lut', author: '', order: { lut: [], raw: [], fx: [], page: [], note: [], back: [], preset: [] }, sort: 'total', level: 1, only: false, pairs: true, show: 'jpg', use: { sharp: true, face: true, expo: true, clarity: false, frame: false, comp: false }, pattern: 'auto', keys: { drop: 'delete', edit: 'e', keep: 'k', best: 'enter', weaker: 's', all: 'x', undo: 'z', next: ' ', zoom: 'p', info: 'i', map: 'm', grid: 'g', crop: 'c', light: 'l', color: 'b', sign: 'w', file: 'd', title: 'o', solo: 'f', right: 'arrowright', left: 'arrowleft', down: 'arrowdown', up: 'arrowup' }, over: '', caps: true, win: { open: false, x: null, y: null, w: 372, h: 560 }, rack: { open: false, x: null, y: null, w: 460, h: 600, cols: null, sort: 'kin' }, mug: { open: false, x: null, y: null, w: 720, h: 616 }, hop: { sort: 'time', back: false, cols: 6, side: false }, full: false, updates: true, more: false, tones: { highlights: 'plain', shadows: 'plain' } };
/** @type {SelectionState} */
const S = { lib: true, session: false, root: '', turn: 0, shots: [], info: [], series: [], marks: {}, edits: {}, failed: {}, view: 'one', kind: '', menu: false, ...structuredClone(DEFAULTS), cur: null, hist: [], zoom: null, front: null, note: '', restorable: false, legacy: new Set(), gone: new Set(), dirty: true, other: null, ratio: {}, charts: new Map(), films: new Map(), people: new Map() };
const url = (kind, id) => `http://photo.localhost/${kind}/${S.turn}/${id}${S.shots[id]?.edited ? '?' + S.shots[id].edited : ''}`;
const key = id => (S.shots[id].jpg || S.shots[id].raw).rel;
const markOf = id => S.marks[key(id)];
const MARKS = { drop: 'Odrzucone', keep: 'Zostaje', edit: 'Do edycji' };
/** Pliki ujęcia według folderów: [pełna ścieżka folderu, pliki]. */
function placesOf(id) {
  const by = new Map();
  for (const f of files(id)) {
    const at = f.rel.lastIndexOf('\\'), dir = at < 0 ? S.root : S.root.replace(/\\$/, '') + '\\' + f.rel.slice(0, at);
    by.set(dir, [...by.get(dir) ?? [], { ...f, name: f.rel.slice(at + 1) }]);
  }
  return [...by];
}
const files = id => [S.shots[id].jpg, S.shots[id].raw].filter(Boolean);
/** Pliki, które trafią do Kosza. RAW zostaje tylko wtedy, gdy wyłączono usuwanie par. Tak samo liczy `Shot::doomed`. */
const doomed = id => S.pairs || !S.shots[id].jpg ? files(id) : [S.shots[id].jpg];
const fileExt = f => f.rel.split('.').pop().toUpperCase();
const types = id => doomed(id).map(fileExt).join(' + ');
/** Składowe oceny do wyboru. */
const USES = { sharp: 'Ostrość', face: 'Twarze', expo: 'Ekspozycja', clarity: 'Szum', frame: 'Kadr', comp: 'Kompozycja' };
/** Wzorce kompozycji i linie, na których powinien leżeć temat zdjęcia. */
const PATTERNS = { auto: 'automatyczny', thirds: 'trójpodział', golden: 'złoty podział', center: 'centralna' };
const GUIDES = { thirds: [1 / 3, 2 / 3], golden: [.382, .618], center: [.5] };
/** 100, gdy temat leży na przecięciu linii wzorca, do 80, gdy tylko na jednej z nich. */
function composition(a, p = S.pattern) {
  if (!a.spot) return null;
  if (p === 'auto') return Math.max(composition(a, 'thirds'), composition(a, 'center'));
  const [x, y] = a.spot.map(v => Math.min(...GUIDES[p].map(t => Math.abs(v - t)))), bell = (d, w) => Math.exp(-((d / w) ** 2));
  return Math.max(100 * bell(Math.hypot(x, y), .16), 80 * bell(Math.min(x, y), .07));
}
/**
 * Składniki oceny zdjęcia: [klucz, waga, punkty]. Ostrość i twarze dzielą wspólną wagę, bo ostre tło
 * nie uratuje nieostrego człowieka. Przy samych twarzach zdjęcie bez twarzy oceniamy po ostrości,
 * inaczej wygrywałoby samą ekspozycją. Domyślny wybór daje to samo co `total` w silniku.
 */
function parts(a) {
  const u = S.use, face = u.face && a.face != null, sharp = u.sharp || u.face && !face;
  return [sharp && ['sharp', face ? .24 : .6, a.sharp], face && ['face', sharp ? .36 : .6, a.face],
    u.expo && ['expo', .2, a.expo], u.clarity && a.clarity != null && ['clarity', .2, a.clarity],
    u.frame && a.frame != null && ['frame', .15, a.frame], u.comp && a.spot && ['comp', .15, composition(a)]].filter(Boolean);
}
const weigh = list => list.reduce((s, p) => s + p[1], 0);
function overall(a) {
  const p = parts(a), w = weigh(p);
  return w ? p.reduce((s, [, k, v]) => s + k * v, 0) / w : null;
}
/**
 * Temat zdjęcia bez ludzi to miejsce, wokół którego skupiają się szczegóły, a korekta koloru zmienia ich siłę.
 * Wersja o tych samych wymiarach ma ten sam kadr, więc bierze temat z oryginału i tyle samo punktów.
 * Większa od oryginału jest tylko kopia z ramką. Kopie zapisane do 0.10.1 nie mówią, gdzie leży w nich zdjęcie,
 * więc papier ramki uchodził za brak szumu, a rysy za ostrość. Ich wynik nie może być lepszy niż oryginału.
 */
function steady(id) {
  const a = S.info[id], x = S.shots[id];
  if (!a?.spot || a.steady || x.raw) return a;
  let base = x.name;
  while ((base = COPY.exec(base)?.[1])) {
    const o = S.shots.find(y => y.name.toLowerCase() === base.toLowerCase()), b = o && S.info[o.id];
    if (!b?.spot) continue;
    const [w, h] = a.photo ? a.photo.slice(2) : [a.width, a.height], [bw, bh] = b.photo ? b.photo.slice(2) : [b.width, b.height], old = !a.photo && !b.photo && w >= bw && h >= bh && w + h > bw + bh;
    if (old || w === bw && h === bh) a.spot = b.spot;
    if (old) {
      for (const by of ['sharp', 'face', 'clarity']) if (a[by] != null && b[by] != null) a[by] = Math.min(a[by], b[by]);
      if (a.noise != null && b.noise != null) a.noise = Math.max(a.noise, b.noise);
    }
  }
  a.steady = S.info.every(Boolean);
  return a;
}
const score = (id, by) => {
  const a = steady(id);
  return a ? (by === 'total' || by === 'time' ? overall(a) : by === 'comp' ? composition(a) : a[by]) ?? null : null;
};
const metric = (id, by) => {
  const value = score(id, by);
  return value == null ? '–' : by === 'noise' ? decimal(value) : Math.round(value);
};
const labels = {total: 'Ocena łączna', sharp: 'Ostrość', face: 'Ostrość twarzy', expo: 'Ekspozycja', frame: 'Kadr', comp: 'Kompozycja', noise: 'Szum', time: 'Czas wykonania'};
const format = o => { const f = new Intl.DateTimeFormat('pl-PL', { timeZone: 'UTC', ...o }); return t => t == null ? '' : f.format(t * 1000); };
const hour = format({ hour: '2-digit', minute: '2-digit' }), day = format({ day: 'numeric', month: 'long', year: 'numeric' });
/** Dzisiejsza data do nazw plików i folderów: od roku, więc po nazwie układają się po kolei. */
const today = () => { const d = new Date(); return [d.getFullYear(), d.getMonth() + 1, d.getDate()].map(n => String(n).padStart(2, '0')).join('-'); };

const ICONS = {
  alert: 'M12 4.500 20.500 19h-17zM12 10v4M12 16.500v.010',
  one: 'M4 5h10v14H4zM17 5h3v6h-3zM17 14h3v5h-3z', two: 'M4 5h7v14H4zM13 5h7v14h-7z', all: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
  drop: 'M6.500 6.500l11 11M17.500 6.500l-11 11', keep: 'M5 12.500l4.500 4.500L19 7.500', edit: 'M4.500 19.500l.900-4L16 4.900a1.900 1.900 0 0 1 2.700 0l.400.400a1.900 1.900 0 0 1 0 2.700L8.500 18.600zM14 7l3 3',
  copy: 'M9 8.500h9.500a1 1 0 0 1 1 1V19a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V9.500a1 1 0 0 1 1-1zM5 15.500V5a1 1 0 0 1 1-1h10',
  bin: 'M5 7h14M10 4h4M7 7l.700 11.200A2 2 0 0 0 9.700 20h4.600a2 2 0 0 0 2-1.800L17 7', raw: 'M6 3.500h8l4.500 4.500v12.500H6zM14 3.500V8h4.500M9.500 12.500l5 5M14.500 12.500l-5 5',
  undo: 'M8.500 14 4 9.500 8.500 5M4 9.500h10a5.250 5.250 0 0 1 0 10.500h-3', next: 'M5 12h14M13 6l6 6-6 6', dropAll: 'M8 4h12v12M4 8h12v12H4zM7.500 11.500l5 5M12.500 11.500l-5 5', weaker: 'M4 6h16M4 12h10M4 18h5M16 15.500l4.500 4.500M20.500 15.500 16 20',
  full: 'M4 9V6.500A2.500 2.500 0 0 1 6.500 4H9M15 4h2.500A2.500 2.500 0 0 1 20 6.500V9M20 15v2.500a2.500 2.500 0 0 1-2.500 2.500H15M9 20H6.500A2.500 2.500 0 0 1 4 17.500V15', small: 'M9 4v2.500A2.500 2.500 0 0 1 6.500 9H4M20 9h-2.500A2.500 2.500 0 0 1 15 6.500V4M15 20v-2.500a2.500 2.500 0 0 1 2.500-2.500H20M4 15h2.500A2.500 2.500 0 0 1 9 17.500V20',
  sharp: 'M12 4.500 20.500 19h-17z', face: 'M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17zM9 10v.010M15 10v.010M8.500 14.200a4.300 4.300 0 0 0 7 0', expo: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2.500v2M12 19.500v2M2.500 12h2M19.500 12h2M5.300 5.300l1.400 1.400M17.300 17.300l1.400 1.400M5.300 18.700l1.400-1.400M17.300 6.700l1.400-1.400',
  clarity: 'M6 6v.010M12 5v.010M18 7v.010M8.500 10.500v.010M14.500 10v.010M5 14v.010M11.500 14.500v.010M18.500 13.500v.010M7.500 18.500v.010M14 19v.010M19 18.500v.010', frame: 'M3.500 5h17v14h-17zM8 9.500h8v5H8z', comp: 'M9 4v16M15 4v16M4 9h16M4 15h16',
  light: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2.500v2M12 19.500v2M2.500 12h2M19.500 12h2M5.300 5.300l1.400 1.400M17.300 17.300l1.400 1.400M5.300 18.700l1.400-1.400M17.300 6.700l1.400-1.400',
  color: 'M12 3.500a4.800 4.800 0 1 0 0 9.600 4.800 4.800 0 0 0 0-9.600zM8.300 10.200a4.800 4.800 0 1 0 0 9.600 4.800 4.800 0 0 0 0-9.600zM15.700 10.200a4.800 4.800 0 1 0 0 9.600 4.800 4.800 0 0 0 0-9.600z',
  crop: 'M7 3v11.500a2.500 2.500 0 0 0 2.500 2.500H21M3 7h11.500A2.500 2.500 0 0 1 17 9.500V21', swap: 'M4 9h14M14 5l4 4-4 4M20 16H6M10 12l-4 4 4 4',
  solo: 'M14 5h5v5M10 19H5v-5M19 5l-6 6M5 19l6-6',
  zoom: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16.500 16.500 21 21M11 8v6M8 11h6', map: 'M4 8.500V6.500A2.500 2.500 0 0 1 6.500 4h2M15.500 4h2A2.500 2.500 0 0 1 20 6.500v2M20 15.500v2a2.500 2.500 0 0 1-2.500 2.500h-2M8.500 20h-2A2.500 2.500 0 0 1 4 17.500v-2M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z',
  grid: 'M9 4v16M15 4v16M4 9h16M4 15h16', file: 'M5 4h11l4 4v11a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM8 4v5h7V4M7.500 20v-6h9v6', info: 'M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17zM12 11.500V16M12 8v.010',
};
ICONS.sign = 'M6 20h12M12 4a3 3 0 0 0-3 3c0 2 1 3 1 5H7.500A2.500 2.500 0 0 0 5 14.500V16h14v-1.500a2.500 2.500 0 0 0-2.500-2.500H14c0-2 1-3 1-5a3 3 0 0 0-3-3z';
ICONS.photo = 'M4 8.500h3.500L9 6h6l1.500 2.500H20V18.500H4zM12 10.500a3 3 0 1 0 0 6 3 3 0 0 0 0-6z';
ICONS.fix = 'M4 20 15 9M17 7l1.500-1.500M13.500 3v3M20.500 10h-3M18.500 14.500l-1-1M9 5l1 1';
ICONS.link = 'M10 14a4 4 0 0 0 5.700 0l3-3A4 4 0 0 0 13 5.300l-1.200 1.200M14 10a4 4 0 0 0-5.700 0l-3 3A4 4 0 0 0 11 18.700l1.200-1.200';
ICONS.title = 'M5.500 5h13A1.500 1.500 0 0 1 20 6.500v11a1.500 1.500 0 0 1-1.500 1.500h-13A1.500 1.500 0 0 1 4 17.500v-11A1.500 1.500 0 0 1 5.500 5zM4 16l4.500-4.500 4 4 2.500-2.500 5 5M15.500 9v.010';
ICONS.pile = 'M12 4l8 4-8 4-8-4zM4 12l8 4 8-4M4 16l8 4 8-4';
ICONS.tiles = 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z';
ICONS.sideways = 'M4 5h16v14H4zM9.500 5v14';
ICONS.flip = 'M8 5v14M4.500 15.500 8 19l3.500-3.500M16 19V5M12.500 8.500 16 5l3.500 3.500';
const icon = name => `<svg aria-hidden="true" viewBox="0 0 24 24"><path d="${ICONS[name]}"/></svg>`;

function sorted(series) {
  if (S.sort === 'time') return [...series];
  if (S.sort === 'noise') return [...series].sort((a, b) => (score(a, 'noise') ?? Infinity) - (score(b, 'noise') ?? Infinity) || a - b);
  return [...series].sort((a, b) => (score(b, S.sort) ?? -1) - (score(a, S.sort) ?? -1) || a - b);
}
/** Seria podzielona na zdjęcia: [id] albo [oryginał, kopie…]. */
const units = series => bundle(sorted(series).map(id => S.shots[id])).map(u => u.map(x => x.id));
const ranked = series => units(series).flat();
const keyOf = u => kinKey(S.root, S.shots[u[0]]);
/** Wersja na wierzchu stosu. Bieżące zdjęcie zawsze widać. */
const topOf = u => u.includes(S.cur) ? S.cur : front(u.map(id => S.shots[id]), keyOf(u), x => markOf(x.id) === 'drop').id;
/** Seria tak, jak ją widać: ze zwiniętych wersji zostaje jedna. */
const lineup = series => units(series).flatMap(u => u.length > 1 && isFolded(keyOf(u)) ? [topOf(u)] : u);
/** Wersje jednego zdjęcia, a gdy nie ma innych, `null`. */
function kinOf(id) {
  const u = S.series.find(g => g.includes(id)), k = u && units(u).find(k => k.includes(id));
  return k?.length > 1 ? k : null;
}
function topVersion(id) { showVersion(kinKey(S.root, S.shots[id]), S.shots[id]); }
/** Punkty na przełączniku wersji i zysk wobec oryginału. */
const points = id => { const v = score(id, S.sort); return v == null ? null : Math.round(v); };
const gained = (id, u) => id === u[0] || isCopy(S.shots[u[0]]) || S.sort === 'noise' ? '' : gain(points(id), points(u[0]));
const switchOf = (u, on) => switcher(u.map(id => [versionName(u.map(i => S.shots[i]), S.shots[id]), points(id), id === on, markOf(id), `data-ver="${id}"`]));
/** Zapisany kadr albo korekta, których oryginał jest w tej samej serii. Nie konkuruje z oryginałem, bo wygrana odrzuciłaby parę z RAW-em. */
const isCrop = (id, list) => {
  let base = S.shots[id].raw ? '' : S.shots[id].name.toLowerCase();
  while ((base = COPY.exec(base)?.[1])) if (list.some(i => S.shots[i].name.toLowerCase() === base)) return true;
  return false;
};
// Mniejsza różnica punktów niczego nie dowodzi, więc takich zdjęć nie rozstrzygamy.
const TIE = 3;
/** Zdjęcia o ocenie zbliżonej do najlepszej z nieodrzuconych. Puste, dopóki cała seria nie jest oceniona. */
function leaders(list) {
  const left = list.filter(i => markOf(i) !== 'drop' && !isCrop(i, list));
  if (left.length < 2 || left.some(i => !S.info[i] && !S.failed[i])) return [];
  const best = Math.max(...left.map(i => score(i, 'total') ?? -1));
  return best < 0 ? [] : left.filter(i => (score(i, 'total') ?? -1) >= best - TIE);
}
/** Czy pokazać zdjęcie. Domyślnie RAW bez JPG jest ukryty, chyba że w folderze są same RAW-y albo ktoś oznaczył go do zachowania. */
const visible = (jpg, raw, mark, anyJpg) => S.show === 'all' || (S.show === 'raw' ? raw : jpg || !anyJpg || mark === 'keep' || mark === 'edit');
function sift(series) {
  const any = S.shots.some(x => x.jpg), see = id => { const x = S.shots[id]; return visible(!!x.jpg, !!x.raw, markOf(id), any); };
  return series.map(g => g.filter(see)).filter(g => g.length);
}
const shown = () => S.series.filter(s => !S.only || s.length > 1);
const current = () => S.series.find(s => s.includes(S.cur));
function selectVisible() {
  const s = current();
  if (s && (!S.only || s.length > 1)) return;
  const first = shown()[0];
  S.cur = first ? lineup(first)[0] : null;
  S.zoom = null;
}

function put(el, html) { if (el._html !== html) { el._html = html; el.innerHTML = html; } }
const thumb = id => S.info[id] ? `<img loading="lazy" decoding="async" alt="" src="${url('thumb', id)}">` : '<i></i>';
/** Proporcje całego zdjęcia i takie, jakie widać z kadrem, który czeka na zatwierdzenie. Zmierzone `ratio` dotyczy już obrazu z ekranu. */
const cropShape = id => { const c = editOf(id)?.crop; return c ? c.w / c.h : 1; };
const fullAspect = id => sizeOf(id) ? sizeOf(id).width / sizeOf(id).height : S.ratio[id] ? unframe(id, S.ratio[id]) / cropShape(id) : 1.5;
const photoAspect = id => fullAspect(id) * cropShape(id);
/** Szerokość ramki w poziomie i w pionie, w krótszych bokach zdjęcia o proporcjach `r`. Tak samo liczy ją silnik (`Effects::edges`). */
function frameEdges(r, f, note = null) {
  const w = f.width, [side, low] = noteEdges(note);
  if (low || side) { if (f.kind !== 'film') { const m = Math.max(side, f.kind === 'print' ? .015 + .085 * w : f.kind === 'deckle' ? .035 + .075 * w : .035 + .05 * w); return [2 * m, m + Math.max(low, side, f.kind === 'instant' ? (.035 + .05 * w) * 3.6 : m)]; } }
  if (f.kind === 'print' || f.kind === 'deckle') { const m = 2 * (f.kind === 'print' ? .015 + .085 * w : .035 + .075 * w); return [m, m]; }
  if (f.kind === 'instant') { const m = .035 + .05 * w; return [2 * m, 4.6 * m]; }
  const m = 2 * (.075 + .07 * w);
  return r < 1 ? [m, 0] : [0, m];
}
/** Ile razy ramki, papier i tło poszerzają i podwyższają zdjęcie o proporcjach `r`. Tak samo liczy silnik (`Effects::size`). */
function frameGrow(r, effects) {
  let w = r, h = 1;
  const all = [effects?.frame, effects?.over?.frame], last = all[1] ? 1 : 0;
  all.forEach((f, i) => { if (f) { const [a, b] = frameEdges(w / h, f, i === last && !effects.page ? effects.caption : null), s = Math.min(w, h); w += a * s; h += b * s; } });
  for (const e of [effects?.page, effects?.back]) if (e) { const leaf = e === effects.page && isLeaf(effects.caption), q = leaf ? 1 / leafHigh({ ...NOTE, ...effects.caption }, h / w, e) : { square: 1, portrait: .8 }[e.shape] ?? w / h, long = Math.max(w, h); [w, h] = q >= 1 ? [long, long / q] : [long * q, long]; }
  return [w / r, h];
}
const grown = (r, effects) => { const [x, y] = frameGrow(r, effects); return r * x / y; };
/** Czy efekty dokładają coś dookoła zdjęcia. */
const framed = effects => !!(effects?.frame || effects?.over?.frame || effects?.page || effects?.back);
/** Proporcje zdjęcia z proporcji zmierzonych razem z ramką. Kartka o stałym kształcie ich nie zdradza. */
function unframe(id, q) {
  const effects = editOf(id)?.effects;
  if (!framed(effects)) return q;
  if ([effects.page, effects.back].some(e => ['square', 'portrait'].includes(e?.shape))) return 1.5;
  // strona leksykonu w proporcjach książki pasuje do wielu zdjęć
  if (effects.page && isLeaf(effects.caption) && q < .672) return .75;
  let [low, high] = grown(1, effects) <= q ? [1, 20] : [.05, .9999];
  for (let i = 0; i < 40; i++) { const mid = Math.sqrt(low * high); if (grown(mid, effects) < q) low = mid; else high = mid; }
  return low;
}
const aspect = id => grown(photoAspect(id), editOf(id)?.effects);
/** Kadr albo ramka przesuwają zdjęcie, więc znaki policzone dla całego pliku już do niego nie pasują. */
const reshaped = id => { const e = editOf(id); return !!(e?.origin || e?.crop || framed(e?.effects)); };
/** Najważniejsza uwaga do zdjęcia. O oczach ostrzegamy, nie oceniamy: spojrzenie w dół wygląda dla modelu tak samo. */
function flag(id) {
  const a = S.info[id];
  if (!a) return S.failed[id] ? 'Brak oceny' : '';
  return a.closed ? `Oczy ${a.faces > 1 ? `${a.closed}/${a.faces}` : '?'}` : a.sharp > 0 && a.sharp < 27 ? 'Nieostre' : a.face != null && a.face < 45 ? 'Twarze nieostre' : a.cut ? 'Twarz przy brzegu' : a.blown > .05 ? 'Prześwietlone' : a.crushed > .15 ? 'Za ciemne' : Math.abs(a.tilt) >= 2 ? 'Krzywe' : '';
}
const tag = m => m ? `<span class="tag ${m}">${icon(m)}${MARKS[m]}</span>` : '';
/** Krzyżyk i ptaszek na zdjęciu. */
const quickButtons = id => [['keep', 'Zostaw'], ['drop', 'Odrzuć']].map(([k, label]) => `<button class="bar round k-${k}" data-${k}="${id}" aria-pressed="${markOf(id) === k}" aria-label="${label} ${esc(S.shots[id].name)}" title="${label}">${icon(k)}</button>`).join('');
/** Nazwa kopii, przy której napis wersji to już „Ze znakiem”. */
const SAYS_SIGN = /_znak\d*$/i;
/** Rodzaj zdjęcia: `orig` prosto z aparatu, `copy` zapisana korekta, `wait` korekta, której nie zapisano jeszcze do pliku. */
const sortOf = id => S.edits[id] ? 'wait' : isCopy(S.shots[id]) ? 'copy' : 'orig';
/** Pasek pod zdjęciem mówi, co to za plik. Kolor ramki mówi o decyzji. */
function kindBar(id) {
  const wait = S.edits[id], name = versionName((kinOf(id) ?? [id]).map(i => S.shots[i]), S.shots[id]);
  return `<span class="kindbar ${sortOf(id)}"${wait ? ` title="${name}. Korekta czeka w ustawieniach, plik na dysku jest bez zmian. Ocena dotyczy zdjęcia sprzed korekty."` : ''}>${wait ? 'Niezapisana korekta' : name}</span>`;
}
/** W porównaniu oryginał i korekty mają nad zdjęciem znaczek. Bez korekt w serii nie ma czego rozróżniać. */
const isMixed = list => list.some(id => isCopy(S.shots[id]) || S.edits[id]);
const kindName = id => versionName((kinOf(id) ?? [id]).map(i => S.shots[i]), S.shots[id]) + (S.edits[id] ? ' z poprawką' : '');
function kindTag(id) {
  const fix = S.edits[id], x = S.shots[id], whole = kindName(id);
  return `<span class="tag kind ${sortOf(id)}" title="${whole}${fix ? '. To zapisane ustawienia, plik na dysku jest bez zmian. Ocena dotyczy zdjęcia sprzed poprawki.' : ''}">${icon(fix ? 'fix' : kindIcon(x))}${whole}</span>`;
}
/** Małe zdjęcie. `quick`: przyciski do decyzji bez otwierania. `kin`: wersje, jeśli jest ich kilka, `folded`: czy są zwinięte. */
function card(id, { tied = false, kin = null, folded = false, quick = false, link = true, mixed = null, letters = null } = {}) {
  const m = markOf(id), name = S.shots[id].name, l = 'AB'[letters?.indexOf(id) ?? -1] ?? '', say = [flag(id), tied && !m && 'Równorzędne'].filter(Boolean).join(', ');
  return { id, cls: `card${m ? ' ' + m : ''}${id === S.cur || l ? ' sel' : ''}${kin && link ? folded ? ' pile' : ' kin' : ''}`,
    html: `<button class="open" data-pick="${id}" title="${esc(key(id))}${mixed ? `
${kindName(id)}` : ''}" aria-label="${esc(name)}${mixed ? `, ${kindName(id)}` : ''}, ocena ${metric(id, S.sort)}${m ? ', ' + MARKS[m] : ''}">${thumb(id)}${kindBar(id)}</button>
    <div class="badges">${l && `<span class="tag letter ab" title="Zdjęcie ${l} w porównaniu">${l}</span>`}${m && (!quick || m === 'edit') ? `<span class="tag mini ${m}" title="${MARKS[m]}">${icon(m)}</span>` : ''}${signTag(id, SAYS_SIGN.test(name) && !S.edits[id], true)}</div>
    <div class="foot"><b class="num">${metric(id, S.sort)}</b>${kin ? gained(id, kin) : ''}<span class="${flag(id) ? 'flag' : say ? 'tied' : 'name'}"${say ? ` title="${say}"` : ''}>${say || esc(name)}</span></div>
    ${kin && link ? folded ? pileButton(kin.length, `data-fold="${id}"`) + (quick ? '' : switchOf(kin, id)) : quick ? knot(`data-fold="${id}"`) : '' : ''}
    ${quick ? `<div class="quick">${quickButtons(id)}</div>` : ''}` };
}
/** Kafelki serii w grupach: jedno zdjęcie albo jego wersje. `apart`: wszystkie wersje osobno, bez względu na zwinięcie, `kind`: tylko oryginały albo korekty. */
const cards = (series, o = {}) => {
  const top = leaders(series), one = (id, more) => card(id, { ...o, ...more, tied: top.length > 1 && top.includes(id) });
  return units(series).map(u => u.filter(id => suits(o.kind, S.shots[id], S.edits[id]))).filter(u => u.length).map(u => {
    if (u.length < 2) return [one(u[0])];
    const folded = !o.apart && isFolded(keyOf(u));
    return (folded ? [topOf(u)] : u).map(id => one(id, { kin: u, folded, link: !o.apart }));
  });
};
const flat = list => list.map(c => `<div class="${c.cls}">${c.html}</div>`);
/** Podmienia tylko zmienione kafelki i przenosi gotowe obrazy, żeby nie mrugały. */
function sync(el, list) {
  const old = new Map([...el.children].map(c => [+c.dataset.id, c]));
  const nodes = list.map(({ id, cls, html }) => {
    const n = old.get(id) ?? document.createElement('div');
    n.dataset.id = id;
    if (n.className !== cls) n.className = cls;
    const img = n.querySelector('img');
    if (n._html !== html) {
      put(n, html);
      const next = n.querySelector('img');
      if (img && next && img.getAttribute('src') === next.getAttribute('src')) next.replaceWith(img);
    }
    return n;
  });
  if (nodes.length !== el.children.length || nodes.some((n, i) => n !== el.children[i])) el.replaceChildren(...nodes);
}
function sum(ids, pick = files) {
  const f = ids.flatMap(pick), jpgs = new Set(ids.map(i => S.shots[i].jpg)), j = f.filter(x => jpgs.has(x)).length;
  return `JPG: ${j}, RAW: ${f.length - j}, razem ${mb(f.reduce((s, x) => s + x.size, 0))}`;
}
const marked = m => S.shots.map(s => s.id).filter(id => markOf(id) === m);
const dropped = () => marked('drop');
/** RAW-y bez JPG: `gone` po JPG usuniętych w tym programie, `other` bez znanej przyczyny. */
function lonely() {
  const raws = S.shots.filter(s => s.raw && !s.jpg).map(s => s.id);
  return { gone: raws.filter(id => S.gone.has(id)), other: raws.filter(id => !S.gone.has(id)) };
}

function why(id, list) {
  const a = S.info[id];
  if (!a) return S.failed[id] ? 'Nie udało się ocenić: ' + S.failed[id] : 'Zdjęcie czeka na ocenę.';
  const t = [a.sharp >= 64 ? 'Ostre.' : a.sharp >= 45 ? 'Dość ostre.' : a.sharp >= 27 ? 'Miękkie, możliwe lekkie poruszenie.' : a.sharp > 0 ? 'Nieostre lub poruszone.' : 'Za mało wyraźnych detali do oceny ostrości.'];
  const best = Math.max(...list.map(i => S.info[i]?.sharp ?? 0));
  if (list.length > 1 && best > 0) t.push(a.sharp === best ? 'Najostrzejsze w serii.' : best - a.sharp > 8 ? 'Wyraźnie mniej ostre niż najlepsze w serii.' : 'Ostrość zbliżona do najlepszego w serii.');
  const top = leaders(list);
  if (top.length > 1 && top.includes(id)) t.push(`Łącznie na równi z ${top.length === 2 ? 'jednym innym zdjęciem' : `${top.length - 1} innymi zdjęciami`} w serii, wybierz według gustu.`);
  if (a.face != null) {
    const face = Math.max(...list.map(i => S.info[i]?.face ?? 0));
    t.push(a.face < 45 ? 'Twarze nieostre.' : list.length > 1 && face - a.face > 8 ? 'Twarze wyraźnie mniej ostre niż na najlepszym w serii.' : a.face >= 64 ? 'Twarze ostre.' : 'Twarze dość ostre.');
  }
  if (a.closed) t.push(a.faces > 1 ? `Możliwe zamknięte oczy lub wzrok w dół: ${a.closed} z ${a.faces} twarzy.` : 'Możliwe zamknięte oczy lub wzrok w dół.');
  if (a.cut) t.push(a.cut > 1 ? `Ucięte lub za blisko brzegu: ${a.cut} twarze.` : 'Twarz ucięta lub za blisko brzegu.');
  if (Math.abs(a.tilt) >= .5) t.push(`Przechylone o ${decimal(Math.abs(a.tilt))}°.`);
  if (a.ev) t.push(`${a.ev > 0 ? 'Za ciemne' : 'Za jasne'} o ok. ${decimal(Math.abs(a.ev))} EV.`);
  if (a.blown > .02) t.push(`Prześwietlone ${Math.round(a.blown * 100)}% kadru.`);
  if (a.crushed > .05) t.push(`Zupełnie czarne ${Math.round(a.crushed * 100)}% kadru.`);
  return t.join(' ');
}

/** Tylko obraz i puste warstwy: oznaczenie zdjęcia nie może wczytywać go od nowa. */
const figure = (id, i, all) => all.length > 1 ? `<div class="half"><div class="sig"></div>${photo(id)}<div class="acts"></div></div>` : photo(id);
const photo = id => `<figure><div class="photo" data-zoom="${id}" title="Kliknij, aby powiększyć albo wrócić do całego zdjęcia. Ctrl + klik powiększa dalej">
  ${S.info[id] ? `<img class="low" alt="" src="${url('thumb', id)}">` : ''}
  <img class="full" alt="${esc(S.shots[id].name)}" src="${url('view', id)}">
  <span class="unavailable">Brak pełnego podglądu</span><span class="state"></span>
  <div class="over"></div><div class="cap"></div><div class="badges"></div></div></figure>`;

/** @type {(s?: any) => string} */
const settings = ({ focal, aperture, exposure, iso } = {}) => [focal && Math.round(focal) + ' mm', aperture && 'f/' + String(+aperture.toFixed(1)).replace('.', ','),
  exposure && (exposure >= .3 ? String(+exposure.toFixed(1)).replace('.', ',') : '1/' + Math.round(1 / exposure)) + ' s', iso && 'ISO ' + iso].filter(Boolean).join(', ');

/** Linie wybranego wzorca i punkt, który program uznał za temat zdjęcia. */
function guides(id) {
  const at = GUIDES[S.pattern] ?? GUIDES.thirds, cols = [...at, 1].map((v, i) => v - (at[i - 1] ?? 0) + 'fr').join(' '), a = S.info[id], [l, t, w, h] = a?.photo ?? [0, 0, a?.width, a?.height],
    // temat jest podany względem samego zdjęcia, a obraz może mieć ramkę
    spot = !reshaped(id) && a?.spot && [(l + a.spot[0] * w) / a.width, (t + a.spot[1] * h) / a.height];
  return `<div class="thirds" style="grid-template:${cols}/${cols}">${'<i></i>'.repeat((at.length + 1) ** 2)}</div>${spot ? `<div class="spot" style="left:${spot[0] * 100}%;top:${spot[1] * 100}%"></div>` : ''}`;
}

/** @type {(tool: any[], id?: any) => string} */
const toolButton = ([k, label, on], id) => `<button class="h" data-tool="${k}"${id == null ? '' : ` data-id="${id}"`}${on == null ? '' : ` aria-pressed="${on}"`} aria-label="${label}" title="${label}">${icon(k)}</button>`;
const viewTools = two => [['solo', `${S.solo ? 'Wróć do okna' : two ? 'Same zdjęcia na całym ekranie' : 'Samo zdjęcie na całym ekranie'} (${hint('solo')})`, !!S.solo], ['zoom', `Powiększ (${hint('zoom')}). Ctrl + klik powiększa dalej`, !!S.zoom], ['map', `Mapa ostrości: im większa kropka, tym ostrzej (${hint('map')})`, S.over === 'map'], ['grid', `Linie kompozycji (${hint('grid')})`, S.over === 'grid'], ['info', `${two ? 'Nazwy zdjęć' : 'Napisy na zdjęciach'} (${hint('info')})`, S.caps]];
/** `l`: litera zdjęcia w porównaniu. Klawisze działają na A, więc przy B ich nie podajemy. */
const fixTools = (id, l = '') => S.shots[id].jpg ? [['crop', 'Kadruj JPG'], ['light', 'Popraw światło JPG'], ['color', 'Styl i kolor JPG'], ['sign', 'Znak wodny'], ['file', 'Zapisz jako plik']].map(([k, t]) => [k, t + (l && `, zdjęcie ${l}`) + (l === 'B' ? '' : ` (${hint(k)})`)]) : [];

/** Napisy, narzędzia i nakładki na dużych zdjęciach. W porównaniu zdjęcia są czyste, a wszystko leży obok nich. */
function dress(stage, list) {
  const top = leaders(list), box = [...document.querySelectorAll('#stage .photo')], two = stage.length > 1;
  const mixed = two && isMixed(list);
  const said = id => (two && mixed ? kindTag(id) : '') + againTag(id) + signTag(id, (!two || mixed) && SAYS_SIGN.test(S.shots[id].name) && !S.edits[id])
    + (list.length > 1 && top.includes(id) ? `<span class="tag">${top.length > 1 ? 'Równorzędne najlepsze' : 'Najlepsze w serii'}</span>` : '')
    + (S.shots[id].warning ? `<span class="tag note" title="${esc(S.shots[id].warning)}">Sprawdź pliki</span>` : '');
  stage.forEach((id, i) => {
    const el = box[i], x = S.shots[id], m = markOf(id), kin = kinOf(id), c = S.charts.get(id);
    put(el.querySelector('.over'), S.over === 'grid' ? guides(id) : S.over === 'map' && c?.cols && !reshaped(id)
      ? `<div class="map" style="grid-template:repeat(${c.map.length / c.cols},1fr)/repeat(${c.cols},1fr)">${c.map.map(v => `<i style="width:${Math.round(Math.max(0, (v - 30) / 70) ** 1.6 * 62)}%"></i>`).join('')}</div>` : '');
    if (two) {
      const l = 'AB'[i], half = el.closest('.half');
      put(half.querySelector('.sig'), `<i>${l}</i>` + (S.caps ? `<b title="${esc(x.name)}">${esc(x.name)}</b>${said(id)}${flag(id) ? `<span class="note">${flag(id)}</span>` : ''}` : mixed ? kindTag(id) : ''));
      put(half.querySelector('.acts'), `<div class="bar" role="group" aria-label="Decyzja o zdjęciu ${l}">${[['keep', 'Zostaw'], ['edit', 'Do edycji'], ['drop', 'Odrzuć']].map(([k, t]) => `<button class="h k-${k}" data-${k}="${id}" aria-pressed="${m === k}" aria-label="${t} ${esc(x.name)}" title="${t} ${l}${i ? '' : ` (${hint(k)})`}">${icon(k)}</button>`).join('')}</div>`
        + (x.jpg ? `<div class="bar" role="group" aria-label="Poprawki zdjęcia ${l}">${fixTools(id, l).map(b => toolButton(b, id)).join('')}</div>` : ''));
      return;
    }
    put(el.querySelector('.cap'), `<b class="num">${metric(id, S.sort)}</b><span><b>${esc(x.name)}${flag(id) ? ` <span class="note">${flag(id)}</span>` : ''}</b>${S.sort === 'total' || S.sort === 'time' ? '' : `<span class="note">${labels[S.sort]}</span> `}${settings(x.settings) || esc(x.camera)}</span>`);
    put(el.querySelector('.badges'), tag(m) + said(id));
    for (const k of ['keep', 'edit', 'drop']) el.classList.toggle(k, m === k);
    if (!el.querySelector('.kindbox')) el.insertAdjacentHTML('beforeend', '<div class="kindbox"></div>');
    put(el.querySelector('.kindbox'), kindBar(id));
    // wersje na dużym zdjęciu: ogniwo zwija albo rozkłada, obok przełącznik
    const own = el.querySelector('.kinbar');
    if (kin) {
      if (!own) el.insertAdjacentHTML('beforeend', '<div class="bar kinbar"></div>');
      const folded = isFolded(keyOf(kin)), label = folded ? 'Rozłóż wersje obok siebie' : 'Zwiń wersje w jeden kafelek';
      put(el.querySelector('.kinbar'), `<button class="h" data-fold="${id}" aria-label="${label}" title="${label}">${icon(folded ? 'pile' : 'link')}</button>${switchOf(kin, id)}`);
    } else own?.remove();
    if (!el.querySelector('.tools')) el.insertAdjacentHTML('beforeend', '<div class="bar tools" role="group" aria-label="Narzędzia podglądu"></div>');
    put(el.querySelector('.tools'), [...viewTools(), ...fixTools(id)].map(b => toolButton(b)).join(''));
  });
}

const tone = v => v == null ? '' : v >= 64 ? 'good' : v >= 45 ? 'mid' : 'bad';
const ring = id => {
  const v = score(id, 'total'), t = tone(v);
  return `<div class="ring ${t}"><svg role="img" aria-label="Ocena łączna ${metric(id, 'total')} na 100" viewBox="0 0 176 176"><defs><linearGradient id="g${id}" x2="1" y2="1"><stop stop-color="var(--b)"/><stop offset="1" stop-color="var(--a)"/></linearGradient></defs><circle cx="88" cy="88" r="76" stroke="rgba(8,9,12,.5)"/>${v ? `<circle cx="88" cy="88" r="76" stroke="url(#g${id})" stroke-dasharray="${(v * 4.775).toFixed(1)} 477.5" transform="rotate(-90 88 88)"/>` : ''}</svg><b>${metric(id, 'total')}</b></div>`;
};
const well = (id, by) => `<span class="well ${tone(score(id, by))}"><i style="width:${score(id, by) ?? 0}%"></i></span>`;
/** W skrócie tylko to, co wchodzi do oceny któregoś z pokazanych zdjęć. */
const scales = ids => {
  const used = new Set(ids.flatMap(i => S.info[i] ? parts(S.info[i]).map(p => p[0]) : []));
  return [['Ostrość', 'sharp'], ['Twarze', 'face'], ['Ekspozycja', 'expo'], ['Czystość', 'clarity'], ['Kadr', 'frame'], ['Kompozycja', 'comp']].filter(x => used.has(x[1]));
};

/** Dociąga wykresy zdjęć z ekranu. */
function needCharts(ids) {
  const turn = S.turn;
  for (const id of ids) {
    if (!S.info[id] || S.charts.has(id)) continue;
    S.charts.set(id, null);
    invoke('charts', { turn, id }).then(c => {
      if (turn !== S.turn) return;
      S.charts.set(id, c);
      if (c && $('stage') && (S.cur === id || S.other === id)) render();
    }).catch(e => report('wykresy: ' + e));
  }
}

/** Dopisuje w oknie usuwania, że z niektórych zdjęć są kopie z suwakami. */
async function warnCopies(command, args) {
  const box = $('copiesNote');
  box.hidden = true;
  try {
    const n = await invoke(command, args);
    if (!n) return;
    box.textContent = copiesLeft(n);
    box.hidden = false;
  } catch (e) { report('kopie usuwanych zdjęć: ' + e); }
}
const copiesLeft = n => `${n === 1 ? 'Z jednego z tych zdjęć masz' : `Z ${n} z tych zdjęć masz`} kopie. Zostaną, ale nie zmienisz już w nich suwaków.`;

const progress = () => S.info.filter(Boolean).length + Object.keys(S.failed).length;

/** Komunikat. `act` to przycisk obok niego: { note, label, run }, dopóki widać ten sam tekst. */
function note() {
  if (S.note) wake();
  $('notice').hidden = !S.note; $('message').textContent = S.note;
  const on = !!S.note && S.act?.note === S.note;
  $('noteAct').hidden = !on;
  if (on) $('noteAct').textContent = S.act.label;
}
function say(text, label, run) { S.note = text; S.act = label ? { note: text, label, run } : null; }
function render() {
  note();
  $('updates').checked = S.updates; $('only').checked = S.only; $('pairs').checked = S.pairs; $('show').value = S.show;
  $('showHelp').textContent = { jpg: 'Para JPG + RAW to jedno zdjęcie. RAW-y, które nie mają JPG, są ukryte. W selekcji znajdziesz je w „RAW bez JPG”.', raw: 'Widać tylko zdjęcia, które mają RAW.', all: 'Para JPG + RAW to jedno zdjęcie. Widać też RAW-y, które nie mają JPG.' }[S.show];
  renderKeys();
  if (S.solo && (S.lib || S.cur == null || S.view !== 'one' && S.view !== 'two')) solo(false);
  if (S.lib) return;
  const drop = dropped(), edits = marked('edit'), lone = lonely();
  // w katalogu z samymi RAW-ami brak JPG jest zwyczajny
  const raws = lone.gone.length || S.shots.some(x => x.jpg) ? lone.gone.length + lone.other.length : 0;
  if (S.view === 'raw' && !raws) S.view = 'one';
  const fixes = fixed();
  const s = current(), work = S.view === 'one' || S.view === 'two', any = S.shots.length > 0;
  const tab = (v, name, t, more = '') => `<button class="h" data-view="${v}" aria-pressed="${S.view === v}" ${more}>${t}</button>`;
  put($('tabs'), [['one', 'Seria'], ['two', 'Porównaj'], ['all', 'Wszystkie']].map(([v, t]) => tab(v, t, icon(v) + t)).join(''));
  put($('marks'), [...(raws ? [['raw', 'RAW bez JPG', 'raw', raws, '']] : []), ...(fixes.length || S.view === 'fix' ? [['fix', 'Poprawki', 'fix', fixes.length, 'c-keep']] : []), ['edit', 'Do edycji', 'edit', edits.length, 'c-edit'], ['drop', 'Odrzucone', 'bin', drop.length, 'c-drop']]
    .map(([v, t, i, n, c]) => tab(v, t, `<span class="${c}" style="display:flex">${icon(i)}</span><span class="name">${t}</span><b>${n}</b>`, `title="${t}" aria-label="${t}: ${n}"`)).join(''));
  $('folder').textContent = S.root.split(/[\\/]/).filter(Boolean).pop() ?? '';
  const types = [...new Set(S.shots.flatMap(x => [x.jpg, x.raw]).filter(Boolean).map(fileExt))].map(t => t === 'JPEG' ? 'JPG' : t);
  $('counts').textContent = [pl(S.shots.length, 'ujęcie', 'ujęcia', 'ujęć'), S.series.length && pl(S.series.length, 'seria', 'serie', 'serii'), [...new Set(types)].join(' i ')].filter(Boolean).join(', ');
  $('pick').title = S.root + '\nWróć do biblioteki (Esc)';
  $('sort').value = S.sort; put($('level'), LEVELS.map(([t, tip], i) => `<button data-level="${i}" aria-pressed="${S.level === i}" title="${tip}">${t}</button>`).join('')); $('pattern').value = S.pattern;
  $('patternRow').hidden = !S.use.comp && S.sort !== 'comp' && S.over !== 'grid';
  $('full').setAttribute('aria-pressed', S.full); put($('full'), icon(S.full ? 'small' : 'full'));
  const on = Object.keys(USES).filter(k => S.use[k]);
  for (const k in USES) {
    const c = $('use-' + k);
    c.checked = S.use[k];
    // coś musi zostać, inaczej nie byłoby czego porównywać
    c.disabled = on.length === 1 && S.use[k];
  }
  $('work').hidden = !work; $('page').hidden = work;
  $('work').classList.toggle('emptyWork', !any);
  if (work) renderWork(s); else if (S.view === 'all') renderAll(); else if (S.view === 'raw') renderRaw(lone); else if (S.view === 'edit') renderEdit(edits); else if (S.view === 'fix') renderFix(fixes); else renderDrop(drop);
  if (any && work) backdrop(S.cur);
  for (const name of ['pick', 'purge', 'restore']) {
    if ($(name)) $(name).disabled = pending.length > 0;
  }
  for (const b of document.querySelectorAll('[data-undo]')) b.disabled = !S.hist.length;
}
const undoButton = () => `<button class="bar round" data-undo aria-label="Cofnij ostatnie oznaczenie" title="Cofnij ostatnie oznaczenie">${icon('undo')}</button>`;

/** Rozmyte tło z bieżącego zdjęcia. Rysowane raz na małym płótnie, więc nie obciąża przewijania. */
function backdrop(id) {
  if (id == null || !S.info[id]) return;
  const src = url('thumb', id);
  if (S.back === src) return;
  S.back = src;
  const img = new Image();
  img.onload = () => {
    if (S.back !== src) return;
    const c = $('backdrop'), g = c.getContext('2d');
    g.filter = 'blur(7px) brightness(.46) saturate(1.5)';
    g.drawImage(img, -14, -14, c.width + 28, c.height + 28);
  };
  img.src = src;
}

function renderList(s) {
  const el = $('series'), done = progress(), failed = Object.keys(S.failed).length, g = shown();
  const seen = g.filter(x => x.every(markOf)).length, busy = done < S.shots.length;
  put($('progress'), `<div><span>${busy ? 'Oceniam zdjęcia' : 'Przejrzane serie'}</span><span>${busy ? `${done} z ${S.shots.length}` : `${seen} z ${g.length}`}</span></div><span class="well"><i style="width:${(busy ? done / S.shots.length : seen / (g.length || 1)) * 100}%"></i></span>${failed ? `<p class="note">Bez oceny: ${failed}</p>` : ''}`);
  if (S.dirty) {
    let last = null;
    const days = new Set(g.map(x => day(S.shots[x[0]].time))).size > 1;
    const top = el.scrollTop;
    put(el, g.map(x => {
      const first = S.shots[x[0]], d = day(first.time) || 'Bez daty', title = days && d !== last ? `<h3>${d}</h3>` : '';
      last = d;
      return `${title}<button data-series="${x[0]}" aria-label="${esc(first.name)}, ${pl(x.length, 'zdjęcie', 'zdjęcia', 'zdjęć')}">${S.info[x[0]] ? thumb(ranked(x)[0]) : ''}<span class="under"><span><b>${esc(first.name)}</b><span>${hour(first.time)}</span></span><span class="dots">${x.map(i => `<i class="${markOf(i) ?? ''}"></i>`).join('')}</span></span></button>`;
    }).join(''));
    el.scrollTop = top;
    S.dirty = false;
    drawHop();
  }
  const prev = el.querySelector('.sel');
  const next = s && el.querySelector(`[data-series="${s[0]}"]`);
  if (next !== prev) {
    prev?.classList.remove('sel');
    next?.classList.add('sel');
    next?.scrollIntoView({ block: 'nearest' });
  }
}

/** Co zrobi główny przycisk. Ręczne „Zostaw” ma pierwszeństwo przed oceną, a zdjęć bez oceny nie odrzucamy. */
function plan(list) {
  const free = list.filter(i => !markOf(i)), next = { label: 'Następna seria', changes: [] };
  if (!free.length) return next;
  if (list.length === 1) return { label: 'Zostaw i dalej', changes: [[list[0], 'keep']] };
  if (free.some(i => !S.info[i] && !S.failed[i])) return { label: 'Oceniam serię', wait: true, changes: [] };
  // kadry użytkownik zrobił sam, więc zostają i nie decydują o losie pozostałych zdjęć
  const crops = free.filter(i => isCrop(i, list)), main = list.filter(i => !isCrop(i, list));
  const left = main.filter(i => markOf(i) !== 'drop'), chosen = main.some(i => markOf(i) === 'keep');
  const top = chosen ? [] : left.length === 1 ? left : leaders(list);
  if (!chosen && !top.length) return left.length || !crops.length ? next : { label: 'Zostaw i dalej', changes: crops.map(i => [i, 'keep']) };
  // zwinięty stos to jedno zdjęcie: wersji spod spodu nie odrzucamy bez pokazania
  const line = lineup(list), under = i => !line.includes(i);
  const weak = free.filter(i => score(i, 'total') != null && !top.includes(i) && !crops.includes(i) && !under(i));
  const changes = [...free.filter(i => top.includes(i) || crops.includes(i) || under(i)).map(i => [i, 'keep']), ...weak.map(i => [i, 'drop'])], n = top.length;
  if (!weak.length) return changes.length ? { label: n > 1 ? `Zostaw wszystkie (${n})` : 'Zostaw i dalej', changes } : next;
  return { label: chosen ? 'Zostaw wybrane' : `Zostaw ${n > 1 ? n + ' ' : ''}${n > 4 ? 'najlepszych' : 'najlepsze'}`, more: ', resztę odrzuć', changes };
}

function renderDock(s) {
  // w porównaniu decyzje są pod zdjęciami, a na dole narzędzia wspólne dla obu
  const two = !!document.querySelector('#stage .half');
  $('acts').hidden = two; $('view2').hidden = !two;
  put($('view2'), two ? viewTools(true).map(b => toolButton(b)).join('') : '');
  const id = S.cur, m = markOf(id), p = plan(s), weak = weakerIds(s).length;
  put($('acts'), [['keep', 'Zostaw'], ['edit', 'Do edycji'], ['drop', 'Odrzuć']].map(([k, t]) =>
    `<button class="h k-${k}" data-${k}="${id}" aria-pressed="${m === k}"${k === 'edit' ? ' title="Warto obrobić RAW-a. Zdjęcie nie zostanie odrzucone razem z innymi."' : k === 'drop' ? ` title="${types(id)}"` : ''}><span class="c-${k}" style="display:flex">${icon(k)}</span>${m === k ? MARKS[k] : t}<kbd>${hint(k)}</kbd></button>`).join(''));
  $('weaker').hidden = !weak || leaders(s).length < 2;
  $('weaker').title = `Odrzuć tylko słabsze (${weak}), a równorzędne zostaw do wyboru (${hint('weaker')})`;
  const all = allIds(s), safe = s.filter(i => markOf(i) === 'edit').length;
  $('all').disabled = !all.length;
  $('all').title = `Odrzuć wszystkie zdjęcia z tej serii (${all.length}) i przejdź dalej (${hint('all')}).` + (safe ? ` „Do edycji” zostaje: ${safe}.` : '');
  put($('best'), `<span>${p.label}<span class="long">${p.more ?? ''}</span></span>${icon('next')}`);
  $('best').title = p.label + (p.more ?? '') + ` (${hint('best')})`;
  $('best').disabled = !!p.wait;
}

function renderWork(s) {
  if (!S.shots.length) {
    $('side').hidden = $('rack').hidden = $('mug').hidden = true;
    put($('main'), `<div class="empty"><h2>Brak obsługiwanych zdjęć</h2>
      <p>W tym folderze nie ma zdjęć JPG, RAF, NEF ani ARW.</p>
      <button id="toLibrary" class="main">Wróć do biblioteki</button></div>`);
    return;
  }
  renderList(s);
  if (!s) {
    $('side').hidden = $('rack').hidden = $('mug').hidden = true;
    put($('main'), `<div class="empty"><h2>${S.show === 'raw' && !S.series.length ? 'Nie ma tu zdjęć z RAW' : 'Brak serii'}</h2><p>${progress() < S.shots.length ? 'Analiza zdjęć jeszcze trwa.' : S.series.length ? 'Spróbuj zmienić poziom podobieństwa.' : 'W ustawieniach wybrano, które zdjęcia pokazywać.'}</p>${S.series.length ? '<button id="showAll" class="soft">Pokaż też pojedyncze zdjęcia</button>' : S.show === 'raw' ? '<button id="showJpg" class="soft">Pokaż JPG</button>' : ''}</div>`);
    return;
  }
  // w porównaniu wersje są zawsze osobno, bo to je najczęściej się porównuje
  const list = S.view === 'two' ? ranked(s) : lineup(s), rest = list.filter(i => i !== S.cur);
  if (!s.includes(S.other)) S.other = null;
  const other = S.other ?? (isCrop(S.cur, s) ? kinOf(S.cur)[0] : null) ?? rest.find(i => markOf(i) !== 'drop') ?? rest[0];
  const two = S.view === 'two' && other != null, stage = two ? [S.cur, other] : [S.cur], n = list.length;
  if (!$('stage')) put($('main'), `<div id="board"><div id="stage"></div><div id="strip"></div><button id="rackOpen" class="round" data-rack="1" aria-label="Otwórz listę w oknie" title="Otwórz listę zdjęć w oknie, które można przesuwać i powiększać" hidden>${icon('out')}</button><section id="score" class="glass" aria-label="Ocena i informacje"><div id="sheet" class="sheet"></div></section></div>
    <div id="dock">${undoButton()}<div id="acts" class="bar" role="group" aria-label="Decyzja o zdjęciu"></div><div id="view2" class="bar" role="group" aria-label="Podgląd obu zdjęć"></div><button id="mugOpen" class="bar round" data-mug="" aria-label="Twarze z tej serii">${icon('face')}</button><div class="ends"><button id="weaker" class="bar round" aria-label="Odrzuć tylko słabsze">${icon('weaker')}</button><button id="all" aria-label="Odrzuć wszystkie zdjęcia z serii">${icon('dropAll')}<span>Odrzuć wszystkie</span></button><button id="best" class="main"></button></div></div>`);
  const tall = aspect(S.cur) < 1;
  // panel wyjęty do okna oddaje swoje miejsce zdjęciom
  const free = S.win.open, racked = two && n > 2;
  $('board').dataset.lay = two ? 'two' : n === 1 ? free ? 'n0' : 'n1' : free ? (tall ? 'p' : '') + 'freemany' : (tall ? 'p' : n > 5 ? '' : 'l') + (n > 5 ? 'many' : n);
  $('board').classList.toggle('free', free);
  $('board').classList.toggle('few', n < 6);
  document.body.classList.toggle('nocaps', !S.caps);
  $('board').classList.toggle('pair', n === 2 || racked && S.rack.open);
  put($('stage'), stage.map(figure).join(''));
  // w długiej serii zdjęcia nie zmieniają miejsc; w krótkiej wybrane jest obok, więc go nie powtarzamy
  const beside = renderRack(s, stage, { on: racked, tall });
  sync($('strip'), beside ?? cards(s, { quick: true, apart: two }).flat().filter(c => n > 5 && !two || !stage.includes(c.id)));
  needCharts(stage);
  dress(stage, s);
  fit();
  applyZoom();
  if (n > 5 && !two) $('strip').querySelector('.sel')?.scrollIntoView({ block: 'nearest' });
  renderPanel(stage, s);
  renderDock(s);
  renderPeople(list);
  // sąsiedzi dopiero po zdjęciu na ekranie, żeby go nie wyprzedzili w kolejce
  const cur = S.cur, zoom = S.zoom;
  Promise.allSettled([...$('stage').querySelectorAll('.full')].map(i => i.decode())).then(() => {
    if (S.cur === cur && !!S.zoom === !!zoom && $('stage')) { needFilms(stage); preload(list, s, stage); }
  });
}
/** Dopasowuje pole dużego zdjęcia do jego proporcji, żeby całe było widać i nie zostawało puste miejsce. */
function fit() {
  const b = $('board'); if (!b) return;
  for (const p of b.querySelectorAll('.photo')) for (const el of [p, p.closest('.half')]) el?.style.setProperty('--r', aspect(p.dataset.zoom));
  const w = b.clientWidth, h = b.clientHeight, lay = b.dataset.lay, free = /free|n0/.test(lay), whole = free || /^(n1|l2|p)/.test(lay);
  if (lay.startsWith('two')) return fitTwo(b, w, h);
  // pasek pod zdjęciem też zajmuje miejsce
  const want = ((whole ? h : (h - 24) * 2 / 3 + 12) - (S.caps ? 28 : 0)) * aspect(S.cur);
  const most = lay === 'n0' ? w : free ? w - Math.max(b.classList.contains('few') ? 196 : 248, w * .17) : lay === 'n1' ? w - Math.max(260, w * .26) : w * (lay[0] === 'p' ? .55 : .68);
  requestAnimationFrame(() => b.querySelectorAll('.photo').forEach(p => p.classList.toggle('slim', p.clientWidth < 660)));
  b.style.setProperty('--big', Math.round(Math.max(w * .4, Math.min(want, most))) + 'px');
}

/** Porównanie: panel staje pod zdjęciami albo z boku, tam gdzie zdjęcia będą większe. Nad i pod zdjęciem zostaje miejsce na podpis i przyciski. */
function fitTwo(b, w, h) {
  const ratio = Math.min(...[...b.querySelectorAll('.photo')].map(p => aspect(p.dataset.zoom))), more = 104, pair = b.classList.contains('pair'), free = b.classList.contains('free');
  const alone = pair && free, side = alone ? 0 : free ? Math.max(170, Math.min(w * .18, 260)) : Math.max(250, Math.min(w * .27, 340));
  const shape = [...b.querySelectorAll('.half')].map(e => +e.style.getPropertyValue('--r'));
  b.classList.toggle('mid', alone && Math.abs(shape[0] / shape[1] - 1) < .03);
  const top = alone ? h : Math.max(h * .5, Math.min((w - 12) / 2 / ratio + more, Math.max(h * .5, h - 12 - Math.max(150, h * .22))));
  const tall = (width, height) => Math.min(width / 2 / ratio, height - more);
  b.dataset.lay = !alone && tall(w - side - 24, h) > tall(w - 12, top) * 1.02 ? 'twoside' : 'two';
  b.style.setProperty('--top', Math.round(top) + 'px');
  // zdjęcia i tak nie będą wyższe niż okno, więc wolną szerokość bierze panel
  b.style.setProperty('--side', Math.round(Math.max(side, Math.min(460, w - 24 - 2 * tall(w - side - 24, h) * ratio))) + 'px');
}

/** Obrazy, które zaraz mogą być potrzebne: sąsiedzi w serii i początek następnej. */
function preload(list, s, stage) {
  const i = list.indexOf(S.cur), g = shown(), after = g[g.indexOf(s) + 1];
  const ids = [list[i + 1], list[i - 1], after && lineup(after)[0]].filter(x => x != null && !stage.includes(x));
  const want = ids.map(x => url('view', x));
  if (S.zoom && list[i + 1] != null) want.push(url('full', list[i + 1]));
  const old = S.pre ?? new Map();
  S.pre = new Map(want.map(src => {
    let img = old.get(src);
    if (!img) { img = new Image(); img.src = src; }
    return [src, img];
  }));
}

const head = (title, buttons = '') => `<div class="head"><h1>${title}</h1>${undoButton()}${buttons}</div>`;
/** Przycisk „Wersje” na stronie „Wszystkie”: które zdjęcia pokazywać i czy zwijać kopie. */
function versionPick(all, groups) {
  const n = Object.fromEntries(Object.keys(PICKS).map(k => [k, all.filter(id => suits(k, S.shots[id], S.edits[id])).length]));
  if (!S.kind && !n.copy) return '';
  const folds = groups.some(u => u.length > 1 || u[0].cls.includes(' pile'));
  return `<span class="verpick${S.kind ? ' on' : ''}"><button id="verMenu" class="soft" aria-expanded="${S.menu}">${icon('pile')}${S.kind ? PICKS[S.kind] : 'Wersje'}</button>${S.kind ? `<button class="x" data-vers="" aria-label="Pokaż wszystkie zdjęcia" title="Pokaż wszystkie zdjęcia">${icon('drop')}</button>` : ''}${S.menu ? versionMenu(S.kind, n, folds, k => `data-vers="${k}"`, v => `data-foldall="${v}"`) : ''}</span>`;
}
function shutMenu() {
  S.menu = false;
  // strona nie jest rysowana od nowa, więc kolejne otwarcie nie może uznać jej za niezmienioną
  document.querySelector('.verpick .pop')?.remove(); $('verMenu')?.setAttribute('aria-expanded', 'false'); $('page')._html = null;
}
function renderAll() {
  const all = shown().flat(), jpg = all.some(i => S.shots[i].jpg);
  const parts = shown().map(g => [g, cards(g, { kind: S.kind })]).filter(p => p[1].length), groups = parts.flatMap(p => p[1]);
  put($('page'), head('Wszystkie zdjęcia', (jpg ? Object.entries(MANY).map(([k, m]) => `<button class="soft" data-many="${k}" title="${m.tip}">${icon(m.icon)}${m.title}</button>`).join('') : '') + versionPick(all, groups)) + '<div class="all">' + (parts.map(([g, list]) => `<section><h2>${esc(S.shots[g[0]].name)} <span class="dim">${pl(S.kind ? g.filter(i => suits(S.kind, S.shots[i], S.edits[i])).length : g.length, 'zdjęcie', 'zdjęcia', 'zdjęć')}${S.shots[g[0]].time == null ? '' : ', ' + hour(S.shots[g[0]].time)}</span></h2><div class="grid">${list.map(u => u.length > 1 ? `<div class="join">${flat(u).join(knot(`data-fold="${u[0].id}"`))}</div>` : flat(u)[0]).join('')}</div></section>`).join('') || `<p class="dim">${S.kind === 'copy' ? 'Nie ma tu zapisanych korekt.' : 'Brak zdjęć.'}</p>`) + '</div>');
}
function renderDrop(ids) {
  const left = ids.filter(i => doomed(i).length < files(i).length).length;
  const extra = ids.filter(i => S.shots[i].copies.length).length;
  put($('page'), `${head(ids.length ? 'Te zdjęcia trafią do Kosza' : 'Nic nie jest odrzucone', (S.restorable ? '<button id="restore" class="soft">Przywróć ostatnio usunięte</button>' : '') + (ids.length ? `<button id="purge" class="warn">${icon('bin')}Przenieś ${pl(ids.length, 'ujęcie', 'ujęcia', 'ujęć')} do Kosza</button>` : ''))}
  ${ids.length ? `<p class="lead">${sum(ids, doomed)}. Sprawdź listę przed usunięciem. Pliki trafią do Kosza systemu Windows.${left ? ` <span class="note">Pliki RAW tych zdjęć zostaną na dysku, bo tak wybrano w ustawieniach.</span>` : ''}${extra ? ` Inne wersje ${extra === 1 ? 'jednego ujęcia' : `${extra} ujęć`} zostaną na dysku.` : ''}</p>` : ''}
  <div class="review">${ids.map(i => `<div class="card">${thumb(i)}
    <p>${doomed(i).map(f => esc(f.rel)).join('<br>')}</p>
    ${S.legacy.has(key(i)) ? '<p class="note">Starsze oznaczenie. Sprawdź nazwy plików.</p>' : ''}
    <button class="soft" data-drop="${i}">Cofnij odrzucenie</button></div>`).join('')}</div>`);
}

function renderRaw({ gone, other }) {
  const part = (kind, title, text, ids) => {
    const free = ids.filter(i => !markOf(i)).length;
    return ids.length ? `<div class="head"><h1>${title} (${ids.length})</h1><button data-lonely="${kind}" class="warn"${free ? '' : ' disabled'}>${free ? `Odrzuć wszystkie (${free})` : 'Wszystkie mają już decyzję'}</button></div>
    <p class="lead">${text}</p>
    <div class="review">${ids.map(i => `<div class="card${markOf(i) === 'drop' ? ' drop' : ''}">${thumb(i)}<div class="badges">${tag(markOf(i))}</div>
      <p>${esc(S.shots[i].raw.rel)}</p>${S.shots[i].warning ? `<p class="note">${esc(S.shots[i].warning)}</p>` : ''}
      <button class="soft" data-edit="${i}" aria-pressed="${markOf(i) === 'edit'}">${markOf(i) === 'edit' ? 'Zdejmij „Do edycji”' : 'Do edycji'}</button>
      <button class="soft" data-drop="${i}">${markOf(i) === 'drop' ? 'Cofnij odrzucenie' : 'Odrzuć'}</button></div>`).join('')}</div>` : '';
  };
  put($('page'), part('gone', 'JPG usunięty wcześniej', 'Te JPG-i przeniesiono do Kosza w PhotoSelectorze, a ich RAW-y są nadal na dysku. Odrzucone trafią najpierw na listę „Odrzucone”.', gone)
    + part('other', 'Brak JPG z nieznanego powodu', 'JPG mógł zostać usunięty poza programem, leżeć w innym katalogu albo nigdy nie istnieć. Sprawdź zdjęcia przed odrzuceniem.', other));
}
function renderEdit(ids) {
  const raws = ids.filter(i => S.shots[i].raw);
  put($('page'), `${head(ids.length ? 'Zdjęcia do edycji' : 'Nic nie jest oznaczone do edycji', raws.length ? '<button id="revealAll" class="main">Pokaż wszystkie RAW-y w folderze</button>' : '')}
  <p class="lead">${ids.length ? sum(ids) + '. Oznaczenie zostaje w pamięci programu i obejmie też RAW dograny później.' : 'Przy zdjęciu, z którego warto coś wyciągnąć, wybierz „Do edycji” albo naciśnij ' + hint('edit') + '.'}</p>
  <div class="review">${ids.map(i => `<div class="card">${thumb(i)}
    <p>${files(i).map(f => esc(f.rel)).join('<br>')}</p>
    ${S.shots[i].raw ? '' : '<p class="note">Nie ma jeszcze RAW-a.</p>'}
    <button class="soft" data-open="${i}"${S.shots[i].raw ? '' : ' disabled'}>Otwórz RAW</button>
    <button class="soft" data-reveal="${i}">Pokaż w folderze</button>
    <button class="soft" data-edit="${i}">Zdejmij oznaczenie</button></div>`).join('')}</div>`);
}

/** Następny stan powiększenia. Bez `closer` (Ctrl) powiększone wraca do całości. `k` ustala dopiero `pan`, bo zależy od rozmiaru zdjęcia. */
function nextZoom(closer, at = S.zoom ?? { x: .5, y: .5 }) {
  if (!S.zoom) return { x: at.x, y: at.y, k: 0, seen: document.querySelector('.photo')?.clientWidth ?? 0 };
  return closer ? { ...S.zoom, x: at.x, y: at.y, k: S.zoom.k && closerZoom(S.zoom.k) } : null;
}
function applyZoom() {
  for (const b of document.querySelectorAll('.photo')) {
    b.classList.toggle('zoom', !!S.zoom);
    const view = b.querySelector('.full');
    if (!S.zoom) { for (const i of b.querySelectorAll('.low,.full')) i.style.cssText = ''; continue; }
    if (b.querySelector('.exact')) continue;
    // podgląd od razu w skali 100%, a na nim oryginał, gdy tylko się wczyta
    const exact = new Image();
    exact.className = 'exact';
    exact.alt = '';
    exact.onload = exact.onerror = pan;
    if (!view.complete) view.onload = pan;
    exact.src = url('full', b.dataset.zoom);
    view.after(exact);
  }
  pan();
}
/** Ustawia powiększone zdjęcia pod kursorem. Najpierw odczyty, potem zapisy, żeby nie liczyć układu dwa razy. */
function pan() {
  if (!S.zoom) return;
  const place = (box, img, f) => (img <= box ? (box - img) / 2 : -(img - box) * f) + 'px';
  const all = [...document.querySelectorAll('.photo')].map(b => {
    // bez podglądu zostaje miniatura
    const view = b.classList.contains('broken') && b.querySelector('.low') || b.querySelector('.full'), exact = b.querySelector('.exact'), id = +b.dataset.zoom, a = sizeOf(id);
    const c = editOf(id)?.crop, [gx, gy] = frameGrow(photoAspect(id), editOf(id)?.effects), told = [a?.width * (c?.w ?? 1) * gx, a?.height * (c?.h ?? 1) * gy];
    return { b, view, exact, real: told[0] || exact.naturalWidth, w: exact.naturalWidth || told[0] || view.naturalWidth, h: exact.naturalHeight || told[1] || view.naturalHeight };
  });
  // w porównaniu oba zdjęcia mają ten sam stopień
  if (!S.zoom.k && all.length && all.every(x => x.real)) S.zoom.k = firstZoom(Math.max(...all.map(x => x.real)), S.zoom.seen);
  for (const { b } of all) b.classList.toggle('far', farthest(S.zoom.k));
  const k = devicePixelRatio / (S.zoom.k || 1);
  const todo = all.map(({ b, view, exact, w: pw, h: ph }) => {
    const w = pw / k, h = ph / k;
    return { b, view, exact, css: { width: w + 'px', height: h + 'px', left: place(b.clientWidth, w, S.zoom.x), top: place(b.clientHeight, h, S.zoom.y) }, ready: exact.naturalWidth > 0, known: w > 0 };
  });
  for (const { b, view, exact, css, ready, known } of todo) {
    // na rozciągniętym podglądzie nie wolno oceniać ostrości
    const state = b.querySelector('.state'), text = ready ? '' : exact.complete ? 'Nie udało się wczytać oryginału. To tylko powiększony podgląd.' : 'Wczytuję oryginał…';
    if (state.textContent !== text) state.textContent = text;
    if (!known) continue;
    Object.assign(view.style, css, { visibility: ready ? 'hidden' : '' });
    Object.assign(exact.style, css);
  }
}

// Zapisuj decyzje w kolejności kliknięć. Po błędzie cofamy również oczekujące
// zmiany, aby historia i stan na ekranie odpowiadały ostatniemu zapisowi.
const pending = [];
async function save() {
  while (pending.length) {
    const { changes } = pending[0];
    try {
      await invoke('mark', { turn: S.turn, changes });
      for (const [id] of changes) S.legacy.delete(key(id));
      pending.shift();
    } catch (e) {
      while (pending.length) {
        const { before, undo, cur } = pending.pop();
        setMarks(before);
        if (undo) S.hist.push(undo); else S.hist.pop();
        S.cur = cur;
      }
      selectVisible();
      report('zapis oznaczeń: ' + e);
      S.note = String(e);
    }
  }
  render();
}
function setMarks(changes) {
  for (const [id, m] of changes) {
    if (m) S.marks[key(id)] = m;
    else delete S.marks[key(id)];
  }
  S.dirty = true;
}
function change(changes, undo = null) {
  changes = changes.filter(([id, m]) => (markOf(id) ?? null) !== m);
  if (!changes.length) return;
  const before = changes.map(([id]) => [id, markOf(id) ?? null]);
  const cur = S.cur;
  if (undo) {
    S.hist.pop();
    S.cur = undo.cur;
    selectVisible();
  } else S.hist.push({ cur, before });
  // odrzucona wersja schodzi z wierzchu stosu
  for (const [id, m] of changes) if (m === 'drop') { const k = kinKey(S.root, S.shots[id]); if (V.shown.get(k) === S.shots[id].name) { V.shown.delete(k); keepVersions(); } }
  setMarks(changes);
  S.note = '';
  pending.push({ before, changes, undo, cur });
  if (pending.length === 1) save();
}
function drop(id) {
  const remove = markOf(id) !== 'drop';
  change([[id, remove ? 'drop' : null]]);
  // na miejsce odrzuconego B wchodzi następne nieodrzucone
  if (remove && id === S.other) S.other = null;
  if (remove && id === S.cur && (S.view === 'one' || S.view === 'two')) {
    const l = lineup(current()), i = l.indexOf(id), free = x => markOf(x) !== 'drop', kin = S.view === 'one' && kinOf(id);
    // ze zwiniętego stosu odpadła jedna wersja, więc najpierw pokazujemy następną
    const n = (kin && isFolded(keyOf(kin)) ? kin.findLast(free) : null) ?? l.slice(i + 1).find(free) ?? l.find(free);
    if (n != null) S.cur = n; else step(1, true);
  }
  render();
}
function keep(id) {
  change([[id, markOf(id) === 'keep' ? null : 'keep']]);
  render();
}
function toEdit(id) {
  change([[id, markOf(id) === 'edit' ? null : 'edit']]);
  render();
}
function dropLonely(kind) {
  change(lonely()[kind].filter(i => !markOf(i)).map(i => [i, 'drop']));
  render();
}
async function reveal(ids, raw = true) {
  try {
    const skipped = await invoke('reveal', { turn: S.turn, ids, raw });
    if (skipped) { S.note = `Pliki są w wielu folderach. Nie otwarto jeszcze ${skipped}.`; render(); }
  } catch (e) { showError(e); }
}
/** Wyraźnie słabsze od najlepszego. Bez zdjęć, o których już zdecydowano, i tych bez oceny. */
function weakerIds(list) {
  const top = list ? leaders(list) : [];
  const line = top.length ? lineup(list) : [];
  return line.filter(i => !markOf(i) && score(i, 'total') != null && !top.includes(i) && !isCrop(i, list));
}
function weaker() {
  const s = current(), ids = weakerIds(s);
  change(ids.map(i => [i, 'drop']));
  if (ids.includes(S.cur)) S.cur = lineup(s).find(i => markOf(i) !== 'drop') ?? S.cur;
  render();
}
/** Główny przycisk: decyzja o całej serii i przejście dalej. */
function best() {
  const s = current(); if (!s) return;
  const p = plan(s); if (p.wait) return;
  change(p.changes);
  onward(s);
}
/** Cała seria do odrzucenia, także zdjęcia z „Zostaw”. „Do edycji” chroni przed każdym zbiorczym odrzuceniem. */
const allIds = list => list.filter(i => markOf(i) !== 'edit' && markOf(i) !== 'drop');
function dropAll() {
  const s = current(), ids = s ? allIds(s) : [];
  if (!ids.length) return;
  change(ids.map(i => [i, 'drop']));
  onward(s);
}
/** Przechodzi do najbliższej serii, w której coś zostało do zrobienia. */
function onward(s) {
  const all = shown(), i = all.indexOf(s), open = [...all.slice(i + 1), ...all.slice(0, i)].find(g => g.some(x => !markOf(x)));
  if (open) S.cur = lineup(open)[0];
  else {
    S.note = 'Wszystkie serie są przejrzane.' + (dropped().length ? ' Odrzucone zdjęcia przeniesiesz do Kosza w zakładce „Odrzucone”.' : '');
  }
  S.zoom = null;
  render();
}
/** Okładka otwartej sesji, tylko z klawisza. Drugie naciśnięcie wraca do dobieranej automatycznie. */
async function setFront(id) {
  if (!S.session) return;
  const was = S.front, on = was !== id;
  S.front = on ? id : null;
  S.note = on ? `${S.shots[id].name} jest teraz okładką tej sesji w bibliotece.` : 'Okładkę tej sesji program znowu dobiera sam.';
  render();
  try { await invoke('session_cover', { turn: S.turn, id, on }); } catch (e) { S.front = was; showError(e); render(); }
}
function toggle(tool, id = S.cur, closer = false) {
  if (tool === 'crop') return openCrop(id);
  if (tool === 'light' || tool === 'color') return openLight(id, tool);
  if (tool === 'sign') return openMany('sign', id);
  if (tool === 'file') return openFile(id);
  if (tool === 'title') return setFront(id);
  if (tool === 'solo') { solo(!S.solo); return render(); }
  if (tool === 'zoom') S.zoom = nextZoom(closer);
  else if (tool === 'info') S.caps = !S.caps;
  else { S.over = S.over === tool ? '' : tool; S.zoom = null; }
  remember();
  render();
}
function remember() {
  try { localStorage.setItem('settings', JSON.stringify(Object.fromEntries(Object.keys(DEFAULTS).map(k => [k, S[k]])))); } catch { /* bez zapisu działa do zamknięcia */ }
}
/** Od 0.14 są foldery „Natura” i „Street”, a presety w dawnym stylu mają jeden folder „Retro”. Własne kafelki i nazwy zostają. */
function meetNature() {
  const { lut, preset } = S.folders, [colour, gray] = ['Kolorowe', 'Czarno-białe'].map(n => preset.list.find(f => f.name === n));
  // „Naturalne” obok „Natury” by się myliło
  for (const f of lut.list) if (f.name === 'Naturalne') f.name = 'Na co dzień';
  if (colour && gray) {
    const used = new Set(preset.list.flatMap(f => f.ids)), more = ['preset:lexicon'].filter(id => !used.has(id));
    Object.assign(colour, { name: 'Retro', ids: [...colour.ids, ...more, ...gray.ids], shut: colour.shut && gray.shut });
    preset.list.splice(preset.list.indexOf(gray), 1);
  }
  for (const k of /** @type {['lut', 'preset']} */ (['lut', 'preset'])) addHomes(k, ['Natura', 'Street']);
}
/** Dokłada raz kafelki nowych folderów. Te, które ktoś już gdzieś przeniósł, zostają na miejscu. */
function addHomes(k, names) {
  for (const { name, ids } of FOLDERS[k].list.filter(f => names.includes(f.name))) {
    const { list } = S.folders[k], fresh = ids.filter(id => !list.some(f => f.ids.includes(id))), same = list.find(f => f.name === name);
    if (same) same.ids.push(...fresh); else if (fresh.length) list.push({ name, ids: fresh });
  }
}
function recall() {
  let old;
  try { old = JSON.parse(localStorage.getItem('settings')); } catch { /* zostają domyślne */ }
  if (!old) return;
  const allowed = { show: ['jpg', 'raw', 'all'], pattern: Object.keys(PATTERNS), sort: Object.keys(labels), level: [0, 1, 2], over: ['', 'map', 'grid'], shelf: Object.keys(FOLDERS).filter(k => k !== 'raw'), side: [0, 2560, 1600], share: [2048, 0], fileKind: ['jpg', 'png', 'webp'], fileSide: [0, ...FILE_SIDES], holes: ['jpg', 'webp', 'png'] };
  for (const k in DEFAULTS) if (typeof old[k] === typeof DEFAULTS[k] && k !== 'use' && k !== 'keys' && k !== 'tones' && k !== 'win' && k !== 'rack' && k !== 'mug' && k !== 'hop' && k !== 'order' && k !== 'folders' && k !== 'met' && k !== 'strips' && (!allowed[k] || allowed[k].includes(old[k]))) S[k] = old[k];
  for (const k in USES) if (typeof old.use?.[k] === 'boolean') S.use[k] = old.use[k];
  for (const k in DEFAULTS.order) if (Array.isArray(old.order?.[k])) S.order = { ...S.order, [k]: old.order[k].filter(id => typeof id === 'string') };
  S.strips = Object.fromEntries(Object.entries(old.strips ?? {}).filter(([k, x]) => k in FOLDERS && x >= 0));
  for (const k in FOLDERS) if (Array.isArray(old.folders?.[k]?.list)) {
    // kafelek należy tylko do jednego folderu
    const seen = new Set(), ids = f => (Array.isArray(f.ids) ? f.ids : []).filter(id => typeof id === 'string' && !seen.has(id) && seen.add(id));
    S.folders = { ...S.folders, [k]: { rest: old.folders[k].rest === true, list: old.folders[k].list.filter(f => typeof f?.name === 'string').map(f => ({ name: f.name.slice(0, 40), ids: ids(f), shut: f.shut === true })) } };
  }
  // nowy kafelek raz staje obok podobnego, a potem każdy układa go po swojemu
  for (const [n, shelf, near, id] of /** @type {[number, 'fx' | 'lut', string, string][]} */ ([[1, 'fx', 'fx:paper', 'fx:stain'], [2, 'lut', 'film', 'negative'], [3, 'lut', 'mono', 'plain'], [3, 'lut', 'plain', 'silver']])) {
    const list = S.folders[shelf].list, home = list.find(f => f.ids.includes(near));
    if (!(old.met >= n) && home && !list.some(f => f.ids.includes(id))) home.ids.splice(home.ids.indexOf(near) + 1, 0, id);
  }
  if (!(old.met >= 4)) meetNature();
  // od 0.17 są LUT-y do RAW-ów na przyrodę i na ludzi
  if (!(old.met >= 5)) addHomes('raw', ['Natura', 'Ludzie']);
  // okna: zepsute liczby wracają do domyślnych
  const size = (v, min) => Number.isFinite(v) && v >= min && v < 1e4;
  for (const k of ['win', 'rack', 'mug']) {
    const w = old[k];
    // okno z twarzami po starcie jest zamknięte, żeby nic nie liczyło się bez pytania
    if (w) S[k] = { open: w.open === true && k !== 'mug', x: Number.isFinite(w.x) ? w.x : null, y: Number.isFinite(w.y) ? w.y : null, w: size(w.w, 300) ? w.w : DEFAULTS[k].w, h: size(w.h, 260) ? w.h : DEFAULTS[k].h, ...(k === 'rack' && { cols: Number.isInteger(w.cols) && w.cols > 0 && w.cols < 50 ? w.cols : null, sort: Object.hasOwn(RACK, w.sort) ? w.sort : 'kin' }) };
  }
  if (old.hop) S.hop = { sort: Object.hasOwn(HOPS, old.hop.sort) ? old.hop.sort : 'time', back: old.hop.back === true, side: old.hop.side === true, cols: Number.isInteger(old.hop.cols) && old.hop.cols > 2 && old.hop.cols < 11 ? old.hop.cols : DEFAULTS.hop.cols };
  for (const k in S.tones) if (['plain', 'keep', 'auto', 'own'].includes(old.tones?.[k])) S.tones[k] = old.tones[k];
  if (!Object.values(S.use).some(Boolean)) S.use = { ...DEFAULTS.use };
  const keys = { ...DEFAULTS.keys }, own = Object.keys(keys).filter(a => old.keys?.[a] && !(a === 'zoom' && old.keys[a] === ' ' && !old.keys.next));
  for (const a of own) keys[a] = old.keys[a];
  // spacja powiększała do wersji 0.8.0, a teraz przechodzi do następnego zdjęcia bez decyzji
  // nowa czynność w programie nie może zabrać klawisza, który ktoś sam przypisał
  for (const a in keys) if (!own.includes(a) && own.some(o => keys[o] === keys[a])) keys[a] = [...'qwertyuiopasdfghjklzxcvbnm'].find(k => !Object.values(keys).includes(k));
  if (new Set(Object.values(keys)).size === Object.keys(keys).length && Object.values(keys).every(k => typeof k === 'string' && usable(k))) S.keys = keys;
}
async function fullscreen(on) {
  try { S.full = await invoke('fullscreen', { on }); remember(); render(); } catch (e) { showError(e); }
}
function reset() {
  if (S.full) fullscreen(false);
  // foldery to praca użytkownika, a nie ustawienie
  Object.assign(S, structuredClone(DEFAULTS), { full: S.full, folders: S.folders, dirty: true, zoom: null });
  showOnly(S.show);
  refresh().catch(showError);
}
const ACTIONS = { drop: 'odrzuć', edit: 'do edycji', keep: 'zostaw', best: 'najlepsze i dalej', weaker: 'odrzuć słabsze', all: 'odrzuć wszystkie', undo: 'cofnij', next: 'następne bez decyzji', zoom: 'powiększ', info: 'napisy na zdjęciach', map: 'mapa ostrości', grid: 'linie', crop: 'kadruj JPG', light: 'popraw światło', color: 'styl i kolor', sign: 'znak wodny', file: 'zapisz jako plik', title: 'okładka sesji', solo: 'samo zdjęcie', right: 'następne w serii', left: 'poprzednie w serii', down: 'następna seria', up: 'poprzednia seria' };
const FIXED = { F11: 'całe okno' };
const NAMES = { ' ': 'Spacja', delete: 'Del', enter: 'Enter', backspace: 'Backspace', insert: 'Ins', pageup: 'PgUp', pagedown: 'PgDn', home: 'Home', end: 'End', arrowright: '→', arrowleft: '←', arrowdown: '↓', arrowup: '↑' };
const hint = action => NAMES[S.keys[action]] ?? S.keys[action].toUpperCase();
/** Klawisz, który można przypisać. Pozostałe mają stałe znaczenie w programie, w oknie albo w systemie. */
const usable = k => k in NAMES || k.length === 1;
function renderKeys() {
  put($('keyhelp'), S.asked ? `Naciśnij nowy klawisz dla „${ACTIONS[S.asked]}”. Esc anuluje.` : S.keyNote || 'Kliknij klawisz, aby go zmienić.');
  put($('keys'), Object.entries(ACTIONS).map(([a, t]) => `<div><dd>${t}</dd><dt><button data-ask="${a}" class="${S.asked === a ? 'wait' : ''}" aria-label="Zmień skrót: ${t}, teraz ${hint(a)}">${S.asked === a ? '…' : esc(hint(a))}</button></dt></div>`).join('')
    + Object.entries(FIXED).map(([k, t]) => `<div><dd>${t}</dd><dt>${k}</dt></div>`).join(''));
}
/** Przypisuje klawisz. Zajęty zamienia się miejscami, więc każda czynność zawsze ma swój. */
function assign(k) {
  const a = S.asked;
  if (k !== 'escape' && !usable(k)) { S.keyNote = ''; return; }
  S.asked = null; S.keyNote = '';
  if (k !== 'escape' && S.keys[a] !== k) {
    const other = Object.keys(S.keys).find(x => S.keys[x] === k);
    if (other) { S.keys[other] = S.keys[a]; S.keyNote = `„${ACTIONS[other]}” ma teraz klawisz ${hint(other)}.`; }
    S.keys[a] = k;
    remember();
  }
  render();
}
function options(open) { if (open) $('checkSaid').hidden = true; S.asked = null; S.keyNote = ''; renderKeys(); $('tools').hidden = !open; $('more').setAttribute('aria-expanded', open); }
function undo() {
  const h = S.hist.at(-1);
  if (h) change(h.before, h);
  render();
}
function step(d, toFree = false) {
  const g = shown(), i = g.indexOf(current());
  for (let j = i + d; j >= 0 && j < g.length; j += d) {
    const l = lineup(g[j]);
    const id = toFree ? l.find(x => markOf(x) !== 'drop') : l[0];
    if (id != null) { S.cur = id; return; }
  }
}
/** Zdjęcia serii w kolejności przechodzenia (domyślnie strzałki ← →). Ze stosu najpierw wersja z wierzchu, a potem te schowane pod nią. */
const route = series => units(series).flatMap(u => {
  if (u.length < 2 || !isFolded(keyOf(u))) return u;
  const top = front(u.map(id => S.shots[id]), keyOf(u), x => markOf(x.id) === 'drop').id;
  return [top, ...u.filter(id => id !== top)];
});
/** Krąży po serii (domyślnie ← →), żeby dało się porównywać na przemian. Gdy seria ma jedno zdjęcie, przechodzi do sąsiedniej. */
function move(d) {
  const s = current(), l = S.view === 'two' ? inRack(s) : route(s), n = l[(l.indexOf(S.cur) + d + l.length) % l.length];
  if (l.length < 2) step(d); else show(n);
  render();
}
/** W porównaniu zdjęcie z prawej zamienia się miejscem, zamiast stać po obu stronach. */
function show(id) {
  if (S.other === id) S.other = S.cur;
  S.cur = id;
}
/** Następne zdjęcie bez decyzji, także w dalszych seriach. Po ostatnim szuka od początku. */
function nextFree() {
  const l = shown().flatMap(s => S.view === 'two' ? inRack(s) : route(s)), i = l.indexOf(S.cur);
  const n = [...l.slice(i + 1), ...l.slice(0, i)].find(x => !markOf(x));
  if (n != null) show(n);
  else S.note = markOf(S.cur) ? 'Wszystkie zdjęcia mają już decyzję.' + (dropped().length ? ' Odrzucone przeniesiesz do Kosza w zakładce „Odrzucone”.' : '') : 'To ostatnie zdjęcie bez decyzji.';
  render();
}
/** Samo zdjęcie na całym ekranie. Narzędzia i napisy pojawiają się po ruchu myszy albo naciśnięciu klawisza. */
function solo(on) {
  if (!!S.solo === on) return;
  S.solo = on;
  document.body.classList.toggle('solo', on);
  if (on) wake(); else document.body.classList.remove('awake');
  if (!S.full) invoke('fullscreen', { on }).catch(showError);
}
let nap = null;
function wake() {
  if (!S.solo) return;
  document.body.classList.add('awake');
  clearTimeout(nap); nap = setTimeout(() => document.body.classList.remove('awake'), 2200);
}

async function busy(text, f) {
  $('busytext').textContent = text; $('busy').hidden = false;
  try { return await f(); } finally { $('busy').hidden = true; }
}
/** Praca nad wieloma zdjęciami: postęp i „Przerwij”. */
async function busyMany(text, n, f) {
  let clock = null;
  try {
    return await busy(text, async () => {
      if (n > 1) {
        const stop = $('busyStop');
        stop.hidden = stop.disabled = false;
        stop.onclick = () => { stop.disabled = true; invoke('approve_stop').catch(() => {}); };
        clock = setInterval(() => invoke('approve_state').then(([done, all]) => { if (clock && all) $('busytext').textContent = `${text}: ${done} z ${all}`; }).catch(() => {}), 400);
      }
      return f();
    });
  } finally { clearInterval(clock); clock = null; $('busyStop').hidden = true; }
}
/** Pytanie przed zmianą, której nie da się łatwo cofnąć. `{ hot }` w tekście to ostrzeżenie. Zwraca zgodę; Esc i „Anuluj” to odmowa. */
let answer = null;
function ask({ title, text, yes, warn = false }) {
  $('askTitle').textContent = title;
  $('askText').innerHTML = text.map((t, i) => t.hot ? `<p class="hot">${icon('alert')}<span>${esc(t.hot)}</span></p>` : `<p${i ? ' class="dim"' : ''}>${esc(t)}</p>`).join('');
  $('askYes').textContent = yes; $('askYes').className = warn ? 'warn' : 'main';
  $('ask').showModal();
  return new Promise(r => answer = r);
}
const reply = v => { const r = answer; answer = null; if ($('ask').open) $('ask').close(); r?.(v); };
$('askYes').onclick = () => reply(true);
$('askNo').onclick = () => reply(false);
$('ask').addEventListener('close', () => { if (!$('ask').open) reply(false); });

/* Kopia danych: plik zapisuje i czyta program, a ustawienia interfejsu dokładamy stąd. */
const KEPT_KEYS = ['settings', 'library', 'versions', 'patterns', 'signs', 'signsSaid', 'importMake', 'importWay', 'importPrefix', 'importFormat'];
const settingsNow = () => Object.fromEntries(KEPT_KEYS.map(k => [k, localStorage.getItem(k)]).filter(x => x[1] != null));
const saved = async () => { while (pending.length) await new Promise(r => setTimeout(r, 50)); };
async function saveCopy() {
  try {
    await saved();
    const path = await busy('Zapisuję kopię danych', () => invoke('backup_save', { name: `PhotoSelector-kopia-${today()}.json`, settings: settingsNow() }));
    if (path) { S.note = `Zapisano kopię danych: ${path}`; note(); }
  } catch (e) { showError(e); }
}
async function loadCopy() {
  try {
    const a = await busy('Wybierz plik z kopią danych', () => invoke('backup_open'));
    if (!a) return;
    options(false);
    if (!await ask({ title: 'Wczytać kopię danych?', yes: 'Wczytaj', text: [
      `Kopia z ${day(a.time)}. Oznaczone zdjęcia: ${a.marked}, ulubione: ${a.hearts}, foldery: ${a.places.length}.`,
      'Zastąpi obecne ustawienia, oznaczenia, ulubione i listę folderów. Zdjęć nie rusza.',
      'Obecne dane program najpierw zapisze do osobnego pliku, więc będzie można do nich wrócić.'] })) return;
    await saved();
    const r = await busy('Wczytuję kopię danych', () => invoke('backup_load', { settings: settingsNow() }));
    for (const k of KEPT_KEYS) if (typeof r.settings[k] === 'string') localStorage.setItem(k, r.settings[k]); else localStorage.removeItem(k);
    sessionStorage.setItem('note', `Wczytano kopię danych. Poprzednie dane są w pliku: ${r.before}`);
    location.reload();
  } catch (e) { showError(e); }
}

/** Wpis w dzienniku błędów. Sam nie może powodować kolejnych. */
let reports = 0;
function report(text) {
  if (reports++ < 200) Promise.resolve().then(() => invoke('report', { text: String(text) })).catch(() => {});
}
function showError(e) { report(e?.stack || e); S.note = String(e); render(); }
let request = 0;
async function refresh() {
  const seq = ++request;
  const r = await invoke('snapshot', { level: S.level });
  // kadr może już być w programie, a jeszcze nie na liście w oknie
  if (seq !== request || !r || r.turn !== S.turn || r.info.length !== S.shots.length) return;
  Object.assign(S, { groups: r.series, series: sift(r.series), info: r.info, failed: r.failed, dirty: true });
  selectVisible();
  render();
}
/** `session`: tylko ta sesja z biblioteki, bez osobnych sesji w podfolderach. `focus`: zdjęcie, od którego zacząć. */
async function load(path, note = '', { session = S.session, focus = null } = {}) {
  const was = focus ?? (S.cur != null && path === S.root ? key(S.cur) : null);
  try {
    await busy('Wczytuję katalog i łączę pary JPG + RAW', async () => {
      const r = await invoke('open', { path, session });
      if (S.root !== r.root) { S.view = 'one'; S.kind = ''; }
      S.menu = false;
      Object.assign(S, { session, front: r.cover ?? null, root: r.root, turn: r.turn, shots: r.shots, info: [], failed: {}, series: [], marks: r.marks, edits: r.edits ?? {}, from: {}, recipes: new Map(), work: null, skip: new Set(),
        legacy: new Set(r.legacy), gone: new Set(r.gone), restorable: r.restorable, hist: [], cur: null, other: null, zoom: null, dirty: true, ratio: {}, charts: new Map(), films: new Map(), people: new Map() });
      S.note = [r.crashed && 'Poprzednio program nie zamknął się normalnie. Szczegóły są w dzienniku, w ustawieniach po prawej u góry.',
        note, S.pairs && r.gone?.length && `Są RAW-y do usuniętych wcześniej JPG: ${r.gone.length}. Znajdziesz je u góry okna, w „RAW bez JPG”.`,
        r.grown && `Do ${pl(r.grown, 'odrzuconego JPG', 'odrzuconych JPG', 'odrzuconych JPG')} doszedł RAW. Teraz oznaczenie obejmuje oba pliki.`,
        r.errors.length && `Błędy odczytu: ${r.errors.length}. ${r.errors[0]}`,
        r.stale && `Pominięto nieaktualne oznaczenia (${r.stale}). Zmieniły się pliki ujęcia.`,
        r.legacy.length && 'Starsze oznaczenia do usunięcia zapisano tylko według nazwy. Sprawdź listę plików.'].filter(Boolean).join(' ');
      for (const [id, [width, height]] of Object.entries(r.from ?? {})) S.from[id] = { width, height };
      if (was) S.cur = S.shots.find(s => key(s.id) === was)?.id ?? null;
      await refresh();
    });
    poll(S.turn).catch(showError);
  } catch (e) { showError(e); }
}
async function poll(turn) {
  while (turn === S.turn && progress() < S.shots.length) {
    await new Promise(r => setTimeout(r, 1000));
    if (turn === S.turn) await refresh();
  }
}
function confirmPurge() {
  const ids = dropped();
  if (!ids.length || pending.length) return;
  $('summary').textContent = `${pl(ids.length, 'ujęcie', 'ujęcia', 'ujęć')} · ${sum(ids, doomed)}`;
  $('confirm').showModal();
  warnCopies('copies', { turn: S.turn, ids });
}
async function purge() {
  $('confirm').close();
  const ids = dropped();
  if (!ids.length || pending.length) return;
  try {
    const r = await busy('Przenoszę pliki do Kosza', () => invoke('purge', { turn: S.turn, ids, raw: S.pairs }));
    const note = [`Przeniesiono do Kosza: ${pl(r.moved.length, 'plik', 'pliki', 'plików')}.`,
      r.failed.length && `Pominięto: ${r.failed.length}. ${r.failed[0]}`, r.warnings[0]].filter(Boolean).join(' ');
    await load(S.root, note);
  } catch (e) { showError(e); }
}
async function restore() {
  try {
    const [n, warning] = await busy('Przywracam pliki z Kosza', () => invoke('restore', { turn: S.turn }));
    await load(S.root, `Przywrócono ${pl(n, 'plik', 'pliki', 'plików')}. ${warning || ''}`);
  } catch (e) { showError(e); }
}
/** Zmiana dotyczy selekcji i biblioteki naraz. */
function showOnly(value) {
  S.show = value; S.series = sift(S.groups ?? []); S.dirty = true; S.zoom = null;
  remember(); selectVisible(); render();
  if (S.lib) recount();
}
function filterOnly(value) {
  S.only = value; S.dirty = true; remember(); selectVisible(); render();
}
document.addEventListener('click', e => {
  if (!$('tools').hidden && e.target.isConnected && !e.target.closest('#tools,#more,[data-a=tools],dialog')) options(false);
  if (S.menu && !e.target.closest('.verpick')) shutMenu();
  if (e.target.closest('.tools,.quick,.kinbar') && !e.target.closest('button')) return;
  const b = e.target.closest('button,[data-zoom]'); if (!b || !$('busy').hidden) return;
  const d = b.dataset;
  if (b.id === 'pick' || b.id === 'toLibrary') openLibrary();
  else if (b.id === 'dismiss') { S.note = ''; render(); }
  else if (b.id === 'noteAct') S.act?.run();
  else if (b.id === 'check') askUpdate();
  else if (d.many) openMany(d.many);
  else if (d.fix) fixClick(d.fix, +d.id);
  else if ('undo' in d) undo();
  else if (b.id === 'more') options($('tools').hidden);
  else if (b.id === 'full') fullscreen(!S.full);
  else if (b.id === 'install') install();
  else if (b.id === 'news') invoke('release_page').catch(showError);
  else if (b.id === 'later') $('update').hidden = true;
  else if (b.id === 'reset') reset();
  else if (d.level) { S.level = +d.level; remember(); render(); refresh().catch(showError); }
  else if (d.ask) { S.asked = S.asked === d.ask ? null : d.ask; S.keyNote = ''; renderKeys(); }
  else if (d.tool) toggle(d.tool, d.id ? +d.id : undefined, e.ctrlKey);
  else if ('win' in d) openWin('win', !!d.win);
  else if ('rack' in d) openWin('rack', !!d.rack);
  else if ('mug' in d) openWin('mug', !S.mug.open);
  else if (b.id === 'weaker') weaker();
  else if (b.id === 'all') dropAll();
  else if (b.id === 'best') best();
  else if (b.id === 'purge') confirmPurge();
  else if (b.id === 'confirmPurge') S.lib ? binAll() : purge();
  else if (b.id === 'cancel') $('confirm').close();
  else if (b.id === 'restore') restore();
  else if (b.id === 'showAll') filterOnly(false);
  else if (b.id === 'showJpg') showOnly('jpg');
  else if (d.view) { S.view = d.view; S.zoom = null; render(); }
  else if (d.series) { S.cur = lineup(S.series.find(g => g[0] === +d.series))[0]; render(); }
  else if (d.pick) { if (S.view === 'two') { if (+d.pick !== S.cur) S.other = +d.pick; } else S.cur = +d.pick; if (S.view === 'all') S.view = 'one'; render(); }
  else if (d.fold) { fold(keyOf(kinOf(+d.fold))); render(); }
  else if ('foldall' in d) { S.menu = false; foldAll(!!d.foldall); render(); }
  else if (b.id === 'verMenu') { S.menu = !S.menu; render(); }
  else if ('vers' in d) { S.menu = false; S.kind = d.vers ?? ''; render(); }
  else if (d.ver) { S.cur = +d.ver; topVersion(S.cur); render(); }
  else if (d.keep) keep(+d.keep);
  else if (d.edit) toEdit(+d.edit);
  else if (d.open) invoke('edit', { turn: S.turn, id: +d.open }).catch(showError);
  else if (d.reveal) reveal([+d.reveal]);
  else if (d.show) reveal([+d.show], false);
  else if (d.tell) tell(d.tell);
  else if (d.lonely) dropLonely(d.lonely);
  else if (b.id === 'revealAll') reveal(marked('edit').filter(i => S.shots[i].raw));
  else if (b.id === 'copySave') saveCopy();
  else if (b.id === 'copyLoad') loadCopy();
  else if (b.id === 'log') invoke('show_log').catch(showError);
  else if (d.drop) drop(+d.drop);
  else if (d.zoom) { const r = b.getBoundingClientRect(), bar = b.querySelector('.kindbox')?.offsetHeight ?? 0; S.zoom = nextZoom(e.ctrlKey, { x: (e.clientX - r.left) / r.width, y: Math.min(1, (e.clientY - r.top) / (r.height - bar)) }); render(); }
  if (b.tagName === 'BUTTON' && e.detail && !S.lib) b.blur();
});
document.addEventListener('error', e => {
  const i = e.target, box = i.matches?.('img.full') && i.parentNode; if (!box) return;
  // bez podglądu wystarczy oryginał; dopiero gdy i jego nie da się wczytać, zostaje miniatura z napisem
  const own = url('full', box.dataset.zoom);
  if (i.src !== own) i.src = own; else { box.classList.add('broken'); pan(); }
}, true);
document.addEventListener('mousemove', e => {
  // po zmianie zdjęcia przeglądarka sama zgłasza ruch myszy, która stoi w miejscu
  if (e.movementX || e.movementY) wake();
  const b = S.zoom && e.target.closest('.photo'); if (!b) return;
  const r = b.getBoundingClientRect(); Object.assign(S.zoom, { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height }); pan();
});
window.addEventListener('resize', () => { fit(); pan(); placeWins(); });
// proporcje zdjęcia, zanim przyjdzie jego ocena
document.addEventListener('load', e => {
  const i = e.target, id = i.matches?.('img.full') && i.parentNode?.dataset.zoom;
  if (id && !S.info[id] && i.naturalWidth) { S.ratio[id] = i.naturalWidth / i.naturalHeight; fit(); }
}, true);
$('updates').onchange = e => { S.updates = e.target.checked; remember(); e.target.blur(); };
$('pairs').onchange = e => { S.pairs = e.target.checked; remember(); e.target.blur(); render(); };
$('show').onchange = e => { showOnly(e.target.value); e.target.blur(); };
$('only').onchange = e => { filterOnly(e.target.checked); e.target.blur(); };
const USE_TITLE = { sharp: 'Ostrość całego kadru', face: 'Ostrość twarzy głównych osób', expo: 'Jasność, prześwietlenia i czernie', clarity: 'Czystość obrazu bez szumu', frame: 'Ucięte twarze, przechył, miejsce wokół osób', comp: 'Położenie tematu względem wybranego wzorca' };
document.querySelector('#use .chips').innerHTML = Object.entries(USES).map(([k, t]) => `<label><span>${icon(k)}<input type="checkbox" id="use-${k}" aria-label="${t}. ${USE_TITLE[k]}"></span><span class="tip"><b>${t}</b>${USE_TITLE[k]}</span></label>`).join('');
const LEVELS = [['ścisłe', 'W serii tylko prawie identyczne zdjęcia'], ['zwykłe', 'W serii ta sama scena, także przy lekko przesuniętym kadrze'], ['luźne', 'W serii ta sama scena także po zmianie kadru lub zbliżeniu, do 3 minut przerwy']];
$('pattern').innerHTML = Object.entries(PATTERNS).map(([k, t]) => `<option value="${k}">${t}</option>`).join('');
$('use').onchange = e => {
  if (e.target.id === 'sort') return;
  if (e.target.id === 'pattern') S.pattern = e.target.value;
  else S.use[e.target.id.slice(4)] = e.target.checked;
  remember();
  S.dirty = true; e.target.blur(); render();
};
$('sort').onchange = e => { S.sort = e.target.value; remember(); S.dirty = true; e.target.blur(); render(); };
document.addEventListener('keydown', e => {
  if (S.asked) {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault(); if (!e.repeat) assign(e.key.toLowerCase()); return;
  }
  if (e.key === 'F11') { e.preventDefault(); if (!e.repeat) fullscreen(!S.full); return; }
  if (S.lib) { if ($('busy').hidden) (KO ? collageKey : AI.page ? aiKey : IM.open ? camKey : libKey)(e); return; }
  if (!$('crop').hidden || !$('light').hidden || !$('many').hidden || e.ctrlKey || e.altKey || e.metaKey || e.target.tagName === 'SELECT' || !$('busy').hidden || $('confirm').open || $('ask').open || $('tell').open || $('fileBox').open || $('hop').open) return;
  const k = e.key.toLowerCase();
  if (e.target.type === 'range' && /^(arrow|home|end|page)/.test(k)) return;
  wake();
  if (k === 'escape' && !$('tools').hidden) return options(false);
  if (k === 'escape' && S.menu) { shutMenu(); return $('verMenu')?.focus(); }
  if (k === 'escape' && S.zoom) return toggle('zoom');
  if (k === 'escape' && S.solo) return toggle('solo');
  if (k === 'escape' && S.full) return fullscreen(false);
  if (k === 'escape') return openLibrary();
  if (k === S.keys.undo) { e.preventDefault(); return undo(); }
  if ((S.view !== 'one' && S.view !== 'two') || S.cur == null) return;
  const own = Object.keys(S.keys).find(a => S.keys[a] === k);
  const decide = { keep: () => keep(S.cur), edit: () => toEdit(S.cur), drop: () => drop(S.cur), best, weaker, all: dropAll, next: nextFree };
  // przytrzymany klawisz przewija zdjęcia, a każda inna czynność wykonuje się raz
  const go = { right: () => move(1), left: () => move(-1), down: () => { step(1); render(); }, up: () => { step(-1); render(); } }[own];
  const act = go ?? (own && (() => e.repeat || (decide[own] ?? (() => toggle(own)))()));
  if (!act || ((k === ' ' || k === 'enter') && e.target.closest('button,input,summary'))) return;
  e.preventDefault(); act();
});
window.addEventListener('error', e => { if (e.message) report(`${e.message} (${e.filename}:${e.lineno}) ${e.error?.stack || ''}`); });
window.addEventListener('unhandledrejection', e => report('nieobsłużony błąd: ' + (e.reason?.stack || e.reason)));
// Zegar co sekundę zdradza, że okno przestało odpowiadać. W tle i po uśpieniu komputera przerwy są normalne.
let beat = Date.now(), seen = !document.hidden;
setInterval(() => {
  const gap = Date.now() - beat;
  if (gap > 4000 && gap < 6e5 && seen && !document.hidden) report(`okno nie odpowiadało przez ${Math.round(gap / 1000)} s, widok: ${S.view}, ujęć: ${S.shots.length}`);
  beat = Date.now(); seen = !document.hidden;
}, 1000);
recall();
if (S.full) fullscreen(true);
render();
/** Sprawdza w tle, czy na GitHubie jest nowsza wersja. Bez internetu nic się nie dzieje. */
async function checkUpdate() {
  if (S.shop || !S.updates) return;
  offer(await invoke('check_update'));
}
/** Sprawdzenie na życzenie, więc odpowiedź jest zawsze, także bez internetu. */
async function askUpdate() {
  const said = $('checkSaid');
  $('check').disabled = true; said.hidden = false; said.textContent = 'Sprawdzam…';
  try {
    const v = await invoke('check_update', { asked: true });
    said.textContent = v ? `Jest nowa wersja: ${v}.` : `Masz najnowszą wersję${S.version ? ` (${S.version})` : ''}.`;
    if (v) options(false);
    offer(v);
  } catch (e) { said.textContent = 'Nie udało się sprawdzić. ' + e; }
  $('check').disabled = false;
}
function offer(v) {
  if (!v) return;
  $('updateText').textContent = `Jest nowa wersja programu: ${v}. Oznaczenia i ustawienia zostaną bez zmian.`;
  $('update').hidden = false;
}
async function install() {
  // niezapisane jeszcze decyzje mają pierwszeństwo
  while (pending.length) await new Promise(r => setTimeout(r, 50));
  try {
    await busy('Pobieram nową wersję. Program sam uruchomi się ponownie, co może potrwać do minuty', () => invoke('install_update'));
  } catch (e) { S.note = 'Aktualizacja się nie udała, program działa dalej w dotychczasowej wersji. ' + e; report('aktualizacja: ' + e); render(); }
}
async function start() {
  const v = await invoke('version').catch(() => null), old = localStorage.getItem('version');
  S.version = v;
  if (v) { $('version').textContent = `Gemma PhotoSelector ${v}`; localStorage.setItem('version', v); }
  // program ze Sklepu aktualizuje Sklep, a odinstalowanie zabiera jego dane
  S.shop = await invoke('from_store').catch(() => false) === true;
  $('updatesRow').hidden = $('checkRow').hidden = S.shop; $('shopNew').hidden = $('shopData').hidden = !S.shop;
  checkUpdate().catch(e => report('sprawdzanie wersji: ' + e));
  const said = sessionStorage.getItem('note');
  sessionStorage.removeItem('note');
  const p = await invoke('initial'), note = said || (v && old && old !== v ? `Program jest teraz w wersji ${v}. Oznaczenia i ustawienia zostały bez zmian.` : '');
  // katalog z wiersza poleceń otwieramy od razu do selekcji
  if (!p || !await select(p, note, { session: false })) await openLibrary(p ? S.note : note);
  showNews(old);
}

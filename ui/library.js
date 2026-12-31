'use strict';
/* Biblioteka: ekran startowy. Korzysta z funkcji i ikon z app.js, a stan trzyma w `B`. */
Object.assign(ICONS, {
  sort: 'M8 5v14M4.500 15.500 8 19l3.500-3.500M16 19V5M12.500 8.500 16 5l3.500 3.500', go: 'M9.500 6l6 6-6 6', back: 'M19 12H5M11 6l-6 6 6 6',
  dir: 'M4 7.500A1.500 1.500 0 0 1 5.500 6H9l2 2.500h7.500A1.500 1.500 0 0 1 20 10v7.500a1.500 1.500 0 0 1-1.500 1.500h-13A1.500 1.500 0 0 1 4 17.500z',
  add: 'M4 7.500A1.500 1.500 0 0 1 5.500 6H9l2 2.500h7.500A1.500 1.500 0 0 1 20 10v7.500a1.500 1.500 0 0 1-1.500 1.500h-13A1.500 1.500 0 0 1 4 17.500zM12 11.200v5M9.500 13.700h5',
  scene: 'M4 5h16v9H4zM4 18h4M10 18h4M16 18h4', wall: 'M4 5v14M8 5h12v8H8zM8 16.500h5V19H8zM15.500 16.500H20V19h-4.500z', tiles: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
  cam: 'M4 8.500h3.500L9 6h6l1.500 2.500H20V18H4zM12 10.300a2.900 2.900 0 1 0 0 5.800 2.900 2.900 0 0 0 0-5.800z', mark: 'M5 12.500l4.500 4.500L19 7.500',
  fav: 'M12 19.500S4.500 15 4.500 9.700A4 4 0 0 1 12 7.800a4 4 0 0 1 7.500 1.900C19.500 15 12 19.500 12 19.500z', open: 'M12 4a8 8 0 1 0 8 8M12 7.500V12l3 2',
  date: 'M4 6.500h16V20H4zM4 10.500h16M8 4v4M16 4v4', lens: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 8.500a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7z', score: 'M5 19v-5M12 19V9M19 19V5',
  dots: 'M4.500 12a1 1 0 1 0 2 0 1 1 0 0 0-2 0M11 12a1 1 0 1 0 2 0 1 1 0 0 0-2 0M17.500 12a1 1 0 1 0 2 0 1 1 0 0 0-2 0',
  set: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 4.800v4.400M9 14.800v4.400',
});

/** @type {LibraryState} */
const B = { rev: 0, stamp: 0, ready: false, places: [], sessions: [], photos: [], cams: [], lenses: [], errors: [], scan: null, job: null,
  layout: 'scene', rail: 'months', sort: 'date', down: true, shut: {},
  view: 'sessions', sel: null, menu: null, f: {}, at: null, touched: new Set(), picked: new Set(), last: null, focus: null, into: null, look: null, moved: null, later: '', homes: [], drops: [], restorable: false, main: null, sent: null };
const KEPT = { layout: ['scene', 'wall'], rail: ['months', 'names', 'dirs'], sort: ['date', 'name', 'left', 'shots'], down: [true, false] };
try {
  const old = JSON.parse(localStorage.getItem('library')) ?? {};
  for (const k in KEPT) if (KEPT[k].includes(old[k])) B[k] = old[k];
  if (old.shut && typeof old.shut === 'object') B.shut = old.shut;
} catch { /* zostają domyślne */ }
const keepLook = () => { try { localStorage.setItem('library', JSON.stringify({ layout: B.layout, rail: B.rail, sort: B.sort, down: B.down, shut: B.shut })); } catch { /* bez zapisu działa do zamknięcia */ } };

const lib = $('library'), region = name => lib.querySelector(`[data-r="${name}"]`);
const MONTHS = ['styczeń', 'luty', 'marzec', 'kwiecień', 'maj', 'czerwiec', 'lipiec', 'sierpień', 'wrzesień', 'październik', 'listopad', 'grudzień'];
const dayMonth = format({ day: 'numeric', month: 'long' }), monthOf = t => new Date(t * 1000).toISOString().slice(0, 7);
const photosWord = n => pl(n, 'zdjęcie', 'zdjęcia', 'zdjęć'), sessionsWord = n => pl(n, 'sesja', 'sesje', 'sesji');
/** Zdjęcie z zapisanymi ustawieniami ma w adresie ich znacznik, więc po zmianie nie zostaje stary obraz. */
const pic = (p, kind = 'lthumb') => `http://photo.localhost/${kind}/${B.stamp}/${p.id}${p.look ? '/' + p.look : ''}`;
const LABELS = { none: 'Bez oznaczenia', ...MARKS };
const parts2 = path => path.split(/[\\/]/).filter(Boolean);
const nameOf = path => { const n = parts2(path).pop() ?? path; return /^[a-z]:$/i.test(n) ? 'Dysk ' + n.toUpperCase() : n; };
/** Foldery od dodanego do biblioteki aż do `path`, razem z nim. */
function chain(place, path) {
  const out = [place]; let at = place;
  for (const n of parts2(path.slice(place.length))) out.push(at = at.replace(/[\\/]$/, '') + '\\' + n);
  return out;
}
const placeOf = path => B.places.find(p => path === p.path || path.startsWith(p.path.replace(/[\\/]$/, '') + '\\'))?.path ?? path;
const crumbs = path => chain(placeOf(path), path).map(nameOf).join(' › ');
const within = (path, dir) => path === dir || path.startsWith(dir.replace(/[\\/]$/, '') + '\\');

/** „18–25 lipca 2026”, „8 listopada – 20 grudnia 2026”. */
function span(a, b) {
  const [x, y] = [day(a), day(b)];
  if (x === y) return y;
  if (monthOf(a) === monthOf(b)) return `${dayMonth(a).split(' ')[0]}–${y}`;
  return `${x.slice(-4) === y.slice(-4) ? dayMonth(a) : x} – ${y}`;
}

function digest(d) {
  const old = new Map(B.sessions.map(s => [s.id, s]));
  Object.assign(B, { places: d.places, main: d.main ?? null, cams: d.cams, lenses: d.lenses.map(x => x.includes('65535') ? '' : x), errors: d.errors, all: d });
  B.sessions = d.sessions.map(s => {
    const place = d.places[s.place], up = s.root === place.path ? [] : chain(place.path, s.root).slice(0, -1);
    return { ...s, name: nameOf(s.root), offline: place.offline, gone: place.gone, up, dir: up.at(-1) ?? '', photos: [], out: [], raws: [], spared: 0, lone: 0, keep: 0, edit: 0, drop: 0, kinds: 0, camSet: new Set(), first: Infinity, end: -Infinity };
  });
  const withJpg = new Set(d.shots.filter(x => x[11] & 1).map(x => x[2]));
  B.photos = []; B.drops = [];
  for (const [id, name, s, time, ratio, cam, lens, mark, fav, score, size, kinds, raw = 0, look = 0, collage = false] of d.shots) {
    const home = B.sessions[s], p = { id, name, s: home, time, ym: monthOf(time), ratio, cam: d.cams[cam], lens: d.lenses[lens], mark: mark ?? 'none', fav, score, size, raw, look, collage, jpg: !!(kinds & 1) };
    // RAW-y sesji liczymy ze wszystkich zdjęć, także teraz ukrytych
    if (raw) { if (mark === 'edit') home.spared++; else home.raws.push(p); } else if (kinds > 1) home.lone++;
    // odrzucone widać na swojej liście zawsze, także gdy „Pokazuj zdjęcia” je ukrywa
    if (mark === 'drop') { B.drops.push(p); home.out.push(p); }
    if (!visible(!!(kinds & 1), kinds > 1, mark, withJpg.has(s))) continue;
    B.photos.push(p); home.photos.push(p); home.kinds |= kinds;
  }
  B.hidden = d.shots.length - B.photos.length;
  for (const s of B.sessions) for (const p of s.photos.length ? s.photos : s.out) {
    s.first = Math.min(s.first, p.time); s.end = Math.max(s.end, p.time);
    if (p.cam) s.camSet.add(p.cam);
  }
  for (const s of B.sessions) s.from = origins(s.photos);
  B.homes = B.sessions.filter(s => s.out.length);
  B.sessions = B.sessions.filter(s => s.photos.length);
  for (const s of new Set([...B.sessions, ...B.homes])) {
    Object.assign(s, { date: span(s.first, s.end), short: s.first === s.end || day(s.first) === day(s.end) ? dayMonth(s.end) : span(s.first, s.end).replace(/ \d{4}$/, ''), month: monthOf(s.end), cam: [...s.camSet].join(' i '),
      types: [[1, 'JPG'], [2, 'RAF'], [4, 'NEF'], [8, 'ARW']].filter(k => s.kinds & +k[0]).map(k => k[1]).join(' + ') });
    tally(s);
    if (!s.photos.length) continue;
    // najpierw wybrana ręcznie, a potem ta sama co przed odświeżeniem, dopóki zdjęcie jest w sesji
    s.cover = s.photos.find(p => p.id === s.chosen) ?? s.photos.find(p => p.id === old.get(s.id)?.cover?.id && p.mark !== 'drop') ?? cover(s);
  }
  B.byId = new Map([...B.drops, ...B.photos].map(p => [p.id, p]));
  for (const id of B.picked) if (!B.byId.has(id)) B.picked.delete(id);
  B.ready = true;
}
function tally(s) {
  s.keep = s.edit = s.drop = 0;
  for (const p of s.photos) if (p.mark !== 'none') s[p.mark]++;
  s.done = s.keep + s.edit + s.drop; s.left = s.photos.length - s.done;
}
/** Najlepiej poziome, ulubione albo zostawione, z dobrą oceną. */
function cover(s) {
  const rank = p => (p.ratio > 1 ? 4 : 0) + (p.fav ? 3 : 0) + (p.mark === 'drop' ? -6 : p.mark === 'none' ? 0 : 2) + (p.score ?? 0) / 100;
  return s.photos.reduce((a, b) => rank(b) > rank(a) ? b : a);
}

/* Filtry i kolejność */
const thisMonth = () => new Date().toISOString().slice(0, 7);
const GROUPS = {
  cam: ['Aparat', () => B.cams.filter(Boolean).sort().map(x => [x, x]), (p, v) => p.cam === v],
  mark: ['Oznaczenie', () => Object.entries(LABELS), (p, v) => p.mark === v],
  fav: ['Ulubione', null, p => p.fav],
  open: ['Niedokończone', null, p => p.s.left > 0],
  kind: ['Wersje', null, (p, v) => suits(v, p, p.look)],
  date: ['Data', () => [[thisMonth(), 'Ten miesiąc'], ...[...new Set(B.photos.map(p => p.ym.slice(0, 4)))].sort().reverse().map(y => [y + '-', y])], (p, v) => p.ym.startsWith(v)],
  lens: ['Obiektyw', () => B.lenses.filter(Boolean).sort().map(x => [x, x]), (p, v) => p.lens === v],
  dir: ['Folder', () => folders().map(x => [x, nameOf(x)]), (p, v) => within(p.s.dir, v)],
  score: ['Ocena', () => [['hi', '80 i więcej'], ['mid', '60–79'], ['lo', 'Poniżej 60'], ['no', 'Bez oceny']], (p, v) => v === 'no' ? p.score == null : p.score != null && (v === 'hi' ? p.score >= 80 : v === 'mid' ? p.score >= 60 && p.score < 80 : p.score < 60)],
};
/** [nazwa, porównanie rosnąco, domyślnie malejąco, podpis malejąco, podpis rosnąco] */
const SORTS = {
  date: ['Data', (a, b) => a.end - b.end, true, 'Od najnowszych', 'Od najstarszych'],
  name: ['Nazwa', (a, b) => a.name.localeCompare(b.name, 'pl', { numeric: true }), false, 'Nazwy Z–A', 'Nazwy A–Z'],
  left: ['Zostało do przejrzenia', (a, b) => a.left - b.left, true, 'Najwięcej zostało', 'Najmniej zostało'],
  shots: ['Liczba ujęć', (a, b) => a.photos.length - b.photos.length, true, 'Najwięcej ujęć', 'Najmniej ujęć'],
};
const folders = () => [...new Set([...B.places.map(p => p.path), ...(B.main ? [B.main] : []), ...B.sessions.flatMap(s => s.up)])].sort((a, b) => a.localeCompare(b, 'pl', { numeric: true }));
/** W widoku sesji „Ulubione” znaczy ulubione sesje, w pozostałych zdjęcia. */
const passes = (p, skip) => Object.keys(B.f).every(k => k === skip || (k === 'mark' && B.view === 'drops') || (k === 'fav' ? B.view === 'favs' || (B.view === 'sessions' ? p.s.star : p.fav) : GROUPS[k][2](p, B.f[k])));
const order = (a, b) => (B.down ? -1 : 1) * SORTS[B.sort][1](a, b) || b.end - a.end || a.name.localeCompare(b.name, 'pl');
function compute() {
  const favs = B.view === 'favs', drops = B.view === 'drops', groups = [];
  for (const s of drops ? B.homes : B.sessions) {
    const photos = (drops ? s.out : s.photos).filter(p => (!favs || p.fav || B.touched.has(p.id)) && passes(p));
    if (photos.length) groups.push({ s, photos });
  }
  groups.sort((a, b) => order(a.s, b.s));
  B.groups = groups;
  B.list = groups.map(g => g.s);
  B.shown = groups.flatMap(g => g.photos);
  // wersje jednego zdjęcia stoją razem; ze zwiniętych na ścianie zostaje jedna
  B.kin = new Map();
  for (const g of groups) {
    g.view = g.photos;
    if (drops || !g.s.from.size) continue;
    g.view = bundle(g.photos, g.s.from).flatMap(u => {
      if (u.length < 2) return u;
      const k = { u, key: kinKey(g.s.root, u[0]) };
      k.folded = isFolded(k.key);
      for (const p of u) B.kin.set(p.id, k);
      return k.folded ? [front(u, k.key, p => p.mark === 'drop')] : u;
    });
  }
  B.line = groups.flatMap(g => g.view);
  B.stars = favs ? B.sessions.filter(s => (s.star || B.touched.has('s' + s.id)) && s.photos.some(p => passes(p))).sort(order) : [];
  const opened = B.sessions.filter(s => s.opened).sort((a, b) => b.opened - a.opened);
  B.hero = opened.find(s => s.left && !s.offline) ?? opened[0] ?? [...B.sessions].sort((a, b) => b.end - a.end)[0] ?? null;
}
const eyebrow = s => s === B.hero && s.opened ? 'Ostatnia selekcja' : !s.left ? 'Zakończona' : s.done ? 'Niedokończona' : 'Nowa sesja';
const away = s => s.gone ? 'Brak folderu' : 'Dysk odłączony';
const action = s => s.offline ? away(s) : !s.left ? 'Otwórz selekcję' : s.done ? 'Kontynuuj' : 'Zacznij selekcję';
const stateOf = s => s.offline ? away(s) : !s.left ? 'Gotowe' : s.done ? `Zostało ${s.left}` : 'Nowa';
const segs = s => `<span class="segs" role="img" aria-label="Przejrzane ${s.done} z ${s.photos.length}">${['keep', 'edit', 'drop'].map(m => `<i class="${m}" style="width:${(s[m] / s.photos.length * 100).toFixed(1)}%"></i>`).join('')}</span>`;

/* Wspólne części */
const act = (name, label, more = '') => `data-a="${name}" aria-label="${esc(label)}" title="${esc(label)}" ${more}`;
const starLabel = s => s.star ? 'Usuń sesję z ulubionych' : 'Dodaj sesję do ulubionych';
const starButton = (s, cls) => `<button class="${cls}${s.star ? ' on' : ''}" ${act('star:' + s.id, starLabel(s), `aria-pressed="${s.star}"`)}>${icon('fav')}</button>`;
const smallStar = s => s.star ? `<svg class="sm" role="img" aria-label="Ulubiona" viewBox="0 0 24 24"><path d="${ICONS.fav}"/></svg>` : '';
const brand = () => `<span class="logo">${document.querySelector('header .logo').innerHTML}</span><b class="pname"><small>Gemma</small><span>PhotoSelector${S.version ? `<small class="ver" title="Wersja programu">${esc(S.version)}</small>` : ''}</span></b>${scanNote()}`;
const scanNote = () => B.scan?.[1] ? `<span class="scan" role="status">Wczytuję ${B.scan[0]} z ${B.scan[1]}</span>` : '';
const option = (a, label, on) => `<button class="opt" data-a="${esc(a)}" aria-pressed="${on}">${esc(label)}</button>`;
function sorter() {
  const open = B.menu === 'sort', by = SORTS[B.sort];
  return `<div class="bar"><span class="chip"><button class="h" data-a="menu:sort" aria-expanded="${open}" title="Kolejność">${icon('sort')}${by[B.down ? 3 : 4]}</button>${open ? `<span class="pop"><span class="opts"><b>Sortuj według</b>${Object.entries(SORTS).map(([k, s]) => option('sort:' + k, s[0], k === B.sort)).join('')}<b class="cut">Kolejność</b>${[by[2], !by[2]].map(d => option('way:' + (d ? 1 : ''), by[d ? 3 : 4], d === B.down)).join('')}</span></span>` : ''}</span></div>`;
}
function filters() {
  const options = k => `<span class="opts"><b>${GROUPS[k][0]}</b>${GROUPS[k][1]().map(([v, t]) => option(`filter:${k}:${v}`, t, B.f[k] === v)).join('')}</span>`;
  const versions = () => {
    const on = B.f.kind ?? '', open = B.menu === 'versions', list = (B.view === 'drops' ? B.drops : B.photos).filter(p => passes(p, 'kind')), n = Object.fromEntries(Object.keys(PICKS).map(k => [k, list.filter(p => suits(k, p, p.look)).length]));
    return !on && !n.copy ? '' : `<span class="chip${on ? ' on' : ''}"><button class="h" data-a="menu:versions" aria-expanded="${open}">${icon('pile')}${on ? PICKS[on] : 'Wersje'}</button>${on ? `<button class="x" ${act('unfilter:kind', 'Pokaż wszystkie zdjęcia')}>${icon('drop')}</button>` : ''}${open ? versionMenu(on, n, B.kin.size > 0, k => `data-a="${k ? 'only:' + k : 'unfilter:kind'}"`, v => `data-a="foldall:${v}"`) : ''}</span>`;
  };
  const chip = k => {
    const on = k in B.f, [title, list] = GROUPS[k], open = B.menu === k;
    return `<span class="chip${on ? ' on' : ''}"><button class="h" data-a="${list && k !== 'dir' ? 'menu:' + k : k === 'dir' ? 'dirs' : 'filter:' + k + ':1'}" aria-pressed="${on}">${icon(k)}${esc(on && list ? list().find(x => x[0] === B.f[k])?.[1] ?? B.f[k] : title)}</button>${on ? `<button class="x" ${act('unfilter:' + k, 'Wyłącz filtr ' + title)}>${icon('drop')}</button>` : ''}${open ? `<span class="pop">${options(k)}</span>` : ''}</span>`;
  };
  const extra = ['date', 'lens', 'score'], kinds = `<span class="opts"><b>Pokazuj</b>${[['jpg', 'Tylko JPG'], ['raw', 'Tylko z RAW'], ['all', 'Wszystkie']].map(([k, t]) => option('show:' + k, t, S.show === k)).join('')}</span>`;
  return `<div class="bar filters" role="group" aria-label="Filtry">${['cam', 'mark', 'fav', 'open'].filter(k => k !== 'fav' || B.view !== 'favs').filter(k => k !== 'mark' || B.view !== 'drops').map(chip).join('')}${[...extra, 'dir'].filter(k => k in B.f).map(chip).join('')}${S.show === 'raw' ? `<span class="chip on"><button class="h" data-a="menu:more">Tylko z RAW</button><button class="x" ${act('show:jpg', 'Pokaż też zdjęcia bez RAW')}>${icon('drop')}</button></span>` : ''}${versions()}<span class="chip"><button class="h" data-a="menu:more" aria-expanded="${B.menu === 'more'}">${icon('set')}Więcej</button>${B.menu === 'more' ? `<span class="pop wide">${kinds}${extra.filter(k => GROUPS[k][1]().length).map(options).join('')}</span>` : ''}</span>${Object.keys(B.f).length ? '<button class="h unfilter" data-a="wipe">Wyczyść</button>' : ''}</div>`;
}
/** Rozmiar tego, co trafi do Kosza. RAW zostaje, gdy wyłączono usuwanie par. */
const binSize = list => list.reduce((n, p) => n + p.size - (S.pairs ? 0 : p.raw), 0);
/** Zdjęcia, które przeniesie przycisk: zaznaczone, a bez zaznaczenia wszystkie z listy. Z odłączonych dysków się nie da. */
const binned = () => B.shown.filter(p => !p.s.offline && (!B.picked.size || B.picked.has(p.id)));
function dropsHead() {
  const list = B.shown, go = binned(), off = list.filter(p => p.s.offline).length, shots = n => pl(n, 'ujęcie', 'ujęcia', 'ujęć');
  const kept = !S.pairs && list.some(p => p.raw), wait = B.job && !B.job.ended;
  return `<h1>Odrzucone</h1><p>${shots(list.length)} z ${pl(B.groups.length, 'sesji', 'sesji', 'sesji')}, ${mb(binSize(list))}. Sprawdź listę, zanim przeniesiesz je do Kosza Windows.</p>${kept ? '<p class="note">Pliki RAW zostaną na dysku, bo tak wybrano w ustawieniach.</p>' : ''}${off ? `<p class="note">Na odłączonym dysku: ${off}. Te zostaną na liście.</p>` : ''}<div class="acts">${go.length ? `<button class="warn" data-a="bin"${wait ? ' disabled title="Poczekaj na koniec przenoszenia zdjęć"' : ''}>${icon('bin')}Przenieś ${shots(go.length)} do Kosza</button>` : ''}${B.restorable ? unbin() : ''}</div>`;
}
const rawsWord = n => pl(n, 'plik RAW', 'pliki RAW', 'plików RAW');
/** Tylko tam, gdzie jest co usunąć: pary, których RAW nie czeka na edycję. */
const rawsOf = s => s.raws.length && !s.offline ? s.raws : null;
const unbin = () => '<button class="soft" data-a="unbin">Przywróć ostatnio usunięte</button>';
/** Z zaznaczonych zdjęć powstaje kolaż, a jeden zaznaczony kolaż można poprawić. */
function collageButton() {
  const list = [...B.picked].map(id => B.byId.get(id)), old = list.length === 1 && list[0].collage;
  return `<button class="main green" data-a="collage"${list.some(p => p.s.offline) ? ' disabled title="Podłącz dysk ze zdjęciami"' : ''}>${icon('collage')}${old ? 'Popraw kolaż' : 'Zrób kolaż'}</button>`;
}
function slot() {
  const j = B.job;
  if (B.picked.size) {
    const size = [...B.picked].reduce((n, id) => n + B.byId.get(id).size, 0);
    return `<div class="bar slot" role="group" aria-label="Zaznaczone zdjęcia"><span class="txt"><b>Zaznaczono ${B.picked.size}</b><span>${mb(size)}</span></span>${B.view !== 'sessions' && B.shown.some(p => !B.picked.has(p.id)) ? '<button class="h" data-a="all">Zaznacz wszystkie</button>' : ''}<button class="h" data-a="none">Odznacz</button>${B.picked.size === 1 && B.view !== 'drops' ? `<button class="h" data-a="cover" title="Pokazuj to zdjęcie na kafelku sesji">${icon('title')}Ustaw jako okładkę</button>` : ''}${B.view === 'drops' ? `<button class="main" data-a="undrop">${icon('undo')}Cofnij odrzucenie</button></div>` : `${collageButton()}<button class="main" data-a="into"${j && !j.ended ? ' disabled title="Poczekaj na koniec poprzedniego przenoszenia"' : ''}>${icon('add')}Dodaj do folderu</button></div>`}`;
  }
  if (!j) return !B.sent ? '' : `<div class="bar slot" role="status"><span class="txt">${esc(B.sent.text)}</span>${B.sent.show ? '<button class="h" data-a="showsent">Pokaż</button>' : B.restorable && B.sent.back ? `<button class="h" data-a="unbin">${B.sent.back}</button>` : ''}<button class="h ic" ${act('closesent', 'Ukryj')}>${icon('drop')}</button></div>`;
  const n = j.done - j.failed, bad = j.failed ? ` <em title="${esc(j.error)}">Nie udało się: ${j.failed}. ${esc(j.error)}</em>` : '';
  const text = !j.ended ? `${j.undo ? 'Cofam' : j.move ? 'Przenoszenie' : 'Kopiowanie'}${j.undo ? '' : ` do „${esc(j.name)}”`}: ${j.done} z ${j.total}`
    : j.undo ? j.failed ? 'Nie wszystko udało się cofnąć.' : j.move ? 'Cofnięto. Zdjęcia są tam, gdzie były.' : 'Cofnięto. Kopie są w Koszu Windows.'
      : `${j.stopped ? 'Przerwano. ' : ''}${j.move ? 'Przeniesiono' : 'Skopiowano'} ${photosWord(n)} do „${esc(j.name)}”`;
  return `<div class="bar slot" role="status"><span class="txt">${text}${bad}</span>${j.ended ? '' : `<i class="run" style="--p:${j.done / j.total}"></i>`}${j.ended && !j.undo && n ? '<button class="h" data-a="showjob">Pokaż</button>' : ''}${j.ended && j.can_undo ? '<button class="h" data-a="undojob">Cofnij</button>' : ''}<button class="h ic" ${act('closejob', j.ended ? 'Ukryj' : 'Przerwij')}>${icon('drop')}</button></div>`;
}
function empty() {
  if (!B.ready) return '';
  if (!B.places.length) return ['Dodaj folder ze zdjęciami', 'Wskaż folder, w którym trzymasz sesje, także na dysku zewnętrznym. Zdjęcia zostaną na swoim miejscu.', `<button class="main" data-a="add">${icon('add')}Dodaj folder</button>`];
  if (B.view === 'drops' && !B.drops.length && (B.photos.length || B.hidden)) return ['Nic nie jest odrzucone', 'Zdjęcia odrzucone podczas selekcji zbiorą się tutaj ze wszystkich sesji.', B.restorable ? unbin() : ''];
  if (B.view === 'drops' && B.groups.length) return '';
  if (!B.photos.length && B.hidden) return ['Nie ma zdjęć z RAW', 'W ustawieniach wybrano pokazywanie tylko zdjęć, które mają RAW.', '<button class="main" data-a="show:jpg">Pokaż JPG</button>'];
  if (!B.photos.length) return B.scan || B.busy ? ['Wczytuję zdjęcia', B.scan?.[1] ? `${B.scan[0]} z ${B.scan[1]}` : 'Szukam plików w folderach.', `<span class="well"><i style="width:${B.scan?.[1] ? B.scan[0] / B.scan[1] * 100 : 0}%"></i></span>`]
    : B.places.every(p => p.gone) ? ['Nie ma folderu ze zdjęciami', 'Jeśli ma nową nazwę albo inne miejsce, dodaj go od nowa.', `<button class="main" data-a="add">${icon('add')}Dodaj folder</button>`]
    : B.places.every(p => p.offline) ? ['Dysk ze zdjęciami jest odłączony', 'Podłącz go i odśwież bibliotekę.', '<button class="main" data-a="refresh">Odśwież</button>']
      : ['Nie ma tu zdjęć', 'W dodanych folderach nie ma plików JPG, RAF, NEF ani ARW.', '<button class="main" data-a="add">Dodaj inny folder</button>'];
  if (B.groups.length || B.stars.length) return '';
  return Object.keys(B.f).length ? ['Nic nie pasuje do filtrów', 'Wyłącz jeden z nich albo pokaż wszystko.', '<button class="main" data-a="wipe">Wyczyść filtry</button>'] : ['Nie masz jeszcze ulubionych', 'Kliknij serduszko na zdjęciu albo na sesji, a pojawi się tutaj.', ''];
}

/* Lewa kolumna osi czasu i skala miesięcy */
function months() {
  const all = [...new Set(B.sessions.map(s => s.month))].sort(), top = Math.max(1, ...all.map(m => monthCount(m)));
  if (!(B.sort === 'date' && !B.down)) all.reverse();
  return all.map((m, i) => ({ m, year: all[i - 1]?.slice(0, 4) === m.slice(0, 4) ? '' : m.slice(0, 4), name: MONTHS[m.slice(5) - 1], n: monthCount(m), bar: Math.sqrt(monthCount(m) / top) * 100, off: !B.list.some(s => s.month === m) }));
}
const monthCount = m => B.sessions.reduce((n, s) => n + (s.month === m ? s.photos.length : 0), 0);
const scale = () => months().map(x => `${x.year ? `<b>${x.year}</b>` : ''}<button data-a="month:${x.m}" data-m="${x.m}" aria-label="${x.name} ${x.m.slice(0, 4)}"${x.off ? ' disabled' : ''}>${x.name.slice(0, 3)}<i></i></button>`).join('');
function tree() {
  const s = B.sessions.filter(s => s.photos.some(p => passes(p, 'dir'))).sort(order), all = folders().filter(d => s.some(x => within(x.dir, d) && x.dir)), out = [];
  const leaf = (x, depth) => out.push(`<button class="leaf" data-a="reach:${x.id}" data-s="${x.id}" style="padding-left:${20 + depth * 12}px" title="${esc(x.root)}"><img loading="lazy" alt="" src="${pic(x.cover)}"><span>${esc(x.name)}</span>${smallStar(x)}</button>`);
  const grow = (d, depth) => {
    const mine = s.filter(x => x.dir && within(x.dir, d)), open = !B.shut[d], name = esc(nameOf(d)), off = B.places.find(p => p.path === d && p.offline);
    out.push(`<div class="d${B.f.dir === d ? ' now' : ''}" style="padding-left:${6 + depth * 12}px"><button class="fold" data-a="fold:${esc(d)}" aria-expanded="${open}" aria-label="${open ? 'Zwiń' : 'Rozwiń'} ${name}">${icon('go')}</button><button class="dir" data-a="filter:dir:${esc(d)}" aria-pressed="${B.f.dir === d}" title="Pokaż tylko: ${esc(d)}"><span>${name}</span><em>${off ? off.gone ? 'brak' : 'odłączony' : mine.length}</em></button></div>`);
    if (!open) return;
    const kids = all.filter(x => x !== d && within(x, d) && !all.some(y => y !== d && y !== x && within(y, d) && within(x, y)));
    if (B.sort === 'date' && B.down) kids.reverse();
    kids.forEach(x => grow(x, depth + 1));
    s.filter(x => x.dir === d || !x.dir && x.root === d).forEach(x => leaf(x, depth + 1));
  };
  all.filter(d => B.places.some(p => p.path === d)).forEach(d => grow(d, 0));
  s.filter(x => !x.dir && !all.includes(x.root)).forEach(x => leaf(x, 0));
  return out.join('');
}
function rail() {
  const tabs = [['months', 'Miesiące'], ['names', 'Nazwy'], ['dirs', 'Foldery']];
  return `<div class="brand">${brand()}</div><div class="lseg" role="group" aria-label="Lista">${tabs.map(([k, t]) => `<button data-a="rail:${k}" aria-pressed="${B.rail === k}">${t}</button>`).join('')}</div>
    <nav class="years" aria-label="Skocz do">${B.rail === 'months' ? months().map(x => `${x.year ? `<b>${x.year}</b>` : ''}<button class="m" data-a="month:${x.m}" data-m="${x.m}"${x.off ? ' disabled' : ''}><span class="two"><span>${x.name}</span><span>${x.n}</span></span><i style="width:${x.bar}%"></i></button>`).join('')
      : B.rail === 'names' ? B.list.map(s => `<button class="n" data-a="reach:${s.id}" data-s="${s.id}"><img loading="lazy" alt="" src="${pic(s.cover)}"><span><b>${esc(s.name)}</b><span class="two"><span>${stateOf(s)}</span>${smallStar(s)}</span></span></button>`).join('') : tree()}</nav>`;
}
/** Podświetla miejsce, w którym jest teraz lista. Bez podmiany kolumny, żeby miniatury nie mrugały. */
function markNow() {
  const at = B.list.find(s => s.id === B.at) ?? (B.view === 'sessions' ? B.list.find(s => s === B.hero) : null) ?? B.list[0];
  for (const b of lib.querySelectorAll('.years [data-m],.scale [data-m],.years [data-s]')) {
    const now = !!at && (b.dataset.m ? b.dataset.m === at.month : +b.dataset.s === at.id);
    if (now !== b.classList.contains('now')) { b.classList.toggle('now', now); if (now) b.scrollIntoView({ block: 'nearest' }); }
    b.setAttribute('aria-current', now);
  }
}

/* Karty sesji */
const card2 = (s, { hero = false, wide = false } = {}) => ({ id: s.id, cls: `k${hero ? ' hero' : wide ? ' wide' : ''}${s.offline ? ' away' : ''}${B.view === 'favs' && !s.star ? ' out' : ''}`,
  html: `<img loading="lazy" decoding="async" alt="" src="${pic(s.cover, hero ? 'lview' : 'lthumb')}"><button class="hit" data-a="enter:${s.id}" aria-label="${action(s)}: ${esc(s.name)}"></button>${starButton(s, 'fv')}${cardTools(s)}<div class="lcap">${hero ? `<span class="eye">${eyebrow(s)}</span>` : ''}<h2>${esc(s.name)}</h2><span class="two"><span>${s.date}${s.cam ? ', ' + esc(s.cam) : ''}</span><span>${stateOf(s)}</span></span>${s.left ? segs(s) : ''}${hero ? `<span class="go"><button class="main" data-a="enter:${s.id}"${s.offline ? ' disabled' : ''}>${action(s)}${icon('next')}</button><span>Przejrzane ${s.done} z ${s.photos.length}</span></span>` : ''}</div>` });
/** Usuwanie na karcie sesji. Widać je po najechaniu, tak jak serduszko. */
const cardTools = s => B.view !== 'sessions' || s.offline ? '' : `<span class="wipe"><button class="bad" ${act('whole:' + s.id, 'Usuń sesję ' + s.name)}>${icon('bin')}</button>${rawsOf(s) ? `<button class="bad" ${act('raws:' + s.id, 'Usuń RAW-y, JPG-i zostaną: ' + s.name)}>${icon('raw')}</button>` : ''}<button ${act('title:' + s.id, 'Zmień okładkę: ' + s.name)}>${icon('title')}</button></span>`;
function wall() {
  const rest = B.list.filter(s => s !== B.hero), many = [...rest].sort((a, b) => b.photos.length - a.photos.length)[Math.floor(rest.length / 8)]?.photos.length ?? Infinity;
  return [...(B.list.includes(B.hero) ? [card2(B.hero, { hero: true })] : []), ...rest.map(s => card2(s, { wide: rest.length > 5 && s.photos.length >= many }))];
}
/** Rzadsze czynności sesji: okładka, a pod kreską usuwanie. */
function stageMore(s) {
  const open = B.menu === 'stage';
  return `<span class="chip"><button class="bar solo" data-a="menu:stage" aria-expanded="${open}">${icon('dots')}Więcej</button>${open ? `<span class="pop"><span class="opts"><button class="opt pic" data-a="collagefrom:${s.id}">${icon('collage')}Zrób kolaż…</button><button class="opt pic" data-a="title:${s.id}">${icon('title')}Zmień okładkę</button><button class="opt pic" data-a="take:${s.id}">${icon('copy')}Kopiuj zdjęcia…</button>${aiMenu(s)}<i class="line"></i>${rawsOf(s) ? `<button class="opt pic bad" data-a="raws:${s.id}" title="Przenieś RAW-y tej sesji do Kosza. JPG-i zostaną">${icon('raw')}Usuń RAW-y</button>` : ''}<button class="opt pic bad" data-a="spare:${s.id}" title="Zostaw same gotowe wersje. Najpierw zobaczysz listę">${icon('layers')}Usuń oryginały…</button><button class="opt pic bad" data-a="whole:${s.id}" title="Przenieś całą sesję do Kosza">${icon('bin')}Usuń sesję</button></span></span>` : ''}</span>`;
}
function stage(s) {
  return `<p class="eye">${eyebrow(s)}</p><h1>${esc(s.name)}</h1><p class="sub">${s.date}${s.cam ? ', ' + esc(s.cam) : ''}, ${pl(s.photos.length, 'ujęcie', 'ujęcia', 'ujęć')} ${s.types}</p>
    <div class="how">${segs(s)}<span class="two"><span>Przejrzane ${s.done} z ${s.photos.length}</span><span>${s.left ? 'Zostało ' + s.left : 'Gotowe'}</span></span></div>
    <div class="acts"><button class="main" data-a="enter:${s.id}"${s.offline ? ' disabled' : ''}>${action(s)}${icon('next')}</button><button class="bar solo" data-a="see:${s.id}">${icon('tiles')}Zobacz zdjęcia</button>${s.offline ? '' : stageMore(s)}${starButton(s, 'bar round heart')}</div>`;
}
/** Zdjęcie na całe okno. Kolejne adresy to coraz ostrzejsze wersje. */
function curtain(box, id, urls) {
  if (box.dataset.id === String(id)) return;
  box.dataset.id = id;
  if (!urls.length) return box.replaceChildren();
  for (const url of urls) {
    const img = new Image();
    img.alt = '';
    img.onload = () => {
      if (box.dataset.id !== String(id)) return;
      const under = [...box.children];
      box.append(img); img.getBoundingClientRect(); img.classList.add('in');
      setTimeout(() => under.forEach(x => x.remove()), 400);
    };
    img.src = url;
  }
}
/** Okładka sesji: najpierw miniatura, a gdy będzie gotowy, ostry podgląd. */
const scenery = p => curtain(region('bg'), p?.id ?? '', p ? [pic(p), pic(p, 'lview')] : []);

/* Zdjęcia: układ liczymy dla wszystkich, a w oknie są tylko wiersze widoczne na ekranie. */
const F = { items: [], sig: '', height: 0, nodes: new Map() };
const scroller = region('scroll'), flowBox = region('flow');
function plate(width) {
  const favs = B.view === 'favs', big = favs ? Math.min(320, width / 2.6) : B.layout === 'scene' ? 212 : 186;
  return favs ? { h: big, gap: 16, x: width > 900 ? 272 : 200, head: 44, min: 210, pad: 44 } : { h: big, gap: B.layout === 'scene' ? 6 : 10, x: 0, head: 50, min: 0, pad: 36 };
}
function arrange() {
  const width = flowBox.clientWidth; if (!width) return;
  const o = plate(width), room = width - o.x;
  const sig = [B.view, B.layout, width, ...B.groups.map(g => g.s.id + ':' + g.view.map(p => p.id + (B.kin.get(p.id)?.folded ? 'z' : '')).join())].join('|');
  if (sig === F.sig) return dressAll();
  // to samo zdjęcie zostaje na górze ekranu, gdy lista się zmieni
  const y0 = scroller.scrollTop - flowBox.offsetTop, was = F.sig && y0 > 0 ? F.items.flatMap(i => i.rows.map(r => [i.y + r.y, r])).find(x => x[0] + x[1].h > y0) : null;
  F.sig = sig; F.items = []; F.nodes.clear(); flowBox.replaceChildren();
  let y = 0;
  for (const g of B.groups) {
    const rows = []; let at = o.head, row = [], sum = 0;
    const close = h => { rows.push({ y: at, h, photos: row }); at += h + o.gap; row = []; sum = 0; };
    for (const [i, p] of g.view.entries()) {
      row.push(p); sum += p.ratio;
      // wersji jednego zdjęcia nie dzielimy między wiersze, o ile ten nie zrobi się za niski
      if (sum * o.h + o.gap * (row.length - 1) >= room && !(mates(p, g.view[i + 1]) && (sum + g.view[i + 1].ratio) * o.h * .65 < room)) close((room - o.gap * (row.length - 1)) / sum);
    }
    if (row.length) close(o.h);
    const height = Math.max(at - o.gap, o.min) + o.pad;
    F.items.push({ g, y, height, rows, x: o.x, gap: o.gap });
    y += height;
  }
  F.height = y;
  flowBox.style.height = y + 'px';
  if (was) for (const i of F.items) for (const r of i.rows) if (r.photos.includes(was[1].photos[0]) || r.photos.some(p => p.id === was[1].photos[0].id)) { scroller.scrollTop = flowBox.offsetTop + i.y + r.y + (y0 - was[0]); break; }
  fill();
}
/** Czy zdjęcie `b` jest następną rozłożoną wersją zdjęcia `a`. */
const mates = (a, b) => { const k = b && B.kin.get(a.id); return !!k && !k.folded && k === B.kin.get(b.id); };
const cell = (p, r, x) => `<span class="ph" data-p="${p.id}" style="left:${x.toFixed(1)}px;width:${(p.ratio * r.h).toFixed(1)}px"><img decoding="async" alt="" draggable="false" src="${pic(p)}"><button class="hit" data-a="look:${p.id}"></button><span class="mk"></span><button class="fv" data-a="fav:${p.id}">${icon('fav')}</button><button class="ck" data-a="pick:${p.id}"><span>${icon('keep')}</span></button></span>`;
function groupHead(g) {
  const full = g.photos.every(p => B.picked.has(p.id)), many = `<button class="many" data-a="many:${g.s.id}">${full ? 'Odznacz sesję' : 'Zaznacz sesję'}</button>`;
  const raws = B.view === 'photos' && rawsOf(g.s) ? `<button class="many bad" data-a="raws:${g.s.id}" title="Przenieś RAW-y tej sesji do Kosza. JPG-i zostaną">Usuń RAW-y</button>` : '';
  const whole = B.view === 'photos' && !g.s.offline ? `<button class="many bad" data-a="whole:${g.s.id}" title="Przenieś całą sesję do Kosza">Usuń sesję</button>` : '';
  return B.view === 'favs' ? `<h2>${esc(g.s.name)}</h2><p>${g.s.date}</p><p>${esc(g.s.cam)}</p><p>${photosWord(g.photos.filter(p => p.fav).length)}</p>${many}` : `<h2>${g.s.date}<span>${esc([g.s.name, g.s.cam].filter(Boolean).join(', '))}</span></h2>${many}${raws}${whole}`;
}
function fill() {
  if (B.view === 'sessions') return;
  const top = scroller.scrollTop - flowBox.offsetTop - 500, end = top + scroller.clientHeight + 1000, keep = new Set();
  for (const i of F.items) {
    if (i.y > end || i.y + i.height < top) continue;
    const k = 's' + i.g.s.id; keep.add(k);
    let box = F.nodes.get(k);
    if (!box) {
      box = document.createElement('section'); box.className = 'grp'; box.style.cssText = `top:${i.y}px;height:${i.height}px`;
      box.innerHTML = '<div class="gh"></div>';
      F.nodes.set(k, box); flowBox.append(box);
    }
    put(box.firstChild, groupHead(i.g));
    i.rows.forEach((r, n) => {
      if (i.y + r.y > end || i.y + r.y + r.h < top) return;
      const rk = k + '-' + n; keep.add(rk);
      if (F.nodes.has(rk)) return;
      const el = document.createElement('div'); let x = i.x;
      el.className = 'ln'; el.style.cssText = `top:${r.y}px;height:${r.h}px`;
      let from = x; const under = [], over = [];
      const cells = r.photos.map((p, n) => {
        const c = cell(p, r, x), next = r.photos[n + 1]; x += p.ratio * r.h + i.gap;
        if (mates(p, next)) over.push(`<span class="knotat" style="left:${(x - i.gap / 2).toFixed(1)}px">${knot(`data-a="knot:${p.id}"`)}</span>`);
        else { if (B.kin.has(p.id) && !B.kin.get(p.id).folded) under.push(`<span class="kinplate" style="left:${(from - 5).toFixed(1)}px;width:${(x - i.gap - from + 10).toFixed(1)}px"></span>`); from = x; }
        return c;
      });
      el.innerHTML = [...under, ...cells, ...over].join('');
      for (const c of el.querySelectorAll('.ph')) dressCell(c);
      F.nodes.set(rk, el); box.append(el);
    });
  }
  for (const [k, el] of F.nodes) if (!keep.has(k)) { el.remove(); F.nodes.delete(k); }
}
/** Oznaczenie, serduszko i zaznaczenie na gotowym zdjęciu. */
function dressCell(el) {
  const p = B.byId.get(+el.dataset.p); if (!p) return;
  const kin = B.kin.get(p.id), width = parseFloat(el.style.width), on = kinIds(p.id).some(id => B.picked.has(id)), [, hit, mk, fv, ck] = el.children;
  el.className = `ph${kin?.folded ? ' pile' : ''}${kin && width < (kin.folded ? 90 + kin.u.length * 75 : 150) ? ' narrow' : ''}${kin && width < 190 ? ' tiny' : ''}${(B.view === 'favs' ? !p.fav : B.view !== 'drops' && p.mark === 'drop') ? ' out' : ''}${on ? ' chosen' : ''}`;
  hit.setAttribute('aria-label', [p.name, p.s.name, LABELS[p.mark], p.score == null ? '' : 'ocena ' + p.score].filter(Boolean).join(', '));
  mk.className = 'mk ' + p.mark; put(mk, p.mark === 'none' ? '' : icon(p.mark));
  for (const [b, v, label] of [[fv, p.fav, p.fav ? 'Usuń z ulubionych' : 'Dodaj do ulubionych'], [ck, on, on ? 'Odznacz zdjęcie' : 'Zaznacz zdjęcie']]) {
    b.classList.toggle('on', v); b.setAttribute('aria-pressed', v); b.setAttribute('aria-label', label); b.title = label;
  }
  ck.classList.toggle('soft', !on && B.picked.size > 0);
  if (!kin) return;
  const name = versionName(kin.u, p), html = kin.folded ? pileButton(kin.u.length, `data-a="knot:${p.id}"`) + versionSwitch(kin, p)
    : `<span class="lab">${name}${p.score == null ? '' : ` <b>${p.score}</b>`}${p === kin.u[0] || isCopy(kin.u[0]) ? '' : gain(p.score, kin.u[0].score)}</span>`;
  // przyciski wersji leżą bezpośrednio na zdjęciu, za stałymi pięcioma elementami
  if (el._kin === html) return;
  el._kin = html;
  while (el.children.length > 5) el.lastChild.remove();
  el.insertAdjacentHTML('beforeend', html);
}
const versionSwitch = (kin, p) => switcher(kin.u.map(x => [versionName(kin.u, x), x.score, x === p, x.mark === 'none' ? null : x.mark, `data-a="version:${x.id}" data-l="version:${x.id}"`]));
function dressAll() { fill(); for (const c of flowBox.querySelectorAll('.ph')) dressCell(c); }
const spotOf = id => { for (const i of F.items) for (const [n, r] of i.rows.entries()) { const c = r.photos.findIndex(p => p.id === id); if (c >= 0) return { i, n, r, c }; } return null; };
/** Przewija tylko wtedy, gdy zdjęcia nie widać w całości. */
function bring(id) {
  const s = spotOf(id); if (!s) return;
  const y = flowBox.offsetTop + s.i.y + s.r.y, head = padTop(), foot = B.layout === 'scene' && B.view === 'photos' ? 40 : 160;
  if (y < scroller.scrollTop + head) scroller.scrollTop = y - head - 10;
  else if (y + s.r.h > scroller.scrollTop + scroller.clientHeight - foot) scroller.scrollTop = y + s.r.h - scroller.clientHeight + foot;
  fill();
}
const padTop = () => parseFloat(getComputedStyle(scroller).paddingTop);

/* Rysowanie */
function renderLib() {
  if (!S.lib) return;
  compute();
  const focus = document.activeElement?.dataset?.a, favs = B.view === 'favs', drops = B.view === 'drops', scene = B.layout === 'scene' || favs, sessions = B.view === 'sessions', some = B.photos.length > 0 || drops && B.drops.length > 0;
  const mode = `${scene ? 'scene' : 'wall'} ${drops ? 'photos drops' : B.view}${some ? '' : ' none'}`;
  if (lib.className !== mode) { lib.className = mode; scroller.scrollTop = 0; F.sig = ''; B.at = null; }
  const cur = B.list.find(s => s.id === B.sel) ?? (B.list.includes(B.hero) ? B.hero : B.list[0]);
  put(region('brand'), scene ? brand() : '');
  put(region('toggle'), [['sessions', 'Sesje'], ['photos', 'Wszystkie<i> zdjęcia</i>'], ['favs', 'Ulubione']].map(([k, t]) => `<button class="h" data-a="view:${k}" aria-pressed="${B.view === k}">${t}</button>`).join(''));
  put(region('right'), `${scene || !some ? '' : sorter()}${favs ? '' : `<div class="bar" role="group" aria-label="Układ">${[['scene', 'Scena'], ['wall', 'Oś czasu']].map(([k, t]) => `<button class="h ic" ${act('layout:' + k, t, `aria-pressed="${B.layout === k}"`)}>${icon(k)}</button>`).join('')}</div>`}<button class="bar solo bin" ${act('drops', 'Odrzucone ze wszystkich sesji', `aria-pressed="${drops}"`)}>${icon('bin')}<span>Odrzucone</span>${B.drops.length ? `<b>${B.drops.length}</b>` : ''}</button><button class="bar solo cam" ${act('camera', 'Pobierz zdjęcia z aparatu albo telefonu')}>${icon('cam')}<span data-cam-badge>Importuj</span></button><button class="bar solo add" ${act('add', 'Dodaj folder')}>${icon('add')}<span>Dodaj folder</span></button><button class="bar round" ${act('tools', 'Ustawienia')}>${icon('set')}</button>`);
  put(region('low'), some ? (scene ? sorter() : '') + filters() : '');
  put(region('slot'), slot());
  put(region('rail'), scene ? '' : rail());
  put(region('scale'), scene && B.view === 'photos' ? scale() : '');
  const e = empty();
  put(region('empty'), e ? `<h2>${e[0]}</h2><p>${e[1]}</p>${e[2]}` : '');
  region('empty').hidden = !e;
  region('shade').hidden = !B.menu;
  put(region('stage'), scene && sessions && cur ? stage(cur) : '');
  scenery(scene && sessions ? cur?.cover : null);
  put(region('tape'), scene && sessions ? B.list.map(s => `<button class="t" data-a="sel:${s.id}" data-s="${s.id}"><img loading="lazy" alt="" src="${pic(s.cover)}"><span class="mini">${smallStar(s)}</span><span class="lund"><b>${esc(s.name)}</b><span class="two"><span>${s.short}</span><span>${stateOf(s)}</span></span>${s.left ? segs(s) : ''}</span></button>`).join('') : '');
  for (const t of region('tape').children) { const on = +t.dataset.s === cur?.id; t.classList.toggle('sel', on); t.setAttribute('aria-pressed', on); }
  sync(region('mosaic'), !scene && sessions ? wall() : []);
  put(region('title'), drops && !e ? dropsHead() : favs && !e ? `<h1>Ulubione</h1><p>${sessionsWord(B.stars.filter(s => s.star).length)} i ${photosWord(B.shown.filter(p => p.fav).length)}</p>` : '');
  region('starred').hidden = !B.stars.length;
  put(region('starsum'), `<h2>Ulubione sesje</h2><p>${sessionsWord(B.stars.filter(s => s.star).length)}</p>`);
  sync(region('duo'), B.stars.map(s => card2(s)));
  if (sessions) { F.sig = ''; F.items = []; F.nodes.clear(); flowBox.replaceChildren(); flowBox.style.height = ''; } else arrange();
  camBadge();
  markNow();
  renderPlaces();
  renderMoved();
  if (focus && !document.activeElement?.dataset?.a && !document.querySelector('dialog[open]')) lib.querySelector(`[data-a="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true });
}
function renderPlaces() {
  put($('places'), `<h3>Katalog główny</h3><div class="row"><span>${B.main ? esc(B.main) : 'Nie wybrano'}</span><span class="two">${B.main ? '<button class="soft" data-main="">Wyczyść</button>' : ''}<button class="soft" data-main="1">${B.main ? 'Zmień' : 'Wybierz'}</button></span></div>
    <p class="dim">Tutaj domyślnie powstają nowe sesje, także z aparatu.</p><h3>Foldery w bibliotece</h3>${B.places.map(p => `<div class="row"><span>${esc(p.path)}${p.offline ? ` <em>${away(p).toLowerCase()}</em>` : ''}</span><button class="soft" data-place="${esc(p.path)}">Usuń z listy</button></div>`).join('') || '<p class="dim">Nie dodano jeszcze żadnego.</p>'}
    <p class="dim">Usunięcie z listy nie rusza zdjęć ani oznaczeń.</p><button id="libRefresh" class="soft">Odśwież bibliotekę</button>
    <p class="dim">Klawisze: 1, 2, 3 zmienia widok, 4 pokazuje odrzucone. Strzałki chodzą po zdjęciach i sesjach, Enter otwiera, spacja zaznacza, H dodaje do ulubionych, Ctrl+A zaznacza wszystko, Esc cofa.</p>`);
}

/* Zdjęcia przeniesione poza programem. Bez zgody niczego nie zmieniamy, a plików nie ruszamy nigdy. */
function renderMoved() {
  const m = B.moved;
  $('moved').hidden = !m || B.later === JSON.stringify(m);
  if (!m) { if ($('moves').open) $('moves').close(); return; }
  $('movedText').textContent = `Poza programem zmieniły folder zdjęcia oznaczone lub ulubione: ${m.shots}. Zaktualizować to w bibliotece? Pliki zostaną tam, gdzie są.`;
  $('movesText').textContent = 'Program odnalazł je po nazwie, rozmiarze i dacie. Może przypisać im dotychczasowe oznaczenia i ulubione. Pliki zostaną tam, gdzie są.';
  put($('movesList'), m.rows.map(([a, b, n]) => `<li><span><b title="${esc(a)}">${esc(crumbs(a))}</b>${icon('next')}<b title="${esc(b)}">${esc(crumbs(b))}</b></span><em>${photosWord(n)}</em></li>`).join(''));
  $('movesMore').textContent = [m.unclear && `Pominięte, bo mają kilka takich samych kopii w różnych miejscach: ${m.unclear}.`, m.places.length && `Z listy folderów biblioteki zniknie nieistniejący: ${m.places.join(', ')}.`].filter(Boolean).join(' ');
}
async function adopt() {
  if ($('moves').open) $('moves').close();
  try {
    const n = await busy('Aktualizuję bibliotekę', () => invoke('library_adopt'));
    B.moved = null;
    S.note = `Zaktualizowano. Oznaczenia i ulubione są teraz przy zdjęciach w nowych folderach: ${n}.`;
  } catch (e) { report(e); S.note = String(e?.message ?? e); }
  note(); renderMoved();
  await again();
}
$('movedShow').onclick = () => $('moves').showModal();
$('movedYes').onclick = $('movesYes').onclick = () => adopt().catch(showError);
$('movedLater').onclick = () => { B.later = JSON.stringify(B.moved); renderMoved(); };
$('movesClose').onclick = () => $('moves').close();
$('movesForget').onclick = async () => {
  $('moves').close();
  try { await invoke('library_forget'); B.moved = null; } catch (e) { showError(e); }
  renderMoved();
};

/* Dane */
let pulling = null;
/** Pobiera nowy stan, a dopóki coś trwa, pyta dalej. */
function pull() {
  return pulling ??= (async () => {
    try {
      for (;;) {
        const a = await invoke('library', { rev: B.rev });
        if (!a) return;
        const ended = a.job?.ended && B.job && !B.job.ended;
        Object.assign(B, { stamp: a.stamp, scan: a.scan, busy: a.refreshing, job: a.job, moved: a.moved ?? null, restorable: !!a.restorable });
        if (a.data) { digest(a.data); B.rev = a.rev; if (B.errors.length && S.note !== B.errors[0]) { S.note = B.errors[0]; note(); } }
        if (ended) afterJob().catch(showError);
        renderLib();
        if (!a.refreshing && !(a.job && !a.job.ended)) return;
        await new Promise(r => setTimeout(r, a.job && !a.job.ended ? 200 : 500));
      }
    } catch (e) { showError(e); } finally { pulling = null; }
  })();
}
/** Po zmianie „Pokazuj zdjęcia” liczymy bibliotekę od nowa ze świeżych danych. */
async function recount() { while (pulling) await pulling; B.rev = 0; await pull(); }
async function again() { while (pulling) await pulling; await pull(); }
/** Otwarta selekcja mogła stracić lub zyskać pliki. Czekamy, aż nic jej nie zajmuje. */
async function afterJob(text = '') {
  while (!S.lib && (pending.length || !$('crop').hidden || !$('light').hidden || $('confirm').open || $('ask').open || !$('busy').hidden)) await new Promise(r => setTimeout(r, 200));
  if (!S.lib) await load(S.root, text);
}
async function openLibrary(text = '') {
  S.note = text;
  // najpierw zapis ostatnich decyzji, żeby liczby w bibliotece się zgadzały
  while (pending.length) await new Promise(r => setTimeout(r, 30));
  S.zoom = null;
  showLib(true);
  renderLib();
  try { await invoke('library_refresh'); } catch (e) { showError(e); }
  await again();
}
function showLib(on) {
  if (on) solo(false);
  S.lib = on;
  document.body.classList.toggle('lib', on);
  lib.hidden = !on;
  options(false);
  note();
}
/** Otwiera sesję do selekcji, opcjonalnie od wskazanego zdjęcia. */
async function enter(s, p) {
  if (!s) return;
  if (s.offline) { S.note = s.gone ? 'Nie ma już folderu z tą sesją. Jeśli ma nową nazwę albo inne miejsce, dodaj go od nowa.' : 'Dysk z tą sesją jest odłączony. Podłącz go i spróbuj jeszcze raz.'; return note(); }
  const d = p && await invoke('library_shot', { id: p.id }).catch(() => null), focus = d && (d.shot.jpg || d.shot.raw).rel;
  S.view = 'one';
  await select(s.root, '', { session: true, focus });
}
/** Wczytuje folder do selekcji i dopiero wtedy zasłania bibliotekę. Przy błędzie biblioteka zostaje. */
async function select(path, text, how) {
  const turn = S.turn;
  await load(path, text, how);
  if (S.turn === turn) return false;
  showLib(false);
  render();
  return true;
}
/** Przewija do pierwszej sesji z folderu `path`, bez filtrów, które mogłyby ją schować. */
function showPlace(path) {
  const low = path.toLowerCase(), s = B.sessions.find(s => `${s.root.toLowerCase()}\\`.startsWith(`${low}\\`));
  if (!s) { say('Program jeszcze wczytuje ten folder. Spróbuj za chwilę.'); return note(); }
  S.note = ''; note();
  B.view = 'photos'; B.f = {}; renderLib(); jump(s);
}
async function addPlace() {
  try {
    const path = await busy('Wybierz folder ze zdjęciami', () => invoke('pick'));
    if (!path) return;
    const r = await invoke('library_add', { path }), last = p => p.split(/[\\/]/).filter(Boolean).at(-1), name = last(r.path), kinds = Object.entries(r.other ?? {}).map(([k, n]) => `${k} (${n})`).join(', ');
    if (r.other) say(kinds ? `W „${name}” nie ma zdjęć, które program czyta. Czyta JPG, RAF, NEF i ARW, a tu są: ${kinds}.` : `W „${name}” nie ma zdjęć.`);
    else if (r.added) S.note = '';
    else say(r.within ? `„${name}” jest już w bibliotece, bo leży w „${last(r.within)}”.` : `„${name}” jest już w bibliotece.`, 'Pokaż', () => showPlace(r.path));
    note();
    await again();
  } catch (e) { showError(e); }
}

/** Katalog główny: domyślne miejsce nowych sesji. Program dodaje go też do biblioteki. */
async function setMain(choose) {
  try {
    const path = choose ? await busy('Wybierz katalog główny', () => invoke('pick')) : null;
    if (choose && !path) return;
    await invoke('library_main', { path });
    B.lastPlace = null; IM.place = null;
    await again();
  } catch (e) { showError(e); }
}

/* Same RAW-y jednej sesji */
async function dropRaws(s) {
  const go = s && rawsOf(s); if (!go) return;
  const size = go.reduce((n, p) => n + p.raw, 0), ids = go.map(p => p.id);
  const kept = [s.spared && `zdjęcia „Do edycji” (${s.spared})`, s.lone && `RAW-y bez JPG (${s.lone})`].filter(Boolean).join(' i ');
  if (!await ask({ title: 'Usunąć RAW-y z tej sesji?', yes: 'Przenieś do Kosza', warn: true, text: [
    `„${s.name}”: do Kosza Windows trafi ${rawsWord(go.length)}, ${mb(size).replace(' ', '\u00a0')}.`, 'JPG-i zostaną razem z oznaczeniami i ulubionymi.', kept && `Bez zmian zostaną też ${kept}.`].filter(Boolean) })) return;
  try {
    const r = await busy('Przenoszę RAW-y do Kosza', () => invoke('library_purge_raws', { ids })), n = r.moved.length;
    B.sent = n ? { text: `W Koszu Windows: ${rawsWord(n)}, ${mb(n === go.length ? size : Math.round(size * n / go.length))}`, back: 'Przywróć' } : null;
    S.note = [r.failed.length && `Pominięto: ${r.failed.length}. ${r.failed[0]}`, r.warnings[0]].filter(Boolean).join(' ');
    note();
  } catch (e) { showError(e); }
  await again();
}

/* Okno „Usuń oryginały”: zostają same gotowe wersje */
/** @type {{ s: any, rows: any[], on: Set<number>, crowded: boolean } | null} */
let SP = null;
const originalsWord = n => pl(n, 'oryginał', 'oryginały', 'oryginałów');
const spareKind = r => r.waiting.length ? 'wait' : r.versions.length ? 'ready' : 'bare';
const SPARE = { ready: ['Mają gotową wersję', 'Ona zostaje i staje się oryginałem'], wait: ['Mają tylko zapisane ustawienia', 'Najpierw powstanie z nich gotowy plik'], bare: ['Bez innej wersji', 'Po usunięciu nic by z nich nie zostało, więc „Zaznacz wszystkie” je omija.'] };
async function openSpare(s) {
  if (!s || s.offline) return;
  const { rows, crowded } = await busy('Sprawdzam, co powstało z tych zdjęć', () => invoke('library_originals', { id: s.id }));
  SP = { s, rows, on: new Set(), crowded };
  $('spareList').innerHTML = rows.length ? Object.keys(SPARE).map(k => spareGroup(k, rows.filter(r => spareKind(r) === k))).join('') : '<p class="dim none">W tej sesji nie ma zdjęć JPG.</p>';
  drawSpare();
  $('spare').showModal();
  $('spareList').scrollTop = 0;
}
function spareGroup(k, rows) {
  if (!rows.length) return '';
  const [name, tip] = SPARE[k], list = `<div class="rows">${rows.map(spareRow).join('')}</div>`;
  return k === 'bare' ? `<details><summary><span><b>${name} (${rows.length})</b><small>${tip}</small></span><i></i></summary>${list}</details>` : `<div class="gh"><h3>${name} (${rows.length})</h3><span>${tip}</span></div>${list}`;
}
function spareRow(r) {
  const k = spareKind(r), last = r.versions.at(-1), n = r.versions.length, words = e => (e && fixWords(e)) || 'Bez zmian w wyglądzie';
  const seen = k === 'wait' ? B.byId.get(r.shown) ?? { id: r.id } : last && (B.byId.get(last.id) ?? last);
  const [what, how] = k === 'wait' ? [words(r.waiting[0]), 'Plik jeszcze nie istnieje, program go zapisze' + (n ? `. Są też kopie: ${n}` : '')]
    : k === 'bare' ? [r.raw ? 'Zostanie sam RAW' : 'Nic nie zostanie', ''] : [r.hidden && n === 1 ? 'Nadpisane zdjęcie' : pl(n, 'gotowa wersja', 'gotowe wersje', 'gotowych wersji'), `${words(last.edit)}${last.signed && !last.edit?.sign ? ', znak wodny' : ''}${r.hidden ? '. Oryginał jest dziś ukryty' : ''}`];
  const frame = src => `<img loading="lazy" decoding="async" alt="" src="${src}">`;
  return `<button role="checkbox" data-spare="${r.id}" aria-label="${esc(r.name)}"><i class="box">${icon('keep')}</i>${frame(pic({ id: r.id }))}<span><b>${esc(r.name)}</b><small>${mb(r.size)}${r.raw && k !== 'bare' ? ', RAW zostaje' : ''}</small></span><i class="to">${icon('chevron')}</i>${seen ? frame(pic(seen)) : '<i></i>'}<span><b>${esc(what)}</b><small>${esc(how)}</small></span></button>`;
}
function drawSpare() {
  const all = SP.rows, on = all.filter(r => SP.on.has(r.id)), n = on.length, size = on.reduce((n, r) => n + r.size, 0), bare = on.filter(r => spareKind(r) === 'bare'), safe = all.filter(r => spareKind(r) !== 'bare');
  for (const b of $('spareList').querySelectorAll('[data-spare]')) b.setAttribute('aria-checked', SP.on.has(+b.dataset.spare));
  $('spareOf').textContent = n ? `Zaznaczone: ${n} z ${all.length}, zwolnisz ${mb(size)}` : safe.length ? 'Zaznacz oryginały, których już nie potrzebujesz.' : 'Żadne zdjęcie w tej sesji nie ma jeszcze innej wersji.';
  $('spareAll').disabled = !safe.length || safe.every(r => SP.on.has(r.id)); $('spareNone').disabled = !n;
  const hot = [bare.length && `Bez innej wersji: ${bare.length}. Tych zdjęć po usunięciu nie będzie.`, n && SP.crowded && 'W Koszu może zabraknąć miejsca. Windows usunie wtedy z niego na stałe najstarsze pliki.'].filter(Boolean).join(' ');
  $('spareHot').textContent = hot; $('spareHot').hidden = !hot;
  $('spareYes').textContent = n ? `Przenieś ${originalsWord(n)} do Kosza` : 'Przenieś do Kosza';
  $('spareYes').disabled = !n;
}
async function sendSpare() {
  const { s, rows, on } = SP, go = rows.filter(r => on.has(r.id)), picks = go.map(({ id, files, size }) => ({ id, files, size }));
  $('spare').close();
  try {
    const r = await busyMany('Zapisuję gotowe pliki i przenoszę oryginały', go.length, () => invoke('library_purge_originals', { id: s.id, picks })), n = r.moved.length;
    B.sent = n ? { text: `W Koszu Windows: ${pl(n, 'plik', 'pliki', 'plików')} z sesji „${s.name}”. Gotowe wersje zostały`, back: 'Przywróć' } : null;
    S.note = [r.failed.length && `Pominięto: ${r.failed.length}. ${r.failed[0]}`, r.warnings[0]].filter(Boolean).join(' ');
    note();
  } catch (e) { showError(e); }
  await again();
}
$('spare').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b || !SP) return;
  if (b.id === 'spareNo') return $('spare').close();
  if (b.id === 'spareYes') return sendSpare();
  if (b.id === 'spareAll') for (const r of SP.rows) { if (spareKind(r) !== 'bare') SP.on.add(r.id); }
  else if (b.id === 'spareNone') SP.on.clear();
  else if (b.dataset.spare) { const id = +b.dataset.spare; if (!SP.on.delete(id)) SP.on.add(id); }
  drawSpare();
});

/* Cała sesja */
async function dropSession(s) {
  if (!s || s.offline) return;
  const w = await busy('Sprawdzam sesję', () => invoke('library_session', { id: s.id })), shots = n => pl(n, 'ujęcie', 'ujęcia', 'ujęć');
  const dear = [w.keep && `„Zostaje” (${w.keep})`, w.edit && `„Do edycji” (${w.edit})`, w.fav && `ulubione (${w.fav})`].filter(Boolean).join(', ').replace(/, ([^,]*)$/, ' i $1');
  const rest = [w.others && `inne pliki z tego folderu (${w.others})`, w.inner && `sesje w podfolderach (${w.inner})`].filter(Boolean).join(' i ');
  if (!await ask({ title: 'Usunąć całą sesję?', yes: 'Przenieś sesję do Kosza', warn: true, text: [
    `„${s.name}”: do Kosza Windows trafi ${shots(w.shots)}, ${mb(w.size).replace(' ', '\u00a0')}. To wszystkie JPG-i i RAW-y tej sesji razem z zapisanymi kopiami i plikami XMP.`,
    dear && { hot: `Są tu zdjęcia, które wybrano: ${dear}. Też trafią do Kosza.` },
    w.crowded && { hot: 'W Koszu brakuje miejsca. Windows usunie z niego na stałe najstarsze pliki.' },
    rest ? `Zostaną: ${rest}.` : w.folder && 'Pusty folder zniknie.',
    'Dopóki program jest otwarty, sesję przywróci „Cofnij”. Później można ją przywrócić z Kosza Windows.'].filter(Boolean) })) return;
  try {
    const r = await busy('Przenoszę sesję do Kosza', () => invoke('library_purge_session', { id: s.id, files: w.files, size: w.size })), n = r.moved.length;
    B.sent = n ? { text: r.failed.length ? `W Koszu Windows: ${pl(n, 'plik', 'pliki', 'plików')} z sesji „${s.name}”` : `Sesja „${s.name}” jest w Koszu Windows`, back: 'Cofnij' } : null;
    if (n) for (const p of s.photos) B.picked.delete(p.id);
    S.note = [r.failed.length && `Pominięto: ${r.failed.length}. ${r.failed[0]}`, r.warnings[0]].filter(Boolean).join(' ');
    note();
  } catch (e) { showError(e); }
  await again();
}

/* Odrzucone ze wszystkich sesji */
function askBin() {
  const list = binned();
  if (!list.length) return;
  $('summary').textContent = `${pl(list.length, 'ujęcie', 'ujęcia', 'ujęć')} z ${pl(new Set(list.map(p => p.s)).size, 'sesji', 'sesji', 'sesji')} · ${mb(binSize(list))}`;
  $('confirm').showModal();
  warnCopies('library_copies', { ids: list.map(p => p.id) });
}
async function binAll() {
  $('confirm').close();
  const ids = binned().map(p => p.id);
  if (!ids.length) return;
  try {
    const r = await busy('Przenoszę pliki do Kosza', () => invoke('library_purge', { ids, raw: S.pairs }));
    B.picked.clear(); B.sent = null;
    S.note = [`Przeniesiono do Kosza: ${pl(r.moved.length, 'plik', 'pliki', 'plików')}.`, r.failed.length && `Pominięto: ${r.failed.length}. ${r.failed[0]}`, r.warnings[0]].filter(Boolean).join(' ');
    note();
  } catch (e) { showError(e); }
  await again();
}
async function unbinAll() {
  try {
    const [n, warning] = await busy('Przywracam pliki z Kosza', () => invoke('library_restore'));
    B.sent = null;
    S.note = `Przywrócono ${pl(n, 'plik', 'pliki', 'plików')}. ${warning || ''}`;
    note();
  } catch (e) { showError(e); }
  await again();
}
async function undrop(ids) {
  try { await invoke('library_undrop', { ids }); ids.forEach(id => B.picked.delete(id)); } catch (e) { showError(e); }
  await again();
}

/* Zaznaczanie i ulubione */
/** Zwinięty stos zaznacza się w całości, żeby kopia nie została bez oryginału. */
const kinIds = id => { const k = B.kin.get(id); return k?.folded ? k.u.map(p => p.id) : [id]; };
function pick2(id, range) {
  const list = B.line.map(p => p.id), a = list.indexOf(B.last), b = list.indexOf(id);
  if (range && a >= 0 && b >= 0) list.slice(Math.min(a, b), Math.max(a, b) + 1).flatMap(kinIds).forEach(x => B.picked.add(x));
  else pickMany(kinIds(id), true);
  B.last = id;
}
/** `any`: odznacza już wtedy, gdy zaznaczona jest choć część. */
function pickMany(ids, any = false) {
  const full = ids[any ? 'some' : 'every'](id => B.picked.has(id));
  for (const id of ids) if (full) B.picked.delete(id); else B.picked.add(id);
}
async function heart(p) {
  p.fav = !p.fav; B.touched.add(p.id);
  try { await invoke('library_heart', { id: p.id, on: p.fav }); } catch (e) { p.fav = !p.fav; showError(e); renderLib(); }
}
async function star(s) {
  s.star = !s.star; B.touched.add('s' + s.id);
  try { await invoke('library_star', { id: s.id, on: s.star }); } catch (e) { s.star = !s.star; showError(e); renderLib(); }
}
/** Okładka wybrana ręcznie. Drugie kliknięcie wraca do dobieranej automatycznie. */
async function setCover(p) {
  const s = p.s, was = [s.chosen, s.cover], on = s.chosen !== p.id;
  s.chosen = on ? p.id : null; s.cover = on ? p : cover(s);
  try { await invoke('library_cover', { id: p.id, on }); } catch (e) { [s.chosen, s.cover] = was; showError(e); renderLib(); }
}
/** Miniatury jednej sesji. Kliknięcie wybiera okładkę. */
function openCovers(s) {
  if (!s || s.offline) return;
  const list = s.photos.filter(p => p.mark !== 'drop' || p === s.cover);
  $('covers').dataset.s = s.id;
  $('coversOf').textContent = `${s.name}, ${pl(list.length, 'zdjęcie', 'zdjęcia', 'zdjęć')}`;
  $('coversAuto').hidden = s.chosen == null;
  $('coversAll').innerHTML = list.map(p => `<button data-p="${p.id}" aria-pressed="${p === s.cover}" aria-label="${esc(p.name)}" title="${esc(p.name)}"><img loading="lazy" decoding="async" alt="" src="${pic(p)}"></button>`).join('');
  $('covers').showModal();
  const now = $('coversAll').querySelector('[aria-pressed=true]');
  now?.scrollIntoView({ block: 'center' }); now?.focus({ preventScroll: true });
}
/** Lista mogła się w tym czasie odświeżyć, więc sesji i zdjęcia szukamy od nowa. */
function closeCovers(id) {
  $('covers').close();
  const s = session($('covers').dataset.s);
  // wybrane zdjęcie może być teraz ukryte, a mimo to da się z niego zrezygnować
  if (s && id === null && s.chosen != null) setCover({ id: s.chosen, s });
  else if (s && id != null && s.chosen !== id && B.byId.get(id)?.s === s) setCover(B.byId.get(id));
  renderLib();
}
$('coversClose').onclick = () => closeCovers();
$('coversAuto').onclick = () => closeCovers(null);
$('coversAll').addEventListener('click', e => { const b = e.target.closest('[data-p]'); if (b) closeCovers(+b.dataset.p); });

/* Okno „Kopiuj zdjęcia”: do folderu idą całe pliki, a do schowka gotowe obrazy */
/** @type {{ list: any[], on: Set<number>, holes: Set<number>, count: boolean, name: string, of: string } | null} */
let TAKE = null;
/** Nazwa kopii numer `n` z `all`. Tak samo liczy ją program (`numbered` w `clip.rs`). */
function copyName(name, n, all) {
  const nr = String(n).padStart(String(all).length, '0'), t = name.trim().replaceAll('$n', '$N');
  return t.includes('$N') ? t.replaceAll('$N', nr) : t && !/[_-]$/.test(t) ? `${t}_${nr}` : t + nr;
}
/** Nazwy wpisane dla ostatnich sesji. */
const copyNames = () => { try { const all = JSON.parse(localStorage.getItem('copyNames') ?? '[]'); return Array.isArray(all) ? all : []; } catch { return []; } };
function keepCopyName() {
  if (TAKE.count) localStorage.setItem('copyNames', JSON.stringify([[TAKE.of, TAKE.name], ...copyNames().filter(x => x[0] !== TAKE.of)].slice(0, 30)));
}
/** `ready`: gotowy wybór, na przykład od AI. Wtedy są tylko te zdjęcia, w tej kolejności i od razu zaznaczone. */
function openTake(s, ready = null) {
  if (!s || s.offline) return;
  const list = ready ?? s.photos.filter(p => p.mark !== 'drop');
  // w gotowym wyborze ważna jest kolejność, więc od razu widać ją w nazwach
  TAKE = { list, on: new Set(ready?.map(p => p.id)), holes: new Set(), count: !!ready, name: copyNames().find(x => x[0] === s.name)?.[1] ?? s.name, of: s.name };
  $('takeName').value = TAKE.name;
  $('takeList').innerHTML = list.map(p => `<button data-p="${p.id}" aria-pressed="false" aria-label="${esc(p.name)}" title="${esc(p.name)}"><img loading="lazy" decoding="async" alt="" src="${pic(p)}"><i>${icon('keep')}</i></button>`).join('');
  drawTake();
  $('take').showModal();
  $('takeList').scrollTop = 0;
  const mine = TAKE;
  invoke('clip_holes', { ids: list.map(p => p.id) }).then(ids => { if (TAKE === mine) { TAKE.holes = new Set(ids); drawTake(); } }).catch(e => report('zdjęcia z ramką: ' + e));
}
function drawTake() {
  const n = TAKE.on.size, holes = [...TAKE.on].filter(id => TAKE.holes.has(id)).length;
  let nr = 0;
  for (const b of $('takeList').children) {
    const on = TAKE.on.has(+b.dataset.p);
    b.setAttribute('aria-pressed', on);
    if (on && TAKE.count) b.dataset.nr = String(++nr); else delete b.dataset.nr;
  }
  $('takeOf').textContent = n ? `Zaznaczone: ${n} z ${TAKE.list.length}` : 'Kliknij zdjęcia, które chcesz skopiować.';
  $('takeAll').textContent = n === TAKE.list.length && n ? 'Odznacz wszystkie' : 'Zaznacz wszystkie';
  $('takeAll').disabled = !TAKE.list.length;
  for (const b of $('takeSide').children) b.setAttribute('aria-pressed', +b.dataset.share === S.share);
  $('takeHoles').hidden = !holes;
  for (const b of $('takeHoles').querySelectorAll('button')) b.setAttribute('aria-pressed', b.dataset.holes === S.holes);
  const bad = TAKE.count && /[\\/:*?"<>|]|\.$/.test(TAKE.name.trim()), name = i => copyName(TAKE.name, i, n) + '.jpg';
  for (const b of $('takeNames').querySelectorAll('button')) b.setAttribute('aria-pressed', (b.dataset.names === 'count') === TAKE.count);
  $('takeName').hidden = $('takeSaid').hidden = !TAKE.count;
  $('takeSaid').classList.toggle('bad', bad);
  $('takeSaid').textContent = bad ? 'Nazwa nie może mieć znaków \\ / : * ? " < > | ani kropki na końcu.' : !n ? 'Tu zobaczysz nazwy.' : n === 1 ? name(1) : `Od ${name(1)} do ${name(n)}`;
  $('takeInto').disabled = !n;
  $('takeSave').disabled = $('takeClip').disabled = !n || bad;
  $('takeClip').textContent = n ? `Kopiuj ${photosWord(n)} do schowka` : 'Kopiuj do schowka';
}
const takeOrder = () => ({ ids: TAKE.list.filter(p => TAKE.on.has(p.id)).map(p => p.id), side: S.share, format: S.holes === 'jpg' ? null : S.holes, name: TAKE.count ? TAKE.name.trim() : null });
/** Gotowe zdjęcia do wybranego folderu. Okno zostaje po błędzie, na przykład gdy nazwa jest zajęta. */
async function saveTake() {
  const order = takeOrder(), n = order.ids.length, mine = TAKE;
  try {
    const to = await invoke('outside_pick', { title: 'Gdzie zapisać zdjęcia?' });
    if (!to || TAKE !== mine) return;
    keepCopyName();
    const r = await overBox('take', () => busyMany('Zapisuję zdjęcia', n, () => invoke('clip_save', { ...order, to }))), left = n - r.count - r.failed;
    $('take').close();
    say([`Zapisano ${photosWord(r.count)}, ${mb(r.bytes)}. Folder: ${farName(to)}.`, r.failed && `Pominięto: ${r.failed}. ${r.error}`, left && `Przerwano, nie zapisano: ${left}.`].filter(Boolean).join(' '), 'Pokaż w folderze', () => invoke('export_show').catch(showError));
    note();
  } catch (e) {
    if (TAKE !== mine) return showError(e);
    $('takeSaid').hidden = false; $('takeSaid').classList.add('bad'); $('takeSaid').textContent = String(e?.message ?? e);
  }
}
async function clipTake() {
  const order = takeOrder(), { ids } = order;
  keepCopyName();
  try {
    const r = await busyMany('Przygotowuję zdjęcia', ids.length, () => invoke('clip_copy', order)), left = ids.length - r.count - r.failed;
    $('take').close();
    S.note = [`W schowku: ${photosWord(r.count)}, ${mb(r.bytes)}. Wklej klawiszami Ctrl+V, na przykład na Facebooku, w poczcie albo w folderze.`, r.failed && `Pominięto: ${r.failed}. ${r.error}`, left && `Przerwano, nie skopiowano: ${left}.`].filter(Boolean).join(' ');
    note();
  } catch (e) { $('take').close(); showError(e); }
}
$('take').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b || !TAKE || b.id === 'busyStop') return;
  if (b.id === 'takeClose') return $('take').close();
  if (b.id === 'takeClip') return clipTake();
  if (b.id === 'takeSave') return saveTake();
  if (b.id === 'takeInto') { const list = TAKE.list.filter(p => TAKE.on.has(p.id)); $('take').close(); return openInto(list); }
  if (b.id === 'takeAll') TAKE.on = new Set(TAKE.on.size === TAKE.list.length ? [] : TAKE.list.map(p => p.id));
  else if (b.dataset.p) { const id = +b.dataset.p; if (!TAKE.on.delete(id)) TAKE.on.add(id); }
  else if (b.dataset.share) { S.share = +b.dataset.share; remember(); }
  else if (b.dataset.holes) { S.holes = b.dataset.holes; remember(); }
  else if (b.dataset.names) TAKE.count = b.dataset.names === 'count';
  drawTake();
  if (b.dataset.names === 'count') $('takeName').select();
});
$('takeName').addEventListener('input', () => { TAKE.name = $('takeName').value; drawTake(); });
$('take').addEventListener('close', () => { if (!$('take').open) TAKE = null; });
/** Przewija listę do sesji. */
function jump(s) {
  if (!s) return;
  if (B.view === 'sessions') {
    const el = region('mosaic').querySelector(`[data-id="${s.id}"]`);
    if (el) { scroller.scrollTop = el.offsetTop - padTop(); el.classList.add('glow'); setTimeout(() => el.classList.remove('glow'), 1200); }
  } else {
    const i = F.items.find(i => i.g.s.id === s.id);
    if (i) scroller.scrollTop = flowBox.offsetTop + i.y - padTop();
    fill();
  }
  B.at = s.id; B.landed = scroller.scrollTop;
  markNow();
}

const ACTS = {
  view: v => { if (v !== B.view && (v === 'drops' || B.view === 'drops')) B.picked.clear(); B.view = v; B.touched.clear(); },
  drops: () => ACTS.view('drops'),
  bin: () => { askBin(); return false; },
  unbin: () => { unbinAll(); return false; },
  undrop: () => { undrop([...B.picked]); return false; },
  title: id => { openCovers(session(id)); return false; },
  take: id => { openTake(session(id)); return false; },
  collagefrom: id => { collageFrom(session(id)); return false; },
  collage: () => { const list = [...B.picked].map(id => B.byId.get(id)); if (list.length === 1 && list[0].collage) reopenCollage(list[0]); else openCollage(list); return false; },
  showsent: () => { B.sent.show(); return false; },
  spare: id => { openSpare(session(id)).catch(showError); return false; },
  raws: id => { dropRaws(session(id)).catch(showError); return false; },
  whole: id => { dropSession(session(id)).catch(showError); return false; },
  closesent: () => { B.sent = null; },
  layout: v => { B.layout = v; keepLook(); },
  rail: v => { B.rail = v; keepLook(); },
  dirs: () => { B.rail = 'dirs'; if (B.view === 'favs') B.view = 'photos'; B.layout = 'wall'; keepLook(); },
  menu: v => { B.menu = B.menu === v ? null : v; return true; },
  sort: v => { if (v !== B.sort) B.down = SORTS[v][2]; B.sort = v; keepLook(); },
  way: v => { B.down = !!v; keepLook(); },
  filter: v => { const i = v.indexOf(':'), k = v.slice(0, i), x = v.slice(i + 1); if (B.f[k] === x) delete B.f[k]; else B.f[k] = x; },
  unfilter: k => { delete B.f[k]; },
  only: k => { B.f.kind = k; },
  wipe: () => { B.f = {}; },
  show: v => { showOnly(v); },
  fold: d => { if (B.shut[d]) delete B.shut[d]; else B.shut[d] = true; keepLook(); },
  sel: id => { B.sel = +id; },
  see: id => { const s = session(id); if (!s) return; B.view = 'photos'; renderLib(); jump(s); return false; },
  reach: id => { const s = session(id); if (B.f.dir && !within(s.dir, B.f.dir)) delete B.f.dir; renderLib(); jump(s); return false; },
  month: m => { jump(B.list.find(s => s.month === m)); return false; },
  enter: id => { enter(session(id)).catch(showError); return false; },
  star: id => { star(session(id)); },
  fav: id => { heart(B.byId.get(+id)); },
  cover: () => {
    const p = B.byId.get([...B.picked][0]); if (!p) return;
    B.picked.clear();
    if (p.s.chosen !== p.id) setCover(p);
    S.note = `${p.name} jest teraz okładką sesji „${p.s.name}”.`; note();
  },
  look: (id, e) => { B.focus = +id; if (!B.picked.size) { openLook(+id); return false; } pick2(+id, e.shiftKey); },
  pick: (id, e) => { B.focus = +id; pick2(+id, e.shiftKey); },
  many: id => pickMany(B.groups.find(g => g.s.id === +id).photos.map(p => p.id)),
  knot: id => { const k = B.kin.get(+id); if (k) fold(k.key); B.focus = +id; },
  version: id => { const k = B.kin.get(+id), p = B.byId.get(+id); if (k) showVersion(k.key, p); B.focus = p.id; },
  foldall: v => { foldAll(!!v); },
  all: () => B.shown.forEach(p => B.picked.add(p.id)),
  none: () => B.picked.clear(),
  into: () => { openInto(); return false; },
  add: () => { addPlace(); return false; },
  camera: () => { camOpen(); return false; },
  refresh: () => { invoke('library_refresh').then(again).catch(showError); return false; },
  tools: () => { options($('tools').hidden); return false; },
  showjob: () => { const id = B.job.to; if (id == null) { invoke('transfer_show').catch(showError); return false; } closeJob(); B.view = 'sessions'; B.f = {}; B.sel = id; renderLib(); if (B.layout === 'wall') jump(session(id)); else region('tape').querySelector('.sel')?.scrollIntoView({ block: 'nearest', inline: 'center' }); return false; },
  undojob: () => { invoke('transfer_undo').then(again).catch(showError); return false; },
  closejob: () => { closeJob(); },
};
const session = id => B.sessions.find(s => s.id === +id);
function closeJob() { if (B.job?.ended) B.job = null; invoke('transfer_close').catch(showError); }
lib.addEventListener('click', e => {
  const b = e.target.closest('[data-a]');
  if (!b || b.disabled) { if (B.menu && !e.target.closest('.pop')) { B.menu = null; renderLib(); } return; }
  const i = b.dataset.a.indexOf(':'), name = i < 0 ? b.dataset.a : b.dataset.a.slice(0, i), r = ACTS[name](i < 0 ? '' : b.dataset.a.slice(i + 1), e);
  if (r !== true) B.menu = null;
  if (r !== false || region('shade').hidden === false) renderLib();
});
region('tape').addEventListener('dblclick', e => { const t = e.target.closest('.t'); if (t) enter(session(t.dataset.s)).catch(showError); });
region('tape').addEventListener('wheel', e => { if (!e.deltaX && !e.shiftKey) { region('tape').scrollLeft += e.deltaY; e.preventDefault(); } }, { passive: false });
$('places').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return;
  if (b.id === 'libRefresh') ACTS.refresh(); else if ('main' in b.dataset) setMain(!!b.dataset.main); else invoke('library_remove', { path: b.dataset.place }).then(again).catch(showError);
});
let drawing = 0;
scroller.addEventListener('scroll', () => {
  drawing ||= requestAnimationFrame(() => {
    drawing = 0; fill();
    if (Math.abs(scroller.scrollTop - B.landed) < 2) return;
    B.landed = null;
    const y = scroller.scrollTop + scroller.clientHeight * .35;
    const at = B.view === 'sessions' ? [...region('mosaic').children].filter(c => c.offsetTop <= y).at(-1)?.dataset.id : F.items.filter(i => flowBox.offsetTop + i.y <= y).at(-1)?.g.s.id;
    if (at != null && +at !== B.at) { B.at = +at; markNow(); }
  });
});
new ResizeObserver(() => { if (S.lib && B.ready && B.view !== 'sessions') arrange(); }).observe(scroller);
// miniatura pominięta przy szybkim przewijaniu albo dopiero powstająca: jedna druga próba
lib.addEventListener('error', e => { const i = e.target; if (i.tagName === 'IMG' && !i.dataset.again) { i.dataset.again = 1; setTimeout(() => { if (i.isConnected) i.src += '?2'; }, 1200); } else if (i.tagName === 'IMG') i.classList.add('bad'); }, true);

/* Klawiatura */
/** Najbliższy sąsiad w podanym kierunku, według położenia na ekranie. */
function neighbour(list, from, k) {
  const a = from.getBoundingClientRect(), cx = a.left + a.width / 2, cy = a.top + a.height / 2, flat2 = k === 'arrowleft' || k === 'arrowright', sign = k === 'arrowright' || k === 'arrowdown' ? 1 : -1;
  let best = null, least = Infinity;
  for (const el of list) {
    const b = el.getBoundingClientRect(), dx = b.left + b.width / 2 - cx, dy = b.top + b.height / 2 - cy, along = (flat2 ? dx : dy) * sign, across = Math.abs(flat2 ? dy : dx);
    if (el !== from && along > 4 && along + across * 2 < least) { least = along + across * 2; best = el; }
  }
  return best;
}
function walk(k) {
  const spot = B.focus != null && spotOf(B.focus);
  let next;
  if (!spot) next = (F.items.find(i => flowBox.offsetTop + i.y + i.height > scroller.scrollTop + padTop()) ?? F.items[0])?.rows[0].photos[0];
  else if (k === 'arrowleft' || k === 'arrowright') next = B.line[B.line.findIndex(p => p.id === B.focus) + (k === 'arrowright' ? 1 : -1)];
  else {
    const rows = F.items.flatMap(i => i.rows), r = rows[rows.indexOf(spot.r) + (k === 'arrowdown' ? 1 : -1)];
    if (r) {
      const mid = (row, n) => row.photos.slice(0, n).reduce((x, p) => x + p.ratio * row.h + 8, 0) + row.photos[n].ratio * row.h / 2, x = mid(spot.r, spot.c);
      next = r.photos.reduce((a, p, n) => Math.abs(mid(r, n) - x) < a[0] ? [Math.abs(mid(r, n) - x), p] : a, [Infinity, null])[1];
    }
  }
  if (next) focusPhoto(next.id);
}
function focusPhoto(id) {
  B.focus = id; bring(id);
  flowBox.querySelector(`[data-p="${id}"] .hit`)?.focus({ preventScroll: true });
}
function libKey(e) {
  const k = e.key.toLowerCase(), arrow = k.startsWith('arrow');
  if ($('covers').open || $('take').open || $('into').open || $('moves').open || $('confirm').open || $('ask').open || $('newsBox').open || e.altKey || e.metaKey) return;
  if ($('look').open) return lookKey(e, k);
  if (e.ctrlKey) {
    if (k === 'a' && B.view !== 'sessions' && B.shown.length) { e.preventDefault(); ACTS.all(); renderLib(); }
    return;
  }
  if (['INPUT', 'SELECT'].includes(e.target.tagName)) return;
  if (k === 'escape') {
    if (!$('tools').hidden) return options(false);
    if (B.menu) B.menu = null; else if (B.picked.size) B.picked.clear(); else if (S.full) return fullscreen(false); else return;
    return renderLib();
  }
  if (!$('tools').hidden || B.menu) return;
  if ('1234'.includes(k)) { ACTS.view(['sessions', 'photos', 'favs', 'drops'][k - 1]); return renderLib(); }
  if (!B.photos.length && B.view !== 'drops') return;
  if (B.view === 'sessions') {
    if (B.layout === 'scene') {
      const i = Math.max(0, B.list.findIndex(s => s.id === (B.sel ?? B.hero?.id))), next = B.list[i + ({ arrowright: 1, arrowleft: -1 }[k] ?? 0)];
      if (k === 'enter' && !e.target.closest('button')) return enter(B.list[i]).catch(showError);
      if (k === 'h' && !e.repeat) { star(B.list[i]); return renderLib(); }
      if (!['arrowright', 'arrowleft'].includes(k) || !next) return;
      e.preventDefault(); B.sel = next.id; renderLib();
      const t = region('tape').querySelector('.sel'); t.scrollIntoView({ block: 'nearest', inline: 'nearest' }); t.focus({ preventScroll: true });
    } else {
      const all = [...region('mosaic').querySelectorAll('.k>.hit')], now = all.includes(document.activeElement) ? document.activeElement : null;
      if (k === 'h' && now && !e.repeat) { star(session(now.parentNode.dataset.id)); return renderLib(); }
      if (!arrow || e.target.closest('.rail')) return;
      e.preventDefault();
      const next = now ? neighbour(all, now, k) : all[0];
      next?.focus({ preventScroll: true }); next?.scrollIntoView({ block: 'nearest' });
    }
    return;
  }
  const on = document.activeElement?.closest?.('.ph') ? B.focus : null;
  if (arrow) { if (!e.target.closest('.rail')) { e.preventDefault(); walk(k); } return; }
  if (on != null && k === ' ') { e.preventDefault(); if (!e.repeat) { pick2(on, e.shiftKey); renderLib(); } return; }
  if (on != null && k === 'h' && !e.repeat) { heart(B.byId.get(on)); return renderLib(); }
  const jumpBy = { pagedown: scroller.clientHeight * .8, pageup: -scroller.clientHeight * .8, home: -1e9, end: 1e9 }[k];
  if (jumpBy) { e.preventDefault(); scroller.scrollBy(0, jumpBy); }
}
flowBox.addEventListener('focusin', e => { const p = e.target.closest('.ph'); if (p) B.focus = +p.dataset.p; });

/* Duży podgląd */
const look = $('look');
function openLook(id) {
  B.look = { id, list: B.line.map(p => p.id), zoom: null };
  look.showModal();
  look.focus();
  renderLook();
}
function renderLook() {
  const L = B.look; if (!L) return;
  const p = B.byId.get(L.id), i = L.list.indexOf(L.id), kin = p && B.kin.get(p.id);
  if (!p) return look.close();
  if (L.shown !== p.id) {
    L.shown = p.id; L.zoom = null; L.info = '';
    const box = look.querySelector('.view');
    box.classList.remove('zoom', 'far', 'broken');
    box.innerHTML = `<img class="low" alt="" src="${pic(p)}"><img class="fine" alt="${esc(p.name)}" src="${pic(p, 'lview')}"><span class="unseen">${p.s.offline ? p.s.gone ? 'Nie ma folderu z tym zdjęciem' : 'Dysk ze zdjęciem jest odłączony' : 'Nie udało się wczytać zdjęcia'}</span>`;
    box.querySelector('.fine').onerror = () => box.classList.add('broken');
    invoke('library_shot', { id: p.id }).then(d => { if (d && B.look?.id === p.id) { L.info = [settings(d.shot.settings), files2(d.shot)].filter(Boolean).join(', '); renderLook(); } }).catch(e => report('podgląd: ' + e));
    L.pre = [L.list[i + 1], L.list[i - 1]].filter(x => x != null && B.byId.has(x)).map(x => { const img = new Image(); img.src = pic(B.byId.get(x), 'lview'); return img; });
  }
  put(look.querySelector('.top'), `<span class="who"><b>${esc(p.name)}</b><span>${[p.s.name, `${day(p.time)}, ${hour(p.time)}`, p.cam, p.lens].filter(Boolean).map(esc).join(', ')}</span><span>${esc(L.info || ' ')}</span></span>
    <span class="tags">${kin ? versionSwitch(kin, p) : ''}${p.mark === 'none' ? '' : tag(p.mark)}${p.score == null ? '' : `<span class="tag">Ocena ${p.score}</span>`}<span class="tag">${i + 1} z ${L.list.length}</span></span>
    <span class="bar tools2">${B.view === 'drops' ? '<button class="h" data-l="undrop" title="Zdjęcie zostanie na dysku">Cofnij odrzucenie</button>' : `${p.collage && !p.s.offline ? `<button class="h" data-l="collage">${icon('collage')}<span>Popraw kolaż</span></button>` : ''}<button class="h cv${p.s.chosen === p.id ? ' on' : ''}" data-l="cover" aria-pressed="${p.s.chosen === p.id}" title="${p.s.chosen === p.id ? 'To zdjęcie jest okładką sesji. Kliknij, żeby program znowu dobierał ją sam (O)' : 'Pokazuj to zdjęcie na kafelku sesji (O)'}">${icon('title')}<span>${p.s.chosen === p.id ? 'Okładka sesji' : 'Ustaw jako okładkę'}</span></button>`}<button class="h ic${p.fav ? ' on' : ''}" data-l="fav" aria-pressed="${p.fav}" aria-label="Ulubione" title="Ulubione (H)">${icon('fav')}</button><button class="h ic" data-l="zoom" aria-pressed="${!!L.zoom}" aria-label="Powiększ" title="Powiększ (spacja). Ctrl + klik powiększa dalej">${icon('zoom')}</button><button class="h ic" data-l="reveal" aria-label="Pokaż w folderze" title="Pokaż w folderze">${icon('dir')}</button><button class="h ic" data-l="close" aria-label="Zamknij" title="Zamknij (Esc)">${icon('drop')}</button></span>`);
  look.querySelector('[data-l=prev]').disabled = i <= 0;
  look.querySelector('[data-l=next]').disabled = i >= L.list.length - 1;
  look.querySelector('[data-l=enter]').disabled = p.s.offline;
}
const files2 = x => [x.jpg, x.raw].filter(Boolean).map(f => `${fileExt(f)} ${mb(f.size)}`).join(' + ');
function turnLook(d) {
  const L = B.look, id = L.list[L.list.indexOf(L.id) + d];
  if (id != null) { L.id = id; renderLook(); }
}
function zoomLook(at, closer = false) {
  const L = B.look, box = look.querySelector('.view');
  if (L.zoom && closer) Object.assign(L.zoom, at, { k: L.zoom.k && closerZoom(L.zoom.k) });
  else if (L.zoom) L.zoom = null;
  else { const i = box.querySelector('.fine'), low = box.querySelector('.low'), q = i.naturalWidth / i.naturalHeight || low.naturalWidth / low.naturalHeight || 1.5; L.zoom = { ...at ?? { x: .5, y: .5 }, k: 0, seen: Math.min(box.clientWidth, box.clientHeight * q) }; }
  box.classList.toggle('zoom', !!L.zoom);
  if (L.zoom && !box.querySelector('.exact')) {
    const img = new Image();
    img.className = 'exact'; img.alt = ''; img.onload = panLook; img.src = pic(B.byId.get(L.id), 'lfull');
    box.append(img);
  }
  panLook(); renderLook();
}
function panLook() {
  const L = B.look, box = look.querySelector('.view'), img = box.querySelector('.exact');
  if (!L?.zoom || !img?.naturalWidth) return;
  L.zoom.k ||= firstZoom(img.naturalWidth, L.zoom.seen);
  box.classList.toggle('far', farthest(L.zoom.k));
  const w = img.naturalWidth * L.zoom.k / devicePixelRatio, h = img.naturalHeight * L.zoom.k / devicePixelRatio, place = (room, size, f) => (size <= room ? (room - size) / 2 : -(size - room) * f) + 'px';
  Object.assign(img.style, { width: w + 'px', height: h + 'px', left: place(box.clientWidth, w, L.zoom.x), top: place(box.clientHeight, h, L.zoom.y) });
}
const pointer = e => { const r = look.querySelector('.view').getBoundingClientRect(); return { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height }; };
const LOOK = {
  prev: () => turnLook(-1), next: () => turnLook(1), close: () => look.close(), zoom: () => zoomLook(),
  fav: () => { heart(B.byId.get(B.look.id)); renderLook(); },
  cover: () => { if (B.view !== 'drops') { setCover(B.byId.get(B.look.id)); renderLook(); renderLib(); } },
  version: id => {
    const L = B.look, k = B.kin.get(+id), p = B.byId.get(+id); if (!k || !p) return;
    // zwinięta wersja zajmuje na liście miejsce tej, którą zastępuje
    if (!L.list.includes(p.id)) L.list[L.list.indexOf(L.id)] = p.id;
    showVersion(k.key, p); L.id = p.id; renderLook();
  },
  undrop: async () => { const L = B.look, i = L.list.indexOf(L.id), id = L.id, next = L.list[i + 1] ?? L.list[i - 1]; await undrop([id]); if (B.look !== L || B.drops.some(p => p.id === id)) return; L.list.splice(i, 1); if (next == null) return look.close(); L.id = next; renderLook(); },
  reveal: () => invoke('library_reveal', { id: B.look.id }).catch(e => { look.close(); showError(e); }),
  collage: () => { const p = B.byId.get(B.look.id); look.close(); reopenCollage(p); },
  enter: () => { const p = B.byId.get(B.look.id); look.close(); enter(p.s, p).catch(showError); },
};
look.addEventListener('click', e => {
  const b = e.target.closest('[data-l]');
  // po kliknięciu myszą spacja i Enter mają działać na zdjęcie, a nie na ostatni przycisk
  if (e.detail) look.focus();
  if (b) { if (!b.disabled) { const [name, id] = b.dataset.l.split(':'); if (name === 'zoom') zoomLook(undefined, e.ctrlKey); else LOOK[name](id); } } else if (e.target.closest('.view')) zoomLook(pointer(e), e.ctrlKey);
});
look.addEventListener('mousemove', e => { if (B.look?.zoom) { Object.assign(B.look.zoom, pointer(e)); panLook(); } });
function lookKey(e, k) {
  const f = { arrowright: 'next', arrowleft: 'prev', h: 'fav', o: 'cover', ' ': 'zoom', enter: 'enter' }[k];
  if (!f || (k === ' ' || k === 'enter') && e.target.closest('button')) return;
  e.preventDefault();
  if (!e.repeat || k.startsWith('arrow')) LOOK[f]();
}
look.addEventListener('close', () => {
  // zdarzenie przychodzi z opóźnieniem, więc podgląd mógł się już otworzyć na nowo
  if (look.open) return;
  const id = B.look?.id;
  B.look = null;
  look.querySelector('.view').replaceChildren();
  if (!S.lib) return;
  renderLib();
  if (id != null) focusPhoto(id);
});

/* Listy miejsc i sesji do wyboru, także na ekranie importu */
const reachable = () => folders().filter(x => !B.places.some(p => p.offline && within(x, p.path)));
const placeButtons = now => reachable().map(x => `<button data-into="${esc(x)}" aria-pressed="${x === now}" title="${esc(x)}" style="padding-left:${14 + (chain(placeOf(x), x).length - 1) * 20}px">${icon('dir')}<span>${esc(nameOf(x))}</span></button>`).join('');
const targetButtons = now => [...B.sessions].filter(s => !s.offline).sort((a, b) => b.end - a.end).map(s => `<button data-target="${s.id}" aria-pressed="${s.id === now}" title="${esc(s.root)}"><img loading="lazy" alt="" src="${pic(s.cover)}"><span><b>${esc(s.name)}</b><small>${esc(s.dir ? crumbs(s.dir) : s.root)}</small></span></button>`).join('');

/* Okno „Dodaj do folderu” */
const into = $('into');
/** `list`: zdjęcia z okna kopiowania, a bez niej zaznaczone w bibliotece. */
function openInto(list = undefined) {
  const chosen = list ?? B.shown.filter(p => B.picked.has(p.id)).concat([...B.picked].map(id => B.byId.get(id))).filter((p, i, a) => a.indexOf(p) === i);
  if (!chosen.length) return;
  const home = chosen.find(p => !p.s.offline)?.s, places = B.places.filter(p => !p.offline).map(p => p.path);
  const place = folders().includes(B.lastPlace) ? B.lastPlace : reachable().includes(B.main) ? B.main : home ? home.dir || home.root : places[0];
  B.into = { chosen, fresh: true, away: false, spot: '', spots: [], name: '', place, target: null, move: !list, check: null, error: '' };
  put($('intoPick'), icon('dir') + 'Wybierz w oknie Windows…');
  put(into.querySelector('.pics'), chosen.slice(0, 5).map((p, i) => `<img class="c${Math.min(chosen.length, 5)}${i}" alt="" src="${pic(p)}">`).join('') + `<div class="sum"><b>${photosWord(chosen.length)}</b><span>${mb(chosen.reduce((n, p) => n + p.size, 0))}, JPG i RAW razem</span></div>`);
  $('intoName').value = '';
  into.showModal();
  renderInto(); check();
  $('intoPlaces').querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'nearest' });
  $('intoName').focus();
}
/** Folder spoza biblioteki zwykłymi słowami: „Pulpit › Dla rodziny”. */
const USUAL = { desktop: 'Pulpit', documents: 'Dokumenty', pictures: 'Obrazy', downloads: 'Pobrane' };
function farName(path) {
  const all = parts2(path), own = /^[a-z]:$/i.test(all[0]) && /^users$/i.test(all[1]) && all.length > 3 ? all.slice(3) : null;
  return own ? [USUAL[own[0].toLowerCase()] ?? own[0], ...own.slice(1)].join(' › ') : [nameOf(all[0] ?? path), ...all.slice(1)].join(' › ');
}
const spotButton = (s, on) => `<button data-spot2="${esc(s.path)}" aria-pressed="${on}" title="${esc(s.path)}"${s.here ? '' : ' disabled'}>${icon('dir')}<span><b>${esc(nameOf(s.path))}</b><small>${s.here ? esc(farName(s.path)) : 'Teraz niedostępny'}</small></span></button>`;
async function loadSpots() {
  const d = B.into;
  try { const all = await invoke('outside_list'); if (B.into === d) d.spots = all; } catch (e) { report('ostatnie miejsca: ' + e); }
  if (B.into === d) renderInto();
}
/** Okno Windows z wyborem folderu. Zamknięte bez wyboru niczego nie zmienia. */
async function pickSpot() {
  const d = B.into;
  if (d.asking) return;
  d.asking = true;
  try {
    const path = await invoke('outside_pick');
    if (B.into !== d || !path) return;
    d.spot = path;
    await loadSpots();
  } catch (e) { d.error = String(e); } finally { d.asking = false; }
  if (B.into === d) check();
}
function renderInto() {
  const d = B.into; if (!d) return;
  const pressed = (id, on) => $(id).setAttribute('aria-pressed', on);
  pressed('intoNew', d.fresh); pressed('intoOld', !d.fresh && !d.away); pressed('intoAway', d.away); pressed('intoMove', d.move); pressed('intoCopy', !d.move);
  $('intoFresh').hidden = !d.fresh; $('intoThere').hidden = d.fresh || d.away; $('intoOut').hidden = !d.away; $('intoWay').hidden = d.away;
  $('intoTitle').textContent = d.away || !d.move ? 'Kopiuj do folderu' : 'Dodaj do folderu';
  const rest = d.spots.filter(s => s.path !== d.spot);
  put($('intoSpot'), d.spot ? `<span>Dokąd</span><div class="pickl">${spotButton({ path: d.spot, here: true }, true)}</div>` : '');
  $('intoSpot').hidden = !d.spot;
  put($('intoLast'), rest.length ? `<span>Ostatnio używane</span><div class="pickl">${rest.slice(0, 5).map(s => spotButton(s, false)).join('')}</div>` : '');
  put($('intoPlaces'), placeButtons(d.place));
  put($('intoTargets'), targetButtons(d.target));
  const name = d.name.trim(), c = d.check, wait = d.away ? !d.spot : d.fresh ? !name : d.target == null, move = d.move && !d.away;
  $('intoPath').textContent = d.fresh ? `${crumbs(d.place)} › ${name || '…'}` : '';
  $('intoSaid').textContent = wait ? d.away ? 'Wybierz dowolny folder na komputerze albo pendrive.' : d.fresh ? 'Podaj nazwę nowego folderu.' : 'Wybierz folder z listy.' : d.error ? d.error : !c ? '' : !c.go ? 'Te zdjęcia już są w tym folderze.'
    : (d.away ? 'Zdjęcia zostaną też w bibliotece. ' : move ? 'Zdjęcia znikną z dotychczasowych folderów. ' : 'Zdjęcia zostaną też w dotychczasowych folderach. ') + (c.skip ? `Pominięte, bo już tam są: ${c.skip}. ` : '')
      + (c.need && c.free != null ? `Zajmą ${mb(c.need)}, na dysku jest wolne ${mb(c.free)}. ` : '') + (move ? 'Możesz to potem cofnąć.' : '');
  $('intoSaid').classList.toggle('bad', !wait && !!d.error);
  $('intoGo').textContent = `${move ? 'Przenieś' : 'Kopiuj'} ${photosWord(!wait && c?.go || d.chosen.length)}`;
  $('intoGo').disabled = wait || !c?.go || !!d.error || d.sending;
}
const orderOf = d => d.away ? { ids: d.chosen.map(p => p.id), target: null, place: d.spot, name: '', move: false, outside: true } : ({ ids: d.chosen.map(p => p.id), target: d.fresh ? null : d.target, place: d.fresh ? d.place : null, name: d.fresh ? d.name.trim() : '', move: d.move });
let checks = 0;
/** Pyta program, co się stanie: ile zdjęć pominie i czy starczy miejsca. */
async function check() {
  const d = B.into, seq = ++checks;
  d.check = null; d.error = '';
  renderInto();
  if (d.away ? !d.spot : d.fresh ? !d.name.trim() : d.target == null) return;
  await new Promise(r => setTimeout(r, 90));
  if (seq !== checks || B.into !== d) return;
  try { const c = await invoke('transfer_check', { order: orderOf(d) }); if (seq === checks) d.check = c; } catch (e) { if (seq === checks) d.error = String(e?.message ?? e); }
  if (seq === checks) renderInto();
}
async function sendInto() {
  const d = B.into;
  if (!d || $('intoGo').disabled) return;
  d.sending = true; renderInto();
  try {
    await invoke('transfer', { order: orderOf(d) });
    if (d.fresh) B.lastPlace = d.place;
    B.picked.clear();
    into.close();
    renderLib();
    await again();
  } catch (e) { d.sending = false; d.error = String(e?.message ?? e); renderInto(); }
}
into.addEventListener('click', e => {
  const b = e.target.closest('button'), d = B.into; if (!b || !d) return;
  if (b.id === 'intoCancel') return into.close();
  if (b.id === 'intoGo') return sendInto();
  if (b.id === 'intoPick') return pickSpot();
  if (['intoNew', 'intoOld', 'intoAway'].includes(b.id)) { d.fresh = b.id === 'intoNew'; d.away = b.id === 'intoAway'; if (d.away) loadSpots(); }
  else if (b.dataset.spot2) d.spot = b.dataset.spot2;
  else if (b.id === 'intoMove' || b.id === 'intoCopy') d.move = b.id === 'intoMove';
  else if (b.dataset.into) d.place = b.dataset.into;
  else if (b.dataset.target) d.target = +b.dataset.target;
  check();
});
$('intoName').addEventListener('input', e => { B.into.name = e.target.value; check(); });
$('intoName').addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); sendInto(); } });
into.addEventListener('close', () => { if (into.open) return; B.into = null; checks++; });

start().catch(showError);

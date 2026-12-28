'use strict';
/*
 * Wersje jednego zdjęcia: oryginał i zapisane z niego kadry, korekty oraz kopie ze znakiem wodnym. Wspólne dla biblioteki i selekcji.
 * Rozłożone leżą obok siebie w jednej ramce, a zwinięte są jednym kafelkiem z przełącznikiem.
 * `all`: czy domyślnie zwijać, `except`: zdjęcia ustawione odwrotnie, `shown`: wersja na wierzchu wybrana ręcznie.
 */
const V = { all: false, except: new Set(), shown: new Map() };
try {
  const old = JSON.parse(localStorage.getItem('versions')) ?? {};
  V.all = old.all === true;
  if (Array.isArray(old.except)) V.except = new Set(old.except);
  if (Array.isArray(old.shown)) V.shown = new Map(old.shown);
} catch { /* zostają domyślne */ }
const keepVersions = () => {
  // najstarsze wybory przepadają, żeby zapis nie rósł bez końca
  const last = x => [...x].slice(-3000);
  try { localStorage.setItem('versions', JSON.stringify({ all: V.all, except: last(V.except), shown: last(V.shown) })); } catch { /* bez zapisu działa do zamknięcia */ }
};

const COPY = /^(.+)_(kadr|korekta|znak)\d*$/i;
/** Kopie z listy i ich oryginały: Map(kopia → oryginał). Kopia kopii też należy do pierwszego zdjęcia. */
function origins(list) {
  const out = new Map(), names = new Map(), copies = list.filter(x => !x.raw && COPY.test(x.name));
  if (!copies.length) return out;
  for (const x of list) { const n = x.name.toLowerCase(); if (names.has(n)) names.get(n).push(x); else names.set(n, [x]); }
  for (const x of copies) {
    let name = x.name.toLowerCase(), from = null;
    while ((name = COPY.exec(name)?.[1])) { const same = names.get(name); if (same) from = same.find(y => y.time === x.time) ?? same[0]; }
    if (from) out.set(x, from);
  }
  return out;
}
/** Dzieli listę na zdjęcia, a wersje jednego zdjęcia trzyma razem: najpierw oryginał, w miejscu, które zajmuje na liście. */
function bundle(list, from = origins(list)) {
  if (!from.size) return list.map(x => [x]);
  const kin = new Map(), here = new Set(list);
  for (const x of list) { const o = from.get(x) ?? x; if (kin.has(o)) kin.get(o).push(x); else kin.set(o, [x]); }
  const out = [];
  for (const x of list) {
    const o = from.get(x) ?? x, all = kin.get(o);
    if (here.has(o) ? x !== o : x !== all[0]) continue;
    out.push(all.length < 2 ? all : all.sort((a, b) => +(b === o) - +(a === o) || a.name.localeCompare(b.name, 'pl', { numeric: true })));
  }
  return out;
}
/** Ten sam napis w bibliotece i w selekcji, więc wybór działa w obu miejscach. */
function kinKey(root, x) {
  let name = x.name.toLowerCase(), m;
  while (!x.raw && (m = COPY.exec(name))) name = m[1];
  return root.replace(/^\\\\\?\\/, '').replace(/[\\/]+$/, '').toLowerCase() + '|' + name;
}
const isFolded = key => V.all !== V.except.has(key);
function fold(key) { if (!V.except.delete(key)) V.except.add(key); keepVersions(); }
function foldAll(on) { V.all = on; V.except.clear(); keepVersions(); }
function showVersion(key, x) { V.shown.delete(key); V.shown.set(key, x.name); keepVersions(); }
/** Wersja na wierzchu: wybrana ręcznie, a bez wyboru ostatnia nieodrzucona. */
const front = (kin, key, dropped) => kin.find(x => x.name === V.shown.get(key)) ?? kin.findLast(x => !dropped(x)) ?? kin.at(-1);

/** Co widać: wszystko, same oryginały albo same korekty, czyli zapisane kopie i zdjęcia z zapisanymi ustawieniami (`fixed`). */
const PICKS = { '': 'Wszystkie zdjęcia', orig: 'Tylko oryginały', copy: 'Tylko korekty' };
const isCopy = x => !x.raw && COPY.test(x.name);
const suits = (kind, x, fixed) => !kind || (kind === 'orig' ? !isCopy(x) : isCopy(x) || !!fixed);
/** Lista pod przyciskiem „Wersje”. `n`: liczba zdjęć każdego rodzaju, `folds`: czy jest co zwijać, `pick` i `all`: atrybuty przycisków. */
function versionMenu(kind, n, folds, pick, all) {
  const row = (attr, on, text, more = '') => `<button class="opt" ${attr} aria-pressed="${on}">${text}${more}</button>`;
  return `<span class="pop"><span class="opts"><b>Pokazuj</b>${Object.entries(PICKS).map(([k, t]) => row(pick(k), k === kind, t, `<em>${n[k]}</em>`)).join('')}${folds ? `<b class="cut">Oryginały i kopie</b>${row(all(1), V.all && !V.except.size, 'Zwiń wszystko')}${row(all(''), !V.all && !V.except.size, 'Rozwiń wszystko')}` : ''}</span></span>`;
}

const KINDS = { kadr: 'Kadr', korekta: 'Korekta', znak: 'Ze znakiem' };
/** „Oryginał”, „Kadr”, „Korekta 2”. */
function versionName(kin, x) {
  const kind = y => !y.raw && COPY.exec(y.name)?.[2].toLowerCase(), k = kind(x);
  if (!k) return 'Oryginał';
  const same = kin.filter(y => kind(y) === k), n = same.indexOf(x);
  return KINDS[k] + (n ? ' ' + (n + 1) : '');
}
/** Ikona wersji: oryginał, kadr, korekta albo znak wodny. */
const kindIcon = x => ({ kadr: 'crop', korekta: 'fix', znak: 'sign' })[!x.raw && COPY.exec(x.name)?.[2].toLowerCase()] ?? 'photo';
const versionsWord = n => pl(n, 'wersja', 'wersje', 'wersji');
/** Różnica punktów względem oryginału. */
const gain = (a, b) => a == null || b == null || a === b ? '' : `<em class="${a > b ? 'up' : ''}" title="Różnica względem oryginału">${a > b ? '+' : '−'}${Math.abs(a - b)}</em>`;
/** Przełącznik wersji. `list`: [nazwa, punkty, czy pokazana, oznaczenie, atrybut przycisku]. */
const switcher = list => `<span class="vers${list.length > 2 ? ' dense' : ''}" role="group" aria-label="Wersje zdjęcia">${list.map(([name, points, on, mark, attr]) =>
  `<button ${attr} aria-pressed="${on}" aria-label="${name}${points == null ? '' : ', ocena ' + points}${mark ? ', ' + MARKS[mark].toLowerCase() : ''}" title="${name}${mark ? ', ' + MARKS[mark].toLowerCase() : ''}">${mark ? `<i class="${mark}"></i>` : ''}<span>${name}</span><b>${points ?? '–'}</b></button>`).join('')}</span>`;
const knot = attr => `<button class="knot" ${attr} aria-label="Zwiń wersje w jeden kafelek" title="Zwiń wersje w jeden kafelek">${icon('link')}</button>`;
const pileButton = (n, attr) => `<button class="pilebtn" ${attr} aria-label="Rozłóż ${versionsWord(n)}" title="Rozłóż wersje obok siebie">${icon('pile')}<span>${versionsWord(n)}</span></button>`;

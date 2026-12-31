'use strict';
/**
 * Okno ze wszystkimi seriami, otwierane przyciskiem przy liście: szybkie przejście do dowolnej serii.
 * Kafelek to cała seria, tak jak na liście. Kolejność, wielkość i pasek z datami są zapamiętane, wybrany dzień nie.
 */
const HOP = { day: '', most: 10, sheet: $('hopSheet') };
const HOP_LEAST = 3, HOP_GAP = 14;

/** Serie w wybranej kolejności. Bez oceny są zawsze na końcu, a odwrócenie nie zmienia tego. */
function hopSeries() {
  const { sort, back } = S.hop, way = back ? -1 : 1, at = new Map(shown().map((x, i) => [x, i])), name = x => S.shots[x[0]].name;
  const best = new Map(sort === 'best' ? [...at.keys()].map(x => [x, score(ranked(x)[0], 'total')]) : []), done = x => +x.every(markOf);
  const by = {
    time: () => 0,
    name: (a, b) => name(a).localeCompare(name(b), 'pl', { numeric: true }),
    best: (a, b) => (best.get(b) ?? 0) - (best.get(a) ?? 0),
    todo: (a, b) => done(a) - done(b),
  }[sort];
  return [...at.keys()].sort((a, b) => sort === 'best' && (best.get(a) == null) !== (best.get(b) == null) ? (best.get(a) == null ? 1 : -1) : way * (by(a, b) || at.get(a) - at.get(b)));
}
const hopDay = x => day(S.shots[x[0]].time) || 'Bez daty';

function drawHop() {
  if (!$('hop').open) return;
  const g = shown(), days = Map.groupBy(g, hopDay);
  // zmiana łączenia w serie albo filtra mogła zabrać wybrany dzień
  if (!days.has(HOP.day)) HOP.day = '';
  const { sort, back, cols, side } = S.hop, many = days.size > 1, open = many && side;
  put($('hopName'), `Serie <small>${HOP.day ? `${days.get(HOP.day).length} z ${g.length}` : g.length}</small>`);
  $('hopSide').hidden = !open;
  $('hopDays').disabled = !many;
  $('hopDays').setAttribute('aria-expanded', open);
  $('hopDays').title = !many ? 'Wszystkie serie są z jednego dnia' : open ? 'Schowaj daty' : 'Pokaż daty';
  for (const b of $('hopSort').children) b.setAttribute('aria-pressed', b.dataset.hopsort === sort);
  $('hopBack').setAttribute('aria-pressed', back);
  const row = (key, name, list) => { const n = list.filter(x => x.every(markOf)).length; return `<button data-hopday="${esc(key)}" aria-pressed="${key === HOP.day}" title="Przejrzane serie: ${n} z ${list.length}"><span>${esc(name)}</span><b>${list.length}</b><span class="well"><i style="width:${n / (list.length || 1) * 100}%"></i></span></button>`; };
  // rok jest zbędny, gdy wszystkie dni są z tego samego
  const year = d => / \d{4}$/.exec(d)?.[0], first = year([...days.keys()][0] ?? ''), short = d => first && [...days.keys()].every(x => year(x) === first) ? d.slice(0, -first.length) : d;
  put($('hopSide'), open ? row('', 'Wszystkie dni', g) + [...days].map(([d, list]) => row(d, short(d), list)).join('') : '');
  let last = null;
  const list = hopSeries().filter(x => !HOP.day || hopDay(x) === HOP.day), sheet = HOP.sheet, top = sheet.scrollTop;
  put(sheet, list.map(x => {
    const first = S.shots[x[0]], d = hopDay(x), title = sort === 'time' && many && d !== last ? `<h3>${esc(d)} <small>${pl(days.get(d).length, 'seria', 'serie', 'serii')}</small></h3>` : '';
    last = d;
    const top = ranked(x)[0], points = sort === 'best' ? score(top, 'total') : null;
    return `${title}<button data-series="${x[0]}" title="${esc(first.name)}" aria-label="${esc(first.name)}, ${pl(x.length, 'zdjęcie', 'zdjęcia', 'zdjęć')}">${S.info[x[0]] ? thumb(top) : ''}<span class="under"><span><b>${esc(first.name)}</b><span>${sort === 'best' ? points == null ? '–' : Math.round(points) : hour(first.time)}</span></span><span class="dots">${x.map(i => `<i class="${markOf(i) ?? ''}"></i>`).join('')}</span></span></button>`;
  }).join(''));
  sheet.scrollTop = top;
  sheet.querySelector('.sel')?.classList.remove('sel');
  const now = g.find(x => x.includes(S.cur));
  if (now) sheet.querySelector(`[data-series="${now[0]}"]`)?.classList.add('sel');
  sizeHop(cols);
}
/** Najwyżej dziesięć w rzędzie, a w małym oknie tyle, żeby na kafelku zmieściła się godzina. */
function sizeHop(cols = S.hop.cols) {
  if (!$('hop').open) return;
  const w = HOP.sheet.clientWidth - 60, dial = $('hopSize');
  HOP.most = Math.max(HOP_LEAST + 1, Math.min(10, Math.floor((w + HOP_GAP) / 104)));
  const n = Math.max(HOP_LEAST, Math.min(HOP.most, cols));
  dial.max = String(HOP.most - HOP_LEAST); dial.value = String(HOP.most - n);
  HOP.sheet.style.setProperty('--n', String(n));
  HOP.sheet.classList.toggle('tiny', (w + HOP_GAP) / n - HOP_GAP < 150);
}
const showHop = () => HOP.sheet.querySelector('.sel')?.scrollIntoView({ block: 'center' });
function openHop() {
  HOP.day = '';
  $('hop').showModal();
  HOP.sheet.scrollTop = 0;
  drawHop(); showHop();
  HOP.sheet.querySelector('.sel')?.focus({ preventScroll: true });
}
function setHop(change) { S.hop = { ...S.hop, ...change }; remember(); drawHop(); }

$('hopOpen').innerHTML = icon('tiles'); $('hopDays').innerHTML = icon('sideways'); $('hopBack').innerHTML = icon('flip'); $('hopShut').innerHTML = icon('drop');
$('hopSort').innerHTML = Object.entries(HOPS).map(([k, t]) => `<button data-hopsort="${k}">${t}</button>`).join('');
$('hopOpen').onclick = openHop;
$('hopShut').onclick = () => $('hop').close();
$('hopDays').onclick = () => { setHop({ side: !S.hop.side }); showHop(); };
$('hopBack').onclick = () => { setHop({ back: !S.hop.back }); HOP.sheet.scrollTop = 0; };
$('hopSize').oninput = e => { S.hop = { ...S.hop, cols: HOP.most - +e.target.value }; sizeHop(); showHop(); };
$('hopSize').onchange = remember;
$('hop').addEventListener('click', e => {
  const b = e.target.closest('button'), d = b?.dataset;
  if (d?.hopsort) { setHop({ sort: d.hopsort, back: false }); HOP.sheet.scrollTop = 0; }
  else if (d && 'hopday' in d) { HOP.day = d.hopday; drawHop(); HOP.sheet.scrollTop = 0; if (!d.hopday) showHop(); }
  // samo przejście do serii robi wspólna obsługa kliknięć, ta sama co na liście
  else if (d?.series || e.target === $('hop')) $('hop').close();
});
// klawisz decyzji po zamknięciu ma działać na zdjęcie, a nie na przycisk, który otworzył okno
$('hop').addEventListener('close', () => { if (document.activeElement instanceof HTMLElement) document.activeElement.blur(); });
$('hop').addEventListener('keydown', e => {
  const here = e.target.closest('#hopSheet button'), step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -2, ArrowDown: 2 }[e.key];
  if (!here || !step) return;
  e.preventDefault();
  const all = /** @type {HTMLElement[]} */ ([...HOP.sheet.querySelectorAll('button')]), at = all.indexOf(here);
  let next = all[at + step];
  if (Math.abs(step) > 1) {
    // najbliższy rząd wyżej albo niżej, a w nim kafelek najbliżej tej samej kolumny; nagłówki dni przerywają rzędy
    const way = Math.sign(step), rest = all.filter(x => (x.offsetTop - here.offsetTop) * way > 4), line = way * Math.min(...rest.map(x => x.offsetTop * way));
    next = rest.filter(x => Math.abs(x.offsetTop - line) < 4).sort((a, b) => Math.abs(a.offsetLeft - here.offsetLeft) - Math.abs(b.offsetLeft - here.offsetLeft))[0];
  }
  next?.focus();
});
window.addEventListener('resize', () => sizeHop());

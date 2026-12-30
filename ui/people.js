'use strict';
/**
 * Okno z twarzami serii: wiersz to zdjęcie, kolumna to osoba. Nic nie jest liczone, dopóki ktoś go nie otworzy,
 * a po uruchomieniu programu okno jest zawsze zamknięte. Przesuwa się je i rozciąga tak samo jak okna z `panel.js`.
 */
$('mugGrip').innerHTML = icon('grip'); $('mugShut').innerHTML = icon('drop');

/** Zdjęcia w oknie i ile z nich jest teraz w obróbce. Dwa naraz, żeby nie spowolnić reszty programu. */
const MUG = { list: [], busy: 0 };
const EYES = { open: ['oczy otwarte', ''], maybe: ['oczy może zamknięte', 'Może'], closed: ['oczy zamknięte', 'Zamknięte'], small: ['za mała twarz, żeby ocenić oczy', ''] };

/**
 * Która twarz to ta sama osoba. Program nie rozpoznaje ludzi, tylko porównuje miejsce i wielkość twarzy, a najpierw odejmuje
 * ruch aparatu. `shots` to listy twarzy w kolejności wykonania. Wynik: dla każdego zdjęcia numer twarzy w każdej kolumnie albo `null`.
 */
function samePeople(shots) {
  const first = shots.reduce((best, l, i) => l.length > shots[best].length ? i : best, 0), cols = [];
  const out = shots.map(() => []);
  const near = shots.map((_, i) => i).sort((a, b) => Math.abs(a - first) - Math.abs(b - first));
  for (const i of near) {
    const list = shots[i];
    // z najbliższego zdjęcia, bo w dłuższej serii ludzie powoli się przesuwają
    const last = cols.map(c => c.reduce((best, s) => Math.abs(s.at - i) < Math.abs(best.at - i) ? s : best).spot);
    const gap = (a, b, [dx, dy]) => { const size = (a[2] + b[2]) / 2; return Math.hypot(a[0] + dx - b[0], a[1] + dy - b[1]) / size + Math.abs(Math.log(a[2] / b[2])); };
    const pairs = move => {
      const all = list.flatMap((f, n) => last.map((spot, c) => [gap(f.spot, spot, move), n, c])).filter(p => p[0] < 1.1).sort((a, b) => a[0] - b[0]);
      const faces = new Set(), taken = new Set(), got = [];
      for (const p of all) if (!faces.has(p[1]) && !taken.has(p[2])) { faces.add(p[1]); taken.add(p[2]); got.push(p); }
      return got;
    };
    // takie przesunięcie kadru, przy którym pasuje najwięcej osób; przy remisie najmniejsze
    const moves = [[0, 0], ...list.flatMap(f => last.map(s => [s[0] - f.spot[0], s[1] - f.spot[1]]))].map(m => ({ m, got: pairs(m) }));
    const worth = ({ m, got }) => got.reduce((s, p) => s + 1.1 - p[0], 0) - Math.hypot(...m);
    const { got } = moves.reduce((a, b) => worth(b) > worth(a) + 1e-9 ? b : a);
    for (const [, n, c] of got) { out[i][c] = n; cols[c].push({ at: i, spot: list[n].spot }); }
    list.forEach((f, n) => { if (!got.some(p => p[1] === n)) { out[i][cols.length] = n; cols.push([{ at: i, spot: f.spot }]); } });
  }
  // kolumny od lewej, tak jak ludzie stoją na zdjęciu
  const order = cols.map((c, i) => [c[0].spot[0], i]).sort((a, b) => a[0] - b[0]).map(x => x[1]);
  return out.map(row => order.map(c => row[c] ?? null));
}

/** Bierze następne zdjęcie: najpierw to z ekranu, potem resztę po kolei. */
function seekPeople() {
  const { turn, people } = S;
  while (S.mug.open && !S.lib && MUG.busy < 2) {
    const id = [S.cur, ...MUG.list].find(i => MUG.list.includes(i) && !people.has(i));
    if (id == null) return;
    people.set(id, 'wait'); MUG.busy++;
    invoke('people', { turn, id }).catch(e => { report('twarze: ' + e); return 'fail'; }).then(r => {
      MUG.busy--;
      people.set(id, r);
      if (people === S.people && MUG.list.includes(id)) drawPeople();
      seekPeople();
    });
  }
}

function drawPeople() {
  if ($('mug').hidden) return;
  const ids = MUG.list, ready = ids.filter(i => Array.isArray(S.people.get(i))), known = ready.filter(i => S.people.get(i).length);
  const byTime = [...known].sort((a, b) => (S.shots[a].time ?? 0) - (S.shots[b].time ?? 0) || S.shots[a].name.localeCompare(S.shots[b].name, 'pl', { numeric: true }));
  const found = new Map(samePeople(byTime.map(i => S.people.get(i))).map((row, n) => [byTime[n], row])), n = known.length ? found.get(known[0]).length : 0;
  put($('mugName'), `Twarze <small>${ready.length < ids.length && !ids.every(i => S.people.has(i) && S.people.get(i) !== 'wait') ? 'Szukam…' : n ? `${pl(n, 'osoba', 'osoby', 'osób')}, ${pl(ids.length, 'zdjęcie', 'zdjęcia', 'zdjęć')}` : ''}</small>`);
  const sheet = $('mugSheet');
  sheet.style.setProperty('--n', String(Math.max(n, 1)));
  const rows = ids.map(id => {
    const all = S.people.get(id), name = S.shots[id].name, points = score(id, 'total');
    const seen = Array.isArray(all) ? all.filter(p => p.eyes !== 'small') : [], open = seen.filter(p => p.eyes === 'open').length;
    const mood = seen.some(p => p.eyes === 'closed') ? 'closed' : open < seen.length ? 'maybe' : 'open';
    const tiles = all === 'fail' ? '<p>Nie udało się odczytać zdjęcia</p>' : !Array.isArray(all) ? '<i class="wait"></i>'.repeat(Math.max(n, 1)) : !all.length ? '<p>Nie widać twarzy</p>'
      : found.get(id).map((f, c) => { if (f == null) return '<i title="Tej osoby tu nie widać"></i>'; const [says, tag] = EYES[all[f].eyes]; return `<button class="${all[f].eyes}" data-pick="${id}" title="Pokaż ${esc(name)}" aria-label="Osoba ${c + 1}, ${esc(name)}, ${says}"><img alt="" src="${url('face', id)}/${f}">${tag ? `<span>${tag}</span>` : ''}</button>`; }).join('');
    return { id, cls: 'mugrow' + (id === S.cur ? ' sel' : ''), html: `<button class="mugnum" data-pick="${id}" title="Pokaż ${esc(name)}"><b>${points == null ? '–' : Math.round(points)}</b><small>${esc(name)}</small>${seen.length ? `<span class="${mood}">Otwarte ${open} z ${seen.length}</span>` : ''}</button><div class="mugs">${tiles}</div><div class="quick">${quickButtons(id)}</div>` };
  });
  sync(sheet, rows);
}

/** Wołane przy każdym rysowaniu ekranu: przycisk obok decyzji i, gdy jest otwarte, okno. */
function renderPeople(list) {
  const b = $('mugOpen'), a = S.info[S.cur], none = list.every(i => S.info[i] && !S.info[i].faces), on = S.mug.open;
  b.disabled = none && !on;
  b.classList.toggle('dot', !!a?.closed);
  b.setAttribute('aria-expanded', on);
  b.title = none ? 'Na tych zdjęciach nie ma twarzy' : (a?.closed ? 'Ktoś może mieć zamknięte oczy. ' : '') + 'Pokaż twarze z tej serii';
  $('mug').hidden = !on;
  if (!on) { MUG.list = []; return; }
  const fresh = MUG.list[0] !== list[0] || MUG.list.length !== list.length;
  MUG.list = list;
  placeWin('mug');
  drawPeople();
  if (fresh) $('mugSheet').scrollTop = 0;
  $('mugSheet').querySelector('.sel')?.scrollIntoView({ block: 'nearest' });
  seekPeople();
}

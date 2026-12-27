'use strict';
/**
 * Jedno okno dla wielu zdjęć naraz: dopasowanie do wzoru, kadrowanie i znak wodny.
 * Niczego nie zapisuje na dysku, tylko zostawia poprawki do zatwierdzenia.
 */
const MANY = {
  match: { title: 'Dopasuj do wzoru', icon: 'color', tip: 'Zdjęcia dostaną podobną jasność, barwę i styl jak wybrane zdjęcie', skip: '_korekta' },
  crop: { title: 'Kadruj wiele', icon: 'crop', tip: 'Program dobierze kadr każdemu zdjęciu', skip: '_kadr' },
  sign: { title: 'Znak wodny', icon: 'sign', tip: 'Dodaj logo albo podpis do wielu zdjęć', skip: '_znak' },
};
const PARTS = { light: ['Jasność', 'Ekspozycja, światła i cienie'], warm: ['Barwa światła', 'Cieplejsze i chłodniejsze zdjęcia będą podobne'], contrast: ['Kontrast', 'Różnica między jasnymi i ciemnymi miejscami'], style: ['Styl', 'Styl, nasycenie, klarowność, winieta i efekty wzoru'] };
/** Kadry do wyboru dla wszystkich; „best” to ten, który program poleca dla danego zdjęcia. */
const FRAMES = { best: 'Polecany', level: 'Wyprostowane', thirds: 'Trójpodział', golden: 'Złoty podział', center: 'Centralna', close: 'Bliżej', tall: 'Pion 4:5', wide: 'Szeroki 16:9' };
const SIGN0 = { x: .97, y: .97, size: .22, power: .8, back: 'none' };
/** Co jest pod znakiem. Rysuje to silnik, więc podgląd jest taki jak zapisany plik. */
const BACKS = { none: ['Nic', 'Sam znak'], shadow: ['Cień', 'Miękki cień wokół znaku'], outline: ['Obrys', 'Wyraźna obwódka w przeciwnym kolorze'], plate: ['Tło', 'Półprzezroczyste pole pod znakiem'] };
/** Granica jasności tła, od której używamy znaku na jasne zdjęcia. */
const BRIGHT = .56;
let M = null;

/* Wzór sesji: ścieżka zdjęcia i ustawienia, z którymi ma pasować reszta. */
const readKept = (name, other) => { try { return JSON.parse(localStorage.getItem(name)) ?? other; } catch { return other; } };
const writeKept = (name, v) => { try { localStorage.setItem(name, JSON.stringify(v)); } catch { /* bez zapisu działa do zamknięcia */ } };
const placeKey = () => S.root.replace(/^\\\\\?\\/, '').replace(/[\\/]+$/, '').toLowerCase();
const idOf = k => S.shots.find(x => x.jpg && key(x.id) === k)?.id ?? null;
function patternOf() {
  const p = readKept('patterns', {})[placeKey()], id = p && idOf(p.key);
  return id == null ? null : { ...p, light: { ...FLAT, ...p.light }, color: { ...DULL, ...p.color }, name: S.shots[id].name, id };
}
function setPattern(id, look) {
  const all = readKept('patterns', {});
  delete all[placeKey()];
  if (id != null) all[placeKey()] = { key: key(id), light: look?.light ?? { ...FLAT }, color: look?.color ?? { ...DULL }, ...(look?.effects && { effects: look.effects }), ...(look?.origin && { origin: true }) };
  // najdawniej używane wzory przepadają, żeby zapis nie rósł bez końca
  writeKept('patterns', Object.fromEntries(Object.entries(all).slice(-300)));
}
/** Nadpisany plik ma już wygląd wzoru w sobie, więc drugi raz się go nie dokłada. */
function forgetLook(id) { if (patternOf()?.id === id) setPattern(id); }

/** Po jednej wersji każdego zdjęcia. Kopia zrobiona już w ten sam sposób zostaje, a zdjęcie nie jest domyślnie zaznaczone. */
function pickUnits(ids) {
  const end = new RegExp(MANY[M.mode].skip + '\\d*$', 'i'), want = new Set(ids), out = [];
  for (const u of S.series.flatMap(units)) {
    if (!u.some(i => want.has(i))) continue;
    const free = u.filter(i => S.shots[i].jpg && markOf(i) !== 'drop'), plain = i => !end.test(S.shots[i].name),
      // znak na zdjęciu, które ma go już na stałe, byłby drugim
      id = (M.mode === 'sign' ? free.findLast(i => !inFile(i)) ?? free.at(-1) : null) ?? free.findLast(plain);
    if (id == null || M.mode === 'match' && u.includes(M.pattern?.id)) continue;
    out.push({ id, had: free.some(i => M.mode === 'sign' ? inFile(i) : !plain(i)) });
  }
  return out;
}
const mine = e => M.mode === 'crop' ? hasCrop(e) : M.mode === 'sign' ? !!e?.sign : hasLook(e);
/** To już zrobione i nie zmieniamy tego bez zaznaczenia: ręczny kadr, ręczna korekta albo znak dodany wcześniej. */
const own = e => mine(e) && (M.mode === 'crop' ? !e.auto_crop : M.mode === 'match' ? !e.auto_look : true);
const scopes = () => {
  const s = M.from != null && S.series.find(g => g.includes(M.from));
  return [M.from != null && M.mode === 'sign' && ['one', 'To zdjęcie', [M.from]], s && s.length > 1 && ['series', 'Ta seria', s, 'Wszystkie zdjęcia z tej serii'], ['picked', 'Wybrane', null, 'Sam klikasz zdjęcia, które chcesz zmienić'], ['all', 'Cała sesja', S.series.flat(), 'Od razu wszystkie zdjęcia tej sesji, po jednej wersji każdego']].filter(Boolean);
};
/** Do ręcznego wyboru: każdy JPG sesji jako osobny kafelek, także kopie. Brakuje tylko odrzuconych. */
function everyUnit() {
  const end = new RegExp(MANY[M.mode].skip + '\\d*$', 'i');
  return (S.groups ?? S.series).flatMap(units).flat().filter(i => S.shots[i].jpg && markOf(i) !== 'drop' && !(M.mode === 'match' && i === M.pattern?.id))
    .map(id => ({ id, had: M.mode === 'sign' ? inFile(id) : end.test(S.shots[id].name) }));
}
/** Znak jest na stałe w pliku. Podmienić go można tylko przez powrót do oryginału. */
const baked = id => hasSign(id) && !S.edits[id]?.sign;
const chosenBefore = () => M.list.filter(({ id, had }) => ['keep', 'edit'].includes(markOf(id)) && !had && !own(S.edits[id])).map(x => x.id);

function openMany(mode, from = null) {
  if (from != null && !S.shots[from]?.jpg) return;
  const k = readKept('signs', {});
  M = { mode, from, pattern: mode === 'match' ? patternOf() : null, parts: { light: true, warm: true, contrast: true, style: true }, power: 1, kind: 'best', kinds: new Map(), ideas: new Map(), looks: new Map(), grounds: new Map(), tones: new Map(), old: false, seq: 0, on: new Set(), touched: new Map(), list: [], tiles: new Map(), seen: new Set(), going: 0, said: '',
    sign: { ...SIGN0, ...k.at }, day: k.day ?? null, night: k.night ?? null, slot: 'day', tone: '', held: false, signs: null, swap: true, redo: new Map(), asking: new Set(), pics: new Map(), loading: new Set(), tried: new Set(), text: null };
  // zdjęcie, które ma już znak, zaczyna od niego
  const has = mode === 'sign' && from != null && S.edits[from]?.sign;
  if (has) { const { name, ...at } = has; M.sign = { ...SIGN0, ...at }; M.tone = name === M.night ? 'night' : name === M.day ? 'day' : ''; }
  S.zoom = null;
  M.scope = from != null && mode === 'sign' ? 'one' : 'picked';
  $('many').hidden = false;
  put($('many'), manyFrame());
  M.watch = new IntersectionObserver(all => { for (const e of all) { const id = +e.target.dataset.id; e.isIntersecting ? M?.seen.add(id) : M?.seen.delete(id); } M && pump(); }, { root: $('manyGrid'), rootMargin: '200px' });
  $('many').focus();
  if (mode === 'sign') loadSigns();
  gather();
}
function closeMany() {
  M.watch.disconnect();
  M.stageWatch?.disconnect();
  for (const t of M.tiles.values()) if (t.src) URL.revokeObjectURL(t.src);
  for (const p of M.pics.values()) URL.revokeObjectURL(p.src);
  if (M.face) URL.revokeObjectURL(M.face);
  M = null;
  $('many').hidden = true;
  put($('many'), '');
  render();
}
const slide = (id, name, min, max, tip, more = '') => `<div class="slide"${tip ? ` title="${tip}"` : ''}><label for="${id}"><span>${name}${more}</span><b id="${id}Text"></b></label><input id="${id}" type="range" min="${min}" max="${max}" step="0.01"></div>`;
function manyFrame() {
  const sign = M.mode === 'sign';
  return `<aside class="panel"><div><h2 id="manyTitle">${MANY[M.mode].title}${sign ? about('sign') : ''}</h2></div>
    <div id="manyScope" class="seg" role="group" aria-label="Które zdjęcia"></div>
    <p id="manyScopes" class="dim"></p>
    ${sign ? '<div id="signSwap"></div>' : ''}<div id="manyLeft"></div>
    ${M.mode === 'match' ? `<div id="manyParts"><h3>Co ma być podobne</h3>${Object.entries(PARTS).map(([k, [t, tip]]) => `<label title="${tip}"><span>${t}</span><input type="checkbox" data-part2="${k}"></label>`).join('')}</div>${slide('manyPower', 'Siła dopasowania', 0, 1, 'W lewo zdjęcia zmieniają się mniej')}<p class="dim">Każde zdjęcie dostaje własną poprawkę, tak aby razem wyglądały podobnie.</p>` : ''}
    ${M.mode === 'crop' ? '<h3>Jaki kadr</h3><div id="manyKinds"></div><p class="dim">Zdjęcie, które nie ma takiego kadru, zostaje bez zmian.</p>' : ''}
    ${sign ? `${slide('signSize', 'Wielkość', .04, 1, 'Możesz też przeciągnąć róg znaku na zdjęciu')}${slide('signPower', 'Krycie', .1, 1, '', about('signPower'))}<h3>Pod znakiem${about('signBack')}</h3><div id="signBack" class="seg" role="group" aria-label="Pod znakiem">${Object.entries(BACKS).map(([k, [t, tip]]) => `<button data-back="${k}" title="${tip}">${t}</button>`).join('')}</div><h3>Miejsce${about('signSpots')}</h3><div id="signSpots" role="group" aria-label="Miejsce znaku">${['góra', 'środek', 'dół'].flatMap((v, y) => ['lewa', 'środek', 'prawa'].map((h, x) => `<button data-spot="${x} ${y}" aria-label="${v}, ${h}"></button>`)).join('')}</div><div id="signWrong"></div>` : ''}
    <div class="last"><p id="manySaid" role="status"></p><button id="manyClear" class="soft"></button>
      <div class="twin"><button id="manyCancel" class="soft" title="Zamknij bez zmian (Esc)">Anuluj</button><button id="manyGo" class="main"></button></div></div></aside>
    <section><div id="manyTop"><p id="manyHint" class="dim"></p>${sign ? '' : '<div id="manySee" class="seg" role="group" aria-label="Podgląd"><button data-old="1">Przed</button><button data-old="">Po</button></div>'}<div class="twin"><button class="soft" id="manyKept" title="Zdjęcia oznaczone „Zostaje” i „Do edycji”">Zaznacz zostawione</button><button class="soft" id="manyAll">Zaznacz wszystkie</button><button class="soft" id="manyNone">Odznacz</button></div><button id="manyReset" class="soft" title="Wróć do ustawień, z którymi otwiera się to okno">Wyzeruj</button></div>
    ${sign ? '<div id="signStage"><div id="signPhoto"><img id="signImg" alt="Zdjęcie ze znakiem wodnym" draggable="false"><div id="signBox" title="Przeciągnij, żeby przesunąć znak"><img alt="" draggable="false"><b></b></div></div></div>' : ''}
    <div id="manyGrid" class="${sign ? 'tape2' : ''}" tabindex="-1"></div></section>`;
}
/** Zdjęcia z wybranego zakresu i ich kafelki. */
function gather() {
  const s = scopes().find(s => s[0] === M.scope) ?? scopes().at(-1);
  M.scope = s[0];
  // „To zdjęcie” to dokładnie ta wersja, którą widać
  M.list = M.scope === 'one' ? [{ id: M.from, had: false }] : M.scope === 'picked' ? everyUnit() : pickUnits(s[2]);
  M.on = new Set(M.list.filter(({ id, had }) => M.touched.get(id) ?? (M.scope === 'one' || M.scope !== 'picked' && !had && !own(S.edits[id]))).map(x => x.id));
  // duże zdjęcie to jedno z tych, które dostaną znak
  if (M.mode === 'sign' && !M.on.has(M.cur)) M.cur = M.on.has(M.from) ? M.from : [...M.on][0] ?? M.list[0]?.id ?? null;
  const grid = $('manyGrid');
  M.watch.disconnect(); M.seen.clear();
  grid.replaceChildren(...M.list.map(({ id, had }) => {
    let t = M.tiles.get(id);
    if (!t) {
      const el = document.createElement('div');
      el.className = 'mt'; el.dataset.id = id;
      el.innerHTML = `<button class="pic" data-tile="${id}"><span class="shot"><img alt="" draggable="false" decoding="async"></span></button><button class="tick" data-tile="${id}" role="checkbox" aria-label="Zmień ${esc(S.shots[id].name)}">${icon('keep')}</button>${M.mode === 'crop' ? `<button class="other soft" data-next="${id}" title="Pokaż inny kadr tego zdjęcia">Inny kadr</button>` : ''}${M.mode === 'sign' ? `<button class="other soft" data-swap="${id}" title="Na tym zdjęciu użyj drugiego znaku">Drugi znak</button><span class="tag letter" role="img" aria-label="Ma już znak wodny" title="Ma już znak wodny">${icon('sign')}</span>` : ''}<p><b>${esc(S.shots[id].name)}</b><span class="dim"></span></p>`;
      t = { el, had, key: '', src: null };
      M.tiles.set(id, t);
    }
    t.had = had;
    return t.el;
  }));
  if (!M.list.length) grid.innerHTML = '<p class="dim none">W tym zakresie nie ma zdjęć JPG, które można zmienić.</p>';
  for (const x of M.list) M.watch.observe(M.tiles.get(x.id).el);
  if (M.mode === 'match') drawFace();
  drawMany();
  work();
}

/** To, co okno zrobi ze zdjęciem: `null` to jeszcze nie wiadomo, a `false` bez zmian. */
function wanted(id) {
  if (M.mode === 'match') { const l = M.looks.get(id); return l === undefined ? null : l && hasLook(l) ? l : false; }
  if (M.mode === 'crop') {
    const r = M.ideas.get(id); if (r === undefined) return null;
    if (!r) return false;
    const kind = M.kinds.get(id) ?? M.kind, i = r.list.find(i => i.kind === (kind === 'best' ? r.best : kind));
    return i && i.kind !== 'keep' ? i : false;
  }
  if (hasSign(id) && !M.swap) return false;
  const name = signFor(id), again = baked(id) ? M.redo.get(id) : true;
  if (again === null || name === '') return false;
  return again === undefined || name === null ? null : { name, ...M.sign };
}
/** Ustawienia, od których zaczyna się podmiana znaku: liczone od oryginału, więc starego znaku w nich nie ma. */
async function askRedo() {
  const at = M, left = [...M.on].filter(id => baked(id) && !M.redo.has(id) && !M.asking.has(id));
  for (const id of left) M.asking.add(id);
  // przepis wymaga przeczytania całego pliku, więc po kilka naraz
  for (let i = 0; i < left.length; i += 6) {
    await Promise.all(left.slice(i, i + 6).map(async id => {
      let r = null;
      // poprawka gotowego pliku nie pasuje do oryginału
      if (!S.edits[id]) try { r = await recipeOf(id); } catch (e) { report('podmiana znaku: ' + e); }
      if (M === at) at.redo.set(id, r?.size && !r.lacks ? r.edit : null);
    }));
    if (M !== at) return;
    drawMany();
  }
}
function editFor(id) {
  const w = wanted(id), e = S.edits[id] ?? (M.mode === 'sign' && baked(id) && M.redo.get(id)) ?? {};
  if (!w) return null;
  if (M.mode === 'match') return { ...e, light: w.light, color: w.color, ...fxFor(id, w.effects), auto_look: true };
  if (M.mode === 'crop') return { ...e, crop: w.crop, auto_crop: true };
  return { ...e, sign: w };
}
const words = id => {
  if (M.mode === 'sign') return signWords(id);
  const w = wanted(id), e = S.edits[id], t = M.tiles.get(id);
  if (w === null) return 'dobieram…';
  if (t.had && !M.on.has(id)) return { match: 'ma już korektę', crop: 'ma już kadr' }[M.mode];
  if (own(e) && !M.on.has(id)) return M.mode === 'crop' ? 'ma już Twój kadr' : 'ma już Twoją korektę';
  if (!w) return 'bez zmian';
  if (M.mode === 'match') return lookWords(w) || (w.color.style ? 'tylko styl' : anyFx(w.effects) ? 'tylko efekty' : 'drobna zmiana');
  return [IDEAS[w.kind][0], turned2(w.crop.angle)].filter(Boolean).join(', ');
};
/** Co jest na zdjęciu, a na zaznaczonym: co na nim będzie. */
function signWords(id) {
  const has = hasSign(id);
  if (!M.on.has(id)) return has ? 'Ma już znak' : M.tiles.get(id).had ? 'Ma kopię ze znakiem' : 'Bez znaku';
  if (has && !M.swap) return 'Zostanie stary znak';
  if (baked(id) && M.redo.get(id) === null) return 'Nie da się podmienić';
  const w = wanted(id);
  if (w === null) return 'Dobieram…';
  if (!w) return 'Wybierz znak';
  return has ? 'Będzie podmieniony' : M.day && M.night ? toneFor(id) === 'day' ? 'Będzie znak dzienny' : 'Będzie znak nocny' : 'Będzie znak';
}
/** Dlaczego pokazane zdjęcie nie dostanie nowego znaku. */
const stuck = id => S.edits[id] ? 'Ten plik ma już znak na stałe i czeka na nim poprawka. Najpierw ją zapisz albo cofnij.' : 'Tego znaku nie da się podmienić, bo nie ma już oryginału bez znaku. Zdjęcie zostanie bez zmian.';
const PICK = 'Kliknij zdjęcia, które chcesz zmienić, albo wybierz „Cała sesja”.';
const turned2 = a => Math.abs(a) >= .05 ? `obrót ${signed(a)}` : '';

function drawMany() {
  if (!M) return;
  const list = M.list.map(x => x.id), on = list.filter(i => M.on.has(i)), wait = on.filter(i => wanted(i) === null).length, todo = on.filter(i => wanted(i)), back = on.filter(i => mine(S.edits[i]));
  put($('manyScope'), scopes().map(([k, t, , tip]) => `<button data-scope="${k}" title="${tip ?? t}">${t}</button>`).join(''));
  // jedna możliwość to żaden wybór
  $('manyScope').hidden = $('manyScope').children.length < 2;
  for (const b of $('manyScope').children) b.setAttribute('aria-pressed', b.dataset.scope === M.scope);
  const choose = M.mode === 'match' && !M.pattern;
  $('manyScopes').hidden = M.scope === 'one' || choose;
  put($('manyScopes'), `<b>Wybrane:</b> klikasz zdjęcia po jednym, na początku żadne nie jest zaznaczone.<br><b>Cała sesja:</b> od razu wszystkie zdjęcia oprócz tych, które mają już ${{ match: 'korektę', crop: 'kadr', sign: 'znak' }[M.mode]}.`);
  $('many').classList.toggle('choose', choose);
  $('manyGo').textContent = wait && !choose ? `Dobieram: ${on.length - wait} z ${on.length}` : `Zastosuj do ${pl(todo.length, 'zdjęcia', 'zdjęć', 'zdjęć')}`;
  $('manyGo').disabled = choose || !!wait || !todo.length || M.wait;
  $('manyClear').hidden = !back.length;
  $('manyClear').textContent = `${{ match: 'Cofnij korektę', crop: 'Usuń kadr', sign: 'Zdejmij znak' }[M.mode]} z zaznaczonych (${back.length})`;
  $('manyClear').disabled = M.wait;
  // odrzuconych nie ma na liście, więc mówimy, skąd ich brak
  const lost = M.scope === 'picked' ? S.shots.filter(x => x.jpg && markOf(x.id) === 'drop').length : 0, kept = M.scope === 'picked' && !choose ? chosenBefore() : [];
  $('manyKept').hidden = !kept.length || kept.every(i => M.on.has(i)); $('manyKept').textContent = `Zaznacz zostawione (${kept.length})`;
  $('manySaid').textContent = M.said || (choose ? '' : 'Zapisze się w ustawieniach zdjęć. Pliki na dysku się nie zmienią.');
  $('manyHint').textContent = choose ? 'Kliknij zdjęcie, do którego mają pasować pozostałe.' : M.mode === 'sign' ? M.cur != null && M.on.has(M.cur) && M.swap && baked(M.cur) && M.redo.get(M.cur) === null ? stuck(M.cur) : M.scope === 'one' ? 'Przeciągnij znak w dowolne miejsce. Róg zmienia wielkość.' : !on.length && M.scope === 'picked' ? PICK + (lost ? ` Odrzuconych nie widać (${lost}).` : '') : `Zaznaczone: ${on.length} z ${list.length}. Znak pojawi się tylko na nich.` : !on.length && M.scope === 'picked' ? PICK + (lost ? ` Odrzuconych nie widać (${lost}).` : '') : `Zaznaczone zdjęcia: ${on.length} z ${list.length}.${M.scope === 'picked' ? '' : ' Odznacz te, których nie chcesz zmieniać.'}`;
  if (M.mode === 'match') {
    for (const c of document.querySelectorAll('[data-part2]')) c.checked = M.parts[c.dataset.part2];
    $('manyPower').value = M.power; $('manyPowerText').textContent = Math.round(M.power * 100) + '%';
  }
  if (M.mode === 'crop') {
    put($('manyKinds'), Object.entries(FRAMES).map(([k, t]) => `<button class="h" data-kind="${k}">${t}</button>`).join(''));
    for (const b of $('manyKinds').children) b.setAttribute('aria-pressed', b.dataset.kind === M.kind);
  }
  if (M.mode === 'sign') drawSign();
  else for (const b of $('manySee').children) b.setAttribute('aria-pressed', !!b.dataset.old === M.old);
  for (const id of list) drawTile(id);
  pump();
}
/** Kadr na miniaturze: to samo zdjęcie obrócone i przycięte stylem. */
function cropStyle(img, id, c) {
  const W = fullAspect(id), pc = v => (v * 100).toFixed(2) + '%', q = c.w * W / c.h;
  img.parentNode.style.setProperty('--q', q.toFixed(4));
  Object.assign(img.style, { width: pc(1 / c.w), height: pc(1 / c.h), left: pc(.5 - c.x / c.w), top: pc(.5 - c.y / c.h), transform: `translate(-50%,-50%) rotate(${c.angle}deg)` });
}
const WHOLE = { angle: 0, x: 0, y: 0, w: 1, h: 1 };
function drawTile(id) {
  const t = M.tiles.get(id), on = M.on.has(id), img = t.el.querySelector('img');
  t.el.classList.toggle('off', !on && !(M.mode === 'match' && !M.pattern));
  t.el.classList.toggle('sel', M.mode === 'sign' && id === M.cur);
  t.el.classList.toggle('signed', M.mode === 'sign' && hasSign(id));
  t.el.querySelector('.tick').setAttribute('aria-checked', on);
  const said = t.el.querySelector('p span'), text = M.mode === 'match' && !M.pattern ? '' : words(id);
  if (said.textContent !== text) said.textContent = text;
  if (M.mode === 'crop') {
    const w = wanted(id);
    cropStyle(img, id, M.old || !on ? S.edits[id]?.crop ?? WHOLE : w ? w.crop : S.edits[id]?.crop ?? WHOLE);
  }
  if (M.mode === 'sign') {
    let m = t.el.querySelector('.mark');
    const w = on && wanted(id), pic = w && face(w.name);
    t.el.querySelector('.other').hidden = !(M.day && M.night);
    if (!pic) return m?.remove();
    if (!m) { m = new Image(); m.className = 'mark'; m.alt = ''; t.el.querySelector('.shot').append(m); }
    if (m.src !== pic.src) m.src = pic.src;
    boxStyle(m, id, pic);
  }
}
/** Miejsce znaku na zdjęciu, w częściach jego boków. Tak samo liczy je silnik (`Sign::place`). */
function signPlace(id, pic, s = M.sign) {
  const w = photoAspect(id), h = 1, k = Math.min(s.size * Math.sqrt(w * h) / pic.w, w / pic.w, h / pic.h), mw = pic.w * k, mh = pic.h * k;
  return { x: s.x * (w - mw) / w, y: s.y * (h - mh) / h, w: mw / w, h: mh / h };
}
function boxStyle(el, id, pic) {
  const b = signPlace(id, pic), pc = v => (v * 100).toFixed(3) + '%';
  Object.assign(el.style, { left: pc(b.x), top: pc(b.y), width: pc(b.w), height: pc(b.h), opacity: M.sign.power });
}

/** Zdjęcie, na którym stawia się znak. Gdy stary jest w pliku, bierzemy obraz z oryginału. */
const clean = (id, kind) => baked(id) && M.swap && M.redo.get(id) ? 'r' + kind : kind;
/** Obrazy kafelków: tylko te na ekranie i najwyżej cztery naraz. */
function pump() {
  for (const { id } of M.list) {
    if (!M.seen.has(id)) continue;
    // odznaczone zdjęcie pokazuje znak, który już ma
    const kind = M.mode === 'crop' ? 'tthumb' : M.mode === 'sign' && M.on.has(id) && wanted(id) !== false ? clean(id, 'mthumb') : 'thumb';
    const t = M.tiles.get(id), img = t.el.querySelector('img'), look = M.mode === 'match' && M.pattern && !M.old && M.on.has(id) && editFor(id);
    if (M.mode !== 'crop') img.parentNode.style.setProperty('--q', (kind.endsWith('mthumb') ? photoAspect(id) : aspect(id)).toFixed(4));
    if (!look) {
      const src = url(M.mode === 'match' && M.old ? 'othumb' : kind, id);
      t.key = '';
      if (img.getAttribute('src') !== src) img.src = src;
      continue;
    }
    const want = JSON.stringify(look);
    if (t.key === want || t.wait === want || M.going >= 4) continue;
    t.wait = want; M.going++;
    const at = M;
    invoke('edit_view', { turn: S.turn, id, edit: look }).then(async b => {
      const src = URL.createObjectURL(new Blob([b], { type: 'image/jpeg' })), i = new Image();
      i.src = src; await i.decode().catch(() => {});
      if (M !== at || t.wait !== want || !M.on.has(id) || M.old) return URL.revokeObjectURL(src);
      if (t.src) URL.revokeObjectURL(t.src);
      t.src = src; t.key = want; img.src = src;
    }).catch(e => { report('podgląd dopasowania: ' + e); t.key = want; if (M === at && !img.src) img.src = url('thumb', id); })
      .finally(() => { if (M !== at) return; M.going--; if (t.wait === want) t.wait = null; pump(); });
  }
}
/** Liczy w tle to, czego brakuje, najpierw dla zdjęć z ekranu. Nowe ustawienie zaczyna od początku. */
async function work() {
  const at = M, seq = ++M.seq, turn = S.turn, live = () => M === at && seq === at.seq && turn === S.turn;
  const store = { match: M.looks, crop: M.ideas, sign: M.grounds }[M.mode];
  if (M.mode === 'match' && !M.pattern || M.mode === 'sign' && !(M.day && M.night)) return drawMany();
  const size = { match: 24, crop: 4, sign: 24 }[M.mode];
  for (;;) {
    await 0;
    if (!live()) return;
    const left = M.list.map(x => x.id).filter(i => store.get(i) === undefined).sort((a, b) => M.seen.has(b) - M.seen.has(a) || M.on.has(b) - M.on.has(a)).slice(0, size);
    if (!left.length) return;
    try {
      const got = M.mode === 'match' ? await invoke('match_plan', { turn, id: M.pattern.id, look: { light: M.pattern.light, color: M.pattern.color, effects: M.pattern.effects ?? { seed: 0 } }, ids: left, parts: { ...M.parts }, power: M.power, work: M.pattern.origin ? [M.pattern.id] : [] })
        : M.mode === 'sign' ? await invoke('sign_ground', { turn, ids: left, work: left.filter(baked) })
        : await Promise.all(left.map(id => invoke('crop_ideas', { turn, id, pattern: S.pattern }).catch(e => { report('propozycje kadru: ' + e); return null; })));
      if (!live()) return;
      left.forEach((id, i) => store.set(id, got[i] ?? null));
    } catch (e) {
      if (!live()) return;
      report(MANY[M.mode].title + ': ' + e);
      M.said = 'Nie udało się dobrać ustawień. ' + e;
      for (const id of left) store.set(id, null);
    }
    drawMany();
  }
}
/** Inne ustawienia dopasowania: stare wyniki zostają na ekranie, dopóki nie przyjdą nowe. */
function replan() { clearTimeout(M.later); const at = M; M.later = setTimeout(() => { if (M !== at) return; M.looks.clear(); drawMany(); work(); }, 120); }

async function applyMany() {
  const ids = M.list.map(x => x.id).filter(i => M.on.has(i) && wanted(i)), changes = ids.map(id => [id, editFor(id)]), n = ids.length, { mode, scope } = M;
  if (!n || M.wait) return;
  M.wait = true; drawMany();
  try {
    if (mode === 'sign') keepSigns();
    const old = mode === 'sign' ? ids.filter(hasSign).length : 0;
    await applyEdits(changes, `${{ match: 'Dopasowano do wzoru', crop: 'Skadrowano', sign: 'Dodano znak wodny' }[mode]}: ${pl(n, 'zdjęcie', 'zdjęcia', 'zdjęć')}${old ? `, w tym podmieniono: ${old}` : ''}. To ustawienia zdjęć, pliki na dysku są bez zmian.`);
    if (scope !== 'one') S.view = 'fix';
    closeMany();
  } catch (e) { report('poprawki wielu zdjęć: ' + e); if (M) { M.wait = false; M.said = String(e); drawMany(); } }
}
async function clearMany() {
  const ids = M.list.map(x => x.id).filter(i => M.on.has(i) && mine(S.edits[i])), none = { match: { light: { ...FLAT }, color: { ...DULL }, effects: undefined, auto_look: false }, crop: { crop: null, auto_crop: false }, sign: { sign: null } }[M.mode];
  M.wait = true; drawMany();
  try {
    await applyEdits(ids.map(id => [id, { ...S.edits[id], ...none }]), `${{ match: 'Cofnięto korektę', crop: 'Usunięto kadr', sign: 'Zdjęto znak wodny' }[M.mode]}: ${pl(ids.length, 'zdjęcie', 'zdjęcia', 'zdjęć')}.`);
    // miniatury i jasność tła mogły się zmienić
    for (const id of ids) { M.tiles.get(id).key = ''; M.grounds.delete(id); }
    M.said = S.note;
  } catch (e) { M.said = String(e); }
  M.wait = false;
  drawMany(); work();
}
/** Ustawienia, z którymi otwiera się okno. */
function resetMany() {
  M.touched.clear(); M.said = '';
  if (M.mode === 'match') Object.assign(M, { parts: { light: true, warm: true, contrast: true, style: true }, power: 1, old: false });
  if (M.mode === 'crop') { M.kind = 'best'; M.kinds.clear(); M.old = false; }
  if (M.mode === 'sign') { M.swap = true; M.sign = { ...SIGN0 }; M.tones.clear(); M.tone = ''; M.held = false; }
  if (M.mode === 'match') M.looks.clear();
  gather();
}

/* Wzór w lewej kolumnie */
async function drawFace() {
  const p = M.pattern, at = M;
  put($('manyLeft'), p ? `<div id="manyFace"><img alt="Wzór" draggable="false"></div><p><b>Wzór: ${esc(p.name)}</b><br><span class="dim">${esc(hasLook(p) ? fixWords({ light: p.light, color: p.color, effects: p.effects }) : 'Bez korekty, tak jak na dysku')}</span></p><div class="twin"><button id="faceFix" class="soft" title="Otwórz wzór w Korekcie">Popraw wzór</button><button id="faceDrop" class="soft" title="Potem wskażesz inne zdjęcie">Usuń wzór</button></div>` : '<div class="why"><h3>Najpierw wskaż wzór</h3><p class="dim">To zdjęcie, które ma już taki wygląd, jaki lubisz: jasność, barwę i styl.</p></div>');
  if (!p) return;
  try {
    const b = await invoke('edit_view', { turn: S.turn, id: p.id, edit: { ...(p.origin && { origin: true }), crop: (S.edits[p.id] ?? (p.origin ? (await recipeOf(p.id))?.edit : undefined))?.crop ?? null, light: p.light, color: p.color, ...fxFor(p.id, p.effects) } });
    if (M !== at || M.pattern !== p) return;
    if (M.face) URL.revokeObjectURL(M.face);
    M.face = URL.createObjectURL(new Blob([b], { type: 'image/jpeg' }));
    $('manyFace').firstElementChild.src = M.face;
  } catch (e) { report('podgląd wzoru: ' + e); if (M === at && $('manyFace')) $('manyFace').firstElementChild.src = url('thumb', p.id); }
}
function choosePattern(id) {
  const e = S.edits[id];
  setPattern(id, hasLook(e) ? { light: e.light, color: e.color, effects: e.effects, origin: e.origin } : null);
  M.pattern = patternOf(); M.looks.clear(); M.said = '';
  gather();
}

/* Znak wodny */
/** Obraz znaku razem z cieniem, obrysem albo tłem. Zanim się wczyta, sam znak. */
const face = name => name ? M.pics.get(M.sign.back === 'none' ? name : name + '|' + M.sign.back) ?? M.pics.get(name) : undefined;
async function readSign(at, name, back) {
  const key = back === 'none' ? name : name + '|' + back;
  if (at.pics.has(key) || at.loading.has(key)) return;
  at.loading.add(key);
  try {
    const src = URL.createObjectURL(new Blob([await invoke('sign_file', { name, back })], { type: 'image/png' })), i = new Image();
    i.src = src; await i.decode();
    if (M === at) at.pics.set(key, { src, w: i.naturalWidth, h: i.naturalHeight }); else URL.revokeObjectURL(src);
  } catch (e) { report('znak: ' + e); } finally { at.loading.delete(key); }
}
/** Znak zostaje tej samej wielkości, a cień albo tło wystaje poza niego. */
async function setBack(back) {
  const at = M, names = [M.day, M.night].filter(Boolean), was = face(names[0])?.w;
  M.wait = true;
  await Promise.all(names.map(n => readSign(at, n, back)));
  if (M !== at) return;
  M.wait = false; M.sign.back = back;
  const now = face(names[0])?.w;
  if (was && now) M.sign.size = Math.max(.04, Math.min(1, M.sign.size * now / was));
  drawMany(); work();
}
/** Ten sam wybór dla wszystkich zaznaczonych. Pojedyncze zdjęcia można potem zmienić na kafelku. */
function setTone(tone) { M.tones.clear(); M.tone = tone; M.held = false; if (tone) M.slot = tone; drawMany(); work(); }
function keepSigns() { writeKept('signs', { day: M.day, night: M.night, at: M.sign }); }
/** Znak dla zdjęcia: nazwa, '' gdy żaden nie jest wybrany, albo null, gdy nie znamy jeszcze jasności tła. */
function signFor(id) { const t = toneFor(id); return t && M[t]; }
/** Które z dwóch miejsc: „day”, „night”, '' albo null, jak wyżej. */
function toneFor(id) {
  const { day, night } = M;
  if (!day || !night) return day ? 'day' : night ? 'night' : '';
  const tone = M.tones.get(id) || M.tone; if (tone) return tone;
  const g = M.grounds.get(id); if (g === undefined) return null;
  if (!g) return 'night';
  const pic = face(day) ?? face(night); if (!pic) return null;
  const n = Math.sqrt(g.length), b = signPlace(id, pic), cells = (from, size) => [Math.min(n - 1, Math.floor(from * n)), Math.max(Math.floor(from * n) + 1, Math.min(n, Math.ceil((from + size) * n)))];
  const [x0, x1] = cells(b.x, b.w), [y0, y1] = cells(b.y, b.h);
  let sum = 0;
  for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) sum += g[y * n + x];
  return sum / ((x1 - x0) * (y1 - y0)) / 255 > BRIGHT ? 'day' : 'night';
}
async function loadSigns() {
  const at = M;
  try {
    const names = await invoke('sign_list');
    await Promise.all([...names.map(n => readSign(at, n, 'none')), ...(at.sign.back === 'none' ? [] : names.filter(n => n === at.day || n === at.night).map(n => readSign(at, n, at.sign.back)))]);
    if (M !== at) return;
    M.signs = names;
    for (const k of ['day', 'night']) if (M[k] && !M.pics.has(M[k])) M[k] = null;
  } catch (e) { if (M !== at) return; M.signs = []; M.said = String(e); }
  drawMany(); work();
}
function drawSign() {
  const id = M.cur, pic = n => n && M.pics.get(n), used = id != null && signFor(id);
  // zaznaczone jest to miejsce, którego znak widać, więc wybór z listy od razu zmienia zdjęcie
  if (M.day && M.night && !M.held && used) M.slot = toneFor(id);
  if (!M.signs) put($('manyLeft'), '<p class="dim">Wczytuję znaki…</p>');
  else put($('manyLeft'), `<div id="signSlots">${[['day', 'Dzienny, na jasne tło'], ['night', 'Nocny, na ciemne tło']].map(([k, t]) => `<div><button data-slot="${k}" class="${k}" aria-pressed="${M.slot === k}" title="${M[k] ? 'Użyj tego znaku. Inny wybierzesz potem z listy.' : 'Kliknij, a potem wybierz znak z listy albo wczytaj logo.'}">${pic(M[k]) ? `<img alt="${esc(M[k])}" src="${pic(M[k]).src}">` : icon('plus')}</button><span>${t}</span>${M[k] ? `<button class="x" data-empty="${k}" aria-label="Usuń z tego miejsca" title="Usuń z tego miejsca">${icon('drop')}</button>` : ''}</div>`).join('')}</div>
    ${M.day && M.night ? `<div id="signTone" class="seg" role="group" aria-label="Który znak">${[['', 'Auto', 'Program wybiera według jasności tła'], ['day', 'Dzienny', 'Ten znak na wszystkich zaznaczonych zdjęciach'], ['night', 'Nocny', 'Ten znak na wszystkich zaznaczonych zdjęciach']].map(([k, t, tip]) => `<button data-tone2="${k}" title="${tip}">${t}</button>`).join('')}</div>` : ''}
    <p class="dim">${M.day && M.night ? M.tone ? `${M.tone === 'day' ? 'Dzienny' : 'Nocny'} znak trafi na ${M.scope === 'one' ? 'to zdjęcie' : 'wszystkie zaznaczone zdjęcia'}.` : 'Program wybiera znak według jasności miejsca pod nim.' : M.day || M.night ? 'Ten znak trafi na wszystkie zdjęcia. Drugi możesz dodać na zdjęcia o innym tle.' : 'Wybierz znak z listy, wczytaj logo albo wpisz podpis.'} ${about('signTwo')}</p>
    ${M.signs.length ? `<div id="signList">${M.signs.filter(n => M.pics.has(n)).map(n => `<span><button data-sign="${esc(n)}" title="${esc(n)}"><img alt="${esc(n)}" src="${M.pics.get(n).src}"></button><button class="x" data-unsign="${esc(n)}" aria-label="Usuń znak ${esc(n)}" title="Usuń ten znak z programu">${icon('drop')}</button></span>`).join('')}</div>` : ''}
    <div class="twin"><button id="signLoad" class="soft" title="Najlepiej PNG albo SVG z przezroczystym tłem">Wczytaj logo</button><button id="signText" class="soft" aria-expanded="${!!M.text}">Wpisz podpis</button></div>
    ${M.gone ? `<div class="twin"><span class="dim">Znak jest w Koszu</span><button id="signUndo" class="soft">Cofnij</button></div>` : ''}
    <form id="signForm"${M.text ? '' : ' hidden'}><input id="signWords" type="text" maxlength="60" spellcheck="false" placeholder="Np. © Jan Kowalski" aria-label="Treść podpisu"><div class="seg" role="group" aria-label="Krój pisma">${Object.entries(FACES).map(([k, [t, f]]) => `<button type="button" data-face="${k}" style="font:${f} 14px ${FACES[k][2]}">${t}</button>`).join('')}</div><button class="soft">Dodaj podpis</button></form>`);
  for (const b of document.querySelectorAll('[data-sign]')) b.setAttribute('aria-pressed', b.dataset.sign === M[M.slot]);
  for (const b of document.querySelectorAll('[data-face]')) b.setAttribute('aria-pressed', b.dataset.face === M.text?.face);
  $('signSize').value = M.sign.size; $('signSizeText').textContent = Math.round(M.sign.size * 100) + '%';
  $('signPower').value = M.sign.power; $('signPowerText').textContent = Math.round(M.sign.power * 100) + '%';
  for (const b of $('signSpots').children) { const [x, y] = b.dataset.spot.split(' ').map(v => [.03, .5, .97][v]); b.setAttribute('aria-pressed', Math.abs(M.sign.x - x) < .015 && Math.abs(M.sign.y - y) < .015); }
  for (const b of document.querySelectorAll('[data-tone2]')) b.setAttribute('aria-pressed', M.tone === b.dataset.tone2);
  for (const b of $('signBack').children) b.setAttribute('aria-pressed', M.sign.back === b.dataset.back);
  // nowo wybrany znak dostaje ten sam cień albo tło; raz nieudane nie jest powtarzane
  for (const n of M.sign.back === 'none' || !M.signs ? [] : [M.day, M.night]) {
    const at = M, k = n + '|' + M.sign.back; if (!n || M.pics.has(k) || M.tried.has(k)) continue;
    M.tried.add(k);
    readSign(at, n, M.sign.back).then(() => { if (M === at && at.pics.has(k)) drawMany(); });
  }
  drawSwap();
  askRedo();
  $('manyAll').parentNode.hidden = M.scope === 'one';
  $('manyGrid').hidden = M.scope === 'one';
  $('signStage').hidden = id == null;
  if (id == null) return;
  const src = url(M.on.has(id) ? clean(id, 'mview') : 'mview', id);
  if ($('signImg').getAttribute('src') !== src) $('signImg').src = src;
  if (!M.stageWatch) { M.stageWatch = new ResizeObserver(() => M && fitSign()); M.stageWatch.observe($('signStage')); }
  fitSign();
  const p = face(used || M.day || M.night), box = $('signBox');
  // znak widać tylko na zdjęciu, które go dostanie
  box.hidden = !p || !M.on.has(id) || wanted(id) === false;
  if (!box.hidden) { const i = box.firstElementChild; if (i.src !== p.src) i.src = p.src; boxStyle(box, id, p); box.style.opacity = ''; i.style.opacity = M.sign.power; }
}
/** Podmiana starego znaku i ręczna poprawka tego, co program myśli o zdjęciu. */
function drawSwap() {
  const n = [...M.on].filter(hasSign).length, id = M.cur;
  put($('signSwap'), n ? `<h3>${M.on.size === 1 ? 'To zdjęcie ma już znak' : `Mają już znak: ${n}`}${about('signSwap')}</h3><div class="seg" role="group" aria-label="Stary znak"><button data-swap2="1" title="Nowy znak zajmie miejsce starego">Podmień</button><button data-swap2="" title="Zostanie znak, który już jest">Pomiń</button></div><p class="dim">${M.swap ? 'Stary znak zniknie, a nowy wejdzie w jego miejsce. Nigdy nie będą dwa.' : 'Na tych zdjęciach zostanie stary znak.'}</p>` : '');
  for (const b of document.querySelectorAll('[data-swap2]')) b.setAttribute('aria-pressed', !!b.dataset.swap2 === M.swap);
  // znak, który czeka w poprawkach, dodał program, więc tu nie ma pomyłki
  put($('signWrong'), id == null || S.edits[id]?.sign ? '' : `<h3>Program się pomylił?${about('signWrong')}</h3><div class="seg" role="group" aria-label="Czy ${esc(S.shots[id].name)} ma znak"><button data-has="1">Ma znak</button><button data-has="">Nie ma znaku</button></div><p class="dim">${esc(S.shots[id].name)}. Przydaje się przy zdjęciach podpisanych w innym programie. Program to zapamięta.</p>`);
  for (const b of document.querySelectorAll('[data-has]')) b.setAttribute('aria-pressed', !!b.dataset.has === hasSign(id));
}
function sayHas(yes) {
  saySign(S.shots[M.cur], yes);
  M.redo.delete(M.cur); M.asking.delete(M.cur); M.grounds.delete(M.cur);
  const { cur } = M;
  gather();
  if (M.tiles.has(cur) && M.list.some(x => x.id === cur)) M.cur = cur;
  drawMany();
}
/** Pole zdjęcia ma dokładnie jego kształt, więc położenie znaku liczy się od jego brzegów. */
function fitSign() {
  if (M.cur == null) return;
  const st = $('signStage'), q = photoAspect(M.cur), h = Math.min(st.clientHeight, st.clientWidth / q);
  Object.assign($('signPhoto').style, { width: h * q + 'px', height: h + 'px' });
}
/** Kroje, które ma każdy Windows, i krój programu. */
const FACES = { plain: ['Prosty', '700', 'Manrope,sans-serif'], serif: ['Elegancki', '400', 'Georgia,serif'], script: ['Odręczny', '400', '"Segoe Script",cursive'] };
/** Największy bok zapisanego znaku. Więcej niż trzeba nawet na szerokość zdjęcia z aparatu. */
const SIDE = 2400;
const bytesOf = async c => [...new Uint8Array(await (await new Promise((r, no) => c.toBlob(b => b ? r(b) : no(new Error('Nie udało się przygotować znaku.')), 'image/png'))).arrayBuffer())];
/** Rysunek przycięty do tego, co widać: puste brzegi psułyby ustawianie znaku w rogu. */
function trim(c) {
  const g = c.getContext('2d'), { data } = g.getImageData(0, 0, c.width, c.height);
  let x0 = c.width, y0 = c.height, x1 = -1, y1 = -1;
  for (let y = 0; y < c.height; y++) for (let x = 0; x < c.width; x++) if (data[(y * c.width + x) * 4 + 3] > 4) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = y; }
  if (x1 < 0) throw new Error('Ten znak jest całkiem przezroczysty.');
  const out = document.createElement('canvas');
  out.width = x1 - x0 + 1; out.height = y1 - y0 + 1;
  out.getContext('2d').drawImage(c, -x0, -y0);
  return out;
}
async function addLogo(file) {
  const at = M, src = URL.createObjectURL(file), i = new Image();
  try {
    i.src = src;
    await i.decode().catch(() => { throw new Error('Tego pliku nie da się otworzyć jako obrazu.'); });
    // rysunek wektorowy może nie podawać rozmiaru i da się go powiększyć bez straty
    const w = i.naturalWidth || 1000, h = i.naturalHeight || 1000, svg = file.type === 'image/svg+xml', k = svg ? 1600 / Math.max(w, h) : Math.min(1, SIDE / Math.max(w, h)), c = document.createElement('canvas');
    c.width = Math.max(1, Math.round(w * k)); c.height = Math.max(1, Math.round(h * k));
    c.getContext('2d').drawImage(i, 0, 0, c.width, c.height);
    const name = await invoke('sign_add', { name: file.name.replace(/\.[^.]*$/, ''), data: await bytesOf(trim(c)) });
    if (M !== at) return;
    M[M.slot] = name; M.said = '';
    // następny znak trafi w drugie, puste miejsce
    const other = M.slot === 'day' ? 'night' : 'day'; if (!M[other]) { M.slot = other; M.held = true; }
    keepSigns();
  } catch (e) { report('logo: ' + e); if (M === at) M.said = String(e.message ?? e); } finally { URL.revokeObjectURL(src); }
  if (M === at) loadSigns();
}
/** Podpis powstaje od razu w dwóch kolorach: ciemny na jasne zdjęcia i jasny na ciemne. */
async function addText(text) {
  const at = M, [, weight, face] = FACES[M.text.face], size = 160, font = `${weight} ${size}px ${face}`;
  text = text.trim();
  if (!text) return;
  M.wait = true;
  try {
    await document.fonts.load(font, text).catch(() => {});
    const make = async (color, name) => {
      const c = document.createElement('canvas'), g = c.getContext('2d');
      g.font = font;
      c.width = Math.min(8000, Math.ceil(g.measureText(text).width) + size * 2); c.height = size * 3;
      Object.assign(g, { font, fillStyle: color, textBaseline: 'middle' });
      g.fillText(text, size, size * 1.5, c.width - size * 2);
      return invoke('sign_add', { name, data: await bytesOf(trim(c)) });
    };
    const base = text.replace(/[/\\:*?"<>|]/g, ' ').replace(/^[. ]+/, '').slice(0, 60) || 'Podpis';
    const day = await make('#15161a', base + ', ciemny'), night = await make('#ffffff', base + ', jasny');
    if (M !== at) return;
    Object.assign(M, { day, night, text: null, said: '' });
    keepSigns();
  } catch (e) { report('podpis: ' + e); if (M === at) M.said = String(e.message ?? e); }
  if (M !== at) return;
  M.wait = false;
  loadSigns();
}
async function dropSign(name) {
  const at = M;
  M.wait = true;
  try {
    await invoke('sign_remove', { name });
    if (M !== at) return;
    M.gone = { name, slots: ['day', 'night'].filter(k => M[k] === name) };
    for (const k of M.gone.slots) M[k] = null;
    for (const [k, p] of [...M.pics]) if (k === name || k.startsWith(name + '|')) { M.pics.delete(k); M.tried.delete(k); URL.revokeObjectURL(p.src); }
    keepSigns();
  } catch (e) { if (M === at) M.said = String(e); }
  if (M === at) { M.wait = false; loadSigns(); }
}
async function undoSign() {
  const at = M, { name, slots } = M.gone;
  M.wait = true;
  try {
    const back = await invoke('sign_undo', { name });
    if (M !== at) return;
    M.gone = null;
    await loadSigns();
    if (M !== at) return;
    for (const k of slots) if (!M[k]) M[k] = back;
    keepSigns();
  } catch (e) { if (M === at) M.said = String(e); }
  if (M === at) { M.wait = false; drawMany(); work(); }
}
/** Przesuwanie znaku i zmiana wielkości za róg. Środek zmiany wielkości to lewy górny róg znaku. */
function dragSign(e) {
  if (e.button || !M || M.wait || !e.target.closest('#signBox')) return;
  e.preventDefault();
  const box = $('signBox'), room = $('signPhoto').getBoundingClientRect(), pic = face(signFor(M.cur) || M.day || M.night), at = M;
  if (!pic) return;
  const grip = e.target.tagName === 'B', p0 = signPlace(M.cur, pic), s0 = { ...M.sign }, x0 = e.clientX, y0 = e.clientY, hold = v => Math.max(0, Math.min(1, v)), part = (from, size) => size > .999 ? .5 : hold(from / (1 - size));
  box.setPointerCapture(e.pointerId);
  const move = e => {
    if (M !== at) return;
    const dx = (e.clientX - x0) / room.width, dy = (e.clientY - y0) / room.height;
    if (grip) {
      // znak rośnie od lewego górnego rogu, więc róg zostaje pod kursorem, dopóki jest miejsce
      const k = Math.max(p0.w + dx, .01) / p0.w, most = Math.min((1 - p0.x) / p0.w, (1 - p0.y) / p0.h);
      M.sign.size = Math.max(.04, Math.min(1, s0.size * Math.min(k, most)));
      const p = signPlace(M.cur, pic);
      M.sign.x = part(p0.x, p.w); M.sign.y = part(p0.y, p.h);
    } else { M.sign.x = part(p0.x + dx, p0.w); M.sign.y = part(p0.y + dy, p0.h); }
    M.slow ??= requestAnimationFrame(() => { if (M !== at) return; M.slow = null; drawMany(); });
  };
  const stop = () => { box.removeEventListener('pointermove', move); box.removeEventListener('pointerup', stop); box.removeEventListener('pointercancel', stop); };
  box.addEventListener('pointermove', move); box.addEventListener('pointerup', stop); box.addEventListener('pointercancel', stop);
}

$('many').addEventListener('pointerdown', dragSign);
$('many').addEventListener('submit', e => { e.preventDefault(); if (M && !M.wait) addText($('signWords').value); });
$('many').addEventListener('input', e => {
  if (!M || M.wait) return;
  const { id } = e.target;
  if (e.target.dataset.part2) { M.parts[e.target.dataset.part2] = e.target.checked; replan(); }
  else if (id === 'manyPower') { M.power = +e.target.value; $('manyPowerText').textContent = Math.round(M.power * 100) + '%'; replan(); }
  else if (id === 'signSize') { M.sign.size = +e.target.value; drawMany(); }
  else if (id === 'signPower') { M.sign.power = +e.target.value; drawMany(); }
});
$('many').addEventListener('click', e => {
  e.stopPropagation(); // zdarzenia głównego okna nie dotyczą tej strony
  const b = e.target.closest('button'); if (!b || !M || M.wait) return;
  if (e.detail) b.blur();
  const d = b.dataset;
  if (d.scope) { M.scope = d.scope; M.touched.clear(); gather(); }
  else if (d.tile) {
    const id = +d.tile;
    if (M.mode === 'match' && !M.pattern) return choosePattern(id);
    // na pasku klik najpierw pokazuje zdjęcie; przy ręcznym wyborze od razu je zaznacza, a drugi klik odznacza
    if (M.mode === 'sign' && b.className === 'pic' && (M.scope !== 'picked' || M.on.has(id) && M.cur !== id)) { M.cur = id; return drawMany(); }
    if (M.mode === 'sign' && M.scope === 'picked') M.cur = id;
    const on = !M.on.has(id);
    M.touched.set(id, on);
    on ? M.on.add(id) : M.on.delete(id);
    drawMany();
  }
  else if (d.next) {
    const id = +d.next, r = M.ideas.get(id); if (!r) return;
    // kolejne kadry tego zdjęcia, a po ostatnim znów pierwszy
    const all = r.list.map(i => i.kind), now = wanted(id)?.kind ?? 'keep';
    M.kinds.set(id, all[(all.indexOf(now) + 1) % all.length]);
    M.on.add(id); M.touched.set(id, true);
    drawMany();
  }
  else if ('old' in d) { M.old = !!d.old; drawMany(); }
  else if (d.kind) { M.kind = d.kind; M.kinds.clear(); drawMany(); }
  else if (d.spot) { const [x, y] = d.spot.split(' ').map(v => [.03, .5, .97][v]); Object.assign(M.sign, { x, y }); drawMany(); }
  else if ('tone2' in d) setTone(d.tone2);
  else if ('swap2' in d) { M.swap = !!d.swap2; drawMany(); }
  else if ('has' in d) sayHas(!!d.has);
  else if (d.back) setBack(d.back);
  else if (d.swap) {
    const id = +d.swap, now = toneFor(id); if (now === null) return;
    M.tones.set(id, now === 'day' ? 'night' : 'day');
    M.on.add(id); M.touched.set(id, true); M.cur = id; M.held = false;
    drawMany();
  }
  else if (d.slot) { if (M.day && M.night) setTone(d.slot); else { M.slot = d.slot; M.held = true; drawMany(); } }
  else if (d.sign) { M[M.slot] = d.sign; M.held = false; keepSigns(); drawMany(); work(); }
  else if (d.empty) { M[d.empty] = null; M.slot = d.empty; M.held = true; M.tone = ''; keepSigns(); drawMany(); }
  else if (d.unsign) dropSign(d.unsign);
  else if (d.face) { M.text.face = d.face; drawMany(); }
  else if (b.id === 'signUndo') undoSign();
  else if (b.id === 'signText') { M.text = M.text ? null : { face: 'plain' }; drawMany(); if (M.text) $('signWords').focus(); }
  else if (b.id === 'signLoad') { const f = Object.assign(document.createElement('input'), { type: 'file', accept: '.png,.svg,.webp,.jpg,.jpeg' }); f.onchange = () => { if (f.files[0] && M) addLogo(f.files[0]); }; f.click(); }
  else if (b.id === 'manyAll' || b.id === 'manyNone') {
    const on = b.id === 'manyAll';
    for (const x of M.list) { M.touched.set(x.id, on); on ? M.on.add(x.id) : M.on.delete(x.id); }
    drawMany();
  }
  else if (b.id === 'manyKept') { for (const id of chosenBefore()) { M.touched.set(id, true); M.on.add(id); } if (M.mode === 'sign' && !M.on.has(M.cur)) M.cur = [...M.on][0] ?? M.cur; drawMany(); }
  else if (b.id === 'manyReset') resetMany();
  else if (b.id === 'manyClear') clearMany();
  else if (b.id === 'manyGo') applyMany();
  else if (b.id === 'manyCancel') closeMany();
  else if (b.id === 'faceFix') { const { id } = M.pattern; const { light, color, effects } = M.pattern; closeMany(); openLight(id, 'light', { light, color, effects }); }
  else if (b.id === 'faceDrop') { setPattern(null); M.pattern = null; M.looks.clear(); M.said = ''; gather(); }
});
document.addEventListener('keydown', e => {
  if (!M || M.wait || e.ctrlKey || e.altKey || e.metaKey) return;
  if (e.key === 'Escape') { e.preventDefault(); return M.text ? (M.text = null, drawMany()) : closeMany(); }
  // strzałki przesuwają znak o włos
  const step = M.mode === 'sign' && !e.target.closest('input') && { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
  if (step) { e.preventDefault(); for (const [i, k] of [[0, 'x'], [1, 'y']]) M.sign[k] = Math.max(0, Math.min(1, M.sign[k] + step[i] * .005)); drawMany(); }
});

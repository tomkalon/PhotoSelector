'use strict';
/* Import z aparatu: połączenie, wybór zdjęć i pobieranie. Stan trzyma w `IM`, a listy sesji i folderów bierze z biblioteki. Zdjęcia z telefonu są w phone.js. */
Object.assign(ICONS, { blue: 'M7 7.500l10 9-5 4.500V3l5 4.500-10 9', air: 'M4 10a11.500 11.500 0 0 1 16 0M7 13.300a7.200 7.200 0 0 1 10 0M9.900 16.500a3 3 0 0 1 4.200 0M12 19.500v.010' });

const IM = { open: false, from: 'cam', screen: 'connect', phase: 'off', name: '', cams: [], code: null, error: null, link: 0, known: 0, way: null, prefix: 'DSC', saved: false, short: false, detour: false, total: 0, seen: 0, photos: [], by: new Map(), ready: new Set(), queue: null, trip: null, gone: new Map(),
  fresh: true, place: null, target: null, wrong: '', checks: 0, see: 'new', fmt: 'jpg', sets: { list: new Set(), raw: new Set() }, auto: { list: false, raw: true }, last: null, menu: false, sending: false,
  makes: [], make: null, source: null, library: new Map(), sizes: [16e6, 28e6], shown: [], days: [], spots: new Map(), grid: null, nodes: new Map(), polling: false };
try { IM.make = localStorage.getItem('importMake'); IM.way = localStorage.getItem('importWay'); IM.prefix = localStorage.getItem('importPrefix') ?? IM.prefix; if (localStorage.getItem('importFrom') === 'tel') IM.from = 'tel'; const f = localStorage.getItem('importFormat'); if (['jpg', 'raw', 'both'].includes(f)) IM.fmt = f; } catch { /* zostaje JPG */ }

const cam = $('camera'), camAt = name => cam.querySelector(`[data-c="${name}"]`);
const camGrid = camAt('grid'), camBox = camAt('box');
const joining = () => !['off', 'on', 'closing'].includes(IM.phase);
/** Program czeka na coś, co trzeba zrobić na ekranie połączenia. */
const asking = () => ['choose', 'network', 'password', 'pair'].includes(IM.phase);
const going = () => IM.queue?.run === 'going';
const filesWord = n => pl(n, 'plik', 'pliki', 'plików');
const stemOf = name => name.replace(/\.[^.]*$/, '').toLowerCase();
/** „20261218T173000” z aparatu na sekundy, tak samo jak czas z EXIF w bibliotece. */
const secondsOf = t => t ? Date.UTC(+t.slice(0, 4), t.slice(4, 6) - 1, +t.slice(6, 8), +t.slice(9, 11), +t.slice(11, 13), +t.slice(13, 15)) / 1000 : null;
const picks = () => IM.sets[IM.see === 'raw' ? 'raw' : 'list'];
const autoKey = () => IM.see === 'raw' ? 'raw' : 'list';

/* Co z karty jest już w bibliotece */
function readLibrary() {
  if (IM.source === B.all) return false;
  IM.source = B.all; IM.library = new Map();
  let jpg = 0, raw = 0, n = 0;
  for (const [, name, s, time, , , , mark, , , size, kinds, own = 0] of B.all?.shots ?? []) {
    const k = name.toLowerCase(), home = B.all.sessions[s];
    if (!IM.library.has(k)) IM.library.set(k, []);
    IM.library.get(k).push({ id: home.id, time, kinds, mark, offline: B.all.places[home.place].offline });
    if (kinds & 2 && own) { jpg += size - own; raw += own; n++; }
  }
  // aparat podaje prawdziwe rozmiary dopiero przy pobieraniu, więc szacujemy z tego, co już jest
  if (n) IM.sizes = [jpg / n, raw / n];
  return true;
}
/** Licznik numerów w aparacie się powtarza, więc oprócz nazwy musi się zgadzać dzień. */
function place(p) {
  const near = t => p.time == null || Math.abs(t - p.time) < 86400, k = stemOf(p.name);
  p.at = (IM.library.get(k) ?? []).filter(x => near(x.time));
  p.have = p.at.some(x => x.kinds & 1);
  p.gone = !p.have && (IM.gone.get(k) ?? []).some(near);
  // zostało po selekcji, a RAW jest tylko na karcie
  p.miss = p.raw && p.have && !p.at.some(x => x.kinds > 1) ? p.at.find(x => x.kinds & 1 && x.mark !== 'drop' && !x.offline)?.id ?? null : null;
}
/** @type {Record<string, [string, (p: any) => boolean]>} */
const SEE = { new: ['Nowe', p => !p.have && !p.gone], all: ['Wszystkie', () => true], raw: ['Brakuje RAW', p => p.miss != null] };

/* Dane */
function absorb(a) {
  const before = IM.queue, was = IM.phase;
  if (a.link !== IM.link) {
    Object.assign(IM, { link: a.link, known: 0, photos: [], by: new Map(), ready: new Set(), last: null, sets: { list: new Set(), raw: new Set() }, auto: { list: false, raw: true } });
    IM.gone = new Map();
    for (const [name, time] of a.gone) { if (!IM.gone.has(name)) IM.gone.set(name, []); IM.gone.get(name).push(time); }
    IM.nodes.clear(); camBox.replaceChildren(); camGrid.scrollTop = 0;
  }
  Object.assign(IM, { phase: a.phase, name: a.name, cams: a.cams, code: a.code, saved: a.saved, error: a.error, total: a.total, seen: a.seen, queue: a.queue, trip: a.trip });
  const fresh = readLibrary();
  IM.known += a.photos.length;
  for (const x of a.photos) {
    // to samo zdjęcie drugi raz: znalazł się jego RAW, na przykład na drugiej karcie
    const old = IM.by.get(x.handle), p = old ? Object.assign(old, x) : x;
    if (!old) { p.time = secondsOf(p.taken); IM.photos.push(p); IM.by.set(p.handle, p); }
    if (!fresh) place(p);
  }
  if (a.photos.length && !camWay()?.names) camLearn(IM.photos[0].name);
  if (fresh) IM.photos.forEach(place);
  a.ready.forEach(h => IM.ready.add(h));
  // dokańczanie kolejki może znów zapytać o sieć albo hasło
  if (IM.screen === 'load' && asking() && !byPhone()) { IM.screen = 'connect'; IM.detour = true; } else if (IM.detour && !asking()) { IM.detour = false; if (IM.screen === 'connect' && IM.queue) IM.screen = 'load'; }
  if (IM.screen === 'pick' && IM.phase !== 'on') { IM.screen = 'connect'; IM.menu = false; }
  if (was !== 'off' && IM.phase === 'off' && IM.error && !IM.open && !before) camNote(IM.error);
  if (was !== 'off' && IM.phase === 'off' && IM.open && byPhone()) telStart().catch(showError);
  if (before && a.queue && before.serial === a.queue.serial) arrived(before, a.queue);
}
/** Przybyło zdjęć w folderze: odświeżamy bibliotekę, a na końcu także otwartą selekcję. */
function arrived(old, now) {
  const jpgs = old.done[0] < old.total[0] && now.done[0] === now.total[0], end = old.run === 'going' && now.run !== 'going';
  if (!jpgs && !end) return;
  if (S.lib) again().catch(showError);
  if (!end) return;
  const text = now.run === 'done' ? `Pobrano z aparatu: ${filesWord(now.done[0] + now.done[1])}.${now.failed.length ? ` Nie udało się: ${now.failed.length}. ${now.failed[0]}` : ''}`
    : `Pobieranie z aparatu przerwane. ${because(now.error ?? IM.error)}Dokończysz je w bibliotece, w „Importuj”.`;
  if (!S.lib && S.root === IM.trip?.root) afterJob(text).catch(showError);
  else if (!IM.open) camNote(text);
}
function camNote(text) { S.note = text; note(); }
/** Widoczne zdjęcia bez miniatury. O resztę nie prosimy, bo aparat oddaje je po kolei. */
const camWant = () => !IM.open ? [] : IM.screen === 'pick' ? [...IM.nodes].filter(([k]) => typeof k === 'number' && !IM.ready.has(k)).map(x => x[0]).sort((a, b) => b - a).slice(0, 150) : IM.screen === 'load' ? (IM.queue?.tape ?? []).map(t => t[2]).filter(h => !IM.ready.has(h)) : [];
/** Jedno pytanie o stan naraz, żeby żadne zdjęcie nie doszło dwa razy. */
const camAsk = () => IM.asking = (IM.asking ?? Promise.resolve()).catch(() => {}).then(async () => absorb(await invoke('camera', { link: IM.link, from: IM.known, want: camWant(), open: IM.open })));
async function camPull() {
  if (IM.polling) return;
  IM.polling = true;
  try {
    while (true) {
      await camAsk();
      camRender(); camBadge();
      if (IM.phase === 'off' && !going()) break;
      await new Promise(r => setTimeout(r, IM.open ? 250 : 1000));
    }
  } catch (e) { showError(e); } finally { IM.polling = false; }
}
/** Polecenie, a zaraz po nim świeży stan. Dalsze pytania idą już w tle. */
const camDo = async (method, args) => { await invoke(method, args); await camAsk(); camPull(); };

/* Dokąd */
/** Nazwa z dzisiejszą datą, która jeszcze się nie powtarza. */
function camTitle() {
  const base = day(Date.now() / 1000 - new Date().getTimezoneOffset() * 60), taken = new Set(B.sessions.map(s => s.name.toLowerCase()));
  for (let n = 1; ; n++) { const t = n > 1 ? `${base} (${n})` : base; if (!taken.has(t.toLowerCase())) return t; }
}
const camHome = () => IM.see === 'raw' && IM.screen === 'pick';
const camTarget = () => B.sessions.find(s => s.id === IM.target && !s.offline);
const camFolder = () => camHome() ? 'Tam, gdzie są JPG' : IM.fresh ? $('camName').value.trim() || 'Podaj nazwę' : camTarget()?.name ?? 'Wybierz sesję';
const camReady = () => camHome() || (IM.fresh ? !!IM.place && !!$('camName').value.trim() && !IM.wrong : !!camTarget());
function defaults() {
  const all = reachable();
  if (!all.includes(IM.place)) { const near = [B.lastPlace, B.main, B.hero?.dir, B.hero?.root]; IM.place = near.find(x => all.includes(x)) ?? all[0] ?? null; camCheck(); }
  if (!$('camName').value && !IM.named) { $('camName').value = camTitle(); IM.named = true; camCheck(); }
}
/** Pyta program, czy taki folder da się utworzyć. */
async function camCheck() {
  const seq = ++IM.checks, name = $('camName').value.trim();
  IM.wrong = '';
  camDest();
  if (!IM.fresh || !name || !IM.place) return;
  await new Promise(r => setTimeout(r, 120));
  if (seq !== IM.checks) return;
  let wrong = '';
  try { await invoke('transfer_check', { order: { ids: [], target: null, place: IM.place, name, move: false } }); } catch (e) { wrong = String(e?.message ?? e); }
  if (seq === IM.checks && wrong) { IM.wrong = wrong; camRender(); }
}
function camDest() {
  const shown = IM.screen === 'connect' && !cam.classList.contains('plain') || IM.screen === 'pick' && IM.menu, name = $('camName').value.trim(), none = !reachable().length;
  $('camTo').hidden = !shown;
  $('camTo').classList.toggle('float', IM.screen === 'pick');
  if (!shown) return;
  $('camNew').setAttribute('aria-pressed', IM.fresh); $('camOld').setAttribute('aria-pressed', !IM.fresh);
  $('camFresh').hidden = !IM.fresh; $('camThere').hidden = IM.fresh;
  put($('camPlaces'), none ? '<button data-cam="add">Dodaj folder ze zdjęciami</button>' : placeButtons(IM.place));
  put($('camTargets'), IM.fresh ? '' : targetButtons(IM.target) || '<p class="dim">Nie ma jeszcze żadnej sesji.</p>');
  $('camSaid').textContent = IM.wrong || (!IM.fresh ? camTarget() ? 'Zdjęcia, które już tam są, zostaną pominięte.' : 'Wybierz sesję z listy.' : none ? 'Najpierw wskaż folder, w którym trzymasz zdjęcia.' : name ? `${crumbs(IM.place)} › ${name}` : 'Podaj nazwę sesji.');
  $('camSaid').classList.toggle('bad', !!IM.wrong);
}

/* Ekran połączenia i pobierania */
const camButton = (a, label, main, ic = '', after = '') => `<button class="${main ? 'main' : 'bar solo'}" data-cam="${a}">${ic ? icon(ic) : ''}${label}${after ? icon(after) : ''}</button>`;
const camMake = () => IM.makes.find(m => m.id === IM.make && m.ready) ?? IM.makes.find(m => m.ready);
const camWay = () => camMake()?.ways.find(w => w.id === IM.way) ?? camMake()?.ways[0];
const camKeep = (key, value) => { try { localStorage.setItem(key, value); } catch { /* bez zapisu działa do zamknięcia */ } };
/** Początek nazwy z aparatu, który podaje nazwy. Przyda się tam, gdzie ich nie podaje. */
function camLearn(name) {
  const m = /^(?:_([A-Z0-9]{3})|([A-Z0-9]{3})_)\d{4}\./i.exec(name), text = (m?.[1] ?? m?.[2])?.toUpperCase();
  if (text && text !== IM.prefix && camMake()?.ways.some(w => w.names)) camKeep('importPrefix', IM.prefix = text);
}
const camConsent = () => camMake()?.consent || 'Jeśli aparat zapyta o połączenie, potwierdź na jego ekranie.';
/** Lista marek z programu. Te, których jeszcze nie obsługuje, widać, ale nie da się ich wybrać. */
async function camMakes() {
  if (IM.makes.length) return;
  IM.makes = await invoke('camera_makes');
  camRender();
}
const makeCards = () => `<li><div class="makes" role="group" aria-label="Aparat">${IM.makes.map(m => `<button class="mk" data-cam="make:${m.id}" aria-pressed="${m === camMake()}"${m.ready ? '' : ' disabled'}><b>${esc(m.name)}</b><span>${esc(m.about)}</span></button>`).join('')}</div></li>`;
/** Drogi do aparatu, gdy marka ma więcej niż jedną, i początek nazw, gdy aparat ich nie podaje. */
const wayRow = w => (camMake()?.ways.length ?? 0) < 2 ? '' : `<li class="wayrow"><div class="lseg" role="group" aria-label="Sposób połączenia">${camMake().ways.map(x => `<button data-cam="way:${x.id}" aria-pressed="${x === w}">${esc(x.name)}</button>`).join('')}</div>${w.names ? '<label class="pre" title="Początek nazw zdjęć, taki jak w aparacie. W tej sieci aparat nie podaje nazw, tylko numery."><em>Nazwy</em><input id="camPre" maxlength="3" autocomplete="off" spellcheck="false" aria-label="Początek nazw zdjęć"><em>_0001.JPG</em></label>' : w.locked && IM.saved ? '<span class="kept"><em>Hasło zapamiętane</em><button class="link" data-cam="forget">Zapomnij</button></span>' : ''}</li>`;
const netList = () => `<div class="pickl nets" role="group" aria-label="Sieci w zasięgu">${IM.cams.map((n, i) => `<button data-cam="choose:${i}">${icon('air')}<span>${esc(n)}</span></button>`).join('')}</div>`;
function connectScreen() {
  const way = camWay(), parts = way?.steps ?? [], at = IM.phase === 'on' ? 99 : parts.findIndex(s => s.during.includes(IM.phase)) + 1, nets = parts[0]?.during.includes('network'), fresh = IM.photos.filter(SEE.new[1]).length;
  const eye = { off: IM.error ? 'Nie połączono' : 'Import zdjęć', search: nets ? 'Szukam sieci' : 'Szukam aparatu', network: 'Sieci w zasięgu', password: 'Hasło do sieci aparatu', join: 'Łączę się z aparatem', pair: 'Parowanie, tylko za pierwszym razem', choose: 'Znaleziono kilka aparatów', bluetooth: 'Łączenie przez Bluetooth', wifi: 'Przechodzę na Wi-Fi aparatu', consent: 'Czekam na zgodę aparatu', list: 'Wczytuję listę zdjęć', on: 'Połączono', closing: 'Rozłączam' }[IM.phase];
  const lead = { off: because(IM.error) || (way?.before ?? 'Włącz aparat.'), network: IM.cams.length ? 'Aparat pokazuje nazwę swojej sieci na ekranie.' : 'Nie widać żadnej sieci. Sprawdź, czy aparat pokazuje swoją nazwę i hasło.',
    password: IM.short ? 'Hasło ma co najmniej 8 znaków. Przepisz je dokładnie z ekranu aparatu.' : 'Przepisz je z ekranu aparatu. Program zapamięta je zaszyfrowane, tylko na tym komputerze.', pair: 'Czy aparat pokazuje ten sam kod? Po potwierdzeniu wróci do sieci za kilkanaście sekund.',
    choose: 'Wybierz, z którym się połączyć.', consent: camConsent(), closing: way?.moves ? 'Komputer wraca do Twojej sieci Wi-Fi.' : 'To chwilę potrwa.',
    on: IM.seen < IM.total ? `Wczytuję opisy: ${IM.seen} z ${IM.total}. Wybierać możesz już teraz.` : `${photosWord(IM.photos.length)} w aparacie. Nowe: ${fresh}.` }[IM.phase] ?? 'To chwilę potrwa. Możesz już wybrać, dokąd zapisać zdjęcia.';
  const steps = IM.phase === 'closing' ? '' : IM.phase === 'off' ? makeCards() + (way ? wayRow(way) : '') : parts.map(({ name }, i) => `<li class="${at > i + 1 ? 'ok' : at === i + 1 ? 'now' : ''}"><span>${at > i + 1 ? icon('keep') : i + 1}</span>${esc(name)}</li>`).join('');
  const scan = IM.phase === 'network' && IM.cams.length ? netList() : IM.phase === 'password' ? '<label class="fld pass"><span>Hasło</span><input id="camPass" type="text" maxlength="63" autocomplete="off" spellcheck="false"></label>' : '';
  const acts = IM.phase === 'off' ? camButton('connect', IM.error ? 'Spróbuj jeszcze raz' : way?.act ?? 'Połącz', true, way?.id === 'bluetooth' ? 'blue' : 'air')
    : IM.phase === 'network' ? camButton('nets', 'Szukaj jeszcze raz') + camButton('leave', 'Przerwij')
    : IM.phase === 'password' ? camButton('pass', 'Połącz', true, 'air') + camButton('leave', 'Przerwij')
    : IM.phase === 'pair' ? camButton('same', 'Kod jest taki sam', true, 'keep') + camButton('leave', 'Przerwij')
    : IM.phase === 'choose' ? IM.cams.map((n, i) => camButton('choose:' + i, esc(n), true)).join('') + camButton('leave', 'Przerwij')
      : IM.phase === 'on' ? camButton('pick', 'Wybierz zdjęcia', true, '', 'next') + camButton('leave', 'Rozłącz')
        : IM.phase === 'closing' ? '' : '<button class="main" disabled>Łączenie…</button>' + camButton('leave', 'Przerwij');
  return { eye, scan, title: IM.phase === 'pair' && IM.code ? IM.code : IM.phase === 'network' ? 'Wybierz sieć aparatu' : IM.phase !== 'off' && IM.name || (IM.phase === 'off' && !IM.error ? 'Wybierz aparat' : 'Z aparatu'), lead, steps, acts };
}
/** Zdanie z powodem, zawsze z kropką na końcu. */
const because = e => e ? e.replace(/([^.!?])$/, '$1.') + ' ' : '';
const spell = s => s < 60 ? 'mniej niż minuta' : `około ${Math.round(s / 60)} min`;
function loadScreen() {
  const q = IM.queue, [jpg, raw] = q.total, left = q.total.map((n, i) => n - q.done[i]), run = q.run, ended = run === 'done', bad = q.failed.length;
  const rest = Math.max(0, left[0] * IM.sizes[0] + left[1] * IM.sizes[1] - q.now[0]), speed = q.secs > 3 ? q.bytes / q.secs : 0;
  const eye = ended ? IM.phase === 'off' ? 'Gotowe, możesz wyłączyć aparat' : 'Gotowe, kończę połączenie' : run === 'halted' ? 'Przerwano' : joining() ? 'Łączenie z aparatem' : `Pobieranie z ${esc(IM.name || 'aparatu')}`;
  const lead = ended ? `${filesWord(q.done[0] + q.done[1])}, ${mb(q.bytes)}.${bad ? ` Nie udało się: ${bad}. ${q.failed[0]}` : ''}`
    : run === 'halted' ? `${because(q.error ?? IM.error)}Pobrane pliki zostały w folderze. Dokończenie pobierze tylko brakujące.`
      : joining() ? IM.phase === 'consent' ? camConsent() : 'To chwilę potrwa. Potem pobieranie ruszy dalej samo.'
        : q.quiet > 6 ? 'Aparat na chwilę zamilkł. Łączę się z nim ponownie.' : `${mb(q.bytes)} z około ${mb(q.bytes + rest)}${speed ? `, zostało ${spell(rest / speed)}` : ''}. Nie wyłączaj aparatu.`;
  const idle = IM.phase === 'on' || IM.phase === 'off', early = left[0] > 0 && !ended, halted = run === 'halted';
  const cull = !IM.trip?.root ? ended ? camButton('back', 'Wróć do biblioteki', true) : '' : halted ? early ? '' : camButton('cull', 'Zacznij selekcję')
    : `<button class="main" data-cam="cull"${early ? ' disabled title="Najpierw muszą się pobrać wszystkie JPG"' : ''}>Zacznij selekcję${icon('next')}</button>`;
  const acts = (halted && idle ? camButton('resume', 'Dokończ pobieranie', true) : '') + cull + (run === 'going' ? camButton('halt', 'Przerwij') : '') + (ended && bad && idle ? camButton('resume', 'Spróbuj pobrać nieudane') : '')
    + (run === 'going' ? '' : IM.phase === 'on' ? camButton('pick', 'Wybierz inne') + camButton('leave', 'Rozłącz') : IM.phase === 'off' ? camButton('again', 'Nowe pobieranie') : '');
  return { eye, title: IM.trip?.name ?? 'Z aparatu', lead, steps: '', acts, rows: [jpg && ['JPG', q.done[0], jpg], raw && ['RAW', q.done[1], raw]].filter(Boolean) };
}
function camRows(rows) {
  const box = camAt('rows');
  put(box, rows.map(([name]) => `<div class="rw"><span>${name}</span><span class="track" role="img"><i></i></span><span></span></div>`).join(''));
  rows.forEach(([name, a, b], n) => {
    const [, track, text] = box.children[n].children;
    track.classList.toggle('full', a === b); track.setAttribute('aria-label', `${name}: ${a} z ${b}`);
    track.firstChild.style.width = 100 * a / b + '%'; text.textContent = `${a} z ${b}`;
  });
}
/** Pod spodem ostatnie pobrane zdjęcie, ale nie częściej niż co kilka sekund. */
function camCurtain() {
  const q = byPhone() ? TEL.trip : IM.queue, hero = B.hero?.cover;
  if (IM.screen === 'load' && q?.last != null) {
    if (IM.turned && Date.now() - IM.turned < 7000 && camAt('bg').dataset.id.startsWith(`d${q.serial}-`)) return;
    const id = `d${q.serial}-${q.last}`;
    if (camAt('bg').dataset.id !== id) IM.turned = Date.now();
    return curtain(camAt('bg'), id, [`http://photo.localhost/dview/${q.serial}/${q.last}?${B.stamp}`]);
  }
  curtain(camAt('bg'), hero?.id ?? '', hero ? [pic(hero), pic(hero, 'lview')] : []);
}
const cardPic = h => `http://photo.localhost/cthumb/${h}?${B.stamp}${IM.link}`;
function camTape() {
  if (byPhone()) return sync(camAt('tape'), IM.screen === 'load' && TEL.trip ? telTape(TEL.trip) : []);
  const q = IM.queue;
  sync(camAt('tape'), IM.screen !== 'load' || !q ? [] : q.tape.map(([n, name, photo, state, now]) => ({ id: q.serial * 1e6 + n, cls: `t${now ? ' now' : state === 'wait' ? ' wait' : ''}`,
    html: `${state === 'done' && /jpe?g$/i.test(name) ? `<img alt="" src="http://photo.localhost/dthumb/${q.serial}/${n}?${B.stamp}">` : IM.ready.has(photo) ? `<img alt="" src="${cardPic(photo)}">` : ''}<span class="under">${esc(name)}</span>${state === 'done' ? `<span class="ck on">${icon('keep')}</span>` : state === 'failed' ? `<span class="ck bad">${icon('drop')}</span>` : ''}` })));
}

/* Ekran wyboru: kafelki mają stały rozmiar, a w oknie są tylko te, które widać. */
function camCompute() {
  // przy dwóch kartach numery plików nie mówią, co jest nowsze
  IM.shown = IM.photos.filter(SEE[IM.see][1]).sort((a, b) => (b.time ?? 0) - (a.time ?? 0));
  const set = picks();
  if (IM.auto[autoKey()]) IM.shown.forEach(p => set.add(p.handle));
  IM.chosen = IM.shown.filter(p => set.has(p.handle));
}
function camArrange() {
  const width = camBox.clientWidth; if (!width) return;
  const gap = 8, n = Math.max(2, Math.floor((width + gap) / (222 + gap))), w = (width - gap * (n - 1)) / n, h = Math.round(w / 1.5);
  IM.grid = { n, w, h, gap }; IM.days = []; IM.spots = new Map();
  let y = 0;
  for (const p of IM.shown) {
    const title = p.time == null ? 'Bez daty' : day(p.time);
    let d = IM.days.at(-1);
    if (d?.title !== title) { if (d) y = d.y + d.height; IM.days.push(d = { title, y, list: [] }); }
    IM.spots.set(p.handle, { x: d.list.length % n * (w + gap), y: d.y + 50 + Math.floor(d.list.length / n) * (h + gap) });
    d.list.push(p);
    d.height = 50 + Math.ceil(d.list.length / n) * (h + gap) + 28;
  }
  const last = IM.days.at(-1);
  camBox.style.height = (last ? last.y + last.height : 0) + 'px';
}
function camFill() {
  if (IM.screen !== 'pick' || !IM.grid) return;
  const { n, w, h, gap } = IM.grid, top = camGrid.scrollTop - camBox.offsetTop - 200, end = top + camGrid.clientHeight + 400, keep = new Set(), set = picks();
  const node = (k, make) => { keep.add(k); let el = IM.nodes.get(k); if (!el) { el = make(); IM.nodes.set(k, el); camBox.append(el); } return el; };
  for (const d of IM.days) {
    if (d.y > end || d.y + d.height < top) continue;
    const head = node('d' + d.title, () => Object.assign(document.createElement('div'), { className: 'gh' }));
    const on = d.list.filter(p => set.has(p.handle)).length;
    head.style.top = d.y + 'px';
    put(head, `<h2>${d.title}<span>${photosWord(d.list.length)}${on ? `, zaznaczono ${on}` : ''}</span></h2><button class="many" data-cam="day:${esc(d.title)}">${on === d.list.length ? 'Odznacz dzień' : 'Zaznacz dzień'}</button>`);
    const from = Math.max(0, Math.floor((top - d.y - 50) / (h + gap))) * n, to = Math.min(d.list.length, (Math.floor((end - d.y - 50) / (h + gap)) + 1) * n);
    for (let i = from; i < to; i++) {
      const p = d.list[i], spot = IM.spots.get(p.handle), picked = set.has(p.handle);
      const el = node(p.handle, () => {
        const el = document.createElement('div');
        el.innerHTML = `<img alt="" draggable="false" hidden><button class="hit" data-cam="toggle:${p.handle}" title="${esc(p.name)}"></button><span class="ck">${icon('keep')}</span><span class="tag"></span>`;
        return el;
      });
      const [img, hit, ck, tag] = el.children, text = IM.see === 'raw' ? '' : p.gone ? 'Usunięte wcześniej' : p.have ? p.at.some(x => x.kinds > 1) ? 'Masz JPG i RAW' : 'Masz JPG' : p.raw ? '' : 'Tylko JPG';
      el.className = `ph${IM.see === 'all' && (p.have || p.gone) && !picked ? ' old' : ''}`;
      el.style.cssText = `width:${w.toFixed(1)}px;height:${h}px;transform:translate(${spot.x.toFixed(1)}px,${spot.y}px)`;
      hit.setAttribute('aria-pressed', picked); hit.setAttribute('aria-label', [p.name, text].filter(Boolean).join(', '));
      ck.classList.toggle('on', picked);
      if (tag.textContent !== text) tag.textContent = text;
      tag.hidden = !text;
      if (img.hidden && IM.ready.has(p.handle)) { img.onload = () => el.classList.toggle('tall', img.naturalHeight > img.naturalWidth); img.src = cardPic(p.handle); img.hidden = false; }
    }
  }
  for (const [k, el] of IM.nodes) if (!keep.has(k)) { el.remove(); IM.nodes.delete(k); }
}
/** Pliki do pobrania. To, co jest już w wybranej sesji, odpada. */
function camOrder() {
  const home = camHome(), fmt = home ? 'raw' : IM.fmt, target = home || IM.fresh ? null : IM.target, items = [], n = [0, 0];
  let lack = 0;
  for (const p of IM.chosen) {
    const here = p.at.filter(x => x.id === target), jpg = fmt !== 'raw' && !here.some(x => x.kinds & 1), raw = fmt !== 'jpg' && !!p.raw && !here.some(x => x.kinds > 1);
    if (fmt !== 'jpg' && !p.raw) lack++;
    if (jpg || raw) { items.push({ handle: p.handle, jpg, raw, session: home ? p.miss : null }); n[0] += +jpg; n[1] += +raw; }
  }
  return { items, lack, files: n[0] + n[1], need: Math.round(n[0] * IM.sizes[0] + n[1] * IM.sizes[1]) };
}
function camDock() {
  const o = camOrder(), n = IM.chosen.length, home = camHome(), reading = IM.auto[autoKey()] && IM.seen < IM.total, fmt = home ? 'raw' : IM.fmt;
  const label = reading ? 'Wczytuję listę…' : o.files ? `Pobierz ${filesWord(o.files)}` : n ? 'Nic do pobrania' : 'Pobierz', off = !o.files || reading || IM.sending || going();
  put(camAt('dock'), `<div class="bar" role="group" aria-label="Pobieranie"><div class="sumup" role="status"><b>${n ? 'Zaznaczono ' + n : 'Zaznacz zdjęcia'}</b><span>${n ? o.files ? 'około ' + mb(o.need) : 'te pliki już tam są' : 'Shift zaznacza zakres'}${o.lack ? `<em>, ${o.lack} bez RAW</em>` : ''}</span></div>
    <div class="lseg" role="group" aria-label="Co pobrać">${[['jpg', 'JPG'], ['raw', 'RAW'], ['both', 'JPG + RAW']].map(([k, t]) => `<button data-cam="fmt:${k}" aria-pressed="${fmt === k}"${home && k !== 'raw' ? ' disabled' : ''}>${t}</button>`).join('')}</div>
    <button class="h to" data-cam="menu" aria-expanded="${IM.menu}" title="Dokąd zapisać"${home ? ' disabled' : ''}>${icon('dir')}<span>${esc(camFolder())}</span></button><button class="main" data-cam="fetch"${off ? ' disabled' : ''}>${label}</button></div>`);
}
function pickScreen() {
  camCompute(); camArrange(); camFill(); camDock();
  const part = IM.seen < IM.total, n = IM.shown.length, whole = n > 0 && IM.chosen.length === n;
  camAt('see').setAttribute('aria-label', 'Które zdjęcia');
  put(camAt('see'), Object.entries(SEE).map(([k, [t, f]]) => `<button class="h" data-cam="see:${k}" aria-pressed="${IM.see === k}"${k === 'raw' ? ' title="Zdjęcia, które zostały po selekcji, a w folderze mają tylko JPG"' : ''}>${t}<em>${IM.photos.filter(f).length}</em></button>`).join(''));
  put(camAt('right'), `${n ? camButton('flip', whole ? 'Odznacz wszystkie' : 'Zaznacz wszystkie') : ''}${camButton('leave', 'Rozłącz')}`);
  const none = n ? null : part ? ['Wczytuję zdjęcia', `${IM.seen} z ${IM.total}`] : { new: ['Nie ma nowych zdjęć', 'Wszystko z karty jest już w bibliotece.'], all: ['Karta jest pusta', 'Aparat nie pokazał żadnego JPG.'], raw: ['Niczego nie brakuje', 'Tu pojawią się zdjęcia, które zostały po selekcji, a mają tylko JPG.'] }[IM.see];
  put(camAt('none'), none ? `<h2>${none[0]}</h2><p>${none[1]}</p>` : '');
}
function camRender() {
  if (!IM.open) return;
  if (IM.screen === 'load' && !(byPhone() ? TEL.trip : IM.queue)) IM.screen = 'connect';
  readLibrary() && IM.photos.forEach(place);
  defaults();
  const pick = IM.screen === 'pick', s = pick ? null : byPhone() ? telScreen() : IM.screen === 'load' ? loadScreen() : connectScreen(), focus = document.activeElement?.dataset?.cam;
  const cls = IM.screen + (byPhone() ? s.scan ? ' tel' : ' tel plain' : '');
  if (cam.className !== cls) cam.className = cls;
  put(camAt('brand'), `<button class="bar round" data-cam="back" aria-label="Wróć" title="${pick ? 'Wróć' : (byPhone() ? receiving() : going()) ? 'Wróć do biblioteki, pobieranie trwa dalej' : 'Wróć do biblioteki'}">${icon('back')}</button>${pick ? `<div><b>${esc(IM.name)}</b><span><i></i>${IM.seen < IM.total ? `Wczytano ${IM.seen} z ${IM.total}` : `Połączono, ${photosWord(IM.photos.length)}`}</span></div>` : '<b>Import zdjęć</b>'}`);
  camAt('grid').hidden = !pick; camAt('dock').hidden = !pick; camAt('also').hidden = !s?.also; camAt('right').hidden = !pick; camAt('shade').hidden = !(pick && IM.menu);
  camAt('bg').hidden = pick; cam.querySelector('.cstage').hidden = pick;
  if (pick) pickScreen(); else {
    put(camAt('none'), '');
    camAt('see').setAttribute('aria-label', 'Skąd');
    put(camAt('see'), [['cam', 'Z aparatu', 'cam'], ['tel', 'Z telefonu', 'phone']].map(([k, t, i]) => `<button class="h" data-cam="from:${k}" aria-pressed="${IM.from === k}">${icon(i)}${t}</button>`).join(''));
    for (const k of ['eye', 'title', 'lead', 'scan', 'steps', 'acts', 'also']) put(camAt(k), k === 'title' || k === 'lead' ? esc(s[k]) : s[k] ?? '');
    const pre = $('camPre'), pass = $('camPass');
    if (pre && !pre.dataset.set) { pre.dataset.set = '1'; pre.value = IM.prefix; }
    if (pass && !pass.dataset.set) { pass.dataset.set = '1'; IM.short = false; pass.focus({ preventScroll: true }); }
    camRows(s.rows ?? []);
    camCurtain();
  }
  camAt('none').hidden = !camAt('none').firstChild;
  camTape(); camDest(); telAim();
  const seen = IM.screen + IM.menu + IM.fresh;
  if (IM.placed !== seen) { IM.placed = seen; $('camTo').querySelector('.part:not([hidden]) .pickl [aria-pressed=true]')?.scrollIntoView({ block: 'nearest' }); }
  if (focus && !document.activeElement?.dataset?.cam && !document.activeElement?.closest?.('input')) cam.querySelector(`[data-cam="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true });
}
/** Przycisk w bibliotece pokazuje, że aparat albo telefon jest połączony i ile już doszło. */
function camBadge() {
  const b = lib.querySelector('[data-cam-badge]'); if (!b) return;
  const q = IM.queue, sum = x => x[0] + x[1], text = going() ? `${sum(q.done)} z ${sum(q.total)}` : receiving() ? `${TEL.trip.got} z ${TEL.trip.total}` : 'Importuj';
  if (b.textContent !== text) b.textContent = text;
  b.closest('button').classList.toggle('live', going() || IM.phase !== 'off' || TEL.on);
}

/* Działania */
function camShow(on) {
  IM.open = on; IM.menu = false;
  document.body.classList.toggle('cam', on);
  cam.hidden = !on; lib.hidden = on || !S.lib;
  options(false);
}
function camOpen() {
  B.menu = null;
  // najpierw to, co właśnie trwa, a potem to, czego użyto ostatnio
  if (TEL.trip && !TEL.trip.over) IM.from = 'tel'; else if (camBusy()) IM.from = 'cam';
  IM.screen = byPhone() ? TEL.trip && !TEL.trip.over ? 'load' : 'connect' : going() || IM.queue?.run === 'halted' ? 'load' : IM.phase === 'on' ? 'pick' : 'connect';
  if (byPhone() && TEL.trip?.over) TEL.trip = null;
  camShow(true); camRender(); cam.focus({ preventScroll: true });
  if (byPhone()) telStart().catch(showError);
  camPull(); camMakes().catch(showError); again().catch(showError);
}
function camClose() { if (byPhone()) telLeave(); camShow(false); if (S.lib) { renderLib(); again().catch(showError); } }
function camFlip(list) {
  const set = picks(), full = list.every(p => set.has(p.handle));
  IM.auto[autoKey()] = false;
  for (const p of list) if (full) set.delete(p.handle); else set.add(p.handle);
  return !full;
}
const CAM = {
  back: () => { if (IM.screen === 'pick') { IM.screen = 'connect'; IM.menu = false; } else camClose(); },
  connect: () => { IM.error = null; return camDo('camera_connect', { route: { make: camMake()?.id ?? '', way: camWay()?.id ?? '', prefix: IM.prefix } }); },
  make: id => { IM.make = id; IM.error = null; camKeep('importMake', id); },
  way: id => { IM.way = id; IM.error = null; camKeep('importWay', id); },
  nets: () => camDo('camera_choose', { which: null }),
  pass: () => { const text = $('camPass').value.trim(); IM.short = text.length < 8; if (!IM.short) return camDo('camera_answer', { text }); },
  forget: () => camDo('camera_forget'),
  same: () => camDo('camera_answer', { text: '' }),
  choose: n => camDo('camera_choose', { which: +n }),
  leave: () => { IM.menu = false; return camDo('camera_leave'); },
  pick: () => { IM.screen = 'pick'; camGrid.focus({ preventScroll: true }); },
  again: () => { IM.screen = 'connect'; },
  see: k => { IM.see = k; IM.menu = false; IM.last = null; camGrid.scrollTop = 0; },
  fmt: k => { IM.fmt = k; camKeep('importFormat', k); },
  day: t => { camFlip(IM.days.find(d => d.title === t).list); },
  // przy wczytywaniu listy „wszystkie” obejmuje też te, które dopiero przyjdą
  flip: () => { IM.auto[autoKey()] = camFlip(IM.shown) && IM.seen < IM.total; },
  toggle: (h, e) => {
    const set = picks(), on = !set.has(+h), list = IM.shown.map(p => p.handle), a = list.indexOf(IM.last), b = list.indexOf(+h);
    IM.auto[autoKey()] = false;
    for (const x of e.shiftKey && a >= 0 ? list.slice(Math.min(a, b), Math.max(a, b) + 1) : [+h]) if (on) set.add(x); else set.delete(x);
    IM.last = +h;
  },
  menu: () => { IM.menu = !IM.menu; },
  fresh: v => { IM.fresh = !!v; IM.wrong = ''; if (!IM.fresh && !camTarget()) IM.target = [...B.sessions].filter(s => !s.offline).sort((a, b) => b.end - a.end)[0]?.id ?? null; camCheck(); },
  add: () => addPlace(),
  fetch: async () => {
    if (!camReady()) { IM.menu = true; return; }
    const o = camOrder();
    IM.sending = true; camRender();
    try {
      await camDo('camera_fetch', { order: { items: o.items, target: IM.fresh ? null : IM.target, place: IM.fresh ? IM.place : null, name: IM.fresh ? $('camName').value.trim() : '', need: o.need } });
      if (IM.fresh && !camHome()) { B.lastPlace = IM.place; IM.named = false; $('camName').value = ''; }
      picks().clear(); IM.auto[autoKey()] = false;
      IM.menu = false; IM.screen = 'load';
    } catch (e) { if (camHome()) throw e; IM.wrong = String(e?.message ?? e); IM.menu = true; } finally { IM.sending = false; }
  },
  halt: () => camDo('camera_halt'),
  resume: () => camDo('camera_resume'),
  cull: async () => { const root = (byPhone() ? TEL.trip : IM.trip).root; if (byPhone()) TEL.shown = TEL.trip.got - TEL.trip.had; S.view = 'one'; if (await select(root, '', { session: true })) camShow(false); },
};
function camAct(name, arg, e) {
  Promise.resolve((CAM[name] ?? TELACTS[name])(arg, e)).then(camRender).catch(x => { showError(x); camRender(); });
  camRender();
}
cam.addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b || b.disabled) return;
  if (b.dataset.into) { IM.place = b.dataset.into; camCheck(); return camRender(); }
  if (b.dataset.target) { IM.target = +b.dataset.target; return camRender(); }
  if (!b.dataset.cam) return;
  const i = b.dataset.cam.indexOf(':');
  camAct(i < 0 ? b.dataset.cam : b.dataset.cam.slice(0, i), i < 0 ? '' : b.dataset.cam.slice(i + 1), e);
});
$('camName').addEventListener('input', () => { IM.named = true; camCheck(); camRender(); });
cam.addEventListener('input', e => { if (e.target.id === 'camPre') camKeep('importPrefix', IM.prefix = e.target.value.trim().toUpperCase()); });
cam.addEventListener('error', e => { if (e.target.tagName === 'IMG') e.target.classList.add('bad'); }, true);
let camDrawing = 0;
camGrid.addEventListener('scroll', () => { camDrawing ||= requestAnimationFrame(() => { camDrawing = 0; camFill(); }); });
new ResizeObserver(() => { if (IM.open && IM.screen === 'pick') { camArrange(); camFill(); } }).observe(camGrid);

/* Klawiatura */
function camKey(e) {
  const k = e.key.toLowerCase(), pick = IM.screen === 'pick';
  if (k === 'escape') {
    if (!$('tools').hidden) return options(false);
    if (IM.menu) { IM.menu = false; return camRender(); }
    return camAct('back', '', e);
  }
  if (k === 'enter' && (e.target.id === 'camPass' || e.target.id === 'camPre')) { e.preventDefault(); return camAct(e.target.id === 'camPass' ? 'pass' : 'connect', '', e); }
  if (e.target.tagName === 'INPUT' || !pick || IM.menu || e.altKey || e.metaKey) return;
  if (e.ctrlKey) { if (k === 'a' && IM.shown.length) { e.preventDefault(); IM.auto[autoKey()] = IM.seen < IM.total; IM.shown.forEach(p => picks().add(p.handle)); camRender(); } return; }
  const step = { arrowleft: -1, arrowright: 1, arrowup: -IM.grid?.n, arrowdown: IM.grid?.n }[k];
  if (!step || !IM.shown.length) return;
  e.preventDefault();
  const now = +document.activeElement?.dataset?.cam?.match(/^toggle:(\d+)$/)?.[1], at = IM.shown.findIndex(p => p.handle === now), next = IM.shown[at < 0 ? 0 : Math.max(0, Math.min(IM.shown.length - 1, at + step))];
  const y = camBox.offsetTop + IM.spots.get(next.handle).y;
  if (y < camGrid.scrollTop + 110) camGrid.scrollTop = y - 160; else if (y + IM.grid.h > camGrid.scrollTop + camGrid.clientHeight - 120) camGrid.scrollTop = y + IM.grid.h - camGrid.clientHeight + 130;
  camFill();
  IM.nodes.get(next.handle)?.querySelector('.hit').focus({ preventScroll: true });
}

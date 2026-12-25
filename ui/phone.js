'use strict';
/* Zdjęcia z telefonu: kod do zeskanowania i odbieranie. Ekran, wybór folderu i taśma są wspólne z importem z aparatu, stan jest w `TEL`. */
Object.assign(ICONS, { phone: 'M8 3h8a1.500 1.500 0 0 1 1.500 1.500v15A1.500 1.500 0 0 1 16 21H8a1.500 1.500 0 0 1-1.500-1.500v-15A1.500 1.500 0 0 1 8 3zM11 18h2' });
const TEL = { on: false, qr: null, at: null, code: null, net: null, ready: false, trip: null, error: null, typed: false, polling: false, asking: null, aimed: '', shown: 0 };

const byPhone = () => IM.from === 'tel';
const receiving = () => TEL.trip?.run === 'going' && !TEL.trip.over;
/** Komputer jest w sieci aparatu, więc telefon by go nie znalazł. */
const camBusy = () => IM.phase !== 'off' || going();

function telAbsorb(a) {
  const was = TEL.trip;
  // zakończone odbieranie, które okno już odłożyło
  if (a.trip?.over && !was) a.trip = null;
  Object.assign(TEL, a);
  if (!byPhone()) return;
  if (TEL.trip && !was) {
    // telefon zaczął: folder jest już ustalony, a następne odbieranie zacznie od świeżej nazwy
    if (IM.fresh) { B.lastPlace = IM.place; IM.named = false; $('camName').value = ''; }
    TEL.shown = 0; TEL.aimed = '';
    if (IM.screen === 'connect') IM.screen = 'load';
  }
  if (was?.run === 'going' && TEL.trip && TEL.trip.serial === was.serial && TEL.trip.run !== 'going') telArrived(TEL.trip);
}
/** Telefon skończył albo przerwał: odświeżamy bibliotekę, a w otwartej selekcji dochodzą nowe zdjęcia. */
function telArrived(t) {
  if (S.lib) again().catch(showError);
  const fresh = t.got - t.had, more = fresh - TEL.shown;
  if (!S.lib && S.root === t.root) {
    if (more > 0) { TEL.shown = fresh; afterJob(`Doszło z telefonu: ${photosWord(more)}.`).catch(showError); }
  } else if (!IM.open) camNote(t.run === 'done' ? `Odebrano z telefonu: ${photosWord(t.got)}.` : `Telefon przerwał wysyłanie. Doszło ${t.got} z ${t.total}.`);
}
const telAsk = () => TEL.asking = (TEL.asking ?? Promise.resolve()).catch(() => {}).then(async () => telAbsorb(await invoke('phone', { shown: IM.open && byPhone() })));
async function telPull() {
  if (TEL.polling) return;
  TEL.polling = true;
  try {
    do {
      await telAsk();
      if (byPhone()) camRender();
      camBadge();
      await new Promise(r => setTimeout(r, IM.open ? 400 : 1000));
    } while (IM.open && byPhone() || TEL.on);
  } catch (e) { showError(e); } finally { TEL.polling = false; }
}
const telDo = async (method, args) => { await invoke(method, args); await telAsk(); telPull(); };
/** Zaczyna czekać na telefon, o ile komputer nie jest zajęty aparatem. */
async function telStart() {
  if (TEL.on && !TEL.trip?.over || camBusy()) { telPull(); return telAsk(); }
  TEL.error = null; TEL.typed = false; TEL.aimed = '';
  try { await telDo('phone_open'); } catch (e) { TEL.error = String(e?.message ?? e); }
}
/** Telefon ma widzieć tę samą sesję, która jest wybrana w „Dokąd”. */
function telAim() {
  if (!byPhone() || !TEL.on || TEL.trip) return;
  const order = IM.fresh ? { target: null, place: IM.place, name: $('camName').value.trim() } : { target: camTarget()?.id ?? null, place: null, name: '' }, key = JSON.stringify(order);
  if (key === TEL.aimed) return;
  TEL.aimed = key;
  // o tym, co jest nie tak z nazwą, pisze już „Dokąd”
  invoke('phone_aim', order).catch(() => {});
}

function telScreen() {
  const t = TEL.trip;
  if (IM.screen === 'load' && t) return telLoad(t);
  if (camBusy()) return { eye: going() ? 'Trwa pobieranie z aparatu' : 'Aparat jest połączony', title: 'Najpierw rozłącz aparat', lead: 'Komputer korzysta teraz z Wi-Fi aparatu, więc telefon by go nie znalazł.', acts: going() ? camButton('from:cam', 'Wróć do pobierania', true) : IM.phase === 'closing' ? '' : camButton('leave', 'Rozłącz aparat', true) };
  if (TEL.error || TEL.on && !TEL.at) return { eye: 'Nie mogę odbierać zdjęć', title: 'Połącz komputer z siecią', lead: because(TEL.error) || 'Telefon i komputer muszą być w tej samej sieci domowej. Gdy sieć się pojawi, kod pokaże się tu sam.', acts: TEL.error ? camButton('from:tel', 'Spróbuj jeszcze raz', true) : '' };
  const how = [['Połącz telefon z tą samą siecią', TEL.net ? `Komputer jest w sieci „${esc(TEL.net)}”.` : 'Komputer i telefon muszą być w jednej sieci domowej.'], ['Skieruj na kod aparat telefonu', 'Otworzy się strona w przeglądarce.'], ['Wybierz zdjęcia i wyślij', 'Trafią prosto do sesji obok.']];
  const typed = TEL.typed && TEL.code ? `<p class="addr">Wpisz w przeglądarce telefonu <b>${TEL.at}</b>, a potem kod <b>${TEL.code}</b></p><p class="dim">Strona się nie otwiera? Wyłącz w telefonie dane komórkowe i VPN, nie używaj sieci dla gości, a w zaporze zezwól programowi na sieć prywatną.</p>` : `<button class="link" data-cam="typed">${TEL.typed ? 'Pokaż nowy kod' : 'Kod się nie skanuje?'}</button>`;
  return { eye: 'iPhone i Android, bez instalowania aplikacji', title: 'Zeskanuj kod telefonem', lead: '', acts: '',
    scan: `<div class="both"><div class="qr">${TEL.qr ?? ''}</div><ol class="how">${how.map(([a, b]) => `<li><div><b>${a}</b><span>${b}</span></div></li>`).join('')}</ol></div><div class="typed">${typed}</div>` };
}
function telLoad(t) {
  const busy = t.phones.filter(p => p[3]), run = t.over ? 'over' : t.run, part = t.got < t.total;
  const eye = run === 'going' ? busy.length > 1 ? `Odbieranie z ${busy.length} telefonów` : `Odbieranie z telefonu ${esc(busy[0][0])}` : run === 'halted' ? 'Telefon przerwał wysyłanie' : part && t.over ? 'Zakończono przed czasem' : 'Wszystko odebrane';
  const sum = `${photosWord(t.got)}, ${mb(t.bytes)}.`, notes = [t.had && `Już wcześniej w folderze: ${t.had}.`, t.skipped && `Pominięte, bo to nie JPG: ${t.skipped}.`, t.failed && `Nie udało się: ${t.failed}.`].filter(Boolean).join(' ');
  const lead = run === 'going' ? 'Nie musisz czekać na resztę. Kolejne zdjęcia dojdą w trakcie selekcji.' : run === 'halted' ? 'Odblokuj telefon i naciśnij na stronie „Wyślij resztę”. Wysłane zdjęcia są już w folderze.' : `${sum}${notes ? ' ' + notes : ''}`;
  const acts = `<button class="main" data-cam="cull"${t.got ? '' : ' disabled'}>Zacznij selekcję${icon('next')}</button>${t.over ? camButton('telmore', 'Odbierz następne') : camButton('telend', 'Zakończ odbieranie')}`;
  return { eye, title: t.name, lead, acts, rows: t.phones.map(([name, got, total]) => [name, got, total]), also: t.over || !TEL.qr ? '' : `<div class="qr">${TEL.qr}</div><p>Zeskanuj, żeby dołączyć kolejny telefon</p>` };
}
function telTape(t) {
  return t.tape.map(([n, name, state]) => ({ id: t.serial * 1e5 + n, cls: `t${state === 'now' ? ' now' : state === 'wait' ? ' wait' : ''}`,
    html: `${state === 'done' ? `<img alt="" src="http://photo.localhost/dthumb/${t.serial}/${n}?${B.stamp}">` : ''}<span class="under">${esc(name)}</span>${state === 'done' ? `<span class="ck on">${icon('keep')}</span>` : ''}` }));
}
/** Wyjście z ekranu. Gdy żaden telefon nie zaczął, nie ma po co dalej czekać. */
function telLeave() { if (TEL.on && !TEL.trip) telDo('phone_end').catch(showError); }

const TELACTS = {
  from: v => {
    if (v === 'cam' && byPhone()) telLeave();
    IM.from = v; IM.menu = false; IM.placed = null;
    try { localStorage.setItem('importFrom', v); } catch { /* bez zapisu działa do zamknięcia */ }
    if (v === 'cam') { IM.screen = going() || IM.queue?.run === 'halted' ? 'load' : 'connect'; return; }
    IM.screen = TEL.trip ? 'load' : 'connect';
    return telStart();
  },
  typed: () => { TEL.typed = true; return telDo('phone_code'); },
  telend: () => telDo('phone_end').then(() => { if (!TEL.trip) IM.screen = 'connect'; }),
  telmore: () => { IM.screen = 'connect'; TEL.trip = null; return telStart(); },
};

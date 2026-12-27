'use strict';
/**
 * Nadpisane zdjęcia: pytanie przed nadpisaniem, karta w Korekcie i powrót do oryginału, który program zachował
 * w ukrytym folderze obok zdjęć.
 */
let overReply = null, BACK = null;

/** Pyta przed nadpisaniem i pokazuje, co się stanie. Zwraca „over”, „copy” albo nic. */
function askOver(id) {
  const kept = L.found?.hidden, from = !!L.recipe && !kept, x = S.shots[id];
  $('overFrom').src = url(L.recipe ? 'rothumb' : 'othumb', id);
  $('overTo').src = $('lightPhoto').currentSrc || $('lightPhoto').src;
  $('overKept').textContent = from ? `Plik ${L.found.name}, zostaje bez zmian` : kept ? 'Dalej ukryty i bezpieczny' : `Ukryty i bezpieczny, ${mb(x.jpg.size)}`;
  $('overText').textContent = from ? 'Poprzednia wersja tej kopii trafi do Kosza Windows. Następne zmiany dalej powstają z oryginału, bez utraty jakości.'
    : 'Oryginału nie widać w bibliotece. Przywrócisz go w Korekcie, a następne efekty i style dalej powstają z niego, bez utraty jakości.';
  $('overBox').showModal();
  return new Promise(r => overReply = r);
}
function replyOver(v) { const r = overReply; overReply = null; if ($('overBox').open) $('overBox').close(); r?.(v); }
$('overYes').onclick = () => replyOver('over');
$('overCopy').onclick = () => replyOver('copy');
$('overNo').onclick = () => replyOver('');
$('overBox').addEventListener('close', () => { if (!$('overBox').open) replyOver(''); });

/** Karta nad suwakami: zdjęcie jest nadpisane, a jego oryginał nadal jest. */
function drawKept() {
  const on = !!L.found?.hidden;
  $('keptCard').hidden = !on;
  if (!on) return;
  const src = url('rothumb', L.id);
  if ($('keptPic').getAttribute('src') !== src) $('keptPic').src = src;
  $('keptBack').disabled = L.wait;
}
function openBack() {
  if (!L || L.wait) return;
  BACK = { id: L.id, keep: true };
  drawBack(); $('backBox').showModal();
}
function drawBack() { for (const b of $('backWays').children) b.setAttribute('aria-checked', String((b.dataset.way === 'keep') === BACK.keep)); }
async function sendBack() {
  const { id, keep } = BACK, turn = S.turn;
  $('backBox').close();
  closeLight();
  try {
    const r = await busy('Przywracam oryginał', () => invoke('original_back', { turn, id, keep }));
    if (turn !== S.turn) return;
    delete S.edits[id];
    renewShot(id, r.shot);
    if (r.copy) { S.shots.push(r.copy); changed(r.copy.id); }
    changed(id);
    await refresh();
    S.cur = id; topVersion(id);
    say(r.copy ? `Przywrócono oryginał ${S.shots[id].name}. Poprzedni wygląd jest w pliku ${r.copy_rel}.` : `Przywrócono oryginał ${S.shots[id].name}. Nadpisana wersja jest w Koszu Windows.`);
    render();
  } catch (e) { showError(e); }
}
$('keptBack').onclick = e => { e.stopPropagation(); openBack(); };
$('backBox').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b || !BACK) return;
  if (b.id === 'backNo') $('backBox').close();
  else if (b.id === 'backYes') sendBack();
  else if (b.dataset.way) { BACK.keep = b.dataset.way === 'keep'; drawBack(); }
});
/** Pod numerem `id` jest już inny plik, więc to, co program o nim wiedział, jest nieaktualne. */
function renewShot(id, shot) {
  S.shots[id] = { ...shot, edited: S.shots[id].edited };
  S.charts.delete(id);
  forgetLook(id);
  S.recipes.delete(id);
  delete S.from[id];
}

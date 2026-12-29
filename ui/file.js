/* Zapis zdjęcia z podglądu jako osobnego pliku: w miejscu wskazanym w oknie Windows. */

/** @type {{ id: number, turn: number, size: number[] | null } | null} */
let FB = null;
const FILE_NOTES = { jpg: 'Najlepsza jakość. Otworzy się wszędzie.', png: 'Bez żadnej straty jakości, ale plik jest największy.', webp: 'Bardzo dobra jakość i mniejszy plik, dobry na stronę internetową.' };

function openFile(id) {
  if (!S.shots[id]?.jpg) return;
  const mine = FB = { id, turn: S.turn, size: null };
  $('fileOf').textContent = `Zdjęcie ${S.shots[id].name} zapisze się tak, jak je widać, razem z poprawkami. Oryginał się nie zmieni.`;
  drawFile();
  $('fileBox').showModal();
  // rozmiar liczy silnik, bo zależy też od kadru i ramki
  invoke('photo_size', { turn: S.turn, id }).then(size => { if (FB === mine) { mine.size = size; drawFile(); $('fileGo').focus(); } }).catch(e => {
    report('rozmiar zdjęcia: ' + e);
    if (FB === mine) { mine.size = []; drawFile(); }
  });
}
/** Zdjęcia nie powiększamy, więc są tylko rozmiary mniejsze od niego. */
const fileSides = size => size?.length ? FILE_SIDES.filter(v => v < Math.max(...size)) : [];
/** Zapamiętany rozmiar może być za duży dla tego zdjęcia. Wtedy zostaje oryginalny. */
const fileSide = () => fileSides(FB.size).includes(S.fileSide) ? S.fileSide : 0;
function drawFile() {
  const { size } = FB, sides = fileSides(size), side = fileSide(), k = side ? side / Math.max(...size) : 1;
  for (const b of $('fileKind').children) b.setAttribute('aria-pressed', b.dataset.kind === S.fileKind);
  $('fileNote').textContent = FILE_NOTES[S.fileKind];
  $('fileSide').hidden = !sides.length;
  put($('fileSide'), [0, ...sides].map(v => `<button data-side="${v}" aria-pressed="${v === side}"${v ? ` title="Dłuższy bok ${v} punktów"` : ''}>${v || 'Oryginalny'}</button>`).join(''));
  $('fileSize').textContent = !size ? 'Sprawdzam rozmiar…' : !size.length ? 'Oryginalny' : `${size.map(v => Math.round(v * k)).join(' × ')} px${sides.length ? '' : ', oryginalny'}`;
  $('fileGo').disabled = !size;
}
async function saveFile() {
  const { id, turn } = FB, order = { turn, id, kind: S.fileKind, side: fileSide() };
  $('fileBox').close();
  try {
    const r = await busy('Zapisuję zdjęcie', () => invoke('photo_save', order));
    if (!r) return;
    say(`Zapisano ${r.name}, ${mb(r.bytes)}. Folder: ${r.folder}.`, 'Pokaż plik', () => invoke('export_show').catch(showError));
    note();
  } catch (e) { showError(e); }
}
$('fileBox').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b || !FB) return;
  if (b.id === 'fileNo') return $('fileBox').close();
  if (b.id === 'fileGo') return saveFile();
  if (b.dataset.kind) S.fileKind = b.dataset.kind;
  if (b.dataset.side) S.fileSide = +b.dataset.side;
  remember(); drawFile();
});
$('fileBox').addEventListener('close', () => { if (!$('fileBox').open) FB = null; });

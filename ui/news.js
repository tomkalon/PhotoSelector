'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.17.0',
  items: [
    { title: 'Twarze z całej serii', text: 'Buzia obok przycisku „Odrzuć” otwiera okno z twarzami. Wiersz to zdjęcie, kolumna to osoba, a czerwona ramka to zamknięte oczy. Zdjęcie zostawisz albo odrzucisz od razu w tym oknie.', pics: [['twarze', '']] },
    { title: 'Liczy dopiero na życzenie', text: 'Program szuka twarzy, gdy otworzysz okno, więc ocenianie nie jest wolniejsze. Kropka przy buzi mówi, że ktoś może mieć zamknięte oczy. Zdjęcia nie wychodzą z komputera.', pics: [['buzia', '']] },
    { title: 'Pięć nowych LUT-ów do RAW-ów', text: 'Rosa na krajobraz, Szlak na ludzi w lesie i w górach, Miód na ciepłe światło, Pamiątka w stylu dawnej odbitki i czarno-biały Grafit. Na obrazku jest rysunek przepuszczony przez te LUT-y.', pics: [['luty-raw', '']] },
  ],
};
/** Po aktualizacji z wersji `old`. Nowy użytkownik nie potrzebuje listy zmian. */
function showNews(old) {
  if (!old || S.version !== NEWS.version || old === S.version || localStorage.getItem('news') === NEWS.version) return;
  $('newsTitle').textContent = `Co nowego w ${NEWS.version}`;
  $('newsAll').innerHTML = NEWS.items.map(x => `<section><h3>${esc(x.title)}</h3><p>${esc(x.text)}</p>${x.pics.length ? `<div class="show${x.pics.length > 1 ? ' pair' : ''}">${x.pics.map(([f, t]) => `<figure><img alt="${esc(t || x.title)}" src="news/${f}.webp">${t ? `<figcaption>${esc(t)}</figcaption>` : ''}</figure>`).join('')}</div>` : ''}</section>`).join('');
  $('newsBox').showModal();
  $('newsAll').scrollTop = 0;
}
$('newsClose').onclick = () => $('newsBox').close();
// dopiero zamknięte okienko uznajemy za przeczytane
$('newsBox').addEventListener('close', () => { if (!$('newsBox').open) localStorage.setItem('news', NEWS.version); });

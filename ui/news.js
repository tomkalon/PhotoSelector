'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.12.2',
  items: [
    { title: 'Oryginał zawsze zostaje', text: 'Nadpisane zdjęcie ma teraz swój oryginał w ukrytym folderze obok. W Korekcie jest przycisk „Przywróć oryginał”.', pics: [['nadpisane', 'Nadpisane zdjęcie'], ['przywrocone', 'Po przywróceniu']] },
    { title: 'Nowy znak wodny zamiast drugiego', text: 'Program pokazuje, które zdjęcia mają już znak, i podmienia stary na nowy. Gdy się pomyli, poprawisz go sam. „Wybrane” zaczynają się teraz bez zaznaczonych zdjęć.', pics: [['znak-stary', 'Było'], ['znak-nowy', 'Jest']] },
    { title: 'Własne presety łatwiej zmienić', text: 'Zmiany w presecie zapiszesz jednym kliknięciem i możesz to cofnąć. „Kopiuj…” robi z nich nowy preset w wybranym folderze.', pics: [['preset-zmiana', 'Zapisz albo cofnij zmiany'], ['preset-kopia', 'Zrób kopię']] },
    { title: 'Kopiowanie w dowolne miejsce', text: 'Zdjęcia skopiujesz do każdego folderu na komputerze albo na pendrive. Program pamięta ostatnio używane miejsca.', pics: [['inne-miejsce', '']] },
    { title: 'Usuń oryginały', text: 'W bibliotece, pod „Więcej” przy sesji. Lista pokazuje, co zostanie po każdym oryginale. Zapisane ustawienia najpierw stają się gotowym plikiem.', pics: [['oryginaly', '']] },
    { title: 'Porządek w Korekcie', text: 'LUT-y i presety są obok siebie, pod nimi efekty i tło. Wczytywanie i zapisywanie jest pod małym plusem.', pics: [['polki', '']] },
  ],
};
/** Po aktualizacji z wersji `old`. Nowy użytkownik nie potrzebuje listy zmian. */
function showNews(old) {
  if (!old || S.version !== NEWS.version || old === S.version || localStorage.getItem('news') === NEWS.version) return;
  $('newsTitle').textContent = `Co nowego w ${NEWS.version}`;
  $('newsAll').innerHTML = NEWS.items.map(x => `<section><h3>${esc(x.title)}</h3><p>${esc(x.text)}</p><div class="show${x.pics.length > 1 ? ' pair' : ''}">${x.pics.map(([f, t]) => `<figure><img alt="${esc(t || x.title)}" src="news/${f}.webp">${t ? `<figcaption>${esc(t)}</figcaption>` : ''}</figure>`).join('')}</div></section>`).join('');
  $('newsBox').showModal();
  $('newsAll').scrollTop = 0;
}
$('newsClose').onclick = () => $('newsBox').close();
// dopiero zamknięte okienko uznajemy za przeczytane
$('newsBox').addEventListener('close', () => { if (!$('newsBox').open) localStorage.setItem('news', NEWS.version); });

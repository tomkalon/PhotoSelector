'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.13.1',
  items: [
    { title: 'Całe nazwy w menu', text: 'Menu rozszerza się do najdłuższej nazwy. Wcześniej długie nazwy obiektywów w filtrach wchodziły na sąsiednią kolumnę.', pics: [['menu-przed', 'Przed'], ['menu-po', 'Po']] },
    { title: 'Objaśnienia przy znaku wodnym', text: 'Najedź na znak zapytania, a dowiesz się, do czego służy dane ustawienie.', pics: [['znak-dwa', 'Dwa znaki'], ['znak-pod', 'Cień, obrys i tło']] },
    { title: 'Kolaż ze zdjęć, od wersji 0.13.0', text: 'Zaznacz zdjęcia w bibliotece i naciśnij „Zrób kolaż”. Program sam je ułoży, a każde możesz przesunąć, obrócić i przyciąć.', pics: [['kolaz-rozrzucony', 'Rozrzucone'], ['kolaz-obok', 'Obok siebie']] },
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

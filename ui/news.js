'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.13.4',
  items: [
    { title: 'Papier z bliska', text: 'Włókna i drzazgi wyglądają jak prawdziwe. Brzeg wydrukowanego zdjęcia jest miękki, a papier widać też na nim samym.', pics: [['brzeg-przed', 'Przed'], ['brzeg-po', 'Teraz']] },
    { title: 'Nadruk albo odbitka', text: 'Bez ramki zdjęcie jest wydrukowane na papierze. Z ramką leży na nim i rzuca cień.', pics: [['nadruk', 'Bez ramki'], ['odbitka', 'Z ramką']] },
    { title: 'Własny krój podpisu', text: 'Enter zaczyna nowy wiersz, a przyciski przy polu dają pogrubienie, kursywę i trzy wielkości liter, także w zaznaczeniu. Nowy suwak zmienia odstęp między wierszami.', pics: [['podpis-przed', 'Przed'], ['podpis-po', 'Teraz']] },
    { title: 'Szybsza biblioteka', text: 'Nowe JPG z aparatu Fuji widać prawie od razu, bo program zaczyna od podglądu zapisanego przez aparat. Dokładne miniatury robi w tle.', pics: [] },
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

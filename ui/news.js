'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.18.0',
  items: [
    { title: 'Wszystkie serie w jednym oknie', text: 'Okrągły przycisk nad listą serii otwiera okno, z którego jednym kliknięciem przejdziesz do dowolnej serii. Ustawisz w nim kolejność i wielkość kafelków, a z boku wysuniesz daty z postępem przeglądania. Program zapamięta te ustawienia.', pics: [['serie-przycisk', 'Przycisk nad listą serii'], ['serie-okno', 'Okno z wysuniętymi datami']] },
    { title: 'Ctrl zmienia lupkę na plus', text: 'Na powiększonym zdjęciu od razu widać, co zrobi klik: minus wraca do całości, a plus z wciśniętym Ctrl powiększa dalej.', pics: [['lupka-bez', 'Zwykły klik'], ['lupka-ctrl', 'Z wciśniętym Ctrl']] },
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

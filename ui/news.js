'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.14.1',
  items: [
    { title: 'Stara ramka', text: 'Efekt „Ramka” ma dwa nowe suwaki: „Starość” i „Pożółkłe brzegi”. Starzeje się tylko papier ramki, a zdjęcie zostaje bez zmian.', pics: [['ramka-nowa', 'Nowa'], ['ramka-stara', 'Stara']] },
    { title: 'Lekki obrót na papierze', text: 'W „Papierze” zdjęcie można przekręcić do 5° w każdą stronę, a kartka pod nim leży prosto.', pics: [['papier-prosto', 'Prosto'], ['papier-obrot', 'Obrót 3°']] },
    { title: 'Zdejmij papier', text: 'Gdy zdjęcie ma pod sobą i papier, i tło, w „Tle” zdejmiesz sam papier jednym przyciskiem.', pics: [['zdejmij-papier', '']] },
    { title: 'Większy wybór z AI', text: '„Wybierz na sociale z AI” wybiera teraz do 200 zdjęć, a liczbę możesz wpisać. Powyżej 20 zdjęć AI układa album, a nie jeden wpis.', pics: [['ai-ile', '']] },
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

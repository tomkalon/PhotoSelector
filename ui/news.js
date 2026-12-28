'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.13.2',
  items: [
    { title: 'Podpis pod zdjęciem', text: 'Tytuł i autor wydrukowane literami jak ze starej książki. W Korekcie, na półce „Podpis”, wybierzesz jeden z pięciu układów, wielkość liter i odstęp.', pics: [['podpis-ksiazka', 'Książka'], ['podpis-pocztowka', 'Pocztówka']] },
    { title: 'Wydruk na papierze i osobne tło', text: 'Na nowej półce „Papier” zdjęcie jest częścią strony i nie ma cienia. „Tło” to miejsce, na którym ta strona albo odbitka leży. Kartki w linie nie da się już wybrać, a zapisane na niej zdjęcia zostają bez zmian.', pics: [['papier-druk', 'Papier'], ['papier-na-tle', 'Papier na tle']] },
    { title: 'Papier jak z encyklopedii', text: 'Kredowy, zwykły, kremowy i drzewny. Starość, brud i zagięcia mają osobne suwaki.', pics: [['papier-nowy', 'Nowy'], ['papier-stary', 'Stary i zabrudzony']] },
    { title: 'Zagięcia wzdłuż brzegów', text: '„Stara kartka” ma nowe, popękane zagięcia. Mogą wychodzić z brzegu i do niego wracać, a zdjęcie można też złożyć na pół albo na cztery.', pics: [['zagiecia-srodek', 'Róg i środek'], ['zagiecia-brzegi', 'Wzdłuż brzegów']] },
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

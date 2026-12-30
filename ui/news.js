'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.16.0',
  items: [
    { title: 'Import z Nikona', text: 'Zdjęcia z Nikona wejdą prosto do programu, bez kabla i bez aplikacji Nikona. Sprawdzony jest model Z5II. JPG i RAW łączą się w pary także wtedy, gdy leżą na osobnych kartach.', pics: [['nikon-wybor', '']] },
    { title: 'Dwie drogi połączenia', text: 'Domowa sieć jest szybsza i nie odcina internetu. Za pierwszym razem trzeba tylko porównać kod. Wi-Fi aparatu działa wszędzie, także poza domem. Jego hasło program zapamiętuje i trzyma zaszyfrowane.', pics: [['nikon-kod', 'Domowa sieć'], ['nikon-haslo', 'Wi-Fi aparatu']] },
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

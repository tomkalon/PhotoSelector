'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.14.0',
  items: [
    { title: 'Korekta na RAW-ie', text: 'Gdy w JPG brakuje szczegółów, a obok jest RAW, przełącz się na niego pod zdjęciem. Zaczynasz od czystego RAW-a albo od kolorów z aparatu, a „Obok siebie” porównuje go z JPG. RAW ma własne LUT-y, a jego plik się nie zmienia.', pics: [['raw', '']] },
    { title: 'Nowe presety: Natura', text: 'Trzy presety na zieleń i ciepłe światło: „Po deszczu”, „Letnia łąka” i „Ostatnie słońce”.', pics: [['natura-przed', 'Przed'], ['natura-las', 'Po deszczu']] },
    { title: 'Nowe presety: Street', text: 'Dwa presety na miasto. Wcześniejsze presety są teraz w folderze „Retro”.', pics: [['street-rdza', 'Dworzec'], ['street-poludnie', 'Targ w słońcu']] },
    { title: 'Zapis jako plik', text: 'Przycisk z dyskietką nad zdjęciem (klawisz D) zapisuje je jako JPG, PNG albo WebP, z poprawkami i znakiem wodnym. Program pamięta ostatni folder.', pics: [['dyskietka', '']] },
    { title: 'Recipe z aparatu', text: 'Panel informacji pokazuje ustawienia zdjęcia z Fuji, na przykład symulację filmu i ziarno.', pics: [['recipe', '']] },
    { title: 'Znak wodny w Korekcie', text: 'Podgląd Światła, Koloru i Efektów pokazuje teraz znak wodny, tak jak zapisany plik.', pics: [] },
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

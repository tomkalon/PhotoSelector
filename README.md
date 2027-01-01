# Gemma PhotoSelector

Biblioteka i selekcja zdjęć JPG + RAW (RAF, NEF, ARW) na Windows. Łączy pliki w pary, układa podobne zdjęcia
w serie od najlepszego do najsłabszego i przenosi odrzucone pary do Kosza.

- `core/` – silnik: metadane, parowanie, ocena, serie, pamięć podręczna, Kosz
- `app/` – okno (Tauri 2)
- `camera/` – import z aparatów Fujifilm ([opis](camera/PROTOKOL.md)) i Nikon ([opis](camera/NIKON.md))
- `phone/` – odbieranie zdjęć z telefonu przez domowe Wi-Fi: kod QR, mały serwer i strona, którą otwiera telefon
- `ui/` – interfejs, zwykły HTML/CSS/JS bez kroku budowania
- `store/` – paczka do Sklepu Microsoft

## Biblioteka

To ekran startowy. **Dodaj folder** wskazuje miejsce, w którym trzymasz zdjęcia, także na dysku zewnętrznym.
Program tylko je czyta: pliki zostają tam, gdzie są, a biblioteka odzwierciedla prawdziwe foldery.
Sesja to jeden folder ze zdjęciami razem z podfolderami JPG i RAW. Para JPG + RAW jest jednym ujęciem.

JPG ze złą końcówką (`.png`, `.webp`, `.heic`, `.jfif`, `.jpe`), na przykład zapisany ze strony internetowej, program poznaje
po zawartości i traktuje jak każdy inny JPG. Prawdziwych plików PNG, WebP i HEIC nie pokazuje, a gdy w dodawanym folderze
są tylko takie, mówi o tym.

- **Sesje**: największa jest ostatnia niedokończona selekcja, z przyciskiem **Kontynuuj**. Przełącznik u góry
  zmienia układ: **Scena** pokazuje jedną sesję na całe okno, a **Oś czasu** wszystkie naraz, z listą miesięcy,
  nazw albo folderów po lewej.
- **Wszystkie zdjęcia**: zdjęcia ze wszystkich sesji. Kliknięcie otwiera duży podgląd, strzałki idą po wynikach
  filtra, a **Otwórz w selekcji** prowadzi do sesji od tego zdjęcia.
- **Ulubione**: zdjęcia i sesje z serduszkiem.
- **Okładka sesji**: program dobiera ją sam. Żeby wybrać własną, naciśnij **Zmień okładkę** na kafelku albo
  pod **Więcej** na scenie sesji i kliknij zdjęcie. W selekcji i w podglądzie zdjęcia robi to klawisz **O**.
  **Dobieraj automatycznie** przywraca wybór programu.

Para JPG + RAW to zawsze jedno zdjęcie, pokazywane z JPG. **Pokazuj zdjęcia** w ustawieniach i pod **Więcej** ma trzy
możliwości, wspólne dla biblioteki i selekcji:

- **Tylko JPG** (domyślnie): RAW-y, które nie mają JPG, są ukryte. Widać je tylko wtedy, gdy mają oznaczenie „Do edycji”
  albo „Zostaje” lub gdy w folderze są same RAW-y. W selekcji wszystkie są w zakładce **RAW bez JPG**.
- **Tylko z RAW**: zdjęcia, które mają RAW.
- **Wszystkie**: także RAW-y bez JPG.

Filtry łączą się ze sobą, a włączone zawsze widać. Pod **Więcej** są data, obiektyw i ocena. Ocenę mają zdjęcia
z sesji otwartych już w selekcji. Strzałka przy nazwie folderu albo **Esc** wraca z selekcji do biblioteki.

Klawisze: **1**, **2**, **3** zmieniają widok, strzałki chodzą po zdjęciach, **Enter** otwiera, **spacja** zaznacza,
**H** dodaje do ulubionych, **Ctrl+A** zaznacza wszystko, **Esc** cofa.

### Dodawanie do folderu

Kółko w rogu zdjęcia zaznacza je, a **Shift** zaznacza zakres. **Dodaj do folderu** tworzy nowy folder albo używa
istniejącego. Domyślnie zdjęcia są przenoszone, można też wybrać kopiowanie.

- JPG, RAW i plik XMP idą razem. Gdy czegoś nie da się przenieść, całe ujęcie zostaje na miejscu.
- Nic nie jest nadpisywane. Przy zajętej nazwie całe ujęcie dostaje dopisek ` (2)`.
- Zdjęcia, które już są w wybranym folderze, program pomija.
- Oznaczenia, oceny i serduszka idą za zdjęciem.
- **Cofnij** przywraca zdjęcia na dawne miejsca, a kopie przenosi do Kosza. Działa do zamknięcia komunikatu.

**Inne miejsce** kopiuje zdjęcia do dowolnego folderu na komputerze albo na pendrivie. Folder wybierasz w okienku Windows,
a ostatnio używane są pod ręką. To zawsze jest kopia: zdjęcia zostają też w bibliotece, a oznaczenia i oceny nie idą za nimi.
Plik, który już tam jest, program pomija.

**Katalog główny** w ustawieniach to folder, w którym domyślnie powstają nowe sesje, także z aparatu i telefonu. Trafia też na listę
folderów biblioteki. Przy każdej sesji można nadal wybrać inne miejsce.

Gdy dysk jest odłączony, jego sesje widać dalej, ale nie można ich otworzyć do selekcji ani przenosić.
Tak samo jest z sesjami z folderu, którego już nie ma. Mają wtedy napis **Brak folderu**.

### Zmiany zrobione poza programem

Gdy przeniesiesz zdjęcia albo zmienisz nazwę folderu w Eksploratorze, biblioteka przy starcie i po odświeżeniu
odszuka je w swoich folderach i zapyta, czy przypisać im dotychczasowe oznaczenia i ulubione. **Zobacz** pokazuje,
skąd i dokąd trafiły. Program zmienia tylko własne zapisy, a pliki zostają tam, gdzie są.

- Zdjęcie rozpoznaje po nazwie pliku, rozmiarze i dacie zmiany. Plik zmieniony lub przemianowany się nie odnajdzie.
- Nowe miejsce musi leżeć w folderze dodanym do biblioteki. Gdy przeniesiesz cały folder główny, dodaj go od nowa.
- Kopii, która leżała gdzie indziej już wcześniej, nie traktuje jako przeniesionego zdjęcia. Gdy pasuje kilka
  miejsc naraz, zdjęcie pomija.
- **Nie teraz** odkłada pytanie do następnego uruchomienia, a **Nie przypisuj** kończy sprawę tych zdjęć.
- Przeniesienia zrobione przed pierwszym uruchomieniem biblioteki pozostają nierozpoznane, z wyjątkiem „Do edycji”.

## Import z aparatu

Przycisk **Importuj** w nagłówku biblioteki, a potem **Z aparatu**, pobiera zdjęcia z aparatu bez kabla i bez wyjmowania karty.
Markę wybiera się na ekranie połączenia. Działają Fujifilm, sprawdzony na X-S20, i Nikon, sprawdzony na Z5II.

**Fujifilm.** Aparat musi być wcześniej sparowany z Windows przez Bluetooth. **Połącz przez Bluetooth** szuka aparatu
i przechodzi na jego Wi-Fi. Gdy komputer nie ma kabla, na ten czas znika internet. Aparat może poprosić o zgodę na swoim ekranie.

**Nikon** ma dwie drogi:

- **Domowa sieć**: w aparacie **Menu sieciowe**, **Połącz z komputerem**, i ta sama sieć, w której jest komputer.
  Internet działa cały czas. Za pierwszym razem aparat i program pokażą kod. Gdy jest taki sam, potwierdza się go w programie.
  Aparat podaje w tej sieci tylko numery zdjęć, więc początek nazwy, na przykład `DSC` albo `NIK`, wpisuje się w programie.
- **Wi-Fi aparatu**: w aparacie **Połącz z urz. intelig.**, **Połączenie Wi-Fi**. Sieć wybiera się z listy, a hasło przepisuje
  z ekranu. Na czas pobierania internet może nie działać. Aparat podaje pełne nazwy, a program zapamiętuje ich początek.

Zdjęcia z obu kart są na jednej liście. JPG i RAW łączą się w parę także wtedy, gdy leżą na osobnych kartach, a kopia tego
samego zdjęcia z drugiej karty jest pomijana. Filmy też.

Dalej jest tak samo dla obu marek:

1. Na liście są tylko JPG-i, od najnowszych. Filtry to **Nowe**, **Wszystkie** i **Brakuje RAW**.
   Zdjęcia, które masz już w bibliotece albo wcześniej usunąłeś, są podpisane.
2. Format jest jeden dla całej kolejki: **JPG**, **RAW** albo **JPG + RAW**. Pliki trafiają do nowej sesji
   albo do istniejącej. Przy obu formatach najpierw idą JPG-i.
   Nazwę nowej sesji program podpowiada z dzisiejszej daty, od roku: `2027-01-01`. Można ją zmienić.
3. **Brakuje RAW** dogrywa RAW-y do zdjęć, które zostały po selekcji. Każdy trafia do sesji swojego JPG.

- Nic nie jest nadpisywane, a z aparatu nic nie jest kasowane.
- Przerwane pobieranie można dokończyć, dopóki program jest otwarty. Pobierze tylko brakujące pliki.
- Po pobraniu całej kolejki program rozłącza aparat i wraca do poprzedniej sieci Wi-Fi.
- Nazwę i hasło Wi-Fi Nikona program zapamiętuje po udanym połączeniu, zaszyfrowane przez Windows (DPAPI). Odczyta je tylko
  to samo konto na tym samym komputerze, a **Zapomnij** na ekranie połączenia je usuwa. Dla Fujifilm nic nie jest zapisywane.

## Zdjęcia z telefonu

**Importuj**, a potem **Z telefonu**. Bez instalowania aplikacji, w zwykłej przeglądarce telefonu.
Sprawdzone na Androidzie. iPhone powinien działać tak samo, ale nie był jeszcze sprawdzony.

1. Wybierz obok, dokąd zapisać zdjęcia: do nowej sesji albo do istniejącej.
2. Zeskanuj kod aparatem telefonu. Otworzy się strona, na której wybierasz zdjęcia i naciskasz **Wyślij**.
3. **Zacznij selekcję** działa już od pierwszego zdjęcia. Reszta dojdzie w trakcie. Zeskanowanie małego kodu dołącza kolejny telefon.

- Telefon musi widzieć komputer w sieci lokalnej, najprościej przez ten sam router. Komputer może być podłączony kablem.
  Sieć dla gości, dane komórkowe i VPN zwykle to uniemożliwiają. Internet nie jest potrzebny.
- Przy pierwszym użyciu Windows albo program antywirusowy może zapytać o dostęp do sieci. Zezwól dla sieci prywatnych.
- Gdy kod się nie skanuje, można wpisać w telefonie adres i cztery cyfry z ekranu.
- Zdjęcia przychodzą w pełnym rozmiarze i z datą. Telefon zwykle nie podaje prawdziwej nazwy pliku, więc zdjęcie dostaje nazwę
  z daty zrobienia, na przykład `2026-12-22_19-16-05.jpg`. Położenie GPS przeglądarki zwykle usuwają.
- Program przyjmuje tylko JPG. Inne pliki, na przykład zrzuty ekranu PNG, strona pomija i o tym mówi.
- Po przerwie telefon wysyła tylko brakujące zdjęcia. Tego samego zdjęcia program nie zapisuje drugi raz, a niczego nie nadpisuje.
- Zdjęcia idą prosto na komputer, bez pośrednictwa internetu i bez szyfrowania, więc używaj zaufanej sieci.
  Adres z kodu jest losowy i działa tylko do zamknięcia programu. Odbieranie wyłącza **Zakończ odbieranie**, a poza ekranem
  importu także 10 minut bez zdjęć.

## Jak porównać zdjęcia

Miniatury pokazują całe zdjęcie. **Ramka** mówi o decyzji: zielona to „Zostaje”, niebieska „Do edycji”, czerwona „Odrzucone”,
a bez koloru zdjęcie czeka na decyzję. **Pasek** pod zdjęciem mówi, co to za plik: biały to oryginał, fioletowy zapisana korekta
(albo kadr, albo kopia ze znakiem), a żółty korekta, której nie zapisano jeszcze do pliku.

W widoku **Seria** wybrane zdjęcie jest duże i widoczne w całości, a reszta serii układa się obok.
Kliknięcie małego zdjęcia zamienia je na duże.
Panel oceny pokazuje punkty, uzasadnienie i histogram, a po przewinięciu także datę, obiektyw, pliki
ze ścieżką folderu i pomiary, których nie ma w ocenie. Przy zdjęciach z aparatów Fujifilm jest też **Recipe z aparatu**: symulacja filmu,
balans bieli, ziarno i reszta ustawień. Program czyta je dopiero po otwarciu zdjęcia i zapamiętuje. **Pokaż w folderze** otwiera folder w Eksploratorze
z zaznaczonym zdjęciem.

Gdy panel jest mały, widać w nim sam skrót. Okrągły przycisk w jego rogu otwiera wszystko **w oknie**, które
można przesuwać za górny pasek i powiększać za prawy dolny róg. Zdjęcia zajmują wtedy miejsce panelu.
**Przypnij** odkłada go z powrotem. Program pamięta położenie i wielkość okna.

Okrągły przycisk nad listą serii otwiera **okno ze wszystkimi seriami**. Kafelek to cała seria, a kliknięcie do niej przechodzi.
Kolejność: czas, nazwa, najlepsza ocena albo najpierw nieprzejrzane, każda także odwrotnie. Suwak zmienia wielkość kafelków,
od 3 do 10 w rzędzie. Przycisk z lewej wysuwa daty: przy każdej jest liczba serii i postęp, a kliknięcie zostawia tylko ten dzień.
Program pamięta kolejność, wielkość i to, czy daty są wysunięte. Strzałki chodzą po kafelkach, **Enter** otwiera serię, a **Esc** zamyka okno.

W widoku **Porównaj** A to wybrane ujęcie, a B pierwsze z pozostałych według sortowania, najlepiej
jeszcze nieodrzucone. Kliknięcie małego zdjęcia wstawia je na miejsce B.
Na zdjęciach nic nie leży: nazwa jest nad każdym z nich, a pod nim decyzja (zostaw, do edycji, odrzuć) i jego
poprawki. Mały znaczek przy A i B mówi, które zdjęcie to oryginał, a które korekta, kadr albo kopia ze znakiem wodnym. Ma te same
kolory co paski na małych zdjęciach i zostaje także po wyłączeniu napisów. Pełną nazwę pokazuje po najechaniu.
Pokazuje się tylko w seriach, w których jest jakaś korekta. Na miejsce odrzuconego B wchodzi następne. Klawisze działają na A. Panel podaje raz to, co wspólne,
a różnice w dwóch kolumnach. Zdjęcia pionowe mają panel z boku, a poziome pod spodem. Kliknij duże zdjęcie
lub naciśnij **P**, aby porównać ten sam fragment w powiększeniu 100%. **Ctrl + klik** powiększa dalej, do 200% i 400%,
a zwykły klik wraca do całego zdjęcia. Z wciśniętym Ctrl kursor zmienia się na lupkę z plusem. Małe zdjęcie, które w 100% byłoby mniejsze niż w oknie, od razu powiększa się bardziej.

Okrągły przycisk w rogu listy małych zdjęć otwiera ją **w oknie**, tak samo jak panel oceny. Są w nim wszystkie
zdjęcia serii, także A i B, a każde ma swoje stałe miejsce. Suwak na górnym pasku ustawia ich wielkość, a większe okno też je powiększa.
Obok wybiera się kolejność: wersje razem, najlepsza ocena, najpierw oryginały albo korekty, czas lub nazwa.
Strzałki idą po zdjęciach w tej samej kolejności. Program pamięta wielkość i kolejność.

Narzędzia na dużym zdjęciu: powiększenie, mapa ostrości (im większa kropka, tym ostrzejszy fragment),
linie kompozycji, kadrowanie, światło, kolor i znak wodny. Przycisk **i** (klawisz **I**) chowa i pokazuje
napisy na zdjęciach. Bez nich decyzja zostaje jako małe kółko.

Przy liniach kompozycji białe kółko pokazuje, gdzie program widzi temat zdjęcia.

**Dyskietka** (klawisz **D**) zapisuje zdjęcie razem z poprawkami jako osobny plik JPG, PNG albo WebP.
Miejsce wybiera się w oknie Windows, które zaczyna od ostatnio użytego folderu. Do wyboru są tylko rozmiary mniejsze od zdjęcia. Oryginał się nie zmienia.

Nad listą serii są ikony składowych oceny, sposób łączenia zdjęć w serie (ścisłe, zwykłe, luźne)
i kolejność. Nazwa ikony pojawia się po najechaniu. Skróty klawiszowe, filtr serii i dziennik są
w ustawieniach po prawej u góry. Program pamięta ustawienia między uruchomieniami, a **Przywróć
domyślne** cofa wszystkie naraz.

Sposób łączenia w serie:

- **ścisłe**: prawie identyczne zdjęcia, do 10 sekund przerwy,
- **zwykłe**: ta sama scena, także przy lekko przesuniętym kadrze, do 45 sekund przerwy,
- **luźne**: ta sama scena także po zmianie kadru lub zbliżeniu, do 3 minut przerwy.

Okno otwiera się zmaksymalizowane. Przycisk obok ustawień lub **F11** włącza pełny ekran.

| Wskaźnik | Co oznacza |
|---|---|
| Ostrość | Ilość drobnych detali w kontrastowych fragmentach. Silnik porównuje trzy skale i szacuje wpływ ziarna. Ostre tło może podnieść wynik nawet przy nieostrym głównym obiekcie. Małe pliki, na przykład pobrane z Facebooka, są mierzone w tej samej skali co duże, więc samo zmniejszenie nie podnosi oceny. Kadr zrobiony w programie zachowuje ocenę całego zdjęcia. |
| Twarze | Średnia ostrość głównych osób, najwyżej dwunastu. Pojawia się, gdy program znajdzie dość duże twarze. |
| Ekspozycja | 100 punktów, gdy korekta światła nie zmieniłaby ekspozycji. Każdy brakujący albo nadmiarowy 1 EV to 20 punktów mniej, a przepalenia i czernie odejmują dalsze. Gdy są twarze, liczy się głównie ich jasność. Panel pokazuje też, jaki procent obrazu stanowią te obszary. |
| Szum σ | Szacunkowe wahania jasności na gładkich powierzchniach w skali 0–255. Mniejsza wartość oznacza mniej widocznego szumu. |
| Kadr | Zaczyna od 100 punktów i odejmuje je za przechył (5 za stopień, najwyżej 25) oraz za twarze ucięte, zbyt blisko brzegu lub przy samym dole. Przechył da się zmierzyć tylko wtedy, gdy w kadrze są wyraźne piony lub horyzont. |
| Kompozycja | Jak blisko linii wybranego wzorca leży główny temat: trójpodział, złoty podział, centralna albo automatycznie lepsza z dwóch: trójpodziału i centralnej. Temat to twarze, a bez nich najbardziej wyrazisty fragment. Korekta o tych samych wymiarach co oryginał ma ten sam kadr, więc dostaje tyle samo punktów. |
| Czystość | Ten sam pomiar szumu przeliczony na punkty według wzoru `600 / (6 + σ)`. Dla σ = 0 to 100 punktów, dla σ = 6 to 50. |

Pytajnik przy każdej mierze w panelu oceny otwiera krótkie wyjaśnienie, a przy kompozycji także to, gdzie leży temat tego zdjęcia.

Każdą składową oceny można włączyć i wyłączyć osobno. Wagi włączonych są przeliczane tak, by dawały 100%:

| Składowa | Waga | Domyślnie |
|---|---|---|
| Ostrość i twarze | 60 | włączone |
| Ekspozycja | 20 | włączona |
| Szum (czystość) | 20 | wyłączony |
| Kadr | 15 | wyłączony |
| Kompozycja | 15 | wyłączona |

Domyślnie daje to **75% ostrości i 25% ekspozycji**. Na zdjęciach z twarzami 60% oceny ostrości
to ostrość twarzy, a 40% ostrość całego kadru. Gdy składowej nie da się zmierzyć, na przykład szumu
bez gładkich fragmentów, zdjęcie jest oceniane według pozostałych.
Kolejność **najmniejszy szum** działa niezależnie od wag.
Ujęcia bez pomiaru trafiają wtedy na koniec.

Analiza dotyczy JPG lub osadzonego podglądu JPG z RAW-a. Kompresja, faktura,
odszumianie i ziarno wpływają na wynik. Najlepiej porównywać podobne kadry.

W kopiach z efektami oceniane jest samo zdjęcie: ramka jest pomijana, kurz i rysy nie podnoszą ostrości, a dodane ziarno
obniża czystość. Kopie zapisane przed 0.10.2 program porównuje w tym celu z oryginałem z tego samego folderu.
Po aktualizacji silnik jednorazowo przeliczy oceny przy otwieraniu zdjęć.

Napis **Oczy 2/5** na miniaturze ostrzega, że dwie z pięciu osób mogą mieć zamknięte oczy.
Spojrzenie w dół, na przykład w nuty, i mocno zmrużone oczy mogą go zmylić, więc ostrzeżenie nie
zmienia punktów. Oczy w małych twarzach pomija, bo tam zwykle się myli. Twarze są wykrywane na tym komputerze, bez wysyłania zdjęć.

### Twarze z serii

Buzia obok przycisku **Odrzuć** otwiera okno z twarzami. Każdy wiersz to jedno zdjęcie z serii, a każda kolumna to jedna osoba.

- Czerwona ramka to zamknięte oczy: zgadzają się co do tego dwa modele. Żółta to „może”, czyli podejrzewa to tylko jeden z nich. Z lewej widać, ile osób ma oczy otwarte.
- Kliknięcie twarzy pokazuje to zdjęcie, a przyciski z prawej od razu je zostawiają albo odrzucają.
- Kropka przy buzi mówi, że na wybranym zdjęciu ktoś może mieć zamknięte oczy. Gdy w serii nie ma twarzy, buzia jest wyszarzona.
- Program szuka twarzy dopiero po otwarciu okna i nie zapisuje ich na dysku. Po uruchomieniu okno jest zawsze zamknięte.
- Program nie rozpoznaje, kto jest kim. Łączy twarze po miejscu i wielkości, więc gdy ludzie się przesiądą, kolumny mogą się pomylić.
- W oknie jest najwyżej dwanaście głównych osób z każdego zdjęcia. Małych twarzy w tle nie ma.

Zdjęcia, które dzielą od najlepszego najwyżej 3 punkty, mają napis **Równorzędne**. Taka różnica
nie wystarcza, żeby wskazać lepsze, więc wybór należy do Ciebie.

Strzałki ← → krążą po zdjęciach serii, także po wersjach zwiniętych w stos, a ↑ ↓ przełączają serię. **Spacja** przechodzi
do następnego zdjęcia bez decyzji, także w dalszych seriach, i pomija zostawione, odrzucone i do edycji. **F** pokazuje
samo zdjęcie na całym ekranie, w porównaniu oba. Esc wraca do okna. **K** oznacza zdjęcie do
zachowania, **E** do edycji, **Delete** odrzuca, **Z** cofa ostatnią zmianę. Te i pozostałe klawisze,
razem ze strzałkami, można zmienić w ustawieniach. Stałe są tylko F11 i Esc. Zmiana strzałek dotyczy selekcji:
w bibliotece, przy kadrowaniu i na suwakach działają zawsze tak samo.

- **Zostaw najlepsze, resztę odrzuć** (Enter) zostawia najlepsze zdjęcie i równorzędne z nim, odrzuca
  resztę i przechodzi do następnej nieprzejrzanej serii.
- Gdy samodzielnie oznaczysz coś jako „Zostaw”, ten sam przycisk zmienia się w **Zostaw wybrane,
  resztę odrzuć** i ocena nie ma już znaczenia.
- Okrągły przycisk obok (S) odrzuca tylko zdjęcia o ponad 3 punkty gorsze od najlepszego, a wybór
  między równorzędnymi zostawia Tobie. Widać go tylko wtedy, gdy jest co odrzucić.

Żaden z nich nie zmienia zdjęć oznaczonych jako „Zostaje” i „Do edycji” ani nie odrzuca zdjęć bez oceny.

Czerwony przycisk **Odrzuć wszystkie** (X) odrzuca całą serię, także zdjęcia „Zostaje” i te bez oceny,
i przechodzi dalej. Pomija tylko „Do edycji”. Jedno cofnięcie (Z) przywraca wszystko.

### Usuwanie odrzuconych

Odrzucenie tylko oznacza zdjęcie. Pliki usuwa dopiero zakładka **Odrzucone** po prawej u góry okna selekcji:
sprawdź listę i kliknij **Przenieś do Kosza**. JPG i jego RAW idą razem. W ustawieniach można wyłączyć
**Usuwaj RAW razem z JPG**, wtedy do Kosza trafia sam JPG. RAW odrzucony osobno zawsze trafia do Kosza.

Przycisk **Odrzucone** w bibliotece (4) zbiera odrzucone zdjęcia ze wszystkich sesji i przenosi je do Kosza za jednym razem.
Zaznacz część zdjęć, żeby przenieść tylko je albo cofnąć ich odrzucenie. Filtry też zawężają listę. Zdjęcia z odłączonego
dysku zostają na liście. **Przywróć ostatnio usunięte** działa do zamknięcia programu.

### Usuwanie samych RAW-ów

**Usuń RAW-y** przy sesji w bibliotece przenosi do Kosza RAW-y tej jednej sesji, a JPG-i zostawia razem z oznaczeniami.
Przycisk jest na scenie sesji pod **Więcej**, na jej karcie na osi czasu i nad jej zdjęciami w widoku **Wszystkie zdjęcia**. Najpierw pojawia się pytanie z liczbą
i rozmiarem plików. RAW-y zdjęć „Do edycji” i RAW-y bez JPG zostają zawsze. **Przywróć** cofa ostatnie usunięcie.

### Usuwanie oryginałów

**Usuń oryginały…** jest pod **Więcej** na ekranie sesji. Lista pokazuje każdy oryginał i to, co po nim zostanie:

- **Mają gotową wersję**: zostaje zapisana kopia albo nadpisane zdjęcie.
- **Mają tylko zapisane ustawienia**: program najpierw zapisze zdjęcie z poprawkami jako gotowy plik, a dopiero potem usunie oryginał.
  Gdy zapis się nie uda, oryginał zostaje.
- **Bez innej wersji**: po usunięciu nie zostanie nic, dlatego trzeba je zaznaczyć osobno.

Na początku nic nie jest zaznaczone. Oryginały trafiają do Kosza Windows, a RAW-y zostają. **Przywróć** cofa ostatnie
usunięcie do zamknięcia programu. Bez oryginału poprawiasz dalej sam gotowy plik.

### Usuwanie całej sesji

**Usuń sesję** jest obok **Usuń RAW-y** i przenosi do Kosza wszystkie zdjęcia sesji: JPG-i, RAW-y, zapisane kopie i pliki XMP.
Najpierw pojawia się pytanie z liczbą ujęć i rozmiarem. Ostrzega osobno, gdy w sesji są zdjęcia „Zostaje”, „Do edycji”
albo ulubione i gdy w Koszu brakuje miejsca, bo wtedy Windows usuwa z niego na stałe najstarsze pliki.

- Inne pliki, na przykład filmy, i sesje w podfolderach zostają. Folder znika tylko wtedy, gdy jest pusty.
- **Cofnij** przywraca sesję razem z oznaczeniami. Działa do zamknięcia programu, a później zostaje Kosz Windows.
- Gdy dysk nie ma Kosza, Kosz jest wyłączony albo sesja się w nim nie mieści, program niczego nie usuwa i mówi dlaczego.

## Kadrowanie JPG

Przycisk kadrowania na dużym zdjęciu (**C**) otwiera podgląd: obrócone zdjęcie, jasny prostokąt
z tym, co zostanie, i obok gotowy wynik.

Pod zdjęciem są gotowe propozycje: samo wyprostowanie, trójpodział, złoty podział, kompozycja centralna,
ciaśniejszy kadr na ludziach, pion 4:5 i szeroki 16:9. Kliknięcie ustawia ramkę. Zieloną kropką program oznacza
kadr, który poleca (klawisz **A** do niego wraca). Gdy zdjęcie jest już dobrze skadrowane, poleca **Bez zmian**.
Zasady, której nie da się spełnić bez ucinania ludzi, nie ma na liście. Bez twarzy na zdjęciu program kieruje
się miejscem, w którym jest najwięcej szczegółów, więc może źle wskazać temat.

Każdy kadr możesz poprawić: przesunąć ramkę, zmienić proporcje i obrót (strzałki ← → co 0,1°).

**Zapisz** (Enter) zapamiętuje kadr przy zdjęciu i [nie zmienia pliku](#zapisane-ustawienia).
**Zapisz od razu kopię** tworzy plik obok oryginału.

Prostowanie działa ostrożnie: bez wyraźnych pionów lub horyzontu program zostawia zdjęcie bez obrotu.
Zdjęć mających tylko RAW nie da się tu kadrować.

## Korekta JPG: światło i kolor

Ikona ze słońcem na dużym zdjęciu (**L**) otwiera korektę na zakładce **Światło**, a ikona z trzema kołami (**B**)
na zakładce **Kolor**. To jedno okno: obie zakładki stosują się razem. **Auto** (**A**) i **Wyzeruj**
dotyczą zakładki, którą widać, a przytrzymana **spacja** pokazuje oryginał.

### Światło

Program od razu proponuje ekspozycję, patrząc przede wszystkim na jasność twarzy, a dobrze naświetlone zdjęcie
zostawia w spokoju.

- **Ekspozycja** zmienia ciemne i średnie tony, a im bliżej bieli, tym słabiej, żeby nie powstawały nowe przepalenia.
- **Światła** i **Cienie** mają po cztery warianty, a program pamięta wybór:
  - **Zwykłe**: zmieniają się razem z ekspozycją.
  - **Zostaw**: jasne albo ciemne miejsca zostają takie, jak były, a zmienia się reszta zdjęcia.
  - **Auto**: program chroni światła przed przepaleniem, a z cieni wydobywa szczegóły.
  - **Ręcznie**: pokazuje suwak.

### Kolor

Pod zdjęciem jest pasek kafelków, każdy pokazany na tym właśnie zdjęciu. Przyciski obok paska wybierają, co na nim jest:
**LUT-y** (style kolorów), **Presety**, **Efekty**, **Papier**, **Podpis** albo **Tło**. Mały plus z prawej (**Wczytaj albo zapisz**) dodaje pliki LUT, efektów i presetów i zapisuje własne.
Podobne barwy są obok siebie, a kafelki można ułożyć po swojemu przeciąganiem.

Kafelki leżą w **folderach**: belka z nazwą jest nad tym, co do folderu należy. Kliknięcie belki zwija folder do jednego
kafelka, a przeciągnięcie przestawia go. Kafelek przeciągnięty do innego folderu zmienia miejsce. Ołówek przy nazwie
i przycisk **Nowy folder** otwierają okno, w którym zaznacza się zawartość. Usunięcie folderu zostawia kafelki w pasku.
Przyciski z prawej włączają i wyłączają widok folderów oraz zmieniają wysokość paska. Program pamięta cały ten układ
i ostatnio otwartą półkę, a na każdej półce także miejsce, do którego przewinięto pasek. **Przywróć domyślne** nie rusza folderów.

Gotowe style to Ciepły, Retro, Klisza, Negatyw 90 (szmaragdowa zieleń i twardy kontrast), Portret, Wyrazisty, trzy do przyrody: Las (głęboka zieleń), Łąka (jasna, soczysta zieleń) i Złota godzina (bursztyn), dwa na ulicę: Rdza i stal oraz Południe, Chłodny, Wyblakły i trzy czarno-białe: Czarno-biały (jasna skóra), Monochrom (czysta szarość) i Srebrny (głęboka czerń i miękkie światła). **Wczytaj z plików** pod plusem dodaje własne style z plików `.cube`, takich jak w DaVinci Resolve, Photoshopie
czy LightCraft. Program kopiuje je do swoich danych, więc plik źródłowy nie musi zostać na miejscu, a kopia danych
z ustawień też je obejmuje. Krzyżyk na kafelku usuwa wczytany styl do Kosza, a **Cofnij**
u góry zdjęcia (Ctrl+Z) przez kilka sekund pozwala go przywrócić. Wybieraj LUT-y do zwykłych zdjęć
(Rec.709 albo sRGB). LUT-y do filmów nagranych w trybie Log dadzą na JPG zbyt duży kontrast.

Klik w pasku zamienia wybrany LUT na inny. Kilka LUT-ów naraz włączają dopiero przyciski nad suwakami:

- **Nałóż kolejny** kładzie następny LUT na zdjęcie zmienione już przez poprzednie, razem do pięciu. Każdy ma własną siłę
  i swój wiersz z numerem. Numer 1 działa pierwszy. Kolejność zmienia przeciągnięcie wiersza albo Alt ze strzałką ↑ ↓.
- **Miksuj** robi coś pomiędzy dwoma LUT-ami, w wybranych proporcjach. Działa tylko przy dwóch.

Podświetlony wiersz to LUT, który zmienia klik w pasku, a kafelki pokazują wtedy zdjęcie od razu ze wszystkimi. Krzyżyk
w wierszu zdejmuje jeden LUT. Wszystkie zapisują się też w presecie, razem z plikami.

- **Siła stylu** osłabia wybrany styl.
- **Ciepło** i **Odcień** poprawiają barwę światła, na przykład żółtą od żarówek albo zieloną od świetlówek.
- **Czerwony (R)** i **Niebieski (B)** przesuwają balans bieli tak jak w aparatach Fuji: od −9 do +9, co jeden krok.
  W prawo zdjęcie idzie w czerwony i niebieski, a w lewo w cyjan i żółty. Kierunki i zakres są takie jak w aparacie,
  a siła jednego kroku jest zbliżona.
- **Kontrast** nie obcina czerni ani bieli, a **Nasycenie** słabiej zmienia kolory, które już są mocne.
- Pod **Więcej** są jeszcze **Klarowność** (wyraźniejsze albo miększe szczegóły) i **Winieta** (ciemniejsze albo
  jaśniejsze rogi). Winieta układa się do gotowego kadru.

### RAW zamiast JPG

Gdy zdjęcie ma też RAW, na dole podglądu są przyciski **JPG**, **RAW** i **Obok siebie**. W bibliotece i w serii nadal widać JPG,
a RAW przydaje się wtedy, gdy w JPG brakuje szczegółów w światłach albo cieniach.

- **Recipe z aparatu** zaczyna od kolorów takich jak w JPG, a w opisie widać ustawienia odczytane z pliku, na przykład symulację filmu.
  Program odtwarza te kolory z podglądu zapisanego w RAW-ie, więc wynik jest bardzo podobny, ale nie identyczny.
- **Czysty RAW** nie ma stylu z aparatu. Jest spokojniejszy i bardziej szary, więc to dobry początek dla LUT-ów.
- **Obok siebie** pokazuje JPG po lewej i RAW po prawej. Granicę można przeciągać.

Na RAW-ie działają LUT-y i suwaki, bez presetów, efektów, papieru i tła. LUT-y do RAW-ów mają osobną listę:
**Asfalt** i **Tynk** na ulicę, **Rosa** na krajobraz, **Szlak** na ludzi w lesie i w górach, **Miód** na ciepłe światło, **Pamiątka** w stylu
dawnej odbitki i czarno-biały **Grafit**. Wczytane pliki `.cube` są na obu listach. **Ekspozycja** ma większy zakres niż w JPG, a w zakładce **Światło** dochodzą **Odszumianie** i **Ostrość**.
JPG i RAW mają osobne ustawienia, więc przełączanie niczego nie gubi.

**Zapisz** zapamiętuje suwaki, a **Zapisz jako JPG** tworzy nowy plik obok oryginału. Plik RAW nigdy się nie zmienia.
Strzałka obok przycisków chowa je pod zdjęcie. Program nie poprawia zniekształceń obiektywu, które aparat usuwa w JPG,
więc przy szerokich kątach brzegi mogą się trochę różnić. Sprawdzone na plikach RAF z Fujifilm X-S20.

### Powiększenie i historia

Kliknięcie w zdjęcie (albo **P**) powiększa je w tym miejscu do 100%, a Ctrl + klik, kółko myszy lub przyciski w rogu do 200% i 400%.
Przeciąganie przesuwa, a drugie kliknięcie albo Esc wraca do całego zdjęcia. To prawdziwe punkty pliku razem z korektą
i efektami, a nie rozciągnięty podgląd. Przytrzymanie spacji pokazuje oryginał w tym samym miejscu.

**Historia** u góry panelu zapisuje każdą zmianę z miniaturą, nazwą i wartością. Kliknięty krok od razu widać na zdjęciu.
**Ctrl+Z** cofa, a **Ctrl+Y** ponawia. **Zapisz** i **Zapisz kopię** zapamiętują historię przy zdjęciu (do 60 kroków,
dla 1000 ostatnich zdjęć). **Nadpisz JPG** ją kasuje, bo to już nowe zdjęcie, a historia zapisanej kopii zaczyna się od **Oryginału** i **Zapisanej kopii**.
Kadr i znak wodny nie są częścią tej historii, a kopia danych jej nie obejmuje.
Jeśli zdjęcie ma znak wodny, widać go w podglądzie Korekty, także w powiększeniu, tak jak będzie w zapisanym pliku.
Przytrzymany przycisk oryginału pokazuje zdjęcie bez znaku.

### Efekty i presety

Kliknięty efekt od razu widać na zdjęciu, a jego suwaki są po prawej stronie. Drugie kliknięcie wyłącza efekt,
a ustawienia zostają na później. Tak samo zdejmuje się LUT i preset, a po zdjęciu presetu wraca to, co było przed nim. Działa to także po zapisaniu
i ponownym otwarciu Korekty, dopóki zdjęcie nie dostanie zmian poza nią.
Efekty można łączyć. Kliknięcie włączonego efektu, który nie jest podświetlony, najpierw pokazuje jego suwaki,
a ptaszek na kafelku od razu włącza go albo wyłącza.

| Efekt | Co robi |
|---|---|
| Ziarno | Drobne, klasyczne, grube, kolorowe albo popękana emulsja, z ilością i wielkością |
| Stara kartka | Pożółknięcie, plamy i faktura papieru, przetarcia i zagięcia: na rogu i w środku, wzdłuż brzegów, wszędzie, na pół albo na cztery |
| Brud i plamy | Zacieki po wodzie i piasek, czyli drobne rdzawe plamki, razem albo osobno. Leżą też na ramce |
| Wykruszone brzegi | Odpadająca przy brzegach emulsja i ciemne rogi. Cały brzeg jest miękki i postrzępiony, z szarymi przetarciami |
| Ramka | Odbitka, natychmiastowa, ząbkowana albo klisza. Dokłada się na zewnątrz, więc plik robi się większy. Granica zdjęcia i białego brzegu jest lekko miękka i nierówna, jak na papierze. **Starość** i **Pożółkłe brzegi** postarzają samą ramkę, a zdjęcia nie ruszają |
| Zacieki światła | Światło, które wpadło do aparatu |
| Poświata | Rozlane jasne miejsca: filmowa z czerwoną obwódką albo miękka mgiełka |
| Kurz i rysy | Pyłki, włoski i rysy z negatywu, z ilością i wielkością |

Układ zagięć, wykruszeń, plam i kurzu jest losowy: każde zdjęcie ma własny i zawsze ten sam, a **Inny układ** losuje następny.

**Nałóż kolejny** pod efektami zostawia to, co widać, jako numer 1, a następne efekty kładzie na wierzch jako numer 2.
Tak robi się na przykład stare zdjęcie z ramką na starej kartce. Kliknięcie numeru wybiera, które efekty zmieniasz,
**Zamień kolejność** przestawia oba numery, a krzyżyk zdejmuje jeden z nich. Więcej niż dwóch poziomów nie ma.

Po zmianie suwaków przy włączonym presecie pojawia się napis **Zmieniony**. **Zapisz zmiany w presecie** poprawia go od razu
i można to cofnąć, a **Cofnij zmiany** wraca do zapisanego wyglądu. Wbudowanych presetów nie da się zmienić, więc zapisują się
jako Twoje. **Kopiuj…** robi kopię pod nową nazwą, w wybranym folderze na półce, a na życzenie także jako plik na dysku.

### Papier

**Papier** to strona, na której zdjęcie jest wydrukowane, jak w książce: kredowa, zwykła, kremowa albo drzewna
(z drobinkami drewna, jak w starej encyklopedii). Farba wsiąka w papier, więc brzeg zdjęcia jest miękki i trochę nierówny,
a włókna, drobinki, plamy i zagięcia widać na samym zdjęciu. Na kredowym najmniej, na drzewnym najmocniej.

Z **Ramką** to nie nadruk, tylko gotowa odbitka, która leży na papierze: rzuca krótki cień, a papier przez nią nie prześwituje.

Strona ma kształt zdjęcia, kwadratu albo 4:5, a suwaki ustawiają wielkość zdjęcia i lekki **Obrót**, do 5 stopni.
**Starość**, **Brud** i **Zagięcia**
postarzają papier, a na zerze jest nowy. **Pożółkłe brzegi** przyciemniają go tylko dookoła, a środek zostaje jasny,
jak w książce, która długo stała na półce. Jeden bok, ten od grzbietu, jest jaśniejszy. **Inny układ** losuje to na nowo.

### Podpis

**Podpis** drukuje pod zdjęciem tytuł i autora, literami jak ze starej drukarni. Potrzebuje **Papieru** albo
ramki innej niż klisza. Bez nich program sam drukuje zdjęcie na zwykłym papierze.

| Układ | Gdzie stoją napisy |
|---|---|
| Książka | Tytuł od lewej, pod nim autor |
| Tablica | Oba wiersze na środku |
| Pocztówka | Autor po lewej, tytuł po prawej, w jednym wierszu |
| Rycina | Autor drobno po lewej, tuż pod obrazem, a tytuł niżej na środku |
| Magazyn | Tytuł od lewej, a autor pionowo wzdłuż prawego boku |

**Enter** zaczyna nowy wiersz, a **B** i **I** obok pola (Ctrl+B i Ctrl+I) robią pogrubienie i kursywę, także na samym
zaznaczeniu. Obok są dwa przyciski z literą **A**: mniejsze i większe litery, więc razem z domyślnymi są trzy wielkości.
Można na przykład dać polską nazwę grubo, pod nią łacińską kursywą, a autora z boku w układzie **Magazyn**.
Tytuł i autor mają najwyżej po sześć wierszy i 160 znaków. W hasłach **Leksykonu** też działają **B** i **I**, ale litery
mają tam jedną wielkość.

Suwaki ustawiają **wielkość liter**, **odstęp od zdjęcia** i **odstęp między wierszami**. Za długi napis sam się
zmniejsza. Autora program pamięta na następne zdjęcia, a tytuł każde ma własny. W presecie zapisuje się sam układ, bez słów.

**Leksykon** to cała strona ze starej encyklopedii: zdjęcie, tytuł i autor, a pod nimi hasła w dwóch wyjustowanych
kolumnach, z dzieleniem wyrazów po polsku. Potrzebuje **Papieru**, a bez niego dostaje drzewny.

- Wklej tekst do pola **Hasła**, na przykład ze strony albo z PDF. Program usunie przypisy i sklei połamane wiersze.
- Każdy akapit to jedno hasło. Słowa WIELKIMI LITERAMI na jego początku są pogrubione.
- Nagłówek strony powstaje z pierwszego i ostatniego hasła. Możesz wpisać własny, a obok numer strony.
- Im więcej haseł, tym dłuższa strona, najwyżej do proporcji książki. Potem maleje zdjęcie, a na końcu litery. Gdy coś
  mimo to się nie mieści, program pokazuje, od którego miejsca.

Tytuł, hasła, nagłówek i numer należą do jednego zdjęcia, więc nie przechodzą na inne z presetem ani ze wzorem.

### Tło

**Tło** to miejsce, na którym leży odbitka albo cała zadrukowana strona, zawsze z cieniem: biała albo kremowa kartka,
karton albo czarny album. Ostatni kafelek, **Moja kartka**, dodaje Twój obrazek, na przykład zdjęcie
papieru albo stołu. Program zapisuje jego kopię u siebie, a krzyżyk na kafelku usuwa ją do Kosza.

Suwaki ustawiają wielkość tego, co leży, obrót i cień. Wady tła mają te same trzy suwaki co papier i nie zależą od
efektów zdjęcia, więc czyste zdjęcie może leżeć na starej kartce i odwrotnie. Gotowe presety nie zmieniają papieru
ani tła, oprócz presetu **Leksykon**, który drukuje zdjęcie na papierze drzewnym.
Gdy włączone są papier i tło naraz, **Zdejmij papier** w „Tle” zostawia samo tło.

### Gotowe presety

**Preset** łączy styl z efektami. Gotowe są w trzech folderach: **Retro** (Album 1974, Natychmiastówka, Slajd z wakacji,
Jasny portret, Leksykon, Z szuflady prababci, Znalezione na strychu i Fotoreportaż), **Natura** (Po deszczu, Letnia łąka i Ostatnie słońce)
oraz **Street** (Dworzec i Targ w słońcu). **Siła presetu** osłabia wszystko naraz oprócz ramki, a każdy składnik
można potem zmienić osobno.

**Zapisz efekt** tworzy plik `.psfx`, a **Zapisz preset** plik `.pspreset`, w którym są też użyte LUT-y. Takie pliki można
wysłać komuś innemu. Własnego obrazka z tła w presecie nie ma, więc u innej osoby zastąpi go biała kartka. Zapisane efekty i presety są na końcu paska, w „Bez folderu”, a krzyżyk usuwa je tak samo jak wczytany styl.

**Auto** cofa tylko wyraźne zabarwienie i dodaje kontrastu mglistym zdjęciom. Dobrych zdjęć nie zmienia.

**Zapisz** (Enter) zapamiętuje korektę przy zdjęciu i nie zmienia pliku. **Zapisz kopię** i **Nadpisz JPG**
zapisują ją od razu.

Strzałka obok **Wyzeruj światło** albo **Wyzeruj kolor** otwiera listę: oba zerowania, **Wróć do oryginału**, a w kopii też
**Wróć do zapisanej kopii**. Każdy powrót można cofnąć (Ctrl+Z).

### Plik na stronę internetową

Strzałka obok **Zapisz kopię** zapisuje zdjęcie jako **WebP** albo **PNG z przezroczystym tłem**, w pełnym rozmiarze albo
z dłuższym bokiem 2560 lub 1600 px. Przezroczyste jest to, czego nie ma na odbitce: miejsca za ząbkami ramki, za wykruszonymi
brzegami i za zaokrąglonymi rogami ramki natychmiastowej. Na podglądzie są białe.

Miejsce wskazujesz sam, a za pierwszym razem jest to pulpit. W pliku nie ma danych aparatu ani położenia. Program takich plików
nie pokazuje, nie ocenia i nie dodaje do biblioteki.

### Kopiowanie zdjęć

**Więcej**, a potem **Kopiuj zdjęcia…** na ekranie sesji kopiuje wybrane zdjęcia do folderu, w dowolne miejsce na komputerze albo do schowka. Ze schowka wkleisz je
(Ctrl+V) w przeglądarce, w poczcie albo w folderze. Do schowka trafiają w pełnym rozmiarze albo z dłuższym bokiem 2048 px,
a zdjęcia z przezroczystymi miejscami jako JPG, WebP albo PNG.

Te same gotowe zdjęcia zapiszesz też wprost w folderze (**Zapisz w folderze…**). **Całe pliki…** kopiuje oryginały, JPG razem z RAW.

**Nazwy plików: Po kolei** numeruje kopie w takiej kolejności, w jakiej są w oknie. Wpisujesz początek, na przykład `ppt44`, a pliki mają nazwy
`ppt44_01.jpg`, `ppt44_02.jpg` i tak dalej. Numer może stać w innym miejscu: `$N - Babia Góra` da `01 - Babia Góra.jpg`.
Istniejących plików program nie zastępuje, a oryginały zachowują swoje nazwy.

## Zapisane ustawienia

Zdjęcie z zapisanymi ustawieniami ma w selekcji żółty pasek **Niezapisana korekta**. W selekcji i w bibliotece wygląda już po zmianie, ale plik
na dysku jest nietknięty. Tak może zostać na zawsze. Inne programy pokazują zdjęcie bez poprawek, dopóki nie zapiszesz
ich w pliku. Kadr, światło, kolor i znak wodny składają się w jedną poprawkę. Można ją zmieniać dowolnie długo,
także po ponownym uruchomieniu programu. Ocena do czasu zapisu dotyczy zdjęcia sprzed poprawki.

**Poprawki** u góry okna zbierają wszystkie takie zdjęcia. Najechanie na zdjęcie pokazuje oryginał.
Do wyboru są:

- **Zostaw jako ustawienia** niczego nie zmienia na dysku.
- **Zapisz jako kopie** zapisuje zaznaczone zdjęcia w nowych plikach, a oryginałów nie zmienia.
- **Nadpisz oryginały** zastępuje zaznaczone JPG-i po potwierdzeniu. Oznaczenia i pary z RAW-ami zostają, a oryginał
  chowa się w ukrytym folderze `.photoselector-oryginaly` obok zdjęć i nie widać go w bibliotece. Dzięki temu suwaki dalej działają,
  a jakość nie spada przy następnych zmianach.

**Przywróć oryginał** w Korekcie nadpisanego zdjęcia przywraca plik sprzed zmian. Obecną wersję możesz zachować obok jako kopię
albo przenieść do Kosza Windows. Ukryte oryginały zajmują miejsce na dysku. Niepotrzebne usuniesz przez **Usuń oryginały…** pod **Więcej**.

**Cofnij poprawkę** przy zdjęciu i **Usuń wszystkie** wracają do wyglądu z pliku.

Kopia dostaje dopisek `_kadr` (sam kadr), `_znak` (sam znak wodny) albo `_korekta` (reszta), a dane EXIF i profil
kolorów zostają. To osobne zdjęcie z własną oceną: usunięcie oryginału go nie usuwa i odwrotnie. Nie konkuruje
z oryginałem o miano najlepszego, więc **Zostaw najlepsze** zawsze go zostawia, a przez niego nigdy nie
odrzuci oryginału z RAW-em. Czerwony przycisk odrzuca całą serię razem z kopiami.

Kopia pamięta swoje ustawienia, a znaczek **Można dalej edytować** mówi, że program ma też jej oryginał. Korekta i kadrowanie
takiej kopii zaczynają od tych samych suwaków, a zdjęcie liczy się od oryginału, więc jakość nie spada. Przed usunięciem
albo nadpisaniem oryginału, który ma takie kopie, program ostrzega; nie dotyczy to usuwania całej sesji. Bez oryginału
poprawiasz sam plik kopii.

Pliki są zapisywane w najwyższej jakości JPG, więc bywają około dwa razy większe od oryginału. Bieli bez
szczegółów nie da się odzyskać z JPG. Do dużych zmian lepszy jest [RAW](#raw-zamiast-jpg).

## Kolaż

Zaznacz zdjęcia w bibliotece i naciśnij **Zrób kolaż** na dolnym pasku. Przy sesji jest to też pod **Więcej**.
Na jednej kartce mieści się do 60 zdjęć, także z różnych sesji.

- **Układ**: rozrzucone, obok siebie, w rzędzie, jedno duże albo stos. **Rozłóż inaczej** losuje inne ułożenie.
- Kliknięte zdjęcie można przesunąć, obrócić, powiększyć, przyciąć i przełożyć na wierzch albo pod spód.
- **Odbitki**: natychmiastowa, z białym brzegiem, ząbkowana albo bez ramki.
- **Tło**: kartka z programu lub własna, dowolny kolor albo przezroczyste.
- Zapisane ustawienia zdjęć widać na kolażu, a same zdjęcia się nie zmieniają.
- **Zapis**: w tej sesji, w innej, na pulpicie albo w dowolnym folderze. W sesji kolaż jest zawsze plikiem JPG,
  a poza nią także PNG lub WebP. **Do schowka** pozwala go od razu wkleić.
- Kolaż zapisany w sesji otworzysz ponownie przyciskiem **Popraw kolaż**. Układ jest zapisany w samym pliku.

## Wiele zdjęć naraz

Trzy przyciski są na stronie **Wszystkie** w selekcji. Każdy pokazuje od razu wynik na zdjęciach, pozwala odznaczyć
te, których nie chcesz zmieniać, a potem zapisuje poprawki w ustawieniach zdjęć. **Wyzeruj** wraca do ustawień
początkowych okna, a przycisk **z zaznaczonych** na dole zdejmuje to, co dodano wcześniej.

**Wybrane** są na początku puste i pokazują każdy plik: zaznaczasz tylko te, które chcesz zmienić.
**Cała sesja** od razu zaznacza wszystkie zdjęcia, a Ty odznaczasz wyjątki. Przy znaku wodnym omija te, które mają już znak.

### Dopasuj do wzoru

Wybierz zdjęcie, które wygląda tak, jak chcesz. Pozostałe dostaną podobną jasność, barwę światła, kontrast i styl.
Suwaki nie są kopiowane: program mierzy każde zdjęcie i dobiera mu własną poprawkę. **Siła dopasowania** osłabia zmianę,
a **Co ma być podobne** wyłącza jej części.

Wzór ustawisz też w korekcie: **Ustaw jako wzór**, a przy innym zdjęciu **Dopasuj do wzoru** i **Cofnij dopasowanie**.
Każda sesja ma jeden wzór. **Usuń wzór** go zdejmuje, a gotowe poprawki zostają.

### Kadruj wiele

Program dobiera każdemu zdjęciu kadr polecany albo wybrany przez Ciebie, na przykład pion 4:5. Zdjęcie, które nie ma
takiego kadru, zostaje bez zmian.

### Znak wodny

Znak dodasz do wielu zdjęć albo do jednego (**W** na dużym zdjęciu). **Wczytaj logo** przyjmuje PNG, SVG, WebP i JPG,
a **Wpisz podpis** robi znak z tekstu. Znak przesuwasz na zdjęciu, a wielkość zmieniasz, ciągnąc za jego róg albo suwakiem.
Kafelek mówi, czy zdjęcie ma już znak i co się z nim stanie. Dla takich zdjęć wybierasz **Podmień** albo **Pomiń**. Podmiana liczy
zdjęcie od oryginału, więc dwa znaki nigdy nie leżą na sobie. Gdy oryginału nie ma, zdjęcie zostaje bez zmian. Jeśli program
się pomylił, oznacz zdjęcie sam: **Ma znak** albo **Nie ma znaku**. Program dopisuje przy zapisie krótki komentarz w pliku JPG, więc pamięta
o znaku także po nadpisaniu, przeniesieniu i zmianie nazwy.

Są dwa miejsca na znak: **Dzienny**, na jasne tło, i **Nocny**, na ciemne. Gdy oba są zajęte, **Auto** wybiera według
jasności miejsca pod znakiem, a **Dzienny** albo **Nocny** ustawia jeden dla wszystkich zaznaczonych zdjęć. Na pojedynczym
zdjęciu zmienisz go przyciskiem **Drugi znak** na kafelku.

**Pod znakiem** dodaje cień, obrys albo półprzezroczyste tło w przeciwnym kolorze, żeby znak był czytelny na każdym zdjęciu.

## Oryginał i jego kopie

Zapisane kadry, korekty i kopie ze znakiem leżą obok swojego oryginału we wspólnej ramce, w selekcji i w bibliotece. Przy kopii widać,
o ile punktów różni się od oryginału. Białe **ogniwo** zwija wersje w jeden kafelek z przełącznikiem
„Oryginał | Kadr | Korekta | Ze znakiem”, a przycisk „2 wersje” rozkłada je z powrotem. Program pamięta, co jest zwinięte
i która wersja leży na wierzchu. Wszystko naraz zwiniesz i rozwiniesz pod przyciskiem **Wersje**:
w bibliotece i w selekcji na stronie „Wszystkie”. Dotyczy to wszystkich sesji.

W tym samym miejscu wybierzesz **Tylko oryginały** albo **Tylko korekty**. Korekty to zapisane kopie i zdjęcia z zapisanymi
ustawieniami, czyli z paskiem „Niezapisana korekta”. Wybór dotyczy tylko tego, co widać, i niczego nie zmienia w plikach.

Zwinięcie niczego nie usuwa. **Odrzuć** i **Zostaw** dotyczą tylko wersji, którą widać, a biały przycisk nie
odrzuca wersji schowanych pod spodem. Czerwony przycisk odrzuca całą serię, także schowane wersje. Zaznaczenie
zwiniętego kafelka w bibliotece obejmuje wszystkie wersje, więc przy przenoszeniu do folderu zostają razem.
W porównaniu wersje są zawsze osobno.

## Najpierw JPG, później RAW

1. Zgraj same JPG-i, przebierz je i przenieś odrzucone do Kosza. Program zapamięta usunięte ujęcia.
2. Zdjęcia, z których warto coś wyciągnąć, oznacz **Do edycji**.
3. Dograj wszystkie RAW-y, do tego samego lub sąsiedniego folderu, i otwórz sesję, która obejmuje oba. Podfoldery JPG i RAW
   jednego folderu należą do tej samej sesji.
4. W zakładce **RAW bez JPG** odrzuć jednym przyciskiem RAW-y usuniętych JPG-ów. Trafią na listę
   „Odrzucone”, a do Kosza dopiero po potwierdzeniu.
5. W zakładce **Do edycji** otwórz RAW-a albo pokaż wszystkie zaznaczone w folderze.

Program rozpoznaje ujęcie po nazwie pliku, dokładnym czasie i aparacie. RAW-y, których JPG
zniknął poza programem, pokazuje osobno, bo nie wie, czy JPG kiedykolwiek istniał.

## Budowanie

Wymaga Rusta i Visual Studio C++ Build Tools.

    cargo build --release        # wynik: target\release\photoselector.exe
    cargo test                   # test Kosza działa na własnych plikach tymczasowych
    cargo run --release -p photoselector-core --example bench   # szybkość, na sztucznych zdjęciach albo na podanym katalogu
    node tests/phone.cjs         # strona w telefonie z prawdziwym odbieraniem: cargo build --release -p photoselector-phone --example odbior --bins

`photoselector.exe "D:\Zdjęcia\Wyjazd"` otwiera ten katalog od razu do selekcji, z pominięciem biblioteki.

### Sprawdzanie kodu

    .\check.ps1            # wszystko oprócz testów okna
    .\check.ps1 -Quick     # bez testów
    .\check.ps1 -Fix       # najpierw poprawia format i to, co da się poprawić samo
    .\check.ps1 -Window    # dodatkowo testy interfejsu z atrapą Tauri, wymagają Chrome

| Narzędzie | Co robi | Ustawienia |
|---|---|---|
| Clippy | błędy i ryzykowne miejsca w Ruście, ostrzeżenie też zatrzymuje | `check.ps1` i początek `lib.rs`/`main.rs` |
| rustfmt | jednakowy format Rusta | `rustfmt.toml` |
| TypeScript | typy i literówki w interfejsie, bez zmiany kodu na TypeScript | `ui/jsconfig.json`, `ui/globals.d.ts` |
| Biome | błędy w JS i CSS | `biome.json` |
| cargo-deny | znane podatności, licencje i pochodzenie bibliotek | `deny.toml` |

Skrypt sam pobiera brakujące narzędzia do `target\tools`, w ustalonych wersjach i ze sprawdzeniem sumy kontrolnej.

## Aktualizacje

Przy starcie program pyta GitHuba, czy jest nowsza wersja, i pokazuje pasek z przyciskiem **Aktualizuj**.
Po kliknięciu pobiera plik, sprawdza jego sumę kontrolną, uruchamia nową wersję na próbę, podmienia program i sam
uruchamia się ponownie. Gdy próba się nie uda, na przykład przez antywirusa, zostaje dotychczasowa wersja.
Bez kliknięcia nic się nie zmienia. W ustawieniach można wyłączyć sprawdzanie przy starcie, a **Sprawdź aktualizacje**
pyta od razu.

Oznaczenia, oceny i ustawienia są poza plikiem programu i aktualizacja ich nie dotyka. Na wszelki wypadek
kopia oznaczeń trafia wcześniej do `%LOCALAPPDATA%\pl.photoselector.app\backup\<wersja>`, a poprzedni program
zostaje obok jako `photoselector-poprzedni.exe`. Nowa wersja może tylko policzyć oceny od nowa.

Wydanie nowej wersji:

1. Podnieś `version` w `app/Cargo.toml` i zbuduj program.
2. Jeśli zmienił się `Cargo.lock`, odśwież listę licencji: `cargo run --release -p photoselector-core --example licenses`.
3. Na GitHubie utwórz wydanie z tagiem `v<wersja>`, np. `v0.2.0`, i dołącz `target\release\photoselector.exe`
   oraz trzy pliki `LICENSE*`.

Repozytorium z wydaniami wskazuje `REPO` w `app/src/update.rs`. Musi być publiczne.

Przy pierwszym uruchomieniu nowej wersji okienko **Co nowego** krótko pokazuje zmiany. Te same opisy są w [upgrades.md](upgrades.md).

## Wersja ze Sklepu Microsoft

**Jeszcze jej nie ma: na razie program jest tylko na GitHubie.** Będzie to ten sam program w paczce MSIX, z trzema różnicami:

- Aktualizuje go Sklep, więc własne sprawdzanie nowej wersji jest wyłączone.
- Dane ma we własnym folderze: `%LOCALAPPDATA%\Packages\<nazwa paczki>\LocalState\dane`. Przy pierwszym uruchomieniu kopiuje tam
  oznaczenia i ustawienia wersji z GitHuba. Potem każda wersja zapisuje już tylko swoje, więc lepiej używać jednej.
- Odinstalowanie usuwa te dane. **Zapisz kopię** w ustawieniach pozwala je zachować. Zdjęć to nie dotyczy.

Paczkę tworzy `store/pack.cjs` (potrzebny jest Windows SDK), a teksty do Sklepu są w [store/opis.md](store/opis.md). Sklep nie przyjmuje numeru
zaczynającego się od zera, dlatego pierwszą wersją będzie tam 1.0.0.

Co program robi z danymi, opisuje [polityka prywatności](privacy.md).

## Praca z Claude Code (dla programisty)

Ta część jest ukryta. Włącza ją siedem kliknięć w numer wersji na dole ustawień. Służy do poprawiania algorytmów
i do przerabiania całych sesji na próbę.

Program nie łączy się z żadnym AI, nie potrzebuje klucza i nie uruchamia Claude. Zapisuje w folderze wymiany
(domyślnie `%USERPROFILE%\PhotoSelector\ai`) małe kopie zdjęć bez EXIF i opis zadania, a w nim nazwy zdjęć, oceny programu i ustawienia aparatu (bez miejsca). Użytkownik otwiera ten folder
we własnym Claude Code i wpisuje polecenie, a program wczytuje odpowiedzi z plików.

- **Oceń z AI** (`/ocena-zdjec`): trzy oddzielne części, które można pokazać razem albo osobno.
  - **Zdjęcie**: ocena fotograficzna i 3–4 zdania o temacie, chwili, świetle i kompozycji. Pomiary nie mają tu znaczenia, więc poruszone zdjęcie może wygrać.
  - **Technika**: ostrość i światło, obok oceny programu. Tu widać, gdzie program się myli.
  - **Co poprawić**: najwyżej trzy rady, na przykład kadr albo ekspozycja, i tylko wtedy, gdy warto.

  Przed oceną wybiera się, okiem jakiego fotografa: Świat i natura (domyślnie), Ulica, Rodzina albo Galeria. Po całej sesji
  AI pisze też, **nad czym popracować** w technice, z przykładami. Zasady są w pliku `Ocena zdjęć.md`, który można zmienić.
  Kciukiem zaznaczasz, czy AI ma rację.
- **Wybierz na sociale z AI** (`/wybierz-zdjecia`): wybór od 1 do 200 zdjęć (gotowe liczby albo własna) na wpisany temat, w kolejności publikacji. Jeden wpis na Instagramie mieści 20, większy wybór przydaje się na album. Pierwsze pięć zdjęć AI dobiera
  najstaranniej, bo tyle widać przed otwarciem wpisu. Kolejność można zmienić, przeciągając zdjęcia. Porcje ogląda wybrany model, a ostateczny wybór robi Sonnet. Wybrane
  zdjęcia można skopiować, zaznaczyć w bibliotece albo złożyć w kolaż. Program niczego nie publikuje.
- **Przerób z AI** (`/przerob-zdjecia`): Claude dobiera same ustawienia. Obraz robi program, a zaznaczone propozycje
  zapisuje jako kopie w nowym folderze, na przykład „Wigilia AI”. Sesja zostaje bez zmian.
- **Dziennik uwag**: gdy w rozmowie wyjdzie błąd algorytmu, Claude zapisuje uwagę. **Zapisz do poprawek** składa oceny
  i uwagi w jeden plik bez zdjęć.
- **Limit**: praca odbywa się w ramach planu Claude użytkownika. Skrypt w folderze wymiany sprawdza zużycie przed
  każdą porcją dziesięciu zdjęć i zatrzymuje pracę po dojściu do progu z ustawień albo przy 95% całego limitu.
  Próg może zostać przekroczony najwyżej o jedną porcję.
- **Dostęp**: ustawienia folderu wymiany pozwalają Claude czytać tylko ten folder i zapisywać tylko odpowiedzi i uwagi,
  bez poleceń systemu i bez internetu. Działają, gdy Claude Code jest otwarty w tym folderze i mu zaufano.

## Kopia danych

**Zapisz kopię** w ustawieniach tworzy jeden plik z ustawieniami, oznaczeniami, ulubionymi, historią, wczytanymi stylami LUT, efektami, presetami, własnymi tłami,
znakami wodnymi, ustawieniami zdjęć i listą folderów. Zdjęć w nim nie ma, są za to ścieżki do nich i nazwy plików. **Wczytaj kopię** zastępuje obecne dane tymi z pliku.
Dotychczasowe dane program najpierw zapisuje do `%LOCALAPPDATA%\pl.photoselector.app\backup\przed-wczytaniem-kopii.json`,
a ten plik też da się wczytać.

Gdy zdjęcia leżą teraz pod inną ścieżką, na przykład na nowym komputerze, dodaj ich folder do biblioteki.
Program odszuka je po nazwie, rozmiarze i dacie i zapyta, czy przypisać im oznaczenia. Działa to, gdy dysk
z dawną literą jest w komputerze, a dawnego folderu już na nim nie ma.

## Gdy coś pójdzie źle

Przycisk **Pokaż dziennik błędów** w ustawieniach pokazuje plik z zapisem błędów i awarii
(`%LOCALAPPDATA%\pl.photoselector.app\logs\photoselector.log`). Zawiera uszkodzone pliki, prace trwające
ponad 30 sekund, chwile, gdy okno nie odpowiadało, oraz informację, co program robił, gdy został
przerwany. Dziennik zawiera ścieżki do zdjęć i nie jest nigdzie wysyłany.

## Zasady bezpieczeństwa plików

- Para to ta sama nazwa, data z EXIF (z ułamkiem sekundy) i aparat. Gdy coś się nie zgadza, pliki nie są łączone.
- Inne kopie i obróbki tego samego ujęcia nigdy nie są usuwane razem z parą.
- Biblioteka sama niczego nie przenosi ani nie zmienia. Pliki zmieniają miejsce tylko po użyciu **Dodaj do folderu**, a kopie w innym miejscu powstają tylko na Twoje polecenie.
- **Usuń RAW-y** nie rusza RAW-a, którego JPG zmienił się lub zniknął.
- Poprawki to ustawienia przy zdjęciu. Plik zmienia się dopiero po **Nadpisz**. Przy pierwszym nadpisaniu oryginał zostaje w ukrytym folderze obok zdjęć, a przy następnych poprzednia wersja trafia do Kosza.
- Usuwanie odbywa się wyłącznie przez Kosz. Na dyskach bez Kosza apka odmawia.
- Przed przeniesieniem sprawdź ścieżki w zakładce **Odrzucone**. Tu też możesz przywrócić ostatnią partię z bieżącej sesji po otwarciu odpowiedniego katalogu. Gdy plik o danej nazwie już istnieje, przywracanie zostanie zatrzymane.
- Nowe oznaczenia uwzględniają ścieżki, rozmiary i czasy modyfikacji plików ujęcia. Dogranie RAW-a do oznaczonego JPG rozszerza oznaczenie na oba pliki. Przy starszych oznaczeniach do usunięcia, zapisanych według samej ścieżki, aplikacja pokazuje ostrzeżenie.
- Oceny, miniatury, oznaczenia, ulubione i lista folderów biblioteki są w `%LOCALAPPDATA%\pl.photoselector.app`, nie w katalogu zdjęć. Podglądy ekranowe zajmują tam najwyżej ok. 3 GB, najstarsze są usuwane po ocenie katalogu.

## Licencja

Copyright (C) 2026 tomkalon86

Gemma PhotoSelector jest wolnym oprogramowaniem na licencji [GNU GPL w wersji 3](LICENSE). Możesz go używać, zmieniać
i rozpowszechniać, a kto rozpowszechnia zmienioną wersję, musi udostępnić jej kod na tej samej licencji.
Program jest udostępniany **bez żadnej gwarancji**.

Użyty kod, modele i czcionka mają własne licencje: [LICENSE-THIRD-PARTY.txt](LICENSE-THIRD-PARTY.txt),
a biblioteki wbudowane w program: [LICENSE-LIBRARIES.txt](LICENSE-LIBRARIES.txt).

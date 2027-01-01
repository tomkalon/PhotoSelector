# Co nowego w Gemma PhotoSelector

Najnowsza wersja jest na górze.

## 0.18.1

### Foldery z datą układają się po kolei

Przy imporcie z aparatu i odbieraniu zdjęć z telefonu program podpowiada nazwę nowego folderu od roku: 2027-01-01. Nadal możesz ją zmienić, a dotychczasowe foldery zostają bez zmian.

| Dotąd | Teraz |
| --- | --- |
| ![Dotąd](upgrades/0.18.1/data-przed.webp) | ![Teraz](upgrades/0.18.1/data-po.webp) |

## 0.18.0

### Wszystkie serie w jednym oknie

Okrągły przycisk nad listą serii otwiera okno, z którego jednym kliknięciem przejdziesz do dowolnej serii. Ustawisz w nim kolejność i wielkość kafelków, a z boku wysuniesz daty z postępem przeglądania. Program zapamięta te ustawienia.

| Przycisk nad listą serii | Okno z wysuniętymi datami |
| --- | --- |
| ![Przycisk nad listą serii](upgrades/0.18.0/serie-przycisk.webp) | ![Okno z wysuniętymi datami](upgrades/0.18.0/serie-okno.webp) |

### Ctrl zmienia lupkę na plus

Na powiększonym zdjęciu od razu widać, co zrobi klik: minus wraca do całości, a plus z wciśniętym Ctrl powiększa dalej.

| Zwykły klik | Z wciśniętym Ctrl |
| --- | --- |
| ![Zwykły klik](upgrades/0.18.0/lupka-bez.webp) | ![Z wciśniętym Ctrl](upgrades/0.18.0/lupka-ctrl.webp) |

## 0.17.3

### Zoom, który naprawdę powiększa

Na małych zdjęciach 100% bywało mniejsze niż to, co już widać w oknie. Teraz program sam dobiera 100%, 200% albo 400%. Ctrl + klik powiększa dalej, a zwykły klik wraca do całego zdjęcia. Tak samo w ocenianiu, bibliotece i Korekcie.

| Klik w małe zdjęcie: dotąd | Klik w małe zdjęcie: teraz |
| --- | --- |
| ![Klik w małe zdjęcie: dotąd](upgrades/0.17.3/zoom-przed.webp) | ![Klik w małe zdjęcie: teraz](upgrades/0.17.3/zoom-po.webp) |

## 0.17.2

### Preset pamięta, co było przed nim

Zapisz korektę, wróć do niej nawet po kilku dniach i kliknij podświetlony preset. Zniknie razem ze swoimi efektami, a wrócą LUT i efekty sprzed niego. Działa to na zdjęciach zapisanych od tej wersji.

| Preset po ponownym otwarciu | Po kliknięciu |
| --- | --- |
| ![Preset po ponownym otwarciu](upgrades/0.17.2/preset-przed.webp) | ![Po kliknięciu](upgrades/0.17.2/preset-po.webp) |

## 0.17.1

### Celniejsze zamknięte oczy

Oczy oceniają teraz dwa nowe modele, a nie jeden. W próbie na prawdziwych zdjęciach błędnych czerwonych ramek było ponad trzy razy mniej. Żółta ramka „Może” to podejrzenie, które warto sprawdzić samemu.

![Celniejsze zamknięte oczy](upgrades/0.17.1/twarze.webp)

### Starsze oceny poprawią się same

Napis „Oczy 2/5” program przeliczy przy pierwszym otwarciu zdjęć. Reszta oceny się nie zmieni, a zdjęcia nadal nie wychodzą z komputera.


## 0.17.0

### Twarze z całej serii

Buzia obok przycisku „Odrzuć” otwiera okno z twarzami. Wiersz to zdjęcie, kolumna to osoba, a czerwona ramka to zamknięte oczy. Zdjęcie zostawisz albo odrzucisz od razu w tym oknie.

![Twarze z całej serii](upgrades/0.17.0/twarze.webp)

### Liczy dopiero na życzenie

Program szuka twarzy, gdy otworzysz okno, więc ocenianie nie jest wolniejsze. Kropka przy buzi mówi, że ktoś może mieć zamknięte oczy. Zdjęcia nie wychodzą z komputera.

![Liczy dopiero na życzenie](upgrades/0.17.0/buzia.webp)

### Pięć nowych LUT-ów do RAW-ów

Rosa na krajobraz, Szlak na ludzi w lesie i w górach, Miód na ciepłe światło, Pamiątka w stylu dawnej odbitki i czarno-biały Grafit. Na obrazku jest rysunek przepuszczony przez te LUT-y.

![Pięć nowych LUT-ów do RAW-ów](upgrades/0.17.0/luty-raw.webp)

## 0.16.0

### Import z Nikona

Zdjęcia z Nikona wejdą prosto do programu, bez kabla i bez aplikacji Nikona. Sprawdzony jest model Z5II. JPG i RAW łączą się w pary także wtedy, gdy leżą na osobnych kartach.

![Import z Nikona](upgrades/0.16.0/nikon-wybor.webp)

### Dwie drogi połączenia

Domowa sieć jest szybsza i nie odcina internetu. Za pierwszym razem trzeba tylko porównać kod. Wi-Fi aparatu działa wszędzie, także poza domem. Jego hasło program zapamiętuje i trzyma zaszyfrowane.

| Domowa sieć | Wi-Fi aparatu |
| --- | --- |
| ![Domowa sieć](upgrades/0.16.0/nikon-kod.webp) | ![Wi-Fi aparatu](upgrades/0.16.0/nikon-haslo.webp) |

## 0.15.0

### Cały kadr i kolorowe ramki

Miniatury w selekcji pokazują całe zdjęcie. Ramka mówi o decyzji: zielona zostaje, niebieska do edycji, czerwona odrzucone. Pasek pod zdjęciem mówi, czy to oryginał, korekta, czy niezapisana korekta. Przyciski decyzji stoją teraz w kolejności: Zostaw, Do edycji, Odrzuć.

| Przed | Po |
| --- | --- |
| ![Przed](upgrades/0.15.0/kafelki-przed.webp) | ![Po](upgrades/0.15.0/kafelki-po.webp) |

### Uczciwa ostrość małych plików

Zdjęcie zapisane w małym pliku nie dostaje już wyższej oceny ostrości niż to samo zdjęcie w pełnym rozmiarze. Małe pliki ocenią się raz od nowa.


### Lepszy wybór z AI

AI porównuje podobne ujęcia między sobą i dobrze układa pierwsze pięć zdjęć, bo te widać najpierw. Kolejność zmienisz, przeciągając zdjęcia. Ostateczny wybór zawsze robi Sonnet.

![Lepszy wybór z AI](upgrades/0.15.0/ai-kolejnosc.webp)

### Nazwy po kolei

Kopiowane zdjęcia mogą dostać nazwy z numerami, na przykład ppt44_01.jpg. Możesz je też zapisać od razu w wybranym folderze.

![Nazwy po kolei](upgrades/0.15.0/nazwy-po-kolei.webp)

### JPG ze złą końcówką

Zdjęcie JPG, które ma w nazwie na przykład .png, też się wczyta. Gdy w dodanym folderze nic nie widać, program mówi dlaczego.


## 0.14.1

### Stara ramka

Efekt „Ramka” ma dwa nowe suwaki: „Starość” i „Pożółkłe brzegi”. Starzeje się tylko papier ramki, a zdjęcie zostaje bez zmian.

| Nowa | Stara |
| --- | --- |
| ![Nowa](upgrades/0.14.1/ramka-nowa.webp) | ![Stara](upgrades/0.14.1/ramka-stara.webp) |

### Lekki obrót na papierze

W „Papierze” zdjęcie można przekręcić do 5° w każdą stronę, a kartka pod nim leży prosto.

| Prosto | Obrót 3° |
| --- | --- |
| ![Prosto](upgrades/0.14.1/papier-prosto.webp) | ![Obrót 3°](upgrades/0.14.1/papier-obrot.webp) |

### Zdejmij papier

Gdy zdjęcie ma pod sobą i papier, i tło, w „Tle” zdejmiesz sam papier jednym przyciskiem.

![Zdejmij papier](upgrades/0.14.1/zdejmij-papier.webp)

### Większy wybór z AI

„Wybierz na sociale z AI” wybiera teraz do 200 zdjęć, a liczbę możesz wpisać. Powyżej 20 zdjęć AI układa album, a nie jeden wpis.

![Większy wybór z AI](upgrades/0.14.1/ai-ile.webp)

## 0.14.0

### Korekta na RAW-ie

Gdy w JPG brakuje szczegółów, a obok jest RAW, przełącz się na niego pod zdjęciem. Zaczynasz od czystego RAW-a albo od kolorów z aparatu, a „Obok siebie” porównuje go z JPG. RAW ma własne LUT-y, a jego plik się nie zmienia.

![Korekta na RAW-ie](upgrades/0.14.0/raw.webp)

### Nowe presety: Natura

Trzy presety na zieleń i ciepłe światło: „Po deszczu”, „Letnia łąka” i „Ostatnie słońce”.

| Przed | Po deszczu |
| --- | --- |
| ![Przed](upgrades/0.14.0/natura-przed.webp) | ![Po deszczu](upgrades/0.14.0/natura-las.webp) |

### Nowe presety: Street

Dwa presety na miasto. Wcześniejsze presety są teraz w folderze „Retro”.

| Dworzec | Targ w słońcu |
| --- | --- |
| ![Dworzec](upgrades/0.14.0/street-rdza.webp) | ![Targ w słońcu](upgrades/0.14.0/street-poludnie.webp) |

### Zapis jako plik

Przycisk z dyskietką nad zdjęciem (klawisz D) zapisuje je jako JPG, PNG albo WebP, z poprawkami i znakiem wodnym. Program pamięta ostatni folder.

![Zapis jako plik](upgrades/0.14.0/dyskietka.webp)

### Recipe z aparatu

Panel informacji pokazuje ustawienia zdjęcia z Fuji, na przykład symulację filmu i ziarno.

![Recipe z aparatu](upgrades/0.14.0/recipe.webp)

### Znak wodny w Korekcie

Podgląd Światła, Koloru i Efektów pokazuje teraz znak wodny, tak jak zapisany plik.


## 0.13.4

### Papier z bliska

Włókna i drzazgi wyglądają jak prawdziwe. Brzeg wydrukowanego zdjęcia jest miękki, a papier widać też na nim samym.

| Przed | Teraz |
| --- | --- |
| ![Przed](upgrades/0.13.4/brzeg-przed.webp) | ![Teraz](upgrades/0.13.4/brzeg-po.webp) |

### Nadruk albo odbitka

Bez ramki zdjęcie jest wydrukowane na papierze. Z ramką leży na nim i rzuca cień.

| Bez ramki | Z ramką |
| --- | --- |
| ![Bez ramki](upgrades/0.13.4/nadruk.webp) | ![Z ramką](upgrades/0.13.4/odbitka.webp) |

### Własny krój podpisu

Enter zaczyna nowy wiersz, a przyciski przy polu dają pogrubienie, kursywę i trzy wielkości liter, także w zaznaczeniu. Nowy suwak zmienia odstęp między wierszami.

| Przed | Teraz |
| --- | --- |
| ![Przed](upgrades/0.13.4/podpis-przed.webp) | ![Teraz](upgrades/0.13.4/podpis-po.webp) |

### Szybsza biblioteka

Nowe JPG z aparatu Fuji widać prawie od razu, bo program zaczyna od podglądu zapisanego przez aparat. Dokładne miniatury robi w tle.


## 0.13.3

### Strona jak z leksykonu

Nowy układ na półce „Podpis”: nagłówek, numer strony i hasła w dwóch kolumnach. Wklej tekst, a program sam go złoży. Jest też gotowy preset „Leksykon”.

| Cała strona | Z bliska |
| --- | --- |
| ![Cała strona](upgrades/0.13.3/leksykon-strona.webp) | ![Z bliska](upgrades/0.13.3/leksykon-hasla.webp) |

### Pożółkłe brzegi

Nowy suwak w „Papierze” i „Tle”: brzegi ciemnieją, a środek zostaje jasny. Na zerze niczego nie zmienia.

| Bez | Pożółkłe brzegi |
| --- | --- |
| ![Bez](upgrades/0.13.3/brzegi-przed.webp) | ![Pożółkłe brzegi](upgrades/0.13.3/brzegi-po.webp) |

### Zdjęcia do porównania w oknie

Przycisk w rogu listy otwiera ją w oknie, które można przesuwać i powiększać. Ma suwak wielkości zdjęć i sortowanie.

| Pod zdjęciami | W oknie |
| --- | --- |
| ![Pod zdjęciami](upgrades/0.13.3/lista-przed.webp) | ![W oknie](upgrades/0.13.3/lista-po.webp) |

### Oryginał czy korekta

W porównaniu mały znaczek mówi, które zdjęcie jest które: aparat to oryginał, a różdżka to korekta.

![Oryginał czy korekta](upgrades/0.13.3/znaczek.webp)

## 0.13.2

### Podpis pod zdjęciem

Tytuł i autor wydrukowane literami jak ze starej książki. W Korekcie, na półce „Podpis”, wybierzesz jeden z pięciu układów, wielkość liter i odstęp.

| Książka | Pocztówka |
| --- | --- |
| ![Książka](upgrades/0.13.2/podpis-ksiazka.webp) | ![Pocztówka](upgrades/0.13.2/podpis-pocztowka.webp) |

### Wydruk na papierze i osobne tło

Na nowej półce „Papier” zdjęcie jest częścią strony i nie ma cienia. „Tło” to miejsce, na którym ta strona albo odbitka leży. Kartki w linie nie da się już wybrać, a zapisane na niej zdjęcia zostają bez zmian.

| Papier | Papier na tle |
| --- | --- |
| ![Papier](upgrades/0.13.2/papier-druk.webp) | ![Papier na tle](upgrades/0.13.2/papier-na-tle.webp) |

### Papier jak z encyklopedii

Kredowy, zwykły, kremowy i drzewny. Starość, brud i zagięcia mają osobne suwaki.

| Nowy | Stary i zabrudzony |
| --- | --- |
| ![Nowy](upgrades/0.13.2/papier-nowy.webp) | ![Stary i zabrudzony](upgrades/0.13.2/papier-stary.webp) |

### Zagięcia wzdłuż brzegów

„Stara kartka” ma nowe, popękane zagięcia. Mogą wychodzić z brzegu i do niego wracać, a zdjęcie można też złożyć na pół albo na cztery.

| Róg i środek | Wzdłuż brzegów |
| --- | --- |
| ![Róg i środek](upgrades/0.13.2/zagiecia-srodek.webp) | ![Wzdłuż brzegów](upgrades/0.13.2/zagiecia-brzegi.webp) |

## 0.13.1

### Całe nazwy w menu

Menu rozszerza się do najdłuższej nazwy. Wcześniej długie nazwy obiektywów w filtrach wchodziły na sąsiednią kolumnę.

| Przed | Po |
| --- | --- |
| ![Przed](upgrades/0.13.1/menu-przed.webp) | ![Po](upgrades/0.13.1/menu-po.webp) |

### Objaśnienia przy znaku wodnym

Najedź na znak zapytania, a dowiesz się, do czego służy dane ustawienie.

| Dwa znaki | Cień, obrys i tło |
| --- | --- |
| ![Dwa znaki](upgrades/0.13.1/znak-dwa.webp) | ![Cień, obrys i tło](upgrades/0.13.1/znak-pod.webp) |

### Kolaż ze zdjęć, od wersji 0.13.0

Zaznacz zdjęcia w bibliotece i naciśnij „Zrób kolaż”. Program sam je ułoży, a każde możesz przesunąć, obrócić i przyciąć.

| Rozrzucone | Obok siebie |
| --- | --- |
| ![Rozrzucone](upgrades/0.13.1/kolaz-rozrzucony.webp) | ![Obok siebie](upgrades/0.13.1/kolaz-obok.webp) |

## 0.13.0

### Kolaż ze zdjęć

Zaznacz zdjęcia w bibliotece i naciśnij „Zrób kolaż”. Program sam je ułoży, a każde możesz przesunąć, obrócić i przyciąć.

| Rozrzucone | Obok siebie |
| --- | --- |
| ![Rozrzucone](upgrades/0.13.0/kolaz-rozrzucony.webp) | ![Obok siebie](upgrades/0.13.0/kolaz-obok.webp) |

### Tło i odbitki

Zdjęcia leżą na starej kartce, na dowolnym kolorze albo na przezroczystym tle. Odbitki mają biały brzeg, ząbki albo są bez ramki.

| Dowolny kolor | Przezroczyste |
| --- | --- |
| ![Dowolny kolor](upgrades/0.13.0/kolaz-kolor.webp) | ![Przezroczyste](upgrades/0.13.0/kolaz-przezroczysty.webp) |

### Zapis, gdzie chcesz

W sesji, na pulpicie albo w innym folderze, jako JPG, PNG lub WebP. Kolaż z sesji później poprawisz, a zdjęcia zostają bez zmian.

![Zapis, gdzie chcesz](upgrades/0.13.0/kolaz-zapis.webp)

## 0.12.2

### Oryginał zawsze zostaje

Nadpisane zdjęcie ma teraz swój oryginał w ukrytym folderze obok. W Korekcie jest przycisk „Przywróć oryginał”.

| Nadpisane zdjęcie | Po przywróceniu |
| --- | --- |
| ![Nadpisane zdjęcie](upgrades/0.12.2/nadpisane.webp) | ![Po przywróceniu](upgrades/0.12.2/przywrocone.webp) |

### Nowy znak wodny zamiast drugiego

Program pokazuje, które zdjęcia mają już znak, i podmienia stary na nowy. Gdy się pomyli, poprawisz go sam. „Wybrane” zaczynają się teraz bez zaznaczonych zdjęć.

| Było | Jest |
| --- | --- |
| ![Było](upgrades/0.12.2/znak-stary.webp) | ![Jest](upgrades/0.12.2/znak-nowy.webp) |

### Własne presety łatwiej zmienić

Zmiany w presecie zapiszesz jednym kliknięciem i możesz to cofnąć. „Kopiuj…” robi z nich nowy preset w wybranym folderze.

| Zapisz albo cofnij zmiany | Zrób kopię |
| --- | --- |
| ![Zapisz albo cofnij zmiany](upgrades/0.12.2/preset-zmiana.webp) | ![Zrób kopię](upgrades/0.12.2/preset-kopia.webp) |

### Kopiowanie w dowolne miejsce

Zdjęcia skopiujesz do każdego folderu na komputerze albo na pendrive. Program pamięta ostatnio używane miejsca.

![Kopiowanie w dowolne miejsce](upgrades/0.12.2/inne-miejsce.webp)

### Usuń oryginały

W bibliotece, pod „Więcej” przy sesji. Lista pokazuje, co zostanie po każdym oryginale. Zapisane ustawienia najpierw stają się gotowym plikiem.

![Usuń oryginały](upgrades/0.12.2/oryginaly.webp)

### Porządek w Korekcie

LUT-y i presety są obok siebie, pod nimi efekty i tło. Wczytywanie i zapisywanie jest pod małym plusem.

![Porządek w Korekcie](upgrades/0.12.2/polki.webp)

## 0.12.1

### Efekt na efekt

Pod efektami jest nowy przycisk „Nałóż kolejny”. Zostawia to, co widać, i pozwala nałożyć na wierzch następne efekty. Kolejność ma znaczenie, a zamienisz ją jednym kliknięciem.

| Jeden poziom | Zdjęcie na starej kartce |
| --- | --- |
| ![Jeden poziom](upgrades/0.12.1/efekt-jeden.webp) | ![Zdjęcie na starej kartce](upgrades/0.12.1/efekt-dwa.webp) |

### Tło pod zdjęciem

Nowa półka „Tło” kładzie zdjęcie na kartce: białej, kremowej, z zeszytu, z kartonu albo z albumu. Możesz też dodać własny obrazek. Kartka jest czysta albo ma swoje plamy i zagięcia.

| Bez tła | Kartka z zeszytu, z wadami |
| --- | --- |
| ![Bez tła](upgrades/0.12.1/tlo-bez.webp) | ![Kartka z zeszytu, z wadami](upgrades/0.12.1/tlo-zeszyt.webp) |

### Do pięciu LUT-ów naraz

„Nałóż kolejny” dokłada LUT na poprzednie. Każdy ma swój wiersz i siłę, a kolejność zmienisz przeciąganiem. „Miksuj” dalej łączy dwa w wybranych proporcjach.

| Klisza, a na to Retro | I jeszcze Wyblakły |
| --- | --- |
| ![Klisza, a na to Retro](upgrades/0.12.1/luty-dwa.webp) | ![I jeszcze Wyblakły](upgrades/0.12.1/luty-trzy.webp) |

### Tylko oryginały albo tylko korekty

Wybierzesz to pod przyciskiem „Wersje”, w sesji i w bibliotece.

![Tylko oryginały albo tylko korekty](upgrades/0.12.1/filtr.webp)

## 0.12.0

### Zapisaną kopię można dalej zmieniać

Otwórz Korektę kopii, a suwaki będą ustawione tak, jak przy zapisie. Program liczy zdjęcie od oryginału, więc jakość nie spada.

| Zapisana kopia | Ta sama kopia po zmianie |
| --- | --- |
| ![Zapisana kopia](upgrades/0.12.0/kopia-przed.webp) | ![Ta sama kopia po zmianie](upgrades/0.12.0/kopia-po.webp) |

### Dwa LUT-y naraz

W Korekcie, nad suwakami koloru, jest podwójny przycisk. „Nałóż drugi” kładzie jeden LUT na drugi, a „Miksuj dwa” łączy je w wybranych proporcjach.

| Klisza | Klisza, a na to Retro |
| --- | --- |
| ![Klisza](upgrades/0.12.0/lut-jeden.webp) | ![Klisza, a na to Retro](upgrades/0.12.0/lut-dwa.webp) |

### Jeden przycisk do cofania

Strzałka obok „Wyzeruj” otwiera listę. Jednym kliknięciem wrócisz do oryginału albo do zapisanej kopii.

![Jeden przycisk do cofania](upgrades/0.12.0/powroty.webp)

### Zdjęcia prosto do schowka

Na ekranie sesji wybierz „Więcej”, a potem „Kopiuj zdjęcia…”. Wkleisz je klawiszami Ctrl+V na Facebooku, w poczcie albo w folderze.

![Zdjęcia prosto do schowka](upgrades/0.12.0/schowek.webp)

# Import z aparatu Nikon

Dwie drogi, obie standardowym protokołem PTP/IP, bez Bluetootha i bez aplikacji Nikona. Kod tylko czyta z karty.

- **Domowa sieć** („Połącz z komputerem”): aparat i komputer w tej samej sieci, raz sparowane kodem z ekranu.
- **Wi-Fi aparatu** („Połącz z urz. intelig.”, „Połączenie Wi-Fi”): komputer wchodzi do sieci aparatu na czas pobierania.

Rozmowa jest w `src/ptpip.rs`, szukanie w sieci w `src/home.rs`, a lista, pary i obie drogi w `src/nikon.rs`.
Gdy aparat odmawia opisów, datę i miniaturę czyta z plików `src/exif.rs`.

## Co jest sprawdzone

| Element | Stan |
| --- | --- |
| Rozmowa PTP/IP, lista, miniatury, pobieranie kawałkami | testy z atrapą aparatu (`src/ptpip.rs`) |
| Z5II (firmware 1.20): połączenie w trybie „smart device” bez Bluetootha i bez parowania, powitanie od razu, bez pytania o zgodę | pierwsza próba, 30.12.2026 |
| Z5II: obie karty osobno, opis pliku ok. 10–20 ms, miniatura ok. 10 ms | pierwsza próba, 30.12.2026 |
| Z5II: pełny JPG kawałkami po 1 MB (0x101b), 9,8 MB w 2,8 s, plik cały | pierwsza próba, 30.12.2026 |
| Adres aparatu: pierwszy w jego sieci, port TCP 15740 | pierwsza próba, 30.12.2026 |
| Z5II: cały NEF, 27,4 MB w 7,8 s. Program łączy go z JPG w parę i otwiera w Korekcie | druga próba, 30.12.2026 |
| Z5II: we własnym Wi-Fi ok. 3,5 MB/s, tyle samo dla JPG i NEF. W ustawieniach są tylko kanały 1–11, czyli 2,4 GHz | dwie próby i menu aparatu, 30.12.2026 |
| Z5II w domowej sieci: zgłasza się sam przez mDNS (`_ptp._tcp`) w 2,6 s, ale odrzuca nieznany program (Init_Fail, powód 1) | trzecia próba, 30.12.2026 |
| Z5II, „Połącz z komputerem”: parowanie kodem z ekranu (`Client::pair`). Po nim aparat wraca do sieci po ok. 30 s, kanał 40 (5 GHz) | czwarta próba, 30.12.2026 |
| Z5II, „Połącz z komputerem”: lista numerów działa, ale opis pliku (1008) dostaje odmowę 200f. W tym menu to aparat wysyła zaznaczone zdjęcia | czwarta próba, 30.12.2026 |
| Z5II, „Połącz z komputerem”: rozmiar (9421) i kawałki pliku (9431, przesunięcie i długość po 64 bity) działają na obu kartach, choć 1008, 100a, 90c4 i 101b dostają odmowę 200f. | piąta próba, 30.12.2026 |
| Z5II w domowej sieci: 4,4–4,8 MB/s dla JPG i NEF, choć łącze ma 468 Mb/s (kanał 40). Kawałki po 4 MB są o kilka procent szybsze niż po 1 MB. Treść zgodna z pobraną przez Wi-Fi aparatu | szósta próba, 30.12.2026 |
| Z5II: numer pliku ma w dolnych 14 bitach numer zdjęcia, w następnych 10 numer folderu, a w najwyższych kartę i rodzaj | szósta próba, 30.12.2026 |
| Z5II: początku nazwy (`NIK`, `DSC`) nie ma w opisach Nikona (9434, 9801), w 309 ustawieniach (9439, 943b) ani w samym pliku | szósta próba, 30.12.2026 |
| JPG z Z5II: data na początku pliku, podgląd 640×424 (MPF) za zdjęciem. W NEF data jest ok. 36 KB od początku | pobrane pliki |
| Okno importu, domowa sieć: parowanie, lista z obu kart, 8 plików (84 MB) w 19 s bez błędów i wznowień | próba w programie, 30.12.2026 |
| Parowanie: aparat przyjmuje je zaraz po poleceniu 935a, bez czekania na OK, i wraca do sieci po ok. 11 s. Kody trzeba więc porównać wcześniej | próba w programie, 30.12.2026 |
| Okno importu, Wi-Fi aparatu: sieć z listy, hasło, 8 JPG i NEF (93 MB) w 36 s bez błędów i wznowień, powrót do poprzedniej sieci. Łącze ma tylko 54 Mb/s (kanał 1), więc szybciej się tu nie da | próba w programie, 30.12.2026 |
| Adobe RGB: nazwa zaczyna się od podkreślenia (`_DSC0001`) | założenie, niesprawdzone |

- **Zapis na obie karty** (kopia zapasowa): to samo zdjęcie jest na liście dwa razy, z inną godziną o 1 s i innym numerem.
  Trzeba je łączyć po nazwie i rozmiarze.
- **Numery**: na jednej karcie większy numer to nowsze zdjęcie. Między kartami i folderami nie wiadomo, więc układać według daty.
- **RAW i JPG na osobnych kartach**: pary trzeba szukać na wszystkich kartach razem, po nazwie i czasie z dokładnością do 2 s.
- Filmy MOV są na liście i trzeba je pomijać.

## Gdy ta droga zawiedzie

1. Bluetooth jak w SnapBridge: opisany w otwartych projektach, ale sprawdzony tam na D780, a nie na Z5II.
2. Kabel USB w trybie MTP/PTP: Windows obsługuje go sam.

## Źródła

- PTP (ISO 15740) i PTP/IP (CIPA DC-005): standardy, a nie dokumenty Nikona.
- [Instrukcja Z5II](https://onlinemanual.nikonimglib.com/z5II/en/): menu sieci, hasło na ekranie, porty TCP 15740 i UDP 5353 przy połączeniu z komputerem.
- [Parowanie nowych Nikonów](https://github.com/gphoto/libgphoto2/issues/1314): polecenia 952b i 935a, sprawdzone przez autora na Nikonie ZR.
- [tagalong](https://github.com/kaliumsoft/tagalong): zdjęcia z D780 przez Bluetooth i Wi-Fi, licencja Apache 2.0. Kodu stamtąd tu nie ma.

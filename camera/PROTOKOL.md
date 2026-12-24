# Import z aparatu Fujifilm

Bluetooth budzi Wi-Fi aparatu, komputer przechodzi do jego sieci i pobiera pliki po TCP. Kod tylko czyta z karty.

## Co jest sprawdzone

| Element | Stan |
| --- | --- |
| Połączenie, lista, miniatury i JPG na X-S20 (firmware 03.30) | działa w Fuji Recipes Selector, 18.12.2026 |
| Kolejka, zerwania, wznowienie, zapis bez nadpisywania | testy z atrapą aparatu (`tests/fake_camera.rs`) |
| Dostęp do Bluetooth i Wi-Fi na komputerze z Windows 11 | `proba-aparatu --sprawdz`, 24.12.2026 |
| Ten kod na X-S20: połączenie, lista 2455 plików, opisy (42 ms), miniatury (58 ms), 10 JPG po 13–18 MB (13,3 MB/s) | `proba-aparatu`, 24.12.2026 |
| Lista RAF na X-S20: z filtrem 0x9051 lista rośnie z 2455 do 4898 numerów. RAF ma numer o 1 mniejszy niż JPG | piąta próba, 24.12.2026 |
| Pobranie całego RAF: porcjami po 12 582 880 B (D235), pierwszy odczyt od zera | szósta próba, 24.12.2026, ok. 10 MB/s |
| Import w programie na X-S20: 14 JPG i 14 RAF, 619 MB w 48 s, bez błędów | program, 24.12.2026 |
| Aparat wyłączył Wi-Fi zaraz po DF01 (1 raz na 8 połączeń). Program budzi go wtedy jeszcze raz | tylko atrapa (`tests/import.rs`) |
| Setki plików w jednej kolejce | tylko atrapa |

## Przebieg

1. **Bluetooth.** Odczyt 4 bajtów f557d96b, odesłanie ich z ostatnim 0x20, nazwa programu do 85b9163e, nasłuch a68e3f66.
   Zapis `03 00` do 600655e6 prosi o Wi-Fi. Odpowiedź 1: gotowe, 2: czekaj, 0: zajęty, powtórz po 600 ms.
   Potem nazwa sieci z bf6dc9cf i hasło z e809256a.
2. **Wi-Fi.** Tymczasowy profil WPA2 tylko w pamięci. Na końcu powrót do poprzedniej sieci.
   Nazwy sieci, hasła i adresów nie wolno zapisywać w dzienniku ani na dysku.
3. **TCP 192.168.0.1:55740**, z adresu karty Wi-Fi. Powitanie 82 bajty (odpowiedź 5: powtórz), 100 ms przerwy, OpenSession.
   D212/DF00 różne od zera oznacza zgodę na aparacie. DF01 = 20, dalej kroki galerii i lista z D621.
4. **Pobieranie.** D226 = 2 daje oryginały, D227 = 1 prawdziwe rozmiary. GetObjectInfo, potem GetPartialObject.
   Aparat wczytuje plik porcjami po D235 bajtów i kawałek nie może przechodzić przez granicę porcji.
   Pierwszy odczyt pliku musi być od zera, inaczej odmowa 201d. Przed wznowieniem czytamy więc 4 KB z początku.
   Po zerwaniu: nowe połączenie, DF01, filtr, D226, D227 i dalej od początku porcji.
5. **RAW.** Filtr 0x9051: liczba wpisów (u32), długość wpisu (u32, 8), kod D604 (u16), wartość (u16). Pola bitowe:
   JPG 1, HEIF 2, MOV 4, MP4 8, RAW 16. Potem 0x9053, D620 i D621 od nowa. Cztery zera usuwają filtr.
   Polecenia 0x9054–0x9056 nie są potrzebne: X-S20 odrzuca w nich zwykłe numery plików.

## Źródła

Opis protokołu pochodzi z Fuji Recipes Selector, [libfuji](https://github.com/petabyt/libfuji),
[fuji-bridge](https://github.com/Th0rgal/fuji-bridge) i [FujiKit](https://github.com/maam00/fujikit). Kod napisano od nowa.
Kody filtra: [Fuji-App](https://github.com/daveroz/Fuji-App) i [vcam](https://github.com/petabyt/vcam).

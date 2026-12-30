# Teksty do Microsoft Store

Do wklejenia w Partner Center. Limity: opis 10 000 znaków, krótki opis najlepiej do 270, cecha do 200, najwyżej 7 haseł.

## Krótki opis

Wybierz najlepsze zdjęcia z sesji, zanim zapełnią Ci dysk. Program łączy JPG z RAW, układa podobne ujęcia w serie i podpowiada, które jest najostrzejsze. Decyzja zawsze należy do Ciebie.

## Opis

Wracasz z tysiącem zdjęć, a dobrych jest sto? Gemma PhotoSelector pomaga szybko je znaleźć.

Program układa podobne ujęcia w serie, ocenia ostrość, światło i zamknięte oczy, a na początku pokazuje najlepsze. Ty decydujesz: zostaw, do edycji albo odrzuć. Odrzucone pliki trafiają do Kosza razem ze swoim RAW-em.

BIBLIOTEKA
Dodaj foldery, w których trzymasz zdjęcia, także z dysku zewnętrznego. Pliki zostają na swoim miejscu.

IMPORT BEZ KABLA
Pobieraj zdjęcia bez kabla z aparatu Fujifilm (sprawdzone na X-S20) i Nikon (sprawdzone na Z5II) albo z telefonu, skanując kod QR.

KOREKTA I EFEKTY
Światło, kolor, kadr, style LUT, papier, ramki, podpis i znak wodny. Korektę można robić także na pliku RAW. Oryginał zostaje, dopóki sam go nie nadpiszesz, a także wtedy da się go przywrócić.

KOLAŻ
Złóż kilka zdjęć na jednym arkuszu i wróć do niego później.

PRYWATNOŚĆ
Zdjęcia są oceniane na Twoim komputerze i nigdzie nie są wysyłane. Bez konta, reklam i śledzenia.

Obsługiwane pliki: JPG oraz RAW w formatach RAF, NEF i ARW. Program jest po polsku. To wolne oprogramowanie na licencji GNU GPL 3, a kod jest na GitHubie.

## Cechy produktu

- Pary JPG + RAW jako jedno zdjęcie
- Podobne ujęcia ułożone w serie, od najlepszego
- Ocena ostrości i światła oraz ostrzeżenie o zamkniętych oczach
- Import z aparatów Fujifilm i Nikon oraz z telefonu, bez kabla
- Korekta światła i koloru, także na pliku RAW
- Style LUT, papier, ramki, podpisy i znak wodny
- Kolaże, do których można wrócić
- Wszystko działa na komputerze, bez wysyłania zdjęć

## Hasła wyszukiwania

selekcja zdjęć, RAW, przeglądarka zdjęć, Fujifilm, Nikon, biblioteka zdjęć, LUT, kolaż

## Pozostałe pola

- Kategoria: Zdjęcia i wideo. Cena: bezpłatna.
- Polityka prywatności: https://github.com/tomkalon/PhotoSelector/blob/main/privacy.md
- Strona: https://github.com/tomkalon/PhotoSelector
- Pomoc: https://github.com/tomkalon/PhotoSelector/issues
- Prawa autorskie: Copyright (C) 2026 tomkalon86
- Licencja: GNU General Public License v3.0, https://github.com/tomkalon/PhotoSelector/blob/main/LICENSE

## Uzasadnienie `runFullTrust` (po angielsku)

This is a Win32 desktop app (Rust, Tauri, WebView2). It needs full trust to read and organize photos in folders the user adds, including external drives, to move rejected files to the Recycle Bin, and to connect to the user's camera over Bluetooth and Wi-Fi. It does not run with administrator rights.

## Uwagi dla sprawdzających (po angielsku)

The user interface is in Polish. No account is needed.

To test: click "Dodaj folder" (Add folder) and choose a folder with JPG photos. Open a session, then mark photos with "Zostaw" (Keep), "Do edycji" (To edit) or "Odrzuć" (Reject). Import from a camera needs a Fujifilm camera and can be skipped. Import from a phone needs a phone on the same local network. The firewall rule in the package is used only for that.

Optional developer mode: clicking the version number at the bottom of settings seven times shows tools that prepare a local folder for the user's own Claude Code. The app does not generate AI content and does not connect to any AI service.

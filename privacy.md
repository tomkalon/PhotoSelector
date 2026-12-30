# Polityka prywatności: Gemma PhotoSelector

*Obowiązuje od 30 grudnia 2026. [English version below](#privacy-policy-english).*

**Program nie zbiera Twoich danych. Zdjęcia, oceny i ustawienia zostają na Twoim komputerze i nikomu ich nie wysyła.**
Nie ma konta, reklam ani statystyk użycia.

## Co program czyta i zapisuje

- **Zdjęcia** z folderów, które sam dodasz, razem z zapisanymi w nich informacjami, na przykład datą, aparatem i obiektywem.
- **Własne dane**: oznaczenia, oceny, ulubione, ustawienia, miniatury oraz nazwy i ścieżki plików.
- **Twarze i oczy**: program szuka ich na zdjęciach, żeby ocenić ostrość i ostrzec o zamkniętych oczach. Robi to na komputerze. Nie rozpoznaje, kto jest na zdjęciu.
- **Dziennik błędów**, w którym mogą być ścieżki do zdjęć. Zostaje na komputerze.

## Kiedy program łączy się z siecią

- **Aktualizacje**: wersja z GitHuba pyta przy starcie, czy jest nowsza. GitHub widzi wtedy adres IP, tak jak przy wejściu na stronę. Można to wyłączyć w ustawieniach. Wersja ze Sklepu Microsoft nie pyta, bo aktualizuje ją Sklep.
- **Import z aparatu**: program łączy się bezpośrednio z aparatem przez Bluetooth i Wi-Fi. Windows może przy tym zapytać o zgodę na lokalizację, bo tak chroni nazwy sieci Wi-Fi. Program nie używa położenia i nie wysyła nazwy ani hasła sieci. Nazwę i hasło Wi-Fi aparatu Nikon zapamiętuje zaszyfrowane na tym komputerze (Windows DPAPI). Można je usunąć przyciskiem „Zapomnij”. Aparat Nikon szukany jest też w domowej sieci, a przy parowaniu dostaje losowy numer, po którym rozpoznaje ten komputer.
- **Import z telefonu**: zdjęcia idą z telefonu prosto na komputer w Twojej sieci, bez szyfrowania i bez udziału internetu. Używaj zaufanej sieci. Odbieranie działa tylko wtedy, gdy je włączysz.

Okno programu wyświetla Microsoft Edge WebView2, część systemu Windows. Obowiązują go [zasady Microsoftu](https://privacy.microsoft.com/privacystatement).

## Praca z Claude Code

To ukryta część dla programistów, domyślnie wyłączona. Program zapisuje wtedy w wybranym folderze na komputerze małe kopie zdjęć
bez EXIF, ich nazwy, oceny i ustawienia aparatu. Sam nic nie wysyła. Jeżeli otworzysz ten folder we własnym Claude Code, zdjęcia trafią
do firmy Anthropic na zasadach Twojego konta.

## Twoja kontrola nad danymi

- **Zapisz kopię** w ustawieniach daje plik ze wszystkimi oznaczeniami i ustawieniami.
- **Wersja ze Sklepu**: odinstalowanie usuwa dane programu z komputera.
- **Wersja z GitHuba**: dane są w folderze `%LOCALAPPDATA%\pl.photoselector.app` i można go usunąć.
- Zdjęcia, oryginały zachowane obok nich, zapisane kopie danych i folder wymiany z Claude Code zostają, dopóki sam ich nie usuniesz.

## Kontakt i zmiany

Pytania: [zgłoszenia na GitHubie](https://github.com/tomkalon/PhotoSelector/issues). Zgłoszenia są publiczne, więc nie wklejaj tam prywatnych danych.
Zmiany tej polityki widać w historii tego pliku.

---

# Privacy policy (English)

*Effective December 30, 2026.*

**The app does not collect your data. Your photos, ratings and settings stay on your computer and are not sent to anyone.**
There is no account, no advertising and no usage tracking.

## What the app reads and stores

- **Photos** in the folders you add, including the information saved in them, such as date, camera and lens.
- **Its own data**: marks, ratings, favorites, settings, thumbnails, and file names and paths.
- **Faces and eyes**: the app finds them in photos to rate sharpness and warn about closed eyes. This happens on your computer. It does not recognize who is in a photo.
- **An error log**, which may contain paths to photos. It stays on your computer.

## When the app uses the network

- **Updates**: the GitHub version asks at startup whether a newer version exists. GitHub then sees your IP address, as with any website visit. You can turn this off in settings. The Microsoft Store version does not ask, because the Store updates it.
- **Import from a camera**: the app connects directly to the camera over Bluetooth and Wi-Fi. Windows may ask for location permission, because that is how it protects Wi-Fi network names. The app does not use your location and does not send the network name or password anywhere. The Wi-Fi name and password of a Nikon camera are remembered in encrypted form on this computer (Windows DPAPI). You can remove them with the “Zapomnij” (Forget) button. A Nikon camera is also looked for on your home network, and when paired it receives a random number by which it recognizes this computer.
- **Import from a phone**: photos go straight from the phone to the computer on your own network, unencrypted and without using the internet. Use a network you trust. Receiving works only while you have it turned on.

The app window is displayed by Microsoft Edge WebView2, a Windows component covered by the [Microsoft privacy statement](https://privacy.microsoft.com/privacystatement).

## Working with Claude Code

This is a hidden part for developers, off by default. When it is on, the app saves small copies of photos without EXIF, their names, ratings
and camera settings to a folder you choose on your computer. The app itself sends nothing. If you open that folder in your own Claude Code,
the photos go to Anthropic under the terms of your account.

## Your control over the data

- **Zapisz kopię** (Save a copy) in settings gives you a file with all marks and settings.
- **Microsoft Store version**: uninstalling the app removes its data from the computer.
- **GitHub version**: the data is in `%LOCALAPPDATA%\pl.photoselector.app`, and you can delete that folder.
- Photos, originals kept next to them, saved data copies and the Claude Code exchange folder stay until you delete them.

## Contact and changes

Questions: [GitHub issues](https://github.com/tomkalon/PhotoSelector/issues). Issues are public, so do not post private data there.
Changes to this policy are visible in the history of this file.

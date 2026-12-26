# Zasady projektu

## Co nowego w każdej wersji

Od 0.12.0 każde wydanie pokazuje, co się zmieniło, w dwóch miejscach i z tą samą treścią:

1. **Okienko w programie**, tylko przy pierwszym uruchomieniu nowej wersji. Gdy treści jest dużo, okienko się przewija.
2. **`upgrades.md` na GitHubie**: jeden plik dla wszystkich wydań sprzed 1.0, najnowsza wersja na górze, a obrazki w `upgrades/<wersja>/`.
   Od 1.0 będzie osobny plik na każde 1.x. Rozdział wersji zapisuje `NEWS_WRITE=1` z `tests/ui.cjs`.

Jak to pisać:

- Krótko, bez ściany tekstu: nagłówek, jedno lub dwa zdania i obrazek.
- To, co widać na zdjęciach albo w oknie, pokazywać obrazkiem „przed i po”, a nie opisem.
- Obrazki są małe (WebP), bo trafiają do pliku programu.
- Obrazki są publiczne. Zdjęć użytkownika używać tylko za zgodą na konkretne zdjęcie.

# Instalacja ahk w systemie Linux

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](../ko/linux-install.md) |

Language: Polski


> **Powiązane strony:** [Przewodnik po platformie Linux](../../platforms/linux.md) · [Portal platform](../../platforms.md) · [Backend pulpitu](../../design/pl/desktop-backend.md) · Inne systemy: [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Przewodnik instalacji polecenia `ahk` na Linuksie, krok po kroku, uporządkowany
według rodzin dystrybucji. Nic tutaj nie wymaga więcej niż terminal.

Każde polecenie tej strony zostało uruchomione na czystym systemie każdej
wymienionej dystrybucji, na pakietach wydania 0.9.13. Lista jest na końcu:
[gdzie to zmierzono](#gdzie-to-zmierzono).

- [Co otrzymujesz](#co-otrzymujesz)
- [Krok 0: sprawdź, co uruchamiasz](#krok-0-sprawdź-co-uruchamiasz)
- [Debian i Ubuntu: pakiet .deb](#debian-i-ubuntu-pakiet-deb)
- [Linux Mint krok po kroku: pakiet .deb](#linux-mint-krok-po-kroku-pakiet-deb)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: pakiet .rpm](#fedora-red-hat-rocky-linux-almalinux-centos-stream-pakiet-rpm)
- [openSUSE Leap i Tumbleweed: pakiet .rpm](#opensuse-leap-i-tumbleweed-pakiet-rpm)
- [Arch Linux, Manjaro i EndeavourOS: AUR](#arch-linux-manjaro-i-endeavouros-aur)
- [Każda inna dystrybucja: przenośne archiwum](#każda-inna-dystrybucja-przenośne-archiwum)
- [Sprawdzenie, czy działa](#sprawdzenie-czy-działa)
- [Aktualizacja i usunięcie](#aktualizacja-i-usunięcie)
- [Gdy coś pójdzie nie tak](#gdy-coś-pójdzie-nie-tak)
- [Gdzie to zmierzono](#gdzie-to-zmierzono)

---

## Co otrzymujesz

`ahk` to jedno polecenie. Uruchamia skrypt AutoHotkeya, języka programu o tej
samej nazwie dla Windows, na Linuksie: skrypt może pisać, klikać, czytać ekran,
nasłuchiwać klawiatury w oczekiwaniu na skrót klawiszowy i otwierać własne
okna. [language-guide.md](../../language-guide.md) opisuje język, a
[runner-and-report.md](../../runner-and-report.md) — polecenie.

Pakiet Twojej dystrybucji kładzie na dysku cztery rzeczy:

| Co | Gdzie, z pakietem .deb | Gdzie, z pakietem .rpm |
|---|---|---|
| polecenie `ahk` | `/usr/bin/ahk`, dowiązanie do pliku binarnego | to samo |
| plik binarny oraz dwa programy, które rysują okna i zasobnik skryptu | `/usr/lib/ahk/ahk` i `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` i `/usr/libexec/ahk/helper/` |
| wpis w menu aplikacji oraz ikona | `/usr/share/applications/ahk.desktop` i `/usr/share/icons/hicolor/` | to samo |
| README i licencja | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` i `/usr/share/licenses/ahk/` |

Pakiet prosi też menedżer pakietów o zainstalowanie bibliotek, których skrypt
potrzebuje, gdy dotyka pulpitu -- Pythona i GTK, które rysują okna, oraz
bibliotek X11, dla klawiatury i wskaźnika -- dzięki czemu skrypt, który otwiera
okno, działa od razu po instalacji.

## Krok 0: sprawdź, co uruchamiasz

Otwórz terminal i wpisz te dwa wiersze:

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

Dwie odpowiedzi decydują o tym, który plik pobrać. Pierwsza to nazwa
dystrybucji (`PRETTY_NAME` w odpowiedzi pierwszego wiersza). Druga to procesor:
maszyna, która odpowiada `x86_64`, przyjmuje pliki z `x86_64` w nazwie, a ta,
która odpowiada `aarch64` -- procesory ARM, na małych płytkach i w kilku
laptopach -- przyjmuje pliki z `aarch64`.

Następnie otwórz stronę wydań:

https://github.com/danalec/ahk/releases/latest

i rozwiń **Assets**. To jest plik, którego chce Twoja dystrybucja:

| Twoja dystrybucja | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.13-x86_64-linux-gnu.deb` | `ahk-v0.9.13-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.13-x86_64-linux-gnu.rpm` | `ahk-v0.9.13-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | brak: zob. [sekcję o Archu](#arch-linux-manjaro-i-endeavouros-aur) | brak: zob. [sekcję o Archu](#arch-linux-manjaro-i-endeavouros-aur) |
| każda inna dystrybucja | `ahk-v0.9.13-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.13-aarch64-linux-gnu.tar.gz` |

Obok każdego pliku jest drugi, którego nazwa kończy się na `.sha256`: suma
kontrolna pierwszego, za pomocą której sprawdzasz, czy pobranie jest kompletne.

`0.9.13` to wersja wydania, według której powstała ta strona. W nowszym wydaniu
nazwy noszą nowszy numer, a poniższe polecenia są takie same z tym numerem.

## Debian i Ubuntu: pakiet .deb

To jest pakiet każdego Debiana i każdego Ubuntu, które są jeszcze wspierane.
Linux Mint ma własną sekcję zaraz po tej.

1. **Pobierz pakiet i jego sumę kontrolną** ze strony wydania albo z terminala:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` oznacza, że maszyna nie ma `wget`:
   `sudo apt install wget` go przynosi. `curl -LO`, po którym następuje ten sam
   adres, robi to samo na maszynie, która ma `curl`.

2. **Sprawdź pobranie.** W folderze obu plików:

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   Odpowiedzią musi być `ahk-v0.9.13-x86_64-linux-gnu.deb: OK`. Cokolwiek innego
   oznacza, że plik nie jest tym, który opublikowano: pobierz go ponownie.

3. **Zainstaluj go:**

   ```sh
   sudo apt install ./ahk-v0.9.13-x86_64-linux-gnu.deb
   ```

   `sudo` poprosi o hasło. To `./` przed nazwą mówi aptowi, że plik jest na
   Twoim dysku, a nie w repozytorium; bez niego apt twierdzi, że nie może
   znaleźć pakietu. Następnie apt pokazuje, co zamierza zainstalować -- pakiet
   i biblioteki, które poleca -- i pyta, czy kontynuować: naciśnij Enter.

4. **Sprawdź go**, jak w [sprawdzeniu, czy działa](#sprawdzenie-czy-działa).

## Linux Mint krok po kroku: pakiet .deb

Linux Mint to Ubuntu pod spodem -- Linux Mint 22 składa się z Ubuntu 24.04,
a Linux Mint 21 z Ubuntu 22.04 -- a Linux Mint Debian Edition to Debian:
wszystkie przyjmują ten sam `.deb`. Pakiet jest ten z sekcji powyżej; zmienia
się droga do niego, bo na Mincie połowa tej drogi to klikanie.

Linux Mint jest publikowany dla procesora `x86_64`, więc na Mincie plik to ten
z `x86_64` w nazwie.

1. **Pobierz w przeglądarce.** Otwórz Firefoksa (pierwsza ikona panelu, na dole
   ekranu) i przejdź do:

   https://github.com/danalec/ahk/releases/latest

   Rozwiń **Assets** i kliknij po kolei te dwie nazwy:

   ```
   ahk-v0.9.13-x86_64-linux-gnu.deb
   ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   Każde kliknięcie zapisuje plik. Oba trafiają do folderu pobrania, którym jest
   `/home/<your name>/Downloads`, chyba że zmienisz go w przeglądarce.

2. **Otwórz terminal.** Naciśnij `Ctrl+Alt+T` albo otwórz menu, wejdź w
   **Akcesoria** i kliknij **Terminal**.

3. **Przejdź do folderu pobrania**:

   ```sh
   cd ~/Downloads
   ```

   `~` to Twój folder użytkownika, `/home/<your name>`, więc to jest to samo co
   `cd /home/<your name>/Downloads`.

4. **Sprawdź, czy oba pliki są na miejscu i czy pobranie jest kompletne**:

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   Pierwszy wiersz wypisuje oba pliki. Drugi musi odpowiedzieć
   `ahk-v0.9.13-x86_64-linux-gnu.deb: OK`; cokolwiek innego oznacza, że pobranie
   się nie dokończyło, a ponowne kliknięcie pliku na stronie to naprawia.

5. **Zainstaluj pakiet**:

   ```sh
   sudo apt install ./ahk-v0.9.13-x86_64-linux-gnu.deb
   ```

   Hasło, o które pyta `sudo`, to hasło Twojego logowania, a podczas pisania nic
   nie pojawia się na ekranie: to normalne, wpisz je i naciśnij Enter. Potem apt
   wymienia, co zamierza zainstalować -- pakiet i biblioteki, które poleca -- i
   kończy pytaniem `Do you want to continue? [Y/n]`: naciśnij Enter.

6. **Wypróbuj go w tym samym terminalu**:

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   Pierwsze polecenie wypisuje jeden wiersz liczący nazwy, które niesie runner.
   Drugie uruchamia jednolinijkowy skrypt i wypisuje raport JSON, w którym
   `"output":["hello"]` to tekst `MsgBox`.

7. **Uruchom własny skrypt.** Otwórz swój edytor tekstu, napisz ten jeden
   wiersz i zapisz plik jako `hello.ahk` w folderze dokumentów
   (`/home/<your name>/Documents`):

   ```
   MsgBox "hello from a file"
   ```

   Następnie uruchom go:

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   Raport na ekranie mówi `"output":["hello from a file"]`.

8. **Menu.** Menu aplikacji ma teraz wpis `ahk` (wpisz `ahk` w menu). Otwiera
   on terminal, w którym polecenie czeka na wpisany skrypt, a to nie jest to,
   czego chcesz: zamknij go i uruchamiaj swoje skrypty z terminala, jak w kroku
   powyżej.

Aby zaktualizować, wykonaj ponownie kroki 1 i 5 z plikiem nowszego wydania.
Aby usunąć: `sudo apt remove ahk`.

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: pakiet .rpm

To jest pakiet Fedory, Red Hat Enterprise Linux 9 i 10, Rocky Linux
i AlmaLinux oraz CentOS Stream.

1. **Pobierz pakiet i jego sumę kontrolną**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

2. **Sprawdź pobranie**:

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

   Odpowiedzią musi być `ahk-v0.9.13-x86_64-linux-gnu.rpm: OK`.

3. **Zainstaluj go**:

   ```sh
   sudo dnf install ./ahk-v0.9.13-x86_64-linux-gnu.rpm
   ```

   `sudo` poprosi o hasło, a `dnf` zapyta, czy kontynuować: naciśnij `y`,
   a potem Enter.

4. **Sprawdź go**, jak w [sprawdzeniu, czy działa](#sprawdzenie-czy-działa).

Pakiet nie jest podpisany kluczem repozytorium. `dnf` instaluje pakiet
podany mu przez ścieżkę bez pytania o to; to suma kontrolna mówi, że plik jest
tym, który opublikowano.

## openSUSE Leap i Tumbleweed: pakiet .rpm

openSUSE instaluje ten sam `.rpm` za pomocą `zypper`. Dwie opcje trzeciego
kroku mówią coś za Ciebie: `--allow-unsigned-rpm`, ponieważ `zypper` odrzuca
niepodpisany pakiet, dopóki mu na to nie pozwolisz, oraz `--recommends`,
ponieważ `zypper` można ustawić tak, aby pomijał to, co pakiet poleca, a to, co
poleca ten pakiet, to właśnie to, co rysuje okna skryptu.

1. **Pobierz pakiet i jego sumę kontrolną**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

2. **Sprawdź pobranie**:

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

   Odpowiedzią musi być `ahk-v0.9.13-x86_64-linux-gnu.rpm: OK`.

3. **Zainstaluj go**:

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.13-x86_64-linux-gnu.rpm
   ```

   `sudo` poprosi o hasło, a `zypper` pokaże podsumowanie -- pakiet oraz,
   między innymi, Pythona z GTK, który rysuje okna skryptu -- i zapyta, czy
   kontynuować: naciśnij `y`, a potem Enter.

4. **Sprawdź go**, jak w [sprawdzeniu, czy działa](#sprawdzenie-czy-działa).

Pakiet nie jest podpisany kluczem repozytorium, a opcja mówi, że o tym wiesz:
to suma kontrolna mówi, że plik jest tym, który opublikowano. `--recommends`
niczego nie zmienia na pulpicie, gdzie rekomendacje i tak się uwzględnia; to
obrazy kontenerów openSUSE je wyłączają, a ta strona była mierzona na jednym
z nich.

## Arch Linux, Manjaro i EndeavourOS: AUR

Nie ma nic do pobrania ręcznie: pakiet jest w Arch User Repository pod nazwą
`ahk`, pobiera archiwum wydania i instaluje je.

Sposób bez pomocnika dla AUR:

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` buduje pakiet i instaluje go; pyta o hasło i o to, czy
kontynuować.

Jeśli używasz już pomocnika dla AUR, jego własne polecenie instaluje ten sam
pakiet (`yay -S ahk` dla `yay`; polecenie innego pomocnika jest jego własne).

Pakiet z AUR instaluje polecenie w `/usr/bin/ahk`, z dwoma programami, które
rysują okna i zasobnik, obok pliku binarnego, i poleca dla nich Pythona z GTK:
`Gui` skryptu potrzebuje obu, a `sudo pacman -S --needed python-gobject gtk3`
je przynosi.

Pakiet z AUR może być o jedno wydanie za tą stroną. Jego wersja jest na stronie
pakietu:
https://aur.archlinux.org/packages/ahk

## Każda inna dystrybucja: przenośne archiwum

Archiwum zawiera plik binarny, jego folder `helper/`, README i licencję. Nie
wymaga niczego zainstalowanego i nic go nie instaluje: rozpakowujesz je we
własnym folderze i dowiązujesz polecenie w swojej ścieżce. Użytkownicy Nixa
oraz Homebrew na Linuksie mają własny sposób: README to opisuje.

1. **Pobierz archiwum i jego sumę kontrolną**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **Sprawdź pobranie**:

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **Rozpakuj je i dowiąż polecenie**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.13-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   Dwa programy, które rysują okna i zasobnik skryptu, są w
   `~/.local/opt/ahk/helper/`, obok pliku binarnego, i runner szuka ich tam:
   zachowaj folder w całości i dowiąż plik binarny, zamiast go przenosić.

4. **Upewnij się, że polecenie jest w Twojej ścieżce.** Większość dystrybucji
   umieszcza `~/.local/bin` w ścieżce przy następnym logowaniu. Aby użyć go
   w terminalu, który masz otwarty:

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **Sprawdź go**, jak w [sprawdzeniu, czy działa](#sprawdzenie-czy-działa).

## Sprawdzenie, czy działa

W terminalu:

```sh
ahk --surface | tail -n 1
```

Wypisuje to jeden wiersz, który liczy nazwy języka niesionego przez runner,
i jest to dowód, że plik binarny działa na Twojej maszynie.

Następnie uruchom jednolinijkowy skrypt:

```sh
echo 'MsgBox "hello"' | ahk
```

Tekst między apostrofami wchodzi jako skrypt, a runner odpowiada raportem JSON
na ekranie. W raporcie `"output":["hello"]` to tekst, który skrypt zapisał przez
`MsgBox`: polecenie uruchomiło skrypt AutoHotkeya, a raport jest sposobem,
w jaki mówi Ci, co się stało. [runner-and-report.md](../../runner-and-report.md)
opisuje, jak czytać resztę.

Aby poznać zainstalowaną wersję:

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## Aktualizacja i usunięcie

Aby zaktualizować, pobierz pakiet nowszego wydania i zainstaluj go w ten sam
sposób: menedżer pakietów zastąpi wersję, która jest na dysku.

Aby usunąć:

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

W przypadku przenośnego archiwum usunięcie to skasowanie folderu
(`rm -r ~/.local/opt/ahk`) i dowiązania (`rm ~/.local/bin/ahk`).

## Gdy coś pójdzie nie tak

**`E: Unable to locate package ./ahk-v0.9.13-...`** albo apt nie może znaleźć
pakietu. Brakuje `./` przed nazwą pliku albo terminal nie jest w folderze
pobrania (`cd ~/Downloads`, jeśli plik pochodzi z przeglądarki).

**`package architecture (amd64) does not match system (arm64)`** albo to samo
w drugą stronę. Plik jest dla innego rodzaju procesora: sprawdź, co odpowiada
`uname -m`, i weź plik, który ma to słowo w nazwie.

**`nothing provides glibc >= 2.31 needed by ahk`** albo `dpkg` mówi, że pakiet
zależy od `libc6 (>= 2.31)` i że nie zostanie zainstalowany. System jest
starszy niż plik binarny: każde wydanie, które jest jeszcze wspierane, niesie
potrzebną mu glibc, a starsze nie. Na takim systemie pozostają Nix i budowanie
ze źródeł, jak mówi README.

**`ahk: command not found`** po instalacji z przenośnego archiwum.
`~/.local/bin` nie ma w ścieżce tego terminala: wiersz
`export PATH="$HOME/.local/bin:$PATH"` go tam umieszcza, a nowe logowanie robi
to w większości dystrybucji.

**Skrypt, który otwiera okno, zatrzymuje się z komunikatem `the window helper
stopped answering`.** Runner znalazł program rysujący okno, a program nie mógł
kontynuować: albo nie ma sesji graficznej (terminal przez `ssh` lub maszyna bez
pulpitu), albo nie są zainstalowane biblioteki, z których program się składa.
Drugi przypadek naprawiają pakiety Pythona i GTK:

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.13-x86_64-linux-gnu.rpm   # openSUSE
```

Na openSUSE poleceniem jest ponowna instalacja: z `--recommends` przynosi
pakiety Pythona z GTK, których nazwy zmieniają się wraz z wersją Pythona
w wydaniu (`python313-gobject` na Leap 16.1 i na Tumbleweed w chwili pomiaru),
oraz pliki GTK, których szuka Python (`typelib-1_0-Gtk-3_0`).

**Skrypt zatrzymuje się z komunikatem `a window is a Windows window, and this
desktop does not make one`.** Plik binarny jest sam: nie ma obok niego folderu
`helper/`, który powinien mu towarzyszyć, co zdarza się, gdy plik binarny
skopiowano z archiwum osobno. Zainstaluj pakiet albo połóż folder `helper/`
z powrotem obok pliku binarnego.

## Gdzie to zmierzono

Każdy pakiet został zainstalowany na czystym kontenerze każdego z poniższych
systemów, plik binarny w nim zadziałał, oba pomocniki zostały znalezione obok
pliku binarnego, a menedżer pakietów zainstalował to, co pakiet poleca (Python
z GTK, sprawdzone na Debianie 13, Fedorze 43, Rocky Linux 10 i openSUSE). Na
każdym z nich odpowiedzią `ahk --surface` był wiersz liczący 843 nazwy.

| System | Jego glibc | Pakiet |
|---|---|---|
| Debian 12 (bookworm) i 13 (trixie) | 2.36, 2.41 | pakiet .deb |
| Ubuntu 22.04, 24.04, 25.10 i 26.04 | 2.35, 2.39, 2.42, 2.43 | pakiet .deb |
| Linux Mint 22.3 (obraz Mint, pod spodem Ubuntu 24.04) | 2.39 | pakiet .deb |
| Fedora 43 | 2.42 | pakiet .rpm |
| Rocky Linux 9 i 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | pakiet .rpm |
| openSUSE Leap 16.1 i Tumbleweed | 2.40, 2.44 | pakiet .rpm |
| Arch Linux (kontener bieżącego obrazu) | 2.44 | pakiet z AUR, `ahk` |

Na Debianie 13, Fedorze 43 i Linux Mint 22.3 każde polecenie tej strony zostało
wpisane tak, jak jest tutaj: pobranie, sprawdzenie sumy kontrolnej, instalacja,
`dpkg -l ahk` lub `rpm -q ahk`, skrypt wpisany przy poleceniu i skrypt
uruchomiony z pliku oraz usunięcie. Kroki wykonano z terminala bez pulpitu, więc
`ahk --surface` odpowiedziało, jednolinijkowy skrypt odpowiedział, a program
rysujący okno wystartował -- i zatrzymał się, tak jak robi to tam, gdzie nie ma
sesji graficznej ([gdy coś pójdzie nie tak](#gdy-coś-pójdzie-nie-tak)). Samo
okno nie zostało narysowane na żadnym z tych systemów, a kliknięcia w sekcji
o Mincie są kliknięciami jego pulpitu, którego kontener nie ma.

Sposób dla Archa zmierzono na czystym kontenerze Archa, na pakiecie
opublikowanym w AUR: `git clone` strony pakietu, `makepkg -si`, a instalacja
odpowiedziała `ahk 0.9.13-1`, oba pomocniki znalazły się obok pliku binarnego
w `/usr/lib/ahk`, a plik binarny zadziałał. Polecenia są te z
[wiki AUR](https://wiki.archlinux.org/title/Arch_User_Repository). Pomocnik AUR
(`yay -S ahk`) nie był tu uruchamiany, a opcjonalne pakiety, które pakiet
wymienia (`python-gobject`, `gtk3`), zostały sprawdzone na tym samym Archu:
z nimi program rysujący okno startuje.

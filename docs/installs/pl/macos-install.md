# Instalacja ahk w systemie macOS

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: Polski


> **Powiązane strony:** [Przewodnik po platformie macOS](../../platforms/macos.md) · [Portal platform](../../platforms.md) · [Audyt macOS i FreeBSD](../../freebsd-macos-audit.md) · Inne systemy: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

Przewodnik instalacji krok po kroku dla macOS (Apple Silicon `aarch64`, Intel
`x86_64` oraz pliki binarne universal2).

- [Który plik wydania wybrać](#który-plik-wydania-wybrać)
- [Opcja 1: Homebrew](#opcja-1-homebrew)
- [Opcja 2: Archiwum wydania](#opcja-2-archiwum-wydania)
- [Uprawnienia do automatyzacji pulpitu](#uprawnienia-do-automatyzacji-pulpitu)
- [Opcjonalnie: pomocnik GUI (PyObjC)](#opcjonalnie-pomocnik-gui-pyobjc)
- [Sprawdzenie, czy działa](#sprawdzenie-czy-działa)
- [Aktualizacja i usunięcie](#aktualizacja-i-usunięcie)
- [Gdy coś pójdzie nie tak](#gdy-coś-pójdzie-nie-tak)

---

## Który plik wydania wybrać

Sprawdź swoją architekturę w Terminalu:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

Pobierz pasujące archiwum (oraz jego sumę kontrolną `.sha256`) z
[najnowszego wydania](https://github.com/danalec/ahk/releases/latest):

| Twój Mac | Archiwum wydania | Minimalna wersja macOS |
|---|---|---|
| Dowolny Mac (Apple Silicon lub Intel) | `ahk-v0.9.11-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64`: M1/M2/M3/M4) | `ahk-v0.9.11-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.11-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.11` to wersja wydania, według której powstała ta strona; w późniejszych
wydaniach zastąp ją nowszym numerem wersji.

---

## Opcja 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

Aby później zaktualizować: `brew upgrade ahk`.
Aby odinstalować: `brew uninstall ahk`.

---

## Opcja 2: Archiwum wydania

1. **Pobierz archiwum i sumę kontrolną** (przykład z `universal2`, który
   działa natywnie zarówno na Apple Silicon, jak i na Macach z Intelem):

   ```sh
   VER=0.9.11
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **Zweryfikuj sumę kontrolną**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   Wynik musi kończyć się ciągiem `: OK`.

3. **Rozpakuj i zainstaluj w swoim `PATH`**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Usuń kwarantannę Gatekeepera.** Pliki binarne wydania nie są podpisane
   identyfikatorem Apple Developer ID, więc macOS poddaje pobrane pliki
   kwarantannie, dopóki nie wyczyścisz rozszerzonego atrybutu:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **Upewnij się, że `~/.local/bin` znajduje się w `PATH`** (dla `zsh`,
   domyślnej powłoki macOS):

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## Uprawnienia do automatyzacji pulpitu

Uruchamianie czystych skryptów (pliki, matematyka, tekst, JSON, wyrażenia
regularne) nie wymaga dodatkowych uprawnień. Skrypty, które wysyłają klawisze
i kliknięcia, rejestrują globalne skróty klawiszowe lub hotstringi, uruchamiają
`InputHook` albo sprawdzają lub przenoszą okna innych aplikacji, wymagają
przyznania uprawnień prywatności macOS aplikacji terminala uruchamiającej `ahk`
(Terminal, iTerm2, WezTerm itd.):

1. **Ustawienia systemowe → Prywatność i bezpieczeństwo → Dostępność**: włącz
   swoją aplikację terminala (wymagane dla `Send`, `Click`, `WinMove`,
   `WinActivate`, `ControlGet*` oraz inspekcji okien przez `AXUIElement`).
2. **Ustawienia systemowe → Prywatność i bezpieczeństwo → Monitorowanie
   wprowadzania**: włącz swoją aplikację terminala (wymagane dla hotstringów
   `CGEventTap` i aktywnego `InputHook`).
3. **Ustawienia systemowe → Prywatność i bezpieczeństwo → Nagrywanie ekranu
   i dźwięku systemowego**: włącz swoją aplikację terminala, jeśli skrypt używa
   `PixelGetColor`, `PixelSearch` lub `ImageSearch`.

Po przyznaniu uprawnień uruchom terminal ponownie.

---

## Opcjonalnie: pomocnik GUI (PyObjC)

Skrypty używające klasy `Gui` na macOS korzystają z pomocnika Cocoa
(`crates/ahk-box/helper/ahk-gui-mac.py`) opartego na Pythonie 3 i
`pyobjc-framework-Cocoa`. Jeśli budujesz ze źródeł lub trzymasz pomocnika obok
pliku binarnego, zainstaluj PyObjC w środowisku wirtualnym:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## Sprawdzenie, czy działa

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

Pierwszy wiersz wypisuje liczbę pozycji w podsumowaniu powierzchni; drugi
wykonuje jednolinijkowy skrypt v2 i wypisuje raport JSON zawierający
`"output":["hello"]`.

---

## Aktualizacja i usunięcie

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **Archiwum wydania:** pobierz i rozpakuj nowsze archiwum do
  `~/.local/opt/ahk`, a następnie uruchom ponownie
  `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`.
  Aby usunąć: `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Gdy coś pójdzie nie tak

- **Nie można otworzyć „ahk”, ponieważ nie można zweryfikować dewelopera.**
  Uruchom `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`.
- **Skróty klawiszowe, hotstringi, `Send` lub `WinList` zawodzą albo nie widzą
  żadnych okien.** Przyznaj **Dostępność** i **Monitorowanie wprowadzania**
  swojemu terminalowi w Ustawieniach systemowych, a następnie uruchom terminal
  ponownie.
- **Zawsze na wierzchu okna, przezroczystość (`WinSetTransparent`) lub region
  okna (`WinSetRegion`) są odrzucane.** Dostępność macOS (`AXUIElement`) nie
  udostępnia tych atrybutów dla okien innych aplikacji; zobacz
  [platforms.md](../../platforms.md) i [freebsd-macos-audit.md](../../freebsd-macos-audit.md).

# Instalacja ahk w systemie FreeBSD

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: Polski


> **Powiązane strony:** [Przewodnik po platformie FreeBSD](../../platforms/freebsd.md) · [Portal platform](../../platforms.md) · [Audyt macOS i FreeBSD](../../freebsd-macos-audit.md) · Inne systemy: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

Przewodnik instalacji dla FreeBSD (natywny backend X11). FreeBSD instaluje się
obecnie ze źródeł przez Cargo; gotowe archiwa wydań nie są jeszcze publikowane
dla FreeBSD.

- [1. Instalacja zależności](#1-instalacja-zależności)
- [2. Instalacja ahk](#2-instalacja-ahk)
- [3. Opcjonalnie: montowanie procfs dla pamięci procesów](#3-opcjonalnie-montowanie-procfs-dla-pamięci-procesów)
- [4. Sprawdzenie, czy działa](#4-sprawdzenie-czy-działa)
- [Aktualizacja i usunięcie](#aktualizacja-i-usunięcie)
- [Co działa na FreeBSD](#co-działa-na-freebsd)

---

## 1. Instalacja zależności

Zainstaluj łańcuch narzędzi Rust oraz biblioteki wykonawcze X11, które backend
pulpitu ładuje dynamicznie w czasie działania:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

Jeśli Twoje skrypty otwierają okna `Gui` lub ikony w zasobniku przez pomocnik
GTK, zainstaluj także Python i powiązania GTK 3:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(Dostosuj prefiks `py311-`, jeśli gałąź pakietów FreeBSD używa nowszej domyślnej
wersji Pythona.)

---

## 2. Instalacja ahk

### Z crates.io

```sh
cargo install ahk-cli
```

Upewnij się, że `~/.cargo/bin` znajduje się w `PATH`.

### Z kopii repozytorium git

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

Plik binarny powstaje w `target/release/ahk`. Skopiuj go razem z katalogiem
`helper/` (`crates/ahk-box/helper/`), jeśli planujesz używać pomocników GTK do
GUI i zasobnika:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3. Opcjonalnie: montowanie procfs dla pamięci procesów

Skrypty, które czytają pamięć procesów przez `/proc/self/mem`, wymagają
zamontowanego `procfs`:

```sh
sudo mount -t procfs proc /proc
```

Aby ustawienie przetrwało ponowne uruchomienia, dodaj do `/etc/fstab`:

```text
proc /proc procfs rw 0 0
```

---

## 4. Sprawdzenie, czy działa

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

Pierwszy wiersz wypisuje liczbę pozycji w podsumowaniu powierzchni; drugi
wykonuje jednolinijkowy skrypt v2 i wypisuje raport JSON zawierający
`"output":["hello"]`.

---

## Aktualizacja i usunięcie

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **Instalacja ręczna:** przebuduj i zastąp `~/.local/opt/ahk/ahk` albo uruchom
  `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Co działa na FreeBSD

FreeBSD używa natywnego backendu X11:

- wejście z klawiatury i wskaźnika przez XTEST
- skróty klawiszowe okna głównego przez `XGrabKey`
- listowanie okien, aktywacja, geometria, style i komunikaty przez Xlib
- wyliczanie monitorów RandR 1.4/1.5 oraz przechwytywanie ekranu przez `XGetImage`
- natywne `dlopen`/`dlsym` (`DllCall`)
- `/proc/self/mem`, gdy `procfs` jest zamontowany

Zobacz [platforms.md](../../platforms.md), [freebsd-macos-audit.md](../../freebsd-macos-audit.md)
i [capabilities.md](../../capabilities.md), aby poznać pełne zestawienie dla każdego hosta.

# ahk unter FreeBSD installieren

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: Deutsch


> **Verwandte Seiten:** [FreeBSD-Plattformleitfaden](../../platforms/freebsd.md) · [Plattform-Portal](../../platforms.md) · [macOS- und FreeBSD-Audit](../../freebsd-macos-audit.md) · Andere Systeme: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

Installationsanleitung für FreeBSD (natives X11-Backend). FreeBSD wird
derzeit aus den Quellen über Cargo installiert; vorab gebaute
Release-Archive werden für FreeBSD noch nicht veröffentlicht.

- [1. Abhängigkeiten installieren](#1-abhängigkeiten-installieren)
- [2. ahk installieren](#2-ahk-installieren)
- [3. Optional: procfs für den Prozessspeicher einhängen](#3-optional-procfs-für-den-prozessspeicher-einhängen)
- [4. Prüfen, ob es funktioniert](#4-prüfen-ob-es-funktioniert)
- [Aktualisieren und entfernen](#aktualisieren-und-entfernen)
- [Was unter FreeBSD funktioniert](#was-unter-freebsd-funktioniert)

---

## 1. Abhängigkeiten installieren

Installieren Sie die Rust-Toolchain und die X11-Laufzeitbibliotheken, die das
Desktop-Backend zur Laufzeit dynamisch lädt:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

Wenn Ihre Skripte über den GTK-Helfer `Gui`-Fenster oder Tray-Symbole öffnen,
installieren Sie außerdem Python und die GTK-3-Bindings:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(Passen Sie das Präfix `py311-` an, wenn Ihr FreeBSD-Paketzweig eine neuere
Standardversion von Python verwendet.)

---

## 2. ahk installieren

### Von crates.io

```sh
cargo install ahk-cli
```

Stellen Sie sicher, dass `~/.cargo/bin` in Ihrem `PATH` steht.

### Aus einem Git-Checkout

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

Das Binary wird unter `target/release/ahk` gebaut. Kopieren Sie es neben das
Verzeichnis `helper/` (`crates/ahk-box/helper/`), wenn Sie die GTK-Helfer für
GUI und Tray nutzen wollen:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3. Optional: procfs für den Prozessspeicher einhängen

Skripte, die Prozessspeicher über `/proc/self/mem` lesen, setzen voraus, dass
`procfs` eingehängt ist:

```sh
sudo mount -t procfs proc /proc
```

Um das über Neustarts hinweg zu behalten, fügen Sie Folgendes zu `/etc/fstab`
hinzu:

```text
proc /proc procfs rw 0 0
```

---

## 4. Prüfen, ob es funktioniert

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

Die erste Zeile gibt die Zusammenfassung der Oberfläche samt Anzahl aus; die
zweite führt ein einzeiliges v2-Skript aus und gibt den JSON-Bericht aus, der
`"output":["hello"]` enthält.

---

## Aktualisieren und entfernen

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **Manuelle Installation:** das Binary neu bauen und `~/.local/opt/ahk/ahk`
  ersetzen, oder `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk` ausführen.

---

## Was unter FreeBSD funktioniert

FreeBSD verwendet das native X11-Backend:

- XTEST-Eingabe für Tastatur und Zeiger
- Hotkeys über `XGrabKey` am Root-Fenster
- Auflisten, Aktivieren, Geometrie, Stile und Nachrichten von Fenstern über Xlib
- Monitoraufzählung über RandR 1.4/1.5 und Bildschirmaufnahme mit `XGetImage`
- Natives `dlopen`/`dlsym` (`DllCall`)
- `/proc/self/mem`, wenn `procfs` eingehängt ist

Die vollständige Aufschlüsselung Host für Host steht in
[platforms.md](../../platforms.md), [freebsd-macos-audit.md](../../freebsd-macos-audit.md)
und [capabilities.md](../../capabilities.md).

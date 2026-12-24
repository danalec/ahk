# ahk unter macOS installieren

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: Deutsch


> **Verwandte Seiten:** [macOS-Plattformleitfaden](../../platforms/macos.md) · [Plattform-Portal](../../platforms.md) · [macOS- und FreeBSD-Audit](../../freebsd-macos-audit.md) · Andere Systeme: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

Schritt-für-Schritt-Installationsanleitung für macOS (Apple Silicon `aarch64`,
Intel `x86_64` und universal2-Binaries).

- [Welche Release-Datei wählen](#welche-release-datei-wählen)
- [Möglichkeit 1: Homebrew](#möglichkeit-1-homebrew)
- [Möglichkeit 2: Release-Archiv](#möglichkeit-2-release-archiv)
- [Berechtigungen für die Desktop-Automatisierung](#berechtigungen-für-die-desktop-automatisierung)
- [Optional: GUI-Helfer (PyObjC)](#optional-gui-helfer-pyobjc)
- [Prüfen, ob es funktioniert](#prüfen-ob-es-funktioniert)
- [Aktualisieren und entfernen](#aktualisieren-und-entfernen)
- [Wenn etwas schiefgeht](#wenn-etwas-schiefgeht)

---

## Welche Release-Datei wählen

Prüfen Sie Ihre Architektur im Terminal:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

Laden Sie das passende Archiv (und seine `.sha256`-Prüfsumme) von der
[neuesten Veröffentlichung](https://github.com/danalec/ahk/releases/latest)
herunter:

| Ihr Mac | Release-Archiv | Mindestversion von macOS |
|---|---|---|
| Jeder Mac (Apple Silicon oder Intel) | `ahk-v0.9.17-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64`: M1/M2/M3/M4) | `ahk-v0.9.17-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.17-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.17` ist die Version des Releases, gegen das diese Seite geschrieben wurde;
ersetzen Sie sie bei späteren Releases durch die neuere Versionsnummer.

---

## Möglichkeit 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

Zum späteren Aktualisieren: `brew upgrade ahk`.
Zum Deinstallieren: `brew uninstall ahk`.

---

## Möglichkeit 2: Release-Archiv

1. **Laden Sie das Archiv und die Prüfsumme herunter** (Beispiel mit
   `universal2`, das sowohl auf Apple Silicon als auch auf Intel-Macs nativ
   läuft):

   ```sh
   VER=0.9.17
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **Prüfen Sie die Prüfsumme**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   Die Ausgabe muss auf `: OK` enden.

3. **Entpacken Sie das Archiv und installieren Sie es in Ihren `PATH`**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Entfernen Sie die Gatekeeper-Quarantäne.** Release-Binaries sind nicht mit
   einer Apple Developer ID signiert, daher legt macOS heruntergeladene Dateien
   in Quarantäne, bis Sie das erweiterte Attribut löschen:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **Stellen Sie sicher, dass `~/.local/bin` in Ihrem `PATH` steht** (bei
   `zsh`, der Standard-Shell von macOS):

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## Berechtigungen für die Desktop-Automatisierung

Reine Skripte (Dateien, Mathematik, Text, JSON, Regex) brauchen keine
zusätzlichen Berechtigungen. Skripte, die Tasten oder Klicks senden, globale
Hotkeys oder Hotstrings registrieren, `InputHook` ausführen oder Fenster
anderer Anwendungen inspizieren oder verschieben, benötigen
macOS-Datenschutzfreigaben für die Terminal-App, die `ahk` ausführt (Terminal,
iTerm2, WezTerm usw.):

1. **Systemeinstellungen → Datenschutz & Sicherheit → Bedienungshilfen**:
   aktivieren Sie Ihre Terminal-App (erforderlich für `Send`, `Click`,
   `WinMove`, `WinActivate`, `ControlGet*` und die Fensterinspektion über
   `AXUIElement`).
2. **Systemeinstellungen → Datenschutz & Sicherheit → Eingabeüberwachung**:
   aktivieren Sie Ihre Terminal-App (erforderlich für `CGEventTap`-Hotstrings
   und ein laufendes `InputHook`).
3. **Systemeinstellungen → Datenschutz & Sicherheit → Bildschirm- & Systemaudioaufnahme**:
   aktivieren Sie Ihre Terminal-App, wenn Ihr Skript `PixelGetColor`,
   `PixelSearch` oder `ImageSearch` verwendet.

Starten Sie das Terminal nach dem Erteilen der Berechtigungen neu.

---

## Optional: GUI-Helfer (PyObjC)

Skripte, die unter macOS die Klasse `Gui` verwenden, nutzen den Cocoa-Helfer
(`crates/ahk-box/helper/ahk-gui-mac.py`), der auf Python 3 und
`pyobjc-framework-Cocoa` aufsetzt. Wenn Sie aus den Quellen bauen oder den
Helfer neben dem Binary behalten, installieren Sie PyObjC in einer virtuellen
Umgebung:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## Prüfen, ob es funktioniert

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

Die erste Zeile gibt die Zusammenfassung der Oberfläche samt Anzahl aus; die
zweite führt ein einzeiliges v2-Skript aus und gibt den JSON-Bericht aus, der
`"output":["hello"]` enthält.

---

## Aktualisieren und entfernen

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **Release-Archiv:** das neuere Archiv herunterladen und nach
  `~/.local/opt/ahk` entpacken, dann
  `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk` erneut ausführen.
  Zum Entfernen: `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Wenn etwas schiefgeht

- **„ahk“ kann nicht geöffnet werden, weil der Entwickler nicht verifiziert
  werden kann.** Führen Sie
  `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"` aus.
- **Hotkeys, Hotstrings, `Send` oder `WinList` schlagen fehl oder sehen keine
  Fenster.** Erteilen Sie Ihrer Terminal-App in den Systemeinstellungen
  **Bedienungshilfen** und **Eingabeüberwachung**, und starten Sie das Terminal
  danach neu.
- **Immer-im-Vordergrund, Transparenz (`WinSetTransparent`) oder Fensterregion
  (`WinSetRegion`) werden verweigert.** Die Bedienungshilfen von macOS
  (`AXUIElement`) stellen diese Attribute für Fenster anderer Anwendungen nicht
  bereit; siehe [platforms.md](../../platforms.md) und
  [freebsd-macos-audit.md](../../freebsd-macos-audit.md).

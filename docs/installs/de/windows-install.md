# ahk unter Windows installieren

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: Deutsch


> **Verwandte Seiten:** [Windows-Plattformleitfaden](../../platforms/windows.md) · [Plattform-Portal](../../platforms.md) · [Altes Windows (XP/7)](../../windows-legacy.md) · Andere Systeme: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Schritt-für-Schritt-Installationsanleitung für Windows (Windows 10/11 x64,
Windows 11 ARM64, 32-Bit-Windows und das alte Windows XP).

- [Welche Release-Datei wählen](#welche-release-datei-wählen)
- [Möglichkeit 1: Winget](#möglichkeit-1-winget)
- [Möglichkeit 2: Scoop](#möglichkeit-2-scoop)
- [Möglichkeit 3: Portables ZIP-Archiv](#möglichkeit-3-portables-zip-archiv)
- [Prüfen, ob es funktioniert](#prüfen-ob-es-funktioniert)
- [Aktualisieren und entfernen](#aktualisieren-und-entfernen)
- [Wenn etwas schiefgeht](#wenn-etwas-schiefgeht)

---

## Welche Release-Datei wählen

Prüfen Sie Ihre Architektur in PowerShell:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

Laden Sie das passende ZIP (und seine `.sha256`-Prüfsumme) von der
[neuesten Veröffentlichung](https://github.com/danalec/ahk/releases/latest)
herunter:

| Ihr Windows | Release-Archiv | Hinweise |
|---|---|---|
| Windows 10 / 11 (64-Bit x86_64) | `ahk-v0.9.10-x86_64-windows.zip` | Bindet die C-Laufzeit statisch ein; läuft auf einem sauberen Windows 10/11 ohne VC++ Redistributable |
| Windows 11 auf ARM (Snapdragon / ARM64) | `ahk-v0.9.10-aarch64-windows.zip` | Natives ARM64-Binary mit statischer CRT; `DllCall` wird verweigert, bis eine ARM64-Trampoline hinzugefügt ist |
| 32-Bit-Windows (XP SP3 bis Windows 10 32-Bit) | `ahk-v0.9.10-i686-windows-xp.zip` | Gebaut für die Importschwelle von XP SP3; läuft auf jedem 32-Bit- oder 64-Bit-Windows |
| Windows XP x64 SP2 | `ahk-v0.9.10-x86_64-windows-xp.zip` | Gebaut für die Importschwelle von XP x64 SP2 (siehe [windows-legacy.md](../../windows-legacy.md)) |

`0.9.10` ist die Version des Releases, gegen das diese Seite geschrieben wurde;
ersetzen Sie sie bei späteren Releases durch die neuere Versionsnummer.

---

## Möglichkeit 1: Winget

Öffnen Sie PowerShell oder Windows Terminal und führen Sie aus:

```powershell
winget install danalec.ahk
```

Zum späteren Aktualisieren: `winget upgrade danalec.ahk`.
Zum Deinstallieren: `winget uninstall danalec.ahk`.

---

## Möglichkeit 2: Scoop

Wenn Sie [Scoop](https://scoop.sh) verwenden:

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

Zum späteren Aktualisieren: `scoop update ahk`.
Zum Deinstallieren: `scoop uninstall ahk`.

---

## Möglichkeit 3: Portables ZIP-Archiv

1. **Laden Sie das ZIP und seine `.sha256`-Datei herunter** von der
   [neuesten Veröffentlichung](https://github.com/danalec/ahk/releases/latest),
   oder über PowerShell (Beispiel für x64):

   ```powershell
   $ver = "0.9.10"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **Prüfen Sie die SHA-256-Prüfsumme**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **Entpacken Sie es in einen dauerhaften Ordner** (zum Beispiel
   `%LOCALAPPDATA%\Programs\ahk`):

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   Die ausführbare Datei liegt im entpackten Unterordner (zum Beispiel
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.10-x86_64-windows\ahk.exe`). Sie können
   `ahk.exe`, `README.md` und `LICENSE` direkt nach `$dest` verschieben.

4. **Fügen Sie `$dest` Ihrem Benutzer-`PATH` hinzu** (öffnen Sie danach ein
   neues Terminal):

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## Prüfen, ob es funktioniert

In einem neuen PowerShell- oder Eingabeaufforderungsfenster:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

Der erste Befehl gibt die Zusammenfassung der Oberfläche samt Anzahl aus. Der
zweite führt ein einzeiliges v2-Skript aus und gibt den JSON-Bericht aus, der
`"output":["hello"]` enthält.

So führen Sie eine `.ahk`-Datei aus:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## Aktualisieren und entfernen

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **Portables ZIP:** `ahk.exe` durch das neuere Release-Archiv ersetzen oder
  `%LOCALAPPDATA%\Programs\ahk` löschen, um es zu entfernen.

---

## Wenn etwas schiefgeht

- **Windows SmartScreen meldet „Windows hat Ihren PC geschützt“.** Das
  Release-Binary ist nicht mit Authenticode signiert. Prüfen Sie zuerst die
  `.sha256`-Prüfsumme und klicken Sie dann auf **Weitere Informationen →
  Trotzdem ausführen** (oder führen Sie `Unblock-File .\ahk.exe` in PowerShell
  aus).
- **`ahk` wird nicht als interner oder externer Befehl erkannt.** Schließen Sie
  Ihr Terminal und öffnen Sie es neu, damit der aktualisierte Benutzer-`PATH`
  wirksam wird, oder prüfen Sie, ob `ahk.exe` direkt in dem Ordner liegt, der zu
  `PATH` hinzugefügt wurde.
- **`DllCall` schlägt unter Windows 11 ARM64 fehl.** Native ARM64-Trampolinen
  für `DllCall` sind noch nicht implementiert; alle anderen
  Windows-Fähigkeiten (GUI, Fenster, Eingabe, Hotkeys, COM, Registry, Dateien)
  laufen nativ. Wenn Sie `DllCall` heute auf ARM64 brauchen, verwenden Sie das
  Archiv `x86_64-windows` unter der eingebauten x64-Emulation von Windows 11.
- **Ausführen unter Windows XP oder Windows 7.** Die gemessene Importschwelle
  und die Details der Ziele stehen in [windows-legacy.md](../../windows-legacy.md).

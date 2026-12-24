# Installare ahk su Windows

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: Italiano


> **Pagine correlate:** [Guida della piattaforma Windows](../../platforms/windows.md) · [Portale delle piattaforme](../../platforms.md) · [Windows legacy (XP/7)](../../windows-legacy.md) · Altri sistemi operativi: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Guida passo per passo all'installazione su Windows (Windows 10/11 x64, Windows
11 ARM64, Windows a 32 bit e Windows XP legacy).

- [Quale file della release scegliere](#quale-file-della-release-scegliere)
- [Opzione 1: Winget](#opzione-1-winget)
- [Opzione 2: Scoop](#opzione-2-scoop)
- [Opzione 3: Archivio ZIP portatile](#opzione-3-archivio-zip-portatile)
- [Verificare che funzioni](#verificare-che-funzioni)
- [Aggiornare e rimuovere](#aggiornare-e-rimuovere)
- [Quando qualcosa va storto](#quando-qualcosa-va-storto)

---

## Quale file della release scegliere

Controllare l'architettura in PowerShell:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

Scaricare lo ZIP corrispondente (e il suo checksum `.sha256`) dalla
[release più recente](https://github.com/danalec/ahk/releases/latest):

| Il tuo Windows | Archivio della release | Note |
|---|---|---|
| Windows 10 / 11 (64 bit x86_64) | `ahk-v0.9.17-x86_64-windows.zip` | Collega staticamente il runtime C; gira su un Windows 10/11 pulito senza VC++ Redistributable |
| Windows 11 su ARM (Snapdragon / ARM64) | `ahk-v0.9.17-aarch64-windows.zip` | Binario ARM64 nativo con CRT statico; `DllCall` è rifiutato finché non viene aggiunto un trampolino ARM64 |
| Windows a 32 bit (da XP SP3 a Windows 10 32 bit) | `ahk-v0.9.17-i686-windows-xp.zip` | Costruito per la soglia di import di XP SP3; gira su qualsiasi Windows a 32 o 64 bit |
| Windows XP x64 SP2 | `ahk-v0.9.17-x86_64-windows-xp.zip` | Costruito per la soglia di import di XP x64 SP2 (vedere [windows-legacy.md](../../windows-legacy.md)) |

`0.9.17` è la versione della release contro cui questa pagina è stata scritta;
sostituirla con il numero di versione più recente nelle release successive.

---

## Opzione 1: Winget

Aprire PowerShell o Windows Terminal ed eseguire:

```powershell
winget install danalec.ahk
```

Per aggiornare in seguito: `winget upgrade danalec.ahk`.
Per disinstallare: `winget uninstall danalec.ahk`.

---

## Opzione 2: Scoop

Se si usa [Scoop](https://scoop.sh):

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

Per aggiornare in seguito: `scoop update ahk`.
Per disinstallare: `scoop uninstall ahk`.

---

## Opzione 3: Archivio ZIP portatile

1. **Scaricare lo ZIP e il suo file `.sha256`** dalla
   [release più recente](https://github.com/danalec/ahk/releases/latest), o
   tramite PowerShell (esempio per x64):

   ```powershell
   $ver = "0.9.17"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **Verificare il checksum SHA-256**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **Estrarre in una cartella permanente** (per esempio `%LOCALAPPDATA%\Programs\ahk`):

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   L'eseguibile è dentro la sottocartella estratta (per esempio
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.17-x86_64-windows\ahk.exe`). Si possono
   spostare `ahk.exe`, `README.md` e `LICENSE` direttamente in `$dest`.

4. **Aggiungere `$dest` al `PATH` dell'utente** (poi aprire un nuovo terminale):

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## Verificare che funzioni

In una nuova finestra di PowerShell o del Prompt dei comandi:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

Il primo comando stampa il conteggio del riepilogo della superficie. Il secondo
esegue uno script v2 di una riga e stampa il report JSON che contiene
`"output":["hello"]`.

Per eseguire un file `.ahk`:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## Aggiornare e rimuovere

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **ZIP portatile:** sostituire `ahk.exe` con l'archivio della release più
  recente, o eliminare `%LOCALAPPDATA%\Programs\ahk` per rimuoverlo.

---

## Quando qualcosa va storto

- **Windows SmartScreen avverte "Windows protected your PC".** Il binario della
  release non è firmato con Authenticode. Verificare prima il checksum
  `.sha256`, poi fare clic su **More info → Run anyway** (o eseguire
  `Unblock-File .\ahk.exe` in PowerShell).
- **`ahk` non è riconosciuto come comando interno o esterno.** Chiudere e
  riaprire il terminale perché il `PATH` dell'utente aggiornato abbia effetto,
  oppure confermare che `ahk.exe` stia direttamente nella cartella aggiunta al
  `PATH`.
- **`DllCall` fallisce su Windows 11 ARM64.** I trampolini `DllCall` ARM64
  nativi non sono ancora implementati; tutte le altre capacità di Windows (GUI,
  finestre, input, hotkey, COM, registro, file) girano in modo nativo. Se serve
  `DllCall` su ARM64 oggi, usare l'archivio `x86_64-windows` sotto l'emulazione
  x64 integrata di Windows 11.
- **Esecuzione su Windows XP o Windows 7.** Vedere [windows-legacy.md](../../windows-legacy.md)
  per la soglia di import misurata e i dettagli dei target.

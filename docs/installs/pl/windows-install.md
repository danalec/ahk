# Instalacja ahk w systemie Windows

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: Polski


> **Powiązane strony:** [Przewodnik po platformie Windows](../../platforms/windows.md) · [Portal platform](../../platforms.md) · [Starsze Windows (XP/7)](../../windows-legacy.md) · Inne systemy: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Przewodnik instalacji krok po kroku dla systemu Windows (Windows 10/11 x64,
Windows 11 ARM64, 32-bitowy Windows oraz starszy Windows XP).

- [Który plik wydania wybrać](#który-plik-wydania-wybrać)
- [Opcja 1: Winget](#opcja-1-winget)
- [Opcja 2: Scoop](#opcja-2-scoop)
- [Opcja 3: Przenośne archiwum ZIP](#opcja-3-przenośne-archiwum-zip)
- [Sprawdzenie, czy działa](#sprawdzenie-czy-działa)
- [Aktualizacja i usunięcie](#aktualizacja-i-usunięcie)
- [Gdy coś pójdzie nie tak](#gdy-coś-pójdzie-nie-tak)

---

## Który plik wydania wybrać

Sprawdź swoją architekturę w PowerShell:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

Pobierz pasujący plik ZIP (oraz jego sumę kontrolną `.sha256`) z
[najnowszego wydania](https://github.com/danalec/ahk/releases/latest):

| Twój Windows | Archiwum wydania | Uwagi |
|---|---|---|
| Windows 10 / 11 (64-bit x86_64) | `ahk-v0.9.16-x86_64-windows.zip` | Statycznie linkuje bibliotekę wykonawczą C; działa na czystym Windows 10/11 bez VC++ Redistributable |
| Windows 11 na ARM (Snapdragon / ARM64) | `ahk-v0.9.16-aarch64-windows.zip` | Natywny plik binarny ARM64 ze statycznym CRT; wywołanie `DllCall` jest odrzucane, dopóki nie zostanie dodana trampolina ARM64 |
| 32-bitowy Windows (od XP SP3 do 32-bitowego Windows 10) | `ahk-v0.9.16-i686-windows-xp.zip` | Zbudowany pod minimalny poziom importu XP SP3; działa na każdym 32- lub 64-bitowym Windows |
| Windows XP x64 SP2 | `ahk-v0.9.16-x86_64-windows-xp.zip` | Zbudowany pod minimalny poziom importu XP x64 SP2 (zob. [windows-legacy.md](../../windows-legacy.md)) |

`0.9.16` to wersja wydania, według której powstała ta strona; w późniejszych
wydaniach zastąp ją nowszym numerem wersji.

---

## Opcja 1: Winget

Otwórz PowerShell lub Windows Terminal i uruchom:

```powershell
winget install danalec.ahk
```

Aby później zaktualizować: `winget upgrade danalec.ahk`.
Aby odinstalować: `winget uninstall danalec.ahk`.

---

## Opcja 2: Scoop

Jeśli używasz [Scoop](https://scoop.sh):

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

Aby później zaktualizować: `scoop update ahk`.
Aby odinstalować: `scoop uninstall ahk`.

---

## Opcja 3: Przenośne archiwum ZIP

1. **Pobierz plik ZIP i jego plik `.sha256`** z
   [najnowszego wydania](https://github.com/danalec/ahk/releases/latest) albo
   przez PowerShell (przykład dla x64):

   ```powershell
   $ver = "0.9.16"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **Zweryfikuj sumę kontrolną SHA-256**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **Rozpakuj do stałego folderu** (na przykład `%LOCALAPPDATA%\Programs\ahk`):

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   Plik wykonywalny znajduje się w rozpakowanym podfolderze (na przykład
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.16-x86_64-windows\ahk.exe`). Możesz
   przenieść `ahk.exe`, `README.md` i `LICENSE` bezpośrednio do `$dest`.

4. **Dodaj `$dest` do `PATH` użytkownika** (potem otwórz nowy terminal):

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## Sprawdzenie, czy działa

W nowym oknie PowerShell lub wiersza poleceń:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

Pierwsze polecenie wypisuje liczbę pozycji w podsumowaniu powierzchni. Drugie
wykonuje jednolinijkowy skrypt v2 i wypisuje raport JSON zawierający
`"output":["hello"]`.

Aby uruchomić plik `.ahk`:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## Aktualizacja i usunięcie

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **Przenośny ZIP:** zastąp `ahk.exe` nowszym archiwum wydania albo usuń
  `%LOCALAPPDATA%\Programs\ahk`, aby go pozbyć się z systemu.

---

## Gdy coś pójdzie nie tak

- **Windows SmartScreen wyświetla komunikat „Windows chronił Twój komputer”.**
  Plik binarny wydania nie jest podpisany przez Authenticode. Najpierw zweryfikuj
  sumę kontrolną `.sha256`, a następnie kliknij **Więcej informacji → Uruchom
  mimo to** (albo uruchom `Unblock-File .\ahk.exe` w PowerShell).
- **Polecenie `ahk` nie jest rozpoznawane jako wewnętrzne lub zewnętrzne.**
  Zamknij i otwórz ponownie terminal, aby zaktualizowany `PATH` użytkownika
  zaczął działać, albo upewnij się, że `ahk.exe` leży bezpośrednio w folderze
  dodanym do `PATH`.
- **`DllCall` nie działa na Windows 11 ARM64.** Natywne trampoliny `DllCall` dla
  ARM64 nie są jeszcze zaimplementowane; wszystkie pozostałe możliwości Windows
  (GUI, okna, wejście, skróty klawiszowe, COM, rejestr, pliki) działają natywnie.
  Jeśli potrzebujesz `DllCall` na ARM64 już teraz, użyj archiwum
  `x86_64-windows` w ramach wbudowanej w Windows 11 emulacji x64.
- **Uruchamianie na Windows XP lub Windows 7.** Zobacz
  [windows-legacy.md](../../windows-legacy.md), aby poznać zmierzony minimalny
  poziom importu i szczegóły dotyczące celu.

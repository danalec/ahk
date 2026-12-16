# Установка ahk на Windows

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: Русский


> **Связанные страницы:** [Руководство по платформе Windows](../../platforms/windows.md) · [Портал платформ](../../platforms.md) · [Устаревшие версии Windows (XP/7)](../../windows-legacy.md) · Другие ОС: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Пошаговое руководство по установке для Windows (Windows 10/11 x64, Windows 11
ARM64, 32-битной Windows и устаревшей Windows XP).

- [Какой файл релиза выбрать](#какой-файл-релиза-выбрать)
- [Вариант 1: Winget](#вариант-1-winget)
- [Вариант 2: Scoop](#вариант-2-scoop)
- [Вариант 3: Портативный ZIP-архив](#вариант-3-портативный-zip-архив)
- [Проверка работы](#проверка-работы)
- [Обновление и удаление](#обновление-и-удаление)
- [Когда что-то идёт не так](#когда-что-то-идёт-не-так)

---

## Какой файл релиза выбрать

Проверьте свою архитектуру в PowerShell:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

Загрузите подходящий ZIP (и его контрольную сумму `.sha256`) из
[последнего релиза](https://github.com/danalec/ahk/releases/latest):

| Ваша Windows | Архив релиза | Примечания |
|---|---|---|
| Windows 10 / 11 (64-битная x86_64) | `ahk-v0.9.10-x86_64-windows.zip` | Статически связывает среду выполнения C; работает на чистой Windows 10/11 без VC++ Redistributable |
| Windows 11 на ARM (Snapdragon / ARM64) | `ahk-v0.9.10-aarch64-windows.zip` | Нативный двоичный файл ARM64 со статическим CRT; `DllCall` отклоняется, пока не добавлен трамплин ARM64 |
| 32-битная Windows (от XP SP3 до 32-битной Windows 10) | `ahk-v0.9.10-i686-windows-xp.zip` | Собран под нижнюю границу импортов XP SP3; работает на любой 32- или 64-битной Windows |
| Windows XP x64 SP2 | `ahk-v0.9.10-x86_64-windows-xp.zip` | Собран под нижнюю границу импортов XP x64 SP2 (см. [windows-legacy.md](../../windows-legacy.md)) |

`0.9.10` — это версия релиза, для которой писалась эта страница; в последующих
релизах замените её на более новый номер версии.

---

## Вариант 1: Winget

Откройте PowerShell или Windows Terminal и выполните:

```powershell
winget install danalec.ahk
```

Обновление позже: `winget upgrade danalec.ahk`.
Удаление: `winget uninstall danalec.ahk`.

---

## Вариант 2: Scoop

Если вы используете [Scoop](https://scoop.sh):

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

Обновление позже: `scoop update ahk`.
Удаление: `scoop uninstall ahk`.

---

## Вариант 3: Портативный ZIP-архив

1. **Загрузите ZIP и файл `.sha256` к нему** из
   [последнего релиза](https://github.com/danalec/ahk/releases/latest) или через
   PowerShell (пример для x64):

   ```powershell
   $ver = "0.9.10"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **Проверьте контрольную сумму SHA-256**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **Распакуйте в постоянную папку** (например, `%LOCALAPPDATA%\Programs\ahk`):

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   Исполняемый файл находится внутри распакованного подкаталога (например,
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.10-x86_64-windows\ahk.exe`). Вы можете
   переместить `ahk.exe`, `README.md` и `LICENSE` прямо в `$dest`.

4. **Добавьте `$dest` в ваш пользовательский `PATH`** (после этого откройте
   новый терминал):

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## Проверка работы

В новом окне PowerShell или командной строки:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

Первая команда выводит сводное количество возможностей. Вторая выполняет
однострочный скрипт v2 и выводит отчёт JSON, содержащий `"output":["hello"]`.

Чтобы запустить файл `.ahk`:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## Обновление и удаление

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **Портативный ZIP:** замените `ahk.exe` более новым архивом релиза или
  удалите `%LOCALAPPDATA%\Programs\ahk`, чтобы удалить программу.

---

## Когда что-то идёт не так

- **Windows SmartScreen выдаёт предупреждение о защите вашего компьютера.**
  Двоичный файл релиза не подписан Authenticode. Сначала проверьте
  контрольную сумму `.sha256`, затем нажмите **Подробнее → Выполнить всё
  равно** (или выполните `Unblock-File .\ahk.exe` в PowerShell).
- **Команда `ahk` не распознана как внутренняя или внешняя команда.** Закройте и снова
  откройте терминал, чтобы обновлённый пользовательский `PATH` вступил в силу,
  или убедитесь, что `ahk.exe` лежит непосредственно в папке, добавленной в
  `PATH`.
- **`DllCall` не работает на Windows 11 ARM64.** Нативные трамплины `DllCall`
  для ARM64 ещё не реализованы; все остальные возможности Windows (GUI, окна,
  ввод, горячие клавиши, COM, реестр, файлы) работают нативно. Если вам нужен
  `DllCall` на ARM64 уже сейчас, используйте архив `x86_64-windows` под
  встроенной в Windows 11 эмуляцией x64.
- **Запуск на Windows XP или Windows 7.** См. [windows-legacy.md](../../windows-legacy.md)
  с измеренной нижней границей импортов и подробностями о целевых системах.

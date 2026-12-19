# Установка ahk на macOS

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: Русский


> **Связанные страницы:** [Руководство по платформе macOS](../../platforms/macos.md) · [Портал платформ](../../platforms.md) · [Аудит macOS и FreeBSD](../../freebsd-macos-audit.md) · Другие ОС: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

Пошаговое руководство по установке для macOS (Apple Silicon `aarch64`, Intel
`x86_64` и универсальные двоичные файлы universal2).

- [Какой файл релиза выбрать](#какой-файл-релиза-выбрать)
- [Вариант 1: Homebrew](#вариант-1-homebrew)
- [Вариант 2: Архив релиза](#вариант-2-архив-релиза)
- [Разрешения для автоматизации рабочего стола](#разрешения-для-автоматизации-рабочего-стола)
- [Необязательно: помощник GUI (PyObjC)](#необязательно-помощник-gui-pyobjc)
- [Проверка работы](#проверка-работы)
- [Обновление и удаление](#обновление-и-удаление)
- [Когда что-то идёт не так](#когда-что-то-идёт-не-так)

---

## Какой файл релиза выбрать

Проверьте свою архитектуру в Терминале:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

Загрузите подходящий архив (и его контрольную сумму `.sha256`) из
[последнего релиза](https://github.com/danalec/ahk/releases/latest):

| Ваш Mac | Архив релиза | Минимальная версия macOS |
|---|---|---|
| Любой Mac (Apple Silicon или Intel) | `ahk-v0.9.13-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64`: M1/M2/M3/M4) | `ahk-v0.9.13-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.13-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.13` — это версия релиза, для которой писалась эта страница; в последующих
релизациях замените её на более новый номер версии.

---

## Вариант 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

Обновление позже: `brew upgrade ahk`.
Удаление: `brew uninstall ahk`.

---

## Вариант 2: Архив релиза

1. **Загрузите архив и контрольную сумму** (пример с `universal2`, который
   работает нативно и на Apple Silicon, и на Intel Mac):

   ```sh
   VER=0.9.13
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **Проверьте контрольную сумму**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   Вывод должен заканчиваться на `: OK`.

3. **Распакуйте и установите в свой `PATH`**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Снимите карантин Gatekeeper.** Двоичные файлы релизов не подписаны
   идентификатором разработчика Apple, поэтому macOS держит загруженные файлы
   в карантине, пока вы не сбросите расширенный атрибут:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **Убедитесь, что `~/.local/bin` входит в ваш `PATH`** (для `zsh`, оболочки
   macOS по умолчанию):

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## Разрешения для автоматизации рабочего стола

Для запуска чистых скриптов (файлы, математика, текст, JSON, регулярные
выражения) дополнительные разрешения не нужны. Скрипты, которые отправляют
нажатия клавиш и щелчки, регистрируют глобальные горячие клавиши или
hotstring'и, запускают `InputHook` либо проверяют или перемещают окна других
приложений, требуют разрешений конфиденциальности macOS для приложения
терминала, в котором запущен `ahk` (Terminal, iTerm2, WezTerm и т. п.):

1. **Системные настройки → Конфиденциальность и безопасность → Универсальный
   доступ**: включите ваше приложение терминала (требуется для `Send`, `Click`,
   `WinMove`, `WinActivate`, `ControlGet*` и просмотра окон через
   `AXUIElement`).
2. **Системные настройки → Конфиденциальность и безопасность → Мониторинг
   ввода**: включите ваше приложение терминала (требуется для hotstring'ов
   через `CGEventTap` и работающего `InputHook`).
3. **Системные настройки → Конфиденциальность и безопасность → Запись экрана и
   системного звука**: включите ваше приложение терминала, если скрипт
   использует `PixelGetColor`, `PixelSearch` или `ImageSearch`.

После выдачи разрешений перезапустите терминал.

---

## Необязательно: помощник GUI (PyObjC)

Скрипты, использующие класс `Gui` на macOS, применяют помощник Cocoa
(`crates/ahk-box/helper/ahk-gui-mac.py`) на основе Python 3 и
`pyobjc-framework-Cocoa`. Если вы собираете из исходного кода или держите
помощник рядом с двоичным файлом, установите PyObjC в виртуальное окружение:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## Проверка работы

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

Первая строка выводит сводное количество возможностей; вторая выполняет
однострочный скрипт v2 и выводит отчёт JSON, содержащий `"output":["hello"]`.

---

## Обновление и удаление

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **Архив релиза:** загрузите и распакуйте более новый архив в
  `~/.local/opt/ahk`, затем снова выполните `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`.
  Для удаления: `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Когда что-то идёт не так

- **Система не открывает `ahk`, потому что не может проверить разработчика.**
  Выполните
  `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`.
- **Горячие клавиши, hotstring'и, `Send` или `WinList` не работают или не видят
  окон.** Выдайте **Универсальный доступ** и **Мониторинг ввода** вашему
  терминалу в Системных настройках, затем перезапустите терминал.
- **Постоянное поверх всех окон, прозрачность (`WinSetTransparent`) или
  область окна (`WinSetRegion`) отклоняются.** Универсальный доступ macOS
  (`AXUIElement`) не предоставляет эти атрибуты для окон других приложений;
  см. [platforms.md](../../platforms.md) и
  [freebsd-macos-audit.md](../../freebsd-macos-audit.md).

# Установка ahk на FreeBSD

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: Русский


> **Связанные страницы:** [Руководство по платформе FreeBSD](../../platforms/freebsd.md) · [Портал платформ](../../platforms.md) · [Аудит macOS и FreeBSD](../../freebsd-macos-audit.md) · Другие ОС: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

Руководство по установке для FreeBSD (нативный бэкенд X11). В настоящее время
FreeBSD устанавливается из исходного кода через Cargo; готовые архивы релизов
для FreeBSD пока не публикуются.

- [1. Установка зависимостей](#1-установка-зависимостей)
- [2. Установка ahk](#2-установка-ahk)
- [3. Необязательно: монтирование procfs для памяти процессов](#3-необязательно-монтирование-procfs-для-памяти-процессов)
- [4. Проверка работы](#4-проверка-работы)
- [Обновление и удаление](#обновление-и-удаление)
- [Что работает на FreeBSD](#что-работает-на-freebsd)

---

## 1. Установка зависимостей

Установите инструментарий Rust и библиотеки среды выполнения X11, которые
бэкенд рабочего стола загружает динамически во время работы:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

Если ваши скрипты открывают окна `Gui` или значки в трее через помощник GTK,
установите также Python и привязки GTK 3:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(Измените префикс `py311-`, если ваша ветка пакетов FreeBSD использует более
новую версию Python по умолчанию.)

---

## 2. Установка ahk

### Из crates.io

```sh
cargo install ahk-cli
```

Убедитесь, что `~/.cargo/bin` присутствует в вашем `PATH`.

### Из git-репозитория

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

Готовый двоичный файл создаётся в `target/release/ahk`. Скопируйте его рядом с
каталогом `helper/` (`crates/ahk-box/helper/`), если вы планируете использовать
помощники GUI/трея на GTK:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3. Необязательно: монтирование procfs для памяти процессов

Скриптам, которые читают память процессов через `/proc/self/mem`, требуется
смонтированный `procfs`:

```sh
sudo mount -t procfs proc /proc
```

Чтобы настройка сохранялась после перезагрузок, добавьте в `/etc/fstab`:

```text
proc /proc procfs rw 0 0
```

---

## 4. Проверка работы

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

Первая строка выводит сводное количество возможностей; вторая выполняет
однострочный скрипт v2 и выводит отчёт JSON, содержащий `"output":["hello"]`.

---

## Обновление и удаление

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **Ручная установка:** пересоберите и замените `~/.local/opt/ahk/ahk` или
  выполните `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Что работает на FreeBSD

FreeBSD использует нативный бэкенд X11:

- ввод с клавиатуры и указателя через XTEST
- горячие клавиши на корневом окне `XGrabKey`
- перечисление окон, активация, геометрия, стили и обмен сообщениями через Xlib
- перечисление мониторов RandR 1.4/1.5 и захват экрана `XGetImage`
- нативные `dlopen`/`dlsym` (`DllCall`)
- `/proc/self/mem`, когда смонтирован `procfs`

Полную разбивку по каждой хост-системе см. в [platforms.md](../../platforms.md),
[freebsd-macos-audit.md](../../freebsd-macos-audit.md) и
[capabilities.md](../../capabilities.md).

# `LoadPicture`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v1.1.37.02* · function · Захват экрана и пиксельные функции

## Описание

Loads a picture file into a handle for Gui/Menu pictures.

## Синтаксис

```ahk
H := LoadPicture(Filename, Options, ImageType)
```

## Параметры

- **Filename** — The image.
- **Options** — w/h/icon.
- **ImageType** — Receives the type.

## Возвращаемое значение

A handle; 0 if the file is absent (v2.0.33).

## Пример

```ahk
h := LoadPicture("a.png")
```

## См. также

[`Gui`](../gui/Gui.md), [`ImageSearch`](ImageSearch.md)

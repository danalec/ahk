# `DirCopy`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v2.0.33* · command · Операции с файлами и каталогами

## Описание

Copies a directory and everything in it. What is copied is the content of the directory into the destination.

## Синтаксис

```ahk
DirCopy …
```

## Параметры

Source, Dest, [Overwrite]

## Возвращаемое значение

nothing

## Ошибки

Error `Failed` when the source is not a directory, or when the destination is there and the overwrite is not asked for; a name that holds a wildcard is refused, and the reference fails with `Failed` on a wildcard too.

## Пример

```ahk
DirCopy "src", "dst"
```

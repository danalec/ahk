# `Ceil`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v1.1.37.02* · function · Ядро языка: текст, математика и шаблоны

## Описание

The whole number above a number.

## Синтаксис

```ahk
N := Ceil(Number)
```

## Параметры

- **Number** — The value.

## Возвращаемое значение

the whole number, a float when the number was not whole

## Ошибки

a value that is not a number is refused.

## Пример

```ahk
Ceil(1.2)
```

## См. также

[`Floor`](Floor.md), [`Round`](Round.md)

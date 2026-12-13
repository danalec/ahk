# `DateDiff`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v2.0.33* · command · Tarihler ve saatler

## Açıklama

Answers the difference between two moments; the answer is the first date minus the second, truncated towards zero.

## Sözdizimi

```ahk
DateDiff …
```

## Parametreler

DateTime1, DateTime2, Unit

## Dönüş değeri

the difference, as an integer, in the unit that was asked for

## Hatalar

"Parameter #3 of DateDiff is invalid." when the unit is not one of d, h, m and s; a date that v2 cannot read is an invalid parameter.

## Örnek

```ahk
days := DateDiff(20240110, 20240101, "d")
```

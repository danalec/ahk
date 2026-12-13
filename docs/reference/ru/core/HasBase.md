# `HasBase`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v2.0.33* · method · `Object` · Ядро языка: текст, математика и шаблоны

## Описание

Whether the base of an object is another object.

## Синтаксис

```ahk
HasBase 
```

## Параметры

the object, and the base

## Возвращаемое значение

1 when the base is that one, 0 when it is not

## Ошибки

a base that is not an object is refused before the question of the object is asked.

## Пример

```ahk
FileAppend HasBase({a: 1}, {}), "*"
```

# `ComObjFromPtr`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v2.0.33* · function · COM-автоматизация (ComObject)

## Описание

Wraps a COM interface pointer as an object.

## Синтаксис

```ahk
Obj := ComObjFromPtr(Ptr)
```

## Параметры

- **Ptr** — The interface pointer.

## Возвращаемое значение

The object.

## Пример

```ahk
o := ComObjFromPtr(p)
```

## См. также

[`ObjPtr`](ObjPtr.md), [`ComObjQuery`](ComObjQuery.md)

# `ComObjQuery`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v1.1.37.02* · function · COM otomasyonu (ComObject)

## Açıklama

Queries another interface of a COM object.

## Sözdizimi

```ahk
Obj := ComObjQuery(Obj, IID)
```

## Parametreler

- **Obj** — The object.
- **IID** — The interface.

## Dönüş değeri

The interface object.

## Örnek

```ahk
q := ComObjQuery(o, "{...}")
```

## İlgili

[`ComObject`](ComObject.md), [`ComCall`](ComCall.md)

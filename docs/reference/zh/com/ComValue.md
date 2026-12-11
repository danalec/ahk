# `ComValue`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v2.0.33* · class · COM 自动化 (ComObject)

## 描述

Wraps a raw value as a VARIANT of a given type.

## 语法

```ahk
V := ComValue(Type, Value)
```

## 参数

- **Type** — The VARTYPE.
- **Value** — The value.

## 返回值

A COM value.

## 示例

```ahk
v := ComValue(0x4000, 1)
```

## 相关

[`ComObject`](ComObject.md), [`ComCall`](ComCall.md)

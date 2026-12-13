# `RawRead`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · method · `File` · 檔案與目錄操作

## 描述

Reads raw bytes into a Buffer/variable.

## 語法

```ahk
N := File.RawRead(Var, Bytes)
```

## 參數

?.

## 傳回值

The bytes read.

## 範例

```ahk
n := f.RawRead(buf, 16)
```

## 相關

[`File`](File.md), [`RawWrite`](RawWrite.md), [`Buffer`](../native/Buffer.md)

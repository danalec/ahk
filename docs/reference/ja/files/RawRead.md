# `RawRead`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

日本語

*AutoHotkey v2.0.33* · method · `File` · ファイルとディレクトリの操作

## 説明

Reads raw bytes into a Buffer/variable.

## 構文

```ahk
N := File.RawRead(Var, Bytes)
```

## パラメータ

?.

## 戻り値

The bytes read.

## 例

```ahk
n := f.RawRead(buf, 16)
```

## 関連

[`File`](File.md), [`RawWrite`](RawWrite.md), [`Buffer`](../native/Buffer.md)

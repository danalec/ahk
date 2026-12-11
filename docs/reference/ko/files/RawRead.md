# `RawRead`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v2.0.33* · method · `File` · 파일과 디렉터리 작업

## 설명

Reads raw bytes into a Buffer/variable.

## 구문

```ahk
N := File.RawRead(Var, Bytes)
```

## 매개변수

?.

## 반환 값

The bytes read.

## 예제

```ahk
n := f.RawRead(buf, 16)
```

## 관련

[`File`](File.md), [`RawWrite`](RawWrite.md), [`Buffer`](../native/Buffer.md)

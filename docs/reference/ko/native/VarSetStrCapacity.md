# `VarSetStrCapacity`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v2.0.33* · function · 네이티브 함수 호출 (DllCall)

## 설명

Sets the capacity of a variable's string buffer (or frees it).

## 구문

```ahk
VarSetStrCapacity Var, Capacity
```

## 매개변수

- **Var** — The variable.
- **Capacity** — Chars; -1 frees.

## 반환 값

Nothing.

## 예제

```ahk
VarSetStrCapacity s, 1024
```

## 관련

[`StrLen`](../core/StrLen.md), [`Buffer`](Buffer.md)

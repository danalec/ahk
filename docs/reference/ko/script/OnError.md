# `OnError`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v1.1.37.02* · function · 파서와 스크립트 실행

## 설명

Registers the function that handles a failure the script did not catch.

## 구문

```ahk
OnError Function, Add
```

## 매개변수

- **Function** — The callback (Thrown, Mode).
- **Add** — 1/-1.

## 반환 값

the integer 1

## 오류

a callback that is not a function object, or a prototype that does not take two parameters, is refused with "Invalid callback function.".

## 예제

```ahk
OnError((err, mode) => 0)
```

## 관련

[`OnExit`](OnExit.md), [`Throw`](../core/Throw.md)

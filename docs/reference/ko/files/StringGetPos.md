# `StringGetPos`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v1.1.37.02* · command · 파일과 디렉터리 작업

## 설명

The position of a substring (v1, 0-based).

## 구문

```ahk
StringGetPos Out, Haystack, Needle
```

## 매개변수

3..255.

## 반환 값

Nothing; 0-based pos or -1.

## 예제

```ahk
StringGetPos p, s, "x"
```

## 관련

[`InStr`](../core/InStr.md)

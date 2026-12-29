# `A_IsAdmin`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v1.1.37.02* · variable · 파서와 스크립트 실행

## 설명

Whether the script runs with the rights of an administrator: the effective user id, and the root is the one that is zero.

## 구문

```ahk
A_IsAdmin 
```

## 매개변수

nothing; it is a variable, not a call

## 반환 값

1 when the script is elevated, 0 when it is not

## 오류

the read fails when the machine cannot say; the write is refused.

## 예제

```ahk
FileAppend A_IsAdmin, "*"
```

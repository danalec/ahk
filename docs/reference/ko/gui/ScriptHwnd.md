# `ScriptHwnd`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v2.0.33* · variable · GUI 창과 창 자동화

## 설명

The handle of the hidden window of the script, the name the v2 gives it. The window is the one that owns the messages of the session, and the number changes with the run.

## 구문

```ahk
ScriptHwnd 
```

## 매개변수

nothing; it is a variable, not a call

## 반환 값

the handle of the window, as a number

## 오류

the read fails with the reason of the desktop when the desktop has no window of the script; the write is refused.

## 예제

```ahk
FileAppend A_ScriptHwnd, "*"
```

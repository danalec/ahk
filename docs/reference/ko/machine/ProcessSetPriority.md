# `ProcessSetPriority`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v2.0.33* · command · 머신, 프로세스, 환경

## 설명

Sets the priority of a process.

## 구문

```ahk
ProcessSetPriority Priority, NameOrPID
```

## 매개변수

- **Priority** — L/B/N/A/H/R or a number.
- **NameOrPID** — The target.

## 반환 값

Nothing.

## 예제

```ahk
ProcessSetPriority "H", pid
```

## 관련

[`Process`](Process.md)

# `Shutdown`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v1.1.37.02* · command · 머신, 프로세스, 환경

## 설명

Shuts down / logs off / reboots the machine.

## 구문

```ahk
Shutdown Code
```

## 매개변수

- **Code** — The shutdown flags (0 logoff, 1 shutdown, 2 reboot, 4 force, 8 power-down...).

## 반환 값

Nothing.

## 예제

```ahk
Shutdown 2
```

## 관련

[`ExitApp`](../script/ExitApp.md)

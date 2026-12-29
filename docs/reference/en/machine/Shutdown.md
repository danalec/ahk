# `Shutdown`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v1.1.37.02* · command · The machine, the processes and the environment

## Description

Shuts down / logs off / reboots the machine.

## Syntax

```ahk
Shutdown Code
```

## Parameters

- **Code** — The shutdown flags (0 logoff, 1 shutdown, 2 reboot, 4 force, 8 power-down...).

## Return value

Nothing.

## Example

```ahk
Shutdown 2
```

## Related

[`ExitApp`](../script/ExitApp.md)

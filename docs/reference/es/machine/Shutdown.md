# `Shutdown`

| [English](../../en/index.md) | [Español](../../index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Español

*AutoHotkey v1.1.37.02* · command · La máquina, los procesos y el entorno

## Descripción

Shuts down / logs off / reboots the machine.

## Sintaxis

```ahk
Shutdown Code
```

## Parámetros

- **Code** — The shutdown flags (0 logoff, 1 shutdown, 2 reboot, 4 force, 8 power-down...).

## Valor de retorno

Nothing.

## Ejemplo

```ahk
Shutdown 2
```

## Relacionados

[`ExitApp`](../script/ExitApp.md)

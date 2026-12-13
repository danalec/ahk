# `ProcessGetParent`

| [English](../../en/index.md) | [Español](../../index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Español

*AutoHotkey v2.0.33* · command · La máquina, los procesos y el entorno

## Descripción

The parent PID of a process.

## Sintaxis

```ahk
N := ProcessGetParent(NameOrPID)
```

## Parámetros

- **NameOrPID** — The target.

## Valor de retorno

The parent PID.

## Ejemplo

```ahk
pp := ProcessGetParent(pid)
```

## Relacionados

[`ProcessExist`](ProcessExist.md)

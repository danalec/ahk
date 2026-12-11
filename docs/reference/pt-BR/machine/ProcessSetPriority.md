# `ProcessSetPriority`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v2.0.33* · command · A máquina, os processos e o ambiente

## Descrição

Sets the priority of a process.

## Sintaxe

```ahk
ProcessSetPriority Priority, NameOrPID
```

## Parâmetros

- **Priority** — L/B/N/A/H/R or a number.
- **NameOrPID** — The target.

## Valor de retorno

Nothing.

## Exemplo

```ahk
ProcessSetPriority "H", pid
```

## Relacionados

[`Process`](Process.md)

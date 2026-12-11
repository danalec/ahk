# `WinWaitNotActive`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v1.1.37.02* · command · Janelas da GUI e automação de janelas

## Descrição

Espera que nenhuma janela cujo título combine tenha o foco, e diz se é assim.

## Sintaxe

```ahk
WinWaitNotActive WinTitle, Timeout
```

## Parâmetros

WinTitle, WinText, [Timeout], [ExcludeTitle], [ExcludeText]

## Valor de retorno

1 quando nenhuma janela tem o foco, 0 quando ainda há uma no fim do tempo

## Erros

a session that is not Wayland answers "this desktop waits for the windows of a Wayland session, and this session is not Wayland"; the wait is capped at sixty seconds when the timeout is left out.

## Exemplo

```ahk
WinWaitNotActive "Calculator", , 5
```

## Relacionados

[`WinActivate`](WinActivate.md), [`WinExist`](WinExist.md)

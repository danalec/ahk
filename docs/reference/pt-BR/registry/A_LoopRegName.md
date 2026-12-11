# `A_LoopRegName`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v1.1.37.02* · variable · APIs do registro

## Descrição

O nome da chave de registro em que o laço de registro está. O registro é uma coisa do Windows e este runtime não tem um: o laço de registro falha com "the registry is a Windows thing and this box has none.", e o nome continua o texto vazio.

## Sintaxe

```ahk
A_LoopRegName 
```

## Parâmetros

nothing; it is a variable, not a call

## Valor de retorno

o texto vazio; a árvore nunca escreve esse nome

## Erros

nothing to read; the write is refused.

## Exemplo

```ahk
FileAppend A_LoopRegName, "*"
```

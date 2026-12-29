# `RunAs`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

日本語

*AutoHotkey v1.1.37.02* · command · マシン、プロセス、環境

## 説明

Sets the user to run subsequent programs as.

## 構文

```ahk
RunAs User, Password, Domain
```

## パラメータ

- **User** — The user; omitted resets.
- **Password** — The password.
- **Domain** — The domain.

## 戻り値

Nothing.

## 例

```ahk
RunAs "admin", "pw"
```

## 関連

[`Run`](Run.md), [`RunWait`](RunWait.md)

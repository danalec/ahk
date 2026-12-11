# `Shutdown`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v1.1.37.02* · command · Makine, süreçler ve ortam

## Açıklama

Shuts down / logs off / reboots the machine.

## Sözdizimi

```ahk
Shutdown Code
```

## Parametreler

- **Code** — The shutdown flags (0 logoff, 1 shutdown, 2 reboot, 4 force, 8 power-down...).

## Dönüş değeri

Nothing.

## Örnek

```ahk
Shutdown 2
```

## İlgili

[`ExitApp`](../script/ExitApp.md)

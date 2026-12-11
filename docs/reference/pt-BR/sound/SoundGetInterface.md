# `SoundGetInterface`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v2.0.33* · function · O som

## Descrição

Reads an interface pointer of a sound device (Windows WASAPI).

## Sintaxe

```ahk
P := SoundGetInterface(Device, IID)
```

## Parâmetros

- **Device** — The device.
- **IID** — The interface id.

## Valor de retorno

A pointer; refuses where there is no WASAPI.

## Exemplo

```ahk
p := SoundGetInterface(1, "IAudioEndpointVolume")
```

## Relacionados

[`SoundGetName`](SoundGetName.md), [`ComObject`](../com/ComObject.md)

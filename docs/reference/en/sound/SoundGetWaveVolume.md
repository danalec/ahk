# `SoundGetWaveVolume`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v1.1.37.02* · command · Sound

## Description

Reads the wave volume (v1).

## Syntax

```ahk
V := SoundGetWaveVolume(Device)
```

## Parameters

- **Device** — The device.

## Return value

The volume.

## Example

```ahk
v := SoundGetWaveVolume()
```

## Related

[`SoundSetWaveVolume`](SoundSetWaveVolume.md), [`SoundGetVolume`](SoundGetVolume.md)

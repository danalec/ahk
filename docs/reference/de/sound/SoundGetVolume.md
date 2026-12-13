# `SoundGetVolume`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v2.0.33* · function · Der Klang

## Beschreibung

Reads the volume of a device (0..100).

## Syntax

```ahk
V := SoundGetVolume(Device)
```

## Parameter

- **Device** — The device; omitted default.

## Rückgabewert

The volume.

## Beispiel

```ahk
v := SoundGetVolume()
```

## Verwandt

[`SoundSetVolume`](SoundSetVolume.md), [`SoundGetMute`](SoundGetMute.md)

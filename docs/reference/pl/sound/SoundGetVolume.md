# `SoundGetVolume`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Polski

*AutoHotkey v2.0.33* · function · Dźwięk

## Opis

Reads the volume of a device (0..100).

## Składnia

```ahk
V := SoundGetVolume(Device)
```

## Parametry

- **Device** — The device; omitted default.

## Wartość zwracana

The volume.

## Przykład

```ahk
v := SoundGetVolume()
```

## Powiązane

[`SoundSetVolume`](SoundSetVolume.md), [`SoundGetMute`](SoundGetMute.md)

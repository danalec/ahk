# `SoundGetInterface`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v2.0.33* · function · Ses

## Açıklama

Reads an interface pointer of a sound device (Windows WASAPI).

## Sözdizimi

```ahk
P := SoundGetInterface(Device, IID)
```

## Parametreler

- **Device** — The device.
- **IID** — The interface id.

## Dönüş değeri

A pointer; refuses where there is no WASAPI.

## Örnek

```ahk
p := SoundGetInterface(1, "IAudioEndpointVolume")
```

## İlgili

[`SoundGetName`](SoundGetName.md), [`ComObject`](../com/ComObject.md)

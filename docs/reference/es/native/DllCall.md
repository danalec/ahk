# `DllCall`

| [English](../../en/index.md) | [Español](../../index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Español

*AutoHotkey v1.1.37.02* · function · Llamadas a funciones nativas (DllCall)

## Descripción

Calls a function of a library of the machine; the marshalling is pure and in the language crate, the call is the capability of the desktop, and the box answers it with a trampoline.

## Sintaxis

```ahk
R := DllCall("Dll\Func", Args..., "CDecl ReturnType")
```

## Parámetros

- **Dll\Func** — The library and symbol.
- **Args** — Type/value pairs.
- **ReturnType** — The return type.

## Valor de retorno

the value the function answers

## Errores

"Failed to load DLL.", "Call to nonexistent function.", "Invalid arg type." and "Invalid return type." are the reasons of v2; a library of Windows on a Linux box is called through the raven, and a box without one says "this box has no raven: the libraries of Windows cannot be called."

## Observaciones

On Linux dlopen/dlsym; on Windows LoadLibraryW/GetProcAddress; on a Mac and on a FreeBSD dlopen/dlsym of the libc of the machine.

## Ejemplo

```ahk
pid := DllCall("libc.so.6\getpid", "Int")
```

## Relacionados

[`NumGet`](NumGet.md), [`Buffer`](Buffer.md), [`CallbackCreate`](../input/CallbackCreate.md)

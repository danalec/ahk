# Instalación de ahk en FreeBSD

| [English](../freebsd-install.md) | [Español](freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: Español


> **Páginas relacionadas:** [Guía de la plataforma FreeBSD](../../platforms/freebsd.md) · [Portal de plataformas](../../platforms.md) · [Auditoría de macOS y FreeBSD](../../freebsd-macos-audit.md) · Otros sistemas: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

Guía de instalación para FreeBSD (backend X11 nativo). Hoy FreeBSD se instala
desde el código fuente con Cargo; todavía no se publican archivos precompilados
de la versión para FreeBSD.

- [1: Instalar las dependencias](#1-instalar-las-dependencias)
- [2: Instalar ahk](#2-instalar-ahk)
- [3: Opcional: montar procfs para la memoria de los procesos](#3-opcional-montar-procfs-para-la-memoria-de-los-procesos)
- [4: Comprobar que funciona](#4-comprobar-que-funciona)
- [Actualizar y desinstalar](#actualizar-y-desinstalar)
- [Qué funciona en FreeBSD](#qué-funciona-en-freebsd)

---

## 1: Instalar las dependencias

Instala la cadena de herramientas de Rust y las bibliotecas de X11 que el
backend del escritorio carga dinámicamente en tiempo de ejecución:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

Si tus scripts abren ventanas `Gui` o iconos de la bandeja mediante el ayudante
de GTK, instala también Python y los enlaces de GTK 3:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(Ajusta el prefijo `py311-` si tu rama de paquetes de FreeBSD usa una versión
de Python predeterminada más reciente.)

---

## 2: Instalar ahk

### Desde crates.io

```sh
cargo install ahk-cli
```

Asegúrate de que `~/.cargo/bin` está en tu `PATH`.

### Desde un clon de git

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

El binario se compila en `target/release/ahk`. Cópialo junto al directorio
`helper/` (`crates/ahk-box/helper/`) si tienes previsto usar los ayudantes de
GUI y de bandeja de GTK:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3: Opcional: montar procfs para la memoria de los procesos

Los scripts que leen la memoria de un proceso mediante `/proc/self/mem`
necesitan que `procfs` esté montado:

```sh
sudo mount -t procfs proc /proc
```

Para que persista entre reinicios, añade a `/etc/fstab`:

```text
proc /proc procfs rw 0 0
```

---

## 4: Comprobar que funciona

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

La primera línea imprime el recuento del resumen de la superficie; la segunda
ejecuta un script v2 de una línea e imprime el informe JSON que contiene
`"output":["hello"]`.

---

## Actualizar y desinstalar

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **Instalación manual:** vuelve a compilar y reemplaza `~/.local/opt/ahk/ahk`,
  o ejecuta `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Qué funciona en FreeBSD

FreeBSD usa el backend X11 nativo:

- Entrada de teclado y de puntero por XTEST
- Atajos de teclado `XGrabKey` sobre la ventana raíz
- Enumeración, activación, geometría, estilos y mensajería de ventanas con Xlib
- Enumeración de monitores RandR 1.4/1.5 y captura de pantalla con `XGetImage`
- `dlopen`/`dlsym` nativos (`DllCall`)
- `/proc/self/mem` cuando `procfs` está montado

Consulta [platforms.md](../../platforms.md),
[freebsd-macos-audit.md](../../freebsd-macos-audit.md) y
[capabilities.md](../../capabilities.md) para el desglose completo host por host.

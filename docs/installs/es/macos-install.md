# Instalación de ahk en macOS

| [English](../macos-install.md) | [Español](macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: Español


> **Páginas relacionadas:** [Guía de la plataforma macOS](../../platforms/macos.md) · [Portal de plataformas](../../platforms.md) · [Auditoría de macOS y FreeBSD](../../freebsd-macos-audit.md) · Otros sistemas: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

Guía de instalación paso a paso para macOS (binarios `aarch64` de Apple
Silicon, `x86_64` de Intel y universal2).

- [Qué archivo de la versión elegir](#qué-archivo-de-la-versión-elegir)
- [Opción 1: Homebrew](#opción-1-homebrew)
- [Opción 2: El archivo de la versión](#opción-2-el-archivo-de-la-versión)
- [Permisos para la automatización del escritorio](#permisos-para-la-automatización-del-escritorio)
- [Opcional: ayudante de GUI (PyObjC)](#opcional-ayudante-de-gui-pyobjc)
- [Comprobar que funciona](#comprobar-que-funciona)
- [Actualizar y desinstalar](#actualizar-y-desinstalar)
- [Cuando algo va mal](#cuando-algo-va-mal)

---

## Qué archivo de la versión elegir

Comprueba tu arquitectura en Terminal:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

Descarga el archivo que corresponda (y su suma de comprobación `.sha256`) de la
[última versión](https://github.com/danalec/ahk/releases/latest):

| Tu Mac | Archivo de la versión | macOS mínimo |
|---|---|---|
| Cualquier Mac (Apple Silicon o Intel) | `ahk-v0.9.16-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64`: M1/M2/M3/M4) | `ahk-v0.9.16-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.16-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.16` es la versión con la que se escribió esta página; en las versiones
posteriores, sustitúyela por el número de versión más reciente.

---

## Opción 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

Para actualizar más adelante: `brew upgrade ahk`.
Para desinstalar: `brew uninstall ahk`.

---

## Opción 2: El archivo de la versión

1. **Descarga el archivo y la suma de comprobación** (ejemplo con `universal2`,
   que se ejecuta de forma nativa tanto en Macs con Apple Silicon como en Macs
   con Intel):

   ```sh
   VER=0.9.16
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **Verifica la suma de comprobación**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   La salida debe terminar con `: OK`.

3. **Extrae e instala en tu `PATH`**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Elimina la cuarentena de Gatekeeper.** Los binarios de la versión publicada
   no están firmados con un Apple Developer ID, así que macOS pone en cuarentena
   los archivos descargados hasta que borres el atributo extendido:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **Asegúrate de que `~/.local/bin` está en tu `PATH`** (para `zsh`, el shell
   predeterminado de macOS):

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## Permisos para la automatización del escritorio

Ejecutar scripts puros (archivos, matemáticas, texto, JSON, regex) no necesita
permisos adicionales. Los scripts que envían teclas o clics, registran atajos de
teclado o hotstrings globales, ejecutan `InputHook`, o inspeccionan o mueven
ventanas de otras aplicaciones necesitan concesiones de privacidad de macOS para
la aplicación de terminal que ejecuta `ahk` (Terminal, iTerm2, WezTerm, etc.):

1. **Ajustes del Sistema → Privacidad y seguridad → Accesibilidad**: activa tu
   aplicación de terminal (necesario para `Send`, `Click`, `WinMove`,
   `WinActivate`, `ControlGet*` y la inspección de ventanas con `AXUIElement`).
2. **Ajustes del Sistema → Privacidad y seguridad → Monitorización de entrada**:
   activa tu aplicación de terminal (necesario para los hotstrings con
   `CGEventTap` y el `InputHook` en vivo).
3. **Ajustes del Sistema → Privacidad y seguridad → Grabación de pantalla y
   audio del sistema**: activa tu aplicación de terminal si tu script usa
   `PixelGetColor`, `PixelSearch` o `ImageSearch`.

Reinicia el terminal después de conceder los permisos.

---

## Opcional: ayudante de GUI (PyObjC)

Los scripts que usan la clase `Gui` en macOS usan el ayudante de Cocoa
(`crates/ahk-box/helper/ahk-gui-mac.py`), que funciona con Python 3 y
`pyobjc-framework-Cocoa`. Si compilas desde el código fuente o guardas el
ayudante junto al binario, instala PyObjC en un entorno virtual:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## Comprobar que funciona

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

La primera línea imprime el recuento del resumen de la superficie; la segunda
ejecuta un script v2 de una línea e imprime el informe JSON que contiene
`"output":["hello"]`.

---

## Actualizar y desinstalar

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **Archivo de la versión:** descarga y descomprime el archivo más reciente en
  `~/.local/opt/ahk`, y vuelve a ejecutar `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`.
  Para desinstalar: `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Cuando algo va mal

- **“ahk” no se puede abrir porque no se puede verificar el desarrollador.**
  Ejecuta `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`.
- **Los atajos, los hotstrings, `Send` o `WinList` fallan o no ven ninguna
  ventana.** Concede **Accesibilidad** y **Monitorización de entrada** a tu
  terminal en Ajustes del Sistema, y después reinicia el terminal.
- **El siempre visible, la transparencia (`WinSetTransparent`) y la región
  de la ventana (`WinSetRegion`) se rechazan.** La Accesibilidad de macOS
  (`AXUIElement`) no expone esos atributos para ventanas de otras aplicaciones;
  consulta [platforms.md](../../platforms.md) y
  [freebsd-macos-audit.md](../../freebsd-macos-audit.md).

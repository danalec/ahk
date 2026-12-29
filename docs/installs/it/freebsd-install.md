# Installare ahk su FreeBSD

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: Italiano


> **Pagine correlate:** [Guida della piattaforma FreeBSD](../../platforms/freebsd.md) · [Portale delle piattaforme](../../platforms.md) · [Audit di macOS e FreeBSD](../../freebsd-macos-audit.md) · Altri sistemi operativi: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

Guida all'installazione per FreeBSD (backend X11 nativo). Al momento FreeBSD
si installa dai sorgenti tramite Cargo; gli archivi delle release precompilate
non sono ancora pubblicati per FreeBSD.

- [1. Installare le dipendenze](#1-installare-le-dipendenze)
- [2. Installare ahk](#2-installare-ahk)
- [3. Facoltativo: montare procfs per la memoria dei processi](#3-facoltativo-montare-procfs-per-la-memoria-dei-processi)
- [4. Verificare che funzioni](#4-verificare-che-funzioni)
- [Aggiornare e rimuovere](#aggiornare-e-rimuovere)
- [Che cosa funziona su FreeBSD](#che-cosa-funziona-su-freebsd)

---

## 1. Installare le dipendenze

Installare la toolchain di Rust e le librerie di runtime di X11 che il backend
del desktop carica dinamicamente a runtime:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

Se i tuoi script aprono finestre `Gui` o icone nella tray tramite l'helper
GTK, installare anche Python e i binding di GTK 3:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(Adattare il prefisso `py311-` se il ramo dei pacchetti di FreeBSD usa una
versione di Python predefinita più recente.)

---

## 2. Installare ahk

### Da crates.io

```sh
cargo install ahk-cli
```

Assicurarsi che `~/.cargo/bin` sia nel `PATH`.

### Da un checkout git

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

Il binario viene compilato in `target/release/ahk`. Copiarlo accanto alla
cartella `helper/` (`crates/ahk-box/helper/`) se si intende usare gli helper
GTK per GUI e tray:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3. Facoltativo: montare procfs per la memoria dei processi

Gli script che leggono la memoria dei processi tramite `/proc/self/mem`
richiedono che `procfs` sia montato:

```sh
sudo mount -t procfs proc /proc
```

Per mantenerlo tra un riavvio e l'altro, aggiungere a `/etc/fstab`:

```text
proc /proc procfs rw 0 0
```

---

## 4. Verificare che funzioni

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

La prima riga stampa il conteggio del riepilogo della superficie; la seconda
esegue uno script v2 di una riga e stampa il report JSON che contiene
`"output":["hello"]`.

---

## Aggiornare e rimuovere

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **Installazione manuale:** ricompilare e sostituire `~/.local/opt/ahk/ahk`,
  oppure eseguire `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Che cosa funziona su FreeBSD

FreeBSD usa il backend X11 nativo:

- input da tastiera e da puntatore via XTEST
- hotkey con `XGrabKey` sulla finestra radice
- elenco, attivazione, geometria, stili e messaggistica delle finestre con Xlib
- enumerazione dei monitor con RandR 1.4/1.5 e cattura dello schermo con `XGetImage`
- `dlopen`/`dlsym` nativi (`DllCall`)
- `/proc/self/mem` quando `procfs` è montato

Vedere [platforms.md](../../platforms.md), [freebsd-macos-audit.md](../../freebsd-macos-audit.md)
e [capabilities.md](../../capabilities.md) per la ripartizione completa host per host.

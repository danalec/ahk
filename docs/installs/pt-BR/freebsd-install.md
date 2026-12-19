# Instalando o ahk no FreeBSD

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: Português (Brasil)


> **Páginas relacionadas:** [Guia da plataforma FreeBSD](../../platforms/freebsd.md) · [Portal das plataformas](../../platforms.md) · [Auditoria de macOS e FreeBSD](../../freebsd-macos-audit.md) · Outros sistemas: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

Guia de instalação para o FreeBSD (backend X11 nativo). No momento, o FreeBSD
instala a partir do código-fonte via Cargo; os arquivos pré-compilados da
versão ainda não são publicados para o FreeBSD.

- [1: Instalar as dependências](#1-instalar-as-dependências)
- [2: Instalar o ahk](#2-instalar-o-ahk)
- [3: Opcional: montar o procfs para a memória do processo](#3-opcional-montar-o-procfs-para-a-memória-do-processo)
- [4: Verificar se funciona](#4-verificar-se-funciona)
- [Atualizar e remover](#atualizar-e-remover)
- [O que funciona no FreeBSD](#o-que-funciona-no-freebsd)

---

## 1: Instalar as dependências

Instale a toolchain do Rust e as bibliotecas de runtime do X11 que o backend
do desktop carrega dinamicamente em tempo de execução:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

Se os seus scripts abrem janelas `Gui` ou ícones da bandeja pelo helper do
GTK, instale também o Python e as ligações do GTK 3:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(Ajuste o prefixo `py311-` se o ramo de pacotes do seu FreeBSD usa uma versão
padrão do Python mais nova.)

---

## 2: Instalar o ahk

### Do crates.io

```sh
cargo install ahk-cli
```

Garanta que `~/.cargo/bin` está no seu `PATH`.

### De um clone do git

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

O binário é gerado em `target/release/ahk`. Copie-o junto ao diretório
`helper/` (`crates/ahk-box/helper/`) se você pretende usar os helpers de
GUI/bandeja do GTK:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3: Opcional: montar o procfs para a memória do processo

Scripts que leem a memória do processo via `/proc/self/mem` exigem que o
`procfs` esteja montado:

```sh
sudo mount -t procfs proc /proc
```

Para persistir entre reinicializações, adicione a `/etc/fstab`:

```text
proc /proc procfs rw 0 0
```

---

## 4: Verificar se funciona

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

A primeira linha imprime a contagem do resumo da superfície; a segunda
executa um script v2 de uma linha e imprime o relatório JSON que contém
`"output":["hello"]`.

---

## Atualizar e remover

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **Instalação manual:** recompile e substitua `~/.local/opt/ahk/ahk`, ou
  execute `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## O que funciona no FreeBSD

O FreeBSD usa o backend X11 nativo:

- Entrada de teclado e de ponteiro via XTEST
- Hotkeys de janela raiz com `XGrabKey`
- Listagem, ativação, geometria, estilos e mensagens de janelas via Xlib
- Enumeração de monitores RandR 1.4/1.5 e captura de tela com `XGetImage`
- `dlopen`/`dlsym` nativos (`DllCall`)
- `/proc/self/mem` quando o `procfs` está montado

Veja [platforms.md](../../platforms.md), [freebsd-macos-audit.md](../../freebsd-macos-audit.md)
e [capabilities.md](../../capabilities.md) para o detalhamento completo host a host.

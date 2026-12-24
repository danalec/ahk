# Instalando o ahk no macOS

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: Português (Brasil)


> **Páginas relacionadas:** [Guia da plataforma macOS](../../platforms/macos.md) · [Portal das plataformas](../../platforms.md) · [Auditoria de macOS e FreeBSD](../../freebsd-macos-audit.md) · Outros sistemas: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

Guia de instalação passo a passo para macOS (binários `aarch64` para Apple
Silicon, `x86_64` para Intel e universal2).

- [Qual arquivo da versão escolher](#qual-arquivo-da-versão-escolher)
- [Opção 1: Homebrew](#opção-1-homebrew)
- [Opção 2: Arquivo da versão](#opção-2-arquivo-da-versão)
- [Permissões para automação do desktop](#permissões-para-automação-do-desktop)
- [Opcional: helper de GUI (PyObjC)](#opcional-helper-de-gui-pyobjc)
- [Verificar se funciona](#verificar-se-funciona)
- [Atualizar e remover](#atualizar-e-remover)
- [Quando algo dá errado](#quando-algo-dá-errado)

---

## Qual arquivo da versão escolher

Verifique a sua arquitetura no Terminal:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

Baixe o arquivo correspondente (e o checksum `.sha256` dele) do
[último release](https://github.com/danalec/ahk/releases/latest):

| Seu Mac | Arquivo da versão | macOS mínimo |
|---|---|---|
| Qualquer Mac (Apple Silicon ou Intel) | `ahk-v0.9.17-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64`: M1/M2/M3/M4) | `ahk-v0.9.17-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.17-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.17` é a versão em relação à qual esta página foi escrita; substitua-a
pelo número da versão mais nova nas versões posteriores.

---

## Opção 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

Para atualizar depois: `brew upgrade ahk`.
Para desinstalar: `brew uninstall ahk`.

---

## Opção 2: Arquivo da versão

1. **Baixe o arquivo e o checksum** (exemplo usando `universal2`, que roda
   nativamente tanto em Macs Apple Silicon quanto Intel):

   ```sh
   VER=0.9.17
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **Verifique o checksum**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   A saída deve terminar com `: OK`.

3. **Extraia e instale no seu `PATH`**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Remova a quarentena do Gatekeeper.** Os binários das versões não são
   assinados com um Apple Developer ID, então o macOS coloca em quarentena os
   arquivos baixados até que você limpe o atributo estendido:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **Garanta que `~/.local/bin` está no seu `PATH`** (para o `zsh`, o shell
   padrão do macOS):

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## Permissões para automação do desktop

Executar scripts puros (arquivos, matemática, texto, JSON, regex) não precisa
de permissões extras. Scripts que enviam teclas/cliques, registram hotkeys ou
hotstrings globais, executam `InputHook`, ou inspecionam/movem janelas de
outras aplicações exigem concessões de privacidade do macOS para o aplicativo
de terminal que executa o `ahk` (Terminal, iTerm2, WezTerm etc.):

1. **Ajustes do Sistema → Privacidade e Segurança → Acessibilidade**: habilite
   o seu aplicativo de terminal (necessário para `Send`, `Click`, `WinMove`,
   `WinActivate`, `ControlGet*` e a inspeção de janelas via `AXUIElement`).
2. **Ajustes do Sistema → Privacidade e Segurança → Monitoramento de Entrada**:
   habilite o seu aplicativo de terminal (necessário para hotstrings via
   `CGEventTap` e `InputHook` ao vivo).
3. **Ajustes do Sistema → Privacidade e Segurança → Gravação de Tela e Áudio
   do Sistema**: habilite o seu aplicativo de terminal se o seu script usa
   `PixelGetColor`, `PixelSearch` ou `ImageSearch`.

Reinicie o terminal depois de conceder as permissões.

---

## Opcional: helper de GUI (PyObjC)

Scripts que usam a classe `Gui` no macOS usam o helper do Cocoa
(`crates/ahk-box/helper/ahk-gui-mac.py`), movido por Python 3 e
`pyobjc-framework-Cocoa`. Se você compila a partir do código-fonte ou mantém o
helper ao lado do binário, instale o PyObjC em um ambiente virtual:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## Verificar se funciona

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

A primeira linha imprime a contagem do resumo da superfície; a segunda executa
um script v2 de uma linha e imprime o relatório JSON que contém
`"output":["hello"]`.

---

## Atualizar e remover

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **Arquivo da versão:** baixe e descompacte o arquivo mais novo em
  `~/.local/opt/ahk`, depois execute de novo `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`.
  Para remover: `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Quando algo dá errado

- **"ahk" não pode ser aberto porque o desenvolvedor não pode ser verificado.**
  Execute `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`.
- **Hotkeys, hotstrings, `Send` ou `WinList` falham ou não veem janelas.**
  Conceda **Acessibilidade** e **Monitoramento de Entrada** ao seu terminal nos
  Ajustes do Sistema, depois reinicie o terminal.
- **Sempre no topo, transparência (`WinSetTransparent`) ou região da janela
  (`WinSetRegion`) são recusados.** A Acessibilidade do macOS (`AXUIElement`)
  não expõe esses atributos para janelas de outras aplicações; veja
  [platforms.md](../../platforms.md) e [freebsd-macos-audit.md](../../freebsd-macos-audit.md).

# Installare ahk su macOS

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: Italiano


> **Pagine correlate:** [Guida della piattaforma macOS](../../platforms/macos.md) · [Portale delle piattaforme](../../platforms.md) · [Audit di macOS e FreeBSD](../../freebsd-macos-audit.md) · Altri sistemi operativi: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

Guida passo per passo all'installazione su macOS (Apple Silicon `aarch64`,
Intel `x86_64` e binari universal2).

- [Quale file della release scegliere](#quale-file-della-release-scegliere)
- [Opzione 1: Homebrew](#opzione-1-homebrew)
- [Opzione 2: Archivio della release](#opzione-2-archivio-della-release)
- [Permessi per l'automazione del desktop](#permessi-per-lautomazione-del-desktop)
- [Facoltativo: helper della GUI (PyObjC)](#facoltativo-helper-della-gui-pyobjc)
- [Verificare che funzioni](#verificare-che-funzioni)
- [Aggiornare e rimuovere](#aggiornare-e-rimuovere)
- [Quando qualcosa va storto](#quando-qualcosa-va-storto)

---

## Quale file della release scegliere

Controllare l'architettura nel Terminale:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

Scaricare l'archivio corrispondente (e il suo checksum `.sha256`) dalla
[release più recente](https://github.com/danalec/ahk/releases/latest):

| Il tuo Mac | Archivio della release | macOS minimo |
|---|---|---|
| Qualsiasi Mac (Apple Silicon o Intel) | `ahk-v0.9.13-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64`: M1/M2/M3/M4) | `ahk-v0.9.13-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.13-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.13` è la versione della release contro cui questa pagina è stata scritta;
sostituirla con il numero di versione più recente nelle release successive.

---

## Opzione 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

Per aggiornare in seguito: `brew upgrade ahk`.
Per disinstallare: `brew uninstall ahk`.

---

## Opzione 2: Archivio della release

1. **Scaricare l'archivio e il checksum** (esempio con `universal2`, che gira
   nativamente sia sui Mac Apple Silicon sia su quelli Intel):

   ```sh
   VER=0.9.13
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **Verificare il checksum**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   L'output deve terminare con `: OK`.

3. **Estrarre e installare nel `PATH`**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Rimuovere la quarantena di Gatekeeper.** I binari della release non sono
   firmati con un Apple Developer ID, quindi macOS mette in quarantena i file
   scaricati finché non si cancella l'attributo esteso:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **Assicurarsi che `~/.local/bin` sia nel `PATH`** (per `zsh`, la shell
   predefinita di macOS):

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## Permessi per l'automazione del desktop

Eseguire script puri (file, matematica, testo, JSON, regex) non richiede
permessi aggiuntivi. Gli script che inviano tasti/clic, registrano hotkey o
hotstring globali, eseguono `InputHook` o ispezionano/spostano finestre di
altre applicazioni richiedono le concessioni di privacy di macOS per l'app del
terminale che esegue `ahk` (Terminal, iTerm2, WezTerm, ecc.):

1. **Impostazioni di Sistema → Privacy e Sicurezza → Accessibilità**: abilitare
   l'app del terminale (necessario per `Send`, `Click`, `WinMove`, `WinActivate`,
   `ControlGet*` e l'ispezione delle finestre con `AXUIElement`).
2. **Impostazioni di Sistema → Privacy e Sicurezza → Monitoraggio input**:
   abilitare l'app del terminale (necessario per le hotstring con `CGEventTap`
   e per `InputHook` dal vivo).
3. **Impostazioni di Sistema → Privacy e Sicurezza → Registrazione schermo e
   audio di sistema**: abilitare l'app del terminale se lo script usa
   `PixelGetColor`, `PixelSearch` o `ImageSearch`.

Riavviare il terminale dopo aver concesso i permessi.

---

## Facoltativo: helper della GUI (PyObjC)

Gli script che usano la classe `Gui` su macOS usano l'helper Cocoa
(`crates/ahk-box/helper/ahk-gui-mac.py`), basato su Python 3 e
`pyobjc-framework-Cocoa`. Se si compila dai sorgenti o si tiene l'helper accanto
al binario, installare PyObjC in un ambiente virtuale:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## Verificare che funzioni

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

La prima riga stampa il conteggio del riepilogo della superficie; la seconda
esegue uno script v2 di una riga e stampa il report JSON che contiene
`"output":["hello"]`.

---

## Aggiornare e rimuovere

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **Archivio della release:** scaricare e scompattare l'archivio più recente in
  `~/.local/opt/ahk`, poi rieseguire `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`.
  Per rimuovere: `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Quando qualcosa va storto

- **"ahk" cannot be opened because the developer cannot be verified.** Eseguire
  `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`.
- **Hotkey, hotstring, `Send` o `WinList` falliscono o non vedono finestre.**
  Concedere **Accessibilità** e **Monitoraggio input** al terminale nelle
  Impostazioni di Sistema, poi riavviare il terminale.
- **Sempre in primo piano, trasparenza (`WinSetTransparent`) o regione della
  finestra (`WinSetRegion`) vengono rifiutati.** L'Accessibility di macOS
  (`AXUIElement`) non espone quegli attributi per le finestre di altre
  applicazioni; vedere [platforms.md](../../platforms.md) e
  [freebsd-macos-audit.md](../../freebsd-macos-audit.md).

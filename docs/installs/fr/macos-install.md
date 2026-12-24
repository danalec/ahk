# Installer ahk sur macOS

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: Français


> **Pages liées :** [guide de la plateforme macOS](../../platforms/macos.md) · [portail des plateformes](../../platforms.md) · [audit macOS et FreeBSD](../../freebsd-macos-audit.md) · Autres systèmes : [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

Guide d'installation pas à pas pour macOS (Apple Silicon `aarch64`, Intel
`x86_64` et binaires universal2).

- [Quel fichier de version choisir](#quel-fichier-de-version-choisir)
- [Option 1 : Homebrew](#option-1--homebrew)
- [Option 2 : archive de version](#option-2--archive-de-version)
- [Permissions pour automatiser le bureau](#permissions-pour-automatiser-le-bureau)
- [Facultatif : assistant GUI (PyObjC)](#facultatif--assistant-gui-pyobjc)
- [Vérifier que ça marche](#vérifier-que-ça-marche)
- [Mettre à jour et désinstaller](#mettre-à-jour-et-désinstaller)
- [Quand quelque chose ne va pas](#quand-quelque-chose-ne-va-pas)

---

## Quel fichier de version choisir

Vérifiez votre architecture dans Terminal :

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

Téléchargez l'archive correspondante (et sa somme de contrôle `.sha256`) depuis
la [dernière version](https://github.com/danalec/ahk/releases/latest) :

| Votre Mac | Archive de version | macOS minimum |
|---|---|---|
| Tout Mac (Apple Silicon ou Intel) | `ahk-v0.9.17-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64` : M1/M2/M3/M4) | `ahk-v0.9.17-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.17-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.17` est la version de la publication sur laquelle cette page a été
écrite ; remplacez-la par le numéro de version plus récent des publications
ultérieures.

---

## Option 1 : Homebrew

```sh
brew install danalec/ahk/ahk
```

Pour mettre à jour plus tard : `brew upgrade ahk`.
Pour désinstaller : `brew uninstall ahk`.

---

## Option 2 : archive de version

1. **Téléchargez l'archive et la somme de contrôle** (exemple avec
   `universal2`, qui s'exécute nativement sur les Mac Apple Silicon et Intel) :

   ```sh
   VER=0.9.17
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **Vérifiez la somme de contrôle** :

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   La sortie doit se terminer par `: OK`.

3. **Extrayez et installez dans votre `PATH`** :

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Retirez la quarantaine de Gatekeeper.** Les binaires de publication ne
   sont pas signés avec un identifiant Apple Developer, donc macOS met en
   quarantaine les fichiers téléchargés jusqu'à ce que vous effaciez
   l'attribut étendu :

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **Assurez-vous que `~/.local/bin` est dans votre `PATH`** (pour `zsh`, le
   shell par défaut de macOS) :

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## Permissions pour automatiser le bureau

Les scripts purs (fichiers, maths, texte, JSON, regex) n'exigent aucune
permission supplémentaire. Les scripts qui envoient des touches ou des clics,
enregistrent des raccourcis clavier ou des hotstrings globaux, exécutent
`InputHook`, ou inspectent ou déplacent les fenêtres d'autres applications
exigent des autorisations de confidentialité macOS pour l'application de
terminal qui exécute `ahk` (Terminal, iTerm2, WezTerm, etc.) :

1. **Réglages Système → Confidentialité et sécurité → Accessibilité** :
   activez votre application de terminal (nécessaire pour `Send`, `Click`,
   `WinMove`, `WinActivate`, `ControlGet*` et l'inspection de fenêtres par
   `AXUIElement`).
2. **Réglages Système → Confidentialité et sécurité → Surveillance de
   l'entrée** : activez votre application de terminal (nécessaire pour les
   hotstrings par `CGEventTap` et pour `InputHook` en direct).
3. **Réglages Système → Confidentialité et sécurité → Enregistrement de
   l'écran et de l'audio du système** : activez votre application de terminal
   si votre script utilise `PixelGetColor`, `PixelSearch` ou `ImageSearch`.

Redémarrez le terminal après avoir accordé les permissions.

---

## Facultatif : assistant GUI (PyObjC)

Les scripts qui utilisent la classe `Gui` sur macOS passent par l'assistant
Cocoa (`crates/ahk-box/helper/ahk-gui-mac.py`), propulsé par Python 3 et
`pyobjc-framework-Cocoa`. Si vous construisez depuis les sources ou gardez
l'assistant à côté du binaire, installez PyObjC dans un environnement
virtuel :

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## Vérifier que ça marche

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

La première ligne affiche le compte du résumé de la surface ; la seconde
exécute un script v2 d'une ligne et affiche le rapport JSON contenant
`"output":["hello"]`.

---

## Mettre à jour et désinstaller

- **Homebrew :** `brew upgrade ahk` / `brew uninstall ahk`
- **Archive de version :** téléchargez et décompressez l'archive plus récente
  dans `~/.local/opt/ahk`, puis relancez `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`.
  Pour retirer : `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Quand quelque chose ne va pas

- **« ahk » ne peut pas être ouvert car le développeur n'est pas vérifié.**
  Exécutez `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`.
- **Les raccourcis clavier, les hotstrings, `Send` ou `WinList` échouent ou ne
  voient aucune fenêtre.** Accordez **Accessibilité** et **Surveillance de
  l'entrée** à votre terminal dans Réglages Système, puis redémarrez le
  terminal.
- **Le toujours-au-dessus, la transparence (`WinSetTransparent`) ou la région
  de fenêtre (`WinSetRegion`) sont refusés.** L'Accessibilité de macOS
  (`AXUIElement`) n'expose pas ces attributs pour les fenêtres d'autres
  applications ; voir [platforms.md](../../platforms.md) et
  [freebsd-macos-audit.md](../../freebsd-macos-audit.md).

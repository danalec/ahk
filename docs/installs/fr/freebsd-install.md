# Installer ahk sur FreeBSD

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: Français


> **Pages liées :** [guide de la plateforme FreeBSD](../../platforms/freebsd.md) · [portail des plateformes](../../platforms.md) · [audit macOS et FreeBSD](../../freebsd-macos-audit.md) · Autres systèmes : [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

Guide d'installation pour FreeBSD (backend X11 natif). FreeBSD s'installe
aujourd'hui depuis les sources avec Cargo ; aucune archive de version
précompilée n'est encore publiée pour FreeBSD.

- [Étape 1 : installer les dépendances](#étape-1--installer-les-dépendances)
- [Étape 2 : installer ahk](#étape-2--installer-ahk)
- [Étape 3 : monter procfs pour la mémoire des processus (facultatif)](#étape-3--monter-procfs-pour-la-mémoire-des-processus-facultatif)
- [Étape 4 : vérifier que ça marche](#étape-4--vérifier-que-ça-marche)
- [Mettre à jour et désinstaller](#mettre-à-jour-et-désinstaller)
- [Ce qui marche sur FreeBSD](#ce-qui-marche-sur-freebsd)

---

## Étape 1 : installer les dépendances

Installez la chaîne d'outils Rust et les bibliothèques d'exécution X11 que le
backend du bureau charge dynamiquement à l'exécution :

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

Si vos scripts ouvrent des fenêtres `Gui` ou des icônes de zone de
notification via l'assistant GTK, installez aussi Python et les bindings
GTK 3 :

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(Ajustez le préfixe `py311-` si la branche de paquets de votre FreeBSD utilise
une version de Python par défaut plus récente.)

---

## Étape 2 : installer ahk

### Depuis crates.io

```sh
cargo install ahk-cli
```

Assurez-vous que `~/.cargo/bin` est dans votre `PATH`.

### Depuis un checkout git

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

Le binaire est construit dans `target/release/ahk`. Copiez-le à côté du
répertoire `helper/` (`crates/ahk-box/helper/`) si vous comptez utiliser les
assistants GTK de GUI et de zone de notification :

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## Étape 3 : monter procfs pour la mémoire des processus (facultatif)

Les scripts qui lisent la mémoire d'un processus via `/proc/self/mem`
exigent que `procfs` soit monté :

```sh
sudo mount -t procfs proc /proc
```

Pour que ce soit persistant après les redémarrages, ajoutez à `/etc/fstab` :

```text
proc /proc procfs rw 0 0
```

---

## Étape 4 : vérifier que ça marche

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

La première ligne affiche le compte du résumé de la surface ; la seconde
exécute un script v2 d'une ligne et affiche le rapport JSON contenant
`"output":["hello"]`.

---

## Mettre à jour et désinstaller

- **Cargo :** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **Installation manuelle :** reconstruisez et remplacez `~/.local/opt/ahk/ahk`,
  ou exécutez `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Ce qui marche sur FreeBSD

FreeBSD utilise le backend X11 natif :

- saisie clavier et pointeur par XTEST
- raccourcis clavier sur la fenêtre racine par `XGrabKey`
- liste, activation, géométrie, styles et messagerie des fenêtres via Xlib
- énumération des moniteurs RandR 1.4/1.5 et capture d'écran `XGetImage`
- `dlopen`/`dlsym` natifs (`DllCall`)
- `/proc/self/mem` quand `procfs` est monté

Voir [platforms.md](../../platforms.md), [freebsd-macos-audit.md](../../freebsd-macos-audit.md)
et [capabilities.md](../../capabilities.md) pour la répartition complète, hôte
par hôte.

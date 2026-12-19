# Installer ahk sur Linux

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](../ko/linux-install.md) |

Language: Français


> **Pages liées :** [guide de la plateforme Linux](../../platforms/linux.md) · [portail des plateformes](../../platforms.md) · [backend du bureau](../../design/fr/desktop-backend.md) · Autres systèmes : [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Guide d'installation pas à pas de la commande `ahk` sous Linux, organisé par
famille de distributions. Rien ici ne demande plus qu'un terminal.

Chaque commande de cette page a été exécutée sur un système propre de chaque
distribution qu'elle nomme, contre les paquets de la version 0.9.13. La liste
est à la fin : [où cela a été mesuré](#où-cela-a-été-mesuré).

- [Ce que vous obtenez](#ce-que-vous-obtenez)
- [Étape 0 : savoir ce qui tourne](#étape-0--savoir-ce-qui-tourne)
- [Debian et Ubuntu : le paquet deb](#debian-et-ubuntu--le-paquet-deb)
- [Linux Mint, étape par étape : le paquet deb](#linux-mint-étape-par-étape--le-paquet-deb)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream : le paquet rpm](#fedora-red-hat-rocky-linux-almalinux-centos-stream--le-paquet-rpm)
- [openSUSE Leap et Tumbleweed : le paquet rpm](#opensuse-leap-et-tumbleweed--le-paquet-rpm)
- [Arch Linux, Manjaro et EndeavourOS : le dépôt AUR](#arch-linux-manjaro-et-endeavouros--le-dépôt-aur)
- [Toute autre distribution : archive portable](#toute-autre-distribution--archive-portable)
- [Vérifier que ça marche](#vérifier-que-ça-marche)
- [Mettre à jour et désinstaller](#mettre-à-jour-et-désinstaller)
- [Quand quelque chose ne va pas](#quand-quelque-chose-ne-va-pas)
- [Où cela a été mesuré](#où-cela-a-été-mesuré)

---

## Ce que vous obtenez

`ahk` est une seule commande. Elle exécute un script d'AutoHotkey, le langage
du programme du même nom pour Windows, sous Linux : un script peut taper,
cliquer, lire l'écran, surveiller le clavier pour un raccourci, et ouvrir ses
propres fenêtres. [language-guide.md](../../language-guide.md) est le langage,
et [runner-and-report.md](../../runner-and-report.md) est la commande.

Le paquet de votre distribution met quatre choses sur le disque :

| Quoi | Où, avec le .deb | Où, avec le .rpm |
|---|---|---|
| la commande `ahk` | `/usr/bin/ahk`, un lien vers le binaire | la même chose |
| le binaire, et les deux programmes qui dessinent les fenêtres et la zone de notification d'un script | `/usr/lib/ahk/ahk` et `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` et `/usr/libexec/ahk/helper/` |
| l'entrée du menu des applications, et l'icône | `/usr/share/applications/ahk.desktop` et `/usr/share/icons/hicolor/` | la même chose |
| le README et la licence | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` et `/usr/share/licenses/ahk/` |

Le paquet demande aussi au gestionnaire de paquets d'installer les
bibliothèques dont un script a besoin quand il touche au bureau -- Python et
GTK, qui dessinent les fenêtres, et les bibliothèques de X11, pour le clavier
et le pointeur -- pour qu'un script qui ouvre une fenêtre fonctionne juste
après l'installation.

## Étape 0 : savoir ce qui tourne

Ouvrez un terminal et tapez ces deux lignes :

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

Deux réponses décident quel fichier télécharger. La première est le nom de la
distribution (`PRETTY_NAME`, dans la réponse de la première ligne). La seconde
est le processeur : une machine qui répond `x86_64` prend les fichiers avec
`x86_64` dans leur nom, et une qui répond `aarch64` -- les processeurs d'ARM,
sur les petites cartes et sur quelques portables -- prend les fichiers avec
`aarch64`.

Ouvrez ensuite la page des versions :

https://github.com/danalec/ahk/releases/latest

et dépliez **Assets**. Voici le fichier que votre distribution veut :

| Votre distribution | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.13-x86_64-linux-gnu.deb` | `ahk-v0.9.13-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.13-x86_64-linux-gnu.rpm` | `ahk-v0.9.13-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | aucun : voir [la section Arch](#arch-linux-manjaro-et-endeavouros--le-dépôt-aur) | aucun : voir [la section Arch](#arch-linux-manjaro-et-endeavouros--le-dépôt-aur) |
| toute autre distribution | `ahk-v0.9.13-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.13-aarch64-linux-gnu.tar.gz` |

À côté de chaque fichier il y en a un second dont le nom finit en `.sha256` :
la somme de contrôle du premier, qui est la façon de vérifier qu'un
téléchargement est complet.

`0.9.13` est la version de la publication sur laquelle cette page a été écrite.
Sur une publication plus récente, les noms portent le numéro plus récent, et
les commandes ci-dessous sont les mêmes avec lui.

## Debian et Ubuntu : le paquet deb

C'est le paquet de chaque Debian et de chaque Ubuntu encore pris en charge.
Linux Mint a une section à lui juste après celle-ci.

1. **Téléchargez le paquet et sa somme de contrôle**, depuis la page de la
   version, ou depuis le terminal :

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` signifie que la machine n'a pas de `wget` :
   `sudo apt install wget` l'apporte. `curl -LO`, suivi de la même adresse,
   fait la même chose sur une machine qui a un `curl`.

2. **Vérifiez le téléchargement.** Dans le dossier des deux fichiers :

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   La réponse doit être `ahk-v0.9.13-x86_64-linux-gnu.deb: OK`. Toute autre
   réponse signifie que le fichier n'est pas celui qui a été publié :
   téléchargez-le à nouveau.

3. **Installez-le :**

   ```sh
   sudo apt install ./ahk-v0.9.13-x86_64-linux-gnu.deb
   ```

   `sudo` demande votre mot de passe. Le `./` devant le nom est ce qui dit à
   apt que le fichier est sur votre disque et non dans un dépôt ; sans lui,
   apt dit qu'il ne trouve pas le paquet. apt montre ensuite ce qu'il
   s'apprête à installer -- le paquet, et les bibliothèques qu'il recommande
   -- et demande s'il faut continuer : appuyez sur Entrée.

4. **Vérifiez-le**, comme dans [vérifier que ça marche](#vérifier-que-ça-marche).

## Linux Mint, étape par étape : le paquet deb

Un Linux Mint est un Ubuntu en dessous -- Linux Mint 22 est fait d'Ubuntu
24.04, et Linux Mint 21 d'Ubuntu 22.04 -- et Linux Mint Debian Edition est un
Debian : tous prennent le même `.deb`. Le paquet est celui de la section
ci-dessus ; ce qui change est le chemin, parce que sur un Mint la moitié se
fait en cliquant.

Linux Mint est publié pour le processeur `x86_64`, donc sur un Mint le fichier
est celui qui a `x86_64` dans son nom.

1. **Téléchargez dans le navigateur.** Ouvrez Firefox (la première icône du
   panneau, en bas de l'écran) et allez à :

   https://github.com/danalec/ahk/releases/latest

   Dépliez **Assets**, et cliquez sur ces deux noms, l'un après l'autre :

   ```
   ahk-v0.9.13-x86_64-linux-gnu.deb
   ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   Chaque clic enregistre un fichier. Les deux vont dans votre dossier de
   téléchargements, qui est `/home/<your name>/Downloads` sauf si vous l'avez
   changé dans le navigateur.

2. **Ouvrez un terminal.** Appuyez sur `Ctrl+Alt+T`, ou ouvrez le menu, allez
   dans **Accessoires**, et cliquez sur **Terminal**.

3. **Allez dans le dossier des téléchargements** :

   ```sh
   cd ~/Downloads
   ```

   `~` est votre dossier d'utilisateur, `/home/<your name>`, donc c'est la
   même chose que `cd /home/<your name>/Downloads`.

4. **Vérifiez que les deux fichiers sont là, et que le téléchargement est
   complet** :

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   La première ligne liste les deux fichiers. La seconde doit répondre
   `ahk-v0.9.13-x86_64-linux-gnu.deb: OK` ; toute autre réponse signifie que
   le téléchargement n'a pas abouti, et cliquer à nouveau sur le fichier dans
   la page le corrige.

5. **Installez le paquet** :

   ```sh
   sudo apt install ./ahk-v0.9.13-x86_64-linux-gnu.deb
   ```

   Le mot de passe que `sudo` demande est celui avec lequel vous vous
   connectez, et rien ne s'affiche à l'écran pendant que vous le tapez :
   c'est normal, tapez-le et appuyez sur Entrée. apt liste ensuite ce qu'il
   s'apprête à installer -- le paquet, et les bibliothèques qu'il recommande
   -- et finit par `Do you want to continue? [Y/n]` : appuyez sur Entrée.

6. **Essayez-le, dans le même terminal** :

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   Le premier affiche une ligne qui compte les noms que le runner porte. Le
   second exécute un script d'une ligne, et affiche un rapport en JSON dans
   lequel `"output":["hello"]` est le texte du `MsgBox`.

7. **Exécutez un script à vous.** Ouvrez votre éditeur de texte, écrivez
   cette ligne, et enregistrez-la comme `hello.ahk` dans votre dossier de
   documents (`/home/<your name>/Documents`) :

   ```
   MsgBox "hello from a file"
   ```

   Puis exécutez-le :

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   Le rapport à l'écran dit `"output":["hello from a file"]`.

8. **Le menu.** Le menu des applications a maintenant une entrée `ahk`
   (cherchez `ahk` dans le menu). Elle ouvre un terminal dans lequel la
   commande attend un script tapé, ce qui n'est pas ce que vous voulez :
   fermez-le, et exécutez vos scripts depuis le terminal comme à l'étape
   ci-dessus.

Pour mettre à jour, refaites les étapes 1 et 5 avec le fichier de la version
plus récente.
Pour désinstaller : `sudo apt remove ahk`.

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream : le paquet rpm

C'est le paquet de Fedora, de Red Hat Enterprise Linux 9 et 10, de Rocky Linux
et AlmaLinux, et de CentOS Stream.

1. **Téléchargez le paquet et sa somme de contrôle** :

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

2. **Vérifiez le téléchargement** :

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

   La réponse doit être `ahk-v0.9.13-x86_64-linux-gnu.rpm: OK`.

3. **Installez-le** :

   ```sh
   sudo dnf install ./ahk-v0.9.13-x86_64-linux-gnu.rpm
   ```

   `sudo` demande votre mot de passe, et `dnf` demande s'il faut continuer :
   tapez `y` puis Entrée.

4. **Vérifiez-le**, comme dans [vérifier que ça marche](#vérifier-que-ça-marche).

Le paquet n'est pas signé avec la clé d'un dépôt. `dnf` installe un paquet que
vous lui donnez par son chemin sans poser la question ; la somme de contrôle
est ce qui dit que le fichier est celui qui a été publié.

## openSUSE Leap et Tumbleweed : le paquet rpm

openSUSE installe le même `.rpm` avec `zypper`. Deux options de la troisième
étape disent des choses pour vous : `--allow-unsigned-rpm`, parce que `zypper`
refuse un paquet qui n'est pas signé sauf si vous le dites, et `--recommends`,
parce que `zypper` peut être réglé pour ignorer ce qu'un paquet recommande, et
ce que celui-ci recommande est ce qui dessine les fenêtres d'un script.

1. **Téléchargez le paquet et sa somme de contrôle** :

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

2. **Vérifiez le téléchargement** :

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

   La réponse doit être `ahk-v0.9.13-x86_64-linux-gnu.rpm: OK`.

3. **Installez-le** :

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.13-x86_64-linux-gnu.rpm
   ```

   `sudo` demande votre mot de passe, et `zypper` montre un résumé -- le
   paquet, et entre autres Python avec GTK, qui dessine les fenêtres d'un
   script -- et demande s'il faut continuer : tapez `y` puis Entrée.

4. **Vérifiez-le**, comme dans [vérifier que ça marche](#vérifier-que-ça-marche).

Le paquet n'est pas signé avec la clé d'un dépôt, et l'option dit que vous le
savez : la somme de contrôle est ce qui dit que le fichier est celui qui a été
publié. `--recommends` ne change rien sur un bureau, où les recommandations
sont suivies de toute façon ; ce sont les images des conteneurs d'openSUSE qui
les désactivent, et cette page a été mesurée sur l'une d'elles.

## Arch Linux, Manjaro et EndeavourOS : le dépôt AUR

Il n'y a rien à télécharger à la main : le paquet est dans l'Arch User
Repository sous le nom `ahk`, et il récupère l'archive de la version et
l'installe.

Le chemin sans assistant pour l'AUR :

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` construit le paquet et l'installe ; il demande votre mot de
passe, et s'il faut continuer.

Si vous utilisez déjà un assistant pour l'AUR, sa propre commande installe le
même paquet (`yay -S ahk`, pour le `yay` ; la commande d'un autre assistant
est la sienne).

Le paquet de l'AUR installe la commande sous `/usr/bin/ahk`, avec les deux
programmes qui dessinent les fenêtres et la zone de notification à côté du
binaire, et il recommande Python avec GTK pour eux : un `Gui` d'un script a
besoin des deux, et `sudo pacman -S --needed python-gobject gtk3` les apporte.

Le paquet de l'AUR peut être une version derrière cette page. Sa version est
sur la page du paquet :
https://aur.archlinux.org/packages/ahk

## Toute autre distribution : archive portable

L'archive porte le binaire, son dossier `helper/`, le README et la licence.
Elle n'a besoin de rien d'installé, et rien ne l'installe : vous la
décompressez dans votre propre dossier et vous liez la commande dans votre
chemin. Les utilisateurs de Nix, et de Homebrew sous Linux, ont leur propre
façon : le README la dit.

1. **Téléchargez l'archive et sa somme de contrôle** :

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **Vérifiez le téléchargement** :

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **Décompressez-la, et liez la commande** :

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.13-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   Les deux programmes qui dessinent les fenêtres et la zone de notification
   d'un script sont dans `~/.local/opt/ahk/helper/`, à côté du binaire, et le
   runner les y cherche : gardez le dossier entier, et liez le binaire au
   lieu de le déplacer.

4. **Assurez-vous que la commande est dans votre chemin.** La plupart des
   distributions mettent `~/.local/bin` dans le chemin à la prochaine
   connexion. Pour l'utiliser dans le terminal que vous avez ouvert :

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **Vérifiez-la**, comme dans [vérifier que ça marche](#vérifier-que-ça-marche).

## Vérifier que ça marche

Dans un terminal :

```sh
ahk --surface | tail -n 1
```

Cela affiche une ligne qui compte les noms du langage que le runner porte, et
c'est la preuve que le binaire tourne sur votre machine.

Exécutez ensuite un script d'une ligne :

```sh
echo 'MsgBox "hello"' | ahk
```

Le texte entre les guillemets entre comme script, et le runner répond avec un
rapport en JSON à l'écran. Dans le rapport, `"output":["hello"]` est le texte
que le script a écrit avec `MsgBox` : la commande a exécuté un script
d'AutoHotkey, et le rapport est sa façon de vous dire ce qui s'est passé.
[runner-and-report.md](../../runner-and-report.md) dit comment lire le reste.

Pour savoir quelle version est installée :

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## Mettre à jour et désinstaller

Pour mettre à jour, téléchargez le paquet de la version plus récente et
installez-le de la même façon : le gestionnaire de paquets remplace la version
qui est là.

Pour désinstaller :

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

Avec l'archive portable, désinstaller c'est supprimer le dossier
(`rm -r ~/.local/opt/ahk`) et le lien (`rm ~/.local/bin/ahk`).

## Quand quelque chose ne va pas

**`E: Unable to locate package ./ahk-v0.9.13-...`**, ou apt ne trouve pas le
paquet. Le `./` manque devant le nom du fichier, ou le terminal n'est pas dans
le dossier du téléchargement (`cd ~/Downloads`, si le fichier vient du
navigateur).

**`package architecture (amd64) does not match system (arm64)`**, ou la même
chose dans l'autre sens. Le fichier est pour un autre type de processeur :
regardez ce que `uname -m` répond, et prenez le fichier qui a ce mot dans son
nom.

**`nothing provides glibc >= 2.31 needed by ahk`**, ou `dpkg` dit que le
paquet dépend de `libc6 (>= 2.31)` et que ça ne va pas être installé. Le
système est plus ancien que le binaire : chaque version encore prise en charge
porte la glibc dont elle a besoin, et une plus ancienne ne l'a pas. Sur un tel
système, les chemins sont Nix et la construction depuis les sources, comme le
README le dit.

**`ahk: command not found`** après l'archive portable. `~/.local/bin` n'est
pas dans le chemin de ce terminal : la ligne
`export PATH="$HOME/.local/bin:$PATH"` l'y met, et une nouvelle connexion le
fait sur la plupart des distributions.

**Un script qui ouvre une fenêtre s'arrête avec `the window helper stopped
answering`.** Le runner a trouvé le programme qui dessine la fenêtre, et le
programme n'a pas pu continuer : soit il n'y a pas de session graphique (un
terminal par `ssh`, ou une machine sans bureau), soit les bibliothèques dont
le programme est fait ne sont pas installées. Le second se corrige avec les
paquets de Python et GTK :

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.13-x86_64-linux-gnu.rpm   # openSUSE
```

Sur openSUSE la commande est l'installation à nouveau : avec `--recommends`
elle apporte les paquets de Python avec GTK, dont les noms changent avec la
version de Python de la distribution (`python313-gobject` sur Leap 16.1 et sur
Tumbleweed quand cela a été mesuré), et les fichiers de GTK que Python cherche
(`typelib-1_0-Gtk-3_0`).

**Un script s'arrête avec `a window is a Windows window, and this desktop does
not make one`.** Le binaire est seul : le dossier `helper/` qui va à côté de
lui n'est pas là, ce qui arrive quand le binaire a été copié hors de l'archive
tout seul. Installez le paquet, ou remettez le dossier `helper/` à côté du
binaire.

## Où cela a été mesuré

Chaque paquet a été installé sur un conteneur propre de chaque système
ci-dessous, le binaire y a tourné, les deux assistants ont été trouvés à côté
du binaire, et le gestionnaire de paquets a installé ce que le paquet
recommande (Python avec GTK, vérifié sur Debian 13, Fedora 43, Rocky Linux 10
et openSUSE). Sur chacun d'eux la réponse de `ahk --surface` a été la ligne
qui compte 843 noms.

| Le système | Sa glibc | Le paquet |
|---|---|---|
| Debian 12 (bookworm) et 13 (trixie) | 2.36, 2.41 | le .deb |
| Ubuntu 22.04, 24.04, 25.10 et 26.04 | 2.35, 2.39, 2.42, 2.43 | le .deb |
| Linux Mint 22.3 (l'image du Mint, un Ubuntu 24.04 en dessous) | 2.39 | le .deb |
| Fedora 43 | 2.42 | le .rpm |
| Rocky Linux 9 et 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | le .rpm |
| openSUSE Leap 16.1 et Tumbleweed | 2.40, 2.44 | le .rpm |
| Arch Linux (un conteneur de l'image actuelle) | 2.44 | le paquet de l'AUR, `ahk` |

Sur Debian 13, sur Fedora 43 et sur Linux Mint 22.3 chaque commande de cette
page a été tapée telle qu'elle est ici : le téléchargement, la vérification de
la somme de contrôle, l'installation, `dpkg -l ahk` ou `rpm -q ahk`, un script
tapé à la commande et un script exécuté depuis un fichier, et la
désinstallation. Les étapes ont été faites depuis un terminal sans bureau,
donc `ahk --surface` a répondu, un script d'une ligne a répondu, et le
programme qui dessine une fenêtre a démarré -- et s'est arrêté, comme il le
fait là où il n'y a pas de session graphique
([quand quelque chose ne va pas](#quand-quelque-chose-ne-va-pas)). Une fenêtre
elle-même n'a été dessinée sur aucun de ces systèmes, et les clics de la
section du Mint sont ceux de son bureau, qu'un conteneur n'a pas.

Le chemin de l'Arch a été mesuré sur un conteneur propre d'Arch, contre le
paquet publié dans l'AUR : `git clone` de la page du paquet, `makepkg -si`, et
l'installation a répondu `ahk 0.9.13-1`, les deux assistants ont été trouvés à
côté du binaire sous `/usr/lib/ahk`, et le binaire a tourné. Les commandes sont
celles du [wiki de l'AUR](https://wiki.archlinux.org/title/Arch_User_Repository).
L'assistant de l'AUR (`yay -S ahk`) n'a pas été exécuté ici, et les paquets
facultatifs que le paquet nomme (`python-gobject`, `gtk3`) ont été prouvés sur
le même Arch : avec eux, le programme qui dessine une fenêtre démarre.

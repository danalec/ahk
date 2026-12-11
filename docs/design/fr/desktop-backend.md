# Le backend du bureau

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: Français


Le langage ne fait aucune E/S de lui-même. Tout ce qu'un script fait à la
machine -- taper une touche, déplacer le pointeur, lire un pixel, regarder une
fenêtre, lire le presse-papiers, appeler une bibliothèque -- passe par un seul
trait, et la crate qui l'implémente est `ahk-box`. C'est de cette
implémentation que ce document parle.

La version courte, et celle à lire d'abord : **le backend est un bureau Linux.**
Son clavier est un périphérique uinput, son pointeur est un périphérique
uinput, son écran est lu avec `grim`, ses dialogues sont `zenity`, son son est
`pactl`. Sur un hôte qui n'est pas Linux la crate compile quand même et chacune
de ces actions répond une raison -- `NotLinux` quand la primitive est un
périphérique du noyau, ou l'échec du programme que la primitive lance
(`grim failed: sh: line 0: grim: not found`) quand elle ne l'est pas. Elle ne
répond pas une valeur fausse et elle ne répond pas `false`. Ce refus est
honnête et il vaut la peine d'être connu, mais c'est la réponse de la box et
non celle d'un script sur un autre hôte : Windows, macOS et FreeBSD ont des
backends natifs qui répondent leurs propres machines ([platforms.md](../../platforms.md)).

Les fichiers, le réseau (`curl`) et les appels natifs (la bibliothèque de l'hôte
lui-même) sont ceux du programme et non ceux du bureau ; sur les autres hôtes
les backends natifs répondent le reste aussi.

La box porte aussi la **GUI et les menus** (par l'assistant GTK de la fenêtre),
le **modèle objet de la session** (D-Bus, dont l'objet est un `DBusObject`, et
le guest de la box pour les `ProgID` qui n'existent que sur Windows), la
**messagerie et les événements de X11**, et la **lecture de la mémoire du
processus** (`/proc/self/mem`). Ils sont décrits à la fin de ce document.

## Les chapitres détaillés

- [Capacités, saisie, fenêtres, raccourcis clavier et GUI](../../backend/capabilities.md) — clavier, pointeur, écran, fenêtres, presse-papiers, son, dialogues, fichiers, réseau, processus de périphériques, raccourcis clavier, messagerie et événements X11, et GUI et menus GTK
- [Appels natifs, variables, COM/D-Bus, Wayland/XKB et mémoire](../../backend/native-and-ipc.md) — `DllCall`, correspondance des bibliothèques Win32, variables de machine et d'environnement, shims COM natifs et `DBusObject`, XKB/Wayland/AT-SPI2 universel, et `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) et [desktop-backend-windows.md](desktop-backend-windows.md) — détails du backend natif Windows
- [platforms.md](../../platforms.md) — matrice des plateformes sur Linux, Windows, macOS et FreeBSD

## Les dix-sept capacités

`ahk::desktop::Desktop` est la somme de dix-sept traits et n'a aucune méthode à
lui. Un bureau écrit celles qu'il a, et les méthodes qu'il n'écrit pas
retombent sur un défaut ; la plupart des défauts refusent avec une phrase comme
« ce bureau ne peut pas ... », et quelques-uns répondent la valeur vide d'une
machine qui ne se prononce pas.

| Trait | À quoi il sert | La box l'implémente |
| --- | --- | --- |
| `Keyboard` | Taper du texte, presser une touche, maintenir une touche, lire quelles touches sont enfoncées. | Oui, avec uinput. |
| `Pointer` | Cliquer, déplacer, maintenir et relâcher un bouton, lire la position, régler la vitesse et le délai. | Oui, avec un pointeur uinput absolu. |
| `Screen` | Capturer une région, lire un pixel, chercher une couleur, lire la taille de l'écran. | Oui, avec `grim`. |
| `WindowsRead` | Si une fenêtre est active, si une existe, le titre de celle qui est active. | Oui, par le compositeur. |
| `WindowsChange` | Le changement d'une fenêtre : la déplacer, écrire son titre, la rendre active, la fermer. | Oui, par le compositeur. |
| `Processes` | Exécuter une commande, lancer un programme, lire et écrire une variable d'environnement. | Oui, par `sh -c`. |
| `Files` | Toute opération de fichier, de dossier et d'ini, et le dossier de travail. | Oui, sur le système de fichiers. |
| `Clipboard` | Lire le texte du presse-papiers, l'écrire. | Oui, avec `wl-paste` / `wl-copy` ou `xclip` / `xsel`. |
| `Timers` | Si le bureau prend les minuteries en charge. | Oui -- et il ne les prend pas en charge. |
| `Hotkeys` | Enregistrer un raccourci, en retirer un, les lister, demander lequel a tiré. | Oui, en surveillant le clavier. |
| `Native` | Appeler une fonction d'une bibliothèque. | Oui, avec un trampoline. |
| `Com` | Le modèle objet de la session : un objet d'un autre programme, et ses membres. | Oui, avec D-Bus, avec les shims du COM de la v1, et avec le guest pour les `ProgID` de Windows. |
| `Sound` | Lire et régler le volume, lire et régler la sourdine, jouer un fichier, jouer un ton. | Oui, avec `pactl` et `paplay`. |
| `Machine` | L'utilisateur, l'ordinateur, le shell, les dossiers, la version, la langue, l'élévation, les temps d'inactivité. | Oui, depuis la machine Linux. |
| `Dialogs` | Une boîte de saisie, une sélection de fichier, une sélection de dossier. | Oui, avec `zenity`. |
| `Network` | Télécharger un fichier. | Oui, avec `curl`. |
| `Pictures` | Charger une image, chercher une image à l'écran. | Oui, avec la crate `png` et `grim`. |

Les fenêtres sont deux traits et non un : `WindowsRead` interroge la machine et
`WindowsChange` y écrit. Un nom qui pose une question et un nom qui écrit une
réponse n'ont pas besoin de la même capacité de la machine, et un hôte qui
porte l'un n'a pas à porter l'autre. Le trait `Windows` est la somme des deux
et n'a aucune méthode à lui : c'est le nom que `Desktop` porte et le nom que les
appelants connaissent.

La décision de conception derrière la séparation est dans le trait lui-même :
un bureau qui a un clavier et pas de pointeur le dit pour le pointeur seul, et
au script qui demande le pointeur on dit pourquoi il ne peut pas l'avoir. Il n'y
a pas d'implémentation globale, donc un nouvel implémenteur écrit les
dix-sept et le compilateur s'assure qu'aucun n'a été oublié.

La règle qui en découle : **une question que la machine ne peut pas répondre
échoue avec la raison.** Elle ne répond pas `false`, et elle ne répond pas
zéro. Un script qui ne peut pas dire si la bonne fenêtre est devant doit
s'arrêter, parce qu'un script qui tape dans la mauvaise fenêtre est pire qu'un
script qui échoue.

## Les plateformes, côte à côte

Les noms du dialecte sont les mêmes sur chaque plateforme. Le bureau est la
seule chose qui diffère, et il diffère beaucoup.

| Domaine | Linux + Wayland (la box) | Linux + X11 | FreeBSD | macOS | Windows (ce poste de travail) |
| --- | --- | --- | --- | --- | --- |
| Clavier | périphérique uinput, 4 s pour apparaître | XTEST par Xlib, ou uinput | XTEST par Xlib | événements CoreGraphics, avec l'Accessibilité | `SendInput`, `WH_JOURNALPLAYBACK` (`SendPlay`) et `BlockInput` de user32 |
| Pointeur | périphérique uinput absolu | XTEST, respecte le focus du serveur | XTEST, respecte le focus du serveur | événements CoreGraphics, avec l'Accessibilité | `SendInput` de user32 |
| Écran | `grim` | `XGetImage` par Xlib | `XGetImage` par Xlib | `screencapture` ; taille et moniteurs par CoreGraphics | `BitBlt` et `GetDIBits` |
| La lecture d'une fenêtre | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | les toplevels de Xlib | les toplevels de Xlib | `CGWindowListCopyWindowInfo` pour la liste et le pid, et les enfants de l'Accessibilité pour le texte et les contrôles | `EnumWindows` et les critères de user32 |
| La fenêtre du script | l'assistant GTK de la fenêtre | l'assistant GTK de la fenêtre | l'assistant GTK de la fenêtre | l'assistant d'un Mac (`helper/ahk-gui-mac.py`), dans les mêmes JSON-lines que l'assistant de la box | les fenêtres de user32 |
| Le changement d'une fenêtre d'un autre programme | l'IPC du compositeur, et la raison quand il n'en a pas | la liste des toplevels de Xlib et l'EWMH | la liste des toplevels de Xlib et l'EWMH | l'Accessibilité : `AXPosition`, `AXSize`, `AXTitle`, `AXRaise` et les boutons de la fermeture et du zoom | `EnumWindows` et les critères de user32 |
| Presse-papiers | `wl-paste` / `wl-copy` | `xclip` ou `xsel`, ou la raison | `xclip` ou `xsel` | `pbpaste` / `pbcopy` | le presse-papiers de user32 |
| Son | `pactl` / `paplay` | les mêmes commandes | base native `/usr/sbin/mixer` pour le volume et la sourdine du master et du micro ; `paplay`/`pw-play`/`play`/`aplay` pour la lecture | CoreAudio, le mixeur AppleScript, `afplay` | le volume d'extrémité de WASAPI |
| Dialogues | `zenity` | `zenity` | `zenity` / `notify-send` des ports FreeBSD | `osascript` pour les sélecteurs ; la boîte d'un message est dessinée par l'assistant de la fenêtre, avec l'icône du script | l'`IFileDialog` du shell |
| Fichiers | le système de fichiers | le système de fichiers | le système de fichiers | le système de fichiers -- fonctionne | le système de fichiers -- fonctionne |
| Réseau | `curl` | `curl` | `curl` | `curl` -- fonctionne | `curl` -- fonctionne |
| Raccourcis clavier | un `/dev/input/eventN` surveillé (raccourcis, hotstrings, `InputHook` sélectif via `EVIOCGRAB` + `/dev/uinput`) | les touches X11 du serveur + `InputHook` sélectif par `/dev/input/eventN` | `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) pour les hotstrings et les raccourcis du hook, et `XGrabKeyboard` pour l'`InputHook` sélectif | Carbon `RegisterEventHotKey` + `CGEventTap` pour les hotstrings et l'`InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` pour l'`InputHook` et les hotstrings |
| Appels natifs | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` -- fonctionne, avec le trampoline de la machine | `LoadLibraryW` / `GetProcAddress` -- fonctionne |
| Bibliothèques de Windows | le raven | le raven | refuse : il n'y a pas de chargeur de Windows | refuse : il n'y a pas de chargeur de Windows | appelées directement ; il n'y a pas de raven |
| Machine | la machine Linux | la machine Linux | l'environnement | la machine Unix | l'environnement |
| Images | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | `png` pour un fichier, la capture pour l'écran |
| La mémoire d'un processus | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, quand le procfs est monté | `mach_vm_read_overwrite` et `mach_vm_write` | `ReadProcessMemory` |
| Le modèle objet | les shims, D-Bus et le guest | les shims, D-Bus et le guest | les shims et D-Bus | l'AppleScript d'une application | COM |

Le backend est trois implémentations des mêmes dix-sept traits :

- `LabDesktop`, dans `ahk-box::desktop` et ses modules voisins, est celui
  d'uinput et de Wayland. C'est celui que le runner fabrique par défaut, et il
  compile partout et fonctionne sur Linux.
- `X11Desktop`, dans `ahk-box::x11`, est celui de X11. Il est conditionné à la
  compilation pour Linux et FreeBSD, et il est choisi par `AHK_DESKTOP=x11`
  quand les symboles de Xlib et de XTEST se résolvent. Il est additif : rien
  dans `desktop.rs` ne change de comportement quand il est choisi.
- `WindowsDesktop`, dans `ahk-box::windows`, est celui de Windows. Il est
  conditionné à la compilation pour Windows et le runner le fabrique là-bas par
  la cible seule (`crates/ahk-cli/src/main.rs:154-171`) : il n'y a pas
  d'interrupteur pour le choisir, parce que le bureau Linux n'est pas là pour
  être choisi à sa place. Son plan est dans
  [`windows-backend.md`](../../windows-backend.md).

Le bureau d'un Mac est le `LabDesktop` de la box avec les branches de macOS :
le presse-papiers, l'écran, les dialogues, la lecture d'un son et l'ouverture
d'un fichier passent par les outils du système, et le clavier, le pointeur et
les moniteurs sont les CoreGraphics de la machine
(`ahk-box::macos::desktop`). Un processus que la personne n'a pas autorisé à
poster des événements refuse avec le nom de la permission d'Accessibilité, et
les touches qu'il tenait sont relâchées quand l'exécution finit. Les fenêtres
de la session et les contrôles des fenêtres étrangères viennent de
`ahk-box::macos::windows` et `ahk-box::macos::accessibility`, les raccourcis
clavier (Carbon `RegisterEventHotKey`), les hotstrings (`CGEventTap` +
`CGEventKeyboardGetUnicodeString`), et l'`InputHook` en direct (`CGEventTap`)
viennent de `ahk-box::macos::hotkeys`, le son de `ahk-box::macos::sound`,
l'automatisation d'applications de `ahk-box::macos::applescript`, la mémoire
des processus de `mach_vm_read_overwrite`/`mach_vm_write`, et la GUI et les
menus contextuels du script de l'assistant PyObjC (`helper/ahk-gui-mac.py`). Un
processus que la personne n'a pas autorisé à poster des événements ou à lire
l'écran refuse avec le nom de la permission, et les touches, les boutons et les
raccourcis qu'il tenait sont relâchés quand l'exécution finit. La messagerie
des fenêtres étrangères, le sélecteur de dossier et de nom d'enregistrement,
l'interface objet de l'AppleScript et chaque opération de l'assistant GUI de
macOS (`64/64`, 0 refusée) sont portés maintenant ; ce qui refuse encore avec
la raison de la machine, c'est le toujours-au-dessus, l'alpha et la région sur
une fenêtre étrangère (l'Accessibilité d'un Mac n'a pas d'attribut de ce genre).

Le bureau de FreeBSD est l'`X11Desktop` de `ahk-box::x11`, et c'est le défaut
là-bas (`ahk-box::freebsd`) : un FreeBSD n'a pas de périphérique uinput, et le
runner ne démarre pas sur un bureau dont le clavier refuse. Les deux bureaux
sont séparés : le seul code qu'ils partagent est `ahk-box::bsd`, les quelques
primitives de la couche de données que les deux machines ont vraiment en
commun (la table des processus tirée de `ps`, la disposition BSD d'un
`sockaddr`, le numéro de `O_NONBLOCK`). Ce module est tout le partage, et
chaque bureau nomme ce qu'il en prend, pour que les deux puissent être séparés
à nouveau en supprimant un fichier.

Les noms sont les noms de la v2 sur chaque plateforme ; le bureau de cet arbre
est celui de Linux, et celui de Windows répond les questions de la machine sur
laquelle le script tourne.

FreeBSD est l'autre hôte que la crate nomme : il n'a pas de `/dev/uinput`, donc
c'est le backend X11 et rien d'autre.

### Ce que « échoue » veut dire, précisément

Une capacité que l'hôte n'a pas ne répond pas `false` et ne répond pas zéro.
Elle répond `Err` avec une phrase, et le runtime en fait l'`error` du rapport.
Un script peut l'attraper avec `try`, et un client la lit dans `error`.

La seule chose qui n'est pas un échec sur aucun hôte est une question dont la
réponse est vraiment « non » : une fenêtre qui n'est pas là est `Absent` et
`WinExist` répond 0, et un fichier qui n'est pas là est le texte vide. La
différence entre « non » et « impossible à dire » est tout l'intérêt de
l'énumération `WindowAnswer`, et c'est la raison pour laquelle la vérification
du focus sur une session Wayland est un pixel et non un titre de fenêtre.

## Piloter un vrai bureau

Un script de ce runtime fait ce qu'une personne ferait :

- il tape des touches dans ce qui a le focus ;
- il déplace le vrai pointeur et clique sur de vraies choses ;
- il peut lancer des programmes, et ils restent lancés après la fin du script ;
- il peut écrire le presse-papiers, et le presse-papiers est partagé avec tout ;
- il peut régler le volume de la machine ;
- il peut poser une question à l'utilisateur et attendre la réponse.

Trois habitudes rendent cela sûr.

**Lisez le script avant de l'exécuter.** Il n'y a ni bac à sable ni demande de
permission : `Send "rm -rf"` tapé dans un terminal, c'est une personne qui le
tape. Un script venu d'ailleurs est un script à lire d'abord.

**Gardez l'arrêt d'urgence en tête.** L'exécution est arrêtable de l'extérieur
par le fichier pid, et le fichier pid est décrit dans
[le runner et le rapport](../../runner-and-report.md#the-pid-file-and-the-emergency-stop).
Le drapeau `--timeout` et le rail d'étapes sont les bornes à l'intérieur du
runtime, et aucun des deux n'arrête une instruction qui est déjà lente.

**Vérifiez le focus, ne le supposez pas.** Un script qui tape dans la mauvaise
fenêtre est pire qu'un script qui échoue. Les trois lectures qui marchent quel
que soit le bureau sont `MouseGetPos`, `PixelGetColor` et `PixelSearch`, et
elles sont lues dans l'image que le compositeur dessine. `WinActive` et
`WinExist` sont les questions au niveau de la fenêtre, et sur un compositeur
qui ne publie pas le focus la réponse est une raison et non une supposition.

La première utilisation du clavier et du pointeur coûte quatre secondes
chacune, parce que le compositeur doit adopter le périphérique. Un script qui
clique une fois et lit un pixel est un script qui prend neuf secondes, et ce
n'est pas une régression : c'est le prix du périphérique qui est un vrai
périphérique.

---

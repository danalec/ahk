# Le bureau d'une machine Windows

| [English](../desktop-backend-windows.md) | [Español](../es/desktop-backend-windows.md) | [Português (Brasil)](../pt-BR/desktop-backend-windows.md) | [Français](desktop-backend-windows.md) | [Italiano](../it/desktop-backend-windows.md) | [Polski](../pl/desktop-backend-windows.md) | [Türkçe](../tr/desktop-backend-windows.md) | [Deutsch](../de/desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](../zh/desktop-backend-windows.md) | [繁體中文](../zh-Hant/desktop-backend-windows.md) | [한국어](../ko/desktop-backend-windows.md) |

Language: Français


Le bureau d'une machine Windows vit dans la crate `ahk-box`, dans le dossier
`crates/ahk-box/src/windows/`. La crate `ahk-box` est la box de l'arbre : les
backends qui répondent une machine y vivent, et celui de Windows vit avec celui
du laboratoire (`x11.rs`).

Le bureau répond les dix-sept traits de la crate `ahk` : `Machine`,
`WindowsRead`, `WindowsChange`, `Keyboard`, `Pointer`, `Screen`, `Processes`,
`Files`, `Clipboard`, `Timers`, `Hotkeys`, `Native`, `Com`, `Sound`,
`Dialogs`, `Network` et `Pictures`. Leur somme est le trait `Desktop`, et le
script parle à la machine par lui.

La mesure du backend est la source elle-même :

```
python scripts/what-windows-refuses.py
```

Elle lit les traits de la crate `ahk` et le bureau de la machine Windows, et
elle dit combien des méthodes sont portées et lesquelles ne le sont pas. La
réponse de la machine de l'arbre : **391 sur 397**.

## Ce que chaque capacité répond

| Capacité | Ce qu'elle répond |
| --- | --- |
| `Machine` | le nom de l'utilisateur, le nom de l'ordinateur, le nom du shell, le chemin du programme, la version du système, la langue de l'utilisateur, les dossiers de la machine, le dossier des programmes, le dossier de Windows, les lecteurs et leurs étiquettes et leurs numéros de série, le registre, les temps d'inactivité, le numéro du thread, l'icône de la zone de notification |
| `Windows` | les titres des fenêtres, leurs classes, leurs positions, leurs tailles, le processus d'une fenêtre, la fenêtre du focus, la fenêtre à une position, l'activation d'une fenêtre, le toujours-au-dessus d'une fenêtre, les contrôles d'une fenêtre, les fenêtres du script |
| `Keyboard` | la frappe du texte, la pression d'une touche, l'état d'une touche, l'état des verrous, la lumière des verrous, la disposition du clavier |
| `Pointer` | le clic, les boutons, le déplacement, la position du pointeur, la forme du curseur, le découpage du pointeur |
| `Screen` | la capture de l'écran, la couleur d'un pixel, la taille de l'écran, son échelle, les moniteurs et leurs zones de travail, la fenêtre qui se déplace, l'info-bulle de la machine |
| `Processes` | la famille des processus, l'exécution d'un programme, le démarrage d'un programme, l'exécution avec le script qui y écrit, l'environnement de la machine |
| `Files` | la lecture, l'écriture, la copie, le déplacement, la suppression, les dossiers, les attributs, les temps, le `.ini`, la liste des fichiers, le chemin, la corbeille, les raccourcis |
| `Clipboard` | la lecture et l'écriture du texte de la machine |
| `Timers` | les minuteries sont celles de l'arbre : le bureau ne les prend pas en charge |
| `Hotkeys` | l'enregistrement d'une combinaison de touches et celles qui ont tiré |
| `Native` | l'appel d'une fonction d'une bibliothèque de la machine |
| `Com` | les classes du registre de la machine, les objets qu'elle fabrique, leurs interfaces, leurs valeurs et les méthodes de l'une d'elles |
| `Sound` | le bip, la lecture d'un fichier, les noms des périphériques du son, le volume d'un périphérique et sa sourdine ; les périphériques sont le COM de la machine |
| `Dialogs` | la boîte de saisie du script ; les sélecteurs de fichiers sont le shell de la machine |
| `Network` | les adresses de la machine et le téléchargement d'un fichier |
| `Pictures` | le chargement d'une image et la recherche d'une image dans l'écran |

## Les mesures

Une règle sans sa mesure est une opinion. Voici les mesures de la machine de
l'arbre, et les réponses du backend les portent :

- **Les contrôles communs de la machine ne répondent pas.** La classe de la vue
  arborescente est celle de la machine -- `SysTreeView32` -- et ses messages ne
  répondent pas : l'échec de la machine est le numéro 6. C'est la même chose
  pour la vue liste (`SysListView32`) et pour l'onglet (`SysTabControl32`). Les
  contrôles que la bibliothèque du système a -- le bouton, l'édition, la zone
  de liste et la zone de liste déroulante -- répondent, et l'arbre du script
  est construit avec eux.

- **La machine fabrique les classes du COM.** La classe du sélecteur de
  fichiers est dans le registre de la machine --
  `HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}` -- et la
  machine la fabrique, et le sélecteur de l'enregistrement aussi
  (`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`). L'arbre refusait les deux avec
  le numéro `0x80040154` (REGDB_E_CLASSNOTREG) pendant longtemps, et le refus
  était celui de l'arbre : le dixième octet du numéro de la classe était
  `0x1A` là où la machine a `0xA1`. Les octets ont été mesurés dans la table
  des classes de `comdlg32.dll` lui-même, où la classe du sélecteur de fichiers
  est la première des quatre.

- **L'appartement du COM appartient au thread.** L'arbre refusait avec le
  numéro `0x800401F0` (CO_E_NOTINITIALIZED) parce qu'il prenait l'appartement
  une fois pour tout le programme, dans un thread qui n'était pas celui qui
  fabriquait l'objet. L'appartement est pris par le thread qui le demande, et
  le refus `0x800401F0` a disparu (mesuré sur la machine de l'arbre).

- **L'architecture du programme n'est pas la cause d'un refus du COM.** Le
  programme de trente-deux bits et le programme de soixante-quatre bits
  refusent les mêmes classes avec les mêmes numéros, et la machine les refuse
  de la même façon dans un programme de C, dans un programme de Rust et dans un
  programme de C# : ce qui décide est le numéro de la classe et non
  l'architecture (mesuré sur la machine de l'arbre).

- **La machine fabrique la classe du shell de la machine.** La classe
  `CLSID_Shell` (`{13709620-C279-11CE-A49E-4445-5354-0000}`, le *Shell
  Automation Service*) est dans le registre de la machine et un programme
  ordinaire la fabrique. L'arbre portait deux octets de ce numéro faux -- le
  cinquième et le sixième des quatre derniers étaient `0x35, 0x40` là où la
  machine a `0x53, 0x54` -- et la machine le refusait avec le numéro
  `0x80040154`. Les octets de l'arbre étaient lus par le *nom* de la clé du
  registre (`{13709620-C279-11CE-A49E-444553540000}`), et un nom est un texte :
  sa transcription est une chose de l'arbre, et la machine garde la vérité dans
  sa table.

- **La table des classes du shell est là où est la vérité.** Le `shell32.dll`
  de la machine a une table des classes qu'il sert, et la classe du shell est
  la trente-quatrième. La décompilation du `DllGetClassObject` de la machine
  (avec le kuna) dit comment cette table est lue : chaque entrée a le pointeur
  de son numéro à `+0x10`, et la comparaison est octet par octet. L'entrée
  trente-quatre a `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00` -- et
  c'est la réponse de la machine quand le programme passe le numéro de la table
  au lieu du sien.

- **Les raccourcis de la machine sont fabriqués par le shell de la machine.**
  La classe du lien est servie par le `shell32.dll` de la machine à un programme
  ordinaire, et le fichier que le shell fabrique est relu par la machine avec
  les champs qui lui ont été donnés (mesuré sur la machine de l'arbre).

- **Les périphériques du son sont le COM de la machine, et la machine en a six
  qui jouent et six qui enregistrent** (mesuré sur la machine de l'arbre). Leur
  classe est la *MMDeviceEnumerator class* --
  `HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}` -- et la
  machine la fabrique. Le nom d'un périphérique est sa propriété
  `PKEY_Device_FriendlyName` (« Speakers », « Microphone », « Realtek Digital
  Output »), et son volume et sa sourdine sont le master de
  `IAudioEndpointVolume`.

- **Le compte des périphériques vient d'un endroit que l'appelant donne.**
  `IMMDeviceCollection::GetCount` répond avec un numéro de la machine et écrit
  le compte dans l'endroit de l'appelant ; l'arbre l'appelait comme une méthode
  qui répond le compte lui-même, et la machine écrivait le compte dans un
  endroit de nulle part -- l'arbre lisait un numéro de rien et déclarait la
  chaîne cassée (mesuré sur la machine de l'arbre).

- **La forme du périphérique est celle de la v2.0.33.** Le périphérique du nom
  vide est celui du système, un numéro est la position du périphérique dans la
  liste de tous les périphériques de la machine, et un nom est le premier
  périphérique dont le nom commence par lui -- la comparaison de la v2 est un
  préfixe et elle ne se soucie pas de la casse. La forme est lue dans la source
  de la v2.0.33 (`source/lib/sound.cpp` de l'arbre de référence), et l'arbre la
  suit.

- **Ouvrir le volume de beaucoup de périphériques à la fois fait bégayer le son
  de la machine.** Le volume d'un périphérique est un travail du service du
  son, et douze ensemble font bégayer (mesuré sur la machine de l'arbre).
  Le périphérique est paresseux : le nom est lu quand on le demande, le volume
  ouvert quand on le demande.

- **Le parcours des classes du registre coûte 130 ms, et l'arbre le faisait une
  fois par classe.** L'arbre des classes a 8016 clés. Les tests le demandaient
  beaucoup de fois à la fois, dans plusieurs threads, et la machine bégayait.
  Le parcours est fait une fois maintenant, derrière un verrou : la première
  recherche coûte 214 ms et les autres coûtent des nanosecondes (mesuré sur la
  machine de l'arbre).

- **La machine fabrique les objets du COM, et les classes sont celles de son
  registre.** Une classe est un `ProgID` ou le texte d'un `CLSID`, une interface
  est le texte d'un `IID` -- l'`IDispatch` quand le script ne le dit pas. Les
  numéros sont lus depuis la machine et jamais écrits à la main (mesuré sur la
  machine de l'arbre).

- **Le mot de l'échec est celui de `FormatMessage`.** La v2 écrit le numéro et
  le mot de la machine, et l'arbre écrit la même chose : `0x80070057` est
  « The parameter is incorrect. » et `0x80040154` est « Class not registered »
  (mesuré sur la machine de l'arbre).

- **Une méthode de l'objet est appelée par sa position dans la table.** La
  méthode avec seulement l'objet est l'`AddRef` -- la deuxième de la table --
  et elle répond avec le compte des références (mesuré sur la machine de
  l'arbre).

- **L'interface d'un périphérique du son est un pointeur, et zéro quand la
  machine n'en a pas.** `SoundGetInterface` demande le `QueryInterface` du
  périphérique et, quand la machine refuse, son `Activate` ; la réponse est le
  pointeur, et zéro pour une interface qui n'est pas là (mesuré sur la machine
  de l'arbre).

- **La classe et l'interface d'un objet viennent de la machine.** `ComObjType`
  demande les informations de type de l'`IDispatch` pour le `Name` et l'`IID`,
  et les informations de la classe -- que la bibliothèque de types de la
  machine donne -- pour le `Class` et le `CLSID` (mesuré sur la machine de
  l'arbre). L'objet du `Scripting.FileSystemObject` porte l'interface
  `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}` et la classe
  `{0D43FE01-F093-11CF-8940-00A0C9054228}`, tous deux les numéros du registre de
  cette machine.

- **Un membre d'un objet est l'`IDispatch` de la machine.** Le nom va à
  `GetIDsOfNames` et le numéro à `Invoke` ; les arguments arrivent renversés --
  le dernier d'abord -- et une écriture nomme sa valeur avec le
  `DISPID_PROPERTYPUT` de moins trois. La réponse est la `VARIANT` que la
  machine a laissée, et la machine possède sa mémoire (mesuré sur la machine de
  l'arbre : `o.readyState` donne quatre, `o.async := true` en rend un,
  `o.loadXML` en donne un). Le `DISPPARAMS` nul fait tomber le
  `MSXML2.DOMDocument` : même sans arguments la machine en veut un vrai.

- **Les événements d'un objet portent le script à l'appel de la machine.**
  `ComObjConnect` parcourt la classe de l'objet dans la bibliothèque de types
  de la machine, prend l'implémentation dont les drapeaux sont le défaut et la
  source -- un et deux, trois --, trouve le point de connexion du numéro de
  cette interface et donne le `sink` à son `Advise`. Le `sink` est un
  `IDispatch` fait sur le tas ; son `Invoke` prend le nom du membre dans les
  informations de type de l'interface des événements et met l'événement dans la
  file que le bureau lit entre les instructions du script et à l'intérieur du
  `Sleep`. Mesuré de bout en bout sur la machine de l'arbre : l'objet du
  `MSXML2.DOMDocument` tire `onreadystatechange` dans le `sink` et la fonction
  `Eonreadystatechange` du script s'exécute -- le préfixe de la connexion et le
  nom du membre -- avec l'objet source de l'événement comme paramètre. La
  machine veut que le `sink` réponde l'interface des événements, le compte des
  types un, et les informations de leur type : avec ceux-là refusés, l'objet
  n'appelle rien. L'arbre avait la lecture d'une méthode de la table un
  déréférencement trop court -- il prenait le champ de l'objet comme l'adresse
  de la méthode -- et l'événement de la machine se perdait en silence.

- **Les numéros des interfaces de la connexion sont ceux de cette machine, pas
  ceux des en-têtes.** Le registre de la machine nomme `{B196B283-...}`
  `IProvideClassInfo`, `{B196B284-...}` `IConnectionPointContainer` et
  `{B196B286-...}` `IConnectionPoint`, et les objets de la machine répondent le
  `QueryInterface` pour ces numéros (mesuré sur la machine de l'arbre). L'arbre
  les lit depuis la machine ;
  les numéros qu'il avait écrits à la main de mémoire étaient une autre
  famille, et la machine les refusait tous.
- **La version du système** est `10.0.26300`, et le nom de l'ordinateur est
  `RAPHAEL` : le runner répond la machine pour de vrai.

- **La vitesse et le délai du pointeur sont des réglages du script.**
  `SetDefaultMouseSpeed` et `SetMouseDelay` portent `g->DefaultMouseSpeed` et
  `g->MouseDelay` de la source de la v2.0.33, et l'arbre garde la même chose :
  la machine de l'arbre envoie avec `SendInput`, et la source dit que
  `SendInput` ignore les deux réglages -- « Mouse speed (aSpeed) is ignored for
  SendInput/Play mode: the mouse always moves instantaneously » et
  `DoMouseDelay()` « Inserts delay for all modes except SendInput, for which it
  does nothing » (`source/keyboard_mouse.cpp`). Mesuré sur la machine de
  l'arbre, `SetDefaultMouseSpeed(5)` répond `2` et `SetMouseDelay(20)` répond
  `10` -- les défauts de la v2 -- et un `MouseMove` de vitesse 3 déplace d'un
  coup.

- **L'étiquette d'un lecteur est écrite par la machine.** `DriveSetLabel` est
  `SetVolumeLabelW` de la racine du lecteur, et l'étiquette vide est le
  pointeur nul du texte -- la façon dont la machine retire une étiquette.
  Mesuré sur la machine de l'arbre : un lecteur qui n'est pas là répond avec
  son mot, « (3) The system cannot find the path specified. »

## Les refus qui portent une raison

Les règles de l'arbre : un refus porte une raison, jamais `false`.

Les refus qui restent sont cinq, et chacun dit ce qui manque :

- `control_get_items` et `control_get_choice` de `WindowsRead`, et
  `control_choose_index` de `WindowsChange` -- un contrôle en forme de liste
  d'une fenêtre d'un autre programme répond le vide au lieu de ses éléments ;
- `menu_add_rtl` et `menu_show_wait` de `WindowsChange` -- ces deux opérations
  d'un menu de droite à gauche ne sont pas encore écrites.

Le joystick est porté : son état vient de `winmm.dll` (`joyGetPosEx`), et le
contrôleur que `winmm` ne connaît pas -- l'erreur 165 des modernes -- est lu par
`XInputGetState` (`xinput1_4.dll`, `xinput1_3.dll`, `xinput9_1_0.dll`). Celui
qui n'est ni l'un ni l'autre répond le texte vide.

L'info-bulle de la machine, le courrier et les lecteurs sont portés :
`tooltip_show` fabrique une fenêtre à lui, `send_mail` parle SMTP sur un
`TcpStream`, et `drive_eject`/`lock`/`unlock`/`retract` passent par
`DeviceIoControl`.

## Le plancher

- La machine de l'arbre est Windows 11 (la version `10.0.26300`).
- La porte de la CI construit tout l'espace de travail pour le Windows de
  trente-deux bits (`i686-pc-windows-msvc`), et la porte de la box Linux
  exécute les tests, le clippy et le format de l'arbre.
- Le runner et les tests du bureau portent le manifeste des contrôles communs
  de la version six : la vue arborescente des anciens ne parle que l'ancienne
  langue, et les textes d'un script sont larges. Le manifeste est à
  `ahk.manifest`, et les scripts de construction du runner et du bureau le
  donnent à l'éditeur de liens de Microsoft.

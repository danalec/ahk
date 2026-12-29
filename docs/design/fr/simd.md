# Ce que SIMD améliore, et ce qu'il n'améliore pas

| [English](../simd.md) | [Español](../es/simd.md) | [Português (Brasil)](../pt-BR/simd.md) | [Français](simd.md) | [Italiano](../it/simd.md) | [Polski](../pl/simd.md) | [Türkçe](../tr/simd.md) | [Deutsch](../de/simd.md) | [Русский](../ru/simd.md) | [日本語](../ja/simd.md) | [中文（简体）](../zh/simd.md) | [繁體中文](../zh-Hant/simd.md) | [한국어](../ko/simd.md) |

Language: Français


L'arbre n'a **aucune intrinsèque SIMD écrite à la main**. Chaque gain d'une
construction SIMD vient de deux endroits : l'auto-vectoriseur de LLVM qui
transforme une boucle serrée en instructions vectorielles, et les primitives
vectorisées de la bibliothèque standard (la recherche d'octets derrière
`str::find`, `memcpy`/`memmove`, les conversions UTF). Une construction SIMD
les active en élevant la base du CPU ; elle n'ajoute pas de nouveau chemin de
code.

Voici ce que font les constructions :

| Construction | Les drapeaux | Où |
|---|---|---|
| la tâche `simd` de la CI | `x86-64-v2` / `v3` / `v4`, `neoverse-n1`, `apple-m1` | `.github/workflows/ci.yml` |
| l'AUR `ahk-git` | `-C target-cpu=native` (construit sur la machine de l'utilisateur) | `packaging/aur-git/PKGBUILD` |
| Nix `ahk-simd` | `x86-64-v3` / `neoverse-n1` / `apple-m1` (reproductible) | `flake.nix` |

Le paquet `ahk` ordinaire reste la base portable (`x86-64`, SSE2 seulement) ;
les constructions SIMD sont facultatives et échangent la portabilité contre la
vitesse. `v2` ajoute SSE4.2/popcnt, `v3` ajoute AVX2/FMA/BMI2, `v4` ajoute
AVX-512 ; sur ARM la base NEON est déjà active et les CPU nommés ajoutent les
extensions plus larges.

Les sections ci-dessous nomment les fonctions dont le chemin chaud est une
boucle que le vectoriseur peut élargir, avec le fichier qui la contient. Le
gain est une forme, pas un banc d'essai : il dépend des données (le texte
ASCII se vectorise ; une chaîne de caractères astraux non, parce qu'un `char`
fait quatre octets et que la boucle porte sur des points de code, pas sur des
octets).

- [Recherche et remplacement de texte](#recherche-et-remplacement-de-texte)
- [Analyse de texte et casse](#analyse-de-texte-et-casse)
- [Les encodages](#les-encodages)
- [Collections et déplacements de mémoire](#collections-et-déplacements-de-mémoire)
- [L'écran](#lécran)
- [Ce que SIMD n'améliore pas](#ce-que-simd-naméliore-pas)

---

## Recherche et remplacement de texte

`InStr`, `StrReplace`, `StrSplit` (et le `find` des extensions `ks`) passent
tous par `find_in_sense` (`crates/ahk/src/builtins.rs`). Dans le sens sensible
à la casse c'est `text.find(needle)` — la recherche de sous-chaîne à deux
directions de la bibliothèque standard, dont la comparaison d'octets interne
est le balayage vectorisé de style `memchr` de `core`. Sur une base SIMD ce
balayage lit 16/32 octets à la fois au lieu d'un, donc c'est sur un long texte
où le motif est rare que le gain se voit.

Les sens insensibles à la casse passent par `find_ignoring_case`, une boucle de
repli et de comparaison sur le texte. C'est une boucle que le vectoriseur peut
élargir pour les plages ASCII, mais le repli branche sur la casse de chaque
caractère, donc le gain est plus petit que celui du chemin sensible.

`StrReplace` répète la recherche sur le reste du texte une fois par
remplacement, donc il hérite du gain de la recherche multiplié par le nombre
de correspondances.

## Analyse de texte et casse

`StrLen`, `Trim`, `LTrim`/`RTrim`, `StrLower`/`StrUpper` et la découpe de
`StrSplit` sont des balayages sur les caractères ou les octets d'une chaîne
(`crates/ahk/src/builtins.rs`). Le test d'espace de `Trim` et le repli de casse
ASCII sont des prédicats d'octets que le vectoriseur élargit ; le comptage de
`StrLen` sur une chaîne UTF-8 est une boucle de décodage qui s'élargit sur les
plages ASCII (un octet par caractère) et retombe en scalaire sur les séquences
multi-octets.

## Les encodages

Les conversions UTF-8 ↔ UTF-16 (`crates/ahk/src/text16.rs`, et l'encodage et le
décodage de la couche de fichiers dans `crates/ahk/src/files.rs`) sont des
boucles sur des unités de code. Le chemin rapide ASCII — une plage d'unités
sous 0x80 — est une copie avec élargissement ou rétrécissement que le
vectoriseur transforme en instruction de compactage ou de décompactage, donc
lire et écrire un fichier majoritairement ASCII est là où une construction SIMD
paie. La gestion des substituts de `text16.rs` (la zone à usage privé qui
représente un substitut isolé) est une branche par unité et reste scalaire.

## Collections et déplacements de mémoire

`Array.Clone`, la tranche d'un `Array`, `Join`, et la croissance des tables
`Array`/`Map` déplacent des vecteurs de `Value` avec `memcpy`/`memmove`, qui
sont du SIMD sur toute base qui vaut d'être nommée. `Sort`
(`crates/ahk/src/builtins.rs`) est un tri par comparaison : les comparaisons
elles-mêmes sont scalaires, mais les déplacements des éléments et l'extraction
de la clé de tri (un texte ou un nombre par élément) utilisent les
déplacements vectorisés et les balayages de texte ci-dessus. La `Map` est un
`BTreeMap`, donc ses recherches sont des arbres de comparaison, pas un hachage
SIMD.

## L'écran

`PixelSearch` et `PixelGetColor` lisent le tampon de capture et comparent des
pixels (`crates/ahk/src/pictures.rs` et l'écran du bureau). Une recherche sur
une région est une comparaison par pixel contre une couleur cible avec une
variation — une boucle sur le tampon que le vectoriseur élargit, donc une
grande région avec une variation serrée est le cas SIMD de l'écran. La capture
elle-même est celle de la machine (`grim`, `XGetImage`, `BitBlt`), pas celle de
l'arbre, et les drapeaux ne la changent pas.

## Ce que SIMD n'améliore pas

Honnêteté sur le reste :

- **L'interpréteur.** La répartition d'une instruction, l'analyse, l'évaluation
  d'une expression sont des parcours d'arbre à branches, pas des boucles
  parallèles sur les données. Une construction SIMD ne rend pas plus rapide un
  script de beaucoup de petites instructions.
- **Les maths scalaires.** `Abs`, `Floor`, `Ceil`, `Round`, `Mod`, `Sqrt`,
  `Sin`, `Cos`, `Log`, `Exp` (`crates/ahk/src/math.rs`) agissent sur un nombre
  à la fois ; les transcendantes sont des appels à libm. Il n'y a pas de maths
  de tableau à vectoriser, donc le gain est nul sauf si un script les alimente
  dans une boucle serrée que le vectoriseur voit.
- **Les recherches dans `Map`.** Un `BTreeMap` est un arbre de comparaisons ;
  pas de hachage, pas de SIMD.
- **Le nombre → texte de `Format`.** L'extraction des chiffres de
  `format_integer`/`format_float` (`crates/ahk/src/builtins.rs`,
  `crates/ahk/src/float_text.rs`) est une courte boucle scalaire par nombre ;
  la largeur d'un seul nombre est trop petite pour vectoriser.
- **Tout ce qui est chargé d'astral.** Une boucle sur `char` est une boucle sur
  des points de code de quatre octets ; les astuces d'octets du vectoriseur
  s'appliquent au chemin rapide ASCII, pas à une chaîne d'emoji.

Donc la construction SIMD est un gain pour les scripts qui déplacent beaucoup
d'octets — du texte long recherché ou remplacé, des fichiers surtout ASCII lus
ou écrits, de grands tableaux copiés ou triés, de grandes régions de pixels —
et un non-effet pour les scripts qui sont surtout du flux de contrôle et de
l'arithmétique scalaire. La tâche `simd` de la CI construit et teste les bases
pour qu'une régression dans l'un de ces chemins soit attrapée ; elle ne
revendique pas une accélération que la boucle ne peut pas donner.

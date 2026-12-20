# Installer ahk sur Windows

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: Français


> **Pages liées :** [guide de la plateforme Windows](../../platforms/windows.md) · [portail des plateformes](../../platforms.md) · [Windows hérité (XP/7)](../../windows-legacy.md) · Autres systèmes : [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Guide d'installation pas à pas pour Windows (Windows 10/11 x64, Windows 11
ARM64, Windows 32 bits et Windows XP hérité).

- [Quel fichier de version choisir](#quel-fichier-de-version-choisir)
- [Option 1 : Winget](#option-1--winget)
- [Option 2 : Scoop](#option-2--scoop)
- [Option 3 : archive ZIP portable](#option-3--archive-zip-portable)
- [Vérifier que ça marche](#vérifier-que-ça-marche)
- [Mettre à jour et désinstaller](#mettre-à-jour-et-désinstaller)
- [Quand quelque chose ne va pas](#quand-quelque-chose-ne-va-pas)

---

## Quel fichier de version choisir

Vérifiez votre architecture dans PowerShell :

```powershell
$env:PROCESSOR_ARCHITECTURE
```

Téléchargez le ZIP correspondant (et sa somme de contrôle `.sha256`) depuis la
[dernière version](https://github.com/danalec/ahk/releases/latest) :

| Votre Windows | Archive de version | Remarques |
|---|---|---|
| Windows 10 / 11 (x86_64, 64 bits) | `ahk-v0.9.15-x86_64-windows.zip` | Lie le runtime C statiquement ; fonctionne sur un Windows 10/11 propre, sans VC++ Redistributable |
| Windows 11 sur ARM (Snapdragon / ARM64) | `ahk-v0.9.15-aarch64-windows.zip` | Binaire ARM64 natif avec CRT statique ; `DllCall` est refusé jusqu'à ce qu'un trampoline ARM64 soit ajouté |
| Windows 32 bits (XP SP3 à Windows 10 32 bits) | `ahk-v0.9.15-i686-windows-xp.zip` | Construit pour le plancher d'imports de XP SP3 ; fonctionne sur tout Windows 32 ou 64 bits |
| Windows XP x64 SP2 | `ahk-v0.9.15-x86_64-windows-xp.zip` | Construit pour le plancher d'imports de XP x64 SP2 (voir [windows-legacy.md](../../windows-legacy.md)) |

`0.9.15` est la version de la publication sur laquelle cette page a été
écrite ; remplacez-la par le numéro de version plus récent des publications
ultérieures.

---

## Option 1 : Winget

Ouvrez PowerShell ou Windows Terminal et exécutez :

```powershell
winget install danalec.ahk
```

Pour mettre à jour plus tard : `winget upgrade danalec.ahk`.
Pour désinstaller : `winget uninstall danalec.ahk`.

---

## Option 2 : Scoop

Si vous utilisez [Scoop](https://scoop.sh) :

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

Pour mettre à jour plus tard : `scoop update ahk`.
Pour désinstaller : `scoop uninstall ahk`.

---

## Option 3 : archive ZIP portable

1. **Téléchargez le ZIP et son fichier `.sha256`** depuis la
   [dernière version](https://github.com/danalec/ahk/releases/latest), ou via
   PowerShell (exemple pour x64) :

   ```powershell
   $ver = "0.9.15"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **Vérifiez la somme de contrôle SHA-256** :

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **Extrayez dans un dossier permanent** (par exemple `%LOCALAPPDATA%\Programs\ahk`) :

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   L'exécutable se trouve dans le sous-dossier extrait (par exemple
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.15-x86_64-windows\ahk.exe`). Vous pouvez
   déplacer `ahk.exe`, `README.md` et `LICENSE` directement dans `$dest`.

4. **Ajoutez `$dest` à votre `PATH` d'utilisateur** (ouvrez un nouveau terminal
   ensuite) :

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## Vérifier que ça marche

Dans une nouvelle fenêtre PowerShell ou Invite de commandes :

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

La première commande affiche le compte du résumé de la surface. La seconde
exécute un script v2 d'une ligne et affiche le rapport JSON contenant
`"output":["hello"]`.

Pour exécuter un fichier `.ahk` :

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## Mettre à jour et désinstaller

- **Winget :** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop :** `scoop update ahk` / `scoop uninstall ahk`
- **ZIP portable :** remplacez `ahk.exe` par l'archive de la version plus
  récente, ou supprimez `%LOCALAPPDATA%\Programs\ahk` pour le retirer.

---

## Quand quelque chose ne va pas

- **Windows SmartScreen affiche « Windows a protégé votre PC ».** Le binaire
  de la publication n'est pas signé Authenticode. Vérifiez d'abord la somme de
  contrôle `.sha256`, puis cliquez sur **Informations complémentaires →
  Exécuter quand même** (ou exécutez `Unblock-File .\ahk.exe` dans
  PowerShell).
- **`ahk` n'est pas reconnu comme commande interne ou externe.** Fermez et
  rouvrez votre terminal pour que le `PATH` d'utilisateur mis à jour prenne
  effet, ou vérifiez que `ahk.exe` se trouve directement dans le dossier
  ajouté au `PATH`.
- **`DllCall` échoue sur Windows 11 ARM64.** Les trampolines ARM64 natifs de
  `DllCall` ne sont pas encore implémentés ; toutes les autres capacités de
  Windows (GUI, fenêtres, saisie, raccourcis clavier, COM, registre, fichiers)
  fonctionnent nativement. Si vous avez besoin de `DllCall` sur ARM64
  aujourd'hui, utilisez l'archive `x86_64-windows` sous l'émulation x64
  intégrée de Windows 11.
- **Exécution sous Windows XP ou Windows 7.** Voir [windows-legacy.md](../../windows-legacy.md)
  pour le plancher d'imports mesuré et les détails des cibles.

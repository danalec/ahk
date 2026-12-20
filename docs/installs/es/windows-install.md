# Instalación de ahk en Windows

| [English](../windows-install.md) | [Español](windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: Español


> **Páginas relacionadas:** [Guía de la plataforma Windows](../../platforms/windows.md) · [Portal de plataformas](../../platforms.md) · [Windows heredado (XP/7)](../../windows-legacy.md) · Otros sistemas: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Guía de instalación paso a paso para Windows (Windows 10/11 x64, Windows 11
ARM64, Windows de 32 bits y el Windows XP heredado).

- [Qué archivo de la versión elegir](#qué-archivo-de-la-versión-elegir)
- [Opción 1: Winget](#opción-1-winget)
- [Opción 2: Scoop](#opción-2-scoop)
- [Opción 3: El archivo ZIP portable](#opción-3-el-archivo-zip-portable)
- [Comprobar que funciona](#comprobar-que-funciona)
- [Actualizar y desinstalar](#actualizar-y-desinstalar)
- [Cuando algo va mal](#cuando-algo-va-mal)

---

## Qué archivo de la versión elegir

Comprueba tu arquitectura en PowerShell:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

Descarga el ZIP que corresponda (y su suma de comprobación `.sha256`) de la
[última versión](https://github.com/danalec/ahk/releases/latest):

| Tu Windows | Archivo de la versión | Notas |
|---|---|---|
| Windows 10 / 11 (x86_64 de 64 bits) | `ahk-v0.9.15-x86_64-windows.zip` | Enlaza el runtime de C de forma estática; se ejecuta en un Windows 10/11 limpio sin VC++ Redistributable |
| Windows 11 en ARM (Snapdragon / ARM64) | `ahk-v0.9.15-aarch64-windows.zip` | Binario ARM64 nativo con CRT estático; `DllCall` se rechaza hasta que se añada un trampolín ARM64 |
| Windows de 32 bits (desde XP SP3 hasta Windows 10 de 32 bits) | `ahk-v0.9.15-i686-windows-xp.zip` | Compilado para el mínimo de importaciones de XP SP3; se ejecuta en cualquier Windows de 32 o de 64 bits |
| Windows XP x64 SP2 | `ahk-v0.9.15-x86_64-windows-xp.zip` | Compilado para el mínimo de importaciones de XP x64 SP2 (consulta [windows-legacy.md](../../windows-legacy.md)) |

`0.9.15` es la versión con la que se escribió esta página; en las versiones
posteriores, sustitúyela por el número de versión más reciente.

---

## Opción 1: Winget

Abre PowerShell o Windows Terminal y ejecuta:

```powershell
winget install danalec.ahk
```

Para actualizar más adelante: `winget upgrade danalec.ahk`.
Para desinstalar: `winget uninstall danalec.ahk`.

---

## Opción 2: Scoop

Si usas [Scoop](https://scoop.sh):

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

Para actualizar más adelante: `scoop update ahk`.
Para desinstalar: `scoop uninstall ahk`.

---

## Opción 3: El archivo ZIP portable

1. **Descarga el ZIP y su archivo `.sha256`** de la
   [última versión](https://github.com/danalec/ahk/releases/latest), o con
   PowerShell (ejemplo para x64):

   ```powershell
   $ver = "0.9.15"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **Verifica la suma de comprobación SHA-256**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **Extrae en una carpeta permanente** (por ejemplo `%LOCALAPPDATA%\Programs\ahk`):

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   El ejecutable está dentro de la subcarpeta extraída (por ejemplo
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.15-x86_64-windows\ahk.exe`). Puedes
   mover `ahk.exe`, `README.md` y `LICENSE` directamente a `$dest`.

4. **Añade `$dest` a tu `PATH` de usuario** (abre un terminal nuevo después):

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## Comprobar que funciona

En una ventana nueva de PowerShell o del Símbolo del sistema:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

El primer comando imprime el recuento del resumen de la superficie. El segundo
ejecuta un script v2 de una línea e imprime el informe JSON que contiene
`"output":["hello"]`.

Para ejecutar un archivo `.ahk`:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## Actualizar y desinstalar

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **ZIP portable:** reemplaza `ahk.exe` por el archivo de la versión más
  reciente, o borra `%LOCALAPPDATA%\Programs\ahk` para quitarlo.

---

## Cuando algo va mal

- **Windows SmartScreen avisa de que “Windows protegió tu PC”.** El binario de
  la versión publicada no está firmado con Authenticode. Verifica primero la
  suma de comprobación `.sha256` y luego haz clic en **Más información → Ejecutar
  de todas formas** (o ejecuta `Unblock-File .\ahk.exe` en PowerShell).
- **`ahk` no se reconoce como un comando interno o externo.** Cierra y vuelve a
  abrir el terminal para que el `PATH` de usuario actualizado surta efecto, o
  confirma que `ahk.exe` está directamente dentro de la carpeta añadida al
  `PATH`.
- **`DllCall` falla en Windows 11 ARM64.** Los trampolines nativos de `DllCall`
  para ARM64 todavía no están implementados; el resto de capacidades de Windows
  (GUI, ventanas, entrada, atajos, COM, registro, archivos) se ejecutan de forma
  nativa. Si necesitas `DllCall` en ARM64 hoy, usa el archivo `x86_64-windows`
  bajo la emulación x64 integrada de Windows 11.
- **Se ejecuta en Windows XP o Windows 7.** Consulta
  [windows-legacy.md](../../windows-legacy.md) para el mínimo de importaciones
  medido y los detalles de los destinos.

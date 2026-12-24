# Instalando o ahk no Windows

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: Português (Brasil)


> **Páginas relacionadas:** [Guia da plataforma Windows](../../platforms/windows.md) · [Portal das plataformas](../../platforms.md) · [Windows legado (XP/7)](../../windows-legacy.md) · Outros sistemas: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Guia de instalação passo a passo para Windows (Windows 10/11 x64, Windows 11
ARM64, Windows de 32 bits e Windows XP legado).

- [Qual arquivo da versão escolher](#qual-arquivo-da-versão-escolher)
- [Opção 1: Winget](#opção-1-winget)
- [Opção 2: Scoop](#opção-2-scoop)
- [Opção 3: Arquivo ZIP portátil](#opção-3-arquivo-zip-portátil)
- [Verificar se funciona](#verificar-se-funciona)
- [Atualizar e remover](#atualizar-e-remover)
- [Quando algo dá errado](#quando-algo-dá-errado)

---

## Qual arquivo da versão escolher

Verifique a sua arquitetura no PowerShell:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

Baixe o ZIP correspondente (e o checksum `.sha256` dele) do
[último release](https://github.com/danalec/ahk/releases/latest):

| Seu Windows | Arquivo da versão | Observações |
|---|---|---|
| Windows 10 / 11 (x86_64 de 64 bits) | `ahk-v0.9.16-x86_64-windows.zip` | Liga estaticamente o runtime do C; roda em um Windows 10/11 limpo sem o VC++ Redistributable |
| Windows 11 em ARM (Snapdragon / ARM64) | `ahk-v0.9.16-aarch64-windows.zip` | Binário ARM64 nativo com CRT estático; `DllCall` é recusado até que um trampoline ARM64 seja adicionado |
| Windows de 32 bits (do XP SP3 ao Windows 10 de 32 bits) | `ahk-v0.9.16-i686-windows-xp.zip` | Compilado para o piso de importações do XP SP3; roda em qualquer Windows de 32 ou 64 bits |
| Windows XP x64 SP2 | `ahk-v0.9.16-x86_64-windows-xp.zip` | Compilado para o piso de importações do XP x64 SP2 (veja [windows-legacy.md](../../windows-legacy.md)) |

`0.9.16` é a versão em relação à qual esta página foi escrita; substitua-a
pelo número da versão mais nova nas versões posteriores.

---

## Opção 1: Winget

Abra o PowerShell ou o Windows Terminal e execute:

```powershell
winget install danalec.ahk
```

Para atualizar depois: `winget upgrade danalec.ahk`.
Para desinstalar: `winget uninstall danalec.ahk`.

---

## Opção 2: Scoop

Se você usa o [Scoop](https://scoop.sh):

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

Para atualizar depois: `scoop update ahk`.
Para desinstalar: `scoop uninstall ahk`.

---

## Opção 3: Arquivo ZIP portátil

1. **Baixe o ZIP e o arquivo `.sha256` dele** do
   [último release](https://github.com/danalec/ahk/releases/latest), ou via
   PowerShell (exemplo para x64):

   ```powershell
   $ver = "0.9.16"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **Verifique o checksum SHA-256**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **Extraia para uma pasta permanente** (por exemplo,
   `%LOCALAPPDATA%\Programs\ahk`):

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   O executável está dentro da subpasta extraída (por exemplo,
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.16-x86_64-windows\ahk.exe`). Você pode
   mover `ahk.exe`, `README.md` e `LICENSE` diretamente para `$dest`.

4. **Adicione `$dest` ao seu `PATH` de usuário** (abra um novo terminal
   depois):

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## Verificar se funciona

Em uma nova janela do PowerShell ou do Prompt de Comando:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

O primeiro comando imprime a contagem do resumo da superfície. O segundo
executa um script v2 de uma linha e imprime o relatório JSON que contém
`"output":["hello"]`.

Para executar um arquivo `.ahk`:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## Atualizar e remover

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **ZIP portátil:** substitua `ahk.exe` pelo arquivo da versão mais nova, ou
  apague `%LOCALAPPDATA%\Programs\ahk` para removê-lo.

---

## Quando algo dá errado

- **O Windows SmartScreen avisa "O Windows protegeu o seu PC".** O binário da
  versão não é assinado com Authenticode. Verifique o checksum `.sha256`
  primeiro, depois clique em **Mais informações → Executar assim mesmo** (ou
  execute `Unblock-File .\ahk.exe` no PowerShell).
- **`ahk` não é reconhecido como um comando interno ou externo.** Feche e
  reabra o seu terminal para que o `PATH` de usuário atualizado tenha efeito,
  ou confirme que `ahk.exe` está diretamente dentro da pasta adicionada ao
  `PATH`.
- **`DllCall` falha no Windows 11 ARM64.** Os trampolines nativos de `DllCall`
  para ARM64 ainda não estão implementados; todas as outras capacidades do
  Windows (GUI, janelas, entrada, hotkeys, COM, registro, arquivos) rodam
  nativamente. Se você precisa de `DllCall` em ARM64 hoje, use o arquivo
  `x86_64-windows` sob a emulação x64 embutida do Windows 11.
- **Executando no Windows XP ou Windows 7.** Veja [windows-legacy.md](../../windows-legacy.md)
  para o piso de importações medido e os detalhes dos alvos.

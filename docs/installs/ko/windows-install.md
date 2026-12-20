# Windows에서 ahk 설치

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](windows-install.md) |

Language: 한국어


> **관련 페이지:** [Windows 플랫폼 안내](../../platforms/windows.md) · [플랫폼 포털](../../platforms.md) · [Windows 레거시 (XP/7)](../../windows-legacy.md) · 다른 운영체제: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Windows(Windows 10/11 x64, Windows 11 ARM64, 32비트 Windows, 레거시 Windows
XP)용 단계별 설치 안내입니다.

- [어떤 릴리스 파일을 고를지](#어떤-릴리스-파일을-고를지)
- [옵션 1: Winget](#옵션-1-winget)
- [옵션 2: Scoop](#옵션-2-scoop)
- [옵션 3: 포터블 ZIP 아카이브](#옵션-3-포터블-zip-아카이브)
- [동작 확인](#동작-확인)
- [업데이트와 제거](#업데이트와-제거)
- [문제가 생겼을 때](#문제가-생겼을-때)

---

## 어떤 릴리스 파일을 고를지

PowerShell에서 아키텍처를 확인하십시오:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

[최신 릴리스](https://github.com/danalec/ahk/releases/latest)에서 해당하는
ZIP과 그 `.sha256` 체크섬을 내려받으십시오:

| Windows | 릴리스 아카이브 | 참고 |
|---|---|---|
| Windows 10 / 11 (64비트 x86_64) | `ahk-v0.9.15-x86_64-windows.zip` | C 런타임을 정적으로 링크하므로, VC++ 재배포 가능 패키지가 없는 깨끗한 Windows 10/11에서도 실행됩니다 |
| ARM 기반 Windows 11 (Snapdragon / ARM64) | `ahk-v0.9.15-aarch64-windows.zip` | 정적 CRT를 쓰는 네이티브 ARM64 바이너리이며, ARM64 트램펄린이 추가되기 전까지 `DllCall`은 거부됩니다 |
| 32비트 Windows (XP SP3부터 Windows 10 32비트까지) | `ahk-v0.9.15-i686-windows-xp.zip` | XP SP3 임포트 하한에 맞춰 빌드되었으며, 32비트든 64비트든 모든 Windows에서 실행됩니다 |
| Windows XP x64 SP2 | `ahk-v0.9.15-x86_64-windows-xp.zip` | XP x64 SP2 임포트 하한에 맞춰 빌드되었습니다 ([windows-legacy.md](../../windows-legacy.md) 참고) |

`0.9.15`은 이 페이지가 기준으로 삼은 릴리스의 버전입니다. 이후 릴리스에서는
그 자리에 더 새로운 버전 번호를 넣으십시오.

---

## 옵션 1: Winget

PowerShell이나 Windows Terminal을 열고 실행하십시오:

```powershell
winget install danalec.ahk
```

나중에 업그레이드하려면: `winget upgrade danalec.ahk`.
제거하려면: `winget uninstall danalec.ahk`.

---

## 옵션 2: Scoop

[Scoop](https://scoop.sh)을 쓰면:

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

나중에 업그레이드하려면: `scoop update ahk`.
제거하려면: `scoop uninstall ahk`.

---

## 옵션 3: 포터블 ZIP 아카이브

1. **ZIP과 그 `.sha256` 파일을 내려받으십시오**: [최신
   릴리스](https://github.com/danalec/ahk/releases/latest)에서 받거나,
   PowerShell로 받으십시오(x64 예시):

   ```powershell
   $ver = "0.9.15"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **SHA-256 체크섬을 검증하십시오**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **영구 폴더에 압축을 푸십시오** (예: `%LOCALAPPDATA%\Programs\ahk`):

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   실행 파일은 압축을 푼 하위 폴더 안에 있습니다(예:
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.15-x86_64-windows\ahk.exe`). `ahk.exe`,
   `README.md`, `LICENSE`를 `$dest`로 바로 옮겨도 됩니다.

4. **`$dest`를 사용자 `PATH`에 추가하십시오** (이후 새 터미널을 여십시오):

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## 동작 확인

새 PowerShell 또는 명령 프롬프트 창에서:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

첫 명령은 표면 요약 개수를 출력합니다. 둘째 명령은 한 줄짜리 v2 스크립트를
실행해 `"output":["hello"]`가 담긴 JSON 보고서를 출력합니다.

`.ahk` 파일을 실행하려면:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## 업데이트와 제거

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **포터블 ZIP:** `ahk.exe`를 더 새로운 릴리스 아카이브의 것으로 바꾸거나,
  `%LOCALAPPDATA%\Programs\ahk`를 지워 제거하십시오.

---

## 문제가 생겼을 때

- **Windows SmartScreen이 "Windows protected your PC"라는 경고를 띄웁니다.**
  릴리스 바이너리는 Authenticode 서명이 없습니다. 먼저 `.sha256` 체크섬을
  검증한 뒤 **추가 정보 → 그래도 실행**을 클릭하십시오(PowerShell에서
  `Unblock-File .\ahk.exe`를 실행해도 됩니다).
- **`ahk`이 내부 또는 외부 명령으로 인식되지 않습니다.** 갱신된 사용자 `PATH`가
  적용되도록 터미널을 닫았다 다시 여십시오. 또는 `ahk.exe`가 `PATH`에 추가한
  폴더 안에 바로 있는지 확인하십시오.
- **Windows 11 ARM64에서 `DllCall`이 실패합니다.** 네이티브 ARM64 `DllCall`
  트램펄린은 아직 구현되지 않았습니다. 다른 모든 Windows 기능(GUI, 창, 입력,
  핫키, COM, 레지스트리, 파일)은 네이티브로 동작합니다. 지금 ARM64에서
  `DllCall`이 필요하면 Windows 11의 내장 x64 에뮬레이션에서
  `x86_64-windows` 아카이브를 쓰십시오.
- **Windows XP나 Windows 7에서 실행하는 경우.** 측정된 임포트 하한과 대상
  세부 사항은 [windows-legacy.md](../../windows-legacy.md)를 보십시오.

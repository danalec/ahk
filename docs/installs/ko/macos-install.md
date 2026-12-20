# macOS에서 ahk 설치

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](macos-install.md) |

Language: 한국어


> **관련 페이지:** [macOS 플랫폼 안내](../../platforms/macos.md) · [플랫폼 포털](../../platforms.md) · [macOS & FreeBSD 감사](../../freebsd-macos-audit.md) · 다른 운영체제: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

macOS(Apple Silicon `aarch64`, Intel `x86_64`, universal2 바이너리)용 단계별
설치 안내입니다.

- [어떤 릴리스 파일을 고를지](#어떤-릴리스-파일을-고를지)
- [옵션 1: Homebrew](#옵션-1-homebrew)
- [옵션 2: 릴리스 아카이브](#옵션-2-릴리스-아카이브)
- [데스크톱 자동화를 위한 권한](#데스크톱-자동화를-위한-권한)
- [선택 사항: GUI 헬퍼 (PyObjC)](#선택-사항-gui-헬퍼-pyobjc)
- [동작 확인](#동작-확인)
- [업데이트와 제거](#업데이트와-제거)
- [문제가 생겼을 때](#문제가-생겼을-때)

---

## 어떤 릴리스 파일을 고를지

터미널에서 아키텍처를 확인하십시오:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

[최신 릴리스](https://github.com/danalec/ahk/releases/latest)에서 해당하는
아카이브와 그 `.sha256` 체크섬을 내려받으십시오:

| Mac | 릴리스 아카이브 | 최소 macOS |
|---|---|---|
| 모든 Mac (Apple Silicon 또는 Intel) | `ahk-v0.9.15-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64`: M1/M2/M3/M4) | `ahk-v0.9.15-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.15-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.15`은 이 페이지가 기준으로 삼은 릴리스의 버전입니다. 이후 릴리스에서는
그 자리에 더 새로운 버전 번호를 넣으십시오.

---

## 옵션 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

나중에 업그레이드하려면: `brew upgrade ahk`.
제거하려면: `brew uninstall ahk`.

---

## 옵션 2: 릴리스 아카이브

1. **아카이브와 체크섬을 내려받으십시오** (`universal2`를 쓰는 예로, 이것은
   Apple Silicon과 Intel Mac 양쪽에서 네이티브로 실행됩니다):

   ```sh
   VER=0.9.15
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **체크섬을 검증하십시오**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   출력이 `: OK`로 끝나야 합니다.

3. **압축을 풀어 `PATH`에 설치하십시오**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Gatekeeper 격리를 해제하십시오.** 릴리스 바이너리는 Apple Developer ID로
   서명되지 않으므로, 확장 속성을 지울 때까지 macOS가 내려받은 파일을
   격리합니다:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **`~/.local/bin`이 `PATH`에 있는지 확인하십시오** (macOS의 기본 셸인
   `zsh` 기준):

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## 데스크톱 자동화를 위한 권한

순수한 스크립트(파일, 수학, 텍스트, JSON, 정규식)를 실행하는 데는 추가 권한이
필요 없습니다. 키와 클릭을 보내거나, 전역 핫키나 핫스트링을 등록하거나,
`InputHook`을 실행하거나, 다른 애플리케이션의 창을 조회·이동하는 스크립트는
`ahk`를 실행하는 터미널 앱(Terminal, iTerm2, WezTerm 등)에 macOS 개인정보
보호 권한이 필요합니다:

1. **시스템 설정 → 개인정보 보호 및 보안 → 손쉬운 사용**: 터미널 앱을
   활성화하십시오 (`Send`, `Click`, `WinMove`, `WinActivate`, `ControlGet*`,
   `AXUIElement` 창 조회에 필요).
2. **시스템 설정 → 개인정보 보호 및 보안 → 입력 모니터링**: 터미널 앱을
   활성화하십시오 (`CGEventTap` 핫스트링과 실시간 `InputHook`에 필요).
3. **시스템 설정 → 개인정보 보호 및 보안 → 화면 및 시스템 오디오 녹음**:
   스크립트가 `PixelGetColor`, `PixelSearch`, `ImageSearch`를 쓰면 터미널 앱을
   활성화하십시오.

권한을 부여한 뒤 터미널을 다시 시작하십시오.

---

## 선택 사항: GUI 헬퍼 (PyObjC)

macOS에서 `Gui` 클래스를 쓰는 스크립트는 Python 3와
`pyobjc-framework-Cocoa`로 구동되는 Cocoa 헬퍼
(`crates/ahk-box/helper/ahk-gui-mac.py`)를 사용합니다. 소스에서 빌드하거나
헬퍼를 바이너리 옆에 두는 경우, 가상 환경에 PyObjC를 설치하십시오:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## 동작 확인

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

첫 줄은 표면 요약 개수를 출력하고, 둘째 줄은 한 줄짜리 v2 스크립트를 실행해
`"output":["hello"]`가 담긴 JSON 보고서를 출력합니다.

---

## 업데이트와 제거

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **릴리스 아카이브:** 더 새로운 아카이브를 내려받아 `~/.local/opt/ahk`에
  풀고, `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`를 다시
  실행하십시오. 제거하려면: `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## 문제가 생겼을 때

- **"ahk"은 개발자를 확인할 수 없어 열 수 없습니다.** 이 메시지가 나오면
  `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`를
  실행하십시오.
- **핫키, 핫스트링, `Send`, `WinList`가 실패하거나 창을 하나도 보지
  못합니다.** 시스템 설정에서 터미널에 **손쉬운 사용**과 **입력 모니터링**을
  허용한 뒤, 터미널을 다시 시작하십시오.
- **창 항상 위, 투명도(`WinSetTransparent`), 창 영역(`WinSetRegion`)이
  거부됩니다.** macOS의 손쉬운 사용(`AXUIElement`)은 다른 애플리케이션의
  창에 대해 그러한 속성을 노출하지 않습니다.
  [platforms.md](../../platforms.md)와
  [freebsd-macos-audit.md](../../freebsd-macos-audit.md)를 보십시오.

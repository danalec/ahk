# FreeBSD에서 ahk 설치

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](freebsd-install.md) |

Language: 한국어


> **관련 페이지:** [FreeBSD 플랫폼 안내](../../platforms/freebsd.md) · [플랫폼 포털](../../platforms.md) · [macOS & FreeBSD 감사](../../freebsd-macos-audit.md) · 다른 운영체제: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

FreeBSD(네이티브 X11 백엔드) 설치 안내입니다. FreeBSD는 현재 Cargo로 소스에서
설치하며, FreeBSD용 사전 빌드 릴리스 아카이브는 아직 게시되지 않습니다.

- [1. 의존성 설치](#1-의존성-설치)
- [2. ahk 설치](#2-ahk-설치)
- [3. 선택 사항: 프로세스 메모리를 위한 procfs 마운트](#3-선택-사항-프로세스-메모리를-위한-procfs-마운트)
- [4. 동작 확인](#4-동작-확인)
- [업데이트와 제거](#업데이트와-제거)
- [FreeBSD에서 동작하는 것](#freebsd에서-동작하는-것)

---

## 1. 의존성 설치

Rust 툴체인과, 데스크톱 백엔드가 실행 중에 동적으로 불러오는 X11 런타임
라이브러리를 설치하십시오:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

스크립트가 GTK 헬퍼로 `Gui` 창이나 트레이 아이콘을 열면, Python과 GTK 3
바인딩도 설치하십시오:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(FreeBSD 패키지 브랜치가 더 새로운 기본 Python 버전을 쓰면 `py311-` 접두사를
그에 맞게 조정하십시오.)

---

## 2. ahk 설치

### crates.io에서

```sh
cargo install ahk-cli
```

`~/.cargo/bin`이 `PATH`에 있는지 확인하십시오.

### git 체크아웃에서

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

바이너리는 `target/release/ahk`에 빌드됩니다. GTK GUI/트레이 헬퍼를 쓸
계획이라면 바이너리를 `helper/` 디렉터리(`crates/ahk-box/helper/`)와 함께
복사하십시오:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3. 선택 사항: 프로세스 메모리를 위한 procfs 마운트

`/proc/self/mem`으로 프로세스 메모리를 읽는 스크립트는 `procfs`가 마운트되어
있어야 합니다:

```sh
sudo mount -t procfs proc /proc
```

재부팅 후에도 유지하려면 `/etc/fstab`에 다음을 추가하십시오:

```text
proc /proc procfs rw 0 0
```

---

## 4. 동작 확인

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

첫 줄은 표면 요약 개수를 출력하고, 둘째 줄은 한 줄짜리 v2 스크립트를 실행해
`"output":["hello"]`가 담긴 JSON 보고서를 출력합니다.

---

## 업데이트와 제거

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **수동 설치:** 다시 빌드해 `~/.local/opt/ahk/ahk`를 바꾸거나,
  `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`를 실행하십시오.

---

## FreeBSD에서 동작하는 것

FreeBSD는 네이티브 X11 백엔드를 사용합니다:

- XTEST 키보드와 포인터 입력
- `XGrabKey` 루트 창 핫키
- Xlib 창 목록, 활성화, 기하, 스타일, 메시징
- RandR 1.4/1.5 모니터 열거와 `XGetImage` 화면 캡처
- 네이티브 `dlopen`/`dlsym` (`DllCall`)
- `procfs`가 마운트되어 있을 때의 `/proc/self/mem`

호스트별 전체 내역은 [platforms.md](../../platforms.md),
[freebsd-macos-audit.md](../../freebsd-macos-audit.md),
[capabilities.md](../../capabilities.md)에서 볼 수 있습니다.

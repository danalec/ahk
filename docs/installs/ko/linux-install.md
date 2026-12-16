# Linux에서 ahk 설치

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](linux-install.md) |

Language: 한국어


> **관련 페이지:** [Linux 플랫폼 안내](../../platforms/linux.md) · [플랫폼 포털](../../platforms.md) · [데스크톱 백엔드](../../design/ko/desktop-backend.md) · 다른 운영체제: [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

`ahk` 명령의 Linux 단계별 설치 안내로, 배포판 계열별로 정리했습니다. 여기서
필요한 것은 터미널뿐입니다.

이 페이지의 모든 명령은 여기서 언급한 각 배포판의 깨끗한 시스템에서 릴리스
0.9.10의 패키지로 실행했습니다. 목록은 끝에 있습니다:
[측정한 환경](#측정한-환경).

- [무엇을 설치하는가](#무엇을-설치하는가)
- [0단계: 지금 무엇을 실행 중인지 확인](#0단계-지금-무엇을-실행-중인지-확인)
- [Debian과 Ubuntu: deb 패키지](#debian과-ubuntu-deb-패키지)
- [Linux Mint 단계별 안내: deb 패키지](#linux-mint-단계별-안내-deb-패키지)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: rpm 패키지](#fedora-red-hat-rocky-linux-almalinux-centos-stream-rpm-패키지)
- [openSUSE Leap과 Tumbleweed: rpm 패키지](#opensuse-leap과-tumbleweed-rpm-패키지)
- [Arch Linux, Manjaro, EndeavourOS: AUR](#arch-linux-manjaro-endeavouros-aur)
- [그 밖의 배포판: 포터블 아카이브](#그-밖의-배포판-포터블-아카이브)
- [동작 확인](#동작-확인)
- [업데이트와 제거](#업데이트와-제거)
- [문제가 생겼을 때](#문제가-생겼을-때)
- [측정한 환경](#측정한-환경)

---

## 무엇을 설치하는가

`ahk`은 명령 하나입니다. Windows용 같은 이름의 프로그램이 쓰는 언어인
AutoHotkey의 스크립트를 Linux에서 실행합니다. 스크립트는 타이핑하고, 클릭하고,
화면을 읽고, 핫키를 위해 키보드를 지켜보고, 자체 창을 열 수 있습니다.
[language-guide.md](../../language-guide.md)가 언어이고,
[runner-and-report.md](../../runner-and-report.md)가 그 명령입니다.

배포판의 패키지는 디스크에 네 가지를 놓습니다:

| 항목 | deb 패키지의 위치 | rpm 패키지의 위치 |
|---|---|---|
| `ahk` 명령 | `/usr/bin/ahk`, 바이너리를 가리키는 링크 | 같음 |
| 바이너리, 그리고 스크립트의 창과 트레이를 그리는 두 프로그램 | `/usr/lib/ahk/ahk`와 `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk`와 `/usr/libexec/ahk/helper/` |
| 애플리케이션 메뉴 항목과 아이콘 | `/usr/share/applications/ahk.desktop`과 `/usr/share/icons/hicolor/` | 같음 |
| README와 라이선스 | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/`와 `/usr/share/licenses/ahk/` |

패키지는 또한 스크립트가 데스크톱을 건드릴 때 필요한 라이브러리, 즉 창을 그리는
Python과 GTK, 키보드와 포인터를 위한 X11 라이브러리를 패키지 관리자가
설치하도록 요청합니다. 그래서 창을 여는 스크립트가 설치 직후에 동작합니다.

## 0단계: 지금 무엇을 실행 중인지 확인

터미널을 열고 이 두 줄을 입력하십시오:

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

두 가지 답이 어떤 파일을 내려받을지 결정합니다. 첫째는 배포판의 이름입니다(첫
줄의 답에 있는 `PRETTY_NAME`). 둘째는 프로세서입니다. `x86_64`라고 답하는
머신은 이름에 `x86_64`가 들어간 파일을 받고, `aarch64`라고 답하는 머신(작은 보드와
일부 노트북에 쓰이는 ARM 프로세서)은 `aarch64`가 들어간 파일을 받습니다.

그다음 릴리스 페이지를 여십시오:

https://github.com/danalec/ahk/releases/latest

그리고 **Assets**를 펼치십시오. 배포판이 원하는 파일은 이것입니다:

| 배포판 | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.10-x86_64-linux-gnu.deb` | `ahk-v0.9.10-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.10-x86_64-linux-gnu.rpm` | `ahk-v0.9.10-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | 없음: [Arch 절](#arch-linux-manjaro-endeavouros-aur) 참고 | 없음: [Arch 절](#arch-linux-manjaro-endeavouros-aur) 참고 |
| 그 밖의 배포판 | `ahk-v0.9.10-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.10-aarch64-linux-gnu.tar.gz` |

모든 파일 옆에는 이름이 `.sha256`로 끝나는 두 번째 파일이 있습니다. 첫째 파일의
체크섬이며, 내려받은 파일이 온전한지 확인하는 수단입니다.

`0.9.10`은 이 페이지가 기준으로 삼은 릴리스의 버전입니다. 더 새로운
릴리스에서는 이름에 더 새로운 번호가 들어가며, 아래 명령은 그 번호로 같습니다.

## Debian과 Ubuntu: deb 패키지

지원되는 모든 Debian과 모든 Ubuntu의 패키지입니다. Linux Mint는 바로 다음에
자체 절이 있습니다.

1. **패키지와 그 체크섬을 내려받으십시오**: 릴리스 페이지에서 받거나
   터미널에서 받으십시오:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found`는 그 머신에 `wget`이 없다는 뜻입니다.
   `sudo apt install wget`으로 들여올 수 있습니다. 같은 주소 앞에 `curl -LO`를
   붙이면 `curl`이 있는 머신에서 같은 일을 합니다.

2. **내려받은 것을 확인하십시오.** 두 파일이 있는 폴더에서:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   답은 `ahk-v0.9.10-x86_64-linux-gnu.deb: OK`여야 합니다. 다른 것이 나오면
   게시된 파일이 아니라는 뜻이니 다시 내려받으십시오.

3. **설치하십시오:**

   ```sh
   sudo apt install ./ahk-v0.9.10-x86_64-linux-gnu.deb
   ```

   `sudo`가 비밀번호를 묻습니다. 이름 앞의 `./`는 파일이 저장소가 아니라
   디스크에 있다고 apt에 알려 줍니다. 이것이 없으면 apt는 패키지를 찾을 수
   없다고 말합니다. 그다음 apt는 설치하려는 것(패키지와 권장 라이브러리)을
   보여 주고 계속할지 묻습니다. Enter를 누르십시오.

4. **확인하십시오**, [동작 확인](#동작-확인)에서처럼.

## Linux Mint 단계별 안내: deb 패키지

Linux Mint은 그 아래가 Ubuntu입니다(Linux Mint 22는 Ubuntu 24.04로, Linux
Mint 21은 Ubuntu 22.04로 만들어졌습니다). 그리고 Linux Mint Debian Edition은
Debian입니다. 모두 같은 `.deb`를 받습니다. 패키지는 위 절의 것이고, 달라지는
것은 거기까지 가는 방법입니다. Mint에서는 그 절반이 클릭이기 때문입니다.

Linux Mint은 `x86_64` 프로세서용으로 게시되므로, Mint에서는 이름에 `x86_64`가
들어간 파일입니다.

1. **브라우저에서 내려받으십시오.** Firefox를 열고(화면 아래 패널의 첫
   아이콘) 다음으로 가십시오:

   https://github.com/danalec/ahk/releases/latest

   **Assets**를 펼치고 이 두 이름을 차례로 클릭하십시오:

   ```
   ahk-v0.9.10-x86_64-linux-gnu.deb
   ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   클릭할 때마다 파일 하나가 저장됩니다. 둘 다 내려받기 폴더로 가며,
   브라우저에서 바꾸지 않았다면 그 폴더는 `/home/<your name>/Downloads`입니다.

2. **터미널을 여십시오.** `Ctrl+Alt+T`를 누르거나, 메뉴를 열어
   **Accessories**로 가서 **Terminal**을 클릭하십시오.

3. **내려받기 폴더로 가십시오**:

   ```sh
   cd ~/Downloads
   ```

   `~`는 사용자 폴더, 즉 `/home/<your name>`이므로
   `cd /home/<your name>/Downloads`와 같습니다.

4. **두 파일이 있는지, 내려받은 것이 온전한지 확인하십시오**:

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   첫 줄은 두 파일을 나열합니다. 둘째 줄은
   `ahk-v0.9.10-x86_64-linux-gnu.deb: OK`라고 답해야 합니다. 다른 것이 나오면
   내려받기가 끝나지 않았다는 뜻이며, 페이지에서 파일을 다시 클릭하면
   해결됩니다.

5. **패키지를 설치하십시오**:

   ```sh
   sudo apt install ./ahk-v0.9.10-x86_64-linux-gnu.deb
   ```

   `sudo`가 묻는 비밀번호는 로그인할 때 쓰는 것이며, 입력하는 동안 화면에는
   아무것도 보이지 않습니다. 정상이니 입력하고 Enter를 누르십시오. 그다음
   apt가 설치하려는 것(패키지와 권장 라이브러리)을 나열하고
   `Do you want to continue? [Y/n]`으로 끝납니다. Enter를 누르십시오.

6. **같은 터미널에서 시험해 보십시오**:

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   첫 줄은 러너가 담고 있는 이름의 개수를 세는 한 줄을 출력합니다. 둘째는 한
   줄짜리 스크립트를 실행하고, `"output":["hello"]`가 `MsgBox`의 텍스트인 JSON
   보고서를 출력합니다.

7. **직접 만든 스크립트를 실행하십시오.** 텍스트 편집기를 열어 이 한 줄을
   쓰고, 문서 폴더(`/home/<your name>/Documents`)에 `hello.ahk`로
   저장하십시오:

   ```
   MsgBox "hello from a file"
   ```

   그다음 실행하십시오:

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   화면의 보고서는 `"output":["hello from a file"]`라고 말합니다.

8. **메뉴.** 이제 애플리케이션 메뉴에 `ahk` 항목이 있습니다(메뉴에서 `ahk`를
   검색하십시오). 이것은 명령이 입력되는 스크립트를 기다리는 터미널을 여는데,
   원하는 동작이 아닙니다. 닫고, 위 단계처럼 터미널에서 스크립트를
   실행하십시오.

업데이트하려면 더 새로운 릴리스의 파일로 1단계와 5단계를 다시 하십시오.
제거하려면: `sudo apt remove ahk`.

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: rpm 패키지

Fedora, Red Hat Enterprise Linux 9와 10, Rocky Linux와 AlmaLinux, 그리고
CentOS Stream의 패키지입니다.

1. **패키지와 그 체크섬을 내려받으십시오**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

2. **내려받은 것을 확인하십시오**:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

   답은 `ahk-v0.9.10-x86_64-linux-gnu.rpm: OK`여야 합니다.

3. **설치하십시오**:

   ```sh
   sudo dnf install ./ahk-v0.9.10-x86_64-linux-gnu.rpm
   ```

   `sudo`가 비밀번호를 묻고, `dnf`가 계속할지 묻습니다. `y`를 누르고 Enter를
   누르십시오.

4. **확인하십시오**, [동작 확인](#동작-확인)에서처럼.

패키지는 저장소의 키로 서명되지 않았습니다. `dnf`는 경로로 건네준 패키지를
그것에 대해 묻지 않고 설치합니다. 게시된 파일이 맞는지는 체크섬이 말해 줍니다.

## openSUSE Leap과 Tumbleweed: rpm 패키지

openSUSE는 같은 `.rpm`을 `zypper`로 설치합니다. 세 번째 단계의 두 옵션이 대신
말해 줍니다. `--allow-unsigned-rpm`은 `zypper`가 서명되지 않은 패키지를
거부하기 때문이고, `--recommends`는 `zypper`가 패키지의 권장 사항을 건너뛰도록
설정될 수 있기 때문입니다. 이 패키지가 권장하는 것은 스크립트의 창을 그리는
것입니다.

1. **패키지와 그 체크섬을 내려받으십시오**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

2. **내려받은 것을 확인하십시오**:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

   답은 `ahk-v0.9.10-x86_64-linux-gnu.rpm: OK`여야 합니다.

3. **설치하십시오**:

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.10-x86_64-linux-gnu.rpm
   ```

   `sudo`가 비밀번호를 묻고, `zypper`가 요약(패키지, 그리고 그중에서도
   스크립트의 창을 그리는 GTK 포함 Python)을 보여 주고 계속할지 묻습니다.
   `y`를 누르고 Enter를 누르십시오.

4. **확인하십시오**, [동작 확인](#동작-확인)에서처럼.

패키지는 저장소의 키로 서명되지 않았고, 그 옵션이 그것을 안다고 말하는
셈입니다. 게시된 파일이 맞는지는 체크섬이 말해 줍니다. `--recommends`는
데스크톱에서는 아무것도 바꾸지 않습니다. 거기서는 권장 사항이 어차피 따라지기
때문입니다. 그것을 끄는 것은 openSUSE의 컨테이너 이미지이며, 이 페이지는 그중
하나에서 측정했습니다.

## Arch Linux, Manjaro, EndeavourOS: AUR

손으로 내려받을 것은 없습니다. 패키지는 Arch User Repository에 `ahk`라는
이름으로 있고, 릴리스의 아카이브를 가져와 설치합니다.

AUR 헬퍼 없이 하는 방법:

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si`가 패키지를 빌드하고 설치합니다. 비밀번호를 묻고, 계속할지도
묻습니다.

이미 AUR 헬퍼를 쓴다면 그 헬퍼의 명령이 같은 패키지를 설치합니다(`yay`라면
`yay -S ahk`, 다른 헬퍼의 명령은 그 헬퍼의 것입니다).

AUR의 패키지는 명령을 `/usr/bin/ahk`에 설치하고, 창과 트레이를 그리는 두
프로그램을 바이너리 옆에 둡니다. 그리고 그것들을 위해 GTK 포함 Python을
권장합니다. 스크립트의 `Gui`에는 둘 다 필요하며,
`sudo pacman -S --needed python-gobject gtk3`가 그것들을 들여옵니다.

AUR의 패키지는 이 페이지보다 한 릴리스 뒤일 수 있습니다. 그 버전은 패키지
페이지에 있습니다:
https://aur.archlinux.org/packages/ahk

## 그 밖의 배포판: 포터블 아카이브

아카이브는 바이너리, 그 `helper/` 폴더, README, 라이선스를 담고 있습니다.
설치된 것이 필요하지도 않고, 무엇도 이것을 설치하지 않습니다. 자신의 폴더에
압축을 풀고 명령을 경로에 링크하면 됩니다. Nix 사용자와 Linux의 Homebrew
사용자에게는 자체 방법이 있으며, README가 그것을 말합니다.

1. **아카이브와 그 체크섬을 내려받으십시오**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **내려받은 것을 확인하십시오**:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **압축을 풀고 명령을 링크하십시오**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.10-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   스크립트의 창과 트레이를 그리는 두 프로그램은 바이너리 옆인
   `~/.local/opt/ahk/helper/`에 있고, 러너가 거기서 그것들을 찾습니다. 폴더를
   온전히 두고, 바이너리를 옮기지 말고 링크하십시오.

4. **명령이 경로에 있는지 확인하십시오.** 대부분의 배포판은 다음 로그인 때
   `~/.local/bin`을 경로에 넣습니다. 지금 열어 둔 터미널에서 쓰려면:

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **확인하십시오**, [동작 확인](#동작-확인)에서처럼.

## 동작 확인

터미널에서:

```sh
ahk --surface | tail -n 1
```

러너가 담고 있는 언어의 이름 개수를 세는 한 줄을 출력하며, 바이너리가 자신의
머신에서 실행된다는 증거입니다.

그다음 한 줄짜리 스크립트를 실행하십시오:

```sh
echo 'MsgBox "hello"' | ahk
```

따옴표 사이의 텍스트가 스크립트로 들어가고, 러너는 화면에 JSON 보고서로
답합니다. 보고서에서 `"output":["hello"]`는 스크립트가 `MsgBox`로 쓴
텍스트입니다. 명령이 AutoHotkey 스크립트를 실행했고, 그 보고서가 무슨 일이
있었는지 알려 주는 방식입니다. 나머지를 읽는 방법은
[runner-and-report.md](../../runner-and-report.md)가 말합니다.

어떤 버전이 설치되어 있는지 알려면:

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## 업데이트와 제거

업데이트하려면 더 새로운 릴리스의 패키지를 내려받아 같은 방식으로
설치하십시오. 패키지 관리자가 있던 버전을 바꿉니다.

제거하려면:

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

포터블 아카이브라면 제거는 폴더(`rm -r ~/.local/opt/ahk`)와
링크(`rm ~/.local/bin/ahk`)를 지우는 것입니다.

## 문제가 생겼을 때

**`E: Unable to locate package ./ahk-v0.9.10-...`**, 또는 apt가 패키지를 찾지
못합니다. 파일 이름 앞에 `./`가 빠졌거나, 터미널이 내려받은 폴더에 있지 않은
것입니다(브라우저에서 받았다면 `cd ~/Downloads`).

**`package architecture (amd64) does not match system (arm64)`**, 또는 그 반대의
경우입니다. 파일이 다른 종류의 프로세서용입니다. `uname -m`이 무엇이라고
답하는지 보고, 그 단어가 이름에 들어간 파일을 받으십시오.

**`nothing provides glibc >= 2.31 needed by ahk`**, 또는 `dpkg`가 패키지가
`libc6 (>= 2.31)`에 의존하며 설치되지 않을 것이라고 말합니다. 시스템이
바이너리보다 오래된 것입니다. 아직 지원되는 모든 릴리스는 필요한 glibc를 담고
있고, 더 오래된 것은 담고 있지 않습니다. 그런 시스템에서는 README가 말하듯
Nix와 소스에서 빌드하는 방법이 있습니다.

포터블 아카이브를 쓴 뒤 **`ahk: command not found`**. `~/.local/bin`이 이
터미널의 경로에 없습니다. `export PATH="$HOME/.local/bin:$PATH"` 줄이 그것을
넣어 주고, 대부분의 배포판에서는 새 로그인이 해 줍니다.

**창을 여는 스크립트가 `the window helper stopped answering`으로 멈춥니다.**
러너는 창을 그리는 프로그램을 찾았지만, 그 프로그램이 계속할 수 없었습니다.
그래픽 세션이 없거나(`ssh` 너머의 터미널, 또는 데스크톱이 없는 머신), 그
프로그램을 구성하는 라이브러리가 설치되지 않은 것입니다. 두 번째는 Python과
GTK 패키지로 해결됩니다:

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.10-x86_64-linux-gnu.rpm   # openSUSE
```

openSUSE에서는 명령이 다시 설치입니다. `--recommends`와 함께면 GTK 포함 Python
패키지를 들여오며, 그 이름은 릴리스의 Python 버전에 따라 바뀝니다(측정 당시
Leap 16.1과 Tumbleweed에서 `python313-gobject`). 그리고 Python이 찾는 GTK
파일(`typelib-1_0-Gtk-3_0`)도 들여옵니다.

**스크립트가 `a window is a Windows window, and this desktop does not make one`으로
멈춥니다.** 바이너리가 혼자입니다. 옆에 있어야 할 `helper/` 폴더가 없는데,
이는 바이너리만 아카이브에서 복사해 냈을 때 생깁니다. 패키지를 설치하거나,
`helper/` 폴더를 바이너리 옆에 다시 두십시오.

## 측정한 환경

각 패키지를 아래 각 시스템의 깨끗한 컨테이너에 설치하고, 그 안에서 바이너리를
실행했으며, 두 헬퍼가 바이너리 옆에 있는 것을 확인했고, 패키지 관리자가
패키지가 권장하는 것(GTK 포함 Python, Debian 13, Fedora 43, Rocky Linux 10,
openSUSE에서 확인)을 설치했습니다. 그 모두에서 `ahk --surface`의 답은 843개
이름을 세는 줄이었습니다.

| 시스템 | glibc | 패키지 |
|---|---|---|
| Debian 12 (bookworm)와 13 (trixie) | 2.36, 2.41 | deb 패키지 |
| Ubuntu 22.04, 24.04, 25.10, 26.04 | 2.35, 2.39, 2.42, 2.43 | deb 패키지 |
| Linux Mint 22.3 (Mint의 이미지, 그 아래는 Ubuntu 24.04) | 2.39 | deb 패키지 |
| Fedora 43 | 2.42 | rpm 패키지 |
| Rocky Linux 9와 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | rpm 패키지 |
| openSUSE Leap 16.1과 Tumbleweed | 2.40, 2.44 | rpm 패키지 |
| Arch Linux (현재 이미지의 컨테이너) | 2.44 | AUR의 패키지 `ahk` |

Debian 13, Fedora 43, Linux Mint 22.3에서는 이 페이지의 모든 명령을 여기 적힌
그대로 입력했습니다. 내려받기, 체크섬 확인, 설치, `dpkg -l ahk`나 `rpm -q ahk`,
명령에 입력한 스크립트와 파일에서 실행한 스크립트, 그리고 제거까지입니다.
단계는 데스크톱이 없는 터미널에서 했으므로, `ahk --surface`가 답했고, 한 줄짜리
스크립트가 답했고, 창을 그리는 프로그램이 시작되었다가 멈췄습니다(그래픽
세션이 없는 곳에서 그러듯이,
[문제가 생겼을 때](#문제가-생겼을-때)). 창 자체는 이 시스템들 중 어디에서도
그려지지 않았고, Mint 절의 클릭들은 Mint 데스크톱의 것이며, 컨테이너에는 그것이
없습니다.

Arch의 방법은 Arch의 깨끗한 컨테이너에서 AUR에 게시된 패키지로 측정했습니다.
패키지 페이지를 `git clone`하고, `makepkg -si`를 실행했으며, 설치가
`ahk 0.9.10-1`이라고 답했고, 두 헬퍼가 `/usr/lib/ahk` 아래 바이너리 옆에 있는
것을 확인했고, 바이너리가 실행되었습니다. 명령은
[AUR의 위키](https://wiki.archlinux.org/title/Arch_User_Repository)에 있는
것입니다. AUR의 헬퍼(`yay -S ahk`)는 여기서 실행하지 않았고, 패키지가 이름을
밝힌 선택 패키지(`python-gobject`, `gtk3`)는 같은 Arch에서 확인했습니다.
그것들이 있으면 창을 그리는 프로그램이 시작합니다.

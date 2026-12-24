# 데스크톱 백엔드

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](desktop-backend.md) |

Language: 한국어


이 언어는 자체적인 I/O를 하지 않습니다. 스크립트가 머신에 하는 모든 일, 즉 키
입력, 포인터 이동, 픽셀 읽기, 창 보기, 클립보드 읽기, 라이브러리 호출은 하나의
트레이트를 지나고, 그것을 구현하는 크레이트가 `ahk-box`입니다. 이 문서는 그
구현에 관한 것입니다.

짧게 말하면, 그리고 먼저 읽어야 할 것은 이것입니다: **백엔드는 Linux
데스크톱입니다.** 키보드는 uinput 장치이고, 포인터도 uinput 장치이며, 화면은
`grim`으로 읽고, 대화 상자는 `zenity`이며, 소리는 `pactl`입니다. Linux가 아닌
호스트에서도 크레이트는 컴파일되며, 그 동작들 하나하나가 이유로 답합니다.
프리미티브가 커널 장치일 때는 `NotLinux`, 그렇지 않을 때는 프리미티브가 셸로
부르는 프로그램의 실패입니다(`grim failed: sh: line 0: grim: not found`). 틀린
값을 답하지 않고 `false`도 답하지 않습니다. 그 거부는 정직하고 알아 둘 가치가
있지만, 그것은 상자의 답이지 다른 호스트의 스크립트에 대한 답이 아닙니다.
Windows, macOS, FreeBSD에는 각자의 머신에 답하는 네이티브 백엔드가 있습니다
([platforms.md](../../platforms.md)).

파일, 네트워크(`curl`), 네이티브 호출(호스트 자체의 라이브러리)은 데스크톱의
것이 아니라 프로그램의 것입니다. 다른 호스트에서는 네이티브 백엔드가 나머지도
답합니다.

상자는 또한 **GUI와 메뉴**(창의 GTK 헬퍼를 통해), **세션의 객체 모델**(D-Bus, 그
객체는 `DBusObject`이며, Windows에만 있는 `ProgID`를 위한 상자의 게스트),
**X11의 메시징과 이벤트**, 그리고 **프로세스 메모리 읽기**(`/proc/self/mem`)를
담고 있습니다. 이것들은 이 문서의 끝에서 설명합니다.

## 심층 장

- [기능, 입력, 창, 핫키, GUI](../../backend/capabilities.md) — 키보드, 포인터, 화면, 창, 클립보드, 사운드, 대화 상자, 파일, 네트워크, 장치 프로세스, 핫키, X11 메시징/이벤트, GTK GUI/메뉴
- [네이티브 호출, 변수, COM/D-Bus, Wayland/XKB, 메모리](../../backend/native-and-ipc.md) — `DllCall`, Win32 라이브러리 매핑, 머신 및 환경 변수, 네이티브 COM 심과 `DBusObject`, 보편적인 XKB/Wayland/AT-SPI2, `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md)와 [desktop-backend-windows.md](desktop-backend-windows.md) — 네이티브 Windows 백엔드 세부 사항
- [platforms.md](../../platforms.md) — Linux, Windows, macOS, FreeBSD에 걸친 플랫폼 매트릭스

## 열일곱 가지 기능

`ahk::desktop::Desktop`은 열일곱 트레이트의 합이며 자체 메서드가 없습니다.
데스크톱은 자기가 가진 것을 구현하고, 구현하지 않은 메서드는 기본값으로
되돌아갑니다. 기본값의 대부분은 "this desktop cannot ..."(이 데스크톱은 …할 수
없습니다) 같은 문장으로 거부하고, 몇 개는 말하지 않는 머신의 빈 값을 답합니다.

| 트레이트 | 용도 | 상자의 구현 |
| --- | --- | --- |
| `Keyboard` | 텍스트 입력, 키 누르기, 키 누르고 있기, 눌린 키 읽기. | 예, uinput으로. |
| `Pointer` | 클릭, 이동, 버튼 누르고 떼기, 위치 읽기, 속도와 지연 설정. | 예, 절대 좌표 uinput 포인터로. |
| `Screen` | 영역 캡처, 픽셀 읽기, 색 검색, 화면 크기 읽기. | 예, `grim`으로. |
| `WindowsRead` | 창이 활성인지, 창이 있는지, 활성 창의 제목. | 예, 컴포지터를 통해. |
| `WindowsChange` | 창 바꾸기: 이동, 제목 쓰기, 활성화, 닫기. | 예, 컴포지터를 통해. |
| `Processes` | 명령 실행, 프로그램 시작, 환경 변수 읽기와 쓰기. | 예, `sh -c`를 통해. |
| `Files` | 모든 파일, 폴더, ini 작업과 작업 디렉터리. | 예, 파일 시스템에서. |
| `Clipboard` | 클립보드의 텍스트 읽기, 쓰기. | 예, `wl-paste` / `wl-copy` 또는 `xclip` / `xsel`로. |
| `Timers` | 데스크톱이 타이머를 넘겨받는지. | 예 — 그리고 넘겨받지 않습니다. |
| `Hotkeys` | 핫키 등록, 해제, 목록, 어느 것이 발동했는지 묻기. | 예, 키보드를 지켜보며. |
| `Native` | 라이브러리의 함수 호출. | 예, 트램펄린으로. |
| `Com` | 세션의 객체 모델: 다른 프로그램의 객체와 그 멤버. | 예, D-Bus와 v1의 COM 심, 그리고 Windows의 `ProgID`를 위한 게스트로. |
| `Sound` | 볼륨 읽기와 설정, 음소거 읽기와 설정, 파일 재생, 톤 재생. | 예, `pactl`과 `paplay`로. |
| `Machine` | 사용자, 컴퓨터, 셸, 폴더, 버전, 언어, 권한 상승, 비활성 시간. | 예, Linux 머신에서. |
| `Dialogs` | 입력 상자, 파일 선택, 폴더 선택. | 예, `zenity`로. |
| `Network` | 파일 다운로드. | 예, `curl`로. |
| `Pictures` | 그림 로드, 화면에서 그림 찾기. | 예, `png` 크레이트와 `grim`으로. |

창은 하나가 아니라 두 트레이트입니다. `WindowsRead`는 머신에 묻고
`WindowsChange`는 머신에 씁니다. 질문하는 이름과 쓰는 이름은 머신의 같은 능력을
필요로 하지 않으며, 둘 중 하나를 구현한 호스트가 다른 하나까지 구현할 필요는
없습니다. 트레이트 `Windows`는 둘의 합이며 자체 메서드가 없습니다. `Desktop`이
담는 이름이고 호출자들이 아는 이름입니다.

분리 뒤의 설계 결정은 트레이트 자체에 있습니다. 키보드는 있고 포인터는 없는
데스크톱은 포인터에 대해서만 그렇게 말하고, 포인터를 요청하는 스크립트는 왜
가질 수 없는지 듣습니다. 포괄 구현은 없으므로, 새 구현자는 열일곱을 모두
작성하고 컴파일러가 하나도 잊히지 않았는지 확인합니다.

여기서 따라오는 규칙: **머신이 답할 수 없는 질문은 이유와 함께 실패합니다.**
`false`를 답하지 않고 0도 답하지 않습니다. 올바른 창이 앞에 있는지 알 수 없는
스크립트는 멈춰야 합니다. 틀린 창에 타이핑하는 스크립트가 실패하는 스크립트보다
나쁘기 때문입니다.

## 플랫폼 비교

방언의 이름은 모든 플랫폼에서 같습니다. 데스크톱이 유일하게 다른 것이고, 아주
많이 다릅니다.

| 영역 | Linux + Wayland (상자) | Linux + X11 | FreeBSD | macOS | Windows (이 워크스테이션) |
| --- | --- | --- | --- | --- | --- |
| 키보드 | uinput 장치, 나타나는 데 4초 | Xlib을 통한 XTEST, 또는 uinput | Xlib을 통한 XTEST | CoreGraphics 이벤트, 손쉬운 사용 필요 | `SendInput`, `WH_JOURNALPLAYBACK`(`SendPlay`), user32의 `BlockInput` |
| 포인터 | 절대 좌표 uinput 장치 | XTEST, 서버의 포커스를 존중 | XTEST, 서버의 포커스를 존중 | CoreGraphics 이벤트, 손쉬운 사용 필요 | user32의 `SendInput` |
| 화면 | `grim` | Xlib을 통한 `XGetImage` | Xlib을 통한 `XGetImage` | `screencapture`; 크기와 모니터는 CoreGraphics에서 | `BitBlt`와 `GetDIBits` |
| 창 읽기 | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | Xlib toplevel | Xlib toplevel | 목록과 pid는 `CGWindowListCopyWindowInfo`, 텍스트와 컨트롤은 손쉬운 사용의 자식들 | `EnumWindows`와 user32의 조건 |
| 스크립트의 창 | 창의 GTK 헬퍼 | 창의 GTK 헬퍼 | 창의 GTK 헬퍼 | Mac의 헬퍼(`helper/ahk-gui-mac.py`), 상자의 헬퍼와 같은 JSON-lines | user32의 창 |
| 다른 프로그램 창 바꾸기 | 컴포지터의 IPC, 없을 때는 이유 | Xlib toplevel 목록과 EWMH | Xlib toplevel 목록과 EWMH | 손쉬운 사용: `AXPosition`, `AXSize`, `AXTitle`, `AXRaise`, 그리고 닫기와 확대 버튼 | `EnumWindows`와 user32의 조건 |
| 클립보드 | `wl-paste` / `wl-copy` | `xclip`이나 `xsel`, 또는 이유 | `xclip`이나 `xsel` | `pbpaste` / `pbcopy` | user32의 클립보드 |
| 사운드 | `pactl` / `paplay` | 같은 명령 | 마스터와 마이크 볼륨/음소거는 네이티브 `/usr/sbin/mixer`; 재생은 `paplay`/`pw-play`/`play`/`aplay` | CoreAudio, AppleScript 믹서, `afplay` | WASAPI의 엔드포인트 볼륨 |
| 대화 상자 | `zenity` | `zenity` | FreeBSD 포트의 `zenity` / `notify-send` | 선택기는 `osascript`; 메시지 상자는 창의 헬퍼가 스크립트의 아이콘과 함께 그립니다 | 셸의 `IFileDialog` |
| 파일 | 파일 시스템 | 파일 시스템 | 파일 시스템 | 파일 시스템 — 동작 | 파일 시스템 — 동작 |
| 네트워크 | `curl` | `curl` | `curl` | `curl` — 동작 | `curl` — 동작 |
| 핫키 | 지켜보는 `/dev/input/eventN`(핫키, 핫스트링, `EVIOCGRAB` + `/dev/uinput`을 통한 선택적 `InputHook`) | 서버의 X11 키 + `/dev/input/eventN` 선택적 `InputHook` | `XGrabKey` + XInput2(`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) 핫스트링과 훅 키바인딩, `XGrabKeyboard` 선택적 `InputHook` | Carbon `RegisterEventHotKey` + `CGEventTap` 핫스트링과 `InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` `InputHook`과 핫스트링 |
| 네이티브 호출 | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` — 동작, 머신의 트램펄린 사용 | `LoadLibraryW` / `GetProcAddress` — 동작 |
| Windows 라이브러리 | 레이븐 | 레이븐 | 거부: Windows 로더가 없음 | 거부: Windows 로더가 없음 | 직접 호출; 레이븐 없음 |
| 머신 | Linux 머신 | Linux 머신 | 환경 | Unix 머신 | 환경 |
| 그림 | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | 파일은 `png`, 화면은 캡처 |
| 프로세스의 메모리 | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, procfs가 마운트된 경우 | `mach_vm_read_overwrite`와 `mach_vm_write` | `ReadProcessMemory` |
| 객체 모델 | 심, D-Bus, 게스트 | 심, D-Bus, 게스트 | 심과 D-Bus | 애플리케이션의 AppleScript | COM |

백엔드는 같은 열일곱 트레이트의 세 가지 구현입니다:

- `ahk-box::desktop`과 그 형제 모듈에 있는 `LabDesktop`은 uinput/Wayland
  구현입니다. 러너가 기본으로 만드는 것이고, 어디서나 컴파일되며 Linux에서
  동작합니다.
- `ahk-box::x11`의 `X11Desktop`은 X11 구현입니다. Linux와 FreeBSD로 컴파일
  게이트되며, Xlib과 XTEST 심볼이 해석될 때 `AHK_DESKTOP=x11`로 선택됩니다.
  추가적입니다. 선택되었을 때 `desktop.rs`의 어떤 것도 그 동작을 바꾸지 않습니다.
- `ahk-box::windows`의 `WindowsDesktop`은 Windows 구현입니다. Windows로 컴파일
  게이트되며, 러너는 대상만으로 거기서 그것을 만듭니다
  (`crates/ahk-cli/src/main.rs:154-171`). 고르는 스위치는 없습니다. 대신 고를
  Linux 데스크톱이 거기에 없기 때문입니다. 그 계획은
  [`windows-backend.md`](../../windows-backend.md)에 있습니다.

Mac의 데스크톱은 macOS 분기를 더한 상자의 `LabDesktop`입니다. 클립보드, 화면,
대화 상자, 소리 재생, 파일 열기는 시스템의 도구를 지나고, 키보드, 포인터,
모니터는 머신의 CoreGraphics입니다(`ahk-box::macos::desktop`). 사용자가 이벤트를
게시하도록 허용하지 않은 프로세스는 손쉬운 사용 권한의 이름으로 거부하고, 들고
있던 키는 실행이 끝날 때 놓입니다. 세션의 창과 외부 창 컨트롤은
`ahk-box::macos::windows`와 `ahk-box::macos::accessibility`에서 오고,
핫키(Carbon `RegisterEventHotKey`), 핫스트링(`CGEventTap` +
`CGEventKeyboardGetUnicodeString`), 실시간 `InputHook`(`CGEventTap`)은
`ahk-box::macos::hotkeys`에서, 소리는 `ahk-box::macos::sound`에서, 애플리케이션
자동화는 `ahk-box::macos::applescript`에서, 프로세스 메모리는
`mach_vm_read_overwrite`/`mach_vm_write`에서, 스크립트의 GUI와 팝업 메뉴는
PyObjC 헬퍼(`helper/ahk-gui-mac.py`)에서 옵니다. 사용자가 이벤트 게시나 화면
읽기를 허용하지 않은 프로세스는 권한의 이름으로 거부하고, 들고 있던 키, 버튼,
핫키는 실행이 끝날 때 해제됩니다. 외부 창 메시징, 폴더 저장/이름 선택기,
AppleScript의 객체 인터페이스, macOS GUI 헬퍼의 모든 작업(`64/64`, 거부 0)은
이제 구현되어 있습니다. 여전히 머신의 이유로 거부하는 것은 외부 창의
항상 위/알파/영역입니다(Mac의 손쉬운 사용에는 그런 종류의 속성이 없습니다).

FreeBSD의 데스크톱은 `ahk-box::x11`의 `X11Desktop`이고, 거기서
기본입니다(`ahk-box::freebsd`). FreeBSD에는 uinput 장치가 없고, 러너는 키보드가
거부하는 데스크톱에서 시작하지 않습니다. 두 데스크톱은 별개입니다. 공유하는
코드는 `ahk-box::bsd`뿐이며, 두 머신이 실제로 공통으로 가진 데이터 계층의 몇 가지
프리미티브입니다(`ps`에서 뽑는 프로세스 테이블, `sockaddr`의 BSD 배치,
`O_NONBLOCK`의 번호). 그 모듈이 공유의 전부이고, 각 데스크톱이 거기서 무엇을
가져오는지 이름을 밝히므로, 파일 하나를 지우면 둘을 다시 분리할 수 있습니다.

이름은 모든 플랫폼에서 v2의 이름입니다. 이 트리의 데스크톱은 Linux의 것이고,
Windows의 것은 스크립트의 머신이 실행되는 머신의 질문에 답합니다.

FreeBSD는 크레이트가 이름하는 다른 호스트입니다. `/dev/uinput`이 없으므로 X11
백엔드이고 그뿐입니다.

### "실패"의 정확한 의미

호스트가 갖지 못한 기능은 `false`를 답하지 않고 0도 답하지 않습니다. 문장과 함께
`Err`를 답하고, 런타임이 그것을 보고서의 `error`로 바꿉니다. 스크립트는 `try`로
그것을 잡을 수 있고, 클라이언트는 `error`에서 읽습니다.

어떤 호스트에서도 실패가 아닌 것은 답이 진짜로 "아니오"인 질문입니다. 없는 창은
`Absent`이고 `WinExist`는 0을 답하며, 없는 파일은 빈 텍스트입니다. "아니오"와
"알 수 없음"의 차이가 `WindowAnswer` 열거형의 요점 전체이고, Wayland 세션에서
포커스 확인이 창 제목이 아니라 픽셀인 이유입니다.

## 실제 데스크톱 다루기

이 런타임의 스크립트는 사람이 할 일을 합니다:

- 포커스가 있는 곳에 키를 입력하고;
- 실제 포인터를 움직이고 실제 것을 클릭하고;
- 프로그램을 시작할 수 있고, 그 프로그램은 스크립트가 끝난 뒤에도 실행된 채로
  남고;
- 클립보드를 쓸 수 있고, 클립보드는 모든 것과 공유되며;
- 머신의 볼륨을 설정할 수 있고;
- 사용자에게 질문하고 답을 기다릴 수 있습니다.

세 가지 습관이 그것을 안전하게 만듭니다.

**실행하기 전에 스크립트를 읽으십시오.** 샌드박스도 권한 프롬프트도 없습니다.
터미널에 `Send "rm -rf"`를 입력하는 것은 사람이 그것을 입력하는 것입니다. 다른
곳에서 온 스크립트는 먼저 읽어야 할 스크립트입니다.

**비상 정지를 기억하십시오.** 실행은 pid 파일을 통해 외부에서 멈출 수 있고, pid
파일은 [러너와 보고서](../../runner-and-report.md#the-pid-file-and-the-emergency-stop)
에서 설명합니다. `--timeout` 플래그와 단계 레일은 런타임 안의 한계이며, 둘 다
이미 느린 문장을 멈추지는 못합니다.

**포커스를 확인하고, 가정하지 마십시오.** 틀린 창에 타이핑하는 스크립트는
실패하는 스크립트보다 나쁩니다. 데스크톱이 무엇이든 동작하는 세 가지 읽기는
`MouseGetPos`, `PixelGetColor`, `PixelSearch`이며, 컴포지터가 그리는 프레임에서
읽습니다. `WinActive`와 `WinExist`는 창 수준의 질문이고, 포커스를 공개하지 않는
컴포지터에서는 답이 추측이 아니라 이유입니다.

키보드와 포인터의 첫 사용은 각각 4초가 걸립니다. 컴포지터가 장치를 받아들여야
하기 때문입니다. 한 번 클릭하고 픽셀 하나를 읽는 스크립트는 9초가 걸리는
스크립트이고, 그것은 회귀가 아닙니다. 장치가 진짜 장치인 것의 값입니다.

---

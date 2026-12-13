# Windows 머신의 데스크톱

| [English](../desktop-backend-windows.md) | [Español](../es/desktop-backend-windows.md) | [Português (Brasil)](../pt-BR/desktop-backend-windows.md) | [Français](../fr/desktop-backend-windows.md) | [Italiano](../it/desktop-backend-windows.md) | [Polski](../pl/desktop-backend-windows.md) | [Türkçe](../tr/desktop-backend-windows.md) | [Deutsch](../de/desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](../zh/desktop-backend-windows.md) | [繁體中文](../zh-Hant/desktop-backend-windows.md) | [한국어](desktop-backend-windows.md) |

Language: 한국어


Windows 머신의 데스크톱은 `ahk-box` 크레이트의 `crates/ahk-box/src/windows/`
폴더에 있습니다. `ahk-box` 크레이트는 이 트리의 상자입니다. 머신에 답하는
백엔드들이 그 안에 있고, Windows의 것은 실험실의 것(`x11.rs`)과 함께 있습니다.

이 데스크톱은 `ahk` 크레이트의 열일곱 트레이트에 답합니다: `Machine`,
`WindowsRead`, `WindowsChange`, `Keyboard`, `Pointer`, `Screen`, `Processes`,
`Files`, `Clipboard`, `Timers`, `Hotkeys`, `Native`, `Com`, `Sound`, `Dialogs`,
`Network`, `Pictures`. 그것들을 모두 합친 것이 트레이트 `Desktop`이고, 스크립트는
그것을 통해 머신과 대화합니다.

백엔드의 측정은 소스 자체입니다:

```
python scripts/what-windows-refuses.py
```

`ahk` 크레이트의 트레이트들과 Windows 머신의 데스크톱을 읽어, 메서드 중 몇 개가
구현되었고 어느 것이 아닌지 말합니다. 이 트리의 머신에서 나온 답은 **397개 중
391개**입니다.

## 각 기능이 답하는 것

| 기능 | 답하는 것 |
| --- | --- |
| `Machine` | 사용자의 이름, 컴퓨터의 이름, 셸의 이름, 프로그램의 경로, 시스템의 버전, 사용자의 언어, 머신의 폴더들, 프로그램 폴더, Windows 폴더, 드라이브와 그 레이블과 시리얼, 레지스트리, 비활성 시간, 스레드의 번호, 트레이의 아이콘 |
| `Windows` | 창의 제목, 창의 클래스, 위치, 크기, 창 하나의 프로세스, 포커스된 창, 어떤 위치의 창, 창의 활성화 여부, 창의 항상 위 여부, 창의 컨트롤, 스크립트의 창 |
| `Keyboard` | 텍스트 입력, 키 누르기, 키 상태, 락 상태, 락 표시등, 키보드 레이아웃 |
| `Pointer` | 클릭, 버튼, 이동, 포인터의 위치, 커서의 모양, 포인터의 클리핑 |
| `Screen` | 화면 캡처, 픽셀의 색, 화면의 크기, 그 배율, 모니터와 그 작업 영역, 움직이는 창, 머신의 팁 |
| `Processes` | 프로세스의 계통, 프로그램 실행, 프로그램 시작, 스크립트가 글을 쓰는 상태로 실행, 머신의 환경 |
| `Files` | 읽기, 쓰기, 복사, 이동, 삭제, 폴더, 속성, 시간, `.ini`, 파일 목록, 경로, 휴지통, 바로 가기 |
| `Clipboard` | 머신 텍스트의 읽기와 쓰기 |
| `Timers` | 타이머는 이 트리의 것입니다: 데스크톱이 가져가지 않습니다 |
| `Hotkeys` | 키 조합의 등록과 발동한 것들 |
| `Native` | 머신 라이브러리의 함수 호출 |
| `Com` | 머신 레지스트리의 클래스, 그것이 만드는 객체, 그 인터페이스, 그 값, 그리고 그중 하나의 메서드 |
| `Sound` | 비프, 파일 재생, 사운드 장치의 이름, 장치의 볼륨과 음소거 여부; 장치는 머신의 COM입니다 |
| `Dialogs` | 스크립트의 입력 상자; 파일 선택기는 머신의 셸입니다 |
| `Network` | 머신의 주소와 파일 다운로드 |
| `Pictures` | 그림의 로드와 화면에서의 그림 검색 |

## 측정

측정 없는 규칙은 의견입니다. 이것들은 이 트리의 머신에서 한 측정이며, 백엔드의
답이 그것들을 담고 있습니다:

- **머신의 공용 컨트롤이 답하지 않습니다.** 트리 뷰의 클래스는 머신의 것, 즉
  `SysTreeView32`인데 그 메시지가 답하지 않습니다. 머신의 실패 번호는 6입니다.
  리스트 뷰(`SysListView32`)와 탭(`SysTabControl32`)도 마찬가지입니다. 시스템
  라이브러리가 가진 컨트롤, 즉 버튼, 에디트, 리스트 박스, 콤보 박스는 답하며,
  스크립트의 트리는 그것들로 만듭니다.

- **머신은 COM의 클래스를 만듭니다.** 파일 선택기의 클래스는 머신의
  레지스트리에 있고
  (`HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}`), 머신이
  그것을 만듭니다. 저장 선택기도 마찬가지입니다
  (`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`). 이 트리는 오랫동안 둘 다를
  `0x80040154`(REGDB_E_CLASSNOTREG)로 거부했는데, 그 거부는 이 트리의 것이었습니다.
  클래스 번호의 열 번째 바이트가 머신에서는 `0xA1`인데 `0x1A`였습니다. 그 바이트는
  `comdlg32.dll` 자체의 클래스 테이블에서 측정했으며, 거기서 파일 선택기의
  클래스는 네 개 중 첫째입니다.

- **COM의 아파트는 스레드의 것입니다.** 이 트리는 아파트를 프로그램 전체에 대해
  한 번, 객체를 만든 스레드가 아닌 스레드에서 잡았기 때문에
  `0x800401F0`(CO_E_NOTINITIALIZED)으로 거부했습니다. 아파트는 그것을 요청하는
  스레드가 잡으며, `0x800401F0`의 거부는 사라졌습니다(이 트리의 머신에서 측정).

- **프로그램의 아키텍처는 COM 거부의 원인이 아닙니다.** 32비트 프로그램과 64비트
  프로그램은 같은 클래스를 같은 번호로 거부하며, 머신은 C 프로그램에서도, Rust
  프로그램에서도, C# 프로그램에서도 같은 방식으로 거부합니다. 결정하는 것은
  아키텍처가 아니라 클래스의 번호입니다(이 트리의 머신에서 측정).

- **머신은 머신 셸의 클래스를 만듭니다.** 클래스 `CLSID_Shell`
  (`{13709620-C279-11CE-A49E-4445-5354-0000}`, *Shell Automation Service*)은 머신의
  레지스트리에 있고 평범한 프로그램이 그것을 만듭니다. 이 트리는 그 번호의 두
  바이트를 틀리게 담고 있었고(마지막 네 개 중 다섯째와 여섯째가 머신에서는
  `0x53, 0x54`인데 `0x35, 0x40`이었습니다), 머신은 `0x80040154`로 거부했습니다.
  이 트리의 바이트는 레지스트리 키의 *이름*
  (`{13709620-C279-11CE-A49E-444553540000}`)에서 읽은 것이었고, 이름은
  텍스트입니다. 그것의 필사는 이 트리의 일이고, 머신은 진실을 자기 테이블에
  둡니다.

- **셸의 클래스 테이블이 진실이 있는 곳입니다.** 머신의 `shell32.dll`에는 자기가
  제공하는 클래스의 테이블이 있고, 셸의 클래스는 그중 서른네 번째입니다. 머신의
  `DllGetClassObject`를 디컴파일하면(kuna로) 그 테이블을 읽는 방법이 나옵니다. 각
  항목은 자기 번호의 포인터를 `+0x10`에 두고, 비교는 바이트 단위입니다. 서른네
  번째 항목은 `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00`이며, 프로그램이
  자기 번호 대신 테이블의 번호를 넘길 때 머신이 주는 답이 바로 그것입니다.

- **머신의 바로 가기는 머신의 셸이 만듭니다.** 링크의 클래스는 머신의
  `shell32.dll`이 평범한 프로그램에 제공하며, 셸이 만든 파일은 주어진 필드 그대로
  머신이 다시 읽습니다(이 트리의 머신에서 측정).

- **사운드 장치는 머신의 COM이고, 머신에는 재생하는 장치 여섯 개와 녹음하는 장치
  여섯 개가 있습니다**(이 트리의 머신에서 측정). 그 클래스는 *MMDeviceEnumerator
  class*이며(`HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}`),
  머신이 그것을 만듭니다. 장치의 이름은 그 장치의 `PKEY_Device_FriendlyName`
  속성이고("Speakers", "Microphone", "Realtek Digital Output"), 볼륨과 음소거는
  `IAudioEndpointVolume`의 마스터입니다.

- **장치의 개수는 호출자가 주는 자리에서 나옵니다.** `IMMDeviceCollection::GetCount`는
  머신의 번호로 답하고 개수를 호출자의 자리에 씁니다. 이 트리는 개수 자체로
  답하는 메서드처럼 그것을 호출했고, 머신은 개수를 아무 데도 아닌 곳에 썼습니다.
  이 트리는 아무것도 아닌 수를 읽고 체인이 깨졌다고 했습니다(이 트리의 머신에서
  측정).

- **장치의 형식은 v2.0.33의 것입니다.** 빈 이름의 장치는 시스템의 장치이고, 수는
  머신의 모든 장치 목록에서 그 장치의 위치이며, 이름은 그 이름으로 시작하는 첫
  장치입니다. v2의 비교는 접두사 비교이고 대소문자를 가리지 않습니다. 이 형식은
  v2.0.33의 소스(참조 트리의 `source/lib/sound.cpp`)에서 읽었고, 이 트리가 그것을
  따릅니다.

- **여러 장치의 볼륨을 한꺼번에 열면 머신의 소리가 끊깁니다.** 장치 하나의 볼륨은
  사운드 서비스의 일이고, 열두 개를 함께 열면 끊깁니다(이 트리의 머신에서 측정).
  장치는 게으릅니다. 이름은 물을 때 읽고, 볼륨은 물을 때 엽니다.

- **레지스트리의 클래스를 훑는 데 130 ms가 들고, 이 트리는 클래스마다 한 번씩
  훑었습니다.** 클래스의 트리에는 8016개 키가 있습니다. 테스트가 여러 스레드에서
  한꺼번에 여러 번 그것을 요청했고, 머신이 끊겼습니다. 이제 훑기는 잠금 뒤에서 한
  번만 합니다. 첫 조회에 214 ms가 들고 나머지는 나노초가 듭니다(이 트리의
  머신에서 측정).

- **머신이 COM의 객체를 만들고, 클래스는 그 레지스트리의 것입니다.** 클래스는
  `ProgID`이거나 `CLSID`의 텍스트이고, 인터페이스는 `IID`의 텍스트이며,
  스크립트가 말하지 않으면 `IDispatch`입니다. 번호는 머신에서 읽으며 손으로 쓰지
  않습니다(이 트리의 머신에서 측정).

- **실패의 문구는 `FormatMessage`의 것입니다.** v2는 번호와 머신의 문구를 쓰고, 이
  트리도 같은 것을 씁니다. `0x80070057`은 "The parameter is incorrect."(매개변수가
  올바르지 않습니다)이고 `0x80040154`는 "Class not registered"(클래스가 등록되지
  않았습니다)입니다(이 트리의 머신에서 측정).

- **객체의 메서드는 테이블에서의 위치로 호출합니다.** 객체만 받는 메서드는
  `AddRef`이며(테이블의 둘째), 참조 개수로 답합니다(이 트리의 머신에서 측정).

- **사운드 장치의 인터페이스는 포인터이고, 머신에 없으면 0입니다.**
  `SoundGetInterface`는 장치의 `QueryInterface`를 묻고, 머신이 거부하면 그
  `Activate`를 묻습니다. 답은 포인터이고, 없는 인터페이스에 대해서는 0입니다(이
  트리의 머신에서 측정).

- **객체의 클래스와 인터페이스는 머신에서 옵니다.** `ComObjType`은 `Name`과 `IID`를
  위해 `IDispatch`의 타입 정보를 묻고, `Class`와 `CLSID`를 위해 클래스의
  정보(머신의 타입 라이브러리가 주는 것)를 묻습니다(이 트리의 머신에서 측정).
  `Scripting.FileSystemObject`의 객체는 인터페이스
  `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}`와 클래스
  `{0D43FE01-F093-11CF-8940-00A0C9054228}`를 담고 있으며, 둘 다 이 머신
  레지스트리의 번호입니다.

- **객체의 멤버는 머신의 `IDispatch`입니다.** 이름은 `GetIDsOfNames`로, 번호는
  `Invoke`로 갑니다. 인자는 거꾸로, 즉 마지막 것부터 오고, 쓰기는 자기 값을
  마이너스 삼의 `DISPID_PROPERTYPUT`으로 이름 붙입니다. 답은 머신이 남긴
  `VARIANT`이고, 그 메모리는 머신의 것입니다(이 트리의 머신에서 측정:
  `o.readyState`는 4를 주고, `o.async := true`는 1을 돌려주고, `o.loadXML`은 1을
  줍니다). 널 `DISPPARAMS`는 `MSXML2.DOMDocument`를 쓰러뜨립니다. 인자가 없어도
  머신은 진짜 것을 원합니다.

- **객체의 이벤트는 스크립트를 머신의 호출로 데려갑니다.** `ComObjConnect`는
  머신의 타입 라이브러리에서 객체의 클래스를 훑어, 플래그가 기본값이고 소스인
  구현(하나와 둘, 셋)을 고르고, 그 인터페이스 번호의 연결 지점을 찾아 그
  `Advise`에 `sink`를 줍니다. `sink`는 힙에 만든 `IDispatch`이고, 그 `Invoke`는
  이벤트 인터페이스의 타입 정보에서 멤버의 이름을 가져와 이벤트를 큐에 넣습니다.
  데스크톱은 스크립트의 문장 사이와 `Sleep` 안에서 그 큐를 읽습니다. 이 트리의
  머신에서 끝에서 끝까지 측정했습니다. `MSXML2.DOMDocument`의 객체가
  `onreadystatechange`를 `sink`로 발화하고 스크립트의 함수
  `Eonreadystatechange`가 실행됩니다. 연결의 접두사와 멤버의 이름으로 만든
  이름이며, 이벤트의 소스 객체를 매개변수로 받습니다. 머신은 `sink`가 이벤트의
  인터페이스, 타입 개수 하나, 그리고 그 타입의 정보에 답하기를 원합니다.
  그것들을 거부하면 객체는 아무것도 호출하지 않습니다. 이 트리는 테이블의
  메서드를 읽을 때 역참조가 하나 모자랐고(객체의 필드를 메서드의 주소로
  여겼습니다), 머신의 이벤트는 조용히 사라졌습니다.

- **연결의 인터페이스 번호는 헤더의 것이 아니라 이 머신의 것입니다.** 머신의
  레지스트리는 `{B196B283-...}`을 `IProvideClassInfo`, `{B196B284-...}`을
  `IConnectionPointContainer`, `{B196B286-...}`을 `IConnectionPoint`라고 이름
  붙이며, 머신의 객체들은 이 번호에 대한 `QueryInterface`에 답합니다(이 트리의
  머신에서 측정). 이 트리는 그것들을 머신에서 읽습니다. 기억으로 손수 써 두었던
  번호는 다른 계열이었고, 머신이 그것들을 모두 거부했습니다.

- **시스템의 버전**은 `10.0.26300`이고 컴퓨터의 이름은 `RAPHAEL`입니다. 러너가
  머신에 실제로 답합니다.

- **포인터의 속도와 지연은 스크립트의 설정입니다.** `SetDefaultMouseSpeed`와
  `SetMouseDelay`는 v2.0.33 소스의 `g->DefaultMouseSpeed`와 `g->MouseDelay`를
  담고, 이 트리도 같습니다. 이 트리의 머신은 `SendInput`으로 보내고, 소스는
  `SendInput`이 두 설정을 무시한다고 말합니다. "Mouse speed (aSpeed) is ignored
  for SendInput/Play mode: the mouse always moves instantaneously"(마우스
  속도(aSpeed)는 SendInput/Play 모드에서 무시된다: 마우스는 항상 즉시
  이동한다)이고 `DoMouseDelay()`는 "Inserts delay for all modes except
  SendInput, for which it does nothing"(SendInput을 제외한 모든 모드에 지연을
  넣고, SendInput에는 아무것도 하지 않는다)입니다(`source/keyboard_mouse.cpp`).
  이 트리의 머신에서 측정하면 `SetDefaultMouseSpeed(5)`는 `2`로,
  `SetMouseDelay(20)`은 `10`으로 답하며(v2의 기본값), 속도 3의 `MouseMove`는
  곧바로 움직입니다.

- **드라이브의 레이블은 머신이 씁니다.** `DriveSetLabel`은 드라이브 루트의
  `SetVolumeLabelW`이고, 빈 레이블은 텍스트의 널 포인터입니다. 머신이 레이블을
  없애는 방식입니다. 이 트리의 머신에서 측정하면, 없는 드라이브는 자기 문구로
  답합니다. "(3) The system cannot find the path specified."(지정된 경로를 찾을 수
  없습니다)

## 이유를 담은 거부

이 트리의 규칙: 거부는 이유를 담고, 결코 `false`가 아닙니다.

남은 거부는 다섯이며, 각각 무엇이 빠졌는지 말합니다:

- `WindowsRead`의 `control_get_items`와 `control_get_choice`, 그리고
  `WindowsChange`의 `control_choose_index` — 다른 프로그램 창의 목록형 컨트롤이
  항목 대신 빈 것을 답합니다;
- `WindowsChange`의 `menu_add_rtl`과 `menu_show_wait` — 오른쪽에서 왼쪽 메뉴의 그
  두 동작은 아직 작성되지 않았습니다.

조이스틱은 구현되어 있습니다. 그 상태는 `winmm.dll`(`joyGetPosEx`)에서 오고,
`winmm`이 모르는 컨트롤러(최신 것들의 오류 165)는
`XInputGetState`(`xinput1_4.dll`, `xinput1_3.dll`, `xinput9_1_0.dll`)로 읽습니다.
둘 다 아닌 것은 빈 텍스트를 답합니다.

머신의 툴팁, 메일, 드라이브는 구현되어 있습니다. `tooltip_show`는 자체 창을
만들고, `send_mail`은 `TcpStream` 위로 SMTP를 말하며,
`drive_eject`/`lock`/`unlock`/`retract`는 `DeviceIoControl`을 지납니다.

## 하한

- 이 트리의 머신은 Windows 11(버전 `10.0.26300`)입니다.
- CI의 게이트는 워크스페이스 전체를 32비트 Windows(`i686-pc-windows-msvc`)용으로
  빌드하고, Linux 상자의 게이트는 테스트, clippy, 이 트리의 포맷을 실행합니다.
- 러너와 데스크톱의 테스트는 버전 6 공용 컨트롤의 매니페스트를 담고 있습니다.
  옛 것들의 트리 뷰는 옛 언어만 말하고, 스크립트의 텍스트는 넓습니다. 매니페스트는
  `ahk.manifest`에 있고, 러너와 데스크톱의 빌드 스크립트가 그것을 Microsoft의
  링커에 줍니다.

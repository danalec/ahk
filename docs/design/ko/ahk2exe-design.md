# Rust로 직접 컴파일하는 메인라인 `ahk2exe`

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](ahk2exe-design.md) |

Language: 한국어


이 문서는 **메인라인 AutoHotkey(v2.0.33와 v1.1.37.02)**를 위한 Rust 네이티브
`ahk2exe` 컴파일러이자 패키저(`crates/ahk-exe`, `ahk --compile`이나 독립 실행
파일 `ahk2exe`로 호출)의 설계를 규정합니다.

주된 목표는 레거시 `Ahk2Exe.ahk` 스크립트와 외부 `.bin` 스텁 파이프라인을 단일
Rust 툴체인으로 대체하여, Windows, Linux, macOS, FreeBSD에서 메인라인
AutoHotkey 스크립트를 곧바로 독립 네이티브 실행 파일로 컴파일하는 것입니다.
**직접 Rust AOT 컴파일**(`rustc`/`cargo`로 빌드하는, 트리 셰이킹된 네이티브
바이너리)과 **즉시 순수 Rust 패킹**(툴체인이 필요 없는 단일 파일 바이너리)을
모두 지원합니다.

> **범위 메모.** 1절부터 5절까지의 모든 내용은 **메인라인 AutoHotkey v2.0.33과
> v1.1.37.02**(`--dialect=v2`와 `--dialect=v1`, 그리고 `v2.1`과 `ks`)를
> 대상으로 합니다. 선택적인 AHK_H 패킹 확장(`ResDllCreate`, `BinRun`,
> `DynaRun`, `LIB\*.AHK` 임베딩)은
> [§6](#6-공유-pe-인프라와-선택적-ahk_h-확장)에서 간단히 다루며, 같은 PE와
> 프로세스 프리미티브를 재사용하되 메인라인 방언으로 새어 들어가지 않습니다.

---

## 1. 현재 상태와 동기

이 트리에는 이미 최소한의 패키저가
[`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs)에
있습니다. `ahk --compile script.ahk`는 `#Include` 지시문을 해석하고, 실행 중인
`ahk` 실행 파일을 복사하고, 트레일러(`\n;ahk-compiled-script-v1\n` + 이름 +
소스)를 덧붙입니다. 시작할 때 `ahk`는 자기 자신에서 트레일러를 찾아 임베드된
스크립트를 실행합니다.

그 프로토타입은 독립 배포를 증명하지만, 메인라인 `ahk2exe` 사용자가 기대하는
것을 갖추지 못했습니다:

1. **직접 Rust AOT 컴파일이 없습니다** — 컴파일된 모든 바이너리가, 다섯 줄짜리
   헤드리스 유틸리티라 해도 `ahk-cli` 런타임 전체(MCP 서버, Window Spy, 모든
   방언, GUI/COM/FFI/사운드 백엔드)를 담습니다.
2. **`A_IsCompiled` / `FileInstall` 임베딩이 없습니다** — `FileInstall`이
   컴파일된 바이너리에서 묶인 자산을 추출할 수 없고, 컴파일된 실행 파일은 모든
   인자를 `A_Args` / `%1%..%n%`로 넘기지 않고 여전히 러너 CLI 플래그로
   해석합니다.
3. **`;@Ahk2Exe-*` 컴파일러 지시문이 없습니다** — 아이콘(`SetMainIcon`), 버전
   정보(`SetVersion`, `SetDescription`, `SetCompanyName`, `SetCopyright`),
   사용자 리소스(`AddResource`), 매니페스트 옵션(`UpdateManifest`), 서브시스템
   전환(`ConsoleApp`), 조건부 컴파일 블록(`IgnoreBegin`/`IgnoreEnd`)이
   무시됩니다.
4. **네이티브 Windows PE 리소스 주입이 없습니다** — Windows 탐색기 아이콘, 버전
   속성, UAC 매니페스트, `>AUTOHOTKEY SCRIPT<`는 덧붙인 파일 꼬리가 아니라 PE
   `.rsrc` 섹션에 있습니다.

---

## 2. 아키텍처 개요

`crates/ahk-exe`는 **공유 메인라인 프런트엔드**와 **교체 가능한 두 백엔드**(모드
A와 모드 B)로 나뉩니다:

```text
  script.ahk (+ #Include / Lib\ / FileInstall assets / ;@Ahk2Exe-* directives)
                                     │
                                     ▼
  ┌──────────────────────────────────────────────────────────────────────┐
  │                 crates/ahk-exe :: Mainline Frontend                  │
  │  1. Dialect detection (#Requires / --dialect=v2|v1|v2.1|ks)          │
  │  2. Directive scanner (mainline ;@Ahk2Exe-* comments & Ignore blocks)│
  │  3. Static #Include / #IncludeAgain / Lib\ resolver                  │
  │  4. AST parse (crates/ahk::parse_with) & capability analysis         │
  │  5. Static FileInstall & AddResource asset collector                 │
  └───────────────────┬──────────────────────────────┬───────────────────┘
                      │                              │
        --mode=aot    ▼                --mode=pack   ▼
  ┌───────────────────────────────────┐ ┌────────────────────────────────┐
  │  Mode A: Direct Rust AOT Backend  │ │  Mode B: Pure-Rust Packer      │
  │  • Generates tiny Rust main crate │ │  • Zero rustc/cargo required   │
  │  • Tree-shakes Cargo features     │ │  • Copies prebuilt runner stub │
  │    from AST capability graph      │ │  • Windows PE: rewrites .rsrc  │
  │  • Embeds script, FileInstall &   │ │    (>AUTOHOTKEY SCRIPT<, icon, │
  │    resources via include_bytes!   │ │    version info, manifest)     │
  │  • Emits Windows .rc/res + LTO    │ │  • Unix ELF/Mach-O: appends    │
  │  • Invokes cargo/rustc directly   │ │    checksummed Bundle v2 tail  │
  └───────────────────────────────────┘ └────────────────────────────────┘
```

### 모드 선택

| 기준 | 모드 A (`--mode=aot`, 직접 Rust) | 모드 B (`--mode=pack`, 순수 Rust 패킹) |
|---|---|---|
| 필요한 빌드 툴체인 | `rustc` + `cargo` (대상 std/링커) | 없음 (`ahk`가 실행되는 곳이면 어디서나 동작) |
| 빌드 지연 | 수 초(워크스페이스 의존성이 캐시된 경우) | 수 밀리초(50 ms 미만) |
| 바이너리 크기 | 최소(사용한 기능만 + LTO + strip) | 기본 러너 스텁 + 페이로드의 크기 |
| 시작 지연 | 가장 빠름(선택적 사전 컴파일 AST/IR, 쓰지 않는 초기화 없음) | 빠름(임베드된 페이로드를 한 번 읽음) |
| 크로스 컴파일 | 설치된 모든 Rust 대상 트리플 | Windows 기본 스텁만 있으면 Linux/macOS에서 Windows PE `.exe`를 크로스 패킹 |
| 적합한 용도 | 배포용 바이너리, 작은 CLI, 강화된 릴리스 | 즉시 로컬 빌드, Rust 없는 CI, 빠른 반복 |

CLI는 `--mode=aot`를 명시적으로 요청했을 때(또는 `ahk2exe`가 AOT 툴체인 통합으로
빌드되었을 때) 그것을 기본으로 하고, `--mode=pack`을 넘겼거나 Rust 툴체인이 없을
때 `--mode=pack`으로 깔끔히 되돌아갑니다.

---

## 3. 메인라인 프런트엔드 (`crates/ahk-exe`)

### 3.1 CLI 인터페이스 (메인라인 `Ahk2Exe`와 호환)

전통적인 `Ahk2Exe` 스위치와 현대적인 `ahk` 플래그를 모두 받습니다:

- `/in <script.ahk>`(또는 위치 인자 `<script.ahk>`) — 입력 스크립트.
- `/out <target.exe>`(또는 `-o <path>`) — 출력 실행 파일 경로.
- `/icon <app.ico>`(또는 `--icon <path>`) — 주 실행 파일 아이콘.
- `/base <base.exe>`(또는 `/bin <base.bin>`) — 모드 B 패킹용 기본 스텁.
- `/compress 0|1|2` — 페이로드 압축(모드 B 번들 압축 / 선택적 외부 패커 훅.
  `0` = 없음, `1` = 번들 내부 deflate/zlib).
- `/silent [verbose]` — 대화형 대화 상자를 숨기고 진단을 stderr로 출력합니다.
- `--dialect=v2|v1|v2.1|ks` — `#Requires` 자동 감지를 덮어씁니다.
- `--mode=aot|pack` — 직접 Rust AOT 컴파일과 순수 Rust 패킹 중에서 고릅니다.
- `--target=<triple>` — 모드 A의 대상 트리플(또는 모드 B의 일치하는 스텁 조회).
- `--console` — 콘솔 서브시스템을 강제합니다(`;@Ahk2Exe-ConsoleApp`과 같음).

### 3.2 `;@Ahk2Exe-*` 지시문 지원

프런트엔드는 최종 번들링 전에 주석을 스캔하며, 메인라인 AutoHotkey 컴파일러
지시문을 존중합니다:

| 지시문 | `crates/ahk-exe`에서의 메인라인 의미 |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | 컴파일할 때 감싼 줄을 제거합니다(컴파일하지 않은 실행에만 있습니다). |
| `;@Ahk2Exe-Keep` | 컴파일된 출력에서만 다음 줄의 주석을 풉니다. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | 주 `RT_GROUP_ICON` / `RT_ICON`(Windows) 또는 번들 메타데이터(Unix)를 설정합니다. |
| `;@Ahk2Exe-ConsoleApp` | Windows 서브시스템을 `windows`에서 `console`로 바꿉니다(모드 A에서는 `#![windows_subsystem]`을 생략하고, 모드 B에서는 `OptionalHeader.Subsystem`을 `2`에서 `3`으로 바꿉니다). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | 추가 리소스를 `.rsrc`(Windows)와 번들 테이블(크로스 플랫폼)에 임베드합니다. |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Windows `VS_VERSIONINFO`(`RT_VERSION`) 리소스와 컴파일된 메타데이터를 채웁니다. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | `RT_MANIFEST`를 생성하거나 패치합니다(PerMonitorV2 DPI + Common Controls v6 + UAC 실행 수준). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | 기본 스텁(모드 B)이나 대상 아키텍처 힌트(모드 A)를 고릅니다. |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | 버전/경로 지시문을 위한 컴파일 시점 변수 치환(`%U_Name%`). |
| `;@Ahk2Exe-PostExec cmd` | 선택적 빌드 후 명령(옵트인이며, 신뢰할 수 없는 스크립트에서는 `--no-post-exec`으로 비활성화됨). |

### 3.3 `#Include`, 표준 `Lib\`, 정적 `FileInstall`

1. **include 및 라이브러리 번들링**:
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs)를
   확장해 `#Include`, `#IncludeAgain`, 그리고 세 메인라인 AutoHotkey 라이브러리
   폴더(`A_ScriptDir\Lib\`, `My Documents\AutoHotkey\Lib\`, `A_AhkDir\Lib\`)의
   자동 포함 함수를 공식 우선순위대로 인라인하면서, 정확한 런타임 오류 줄
   번호를 위해 `#Include` 줄 맵을 보존합니다.
2. **정적 `FileInstall` 수집**: 파스된 AST(`crates/ahk`)를 순회하며 모든
   `FileInstall(Source, Dest [, Overwrite])` 호출(v2)이나
   `FileInstall, Source, Dest [, Overwrite]` 명령(v1)을 찾습니다. 메인라인
   AutoHotkey 규칙을 따릅니다:
   - `Source`는 컴파일 시점 상수 문자열이어야 합니다(`Source`에 변수가 있으면
     공식 `Ahk2Exe`와 마찬가지로 컴파일 시점 오류로 진단합니다).
   - 고유한 `Source` 경로는 각각 선언한 스크립트의 디렉터리를 기준으로
     해석하고, 컴파일할 때 한 번 읽어, 정규 키 아래 컴파일된 번들에
     저장합니다.

---

## 4. 모드 A: 직접 Rust AOT 컴파일

모드 A는 메인라인 AutoHotkey 스크립트를 곧바로 네이티브 Rust 바이너리로
바꿉니다. `.bin` 스텁을 복사하지 않고, 쓰지 않는 서브시스템을 링크하지도
않습니다.

### 4.1 AST 기반 Cargo 기능 트리 셰이킹

Rust 진입점을 생성하기 전에, 프런트엔드는 파스된 `Vec<Stmt>`에 대해 빠른 정적
패스를 돌려 `CapabilitySet`을 계산합니다:

| `crates/ahk` / `crates/ahk-box`의 기능 플래그 | 스크립트가 다음을 쓸 때 켜짐 |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | 감지된 방언과 일치할 때(기본값: 대상 방언 하나만 컴파일됨). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, 핫키/핫스트링 레이블. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, `NumGet`/`NumPut` 외부 포인터 호출. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | 압축이나 해싱 확장(순수 메인라인 스크립트에서는 꺼짐). |

스크립트가 동적 호출 구문(`%name%(...)`이나 빌트인에 대한 리플렉션)을 쓰면,
분석기는 런타임 동작이 깨지지 않도록 보수적으로 메인라인 방언 표면 전체를
켭니다.

### 4.2 생성되는 Rust 크레이트 배치

모드 A는 사용자의 캐시 폴더 아래에 결정적인 빌드 디렉터리를 만듭니다(컴파일
사이에 Cargo의 증분 아티팩트 캐시를 재사용하므로, 같은 기능 집합의 재빌드는 몇
초 만에 링크됩니다):

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

생성되는 `main.rs`의 핵심 속성:

- **서브시스템 제어**: `;@Ahk2Exe-ConsoleApp`이나 `--console`이 활성화되지
  않았다면 `#![cfg_attr(windows, windows_subsystem = "windows")]`를 내보냅니다.
- **러너 CLI 오버헤드 없음**: `--mcp`, `--spy`, `--surface`, `--compile`,
  `--check`를 건너뛰고, `argv[0]` 뒤의 모든 운영체제 명령줄 인자가 곧바로
  `Runtime::with_args(...)`(`A_Args` / `%1%..%n%`)로 들어갑니다.
- **사전 파스 또는 소스 임베드 스크립트**:
  - **1단계(즉시)**: 전처리된 UTF-8 스크립트 소스를 `include_str!`로(또는 압축
    바이트를 `include_bytes!`로) 임베드하고, 시작할 때 `ahk::parse_with`가 한
    번 파스합니다.
  - **2단계(직렬화된 AST)**: 컴파일할 때 파스된 `Vec<Stmt>`를 조밀한 이진
    블롭으로 직렬화해 `include_bytes!`로 임베드하며, 실행 시 렉싱/파싱 비용을
    없애고 바이너리에 평문 스크립트가 필요 없게 합니다.
  - **3단계(선택적 타입 Rust 로어링)**: 순수하고 부작용이 없는 함수와 촘촘한
    수치/문자열 루프를 `src/lowered.rs`의 Rust `fn`으로 직접 내리고, 동적
    기능(`%var%`, 런타임 평가를 쓰는 클로저, 동적 COM 디스패치)은
    `crates/ahk::Runtime`으로 되돌립니다.
- **릴리스 프로파일**: `opt-level = "z"`(`--opt`로 `"s"`나 `3`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 MSVC SDK 의존성 없이 모드 A에서 Windows 리소스

Windows용으로 빌드할 때(Windows에서 네이티브로, 또는 Linux에서 크로스 컴파일),
`build.rs`는 `rc.exe`나 `windres`를 **요구하지 않습니다**. `crates/ahk-exe`의
순수 Rust 리소스 컴파일러를 사용해(`RT_ICON`, `RT_GROUP_ICON`, `RT_VERSION`,
`RT_MANIFEST`, `RT_RCDATA`를 위한 표준 COFF `.res` / `.rsrc` 섹션을 직접
만들고) 그 오브젝트/리소스를 `cargo:rustc-link-arg`로 `rustc`에 넘깁니다.

---

## 5. 모드 B: 즉시 순수 Rust 패킹과 런타임 의미

모드 B는 `rustc`나 `cargo` 없이 스크립트를 수 밀리초 만에 컴파일합니다.

### 5.1 Windows PE `.rsrc` 패킹 (순수 Rust, 크로스 플랫폼)

Win32 `BeginUpdateResourceW` / `UpdateResourceW`(Windows 호스트에서만 동작)를
호출하는 대신, `crates/ahk-exe`는
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs)에서
도입한 것과 같은 클린룸 PE 인코더 위에 만든 순수 Rust PE32 / PE32+ 리소스
기록기를 구현합니다:

1. 기본 러너 `.exe`의 헤더와 기존 `.rsrc` 트리를 파스합니다.
2. 다음을 병합/치환합니다:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<`(번들된 메인라인 스크립트 + 방언
     헤더, 공식 AutoHotkey의 리소스 이름과 일치),
   - `FileInstall` 자산마다의 `RT_RCDATA` / `FILEINSTALL/<key>` 항목,
   - `;@Ahk2Exe-SetMainIcon`이나 `/icon`에서 온 `RT_ICON` + `RT_GROUP_ICON`,
   - `;@Ahk2Exe-Set*` 지시문에서 온 `RT_VERSION`(`VS_VERSIONINFO`),
   - `;@Ahk2Exe-UpdateManifest`에서 온 `RT_MANIFEST`,
   - 사용자 `;@Ahk2Exe-AddResource` 항목 전부.
3. `.rsrc`를 `FileAlignment` / `SectionAlignment`에 맞춰 다시 내보내고,
   `SizeOfImage`, `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]`,
   `OptionalHeader.Subsystem`(`;@Ahk2Exe-ConsoleApp`이 설정된 경우)을 갱신하며,
   선택적인 PE 체크섬을 다시 계산합니다.

이 기록기가 순수 Rust(`no_std` + `alloc` 코어)이므로, **Linux나 macOS 호스트가
미리 빌드된 Windows 러너 스텁에서 곧바로 유효한 Windows `.exe`를 컴파일할 수
있습니다**. 아이콘, 매니페스트, 버전 메타데이터는 그대로 유지됩니다.

### 5.2 Unix ELF / Mach-O Bundle v2 트레일러

Linux, macOS, FreeBSD 실행 파일의 경우, 모드 B는 현재 `compile.rs`의 v1
트레일러를 **Bundle v2**로 발전시킵니다:

```text
[ prebuilt runner binary ]
[ Bundle v2 payload:
    magic:        b"\n;ahk-compiled-bundle-v2\n"
    version:      u16 (2)
    flags:        u16 (bit 0 = deflate compressed, bit 1 = console)
    dialect:      length-prefixed UTF-8 ("v2" | "v1" | "v2.1" | "ks" | ...)
    script_name:  length-prefixed UTF-8
    script_bytes: length-prefixed UTF-8 (or deflate stream)
    file_installs: u32 count, each (key: String, bytes: Vec<u8>)
    resources:    u32 count, each (kind: u16/String, name: u16/String, lang: u16, bytes: Vec<u8>)
    crc32:        u32 (over payload body)
    footer_size:  u64 (byte length from magic to end of footer_size)
    footer_magic: b"AHK2EXE2"
]
```

마지막 16바이트(`footer_size` + `footer_magic`)를 읽으면 컴파일된 Unix
바이너리가 실행 파일 전체를 바이트 단위로 훑지 않고 `O(1)` 탐색으로 번들을 찾을
수 있습니다(`compile.rs`의 v1 트레일러와의 하위 호환성은 유지됩니다).

### 5.3 메인라인 컴파일 런타임 의미 (`A_IsCompiled`)

모드 A로 빌드했든 모드 B로 빌드했든, 컴파일된 메인라인 실행 파일은 공식
AutoHotkey 계약을 만족합니다:

- **`A_IsCompiled`**: 컴파일되었으면 `1`(컴파일되지 않았으면 v1에서 `""`, v2에서
  `0`).
- **스크립트 정체성 변수**:
  - `A_ScriptFullPath` = `A_AhkPath` = 실행 중인 컴파일된 바이너리의 전체 경로.
  - `A_ScriptName` = 컴파일된 바이너리의 파일 이름.
  - `A_ScriptDir` = 컴파일된 바이너리가 있는 디렉터리.
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - `A_IsCompiled`가 참이면 컴파일된 번들의 `FILE_INSTALLS` 테이블에서 `Source`를
    찾고(Windows에서는 대소문자를 구분하지 않는 경로 정규화, 모든 곳에서 슬래시
    정규화), [`docs/file-family-v2.md`](../../file-family-v2.md)에서 측정한
    `Overwrite` 규칙 그대로 그 바이트를 `Dest`에 씁니다.
  - `A_IsCompiled`가 거짓이면 이전처럼 디스크에서 `Source`를 복사합니다.
- **인자**: 운영체제 명령줄 인자 전부가 `A_Args`(v2)와 `%1%..%n%` /
  `%0%`(v1)로 전달됩니다.
- **`Reload` / `Edit`**: `Reload`는 컴파일된 바이너리를 그 인자와 함께 다시
  실행합니다. `Edit`는 컴파일된 실행 파일에는 편집할 스크립트 파일이 없으므로
  명확한 오류로 거부합니다.

---

## 6. 공유 PE 인프라와 선택적 AHK_H 확장

메인라인 `ahk2exe`를 위해 설계한 클린룸 PE 빌더와 프로세스 실행기는 의도적으로
모듈로 유지되어, 선택적인 AHK_H 방언(`--dialect=h1` / `--dialect=h2`)이 메인라인
빌드를 복잡하게 만들지 않고 그것들을 재사용할 수 있습니다:

1. **최소 PE32+ 리소스 전용 DLL 빌더(`crates/ahk/src/h/pe_write.rs`)**:
   `no_std`, `alloc` 전용 인코더로, DOS 헤더, PE 시그니처, COFF
   헤더(`IMAGE_FILE_DLL`), PE32+ 선택적 헤더(`.rsrc`를 가리키는
   `DataDirectory[2]`), `.rsrc` 섹션 헤더, 빈 `IMAGE_RESOURCE_DIRECTORY`를 담은
   유효한 1024바이트 PE32+ DLL을 내보냅니다.
   - AHK_H `ResDllCreate(Path)`를 즉시 뒷받침합니다.
   - 모드 B의 완전한 `.rsrc` 기록기가 메인라인 `RT_ICON`, `RT_VERSION`,
     `RT_MANIFEST`, `>AUTOHOTKEY SCRIPT<`를 위해 확장하는 저수준 PE
     헤더/섹션 이미터를 이룹니다.
2. **프로세스 실행 프리미티브(`Processes::launch_with_stdin`과
   `Processes::run_binary`)**:
   - AHK_H `DynaRun`(표준 입력으로 스크립트를 받는 자식 러너를 띄움)과
     `BinRun`(메모리 안의 바이너리 이미지를 실행)을 뒷받침합니다.
   - 모드 A의 `;@Ahk2Exe-PostExec`와 컴파일된 자기 재로드 흐름에서도 재사용할
     수 있습니다.
3. **선택적 AHK_H 패키징 스위치**(`--dialect=h1|h2`에서만 활성):
   - `LIB\*.AHK` 리소스 임베딩, `/Execute` 명령줄 모드, 스크립트 리소스의
     선택적 암호 보호 압축. 메인라인 v1과 v2 빌드는 AHK_H 리소스 라이브러리를
     결코 내보내거나 읽지 않습니다.

---

## 7. 구현 로드맵

| 단계 | 산출물 | 범위 |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (클린룸 `no_std` PE32+ `.rsrc` DLL 이미터) + `ResDllCreate`, `BinRun`, `DynaRun` | 공유 PE 기반 + 남은 H7 보류 행 해소 |
| **E1** | `crates/ahk-exe` 프런트엔드: 메인라인 `;@Ahk2Exe-*` 지시문 파서, `#Include`/`Lib\` 번들러, 정적 `FileInstall` 수집기, `A_IsCompiled` 런타임 지원 | 메인라인 v2 / v1 |
| **E2** | 모드 B 순수 Rust 패커: 완전한 PE `.rsrc` 기록기(`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, `ConsoleApp` 플래그) + Unix Bundle v2 트레일러 | 메인라인 v2 / v1 (툴체인 없는 빠른 경로) |
| **E3** | 모드 A 직접 Rust AOT 컴파일러: AST 기능 분석기, Cargo 기능 트리 셰이킹, 생성된 Rust 진입점 + `include_bytes!` 임베딩, 내장 `.res` 링커 | 메인라인 v2 / v1 (네이티브 Rust AOT) |
| **E4** | 직렬화된 AST 임베딩 + 선택적 핫 패스 Rust 로어링 + 크로스 대상 CI 매트릭스(`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | 성능과 배포 |

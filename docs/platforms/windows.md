# Platform guide: Windows

> **Related pages:** [Platforms overview](../platforms.md) · [Install on Windows](../installs/windows-install.md) · [Windows backend design](../windows-backend.md) · [Windows XP & 7 legacy floors](../windows-legacy.md) · [Capability grid](../capabilities.md)

## Windows

Windows is a host the tree compiles for, the release workflow builds an
asset for, and has a backend for: `ahk-box::windows`, the
`WindowsDesktop` (`crates/ahk-box/src/windows/`), behind
`#[cfg(windows)]`. The runner picks it by the target alone, with no
switch (`crates/ahk-cli/src/main.rs:220-223`). The design of it is in
[`windows-backend.md`](../windows-backend.md); the behaviour is measured
against AutoHotkey v2.0.33.

### What Windows answers

- The **keyboard** is `SendInput` plus `WH_JOURNALPLAYBACK` (`SendPlay`)
  and `BlockInput` of user32; the **pointer** is `SendInput`.
- The **screen** is `BitBlt` and `GetDIBits`; the **pictures** are the
  `png` of the tree over that capture.
- The **windows of the session** are `EnumWindows` and the criteria of
  user32, with the controls, the styles and the toplevel enumeration.
- The **clipboard** is the clipboard of user32.
- The **hotkeys, hotstrings and `InputHook`**: key combinations use
  `RegisterHotKey` on a thread of their own with a window of the machine
  (whose wait is kernel32 `CreateEventW`, not `Condvar`, for XP
  compatibility); hotstrings (`:btw:`, `:C:BTW:`, `:?:btw:`, `::btw`) and
  `InputHook` (keyboard/mouse events plus `VisibleText`/`VisibleNonText`/
  `KeyOpt` capture) run on the low-level hooks (`SetWindowsHookExW` with
  `WH_KEYBOARD_LL` and `WH_MOUSE_LL`).
- The **sound**: the volume and the mute are the endpoint volume of
  WASAPI (`MMDeviceEnumerator` + `IAudioEndpointVolume`, Vista); the
  play is `PlaySoundW` of winmm, which is of Windows 2000. On XP the
  class of Vista is not there (measured on the XP guest of the lab),
  and the mixer API of winmm
  answers in its place -- the way of the v1 (`windows/mixer.rs`).
- The **dialogs**: the pickers are the `IFileDialog` of the shell
  (Vista). On XP the class is not there (measured on the XP guest of
  the lab), and the common
  dialogs of comdlg32 answer in their place (`GetOpenFileNameW`,
  `GetSaveFileNameW`, and `SHBrowseForFolderW` for the folders --
  `windows/picker.rs`).
- The **processes** are the processes of kernel32; the **registry**
  is the registry of `advapi32`; the **trash** is `SHFileOperationW`.
- The **files** work, and the creation time of a file can be set
  (`crates/ahk-box/src/files.rs:881-885`).
- The **drives** are the volumes of the machine: the ejection, the lock and
  the unlock are `DeviceIoControl`, and the list of them is the letters of
  the machine. `DriveGetList` answers them run together, with no separator
  (`"CD"`), so `Loop Parse DriveGetList("FIXED")` gives one letter per
  iteration; the type filter of the v2 (`CDROM`, `REMOVABLE`, `FIXED`,
  `NETWORK`, `RAMDISK` or `UNKNOWN`, in any case) keeps the ones of that
  type, and any other text is refused with "Parameter #1 of DriveGetList is
  invalid.". The other hosts put the names of their devices apart, on
  newlines.
- The **native calls** work: `LoadLibraryW` / `GetProcAddress`, and the
  trampoline for `x86_64` (`crates/ahk-box/src/native.rs:315-384`).
- The **network** works, through `curl` -- which is `curl.exe` on
  Windows 10 1803 and later, and nothing before it.
- The **machine** is read from the environment (`USERNAME`,
  `COMPUTERNAME`).
- The **GUI** is the common controls v6 of `comctl32`
  (`InitCommonControlsEx`), loaded at runtime.

The calls newer than XP are asked by name at runtime
(`windows/sys.rs:the_symbol_of`), with the fallback of the older API
or the refusal with the reason -- the rule of
[`windows-legacy.md`](../windows-legacy.md). That is what lets one body of
code serve the modern Windows and the XP floor.

### The floor of the toolchain

`ahk-box` and `ahk-cli` use the standard library, so their floor is the
floor of the toolchain, not of this tree -- unless the toolchain is
emended, which is what the XP build does.

**Windows 10 is the minimum of the shipped `std`.** Rust 1.78 raised
the requirement of the tier-1 Windows targets to Windows 10:

> Rust 1.78 has increased its minimum requirement to Windows 10 for the
> following targets: `x86_64-pc-windows-msvc`, `i686-pc-windows-msvc`,
> `x86_64-pc-windows-gnu`, `i686-pc-windows-gnu`,
> `x86_64-pc-windows-gnullvm`, `i686-pc-windows-gnullvm`.

-- the compatibility notes of [Rust 1.78.0](https://blog.rust-lang.org/2024/05/02/Rust-1.78.0/).
Before that the floor was Windows 7. The reason was the target tier
policy, not an API of `std`: the old targets could no longer be tested
in CI and were not supported by their vendor
([the announcement](https://blog.rust-lang.org/2024/02/26/Windows-7/)).

The Windows asset of the release workflow is `x86_64-pc-windows-msvc`,
built with the stable toolchain, so that runner runs on Windows 10 and
later. Its floor is in fact Windows 10 version 1703: the newest call
the backend imports by name is `SetProcessDpiAwarenessContext`
(`windows/screen.rs`).

**The tier-3 `win7` targets are the way below that floor.**
`x86_64-win7-windows-msvc`, `i686-win7-windows-msvc`,
`x86_64-win7-windows-gnu` and `i686-win7-windows-gnu` exist since Rust
1.76. They are tier 3, so the standard library is not shipped for them:
it is built with `-Z build-std` on a nightly toolchain. The `std` of
those targets carries the Windows 7 baseline, which is still Vista+
APIs -- fine for Windows 7, not for XP. The tree uses the GNU flavour
of them, with the `std` emended for the era of XP
([Windows XP](#windows-xp) below).

**The import table of the shipped binary has two entries that the
Windows 7 of the lab cannot satisfy**, and both were measured, in the
disk of the guest and not in a run of it. The table of
`x86_64-pc-windows-msvc` 0.7.2 is 23 static imports and **no**
delay-loaded one, and two of the 23 are `bcryptprimitives.dll`
(`!ProcessPrng`) and the api set `api-ms-win-core-synch-l1-2-0.dll`
(`!WaitOnAddress`, `!WakeByAddressSingle`, `!WakeByAddressAll`). The
disk of the Windows 7 SP1 x64 guest carries `bcryptprimitives.dll`
(298 104 bytes, 2010) and its export table holds six functions --
`GetAsymmetricEncryptionInterface`, `GetCipherInterface`,
`GetHashInterface`, `GetRngInterface`, `GetSecretAgreementInterface`,
`GetSignatureInterface` -- so the DLL is of Windows 7 and **the export
is not**. The disk carries `api-ms-win-core-synch-l1-1-0.dll` and no
`-l1-2-0`; the note below says a Windows 7 with the platform update may
carry that one, which is the question that stays open, and it is not
the question of `bcryptprimitives`. The loader resolves a static import
before the first instruction of the program, so the binary cannot start
on the machine as the media of the lab installs it.

### Windows XP

The short answer: **the runner of this tree runs on Windows XP SP3, in
both dialects.** The way is the tier-3 target
`i686-win7-windows-gnu` with a **patched standard library**
(`scripts/xp/patch_std.py` emends the `std` for the era of XP), built
with `-Z build-std=std,core,alloc,panic_abort` on a nightly. The
binary of 2,68 MB runs the v1 and the v2 on the XP guest of the lab,
and the report comes back through the floppy
(`scripts/xp/README.md`, "O ahk.exe no XP, nos dois dialectos").

The floor is measured, not quoted: the probe of `scripts/xp/floor`
asked the XP machine for every symbol the binaries import -- **352
asked, 352 present, none missing** (`scripts/xp/floor-xp-sp3.txt`).
The gate (`scripts/xp/gate.py`) reads that measurement and fails on a
symbol the machine does not have, and on a symbol nobody asked about.

What is proven, and what is not:

| The machine | The state |
|---|---|
| Windows XP SP3, 32 bits | **measured**: the `hello`, the `ahk.exe` in v1 and in v2 run on the guest of the lab (5.1 build 2600) |
| Windows XP x64 / Server 2003 x64 | **measured**: the binary of `x86_64-win7-windows-gnu` runs the v1 and the v2 on the XP x64 SP2 guest of the lab (5.2 build 3790); the floor of the x64 is 359 symbols asked, 359 present, none missing (`scripts/xp/floor-xp-x64.txt`) |
| Vista, 8, 8.1 | **not measured**: no machine of the lab. By construction the import table is XP-clean and the newer calls resolve at runtime, so the floor is below them -- but the floor of this tree is a measurement, not a quotation |
| Windows 7 SP1 x64 | **the disk measured, the run not**: the guest of the lab carries `bcryptprimitives.dll` with six exports, none of them `ProcessPrng`, and `api-ms-win-core-synch-l1-1-0.dll` without `-l1-2-0`; the shipped `x86_64-pc-windows-msvc` asks for both as static imports (23 DLLs, no delay-load), so the loader cannot resolve them and the binary does not start. The `win7` target is the way in, and `rustup target list` does not carry it |
| Windows 10 / 11 | **measured on the host** (build 26300): the same binaries run the v1 and the v2, and the report is the same |

The two COM classes of Vista are measured too: `CLSID_FileOpenDialog`
(the picker) and `CLSID_MMDeviceEnumerator` (the volume of WASAPI) are
**not registered** on XP -- the answer is `0x80040154`. The script is not
refused there: the common dialogs of comdlg32 and the mixer of winmm
answer in their place, the way of the v1. `CLSID_ShellLink` is registered.
The play of the sound (`PlaySoundW`) is of Windows 2000 and stays.

The measurements and the rule of the three floors are in
[windows-legacy.md](../windows-legacy.md); the tools of the lab are in
[`scripts/xp/README.md`](../../scripts/xp/README.md).

#### Why the `std` is patched

The loader of Windows resolves the imports of a PE before the first
instruction of the program runs. A symbol that XP's `kernel32.dll` does
not have is not a runtime error: it is a refusal to start. The import
table of the modern MSVC build carries:

| Import | Where it comes from | First Windows |
|---|---|---|
| `api-ms-win-core-synch-l1-2-0.dll` (`WaitOnAddress`, `WakeByAddressSingle`, `WakeByAddressAll`) | `std`, the thread parking | Windows 8 (Windows 7 with the platform update) |
| `GetSystemTimePreciseAsFileTime` | `std`, the clock | Windows 8 |
| `IsThreadAFiber` | `std` | Windows 8 |
| `SetThreadStackGuarantee` | `std`, the stack overflow guard | Vista SP2 |
| `GetFileInformationByHandleEx` | `std`, the file metadata | Vista |
| `GetFinalPathNameByHandleW` | `std`, `fs::canonicalize` | Vista |
| `CompareStringOrdinal` | `std` | Vista |
| `SwitchToThread`, `CancelIo` | `std` | Vista |
| `CreateWaitableTimerExW`, `WaitForSingleObjectEx` | `std` | Windows 7 |
| `api-ms-win-crt-*.dll` and `VCRUNTIME140.dll` | the Universal CRT | Windows 8 api sets; the UCRT does not exist on XP at all |

XP has none of the api sets, no Universal CRT, no SRWLOCK and no FLS.
A binary that imports them stops at the loader, before `main`, with
*"the procedure entry point ... could not be located"*.

Pinning an older toolchain does not fix it. Rust 1.77 -- the last
version before the 1.78 floor -- still imports `AcquireSRWLockExclusive`,
`TryAcquireSRWLockExclusive`, `ReleaseSRWLockExclusive`,
`InitializeSListHead`, `SetThreadStackGuarantee` and, with a static
CRT, `InitializeCriticalSectionEx` and the `Fls*` family: all of them
are Vista+ APIs, and all of them are static imports. Rust deleted the
delayed binding that made XP possible in **1.51.0**
([PR #81250](https://github.com/rust-lang/rust/pull/81250): *"The
minimum supported Windows version is now Windows 7. Windows XP and
Windows Vista are no longer supported"*), and the XP tier-3 target
became `no_std`-only in 1.61.0
([PR #94499](https://github.com/rust-lang/rust/pull/94499)). An
XP-capable `std` existed from 1.2 to 1.50, and it never came back --
so the tree emends the `std` it has instead of pinning an old one.

#### A binary without `std` can run on XP

The toolchain itself is not the obstacle: a `no_std` Rust program -- a
global allocator over `HeapAlloc`, a `#[panic_handler]`, and three
calls to `kernel32` -- built for `i686-pc-windows-gnu` with the MinGW
of the `msvcrt` flavour, imports:

```
KERNEL32.dll:  DeleteCriticalSection, EnterCriticalSection, GetLastError,
                GetProcessHeap, GetStdHandle, GetTickCount, HeapAlloc,
                HeapFree, InitializeCriticalSection, LeaveCriticalSection,
                SetUnhandledExceptionFilter, Sleep, TlsGetValue,
                VirtualProtect, VirtualQuery, WriteFile
msvcrt.dll:    malloc, free, memcpy, memset, exit, _initterm, ...
```

Every one of those is on Windows XP SP3. There is no `api-ms-win-*`
import, no Universal CRT, no Vista+ symbol; the PE subsystem version
is 4.0, which the loader of XP accepts. The probes of the lab
(`scripts/xp/probe`, `scripts/xp/floor`) are binaries of this kind,
and they run on the guest. The decision record of the Rust compiler
team when it dropped XP said it in as many words
([compiler-team#378](https://github.com/rust-lang/compiler-team/issues/378)):
*"Removing official XP support would not stop anyone from compiling to XP
(minus the std) so long as LLVM and their linker still support XP
targets."*

The MinGW matters here: Rust's `*-windows-gnu` target links `msvcrt`,
the CRT that Windows itself has shipped since NT, and `msvcrt.dll` is on
XP. The other CRT -- the Universal one -- would break the binary with
its `api-ms-win-crt-*` imports. The toolchain of the XP build therefore
has to be the `msvcrt` flavour of MinGW, not the `ucrt` flavour
(llvm-mingw defaults to it).

Two smaller floors of the same kind: the `i686` target enables SSE2 by
default, and the minimum CPU of Windows XP is a Pentium 233, which has
no SSE2 -- `-C target-feature=-sse2` buys the older machines, and any
real XP machine of the last twenty years is a Pentium III or later. And
a 32-bit XP is the target that matters: the 64-bit XP is a rarity, and
the `x86_64` Windows targets are the ones that carry the tier-1
instruction set of Rust 1.78.

#### How the XP build is made

The pieces:

1. **The Windows backend** (`ahk-box::windows`), measured against
   v2.0.33 -- the same body the XP floor uses.
2. **The calls newer than XP** (seven of them: `SHGetKnownFolderPath`,
   `SHCreateItemFromParsingName`, `GetDpiForMonitor`, `GetDpiForSystem`,
   `SetProcessDpiAwarenessContext`, `GetUserDefaultLocaleName`,
   `QueryFullProcessImageNameW`) are questions to the name of the
   function at runtime (`the_symbol_of`), or calls of the era of XP.
   The wait of the hotkeys is the `CreateEventW` of kernel32, not the
   `Condvar` of the `std`, which is of Vista.
3. **The `std` is emended, not dropped**: `scripts/xp/patch_std.py`
   rewrites the Vista+ calls of the `std` (the FLS family, the SRW
   locks and the mutex, the `Condvar`, `GetFileInformationByHandleEx`,
   the trio of `ProcThreadAttributeList`, `CreateSymbolicLinkW`, ...)
   over the APIs of Windows 2000. The `-Z build-std` recompiles it;
   the build folder of the target has to be erased for the emend to
   enter the binary, because the fingerprint of the cargo does not
   change when the `std` changes.
4. **The fallbacks of the era of XP**: the picker of Vista
   (`IFileDialog`) and the volume of WASAPI (`MMDeviceEnumerator`)
   are not registered on XP, so the common dialogs of comdlg32
   (`windows/picker.rs`) and the mixer API of winmm (`windows/mixer.rs`)
   answer in their place -- the way of the v1.
5. **The gate and the floor**: `scripts/xp/gate.py` over the measured
   `scripts/xp/floor-xp-sp3.txt` and `scripts/xp/floor-xp-x64.txt`,
   and the probe that asks the two machines.

The build of the laboratory and of the release is one script, which
pins the nightly, emends the `std`, builds and gates:

```sh
# the thirty-two bits
powershell -NoProfile -ExecutionPolicy Bypass scripts/xp/release.ps1
# the sixty-four bits
powershell -NoProfile -ExecutionPolicy Bypass scripts/xp/release.ps1 \
  -Target x86_64-win7-windows-gnu
```

The script downloads the MinGW of the `msvcrt` flavour when the machine
has none (the winlibs of thirty-two bits, the `w64devkit` of sixty-four
with the empty stub of `libgcc_eh`), and `-Mingw` names a toolchain that
is already there. The nightly is pinned (`nightly-2026-11-13`): the
emends anchor to the text of the `std`, and a floating nightly breaks
them.

#### What the XP runner of this tree does not give

- **The proof of the middle Windows.** Vista, 7, 8 and 8.1 are above
  the XP floor by construction -- the import table is XP-clean and the
  newer calls resolve at runtime -- but the lab has no machine of them,
  and the floor of this tree is a measurement, not a quotation.
- **The CPU below the Pentium III.** The build keeps SSE2 (the default
  of the `i686` target), so a machine whose CPU has no SSE2 -- the
  Pentium 233 that is the minimum of XP -- does not run it. Any real XP
  machine of the last twenty years is a Pentium III or later.

The picker and the volume, which the first version of this page listed
as refusals of XP, are carried now: the common dialogs of comdlg32 and
the mixer API of winmm answer on the XP machines, measured in both
dialects. The release workflow builds the XP binary as an asset
(`i686-windows-xp`, `x86_64-windows-xp`), and the CI gates it
([windows-legacy.md](../windows-legacy.md), "The release").

If the goal is only "a machine that still runs Windows XP must run AHK
scripts", the cheaper answer is still the interpreter that already
ships: the AutoHotkey v1.1.37.02 binary, whose import table is XP-clean
as well. The case for this tree on XP is the case for the tree: one
interpreter, two dialects, the surface documented in thirteen languages,
and a backend that is a real desktop.

---

---

> **Related pages:** [Platforms overview](../platforms.md) · [Install on Windows](../installs/windows-install.md) · [Windows backend design](../windows-backend.md) · [Windows XP & 7 legacy floors](../windows-legacy.md) · [Capability grid](../capabilities.md)

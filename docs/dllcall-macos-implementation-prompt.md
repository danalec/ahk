# Implementation prompt — `DllCall` on macOS for `ahk`

> **How to use this file.** **The work it asks for is done**: the memory of
> the process through the Mach, the names of the libraries, the unload of a
> library, the three type names and the callback of eight arguments are in
> the tree, and the two targets of darwin are type-checked and clippy-clean.
> The file is kept as the record of the execution order, the constraints and
> the acceptance criteria: a reader that wants to know why the work looks the
> way it does reads it, and one that wants to check that the work is whole
> reads the acceptance criteria against the code. The design rationale is in
> [`dllcall-macos-report.md`](dllcall-macos-report.md).

---

## 1. Objective

Make native calls (`DllCall`) work on macOS the way the report describes:

1. `NumGet`, `NumPut`, `StrGet` and `StrPut` work at an address a native call
   returned, on macOS as they already do on Linux and Windows.
2. `DllCall("mylib\fn")` and `#DllLoad "mylib"` resolve a macOS library by its
   ordinary name (extension defaulting, `lib` prefix, framework names).
3. The type surface of `DllCall` is at parity for the types that macOS can
   use: `HRESULT` and `void` are accepted; `BStr` is accepted only where it
   means something.
4. `CallbackCreate` carries up to eight arguments with the platform C ABI,
   instead of silently truncating at four.

Do **not** rewrite the trampolines. They are correct and tested
(`crates/ahk-box/src/native.rs:276`, `:408`). The work is in the edges around
them.

Non-goals are listed in section 11.

---

## 2. Ground truth to read before editing

Read these, in this order, and keep them open while working. Line numbers are
from the tree at the time the report was written; re-locate by symbol if they
have moved.

| What | Where | What to extract |
|---|---|---|
| The report | `docs/dllcall-macos-report.md` | The gap table, the ABI table, the porting plan |
| The language-side parser | `crates/ahk/src/dll.rs:254` `parse_type` | The type enum, widths, encodings |
| The `DllCall` built-in | `crates/ahk/src/builtins.rs:3847` `dll_call_with_the_kind` | Argument pairs, return type, copy-back |
| The marshaller | `crates/ahk/src/builtins.rs:4182` `marshal` | How a text, a pointer and a reference become `NativeArg` |
| The capability | `crates/ahk/src/desktop/mod.rs:2963` `trait Native` | `call_native`, `call_native_at`, `load_library`, memory, callbacks |
| The loader and calls | `crates/ahk-box/src/native.rs` | `Libraries`, `call`, `call_at`, `memory`, `loader` |
| The macOS FFI | `crates/ahk-box/src/macos/ffi.rs` | Where Darwin declarations live |
| The box | `crates/ahk-box/src/desktop.rs:1425` | `impl Native for LabDesktop` |
| Callbacks | `crates/ahk/src/callback.rs:379` | The trampoline shape and the slot pool |
| Error machinery | `crates/ahk/src/classes/error.rs:266` | `OSError` message and code |

Also read the architecture note at the top of `native.rs` and the comments in
`dll.rs`; they state the design decisions this work must preserve.

---

## 3. Repository invariants (must not break)

These are gates in `.github/workflows/ci.yml`. Violating one fails CI even if
the macOS feature works.

1. **Dependency direction.** `ahk-cli` → `ahk-box` → `ahk`. The language crate
   must never reach for the box.
2. **The language crate builds without `std`.** Both of these must stay green:
   - `cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf`
   - `cargo build -p ahk --no-default-features --target x86_64-unknown-none`

   New code in `crates/ahk` uses `alloc::string::String`, `alloc::vec::Vec`,
   and `core::`, never `std::`. Anything that must do I/O goes in `ahk-box`.
3. **Clippy is the gate, not rustfmt.** CI runs
   `cargo clippy --workspace --all-targets -- -D warnings`.
   There is no `rustfmt.toml`; the tree is written compactly and the formatter
   would rewrite it. Do not run `cargo fmt` over unrelated code.
4. **32-bit Windows builds.** `cargo build --workspace --target i686-pc-windows-msvc`
   and the matching clippy run must pass. Do not add Windows imports; the XP
   import-table gate (`scripts/xp/`) will reject a new API.
5. **macOS floors.** Intel builds target macOS 10.13, Apple Silicon 11.0
   (`MACOSX_DEPLOYMENT_TARGET`, `.github/workflows/ci.yml`). Use only APIs
   available at those floors. `mach_vm_read_overwrite`, `mach_vm_write` and
   `mach_vm_protect` qualify.
6. **No new crate dependencies.** The report's design needs none. If you
   believe one is genuinely required, stop and state the case in your report
   rather than adding it.
7. **Script-visible names do not change.** `docs/surface/` is generated from
   `crates/ahk/reference/*.surface.tsv`; adding a built-in or renaming one is
   out of scope.
8. **Generated docs are not hand-edited.** `docs/surface/**` and the reference
   pages under `docs/reference/**` come from `scripts/gen-surface-docs.py` and
   `scripts/gen-reference-docs.py`. The behaviour prose for a family comes from
   `scripts/surface_behavior.py`. Edit the source, run the generator, then run
   `scripts/check-surface-docs.py`.
9. **Comment voice.** Lowercase declarative prose that explains *why*, not
   *what*. No shouting, no emphasis caps, no "this used to". Match
   `native.rs` and `dll.rs`.
10. **Error strings are contract.** The existing messages must not change:
    `"Failed to load DLL."`, `"Call to nonexistent function."`,
    `"Invalid arg type."`, `"Invalid return type."`, and the memory and
    callback messages already in `desktop.rs`/`native.rs`. New failures follow
    the same voice.

---

## 4. Environment and commands

Run from the workspace root.

```bash
# The gate, in the order CI runs it
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# The no-std floor
cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf
cargo build -p ahk --no-default-features --target x86_64-unknown-none

# Focused runs while working
cargo test -p ahk-box native::tests -- --nocapture
cargo test -p ahk-box desktop::tests -- --nocapture
cargo test -p ahk builtins::tests   # or the nearest module

# The macOS floor, on a Mac
sh scripts/macos/floor.sh target/debug/ahk 11.0     # Apple Silicon
sh scripts/macos/floor.sh target/debug/ahk 10.13    # Intel
```

If you are **not on macOS**, you cannot run the macOS-gated tests. In that
case:

```bash
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo check -p ahk-box --target aarch64-apple-darwin
cargo check -p ahk-box --target x86_64-apple-darwin
```

`cargo check` proves the macOS-gated code type-checks; it does not run it.
Say plainly in your report which tests were run and which were only
type-checked. Do not claim a macOS test passed if it was not executed.

---

## 5. Hard rules for the implementation

- **One change at a time.** Complete and verify a work item before starting the
  next. The items are ordered so that each is independently landable.
- **Prefer extending existing modules over creating new ones.** The memory
  primitives already exist as `crates/ahk-box/src/native.rs` `mod memory`
  (`read`/`write`, Windows implemented, the other platforms stubbed). Extend
  that module; do not add `memory.rs` beside it.
- **Keep `ahk` pure.** The type enum and the parse/encode/decode functions live
  in `crates/ahk/src/dll.rs`. The OS-specific read/write lives in `ahk-box`.
- **Every new branch on `NativeType` must be exhaustive.** The enum is matched
  in `width`, `is_float`, `is_text`, `is_integer`, `is_unsigned`,
  `character_width`, `parse_type`, `encode`, `decode`, `encode_number`,
  `decode_number`, `integer_bits`, `integer_answer`, and `call_at`. Use
  `rg "NativeType::"` and fix every site.
- **No unchecked dereference of a script-supplied address.** The whole point
  of the macOS memory item is that a bad address returns an error, not a
  crash. On macOS use `mach_vm_read_overwrite`; on Linux keep
  `/proc/self/mem`.
- **Tests are macOS-gated where they call macOS.** `#[cfg(target_os = "macos")]`.
  Tests that only exercise pure parsing stay platform-neutral.
- **Do not touch `docs/` before the code is green.** Documentation is the last
  work item.

---

## 6. Work items

### WI-0 — baseline

1. Run the gate once, before changing anything, and record the result. If it
   is already red, stop and report which job is red and why.
2. Create a branch. Suggested name: `macos/dllcall`.

**Done when:** you have a baseline output for `cargo clippy` and `cargo test`,
and the branch exists.

---

### WI-1 — memory at an address, on macOS (P0)

**Why.** `NumGet`, `NumPut`, `StrGet` and `StrPut` at a raw address currently
go through `LabDesktop::read_memory`, which unconditionally opens
`/proc/self/mem` (`crates/ahk-box/src/desktop.rs:1131`). That file does not
exist on macOS, so every such call fails. `the_memory_is_written`
(`desktop.rs:1506`) returns `false` off Linux for the same reason.

**Files.**

- `crates/ahk-box/src/native.rs` — extend `pub mod memory` (currently at
  `#[cfg(target_os = "windows")]` around line 914, with a `not(windows)`
  stub after it).
- `crates/ahk-box/src/macos/ffi.rs` — add the Mach declarations.
- `crates/ahk-box/src/desktop.rs` — route `read_memory`,
  `the_bytes_of_the_memory`, `the_memory_is_written` through the module.

**Required behaviour.**

`native::memory::read(address: u64, length: usize) -> Option<Vec<u8>>`:

- `length == 0` → `Some(Vec::new())`.
- Windows: unchanged.
- Linux: the `/proc/self/mem` implementation, moved from `desktop.rs`.
  Use `std::os::unix::fs::FileExt::read_exact_at` (or `read_at` in a loop),
  not `seek` + `read`, so the code does not depend on the file cursor.
  Preserve the current contract: a short read returns the bytes that were
  read; nothing read returns `None`.
- macOS: `mach_vm_read_overwrite` against `MACH_TASK_SELF`. On
  `KERN_SUCCESS`, truncate to the `out_size` the kernel reports and return
  `Some`. On any other `kern_return_t`, return `None`. Do not fall back to a
  direct `from_raw_parts` read: an invalid address must not fault the process.
- Other platforms: `None`.

`native::memory::write(address: u64, bytes: &[u8]) -> bool`:

- `bytes.is_empty()` → `true`.
- Windows: unchanged (page-by-page `VirtualQuery` + `copy_nonoverlapping`).
- Linux: `FileExt::write_all_at` to `/proc/self/mem`; any error → `false`.
- macOS: `mach_vm_write`. On `KERN_SUCCESS` → `true`; otherwise `false`.
  Do not call `mach_vm_protect` to force a write: changing a page's
  protection is a process-wide side effect and is not needed for the pages a
  native call hands back.

**Declarations (in `macos/ffi.rs`).**

```rust
pub const KERN_SUCCESS: i32 = 0;
pub type MachPort = u32;

unsafe extern "C" {
    #[link_name = "mach_task_self_"]
    pub static MACH_TASK_SELF: MachPort;

    pub fn mach_vm_read_overwrite(
        target_task: MachPort,
        address: u64,
        size: u64,
        data: u64,
        out_size: *mut u64,
    ) -> i32;

    pub fn mach_vm_write(
        target_task: MachPort,
        address: u64,
        data: u64,
        data_count: u32,
    ) -> i32;
}
```

`mach_task_self_` is a data symbol on Darwin, not a function; use the static.

**Wiring.**

```rust
// desktop.rs — Clipboard::read_memory
fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
    let wanted = size.max(0) as usize;
    if wanted == 0 {
        return Ok(Vec::new());
    }
    #[cfg(target_os = "linux")]
    if let Some(guests) = self.raven.as_mut() {
        if let Some(bytes) = guests.read_memory(address as u64, wanted) {
            return Ok(bytes);
        }
    }
    crate::native::memory::read(address as u64, wanted)
        .ok_or_else(|| "the memory at the address was not read.".to_string())
}
```

`the_bytes_of_the_memory` becomes
`crate::native::memory::read(address, length)`; `the_memory_is_written`
becomes `crate::native::memory::write(address, bytes)` after the raven branch.
Keep the Linux raven check where it is today.

**Tests.**

- `native::tests::a_number_is_read_at_an_address` (macOS and Linux): allocate
  a `Vec<u8>`, write a known pattern, call `memory::read` on its pointer, and
  compare.
- `native::tests::a_number_is_written_at_an_address` (macOS and Linux): write
  through `memory::write` and read the `Vec` back.
- `native::tests::an_address_that_is_not_there_is_not_read` (macOS): read a
  high address such as `0xdead_0000_0000`; the answer is `None` and the
  process is alive.
- The path is also exercised end to end by the existing `NumGet` tests in
  `crates/ahk/src/builtins.rs`; check that they still pass.

**Done when** the three functions no longer mention `/proc` outside Linux,
the macOS tests pass on a Mac (or type-check off one), and the Linux tests
still pass.

---

### WI-2 — library names (P0)

**Why.** `Libraries::load` passes the script's string straight to `dlopen`.
macOS does not append `.dylib`, does not try `lib<name>.dylib`, and frameworks
are not on the default search path. So `DllCall("mylib\fn")` and
`#DllLoad "mylib"` fail unless the script writes the whole file name.

**Files.**

- `crates/ahk-box/src/native.rs` — `loader::load`, `Libraries::preload`,
  `Libraries::symbol`.
- `docs/platforms.md` (in WI-5).

**Required behaviour.**

Add a resolver that turns a script's library name into an ordered candidate
list, per platform, and try the candidates in order until one `dlopen`
succeeds:

```text
macOS, in order:
  1. a framework name (case-insensitive) from the known table:
     /System/Library/Frameworks/<Name>.framework/<Name>
     table: CoreFoundation, CoreGraphics, CoreServices, AppKit, Foundation,
            IOKit, Security, SystemConfiguration
  2. a path: the name contains '/' — use it as written
  3. a name that already ends in .dylib, .so or .dll — use it as written
  4. <name>
  5. <name>.dylib
  6. lib<name>.dylib

Linux, in order:
  1. a path containing '/' — as written
  2. a name that already ends in .so — as written
  3. <name>
  4. <name>.so
  5. lib<name>.so

Windows:
  unchanged; the loader appends .dll itself
```

The candidate list is used by both `preload` (`#DllLoad`) and the
named-library branch of `symbol`. The `loaded` vector keeps the name the
script wrote plus the handle, so a second call with the same spelling reuses
the handle and does not `dlopen` again. The resolved path is not part of the
key.

**Tests.**

- `native::tests::a_library_is_found_without_its_extension` (macOS): load
  `"libSystem"` and `"libSystem.dylib"`; both answer `getpid`.
- `native::tests::a_framework_is_found_by_its_name` (macOS): load
  `"CoreFoundation"` and fetch a symbol that exists at the 10.13 floor, e.g.
  `CFGetTypeID` or `CFStringGetTypeID`.
- `native::tests::a_library_that_is_not_there_is_refused`: `"definitely-not-a-library"`
  answers `NoLibrary` with the existing `"Failed to load DLL."`.
- A missing function in an existing library still answers
  `"Call to nonexistent function."`.

---

### WI-2b — unload a library that the call loaded (P0, separable)

**Why.** `Libraries` never unloads. AHK and Keysharp unload a library that
`DllCall` loaded and keep only what `#DllLoad` pinned. This matters on macOS
for plugins with `+load`/`atexit`, for rebuild-and-reload workflows, and for
`#DllLoad` to mean what it means.

This item is separable: if it grows, land WI-2 without it.

**Required behaviour.**

- `Libraries::symbol` must learn whether *this call* loaded the library.
  Add a variant that returns the handle to close, e.g.

  ```rust
  pub fn symbol_for_call(
      &mut self,
      library: &str,
      function: &str,
  ) -> Result<(u64, Option<usize>), NativeFailure>
  ```

  `Some(handle)` means "this call loaded it; close it when the call is done".
  `None` means the handle is pinned by `#DllLoad`, or the call named no
  library.
- `native::call` closes the handle after `call_at` returns, whatever the
  answer (use a guard or a `let answer = ...; if let Some(h) = handle { loader::unload(h) }`).
- The symbol cache (`symbols`) must not keep an address found in a
  per-call handle. Insert only when the handle came from `#DllLoad`. The
  bare-name cache (`standard`) is unaffected: it is populated from pinned
  libraries and `RTLD_DEFAULT`.
- Add `loader::unload(handle)` (`dlclose` on Unix, `FreeLibrary` on
  Windows) next to `load`.

**Tests.**

- `native::tests::a_library_of_a_call_is_unloaded`: after a `DllCall` that
  named a library not otherwise loaded, `Libraries::loaded()` is back to its
  previous value.
- `native::tests::a_pinned_library_stays_loaded`: `#DllLoad` then a call,
  then the count is unchanged.

---

### WI-3 — type surface (P1)

**Why.** `parse_type` rejects `HRESULT`, `BStr` and `void`. AHK scripts use
`HRESULT` for Windows-compatible libraries and `void` for functions whose
answer is discarded.

**Files.** `crates/ahk/src/dll.rs`, `crates/ahk/src/builtins.rs`.

**Required changes.**

1. Add to `NativeType`: `BStr`, `HResult`, `Void`.
2. `parse_type`: `"hresult"`, `"bstr"`, `"void"`. Keep `"str"`/`"wstr"` as
   UTF-16 and `"astr"` as UTF-8. Keep the trailing `*`/`P` address rule.
3. `width`: `HResult` = 4, `Void` = 0.
4. `is_text`: `BStr` counts as text. `is_integer`: `Void` does not count.
   `is_unsigned`: unchanged.
5. `encode`: `BStr` is UTF-16 with a terminator, like `WStr`. `decode`:
   `BStr` is UTF-16.
6. `encode_number`/`decode_number`: `HResult` uses the 4-byte signed path.
7. `integer_bits`: `HResult` narrows to 32 bits. `integer_answer`:
   `HResult` sign-extends from 32.
8. `call_at`: if `native.returns == NativeType::Void`, do not read the
   answer register; return `NativeValue::Integer(0)`.
9. In `dll_call_with_the_kind`, after a successful call:
   - `HResult` with a negative value as `i32` → raise the failure through the
     existing `OSError` machinery (`crates/ahk/src/classes/error.rs:266`,
     `the_message_of_the_os_error`). The message must be `"(<code>) <text>"`
     as `OSError(code)` produces. Do not invent a new message format.
   - `BStr` when `!cfg!(windows)` → `NativeFailure::invalid("BStr is a Windows type.")`
     before the call is attempted. (The parse is pure and stays in `dll.rs`;
     the platform check belongs in the built-in.)
10. Search every `match` over `NativeType` and fix it; `rg "NativeType::"`
    should show no `_ =>` arm quietly swallowing the new variants where an
    explicit arm is required.

**Tests.**

- `dll::tests::a_hresult_is_a_type`, `a_void_is_a_type`, `a_bstr_is_a_type`.
- `builtins::tests` (macOS): `DllCall("libSystem.dylib\getpid", "HRESULT")`
  answers a positive number; a call whose `HRESULT` is negative raises, and
  the message starts with `(`.
- `builtins::tests` (macOS): `DllCall("libSystem.dylib\srand", "UInt", 1, "void")`
  answers the default object; the call still happens.
- `builtins::tests` (non-Windows): `"BStr"` as an argument answers
  `"BStr is a Windows type."`.

---

### WI-4 — callbacks carry eight arguments (P1)

**Why.** The trampoline is `extern "C" fn(usize, usize, usize, usize) -> usize`
(`crates/ahk/src/callback.rs:379`). `CallbackCreate` accepts any
`param_count`, but everything past the fourth argument is dropped. A macOS
callback such as a `CFSortFunction` or a C library callback routinely takes
more.

**Files.** `crates/ahk/src/callback.rs`, and the error message in the
`CallbackCreate` path (`crates/ahk/src/builtins.rs:18963` and
`crates/ahk-box/src/desktop.rs:1532` `create_callback`).

**Required changes.**

1. Widen the trampoline to eight `usize` arguments:

   ```rust
   extern "C" fn trampoline<const SLOT: usize>(
       a0: usize, a1: usize, a2: usize, a3: usize,
       a4: usize, a5: usize, a6: usize, a7: usize,
   ) -> usize {
       invoke(SLOT, [a0, a1, a2, a3, a4, a5, a6, a7])
   }
   ```

   This is correct on all three ABIs the tree supports: Apple arm64 puts the
   first eight in `x0..x7`; SysV x64 puts six in registers and the rest on the
   stack; Win x64 puts four in registers and the rest on the stack. The
   compiler reads stack arguments when the signature asks for them.
2. `invoke` takes `[usize; 8]` and still passes only `entry.params` values to
   the script. Update the debug print.
3. `THE_TRAMPOLINES` type and `trampoline_array!` follow.
4. Reject more than eight in `register_value`: return `0`, and make
   `LabDesktop::create_callback` turn `0` into a message in the existing
   voice, e.g. `"A callback takes 0 to 8 parameters."`. Keep the script-level
   error shape that `CallbackCreate` already uses.
5. Keep the `&` form (one address argument) working: it is just arity 1.

**Tests.**

- `callback::tests::a_callback_takes_eight_arguments` (macOS and the other
  platforms): register a function that sums its arguments, call the address
  through `DllCall` with eight `Int64`s, expect the sum.
- `callback::tests::a_callback_of_nine_is_refused`.
- The four-argument hook use case (`WH_CALLWNDPROC`-style) still works; the
  existing tests cover it.

---

### WI-5 — documentation (last)

Only after the code is green.

1. `docs/platforms.md`: add a short macOS subsection under the native-call
   material. Cover:
   - library naming as resolved by WI-2 (extension, `lib`, frameworks);
   - `AStr` is UTF-8 on macOS; `Str`/`WStr` are UTF-16 and match
     CoreFoundation, not C `wchar_t` (which is 4 bytes);
   - `errno` is not a status: many macOS APIs return `OSStatus`/
     `kern_return_t`/`CFErrorRef` and leave `errno` alone;
   - code signing and library validation, and the Apple Silicon rule that
     loaded code must be signed (ad-hoc is enough);
   - `objc_msgSend_fpret`/`_stret` on x86_64 macOS.
2. If the behaviour prose for `DllCall`, `NumGet` or `NumPut` changed, edit
   `scripts/surface_behavior.py` (English, Chinese, pt-BR) and regenerate:

   ```bash
   cargo build --release -p ahk-cli
   python scripts/gen-surface-docs.py
   python scripts/check-surface-docs.py
   ```

3. Do not hand-edit anything under `docs/surface/**` or `docs/reference/**`.
4. If the repository's release convention asks for a changes page, add the
   next `docs/v<version>-changes.md` following the existing ones. Check the
   last release commits before deciding.

---

### WI-6 — optional, separate PR: floating-point callbacks

Do not fold this into WI-4. It needs a design of its own.

- A `double` argument arrives in `d0`/`xmm0`; `extern "C" fn(usize)` cannot
  read it.
- The bounded approach is a small matrix of `extern "C"` signatures per arity:
  all integers, first *k* are doubles for `k = 1..arity`, and an all-double
  return variant. That covers comparators, timers and event taps.
- A general fallback would be `libffi` closures loaded with `dlopen`. `libffi`
  is shipped by macOS but is a private interface; it must be a fallback, never
  a dependency, and only if a real script needs it.
- Accept the signature from a typed `paramSpec` if and when typed callbacks
  are implemented; until then, reject a floating-point callback with a clear
  message rather than passing the bits through.

---

## 7. Test matrix

| Layer | Command | Where |
|---|---|---|
| Pure parsing | `cargo test -p ahk dll::tests` | any platform |
| Built-in | `cargo test -p ahk builtins::tests` | any platform; the macOS cases are gated |
| Callback | `cargo test -p ahk callback::tests` | any platform |
| Native calls | `cargo test -p ahk-box native::tests -- --nocapture` | macOS for the real cases |
| Desktop memory | `cargo test -p ahk-box desktop::tests` | any platform |
| Full gate | `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` | before handing back |
| no-std | the two `cargo build -p ahk --no-default-features --target …` | before handing back |
| macOS floor | `sh scripts/macos/floor.sh target/debug/ahk 11.0` / `10.13` | on a Mac |

Script-level probes (run on a Mac, with `#ErrorStdOut` so nothing opens a
dialog):

```ahk
#Requires AutoHotkey v2.0
#ErrorStdOut
#Warn All, StdOut

pid := DllCall("getpid", "Int")
len := DllCall("libSystem\strlen", "AStr", "hello", "Int64")
buf := Buffer(16)
NumPut("UInt", 0x11223344, buf, 0)
w := NumGet(buf.Ptr, 0, "UInt")
MsgBox pid > 0 && len = 5 && w = 0x11223344 ? "PASS" : "FAIL"
```

```ahk
#Requires AutoHotkey v2.0
#ErrorStdOut
#Warn All, StdOut

sum8(a, b, c, d, e, f, g, h) => a + b + c + d + e + f + g + h
fn := CallbackCreate(sum8, "C", 8)
sum := DllCall(fn, "Int64", 1, "Int64", 2, "Int64", 3, "Int64", 4,
                   "Int64", 5, "Int64", 6, "Int64", 7, "Int64", 8, "Int64")
CallbackFree(fn)
MsgBox sum = 36 ? "PASS" : "FAIL"
```

---

## 8. Definition of done

- [ ] `NumGet`/`NumPut`/`StrGet`/`StrPut` work at a raw address on macOS.
- [ ] Reading an unmapped address returns an error and does not crash.
- [ ] `DllCall("mylib\fn")` and `#DllLoad "mylib"` resolve `.dylib`, `lib…`
      and the known frameworks.
- [ ] A missing library still answers `"Failed to load DLL."`; a missing
      function still answers `"Call to nonexistent function."`.
- [ ] `HRESULT`, `BStr` and `void` parse; `HRESULT < 0` raises an `OSError`
      with the `(code) text` message; `BStr` is refused off Windows with a
      clear reason.
- [ ] `CallbackCreate` carries eight arguments; nine is refused with a clear
      reason.
- [ ] Clippy is clean with `-D warnings`; `cargo test --workspace` passes.
- [ ] Both no-std builds pass.
- [ ] No new dependency; no change to script-visible names.
- [ ] Documentation updated from its source, generator run, check passed.
- [ ] The final report says exactly which tests were run on which OS, and
      which were only type-checked.

---

## 9. Suggested commit sequence

Commit only if the operator asked you to. If not, keep the same grouping in
your report.

```text
fix(macos): read and write process memory without /proc
feat(native): resolve libraries by platform extension
feat(native): add HRESULT, BStr and void to DllCall types
fix(callback): carry eight arguments in the trampoline
feat(native): unload a library that DllCall loaded
docs(macos): DllCall platform notes
```

Each commit must build and pass clippy on its own. Do not bundle WI-6 with
anything.

---

## 10. What to report back

Use this shape:

```markdown
## What changed
- <file>: <one line per file>

## Verification
- clippy: <pass/fail + command>
- test: <pass/fail + command, and the OS it ran on>
- no-std: <pass/fail + the two targets>
- macOS: <which tests ran on a Mac; which were cargo check only>

## Known limits
- <e.g. float callbacks still rejected; BStr is return-only off Windows>

## Not done / follow-ups
- <anything from WI-6 or the report you deliberately left out>
```

---

## Appendix A — reference points in Keysharp

Use these to check a decision, not to copy code.

| Decision | Keysharp | Why it matters here |
|---|---|---|
| A library named with no extension gets the platform extension | `NativeLibraryResolver.cs:141-146`, `Keywords.cs:15-21` | same rule as WI-2 |
| The standard libraries of a bare name are a per-OS table | `NativeLibraryResolver.cs:32-72` | macOS is `libSystem`, which covers libc/libm |
| A call loads and unloads its library; only `#DllLoad` pins | `Dll.cs:54-56`, `:121-125` | WI-2b |
| An address is cached only if the library cannot be unloaded | `Dll.cs:82-86` | WI-2b cache rule |
| `AStr` is UTF-8 on Unix | `NativeType.cs:26-35` | already true in `ahk` |
| Memory at an address is read directly, on every platform | `NativeType.cs:109-215` | `ahk` uses a safe OS call instead; keep that |
| `HRESULT < 0` is an `OSError` | `ArgumentHelper.cs:646-648` | WI-3 |
| `void` reads nothing | `ArgumentHelper.cs:630-631` | WI-3 |
| Callbacks use a slot table plus cached pointers | `DelegateHolder.cs:9-40` | `ahk` already has the table; WI-4 widens it |
| The ABI is delegated to the platform | `NativeInvoker.cs:225-266` | in Rust this is the hand-written trampoline; do not port the CLR trick |

## Appendix B — decisions already made, and why

1. **Do not replace the trampolines.** They implement the three ABIs the tree
   targets and are covered by real calls. Keysharp's `calli` is not portable;
   its value here is the surrounding design.
2. **`mach_vm_read_overwrite`, not a raw dereference.** Keysharp dereferences
   directly, which is simple but crashes on an invalid address. `ahk` has a
   crash-safe Linux path; losing that on macOS would be a regression.
3. **No `mach_vm_protect` in the write path.** Changing page protection is a
   process-wide side effect and is not required for the memory a native call
   returns.
4. **Eight callback arguments, not thirty-two.** Eight matches the register
   file plus the stack slots a script realistically uses, and is a one-line
   signature change. Typed/float callbacks are a separate design.
5. **`BStr` is parsed but refused off Windows.** Accepting the name keeps the
   grammar uniform; refusing the call keeps the failure honest.
6. **Framework names are a fixed table.** It covers the frameworks a macOS
   script reaches for first without pretending to enumerate `/System/Library`.

## Appendix C — out of scope

- `ComCall` and COM on macOS (Apple Events already exist separately).
- Struct types in `DllCall` signatures (Keysharp's `Struct` support).
- A POSIX fault guard around native calls.
- Typed callbacks and floating-point callbacks (WI-6).
- 32-bit targets; the tree is 64-bit on the platforms that matter here.
- Any change to `docs/surface` names or the surface counts.

# `DllCall` on macOS — Keysharp's design and a porting plan for `ahk`

Status of this document: **the analysis is done and the work it asked for
landed**: the memory of the process through the Mach, the names of the
libraries, the unload of a library, the three type names and the callback of
eight arguments are in the tree. The text below is the analysis that led to
it, and it is kept as the record of why the work looks the way it does. It
compares the native-call stack of **Keysharp** with the native-call stack of
**this tree**, and says what the second should take from the first in order
to call native code on macOS.

The short answer is not "port Keysharp's implementation". It is:

> `ahk` already owns the hard part of macOS native calls — hand-written System V and
> AAPCS64 trampolines, `dlopen`/`dlsym`, `RTLD_DEFAULT`, and Darwin's `errno`. What is
> missing is the *edges*: memory access to an arbitrary address, library-name
> resolution, three type names, and a callback trampoline that cannot carry more than
> four integer arguments. Those are the pieces to take from Keysharp, not its `calli`.

The report is organised so that each Keysharp mechanism is stated first, then the
corresponding `ahk` mechanism, then the delta and a concrete patch sketch.

---

## 0. Executive summary

| Area | Keysharp | `ahk` today | Verdict |
|---|---|---|---|
| ABI dispatch | CLR `calli` with `CallingConvention.Cdecl` | Hand-written `asm!` trampolines (Win x64, SysV x64, Apple arm64) | `ahk` equivalent is correct; do not port Keysharp's |
| Library load | `NativeLibrary.TryLoad` + per-OS standard table | `dlopen`/`dlsym` + `RTLD_DEFAULT` | `ahk` has more AHK-faithful bare-name search |
| Name resolution | `.dll`/`.so`/`.dylib` default, `lib` fallbacks, `#DllLoad` pinning | Exact string only, no extension default, no framework mapping | **gap** |
| Types | 18 codes: `Int…Ptr`, `Str`, `WStr`, `AStr`, `BStr`, `HResult`, `Void` | 15: same minus `BStr`, `HResult`, `Void` | **gap** |
| Marshalling | Slot array + output targets + copy-back | `NativeArg` + blocks + copy-back | parity |
| Memory at raw address | `Unsafe.ReadUnaligned`/`WriteUnaligned` | `NumGet`/`NumPut`/`StrGet` route to `/proc/self/mem` | **macOS gap** |
| Callbacks | up to 32 parameters, typed, floats, `&` form | one shape, 4 integer args, integer return | **gap** |
| Last error | `Marshal.GetLastSystemError()` → `A_LastError` | `__error()` errno before/after | parity |
| Structs in signatures | Full struct/array type support | none | later |

Priorities, in order: **(1)** macOS process-memory access, **(2)** library-name
resolution, **(3)** type surface, **(4)** callback arity, **(5)** strings/`wchar_t`,
**(6)** fault isolation. Everything else is parity work that helps every platform.

---

## 1. How Keysharp performs a `DllCall`

Keysharp's `DllCall` is deliberately split across five files, each with one job:

```
Dll.cs                     script-facing built-in, orchestration, caches, unload
NativeLibraryResolver.cs   "user32\GetWindowRect" -> address, per-OS library table
NativeType.cs              type string -> NativeTypeCode; raw memory read/write
ArgumentHelper.cs          script values -> long[] slots; copy-back; return conversion
NativeInvoker.cs           signature -> compiled calli; Windows x64 variadic shim
```

### 1.1 Orchestration (`Builtins/Dll.cs:47`)

```csharp
public static unsafe object DllCall(object function, params object[] parameters)
```

1. `function` is a string: look it up in `TheScript.DllData.procAddressCache`; on a
   miss call `NativeLibraryResolver.TryResolveProcAddress` (`Dll.cs:80-87`). The
   resolver returns `moduleToFree` when *this call* loaded the library, and
   `cacheable` to say whether the address may be remembered.
2. `function` is not a string but has a `Ptr` property (`Dll.cs:89`): use it. This is
   how a `Buffer`, a struct pointer, or a callback address is called.
3. Bound the argument count: `argCount > NativeInvoker.MaxArguments` (63) is a script
   error (`Dll.cs:96`).
4. Allocate `Span<long> args` and `Span<ArgumentSlot> slots` **on the caller's stack**
   (`Dll.cs:99-100`) — a by-address argument is handed the address of its own slot.
5. `new ArgumentHelper(parameters, args, slots)` marshals (`Dll.cs:104`).
6. `NativeInvoker.NativeInvoke(address, args, mask)` performs the call
   (`Dll.cs:109`).
7. `helper.CopyBack(parameters)` writes output arguments back, then
   `helper.ConvertReturnValue` converts the register contents (`Dll.cs:110-111`).
8. `finally`: if this call loaded the library, `NativeLibrary.Free(moduleToFree)`
   (`Dll.cs:121-125`). This is the AutoHotkey rule: a library loaded by `DllCall`
   is unloaded when the call returns; `#DllLoad` is how a script keeps one.

Two design points are worth copying even though the implementation language differs:

- **Address resolution is cached by the exact string the script wrote**
  (`Dll.cs:75-87`). Not a normalised form: `GetProcAddress`/`dlsym` are
  case-sensitive, so `foo` and `Foo` are two lookups and two cache entries. The
  comment at `NativeInvoker.cs:24-27` explains why an ignore-case cache would be
  worse than none.
- **Only addresses in libraries that cannot be unloaded are cached**
  (`Dll.cs:82-86`). An address in a library this call will unload is still valid
  during the call and becomes a dangling pointer immediately after.

### 1.2 Library resolution (`Internals/Interop/NativeLibraryResolver.cs`)

The resolver has three separate concerns, and each has a macOS-specific arm.

**(a) The standard library table** (`NativeLibraryResolver.cs:32-72`):

```csharp
#if WINDOWS
    Add("user32", "user32"); Add("kernel32", "kernel32");
    Add("comctl32", "comctl32"); Add("gdi32", "gdi32");
#elif OSX
    // libSystem re-exports libc/libm/libpthread/dyld, so loading it alone
    // resolves the entire standard C library. Expose it under both names.
    Add("libSystem", "libSystem.dylib", "/usr/lib/libSystem.B.dylib", "libSystem.B.dylib");
    if (dlls.TryGetValue("libSystem", out var libSystem))
        dlls["libc"] = libSystem;
#else
    Add("libc", "libc.so.6", "libc.so", "libc");
    Add("libm", "libm.so.6", "libm.so", "libm");
#endif
```

This table is what makes `DllCall("getpid")` work with no library named. On macOS the
whole C library is vended by `libSystem`, so one `dlopen` covers `libc`, `libm`,
`libpthread` and `libdyld`. The table is also the set `#DllLoad` adds to.

**(b) Bare name vs `library\function`** (`NativeLibraryResolver.cs:96-201`):

- No separator: walk the standard table with `NativeLibrary.TryGetExport`. On Windows
  only, retry with a `W` suffix (`:104-111`). This is how `"MessageBox"` finds
  `MessageBoxW`.
- A separator exists: split at the **last** `\` or `/` (`:96`). The prefix must end
  exactly where a standard library name ends (`user32\Fn`, `user32.dll\Fn`), checked
  so `user321.dll\Fn` does not match `user32` (`:124-137`).
- Otherwise the prefix is a path. If it has no extension, append the platform
  extension (`:141-146`), then load it (`:150-178`).
- On Unix there is no `GetModuleHandle`, so `dlopen` is always taken and always
  reference-counted; the reference is given back after the call. A `.so` with an
  unversioned name gets one `.0` retry (`:174-176`).

**(c) Platform extension** (`Language/Keywords.cs:15-21`):

```csharp
#if WINDOWS
    public const string LibraryExtension = ".dll";
#elif OSX
    public const string LibraryExtension = ".dylib";
#else
    public const string LibraryExtension = ".so";
#endif
```

### 1.3 The type surface (`Internals/Interop/NativeType.cs:10-15`)

```csharp
internal enum NativeTypeCode : byte
{
    Invalid,
    Int, UInt, Int64, UInt64, Short, UShort, Char, UChar, Float, Double, Ptr, UPtr,
    Str, WStr, AStr, BStr, HResult, Void
}
```

`Parse` (`NativeType.cs:41-66`) dispatches on **length**, then compares in place,
case-insensitively, with no allocation and no lower-casing. Widths are
(`NativeType.cs:72-79`): 1 for `Char`/`UChar`, 2 for `Short`/`UShort`, 4 for
`Int`/`UInt`/`Float`/`HResult`, 8 for everything else, 0 for `Void`/`Invalid`.

Semantics that matter for macOS:

| Type | Bytes | Encoding / meaning |
|---|---|---|
| `Str`, `WStr` | pointer | UTF-16, NUL-terminated; `Str` is an alias of `WStr` in v2 |
| `AStr` | pointer | system ANSI code page; **UTF-8 on Unix** (`NativeType.cs:26-35`) |
| `BStr` | pointer | COM BSTR — Windows only in practice |
| `HResult` | 4 | `int`; negative means failure |
| `Void` | 0 | return value discarded |

`AStr` is the interesting one. `AnsiEncoding => Encoding.GetEncoding(0)` resolves to
UTF-8 on .NET on Unix, and the fast path narrows ASCII directly
(`NativeType.EncodeAnsi`, `:33-35`). That is exactly correct for macOS, where the
POSIX C library speaks UTF-8 and there is no ANSI code page.

### 1.4 Marshalling (`Internals/Interop/ArgumentHelper.cs`)

`ArgumentHelper` is a `ref struct` (`:43`): all of its working storage belongs to the
calling frame. `ArgumentSlot` (`:21-35`) is the per-argument cell:

```csharp
internal struct ArgumentSlot
{
    internal long Storage;      // the value, or the bytes behind a by-address argument
    internal GCHandle Handle;   // pinning for a string's characters
    internal nint Bstr;
    internal GCHandle Text;     // a StringMemory the call may write into
    internal int OutputParam;   // which parameter to copy back to, 0 = none
    internal NativeTypeCode Code;
    internal OutputTarget Kind; // Value | Ptr | Struct | Text
}
```

The four output targets (`:9-15`) are the part worth understanding: a by-address
argument is not always written back to "the variable". It may be a `Ptr` property of
an object, a struct the `Struct` machinery reads itself, or a native text buffer whose
text is taken only if the call changed it.

**By value** (`:363-447`): every numeric type coerces into `args[n]` at its declared
width. Floats are the subtle case:

```csharp
case NativeTypeCode.Float:
    floatingTypeMask |= 1UL << n;
    // The 32-bit pattern in the low half of the slot, NOT a double. The generated
    // call loads every floating slot as a double, so these eight bytes reach the
    // callee's XMM register verbatim -- and a float parameter is read from that
    // register's low 32 bits, which is exactly where they are.
    args[n] = BitConverter.SingleToInt32Bits((float)pf);
```

That single comment is the reason the CLR approach works for `Float` at all, and it is
also true for a hand-written trampoline: the low 32 bits of the register are the
`float`.

**By address** (`:298-361`): the slot's own `Storage` is seeded with the incoming
value, `args[n]` is the address of that storage, and the callee writes through it. An
in/out parameter therefore starts from the script's value. Strings are special:

- `Str`/`WStr` by reference are given the variable's own memory when it has some
  (`StringMemory.Of`), so the variable keeps its capacity and takes its length from
  the contents afterwards (`:487-498`).
- `AStr` is given a copy in the ANSI code page (`:348-349`).
- A plain `string` is pinned for the duration of the call (`:503-507`).
- `BStr` is allocated and freed around the call (`:460-468`, `:113-114`).

**Copy-back** (`:581-623`) runs after the call and dispatches on `OutputTarget`. Note
the two "leave it alone" cases at `:609-614`: a `StringBuffer`'s memory is its own,
and a string whose pointer the call did not replace keeps its variable unchanged. This
is AHK behaviour, and it is why a `Str` output argument cannot simply overwrite the
variable.

**Return conversion** (`:628-681`) narrows the register to the declared width. Ahk
defines only the low bytes of a narrow return, so `Int` truncates to 32 bits, `Char`
sign-extends from 8, and so on. `HRESULT` is converted through
`Errors.OSErrorOccurredForHR` (`:647-648`), which raises an `OSError` when the value
is negative. `AStr` reads a NUL-terminated byte string; `Str`/`WStr`/`BStr` read
UTF-16 with `Marshal.PtrToStringUni` (`:670-677`).

### 1.5 Performing the call (`Internals/Interop/NativeInvoker.cs`)

This is the piece that is *not* portable to Rust, and it is worth being explicit about
why. Keysharp does not write assembly for any ABI. It builds, at runtime, a .NET
delegate whose body is a `calli`:

```csharp
private static unsafe Delegate CreateInvoker(int n, ulong mask)
{
    var floatReturn = ((mask >> n) & 1) != 0;
    Type returnType = floatReturn ? typeof(double) : typeof(long);
    var dm = new DynamicMethod($"NativeCall_{n}_{mask}", returnType,
                               [typeof(nint), typeof(long*)], typeof(Dll).Module, true);
    var il = dm.GetILGenerator();
    // load each slot as long or double, according to the mask
    for (int i = 0; i < n; i++) { ... il.Emit(isFloat ? OpCodes.Ldind_R8 : OpCodes.Ldind_I8); }
    il.Emit(OpCodes.Ldarg_0);                 // function pointer
    il.EmitCalli(OpCodes.Calli, CallingConvention.Cdecl, returnType, paramTypes);
    il.Emit(OpCodes.Ret);
    return dm.CreateDelegate(...);
}
```

The CLR is the one that knows the platform ABI. On x64 Windows that is Win64; on x64
Linux/macOS it is System V; on ARM64 it is AAPCS64. `CallingConvention.Cdecl` is
honoured by the JIT as "the native ABI of this platform", so the same IL is correct
everywhere. That is the central trick, and it cannot be borrowed by a Rust program
without embedding a CLR.

What *is* portable is the surrounding bookkeeping:

1. **One compiled shape per signature, cached.** The key packs the argument count into
   bits 58–63 and the float mask into bits 0–57
   (`NativeInvoker.cs:72-87`). The all-integer case — every argument and the return
   an integer — has its own array indexed by count alone, so the common call is an
   array read and not a hash (`NativeInvoker.cs:23`, `:72-73`).
2. **One delegate type per return register class.** `NativeCall` returns `long`,
   `NativeCallFloat` returns `double` (`:9-10`). Which one is used is decided by bit
   `n` of the mask.
3. **A variadic shim for Win64 only** (`:89-114`, `:151-193`). Windows x64 requires
   floating-point arguments in the first four positions to be duplicated into the
   general-purpose registers, because a variadic callee reads them from the GPRs.
   Keysharp emits a tiny stub per `(function, float-pattern)`:

   ```asm
   movq rcx, xmm0      ; 66 48 0F 7E C1
   movq rdx, xmm1      ; ...
   jmp  [rip+0]        ; FF 25 00 00 00 00 <address>
   ```

   and caches it (`:143-193`). There is deliberately no ARM64 counterpart:
   AAPCS64 counts general and floating registers separately, so a value cannot occupy
   `x_n` and `v_n` at once.

For the Rust tree, the equivalent of "the CLR knows the ABI" is the hand-written
trampoline. `ahk` has three of them, and they already implement the details the CLR
would have handled:

- Win x64 (`ahk-box/src/native.rs:153`)
- System V x64, shared by Linux and macOS (`native.rs:276`)
- Apple AArch64 (`native.rs:408`)

The SysV one already sets `AL` to the number of vector registers for variadic calls
(`native.rs:312-315`, `:360`), keeps integer and float register files separate
(`:283-311`), reserves stack space in 16-byte units and aligns to 16 (`:333-340`).
The AArch64 one saves `x19`/`x30` by hand, reserves stack in 16-byte units, loads
`x0..x7` and `d0..d7`, and passes the variadic arguments in registers, which is the
Apple rule rather than the generic AAPCS64 rule (`native.rs:390-402`, `:451-552`).
That is the correct design for this tree; the report does not propose replacing it.

### 1.6 Callbacks (`Builtins/Dll.cs:154`, `Internals/Invoke/DelegateHolder.cs`)

Keysharp's `CallbackCreate` returns a native function pointer that runs a script
function. The design has three layers:

- a **slot table** (`AritySlots`) that maps a slot number to a live holder, so a
  pointer can be *cached and reused* instead of asking
  `Marshal.GetFunctionPointerForDelegate` again (`DelegateHolder.cs:9-24`);
- a **closed delegate per arity and slot** whose body is "take these arguments, look
  up the slot, forward" — the arity delegate matrix;
- **typed callbacks** (`Dll.cs:167-217`): `CallbackCreate` accepts an array of
  parameter types followed by a return type. The declared types decide only how each
  value is converted; a signature whose values all travel in integer registers reuses
  the same delegates, and only a floating-point parameter or return value needs a
  native signature of its own (`DelegateHolder.cs:28-40`, `TypedCallbackSignature`).

`CallbackFree` removes the address from the map and returns the slot
(`Dll.cs:244-254`). The `&` option passes the address of the argument list instead of
the individual arguments, and cannot be combined with typed parameters
(`Dll.cs:176-177`).

### 1.7 Memory access used by `NumGet`/`NumPut`/`StrGet`

`NativeType.ReadMemory`/`WriteMemory` (`NativeType.cs:109-215`) dereference an
arbitrary address with `Unsafe.ReadUnaligned`/`Unsafe.WriteUnaligned`. This is
unconditional on every platform: a script that reads a number at an address a native
call returned works the same on Windows, Linux and macOS. There is no process-memory
facility involved, and therefore no `/proc` dependency.

This is a design choice with a cost — a bad address crashes the process — but it is
the same cost AHK itself accepts, and it keeps the code identical cross-platform.

### 1.8 Per-platform differences in Keysharp

| Concern | Windows | Linux | macOS |
|---|---|---|---|
| Standard libs | user32/kernel32/comctl32/gdi32 | libc, libm | libSystem (covers libc/libm) |
| Extension | `.dll` | `.so` | `.dylib` |
| `W`-suffix retry | yes | no | no |
| `GetModuleHandle` pre-check | yes | no (always `dlopen`) | no (always `dlopen`) |
| Variadic float duplication | yes (shim) | not needed | not needed |
| `AStr` | ANSI code page | UTF-8 | UTF-8 |
| Callbacks | `Marshal`-based | `Marshal`-based | `Marshal`-based |
| `BStr`, `HRESULT` | meaningful | `HRESULT` meaningful, `BStr` not | `HRESULT` meaningful, `BStr` not |
| COM | real COM | D-Bus | Apple Events (`ComObject.Mac.cs`) |

Notably, Keysharp does **not** special-case macOS in `DllCall`, `NativeInvoker` or
`ArgumentHelper`. The only macOS arms are the library table, the extension, and the
`AnsiEncoding` fallback. That is the structural lesson: keep the call engine
platform-neutral, and put platform knowledge in resolution and encoding.

---

## 2. How `ahk` performs a `DllCall` today

### 2.1 Architecture

The tree splits the work the same way Keysharp does, but across a crate boundary that
is enforced by a `no_std` build:

```
crates/ahk/src/dll.rs          pure marshalling: types, target split, encode/decode
crates/ahk/src/builtins.rs     DllCall built-in: parse, marshal, copy-back
                              (desktop::Native is the capability boundary)
crates/ahk-box/src/native.rs   Libraries + trampolines: the actual call
crates/ahk-box/src/desktop.rs  LabDesktop implements ahk::desktop::Native
crates/ahk-box/src/errors.rs   errno / GetLastError
```

`dll.rs` is deliberately I/O-free: it only turns script strings and values into bytes
and back. The call itself is a capability (`ahk::desktop::Native::call_native`,
`ahk/src/desktop/mod.rs:2963-2982`) so the language crate builds for a target with no
OS.

### 2.2 The macOS path that already exists

The following are implemented and covered by macOS-gated tests in
`ahk-box/src/native.rs`:

- **System V x64 trampoline** (`native.rs:276`) with 16-byte stack alignment and the
  variadic `AL` count. The comment explicitly says macOS is the stricter of the two
  about alignment, and the code aligns even though Linux would tolerate less.
- **Apple AArch64 trampoline** (`native.rs:408`), with integer and float classes,
  stack overflow slots, and the Apple variadic rule.
- **`dlopen`/`dlsym`** (`native.rs:671-748`), with `RTLD_DEFAULT` (-2) for a call that
  names no library (`:691-692`, `:736-747`).
- **`errno` via `__error()`** on Darwin (`errors.rs:46-77`), read before and restored
  before the call so a call that does not touch it leaves it alone
  (`native.rs:1144-1147`, `:1164-1165`, `:1220-1221`).
- **Text return decoding** by direct pointer read (`native.rs:1310-1328`), so a
  function returning `char*` works without a process-memory facility.
- **Output arguments**: blocks are kept alive during the call and copied back
  afterwards (`native.rs:1168-1218`, `:1230-1234`).
- **Callback trampolines** built from Rust `extern "C"` functions
  (`ahk/src/callback.rs:379-407`), which get the platform C ABI for free.
- **`#DllLoad`** preloading into `Libraries` (`native.rs:818-831`), consulted first for
  a bare function name (`:839-870`).

The tests at `native.rs:1610-1710` call `getpid`, `strlen` and `pow`, and a
ten-argument callee, on macOS. That is the proof the ABI work is real.

### 2.3 What is missing or wrong on macOS

| # | Issue | Where | Impact |
|---|---|---|---|
| 1 | `read_memory` always opens `/proc/self/mem` | `ahk-box/src/desktop.rs:1131-1156` | `NumGet`/`NumPut`/`StrGet`/`StrPut` at a native address fail on macOS |
| 2 | `the_memory_is_written` returns `false` on non-Linux | `desktop.rs:1506-1528` | `NumPut` at a raw address fails on macOS |
| 3 | No extension defaulting (`.dylib`), no `lib` prefix, no framework mapping | `native.rs:698-712`, `:817-831` | `DllCall("mylib\fn")` and `#DllLoad "mylib"` fail unless the full file name is given |
| 4 | `parse_type` has no `HResult`, `BStr`, `Void` | `ahk/src/dll.rs:254-282` | `"HRESULT"` and `"void"` are rejected as `Invalid return type.` |
| 5 | Callback trampoline carries 4 integer args, returns integer | `ahk/src/callback.rs:379-407` | >4-argument and floating-point callbacks truncate or misbehave |
| 6 | `split_target` only splits on `\` | `ahk/src/dll.rs:291-297` | a path written with `/` is not split (minor; Windows-style is the AHK convention) |
| 6a | `Convention` (standard/cdecl) is parsed but not passed to the trampoline | `ahk/src/dll.rs:104-109`, `native.rs:1127-1148` | harmless on x64/arm64, where both conventions are the ABI; would matter only for 32-bit |
| 7 | `Str`/`WStr` are UTF-16 (correct for AHK), but macOS `wchar_t` is 4 bytes | `ahk/src/dll.rs:305-320` | no type for a C function taking `wchar_t*`; CF APIs need UTF-16 and are fine |
| 8 | A library loaded by `DllCall` is never unloaded | `native.rs:862-885` | differs from AHK/Keysharp; `+load`/`atexit` semantics and refcounts drift |
| 9 | No fault guard on Unix (`the_guard::after` returns `None`) | `native.rs:1086-1121` | a bad call kills the process; same as Keysharp off Windows, but worth documenting |

Items 1, 2, 3, 4 and 5 are the ones that stop ordinary macOS scripts from working.
Items 6–9 are parity and robustness.

---

## 3. Porting plan

### 3.1 P0 — process memory on macOS

**Keysharp idea:** memory at an address is read and written directly, on every
platform (`NativeType.cs:109-215`). There is no per-OS process-memory mechanism, so
macOS needs no special code.

**`ahk` fix:** replace the unconditional `/proc/self/mem` in `LabDesktop` with a
small platform module that has three arms.

```rust
// crates/ahk-box/src/desktop.rs
fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
    let wanted = size.max(0) as usize;
    if wanted == 0 { return Ok(Vec::new()); }

    #[cfg(target_os = "linux")]
    if let Some(guests) = self.raven.as_mut() {
        if let Some(bytes) = guests.read_memory(address as u64, wanted) {
            return Ok(bytes);
        }
    }

    crate::memory::read(address as u64, wanted)
}
```

and a `memory` module with a macOS arm:

```rust
// crates/ahk-box/src/memory.rs
#[cfg(target_os = "macos")]
pub fn read(address: u64, len: usize) -> Result<Vec<u8>, String> {
    // Fast path: our own address space. `mach_vm_read_overwrite` reports
    // KERN_INVALID_ADDRESS for an unmapped page instead of faulting the process,
    // which is the property /proc/self/mem gives Linux.
    let mut out = vec![0u8; len];
    let mut written: u64 = 0;
    let kr = unsafe {
        mach_vm_read_overwrite(
            MACH_TASK_SELF,          // the `mach_task_self_` data symbol
            address,
            len as u64,
            out.as_mut_ptr() as u64,
            &mut written,
        )
    };
    if kr == KERN_SUCCESS {
        out.truncate(written as usize);
        Ok(out)
    } else {
        // The callee can hand back an address in a mapped, readable region
        // that vm_read_overwrite refuses for protection reasons; fall back
        // to the direct read the way the reference does.
        unsafe {
            Ok(std::slice::from_raw_parts(address as *const u8, len).to_vec())
        }
    }
}
```

with the two declarations in `macos/ffi.rs`, where the other frameworks already
live:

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

For writes, use `mach_vm_write` first and fall back to `mach_vm_protect` plus a rewrite
when the page is read-only. `NumPut` into a `Buffer` already works inside the runtime;
this path only matters for an address a native call returned.

Then make `the_memory_is_written` use the same module instead of returning `false`,
and point `Clipboard::read_memory` at it so one implementation serves `NumGet`,
`NumPut`, `StrGet` and `StrPut`.

Why not just `Unsafe`-style direct dereference everywhere, as Keysharp does? Because
`ahk` already has a crash-safe `/proc/self/mem` path on Linux, and losing that
property on macOS would be a regression. `mach_vm_read_overwrite` is the Darwin
equivalent of the same guarantee.

### 3.2 P0 — library resolution

**Keysharp idea:** the resolver knows the platform's extension and its standard
libraries, and it appends the extension before loading (`NativeLibraryResolver.cs:141-146`,
`Keywords.cs:15-21`).

**`ahk` fix:** add one function in `native.rs` and use it from both `Libraries::preload`
and `Libraries::symbol`:

```rust
#[cfg(target_os = "macos")]
fn the_path_of_a_library(name: &str) -> String {
    // A path is a path: a separator anywhere means the script named a file.
    if name.contains('/') { return name.to_string(); }
    // A framework's canonical dlopen path. Covers the names a macOS script
    // reaches for first: the CoreFoundation family and AppKit.
    let known = ["CoreFoundation", "CoreGraphics", "CoreServices", "AppKit",
                 "Foundation", "IOKit", "Security", "SystemConfiguration"];
    if let Some(framework) = known.iter().find(|f| f.eq_ignore_ascii_case(name)) {
        return format!("/System/Library/Frameworks/{framework}.framework/{framework}");
    }
    if name.ends_with(".dylib") || name.ends_with(".so") || name.ends_with(".dll") {
        return name.to_string();
    }
    // Try the bare name first (dlopen also searches DYLD_* and /usr/local/lib),
    // then the two conventional spellings. The caller tries them in order.
    name.to_string()
}
```

`Libraries::symbol` then tries, for a named library, `name`, `name + ".dylib"`,
`"lib" + name + ".dylib"` in that order, stopping at the first `dlopen` that succeeds.
The same helper serves `#DllLoad`. On Linux the list is `name`, `name + ".so"`,
`"lib" + name + ".so"`; on Windows it stays as it is (the loader already appends
`.dll`).

**Cache policy.** Adopt Keysharp's rule (`Dll.cs:82-86`): a `DllCall` that names a
library loads it for the call and unloads it afterwards, and only a library pinned by
`#DllLoad` gets its addresses cached. That requires:

- `Libraries::symbol` to report whether it loaded the library for this call;
- `call_native` to `dlclose` it after the call when it did;
- `Libraries` to keep two maps: pinned libraries (from `#DllLoad`) and per-call ones.

This closes gap 8 and makes `#DllLoad` mean what it means in AHK. It is also the
correct foundation for hot-reload scenarios on macOS, where a rebuilt dylib must be
re-loadable.

### 3.3 P1 — type surface

**Keysharp idea:** `BStr`, `HResult` and `Void` are first-class codes
(`NativeType.cs:10-15`); `HRESULT` is converted through `OSError`
(`ArgumentHelper.cs:646-648`).

**`ahk` fix:** extend `NativeType` in `dll.rs`:

```rust
pub enum NativeType {
    Int, Int64, Short, Char, UChar, UShort, UInt, UInt64,
    Float, Double, Ptr, UPtr,
    Str, WStr, AStr,
    BStr,     // Windows BSTR: a UTF-16 string with a 4-byte length prefix
    HResult,  // 4-byte signed; a negative value is a failure
    Void,     // 8 bytes consumed, no value returned
}
```

`parse_type` gains `"hresult"`, `"bstr"`, `"void"` (and keeps `"str"`/`"wstr"` as
UTF-16). `width()`: `HResult` = 4, `Void` = 0. `is_integer()` must exclude `Void`;
`is_text()` includes `BStr`.

In `call_at`, the answer for `Void` must not be read at all:

```rust
let value = if native.returns == NativeType::Void {
    NativeValue::Integer(0)
} else if native.returns.is_text() { ... }
```

In `dll_call_with_the_kind`, an `HResult` return that is negative should raise the
`OSError` the dialect defines. `ahk` already has an `OSError` built-in and
`errors::the_text_of`; the check belongs next to the return conversion, not in the
desktop:

```rust
if returns == NativeType::HResult {
    let hr = answer.value ... as i32;
    if hr < 0 {
        return Err((NativeFailureKind::Invalid, RuntimeError {
            message: crate::errors::the_text_of(hr as i64),
            line,
        }));
    }
}
```

On macOS, `BStr` has no meaning. Refuse it explicitly ("BStr is a Windows type") rather
than allocating something that no macOS API will accept. `HRESULT` is still useful on
macOS for reading the 4-byte status of a compat library, even though the native status
types there are `OSStatus`, `kern_return_t` and `CFIndex`.

### 3.4 P1 — callbacks beyond four integer arguments

**Keysharp idea:** a slot table plus a delegate per arity, with typed signatures only
where floating-point registers are involved (`DelegateHolder.cs:9-40`).

**`ahk` fix (small):** widen the untyped trampoline to 8 integer arguments. The ABI
places the first 8 in `x0..x7` on Apple arm64, the first 6 in `rdi..r9` and the rest
on the stack on SysV x64, and the first 4 in `rcx..r9` and the rest on the stack on
Win x64. A Rust `extern "C" fn(usize, …, usize)` with 8 parameters is correct on all
three, because the compiler reads stack arguments if it has to.

```rust
extern "C" fn trampoline<const SLOT: usize>(
    a0: usize, a1: usize, a2: usize, a3: usize,
    a4: usize, a5: usize, a6: usize, a7: usize,
) -> usize { invoke(SLOT, [a0, a1, a2, a3, a4, a5, a6, a7]) }
```

`invoke` already passes only `entry.params` values to the script, so extra parameters
cost nothing.

**`ahk` fix (larger):** floating-point callbacks. A parameter that is a `double`
arrives in `d0`/`xmm0`, and an `extern "C" fn(usize)` cannot read it. A full
Keysharp-equivalent needs a function per float mask. Two bounded options:

1. **A small matrix.** Generate, for each arity up to 8, the signatures
   `all integers`, `first k are doubles` for `k = 1..arity`, and an all-double
   return variant. That covers the callbacks macOS APIs actually use — comparators,
   timers, event taps and `qsort`-style callbacks are integer-only; `CFSortFunction`
   and a few Core Audio callbacks are the float case.
2. **`libffi` closures** loaded with `dlopen` when a callback asks for a signature
   the matrix does not cover. `libffi` is shipped by macOS, but it is a private
   interface, so it should be the fallback and never a hard dependency.

Recommendation: do (1) first, with a clear error naming the unsupported signature;
add (2) only if a script in the corpus needs it.

Also port the `&` form (one address argument) and typed callbacks from `Dll.cs:154-237`
if v2.1 parity is a goal. The `&` form is easy: it is the existing untyped trampoline
with arity 1.

### 3.5 P2 — strings, `wchar_t` and CoreFoundation

AHK's `WStr` is UTF-16. macOS `wchar_t` is 4 bytes, and the C library's wide
functions (`wcslen`, `wcscmp`) therefore take UTF-32. Keysharp does not solve this
either: its `WStr` is UTF-16 on every platform. So this is not a regression, but it is
a documented limitation and a likely source of confusing crashes.

Two things are worth doing:

- **Document the mapping.** `AStr` → `char*` (UTF-8) works everywhere on macOS;
  `Str`/`WStr` → UTF-16 is right for CoreFoundation (`CFStringCreateWithCharacters`
  takes a `UniChar*` buffer, which is exactly what a `WStr` block is) and wrong for
  `wchar_t*`.
- **Add one type for the C wide string**, e.g. `WStr32`, encoded as UTF-32LE with a
  4-byte NUL. It is ~20 lines in `dll.rs` (`encode`, `decode`, `character_width`) and
  makes `wcscmp` callable. Keysharp has no equivalent, so this is a deliberate
  divergence; it should be named as such in the surface docs.

`BStr` remains Windows-only.

### 3.6 P2 — fault isolation (optional)

On Windows the guard converts an access violation in a script's `DllCall` into a
script error (`native.rs:1060-1085`). On macOS and Linux there is no guard, so a bad
call takes the process down. Keysharp behaves the same way off Windows, so this is not
required for parity. If it is wanted, the least risky design is:

- install a `sigaction` handler for `SIGSEGV`/`SIGBUS` on the calling thread;
- `sigsetjmp` before the call, `siglongjmp` from the handler;
- report `NativeFailure::faulted` with `EXC_BAD_ACCESS`/`SIGSEGV`.

This is fragile (it interferes with the runtime's own signal usage, and a fault inside
a callback cannot be recovered this way) and should be treated as a separate
opt-in feature, not part of macOS bring-up.

### 3.7 P3 — struct types in signatures (optional)

Keysharp's `Struct` support (`ArgumentHelper.cs:591-597`, `:685-727`) lets a
`DllCall` signature name a struct class: arguments pass the struct's storage address,
arrays decay to a pointer, and a struct return up to 8 bytes is unpacked from the
register. `ahk` has none of this in `DllCall`. It is a significant, platform-neutral
feature; on macOS it is mainly useful for CoreFoundation structs (`CGRect`, `CGPoint`)
and Mach types. Keep it out of the macOS bring-up and track it separately.

### 3.8 macOS platform hazards

These are properties of the platform, not of the implementation, and belong in the
user-facing docs for macOS `DllCall`:

1. **Library validation.** A hardened-runtime binary may only load dylibs signed by
   the same team ID unless it has `com.apple.security.cs.disable-library-validation`.
   A distributed interpreter that must load a user's plugin dylib needs that
   entitlement.
2. **All code must be signed on Apple Silicon.** An unsigned x86_64 dylib cannot be
   loaded into an arm64 process; a freshly built plugin must be at least ad-hoc
   signed (`codesign -s -`). Report `dlopen`'s `dlerror()` verbatim, because the
   message names the failing requirement.
3. **SIP.** `/usr/lib/libSystem.B.dylib` is a stub; `dlopen("libSystem.B.dylib")`
   works, but some other `/usr/lib` paths are not loadable even though the file
   exists. Failures here are normal and must surface as `Failed to load DLL.`
4. **`errno` is not a status.** Many macOS APIs return `OSStatus`/`kern_return_t`/
   `CFErrorRef` and do not touch `errno`. `A_LastError` after such a call is
   meaningless; the script must read the return value. This is a documentation item.
5. **`objc_msgSend`.** It is legal to call its address through the trampoline on
   arm64 for integer/pointer arguments. On x86_64 the float and struct-return
   variants (`objc_msgSend_fpret`, `objc_msgSend_stret`) are different functions and
   must be selected by the script. A `double` argument to `objc_msgSend` on x86_64
   needs the `_fpret` spelling for the return path; arguments themselves are fine.
6. **Blocks** (`^` closures) are not callbacks; a block needs `_Block_copy` and a
   different ABI. Do not accept a `CallbackCreate` result where an API wants a block.
7. **TCC permissions** attach to the calling process, not to `DllCall`. A script that
   calls `AXUIElementCopyAttributeValue` or `CGWindowListCopyWindowInfo` still needs
   Accessibility or Screen Recording for the interpreter binary.
8. **Architecture.** A process calls only dylibs of its own architecture (or a
   universal slice that has it). An x86_64 process under Rosetta cannot load an
   arm64-only plugin, and vice versa. Report the architecture mismatch explicitly.

---

## 4. ABI cheat sheet for the trampolines

This table is the contract the hand-written code must keep. It is the same contract
the CLR implements for Keysharp, and the reason `ahk` can skip the CLR.

| | Win x64 | SysV x64 (Linux/macOS) | Apple arm64 |
|---|---|---|---|
| Integer args | `rcx, rdx, r8, r9`, then stack | `rdi, rsi, rdx, rcx, r8, r9`, then stack | `x0..x7`, then stack |
| Float args | `xmm0..xmm3`, then stack | `xmm0..xmm7`, then stack | `d0..d7`, then stack |
| Stack alignment | 16 at call | 16 at call | 16 at call |
| Variadic ints | same as named | same as named | same as named (Apple) |
| Variadic floats | duplicate into GPRs (shim) | `AL` = # of vector regs | same as named |
| Return int | `rax` | `rax` | `x0` |
| Return float | `xmm0` | `xmm0` | `d0` |
| `float` argument | low 32 bits of `xmm0` | low 32 bits of `xmm0` | low 32 bits of `s0`/`d0` |

Checks already in place in `native.rs`: separate register files (`:283-311`),
`AL` for SysV variadic (`:312-315`), 16-byte alignment (`:333-340`), Apple variadic
rule (`:390-402`), `x19`/`x30` preservation (`:451-499`). What the tests at
`:1610-1710` do not yet cover: more than 8 stack arguments on arm64, mixed
float/integer argument classes, `float` (as opposed to `double`) arguments, and a
struct-returning callee (unsupported).

---

## 5. Test plan

### 5.1 Unit

The existing macOS-gated tests in `ahk-box/src/native.rs` are the right shape. Add:

| Test | What it proves |
|---|---|
| `the_sixth_and_seventh_arguments_are_in_registers` | SysV `rdi..r9` count |
| `the_ninth_argument_is_on_the_stack` | arm64 stack slots and 16-byte alignment |
| `a_float_argument_arrives_in_the_low_32_bits` | `float` placement |
| `an_hresult_of_a_failure_is_refused` | new `HResult` conversion |
| `a_void_return_reads_nothing` | new `Void` |
| `a_library_named_without_its_extension_loads` | `.dylib` defaulting |
| `a_framework_name_loads_by_its_canonical_path` | framework mapping |
| `a_number_is_read_at_an_address` | macOS memory read (the `NumGet` path) |
| `a_number_is_written_at_an_address` | macOS memory write |
| `a_callback_takes_eight_arguments` | widened trampoline |
| `a_callback_returns_a_double` | float callback matrix |

### 5.2 Script-level probes

Run with `#ErrorStdOut` and `#Warn All, StdOut` so a failure never opens a dialog:

```ahk
#Requires AutoHotkey v2.0
#ErrorStdOut
#Warn All, StdOut

pid := DllCall("getpid", "Int")                    ; RTLD_DEFAULT
len := DllCall("libSystem.dylib\strlen", "AStr", "hello", "Int64")
pow := DllCall("libSystem.dylib\pow", "Double", 2, "Double", 10, "Double")
buf := Buffer(16)
DllCall("libSystem.dylib\memset", "Ptr", buf, "Int", 0, "UPtr", 16)
NumPut("UInt", 0x11223344, buf, 0)
v := NumGet(buf, 0, "UInt")                        ; buffer path
p := buf.Ptr
w := NumGet(p, 0, "UInt")                          ; raw-address path (P0 fix)
MsgBox v = 0x11223344 && w = 0x11223344 ? "PASS" : "FAIL"
```

For a callback:

```ahk
#Requires AutoHotkey v2.0
#ErrorStdOut
compare(a, b, c, d, e, f, g, h) => a + b + c + d + e + f + g + h
fn := CallbackCreate(compare, "C", 8)
sum := DllCall(fn, "Int64", 1, "Int64", 2, "Int64", 3, "Int64", 4,
                   "Int64", 5, "Int64", 6, "Int64", 7, "Int64", 8, "Int64")
CallbackFree(fn)
MsgBox sum = 36 ? "PASS" : "FAIL"
```

Note that calling the callback address directly through `DllCall` is the portable way
to test it without a host API that takes a function pointer.

### 5.3 CI

`ahk` already has a macOS CI job. The new tests must be `#[cfg(target_os = "macos")]`
and must not require permissions. `mach_vm_read_overwrite` on the process's own
mapped memory needs none. Integration tests that call Accessibility or Screen
Recording APIs must be excluded from CI.

---

## 6. What to take from Keysharp, and what not to

| Take | Do not take |
|---|---|
| The five-stage split (resolve → parse → marshal → call → copy-back) | The `DynamicMethod`/`calli` engine; Rust has the trampolines |
| Per-platform standard library table and `.dylib` defaulting | `Marshal.*` APIs (`StringToBSTR`, `PtrToStringUni`) |
| "Cache an address only if the library cannot be unloaded" | The `W`-suffix retry on macOS (it is a Windows-ism) |
| Explicit output targets and a copy-back pass | `StringMemory`'s variable-capacity machinery, unless v2 `VarSetStrCapacity` parity is required — `ahk` already has `VarSetStrCapacity` and buffer rooms |
| Direct process-memory reads/writes rather than `/proc` | `Unsafe.ReadUnaligned` as the *only* path; keep `mach_vm_read_overwrite` for safety |
| `HResult` → `OSError`, `Void`, `Str` ≡ `WStr` | `BStr` on macOS |
| Slot-keyed callback pool, typed callback conversion | 32 arities and the full typed matrix on day one; start at 8 and grow |
| `AStr` = UTF-8 on Unix | `AStr` = ANSI code page on Unix; there is none |

---

## 7. Suggested commit sequence

Each step is independently testable on a Mac, and none of them touches the language
crate's `no_std` build beyond adding enum variants.

1. **`fix(macos): read and write process memory without /proc`**
   `ahk-box/src/memory.rs`, `desktop.rs:1131`, `:1506`; tests for `NumGet`/`NumPut`
   at an address.
2. **`feat(native): resolve libraries by platform extension`**
   `native.rs` path helper; `.dylib`, `lib` prefix, framework mapping; tests with
   `libSystem` and `CoreFoundation`.
3. **`feat(native): add HResult, BStr and Void to DllCall types`**
   `dll.rs`, `builtins.rs`; test `DllCall("libSystem.dylib\getpid", "HRESULT")` and a
   `void` return.
4. **`fix(callback): carry eight arguments in the trampoline`**
   `callback.rs`; the eight-argument probe.
5. **`feat(native): unload a library DllCall loaded`**
   `native.rs`/`desktop.rs`; cache only `#DllLoad`-pinned addresses.
6. **`docs(macos): DllCall platform notes`**
   `docs/surface/families/native.md`, `docs/platforms.md`: library naming, `wchar_t`,
   `errno` vs status codes, signing and library validation.
7. *(optional)* `feat(callback): floating-point callbacks` — the mask matrix.
8. *(optional)* `feat(native): WStr32 for wchar_t*` — a deliberate divergence.
9. *(optional)* `feat(native): fault guard on POSIX`.

Steps 1–4 are the ones that turn "the trampolines are correct" into "a macOS script
can use `DllCall` the way it does on Windows". Steps 5–6 are parity and
documentation. Steps 7–9 are feature work that should be scheduled on their own.

---

## Appendix A — file map

Keysharp (reference):

| File | Role |
|---|---|
| `Keysharp.Core/Builtins/Dll.cs:47` | `DllCall` entry, caches, unload |
| `Keysharp.Core/Builtins/Dll.cs:154` | `CallbackCreate` |
| `Keysharp.Core/Internals/Interop/NativeLibraryResolver.cs:32` | standard library table |
| `Keysharp.Core/Internals/Interop/NativeLibraryResolver.cs:88` | resolve path → address |
| `Keysharp.Core/Internals/Interop/NativeType.cs:41` | type parsing |
| `Keysharp.Core/Internals/Interop/NativeType.cs:109` | raw memory read/write |
| `Keysharp.Core/Internals/Interop/ArgumentHelper.cs:118` | marshalling |
| `Keysharp.Core/Internals/Interop/ArgumentHelper.cs:581` | copy-back |
| `Keysharp.Core/Internals/Interop/ArgumentHelper.cs:628` | return conversion |
| `Keysharp.Core/Internals/Interop/NativeInvoker.cs:59` | call dispatch and caches |
| `Keysharp.Core/Internals/Interop/NativeInvoker.cs:151` | Win64 variadic shim |
| `Keysharp.Core/Internals/Invoke/DelegateHolder.cs` | callback pool |
| `Keysharp.Core/Language/Keywords.cs:15` | `LibraryExtension` |

`ahk` (target):

| File | Role |
|---|---|
| `crates/ahk/src/dll.rs:254` | type parsing |
| `crates/ahk/src/dll.rs:291` | target split |
| `crates/ahk/src/dll.rs:305` | text encoding |
| `crates/ahk/src/builtins.rs:3847` | `DllCall` parsing and orchestration |
| `crates/ahk/src/builtins.rs:4069` | output copy-back |
| `crates/ahk/src/builtins.rs:4182` | argument marshalling |
| `crates/ahk/src/desktop/mod.rs:2963` | `Native` capability |
| `crates/ahk-box/src/native.rs:276` | SysV x64 trampoline |
| `crates/ahk-box/src/native.rs:408` | Apple arm64 trampoline |
| `crates/ahk-box/src/native.rs:671` | `dlopen`/`dlsym` loader |
| `crates/ahk-box/src/native.rs:1127` | `call` / `call_at` |
| `crates/ahk-box/src/desktop.rs:1131` | `read_memory` (`/proc/self/mem`) |
| `crates/ahk-box/src/desktop.rs:1425` | `Native for LabDesktop` |
| `crates/ahk-box/src/errors.rs:18` | `errno` / `GetLastError` |
| `crates/ahk/src/callback.rs:379` | callback trampolines |
| `crates/ahk-box/src/macos/ffi.rs` | Darwin framework declarations |

## Appendix B — one-sentence summary

Keysharp's `DllCall` is portable because it delegates the ABI to the CLR and keeps
platform knowledge in two tables (standard libraries and the file extension); `ahk`
has already replaced the CLR with correct hand-written trampolines, so the remaining
macOS work is to give those trampolines the same *edges* — process memory, library
naming, three type names, and an eight-argument callback — rather than to port the
call engine itself.

# Authoritative v2.1 gap analysis

This document reconciles every upstream v2.1 addition against this tree. The
authoritative sources are the official `alpha` branch
(<https://github.com/AutoHotkey/AutoHotkey/tree/alpha>), the official changes page
(`https://www.autohotkey.com/docs/alpha/v2.1-changes.htm`) and its ChangeLog
(`https://www.autohotkey.com/docs/alpha/ChangeLog.htm`), which originally covered
alpha.1 through alpha.39 and has since been audited against **`v2.1-alpha.40`**
(`836/836` symbols verified/host-only, `0` bugs in `crates/ahk/reference/audit/v2.1.tsv`).
The tree's `ahk-v2.1-dialect.md` is a cross-check,
not an authority: several of its rows were stale and have been corrected.

The baseline is `v2.0.34`
(`https://github.com/AutoHotkey/AutoHotkey/releases/tag/v2.0.34`). The
initial matrix baseline was `153ec986` (`v2.1-alpha.39`), updated through
`v2.1-alpha.40` in release `0.9.4`.

Status values:

- `carried` — implemented behind the gate and measured by a test.
- `backend` — the language crate carries the call; the desktop backend has a
  no-op or partial implementation.
- `decision` — implementing it would change semantics pinned by existing
  tests, so it needs a decision before it can be carried.
- `open` — not yet implemented in this tree.

The surface of `--dialect=v2.1 --json` has 877 names (843 of the v2 plus 34
of the gate), none reported as `pending`. Surface size is not the measure of
completion: most behavior changes reuse names already in the v2 table.

## 1. New names in the surface

| Name | Kind | Alpha | Status | Note |
|---|---|---|---|---|
| `ATan2` | function | .1 | carried | handler of the ks table |
| `WinGetEnabled`, `WinGetAlwaysOnTop` | function | .1 | carried | same handlers |
| `Throw` as a function | function form | .3 | carried | statement form retained |
| `Props` | function | .18 | carried | own and inherited names |
| `DefineProp` | function | .22 | carried | descriptor of v2.1 |
| `ObjCreateWithDataPtr`, `ObjGetDataPtr` | function | .36/.38 | carried | `ObjGetDataPtr` answers unset |
| `ObjGetDataSize`, `ObjSetDataPtr` | function | .3 | carried | handlers on struct views |
| `A_HotIf`, `A_KeybdHookInstalled`, `A_MouseHookInstalled` | variable | .14/.7 | carried | reflect live keyboard/mouse hook state |
| `Module` | class | .11 | carried | namespace object, file loading, first reference |
| `Struct`, `Struct.Ptr`, `Struct.At`, `Struct.Array` | class | .22/.23 | carried | numeric types, layout, views, `GetBoxedPointer`/`SetBoxedPointer` matching upstream C++ |
| `Int8`..`Float64` | class (10) | .23 | carried | numeric struct classes in the gate surface |
| `PropRef`, `VarRef` | class | .10 | carried | classes in the gate surface; `PropRef(obj, name)`, `&obj.prop`, `%ref%` read/write and `r.__Value` all carried |
| `Class.Call(BaseClass?, Name?)` | dynamic class | .3 | carried | `Class(Struct)`, `Class(Map)`, `Class(Name, BaseClass)` and `DefineProp(C.Prototype, ...)` carried behind the gate |
| `Error.Show` | method | .10 | carried | text goes to the report |
| `Gui.OnMessage`, `Gui.FontHandle` | method/property | .1/.32 | carried | Windows backend subclasses the window and answers the font handle; Linux GTK helper (`ahk-gui.py`) & `LabDesktop`/`X11` wire both `on-message` and `font-handle` |
| `Gui.Control.OnMessage`, `Gui.Edit.SetCue`, `Gui.ComboBox.SetCue` | method | .7 | carried | Windows subclasses the control and sends `EM_SETCUEBANNER`; Linux GTK helper wires `set_placeholder_text` (`set-cue`) and control `on-message` |
| `Object.__Ref`, `Module.__Ref`, `__Value` | method/property | .10/.33 | carried | virtual references: `&obj.prop`, `&obj[i]` and `obj.__Ref(name)` |

Four forms in the older tree document (`while … Until`, `x is unset`,
`x = unset`, `{prop: unset}` kept) are KeySharp extensions behind the shared
gate, not upstream v2.1 additions. Upstream refuses them.

## 2. Syntax and grammar

| Construct | Alpha | Status |
|---|---|---|
| `a ?? b` on any expression | .2 | carried |
| `?.`, `?[`, `?(`, `%name?%` | .2/.30 | carried |
| `??=` | .2 | carried |
| `unset` return and unset expressions | .2 | carried |
| `a !~= b` | .20/.21 | carried |
| `F(a?, b)` | .18 | carried |
| Function definition expressions, anonymous and immediate call | .3/.39 | carried |
| `struct` definition, typed field `name : Type` | .3/.22 | carried |
| Type specifier `Type[Count]`, `Type[n]`, `Type[n+1]`, call-expression factory `CString(32, "UTF-8")` | .23/.30/.38 | carried |
| Anonymous `union { ... }` | .34 | carried |
| `#Module`, `#Import`, aliases, `{*}`, named imports | .11/.20 | carried |
| `#Import Export` | .17 | carried | the runner skips the keyword when it reads the file and the runtime binds the names in the importing module's namespace |
| `#Import "file:mod"` | .24 | carried | the path is split at the last colon, the file is read from the script's directory or the search path, and the module is bound after the colon |
| import inside a function | .21/.33 | carried |
| `#StructPack N` | .19 | carried |
| `#Requires` compatibility mode | .28/.34 | carried |
| `#Warn` redefined, `#Warn UTF8` | .12/.13 | carried |
| Virtual references `&x.y`, `%ref%` | .10 | carried |
| Multiple initializer declarations as one expression | .3 | carried | the parser already reads `local a := 1, b := a + 1` as one declaration whose initializers run in order |
| Parameter default string length limit removed | .5 | carried |
| `a.%b?% ?? c` short-circuit | .34 | carried | the mark stays on the piece of the built name, the runtime skips the access instead of asking `__Get`, and the `??` default is the answer |
| `#Include <A_B>` search order | .35 | carried |

Historical forms removed during the alpha are not carried and should not be:
`#DefaultReturn`, `Import`/`Export` statements, type-string aliases,
`a?.()`/`a?.[]`, and `StructFromPtr`.

## 3. Behavior changes

| Change | Alpha | Status |
|---|---|---|
| Compatibility mode selection | .28/.34 | carried |
| Default return `unset` / blank-unset, arrow tail propagation | .28/.29 | carried |
| Unset item/property results of Array, Map, Gui, Object | .29 | carried | `Array.__Item`/`Get`, `Map.__Item`/`Get`/`Delete`, `Gui.__Item`, and `Object`/`Class` `GetMethod`/`GetOwnPropDesc` all return `unset` in v2.1 mode and keep throwing in v2.0 compatibility mode |
| Blank-unset special cases (`Array.Delete`, `ObjGetBase`, `InputHook` handlers, …) | .29 | carried | `Array.Delete`/`Pop`/`RemoveAt`, `Object.DeleteProp`, `GuiFromHwnd` and `GuiCtrlFromHwnd` answer unset behind the gate; the built-ins whose mechanism this tree refuses (`InputHook` handlers, `MenuFromHandle`, `Gui.__Item`/`FocusedCtrl`/`MenuBar`) keep the v2 answer |
| v2.0-mode translation of blank-unset crossing a caller | .29 | carried | an explicit `return unset`, a method return and a built-in with no documented answer become `""` when `#Requires AutoHotkey 2.0` selects the mode; the mode is runtime-wide, so the two reference directions are not separable |
| Array/Map `TypeError` in v2.1 mode | .35 | carried |
| Property setter receives unset `value` | .2 | carried |
| `Enumerable: false` | .34 | carried |
| `Clone` with typed properties throws `TypeError` | .34 | carried |
| `StructClass.Array` decays to `Struct.Ptr` | .34 | carried |
| Open structure definitions, forward references | .38 | carried by lazy layout |
| `StructClass.Prototype` read-only | .28 | carried |
| `GetOwnPropDesc` typed descriptors | .38 | carried |
| User-defined `Ptr` subclasses constructed | .38 | carried |
| `ListVars` unset vars | .3 | carried |
| `MouseGetPos` throws `OSError` | .9 | carried |
| `RegExReplace` keeps a NUL | .10 | carried |
| WinTitle with two `ahk_id` | .10 | carried |
| ASCII-only case insensitivity of Tab, control, Menu | .8 | carried | the menu item lookup is ASCII (`TheMenu::the_item`, proven by `windows_menu.rs`); `Choose`, the `Text`/`Value` of a list box and of a tab, and `UseTab` choose their item with ASCII folding in the v2.1 and locale folding in the v2, proven by the fake desktop and by the machine's list box and tab |
| `ahk_class` case-insensitive outside RegEx | .18 | carried |
| `ahk_opt` criterion | .25 | carried |
| UTF-8 decoding warning | .13 | carried |
| `#Warn` modes per module | .12 | carried |
| Module statements on first reference | .21 | carried |
| `#Requires` inside a function does not set module mode | .34 | carried | mode scan limited to the main module's top level |
| `HotIf` previous criterion, Menu toggles' new state | .14/.7 | carried |
| `NumGet`/`NumPut` numeric struct classes | .34 | carried |
| `RegExReplace` callback replacement | .1 | carried |
| `CallbackCreate` type array | .24 | carried |
| `ImageSearch`/`PixelSearch` omitted X/Y | .2 | carried |
| `FileCreateShortcut` `ShortcutKey` modifiers | .7 | carried |
| `TraySetIcon` also sets the script's main window icon | .14 | carried |
| `Edit` optional `Filename` | .1 | carried (function parameter and control option) |
| `DllCall` `CDecl` omission | .3 | carried |
| `void` type specifier | .30 | carried | sentinel at return-type parsing; `NativeType` unchanged |
| `DllCall`/`ComCall` `Str`/`*`/`P` with unset as null | .37 | carried |
| `DllCall`/`ComCall` struct marshaling (`Point`, `Point.Ptr`, `&pt2` VarRef output, struct return & `__value` conversion) | .22/.38 | carried (including Linux System V x86-64 `RAX:RDX` 9–16B and `sret` >16B struct returns) |
| `Menu.Show` modeless by default (`"Wait"` blocks) | .1 | carried (language crate + Linux GTK/X11 `menu-popup` modeless via `menu_show_wait`) |
| `Gui` `+DPIResize` / `-DPIResize` option | .1 | carried (accepted in `Gui()` and `Gui.Opt()` in v2.1; `ahk.manifest` carries `PerMonitorV2`; Linux GTK helper handles `dpiresize`) |
| `{Blind>^}` / `{Blind<^}` left-right modifiers & wheel remaps (`WheelUp`/`WheelDown`/`WheelLeft`/`WheelRight`) | .1/.7 | carried (parser + `Send` directive/wheel dispatch) |
| `InputHook` runtime (`Start`/`Stop`/`Wait`/`KeyOpt`, callbacks, `H` option) & `A_KeybdHookInstalled`/`A_MouseHookInstalled` | .1 | carried (full `no_std`-compatible runtime in `ahk` + Linux `evdev` keyboard/mouse hook, universal XKB layouts via `libxkbcommon.so.0` + built-in layouts, Unicode `uinput` ISO 14755 typing, and opt-in `EVIOCGRAB` in `ahk-box`; v1 `Input` command wired too) |
| Linux Wayland compositor IPC, universal screenshots & AT-SPI2 `Control*` | Linux | carried (`Hyprland`, `Sway`, `KDE KWin`, `GNOME` Mutter + `XWayland` fallback for list/activate/move/pin/minimize/maximize/restore/close; screenshots via `grim`/`spectacle`/`gnome-screenshot`/`xdg-desktop-portal`/`import`; AT-SPI2 `ControlGetText`/`ControlGetItems`/`ControlChooseIndex`/`ControlChooseString`/`ControlGetChoice`) |
| Linux native `ComObject` shims & optional Wine registry bridge | Linux | carried (`Scripting.Dictionary` incl. `d[k]`, `WScript.Shell`, `Scripting.FileSystemObject`, `WinHttp.WinHttpRequest`/`MSXML2.XMLHTTP`, `ADODB.Stream`; opt-in Wine `user.reg`/`system.reg` read/write/delete/`Loop Reg` via `AHK_WINE_REGISTRY=1` / `AHK_WINE_PREFIX`; works across v1/v2/v2.1) |
| Linux FFI (`aarch64`, `SIGSEGV` guard, `errno` `A_LastError`), `pidfd_open` `ProcessWaitClose`, `#SingleInstance`, `.desktop` metadata | Linux | carried (`aarch64-unknown-linux-gnu` AAPCS64 trampoline, `sigaction`+`__sigsetjmp` fault guard, `errno` synced to `A_LastError`, zero-CPU `pidfd_open`+`poll`, `#SingleInstance Force`/`Ignore` in `ahk-cli`, and `.desktop` `X-AHK-*` round-trip) |

## 4. Desktop, keyboard, debugger and performance

These are outside the language crate or need backend work. They are listed so
that the dialect is not mistaken for "complete" when the surface is green.

- **Desktop:** native Windows modeless menu pump & top-submenu clicks,
  `disableWindowFiltering`, `#SingleInstance`/`Reload` over
  `WM_CLOSE`, FileSelect
  filtering, `FileSetTime` with `FILE_WRITE_ATTRIBUTES`.
- **Keyboard:** dead keys, hotstring auto-replace, modal-dialog shortcuts
  (`InputHook` live capture, `KeyOpt`, callbacks, and Linux `evdev` hook are now carried).
- **Debugger:** DBGp inherited properties, `max_children`/`max_depth` defaults,
  prototype properties, function definitions separated from the outer line
  list.
- **Performance:** `Pause`, `RunWait`, `ProcessWaitClose` sleeping instead of
  polling; window-search and ternary optimizations.

## 5. Resolved decisions (matched to official C++ upstream)

- **`Struct.Ptr` / `MyStruct.Ptr` / `Struct.At` and typed pointer fields (`P1 : S2.Ptr`):**
  aligned with upstream `source/script_object.cpp` (`Object::StructPtrInvoke`,
  `GetBoxedPointer`, `SetBoxedPointer`, `StructClass_At`). A pointer box holds
  `Value : IntPtr`, `p.__Value` returns `unset` when null or a boxed struct
  view over `p.Value`, and `p.__Value := val` accepts a matching struct
  instance, `unset`, another compatible pointer struct, or a `Struct.Array`
  (throwing `TypeError` otherwise). `StructClass.At(Address)` creates a struct
  view directly at `Address`.
- **`CallbackCreate`:** matches upstream `source/lib/CCallback.cpp` — returns
  a plain integer address (no tree-only `.Types` property), rejects `&` with a
  type array, rejects `"Void"` in parameter slots, rejects `Struct.Array` as
  the return type, and marshals numeric, float, pointer, and struct arguments
  and return values in the trampoline.

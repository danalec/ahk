# The surface of v1.1.37.02

Every name of AutoHotkey v1.1.37.02, with what this runtime answers for it.

The list was measured on the binary of v1.1.37.02 (`crates/ahk/reference/ahk-v1.1.37.02.surface.tsv`), and the state of each name is the answer of `ahk --surface --dialect=v1`. The summary is:

> **474 entries: 474 answer with a value, 0 are refused, 0 are pending.**

The v1 dialect is chosen with `--dialect=v1`; see the language guide for what the dialect means. A command is written with commas and no parentheses (`StringLen, n, text`), and a function with parentheses (`StrLen(text)`).

**The shape of a parameter** says what the parameter is, in order:

| Shape | What it is |
|---|---|
| `Value` | an expression: the value reaches the handler |
| `Variable` | the **name** of a variable of the script, read by the command |
| `Output` | the **name** of a variable of the script that the command writes into |

**The number of the parameters**: `any` is the 255 of the table, which means the v1 ignores the parameters a command does not need. A command with `0` takes none.

Regenerate this chapter with `python scripts/gen-v1-reference.py`.

## The commands

A command is a name a script writes at the start of a line, with commas between the parameters.

| Name | Parameters | Shape | State |
|---|---|---|---|
| `AutoTrim` | 1 to any | `Value` | value |
| `BlockInput` | 1 to any | `Value` | value |
| `Click` | 0 to any | `Value` | value |
| `ClipWait` | 0 to any | `Value,Value` | value |
| `Control` | 1 to any | `Value,Value,Value,Value,Value,Value,Value` | value |
| `ControlClick` | 0 to any | `Value,Value,Value,Value,Value,Value,Value,Value` | value |
| `ControlFocus` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `ControlGet` | 2 to any | `Output,Value,Value,Value,Value,Value,Value,Value` | value |
| `ControlGetFocus` | 1 to any | `Output,Value,Value,Value,Value` | value |
| `ControlGetPos` | 0 to any | `Output,Output,Output,Output,Value,Value,Value,Value,Value` | value |
| `ControlGetText` | 1 to any | `Output,Value,Value,Value,Value,Value` | value |
| `ControlMove` | 0 to any | `Value,Value,Value,Value,Value,Value,Value,Value,Value` | value |
| `ControlSend` | 2 to any | `Value,Value,Value,Value,Value,Value` | value |
| `ControlSendRaw` | 2 to any | `Value,Value,Value,Value,Value,Value` | value |
| `ControlSetText` | 0 to any | `Value,Value,Value,Value,Value,Value` | value |
| `CoordMode` | 1 to any | `Value,Value` | value |
| `Critical` | 0 to any | `Value` | value |
| `DetectHiddenText` | 1 to any | `Value` | value |
| `DetectHiddenWindows` | 1 to any | `Value` | value |
| `Drive` | 1 to any | `Value,Value,Value` | value |
| `DriveGet` | 0 to any | `Output,Value,Value` | value |
| `DriveSpaceFree` | 2 to any | `Output,Value` | value |
| `Edit` | 0 to any | -- | value |
| `Else` | 0 to any | -- | value |
| `EnvAdd` | 2 to any | `Output,Value,Value` | value |
| `EnvDiv` | 2 to any | `Output,Value` | value |
| `EnvGet` | 2 to any | `Output,Value` | value |
| `EnvMult` | 2 to any | `Output,Value` | value |
| `EnvSet` | 1 to any | `Name,Value` | value |
| `EnvSub` | 2 to any | `Output,Value,Value` | value |
| `EnvUpdate` | 0 to any | -- | value |
| `Exit` | 0 to any | `Value` | value |
| `ExitApp` | 0 to any | `Value` | value |
| `FileAppend` | 0 to any | `Value,Value,Value` | value |
| `FileCopy` | 2 to any | `Value,Value,Value` | value |
| `FileCopyDir` | 2 to any | `Value,Value,Value` | value |
| `FileCreateDir` | 1 to any | `Value` | value |
| `FileCreateShortcut` | 2 to any | `Value,Value,Value,Value,Value,Value,Value,Value,Value` | value |
| `FileDelete` | 1 to any | `Value` | value |
| `FileEncoding` | 0 to any | `Value` | value |
| `FileGetAttrib` | 1 to any | `Output,Value` | value |
| `FileGetShortcut` | 1 to any | `Value,Output,Output,Output,Output,Output,Output,Output` | value |
| `FileGetSize` | 1 to any | `Output,Value,Value` | value |
| `FileGetTime` | 1 to any | `Output,Value,Value` | value |
| `FileGetVersion` | 1 to any | `Output,Value` | value |
| `FileInstall` | 2 to any | `Value,Value,Value` | value |
| `FileMove` | 2 to any | `Value,Value,Value` | value |
| `FileMoveDir` | 2 to any | `Value,Value,Value` | value |
| `FileRead` | 2 to any | `Output,Value` | value |
| `FileReadLine` | 3 to any | `Output,Value,Value` | value |
| `FileRecycle` | 1 to any | `Value` | value |
| `FileRecycleEmpty` | 0 to any | `Value` | value |
| `FileRemoveDir` | 1 to any | `Value,Value` | value |
| `FileSelectFile` | 1 to any | `Output,Value,Value,Value,Value` | value |
| `FileSelectFolder` | 1 to any | `Output,Value,Value,Value` | value |
| `FileSetAttrib` | 1 to any | `Value,Value,Value,Value` | value |
| `FileSetTime` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `FormatTime` | 1 to any | `Output,Value,Value` | value |
| `GetKeyState` | 2 to any | `Output,Value,Value` | value |
| `GroupActivate` | 1 to any | `Value,Value` | value |
| `GroupAdd` | 1 to any | `Value,Value,Value,Value,Value,Value` | value |
| `GroupClose` | 1 to any | `Value,Value` | value |
| `GroupDeactivate` | 1 to any | `Value,Value` | value |
| `Gui` | 1 to any | `Value,Value,Value,Value` | value |
| `GuiControl` | 2 to any | `Value,Value,Value` | value |
| `GuiControlGet` | 1 to any | `Output,Value,Value,Value` | value |
| `Hotkey` | 1 to any | `Value,Value,Value` | value |
| `IfEqual` | 1 to any | `Variable,Value` | value |
| `IfExist` | 1 to any | `Value` | value |
| `IfGreater` | 1 to any | `Variable,Value` | value |
| `IfGreaterOrEqual` | 1 to any | `Variable,Value` | value |
| `IfInString` | 2 to any | `Variable,Value` | value |
| `IfLess` | 1 to any | `Variable,Value` | value |
| `IfLessOrEqual` | 1 to any | `Variable,Value` | value |
| `IfMsgBox` | 1 to any | `Value` | value |
| `IfNotEqual` | 1 to any | `Variable,Value` | value |
| `IfNotExist` | 1 to any | `Value` | value |
| `IfNotInString` | 2 to any | `Variable,Value` | value |
| `IfWinActive` | 0 to any | `Value,Value,Value,Value` | value |
| `IfWinExist` | 0 to any | `Value,Value,Value,Value` | value |
| `IfWinNotActive` | 0 to any | `Value,Value,Value,Value` | value |
| `IfWinNotExist` | 0 to any | `Value,Value,Value,Value` | value |
| `ImageSearch` | 0 to any | `Output,Output,Value,Value,Value,Value,Value` | value |
| `IniDelete` | 2 to any | `Value,Value,Value` | value |
| `IniRead` | 2 to any | `Output,Value,Value,Value,Value` | value |
| `IniWrite` | 3 to any | `Value,Value,Value,Value` | value |
| `Input` | 0 to any | `Output,Value,Value,Value` | value |
| `InputBox` | 1 to any | `Output,Value,Value,Value,Value,Value,Value,Value,Value,Value,Value` | value |
| `KeyHistory` | 0 to any | -- | value |
| `KeyWait` | 1 to any | `Value,Value` | value |
| `ListHotkeys` | 0 to any | -- | value |
| `ListLines` | 0 to any | `Value` | value |
| `ListVars` | 0 to any | -- | value |
| `Menu` | 2 to any | `Value,Value,Value,Value,Value,Value` | value |
| `MouseClick` | 0 to any | `Value,Value,Value,Value,Value,Value,Value` | value |
| `MouseClickDrag` | 1 to any | `Value,Value,Value,Value,Value,Value,Value` | value |
| `MouseGetPos` | 0 to any | `Output,Output,Output,Output,Value` | value |
| `MouseMove` | 2 to any | `Value,Value,Value,Value` | value |
| `MsgBox` | 0 to any | `Value,Value,Value,Value` | value |
| `OnExit` | 0 to any | `Value` | value |
| `OutputDebug` | 1 to any | `Value` | value |
| `Pause` | 0 to any | `Value,Value` | value |
| `PixelGetColor` | 3 to any | `Output,Value,Value,Value` | value |
| `PixelSearch` | 0 to any | `Output,Output,Value,Value,Value,Value,Value,Value,Value` | value |
| `PostMessage` | 1 to any | `Value,Value,Value,Value,Value,Value,Value,Value` | value |
| `Process` | 1 to any | `Value,Value,Value` | value |
| `Progress` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `Random` | 0 to any | `Output,Value,Value` | value |
| `RegDelete` | 0 to any | `Value,Value,Value` | value |
| `RegRead` | 1 to any | `Output,Value,Value,Value` | value |
| `RegWrite` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `Reload` | 0 to any | -- | value |
| `Run` | 1 to any | `Value,Value,Value,Output` | value |
| `RunAs` | 0 to any | `Value,Value,Value` | value |
| `RunWait` | 1 to any | `Value,Value,Value,Output` | value |
| `Send` | 1 to any | `Value` | value |
| `SendEvent` | 1 to any | -- | value |
| `SendInput` | 1 to any | -- | value |
| `SendLevel` | 1 to any | `Value` | value |
| `SendMessage` | 1 to any | `Value,Value,Value,Value,Value,Value,Value,Value,Value` | value |
| `SendMode` | 1 to any | `Value` | value |
| `SendPlay` | 1 to any | -- | value |
| `SendRaw` | 1 to any | `Value` | value |
| `SetBatchLines` | 1 to any | `Value` | value |
| `SetCapsLockState` | 0 to any | `Value` | value |
| `SetControlDelay` | 1 to any | `Value` | value |
| `SetDefaultMouseSpeed` | 1 to any | `Value` | value |
| `SetEnv` | 1 to any | `Output,Value` | value |
| `SetFormat` | 2 to any | `Value,Value` | value |
| `SetKeyDelay` | 0 to any | `Value,Value,Value` | value |
| `SetMouseDelay` | 1 to any | `Value,Value` | value |
| `SetNumLockState` | 0 to any | `Value` | value |
| `SetRegView` | 1 to any | `Value` | value |
| `SetScrollLockState` | 0 to any | `Value` | value |
| `SetStoreCapsLockMode` | 1 to any | `Value` | value |
| `SetTimer` | 0 to any | `Value,Value,Value` | value |
| `SetTitleMatchMode` | 1 to any | `Value` | value |
| `SetWinDelay` | 1 to any | `Value` | value |
| `SetWorkingDir` | 1 to any | `Value` | value |
| `Shutdown` | 1 to any | `Value` | value |
| `Sleep` | 1 to any | `Value` | value |
| `Sort` | 1 to any | `Variable,Value` | value |
| `SoundBeep` | 0 to any | `Value,Value` | value |
| `SoundGet` | 1 to any | `Output,Value,Value,Value` | value |
| `SoundGetWaveVolume` | 1 to any | `Output,Value` | value |
| `SoundPlay` | 1 to any | `Value,Value` | value |
| `SoundSet` | 1 to any | `Value,Value,Value,Value` | value |
| `SoundSetWaveVolume` | 1 to any | `Value,Value` | value |
| `SplashTextOn` | 0 to any | `Value,Value,Value,Value` | value |
| `SplashTextOff` | 0 to any | -- | value |
| `SplitPath` | 1 to any | `Variable,Output,Output,Output,Output,Output` | value |
| `StatusBarGetText` | 1 to any | `Output,Value,Value,Value,Value,Value` | value |
| `StatusBarWait` | 0 to any | `Value,Value,Value,Value,Value,Value,Value,Value` | value |
| `StringCaseSense` | 1 to any | `Value` | value |
| `StringGetPos` | 3 to any | `Output,Variable,Value,Value,Value` | value |
| `StringLeft` | 3 to any | `Output,Variable,Value` | value |
| `StringLen` | 2 to any | `Output,Variable` | value |
| `StringLower` | 2 to any | `Output,Variable,Value` | value |
| `StringMid` | 3 to any | `Output,Variable,Value,Value,Value` | value |
| `StringReplace` | 3 to any | `Output,Variable,Value,Value,Value` | value |
| `StringRight` | 3 to any | `Output,Variable,Value` | value |
| `StringSplit` | 2 to any | `Output,Variable,Value,Value` | value |
| `StringTrimLeft` | 3 to any | `Output,Variable,Value` | value |
| `StringTrimRight` | 3 to any | `Output,Variable,Value` | value |
| `StringUpper` | 2 to any | `Output,Variable,Value` | value |
| `Suspend` | 0 to any | `Value` | value |
| `SysGet` | 2 to any | `Output,Value,Value` | value |
| `Thread` | 1 to any | `Value,Value,Value` | value |
| `ToolTip` | 0 to any | `Value,Value,Value,Value` | value |
| `Transform` | 2 to any | `Output,Value,Value,Value` | value |
| `TrayTip` | 0 to any | `Value,Value,Value,Value` | value |
| `URLDownloadToFile` | 2 to any | `Value,Value` | value |
| `WinActivate` | 0 to any | `Value,Value,Value,Value` | value |
| `WinActivateBottom` | 0 to any | `Value,Value,Value,Value` | value |
| `WinClose` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `WinGet` | 1 to any | `Output,Value,Value,Value,Value,Value` | value |
| `WinGetActiveStats` | 5 to any | `Output,Output,Output,Output,Output` | value |
| `WinGetActiveTitle` | 1 to any | `Output` | value |
| `WinGetClass` | 1 to any | `Output,Value,Value,Value,Value` | value |
| `WinGetPos` | 0 to any | `Output,Output,Output,Output,Value,Value,Value,Value` | value |
| `WinGetText` | 1 to any | `Output,Value,Value,Value,Value` | value |
| `WinGetTitle` | 1 to any | `Output,Value,Value,Value,Value` | value |
| `WinHide` | 0 to any | `Value,Value,Value,Value` | value |
| `WinKill` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `WinMaximize` | 0 to any | `Value,Value,Value,Value` | value |
| `WinMenuSelectItem` | 3 to any | `Value,Value,Value,Value,Value,Value,Value,Value,Value,Value,Value` | value |
| `WinMinimize` | 0 to any | `Value,Value,Value,Value` | value |
| `WinMinimizeAll` | 0 to any | -- | value |
| `WinMinimizeAllUndo` | 0 to any | -- | value |
| `WinMove` | 0 to any | `Value,Value,Value,Value,Value,Value,Value,Value` | value |
| `WinRestore` | 0 to any | `Value,Value,Value,Value` | value |
| `WinSet` | 1 to any | `Value,Value,Value,Value,Value,Value` | value |
| `WinSetTitle` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `WinShow` | 0 to any | `Value,Value,Value,Value` | value |
| `WinWait` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `WinWaitActive` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `WinWaitClose` | 0 to any | `Value,Value,Value,Value,Value` | value |
| `WinWaitNotActive` | 0 to any | `Value,Value,Value,Value,Value` | value |

## The functions

A function is a name a script calls with parentheses. The v1 has the function of the v2 beside the command of the v1: `StrLen(text)` is the function, `StringLen, n, text` the command.

| Name | Parameters | Shape | State |
|---|---|---|---|
| `Abs` | 1 to 1 | `Value` | value |
| `ACos` | 1 to 1 | `Value` | value |
| `Asc` | 1 to 1 | `Value` | value |
| `ASin` | 1 to 1 | `Value` | value |
| `ATan` | 1 to 1 | `Value` | value |
| `Ceil` | 1 to 1 | `Value` | value |
| `Chr` | 1 to 1 | `Value` | value |
| `ComObjActive` | 0 to 3 | `Value` | value |
| `ComObj` | 0 to 3 | `Value,Value,Value` | value |
| `ComObjMissing` | 0 to 3 | `Value,Value,Value` | value |
| `ComObjParameter` | 0 to 3 | `Value,Value,Value` | value |
| `ObjRawGet` | 2 to 2 | `Value,Value` | value |
| `OnClipboardChange` | 1 to 2 | `Value,Value` | value |
| `SB_SetParts` | 0 to any | `Value,Value` | value |
| `SB_SetText` | 1 to 3 | `Value,Value,Value` | value |
| `ComObjArray` | 2 to any | `Value,Value,Value,Value` | value |
| `ComObjConnect` | 1 to 2 | `Value,Value` | value |
| `ComObjCreate` | 1 to 2 | `Value,Value` | value |
| `ComObject` | 0 to 3 | `Value,Value,Value` | value |
| `ComObjError` | 0 to 1 | `Value` | value |
| `ComObjFlags` | 1 to 3 | `Value,Value,Value` | value |
| `ComObjGet` | 1 to 1 | `Value` | value |
| `ComObjQuery` | 2 to 3 | `Value,Value,Value` | value |
| `ComObjType` | 1 to 2 | `Value,Value` | value |
| `ComObjValue` | 1 to 1 | `Value` | value |
| `Cos` | 1 to 1 | `Value` | value |
| `DllCall` | 1 to any | `Value,Value,Value,Value,Value,Value` | value |
| `Exception` | 1 to 3 | `Value,Value,Value` | value |
| `Exp` | 1 to 1 | `Value` | value |
| `FileExist` | 1 to 1 | `Value` | value |
| `FileOpen` | 2 to 3 | `Value,Value,Value` | value |
| `Floor` | 1 to 1 | `Value` | value |
| `Format` | 1 to any | `Value,Value` | value |
| `Func` | 1 to 1 | `Value` | value |
| `GetKeyName` | 1 to 1 | `Value` | value |
| `GetKeySC` | 1 to 1 | `Value` | value |
| `GetKeyState` | 1 to 2 | `Value,Value` | value |
| `GetKeyVK` | 1 to 1 | `Value` | value |
| `Hotstring` | 1 to 3 | `Value,Value,Value` | value |
| `IL_Add` | 2 to 4 | `Value,Value,Value,Value` | value |
| `IL_Create` | 0 to 3 | `Value,Value,Value` | value |
| `IL_Destroy` | 1 to 1 | `Value` | value |
| `InputHook` | 0 to 3 | `Value,Value,Value` | value |
| `InStr` | 2 to 5 | `Value,Value,Value,Value,Value` | value |
| `IsByRef` | 1 to 1 | `Value` | value |
| `IsFunc` | 1 to 1 | `Value` | value |
| `IsLabel` | 1 to 1 | `Value` | value |
| `IsObject` | 1 to any | `Value` | value |
| `IsSet` | 1 to 1 | `Value` | value |
| `Ln` | 1 to 1 | `Value` | value |
| `LoadPicture` | 1 to 3 | `Value,Value,Output` | value |
| `Log` | 1 to 1 | `Value` | value |
| `LTrim` | 1 to 2 | `Value,Value` | value |
| `LV_Add` | 0 to any | `Value,Value,Value,Value` | value |
| `LV_Delete` | 0 to 1 | `Value` | value |
| `LV_GetCount` | 0 to 1 | `Value` | value |
| `LV_GetNext` | 0 to 2 | `Value,Value` | value |
| `LV_GetText` | 2 to 3 | `Output,Value,Value` | value |
| `LV_Modify` | 1 to any | `Value,Value,Value,Value,Value` | value |
| `LV_ModifyCol` | 0 to 3 | `Value,Value,Value` | value |
| `LV_SetImageList` | 1 to 2 | `Value,Value` | value |
| `Max` | 1 to any | `Value` | value |
| `MenuGetHandle` | 1 to 1 | `Value` | value |
| `MenuGetName` | 1 to 1 | `Value` | value |
| `Min` | 1 to any | `Value` | value |
| `Mod` | 2 to 2 | `Value` | value |
| `NumGet` | 1 to 3 | `Value,Value,Value` | value |
| `NumPut` | 2 to 4 | `Value,Value,Value,Value` | value |
| `ObjAddRef` | 1 to 1 | `Value` | value |
| `ObjBindMethod` | 2 to any | `Value,Value,Value` | value |
| `Object` | 0 to any | `Value,Value,Value,Value` | value |
| `ObjRawSet` | 3 to 3 | `Value,Value,Value` | value |
| `ObjRelease` | 1 to 1 | `Value` | value |
| `OnError` | 1 to 2 | `Value,Value` | value |
| `OnExit` | 1 to 2 | `Value,Value` | value |
| `OnMessage` | 1 to 3 | `Value,Value,Value` | value |
| `Ord` | 1 to 1 | `Value` | value |
| `RegExMatch` | 2 to 4 | `Value,Value,Output,Value` | value |
| `RegExReplace` | 2 to 6 | `Value,Value,Value,Output,Value,Value` | value |
| `RegisterCallback` | 1 to 4 | `Value,Value,Value,Value` | value |
| `Round` | 1 to 2 | `Value` | value |
| `RTrim` | 1 to 2 | `Value,Value` | value |
| `Sin` | 1 to 1 | `Value` | value |
| `Sqrt` | 1 to 1 | `Value` | value |
| `StrGet` | 1 to 3 | `Value,Value,Value` | value |
| `StrLen` | 1 to 1 | `Value` | value |
| `StrPut` | 1 to 4 | `Value,Value,Value,Value` | value |
| `StrReplace` | 2 to 5 | `Value,Value,Value,Output,Value` | value |
| `StrSplit` | 1 to 4 | `Value,Value,Value,Value` | value |
| `SubStr` | 2 to 3 | `Value,Value,Value` | value |
| `Tan` | 1 to 1 | `Value` | value |
| `Trim` | 1 to 2 | `Value,Value` | value |
| `TV_Add` | 1 to 3 | `Value,Value,Value` | value |
| `TV_Delete` | 0 to 1 | `Value` | value |
| `TV_Get` | 2 to 2 | `Value,Value` | value |
| `TV_GetChild` | 1 to 1 | `Value` | value |
| `TV_GetCount` | 0 to 0 | -- | value |
| `TV_GetNext` | 0 to 2 | `Value,Value` | value |
| `TV_GetParent` | 1 to 1 | `Value` | value |
| `TV_GetSelection` | 0 to 0 | -- | value |
| `TV_GetText` | 2 to 2 | `Output,Value` | value |
| `TV_Modify` | 1 to 3 | `Value,Value,Value` | value |
| `VarSetCapacity` | 1 to 3 | `Value,Value,Value` | value |
| `VerCompare` | 2 to 2 | `Value,Value` | value |
| `WinActive` | 0 to 4 | `Value,Value,Value,Value` | value |
| `WinExist` | 0 to 4 | `Value,Value,Value,Value` | value |

## The built-in variables

The v1 spells its variables with the `A_` prefix, as the v2 does, and a few of them carry both spellings: `Clipboard`, `ComSpec` and `ProgramFiles` are the ones without the prefix, and `ErrorLevel` is the one that never has it.

| Name | State |
|---|---|
| `Clipboard` | value |
| `ComSpec` | value |
| `ErrorLevel` | value |
| `ProgramFiles` | value |
| `A_AhkPath` | value |
| `A_AhkVersion` | value |
| `A_AppData` | value |
| `A_AppDataCommon` | value |
| `A_Args` | value |
| `A_AutoTrim` | value |
| `A_BatchLines` | value |
| `A_CaretX` | value |
| `A_CaretY` | value |
| `A_Clipboard` | value |
| `A_ComputerName` | value |
| `A_ComSpec` | value |
| `A_ControlDelay` | value |
| `A_CoordModeCaret` | value |
| `A_CoordModeMenu` | value |
| `A_CoordModeMouse` | value |
| `A_CoordModePixel` | value |
| `A_CoordModeToolTip` | value |
| `A_Cursor` | value |
| `A_DD` | value |
| `A_DDD` | value |
| `A_DDDD` | value |
| `A_DefaultGui` | value |
| `A_DefaultListView` | value |
| `A_DefaultMouseSpeed` | value |
| `A_DefaultTreeView` | value |
| `A_Desktop` | value |
| `A_DesktopCommon` | value |
| `A_DetectHiddenText` | value |
| `A_DetectHiddenWindows` | value |
| `A_EndChar` | value |
| `A_EventInfo` | value |
| `A_ExitReason` | value |
| `A_FileEncoding` | value |
| `A_FormatFloat` | value |
| `A_FormatInteger` | value |
| `A_Gui` | value |
| `A_GuiControl` | value |
| `A_GuiControlEvent` | value |
| `A_GuiEvent` | value |
| `A_GuiHeight` | value |
| `A_GuiWidth` | value |
| `A_GuiX` | value |
| `A_GuiY` | value |
| `A_Hour` | value |
| `A_IconFile` | value |
| `A_IconHidden` | value |
| `A_IconNumber` | value |
| `A_IconTip` | value |
| `A_Index` | value |
| `A_InitialWorkingDir` | value |
| `A_IPAddress1` | value |
| `A_Is64bitOS` | value |
| `A_IsAdmin` | value |
| `A_IsCompiled` | value |
| `A_IsCritical` | value |
| `A_IsPaused` | value |
| `A_IsSuspended` | value |
| `A_IsUnicode` | value |
| `A_KeyDelay` | value |
| `A_KeyDelayPlay` | value |
| `A_KeyDuration` | value |
| `A_KeyDurationPlay` | value |
| `A_Language` | value |
| `A_LastError` | value |
| `A_LineFile` | value |
| `A_LineNumber` | value |
| `A_ListLines` | value |
| `A_LoopField` | value |
| `A_LoopFileName` | value |
| `A_LoopReadLine` | value |
| `A_LoopRegName` | value |
| `A_MDay` | value |
| `A_Min` | value |
| `A_MM` | value |
| `A_MMM` | value |
| `A_MMMM` | value |
| `A_Mon` | value |
| `A_MouseDelay` | value |
| `A_MouseDelayPlay` | value |
| `A_MSec` | value |
| `A_MyDocuments` | value |
| `A_Now` | value |
| `A_NowUTC` | value |
| `A_NumBatchLines` | value |
| `A_OSType` | value |
| `A_OSVersion` | value |
| `A_PriorHotkey` | value |
| `A_PriorKey` | value |
| `A_ProgramFiles` | value |
| `A_Programs` | value |
| `A_ProgramsCommon` | value |
| `A_PtrSize` | value |
| `A_RegView` | value |
| `A_ScreenDPI` | value |
| `A_ScreenHeight` | value |
| `A_ScreenWidth` | value |
| `A_ScriptDir` | value |
| `A_ScriptFullPath` | value |
| `A_ScriptHwnd` | value |
| `A_ScriptName` | value |
| `A_Sec` | value |
| `A_SendLevel` | value |
| `A_SendMode` | value |
| `A_Space` | value |
| `A_StartMenu` | value |
| `A_StartMenuCommon` | value |
| `A_Startup` | value |
| `A_StartupCommon` | value |
| `A_StoreCapsLockMode` | value |
| `A_StringCaseSense` | value |
| `A_Tab` | value |
| `A_Temp` | value |
| `A_ThisFunc` | value |
| `A_ThisHotkey` | value |
| `A_ThisLabel` | value |
| `A_ThisMenu` | value |
| `A_ThisMenuItem` | value |
| `A_ThisMenuItemPos` | value |
| `A_TickCount` | value |
| `A_TimeIdle` | value |
| `A_TimeIdleKeyboard` | value |
| `A_TimeIdleMouse` | value |
| `A_TimeIdlePhysical` | value |
| `A_TimeSincePriorHotkey` | value |
| `A_TimeSinceThisHotkey` | value |
| `A_TitleMatchMode` | value |
| `A_TitleMatchModeSpeed` | value |
| `A_UserName` | value |
| `A_WDay` | value |
| `A_WinDelay` | value |
| `A_WinDir` | value |
| `A_WorkingDir` | value |
| `A_YDay` | value |
| `A_Year` | value |
| `A_YWeek` | value |
| `A_YYYY` | value |

## The directives

A directive begins with `#` and is read when the script loads.

| Name | State |
|---|---|
| `#ClipboardTimeout` | value |
| `#CommentFlag` | value |
| `#ErrorStdOut` | value |
| `#EscapeChar` | value |
| `#HotkeyInterval` | value |
| `#HotkeyModifierTimeout` | value |
| `#Hotstring` | value |
| `#If` | value |
| `#IfTimeout` | value |
| `#IfWinActive` | value |
| `#Include` | value |
| `#InputLevel` | value |
| `#InstallKeybdHook` | value |
| `#InstallMouseHook` | value |
| `#KeyHistory` | value |
| `#MaxHotkeysPerInterval` | value |
| `#MaxMem` | value |
| `#MaxThreads` | value |
| `#MaxThreadsBuffer` | value |
| `#MaxThreadsPerHotkey` | value |
| `#MenuMaskKey` | value |
| `#NoEnv` | value |
| `#NoTrayIcon` | value |
| `#Persistent` | value |
| `#Requires` | value |
| `#SingleInstance` | value |
| `#UseHook` | value |
| `#Warn` | value |
| `#WinActivateForce` | value |

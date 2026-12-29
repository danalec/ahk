"""Probe the runner for the mechanisms of the v2.1, case by case.

The instrument behind `docs/dialects/ahk-v2.1-dialect.md`. Each case is a script of
its own, because a load error of one case must not hide the answers of the
others. The runner reads the script on stdin and answers a JSON report;
this prints one line per case and dialect: the output of the run, or the
first line of the refusal.

    python scripts/probe-v2.1.py [--ahk PATH] [--dialects v2,v2.1,ks]

The default binary is `target/debug/ahk.exe` beside this script's tree.
The debug build is slow -- a case that loops may need the runner's own
`--timeout` budget to finish inside the subprocess budget -- so each run
carries `--timeout=6` and the subprocess waits fifteen seconds. A case
that answers TIMEOUT is a case to re-run with a bigger budget, not a
refusal of the language.
"""
import argparse
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_AHK = os.path.join(HERE, "..", "target", "debug", "ahk.exe")

# (label, script, dialects) -- one construct per script.
CASES = [
    ("??= token", "z := unset\nz ??= 5\nMsgBox z", ("v2", "v2.1")),
    ("??= keeps a value", "x := 3\nx ??= 5\nMsgBox x", ("v2.1",)),
    ("??= on array item", "a := [unset]\na[1] ??= 9\nMsgBox a[1]", ("v2", "v2.1")),
    ("??= on present prop", "o := {a: 3}\no.a ??= 5\nMsgBox o.a", ("v2.1",)),
    ("??= on missing prop", "o := {}\no.a ??= 5\nMsgBox o.a", ("v2.1",)),
    ("?? expression left", "F() {\n    return unset\n}\nMsgBox (F() ?? \"none\")", ("v2", "v2.1")),
    ("?? chain left", "x := unset\nMsgBox (x?.y ?? \"d\")", ("v2.1",)),
    ("?? prop left (implicit maybe)", "o := {}\nMsgBox (o.missing ?? \"d\")", ("v2", "v2.1")),
    ("optional chain ?.", "x := unset\nMsgBox (x?.a is unset)", ("v2", "v2.1")),
    ("optional chain ?[", "x := unset\nMsgBox (x?[1] is unset)", ("v2", "v2.1")),
    ("optional chain ?(", "F(a?) {\n    return a\n}\nMsgBox (F()?.z is unset)", ("v2", "v2.1")),
    ("postfix (x?)", "x := unset\nMsgBox ((x?) is unset)", ("v2", "v2.1")),
    ("%name?% dynamic", "n := unset\no := {X: 1}\nMsgBox (o.%n?% ?? \"none\")", ("v2", "v2.1")),
    ("a.%b?% ?? c short-circuit", "called := 0\nclass Box {\n    __Get(name, params) {\n        global called\n        called += 1\n        return 42\n    }\n}\no := Box()\nb := unset\nMsgBox (o.%b?% ?? 'default') '|' called", ("v2", "v2.1")),
    ("chain does not cross ()", "h := {Prop: unset}\ntry {\n    v := (h?.Prop)?.Inner\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox Type(e)\n}", ("v2.1",)),
    ("short-circuit operator", "n := 0\nBump() {\n    global n\n    return ++n\n}\nx := unset\nr := x?.v + Bump()\nMsgBox IsSet(r) \" \" n", ("v2", "v2.1")),
    ("chain write skipped", "x := unset\nx?.a := 5\nMsgBox IsSet(x)", ("v2", "v2.1")),
    ("chain write present", "o := {a: {b: 1}}\no?.a.b := 7\nMsgBox o.a.b", ("v2", "v2.1")),
    ("final ? omits param", "F(a?) {\n    return IsSet(a)\n}\nx := unset\nMsgBox F((x?.y)?)", ("v2.1",)),
    ("x is unset", "x := unset\nMsgBox (x is unset)", ("v2", "v2.1")),
    ("x is unset (has value)", "x := 5\nMsgBox (x is unset)", ("v2.1",)),
    ("x = unset", "x := unset\nMsgBox (x = unset)", ("v2", "v2.1")),
    ("while + Until", "x := 1\nwhile true\n{\n    x++\n}\nUntil (A_Index == 5)\nMsgBox x", ("v2", "v2.1")),
    ("Loop + Until", "x := 1\ny := 20\nLoop\n{\n    x *= 2\n}\nUntil x > y\nMsgBox x", ("v2", "v2.1")),
    ("for + Until", "x := 0\nfor v in [1,2,3]\n{\n    x++\n}\nUntil v = 2\nMsgBox x", ("v2", "v2.1")),
    ("!~= operator", "MsgBox (\"abc\" !~= \"\\d\")", ("v2", "v2.1")),
    ("Throw as a function", "f := Throw\nMsgBox Type(f)", ("v2", "v2.1")),
    ("Props as a function", "o := {a: 1, b: 2}\nn := \"\"\nfor p in Props(o)\n    n := n p \",\"\nMsgBox n", ("v2", "v2.1")),
    ("Props as a method", "o := {a: 1, b: 2}\nn := \"\"\nfor p in o.Props()\n    n := n p \",\"\nMsgBox n", ("v2", "v2.1")),
    ("DefineProp and Enumerable: false", "o := {}\nDefineProp(o, \"shown\", {Value: 1})\nDefineProp(o, \"hidden\", {Value: 2, Enumerable: false})\nn := \"\"\nfor p in Props(o)\n    n := n p \",\"\nMsgBox n \"|\" o.hidden", ("v2", "v2.1")),
    ("implicit AHK module", "AHK.MsgBox(\"hi\")\nMsgBox AHK.StrLen(\"abcd\")", ("v2", "v2.1")),
    ("#Module directive", "#Module MyMod\nMsgBox 1", ("v2", "v2.1")),
    ("names beside the ks", "MsgBox Type(ATan2) \"|\" Type(WinGetEnabled) \"|\" A_KeybdHookInstalled", ("v2", "v2.1")),
    ("v2.1 mode of a return", "F(x) {\n    if x\n        return 1\n}\nr := F(0)\nMsgBox IsSet(r)", ("v2", "v2.1")),
    ("Type with no parameter", "MsgBox Type()", ("v2", "v2.1")),
    ("required after optional", "F(a?, b) {\n    return (IsSet(a) ? a : \"none\") \"|\" b\n}\nMsgBox F(, \"B\")", ("v2", "v2.1")),
    ("Get answers unset", "a := [1, 2]\nm := Map(\"x\", 1)\nr := a.Get(9)\ns := m.Get(\"missing\")\nMsgBox IsSet(r) \"|\" IsSet(s)", ("v2", "v2.1")),
    ("function definition expression", "x := (f() {\n    return 5\n})()\nMsgBox x", ("v2", "v2.1")),
    ("Struct.Array and Int32[]", "a := Int32[3]\na[1] := 7\na[2] := 9\nMsgBox a[1].__Value \",\" a[2].__Value \" size=\" a.Size", ("v2", "v2.1")),
    ("Struct.Ptr", "n := Int32(42)\np := Struct.Ptr(n.Ptr)\nMsgBox (p.Ptr = n.Ptr)", ("v2", "v2.1")),
    ("StructPack", "struct S {\n    #StructPack 1\n    a : Int8, b : Int32\n}\np := S(7, 9)\nMsgBox p.Size \",\" p.a \",\" p.b", ("v2", "v2.1")),
    ("union block", "struct PAIR {\n    a : Int32, b : Int32\n}\nstruct BOTH {\n    tag : Int8\n    union {\n        i : Int32\n        pair : PAIR\n    }\n}\no := BOTH()\no.i := 9\nMsgBox o.Size \",\" o.pair.a \",\" o.i", ("v2", "v2.1")),
    ("type specifier", "struct X {\n    y : Int32[10]\n}\nz := X()\nz.y[3] := 7\nMsgBox z.Size \",\" z.y.Size \",\" z.y[3].__Value \",\" (z.y is Int32[10])", ("v2", "v2.1")),
    ("open structure", "struct FIRST {\n    later : SECOND\n}\nstruct SECOND {\n    a : Int32, b : Int32\n}\nMsgBox FIRST().Size \",\" FIRST().later.Size", ("v2", "v2.1")),
    ("Module class", "m := Module(\"AHK\")\nMsgBox Type(m)", ("v2", "v2.1")),
    ("ObjCreateWithDataPtr", "n := Int32(42)\np := ObjCreateWithDataPtr(Int32, n.Ptr)\nMsgBox (ObjGetDataPtr(p) = n.Ptr) \",\" (ObjGetDataPtr({}) is unset)", ("v2", "v2.1")),
    ("box __Value", "n := Int32(42)\nm := Int32(9)\np := Struct.Ptr(n.Ptr)\np.__Value := m.Ptr\nMsgBox (p.__Value = n.Ptr) \",\" (p.Ptr = m.Ptr)", ("v2", "v2.1")),
    ("DefineProp pack", "struct PACKED {\n}\nDefineProp(PACKED.Prototype, 'x', {type: Int8, pack: 1})\nDefineProp(PACKED.Prototype, 'y', {type: Int32, pack: 1})\nMsgBox PACKED(7, 9).Size", ("v2", "v2.1")),
    ("array count by name", "n := 3\nstruct X {\n    y : Int32[n]\n}\nz := X()\nMsgBox z.Size \",\" z.y.Length", ("v2", "v2.1")),
    ("array count expression", "n := 2\nstruct X {\n    y : Int32[n+1]\n}\nz := X()\nMsgBox z.y.Length", ("v2", "v2.1")),
    ("Error.Show", "e := Error(\"something happened\")\ne.Show()", ("v2", "v2.1")),
    ("Gui v2.1 members", "g := Gui()\nMsgBox g.FontHandle", ("v2", "v2.1")),
    ("Gui.FontHandle is the window font", "g := Gui()\nh := g.FontHandle\nMsgBox (h != 0) \"|\" (h != g.Hwnd)", ("v2", "v2.1")),
    ("GuiControl.SetCue banner", "g := Gui()\ne := g.Add(\"Edit\")\nMsgBox e.SetCue(\"hint\")", ("v2", "v2.1")),
    ("GuiControl.OnMessage handler", "g := Gui()\ne := g.Add(\"Edit\")\nMsgBox e.OnMessage(0x100, \"Handler\")", ("v2", "v2.1")),
    ("ASCII-only list Text", "g := Gui()\nl := g.Add(\"ListBox\", , \"Ä|ä|one\")\nl.Text := \"ä\"\nMsgBox l.Text", ("v2", "v2.1")),
    ("ASCII-only UseTab", "g := Gui()\nt := g.Add(\"Tab3\", , \"TabÄ|Tabä\")\nt.UseTab(\"Tabä\", true)\nMsgBox t.Text", ("v2", "v2.1")),
    ("Gui.OnMessage handler", "g := Gui()\nMsgBox g.OnMessage(0x100, \"Handler\")", ("v2", "v2.1")),
    ("Menu RTL and Wait", "m := Menu()\nm.Add(\"Item\", , \"RTL\")\nm.Show(\"Wait\")", ("v2", "v2.1")),
    ("HotIf previous", "F1() {\n    return 1\n}\nF2() {\n    return 2\n}\nHotIf(F1)\nbefore := A_HotIf\nprevious := HotIf(F2)\nMsgBox (previous = before)", ("v2.1",)),
    ("search without outputs", "z := ImageSearch(0, 0, 10, 10, \"the.png\")\nMsgBox z", ("v2", "v2.1")),
    ("DllCall without CDecl", "z := DllCall(\"msvcrt\\strlen\", \"Str\", \"abcd\", \"Int\")\nMsgBox z", ("v2", "v2.1")),
    ("DllCall Void answer", "z := DllCall(\"user32\\GetSystemMetrics\", \"Int\", 0, \"Void\")\nMsgBox IsSet(z)", ("v2", "v2.1")),
    ("CallbackCreate Void answer", "F(a, b, c, d) {\n    return 7\n}\np := CallbackCreate(F, , [\"Void\"])\nMsgBox DllCall(p, \"Int\")", ("v2", "v2.1")),
    ("shortcut key modifiers", "r := FileCreateShortcut(\"the target\", \"a.lnk\", \"\", \"\", \"\", \"\", \"a\")\nMsgBox \"[\" r \"]\"", ("v2", "v2.1")),
    ("TraySetIcon main window", "TraySetIcon \"the.ico\"\nMsgBox A_IconFile \"|\" A_IconNumber", ("v2", "v2.1")),
    ("TraySetIcon window icon number", "TraySetIcon \"the.ico\", 3\nMsgBox A_IconFile \"|\" A_IconNumber", ("v2", "v2.1")),
    ("Edit Filename", "FileAppend(\"from file\", \"v21-edit.txt\")\ng := Gui()\ne := g.Add(\"Edit\", \"Filename(v21-edit.txt)\")\nMsgBox e.Value", ("v2", "v2.1")),
    ("Edit Filename function", "try Edit(\"v21-edit.txt\")\nMsgBox \"done\"", ("v2", "v2.1")),
    ("regex callback replacement", "MsgBox RegExReplace(\"123+6567=\", \"^(\\d+)\\+(\\d+)=\", Add)\nAdd(Match) {\n    return Match[1] + Match[2]\n}", ("v2", "v2.1")),
    ("regex null replacement", "r := RegExReplace(\"a b\", \"a\", \"x\" Chr(0) \"y\")\nMsgBox StrLen(r) \"|\" r", ("v2", "v2.1")),
    ("two ahk_id criteria", "MsgBox WinExist(\"ahk_id 102 ahk_id 101\")", ("v2", "v2.1")),
    ("data pointer functions", "n := Int32(42)\nm := Int32(9)\np := ObjCreateWithDataPtr(Int32, n.Ptr)\nMsgBox ObjGetDataSize(n) \",\" (ObjGetDataPtr(p) = n.Ptr)\nObjSetDataPtr(p, m.Ptr)\nMsgBox (p.Ptr = m.Ptr)", ("v2", "v2.1")),
    ("NumGet class type", "b := Buffer(8)\nNumPut(\"Int32\", 7, b, 0)\nMsgBox NumGet(b, 0, \"Int32\")", ("v2", "v2.1")),
    ("MouseGetPos failure", "try {\n    MouseGetPos(&X, &Y)\n} catch as e {\n    MsgBox e.__Class\n}", ("v2", "v2.1")),
    ("Clone typed properties", "struct P {\n}\nDefineProp(P.Prototype, \"x\", {type: Int32})\ntry {\n    P.Prototype.Clone()\n    MsgBox \"cloned\"\n} catch as e {\n    MsgBox e.__Class\n}", ("v2", "v2.1")),
    ("struct prototype read-only", "struct P {\n    x : Int32\n}\ntry {\n    P.Prototype.newName := 5\n    MsgBox \"written\"\n} catch as e {\n    MsgBox e.Message\n}", ("v2", "v2.1")),
    ("typed descriptor", "o := {}\no.DefineProp(\"x\", {Type: Int32, Pack: 1})\nd := o.GetOwnPropDesc(\"x\")\nMsgBox (d.Type = Int32) \"|\" d.Pack", ("v2", "v2.1")),
    ("unset native argument", "F() {\n    return unset\n}\nMsgBox DllCall(\"msvcrt\\strlen\", \"Str\", F())", ("v2", "v2.1")),
    ("blank-unset delete", "a := [1, unset]\nb := a.Delete(2)\nMsgBox IsSet(b)", ("v2", "v2.1")),
    ("virtual reference", "o := {a: 3}\nr := &o.a\nr.__Value := 9\nMsgBox o.a \",\" r.__Value", ("v2", "v2.1")),
    ("reference of item", "a := [3, 4]\nr := &a[2]\n%r% := 9\nMsgBox a[2]", ("v2", "v2.1")),
    ("Ptr subclass", "class MyPtr extends Struct.Ptr {\n}\nn := Int32(42)\np := MyPtr(n.Ptr)\nMsgBox (p.Ptr = n.Ptr)", ("v2", "v2.1")),
    ("array as pointer", "a := Int32[3]\nMsgBox (a.Ptr != 0) \",\" a[1].__Value", ("v2", "v2.1")),
    ("import in function", "F() {\n    #Import M\n    return M.F()\n}\nMsgBox F()", ("v2", "v2.1")),
    ("bad item key", "a := [1, 2]\nb := {}\ntry {\n    v := a[b]\n} catch as e {\n    MsgBox e.__Class\n}", ("v2", "v2.1")),
    ("blank-unset handle", "r := GuiFromHwnd(999999)\nMsgBox IsSet(r)", ("v2", "v2.1")),
    ("blank-unset Pop", "a := [unset]\nr := a.Pop()\nMsgBox IsSet(r)", ("v2", "v2.1")),
    ("blank-unset RemoveAt", "a := [unset]\nr := a.RemoveAt(1)\nMsgBox IsSet(r)", ("v2", "v2.1")),
    ("blank-unset DeleteProp", "o := {}\nr := o.DeleteProp('missing')\nMsgBox IsSet(r)", ("v2", "v2.1")),
    ("blank-unset v2.0 translation", "#Requires AutoHotkey 2.0\nF() {\n    return unset\n}\nr := F()\nMsgBox IsSet(r)", ("v2", "v2.1")),
    ("callback type array", "F(a) {\n    return a\n}\np := CallbackCreate(F, , [\"Float64\", \"Int32\"])\nMsgBox (p > 0)", ("v2", "v2.1")),
    ("Struct.Prototype.__New", "struct INNER {\n    a : Int32\n}\nstruct OUTER {\n    inner : INNER, tail : Int32\n}\no := OUTER(INNER(7), 9)\nMsgBox o.inner.a \",\" o.tail", ("v2", "v2.1")),
    ("struct __new", "struct S {\n    value : Int32\n    __new(v) {\n        this.value := v * 2\n    }\n}\nMsgBox S(5).value", ("v2", "v2.1")),
    ("bare #Warn", "#Warn Unreachable, Off\n#Warn\nreturn\nx := 1\nMsgBox \"done\"", ("v2", "v2.1")),
    ("#Warn UTF8", "#Warn UTF8, StdOut\nMsgBox \"a\ufffd\"", ("v2", "v2.1")),
    ("ahk_class case", "MsgBox WinExist(\"ahk_class NOTEPAD\")", ("v2", "v2.1")),
    ("ahk_opt mode", "SetTitleMatchMode(3)\nMsgBox WinExist(\"Untitled ahk_opt 2\")\nSetTitleMatchMode(2)", ("v2", "v2.1")),
    ("mandatory after optional", "F(a?, b) {\n    return b\n}\nMsgBox F(, \"B\")", ("v2", "v2.1")),
    ("function def expr (named)", "x := (f() {\n    return 5\n})()\nMsgBox x", ("v2.1",)),
    ("function def expr (anon)", "x := (() {\n    return 7\n})()\nMsgBox x", ("v2.1",)),
    ("return unset", "F() {\n    return unset\n}\nMsgBox (F() is unset)", ("v2", "v2.1")),
    ("no-value return", "F() {\n}\nMsgBox (F() is unset)", ("v2.1",)),
    ("arrow tail unset", "F() {\n}\nG() => F()\nMsgBox (G() is unset)", ("v2.1",)),
    ("object literal unset prop", "o := {prop: unset}\nMsgBox ObjOwnPropCount(o)", ("v2", "v2.1")),
    ("array literal unset elem", "a := [unset]\nMsgBox a.Length", ("v2", "v2.1")),
    ("prop := unset then read", "o := {a: 1}\no.a := unset\ntry {\n    v := o.a\n    MsgBox \"read ok\"\n} catch as e {\n    MsgBox \"throw: \" Type(e)\n}\nMsgBox \"count \" ObjOwnPropCount(o)", ("v2", "v2.1")),
    ("map item := unset", "m := Map(\"k\", 1)\nm[\"k\"] := unset\nMsgBox \"has \" m.Has(\"k\") \" count \" m.Count", ("v2", "v2.1")),
    ("setter value unset", "class C {\n    stored := 0\n    p {\n        set {\n            this.stored := IsSet(value) ? 1 : 0\n        }\n    }\n}\ninst := C()\ninst.p := unset\nMsgBox inst.stored", ("v2.1",)),
    ("IsSet(member expr)", "o := {}\nMsgBox IsSet(o.missing)", ("v2", "v2.1")),
    ("IsSet(chain)", "x := unset\nMsgBox IsSet(x?.a)", ("v2", "v2.1")),
    ("Type(x?)", "x := unset\nMsgBox Type(x?)", ("v2", "v2.1")),
    ("Type() omitted", "MsgBox Type()", ("v2.1",)),
    ("assign unset to var", "x := 5\nx := unset\nMsgBox IsSet(x)", ("v2", "v2.1")),
    ("ListVars unset", "set := 7\ngone := unset\nListVars()\nMsgBox \"done\"", ("v2", "v2.1")),
    ("Map.Get absent", "m := Map()\ntry {\n    v := m.Get(\"k\")\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox Type(e)\n}", ("v2.1",)),
    ("Array.Get absent", "a := [1]\ntry {\n    v := a.Get(5)\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox Type(e)\n}", ("v2.1",)),
    ("#Module", "#Module M\nMsgBox \"hi\"", ("v2.1",)),
    ("#Import", "#Import M\nMsgBox \"hi\"", ("v2.1",)),
    ("#Import Export keyword", "#Import Export Base {*}\nMsgBox \"hi\"", ("v2", "v2.1")),
    ("#Import file:mod", "#Import \"missing.ahk:mod\"\nMsgBox \"hi\"", ("v2", "v2.1")),
    ("struct definition", "struct POINT {\n    x : Int32, y : Int32\n}\np := POINT()\nMsgBox p.Size", ("v2.1",)),
    ("struct as a name (v2)", "struct := 5\nMsgBox struct", ("v2",)),
    ("Props function", "o := {a: 1}\nfor k, v in Props(o)\n    MsgBox k", ("v2.1",)),
    ("o.Props method", "o := {a: 1}\nfor k, v in o.Props()\n    MsgBox k", ("v2.1",)),
    ("PropRef class", "o := {a: 1}\nr := PropRef(o, \"a\")\nMsgBox %r%", ("v2.1", "ks")),
    ("&prop (virtual ref)", "o := {a: 1}\nr := &o.a\n%r% := 9\nMsgBox o.a", ("v2.1",)),
    ("DefineProp function", "o := {}\nDefineProp(o, \"a\", {value: 5})\nMsgBox o.a", ("v2.1",)),
    ("Class(BaseClass)", "C := Class(Map)\nMsgBox Type(C())", ("v2.1",)),
    ("ATan2", "MsgBox ATan2(1, 1)", ("v2", "v2.1", "ks")),
    ("WinGetEnabled", "MsgBox WinGetEnabled(\"A\")", ("v2.1", "ks")),
    ("A_HotIf", "MsgBox A_HotIf", ("v2", "v2.1", "ks")),
    ("A_KeybdHookInstalled", "MsgBox A_KeybdHookInstalled", ("v2.1", "ks")),
    ("A_AhkVersion", "MsgBox A_AhkVersion", ("v2", "v2.1", "ks", "ks20")),
    ("#Requires v2.1", "#Requires AutoHotkey v2.1\nMsgBox \"met\"", ("v2", "v2.1")),
    ("#Requires v2.0 in v2.1", "#Requires AutoHotkey v2.0\nMsgBox \"met\"", ("v2.1",)),
    ("compat mode return", "#Requires AutoHotkey 2.0\nF(x) {\n    if x\n        return 5\n}\nMsgBox (F(0) is unset)", ("v2", "v2.1")),
    ("#Requires in a function", "F() {\n    #Requires AutoHotkey 2.0\n}\nF()\nG(x) {\n    if x\n        return 5\n}\nMsgBox Type(G(0))", ("v2", "v2.1")),
    ("F(a?) is v2.0", "F(a?) {\n    return IsSet(a)\n}\nMsgBox F() \" \" F(1)", ("v2", "v2.1")),
    ("var? pass-through is v2.0", "F(a?) {\n    return IsSet(a)\n}\nx := unset\nMsgBox F(x?)", ("v2",)),
    ("?? var left is v2.0", "x := unset\nMsgBox x ?? 5", ("v2",)),
]


def run(ahk, script, dialect):
    try:
        p = subprocess.run(
            [ahk, f"--dialect={dialect}", "--timeout=6", "--auto-ok"],
            input=script.encode("utf-8"),
            capture_output=True,
            timeout=15,
        )
    except subprocess.TimeoutExpired:
        return {"ok": False, "error": "TIMEOUT (subprocess budget; re-run with a bigger one)"}
    try:
        return json.loads(p.stdout.decode("utf-8"))
    except Exception:
        return {"ok": False, "error": f"(no report) rc={p.returncode}"}


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--ahk", default=DEFAULT_AHK, help="the runner to probe")
    ap.add_argument("--dialects", default=None, help="comma list; overrides the dialects of each case")
    args = ap.parse_args()
    override = tuple(args.dialects.split(",")) if args.dialects else None

    for label, script, dialects in CASES:
        for d in override or dialects:
            r = run(args.ahk, script, d)
            if r.get("ok"):
                ans = " | ".join(r.get("output", [])) or "(empty)"
                print(f"{label:38} {d:5} OK   {ans}")
            else:
                err = (r.get("error") or "").split("\n")[0][:110]
                print(f"{label:38} {d:5} FAIL {err}")


if __name__ == "__main__":
    sys.exit(main())

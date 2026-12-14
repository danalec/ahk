#Requires AutoHotkey
#SingleInstance
; The hotstrings: what fires them and what the Edit is left with. The answer
; is the file that `AHK_PROBE_LOG` names (`hook-probe.py` names it). The Edit
; of the window of this script is the window that has the focus while the
; keys come: `hook-probe.py hs-end.ahk official --own-window -- " btw "`.
thelog := EnvGet("AHK_PROBE_LOG")
g := Gui(, "AHK Hotstring Probe")
e := g.Add("Edit", "w400 h200")
g.Show("w420 h260")
e.Focus()
FileAppend("start hwnd=" g.Hwnd "`n", thelog)
::btw::
{
    FileAppend("hs ::btw:: this=" A_ThisHotkey "`n", thelog)
}
:*:afk::
{
    FileAppend("hs :*:afk: this=" A_ThisHotkey "`n", thelog)
}
:?:mid::
{
    FileAppend("hs :?:mid: this=" A_ThisHotkey "`n", thelog)
}
SetTimer () => FileAppend("edit=[" StrReplace(e.Value, "`r", "<cr>") "]`n", thelog), 700

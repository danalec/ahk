#Requires AutoHotkey
#SingleInstance
; What a hotstring sends when it fires: the keys that erase the trigger,
; the text that replaces it, and the time each one takes. The keys come from
; `mark-of-the-send.py`, which reads the events the script injects. The
; answer is the file that `AHK_PROBE_LOG` names.
thelog := EnvGet("AHK_PROBE_LOG")
g := Gui(, "AHK Send Probe")
e := g.Add("Edit", "w400 h200")
g.Show("w420 h260")
e.Focus()
FileAppend("start`n", thelog)
::btw::by the way
:*:afk::
{
    FileAppend("hs :*:afk: this=" A_ThisHotkey "`n", thelog)
}

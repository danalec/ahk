; the tree view, the status bar and the image list of the v1, measured
; against the tree
;
; The answer of this probe is the file `probe-treeview.txt` next to it:
; the count of the items of the tree, the texts of them, and the fact
; that the status bar and the image list of the machine are made.
;
; The handles of the machine are not printed: they are the machine's and
; they are not the same under the official and under the tree.
;
; The official of the v1.1.37.02 does not finish a script that creates a
; TreeView on some machines: it stays alive with the window of the script
; and it answers nothing. The harness says SKIP for a probe that the
; official cannot answer, and a probe that the official cannot answer is
; not a difference of the tree.

Gui, +Resize
Gui, Add, TreeView, MyTree
TV_Add(MyTree, "Root")
TV_Add(MyTree, "Child", "Root")

out := "the count is " TV_GetCount() "`n"
out .= "the text of the root is " TV_GetText(MyTree, "Root") "`n"
out .= "the selection is " TV_GetSelection() "`n"
out .= "the child is there: " (TV_GetChild(MyTree) ? "yes" : "no") "`n"
out .= "the parent is there: " (TV_GetParent(MyTree) ? "yes" : "no") "`n"
out .= "the next is there: " (TV_GetNext(MyTree) ? "yes" : "no") "`n"

Gui, Add, StatusBar, MyBar
SB_SetText(MyBar, "the text of the bar")
SB_SetParts(MyBar, 1, 2)
out .= "the bar is set`n"

out .= "the image list is made: " (IL_Create(2, 2) ? "yes" : "no") "`n"

FileAppend, %out%, %A_ScriptDir%/probe-treeview.txt
ExitApp

; the list view of the v1, measured against the tree
;
; The answer of this probe is the file `probe-listview.txt` next to it:
; the count of the rows, and the texts that the cells of them have.
;
; The handles of the machine are not printed: they are the machine's and
; they are not the same under the official and under the tree.
;
; The control variable needs the `v` prefix: measured on the binary of
; v1.1.37.02, `Gui, Add, ListView, MyList` is refused at load time with
; "Invalid option. Specifically: MyList" and the script never answers.

Gui, +Resize
Gui, Add, ListView, vMyList, , , 200
LV_Add(MyList, 1, 1, "First", 0)
LV_Add(MyList, 1, 2, "Second", 0)
LV_Add(MyList, 2, 1, "Third", 0)

out := "the count is " LV_GetCount(MyList) "`n"
out .= "the text of the first cell is " LV_GetText(MyList, 1, 1) "`n"
out .= "the text of the second cell is " LV_GetText(MyList, 1, 2) "`n"
out .= "the text of the row 2 is " LV_GetText(MyList, 2, 1) "`n"
out .= "the next row is " LV_GetNext(MyList, 1) "`n"

FileAppend, %out%, %A_ScriptDir%/probe-listview.txt
ExitApp

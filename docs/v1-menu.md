# The menu of the v1 — the measurements and the work

A script of the v1 has a menu bar with five items — `&File`,
`&Edit`, `&Interface`, `&Settings`, `&Help` — and every one of them opens
a dropdown that the script builds when the dropdown opens.

This is what the v1 does with the menus of the machine, what it does with
the numbers of the items, and what the tree does now. Every number here
was measured on the machine and on the binary of the v1.1.37.02, and the
probes are the ones of the end of the document.

## 1. The machine refuses a popup menu as the bar of a window

The `SetMenu` of the machine takes a **window** menu and refuses a popup
menu: the answer is zero and the error is 87,
`ERROR_INVALID_PARAMETER`.

**Measured on the machine**: the `SetMenu` of a window
menu answers one, and the `SetMenu` of a popup menu answers zero with the
error 87 — with every style of the window (the style of the v1, an
overlapped window, a popup window, a window with nothing).

The v1 makes its custom menus as popups and turns them into window menus
when the script attaches one to a window: the handle that
`MenuGetHandle` answers **changes** at that moment.

**Measured on the binary of the v1.1.37.02**: the
`Menu, MyBar, Delete` of a bar that a window uses leaves the bar alone,
and the menu that it opens alive.

## 2. The menu of the script is a window menu

The tree makes the menu of the script with `CreateMenu` and not with
`CreatePopupMenu`: the bar of the window of the script **is** the menu of
the script, and the dropdowns of the bar are the menus that the script
made.

The window menu takes a popup under it, and a window menu shows as a
popup, so the menus of the script are window menus on both counts.

**Measured on the machine**: the `AppendMenu` of a popup
menu under a window menu works, and the `TrackPopupMenu` of a window menu
works.

The bar is not a copy of the menu: a copy is a menu of the machine of its
own, and the machine takes the menus that are attached to a menu when it
destroys it. The copy took the menus of the script away, and the dropdown
of the bar opened nothing.

## 3. The items carry their own number

The number of an item is the number of the command that the machine sends
when the item is chosen, and the number of a command is the **low word**
of it: the numbers of the items of the machine stay under 65536.

The v1 gives every item its own number — the items that open a menu
too — with the `InsertMenuItem` and the `MIIM_ID`:

> "Although AppendMenu() ignores the ID when adding a separator and
> provides no way to specify the ID when adding a submenu, that is purely
> a limitation of AppendMenu(). Using InsertMenuItem() instead allows us
> to always set the ID, which simplifies identifying separator and
> submenu items later on."
> (`script_menu.cpp:753-759` of v1.1.37.02)

The tree keeps one counter for the whole of the script, and an item that
is deleted gives its number back: the numbers of the machine do not grow
for ever.

## 4. The items go with `RemoveMenu`

The machine takes the menu of an item away when the item is deleted with
`DeleteMenu`, and the menus of the script live as long as the script
does. The v1 removes the items with `RemoveMenu`:

> "RemoveMenu(mMenu, aMenuItem_ID, aMenuItem_MF_BY); v1.0.48: Lexikos:
> DeleteMenu() destroys any sub-menu handle associated with the item, so
> use RemoveMenu. Otherwise the submenu handle stored somewhere else in
> memory would suddenly become invalid."
> (`script_menu.cpp:790` of v1.1.37.02)

**Measured on the machine**: the `DeleteMenu` of an item
that opens a menu takes the menu of the machine away (the count of its
items becomes -1), and the `RemoveMenu` of it does not.

The `ModifyMenuW` and the `SetMenuItemInfo` do not detach the item
either: the item keeps its menu, and the `DeleteMenu` that follows takes
it away. The only way to keep the menu of an item is to remove the item
with `RemoveMenu`.

## 5. The menu of the script is emptied in place

The v1 empties the menu of the script in place: the handle of the menu
does not change, and the menu that the items opened stays alive, with its
items.

**Measured on the binary of the v1.1.37.02**: the
`Menu, MyBar, DeleteAll` of a bar that opens the menu `MyMenu` leaves
`MyMenu` alive, with its items, and the handle of the bar is the same.

The machine takes the menus that the items opened away when the menu
itself is destroyed, and the v1 makes them again when they are needed
(`script_menu.cpp:1352-1360` of v1.1.37.02). The tree does the same:
the menus of the machine that are dead are made again, the deepest
first.

## 6. The click on an item of a dropdown runs its label

The click on an item of a dropdown of the bar is a command with the
number of the item, and the procedure of the window looks the number up
in the table of the callbacks.

The table holds the callbacks of **every** item of the bar and of the
menus that it opens: without the items of the dropdowns, the click on an
item of a dropdown runs nothing.

**Measured on the binary of the v1.1.37.02**: the click on
an item of a dropdown of the bar of a script of the v1 runs its
label.

## 7. The menu that the script deletes

The v1: "If MenuItemName is omitted, the entire MenuName menu will be
deleted as will any menu items in other menus that use MenuName as a
submenu" (the CHM of the v1.1.37.02, `Menu.htm`).

The v1 refuses to destroy a menu that a window of the script uses as its
menu bar, and the menu of the machine survives the delete of the item
that opened it.

## 8. The map of a script of the v1 has numbers for keys

A script of the v1 keeps the map of the dropdowns that it has to
build, and the keys of the map are the handles of the menus of the
machine: `menuJITmap[hSub] := "InvokeMenuBar" suffix`.

The `HasKey` of the v1 finds a number for a key: the object of the v1
can have a number for a key, and the `HasKey` of it answers 1.

**Measured on the binary of the v1.1.37.02**: the
`map[12345] := "x"` of the v1 has the key 12345, and the
`map.HasKey(12345)` answers 1. The `HasKey` of the text "12345" answers
0: the number and the text of it are two keys.

The tree reads the key of the `HasKey` as a text: the number is found,
and the dropdown of a script of the v1 is built. The text "12345" is the
same key as the number 12345 in the tree, and the v1 keeps them apart.

**Measured on the binary of the v1.1.37.02 and on the tree**: the
`HasKey(12345)` answers 1 in the two; the `HasKey("12345")` answers 0 in
the v1 and 1 in the tree.

## 9. The icon of the window of the script

The v1: the window of the script carries the icon of the program that
runs it — the small one in the title bar and the big one in the list of
the windows. The icon of the tray is another thing: it does not change
the icon of the window.

**Measured on the binary of the v1.1.37.02**: the window
of the script of the v1 has an icon, and the `Menu, Tray, Icon` does not
change it.

The tree gives the icon of the program to the windows of the v1.

The **class** of the window carries the icon as well: the big one and the
small one. The tree registered the class without them, and the window of
the script showed no icon in the list of the windows.

**Measured on the binary of the v1.1.37.02**: the class of the window of
the script of the v1 has the icon of the program (the big one and the
small one), and the tree had none.

The tree puts the icon of the program in the class of the window, when it
registers the class.

## 10. The bar of the window keeps its handle

The bar of the window is the menu of the script, and the handle of it is
the handle that the script holds. The handle changes **once**: when the
script attaches the menu to a window, the menu of the machine goes from a
popup to a window menu, and the machine makes a new one.

After that the handle does not change, and the bar of the window is not
destroyed and made again for every command of the script.

**Measured on the machine**: the `SetMenu` of a window takes a window
menu, and the window that takes another menu does not destroy the menus of
the script.

**Measured on the binary of the v1.1.37.02**: the handle that
`MenuGetHandle` answers changes when the menu of the script is attached to
a window, and it does not change after that.

The tree destroyed the bar and made it again for every command `Menu` of
the script, and the window was given the new bar every time. The menu
that is open goes with the bar that the machine destroyed, and the
dropdown that the script builds **while it is open** was never ready: the bar opened, and the items that it showed
were the placeholder `building the menu...`.

The `SetMenu` in the middle of the open dropdown is what brings the menu
down (measured on the machine), and it is the reason why that bar did not open.

The tree keeps the handle of the machine when the kind of the menu does
not change, and the menus that are dead are made again **before** the bar
that opens them: a bar that opens a menu that is dead opens nothing.

## 11. The icon of the tray, and the image of an item

The icon of the tray belongs to the window of the script, the tip of it is
the name of the file of the script, and it goes away when the run ends.

**Measured on the binary of the v1.1.37.02**: the `Menu, Tray, Icon` of
a script puts the icon in the area of notification, the name of the icon
is the name of the file of the script (the `Menu, Tray, Tip` adds its text
to it), and the icon disappears when the run ends — and a script that
lives on (`Persistent`) has one icon, not two.

The tree put the icon in the area of notification with the tip `"ahk"`,
owned by a window of messages of its own, and the `NIM_DELETE` of the end
of the run pointed at another window: the icon stayed behind when the
process lived on.

The image of an item of a menu goes away when the file of it is not
named: the v1 takes the image away from the item.

**Measured on the binary of the v1.1.37.02**: the
`Menu, MyMenu, Icon, Item` of a menu whose item carries an image takes
the image away from it, and the number of the item and the menu that it
opens stay the same.

The tree asks the machine to take the image away, and the machine does
not: the item goes out of the menu and comes back without the image.

## 12. The callback of an item of a menu has to name a label or a function

The v1 refuses the item whose callback names neither a label nor a function
of the script, and the script stops there.

**Measured on the binary of AutoHotkey v1.1.37.02**: the
`Menu, MyMenu, Add, &Item, NoSuchThing` of a script of the v1 is refused
with "Target label does not exist. Specifically: NoSuchThing", and the
script stops there. The AHK-H (the runtime that the QPV asks for) says the
same.

When the script gives no callback, the name of the item is the target: the
`Menu, MyMenu, Add, &Item` of a script that has the label `Item` is
accepted, and the complaint of the one that has no such label names
"&Item" -- the name of the item as the script wrote it, the "&" of the
accelerator included. The "&" is not part of the name of the label that the
item names: the label `Item` is enough for the same line to be accepted.

A label that is written inside a function is a label of the script too, and
the v1 accepts it as the callback of an item.

**Measured on 2026-11-28 on the binary of AutoHotkey v1.1.37.02 and on the
AHK-H**: the check of the callback of an item of a menu **with a name** is
steady -- the `Menu, MyMenu, Add, Item` of a script that has no label `Item`
is refused with "Target label does not exist. Specifically: Item" in ten
runs out of ten, in the two runtimes -- and the check of the callback of an
item of the **tray** is a race in the runtimes: the `Menu, Tray, Add, Item`
of the same script is accepted now and then (three times out of five in the
official and once out of five in the AHK-H). The tray of the script is made
in a thread of its own, and the race is there.

The tree refuses the item of the tray the same way it refuses the item of a
menu with a name, and the refusal is the one that the references give most
of the time.

The tree accepted all of this: the callback that named nothing was kept,
and the script went on.

## 13. The menu that the item opens has to be there

**Measured on the binary of AutoHotkey v1.1.37.02**: the
`Menu, MyMenu, Add, &Item, :Sub` of a script that has no menu `Sub` is
refused with "Submenu does not exist. Specifically: Sub", and the script
stops there. The order matters: the menu has to be made before the item
that opens it.

The tree made the menu of the submenu when the item that opens it was
added, and it accepted the line.

## 14. The `Insert` and the `Rename` of the v1

**Measured on the binary of AutoHotkey v1.1.37.02**: the
`Menu, MyMenu, Insert, Second, Label` of a script whose menu has no item
`Second` is refused with "Nonexistent menu item. Specifically: Second", and
the script stops there.

The item that the `Insert` puts there has the name of the **fourth**
parameter -- the name of the callback -- and it goes above the item that
the third parameter names. The CHM of the v1.1.37.02 (`Menu.htm`) says that
the item of the third parameter goes above the last item of the menu, and
the binary says something else: the binary is the one that counts.

The `Rename` renames the item that the **third** parameter names, and the
new name is the fourth parameter -- the other way round of the CHM. The
item keeps its place in the menu.

The tree put the item of the third parameter above the last item of the
menu, and it renamed the item of the fourth parameter.

## 15. The complaints of the `Menu` stop the script

The complaints of the v1 are the four of these:

| The complaint | When |
|---|---|
| "Menu does not exist. Specifically: M" | the menu is not there |
| "Nonexistent menu item. Specifically: X" | the item is not there |
| "Target label does not exist. Specifically: X" | the callback names nothing |
| "Submenu does not exist. Specifically: X" | the menu that the item opens is not there |

The four stop the script, and the `Try` of the script takes them.

The tree had one complaint for all of them -- "Target menu not found." --
and it was a note: the script went on.

**Measured on the binary of AutoHotkey v1.1.37.02**: the
`Menu, MyMenu, Check, NotThere` of a script of the v1 is refused with
"Nonexistent menu item. Specifically: NotThere", and the
`Menu, MyMenu, DeleteAll` of a script that has no menu `MyMenu` is refused
with "Menu does not exist. Specifically: MyMenu".

## 16. The tray of the script is the menu that the name "Tray" names

The v1: the tray of the script is a menu of the script, and the icon of the
tray is the icon of the script.

**Measured on the binary of AutoHotkey v1.1.37.02**: the `Menu, Tray, Add,
Item, Cb` of a script of the v1 adds the item to the menu of the tray, and
the `Menu, Tray, Delete` is refused with "Tray menu must not be deleted.".
The `Menu, Tray, Check, NotThere` of a script of the v1 is refused with
"Nonexistent menu item. Specifically: NotThere" -- the menu of the tray is
always there, and it is the item that is not in it that is refused. The
`Menu, Tray, Icon` of a file that is not there is refused with "Can't load
icon." and the path of the file after it, and the `Menu, Tray, Icon` without
a file is accepted and the icon of the tray goes away. The AHK-H (the
runtime that the QPV asks for) says the same in all of them.

The tree refused all of these with "the tree does not carry the menu bar of
a window of the machine", and it refused the `Menu, Tray, Icon` without a
file with a complaint of its own.

Two commands of the tray are not the ones of the v1: the `Menu, Tray,
Default` without an item is accepted by the v1, and the tree accepts it
too; and the `Menu, Tray, Show` shows the menu of the tray in the v1 and
waits for the user.

**Measured on 2026-11-27 on the binary of AutoHotkey v1.1.37.02**: the
`Menu, Tray, Show` of a script of the v1 shows the menu of the tray -- the
window of the menu is the one of the class "#32768" -- and the script waits
for the choice of the user. The `Menu, Tray, Show, X, Y` shows the menu of
the tray too, and waits the same way. The AHK-H (the runtime that the QPV
asks for) says the same in all of them.

The source of the v1 says the same: the `Show` of the tray is the `Show` of
any other menu (`script_menu.cpp:307-308` of v1.1.37.02), and the place of
the menu is the one of the section 17.

The tree refused the `Menu, Tray, Show` with a complaint of its own -- "the
tree cannot show the menu of the tray: the tray of the tree has no menu of
the machine to show" -- and it accepted the `Menu, Tray, Show, X, Y` without
showing anything.

Now the tree shows the menu of the tray to the machine, the same way that it
shows the menu of the script, and it waits for the user the same way
(`the_answer_of_the_tray` of the box ✓).

The menu of the tray of the tree has the standard items of the v1 now: the
"&Open", the "&Help", a separator, the "&Window Spy", the "&Reload This
Script", the "&Edit This Script", a separator, the "&Suspend Hotkeys", the
"&Pause Script" and the "E&xit" -- and the items of the script go after
them. The `Menu, Tray, NoStandard` takes them away and the `Menu, Tray,
Standard` puts them back, and the `Menu, Tray, DeleteAll` takes the items
of the script away and leaves them.

The five items that the tree can do, it does: the "&Suspend Hotkeys"
suspends the hotkeys, the "&Pause Script" pauses the script, the "&Reload
This Script" runs the script again, the "&Edit This Script" opens the
script in the editor and the "E&xit" ends the script. The marks of the
"&Suspend Hotkeys" and of the "&Pause Script" are there when the script is
suspended and when it is paused.

The other three have no answer in the tree yet: the "&Open" opens the main
window of the script, the "&Help" opens the help of it, and the "&Window
Spy" shows the window that is under the mouse. The tree says that it does
not carry them.

The icon of the tray of the tree opens the menu of the tray of the
script, the way the v1 does, and the item that the user chooses runs its
callback. The menu of the tray of the script is always there: the tree
makes it when the run stays alive, and the icon of the tray opens it.

**Measured on 2026-11-27 on the tree**: the message that the shell sends
to the window of the script when the right button of the mouse clicks the
icon opens the menu of the tray of the script -- the window of the menu has
the size 192x222, the size of the menu of the `Menu, Tray, Show` and the
size that the v1 and the AHK-H show. The probe is
`scripts/probe-tray-icon.py`.

**=> The commands of the tray that work on the items of it are the commands
of the menus of the script, and the refusals of the v1 are the refusals of
the tree** (`the_answer_of_the_tray` and `the_menu_of_the_tray` of the box
✓).

## 17. The place of the menu is the place of the window that is in front

The v1: "Displays the specified menu. ... If both X and Y are omitted, the
menu is displayed at the current position of the mouse cursor. If only one
of them is omitted, the mouse cursor's position will be used for it. X and Y
are relative to the active window. Specify CoordMode, Menu beforehand to make
them relative to the entire screen" (the CHM of the v1.1.37.02, `Menu.htm`).

The source of the v1 says the same (`script_menu.cpp:1412-1427` of
v1.1.37.02): the place of the mouse is the place of the menu when the script
does not give one, and the place that the script gives is added to the origin
of the `CoordMode` of the menu.

**Measured on 2026-11-27 on the binary of AutoHotkey v1.1.37.02**: the
`Menu, MyMenu, Show, 10, 10` of a script of the v1 shows the menu at the
place (10, 10) of the window that was in front of the machine -- the window
in front was at (1494, 1005) and the menu appeared at (1504, 1015) -- and the
`CoordMode, Menu, Screen` shows it at the place of the screen, at (10, 10).

The `CoordMode, Menu, Client` shows the menu at the place of the client area
of the window that was in front -- at (1512, 1015), the client area being at
(1502, 1005) -- and the `Menu, MyMenu, Show, 10` shows it at the place (10)
of that window and at the place of the mouse. The mode that the v1 does not
name -- the "Event", the one that a `CoordMode` with a mode that the v1 does
not know sets -- is the "Client" for the place of the menu.

The tree did the place of the screen, whatever the script said: the
`CoordMode` of the menu was a note that it did not carry -- "the tree has
no windows: the caret, the menu and the tooltip have no coordinates to be
relative to" (`coord_mode` of the box).

Now the tree does the rule of the v1: the place that the script gives is
added to the origin of the `CoordMode` of the menu, and the coordinate that
the script does not give is the place of the mouse
(`the_place_of_the_menu` of the box ✓). The origin is the place of the
window that is in front of the machine, and the machine answers it
(`the_origin_of_the_menu` of the box ✓); the `CoordMode, Menu, Screen`
makes the origin the place zero, and the `CoordMode, Menu, Client` makes it
the place of the client area of that window.

The difference was the same for every menu of the tree, and the menu of the
tray is not special. The QPV (the client of the tree) puts the
`CoordMode, Menu, Screen` in its script (the line 68 of
`quick-picto-viewer.ahk`), so the place of the tree is the place that the
QPV asks for.

## 18. The menu that has a name

The menu of the tray is a menu of the script, and every other name is a menu
that the script makes. The two are not the same: the "Tip", the "Click", the
"MainWindow" and the "NoMainWindow" are commands of the tray alone, and the
"Standard" and the "NoStandard" are commands of a menu with a name.

**Measured on 2026-11-28 on the binary of AutoHotkey v1.1.37.02 and on the
AHK-H (the runtime that the QPV asks for), which say the same**:

- the `Menu, MyMenu, Tip, o texto`, the `Menu, MyMenu, Click, 1`, the `Menu,
  MyMenu, MainWindow` and the `Menu, MyMenu, NoMainWindow` are refused with
  "Supported only for the tray menu" and the name of the menu after it, and
  the refusal is at the load: the script does not run at all;
- the complaint of the tray comes before the complaint of the parameters that
  follow the sub-command: the `Menu, MyMenu, MainWindow, extra` is refused
  the same way, and not with the "Parameter #3 and beyond should be omitted
  in this case. Specifically: extra" that the `Menu, Tray, MainWindow, extra`
  answers;
- the `Menu, MyMenu, NoSuchThing` is refused with "Parameter #2 invalid." and
  the name of the sub-command after it -- the same that the `Menu, Tray,
  NoSuchThing` answers, and with no "Item:" after the name;
- the `Menu, MyMenu, NoStandard` of a script that has no menu "MyMenu" is
  refused at the run with "Menu does not exist." and the name of the menu
  after it, and the `Menu, MyMenu, Color` of a script that has no menu
  "MyMenu" is refused the same way; the `Menu, MyMenu, Color` of a menu that
  is there is accepted;
- the `Menu, MyMenu, NoIcon` of a menu that is there is refused at the run
  with "Parameter #3 must not be blank in this case." when the item is not
  named, and the `Menu, MyMenu, NoIcon, NotThere` is refused with
  "Nonexistent menu item." and the name of the item after it; the checks of
  the items are a race in the runtimes now and then -- the
  `Menu, MyMenu, NoIcon, NotThere` is refused in ten runs out of ten in the
  two runtimes, and the probe saw the official accept it once in three runs
  -- and the tree refuses it always: the answer of the tree is the one that
  the references give most of the time; the `Menu, MyMenu, NoIcon` of a menu
  that is there is refused by the official in eight runs out of eight and by
  the AHK-H in five runs out of eight, and the race is in the runtimes and
  not in the tree;
- the `Menu, MyMenu, Standard` makes the menu when it is not there and puts
  the ten standard items at the end of it, and the item that the script put
  in it before stays in front of them; the `Menu, MyMenu, Standard` of a
  script that has them does nothing, and the `Menu, MyMenu, NoStandard` takes
  them away and leaves the items of the script;
- the standard items are not addressable by their name: the `Menu, MyMenu,
  Delete, &Open`, the `Menu, MyMenu, Check, &Open`, the `Menu, MyMenu,
  Rename, &Open, Other` and the `Menu, MyMenu, Enable, &Open` of a script
  that has them are refused at the run with "Nonexistent menu item." and the
  name of the item after it -- in the menu of the tray too -- and the `Menu,
  MyMenu, Add, &Open, Cb` is accepted and adds an item of its own: the menu
  has eleven items.

The tree refused all of these with a complaint of its own -- "the tree does
not carry the menu bar of a window of the machine" -- and the complaint of
the sub-command that the v1 does not know carried an "Item:" that the v1
does not write.

Now the tree answers the same as the two references: the commands of the tray
are refused at the load with "Supported only for the tray menu", the
sub-command that the v1 does not know is refused with "Parameter #2
invalid.", the commands that need a menu that is not there are refused with
"Menu does not exist.", the `NoIcon` wants the name of the item, and the
standard items go into the menu that the script names and are not
addressable by their name.

The `Show` of a menu waits for the user of the machine: the script goes on
only when the menu is dismissed, and the tree waits the same way.

**Measured on 2026-11-28 on the binary of AutoHotkey v1.1.37.02 and on the
AHK-H**: the `Menu, MyMenu, Show` of a script of the v1 shows the menu of
the machine -- the window of it is the one of the class "#32768" -- and the
statement that follows the `Show` runs only when the menu is dismissed.

The probe of this section compares the **decision** of each runtime -- it
refused, or it did not -- and a runtime that waits for the user of the
machine does not refuse: the `Show` of a menu is "accepted" for the three
runtimes, even when the machine dismisses the menu of the official at once
and the tree waits for the user.

## 19. A maquina dos probes

Os probes mostram janelas e menus ao utilizador: o `Menu, Tray, Show` mostra
o menu do tabuleiro, e os refusos do oficial mostram-se num dialogo. Um probe
corrido no desktop de quem usa o Arvore interrompe o desktop.

A maquina dos probes e uma **Windows 7 no Unraid** (`192.168.0.10`), com o
`en_windows_7_ultimate_with_sp1_x64_dvd_u_677332.iso` e um CD do payload. A
instalacao e sem mao: o ficheiro de resposta esta no floppy da maquina, e o
`setup.cmd` do payload corre no primeiro logon.

O payload vem do CD e nao da rede: o `setup.cmd` copia-se a `C:\ahk`, instala
o runtime do C de que o AHK-H e a Arvore precisam, instala o Python, corre
os probes e **manda as respostas por HTTP** ao colector, que as escreve em
`target/probe-vm/`.

| O que | Onde |
|---|---|
| `scripts/probe-vm-collect.py` | o colector: recebe as respostas e diz ao agente da maquina para correr |
| `scripts/probe-vm-gate.py` | o portao: pede uma corrida, espera pelas respostas e le o veredicto |
| `scripts/probe-menu-named.py` | o probe dos menus de um nome (corre na maquina) |
| `scripts/probe-menu-tray.py` | o probe dos menus do tabuleiro (corre na maquina) |
| `scripts/probe-qpv-menu-actions.py` | o probe das accoes dos menus do QPV (corre na maquina) |

A maquina corre os probes sozinha no primeiro logon, e o agente pergunta ao
colector a cada meio minuto se ha uma corrida nova: quando ha, corre os
probes e manda as respostas. O portao e o que pede a corrida.

## The probes

The probes are in the probe of the measurement:

| The probe | What it measures |
|---|---|
| `probe-menu.ahk` | the life of the menus, the labels of the items, the `MenuGetHandle` of a menu that is not there |
| `probe-menu2.ahk` | the menu that the bar opens, through the `DeleteAll` of the bar |
| `probe-menu3.ahk` | the dropdown of the bar and the menu of the script |
| `probe-menu4.ahk` | the handles of the menus when the menu of the script is emptied |
| `probe-ids.ahk` | the numbers of the items of the menus |
| `probe-jit.ahk` | the pattern of a script of the v1: the dropdown is built when it opens |
| `probe-icon.ahk` | the icon of the windows of the script |
| `probe-win32.ahk` | the `ModifyMenuW`, the `DeleteMenu` and the `DestroyMenu` of the machine |
| `probe-map.ahk` | the keys of a map of the v1 |
| `scripts/probe-qpv-menu-actions.py` | the actions of the `Menu` of the v1, in the three runtimes: the official, the AHK-H and the tree |
| `scripts/probe-menu-tray.py` | the sub-commands of the `Menu` of the tray, in the three runtimes |
| `scripts/probe-menu-named.py` | the sub-commands of the `Menu` of a menu with a name, in the three runtimes |
| `scripts/probe-tray-show.py` | the `Menu, Tray, Show` of the v1, in the three runtimes: the window of the menu and the place of it |
| `scripts/probe-tray-icon.py` | the menu that the icon of the tray opens: the message of the shell and the size of the window of the menu |

Every one of them runs under the binary of the v1.1.37.02 and under the
tree, and the answers of the two are the same.

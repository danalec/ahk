# Backend pulpitu

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: Polski


Język nie wykonuje własnego I/O. Wszystko, co skrypt robi z maszyną --
wciśnięcie klawisza, ruch wskaźnika, odczyt piksela, spojrzenie na okno, odczyt
schowka, wywołanie biblioteki -- idzie przez jeden trait, a crate, który go
implementuje, to `ahk-box`. Ta implementacja jest tematem tego dokumentu.

Wersja krótka, od której warto zacząć: **backend to pulpit Linuksa.** Jego
klawiatura to urządzenie uinput, jego wskaźnik to urządzenie uinput, jego ekran
jest czytany przez `grim`, jego okna dialogowe to `zenity`, jego dźwięk to
`pactl`. Na hoście, który nie jest Linuksem, crate nadal się kompiluje, a każda
z tych czynności odpowiada powodem -- `NotLinux`, gdy prymityw jest urządzeniem
jądra, albo błędem programu, który prymityw wywołuje przez powłokę
(`grim failed: sh: line 0: grim: not found`), gdy nim nie jest. Nie odpowiada
złą wartością i nie odpowiada `false`. Ta odmowa jest uczciwa i warto ją znać,
ale to odpowiedź skrzynki, a nie skryptu na innym hoście: Windows, macOS
i FreeBSD mają natywne backendy, które odpowiadają swoim maszynom
([platforms.md](../../platforms.md)).

Pliki, sieć (`curl`) i wywołania natywne (biblioteka samego hosta) należą do
programu, a nie do pulpitu; na pozostałych hostach natywne backendy odpowiadają
także na resztę.

Skrzynka niesie też **GUI i menu** (przez pomocnika GTK okna), **model
obiektowy sesji** (D-Bus, którego obiektem jest `DBusObject`, oraz gościa
skrzynki dla `ProgID`-ów, które istnieją tylko na Windows), **komunikaty
i zdarzenia X11** oraz **czytanie pamięci procesu** (`/proc/self/mem`). Opisano
je na końcu tego dokumentu.

## Rozdziały szczegółowe

- [Zdolności, wejście, okna, skróty klawiszowe i GUI](../../backend/capabilities.md) — klawiatura, wskaźnik, ekran, okna, schowek, dźwięk, okna dialogowe, pliki, sieć, procesy urządzeń, skróty klawiszowe, komunikaty i zdarzenia X11 oraz GUI i menu GTK
- [Wywołania natywne, zmienne, COM/D-Bus, Wayland/XKB i pamięć](../../backend/native-and-ipc.md) — `DllCall`, mapowanie bibliotek Win32, zmienne maszyny i środowiska, natywne shimy COM i `DBusObject`, uniwersalne XKB/Wayland/AT-SPI2 oraz `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) i [desktop-backend-windows.md](desktop-backend-windows.md) — szczegóły natywnego backendu Windows
- [platforms.md](../../platforms.md) — macierz platform dla Linuksa, Windows, macOS i FreeBSD

## Siedemnaście zdolności

`ahk::desktop::Desktop` to suma siedemnastu traitów i nie ma własnej metody.
Pulpit pisze te, które ma, a metody, których nie napisał, przechodzą na wartość
domyślną; większość domyślnych odmawia zdaniem typu "this desktop cannot ...",
a kilka odpowiada pustą wartością maszyny, która nic nie mówi.

| Trait | Do czego służy | Skrzynka go implementuje |
| --- | --- | --- |
| `Keyboard` | Pisanie tekstu, wciśnięcie klawisza, przytrzymanie klawisza, odczyt, które klawisze są wciśnięte. | Tak, przez uinput. |
| `Pointer` | Kliknięcie, ruch, przytrzymanie i puszczenie przycisku, odczyt pozycji, ustawienie szybkości i opóźnienia. | Tak, przez bezwzględne urządzenie uinput. |
| `Screen` | Przechwycenie obszaru, odczyt piksela, wyszukanie koloru, odczyt rozmiaru ekranu. | Tak, przez `grim`. |
| `WindowsRead` | Czy okno jest aktywne, czy jakieś istnieje, tytuł aktywnego. | Tak, przez kompozytor. |
| `WindowsChange` | Zmiana okna: przesunięcie, zapis tytułu, aktywacja, zamknięcie. | Tak, przez kompozytor. |
| `Processes` | Uruchomienie polecenia, start programu, odczyt i zapis zmiennej środowiska. | Tak, przez `sh -c`. |
| `Files` | Każda operacja na pliku, folderze i ini oraz katalog roboczy. | Tak, na systemie plików. |
| `Clipboard` | Odczyt tekstu schowka i jego zapis. | Tak, przez `wl-paste` / `wl-copy` lub `xclip` / `xsel`. |
| `Timers` | Czy pulpit przejmuje timery. | Tak -- i nie przejmuje ich. |
| `Hotkeys` | Rejestracja skrótu klawiszowego, usunięcie go, wypisanie ich, pytanie, który zadziałał. | Tak, przez obserwację klawiatury. |
| `Native` | Wywołanie funkcji z biblioteki. | Tak, przez trampolinę. |
| `Com` | Model obiektowy sesji: obiekt innego programu i jego elementy. | Tak, przez D-Bus, przez shimy COM z v1 i przez gościa dla `ProgID`-ów Windows. |
| `Sound` | Odczyt i ustawienie głośności, odczyt i ustawienie wyciszenia, odtwarzanie pliku, odtwarzanie tonu. | Tak, przez `pactl` i `paplay`. |
| `Machine` | Użytkownik, komputer, powłoka, foldery, wersja, język, podniesienie uprawnień, czasy bezczynności. | Tak, z maszyny Linuksa. |
| `Dialogs` | Okno wprowadzania, wybór pliku, wybór folderu. | Tak, przez `zenity`. |
| `Network` | Pobranie pliku. | Tak, przez `curl`. |
| `Pictures` | Ładowanie obrazu, szukanie obrazu na ekranie. | Tak, przez crate `png` i `grim`. |

Okna to dwa traity, a nie jeden: `WindowsRead` pyta maszynę, a `WindowsChange`
do niej pisze. Nazwa, która zadaje pytanie, i nazwa, która coś zapisuje, nie
potrzebują tej samej możliwości maszyny, a host, który niesie jedną z nich, nie
musi nieść drugiej. Trait `Windows` to suma obu i nie ma własnej metody: to
nazwa, którą nosi `Desktop`, i nazwa, którą znają wywołujący.

Decyzja projektowa stojąca za podziałem jest w samym traicie: pulpit
z klawiaturą i bez wskaźnika mówi o tym tylko w sprawie wskaźnika, a skrypt,
który prosi o wskaźnik, słyszy, dlaczego go nie ma. Nie ma implementacji
domyślnej dla wszystkich, więc nowy implementator pisze wszystkie siedemnaście,
a kompilator pilnuje, by żadnego nie zapomniał.

Wynikająca z tego reguła: **pytanie, na które maszyna nie umie odpowiedzieć,
kończy się błędem z powodem.** Nie odpowiada `false` ani zerem. Skrypt, który
nie umie stwierdzić, czy właściwe okno jest z przodu, musi się zatrzymać, bo
skrypt piszący w złym oknie jest gorszy niż skrypt, który zawodzi.

## Platformy obok siebie

Nazwy dialektu są takie same na każdej platformie. Pulpit to jedyna rzecz,
która się różni, i różni się bardzo.

| Obszar | Linux + Wayland (skrzynka) | Linux + X11 | FreeBSD | macOS | Windows (ta stacja robocza) |
| --- | --- | --- | --- | --- | --- |
| Klawiatura | urządzenie uinput, 4 s na pojawienie się | XTEST przez Xlib albo uinput | XTEST przez Xlib | zdarzenia CoreGraphics, z Dostępnością | `SendInput`, `WH_JOURNALPLAYBACK` (`SendPlay`) i `BlockInput` z user32 |
| Wskaźnik | bezwzględne urządzenie uinput | XTEST, respektuje fokus serwera | XTEST, respektuje fokus serwera | zdarzenia CoreGraphics, z Dostępnością | `SendInput` z user32 |
| Ekran | `grim` | `XGetImage` przez Xlib | `XGetImage` przez Xlib | `screencapture`; rozmiar i monitory z CoreGraphics | `BitBlt` i `GetDIBits` |
| Odczyt okna | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | toplevele Xlib | toplevele Xlib | `CGWindowListCopyWindowInfo` dla listy i pid, a dzieci Dostępności dla tekstu i kontrolek | `EnumWindows` i kryteria user32 |
| Okno skryptu | pomocnik GTK okna | pomocnik GTK okna | pomocnik GTK okna | pomocnik Maca (`helper/ahk-gui-mac.py`), w tych samych JSON-lines co pomocnik skrzynki | okna user32 |
| Zmiana okna innego programu | IPC kompozytora, a gdy go nie ma, powód | lista topleveli Xlib i EWMH | lista topleveli Xlib i EWMH | Dostępność: `AXPosition`, `AXSize`, `AXTitle`, `AXRaise` oraz przyciski zamknięcia i powiększenia | `EnumWindows` i kryteria user32 |
| Schowek | `wl-paste` / `wl-copy` | `xclip` lub `xsel` albo powód | `xclip` lub `xsel` | `pbpaste` / `pbcopy` | schowek user32 |
| Dźwięk | `pactl` / `paplay` | te same polecenia | natywna baza `/usr/sbin/mixer` dla głośności i wyciszenia master i mikrofonu; `paplay`/`pw-play`/`play`/`aplay` do odtwarzania | CoreAudio, mikser AppleScript, `afplay` | głośność punktu końcowego WASAPI |
| Okna dialogowe | `zenity` | `zenity` | `zenity` / `notify-send` z portów FreeBSD | `osascript` dla wybieraków; okno komunikatu rysuje pomocnik okna, z ikoną skryptu | `IFileDialog` powłoki |
| Pliki | system plików | system plików | system plików | system plików -- działa | system plików -- działa |
| Sieć | `curl` | `curl` | `curl` | `curl` -- działa | `curl` -- działa |
| Skróty klawiszowe | obserwowany `/dev/input/eventN` (skróty klawiszowe, hotstringi, selektywny `InputHook` przez `EVIOCGRAB` + `/dev/uinput`) | klawisze X11 serwera + selektywny `InputHook` na `/dev/input/eventN` | hotstringi i przypisania hooka przez `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) oraz selektywny `InputHook` przez `XGrabKeyboard` | hotstringi i `InputHook` przez Carbon `RegisterEventHotKey` + `CGEventTap` | `RegisterHotKey` + `InputHook` i hotstringi przez `WH_KEYBOARD_LL`/`WH_MOUSE_LL` |
| Wywołania natywne | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` -- działa, z trampoliną maszyny | `LoadLibraryW` / `GetProcAddress` -- działa |
| Biblioteki Windows | raven | raven | odrzuca: nie ma loadera Windows | odrzuca: nie ma loadera Windows | wywoływane bezpośrednio; ravena nie ma |
| Maszyna | maszyna Linuksa | maszyna Linuksa | środowisko | maszyna Uniksa | środowisko |
| Obrazy | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | `png` dla pliku, przechwycenie dla ekranu |
| Pamięć procesu | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, gdy procfs jest zamontowany | `mach_vm_read_overwrite` i `mach_vm_write` | `ReadProcessMemory` |
| Model obiektowy | shimy, D-Bus i gość | shimy, D-Bus i gość | shimy i D-Bus | AppleScript aplikacji | COM |

Backend to trzy implementacje tych samych siedemnastu traitów:

- `LabDesktop`, w `ahk-box::desktop` i jego modułach siostrzanych, to ten
  uinput/Wayland. To jego runner tworzy domyślnie; kompiluje się wszędzie
  i działa na Linuksie.
- `X11Desktop`, w `ahk-box::x11`, to ten X11. Jest bramkowany kompilacyjnie do
  Linuksa i FreeBSD i wybierany przez `AHK_DESKTOP=x11`, gdy symbole Xlib
  i XTEST się rozwiązują. Jest addytywny: nic w `desktop.rs` nie zmienia
  swojego zachowania, gdy jest wybrany.
- `WindowsDesktop`, w `ahk-box::windows`, to ten Windows. Jest bramkowany
  kompilacyjnie do Windows i runner tworzy go tam samym celem
  (`crates/ahk-cli/src/main.rs:154-171`): nie ma przełącznika, który by go
  wybierał, bo pulpit Linuksa nie jest tam dostępny, by go wybrać zamiast
  niego. Jego plan jest w [`windows-backend.md`](../../windows-backend.md).

Pulpit Maca to `LabDesktop` skrzynki z gałęziami macOS: schowek, ekran, okna
dialogowe, odtwarzanie dźwięku i otwieranie pliku idą przez narzędzia systemu,
a klawiatura, wskaźnik i monitory to CoreGraphics maszyny
(`ahk-box::macos::desktop`). Proces, któremu człowiek nie pozwolił publikować
zdarzeń, odmawia z nazwą uprawnienia Dostępności, a przytrzymane klawisze są
puszczane, gdy przebieg się kończy. Okna sesji i kontrolki cudzych okien
pochodzą z `ahk-box::macos::windows` i `ahk-box::macos::accessibility`, skróty
klawiszowe (Carbon `RegisterEventHotKey`), hotstringi (`CGEventTap` +
`CGEventKeyboardGetUnicodeString`) i aktywny `InputHook` (`CGEventTap`)
z `ahk-box::macos::hotkeys`, dźwięk z `ahk-box::macos::sound`, automatyzacja
aplikacji z `ahk-box::macos::applescript`, pamięć procesów
z `mach_vm_read_overwrite`/`mach_vm_write`, a GUI i menu kontekstowe skryptu
z pomocnika PyObjC (`helper/ahk-gui-mac.py`). Proces, któremu człowiek nie
pozwolił publikować zdarzeń albo czytać ekranu, odmawia z nazwą uprawnienia,
a przytrzymane klawisze, przyciski i skróty są zwalniane, gdy przebieg się
kończy. Komunikaty do cudzych okien, wybierak zapisu i nazwy folderu, interfejs
obiektowy AppleScript i każda operacja pomocnika GUI macOS (`64/64`,
0 odrzuconych) są teraz zrealizowane; to, co nadal odmawia z powodem maszyny, to
zawsze na wierzchu/alfa/region na cudzym oknie (Dostępność Maca nie ma takiego
atrybutu).

Pulpit FreeBSD to `X11Desktop` z `ahk-box::x11` i to on jest tam domyślny
(`ahk-box::freebsd`): FreeBSD nie ma urządzenia uinput, a runner nie startuje na
pulpicie, którego klawiatura odmawia. Oba pulpity są rozdzielone: jedynym
dzielonym kodem jest `ahk-box::bsd`, kilka prymitywów warstwy danych, które obie
maszyny naprawdę mają wspólne (tabela procesów z `ps`, układ BSD dla
`sockaddr`, numer `O_NONBLOCK`). Ten moduł to całe współdzielenie, a każdy
pulpit nazywa to, co z niego bierze, tak aby można było je znów rozdzielić,
usuwając jeden plik.

Nazwy są nazwami v2 na każdej platformie; pulpit tego drzewa to ten linuksowy,
a ten windowsowy odpowiada na pytania maszyny, na której działa skrypt.

FreeBSD to drugi host, który crate wymienia: nie ma `/dev/uinput`, więc jest
backendem X11 i niczym więcej.

### Co dokładnie znaczy „zawodzi”

Możliwość, której host nie ma, nie odpowiada `false` ani zerem. Odpowiada `Err`
ze zdaniem, a runtime zamienia to w `error` raportu. Skrypt może to złapać przez
`try`, a klient odczytuje to z `error`.

Jedyną rzeczą, która na żadnym hoście nie jest błędem, jest pytanie, którego
odpowiedź naprawdę brzmi "nie": okno, którego nie ma, to `Absent` i `WinExist`
odpowiada 0, a plik, którego nie ma, to pusty tekst. Różnica między "nie"
a "nie umiem stwierdzić" jest całą istotą enuma `WindowAnswer` i powodem, dla
którego sprawdzenie fokusu w sesji Wayland jest pikselem, a nie tytułem okna.

## Sterowanie prawdziwym pulpitem

Skrypt tego runtime robi to, co zrobiłby człowiek:

- pisze klawisze w to, co ma fokus;
- przesuwa prawdziwy wskaźnik i klika prawdziwe rzeczy;
- może uruchamiać programy, a one pozostają uruchomione po zakończeniu skryptu;
- może zapisywać schowek, a schowek jest współdzielony ze wszystkim;
- może ustawić głośność maszyny;
- może zadać użytkownikowi pytanie i czekać na odpowiedź.

Trzy nawyki czynią to bezpiecznym.

**Przeczytaj skrypt, zanim go uruchomisz.** Nie ma piaskownicy ani pytania
o pozwolenie: `Send "rm -rf"` wpisane w terminal to człowiek, który to wpisuje.
Skrypt, który przyszedł z zewnątrz, to skrypt do przeczytania najpierw.

**Pamiętaj o awaryjnym zatrzymaniu.** Przebieg można zatrzymać z zewnątrz przez
plik pid, a plik pid jest opisany w
[runnerze i raporcie](../../runner-and-report.md#the-pid-file-and-the-emergency-stop).
Flaga `--timeout` i szyna kroków to granice wewnątrz runtime'u i żadna z nich
nie zatrzymuje polecenia, które już jest wolne.

**Sprawdź fokus, nie zakładaj go.** Skrypt piszący w złym oknie jest gorszy niż
skrypt, który zawodzi. Trzy odczyty, które działają niezależnie od pulpitu, to
`MouseGetPos`, `PixelGetColor` i `PixelSearch`, i są czytane z ramki, którą
rysuje kompozytor. `WinActive` i `WinExist` to pytania na poziomie okna, a na
kompozytorze, który nie publikuje fokusu, odpowiedzią jest powód, a nie
zgadywanie.

Pierwsze użycie klawiatury i wskaźnika kosztuje po cztery sekundy, bo
kompozytor musi przejąć urządzenie. Skrypt, który klika raz i czyta piksel, to
skrypt trwający dziewięć sekund, i to nie jest regresja: to cena tego, że
urządzenie jest prawdziwym urządzeniem.

---

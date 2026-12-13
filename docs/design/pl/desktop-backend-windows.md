# Pulpit komputera z Windows

| [English](../desktop-backend-windows.md) | [Español](../es/desktop-backend-windows.md) | [Português (Brasil)](../pt-BR/desktop-backend-windows.md) | [Français](../fr/desktop-backend-windows.md) | [Italiano](../it/desktop-backend-windows.md) | [Polski](desktop-backend-windows.md) | [Türkçe](../tr/desktop-backend-windows.md) | [Deutsch](../de/desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](../zh/desktop-backend-windows.md) | [繁體中文](../zh-Hant/desktop-backend-windows.md) | [한국어](../ko/desktop-backend-windows.md) |

Language: Polski


Pulpit komputera z Windows żyje w crate `ahk-box`, w folderze
`crates/ahk-box/src/windows/`. Crate `ahk-box` to skrzynka drzewa: mieszkają
w niej backendy, które odpowiadają maszynie, a ten od Windows mieszka razem
z tym od laboratorium (`x11.rs`).

Pulpit odpowiada na siedemnaście traitów z crate `ahk`: `Machine`,
`WindowsRead`, `WindowsChange`, `Keyboard`, `Pointer`, `Screen`, `Processes`,
`Files`, `Clipboard`, `Timers`, `Hotkeys`, `Native`, `Com`, `Sound`,
`Dialogs`, `Network` i `Pictures`. Ich suma to trait `Desktop`, a skrypt
rozmawia z maszyną przez niego.

Miarą backendu jest samo źródło:

```
python scripts/what-windows-refuses.py
```

Czyta ono traity z crate `ahk` oraz pulpit maszyny z Windows i mówi, ile metod
jest zrealizowanych, a które nie. Odpowiedź maszyny drzewa: **391 z 397**.

## Co odpowiada każda zdolność

| Zdolność | Na co odpowiada |
| --- | --- |
| `Machine` | nazwa użytkownika, nazwa komputera, nazwa powłoki, ścieżka programu, wersja systemu, język użytkownika, foldery maszyny, folder programów, folder Windows, dyski wraz z ich etykietami i numerami seryjnymi, rejestr, czasy bezczynności, numer wątku, ikona zasobnika |
| `Windows` | tytuły okien, ich klasy, ich położenia, ich rozmiary, proces jednego z nich, okno z fokusem, okno w danym miejscu, włączoność jednego z nich, zawsze na wierzchu jednego z nich, kontrolki okna, okna skryptu |
| `Keyboard` | pisanie tekstu, wciśnięcie klawisza, stan klawisza, stan blokad, światło blokad, układ klawiatury |
| `Pointer` | kliknięcie, przyciski, ruch, położenie wskaźnika, kształt kursora, przycinanie wskaźnika |
| `Screen` | przechwycenie ekranu, kolor piksela, rozmiar ekranu, jego skala, monitory i ich obszary robocze, okno, które się porusza, dymek maszyny |
| `Processes` | rodzina procesów, uruchomienie programu, start jednego z nich, uruchomienie z pisaniem skryptu do niego, środowisko maszyny |
| `Files` | czytanie, zapis, kopiowanie, przenoszenie, usuwanie, foldery, atrybuty, czasy, `.ini`, lista plików, ścieżka, kosz, skróty |
| `Clipboard` | czytanie i zapis tekstu maszyny |
| `Timers` | timery są te z drzewa: pulpit ich nie przejmuje |
| `Hotkeys` | rejestracja kombinacji klawiszy i te, które zadziałały |
| `Native` | wywołanie funkcji z biblioteki maszyny |
| `Com` | klasy z rejestru maszyny, obiekty, które tworzy, ich interfejsy, ich wartości i metody jednego z nich |
| `Sound` | beep, odtwarzanie pliku, nazwy urządzeń dźwięku, głośność urządzenia i to, czy jest wyciszone; urządzenia to COM maszyny |
| `Dialogs` | okno wprowadzania skryptu; wybieraki plików to powłoka maszyny |
| `Network` | adresy maszyny i pobieranie pliku |
| `Pictures` | ładowanie obrazu i wyszukiwanie obrazu na ekranie |

## Pomiary

Reguła bez swojego pomiaru to opinia. To są pomiary maszyny drzewa i odpowiedzi
backendu je noszą:

- **Wspólne kontrolki maszyny nie odpowiadają.** Klasa widoku drzewa jest tą
  z maszyny -- `SysTreeView32` -- i jej komunikaty nie odpowiadają: błędem
  maszyny jest numer 6. Tak samo jest z widokiem listy (`SysListView32`) i z
  zakładką (`SysTabControl32`). Kontrolki, które ma biblioteka systemu --
  przycisk, pole edycji, lista i pole kombi -- odpowiadają, i z nich zbudowane
  jest drzewo skryptu.

- **Maszyna tworzy klasy COM.** Klasa wybieraka plików jest w rejestrze
  maszyny --
  `HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}` --
  i maszyna ją tworzy, a także wybierak zapisu jako
  (`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`). Drzewo przez długi czas odrzucało
  oba z numerem `0x80040154` (REGDB_E_CLASSNOTREG), a odmowa była po stronie
  drzewa: dziesiąty bajt numeru klasy to był `0x1A`, tam gdzie maszyna ma
  `0xA1`. Bajty zmierzono w tabeli klas samego `comdlg32.dll`, gdzie klasa
  wybieraka plików jest pierwszą z czterech.

- **Apartament COM należy do wątku.** Drzewo odrzucało z numerem `0x800401F0`
  (CO_E_NOTINITIALIZED), bo brało apartament raz na cały program, w wątku,
  który nie był tym, który utworzył obiekt. Apartament bierze wątek, który
  o niego prosi, i odmowa `0x800401F0` zniknęła (zmierzone na maszynie
  drzewa).

- **Architektura programu nie jest przyczyną odmowy COM.** Program
  trzydziestodwubitowy i program sześćdziesięcioczterobitowy odrzucają te same
  klasy z tymi samymi numerami, a maszyna odrzuca je tak samo w programie C,
  w programie Rust i w programie C#: decyduje numer klasy, a nie architektura
  (zmierzone na maszynie drzewa).

- **Maszyna tworzy klasę powłoki maszyny.** Klasa `CLSID_Shell`
  (`{13709620-C279-11CE-A49E-4445-5354-0000}`, *Shell Automation Service*) jest
  w rejestrze maszyny i zwykły program ją tworzy. Drzewo niosło dwa bajty tego
  numeru błędnie -- piąty i szósty z ostatnich czterech to `0x35, 0x40`, tam
  gdzie maszyna ma `0x53, 0x54` -- i maszyna odrzucała ją z numerem
  `0x80040154`. Bajty drzewa były czytane z *nazwy* klucza rejestru
  (`{13709620-C279-11CE-A49E-444553540000}`), a nazwa jest tekstem: jej
  przepisanie jest rzeczą drzewa, a maszyna trzyma prawdę w swojej tabeli.

- **Tabela klas powłoki jest miejscem, gdzie jest prawda.** `shell32.dll`
  maszyny ma tabelę klas, którym służy, a klasa powłoki jest trzydziestą
  czwartą z nich. Dekompilacja `DllGetClassObject` maszyny (za pomocą kuna)
  mówi, jak ta tabela jest czytana: każdy wpis ma wskaźnik swojego numeru pod
  `+0x10`, a porównanie jest bajt po bajcie. Wpis trzydziesty czwarty ma
  `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00` -- i to jest odpowiedź
  maszyny, gdy program podaje numer z tabeli, a nie swój własny.

- **Skróty maszyny tworzy powłoka maszyny.** Klasy dowiązania udziela
  `shell32.dll` maszyny zwykłemu programowi, a plik, który tworzy powłoka, jest
  odczytywany z powrotem przez maszynę z polami, które jej podano (zmierzone na
  maszynie drzewa).

- **Urządzenia dźwięku to COM maszyny, a maszyna ma sześć, które odtwarzają,
  i sześć, które nagrywają** (zmierzone na maszynie drzewa). Ich klasa to
  *MMDeviceEnumerator class* --
  `HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}` -- i maszyna
  ją tworzy. Nazwa urządzenia to jego właściwość `PKEY_Device_FriendlyName`
  ("Speakers", "Microphone", "Realtek Digital Output"), a jego głośność
  i wyciszenie to master `IAudioEndpointVolume`.

- **Liczba urządzeń pochodzi z miejsca, które podaje wywołujący.**
  `IMMDeviceCollection::GetCount` odpowiada numerem maszyny i zapisuje liczbę
  w miejscu wywołującego; drzewo wołało ją jak metodę, która odpowiada samą
  liczbą, a maszyna zapisywała liczbę w miejsce donikąd -- drzewo odczytało
  liczbę z niczego i uznało łańcuch za zepsuty (zmierzone na maszynie drzewa).

- **Kształt urządzenia jest ten z v2.0.33.** Urządzenie o pustej nazwie to
  urządzenie systemowe, liczba to pozycja urządzenia na liście wszystkich
  urządzeń maszyny, a nazwa to pierwsze urządzenie, którego nazwa się od niej
  zaczyna -- porównanie v2 jest przedrostkowe i nie zważa na wielkość liter.
  Kształt odczytano w źródłach v2.0.33 (`source/lib/sound.cpp` drzewa
  referencyjnego) i drzewo go przestrzega.

- **Otwarcie głośności wielu urządzeń naraz powoduje zacinanie dźwięku
  maszyny.** Głośność jednego urządzenia to praca usługi dźwięku, a dwanaście
  naraz się zacina (zmierzone na maszynie drzewa).
  Urządzenie jest leniwe: nazwa jest czytana, gdy o nią poproszono, a głośność
  otwierana, gdy o nią poproszono.

- **Przejście po klasach rejestru kosztuje 130 ms, a drzewo robiło je raz na
  klasę.** Drzewo klas ma 8016 kluczy. Testy prosiły o nie wielokrotnie naraz,
  w kilku wątkach, i maszyna się zacinała. Przejście jest teraz robione raz, za
  blokadą: pierwsze wyszukanie kosztuje 214 ms, a pozostałe nanosekundy
  (zmierzone na maszynie drzewa).

- **Maszyna tworzy obiekty COM, a klasy są te z jej rejestru.** Klasa to
  `ProgID` albo tekst `CLSID`, interfejs to tekst `IID` -- `IDispatch`, gdy
  skrypt tego nie mówi. Numery są czytane z maszyny i nigdy nie pisane ręcznie
  (zmierzone na maszynie drzewa).

- **Słowo błędu jest tym z `FormatMessage`.** V2 zapisuje numer i słowo
  maszyny, a drzewo zapisuje to samo: `0x80070057` to "The parameter is
  incorrect.", a `0x80040154` to "Class not registered" (zmierzone na maszynie
  drzewa).

- **Metoda obiektu jest wołana przez swoje miejsce w tabeli.** Metoda z samym
  obiektem to `AddRef` -- druga w tabeli -- i odpowiada liczbą referencji
  (zmierzone na maszynie drzewa).

- **Interfejs urządzenia dźwięku jest wskaźnikiem, a zerem, gdy maszyna go nie
  ma.** `SoundGetInterface` pyta `QueryInterface` urządzenia, a gdy maszyna
  odmawia, jego `Activate`; odpowiedzią jest wskaźnik, a zerem dla interfejsu,
  którego nie ma (zmierzone na maszynie drzewa).

- **Klasa i interfejs obiektu pochodzą z maszyny.** `ComObjType` pyta
  informację o typie `IDispatch` o `Name` i `IID`, a informację o klasie --
  którą daje biblioteka typów maszyny -- o `Class` i `CLSID` (zmierzone na
  maszynie drzewa). Obiekt `Scripting.FileSystemObject`
  nosi interfejs `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}` i klasę
  `{0D43FE01-F093-11CF-8940-00A0C9054228}`, oba numery z rejestru tej maszyny.

- **Element obiektu to `IDispatch` maszyny.** Nazwa idzie do `GetIDsOfNames`,
  a numer do `Invoke`; argumenty przychodzą w odwrotnej kolejności -- ostatni
  pierwszy -- a zapis nazywa swoją wartość przez `DISPID_PROPERTYPUT` równy
  minus trzy. Odpowiedzią jest `VARIANT`, który zostawiła maszyna, i maszyna
  jest właścicielem jego pamięci (zmierzone na maszynie drzewa:
  `o.readyState` daje cztery, `o.async := true` zwraca jeden, `o.loadXML` daje
  jeden). Zerowe `DISPPARAMS` powala `MSXML2.DOMDocument`: nawet bez argumentów
  maszyna chce prawdziwego.

- **Zdarzenia obiektu prowadzą skrypt do wywołania maszyny.** `ComObjConnect`
  przechodzi klasę obiektu w bibliotece typów maszyny, bierze implementację,
  której flagi to default i source -- jeden i dwa, trzy --, znajduje punkt
  połączenia o numerze tego interfejsu i podaje `sink` jego `Advise`. `Sink` to
  `IDispatch` utworzony na stercie; jego `Invoke` bierze nazwę elementu
  z informacji o typie interfejsu zdarzeń i wkłada zdarzenie do kolejki, którą
  pulpit czyta między poleceniami skryptu i wewnątrz `Sleep`. Zmierzone end to
  end na maszynie drzewa: obiekt `MSXML2.DOMDocument` wywołuje
  `onreadystatechange` do `sink`, a funkcja `Eonreadystatechange` skryptu się
  uruchamia -- przedrostek połączenia i nazwa elementu -- z obiektem źródłowym
  zdarzenia jako parametrem. Maszyna chce, aby `sink` odpowiadał na interfejs
  zdarzeń, liczbę ich typów i informację o ich typie: gdy te są odrzucane,
  obiekt nie woła niczego. Drzewo miało odczyt metody z tabeli o jedno
  odwołanie za krótki -- brało pole obiektu jako adres metody -- i zdarzenie
  maszyny ginęło po cichu.

- **Numery interfejsów połączenia są z tej maszyny, a nie z nagłówków.**
  Rejestr maszyny nazywa `{B196B283-...}` `IProvideClassInfo`, `{B196B284-...}`
  `IConnectionPointContainer` i `{B196B286-...}` `IConnectionPoint`, a obiekty
  maszyny odpowiadają na `QueryInterface` dla tych numerów (zmierzone na
  maszynie drzewa). Drzewo czyta je z maszyny; numery, które miało wpisane
  ręcznie z pamięci, były inną rodziną i maszyna odrzuciła je wszystkie.
- **Wersja systemu** to `10.0.26300`, a nazwa komputera to `RAPHAEL`: runner
  odpowiada maszynie naprawdę.

- **Szybkość i opóźnienie wskaźnika to ustawienia skryptu.**
  `SetDefaultMouseSpeed` i `SetMouseDelay` noszą `g->DefaultMouseSpeed`
  i `g->MouseDelay` ze źródeł v2.0.33 i drzewo zachowuje to samo: maszyna
  drzewa wysyła przez `SendInput`, a źródła mówią, że `SendInput` ignoruje oba
  ustawienia -- "Mouse speed (aSpeed) is ignored for SendInput/Play mode: the
  mouse always moves instantaneously" i `DoMouseDelay()` "Inserts delay for all
  modes except SendInput, for which it does nothing" (`source/keyboard_mouse.cpp`).
  Zmierzone na maszynie drzewa `SetDefaultMouseSpeed(5)` odpowiada `2`, a
  `SetMouseDelay(20)` odpowiada `10` -- wartości domyślne v2 -- a `MouseMove`
  o szybkości 3 rusza się od razu.

- **Etykietę dysku zapisuje maszyna.** `DriveSetLabel` to `SetVolumeLabelW`
  dla katalogu głównego dysku, a pusta etykieta to wskaźnik zerowy tekstu --
  w ten sposób maszyna usuwa etykietę. Zmierzone na maszynie drzewa: dysk,
  którego nie ma, odpowiada swoim słowem, "(3) The system cannot find the path
  specified."

## Odmowy, które niosą powód

Reguły drzewa: odmowa niesie powód, nigdy `false`.

Pozostało pięć odmów i każda mówi, czego brakuje:

- `control_get_items` i `control_get_choice` z `WindowsRead` oraz
  `control_choose_index` z `WindowsChange` -- kontrolka w kształcie listy
  w oknie innego programu odpowiada pustą zamiast swoich elementów;
- `menu_add_rtl` i `menu_show_wait` z `WindowsChange` -- te dwie operacje menu
  od prawej do lewej nie są jeszcze napisane.

Joystick jest zrealizowany: jego stan pochodzi z `winmm.dll` (`joyGetPosEx`),
a kontroler, którego `winmm` nie zna -- błąd 165 nowoczesnych -- jest czytany
przez `XInputGetState` (`xinput1_4.dll`, `xinput1_3.dll`, `xinput9_1_0.dll`).
Ten, który nie jest żadnym z dwóch, odpowiada pustym tekstem.

Dymek maszyny, poczta i dyski są zrealizowane: `tooltip_show` tworzy własne
okno, `send_mail` mówi SMTP przez `TcpStream`, a
`drive_eject`/`lock`/`unlock`/`retract` idą przez `DeviceIoControl`.

## Minimalny poziom

- Maszyna drzewa to Windows 11 (wersja `10.0.26300`).
- Bramka CI buduje cały workspace dla 32-bitowego Windows
  (`i686-pc-windows-msvc`), a bramka na maszynie z Linuksem uruchamia testy,
  clippy i formatowanie drzewa.
- Runner i testy pulpitu noszą manifest wspólnych kontrolek w wersji szóstej:
  widok drzewa starych wersji mówi tylko starym językiem, a teksty skryptu są
  szerokie. Manifest jest w `ahk.manifest`, a skrypty budowania runnera
  i pulpitu podają go linkerowi Microsoftu.

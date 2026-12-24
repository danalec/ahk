; SPDX-License-Identifier: AGPL-3.0-only
; Clean-room native AHK v2 Window Spy (32/64-bit UIA, Tree Navigation, Live Pattern States,
; Win32, DPI-Aware Highlight Overlay, Filterable Event Log & 14 Hardware Themes).
#Requires AutoHotkey v2.0
#SingleInstance Force

; ============================================================================
; 1. CLI ARGS, DPI AWARENESS, 14-THEME ENGINE & WINDOW THEMING
; ============================================================================

SpyInitDpi() {
    ; Per-Monitor DPI Awareness v2 (-4) ensures MouseGetPos, WinGetPos,
    ; UIA BoundingRectangle, and the Highlight Overlay stay aligned on scaled monitors.
    ok := false
    try ok := DllCall("user32\SetProcessDpiAwarenessContext", "Ptr", -4, "Ptr") != 0
    if (!ok) {
        try DllCall("user32\SetProcessDPIAware")
    }
}

SpyWindowDpi(hwnd) {
    dpi := 0
    if (hwnd) {
        try dpi := DllCall("user32\GetDpiForWindow", "Ptr", hwnd, "UInt")
    }
    if (!dpi) {
        try dpi := DllCall("user32\GetDpiForSystem", "UInt")
    }
    return dpi ? dpi : 96
}

SpyThemes() {
    static list := [
        { id: "obsidian", short: "OBS", name: "Obsidian Rack", dark: true, bg: "0D0F13", panel: "1B1E26", card: "1B1F27", border: "383D48", btn: "232833", btnActive: "1F3A5C", accent: "529AFF", text: "F0F3F8", sub: "B4BCCB", dim: "7A8294", oled: "9EE2FF", green: "2EE572", amber: "FFB020", red: "FF4757", cyan: "38C8FF" },
        { id: "amber", short: "AMB", name: "Vintage Amber", dark: true, bg: "120E0B", panel: "26201A", card: "221C16", border: "4E4034", btn: "2E261F", btnActive: "543918", accent: "FFB03A", text: "F8ECDC", sub: "CEB89E", dim: "8C7964", oled: "FFC15E", green: "4CE07A", amber: "FFAE24", red: "FF524A", cyan: "FFBD59" },
        { id: "nord", short: "NRD", name: "Nord Studio", dark: true, bg: "1B1F27", panel: "2E3440", card: "272D38", border: "4C566A", btn: "323947", btnActive: "2C4B60", accent: "88C0D0", text: "ECEFF4", sub: "C4CCDB", dim: "8892A6", oled: "88C0D0", green: "8FD18A", amber: "EBCB8B", red: "BF616A", cyan: "88C0D0" },
        { id: "oled", short: "OLED", name: "High-Contrast OLED", dark: true, bg: "020304", panel: "0A0B0E", card: "0B0D12", border: "485060", btn: "141822", btnActive: "0C3C5A", accent: "00D8FF", text: "FFFFFF", sub: "D0D8E6", dim: "8490A4", oled: "00F0FF", green: "00FF78", amber: "FFC400", red: "FF2E4C", cyan: "00E5FF" },
        { id: "crt", short: "CRT", name: "Phosphor CRT", dark: true, bg: "040906", panel: "0E1712", card: "0A140E", border: "1F422C", btn: "0F2015", btnActive: "144828", accent: "39FF84", text: "B8FFCE", sub: "74D696", dim: "3C8458", oled: "48FF90", green: "36FF7A", amber: "D8F038", red: "FF4E50", cyan: "38FF9C" },
        { id: "synthwave", short: "SYN", name: "Synthwave '84", dark: true, bg: "110A20", panel: "261A42", card: "1E1336", border: "5A328A", btn: "2A1B4A", btnActive: "1A4264", accent: "00EAFF", text: "F8E8FF", sub: "D2B4F2", dim: "8C6CB8", oled: "00F0FF", green: "36F9B8", amber: "FEDC42", red: "FF3B8E", cyan: "00EAFF" },
        { id: "silver", short: "SILV", name: "Eurorack Silver", dark: false, bg: "C8CFDA", panel: "DDE2E9", card: "E9EDF2", border: "7A8494", btn: "D3D9E3", btnActive: "B6D4F2", accent: "0A5CC4", text: "151B24", sub: "343E50", dim: "5C6678", oled: "08468C", green: "0E8F46", amber: "C45B00", red: "C61D32", cyan: "0275BE" },
        { id: "dracula", short: "DRAC", name: "Dracula Rack", dark: true, bg: "191A22", panel: "2B2E3B", card: "282A36", border: "4E5470", btn: "323546", btnActive: "3E2E64", accent: "BD93F9", text: "F8F8F2", sub: "C8CCE0", dim: "7A84AA", oled: "8BE9FD", green: "50FA7B", amber: "F1FA8C", red: "FF5555", cyan: "8BE9FD" },
        { id: "gruvbox", short: "GRUV", name: "Gruvbox Studio", dark: true, bg: "191716", panel: "322E2B", card: "282523", border: "5A5148", btn: "342F2B", btnActive: "563316", accent: "FE8019", text: "FBF1C7", sub: "D5C4A1", dim: "928374", oled: "FABD2F", green: "B8BB26", amber: "FABD2F", red: "FB4934", cyan: "83A598" },
        { id: "mocha", short: "MOCH", name: "Catppuccin Mocha", dark: true, bg: "11111B", panel: "242438", card: "1E1E2E", border: "45475A", btn: "292A3E", btnActive: "243C62", accent: "89B4FA", text: "CDD6F4", sub: "A6ADC8", dim: "6C7086", oled: "89DCEB", green: "A6E3A1", amber: "F9E2AF", red: "F38BA8", cyan: "74C7EC" },
        { id: "solarized", short: "SOLR", name: "Solarized Lab", dark: true, bg: "001E26", panel: "073642", card: "042D38", border: "235B6A", btn: "083845", btnActive: "0E4B6E", accent: "268BD2", text: "FDF6E3", sub: "B2BFBF", dim: "657B83", oled: "2AA198", green: "859900", amber: "B58900", red: "DC322F", cyan: "2AA198" },
        { id: "tr808", short: "808", name: "TR-808 Drum Rack", dark: true, bg: "131315", panel: "2A2A2D", card: "222225", border: "4E4C4A", btn: "2E2D30", btnActive: "642612", accent: "FF6B2B", text: "F7F2E8", sub: "CCC4B8", dim: "847E76", oled: "FF7832", green: "36D86A", amber: "FACB26", red: "EC3228", cyan: "FF6B2B" },
        { id: "barbie", short: "BARB", name: "Barbie Shock", dark: true, bg: "B8106A", panel: "FF42A8", card: "6E0B42", border: "990A56", btn: "8C0E56", btnActive: "FF1493", accent: "FFFFFF", text: "FFF5FB", sub: "FFC6E6", dim: "FFB0DC", oled: "FF8AD4", green: "36FF9B", amber: "FFE042", red: "FF2E4C", cyan: "5CF6FF" },
        { id: "eva", short: "EVA", name: "Evangelion UI", dark: true, bg: "030203", panel: "0B0607", card: "0B0607", border: "F08724", btn: "12090A", btnActive: "4A0700", accent: "FF2218", text: "F4E8DC", sub: "F6C08A", dim: "B06A33", oled: "F08724", green: "5EE39B", amber: "F08724", red: "FF2218", cyan: "4C96FF" }
    ]
    return list
}

SpyRegKey() => "HKCU\Software\ahk"

SpyHexToBgr(hex) {
    clean := LTrim(Trim(hex), "#")
    if (StrLen(clean) != 6) {
        return 0
    }
    r := Integer("0x" SubStr(clean, 1, 2))
    g := Integer("0x" SubStr(clean, 3, 2))
    b := Integer("0x" SubStr(clean, 5, 2))
    return (b << 16) | (g << 8) | r
}

SpyResolveThemeId(raw) {
    low := StrLower(Trim(raw))
    if (low = "" || low = "auto" || low = "system" || low = "os") {
        return ""
    }
    aliases := Map(
        "obs", "obsidian", "dark", "obsidian",
        "amb", "amber", "vintage", "amber", "vintageamber", "amber",
        "nrd", "nord", "nordstudio", "nord",
        "hc", "oled", "highcontrast", "oled",
        "phosphor", "crt", "green", "crt", "p31", "crt",
        "syn", "synthwave", "synth", "synthwave", "neon", "synthwave",
        "silv", "silver", "eurorack", "silver", "light", "silver",
        "drac", "dracula",
        "gruv", "gruvbox",
        "moch", "mocha", "catppuccin", "mocha",
        "solr", "solarized", "solar", "solarized",
        "808", "tr808", "roland", "tr808",
        "barb", "barbie", "pink", "barbie",
        "evangelion", "eva", "nerv", "eva", "magi", "eva"
    )
    if (aliases.Has(low)) {
        return aliases[low]
    }
    for _, th in SpyThemes() {
        if (th.id = low) {
            return th.id
        }
    }
    return "obsidian"
}

SpyGetTheme(id) {
    resolved := SpyResolveThemeId(id)
    if (resolved = "") {
        resolved := "obsidian"
    }
    for _, th in SpyThemes() {
        if (th.id = resolved) {
            return th
        }
    }
    return SpyThemes()[1]
}

SpyReadTheme() {
    try {
        val := RegRead(SpyRegKey(), "Theme")
        resolved := SpyResolveThemeId(val)
        return (resolved != "") ? resolved : "obsidian"
    } catch {
        return "obsidian"
    }
}

SpyWriteTheme(themeId) {
    clean := SpyGetTheme(themeId).id
    try RegWrite(clean, "REG_SZ", SpyRegKey(), "Theme")
    return clean
}

SpyActiveTheme(themeArg := "") {
    if (themeArg != "") {
        r := SpyResolveThemeId(themeArg)
        if (r != "") {
            return SpyGetTheme(r)
        }
    }
    return SpyGetTheme(SpyReadTheme())
}

SpyNormalizeUiaView(raw) {
    low := StrLower(Trim(raw))
    if (low = "raw") {
        return "raw"
    }
    if (low = "content") {
        return "content"
    }
    return "control"
}

SpyUiaViewLabel(view) {
    if (view = "raw") {
        return "Raw"
    }
    if (view = "content") {
        return "Content"
    }
    return "Control"
}

SpyApplyThemeWindow(g, th) {
    g.BackColor := th.bg
    g.SetFont("s9 c" th.text, "Segoe UI")
    darkVal := th.dark ? 1 : 0
    for _, attr in [20, 19] {
        try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", attr, "Int*", darkVal, "UInt", 4)
    }
    cornerPref := (th.id = "eva") ? 1 : 2
    try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", 33, "Int*", cornerPref, "UInt", 4)
    try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", 35, "UInt*", SpyHexToBgr(th.panel), "UInt", 4)
    try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", 36, "UInt*", SpyHexToBgr(th.text), "UInt", 4)
    try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", 34, "UInt*", SpyHexToBgr(th.border), "UInt", 4)
}

SpyThemeInput(ctrl, th) {
    if (!th.dark) {
        return
    }
    try DllCall("uxtheme\SetWindowTheme", "Ptr", ctrl.Hwnd, "Str", "DarkMode_Explorer", "Ptr", 0)
}

SpyParseArgs() {
    opts := { once: false, json: false, text: false, events: false, smoke: false, theme: "", view: "control" }
    i := 1
    while (i <= A_Args.Length) {
        arg := A_Args[i]
        low := StrLower(Trim(arg))
        if (low = "--once" || low = "/once") {
            opts.once := true
        } else if (low = "--json" || low = "/json") {
            opts.json := true
        } else if (low = "--text" || low = "/text" || low = "--console" || low = "/console" || low = "--cli" || low = "/cli") {
            opts.text := true
        } else if (low = "--events" || low = "/events" || low = "--event-log") {
            opts.events := true
        } else if (low = "--smoke" || low = "/smoke") {
            opts.smoke := true
        } else if (SubStr(low, 1, 8) = "--theme=") {
            opts.theme := SubStr(arg, 9)
        } else if (SubStr(low, 1, 7) = "/theme=") {
            opts.theme := SubStr(arg, 8)
        } else if ((low = "--theme" || low = "/theme") && i < A_Args.Length) {
            i += 1
            opts.theme := A_Args[i]
        } else if (SubStr(low, 1, 7) = "--view=") {
            opts.view := SpyNormalizeUiaView(SubStr(arg, 8))
        } else if ((low = "--view" || low = "/view") && i < A_Args.Length) {
            i += 1
            opts.view := SpyNormalizeUiaView(A_Args[i])
        }
        i += 1
    }
    return opts
}

; ============================================================================
; 2. 32/64-BIT UI AUTOMATION & DEADLOCK-SAFE WIN32 HELPERS
; ============================================================================

SpyControlTypeName(id) {
    static names := Map(
        50000, "Button", 50001, "Calendar", 50002, "CheckBox", 50003, "ComboBox",
        50004, "Edit", 50005, "Hyperlink", 50006, "Image", 50007, "ListItem",
        50008, "List", 50009, "Menu", 50010, "MenuBar", 50011, "MenuItem",
        50012, "ProgressBar", 50013, "RadioButton", 50014, "ScrollBar", 50015, "Slider",
        50016, "Spinner", 50017, "StatusBar", 50018, "Tab", 50019, "TabItem",
        50020, "Text", 50021, "ToolBar", 50022, "ToolTip", 50023, "Tree",
        50024, "TreeItem", 50025, "Custom", 50026, "Group", 50027, "Thumb",
        50028, "DataGrid", 50029, "DataItem", 50030, "Document", 50031, "SplitButton",
        50032, "Window", 50033, "Pane", 50034, "Header", 50035, "HeaderItem",
        50036, "Table", 50037, "TitleBar", 50038, "Separator", 50039, "SemanticZoom",
        50040, "AppBar"
    )
    return names.Has(id) ? names[id] : "Unknown"
}

SpyOrientationName(id) {
    if (id = 1) {
        return "Horizontal"
    }
    if (id = 2) {
        return "Vertical"
    }
    return "None"
}

SpyToggleStateName(st) {
    if (st = 0) {
        return "Off"
    }
    if (st = 1) {
        return "On"
    }
    if (st = 2) {
        return "Indeterminate"
    }
    return String(st)
}

SpyExpandStateName(st) {
    if (st = 0) {
        return "Collapsed"
    }
    if (st = 1) {
        return "Expanded"
    }
    if (st = 2) {
        return "PartiallyExpanded"
    }
    if (st = 3) {
        return "LeafNode"
    }
    return String(st)
}

SpyWindowVisualStateName(st) {
    if (st = 0) {
        return "Normal"
    }
    if (st = 1) {
        return "Maximized"
    }
    if (st = 2) {
        return "Minimized"
    }
    return String(st)
}

SpyPatternProps() {
    static list := [
        [30031, "Invoke"], [30043, "Value"], [30041, "Toggle"], [30036, "SelectionItem"],
        [30037, "Selection"], [30028, "ExpandCollapse"], [30040, "Text"], [30033, "RangeValue"],
        [30034, "Scroll"], [30035, "ScrollItem"], [30044, "Window"], [30042, "Transform"],
        [30090, "LegacyIAccessible"], [30030, "Grid"], [30029, "GridItem"], [30038, "Table"],
        [30039, "TableItem"], [30027, "Dock"], [30032, "MultipleView"], [30108, "ItemContainer"],
        [30109, "VirtualizedItem"]
    ]
    return list
}

SpyTruncateText(text, maxChars) {
    if (StrLen(text) > maxChars) {
        return SubStr(text, 1, maxChars) "..."
    }
    return text
}

SpySanitizeSingleLine(text, maxChars) {
    clean := StrReplace(StrReplace(StrReplace(text, "`r", " "), "`n", " "), "`t", " ")
    if (StrLen(clean) > maxChars) {
        return SubStr(clean, 1, maxChars) "..."
    }
    return clean
}

; Human-readable display quote (does NOT double-escape backslashes like C:\Users\...).
SpyQuoteDisplay(text) {
    clean := StrReplace(StrReplace(StrReplace(text, "`r", " "), "`n", " "), "`t", " ")
    clean := StrReplace(clean, '"', '\"')
    return '"' clean '"'
}

SpyDebugStr(text) {
    out := ""
    i := 1
    len := StrLen(text)
    while (i <= len) {
        ch := SubStr(text, i, 1)
        code := Ord(ch)
        if (ch = '"') {
            out .= '\"'
        } else if (ch = "\") {
            out .= "\\"
        } else if (code = 10) {
            out .= "\n"
        } else if (code = 13) {
            out .= "\r"
        } else if (code = 9) {
            out .= "\t"
        } else if (code < 32) {
            out .= "\u" Format("{:04x}", code)
        } else {
            out .= ch
        }
        i += 1
    }
    return '"' out '"'
}

SpyJsonStr(val) {
    out := ""
    i := 1
    len := StrLen(val)
    while (i <= len) {
        ch := SubStr(val, i, 1)
        code := Ord(ch)
        if (ch = '"') {
            out .= '\"'
        } else if (ch = "\") {
            out .= "\\"
        } else if (code = 10) {
            out .= "\n"
        } else if (code = 13) {
            out .= "\r"
        } else if (code = 9) {
            out .= "\t"
        } else if (code < 32) {
            out .= "\u" Format("{:04x}", code)
        } else {
            out .= ch
        }
        i += 1
    }
    return '"' out '"'
}

SpyNormalizeHexColor(px) {
    raw := Trim(px)
    if (SubStr(raw, 1, 1) = "#") {
        raw := SubStr(raw, 2)
    } else if (StrLower(SubStr(raw, 1, 2)) = "0x") {
        raw := SubStr(raw, 3)
    }
    if (StrLen(raw) = 6 && RegExMatch(raw, "i)^[0-9a-f]{6}$")) {
        return "#" StrUpper(raw)
    }
    return "N/A"
}

SpyProcessExeForPid(pid) {
    if (!pid) {
        return ""
    }
    ; PROCESS_QUERY_LIMITED_INFORMATION (0x1000) works across elevation boundaries.
    hProc := 0
    try hProc := DllCall("kernel32\OpenProcess", "UInt", 0x1000, "Int", 0, "UInt", pid, "Ptr")
    if (!hProc) {
        return ""
    }
    buf := Buffer(520 * 2, 0)
    size := 520
    ok := 0
    try ok := DllCall("kernel32\QueryFullProcessImageNameW", "Ptr", hProc, "UInt", 0, "Ptr", buf.Ptr, "UInt*", &size, "Int")
    DllCall("kernel32\CloseHandle", "Ptr", hProc)
    if (!ok || !size) {
        return ""
    }
    full := StrGet(buf.Ptr, size, "UTF-16")
    pos := InStr(full, "\", , -1)
    return pos ? SubStr(full, pos + 1) : full
}

SpyWindowTextTimeout(hwnd, maxChars := 512) {
    if (!hwnd || !DllCall("user32\IsWindow", "Ptr", hwnd, "Int")) {
        return ""
    }
    cap := (maxChars < 16) ? 16 : ((maxChars > 4096) ? 4096 : maxChars)
    buf := Buffer(cap * 2, 0)
    copied := 0
    ; SMTO_ABORTIFHUNG (0x0002), 50ms timeout avoids hangs on hung/self windows
    ok := DllCall("user32\SendMessageTimeoutW", "Ptr", hwnd, "UInt", 0x000D, "UPtr", cap, "Ptr", buf.Ptr, "UInt", 2, "UInt", 50, "UPtr*", &copied, "Ptr")
    if (!ok || !copied) {
        return ""
    }
    return StrGet(buf.Ptr, copied, "UTF-16")
}

SpyWindowPid(hwnd) {
    if (!hwnd) {
        return 0
    }
    pid := 0
    DllCall("user32\GetWindowThreadProcessId", "Ptr", hwnd, "UInt*", &pid)
    return pid
}

SpyControlClassNN(rootHwnd, ctrlHwnd, cachedCtrls := "") {
    if (!rootHwnd || !ctrlHwnd) {
        return ""
    }
    targetCls := ""
    try targetCls := WinGetClass("ahk_id " ctrlHwnd)
    if (targetCls = "") {
        return ""
    }
    ctrls := (cachedCtrls != "") ? cachedCtrls : []
    if (cachedCtrls = "") {
        try ctrls := WinGetControlsHwnd("ahk_id " rootHwnd)
    }
    idx := 0
    for _, ch in ctrls {
        cCls := ""
        try cCls := WinGetClass("ahk_id " ch)
        if (cCls = targetCls) {
            idx += 1
            if (ch = ctrlHwnd) {
                return targetCls idx
            }
        }
    }
    return targetCls
}

SpyCollectVisibleText(rootHwnd, cachedCtrls := "") {
    if (!rootHwnd || !DllCall("user32\IsWindow", "Ptr", rootHwnd, "Int")) {
        return ""
    }
    ctrls := (cachedCtrls != "") ? cachedCtrls : []
    if (cachedCtrls = "") {
        try ctrls := WinGetControlsHwnd("ahk_id " rootHwnd)
    }
    lines := []
    seen := Map()
    bytes := 0
    for _, ch in ctrls {
        if (bytes >= 4096) {
            break
        }
        if (!DllCall("user32\IsWindowVisible", "Ptr", ch, "Int")) {
            continue
        }
        txt := Trim(SpyWindowTextTimeout(ch, 512), " `t`r`n")
        if (txt != "" && !seen.Has(txt)) {
            seen[txt] := true
            lines.Push(txt)
            bytes += StrLen(txt) + 2
        }
    }
    out := ""
    for i, ln in lines {
        out .= (i > 1 ? "`r`n" : "") ln
    }
    return out
}

; --- UIA COM Client & Walkers (32-bit + 64-bit) ---

SpyUiaInit(view := "control") {
    try {
        uia := ComObject("{FF48DBA4-60EF-4201-AA87-54103EEF594E}", "{30CBE57D-D9D0-452A-AB13-7AC5AC4825EE}")
        wControl := 0
        wRaw := 0
        wContent := 0
        try ComCall(14, uia, "Ptr*", &wControl)
        try ComCall(16, uia, "Ptr*", &wRaw)
        try ComCall(15, uia, "Ptr*", &wContent)
        normView := SpyNormalizeUiaView(view)
        return {
            ok: true,
            uia: uia,
            walkerControl: wControl,
            walkerRaw: wRaw,
            walkerContent: wContent,
            view: normView,
            err: ""
        }
    } catch as e {
        return {
            ok: false,
            uia: "",
            walkerControl: 0,
            walkerRaw: 0,
            walkerContent: 0,
            view: "control",
            err: "UIA unavailable: " e.Message
        }
    }
}

SpyUiaActiveWalker(client) {
    if (!client || !client.ok) {
        return 0
    }
    if (client.view = "raw" && client.walkerRaw) {
        return client.walkerRaw
    }
    if (client.view = "content" && client.walkerContent) {
        return client.walkerContent
    }
    return client.walkerControl ? client.walkerControl : (client.walkerRaw ? client.walkerRaw : client.walkerContent)
}

SpyUiaClose(client) {
    if (!client) {
        return
    }
    if (client.walkerControl) {
        try ObjRelease(client.walkerControl)
        client.walkerControl := 0
    }
    if (client.walkerRaw) {
        try ObjRelease(client.walkerRaw)
        client.walkerRaw := 0
    }
    if (client.walkerContent) {
        try ObjRelease(client.walkerContent)
        client.walkerContent := 0
    }
}

SpyUiaBstr(elem, slot) {
    bstr := 0
    hr := -1
    try hr := ComCall(slot, elem, "Ptr*", &bstr)
    if (hr >= 0 && bstr) {
        txt := StrGet(bstr, "UTF-16")
        DllCall("oleaut32\SysFreeString", "Ptr", bstr)
        return txt
    }
    if (bstr) {
        DllCall("oleaut32\SysFreeString", "Ptr", bstr)
    }
    return ""
}

SpyUiaInt(elem, slot) {
    val := 0
    hr := -1
    try hr := ComCall(slot, elem, "Int*", &val)
    return (hr >= 0) ? val : 0
}

SpyUiaPtr(elem, slot) {
    val := 0
    hr := -1
    try hr := ComCall(slot, elem, "Ptr*", &val)
    return (hr >= 0) ? val : 0
}

SpyUiaDouble(elem, slot) {
    val := 0.0
    hr := -1
    try hr := ComCall(slot, elem, "Double*", &val)
    return (hr >= 0) ? val : 0.0
}

SpyVariantSize() => (A_PtrSize = 8) ? 24 : 16

SpyUiaPropBool(elem, propId) {
    varBuf := Buffer(SpyVariantSize(), 0)
    hr := -1
    try hr := ComCall(10, elem, "Int", propId, "Ptr", varBuf.Ptr)
    ans := false
    if (hr >= 0) {
        vt := NumGet(varBuf, 0, "UShort")
        bval := NumGet(varBuf, 8, "Short")
        ans := (vt = 11 && bval != 0)
    }
    DllCall("oleaut32\VariantClear", "Ptr", varBuf.Ptr)
    return ans
}

SpyUiaPropStr(elem, propId) {
    varBuf := Buffer(SpyVariantSize(), 0)
    hr := -1
    try hr := ComCall(10, elem, "Int", propId, "Ptr", varBuf.Ptr)
    ans := ""
    if (hr >= 0) {
        vt := NumGet(varBuf, 0, "UShort")
        if (vt = 8) {
            bstr := NumGet(varBuf, 8, "Ptr")
            if (bstr) {
                ans := StrGet(bstr, "UTF-16")
            }
        }
    }
    DllCall("oleaut32\VariantClear", "Ptr", varBuf.Ptr)
    return ans
}

SpyUiaRuntimeId(elem) {
    psa := 0
    hr := -1
    try hr := ComCall(4, elem, "Ptr*", &psa)
    if (hr < 0 || !psa) {
        return []
    }
    ids := []
    lb := 0
    ub := -1
    try {
        if (DllCall("oleaut32\SafeArrayGetLBound", "Ptr", psa, "UInt", 1, "Int*", &lb, "Int") >= 0
            && DllCall("oleaut32\SafeArrayGetUBound", "Ptr", psa, "UInt", 1, "Int*", &ub, "Int") >= 0) {
            idx := lb
            while (idx <= ub && ids.Length < 16) {
                val := 0
                if (DllCall("oleaut32\SafeArrayGetElement", "Ptr", psa, "Int*", idx, "Int*", &val, "Int") >= 0) {
                    ids.Push(val)
                }
                idx += 1
            }
        }
    }
    DllCall("oleaut32\SafeArrayDestroy", "Ptr", psa)
    return ids
}

SpyFormatIntArray(arr) {
    out := ""
    for i, v in arr {
        out .= (i > 1 ? "." : "") v
    }
    return out
}

SpyUiaQueryPattern(elem, patternId, iidStr) {
    static iidCache := Map()
    if (!iidCache.Has(iidStr)) {
        buf := Buffer(16, 0)
        DllCall("ole32\CLSIDFromString", "Str", iidStr, "Ptr", buf.Ptr)
        iidCache[iidStr] := buf
    }
    iidBuf := iidCache[iidStr]
    unk := 0
    hr := -1
    try hr := ComCall(16, elem, "Int", patternId, "Ptr*", &unk)
    if (hr < 0 || !unk) {
        return 0
    }
    pat := 0
    hrQi := -1
    try hrQi := ComCall(0, unk, "Ptr", iidBuf.Ptr, "Ptr*", &pat)
    ObjRelease(unk)
    if (hrQi < 0 || !pat) {
        return 0
    }
    return pat
}

SpyUiaReadValuePattern(elem) {
    vp := SpyUiaQueryPattern(elem, 10002, "{A94CD8B1-0844-4CD6-9D2D-640537AB39E9}")
    if (!vp) {
        return { has: false, val: "", readOnly: false }
    }
    txt := SpyTruncateText(SpyUiaBstr(vp, 4), 512)
    ro := SpyUiaInt(vp, 5) != 0
    ObjRelease(vp)
    return { has: true, val: txt, readOnly: ro }
}

SpyUiaReadPatternStates(elem, patSet, isPassword) {
    states := Map()

    if (!isPassword && patSet.Has("Toggle")) {
        tp := SpyUiaQueryPattern(elem, 10015, "{94CF8058-9B8D-4AB9-8BFD-4CD0A33C8C70}")
        if (tp) {
            st := SpyUiaInt(tp, 4)
            ObjRelease(tp)
            states["Toggle"] := SpyToggleStateName(st)
        }
    }

    if (patSet.Has("SelectionItem")) {
        sp := SpyUiaQueryPattern(elem, 10010, "{A8EFA66A-0FDA-421A-9194-38021F3578EA}")
        if (sp) {
            sel := SpyUiaInt(sp, 6) != 0
            ObjRelease(sp)
            states["Selected"] := sel ? "true" : "false"
        }
    }

    if (patSet.Has("ExpandCollapse")) {
        ep := SpyUiaQueryPattern(elem, 10005, "{619BE086-1F4E-4EE4-BAFA-210128738730}")
        if (ep) {
            ec := SpyUiaInt(ep, 5)
            ObjRelease(ep)
            states["ExpandCollapse"] := SpyExpandStateName(ec)
        }
    }

    if (!isPassword && patSet.Has("RangeValue")) {
        rp := SpyUiaQueryPattern(elem, 10003, "{59213F4F-7346-49E5-B120-80555987A148}")
        if (rp) {
            v := SpyUiaDouble(rp, 4)
            ro := SpyUiaInt(rp, 5) != 0
            hi := SpyUiaDouble(rp, 6)
            lo := SpyUiaDouble(rp, 7)
            step := SpyUiaDouble(rp, 9)
            ObjRelease(rp)
            states["Range"] := Format("{:g} [{}..{}, step {:g}{}]", v, Format("{:g}", lo), Format("{:g}", hi), step, ro ? ", ro" : "")
        }
    }

    if (patSet.Has("Window")) {
        wp := SpyUiaQueryPattern(elem, 10009, "{0FAEF453-9208-43EF-BBB2-3B485177864F}")
        if (wp) {
            canMax := SpyUiaInt(wp, 6) != 0
            canMin := SpyUiaInt(wp, 7) != 0
            modal := SpyUiaInt(wp, 8) != 0
            topmost := SpyUiaInt(wp, 9) != 0
            vis := SpyUiaInt(wp, 10)
            ObjRelease(wp)
            flags := SpyWindowVisualStateName(vis)
            if (modal) {
                flags .= ", modal"
            }
            if (topmost) {
                flags .= ", topmost"
            }
            if (!canMax && !canMin) {
                flags .= ", fixed"
            }
            states["Window"] := flags
        }
    }

    if (patSet.Has("LegacyIAccessible")) {
        lp := SpyUiaQueryPattern(elem, 10018, "{828055AD-355B-4435-86D5-3B51C14A9B1B}")
        if (lp) {
            defAct := SpyUiaBstr(lp, 15)
            legVal := isPassword ? "" : SpyTruncateText(SpyUiaBstr(lp, 8), 160)
            legDesc := SpyTruncateText(SpyUiaBstr(lp, 9), 160)
            ObjRelease(lp)
            if (defAct != "") {
                states["DefaultAction"] := defAct
            }
            if (legVal != "") {
                states["LegacyValue"] := legVal
            }
            if (legDesc != "") {
                states["LegacyDesc"] := legDesc
            }
        }
    }

    if (!isPassword && patSet.Has("Text")) {
        txp := SpyUiaQueryPattern(elem, 10014, "{32EBA289-3583-42C9-9C59-3B6D9A1E9B6A}")
        if (txp) {
            rng := 0
            hr := -1
            try hr := ComCall(7, txp, "Ptr*", &rng)
            ObjRelease(txp)
            if (hr >= 0 && rng) {
                bstr := 0
                hrT := -1
                try hrT := ComCall(12, rng, "Int", 240, "Ptr*", &bstr)
                ObjRelease(rng)
                if (hrT >= 0 && bstr) {
                    txt := SpySanitizeSingleLine(StrGet(bstr, "UTF-16"), 200)
                    DllCall("oleaut32\SysFreeString", "Ptr", bstr)
                    if (txt != "") {
                        states["TextPreview"] := txt
                    }
                } else if (bstr) {
                    DllCall("oleaut32\SysFreeString", "Ptr", bstr)
                }
            }
        }
    }

    return states
}

SpyUiaRect(elem) {
    rc := Buffer(16, 0)
    hr := -1
    try hr := ComCall(43, elem, "Ptr", rc.Ptr)
    if (hr < 0) {
        return { left: 0, top: 0, right: 0, bottom: 0, w: 0, h: 0 }
    }
    l := NumGet(rc, 0, "Int")
    t := NumGet(rc, 4, "Int")
    r := NumGet(rc, 8, "Int")
    b := NumGet(rc, 12, "Int")
    return { left: l, top: t, right: r, bottom: b, w: r - l, h: b - t }
}

SpyFormatPathNode(elem) {
    ct := SpyControlTypeName(SpyUiaInt(elem, 21))
    name := SpyUiaBstr(elem, 23)
    aid := SpyUiaBstr(elem, 29)
    out := ct
    if (name != "") {
        out .= "(" SpyQuoteDisplay(SpyTruncateText(name, 32)) ")"
    }
    if (aid != "") {
        out .= "[id=" SpyTruncateText(aid, 26) "]"
    }
    return out
}

SpyUiaSiblingIndex(walker, elem) {
    if (!walker || !elem) {
        return 0
    }
    idx := 1
    cur := elem
    ownsCur := false
    Loop 64 {
        prev := 0
        hr := -1
        try hr := ComCall(7, walker, "Ptr", cur, "Ptr*", &prev) ; GetPreviousSiblingElement
        if (ownsCur) {
            ObjRelease(cur)
            ownsCur := false
        }
        if (hr < 0 || !prev) {
            break
        }
        idx += 1
        cur := prev
        ownsCur := true
    }
    if (ownsCur && cur) {
        ObjRelease(cur)
    }
    return idx
}

SpyUiaChildrenPreview(walker, elem, maxItems := 14) {
    if (!walker || !elem) {
        return { items: [], hasMore: false }
    }
    items := []
    hasMore := false
    child := 0
    hr := -1
    try hr := ComCall(4, walker, "Ptr", elem, "Ptr*", &child) ; GetFirstChildElement
    if (hr < 0 || !child) {
        return { items: items, hasMore: false }
    }
    cur := child
    while (cur) {
        if (items.Length >= maxItems) {
            hasMore := true
            ObjRelease(cur)
            break
        }
        items.Push(SpyFormatPathNode(cur))
        next := 0
        hrN := -1
        try hrN := ComCall(6, walker, "Ptr", cur, "Ptr*", &next) ; GetNextSiblingElement
        ObjRelease(cur)
        cur := (hrN >= 0 && next) ? next : 0
    }
    return { items: items, hasMore: hasMore }
}

SpyUiaAncestorNodes(walker, elem) {
    if (!walker) {
        return []
    }
    desktop := DllCall("user32\GetDesktopWindow", "Ptr")
    segments := [SpyFormatPathNode(elem)]
    cur := elem
    ownsCur := false
    Loop 32 {
        parent := 0
        hr := -1
        try hr := ComCall(3, walker, "Ptr", cur, "Ptr*", &parent)
        if (ownsCur) {
            ObjRelease(cur)
            ownsCur := false
        }
        if (hr < 0 || !parent) {
            break
        }
        pHwnd := SpyUiaPtr(parent, 36)
        if (pHwnd && pHwnd = desktop) {
            ObjRelease(parent)
            break
        }
        segments.Push(SpyFormatPathNode(parent))
        cur := parent
        ownsCur := true
    }
    if (ownsCur && cur) {
        ObjRelease(cur)
    }
    rev := []
    i := segments.Length
    while (i >= 1) {
        rev.Push(segments[i])
        i -= 1
    }
    return rev
}

SpyUiaReadElement(client, elem, includeChildren := true) {
    walker := SpyUiaActiveWalker(client)
    ctId := SpyUiaInt(elem, 21)
    ctName := SpyControlTypeName(ctId)
    locType := SpyUiaBstr(elem, 22)
    name := SpyUiaBstr(elem, 23)
    accelKey := SpyUiaBstr(elem, 24)
    accessKey := SpyUiaBstr(elem, 25)
    aid := SpyUiaBstr(elem, 29)
    clsName := SpyUiaBstr(elem, 30)
    helpTxt := SpyUiaBstr(elem, 31)
    isCtrlElem := SpyUiaInt(elem, 33) != 0
    isContentElem := SpyUiaInt(elem, 34) != 0
    isPassword := SpyUiaInt(elem, 35) != 0
    nHwnd := SpyUiaPtr(elem, 36)
    itemType := SpyUiaBstr(elem, 37)
    isOffscreen := SpyUiaInt(elem, 38) != 0
    orient := SpyOrientationName(SpyUiaInt(elem, 39))
    fwId := SpyUiaBstr(elem, 40)
    isReq := SpyUiaInt(elem, 41) != 0
    itemStatus := SpyUiaBstr(elem, 42)
    rect := SpyUiaRect(elem)
    ariaRole := SpyUiaBstr(elem, 45)
    ariaProps := SpyUiaBstr(elem, 46)
    fullDesc := SpyUiaPropStr(elem, 30159)
    pid := SpyUiaInt(elem, 20)
    procExe := SpyProcessExeForPid(pid)
    isEnabled := SpyUiaInt(elem, 28) != 0
    hasFocus := SpyUiaInt(elem, 26) != 0
    isFocusable := SpyUiaInt(elem, 27) != 0
    runtimeId := SpyUiaRuntimeId(elem)

    patterns := []
    patSet := Map()
    for _, pair in SpyPatternProps() {
        if (SpyUiaPropBool(elem, pair[1])) {
            patterns.Push(pair[2])
            patSet[pair[2]] := true
        }
    }
    valInfo := { has: false, val: "", readOnly: false }
    if (!isPassword && patSet.Has("Value")) {
        valInfo := SpyUiaReadValuePattern(elem)
    }
    patStates := SpyUiaReadPatternStates(elem, patSet, isPassword)
    sibIdx := SpyUiaSiblingIndex(walker, elem)
    childrenInfo := includeChildren ? SpyUiaChildrenPreview(walker, elem, 14) : { items: [], hasMore: false }

    pathNodes := SpyUiaAncestorNodes(walker, elem)
    pathStr := ""
    for i, node in pathNodes {
        pathStr .= (i > 1 ? " > " : "") node
    }

    return {
        view: client.view,
        controlTypeId: ctId,
        controlType: ctName,
        localizedControlType: locType,
        name: name,
        automationId: aid,
        className: clsName,
        frameworkId: fwId,
        ariaRole: ariaRole,
        ariaProperties: ariaProps,
        acceleratorKey: accelKey,
        accessKey: accessKey,
        helpText: helpTxt,
        fullDescription: fullDesc,
        itemType: itemType,
        itemStatus: itemStatus,
        orientation: orient,
        hasValue: valInfo.has,
        value: valInfo.val,
        valueReadOnly: valInfo.readOnly,
        patternStates: patStates,
        runtimeId: runtimeId,
        siblingIndex: sibIdx,
        children: childrenInfo.items,
        childrenHasMore: childrenInfo.hasMore,
        processId: pid,
        processExe: procExe,
        nativeHwnd: nHwnd,
        isEnabled: isEnabled,
        isOffscreen: isOffscreen,
        hasKeyboardFocus: hasFocus,
        isKeyboardFocusable: isFocusable,
        isPassword: isPassword,
        isControlElement: isCtrlElem,
        isContentElement: isContentElem,
        isRequiredForForm: isReq,
        rect: rect,
        patterns: patterns,
        pathNodes: pathNodes,
        path: pathStr
    }
}

SpyUiaElementFromPoint(client, x, y) {
    elem := 0
    if (A_PtrSize = 8) {
        ptPacked := (x & 0xFFFFFFFF) | ((y & 0xFFFFFFFF) << 32)
        try ComCall(7, client.uia, "Int64", ptPacked, "Ptr*", &elem)
    } else {
        try ComCall(7, client.uia, "Int", x, "Int", y, "Ptr*", &elem)
    }
    return elem
}

SpyUiaInspect(client, mode, x, y, fallbackHwnd, ownPid, keepElem := false, includeChildren := true) {
    if (!client || !client.ok) {
        return { info: "", status: (client && client.err != "") ? client.err : "UIA unavailable", elem: 0 }
    }
    elem := 0
    if (mode = "point") {
        elem := SpyUiaElementFromPoint(client, x, y)
    } else if (mode = "focused") {
        try ComCall(8, client.uia, "Ptr*", &elem)
    }
    if (!elem && fallbackHwnd) {
        try ComCall(6, client.uia, "Ptr", fallbackHwnd, "Ptr*", &elem)
    }
    if (!elem) {
        return { info: "", status: "No UIA element found", elem: 0 }
    }
    elemPid := SpyUiaInt(elem, 20)
    if (ownPid && elemPid = ownPid) {
        ObjRelease(elem)
        return { info: "", status: "Self (skipped)", elem: 0 }
    }
    info := SpyUiaReadElement(client, elem, includeChildren)
    if (keepElem) {
        return { info: info, status: "OK", elem: elem }
    }
    ObjRelease(elem)
    return { info: info, status: "OK", elem: 0 }
}

SpyUiaNavigateElem(client, elem, direction) {
    walker := SpyUiaActiveWalker(client)
    if (!walker || !elem) {
        return 0
    }
    slot := 0
    if (direction = "parent") {
        slot := 3
    } else if (direction = "child") {
        slot := 4
    } else if (direction = "next") {
        slot := 6
    } else if (direction = "prev") {
        slot := 7
    }
    if (!slot) {
        return 0
    }
    target := 0
    hr := -1
    try hr := ComCall(slot, walker, "Ptr", elem, "Ptr*", &target)
    if (hr < 0 || !target) {
        return 0
    }
    desktop := DllCall("user32\GetDesktopWindow", "Ptr")
    tHwnd := SpyUiaPtr(target, 36)
    if (direction = "parent" && tHwnd && tHwnd = desktop) {
        ObjRelease(target)
        return 0
    }
    return target
}

; ============================================================================
; 3. SNAPSHOT CAPTURE & FORMATTERS
; ============================================================================

SpyCaptureSnapshot(uiaClient, followMouse := true, previous := "", ownPid := 0, cache := "", keepElem := false) {
    if (!ownPid) {
        ownPid := DllCall("kernel32\GetCurrentProcessId", "UInt")
    }
    CoordMode("Mouse", "Screen")
    CoordMode("Pixel", "Screen")

    mx := 0
    my := 0
    mWin := 0
    mCtrl := 0
    try MouseGetPos(&mx, &my, &mWin, &mCtrl, 2)
    pxHex := "N/A"
    try pxHex := SpyNormalizeHexColor(PixelGetColor(mx, my))

    winHwnd := 0
    ctrlHwnd := 0
    if (followMouse) {
        winHwnd := mWin ? mWin : 0
        ctrlHwnd := (mCtrl && mCtrl != mWin) ? mCtrl : 0
    } else {
        try winHwnd := WinExist("A")
        if (winHwnd) {
            try ctrlHwnd := ControlGetFocus("ahk_id " winHwnd)
            if (ctrlHwnd = winHwnd) {
                ctrlHwnd := 0
            }
        }
    }

    winPid := SpyWindowPid(winHwnd)
    if (winPid != 0 && winPid = ownPid) {
        if (previous != "" && previous.windowHwnd != 0) {
            return {
                mouseX: mx,
                mouseY: my,
                winMouseX: previous.winMouseX,
                winMouseY: previous.winMouseY,
                clientMouseX: previous.clientMouseX,
                clientMouseY: previous.clientMouseY,
                pixelHex: pxHex,
                windowHwnd: previous.windowHwnd,
                windowTitle: previous.windowTitle,
                windowClass: previous.windowClass,
                windowExe: previous.windowExe,
                windowPid: previous.windowPid,
                windowDpi: previous.windowDpi,
                windowStyle: previous.windowStyle,
                windowExStyle: previous.windowExStyle,
                windowMinMax: previous.windowMinMax,
                windowRect: previous.windowRect,
                clientRect: previous.clientRect,
                controlHwnd: previous.controlHwnd,
                controlClassNN: previous.controlClassNN,
                controlText: previous.controlText,
                controlWinRect: previous.controlWinRect,
                controlScreenRect: previous.controlScreenRect,
                visibleText: previous.visibleText,
                uia: previous.uia,
                uiaStatus: previous.uiaStatus,
                uiaElem: 0,
                preservedSelf: true
            }
        }
        return {
            mouseX: mx, mouseY: my, winMouseX: 0, winMouseY: 0, clientMouseX: 0, clientMouseY: 0,
            pixelHex: pxHex, windowHwnd: 0, windowTitle: "", windowClass: "", windowExe: "", windowPid: 0,
            windowDpi: 96, windowStyle: 0, windowExStyle: 0, windowMinMax: 0,
            windowRect: [0, 0, 0, 0], clientRect: [0, 0, 0, 0],
            controlHwnd: 0, controlClassNN: "", controlText: "",
            controlWinRect: [0, 0, 0, 0], controlScreenRect: [0, 0, 0, 0],
            visibleText: "", uia: "", uiaStatus: "Self (preserved)", uiaElem: 0, preservedSelf: true
        }
    }

    winTitle := ""
    winClass := ""
    winExe := ""
    winDpi := 96
    winStyle := 0
    winExStyle := 0
    winMinMax := 0
    winRect := [0, 0, 0, 0]
    cliRect := [0, 0, 0, 0]
    winCtrls := ""
    visibleText := ""

    if (winHwnd && DllCall("user32\IsWindow", "Ptr", winHwnd, "Int")) {
        winTitle := SpyWindowTextTimeout(winHwnd, 512)
        try winClass := WinGetClass("ahk_id " winHwnd)
        try winExe := WinGetProcessName("ahk_id " winHwnd)
        winDpi := SpyWindowDpi(winHwnd)
        try winStyle := WinGetStyle("ahk_id " winHwnd)
        try winExStyle := WinGetExStyle("ahk_id " winHwnd)
        try winMinMax := WinGetMinMax("ahk_id " winHwnd)
        wx := 0, wy := 0, ww := 0, wh := 0
        try {
            WinGetPos(&wx, &wy, &ww, &wh, "ahk_id " winHwnd)
            winRect := [wx, wy, ww, wh]
        }
        cx := 0, cy := 0, cw := 0, ch := 0
        try {
            WinGetClientPos(&cx, &cy, &cw, &ch, "ahk_id " winHwnd)
            cliRect := [cx, cy, cw, ch]
        }

        nowTick := A_TickCount
        useCache := (cache != "" && cache.hwnd = winHwnd && (nowTick - cache.tick) < 600)
        if (useCache) {
            winCtrls := cache.ctrls
            visibleText := cache.visibleText
        } else {
            winCtrls := []
            try winCtrls := WinGetControlsHwnd("ahk_id " winHwnd)
            visibleText := SpyCollectVisibleText(winHwnd, winCtrls)
            if (cache != "") {
                cache.hwnd := winHwnd
                cache.tick := nowTick
                cache.ctrls := winCtrls
                cache.visibleText := visibleText
            }
        }
    }

    winMouseX := mx - winRect[1]
    winMouseY := my - winRect[2]
    clientMouseX := mx - cliRect[1]
    clientMouseY := my - cliRect[2]

    ctrlClassNN := ""
    ctrlText := ""
    ctrlScreenRect := [0, 0, 0, 0]
    ctrlWinRect := [0, 0, 0, 0]
    if (ctrlHwnd && DllCall("user32\IsWindow", "Ptr", ctrlHwnd, "Int")) {
        ctrlClassNN := SpyControlClassNN(winHwnd, ctrlHwnd, winCtrls)
        ctrlText := SpyWindowTextTimeout(ctrlHwnd, 512)
        sx := 0, sy := 0, sw := 0, sh := 0
        try {
            WinGetPos(&sx, &sy, &sw, &sh, "ahk_id " ctrlHwnd)
            ctrlScreenRect := [sx, sy, sw, sh]
            ctrlWinRect := [sx - winRect[1], sy - winRect[2], sw, sh]
        }
    } else {
        ctrlHwnd := 0
    }

    uiaRes := SpyUiaInspect(uiaClient, followMouse ? "point" : "focused", mx, my, winHwnd, ownPid, keepElem, true)

    return {
        mouseX: mx,
        mouseY: my,
        winMouseX: winMouseX,
        winMouseY: winMouseY,
        clientMouseX: clientMouseX,
        clientMouseY: clientMouseY,
        pixelHex: pxHex,
        windowHwnd: winHwnd,
        windowTitle: winTitle,
        windowClass: winClass,
        windowExe: winExe,
        windowPid: winPid,
        windowDpi: winDpi,
        windowStyle: winStyle,
        windowExStyle: winExStyle,
        windowMinMax: winMinMax,
        windowRect: winRect,
        clientRect: cliRect,
        controlHwnd: ctrlHwnd,
        controlClassNN: ctrlClassNN,
        controlText: ctrlText,
        controlWinRect: ctrlWinRect,
        controlScreenRect: ctrlScreenRect,
        visibleText: visibleText,
        uia: uiaRes.info,
        uiaStatus: uiaRes.status,
        uiaElem: uiaRes.elem,
        preservedSelf: false
    }
}

SpyFormatWindowSection(s) {
    if (!s.windowHwnd) {
        return "(no window)"
    }
    wr := s.windowRect
    cr := s.clientRect
    scalePct := Round((s.windowDpi * 100) / 96)
    mmName := (s.windowMinMax = 1) ? "Maximized" : ((s.windowMinMax = -1) ? "Minimized" : "Normal")
    return Format(
        "{1}`r`nahk_class {2}`r`nahk_exe {3}`r`nahk_pid {4}`r`nahk_id {5} (0x{5:X})`r`nScreen: x: {6} y: {7} w: {8} h: {9}`r`nClient: x: {10} y: {11} w: {12} h: {13}`r`nStyle:  0x{14:08X}  ExStyle: 0x{15:08X}`r`nState:  {16}  |  DPI: {17} ({18}%)",
        s.windowTitle, s.windowClass, s.windowExe, s.windowPid, s.windowHwnd,
        wr[1], wr[2], wr[3], wr[4], cr[1], cr[2], cr[3], cr[4],
        s.windowStyle, s.windowExStyle, mmName, s.windowDpi, scalePct
    )
}

SpyFormatMouseControlSection(s) {
    out := Format(
        "Screen:  {}, {}`r`nWindow:  {}, {}`r`nClient:  {}, {}`r`nColor:   {}`r`n",
        s.mouseX, s.mouseY, s.winMouseX, s.winMouseY, s.clientMouseX, s.clientMouseY, s.pixelHex
    )
    if (s.controlHwnd) {
        sr := s.controlScreenRect
        wr := s.controlWinRect
        out .= Format(
            "`r`nClassNN: {1}`r`nHWND:    0x{2:X} ({2})`r`nWinPos:  x: {3} y: {4} w: {5} h: {6}`r`nScreen:  x: {7} y: {8} w: {9} h: {10}`r`nText:    {11}",
            s.controlClassNN, s.controlHwnd,
            wr[1], wr[2], wr[3], wr[4],
            sr[1], sr[2], sr[3], sr[4],
            SpySanitizeSingleLine(s.controlText, 240)
        )
    } else {
        out .= "`r`nControl: (none)"
    }
    return out
}

SpyFormatUiaSection(s) {
    u := s.uia
    if (u = "") {
        return "UIA status: " s.uiaStatus
    }
    sibPart := u.siblingIndex > 0 ? (" [#" u.siblingIndex "]") : ""
    out := Format("Type:         {} ({}){}  [{} View]`r`n", u.controlType, u.controlTypeId, sibPart, SpyUiaViewLabel(u.view))
    if (u.localizedControlType != "" && StrLower(u.localizedControlType) != StrLower(u.controlType)) {
        out .= "Localized:    " u.localizedControlType "`r`n"
    }
    out .= "Name:         " u.name "`r`n"
    out .= "AutomationId: " u.automationId "`r`n"
    out .= "ClassName:    " u.className "`r`n"
    out .= "Framework:    " u.frameworkId "`r`n"
    if (u.ariaRole != "") {
        out .= "AriaRole:     " u.ariaRole "`r`n"
    }
    if (u.ariaProperties != "") {
        out .= "AriaProps:    " SpySanitizeSingleLine(u.ariaProperties, 180) "`r`n"
    }
    if (u.hasValue) {
        roTag := u.valueReadOnly ? " (read-only)" : ""
        out .= "Value:        " SpySanitizeSingleLine(u.value, 240) roTag "`r`n"
    }
    if (u.patternStates.Count > 0) {
        psLine := ""
        for k, v in u.patternStates {
            psLine .= (psLine != "" ? " | " : "") k "=" v
        }
        out .= "Live State:   " psLine "`r`n"
    }
    cx := u.rect.left + Integer(u.rect.w / 2)
    cy := u.rect.top + Integer(u.rect.h / 2)
    relStr := ""
    if (s.windowHwnd && s.windowRect[3] > 0) {
        relStr := Format("  (Win: {}, {})", u.rect.left - s.windowRect[1], u.rect.top - s.windowRect[2])
    }
    out .= Format("Rect:         x: {} y: {} w: {} h: {}  Center: {}, {}{}`r`n", u.rect.left, u.rect.top, u.rect.w, u.rect.h, cx, cy, relStr)
    out .= Format(
        "Flags:        enabled={} focus={} focusable={} offscreen={} ctrl={} content={}`r`n",
        u.isEnabled ? "true" : "false",
        u.hasKeyboardFocus ? "true" : "false",
        u.isKeyboardFocusable ? "true" : "false",
        u.isOffscreen ? "true" : "false",
        u.isControlElement ? "true" : "false",
        u.isContentElement ? "true" : "false"
    )
    if (u.isPassword || u.isRequiredForForm || u.orientation != "None") {
        extra := []
        if (u.isPassword) {
            extra.Push("password=true")
        }
        if (u.isRequiredForForm) {
            extra.Push("required=true")
        }
        if (u.orientation != "None") {
            extra.Push("orientation=" u.orientation)
        }
        line := ""
        for i, item in extra {
            line .= (i > 1 ? " " : "") item
        }
        out .= "Extra:        " line "`r`n"
    }
    if (u.accessKey != "" || u.acceleratorKey != "") {
        out .= Format("Keys:         access={} accel={}`r`n", SpyQuoteDisplay(u.accessKey), SpyQuoteDisplay(u.acceleratorKey))
    }
    exePart := (u.processExe != "") ? (" (" u.processExe ")") : ""
    ridStr := SpyFormatIntArray(u.runtimeId)
    out .= Format("Handle / PID: hwnd=0x{1:X} ({1}) pid={2}{3}`r`n", u.nativeHwnd, u.processId, exePart)
    if (ridStr != "") {
        out .= "RuntimeId:    [" ridStr "]`r`n"
    }
    if (u.helpText != "") {
        out .= "HelpText:     " SpySanitizeSingleLine(u.helpText, 240) "`r`n"
    }
    if (u.fullDescription != "") {
        out .= "FullDesc:     " SpySanitizeSingleLine(u.fullDescription, 240) "`r`n"
    }
    if (u.itemType != "" || u.itemStatus != "") {
        out .= "Item:         type=" SpyQuoteDisplay(u.itemType) " status=" SpyQuoteDisplay(u.itemStatus) "`r`n"
    }
    return out
}

SpyFormatUiaPathSection(s) {
    u := s.uia
    if (u = "") {
        return "(no UIA element)"
    }
    out := "Patterns (" u.patterns.Length "): "
    if (u.patterns.Length = 0) {
        out .= "(none)`r`n`r`n"
    } else {
        for i, p in u.patterns {
            out .= (i > 1 ? ", " : "") p
        }
        out .= "`r`n`r`n"
    }
    out .= "UIA Tree (" SpyUiaViewLabel(u.view) " View):`r`n"
    if (u.pathNodes.Length = 0) {
        out .= (u.path != "" ? ("  " u.path) : "  (root)")
    } else {
        for idx, node in u.pathNodes {
            if (idx = 1) {
                out .= node
            } else {
                indent := ""
                Loop idx - 2 {
                    indent .= "  "
                }
                marker := (idx = u.pathNodes.Length) ? "▶ " : ""
                out .= "`r`n" indent "└─ " marker node
            }
        }
    }
    if (u.children.Length > 0) {
        suffix := u.childrenHasMore ? "+" : ""
        out .= "`r`n`r`nChildren (" u.children.Length suffix "):"
        for idx, ch in u.children {
            out .= "`r`n  [" idx "] " ch
        }
        if (u.childrenHasMore) {
            out .= "`r`n  ..."
        }
    }
    return out
}

SpyFormatUiaSelector(u) {
    if (u = "") {
        return ""
    }
    parts := ["Type=" u.controlType]
    if (u.name != "") {
        parts.Push("Name=" SpyQuoteDisplay(u.name))
    }
    if (u.automationId != "") {
        parts.Push("AutomationId=" SpyQuoteDisplay(u.automationId))
    }
    if (u.className != "") {
        parts.Push("ClassName=" SpyQuoteDisplay(u.className))
    }
    if (u.frameworkId != "") {
        parts.Push("Framework=" SpyQuoteDisplay(u.frameworkId))
    }
    if (u.siblingIndex > 0) {
        parts.Push("Index=" u.siblingIndex)
    }
    out := ""
    for i, p in parts {
        out .= (i > 1 ? " " : "") p
    }
    if (u.patterns.Length > 0) {
        pStr := ""
        for i, p in u.patterns {
            pStr .= (i > 1 ? ", " : "") p
        }
        out .= "`r`nPatterns: " pStr
    }
    if (u.path != "") {
        out .= "`r`nPath: " u.path
    }
    return out
}

SpyEscapeAhkStr(text) {
    bt := Chr(96)
    return StrReplace(StrReplace(text, bt, bt bt), '"', bt '"')
}

SpyFormatAhkSnippet(s) {
    criteria := []
    if (s.windowTitle != "") {
        criteria.Push(s.windowTitle)
    }
    if (s.windowClass != "") {
        criteria.Push("ahk_class " s.windowClass)
    }
    if (s.windowExe != "") {
        criteria.Push("ahk_exe " s.windowExe)
    }
    joined := ""
    for i, c in criteria {
        joined .= (i > 1 ? " " : "") c
    }
    out := '; Generated by AHK Window Spy (UIA) - AGPL-3.0-only`r`nwinTitle := "' SpyEscapeAhkStr(joined) '"`r`nWinActivate(winTitle)`r`n'
    out .= Format(
        "MouseMove({}, {}) " Chr(59) " Screen: {}, {} | Client: {}, {} | Color: {}",
        s.winMouseX, s.winMouseY, s.mouseX, s.mouseY, s.clientMouseX, s.clientMouseY, s.pixelHex
    )
    if (s.controlClassNN != "") {
        out .= '`r`n; ControlClick("' SpyEscapeAhkStr(s.controlClassNN) '", winTitle)'
    }
    if (s.uia != "") {
        u := s.uia
        out .= "`r`n; UIA: Type=" u.controlType " Name=" SpyQuoteDisplay(u.name) " AutomationId=" SpyQuoteDisplay(u.automationId)
        if (u.rect.w > 0 && u.rect.h > 0) {
            cx := u.rect.left + Integer(u.rect.w / 2)
            cy := u.rect.top + Integer(u.rect.h / 2)
            out .= Format("`r`n; UIA Center (Screen): Click({}, {})", cx, cy)
        }
    }
    return out
}

; Generate a self-contained, runnable AHK v2 UIA lookup snippet (zero external libs).
SpyFormatUiaCodeSnippet(s) {
    u := s.uia
    if (u = "") {
        return SpyFormatAhkSnippet(s)
    }
    criteria := []
    if (s.windowClass != "") {
        criteria.Push("ahk_class " s.windowClass)
    }
    if (s.windowExe != "") {
        criteria.Push("ahk_exe " s.windowExe)
    }
    winCrit := ""
    for i, c in criteria {
        winCrit .= (i > 1 ? " " : "") c
    }
    if (winCrit = "" && s.windowTitle != "") {
        winCrit := s.windowTitle
    }

    ; Choose strongest lookup property: AutomationId > Name > ClassName > ControlType
    propId := 30003
    propName := "ControlType"
    isStrProp := false
    valExpr := String(u.controlTypeId)
    if (u.automationId != "") {
        propId := 30011
        propName := "AutomationId"
        isStrProp := true
        valExpr := '"' SpyEscapeAhkStr(u.automationId) '"'
    } else if (u.name != "") {
        propId := 30005
        propName := "Name"
        isStrProp := true
        valExpr := '"' SpyEscapeAhkStr(u.name) '"'
    } else if (u.className != "") {
        propId := 30012
        propName := "ClassName"
        isStrProp := true
        valExpr := '"' SpyEscapeAhkStr(u.className) '"'
    }

    hasInvoke := false
    hasToggle := false
    for _, p in u.patterns {
        if (p = "Invoke") {
            hasInvoke := true
        } else if (p = "Toggle") {
            hasToggle := true
        }
    }

    sc := Chr(59)
    out := sc ' Generated by AHK Window Spy — Zero-dependency AHK v2 UIA Lookup`r`n'
        . '#Requires AutoHotkey v2.0`r`n'
        . 'hwnd := WinExist("' SpyEscapeAhkStr(winCrit) '")`r`n'
        . 'if (!hwnd) {`r`n'
        . '    throw Error("Target window not found")`r`n'
        . '}`r`n'
        . 'uia := ComObject("{FF48DBA4-60EF-4201-AA87-54103EEF594E}", "{30CBE57D-D9D0-452A-AB13-7AC5AC4825EE}")`r`n'
        . 'root := 0`r`n'
        . 'ComCall(6, uia, "Ptr", hwnd, "Ptr*", &root) ' sc ' ElementFromHandle`r`n'
        . 'varBuf := Buffer(A_PtrSize = 8 ? 24 : 16, 0)`r`n'
    if (isStrProp) {
        out .= 'bstr := DllCall("oleaut32\SysAllocString", "WStr", ' valExpr ', "Ptr")`r`n'
            . 'NumPut("UShort", 8, varBuf, 0) ' sc ' VT_BSTR`r`n'
            . 'NumPut("Ptr", bstr, varBuf, 8)`r`n'
    } else {
        out .= 'NumPut("UShort", 3, varBuf, 0) ' sc ' VT_I4`r`n'
            . 'NumPut("Int", ' valExpr ', varBuf, 8)`r`n'
    }
    out .= 'cond := 0`r`n'
        . 'ComCall(23, uia, "Int", ' propId ', "Ptr", varBuf.Ptr, "Ptr*", &cond) ' sc ' CreatePropertyCondition (' propName ')`r`n'
        . 'DllCall("oleaut32\VariantClear", "Ptr", varBuf.Ptr)`r`n'
        . 'elem := 0`r`n'
        . 'ComCall(5, root, "Int", 4, "Ptr", cond, "Ptr*", &elem) ' sc ' FindFirst (TreeScope_Descendants = 4)`r`n'
        . 'ObjRelease(cond), ObjRelease(root)`r`n'
        . 'if (!elem) {`r`n'
        . '    throw Error("UIA element not found: ' propName '=' SpyEscapeAhkStr(isStrProp ? (u.automationId != "" ? u.automationId : (u.name != "" ? u.name : u.className)) : u.controlType) '")`r`n'
        . '}`r`n'
    if (hasInvoke) {
        out .= sc ' InvokePattern (10000)`r`n'
            . 'unk := 0, inv := 0, iid := Buffer(16, 0)`r`n'
            . 'DllCall("ole32\CLSIDFromString", "Str", "{FB377FBE-8EA6-46D5-9C73-6499642D3059}", "Ptr", iid.Ptr)`r`n'
            . 'ComCall(16, elem, "Int", 10000, "Ptr*", &unk)`r`n'
            . 'if (unk && ComCall(0, unk, "Ptr", iid.Ptr, "Ptr*", &inv) >= 0 && inv) {`r`n'
            . '    ComCall(3, inv) ' sc ' Invoke()`r`n'
            . '    ObjRelease(inv)`r`n'
            . '}`r`n'
            . 'if (unk) {`r`n'
            . '    ObjRelease(unk)`r`n'
            . '}`r`n'
    } else if (hasToggle) {
        out .= sc ' TogglePattern (10015)`r`n'
            . 'unk := 0, tog := 0, iid := Buffer(16, 0)`r`n'
            . 'DllCall("ole32\CLSIDFromString", "Str", "{94CF8058-9B8D-4AB9-8BFD-4CD0A33C8C70}", "Ptr", iid.Ptr)`r`n'
            . 'ComCall(16, elem, "Int", 10015, "Ptr*", &unk)`r`n'
            . 'if (unk && ComCall(0, unk, "Ptr", iid.Ptr, "Ptr*", &tog) >= 0 && tog) {`r`n'
            . '    ComCall(3, tog) ' sc ' Toggle()`r`n'
            . '    ObjRelease(tog)`r`n'
            . '}`r`n'
            . 'if (unk) {`r`n'
            . '    ObjRelease(unk)`r`n'
            . '}`r`n'
    } else {
        out .= 'ComCall(3, elem) ' sc ' SetFocus()`r`n'
    }
    out .= 'ObjRelease(elem)'
    return out
}

SpyFormatCliReport(s) {
    wSec := StrReplace(SpyFormatWindowSection(s), "`r`n", "`n")
    mSec := StrReplace(SpyFormatMouseControlSection(s), "`r`n", "`n")
    uSec := RTrim(StrReplace(SpyFormatUiaSection(s), "`r`n", "`n"), "`n")
    tSec := StrReplace(SpyFormatUiaPathSection(s), "`r`n", "`n")
    vSec := s.visibleText != "" ? StrReplace(s.visibleText, "`r`n", "`n") : "(none)"
    return (
        "=== Window ===`n" wSec "`n`n"
        "=== Mouse & Control ===`n" mSec "`n`n"
        "=== UI Automation ===`n" uSec "`n`n"
        tSec "`n`n"
        "=== Visible Window Text ===`n" vSec
    )
}

SpyFormatConsoleLine(s) {
    uiaPart := ""
    if (s.uia != "") {
        u := s.uia
        uiaPart := " | uia=" u.controlType ":" SpyQuoteDisplay(u.name)
        if (u.automationId != "") {
            uiaPart .= " #" u.automationId
        }
    }
    return Format(
        "{},{}  {} [{}] ({}) | ctl={}{}",
        s.mouseX,
        s.mouseY,
        SpySanitizeSingleLine(s.windowTitle, 80),
        s.windowClass,
        s.windowExe,
        s.controlClassNN != "" ? s.controlClassNN : "-",
        uiaPart
    )
}

SpyFormatJson(s) {
    u := s.uia
    if (u = "") {
        uiaJson := "null"
    } else {
        patJson := ""
        for i, p in u.patterns {
            patJson .= (i > 1 ? "," : "") SpyJsonStr(p)
        }
        psJson := ""
        for k, v in u.patternStates {
            psJson .= (psJson != "" ? "," : "") SpyJsonStr(k) ":" SpyJsonStr(v)
        }
        ridJson := ""
        for i, v in u.runtimeId {
            ridJson .= (i > 1 ? "," : "") v
        }
        chJson := ""
        for i, c in u.children {
            chJson .= (i > 1 ? "," : "") SpyJsonStr(c)
        }
        valJson := u.hasValue ? SpyJsonStr(u.value) : "null"
        uiaJson := '{"view":' SpyJsonStr(u.view)
            . ',"control_type":' SpyJsonStr(u.controlType)
            . ',"control_type_id":' u.controlTypeId
            . ',"localized_control_type":' SpyJsonStr(u.localizedControlType)
            . ',"name":' SpyJsonStr(u.name)
            . ',"automation_id":' SpyJsonStr(u.automationId)
            . ',"class_name":' SpyJsonStr(u.className)
            . ',"framework_id":' SpyJsonStr(u.frameworkId)
            . ',"aria_role":' SpyJsonStr(u.ariaRole)
            . ',"aria_properties":' SpyJsonStr(u.ariaProperties)
            . ',"access_key":' SpyJsonStr(u.accessKey)
            . ',"accelerator_key":' SpyJsonStr(u.acceleratorKey)
            . ',"help_text":' SpyJsonStr(u.helpText)
            . ',"full_description":' SpyJsonStr(u.fullDescription)
            . ',"orientation":' SpyJsonStr(u.orientation)
            . ',"value":' valJson
            . ',"value_read_only":' (u.valueReadOnly ? "true" : "false")
            . ',"pattern_states":{' psJson '}'
            . ',"is_enabled":' (u.isEnabled ? "true" : "false")
            . ',"has_keyboard_focus":' (u.hasKeyboardFocus ? "true" : "false")
            . ',"is_keyboard_focusable":' (u.isKeyboardFocusable ? "true" : "false")
            . ',"is_offscreen":' (u.isOffscreen ? "true" : "false")
            . ',"is_password":' (u.isPassword ? "true" : "false")
            . ',"is_control_element":' (u.isControlElement ? "true" : "false")
            . ',"is_content_element":' (u.isContentElement ? "true" : "false")
            . ',"native_hwnd":' u.nativeHwnd
            . ',"process_id":' u.processId
            . ',"process_exe":' SpyJsonStr(u.processExe)
            . ',"runtime_id":[' ridJson ']'
            . ',"sibling_index":' u.siblingIndex
            . ',"rect":{"left":' u.rect.left ',"top":' u.rect.top ',"width":' u.rect.w ',"height":' u.rect.h '}'
            . ',"patterns":[' patJson ']'
            . ',"children":[' chJson ']'
            . ',"path":' SpyJsonStr(u.path) '}'
    }
    wr := s.windowRect
    cr := s.clientRect
    return '{"license":"AGPL-3.0-only"'
        . ',"mouse":{"x":' s.mouseX ',"y":' s.mouseY ',"win_x":' s.winMouseX ',"win_y":' s.winMouseY ',"client_x":' s.clientMouseX ',"client_y":' s.clientMouseY ',"pixel":' SpyJsonStr(s.pixelHex) '}'
        . ',"window":{"hwnd":' s.windowHwnd ',"title":' SpyJsonStr(s.windowTitle) ',"class":' SpyJsonStr(s.windowClass) ',"exe":' SpyJsonStr(s.windowExe) ',"pid":' s.windowPid
        . ',"dpi":' s.windowDpi ',"style":' s.windowStyle ',"ex_style":' s.windowExStyle ',"min_max":' s.windowMinMax
        . ',"rect":[' wr[1] ',' wr[2] ',' wr[3] ',' wr[4] ']'
        . ',"client_rect":[' cr[1] ',' cr[2] ',' cr[3] ',' cr[4] ']}'
        . ',"control":{"hwnd":' s.controlHwnd ',"classnn":' SpyJsonStr(s.controlClassNN) ',"text":' SpyJsonStr(s.controlText) '}'
        . ',"uia_status":' SpyJsonStr(s.uiaStatus)
        . ',"uia":' uiaJson
        . ',"visible_text":' SpyJsonStr(s.visibleText) '}'
}

; ============================================================================
; 4. UI HELPERS, CLICK-THROUGH HIGHLIGHT OVERLAY & FILTERABLE EVENT LOG
; ============================================================================

SpyAddCard(g, x, y, w, h, fillHex, borderHex) {
    ctrls := []
    if (w > 2 && h > 2) {
        ctrls.Push(g.Add("Text", "x" x " y" y " w" w " h1 Background" borderHex, ""))
        ctrls.Push(g.Add("Text", "x" x " y" (y + h - 1) " w" w " h1 Background" borderHex, ""))
        ctrls.Push(g.Add("Text", "x" x " y" (y + 1) " w1 h" (h - 2) " Background" borderHex, ""))
        ctrls.Push(g.Add("Text", "x" (x + w - 1) " y" (y + 1) " w1 h" (h - 2) " Background" borderHex, ""))
        ctrls.Push(g.Add("Text", "x" (x + 1) " y" (y + 1) " w" (w - 2) " h" (h - 2) " Background" fillHex, ""))
    } else {
        ctrls.Push(g.Add("Text", "x" x " y" y " w" w " h" h " Background" fillHex, ""))
    }
    return ctrls
}

SpyMoveCard(ctrls, x, y, w, h) {
    if (ctrls.Length = 5) {
        ctrls[1].Move(x, y, w, 1)
        ctrls[2].Move(x, y + h - 1, w, 1)
        ctrls[3].Move(x, y + 1, 1, Max(1, h - 2))
        ctrls[4].Move(x + w - 1, y + 1, 1, Max(1, h - 2))
        ctrls[5].Move(x + 1, y + 1, Max(1, w - 2), Max(1, h - 2))
    } else if (ctrls.Length >= 1) {
        ctrls[1].Move(x, y, w, h)
    }
}

SpyCreateOverlay(accentHex) {
    strips := []
    Loop 4 {
        ; WS_EX_LAYERED (0x80000) + WS_EX_TRANSPARENT (0x20) + WS_EX_NOACTIVATE (0x08000000)
        ; guarantees true click-through AND prevents ElementFromPoint from self-hitting the border.
        og := Gui("-Caption +ToolWindow +AlwaysOnTop +E0x80020 +E0x08000000")
        og.BackColor := accentHex
        og.MarginX := 0
        og.MarginY := 0
        try WinSetTransparent(225, "ahk_id " og.Hwnd)
        strips.Push(og)
    }
    return { strips: strips, visible: false, lastKey: "", flashStep: 0, flashTimer: "" }
}

SpyShowOverlay(ov, rect) {
    if (!ov || ov.strips.Length < 4 || rect.w <= 0 || rect.h <= 0) {
        SpyHideOverlay(ov)
        return
    }
    key := rect.left "," rect.top "," rect.w "," rect.h
    if (ov.visible && ov.lastKey = key) {
        return
    }
    ov.lastKey := key
    ov.visible := true
    t := 3
    x := rect.left
    y := rect.top
    w := Max(rect.w, 6)
    h := Max(rect.h, 6)
    ov.strips[1].Show("NoActivate x" x " y" y " w" w " h" t)
    ov.strips[2].Show("NoActivate x" x " y" (y + h - t) " w" w " h" t)
    ov.strips[3].Show("NoActivate x" x " y" y " w" t " h" h)
    ov.strips[4].Show("NoActivate x" (x + w - t) " y" y " w" t " h" h)
}

SpyHideOverlay(ov) {
    if (!ov || !ov.visible) {
        return
    }
    ov.visible := false
    ov.lastKey := ""
    for _, og in ov.strips {
        try og.Hide()
    }
}

SpyFlashOverlay(ov, rect, keepVisible := true) {
    if (!ov || rect.w <= 0 || rect.h <= 0) {
        return
    }
    if (ov.flashTimer != "") {
        try SetTimer(ov.flashTimer, 0)
        ov.flashTimer := ""
    }
    ov.flashStep := 0
    ov.lastKey := ""
    FlashStep() {
        ov.flashStep += 1
        if (Mod(ov.flashStep, 2) = 1) {
            ov.lastKey := ""
            SpyShowOverlay(ov, rect)
        } else {
            SpyHideOverlay(ov)
        }
        if (ov.flashStep >= 6) {
            try SetTimer(ov.flashTimer, 0)
            ov.flashTimer := ""
            if (keepVisible) {
                ov.lastKey := ""
                SpyShowOverlay(ov, rect)
            }
        }
    }
    ov.flashTimer := FlashStep
    FlashStep()
    SetTimer(FlashStep, 110)
}

SpyDestroyOverlay(ov) {
    if (!ov) {
        return
    }
    if (ov.flashTimer != "") {
        try SetTimer(ov.flashTimer, 0)
        ov.flashTimer := ""
    }
    for _, og in ov.strips {
        try og.Destroy()
    }
    ov.strips := []
    ov.visible := false
}

SpyOpenEventLog(ownerGui, uiaClient, ownPid, th, onClosed := "") {
    evtGui := Gui("+Resize +Owner" ownerGui.Hwnd, "AHK Event Log (Win / Input / UIA)")
    SpyApplyThemeWindow(evtGui, th)
    evtGui.MarginX := 0
    evtGui.MarginY := 0

    paused := false
    fltWin := true
    fltUia := true
    fltMouse := true
    fltKey := true
    records := []
    prevFgHwnd := 0
    prevFgTitle := ""
    prevFocusSig := ""
    lastUiaPollTick := 0
    keyDownPrev := Map()

    evtGui.SetFont("s9 w600 c" th.text, "Segoe UI")
    btnPause := evtGui.Add("Button", "x12 y10 w70 h24 Background" th.btn " c" th.text, "Pause")
    btnClear := evtGui.Add("Button", "x88 y10 w56 h24 Background" th.btn " c" th.text, "Clear")
    btnCopy := evtGui.Add("Button", "x150 y10 w72 h24 Background" th.btn " c" th.text, "Copy Log")
    btnJson := evtGui.Add("Button", "x228 y10 w78 h24 Background" th.btn " c" th.text, "Copy JSON")
    btnSave := evtGui.Add("Button", "x312 y10 w78 h24 Background" th.btn " c" th.text, "Save JSON")

    evtGui.SetFont("s9 Norm c" th.text, "Segoe UI")
    chkWin := evtGui.Add("CheckBox", "x404 y11 w52 h22 Background" th.bg " Checked1", "Win")
    chkUia := evtGui.Add("CheckBox", "x460 y11 w48 h22 Background" th.bg " Checked1", "UIA")
    chkMouse := evtGui.Add("CheckBox", "x512 y11 w62 h22 Background" th.bg " Checked1", "Mouse")
    chkKey := evtGui.Add("CheckBox", "x578 y11 w48 h22 Background" th.bg " Checked1", "Key")

    evtGui.SetFont("s8 Norm c" th.sub, "Segoe UI")
    txtStat := evtGui.Add("Text", "x12 y38 w736 h16 Background" th.bg, "Live • 0 events (timer-based, hook-free)")

    streamCard := SpyAddCard(evtGui, 12, 58, 736, 250, th.card, th.border)
    evtGui.SetFont("s9 Norm c" th.text, "Consolas")
    edStream := evtGui.Add("Edit", "x18 y64 w724 h238 ReadOnly Multi VScroll HScroll Background" th.card " c" th.text, "Listening for window switches, UIA focus, clicks & keys...")
    SpyThemeInput(edStream, th)

    detailCard := SpyAddCard(evtGui, 12, 318, 736, 150, th.card, th.border)
    edDetail := evtGui.Add("Edit", "x18 y324 w724 h138 ReadOnly Multi VScroll Background" th.card " c" th.text, "")
    SpyThemeInput(edDetail, th)

    ApplyEvtLayout(w, h) {
        w := Max(w, 640)
        h := Max(h, 320)
        txtStat.Move(12, 38, Max(120, w - 24), 16)
        avail := Max(120, h - 70)
        topH := Integer(avail * 0.62)
        botH := Max(60, avail - topH - 10)
        SpyMoveCard(streamCard, 12, 58, w - 24, topH)
        edStream.Move(18, 64, w - 36, topH - 12)
        y2 := 58 + topH + 10
        SpyMoveCard(detailCard, 12, y2, w - 24, botH)
        edDetail.Move(18, y2 + 6, w - 36, botH - 12)
    }
    evtGui.OnEvent("Size", (gObj, minMax, w, h) => (minMax != 1 ? ApplyEvtLayout(w, h) : 0))

    BuildEventsJson() {
        items := ""
        for i, r in records {
            items .= (i > 1 ? "," : "")
                . '{"seq":' i
                . ',"time":' SpyJsonStr(r.time)
                . ',"category":' SpyJsonStr(r.cat)
                . ',"event":' SpyJsonStr(r.evType)
                . ',"detail":' SpyJsonStr(r.detail) '}'
        }
        return '{"generator":"AHK Window Spy Event Log","count":' records.Length ',"events":[' items ']}'
    }

    PushRecord(cat, evType, detail) {
        stamp := FormatTime(, "HH:mm:ss.") SubStr("000" Mod(A_TickCount, 1000), -3)
        line := "[" stamp "] " cat " | " evType " | " SpySanitizeSingleLine(detail, 180)
        records.Push({ time: stamp, cat: cat, evType: evType, detail: detail, line: line })
        if (records.Length > 300) {
            records.RemoveAt(1)
        }
        joined := ""
        for i, r in records {
            joined .= (i > 1 ? "`r`n" : "") r.line
        }
        edStream.Value := joined
        try SendMessage(0x0115, 7, 0, edStream.Hwnd) ; WM_VSCROLL SB_BOTTOM
        edDetail.Value := "Category: " cat "`r`nEvent:    " evType "`r`nTime:     " stamp "`r`nDetail:   " detail
        txtStat.Text := (paused ? "PAUSED" : "Live") " • " records.Length " events"
    }

    WatchKeys := ["LButton", "RButton", "MButton", "Ctrl", "Alt", "Shift", "Enter", "Escape", "Space", "Tab"]
    PollEvents() {
        if (paused) {
            return
        }
        fg := 0
        try fg := WinExist("A")
        if (fg && SpyWindowPid(fg) != ownPid) {
            if (fltWin) {
                fgTitle := SpyWindowTextTimeout(fg, 256)
                if (fg != prevFgHwnd || fgTitle != prevFgTitle) {
                    fgExe := ""
                    try fgExe := WinGetProcessName("ahk_id " fg)
                    evName := (fg != prevFgHwnd) ? "WinActivate" : "TitleChange"
                    prevFgHwnd := fg
                    prevFgTitle := fgTitle
                    PushRecord("Window", evName, fgExe " [" SpyTruncateText(fgTitle, 64) "]")
                }
            }
            if (fltUia && uiaClient && uiaClient.ok && (A_TickCount - lastUiaPollTick) >= 160) {
                lastUiaPollTick := A_TickCount
                u := SpyUiaInspect(uiaClient, "focused", 0, 0, 0, ownPid, false, false)
                if (u.info != "") {
                    sig := u.info.controlType "|" u.info.name "|" u.info.automationId
                    if (sig != prevFocusSig) {
                        prevFocusSig := sig
                        PushRecord("UIA", "FocusChanged", SpyFormatUiaSelector(u.info))
                    }
                }
            }
        }
        if (fltMouse || fltKey) {
            for _, k in WatchKeys {
                isMouse := (k = "LButton" || k = "RButton" || k = "MButton")
                if (isMouse && !fltMouse) {
                    continue
                }
                if (!isMouse && !fltKey) {
                    continue
                }
                down := GetKeyState(k, "P")
                was := keyDownPrev.Has(k) ? keyDownPrev[k] : false
                if (down != was) {
                    keyDownPrev[k] := down
                    CoordMode("Mouse", "Screen")
                    mx := 0, my := 0
                    try MouseGetPos(&mx, &my)
                    PushRecord(isMouse ? "Mouse" : "Key", down ? (k " Down") : (k " Up"), "at " mx "," my)
                }
            }
        }
    }
    SetTimer(PollEvents, 50)

    TogglePause(*) {
        paused := !paused
        btnPause.Text := paused ? "Resume" : "Pause"
        txtStat.Text := (paused ? "PAUSED" : "Live") " • " records.Length " events"
    }
    ClearLog(*) {
        records := []
        edStream.Value := ""
        edDetail.Value := ""
        txtStat.Text := (paused ? "PAUSED" : "Live") " • 0 events"
    }
    CopyLog(*) {
        A_Clipboard := edStream.Value
        txtStat.Text := "Copied " records.Length " events to clipboard."
    }
    CopyJson(*) {
        A_Clipboard := BuildEventsJson()
        txtStat.Text := "Copied " records.Length " events as JSON to clipboard."
    }
    SaveJson(*) {
        path := ""
        try path := FileSelect("S16", "ahk-window-spy-events.json", "Save Event Log as JSON", "JSON (*.json)")
        if (path != "") {
            try {
                if (FileExist(path)) {
                    FileDelete(path)
                }
                FileAppend(BuildEventsJson(), path, "UTF-8")
                txtStat.Text := "Saved " records.Length " events to " path
            } catch as e {
                txtStat.Text := "Save failed: " e.Message
            }
        }
    }

    chkWin.OnEvent("Click", (*) => (fltWin := chkWin.Value != 0))
    chkUia.OnEvent("Click", (*) => (fltUia := chkUia.Value != 0))
    chkMouse.OnEvent("Click", (*) => (fltMouse := chkMouse.Value != 0))
    chkKey.OnEvent("Click", (*) => (fltKey := chkKey.Value != 0))
    btnPause.OnEvent("Click", TogglePause)
    btnClear.OnEvent("Click", ClearLog)
    btnCopy.OnEvent("Click", CopyLog)
    btnJson.OnEvent("Click", CopyJson)
    btnSave.OnEvent("Click", SaveJson)

    evtCtrl := {
        gui: evtGui,
        alive: true,
        Close: ""
    }
    CloseEvents(*) {
        if (!evtCtrl.alive) {
            return
        }
        evtCtrl.alive := false
        try SetTimer(PollEvents, 0)
        try evtGui.Destroy()
        if (onClosed) {
            onClosed()
        }
    }
    evtCtrl.Close := CloseEvents
    evtGui.OnEvent("Close", CloseEvents)
    evtGui.OnEvent("Escape", CloseEvents)

    ApplyEvtLayout(760, 480)
    evtGui.Show("w760 h480")
    return evtCtrl
}

; ============================================================================
; 5. GOLDEN-RATIO 5-CARD MAIN WINDOW SPY GUI WITH LIVE UIA NAVIGATOR
; ============================================================================

SpyRunGui(opts) {
    uiaClient := SpyUiaInit(opts.view)
    ownPid := DllCall("kernel32\GetCurrentProcessId", "UInt")
    th := SpyActiveTheme(opts.theme)

    state := {
        followMouse: true,
        alwaysOnTop: true,
        highlightOn: true,
        manualFreeze: false,
        lastSnap: "",
        inspectedElem: 0,
        openEvents: opts.events,
        cache: { hwnd: 0, tick: 0, ctrls: [], visibleText: "" },
        x: "",
        y: "",
        w: 1020,
        h: 632
    }

    ReleaseInspectedElem() {
        if (state.inspectedElem) {
            try ObjRelease(state.inspectedElem)
            state.inspectedElem := 0
        }
    }

    CreateSpyMain() {
        th := SpyActiveTheme(opts.theme)
        g := Gui("+Resize" (state.alwaysOnTop ? " +AlwaysOnTop" : ""), "AHK Window Spy (UIA)")
        SpyApplyThemeWindow(g, th)
        g.MarginX := 0
        g.MarginY := 0

        ov := SpyCreateOverlay(th.accent)
        evtWin := ""
        isFrozen := false
        lastWinTxt := ""
        lastMouseTxt := ""
        lastUiaTxt := ""
        lastTreeTxt := ""
        lastTextTxt := ""
        lastSwatch := ""
        pollFn := ""
        lastFreezeToggleTick := 0
        freezeHotkeys := ["~^LShift", "~^RShift", "~+LCtrl", "~+RCtrl"]

        ; --- Top Toolbar ---
        g.SetFont("s9 Norm c" th.text, "Segoe UI")
        chkFollow := g.Add("CheckBox", "x13 y10 w96 h22 Background" th.bg " Checked" (state.followMouse ? "1" : "0"), "Follow Mouse")
        chkTopmost := g.Add("CheckBox", "x115 y10 w102 h22 Background" th.bg " Checked" (state.alwaysOnTop ? "1" : "0"), "Always on Top")
        chkHighlight := g.Add("CheckBox", "x223 y10 w94 h22 Background" th.bg " Checked" (state.highlightOn ? "1" : "0"), "Highlight UIA")
        chkFreeze := g.Add("CheckBox", "x323 y10 w124 h22 Background" th.bg " Checked" (state.manualFreeze ? "1" : "0"), "Freeze (Ctrl+Shift)")

        g.SetFont("s9 w600 c" th.text, "Segoe UI")
        btnEvents := g.Add("Button", "x460 y9 w72 h24 Background" th.btn " c" th.text, "Event Log")
        g.SetFont("s9 w600 c" th.oled, "Segoe UI")
        btnTheme := g.Add("Button", "x538 y9 w82 h24 Background" th.btn " c" th.oled, "Themes ▾")
        g.SetFont("s9 w600 c" th.text, "Segoe UI")
        btnCopyAhk := g.Add("Button", "x626 y9 w70 h24 Background" th.btn " c" th.text, "Copy AHK")
        btnCopyUia := g.Add("Button", "x702 y9 w78 h24 Background" th.btn " c" th.text, "Copy UIA ▾")
        btnCopyJson := g.Add("Button", "x786 y9 w74 h24 Background" th.btn " c" th.text, "Copy JSON")

        sepTop := g.Add("Text", "x13 y42 w994 h1 Background" th.border, "")

        ; --- Left Column: UIA Element + Live Navigator Controls ---
        g.SetFont("s9 w600 c" th.oled, "Segoe UI")
        lblUia := g.Add("Text", "x13 y53 w220 h20 Background" th.bg, "UI Automation (UIA) Element")

        g.SetFont("s8 w600 c" th.text, "Segoe UI")
        btnUiaView := g.Add("Button", "x240 y50 w84 h22 Background" th.btn " c" th.oled, "View: " SpyUiaViewLabel(uiaClient.view) " ▾")
        btnNavParent := g.Add("Button", "x328 y50 w56 h22 Background" th.btn " c" th.text, "▲ Par")
        btnNavChild := g.Add("Button", "x388 y50 w56 h22 Background" th.btn " c" th.text, "▼ Chd")
        btnNavPrev := g.Add("Button", "x448 y50 w42 h22 Background" th.btn " c" th.text, "◄")
        btnNavNext := g.Add("Button", "x494 y50 w42 h22 Background" th.btn " c" th.text, "►")
        btnUiaFlash := g.Add("Button", "x540 y50 w48 h22 Background" th.btn " c" th.text, "Flash")
        btnUiaFocus := g.Add("Button", "x592 y50 w48 h22 Background" th.btn " c" th.text, "Focus")

        cardUia := SpyAddCard(g, 13, 76, 610, 260, th.card, th.border)
        g.SetFont("s9 Norm c" th.text, "Consolas")
        edUia := g.Add("Edit", "x20 y81 w596 h250 ReadOnly Multi VScroll HScroll Background" th.card " c" th.text, "")
        SpyThemeInput(edUia, th)

        g.SetFont("s9 w600 c" th.oled, "Segoe UI")
        lblTree := g.Add("Text", "x13 y350 w610 h18 Background" th.bg, "UIA Patterns, Ancestor Tree & Children")
        cardTree := SpyAddCard(g, 13, 373, 610, 170, th.card, th.border)
        g.SetFont("s9 Norm c" th.text, "Consolas")
        edTree := g.Add("Edit", "x20 y378 w596 h160 ReadOnly Multi VScroll HScroll Background" th.card " c" th.text, "")
        SpyThemeInput(edTree, th)

        ; --- Right Column: Win32 Window, Mouse+Pixel+Control, Visible Text ---
        g.SetFont("s9 w600 c" th.oled, "Segoe UI")
        lblWin := g.Add("Text", "x636 y53 w370 h18 Background" th.bg, "Window (Title, Class, Process & Geometry)")
        cardWin := SpyAddCard(g, 636, 76, 370, 170, th.card, th.border)
        g.SetFont("s9 Norm c" th.text, "Consolas")
        edWin := g.Add("Edit", "x643 y81 w356 h160 ReadOnly Multi VScroll Background" th.card " c" th.text, "")
        SpyThemeInput(edWin, th)

        g.SetFont("s9 w600 c" th.oled, "Segoe UI")
        lblMouse := g.Add("Text", "x636 y260 w330 h18 Background" th.bg, "Mouse, Pixel & Win32 Control")
        swatchFrame := g.Add("Text", "x980 y262 w26 h14 Background" th.border, "")
        swatchFill := g.Add("Text", "x981 y263 w24 h12 Background" th.card, "")
        cardMouse := SpyAddCard(g, 636, 283, 370, 160, th.card, th.border)
        g.SetFont("s9 Norm c" th.text, "Consolas")
        edMouse := g.Add("Edit", "x643 y288 w356 h150 ReadOnly Multi VScroll Background" th.card " c" th.text, "")
        SpyThemeInput(edMouse, th)

        g.SetFont("s9 w600 c" th.oled, "Segoe UI")
        lblText := g.Add("Text", "x636 y457 w370 h18 Background" th.bg, "Visible Window Text")
        cardText := SpyAddCard(g, 636, 480, 370, 100, th.card, th.border)
        g.SetFont("s9 Norm c" th.text, "Consolas")
        edText := g.Add("Edit", "x643 y485 w356 h90 ReadOnly Multi VScroll Background" th.card " c" th.text, "")
        SpyThemeInput(edText, th)

        sepBot := g.Add("Text", "x13 y596 w994 h1 Background" th.border, "")
        g.SetFont("s9 Norm c" th.sub, "Segoe UI")
        txtStatus := g.Add("Text", "x13 y602 w994 h18 Background" th.bg, "Live • Press Ctrl+Shift to freeze • Use ▲/▼/◄/► to walk UIA tree")

        ApplyLayout(w, h) {
            w := Max(w, 640)
            h := Max(h, 420)
            m := 13
            gap := 13
            hdrGap := 6
            hdrH := 20
            padX := 7
            padY := 5

            cbW1 := 96
            cbW2 := 102
            cbW3 := 94
            cbW4 := 124
            cbGap := 6
            evtW := 72
            thmW := 82
            ahkW := 70
            uiaW := 78
            jsonW := 74
            bGap := 6
            btnH := 24
            cbH := 22

            checksTot := cbW1 + cbW2 + cbW3 + cbW4 + cbGap * 3
            btnsTot := evtW + thmW + ahkW + uiaW + jsonW + bGap * 4
            singleRow := (w - 2 * m) >= (checksTot + btnsTot + gap)

            y0 := 9
            cx := m
            chkFollow.Move(cx, y0 + 1, cbW1, cbH)
            cx += cbW1 + cbGap
            chkTopmost.Move(cx, y0 + 1, cbW2, cbH)
            cx += cbW2 + cbGap
            chkHighlight.Move(cx, y0 + 1, cbW3, cbH)
            cx += cbW3 + cbGap
            chkFreeze.Move(cx, y0 + 1, cbW4, cbH)

            btnY := singleRow ? y0 : (y0 + cbH + 6)
            topLineY := btnY + btnH + 9
            bx := singleRow ? (w - m - btnsTot) : m
            btnEvents.Move(bx, btnY, evtW, btnH)
            bx += evtW + bGap
            btnTheme.Move(bx, btnY, thmW, btnH)
            bx += thmW + bGap
            btnCopyAhk.Move(bx, btnY, ahkW, btnH)
            bx += ahkW + bGap
            btnCopyUia.Move(bx, btnY, uiaW, btnH)
            bx += uiaW + bGap
            btnCopyJson.Move(bx, btnY, jsonW, btnH)

            sepTop.Move(m, topLineY, w - 2 * m, 1)

            footerH := 22
            footerLineY := h - 8 - footerH - 4
            sepBot.Move(m, footerLineY, w - 2 * m, 1)
            txtStatus.Move(m, footerLineY + 5, Max(120, w - 2 * m), 18)

            cTop := topLineY + 11
            cBot := footerLineY - 11
            availH := Max(220, cBot - cTop)
            availW := Max(340, w - 2 * m - gap)

            leftW := Integer((availW * 618) / 1000)
            rightW := availW - leftW
            leftX := m
            rightX := leftX + leftW + gap

            ; Left column (UIA): 61.8% Element / 38.2% Tree+Children
            navW := 86 + 52 + 52 + 30 + 30 + 46 + 46 + 4 * 6 ; 366px
            navFitsHeader := leftW >= (navW + 150)
            uiaExtraRow := navFitsHeader ? 0 : 26

            leftCardsH := Max(120, availH - 2 * (hdrH + hdrGap) - gap - uiaExtraRow)
            hUia := Integer((leftCardsH * 618) / 1000)
            hTree := leftCardsH - hUia

            lblUia.Move(leftX, cTop + 1, navFitsHeader ? Max(120, leftW - navW - 8) : leftW, hdrH)
            nx := navFitsHeader ? (leftX + leftW - navW) : leftX
            ny := navFitsHeader ? (cTop - 1) : (cTop + hdrH + 3)
            btnUiaView.Move(nx, ny, 86, 22)
            nx += 90
            btnNavParent.Move(nx, ny, 52, 22)
            nx += 56
            btnNavChild.Move(nx, ny, 52, 22)
            nx += 56
            btnNavPrev.Move(nx, ny, 30, 22)
            nx += 34
            btnNavNext.Move(nx, ny, 30, 22)
            nx += 34
            btnUiaFlash.Move(nx, ny, 46, 22)
            nx += 50
            btnUiaFocus.Move(nx, ny, 46, 22)

            uiaCardY := cTop + hdrH + hdrGap + uiaExtraRow
            SpyMoveCard(cardUia, leftX, uiaCardY, leftW, hUia)
            edUia.Move(leftX + padX, uiaCardY + padY, Max(20, leftW - 2 * padX), Max(20, hUia - 2 * padY))

            treeY := uiaCardY + hUia + gap
            lblTree.Move(leftX, treeY, leftW, hdrH)
            SpyMoveCard(cardTree, leftX, treeY + hdrH + hdrGap, leftW, hTree)
            edTree.Move(leftX + padX, treeY + hdrH + hdrGap + padY, Max(20, leftW - 2 * padX), Max(20, hTree - 2 * padY))

            ; Right column (Win32): 38.2% Window / 38.2% Mouse+Control / 23.6% Text
            rightCardsH := Max(150, availH - 3 * (hdrH + hdrGap) - 2 * gap)
            hWin := Integer((rightCardsH * 382) / 1000)
            hMouse := Integer((rightCardsH * 382) / 1000)
            hText := rightCardsH - hWin - hMouse

            ry := cTop
            lblWin.Move(rightX, ry + 1, rightW, hdrH)
            SpyMoveCard(cardWin, rightX, ry + hdrH + hdrGap, rightW, hWin)
            edWin.Move(rightX + padX, ry + hdrH + hdrGap + padY, Max(20, rightW - 2 * padX), Max(20, hWin - 2 * padY))

            ry += hdrH + hdrGap + hWin + gap
            lblMouse.Move(rightX, ry + 1, Max(40, rightW - 32), hdrH)
            swatchFrame.Move(rightX + rightW - 26, ry + 3, 26, 14)
            swatchFill.Move(rightX + rightW - 25, ry + 4, 24, 12)
            SpyMoveCard(cardMouse, rightX, ry + hdrH + hdrGap, rightW, hMouse)
            edMouse.Move(rightX + padX, ry + hdrH + hdrGap + padY, Max(20, rightW - 2 * padX), Max(20, hMouse - 2 * padY))

            ry += hdrH + hdrGap + hMouse + gap
            lblText.Move(rightX, ry + 1, rightW, hdrH)
            SpyMoveCard(cardText, rightX, ry + hdrH + hdrGap, rightW, hText)
            edText.Move(rightX + padX, ry + hdrH + hdrGap + padY, Max(20, rightW - 2 * padX), Max(20, hText - 2 * padY))
        }
        g.OnEvent("Size", (gObj, minMax, w, h) => (minMax != 1 ? ApplyLayout(w, h) : 0))

        RenderSnapshot(s) {
            if (s = "") {
                return
            }
            winTxt := SpyFormatWindowSection(s)
            mouseTxt := SpyFormatMouseControlSection(s)
            uiaTxt := SpyFormatUiaSection(s)
            treeTxt := SpyFormatUiaPathSection(s)
            textTxt := (s.visibleText != "") ? s.visibleText : "(none)"

            if (winTxt != lastWinTxt) {
                lastWinTxt := winTxt
                edWin.Value := winTxt
            }
            if (mouseTxt != lastMouseTxt) {
                lastMouseTxt := mouseTxt
                edMouse.Value := mouseTxt
            }
            if (uiaTxt != lastUiaTxt) {
                lastUiaTxt := uiaTxt
                edUia.Value := uiaTxt
            }
            if (treeTxt != lastTreeTxt) {
                lastTreeTxt := treeTxt
                edTree.Value := treeTxt
            }
            if (textTxt != lastTextTxt) {
                lastTextTxt := textTxt
                edText.Value := textTxt
            }
            hexClean := LTrim(s.pixelHex, "#")
            if (StrLen(hexClean) = 6 && hexClean != lastSwatch) {
                lastSwatch := hexClean
                try swatchFill.Opt("+Background" hexClean)
            }
            if (state.highlightOn && s.uia != "" && s.uia.rect.w > 0 && s.uia.rect.h > 0) {
                SpyShowOverlay(ov, s.uia.rect)
            } else {
                SpyHideOverlay(ov)
            }
        }

        UpdateStatus(text) {
            txtStatus.Text := text
        }

        SetFreeze(newVal) {
            state.manualFreeze := newVal
            isFrozen := newVal
            chkFreeze.Value := newVal ? 1 : 0
            if (newVal) {
                UpdateStatus("FROZEN • Press Ctrl+Shift or uncheck Freeze to resume • ▲/▼/◄/► walk UIA tree")
            } else {
                UpdateStatus(state.followMouse ? "Live • Press Ctrl+Shift to freeze" : "Live (Focused Window) • Press Ctrl+Shift to freeze")
            }
        }

        OnGlobalFreezeHotkey(*) {
            now := A_TickCount
            if (now - lastFreezeToggleTick < 250) {
                return
            }
            lastFreezeToggleTick := now
            SetFreeze(!state.manualFreeze)
        }

        RefreshInspectedUia(statusMsg := "") {
            if (!state.inspectedElem || state.lastSnap = "") {
                return
            }
            info := SpyUiaReadElement(uiaClient, state.inspectedElem, true)
            state.lastSnap.uia := info
            state.lastSnap.uiaStatus := "OK"
            lastUiaTxt := ""
            lastTreeTxt := ""
            RenderSnapshot(state.lastSnap)
            if (statusMsg != "") {
                UpdateStatus(statusMsg)
            }
        }

        NavigateUia(direction) {
            if (!uiaClient || !uiaClient.ok) {
                UpdateStatus("UIA is unavailable.")
                return
            }
            if (!state.inspectedElem) {
                UpdateStatus("Hover an element first before navigating the UIA tree.")
                return
            }
            nextElem := SpyUiaNavigateElem(uiaClient, state.inspectedElem, direction)
            if (!nextElem) {
                UpdateStatus("No " direction " element in " SpyUiaViewLabel(uiaClient.view) " View.")
                return
            }
            if (!state.manualFreeze) {
                SetFreeze(true)
            }
            ReleaseInspectedElem()
            state.inspectedElem := nextElem
            RefreshInspectedUia("Navigated " direction " (" SpyUiaViewLabel(uiaClient.view) " View) — FROZEN")
            if (state.lastSnap != "" && state.lastSnap.uia != "") {
                SpyFlashOverlay(ov, state.lastSnap.uia.rect, state.highlightOn)
            }
        }

        SwitchUiaView(newView) {
            uiaClient.view := SpyNormalizeUiaView(newView)
            opts.view := uiaClient.view
            btnUiaView.Text := "View: " SpyUiaViewLabel(uiaClient.view) " ▾"
            if (state.inspectedElem && state.lastSnap != "") {
                RefreshInspectedUia("Switched UIA tree walker to " SpyUiaViewLabel(uiaClient.view) " View.")
            } else {
                UpdateStatus("UIA tree walker: " SpyUiaViewLabel(uiaClient.view) " View.")
            }
        }

        OpenUiaViewMenu(*) {
            m := Menu()
            for _, v in ["control", "raw", "content"] {
                lbl := SpyUiaViewLabel(v) " View"
                m.Add(lbl, ((chosen, *) => SwitchUiaView(chosen)).Bind(v))
                if (v = uiaClient.view) {
                    try m.Check(lbl)
                }
            }
            m.Show()
        }

        OpenCopyUiaMenu(*) {
            if (state.lastSnap = "" || state.lastSnap.uia = "") {
                UpdateStatus("No UIA element captured yet.")
                return
            }
            m := Menu()
            m.Add("Copy UIA Selector & Path", (*) => (
                A_Clipboard := SpyFormatUiaSelector(state.lastSnap.uia),
                UpdateStatus("Copied UIA selector & path to clipboard.")
            ))
            m.Add("Copy Runnable AHK v2 UIA Code", (*) => (
                A_Clipboard := SpyFormatUiaCodeSnippet(state.lastSnap),
                UpdateStatus("Copied runnable AHK v2 UIA lookup code to clipboard.")
            ))
            m.Add("Copy UIA Tree Path Only", (*) => (
                A_Clipboard := state.lastSnap.uia.path,
                UpdateStatus("Copied UIA ancestor tree path to clipboard.")
            ))
            if (state.lastSnap.uia.runtimeId.Length > 0) {
                m.Add("Copy RuntimeId", (*) => (
                    A_Clipboard := "[" SpyFormatIntArray(state.lastSnap.uia.runtimeId) "]",
                    UpdateStatus("Copied UIA RuntimeId to clipboard.")
                ))
            }
            m.Show()
        }

        FlashCurrentUia(*) {
            if (state.lastSnap != "" && state.lastSnap.uia != "" && state.lastSnap.uia.rect.w > 0 && state.lastSnap.uia.rect.h > 0) {
                SpyFlashOverlay(ov, state.lastSnap.uia.rect, state.highlightOn)
                UpdateStatus("Flashed highlight on " state.lastSnap.uia.controlType ".")
            } else {
                UpdateStatus("No UIA element bounding rectangle to highlight.")
            }
        }

        FocusCurrentUia(*) {
            if (!state.inspectedElem) {
                UpdateStatus("No live UIA element handle available to focus.")
                return
            }
            hr := -1
            try hr := ComCall(3, state.inspectedElem) ; IUIAutomationElement::SetFocus
            if (hr >= 0) {
                UpdateStatus("Called UIA SetFocus() on inspected element.")
            } else {
                UpdateStatus("UIA SetFocus() was refused by the target element (hr=0x" Format("{:X}", hr & 0xFFFFFFFF) ").")
            }
        }

        PollTick() {
            if (state.manualFreeze) {
                if (!isFrozen) {
                    SetFreeze(true)
                }
                return
            }
            if (isFrozen) {
                SetFreeze(false)
            }
            snap := SpyCaptureSnapshot(uiaClient, state.followMouse, state.lastSnap, ownPid, state.cache, true)
            if (snap.uiaElem) {
                ReleaseInspectedElem()
                state.inspectedElem := snap.uiaElem
                snap.uiaElem := 0
            }
            state.lastSnap := snap
            RenderSnapshot(snap)
            if (snap.preservedSelf) {
                UpdateStatus("Live • Hovering Window Spy (target preserved — click ▲/▼/◄/► or Copy)")
            } else if (!state.manualFreeze) {
                UpdateStatus(state.followMouse ? "Live • Press Ctrl+Shift to freeze" : "Live (Focused Window) • Press Ctrl+Shift to freeze")
            }
        }

        TeardownMain() {
            for _, hk in freezeHotkeys {
                try Hotkey(hk, "Off")
            }
            if (pollFn != "") {
                try SetTimer(pollFn, 0)
                pollFn := ""
            }
            if (evtWin != "" && evtWin.alive) {
                evtWin.Close()
            }
            SpyDestroyOverlay(ov)
        }

        SwitchTheme(newId) {
            SpyWriteTheme(newId)
            opts.theme := newId
            gx := "", gy := "", gw := state.w, gh := state.h
            try WinGetPos(&gx, &gy, &gw, &gh, "ahk_id " g.Hwnd)
            if (gx != "" && gy != "") {
                state.x := gx
                state.y := gy
                state.w := Max(640, gw)
                state.h := Max(420, gh)
            }
            state.openEvents := (evtWin != "" && evtWin.alive)
            TeardownMain()
            try g.Destroy()
            CreateSpyMain()
        }

        OpenThemeMenu(*) {
            m := Menu()
            for _, item in SpyThemes() {
                tid := item.id
                label := item.short " — " item.name
                m.Add(label, ((chosen, *) => SwitchTheme(chosen)).Bind(tid))
                if (tid = th.id) {
                    try m.Check(label)
                }
            }
            m.Show()
        }

        ToggleEvents(*) {
            if (evtWin != "" && evtWin.alive) {
                evtWin.Close()
                evtWin := ""
            } else {
                evtWin := SpyOpenEventLog(g, uiaClient, ownPid, th, () => (evtWin := ""))
            }
        }

        chkFollow.OnEvent("Click", (*) => (state.followMouse := (chkFollow.Value != 0)))
        chkTopmost.OnEvent("Click", (*) => (
            state.alwaysOnTop := (chkTopmost.Value != 0),
            g.Opt(state.alwaysOnTop ? "+AlwaysOnTop" : "-AlwaysOnTop")
        ))
        chkHighlight.OnEvent("Click", (*) => (
            state.highlightOn := (chkHighlight.Value != 0),
            !state.highlightOn ? SpyHideOverlay(ov) : RenderSnapshot(state.lastSnap)
        ))
        chkFreeze.OnEvent("Click", (*) => SetFreeze(chkFreeze.Value != 0))
        btnEvents.OnEvent("Click", ToggleEvents)
        btnTheme.OnEvent("Click", OpenThemeMenu)
        btnCopyAhk.OnEvent("Click", (*) => (
            state.lastSnap != "" ? (A_Clipboard := SpyFormatAhkSnippet(state.lastSnap), UpdateStatus("Copied AHK v2 snippet to clipboard.")) : 0
        ))
        btnCopyUia.OnEvent("Click", OpenCopyUiaMenu)
        btnCopyJson.OnEvent("Click", (*) => (
            state.lastSnap != "" ? (A_Clipboard := SpyFormatJson(state.lastSnap), UpdateStatus("Copied JSON snapshot to clipboard.")) : 0
        ))

        btnUiaView.OnEvent("Click", OpenUiaViewMenu)
        btnNavParent.OnEvent("Click", (*) => NavigateUia("parent"))
        btnNavChild.OnEvent("Click", (*) => NavigateUia("child"))
        btnNavPrev.OnEvent("Click", (*) => NavigateUia("prev"))
        btnNavNext.OnEvent("Click", (*) => NavigateUia("next"))
        btnUiaFlash.OnEvent("Click", FlashCurrentUia)
        btnUiaFocus.OnEvent("Click", FocusCurrentUia)

        OnCloseSpy(*) {
            TeardownMain()
            ReleaseInspectedElem()
            SpyUiaClose(uiaClient)
            try g.Destroy()
            ExitApp(0)
        }
        g.OnEvent("Close", OnCloseSpy)
        g.OnEvent("Escape", OnCloseSpy)

        ApplyLayout(state.w, state.h)
        if (state.lastSnap != "") {
            RenderSnapshot(state.lastSnap)
        }
        if (opts.smoke) {
            OnCloseSpy()
            return
        }
        if (state.x != "" && state.y != "") {
            g.Show("x" state.x " y" state.y " w" state.w " h" state.h)
        } else {
            g.Show("w" state.w " h" state.h " Center")
        }
        if (state.openEvents) {
            ToggleEvents()
        }
        try HotIf()
        for _, hk in freezeHotkeys {
            try Hotkey(hk, OnGlobalFreezeHotkey, "On")
        }
        pollFn := PollTick
        SetTimer(pollFn, 120)
        PollTick()
    }

    CreateSpyMain()
}

; ============================================================================
; 6. ENTRYPOINT
; ============================================================================

SpyMain() {
    SpyInitDpi()
    opts := SpyParseArgs()
    if (opts.once) {
        uia := SpyUiaInit(opts.view)
        snap := SpyCaptureSnapshot(uia, true)
        SpyUiaClose(uia)
        out := opts.json ? SpyFormatJson(snap) : SpyFormatCliReport(snap)
        FileAppend(out "`n", "*", "UTF-8")
        ExitApp(0)
    }
    if (opts.text) {
        uia := SpyUiaInit(opts.view)
        cache := { hwnd: 0, tick: 0, ctrls: [], visibleText: "" }
        lastLine := ""
        loop {
            snap := SpyCaptureSnapshot(uia, true, "", 0, cache, false)
            line := SpyFormatConsoleLine(snap)
            if (line != lastLine) {
                FileAppend(line "`n", "*", "UTF-8")
                lastLine := line
            }
            Sleep(200)
        }
    }
    SpyRunGui(opts)
}

SpyMain()

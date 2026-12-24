; SPDX-License-Identifier: AGPL-3.0-only
; Clean-room unified ahk UX suite: Dash, Installer, Uninstaller, New Script & CLI (Dark UI).
#Requires AutoHotkey v2.0
#SingleInstance Force

; ============================================================================
; 1. SHARED CORE, REGISTRY, DOWNLOAD, DARK UI & AUDIO HELPERS
; ============================================================================

UxAppName() => "ahk"
UxDisplayName() => "ahk (AutoHotkey in Rust)"
UxPublisher() => "danalec"
UxRepoSlug() => "danalec/ahk"
UxUrl() => "https://github.com/" UxRepoSlug()
UxDocsUrl() => UxUrl() "/tree/master/docs"
UxUninstallSubKey() => "Software\Microsoft\Windows\CurrentVersion\Uninstall\ahk"
UxUserEnvKey() => "HKCU\Environment"
UxMachineEnvKey() => "HKLM\SYSTEM\CurrentVersion\Control\Session Manager\Environment"
UxEditorRegKey() => "HKCU\Software\ahk"

UxThemeRegKey() => UxEditorRegKey()

UxHexToBgr(hex) {
    clean := LTrim(Trim(hex), "#")
    if (StrLen(clean) != 6) {
        return 0
    }
    r := Integer("0x" SubStr(clean, 1, 2))
    g := Integer("0x" SubStr(clean, 3, 2))
    b := Integer("0x" SubStr(clean, 5, 2))
    return (b << 16) | (g << 8) | r
}

UxThemes() {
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

UxResolveThemeId(raw) {
    low := StrLower(Trim(raw))
    if (low = "" || low = "auto") {
        return ""
    }
    aliases := Map(
        "obs", "obsidian", "dark", "obsidian",
        "amb", "amber", "vintage", "amber", "vintageamber", "amber", "vintage-amber", "amber",
        "nrd", "nord", "nordstudio", "nord", "nord-studio", "nord",
        "highcontrast", "oled", "high-contrast", "oled", "hc", "oled",
        "phosphor", "crt", "phosphor-crt", "crt", "green", "crt", "p31", "crt",
        "syn", "synthwave", "synth", "synthwave", "synthwave84", "synthwave", "neon", "synthwave",
        "silv", "silver", "eurorack", "silver", "eurorack-silver", "silver", "light", "silver",
        "drac", "dracula", "dracula-rack", "dracula",
        "gruv", "gruvbox", "gruvbox-warm", "gruvbox",
        "moch", "mocha", "catppuccin", "mocha", "catppuccin-mocha", "mocha",
        "solr", "solarized", "solar", "solarized", "solarized-lab", "solarized",
        "808", "tr808", "roland", "tr808", "tape", "tr808", "tapedeck", "tr808",
        "barb", "barbie", "pink", "barbie", "shock", "barbie", "hotpink", "barbie", "rosa", "barbie",
        "evangelion", "eva", "eva-ui", "eva", "nerv", "eva", "magi", "eva", "eva01", "eva"
    )
    if (aliases.Has(low)) {
        return aliases[low]
    }
    for _, th in UxThemes() {
        if (th.id = low) {
            return th.id
        }
    }
    return "obsidian"
}

UxGetTheme(id) {
    resolved := UxResolveThemeId(id)
    if (resolved = "") {
        resolved := "obsidian"
    }
    for _, th in UxThemes() {
        if (th.id = resolved) {
            return th
        }
    }
    return UxThemes()[1]
}

UxNextThemeId(id) {
    cur := UxGetTheme(id).id
    themes := UxThemes()
    for i, th in themes {
        if (th.id = cur) {
            nxt := (i >= themes.Length) ? 1 : (i + 1)
            return themes[nxt].id
        }
    }
    return themes[1].id
}

UxReadTheme() {
    try {
        val := RegRead(UxThemeRegKey(), "Theme")
        resolved := UxResolveThemeId(val)
        return (resolved != "") ? resolved : "obsidian"
    } catch {
        return "obsidian"
    }
}

UxWriteTheme(themeId) {
    clean := UxGetTheme(themeId).id
    try RegWrite(clean, "REG_SZ", UxThemeRegKey(), "Theme")
    return clean
}

UxActiveTheme(opts := "") {
    if (opts != "" && opts.HasOwnProp("theme") && opts.theme != "") {
        r := UxResolveThemeId(opts.theme)
        if (r != "") {
            return UxGetTheme(r)
        }
    }
    return UxGetTheme(UxReadTheme())
}

UxShortcutsRegKey() => UxEditorRegKey() "\Keys"

UxNormalizeHotkey(hk) {
    raw := Trim(hk)
    if (raw = "") {
        return ""
    }
    hasCtrl := false
    hasAlt := false
    hasShift := false
    hasWin := false
    pos := 1
    len := StrLen(raw)
    while (pos < len) {
        ch := SubStr(raw, pos, 1)
        if (ch = "^") {
            hasCtrl := true
        } else if (ch = "!") {
            hasAlt := true
        } else if (ch = "+") {
            hasShift := true
        } else if (ch = "#") {
            hasWin := true
        } else {
            break
        }
        pos += 1
    }
    keyPart := StrLower(Trim(SubStr(raw, pos)))
    if (keyPart = "") {
        return ""
    }
    return (hasCtrl ? "^" : "") (hasAlt ? "!" : "") (hasShift ? "+" : "") (hasWin ? "#" : "") keyPart
}

UxFormatHotkeyHint(hk) {
    norm := UxNormalizeHotkey(hk)
    if (norm = "") {
        return ""
    }
    prefix := ""
    pos := 1
    len := StrLen(norm)
    while (pos < len) {
        ch := SubStr(norm, pos, 1)
        if (ch = "^") {
            prefix .= "Ctrl+"
        } else if (ch = "!") {
            prefix .= "Alt+"
        } else if (ch = "+") {
            prefix .= "Shift+"
        } else if (ch = "#") {
            prefix .= "Win+"
        } else {
            break
        }
        pos += 1
    }
    key := SubStr(norm, pos)
    if (StrLen(key) = 1 || RegExMatch(key, "^f[0-9]+$")) {
        key := StrUpper(key)
    } else {
        key := StrUpper(SubStr(key, 1, 1)) SubStr(key, 2)
    }
    return prefix key
}

UxShortcutDefs() {
    static defs := [
        { id: "toggle_bar", label: "Show / Hide Bar", defaultKey: "^!d", global: true },
        { id: "new_script", label: "New Script...", defaultKey: "^n", global: false },
        { id: "spy", label: "Window Spy", defaultKey: "^w", global: false },
        { id: "run_script", label: "Run / Debug...", defaultKey: "^r", global: false },
        { id: "compile", label: "Compile (.exe)...", defaultKey: "^e", global: false },
        { id: "ahk_mcp", label: "Launch ahk-mcp", defaultKey: "^m", global: false },
        { id: "mcp_config", label: "MCP Config...", defaultKey: "^+m", global: false },
        { id: "docs", label: "Open Docs", defaultKey: "F1", global: false },
        { id: "toggle_sys", label: "Expand / Collapse SYS", defaultKey: "^s", global: false },
        { id: "next_theme", label: "Next Theme", defaultKey: "^t", global: false },
        { id: "theme_menu", label: "Themes Menu", defaultKey: "^+t", global: false },
        { id: "toggle_pin", label: "Toggle Pin (Top)", defaultKey: "^p", global: false },
        { id: "toggle_mute", label: "Toggle Mute", defaultKey: "^u", global: false },
        { id: "shortcuts_dlg", label: "Customize Shortcuts...", defaultKey: "^k", global: false }
    ]
    return defs
}

UxReadShortcuts() {
    keyMap := Map()
    regKey := UxShortcutsRegKey()
    for _, def in UxShortcutDefs() {
        val := def.defaultKey
        try {
            raw := RegRead(regKey, def.id)
            val := (raw = "__NONE__") ? "" : Trim(raw)
        }
        keyMap[def.id] := val
    }
    return keyMap
}

UxWriteShortcuts(keyMap) {
    regKey := UxShortcutsRegKey()
    for _, def in UxShortcutDefs() {
        val := keyMap.Has(def.id) ? Trim(keyMap[def.id]) : ""
        try RegWrite(val = "" ? "__NONE__" : val, "REG_SZ", regKey, def.id)
    }
}

UxResetShortcuts() {
    try RegDeleteKey(UxShortcutsRegKey())
    return UxReadShortcuts()
}

UxApplyDarkWindow(g, th := "") {
    if (th = "") {
        th := UxGetTheme(UxReadTheme())
    }
    g.BackColor := th.bg
    g.SetFont("s10 c" th.text, "Segoe UI")
    darkVal := th.dark ? 1 : 0
    ; DWMWA_USE_IMMERSIVE_DARK_MODE (20/19), DWMWA_WINDOW_CORNER_PREFERENCE (33),
    ; DWMWA_BORDER_COLOR (34), DWMWA_CAPTION_COLOR (35), DWMWA_TEXT_COLOR (36).
    for _, attr in [20, 19] {
        try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", attr, "Int*", darkVal, "UInt", 4)
    }
    cornerPref := (th.id = "eva") ? 1 : 2 ; DWMWCP_DONOTROUND (1) for EVA HUD, ROUND (2) otherwise
    try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", 33, "Int*", cornerPref, "UInt", 4)
    try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", 35, "UInt*", UxHexToBgr(th.panel), "UInt", 4)
    try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", 36, "UInt*", UxHexToBgr(th.text), "UInt", 4)
    try DllCall("dwmapi\DwmSetWindowAttribute", "Ptr", g.Hwnd, "UInt", 34, "UInt*", UxHexToBgr(th.border), "UInt", 4)
}

UxDarkInputTheme(ctrl, theme := "DarkMode_Explorer", th := "") {
    if (th != "" && !th.dark) {
        return
    }
    try DllCall("uxtheme\SetWindowTheme", "Ptr", ctrl.Hwnd, "Str", theme, "Ptr", 0)
}

UxDarkComboTheme(ctrl, th := "") {
    if (th != "" && !th.dark) {
        return
    }
    try DllCall("uxtheme\SetWindowTheme", "Ptr", ctrl.Hwnd, "Str", "DarkMode_CFD", "Ptr", 0)
}

UxAddCard(g, x, y, w, h, fillHex := "161B22", borderHex := "30363D") {
    if (w > 2 && h > 2) {
        g.Add("Text", "x" x " y" y " w" w " h1 Background" borderHex, "")
        g.Add("Text", "x" x " y" (y + h - 1) " w" w " h1 Background" borderHex, "")
        g.Add("Text", "x" x " y" (y + 1) " w1 h" (h - 2) " Background" borderHex, "")
        g.Add("Text", "x" (x + w - 1) " y" (y + 1) " w1 h" (h - 2) " Background" borderHex, "")
        g.Add("Text", "x" (x + 1) " y" (y + 1) " w" (w - 2) " h" (h - 2) " Background" fillHex, "")
    } else {
        g.Add("Text", "x" x " y" y " w" w " h" h " Background" fillHex, "")
    }
}

UxAddDarkEdit(g, x, y, w, h, value := "", extraOpts := "", th := "") {
    if (th = "") {
        th := UxGetTheme(UxReadTheme())
    }
    UxAddCard(g, x, y, w, h, th.bg, th.border)
    editOpts := "x" (x + 8) " y" (y + 5) " w" (w - 16) " h" (h - 10) " Background" th.bg " c" th.text
    if (extraOpts != "") {
        editOpts .= " " extraOpts
    }
    ed := g.Add("Edit", editOpts, value)
    UxDarkInputTheme(ed, "DarkMode_Explorer", th)
    return ed
}

UxAddBrandIcon(g, x, y, size := 38, bgHex := "161B22", ahkExe := "") {
    iconSrc := ""
    if (UxIsRustAhkExe(ahkExe) && FileExist(ahkExe)) {
        iconSrc := ahkExe
    } else {
        found := UxDiscoverRustAhk()
        if (found != "" && FileExist(found)) {
            iconSrc := found
        } else {
            icoFile := UxJoinPath(UxParentDir(A_ScriptDir), "resources\icon.ico")
            if (FileExist(icoFile)) {
                iconSrc := icoFile
            } else {
                iconSrc := A_AhkPath
            }
        }
    }
    try {
        return g.Add("Picture", "x" x " y" y " w" size " h" size " Icon1 Background" bgHex, iconSrc)
    }
    return ""
}

UxFormatArchLabel(arch) {
    if (arch = "aarch64-windows") {
        return "Windows ARM64"
    }
    if (arch = "x86_64-windows-xp") {
        return "Windows XP x64"
    }
    if (arch = "i686-windows-xp") {
        return "Windows XP x86"
    }
    return "Windows x64"
}

UxNormalizeDir(dir) {
    dir := Trim(dir, ' `t`r`n"')
    while (StrLen(dir) > 3 && SubStr(dir, -1) = "\") {
        dir := SubStr(dir, 1, -1)
    }
    return dir
}

UxParentDir(path) {
    SplitPath(UxNormalizeDir(path), , &parent)
    return parent
}

UxJoinPath(base, rel) {
    return UxNormalizeDir(base) "\" LTrim(rel, "\")
}

UxIsRustAhkExe(exePath) {
    if (exePath = "" || !FileExist(exePath)) {
        return false
    }
    SplitPath(exePath, &exeName)
    low := StrLower(exeName)
    return (low = "ahk.exe" || SubStr(low, 1, 4) = "ahk-")
}

UxVersionOfExe(exePath) {
    if (!UxIsRustAhkExe(exePath)) {
        return ""
    }
    res := UxRunCapture('"' exePath '" --version')
    if (res.code != 0) {
        return ""
    }
    out := Trim(res.output, " `t`r`n")
    if (out != "") {
        lines := StrSplit(out, "`n", "`r")
        out := (lines.Length >= 1) ? Trim(lines[1], " `t`r`n") : ""
    }
    if (StrLower(SubStr(out, 1, 4)) = "ahk ") {
        out := Trim(SubStr(out, 5), " `t`r`n")
    }
    if (out != "" && RegExMatch(out, "^[0-9]+\.[0-9]+")) {
        return out
    }
    return ""
}

UxIsAhkBinary(exePath) => FileExist(exePath) != "" && UxVersionOfExe(exePath) != ""

UxVersion() {
    static cached := ""
    if (cached != "") {
        return cached
    }
    ver := UxVersionOfExe(A_AhkPath)
    if (ver != "") {
        cached := ver
        return cached
    }
    return "unknown"
}

UxIsDevBuildDir(dir) {
    low := StrLower(UxNormalizeDir(dir))
    if (low = "") {
        return false
    }
    if (SubStr(low, -13) = "\target\debug" || SubStr(low, -15) = "\target\release") {
        return true
    }
    if (InStr(low, "\target\")) {
        probe := UxNormalizeDir(dir)
        Loop 3 {
            probe := UxParentDir(probe)
            if (probe = "") {
                break
            }
            if (FileExist(UxJoinPath(probe, "Cargo.toml"))) {
                return true
            }
        }
    }
    return false
}

UxIsSafeUninstallDir(dir) {
    clean := UxNormalizeDir(dir)
    if (clean = "" || StrLen(clean) <= 3) {
        return false
    }
    low := StrLower(clean)
    protected := [
        A_WinDir,
        A_ProgramFiles,
        EnvGet("ProgramFiles(x86)"),
        EnvGet("USERPROFILE"),
        A_MyDocuments,
        A_Desktop,
        A_AppData,
        EnvGet("LOCALAPPDATA"),
        A_Temp
    ]
    for _, raw in protected {
        p := StrLower(UxNormalizeDir(raw))
        if (p != "" && low = p) {
            return false
        }
    }
    return true
}

UxDefaultInstallDir(scope := "user") {
    if (scope = "machine") {
        return UxJoinPath(A_ProgramFiles, "ahk")
    }
    localApp := EnvGet("LOCALAPPDATA")
    if (localApp = "") {
        localApp := UxJoinPath(A_AppData, "..\Local")
    }
    return UxJoinPath(localApp, "Programs\ahk")
}

UxScopeRootHive(scope) {
    return (scope = "machine") ? "HKLM" : "HKCU"
}

UxIsInstalled(scope) {
    hive := UxScopeRootHive(scope)
    key := hive "\" UxUninstallSubKey()
    try {
        loc := RegRead(key, "InstallLocation")
        return loc != ""
    } catch {
        return false
    }
}

UxReadInstallDir(scope) {
    hive := UxScopeRootHive(scope)
    key := hive "\" UxUninstallSubKey()
    try {
        return UxNormalizeDir(RegRead(key, "InstallLocation"))
    } catch {
        return ""
    }
}

UxBroadcastEnvChange() {
    ; HWND_BROADCAST = 0xFFFF, WM_SETTINGCHANGE = 0x001A, SMTO_ABORTIFHUNG = 0x0002
    try {
        DllCall(
            "user32\SendMessageTimeoutW",
            "Ptr", 0xFFFF,
            "UInt", 0x001A,
            "Ptr", 0,
            "Str", "Environment",
            "UInt", 0x0002,
            "UInt", 2000,
            "Ptr*", 0
        )
    }
}

UxNotifyShellAssoc() {
    ; SHCNE_ASSOCCHANGED = 0x08000000, SHCNF_IDLIST | SHCNF_FLUSH = 0x1000
    try {
        DllCall("shell32\SHChangeNotify", "Int", 0x08000000, "UInt", 0x1000, "Ptr", 0, "Ptr", 0)
    }
}

UxPathStatus(dir) {
    return {
        user: UxPathContains(UxReadPathEnv("user"), dir),
        machine: UxPathContains(UxReadPathEnv("machine"), dir)
    }
}

UxSplitPathEnv(pathStr) {
    parts := []
    for _, raw in StrSplit(pathStr, ";") {
        item := Trim(raw)
        if (item != "") {
            parts.Push(item)
        }
    }
    return parts
}

UxPathContains(pathStr, dir) {
    needle := StrLower(UxNormalizeDir(dir))
    for _, entry in UxSplitPathEnv(pathStr) {
        if (StrLower(UxNormalizeDir(entry)) = needle) {
            return true
        }
    }
    return false
}

UxReadPathEnv(scope) {
    key := (scope = "machine") ? UxMachineEnvKey() : UxUserEnvKey()
    try {
        return RegRead(key, "Path")
    } catch {
        return ""
    }
}

UxPathAdd(scope, dir) {
    key := (scope = "machine") ? UxMachineEnvKey() : UxUserEnvKey()
    cleanDir := UxNormalizeDir(dir)
    current := UxReadPathEnv(scope)
    if (UxPathContains(current, cleanDir)) {
        return true
    }
    parts := UxSplitPathEnv(current)
    parts.Push(cleanDir)
    joined := ""
    for i, item in parts {
        joined .= (i > 1 ? ";" : "") item
    }
    RegWrite(joined, "REG_EXPAND_SZ", key, "Path")
    UxBroadcastEnvChange()
    return true
}

UxPathRemove(scope, dir) {
    key := (scope = "machine") ? UxMachineEnvKey() : UxUserEnvKey()
    needle := StrLower(UxNormalizeDir(dir))
    current := UxReadPathEnv(scope)
    if (current = "") {
        return false
    }
    kept := []
    changed := false
    for _, item in UxSplitPathEnv(current) {
        if (StrLower(UxNormalizeDir(item)) = needle) {
            changed := true
            continue
        }
        kept.Push(item)
    }
    if (!changed) {
        return false
    }
    joined := ""
    for i, item in kept {
        joined .= (i > 1 ? ";" : "") item
    }
    if (joined = "") {
        try RegDelete(key, "Path")
    } else {
        RegWrite(joined, "REG_EXPAND_SZ", key, "Path")
    }
    UxBroadcastEnvChange()
    return true
}

UxClassesRoot(scope) {
    return UxScopeRootHive(scope) "\Software\Classes"
}

UxAssociatedScope() {
    userOk := false
    machOk := false
    for _, scope in ["user", "machine"] {
        root := UxClassesRoot(scope)
        try {
            progid := RegRead(root "\.ahk", "")
            if (progid = "ahk.Script") {
                if (scope = "user") {
                    userOk := true
                } else {
                    machOk := true
                }
            }
        }
    }
    if (userOk && machOk) {
        return "both"
    }
    if (userOk) {
        return "user"
    }
    if (machOk) {
        return "machine"
    }
    return ""
}

UxIsAssociated() => UxAssociatedScope() != ""

UxRegisterAssociation(scope, ahkExe) {
    root := UxClassesRoot(scope)
    openCmd := '"' ahkExe '" "%1" %*'
    compileCmd := '"' ahkExe '" --compile "%1"'
    editCmd := UxEditorCommand(UxReadEditor())

    RegWrite("ahk.Script", "REG_SZ", root "\.ahk", "")
    RegWrite("", "REG_SZ", root "\.ahk\ShellNew", "NullFile")
    RegWrite("AutoHotkey Script (ahk)", "REG_SZ", root "\ahk.Script", "")
    RegWrite('"' ahkExe '",0', "REG_SZ", root "\ahk.Script\DefaultIcon", "")
    RegWrite("Run Script", "REG_SZ", root "\ahk.Script\shell\open", "")
    RegWrite(openCmd, "REG_SZ", root "\ahk.Script\shell\open\command", "")
    RegWrite("Compile Script (.exe)", "REG_SZ", root "\ahk.Script\shell\compile", "")
    RegWrite(compileCmd, "REG_SZ", root "\ahk.Script\shell\compile\command", "")
    RegWrite("Edit Script", "REG_SZ", root "\ahk.Script\shell\edit", "")
    RegWrite(editCmd, "REG_SZ", root "\ahk.Script\shell\edit\command", "")

    ux := "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.ahk"
    try RegDeleteKey(ux "\UserChoice")
    try RegDeleteKey(ux "\UserChoiceLatest")
    UxNotifyShellAssoc()
    return true
}

UxUnregisterAssociation(scope) {
    root := UxClassesRoot(scope)
    try {
        progid := RegRead(root "\.ahk", "")
        if (progid = "ahk.Script") {
            try RegDeleteKey(root "\.ahk")
        } else {
            try RegDeleteKey(root "\.ahk\ShellNew")
        }
    } catch {
        try RegDeleteKey(root "\.ahk\ShellNew")
    }
    try RegDeleteKey(root "\ahk.Script")
    UxNotifyShellAssoc()
}

UxWriteUninstallEntry(scope, installDir, ahkExe, ver) {
    hive := UxScopeRootHive(scope)
    key := hive "\" UxUninstallSubKey()
    dashScript := UxJoinPath(installDir, "tools\bar.ahk")
    RegWrite(UxDisplayName(), "REG_SZ", key, "DisplayName")
    RegWrite(ver, "REG_SZ", key, "DisplayVersion")
    RegWrite(UxPublisher(), "REG_SZ", key, "Publisher")
    RegWrite(UxUrl(), "REG_SZ", key, "URLInfoAbout")
    RegWrite(UxNormalizeDir(installDir), "REG_SZ", key, "InstallLocation")
    RegWrite(ahkExe ",0", "REG_SZ", key, "DisplayIcon")
    RegWrite('"' ahkExe '" "' dashScript '" /Uninstall', "REG_SZ", key, "UninstallString")
    RegWrite('"' ahkExe '" "' dashScript '" /Uninstall /S', "REG_SZ", key, "QuietUninstallString")
    RegWrite(1, "REG_DWORD", key, "NoModify")
    RegWrite(1, "REG_DWORD", key, "NoRepair")
}

UxRemoveUninstallEntry(scope) {
    hive := UxScopeRootHive(scope)
    try RegDeleteKey(hive "\" UxUninstallSubKey())
}

UxShortcutsDir(scope) {
    base := (scope = "machine") ? A_ProgramsCommon : A_Programs
    return UxJoinPath(base, "ahk")
}

UxShortcutsScope() {
    userOk := FileExist(UxJoinPath(UxShortcutsDir("user"), "ahk Toolbar.lnk")) != ""
        || FileExist(UxJoinPath(UxShortcutsDir("user"), "ahk Dash.lnk")) != ""
    machOk := FileExist(UxJoinPath(UxShortcutsDir("machine"), "ahk Toolbar.lnk")) != ""
        || FileExist(UxJoinPath(UxShortcutsDir("machine"), "ahk Dash.lnk")) != ""
    if (userOk && machOk) {
        return "both"
    }
    if (userOk) {
        return "user"
    }
    if (machOk) {
        return "machine"
    }
    return ""
}

UxCreateShortcuts(scope, installDir, ahkExe) {
    dir := UxShortcutsDir(scope)
    DirCreate(dir)
    dashScript := UxJoinPath(installDir, "tools\bar.ahk")
    if (!FileExist(dashScript) && FileExist(A_ScriptFullPath)) {
        dashScript := A_ScriptFullPath
    }
    try FileDelete(UxJoinPath(dir, "ahk Dash.lnk"))
    dashLnk := UxJoinPath(dir, "ahk Toolbar.lnk")
    FileCreateShortcut(
        ahkExe,
        dashLnk,
        installDir,
        '"' dashScript '"',
        "Open ahk Toolbar",
        ahkExe
    )
    spyScript := UxJoinPath(installDir, "tools\spy.ahk")
    spyArgs := (FileExist(spyScript) || !UxIsRustAhkExe(ahkExe)) ? ('"' spyScript '"') : "--spy"
    FileCreateShortcut(
        ahkExe,
        UxJoinPath(dir, "Window Spy.lnk"),
        installDir,
        spyArgs,
        "Inspect windows, controls, and coordinates",
        ahkExe
    )
    FileCreateShortcut(
        ahkExe,
        UxJoinPath(dir, "Uninstall ahk.lnk"),
        installDir,
        '"' dashScript '" /Uninstall',
        "Uninstall ahk",
        ahkExe
    )
    if (!FileExist(dashLnk)) {
        throw OSError("Could not create Start Menu shortcut at " dashLnk)
    }
}

UxRemoveShortcuts(scope) {
    dir := UxShortcutsDir(scope)
    if (DirExist(dir)) {
        try DirDelete(dir, true)
    }
}

UxWriteFileUtf8(path, content) {
    parent := UxParentDir(path)
    if (parent != "" && !DirExist(parent)) {
        DirCreate(parent)
    }
    if (FileExist(path)) {
        FileDelete(path)
    }
    FileAppend(content, path, "UTF-8-RAW")
}

UxCanWriteDir(dir) {
    probe := UxNormalizeDir(dir)
    while (probe != "" && !DirExist(probe)) {
        next := UxParentDir(probe)
        if (next = "" || next = probe) {
            break
        }
        probe := next
    }
    if (probe = "" || !DirExist(probe)) {
        return false
    }
    testFile := UxJoinPath(probe, ".ahk-write-test-" A_TickCount ".tmp")
    try {
        if (FileExist(testFile)) {
            FileDelete(testFile)
        }
        FileAppend("", testFile, "UTF-8-RAW")
        FileDelete(testFile)
        return true
    } catch {
        return false
    }
}

UxReleaseAssetArch() {
    arch := StrLower(Trim(EnvGet("PROCESSOR_ARCHITEW6432")))
    if (arch = "") {
        arch := StrLower(Trim(EnvGet("PROCESSOR_ARCHITECTURE")))
    }
    if (InStr(arch, "arm64")) {
        return "aarch64-windows"
    }
    if (arch = "x86") {
        return "i686-windows-xp"
    }
    osVer := A_OSVersion
    if (SubStr(osVer, 1, 2) = "5." || SubStr(osVer, 1, 6) = "WIN_XP") {
        return "x86_64-windows-xp"
    }
    return "x86_64-windows"
}

UxFetchLatestReleaseTag(timeoutMs := 8000, repo := "") {
    targetRepo := (repo != "") ? repo : UxRepoSlug()
    try {
        req := ComObject("WinHttp.WinHttpRequest.5.1")
        req.Option[6] := false ; WinHttpRequestOption_EnableRedirects
        req.SetTimeouts(timeoutMs, timeoutMs, timeoutMs, timeoutMs)
        req.Open("HEAD", "https://github.com/" targetRepo "/releases/latest", false)
        req.SetRequestHeader("User-Agent", "ahk-setup")
        req.Send()
        loc := ""
        try loc := req.GetResponseHeader("Location")
        if (loc != "" && RegExMatch(loc, "/releases/tag/([^/?#]+)", &m)) {
            return m[1]
        }
    }
    try {
        req := ComObject("WinHttp.WinHttpRequest.5.1")
        req.SetTimeouts(timeoutMs, timeoutMs, timeoutMs, timeoutMs)
        req.Open("GET", "https://api.github.com/repos/" targetRepo "/releases/latest", false)
        req.SetRequestHeader("User-Agent", "ahk-setup")
        req.SetRequestHeader("Accept", "application/vnd.github+json")
        req.Send()
        if (req.Status = 200) {
            body := req.ResponseText
            if (RegExMatch(body, '"tag_name"\s*:\s*"([^"]+)"', &m)) {
                return m[1]
            }
        }
    }
    throw OSError("Could not resolve latest release from GitHub (" targetRepo ").")
}

UxAhkMcpRepoSlug() => "danalec/ahk-mcp"

UxAhkMcpDefaultDir() {
    localApp := EnvGet("LOCALAPPDATA")
    if (localApp = "") {
        localApp := UxJoinPath(A_AppData, "..\Local")
    }
    return UxJoinPath(localApp, "ahk-mcp")
}

UxFindAhkMcpBinary(dir) {
    clean := UxNormalizeDir(dir)
    if (clean = "" || !DirExist(clean)) {
        return ""
    }
    for _, rel in ["ahk-mcp-monitor.exe", "bin\ahk-mcp-monitor.exe", "ahk-mcp-ui.cmd", "ahk-mcp.exe", "bin\ahk-mcp.exe"] {
        cand := UxJoinPath(clean, rel)
        if (FileExist(cand)) {
            return cand
        }
    }
    return ""
}

UxReadAhkMcpTag(dir) {
    tagFile := UxJoinPath(dir, ".ahk-mcp-tag")
    if (!FileExist(tagFile)) {
        return ""
    }
    try {
        return Trim(FileRead(tagFile, "UTF-8"), " `t`r`n")
    } catch {
        return ""
    }
}

UxSha256FromSums(sumsText, fileName) {
    if (RegExMatch(sumsText, "im)^([0-9a-f]{64})\s+\*?\Q" fileName "\E\s*$", &m)) {
        return StrLower(m[1])
    }
    return ""
}

UxStopAhkMcpMonitor() {
    try ProcessClose("ahk-mcp-monitor.exe")
    Loop 20 {
        if (!ProcessExist("ahk-mcp-monitor.exe")) {
            break
        }
        Sleep(50)
    }
}

UxReadAhkMcpRegistryInfo() {
    roots := [
        "HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        "HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        "HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"
    ]
    bestVer := ""
    bestLoc := ""
    bestInst := false
    for _, root in roots {
        try {
            Loop Reg root, "K" {
                subKey := root "\" A_LoopRegName
                disp := ""
                try disp := Trim(RegRead(subKey, "DisplayName"), " `t`r`n")
                if (disp = "") {
                    continue
                }
                low := StrLower(disp)
                if !(low = "ahk-mcp" || SubStr(low, 1, 8) = "ahk-mcp ") {
                    continue
                }
                ver := ""
                try ver := Trim(RegRead(subKey, "DisplayVersion"), " `t`r`n")
                if (ver = "") {
                    continue
                }
                loc := ""
                try loc := UxNormalizeDir(RegRead(subKey, "InstallLocation"))
                uninst := ""
                try uninst := StrLower(RegRead(subKey, "UninstallString"))
                isInst := (InStr(uninst, "setup.exe") || InStr(uninst, "msiexec") || InStr(uninst, ".msi")) ? true : false
                cmp := (bestVer = "") ? 1 : UxCompareVersions(ver, bestVer)
                if (cmp > 0 || (cmp = 0 && ((loc != "" && bestLoc = "") || (isInst && !bestInst)))) {
                    bestVer := ver
                    bestLoc := loc
                    bestInst := isInst
                }
            }
        }
    }
    return { version: bestVer, installLocation: bestLoc, isInstaller: bestInst }
}

UxDiscoverAhkMcp(rootDir := "") {
    localApp := EnvGet("LOCALAPPDATA")
    regInfo := UxReadAhkMcpRegistryInfo()
    candidates := [UxAhkMcpDefaultDir()]
    if (localApp != "") {
        candidates.Push(UxJoinPath(localApp, "Programs\ahk-mcp"))
    }
    if (regInfo.installLocation != "") {
        candidates.Push(regInfo.installLocation)
    }
    candidates.Push(UxJoinPath(A_ProgramFiles, "ahk-mcp"))
    if (rootDir != "") {
        candidates.Push(UxJoinPath(rootDir, "ahk-mcp"))
    }
    for _, dir in candidates {
        exe := UxFindAhkMcpBinary(dir)
        if (exe != "") {
            normDir := UxNormalizeDir(dir)
            tag := UxReadAhkMcpTag(normDir)
            isInstaller := false
            if (tag = "" && regInfo.version != "") {
                locNorm := UxNormalizeDir(regInfo.installLocation)
                if (locNorm = "" || StrLower(locNorm) = StrLower(normDir) || InStr(StrLower(normDir), StrLower(A_ProgramFiles))) {
                    tag := regInfo.version
                    isInstaller := regInfo.isInstaller
                }
            }
            if (tag = "") {
                fver := ""
                try fver := Trim(FileGetVersion(exe), " `t`r`n")
                if (fver != "" && fver != "0.0.0.0" && RegExMatch(fver, "^\d+\.\d+")) {
                    tag := fver
                }
            }
            if (!isInstaller && InStr(StrLower(normDir), StrLower(A_ProgramFiles)) && UxReadAhkMcpTag(normDir) = "") {
                isInstaller := true
            }
            return { dir: normDir, exe: exe, tag: tag, isInstaller: isInstaller }
        }
    }
    return { dir: "", exe: "", tag: "", isInstaller: false }
}

UxInstallAhkMcpLatest(targetDir, statusCb := "", knownTag := "") {
    if (!A_Is64bitOS) {
        throw OSError("ahk-mcp prebuilt archive requires 64-bit Windows.")
    }
    if (statusCb && knownTag = "") {
        statusCb("Checking latest ahk-mcp release...")
    }
    tag := (knownTag != "") ? knownTag : UxFetchLatestReleaseTag(8000, UxAhkMcpRepoSlug())
    zipName := "ahk-mcp-" tag "-x86_64-windows.zip"
    baseUrl := "https://github.com/" UxAhkMcpRepoSlug() "/releases/download/" tag "/"

    stageDir := UxJoinPath(A_Temp, "ahk-mcp-dl-" A_TickCount)
    zipPath := UxJoinPath(stageDir, zipName)
    sumsPath := UxJoinPath(stageDir, "SHA256SUMS")
    extractDir := UxJoinPath(stageDir, "extract")
    DirCreate(stageDir)
    try {
        if (statusCb) {
            statusCb("Downloading " zipName "...")
        }
        Download(baseUrl zipName, zipPath)

        if (statusCb) {
            statusCb("Verifying ahk-mcp checksum...")
        }
        Download(baseUrl "SHA256SUMS", sumsPath)
        sumsText := FileRead(sumsPath, "UTF-8")
        if (!RegExMatch(sumsText, "im)^([0-9a-f]{64})\s+\*?\Q" zipName "\E\s*$", &m)) {
            throw OSError("Missing SHA256SUMS entry for " zipName ".")
        }
        expectedSha := StrLower(m[1])
        actualSha := UxSha256File(zipPath)
        if (actualSha != expectedSha) {
            throw OSError("SHA-256 mismatch for " zipName "`nExpected: " expectedSha "`nActual: " actualSha)
        }

        if (statusCb) {
            statusCb("Extracting " zipName "...")
        }
        UxExtractZip(zipPath, extractDir)
        UxStopAhkMcpMonitor()
        UxCopyTreeReplace(extractDir, targetDir)
        UxWriteFileUtf8(UxJoinPath(targetDir, ".ahk-mcp-tag"), tag "`n")

        exe := UxFindAhkMcpBinary(targetDir)
        if (exe = "") {
            throw OSError("Extracted archive did not contain ahk-mcp launcher in " targetDir ".")
        }
        return { dir: UxNormalizeDir(targetDir), exe: exe, tag: tag }
    } finally {
        if (DirExist(stageDir)) {
            try DirDelete(stageDir, true)
        }
    }
}

UxUpgradeAhkMcpInstaller(latestTag, statusCb := "") {
    if (!A_Is64bitOS) {
        throw OSError("ahk-mcp prebuilt installer requires 64-bit Windows.")
    }
    ver := UxStripVersionPrefixAndMeta(latestTag)
    baseUrl := "https://github.com/" UxAhkMcpRepoSlug() "/releases/download/" latestTag "/"
    stageDir := UxJoinPath(A_Temp, "ahk-mcp-up-" A_TickCount)
    sumsPath := UxJoinPath(stageDir, "SHA256SUMS")
    DirCreate(stageDir)
    try {
        if (statusCb) {
            statusCb("Fetching ahk-mcp " latestTag " checksums...")
        }
        Download(baseUrl "SHA256SUMS", sumsPath)
        sumsText := FileRead(sumsPath, "UTF-8")

        setupName := "ahk-mcp-" ver "-x86_64-setup.exe"
        msiName := "ahk-mcp-" ver "-x86_64.msi"
        assetName := ""
        expectedSha := ""
        isMsi := false

        shaSetup := UxSha256FromSums(sumsText, setupName)
        if (shaSetup != "") {
            assetName := setupName
            expectedSha := shaSetup
        } else {
            shaMsi := UxSha256FromSums(sumsText, msiName)
            if (shaMsi != "") {
                assetName := msiName
                expectedSha := shaMsi
                isMsi := true
            }
        }
        if (assetName = "") {
            return { ok: false, fallbackZip: true, cancelled: false, code: 0, tag: latestTag }
        }

        dlPath := UxJoinPath(stageDir, assetName)
        if (statusCb) {
            statusCb("Downloading " assetName "...")
        }
        Download(baseUrl assetName, dlPath)

        if (statusCb) {
            statusCb("Verifying " assetName "...")
        }
        actualSha := UxSha256File(dlPath)
        if (actualSha != expectedSha) {
            throw OSError("SHA-256 checksum mismatch for " assetName "`nExpected: " expectedSha "`nActual: " actualSha)
        }

        if (statusCb) {
            statusCb("Upgrading ahk-mcp to " latestTag "...")
        }
        UxStopAhkMcpMonitor()
        res := isMsi
            ? UxRunWaitElevated("msiexec.exe", '/i "' dlPath '" /passive /norestart', stageDir)
            : UxRunWaitElevated(dlPath, "/install /passive /norestart", stageDir)
        return { ok: res.ok, fallbackZip: false, cancelled: res.cancelled, code: res.code, tag: latestTag }
    } finally {
        if (DirExist(stageDir)) {
            try DirDelete(stageDir, true)
        }
    }
}

UxFetchTextIfOk(url, timeoutMs := 15000) {
    try {
        req := ComObject("WinHttp.WinHttpRequest.5.1")
        req.SetTimeouts(timeoutMs, timeoutMs, timeoutMs, timeoutMs)
        req.Open("GET", url, false)
        req.SetRequestHeader("User-Agent", "ahk-setup")
        req.Send()
        if (req.Status = 200) {
            return { ok: true, text: req.ResponseText }
        }
    }
    return { ok: false, text: "" }
}

UxSha256File(path) {
    buf := FileRead(path, "RAW")
    hAlg := 0
    hHash := 0
    if (DllCall("bcrypt\BCryptOpenAlgorithmProvider", "Ptr*", &hAlg, "Str", "SHA256", "Ptr", 0, "UInt", 0, "UInt") != 0) {
        throw OSError("BCryptOpenAlgorithmProvider failed.")
    }
    try {
        if (DllCall("bcrypt\BCryptCreateHash", "Ptr", hAlg, "Ptr*", &hHash, "Ptr", 0, "UInt", 0, "Ptr", 0, "UInt", 0, "UInt", 0, "UInt") != 0) {
            throw OSError("BCryptCreateHash failed.")
        }
        if (buf.Size > 0) {
            if (DllCall("bcrypt\BCryptHashData", "Ptr", hHash, "Ptr", buf.Ptr, "UInt", buf.Size, "UInt", 0, "UInt") != 0) {
                throw OSError("BCryptHashData failed.")
            }
        }
        digest := Buffer(32, 0)
        if (DllCall("bcrypt\BCryptFinishHash", "Ptr", hHash, "Ptr", digest.Ptr, "UInt", 32, "UInt", 0, "UInt") != 0) {
            throw OSError("BCryptFinishHash failed.")
        }
        hex := ""
        Loop 32 {
            hex .= Format("{:02x}", NumGet(digest, A_Index - 1, "UChar"))
        }
        return hex
    } finally {
        if (hHash) {
            DllCall("bcrypt\BCryptDestroyHash", "Ptr", hHash)
        }
        if (hAlg) {
            DllCall("bcrypt\BCryptCloseAlgorithmProvider", "Ptr", hAlg, "UInt", 0)
        }
    }
}

UxExtractZip(zipPath, dstDir) {
    DirCreate(dstDir)
    code := -1
    try {
        code := RunWait('tar.exe -xf "' zipPath '" -C "' dstDir '"', , "Hide")
    } catch {
        code := -1
    }
    if (code = 0) {
        return
    }
    psZip := StrReplace(zipPath, "'", "''")
    psDst := StrReplace(dstDir, "'", "''")
    psCmd := "powershell.exe -NoProfile -Command `"Expand-Archive -Force -LiteralPath '" psZip "' -DestinationPath '" psDst "'`""
    code := RunWait(psCmd, , "Hide")
    if (code != 0) {
        throw OSError("Failed to extract archive " zipPath " (exit " code ").")
    }
}

UxCopyFileReplace(src, dst) {
    if (StrLower(UxNormalizeDir(src)) = StrLower(UxNormalizeDir(dst))) {
        return
    }
    parent := UxParentDir(dst)
    if (parent != "" && !DirExist(parent)) {
        DirCreate(parent)
    }
    try {
        FileCopy(src, dst, true)
        return
    } catch {
        if (FileExist(dst)) {
            oldPath := dst ".old"
            try FileDelete(oldPath)
            FileMove(dst, oldPath, true)
            FileCopy(src, dst, true)
            ; MOVEFILE_DELAY_UNTIL_REBOOT = 0x4
            try DllCall("kernel32\MoveFileExW", "Str", oldPath, "Ptr", 0, "UInt", 4)
            return
        }
        throw
    }
}

UxCopyTreeReplace(srcDir, dstDir) {
    srcRoot := UxNormalizeDir(srcDir)
    dstRoot := UxNormalizeDir(dstDir)
    if (srcRoot = "" || dstRoot = "" || !DirExist(srcRoot)) {
        return
    }
    DirCreate(dstRoot)
    Loop Files UxJoinPath(srcRoot, "*"), "FR" {
        rel := SubStr(A_LoopFileFullPath, StrLen(srcRoot) + 2)
        if (rel != "") {
            UxCopyFileReplace(A_LoopFileFullPath, UxJoinPath(dstRoot, rel))
        }
    }
}

UxRelaunchAsAdmin(scriptArgs) {
    if (A_IsCompiled) {
        target := A_ScriptFullPath
        params := scriptArgs
    } else {
        target := A_AhkPath
        params := '"' A_ScriptFullPath '" ' scriptArgs
    }
    ret := DllCall(
        "shell32\ShellExecuteW",
        "Ptr", 0,
        "Str", "runas",
        "Str", target,
        "Str", params,
        "Str", A_ScriptDir,
        "Int", 1,
        "Ptr"
    )
    return ret > 32
}

UxRunWaitElevated(filePath, params := "", workDir := "") {
    cbSize := (A_PtrSize = 8) ? 112 : 60
    sei := Buffer(cbSize, 0)
    verb := A_IsAdmin ? "open" : "runas"
    file := filePath
    prm := params
    wd := workDir
    NumPut("UInt", cbSize, sei, 0)
    NumPut("UInt", 0x40, sei, 4) ; SEE_MASK_NOCLOSEPROCESS
    NumPut("Ptr", StrPtr(verb), sei, (A_PtrSize = 8) ? 16 : 12)
    NumPut("Ptr", StrPtr(file), sei, (A_PtrSize = 8) ? 24 : 16)
    if (prm != "") {
        NumPut("Ptr", StrPtr(prm), sei, (A_PtrSize = 8) ? 32 : 20)
    }
    if (wd != "") {
        NumPut("Ptr", StrPtr(wd), sei, (A_PtrSize = 8) ? 40 : 24)
    }
    NumPut("Int", 1, sei, (A_PtrSize = 8) ? 48 : 28)

    if (!DllCall("shell32\ShellExecuteExW", "Ptr", sei.Ptr, "Int")) {
        errCode := A_LastError
        return { ok: false, cancelled: (errCode = 1223), code: errCode }
    }
    hProc := NumGet(sei, (A_PtrSize = 8) ? 104 : 56, "Ptr")
    if (!hProc) {
        return { ok: true, cancelled: false, code: 0 }
    }
    while (DllCall("kernel32\WaitForSingleObject", "Ptr", hProc, "UInt", 50, "UInt") = 0x102) {
        Sleep(20)
    }
    exitCode := 1
    DllCall("kernel32\GetExitCodeProcess", "Ptr", hProc, "UInt*", &exitCode)
    DllCall("kernel32\CloseHandle", "Ptr", hProc)
    return {
        ok: (exitCode = 0 || exitCode = 3010),
        cancelled: (exitCode = 1602 || exitCode = 1223),
        code: exitCode
    }
}

UxRunCapture(cmdLine, workDir := "") {
    prevDir := A_WorkingDir
    changed := false
    try {
        if (workDir != "" && DirExist(workDir)) {
            SetWorkingDir(workDir)
            changed := true
        }
        sh := ComObject("WScript.Shell")
        ex := sh.Exec(cmdLine)
        try ex.StdIn.Close()
        out := ex.StdOut.ReadAll()
        err := ex.StdErr.ReadAll()
        while (ex.Status = 0) {
            Sleep(10)
        }
        combined := out
        if (err != "") {
            combined .= (combined != "" && SubStr(combined, -1) != "`n" ? "`n" : "") . err
        }
        return { code: ex.ExitCode, output: combined }
    } catch as err {
        return { code: -1, output: err.Message }
    } finally {
        if (changed) {
            try SetWorkingDir(prevDir)
        }
    }
}

UxReadEditor() {
    try {
        ed := UxNormalizeDir(RegRead(UxEditorRegKey(), "Editor"))
        if (ed != "" && (StrLower(ed) = "notepad.exe" || FileExist(ed))) {
            return ed
        }
    }
    candidates := [
        UxJoinPath(EnvGet("LOCALAPPDATA"), "Programs\Microsoft VS Code\Code.exe"),
        UxJoinPath(A_ProgramFiles, "Microsoft VS Code\Code.exe"),
        UxJoinPath(A_ProgramFiles, "Notepad++\notepad++.exe")
    ]
    for _, cand in candidates {
        if (cand != "" && FileExist(cand)) {
            return cand
        }
    }
    return "notepad.exe"
}

UxWriteEditor(editorPath) {
    clean := UxNormalizeDir(editorPath)
    if (clean = "") {
        try RegDelete(UxEditorRegKey(), "Editor")
        return ""
    }
    RegWrite(clean, "REG_SZ", UxEditorRegKey(), "Editor")
    return clean
}

UxEditorCommand(editorPath) {
    ed := UxNormalizeDir(editorPath)
    if (ed = "") {
        return 'notepad.exe "%1"'
    }
    if (InStr(ed, "\") || InStr(ed, " ")) {
        return '"' ed '" "%1"'
    }
    return ed ' "%1"'
}

UxStripVersionPrefixAndMeta(raw) {
    v := LTrim(Trim(raw), "vV")
    dash := InStr(v, "-")
    if (dash > 0) {
        v := SubStr(v, 1, dash - 1)
    }
    plus := InStr(v, "+")
    if (plus > 0) {
        v := SubStr(v, 1, plus - 1)
    }
    return v
}

UxCompareVersions(a, b) {
    va := StrSplit(UxStripVersionPrefixAndMeta(a), ".")
    vb := StrSplit(UxStripVersionPrefixAndMeta(b), ".")
    Loop 3 {
        i := A_Index
        na := (i <= va.Length && RegExMatch(va[i], "^\d+$")) ? Integer(va[i]) : 0
        nb := (i <= vb.Length && RegExMatch(vb[i], "^\d+$")) ? Integer(vb[i]) : 0
        if (na < nb) {
            return -1
        }
        if (na > nb) {
            return 1
        }
    }
    return 0
}

UxKorobeinikiNotes() {
    ; Korobeiniki (Tetris Theme A, A minor, ~154 BPM, 6.0s)
    return [
        [659, 325, 65], [494, 155, 40], [523, 155, 40], [587, 325, 65], [523, 155, 40], [494, 155, 40],
        [440, 325, 65], [440, 155, 40], [523, 155, 40], [659, 325, 65], [587, 155, 40], [523, 155, 40],
        [494, 515, 70], [523, 155, 40], [587, 325, 65], [659, 325, 65],
        [523, 325, 65], [440, 325, 65], [440, 540, 0]
    ]
}

UxStartMelody(notes, isMutedFn, onDone := "") {
    idx := 1
    Step() {
        if (isMutedFn && isMutedFn()) {
            if (onDone) {
                onDone(false)
            }
            return
        }
        if (idx > notes.Length) {
            if (onDone) {
                onDone(true)
            }
            return
        }
        note := notes[idx]
        idx += 1
        try {
            SoundBeep(note[1], note[2])
        }
        gap := (note.Length >= 3 && note[3] > 0) ? note[3] : 1
        if (idx <= notes.Length) {
            SetTimer(Step, -gap)
        } else if (onDone) {
            onDone(true)
        }
    }
    SetTimer(Step, -10)
}

UxPlayBeep(kind := "success", muted := false) {
    if (muted) {
        return false
    }
    try {
        if (kind = "test") {
            SoundBeep(523, 60)
            SoundBeep(659, 60)
            SoundBeep(784, 60)
            SoundBeep(1047, 110)
        } else if (kind = "korobeiniki" || kind = "tetris") {
            for _, n in UxKorobeinikiNotes() {
                SoundBeep(n[1], n[2])
                if (n[3] > 0) {
                    Sleep(n[3])
                }
            }
        } else if (kind = "open") {
            SoundBeep(587, 40)
            SoundBeep(880, 55)
        } else if (kind = "unmute") {
            SoundBeep(659, 40)
            SoundBeep(988, 55)
        } else if (kind = "action") {
            SoundBeep(660, 35)
            SoundBeep(880, 45)
        } else if (kind = "tool") {
            SoundBeep(523, 40)
        } else if (kind = "toggle_on") {
            SoundBeep(523, 45)
            SoundBeep(659, 60)
        } else if (kind = "toggle_off") {
            SoundBeep(659, 45)
            SoundBeep(523, 60)
        } else if (kind = "copy") {
            SoundBeep(880, 40)
            SoundBeep(1175, 60)
        } else if (kind = "check") {
            SoundBeep(587, 45)
            SoundBeep(740, 45)
            SoundBeep(880, 70)
        } else if (kind = "install" || kind = "success") {
            SoundBeep(523, 55)
            SoundBeep(659, 55)
            SoundBeep(784, 90)
        } else if (kind = "uninstall") {
            SoundBeep(659, 55)
            SoundBeep(523, 55)
            SoundBeep(392, 85)
        } else if (kind = "danger") {
            SoundBeep(440, 45)
            SoundBeep(349, 60)
        } else if (kind = "error") {
            SoundBeep(392, 75)
            SoundBeep(294, 110)
        } else {
            SoundBeep(740, 35)
        }
        return true
    } catch {
        return false
    }
}

UxMuteLabel(muted) {
    return muted ? "🔇" : "🔊"
}

; ============================================================================
; 2. UNIFIED CLI PARSER & HELP
; ============================================================================

ParseArgs() {
    opts := {
        help: false,
        status: false,
        smoke: false,
        silent: false,
        install: false,
        autoInstall: false,
        uninstall: false,
        autoUninstall: false,
        newScript: false,
        spy: false,
        check: false,
        compile: false,
        run: false,
        debug: false,
        debugAddr: "",
        mcpConfig: false,
        mcpClient: "claude",
        checkUpdate: false,
        openFolder: false,
        docs: false,
        addPath: true,
        associate: true,
        shortcuts: true,
        launchDash: true,
        noReg: false,
        mute: true,
        beep: false,
        beepKind: "test",
        setEditor: "",
        hasSetEditor: false,
        action: "",
        dir: "",
        tag: "",
        scope: "",
        dialect: "",
        theme: "dark",
        out: "",
        template: "",
        file: ""
    }
    for _, raw in A_Args {
        arg := Trim(raw)
        lower := StrLower(arg)
        if (lower = "/help" || lower = "--help" || lower = "-h" || lower = "/?") {
            opts.help := true
        } else if (lower = "/status" || lower = "--status") {
            opts.status := true
        } else if (lower = "/smoke" || lower = "--smoke") {
            opts.smoke := true
        } else if (lower = "/s" || lower = "--silent") {
            opts.silent := true
            opts.launchDash := false
        } else if (lower = "/install" || lower = "--install" || lower = "/update" || lower = "--update" || lower = "/upgrade" || lower = "--upgrade") {
            opts.install := true
        } else if (lower = "/autoinstall" || lower = "--auto-install") {
            opts.install := true
            opts.autoInstall := true
        } else if (lower = "/uninstall" || lower = "--uninstall") {
            opts.uninstall := true
        } else if (lower = "/autouninstall" || lower = "--auto-uninstall") {
            opts.uninstall := true
            opts.autoUninstall := true
        } else if (lower = "/allusers" || lower = "--all-users") {
            opts.scope := "machine"
        } else if (lower = "/user" || lower = "--user") {
            opts.scope := "user"
        } else if (lower = "/nopath") {
            opts.addPath := false
        } else if (lower = "/noassoc") {
            opts.associate := false
        } else if (lower = "/noshortcuts") {
            opts.shortcuts := false
        } else if (lower = "/nodash" || lower = "--no-dash") {
            opts.launchDash := false
        } else if (lower = "/newscript" || lower = "--new-script") {
            opts.newScript := true
        } else if (lower = "/spy" || lower = "--spy") {
            opts.spy := true
        } else if (lower = "/check" || lower = "--check") {
            opts.check := true
        } else if (SubStr(lower, 1, 7) = "/check=") {
            opts.check := true
            opts.file := UxNormalizeDir(SubStr(arg, 8))
        } else if (SubStr(lower, 1, 8) = "--check=") {
            opts.check := true
            opts.file := UxNormalizeDir(SubStr(arg, 9))
        } else if (lower = "/compile" || lower = "--compile") {
            opts.compile := true
        } else if (SubStr(lower, 1, 9) = "/compile=") {
            opts.compile := true
            opts.file := UxNormalizeDir(SubStr(arg, 10))
        } else if (SubStr(lower, 1, 10) = "--compile=") {
            opts.compile := true
            opts.file := UxNormalizeDir(SubStr(arg, 11))
        } else if (lower = "/run" || lower = "--run") {
            opts.run := true
        } else if (SubStr(lower, 1, 5) = "/run=") {
            opts.run := true
            opts.file := UxNormalizeDir(SubStr(arg, 6))
        } else if (SubStr(lower, 1, 6) = "--run=") {
            opts.run := true
            opts.file := UxNormalizeDir(SubStr(arg, 7))
        } else if (lower = "/debug" || lower = "--debug") {
            opts.debug := true
        } else if (SubStr(lower, 1, 7) = "/debug=") {
            opts.debug := true
            opts.debugAddr := Trim(SubStr(arg, 8))
        } else if (SubStr(lower, 1, 8) = "--debug=") {
            opts.debug := true
            opts.debugAddr := Trim(SubStr(arg, 9))
        } else if (lower = "/mcpconfig" || lower = "--mcp-config") {
            opts.mcpConfig := true
        } else if (SubStr(lower, 1, 11) = "/mcpconfig=") {
            opts.mcpConfig := true
            val := StrLower(Trim(SubStr(arg, 12)))
            if (val != "") {
                opts.mcpClient := val
            }
        } else if (SubStr(lower, 1, 13) = "--mcp-config=") {
            opts.mcpConfig := true
            val := StrLower(Trim(SubStr(arg, 14)))
            if (val != "") {
                opts.mcpClient := val
            }
        } else if (lower = "/checkupdate" || lower = "--check-update") {
            opts.checkUpdate := true
        } else if (lower = "/openfolder" || lower = "--open-folder") {
            opts.openFolder := true
        } else if (lower = "/docs" || lower = "--docs") {
            opts.docs := true
        } else if (lower = "/noreg" || lower = "--no-reg") {
            opts.noReg := true
            opts.addPath := false
            opts.associate := false
            opts.shortcuts := false
        } else if (lower = "/mute" || lower = "--mute" || lower = "/nosound" || lower = "--no-sound") {
            opts.mute := true
        } else if (lower = "/sound" || lower = "--sound" || lower = "/unmute" || lower = "--unmute") {
            opts.mute := false
        } else if (lower = "/beep" || lower = "--beep" || lower = "/testsound" || lower = "--test-sound" || lower = "/test-sound") {
            opts.beep := true
        } else if (SubStr(lower, 1, 6) = "/beep=") {
            opts.beep := true
            opts.beepKind := StrLower(Trim(SubStr(arg, 7)))
        } else if (SubStr(lower, 1, 7) = "--beep=") {
            opts.beep := true
            opts.beepKind := StrLower(Trim(SubStr(arg, 8)))
        } else if (SubStr(lower, 1, 8) = "/editor=") {
            opts.hasSetEditor := true
            opts.setEditor := UxNormalizeDir(SubStr(arg, 9))
        } else if (SubStr(lower, 1, 9) = "--editor=") {
            opts.hasSetEditor := true
            opts.setEditor := UxNormalizeDir(SubStr(arg, 10))
        } else if (SubStr(lower, 1, 8) = "/action=") {
            opts.action := StrLower(Trim(SubStr(arg, 9)))
        } else if (SubStr(lower, 1, 9) = "--action=") {
            opts.action := StrLower(Trim(SubStr(arg, 10)))
        } else if (SubStr(lower, 1, 5) = "/dir=") {
            opts.dir := UxNormalizeDir(SubStr(arg, 6))
        } else if (SubStr(lower, 1, 6) = "--dir=") {
            opts.dir := UxNormalizeDir(SubStr(arg, 7))
        } else if (SubStr(lower, 1, 5) = "/tag=") {
            opts.tag := Trim(SubStr(arg, 6))
        } else if (SubStr(lower, 1, 6) = "--tag=") {
            opts.tag := Trim(SubStr(arg, 7))
        } else if (SubStr(lower, 1, 7) = "/scope=") {
            opts.scope := StrLower(Trim(SubStr(arg, 8)))
        } else if (SubStr(lower, 1, 8) = "--scope=") {
            opts.scope := StrLower(Trim(SubStr(arg, 9)))
        } else if (SubStr(lower, 1, 9) = "/dialect=") {
            opts.dialect := StrLower(Trim(SubStr(arg, 10)))
        } else if (SubStr(lower, 1, 10) = "--dialect=") {
            opts.dialect := StrLower(Trim(SubStr(arg, 11)))
        } else if (SubStr(lower, 1, 7) = "/theme=") {
            opts.theme := StrLower(Trim(SubStr(arg, 8)))
        } else if (SubStr(lower, 1, 8) = "--theme=") {
            opts.theme := StrLower(Trim(SubStr(arg, 9)))
        } else if (SubStr(lower, 1, 5) = "/out=") {
            opts.out := UxNormalizeDir(SubStr(arg, 6))
        } else if (SubStr(lower, 1, 6) = "--out=") {
            opts.out := UxNormalizeDir(SubStr(arg, 7))
        } else if (SubStr(lower, 1, 10) = "/template=") {
            opts.template := Trim(SubStr(arg, 11))
        } else if (SubStr(lower, 1, 11) = "--template=") {
            opts.template := Trim(SubStr(arg, 12))
        } else if (SubStr(lower, 1, 6) = "/file=") {
            opts.file := UxNormalizeDir(SubStr(arg, 7))
        } else if (SubStr(lower, 1, 7) = "--file=") {
            opts.file := UxNormalizeDir(SubStr(arg, 8))
        }
    }
    return opts
}

DashHelpText() {
    return (
        "ahk Toolbar — Floating Rack, Installer & CLI`n`n"
        "Usage:`n"
        "  ahk --dash [flags]`n"
        "  ahk.exe tools\bar.ahk [flags]`n`n"
        "Modes:`n"
        "  /Help, --help           Show this help`n"
        "  /Status                 Show install folder, scope, PATH, association & editor`n"
        "  /Install | /Upgrade     Install or upgrade ahk from GitHub Releases`n"
        "  /Uninstall              Detect and uninstall ahk cleanly`n"
        "  /NewScript              Open New Script dialog (or create with /Out=... /S)`n"
        "  /Spy                    Launch Window Spy (tools\spy.ahk; uses /Theme=<name>)`n"
        "  /Check[=<file>]         Syntax-check a script (uses /Dialect=...)`n"
        "  /Compile[=<file>]       Compile a script to .exe (uses /Out=..., /Dialect=...)`n"
        "  /Run[=<file>]           Run a script (uses /Dialect=..., /Debug[=addr])`n"
        "  /McpConfig[=<client>]   Print/copy MCP config (claude|cursor|antigravity|vscode|codex|json|toml|all)`n"
        "  /CheckUpdate            Check GitHub Releases for a newer version`n"
        "  /Editor=<path>          Set default script editor (empty resets to auto/notepad)`n"
        "  /OpenFolder             Open install folder in Explorer`n"
        "  /Docs                   Open online documentation`n"
        "  /Beep[=<kind>]          Play a SoundBeep chime (test | korobeiniki)`n"
        "  /Action=<name>          path-add|path-remove|assoc-add|assoc-remove|shortcuts-add|shortcuts-remove`n`n"
        "Install & System Modifiers:`n"
        "  /User | /AllUsers       Install/uninstall scope (or /Scope=user|machine)`n"
        "  /Dir=<path>             Override target/install folder`n"
        "  /Tag=<tag>              Release tag to install (default: latest)`n"
        "  /NoPath /NoAssoc        Skip adding PATH or .ahk file association`n"
        "  /NoShortcuts /NoDash    Skip Start Menu shortcuts or launching Dash after install`n"
        "  /NoReg                  Skip all registry/PATH/shortcut changes`n`n"
        "General Modifiers:`n"
        "  /S, --silent            Print output to stdout and exit without dialogs`n"
        "  /Sound, --sound         Enable SoundBeep UI audio cues (muted by default)`n"
        "  /Mute, --mute           Keep SoundBeep UI audio cues muted (default)`n"
        "  /Smoke                  Smoke-test GUI construction and exit 0`n"
        "  /Theme=<name>           Set theme (obsidian|amber|nord|oled|crt|synthwave|silver|dracula|gruvbox|mocha|solarized|tr808|barbie|eva)`n"
        "  /Template=<name>        minimal | hotkeys | gui | v2.1 | v1`n"
        "  /Dialect=<d>            v2 | v1 | v2.1 | h2 | h1 | ks`n"
        "  /Out=<path>             Output path for /NewScript or /Compile`n"
        "  /Debug[=addr]           Attach DBGp debugger when running a script`n`n"
        "Examples:`n"
        "  ahk --dash /Status /S`n"
        "  ahk --dash /Install /Dir=`"%LOCALAPPDATA%\Programs\ahk`" /S`n"
        "  ahk --dash /Uninstall /S`n"
        "  ahk --dash /NewScript /Template=gui /Out=MyApp.ahk /S`n"
        "  ahk --dash /Check=MyApp.ahk /Dialect=v2.1 /S`n"
        "  ahk --dash /Beep=korobeiniki /S`n"
    )
}

DashEmit(title, text, silent, icon := 64) {
    if (silent) {
        out := text
        if (SubStr(out, -1) != "`n") {
            out .= "`n"
        }
        FileAppend(out, "*")
    } else {
        MsgBox(text, title, icon)
    }
}

; ============================================================================
; 3. INSTALLER & UNINSTALLER ENGINE (GITHUB RELEASE + SHA-256 + DISCOVERY)
; ============================================================================

BuildInstallRelaunchFlags(opts, autoInstall := false) {
    flags := autoInstall ? "/AutoInstall" : "/Install"
    if (opts.silent) {
        flags .= " /S"
    }
    scope := (opts.scope != "") ? opts.scope : "user"
    flags .= (scope = "machine") ? " /AllUsers" : " /User"
    if (opts.dir != "") {
        flags .= ' /Dir="' UxNormalizeDir(opts.dir) '"'
    }
    if (opts.tag != "") {
        flags .= " /Tag=" opts.tag
    }
    if (!opts.addPath) {
        flags .= " /NoPath"
    }
    if (!opts.associate) {
        flags .= " /NoAssoc"
    }
    if (!opts.shortcuts) {
        flags .= " /NoShortcuts"
    }
    if (!opts.launchDash) {
        flags .= " /NoDash"
    }
    if (opts.noReg) {
        flags .= " /NoReg"
    }
    flags .= opts.mute ? " /Mute" : " /Sound"
    return Trim(flags)
}

UxFindSpyScript(rootDir) {
    for _, cand in [UxJoinPath(A_ScriptDir, "spy.ahk"), UxJoinPath(rootDir, "tools\spy.ahk")] {
        if (cand != "" && FileExist(cand)) {
            return cand
        }
    }
    return ""
}

InstallUxFiles(installDir, payloadRoot, tag, statusCb := "") {
    toolsDir := UxJoinPath(installDir, "tools")
    DirCreate(toolsDir)
    repo := UxRepoSlug()

    dstBar := UxJoinPath(toolsDir, "bar.ahk")
    barDone := false
    for _, rel in ["tools\bar.ahk", "ux\dash.ahk"] {
        fromArchive := UxJoinPath(payloadRoot, rel)
        if (FileExist(fromArchive)) {
            UxCopyFileReplace(fromArchive, dstBar)
            barDone := true
            break
        }
    }
    if (!barDone) {
        if (statusCb) {
            statusCb("Downloading tools\bar.ahk...")
        }
        res := UxFetchTextIfOk("https://raw.githubusercontent.com/" repo "/" tag "/tools/bar.ahk")
        if (!res.ok) {
            res := UxFetchTextIfOk("https://raw.githubusercontent.com/" repo "/master/tools/bar.ahk")
        }
        if (!res.ok) {
            res := UxFetchTextIfOk("https://raw.githubusercontent.com/" repo "/" tag "/ux/dash.ahk")
        }
        if (res.ok) {
            UxWriteFileUtf8(dstBar, res.text)
            barDone := true
        } else if (FileExist(A_ScriptFullPath)) {
            UxCopyFileReplace(A_ScriptFullPath, dstBar)
        }
    }

    dstSpy := UxJoinPath(toolsDir, "spy.ahk")
    fromSpyArchive := UxJoinPath(payloadRoot, "tools\spy.ahk")
    if (FileExist(fromSpyArchive)) {
        UxCopyFileReplace(fromSpyArchive, dstSpy)
        return
    }
    if (statusCb) {
        statusCb("Downloading tools\spy.ahk...")
    }
    resSpy := UxFetchTextIfOk("https://raw.githubusercontent.com/" repo "/" tag "/tools/spy.ahk")
    if (!resSpy.ok) {
        resSpy := UxFetchTextIfOk("https://raw.githubusercontent.com/" repo "/master/tools/spy.ahk")
    }
    if (resSpy.ok) {
        UxWriteFileUtf8(dstSpy, resSpy.text)
        return
    }
    localSpy := UxJoinPath(A_ScriptDir, "spy.ahk")
    if (FileExist(localSpy)) {
        UxCopyFileReplace(localSpy, dstSpy)
    }
}

ResolveTargetInstallDir(opts) {
    scope := (opts.scope != "") ? opts.scope : "user"
    if (opts.dir != "") {
        return UxNormalizeDir(opts.dir)
    }
    existing := UxReadInstallDir(scope)
    return (existing != "") ? existing : UxDefaultInstallDir(scope)
}

PerformInstall(opts, statusCb := "", progressCb := "") {
    scope := (opts.scope != "") ? opts.scope : "user"
    dir := ResolveTargetInstallDir(opts)
    if (dir = "") {
        throw ValueError("Installation directory cannot be empty.")
    }
    if (!A_IsAdmin && ((!opts.noReg && scope = "machine") || !UxCanWriteDir(dir))) {
        if (opts.silent) {
            throw OSError("Administrator privileges are required to install to " dir ".")
        }
        elevOpts := {
            silent: opts.silent,
            scope: scope,
            dir: dir,
            tag: opts.tag,
            addPath: opts.addPath,
            associate: opts.associate,
            shortcuts: opts.shortcuts,
            launchDash: opts.launchDash,
            noReg: opts.noReg,
            mute: opts.mute
        }
        if (!UxRelaunchAsAdmin(BuildInstallRelaunchFlags(elevOpts, true))) {
            throw OSError("Administrator elevation was cancelled or failed.")
        }
        ExitApp(0)
    }

    if (progressCb) {
        progressCb(8)
    }
    if (statusCb) {
        statusCb("Checking latest GitHub release...")
    }
    tag := (opts.tag != "") ? opts.tag : UxFetchLatestReleaseTag()
    ver := LTrim(tag, "vV")
    arch := UxReleaseAssetArch()
    baseName := "ahk-" tag "-" arch
    zipName := baseName ".zip"
    baseUrl := "https://github.com/" UxRepoSlug() "/releases/download/" tag "/"

    stageDir := UxJoinPath(A_Temp, "ahk-setup-" A_TickCount)
    extractDir := UxJoinPath(stageDir, "extract")
    zipPath := UxJoinPath(stageDir, zipName)
    shaPath := UxJoinPath(stageDir, zipName ".sha256")
    DirCreate(stageDir)

    ahkExe := UxJoinPath(dir, "ahk.exe")
    try {
        if (progressCb) {
            progressCb(22)
        }
        if (statusCb) {
            statusCb("Downloading " zipName "...")
        }
        Download(baseUrl zipName, zipPath)

        if (progressCb) {
            progressCb(55)
        }
        if (statusCb) {
            statusCb("Verifying SHA-256 checksum...")
        }
        Download(baseUrl zipName ".sha256", shaPath)
        shaText := FileRead(shaPath, "UTF-8")
        if (!RegExMatch(shaText, "i)([0-9a-f]{64})", &m)) {
            throw OSError("Could not parse SHA-256 digest from " zipName ".sha256.")
        }
        expectedSha := StrLower(m[1])
        actualSha := UxSha256File(zipPath)
        if (actualSha != expectedSha) {
            throw OSError("SHA-256 checksum mismatch for " zipName "`nExpected: " expectedSha "`nActual: " actualSha)
        }

        if (progressCb) {
            progressCb(68)
        }
        if (statusCb) {
            statusCb("Extracting " zipName "...")
        }
        UxExtractZip(zipPath, extractDir)

        payloadRoot := DirExist(UxJoinPath(extractDir, baseName)) ? UxJoinPath(extractDir, baseName) : extractDir
        srcAhk := UxJoinPath(payloadRoot, "ahk.exe")
        if (!FileExist(srcAhk)) {
            throw OSError("Downloaded archive did not contain ahk.exe.")
        }

        if (progressCb) {
            progressCb(80)
        }
        if (statusCb) {
            statusCb("Installing ahk.exe to " dir "...")
        }
        DirCreate(dir)
        UxCopyFileReplace(srcAhk, ahkExe)

        for _, doc in ["README.md", "LICENSE"] {
            srcDoc := UxJoinPath(payloadRoot, doc)
            if (FileExist(srcDoc)) {
                UxCopyFileReplace(srcDoc, UxJoinPath(dir, doc))
            }
        }

        if (progressCb) {
            progressCb(88)
        }
        if (statusCb) {
            statusCb("Installing ahk Toolbar...")
        }
        InstallUxFiles(dir, payloadRoot, tag, statusCb)
    } finally {
        try DirDelete(stageDir, true)
    }

    if (!opts.noReg) {
        if (progressCb) {
            progressCb(94)
        }
        if (statusCb) {
            statusCb("Writing uninstall metadata...")
        }
        UxWriteUninstallEntry(scope, dir, ahkExe, ver)

        if (opts.addPath) {
            if (statusCb) {
                statusCb("Adding install folder to PATH...")
            }
            UxPathAdd(scope, dir)
        }
        if (opts.associate) {
            if (statusCb) {
                statusCb("Registering .ahk file association and context menus...")
            }
            UxRegisterAssociation(scope, ahkExe)
        }
        if (opts.shortcuts) {
            if (statusCb) {
                statusCb("Creating Start Menu shortcuts...")
            }
            UxCreateShortcuts(scope, dir, ahkExe)
        }
    }

    if (progressCb) {
        progressCb(100)
    }
    if (statusCb) {
        statusCb("Installation complete.")
    }
    return { ahkExe: ahkExe, dir: dir, scope: scope, version: ver, tag: tag, arch: arch }
}

ExtractExeFromAssocCmd(cmd) {
    cmd := Trim(cmd)
    if (cmd = "") {
        return ""
    }
    if (SubStr(cmd, 1, 1) = '"') {
        endQ := InStr(cmd, '"', , 2)
        if (endQ > 2) {
            return SubStr(cmd, 2, endQ - 2)
        }
    }
    if (RegExMatch(cmd, "i)^(.+?\.exe)(?=\s|$)", &m)) {
        return Trim(m[1], '"')
    }
    return ""
}

GuessScopeForDir(dir) {
    norm := StrLower(UxNormalizeDir(dir))
    for _, scope in ["user", "machine"] {
        if (StrLower(UxReadInstallDir(scope)) = norm) {
            return scope
        }
    }
    for _, root in [A_ProgramFiles, EnvGet("ProgramFiles(x86)")] {
        cleanRoot := StrLower(UxNormalizeDir(root))
        if (cleanRoot != "" && InStr(norm, cleanRoot "\") = 1) {
            return "machine"
        }
    }
    if (!UxCanWriteDir(dir)) {
        return "machine"
    }
    return "user"
}

TryAddUninstallCandidate(list, seen, rawDir, source, allowDevDir := false, forceIncludeMissing := false) {
    dir := UxNormalizeDir(rawDir)
    if (dir = "") {
        return
    }
    key := StrLower(dir)
    if (seen.Has(key)) {
        return
    }
    if (!allowDevDir && UxIsDevBuildDir(dir)) {
        return
    }

    exe := UxJoinPath(dir, "ahk.exe")
    ver := UxVersionOfExe(exe)
    hasBinary := (ver != "")
    if (!hasBinary && !forceIncludeMissing) {
        return
    }

    seen[key] := true
    list.Push({
        dir: dir,
        exe: exe,
        scope: GuessScopeForDir(dir),
        version: hasBinary ? ver : "",
        source: source,
        hasBinary: hasBinary,
        staleOnly: false
    })
}

DiscoverInstallations(opts) {
    list := []
    seen := Map()

    if (opts.dir != "") {
        TryAddUninstallCandidate(list, seen, opts.dir, "Command-line /Dir", true, true)
        return list
    }

    if (opts.smoke) {
        return [{
            dir: UxDefaultInstallDir("user"),
            exe: UxJoinPath(UxDefaultInstallDir("user"), "ahk.exe"),
            scope: "user",
            version: "smoke",
            source: "Smoke test",
            hasBinary: true,
            staleOnly: false
        }]
    }

    TryAddUninstallCandidate(list, seen, UxParentDir(A_ScriptDir), "Current folder")

    for _, scope in ["user", "machine"] {
        regDir := UxReadInstallDir(scope)
        if (regDir != "") {
            TryAddUninstallCandidate(list, seen, regDir, "Registry (" scope ")")
        }
    }

    for _, scope in ["user", "machine"] {
        cmd := ""
        try cmd := RegRead(UxClassesRoot(scope) "\ahk.Script\shell\open\command", "")
        exe := ExtractExeFromAssocCmd(cmd)
        if (exe != "") {
            TryAddUninstallCandidate(list, seen, UxParentDir(exe), "Association (" scope ")")
        }
    }

    for _, entry in UxSplitPathEnv(UxReadPathEnv("user")) {
        TryAddUninstallCandidate(list, seen, entry, "User PATH")
    }
    for _, entry in UxSplitPathEnv(UxReadPathEnv("machine")) {
        TryAddUninstallCandidate(list, seen, entry, "Machine PATH")
    }
    for _, entry in UxSplitPathEnv(EnvGet("PATH")) {
        TryAddUninstallCandidate(list, seen, entry, "Process PATH")
    }

    TryAddUninstallCandidate(list, seen, UxDefaultInstallDir("user"), "Default user folder")
    TryAddUninstallCandidate(list, seen, UxDefaultInstallDir("machine"), "Program Files")
    pf86 := EnvGet("ProgramFiles(x86)")
    if (pf86 != "") {
        TryAddUninstallCandidate(list, seen, UxJoinPath(pf86, "ahk"), "Program Files (x86)")
    }

    return list
}

FindStaleRegistryScopes() {
    stale := []
    for _, scope in ["user", "machine"] {
        loc := UxReadInstallDir(scope)
        if (loc != "" && !UxIsAhkBinary(UxJoinPath(loc, "ahk.exe"))) {
            stale.Push({ scope: scope, dir: loc, staleOnly: true })
        }
    }
    return stale
}

CleanSystemIntegration(scope, dir) {
    UxUnregisterAssociation(scope)
    UxPathRemove(scope, dir)
    otherScope := (scope = "machine") ? "user" : "machine"
    try UxPathRemove(otherScope, dir)
    UxRemoveShortcuts(scope)
    UxRemoveUninstallEntry(scope)
}

PerformUninstall(info, opts) {
    dir := UxNormalizeDir(info.dir)
    if (dir = "") {
        throw ValueError("Install directory not resolved.")
    }
    if (!info.staleOnly) {
        if (!UxIsSafeUninstallDir(dir)) {
            throw ValueError("Refusing to uninstall protected directory: " dir)
        }
        exe := UxJoinPath(dir, "ahk.exe")
        if (!info.hasBinary || !UxIsAhkBinary(exe)) {
            throw OSError("No valid ahk.exe binary found in: " dir)
        }
    }

    if (!A_IsAdmin && ((!opts.noReg && info.scope = "machine") || (!info.staleOnly && !UxCanWriteDir(dir)))) {
        if (opts.silent) {
            throw OSError("Administrator privileges are required to uninstall " dir ".")
        }
        flags := '/Uninstall /AutoUninstall /Dir="' dir '"' (opts.noReg ? " /NoReg" : "") (opts.mute ? " /Mute" : " /Sound")
        if (!UxRelaunchAsAdmin(flags)) {
            throw OSError("Elevation cancelled or failed.")
        }
        ExitApp(0)
    }

    if (!opts.noReg) {
        CleanSystemIntegration(info.scope, dir)
    }

    if (info.staleOnly) {
        return
    }

    for _, sub in ["tools", "ux"] {
        subDir := UxJoinPath(dir, sub)
        if (DirExist(subDir)) {
            try DirDelete(subDir, true)
        }
    }
    for _, doc in ["README.md", "LICENSE"] {
        p := UxJoinPath(dir, doc)
        if (FileExist(p)) {
            try FileDelete(p)
        }
    }

    SetWorkingDir(A_Temp)
    Run('cmd.exe /s /c "ping 127.0.0.1 -n 3 >nul & rmdir /s /q "' dir '""', A_Temp, "Hide")
}

FormatUninstallCandidateLabel(item) {
    verText := (item.version != "") ? ("v" item.version) : "unknown"
    return item.dir "  [" item.scope " · " verText "]"
}

ShowInstallGui(opts, ownerGui := "", onInstalled := "") {
    static activeInstall := ""
    if (activeInstall != "") {
        try {
            activeInstall.Show()
            return
        } catch {
            activeInstall := ""
        }
    }

    scope := (opts.scope != "") ? opts.scope : "user"
    opts.scope := scope
    opts.dir := ResolveTargetInstallDir(opts)

    displayVer := "latest"
    if (opts.tag != "") {
        displayVer := opts.tag
    } else if (!opts.smoke) {
        try displayVer := UxFetchLatestReleaseTag(3000)
    }
    archLabel := UxFormatArchLabel(UxReleaseAssetArch())

    g := ""
    if (ownerGui != "") {
        try g := Gui("+MinimizeBox +Owner" ownerGui.Hwnd, "Install / Upgrade ahk — " displayVer)
    }
    if (g = "") {
        g := Gui("+MinimizeBox", "ahk Toolbar — Install " displayVer)
    }
    th := UxActiveTheme(opts)
    activeInstall := g
    UxApplyDarkWindow(g, th)
    g.MarginX := 0
    g.MarginY := 0

    ; Header
    g.Add("Text", "x0 y0 w560 h78 Background" th.panel, "")
    UxAddBrandIcon(g, 20, 19, 40, th.panel)
    g.SetFont("s16 Bold c" th.text, "Segoe UI")
    g.Add("Text", "x72 y12 w54 h28 Background" th.panel, "ahk")
    g.SetFont("s9 w600 c" th.oled, "Segoe UI")
    g.Add("Text", "x132 y18 w250 h20 Background" th.panel, displayVer "  ·  GitHub Release")
    g.SetFont("s9 Norm c" th.sub, "Segoe UI")
    g.Add("Text", "x396 y18 w144 h18 Right Background" th.panel, archLabel)
    g.Add("Text", "x72 y44 w468 h20 Background" th.panel, "AutoHotkey in Rust  ·  v2, v1, v2.1, KeySharp && AHK_H")
    g.Add("Text", "x0 y78 w560 h1 Background" th.border, "")

    ; Card 1: Scope & Destination
    UxAddCard(g, 20, 94, 520, 158, th.card, th.border)
    g.SetFont("s8 Bold c" th.dim, "Segoe UI")
    g.Add("Text", "x36 y106 w488 h16 Background" th.card, "INSTALL SCOPE && DESTINATION")
    g.SetFont("s9 Norm c" th.text, "Segoe UI")
    rUser := g.Add("Radio", "x36 y128 w488 h22 Background" th.card " Checked" (scope = "user" ? "1" : "0"), "Current user (recommended — no administrator required)")
    rMachine := g.Add("Radio", "x36 y153 w488 h22 Background" th.card " Checked" (scope = "machine" ? "1" : "0"), "All users (Program Files — requires administrator)")
    g.SetFont("s8 Bold c" th.dim, "Segoe UI")
    g.Add("Text", "x36 y184 w488 h16 Background" th.card, "DESTINATION FOLDER")
    g.SetFont("s9 Norm c" th.text, "Segoe UI")
    edDir := UxAddDarkEdit(g, 36, 204, 386, 32, opts.dir, "vInstallDir", th)
    g.SetFont("s9 w600 c" th.text, "Segoe UI")
    btnBrowse := g.Add("Button", "x430 y204 w94 h32 Background" th.btn " c" th.text, "Browse...")

    ; Card 2: System Integration
    UxAddCard(g, 20, 264, 520, 138, th.card, th.border)
    g.SetFont("s8 Bold c" th.dim, "Segoe UI")
    g.Add("Text", "x36 y276 w488 h16 Background" th.card, "SYSTEM INTEGRATION")
    g.SetFont("s9 Norm c" th.text, "Segoe UI")
    chkPath := g.Add("CheckBox", "x36 y297 w488 h22 Background" th.card " Checked" (opts.addPath ? "1" : "0"), "Add install folder to PATH")
    chkAssoc := g.Add("CheckBox", "x36 y322 w488 h22 Background" th.card " Checked" (opts.associate ? "1" : "0"), "Associate .ahk files && Explorer menu (Run, Compile, Edit)")
    chkShortcuts := g.Add("CheckBox", "x36 y347 w488 h22 Background" th.card " Checked" (opts.shortcuts ? "1" : "0"), "Create Start Menu shortcuts (ahk Toolbar, Window Spy, Uninstall)")
    chkDash := g.Add("CheckBox", "x36 y372 w488 h22 Background" th.card " Checked" ((ownerGui = "" && opts.launchDash) ? "1" : "0"), "Launch ahk Toolbar after installation finishes")

    ; Footer
    g.Add("Text", "x0 y416 w560 h1 Background" th.border, "")
    g.Add("Text", "x0 y417 w560 h107 Background" th.panel, "")
    prg := g.Add("Progress", "x20 y430 w520 h6 Range0-100 Background" th.btn " c" th.green, 0)
    g.SetFont("s9 Norm c" th.sub, "Segoe UI")
    txtStatus := g.Add("Text", "x20 y444 w520 h18 Background" th.panel, "")

    alreadyInstalled := UxIsInstalled(scope)
    btnText := alreadyInstalled ? "Upgrade / Repair" : "Install"

    g.SetFont("s9 w600 c" th.text, "Segoe UI")
    btnCancel := g.Add("Button", "x20 y474 w92 h34 Background" th.btn " c" th.text, ownerGui != "" ? "Close" : "Cancel")
    g.SetFont("s11 Norm c" th.text, "Segoe UI Emoji")
    btnMute := g.Add("Button", "x120 y474 w40 h34 Background" th.btn " c" th.text, UxMuteLabel(opts.mute))
    g.SetFont("s10 Bold cFFFFFF", "Segoe UI")
    btnInstall := g.Add("Button", "x396 y474 w144 h34 Background238636 cFFFFFF Default", btnText)

    CloseInstall(*) {
        activeInstall := ""
        try g.Destroy()
        if (ownerGui = "") {
            ExitApp(0)
        }
    }

    RefreshButtons(*) {
        curScope := rMachine.Value ? "machine" : "user"
        installed := UxIsInstalled(curScope)
        btnInstall.Text := installed ? "Upgrade / Repair" : "Install"
        if (curScope = "machine" && !A_IsAdmin) {
            txtStatus.Text := "Ready — requires administrator elevation (UAC) for All users."
        } else {
            txtStatus.Text := "Ready to download && verify from GitHub Releases."
        }
    }
    RefreshButtons()

    SetUiEnabled(enabled) {
        rUser.Enabled := enabled
        rMachine.Enabled := enabled
        edDir.Enabled := enabled
        btnBrowse.Enabled := enabled
        chkPath.Enabled := enabled
        chkAssoc.Enabled := enabled
        chkShortcuts.Enabled := enabled
        chkDash.Enabled := enabled
        btnInstall.Enabled := enabled
        btnCancel.Enabled := enabled
    }

    OnScopeChange(*) {
        UxPlayBeep("click", opts.mute)
        curScope := rMachine.Value ? "machine" : "user"
        existing := UxReadInstallDir(curScope)
        edDir.Value := (existing != "") ? existing : UxDefaultInstallDir(curScope)
        RefreshButtons()
    }
    rUser.OnEvent("Click", OnScopeChange)
    rMachine.OnEvent("Click", OnScopeChange)

    OnToggleMute(*) {
        opts.mute := !opts.mute
        btnMute.Text := UxMuteLabel(opts.mute)
        if (opts.mute) {
            txtStatus.Text := "Sound muted."
        } else {
            UxPlayBeep("unmute", false)
            txtStatus.Text := "Sound enabled."
        }
    }
    btnMute.OnEvent("Click", OnToggleMute)

    OnBrowse(*) {
        UxPlayBeep("tool", opts.mute)
        chosen := DirSelect("*" edDir.Value, 3, "Select ahk install directory")
        if (chosen != "") {
            edDir.Value := UxNormalizeDir(chosen)
        }
    }
    btnBrowse.OnEvent("Click", OnBrowse)

    OnInstallClick(*) {
        UxPlayBeep("action", opts.mute)
        opts.scope := rMachine.Value ? "machine" : "user"
        opts.dir := UxNormalizeDir(edDir.Value)
        opts.addPath := chkPath.Value != 0
        opts.associate := chkAssoc.Value != 0
        opts.shortcuts := chkShortcuts.Value != 0
        opts.launchDash := chkDash.Value != 0

        SetUiEnabled(false)
        prg.Value := 2
        SetStatus := (msg) => (txtStatus.Text := msg)
        SetProg := (pct) => (prg.Value := pct)
        try {
            res := PerformInstall(opts, SetStatus, SetProg)
            UxPlayBeep("install", opts.mute)
            quietOk := opts.HasOwnProp("quietSuccess") && opts.quietSuccess
            if (!quietOk) {
                summary := "ahk v" res.version " (" UxFormatArchLabel(res.arch) ") was installed cleanly.`n`nFolder: " res.dir "`nScope:  " res.scope
                MsgBox(summary, "ahk Toolbar", 64)
            }
            if (onInstalled) {
                onInstalled(res)
            }
            if (ownerGui = "" && opts.launchDash) {
                dashPath := UxJoinPath(res.dir, "tools\bar.ahk")
                Run('"' res.ahkExe '" "' dashPath '"')
            }
            CloseInstall()
        } catch as err {
            prg.Value := 0
            SetUiEnabled(true)
            RefreshButtons()
            txtStatus.Text := "Error: " err.Message
            UxPlayBeep("error", opts.mute)
            MsgBox("Installation failed:`n" err.Message, "ahk Toolbar", 16)
        }
    }
    btnInstall.OnEvent("Click", OnInstallClick)

    btnCancel.OnEvent("Click", CloseInstall)
    g.OnEvent("Close", CloseInstall)
    g.OnEvent("Escape", CloseInstall)

    if (opts.smoke) {
        activeInstall := ""
        try g.Destroy()
        ExitApp(0)
    }
    g.Show("w560 h524 Center")
    if (opts.autoInstall) {
        SetTimer(OnInstallClick, -50)
    }
}

ShowUninstallGui(installs, opts, ownerGui := "") {
    static activeUninst := ""
    if (activeUninst != "") {
        try {
            activeUninst.Show()
            return
        } catch {
            activeUninst := ""
        }
    }

    selected := installs[1]

    g := ""
    if (ownerGui != "") {
        try g := Gui("+MinimizeBox +Owner" ownerGui.Hwnd, "Uninstall ahk")
    }
    if (g = "") {
        g := Gui("+MinimizeBox", "Uninstall ahk")
    }
    th := UxActiveTheme(opts)
    activeUninst := g
    UxApplyDarkWindow(g, th)
    g.MarginX := 0
    g.MarginY := 0

    g.Add("Text", "x0 y0 w540 h78 Background" th.panel, "")
    UxAddBrandIcon(g, 20, 19, 38, th.panel)
    g.SetFont("s15 Bold c" th.red, "Segoe UI")
    txtHeader := g.Add("Text", "x70 y14 w450 h26 Background" th.panel, "")
    g.SetFont("s9 Norm c" th.sub, "Segoe UI")
    txtSub := g.Add("Text", "x70 y43 w450 h20 Background" th.panel, "")
    g.Add("Text", "x0 y78 w540 h1 Background" th.border, "")

    yBody := 94
    ddlInstalls := ""
    if (installs.Length > 1) {
        UxAddCard(g, 20, yBody, 500, 74, th.card, th.border)
        g.SetFont("s8 Bold c" th.dim, "Segoe UI")
        g.Add("Text", "x36 y" (yBody + 10) " w468 h16 Background" th.card, "DETECTED INSTALLATIONS (" installs.Length ")")
        choices := []
        for _, item in installs {
            choices.Push(FormatUninstallCandidateLabel(item))
        }
        g.SetFont("s9 Norm c" th.text, "Segoe UI")
        ddlInstalls := g.Add("DropDownList", "x36 y" (yBody + 32) " w468 Choose1 Background" th.bg " c" th.text, choices)
        UxDarkComboTheme(ddlInstalls, th)
        yBody += 88
    }

    UxAddCard(g, 20, yBody, 500, 108, th.card, th.border)
    g.SetFont("s8 Bold c" th.dim, "Segoe UI")
    g.Add("Text", "x36 y" (yBody + 12) " w468 h16 Background" th.card, "WHAT WILL BE REMOVED")
    g.SetFont("s9 Norm c" th.text, "Segoe UI")
    txtDetails := g.Add("Text", "x36 y" (yBody + 34) " w468 h62 Background" th.card, "")

    yFootLine := yBody + 122
    g.Add("Text", "x0 y" yFootLine " w540 h1 Background" th.border, "")
    g.Add("Text", "x0 y" (yFootLine + 1) " w540 h67 Background" th.panel, "")
    g.SetFont("s9 w600 c" th.text, "Segoe UI")
    btnCancel := g.Add("Button", "x20 y" (yFootLine + 17) " w96 h34 Background" th.btn " c" th.text, ownerGui != "" ? "Close" : "Cancel")
    g.SetFont("s11 Norm c" th.text, "Segoe UI Emoji")
    btnMute := g.Add("Button", "x124 y" (yFootLine + 17) " w40 h34 Background" th.btn " c" th.text, UxMuteLabel(opts.mute))
    g.SetFont("s10 Bold cFFFFFF", "Segoe UI")
    btnRemove := g.Add("Button", "x380 y" (yFootLine + 17) " w140 h34 BackgroundDA3633 cFFFFFF Default", "Uninstall")

    CloseUninstall(*) {
        activeUninst := ""
        try g.Destroy()
        if (ownerGui = "") {
            ExitApp(0)
        }
    }

    RefreshSelection(*) {
        if (ddlInstalls != "") {
            idx := ddlInstalls.Value
            if (idx >= 1 && idx <= installs.Length) {
                selected := installs[idx]
            }
        }
        verText := (selected.version != "") ? ("v" selected.version) : "unknown"
        txtHeader.Text := "Uninstall ahk " verText " (" selected.scope " scope)"
        txtSub.Text := "Detected via " selected.source ": " selected.exe
        txtDetails.Text := (
            "· Verified binary: " selected.exe "`n"
            "· Folder && UX script: " selected.dir "`n"
            "· PATH entry, Start Menu shortcuts && Registry entries"
        )
    }
    RefreshSelection()

    if (ddlInstalls != "") {
        ddlInstalls.OnEvent("Change", RefreshSelection)
    }

    OnToggleMute(*) {
        opts.mute := !opts.mute
        btnMute.Text := UxMuteLabel(opts.mute)
        if (!opts.mute) {
            UxPlayBeep("unmute", false)
        }
    }
    btnMute.OnEvent("Click", OnToggleMute)

    OnRemove(*) {
        btnRemove.Enabled := false
        btnCancel.Enabled := false
        try {
            PerformUninstall(selected, opts)
            UxPlayBeep("uninstall", opts.mute)
            MsgBox("ahk was uninstalled cleanly from:`n" selected.dir, "Uninstall ahk", 64)
            ExitApp(0)
        } catch as err {
            btnRemove.Enabled := true
            btnCancel.Enabled := true
            UxPlayBeep("error", opts.mute)
            MsgBox("Uninstall failed:`n" err.Message, "Uninstall ahk", 16)
        }
    }

    btnRemove.OnEvent("Click", OnRemove)
    btnCancel.OnEvent("Click", CloseUninstall)
    g.OnEvent("Close", CloseUninstall)
    g.OnEvent("Escape", CloseUninstall)

    if (opts.smoke) {
        activeUninst := ""
        try g.Destroy()
        ExitApp(0)
    }
    g.Show("w540 h" (yFootLine + 68) " Center")
    if (opts.autoUninstall) {
        SetTimer(OnRemove, -50)
    }
}

HandleNoInstallationsFound(opts) {
    if (opts.silent) {
        FileAppend("Uninstall error: No installed ahk.exe binary found.`n", "*")
        ExitApp(1)
    }

    stale := FindStaleRegistryScopes()
    if (stale.Length > 0) {
        desc := ""
        for _, s in stale {
            desc .= "`n· " s.scope ": " s.dir
        }
        ans := MsgBox(
            "No ahk.exe binary was found on disk, but orphaned registry entries exist:" desc "`n`n"
            "Clean up orphaned registry entries, PATH, and shortcuts?",
            "Uninstall ahk",
            4 + 32
        )
        if (ans = "Yes") {
            for _, s in stale {
                if (!A_IsAdmin && s.scope = "machine") {
                    if (!UxRelaunchAsAdmin('/Uninstall /Dir="' s.dir '"')) {
                        MsgBox("Administrator elevation was cancelled.", "Uninstall ahk", 48)
                        ExitApp(1)
                    }
                    ExitApp(0)
                }
                CleanSystemIntegration(s.scope, s.dir)
            }
            MsgBox("Orphaned ahk registry entries, PATH, and shortcuts were cleaned up.", "Uninstall ahk", 64)
        }
        return
    }

    MsgBox(
        "No installed ahk.exe binary was found on this system.`n`n"
        "Searched: script folder, Registry, .ahk file association, PATH, and standard install folders.",
        "Uninstall ahk",
        48
    )
}

RunUninstallMode(opts, ownerGui := "") {
    installs := DiscoverInstallations(opts)

    if (installs.Length = 0) {
        HandleNoInstallationsFound(opts)
        if (ownerGui = "") {
            ExitApp(0)
        }
        return
    }

    if (opts.dir != "" && !installs[1].hasBinary) {
        msg := "No valid ahk.exe binary found in: " opts.dir
        if (opts.silent) {
            FileAppend("Uninstall error: " msg "`n", "*")
        } else {
            stale := FindStaleRegistryScopes()
            matchedStale := false
            for _, s in stale {
                if (StrLower(UxNormalizeDir(s.dir)) = StrLower(UxNormalizeDir(opts.dir))) {
                    matchedStale := s
                    break
                }
            }
            if (matchedStale && A_IsAdmin) {
                CleanSystemIntegration(matchedStale.scope, matchedStale.dir)
                MsgBox("Cleaned orphaned registry entries for missing folder:`n" matchedStale.dir, "Uninstall ahk", 64)
                if (ownerGui = "") {
                    ExitApp(0)
                }
                return
            }
            MsgBox(msg, "Uninstall ahk", 48)
        }
        if (ownerGui = "") {
            ExitApp(1)
        }
        return
    }

    if (opts.silent) {
        try {
            PerformUninstall(installs[1], opts)
            ExitApp(0)
        } catch as err {
            FileAppend("Uninstall error: " err.Message "`n", "*")
            ExitApp(1)
        }
    }

    ShowUninstallGui(installs, opts, ownerGui)
}

; ============================================================================
; 4. NEW SCRIPT DIALOG & CLI TOOLS
; ============================================================================

DashResolveTemplateName(raw) {
    low := StrLower(Trim(raw))
    if (low = "" || low = "minimal" || low = "minimal v2" || low = "v2") {
        return "Minimal v2"
    }
    if (low = "hotkeys" || low = "hotstring" || low = "hotstrings" || low = "hotkeys & hotstrings v2") {
        return "Hotkeys & Hotstrings v2"
    }
    if (low = "gui" || low = "gui window" || low = "gui window v2") {
        return "GUI Window v2"
    }
    if (low = "v2.1" || low = "v2_1" || low = "alpha" || low = "v2.1 alpha") {
        return "v2.1 Alpha"
    }
    if (low = "v1" || low = "legacy" || low = "legacy v1") {
        return "Legacy v1"
    }
    return "Minimal v2"
}

DashNewScriptTemplate(kind) {
    if (kind = "Hotkeys & Hotstrings v2") {
        return (
            "#Requires AutoHotkey v2.0`n"
            "#SingleInstance Force`n`n"
            "; Press Ctrl+Alt+H for a greeting`n"
            "^!h::MsgBox(`"Hello from ahk!`")`n`n"
            "; Expand 'btw' automatically`n"
            "::btw::by the way`n"
        )
    }
    if (kind = "GUI Window v2") {
        return (
            "#Requires AutoHotkey v2.0`n"
            "#SingleInstance Force`n`n"
            "myGui := Gui(, `"My App`")`n"
            "myGui.BackColor := `"0D1117`"`n"
            "myGui.SetFont(`"s10 cE6EDF3`", `"Segoe UI`")`n"
            "myGui.Add(`"Text`", `"w280`", `"Hello from AutoHotkey v2 in Rust!`")`n"
            "myGui.Add(`"Button`", `"Default w100 h32 Background238636 cFFFFFF`", `"OK`").OnEvent(`"Click`", (*) => ExitApp())`n"
            "myGui.OnEvent(`"Close`", (*) => ExitApp())`n"
            "myGui.Show()`n"
        )
    }
    if (kind = "v2.1 Alpha") {
        return (
            "#Requires AutoHotkey v2.1-alpha.40`n"
            "#SingleInstance Force`n`n"
            "class Point {`n"
            "    x := 0, y := 0`n"
            "    __New(x, y) => (this.x := x, this.y := y)`n"
            "}`n`n"
            "pt := Point(10, 20)`n"
            "MsgBox(`"Point: `" pt.x `", `" pt.y)`n"
        )
    }
    if (kind = "Legacy v1") {
        return (
            "#Requires AutoHotkey v1.1.37.02`n"
            "#NoEnv`n"
            "#SingleInstance Force`n`n"
            "MsgBox, Hello from legacy v1!`n"
            "Return`n"
        )
    }
    return (
        "#Requires AutoHotkey v2.0`n"
        "#SingleInstance Force`n`n"
        "MsgBox(`"Hello from ahk!`")`n"
    )
}

DashTemplateDescription(kind) {
    if (kind = "Hotkeys & Hotstrings v2") {
        return "Starter template with global hotkey (^!h) and text expansion (::btw::)."
    }
    if (kind = "GUI Window v2") {
        return "Dark-themed AutoHotkey v2 desktop window with Segoe UI typography."
    }
    if (kind = "v2.1 Alpha") {
        return "Modern AutoHotkey v2.1 alpha class syntax showcase (#Requires v2.1-alpha.40)."
    }
    if (kind = "Legacy v1") {
        return "Classic AutoHotkey v1.1 command syntax (#NoEnv / MsgBox / Return)."
    }
    return "Minimal AutoHotkey v2 script with #SingleInstance Force."
}

ShowNewScriptDialog(ownerGui := "", onCreated := "", smoke := false, prefill := "") {
    static activeDlg := ""
    if (activeDlg != "") {
        try {
            activeDlg.Show()
            return
        } catch {
            activeDlg := ""
        }
    }

    dlg := ""
    if (ownerGui != "") {
        try dlg := Gui("+MinimizeBox +Owner" ownerGui.Hwnd, "New AutoHotkey Script")
    }
    if (dlg = "") {
        dlg := Gui("+MinimizeBox", "New AutoHotkey Script")
    }
    th := UxActiveTheme(prefill)
    activeDlg := dlg
    UxApplyDarkWindow(dlg, th)
    dlg.MarginX := 0
    dlg.MarginY := 0

    initFolder := A_MyDocuments
    initName := "MyScript.ahk"
    if (prefill != "" && (prefill.out != "" || prefill.file != "")) {
        p := (prefill.out != "") ? prefill.out : prefill.file
        SplitPath(p, &fn, &fd)
        if (fd != "") {
            initFolder := fd
        }
        if (fn != "") {
            initName := fn
        }
    }

    tplList := ["Minimal v2", "Hotkeys & Hotstrings v2", "GUI Window v2", "v2.1 Alpha", "Legacy v1"]
    chooseIdx := 1
    if (prefill != "" && prefill.template != "") {
        targetTpl := DashResolveTemplateName(prefill.template)
        for idx, item in tplList {
            if (item = targetTpl) {
                chooseIdx := idx
                break
            }
        }
    }

    dlg.Add("Text", "x0 y0 w500 h78 Background" th.panel, "")
    UxAddBrandIcon(dlg, 24, 20, 38, th.panel)
    dlg.SetFont("s15 Bold c" th.text, "Segoe UI")
    dlg.Add("Text", "x74 y15 w402 h26 Background" th.panel, "New AutoHotkey Script")
    dlg.SetFont("s9 Norm c" th.sub, "Segoe UI")
    dlg.Add("Text", "x74 y44 w402 h20 Background" th.panel, "Choose a template and create a UTF-8 script ready for ahk.")
    dlg.Add("Text", "x0 y78 w500 h1 Background" th.border, "")

    UxAddCard(dlg, 24, 94, 452, 244, th.card, th.border)
    dlg.SetFont("s8 Bold c" th.dim, "Segoe UI")
    dlg.Add("Text", "x40 y108 w420 h16 Background" th.card, "FILE NAME")
    dlg.SetFont("s10 Norm c" th.text, "Segoe UI")
    edName := UxAddDarkEdit(dlg, 40, 128, 420, 32, initName, "", th)

    dlg.SetFont("s8 Bold c" th.dim, "Segoe UI")
    dlg.Add("Text", "x40 y172 w420 h16 Background" th.card, "LOCATION")
    dlg.SetFont("s10 Norm c" th.text, "Segoe UI")
    edFolder := UxAddDarkEdit(dlg, 40, 192, 318, 32, initFolder, "", th)
    dlg.SetFont("s9 w600 c" th.text, "Segoe UI")
    btnBrowse := dlg.Add("Button", "x366 y192 w94 h32 Background" th.btn " c" th.text, "Browse...")

    dlg.SetFont("s8 Bold c" th.dim, "Segoe UI")
    dlg.Add("Text", "x40 y236 w420 h16 Background" th.card, "TEMPLATE")
    dlg.SetFont("s10 Norm c" th.text, "Segoe UI")
    ddlTpl := dlg.Add("DropDownList", "x40 y256 w420 Choose" chooseIdx " Background" th.bg " c" th.text, tplList)
    UxDarkComboTheme(ddlTpl, th)
    dlg.SetFont("s8 Norm c" th.sub, "Segoe UI")
    txtTplDesc := dlg.Add("Text", "x40 y292 w420 h34 Background" th.card, DashTemplateDescription(tplList[chooseIdx]))
    ddlTpl.OnEvent("Change", (*) => (txtTplDesc.Text := DashTemplateDescription(ddlTpl.Text)))

    dlg.Add("Text", "x0 y354 w500 h1 Background" th.border, "")
    dlg.Add("Text", "x0 y355 w500 h65 Background" th.panel, "")
    dlg.SetFont("s9 w600 c" th.text, "Segoe UI")
    btnCancel := dlg.Add("Button", "x24 y371 w96 h34 Background" th.btn " c" th.text, "Cancel")
    btnCreateOnly := dlg.Add("Button", "x150 y371 w170 h34 Background" th.btn " c" th.text, "Create && Show Folder")
    dlg.SetFont("s10 Bold cFFFFFF", "Segoe UI")
    btnCreateEdit := dlg.Add("Button", "x330 y371 w146 h34 Background238636 cFFFFFF Default", "Create && Edit")

    IsMuted() {
        return (prefill != "" && prefill.HasOwnProp("mute")) ? prefill.mute : true
    }

    OnBrowse(*) {
        UxPlayBeep("tool", IsMuted())
        chosen := DirSelect("*" edFolder.Value, 3, "Select script folder")
        if (chosen != "") {
            edFolder.Value := UxNormalizeDir(chosen)
        }
    }
    btnBrowse.OnEvent("Click", OnBrowse)

    CloseDialog(*) {
        activeDlg := ""
        try dlg.Destroy()
        if (ownerGui = "") {
            ExitApp(0)
        }
    }

    CreateFile() {
        name := Trim(edName.Value)
        folder := UxNormalizeDir(edFolder.Value)
        if (name = "" || folder = "") {
            MsgBox("File name and folder are required.", "New Script", 48)
            return ""
        }
        if (SubStr(StrLower(name), -4) != ".ahk") {
            name .= ".ahk"
        }
        full := UxJoinPath(folder, name)
        if (FileExist(full)) {
            ans := MsgBox("Overwrite existing file?`n" full, "New Script", 4 + 32)
            if (ans != "Yes") {
                return ""
            }
        }
        UxWriteFileUtf8(full, DashNewScriptTemplate(ddlTpl.Text))
        return full
    }

    OnCreateEdit(*) {
        path := CreateFile()
        if (path = "") {
            return
        }
        UxPlayBeep("install", IsMuted())
        if (onCreated) {
            onCreated(path)
        }
        editor := UxReadEditor()
        try {
            Run('"' editor '" "' path '"')
        } catch {
            try {
                Run('edit "' path '"')
            } catch {
                Run('notepad.exe "' path '"')
            }
        }
        CloseDialog()
    }

    OnCreateFolder(*) {
        path := CreateFile()
        if (path = "") {
            return
        }
        UxPlayBeep("install", IsMuted())
        if (onCreated) {
            onCreated(path)
        }
        Run('explorer.exe /select,"' path '"')
        CloseDialog()
    }

    btnCreateEdit.OnEvent("Click", OnCreateEdit)
    btnCreateOnly.OnEvent("Click", OnCreateFolder)
    btnCancel.OnEvent("Click", CloseDialog)
    dlg.OnEvent("Close", CloseDialog)
    dlg.OnEvent("Escape", CloseDialog)

    if (smoke) {
        activeDlg := ""
        try dlg.Destroy()
        ExitApp(0)
    }
    dlg.Show("w500 h420 Center")
}

UxDiscoverRustAhk(overrideDir := "") {
    seen := Map()
    TryCandidate(path) {
        if (path = "") {
            return ""
        }
        norm := StrLower(UxNormalizeDir(path))
        if (seen.Has(norm)) {
            return ""
        }
        seen[norm] := true
        return UxIsAhkBinary(path) ? path : ""
    }

    if (overrideDir != "") {
        hit := TryCandidate(UxJoinPath(overrideDir, "ahk.exe"))
        if (hit != "") {
            return hit
        }
    }
    for _, sc in ["user", "machine"] {
        regDir := UxReadInstallDir(sc)
        if (regDir != "") {
            hit := TryCandidate(UxJoinPath(regDir, "ahk.exe"))
            if (hit != "") {
                return hit
            }
        }
    }
    for _, sc in ["user", "machine"] {
        hit := TryCandidate(UxJoinPath(UxDefaultInstallDir(sc), "ahk.exe"))
        if (hit != "") {
            return hit
        }
    }
    for _, pathEnv in [UxReadPathEnv("user"), UxReadPathEnv("machine"), EnvGet("PATH")] {
        for _, entry in UxSplitPathEnv(pathEnv) {
            hit := TryCandidate(UxJoinPath(entry, "ahk.exe"))
            if (hit != "") {
                return hit
            }
        }
    }
    if (UxIsRustAhkExe(A_AhkPath)) {
        hit := TryCandidate(A_AhkPath)
        if (hit != "") {
            return hit
        }
    }
    hit := TryCandidate(UxJoinPath(A_ScriptDir, "ahk.exe"))
    if (hit != "") {
        return hit
    }
    parentDir := UxParentDir(A_ScriptDir)
    if (parentDir != "") {
        for _, rel in ["ahk.exe", "target\release\ahk.exe", "target\debug\ahk.exe"] {
            hit := TryCandidate(UxJoinPath(parentDir, rel))
            if (hit != "") {
                return hit
            }
        }
    }
    return ""
}

DashInstallRoot(overrideDir := "") {
    if (overrideDir != "") {
        return UxNormalizeDir(overrideDir)
    }
    found := UxDiscoverRustAhk()
    if (found != "") {
        return UxParentDir(found)
    }
    return UxDefaultInstallDir("user")
}

DashAhkExe(rootDir := "") {
    if (rootDir != "") {
        candidate := UxJoinPath(rootDir, "ahk.exe")
        if (UxIsAhkBinary(candidate)) {
            return candidate
        }
    }
    return UxDiscoverRustAhk(rootDir)
}

DashActiveScope(rootDir) {
    norm := StrLower(UxNormalizeDir(rootDir))
    for _, scope in ["user", "machine"] {
        if (StrLower(UxReadInstallDir(scope)) = norm) {
            return scope
        }
    }
    return (A_IsAdmin && InStr(norm, StrLower(A_ProgramFiles)) = 1) ? "machine" : "user"
}

DashIsRootInstalled(rootDir) {
    if (UxIsDevBuildDir(rootDir)) {
        return false
    }
    norm := StrLower(UxNormalizeDir(rootDir))
    for _, scope in ["user", "machine"] {
        if (StrLower(UxReadInstallDir(scope)) = norm && UxIsAhkBinary(UxJoinPath(rootDir, "ahk.exe"))) {
            return true
        }
    }
    return false
}

ExecuteDashAction(action, scope, rootDir) {
    if (scope = "machine" && !A_IsAdmin) {
        flags := '/Action=' action ' /Scope=' scope ' /Dir="' UxNormalizeDir(rootDir) '"'
        if (!UxRelaunchAsAdmin(flags)) {
            throw OSError("Administrator elevation was cancelled or failed.")
        }
        return "elevated"
    }
    ahkExe := DashAhkExe(rootDir)
    if (action = "path-add") {
        if (!UxIsRustAhkExe(ahkExe)) {
            throw OSError("Rust ahk.exe is not installed yet. Download & install ahk first.")
        }
        pathDir := UxParentDir(ahkExe)
        UxPathAdd(scope, pathDir)
        return "Added " pathDir " to " scope " PATH."
    }
    if (action = "path-remove") {
        removed := UxPathRemove(scope, rootDir)
        return removed ? ("Removed " rootDir " from " scope " PATH.") : (rootDir " was not present in " scope " PATH.")
    }
    if (action = "assoc-add") {
        if (!UxIsRustAhkExe(ahkExe)) {
            throw OSError("Rust ahk.exe is not installed yet. Download & install ahk first.")
        }
        UxRegisterAssociation(scope, ahkExe)
        return ".ahk file association registered (" scope ")."
    }
    if (action = "assoc-remove") {
        UxUnregisterAssociation(scope)
        return ".ahk file association removed (" scope ")."
    }
    if (action = "shortcuts-add") {
        if (!UxIsRustAhkExe(ahkExe)) {
            throw OSError("Rust ahk.exe is not installed yet. Download & install ahk first.")
        }
        UxCreateShortcuts(scope, rootDir, ahkExe)
        return "Start Menu shortcuts created/repaired (" scope ")."
    }
    if (action = "shortcuts-remove") {
        UxRemoveShortcuts(scope)
        return "Start Menu shortcuts removed (" scope ")."
    }
    throw ValueError("Unknown Dash action: " action)
}

DashBuildStatusReport(rootDir, scope, ahkExe) {
    ver := UxVersionOfExe(ahkExe)
    if (ver = "") {
        ver := UxVersion()
    }
    assocScope := UxAssociatedScope()
    assocText := (assocScope != "") ? assocScope : "not registered"
    ps := UxPathStatus(rootDir)
    if (ps.user && ps.machine) {
        pathText := "user + machine"
    } else if (ps.user) {
        pathText := "user"
    } else if (ps.machine) {
        pathText := "machine"
    } else {
        pathText := "not in PATH"
    }
    scScope := UxShortcutsScope()
    scText := (scScope != "") ? scScope : "not created"
    editor := UxReadEditor()
    return (
        "ahk version:    " ver "`n"
        "Executable:     " (ahkExe != "" ? ahkExe : "(not installed)") "`n"
        "Install folder: " rootDir "`n"
        "Active scope:   " scope "`n"
        ".ahk assoc:     " assocText "`n"
        "PATH status:    " pathText "`n"
        "Start Menu:     " scText "`n"
        "Default editor: " editor
    )
}

DashRunNewScriptSilent(opts) {
    target := (opts.out != "") ? opts.out : opts.file
    if (target = "") {
        target := UxJoinPath(A_WorkingDir, "MyScript.ahk")
    }
    if (SubStr(StrLower(target), -4) != ".ahk") {
        target .= ".ahk"
    }
    tpl := DashResolveTemplateName(opts.template)
    UxWriteFileUtf8(target, DashNewScriptTemplate(tpl))
    DashEmit("ahk New Script", "Created (" tpl "): " target, true)
    return 0
}

DashDialectFlag(dialect) {
    return (dialect != "") ? (" --dialect=" dialect) : ""
}

DashRunCheck(ahkExe, file, dialect, silent) {
    if (!UxIsRustAhkExe(ahkExe)) {
        DashEmit("ahk Check", "ahk.exe is required for --check (not found yet).", silent, 48)
        return 1
    }
    res := UxRunCapture('"' ahkExe '"' DashDialectFlag(dialect) ' --check "' file '"')
    if (res.code = 0) {
        DashEmit("ahk Check", "Syntax check OK: " file, silent, 64)
        return 0
    }
    DashEmit("ahk Check", "Check failed (exit " res.code "):`n" res.output, silent, 48)
    return 1
}

DashRunCompile(ahkExe, file, out, dialect, silent) {
    if (!UxIsRustAhkExe(ahkExe)) {
        DashEmit("ahk Compile", "ahk.exe is required for --compile (not found yet).", silent, 48)
        return 1
    }
    if (out = "") {
        SplitPath(file, , &fdir, , &fstem)
        out := UxJoinPath(fdir, fstem ".exe")
    }
    res := UxRunCapture('"' ahkExe '"' DashDialectFlag(dialect) ' --compile -o "' out '" "' file '"')
    if (res.code = 0 && FileExist(out)) {
        DashEmit("ahk Compile", "Compiled standalone executable:`n" out, silent, 64)
        return 0
    }
    DashEmit("ahk Compile", "Compilation failed:`n" res.output, silent, 16)
    return 1
}

DashRunScript(ahkExe, file, dialect, debug, debugAddr, silent) {
    if (!UxIsRustAhkExe(ahkExe)) {
        if (debug) {
            DashEmit("ahk Run", "ahk.exe is required for DBGp debugging (--debug).", silent, 48)
            return 1
        }
        runner := (ahkExe != "" ? ahkExe : A_AhkPath)
        cmd := '"' runner '" "' file '"'
    } else {
        dbgFlag := ""
        if (debug) {
            dbgFlag := (debugAddr != "") ? (" --debug=" debugAddr) : " --debug"
        }
        cmd := '"' ahkExe '"' DashDialectFlag(dialect) dbgFlag ' "' file '"'
    }
    if (silent) {
        res := UxRunCapture(cmd)
        if (res.output != "") {
            DashEmit("ahk Run", res.output, true)
        }
        return res.code
    }
    Run(cmd)
    return 0
}

DashCheckUpdateCli(ver, opts, rootDir, scope) {
    tag := UxFetchLatestReleaseTag()
    latestVer := LTrim(tag, "vV")
    cmp := UxCompareVersions(ver, latestVer)
    if (cmp < 0) {
        msg := "Update available: " tag " (installed: v" ver ")."
        if (opts.silent) {
            DashEmit("ahk Updates", msg, true)
            return 0
        }
        ans := MsgBox(msg "`n`nInstall/upgrade now from GitHub Releases?", "ahk Updates", 4 + 64)
        if (ans = "Yes") {
            opts.tag := tag
            opts.scope := scope
            opts.dir := rootDir
            ShowInstallGui(opts)
            return -1
        }
        return 0
    }
    DashEmit("ahk Updates", "You are up to date (installed: v" ver ", latest release: " tag ").", opts.silent, 64)
    return 0
}

RunDashCli(opts, rootDir, scope, ahkExe, ver) {
    if (opts.help) {
        DashEmit("ahk Toolbar Help", DashHelpText(), true)
        ExitApp(0)
    }
    if (opts.beep) {
        kind := (opts.beepKind != "") ? opts.beepKind : "test"
        played := UxPlayBeep(kind, false)
        label := (kind = "korobeiniki" || kind = "tetris") ? "Korobeiniki (~6s)" : kind
        msg := played ? ("SoundBeep played: " label ".") : "SoundBeep failed (no audio device available)."
        DashEmit("ahk Sound Test", msg, opts.silent, played ? 64 : 48)
        ExitApp(played ? 0 : 1)
    }
    if (opts.status) {
        DashEmit("ahk Status", DashBuildStatusReport(rootDir, scope, ahkExe), opts.silent, 64)
        ExitApp(0)
    }
    if (opts.hasSetEditor) {
        saved := UxWriteEditor(opts.setEditor)
        msg := (saved = "") ? "Default editor reset to auto-detect (" UxReadEditor() ")." : ("Default editor set to: " saved)
        DashEmit("ahk Toolbar", msg, opts.silent, 64)
        ExitApp(0)
    }
    if (opts.action != "") {
        try {
            msg := ExecuteDashAction(opts.action, scope, rootDir)
            if (msg != "elevated") {
                DashEmit("ahk Toolbar", msg, opts.silent, 64)
            }
            ExitApp(0)
        } catch as err {
            DashEmit("ahk Toolbar", "Action failed:`n" err.Message, opts.silent, 16)
            ExitApp(1)
        }
    }
    if (opts.mcpConfig) {
        if (!UxIsRustAhkExe(ahkExe)) {
            DashEmit("ahk MCP Config", "ahk.exe is required for --mcp-config (not found yet).", opts.silent, 16)
            ExitApp(1)
        }
        res := UxRunCapture('"' ahkExe '" --mcp-config=' opts.mcpClient)
        if (res.code = 0 && res.output != "") {
            if (opts.silent) {
                DashEmit("ahk MCP Config", res.output, true)
            } else {
                A_Clipboard := res.output
                MsgBox("Copied 'ahk --mcp-config=" opts.mcpClient "' to the clipboard.", "ahk MCP Config", 64)
            }
            ExitApp(0)
        }
        DashEmit("ahk MCP Config", "Failed to generate MCP config:`n" res.output, opts.silent, 16)
        ExitApp(1)
    }
    if (opts.spy) {
        spyScript := UxFindSpyScript(rootDir)
        theme := (opts.theme != "") ? opts.theme : UxReadTheme()
        if (spyScript != "") {
            runnerExe := (A_AhkPath != "" && FileExist(A_AhkPath)) ? A_AhkPath : ahkExe
            Run('"' runnerExe '" "' spyScript '" --theme=' theme)
            ExitApp(0)
        }
        if (UxIsRustAhkExe(ahkExe)) {
            Run('"' ahkExe '" --spy --theme=' theme)
            ExitApp(0)
        }
        DashEmit("ahk Window Spy", "Window Spy (tools\spy.ahk) requires tools\spy.ahk or ahk.exe. Use SYS -> Install to install ahk.", opts.silent, 48)
        ExitApp(1)
    }
    if (opts.openFolder) {
        Run('explorer.exe "' (DirExist(rootDir) ? rootDir : A_ScriptDir) '"')
        ExitApp(0)
    }
    if (opts.docs) {
        Run(UxDocsUrl())
        ExitApp(0)
    }
    if (opts.checkUpdate) {
        try {
            rc := DashCheckUpdateCli(ver, opts, rootDir, scope)
            if (rc >= 0) {
                ExitApp(rc)
            }
            return
        } catch as err {
            DashEmit("ahk Updates", "Failed to check updates:`n" err.Message, opts.silent, 16)
            ExitApp(1)
        }
    }
    if (opts.check) {
        src := opts.file
        if (src = "") {
            if (opts.silent) {
                DashEmit("ahk Check", "Missing /Check=<file> path.", true)
                ExitApp(1)
            }
            src := FileSelect(3, A_MyDocuments, "Select AutoHotkey script to check", "AutoHotkey Scripts (*.ahk)")
            if (src = "") {
                ExitApp(0)
            }
        }
        ExitApp(DashRunCheck(ahkExe, src, opts.dialect, opts.silent))
    }
    if (opts.compile) {
        src := opts.file
        out := opts.out
        if (src = "") {
            if (opts.silent) {
                DashEmit("ahk Compile", "Missing /Compile=<file> path.", true)
                ExitApp(1)
            }
            src := FileSelect(3, A_MyDocuments, "Select AutoHotkey script to compile", "AutoHotkey Scripts (*.ahk)")
            if (src = "") {
                ExitApp(0)
            }
            if (out = "") {
                SplitPath(src, , &fdir, , &fstem)
                out := FileSelect("S16", UxJoinPath(fdir, fstem ".exe"), "Save compiled executable as", "Executables (*.exe)")
                if (out = "") {
                    ExitApp(0)
                }
            }
        }
        ExitApp(DashRunCompile(ahkExe, src, out, opts.dialect, opts.silent))
    }
    if (opts.run) {
        src := opts.file
        if (src = "") {
            if (opts.silent) {
                DashEmit("ahk Run", "Missing /Run=<file> path.", true)
                ExitApp(1)
            }
            src := FileSelect(3, A_MyDocuments, "Select AutoHotkey script to run", "AutoHotkey Scripts (*.ahk)")
            if (src = "") {
                ExitApp(0)
            }
        }
        ExitApp(DashRunScript(ahkExe, src, opts.dialect, opts.debug, opts.debugAddr, opts.silent))
    }
    if (opts.newScript && opts.silent) {
        ExitApp(DashRunNewScriptSilent(opts))
    }
}

; ============================================================================
; 5. UNIFIED SIMPLIFIED DASHBOARD GUI (560 x 461)
; ============================================================================

DashShortEditorName(raw) {
    clean := Trim(raw, '" ')
    if (clean = "") {
        return "notepad.exe"
    }
    SplitPath(clean, &fileName)
    return (fileName != "") ? fileName : clean
}

DashCompactPath(path, maxLen := 36) {
    if (StrLen(path) <= maxLen) {
        return path
    }
    keepRight := maxLen - 17
    if (keepRight < 10) {
        keepRight := 10
    }
    return SubStr(path, 1, 14) "..." SubStr(path, -keepRight + 1)
}

ShowMcpConfigDialog(ahkExe, ownerGui := "", onCopied := "", opts := "") {
    static activeDlg := ""
    if (activeDlg != "") {
        try {
            activeDlg.Show()
            return
        } catch {
            activeDlg := ""
        }
    }

    dlg := ""
    if (ownerGui != "") {
        try dlg := Gui("+MinimizeBox +Owner" ownerGui.Hwnd, "MCP Configuration")
    }
    if (dlg = "") {
        dlg := Gui("+MinimizeBox", "MCP Configuration")
    }
    th := UxActiveTheme(opts)
    activeDlg := dlg
    UxApplyDarkWindow(dlg, th)
    dlg.MarginX := 0
    dlg.MarginY := 0

    ; Header Banner (500 x 56)
    dlg.Add("Text", "x0 y0 w500 h56 Background" th.panel, "")
    dlg.SetFont("s12 Bold c" th.text, "Segoe UI")
    dlg.Add("Text", "x20 y10 w460 h22 Background" th.panel, "MCP Server Configuration")
    dlg.SetFont("s8 Norm c" th.sub, "Segoe UI")
    dlg.Add("Text", "x20 y33 w460 h16 Background" th.panel, "Generate ready-to-paste config for AI coding clients")
    dlg.Add("Text", "x0 y56 w500 h1 Background" th.border, "")

    ; Client selector row (y=70)
    dlg.SetFont("s9 w600 c" th.text, "Segoe UI")
    dlg.Add("Text", "x20 y76 w52 h18 Background" th.bg, "Client")
    dlg.SetFont("s9 Norm c" th.text, "Segoe UI")
    ddlClient := dlg.Add("DropDownList", "x76 y72 w160 Choose1 Background" th.bg " c" th.text, ["claude", "cursor", "antigravity", "vscode", "codex", "json", "toml", "all"])
    UxDarkComboTheme(ddlClient, th)
    dlg.SetFont("s8 Norm c" th.sub, "Segoe UI")
    txtCmd := dlg.Add("Text", "x246 y76 w234 h18 Background" th.bg, "ahk --mcp-config=claude")

    ; Live preview box (460 x 186)
    dlg.SetFont("s9 Norm c" th.text, "Consolas")
    edPreview := UxAddDarkEdit(dlg, 20, 108, 460, 186, "", "ReadOnly Multi -Wrap VScroll HScroll", th)

    ; Footer bar (500 x 52)
    dlg.Add("Text", "x0 y308 w500 h1 Background" th.border, "")
    dlg.Add("Text", "x0 y309 w500 h51 Background" th.panel, "")
    dlg.SetFont("s9 Norm c" th.sub, "Segoe UI")
    txtStatus := dlg.Add("Text", "x20 y325 w254 h18 Background" th.panel, "Ready.")
    dlg.SetFont("s9 Bold cFFFFFF", "Segoe UI")
    btnCopy := dlg.Add("Button", "x280 y319 w116 h28 Background238636 cFFFFFF", "Copy Config")
    dlg.SetFont("s9 w600 c" th.text, "Segoe UI")
    btnClose := dlg.Add("Button", "x402 y319 w78 h28 Background" th.btn " c" th.text, "Close")

    IsMuted() {
        return (opts != "" && opts.HasOwnProp("mute")) ? opts.mute : true
    }

    CloseDialog(*) {
        activeDlg := ""
        try dlg.Destroy()
    }

    LoadPreview(*) {
        client := ddlClient.Text
        txtCmd.Text := "ahk --mcp-config=" client
        if (!UxIsRustAhkExe(ahkExe)) {
            edPreview.Value := "ahk.exe was not found yet.`r`n`r`nInstall ahk via SYS ▾ -> Install (or run tools\bar.ahk with ahk.exe) to generate MCP client configs."
            btnCopy.Enabled := false
            txtStatus.Text := "ahk.exe required."
            return
        }
        res := UxRunCapture('"' ahkExe '" --mcp-config=' client)
        if (res.code = 0 && res.output != "") {
            normalized := StrReplace(StrReplace(res.output, "`r`n", "`n"), "`n", "`r`n")
            edPreview.Value := normalized
            btnCopy.Enabled := true
            txtStatus.Text := "Ready."
        } else {
            edPreview.Value := res.output
            btnCopy.Enabled := false
            txtStatus.Text := "Failed to generate config."
        }
    }
    ddlClient.OnEvent("Change", LoadPreview)
    LoadPreview()

    OnCopy(*) {
        client := ddlClient.Text
        text := edPreview.Value
        if (text = "") {
            UxPlayBeep("error", IsMuted())
            return
        }
        A_Clipboard := text
        UxPlayBeep("copy", IsMuted())
        txtStatus.Text := "Copied " client " config to clipboard."
        if (onCopied) {
            onCopied(client)
        }
    }
    btnCopy.OnEvent("Click", OnCopy)
    btnClose.OnEvent("Click", CloseDialog)
    dlg.OnEvent("Close", CloseDialog)
    dlg.OnEvent("Escape", CloseDialog)

    dlg.Show("w500 h360 Center")
}

ShowShortcutsDialog(ownerGui, currentMap, onSaved, onClosed := "", opts := "") {
    static activeDlg := ""
    if (activeDlg != "") {
        try {
            activeDlg.Show()
            return
        } catch {
            activeDlg := ""
        }
    }

    th := UxActiveTheme(opts)
    dlg := Gui(ownerGui != "" ? ("+Owner" ownerGui.Hwnd) : "", "ahk — Keyboard Shortcuts")
    activeDlg := dlg
    UxApplyDarkWindow(dlg, th)
    dlg.MarginX := 0
    dlg.MarginY := 0

    dlg.Add("Text", "x0 y0 w540 h56 Background" th.panel, "")
    dlg.SetFont("s12 Bold c" th.text, "Segoe UI")
    dlg.Add("Text", "x20 y8 w320 h22 Background" th.panel, "Keyboard Shortcuts")
    dlg.SetFont("s8 Norm c" th.sub, "Segoe UI")
    dlg.Add("Text", "x20 y33 w500 h16 Background" th.panel, "Click a box and press a key combination (or Clear to disable)")
    dlg.Add("Text", "x0 y56 w540 h1 Background" th.border, "")

    defs := UxShortcutDefs()
    UxAddCard(dlg, 20, 66, 500, 402, th.card, th.border)

    ClearField(ctrl, *) {
        ctrl.Value := ""
    }
    ResetField(ctrl, defKey, *) {
        ctrl.Value := defKey
    }

    rowCtrls := []
    for idx, def in defs {
        rowY := 76 + (idx - 1) * 27
        lblText := def.label (def.global ? " [Global]" : "")
        dlg.SetFont("s8 w600 c" th.text, "Segoe UI")
        dlg.Add("Text", "x32 y" (rowY + 3) " w188 h20 Background" th.card, lblText)

        curVal := currentMap.Has(def.id) ? currentMap[def.id] : def.defaultKey
        dlg.SetFont("s9 Norm c" th.text, "Consolas")
        hkCtrl := dlg.Add("Hotkey", "x224 y" rowY " w190 h22", curVal)
        hkCtrl.Value := curVal
        UxDarkInputTheme(hkCtrl, "DarkMode_Explorer", th)

        dlg.SetFont("s8 w600 c" th.sub, "Segoe UI")
        btnClr := dlg.Add("Button", "x420 y" rowY " w46 h22 Background" th.btn " c" th.sub, "Clear")
        btnDef := dlg.Add("Button", "x470 y" rowY " w40 h22 Background" th.btn " c" th.oled, "Def")

        btnClr.OnEvent("Click", ClearField.Bind(hkCtrl))
        btnDef.OnEvent("Click", ResetField.Bind(hkCtrl, def.defaultKey))

        rowCtrls.Push({ id: def.id, label: def.label, defaultKey: def.defaultKey, ctrl: hkCtrl })
    }

    dlg.Add("Text", "x0 y476 w540 h1 Background" th.border, "")
    dlg.Add("Text", "x0 y477 w540 h51 Background" th.panel, "")
    dlg.SetFont("s8 w600 c" th.sub, "Segoe UI")
    btnReset := dlg.Add("Button", "x20 y487 w106 h28 Background" th.btn " c" th.sub, "Reset Defaults")
    dlg.SetFont("s8 Norm c" th.amber, "Segoe UI")
    txtWarn := dlg.Add("Text", "x134 y493 w206 h18 Background" th.panel, "")
    dlg.SetFont("s9 w600 c" th.text, "Segoe UI")
    btnCancel := dlg.Add("Button", "x346 y487 w82 h28 Background" th.btn " c" th.text, "Cancel")
    dlg.SetFont("s9 Bold cFFFFFF", "Segoe UI")
    btnSave := dlg.Add("Button", "x434 y487 w86 h28 Background238636 cFFFFFF Default", "Save")

    IsMuted() {
        return (opts != "" && opts.HasOwnProp("mute")) ? opts.mute : true
    }

    CloseDialog(*) {
        activeDlg := ""
        try dlg.Destroy()
        if (onClosed) {
            onClosed()
        }
    }

    OnResetAll(*) {
        txtWarn.Text := ""
        for _, row in rowCtrls {
            row.ctrl.Value := row.defaultKey
        }
        UxPlayBeep("action", IsMuted())
        txtWarn.Text := "Defaults restored (click Save)."
    }

    OnSave(*) {
        txtWarn.Text := ""
        newMap := Map()
        seenNorm := Map()
        for _, row in rowCtrls {
            rawVal := Trim(row.ctrl.Value)
            normVal := UxNormalizeHotkey(rawVal)
            if (normVal != "") {
                if (seenNorm.Has(normVal)) {
                    UxPlayBeep("error", IsMuted())
                    txtWarn.Text := "Duplicate key: " seenNorm[normVal] " / " row.label
                    return
                }
                seenNorm[normVal] := row.label
            }
            newMap[row.id] := rawVal
        }
        UxWriteShortcuts(newMap)
        UxPlayBeep("toggle_on", IsMuted())
        activeDlg := ""
        try dlg.Destroy()
        if (onSaved) {
            onSaved(newMap)
        }
    }

    btnReset.OnEvent("Click", OnResetAll)
    btnSave.OnEvent("Click", OnSave)
    btnCancel.OnEvent("Click", CloseDialog)
    dlg.OnEvent("Close", CloseDialog)
    dlg.OnEvent("Escape", CloseDialog)

    dlg.Show("w540 h528 Center")
}

ShowDashGui(opts, rootDir, scope, ahkExe, ver, state := "") {
    if (state = "") {
        state := { expanded: false, pinned: false, x: "", y: "", status: "Ready." }
    }
    th := UxActiveTheme(opts)
    expanded := state.expanded
    pinned := state.pinned
    isInstalled := DashIsRootInstalled(rootDir)

    verTag := (ver != "" && ver != "unknown") ? ("v" ver) : "toolbar"
    g := Gui("-Caption" (pinned ? " +AlwaysOnTop" : ""), "ahk Toolbar" ((ver != "" && ver != "unknown") ? (" — v" ver) : ""))
    UxApplyDarkWindow(g, th)
    g.BackColor := th.panel
    g.MarginX := 0
    g.MarginY := 0

    dragHwnds := Map()
    drawerCtrls := []

    AddDragText(x, y, w, h, optsStr, txt := "") {
        c := g.Add("Text", "x" x " y" y " w" w " h" h " " optsStr, txt)
        dragHwnds[c.Hwnd] := true
        return c
    }

    AddDrawerCtrl(ctrl) {
        ctrl.Visible := expanded
        drawerCtrls.Push(ctrl)
        return ctrl
    }

    AddDrawerText(x, y, w, h, optsStr, txt := "") {
        return AddDrawerCtrl(AddDragText(x, y, w, h, optsStr, txt))
    }

    AddDrawerCard(x, y, w, h, fillHex, borderHex) {
        if (w > 2 && h > 2) {
            AddDrawerText(x, y, w, 1, "Background" borderHex)
            AddDrawerText(x, y + h - 1, w, 1, "Background" borderHex)
            AddDrawerText(x, y + 1, 1, h - 2, "Background" borderHex)
            AddDrawerText(x + w - 1, y + 1, 1, h - 2, "Background" borderHex)
            AddDrawerText(x + 1, y + 1, w - 2, h - 2, "Background" fillHex)
        } else {
            AddDrawerText(x, y, w, h, "Background" fillHex)
        }
    }

    AddDrawerBtn(optsStr, label) {
        return AddDrawerCtrl(g.Add("Button", optsStr, label))
    }

    ; Compact Hardware Rack Bar (704 x 56 collapsed, 704 x 168 expanded)
    AddDragText(0, 0, 704, 1, "Background" th.border)
    AddDragText(292, 1, 120, 2, "Background" th.accent)
    AddDragText(0, 1, 1, 54, "Background" th.border)
    AddDragText(703, 1, 1, 54, "Background" th.border)
    AddDragText(0, 55, 704, 1, "Background" th.border)

    ico := UxAddBrandIcon(g, 12, 14, 28, th.panel, ahkExe)
    if (ico != "") {
        dragHwnds[ico.Hwnd] := true
    }
    g.SetFont("s11 Bold c" th.text, "Segoe UI")
    AddDragText(46, 9, 34, 18, "Background" th.panel, "ahk")
    g.SetFont("s8 w600 c" th.oled, "Segoe UI")
    AddDragText(82, 12, 52, 15, "Background" th.panel, verTag)
    g.SetFont("s9 Bold c" th.green, "Segoe UI")
    dotHealth := AddDragText(46, 30, 12, 16, "Background" th.panel, "●")
    g.SetFont("s8 Norm c" th.sub, "Consolas")
    txtHealth := AddDragText(58, 31, 76, 14, "Background" th.panel, "")

    AddDragText(138, 10, 1, 36, "Background" th.border)

    g.SetFont("s9 Bold c" th.text, "Segoe UI")
    btnNew := g.Add("Button", "x146 y12 w74 h32 Background" th.btnActive " c" th.text, "+ new")
    g.SetFont("s9 w600 c" th.text, "Segoe UI")
    btnSpy := g.Add("Button", "x226 y12 w60 h32 Background" th.btn " c" th.text, "spy")
    btnRun := g.Add("Button", "x292 y12 w60 h32 Background" th.btn " c" th.text, "run")
    btnCompile := g.Add("Button", "x358 y12 w60 h32 Background" th.btn " c" th.text, "exe")
    g.SetFont("s9 w600 c" th.cyan, "Segoe UI")
    btnAhkMcp := g.Add("Button", "x424 y12 w82 h32 Background" th.btn " c" th.cyan, "ahk-mcp")
    g.SetFont("s9 w600 c" th.oled, "Segoe UI")
    btnDocs := g.Add("Button", "x512 y12 w74 h32 Background" th.btn " c" th.oled, "docs ▾")

    AddDragText(594, 10, 1, 36, "Background" th.border)

    g.SetFont("s8 Bold c" th.text, "Segoe UI")
    btnSys := g.Add("Button", "x602 y12 w58 h32 Background" th.btn " c" th.text, expanded ? "sys ▴" : "sys ▾")
    g.SetFont("s9 Bold c" th.red, "Segoe UI")
    btnClose := g.Add("Button", "x664 y12 w28 h32 Background" th.btn " c" th.red, "✕")

    ; Expandable System Drawer (y = 56..167, height = 112 -> total height 168)
    AddDrawerText(1, 56, 702, 111, "Background" th.bg)
    AddDrawerText(0, 56, 1, 111, "Background" th.border)
    AddDrawerText(703, 56, 1, 111, "Background" th.border)
    AddDrawerText(0, 167, 704, 1, "Background" th.border)

    initInstCol := isInstalled ? ("c" th.green) : ("c" th.oled)
    initAssocCol := (UxAssociatedScope() != "") ? ("c" th.green) : ("c" th.amber)
    initPs := UxPathStatus(rootDir)
    initPathCol := (initPs.user || initPs.machine) ? ("c" th.green) : ("c" th.amber)
    initScCol := (UxShortcutsScope() != "") ? ("c" th.green) : ("c" th.amber)

    ; Row A: 4 System LED Modules (y = 66..114, height = 48)
    AddDrawerCard(12, 66, 166, 48, th.card, th.border)
    g.SetFont("s9 Bold " initInstCol, "Segoe UI")
    dotInstall := AddDrawerText(20, 81, 12, 18, "Background" th.card, "●")
    g.SetFont("s8 Bold c" th.text, "Segoe UI")
    AddDrawerText(34, 72, 52, 17, "Background" th.card, "install")
    g.SetFont("s8 Norm c" th.sub, "Segoe UI")
    txtInstall := AddDrawerText(34, 90, 76, 16, "Background" th.card, "")
    g.SetFont("s8 w600 c" th.oled, "Segoe UI")
    btnInstall := AddDrawerBtn("x112 y76 w58 h28 Background" th.btn " c" th.oled, isInstalled ? "upgrade" : "install")

    AddDrawerCard(184, 66, 166, 48, th.card, th.border)
    g.SetFont("s9 Bold " initAssocCol, "Segoe UI")
    dotAssoc := AddDrawerText(192, 81, 12, 18, "Background" th.card, "●")
    g.SetFont("s8 Bold c" th.text, "Segoe UI")
    AddDrawerText(206, 72, 52, 17, "Background" th.card, ".ahk")
    g.SetFont("s8 Norm c" th.sub, "Segoe UI")
    txtAssoc := AddDrawerText(206, 90, 76, 16, "Background" th.card, "")
    g.SetFont("s8 w600 c" th.text, "Segoe UI")
    btnAssocToggle := AddDrawerBtn("x284 y76 w58 h28 Background" th.btn " c" th.text, "add")

    AddDrawerCard(356, 66, 166, 48, th.card, th.border)
    g.SetFont("s9 Bold " initPathCol, "Segoe UI")
    dotPath := AddDrawerText(364, 81, 12, 18, "Background" th.card, "●")
    g.SetFont("s8 Bold c" th.text, "Segoe UI")
    AddDrawerText(378, 72, 52, 17, "Background" th.card, "path")
    g.SetFont("s8 Norm c" th.sub, "Segoe UI")
    txtPath := AddDrawerText(378, 90, 76, 16, "Background" th.card, "")
    g.SetFont("s8 w600 c" th.text, "Segoe UI")
    btnPathToggle := AddDrawerBtn("x456 y76 w58 h28 Background" th.btn " c" th.text, "add")

    AddDrawerCard(528, 66, 164, 48, th.card, th.border)
    g.SetFont("s9 Bold " initScCol, "Segoe UI")
    dotShortcuts := AddDrawerText(536, 81, 12, 18, "Background" th.card, "●")
    g.SetFont("s8 Bold c" th.text, "Segoe UI")
    AddDrawerText(550, 72, 50, 17, "Background" th.card, "menu")
    g.SetFont("s8 Norm c" th.sub, "Segoe UI")
    txtShortcuts := AddDrawerText(550, 90, 74, 16, "Background" th.card, "")
    g.SetFont("s8 w600 c" th.text, "Segoe UI")
    btnShortcutsToggle := AddDrawerBtn("x626 y76 w58 h28 Background" th.btn " c" th.text, "add")

    ; Row B: Status & Utility Controls (y = 124..152)
    g.SetFont("s8 Norm c" th.sub, "Consolas")
    txtFooter := AddDrawerText(12, 130, 222, 18, "Background" th.bg, state.status)
    g.SetFont("s8 w600 c" th.text, "Segoe UI")
    btnEditor := AddDrawerBtn("x238 y124 w54 h28 Background" th.btn " c" th.text, "editor")
    btnFolder := AddDrawerBtn("x296 y124 w50 h28 Background" th.btn " c" th.text, "folder")
    btnUpdate := AddDrawerBtn("x350 y124 w58 h28 Background" th.btn " c" th.text, "updates")
    g.SetFont("s8 w600 c" th.cyan, "Segoe UI")
    btnKeys := AddDrawerBtn("x412 y124 w44 h28 Background" th.btn " c" th.cyan, "keys")
    g.SetFont("s8 w600 c" th.text, "Segoe UI")
    btnPin := AddDrawerBtn("x460 y124 w42 h28 Background" th.btn " c" th.text, pinned ? "pin ●" : "pin")
    g.SetFont("s10 Norm c" th.text, "Segoe UI Emoji")
    btnMute := AddDrawerBtn("x506 y124 w32 h28 Background" th.btn " c" th.text, UxMuteLabel(opts.mute))
    g.SetFont("s8 w600 c" th.oled, "Segoe UI")
    btnThemeMenu := AddDrawerBtn("x542 y124 w66 h28 Background" th.btn " c" th.oled, "themes ▾")
    g.SetFont("s8 w600 c" th.red, "Segoe UI")
    btnUninstall := AddDrawerBtn("x612 y124 w80 h28 Background" th.btn " c" th.red, "uninstall...")

    isAssocActive := false
    isPathActive := false
    isShortcutsActive := false
    assocActiveScope := ""
    pathActiveScope := ""
    shortcutsActiveScope := ""

    RefreshStatus(*) {
        isInstalled := DashIsRootInstalled(rootDir)
        hasAhk := UxIsRustAhkExe(ahkExe)
        if (!hasAhk) {
            txtInstall.Text := "missing"
            btnInstall.Text := "get ahk"
            try dotInstall.SetFont("c" th.amber)
        } else if (isInstalled) {
            txtInstall.Text := scope
            btnInstall.Text := "upgrade"
            try dotInstall.SetFont("c" th.green)
        } else {
            txtInstall.Text := "portable"
            btnInstall.Text := "install"
            try dotInstall.SetFont("c" th.oled)
        }
        anyOnDisk := isInstalled || UxIsInstalled("user") || UxIsInstalled("machine")
        btnUninstall.Enabled := anyOnDisk

        assocScope := UxAssociatedScope()
        assocActiveScope := assocScope
        if (assocScope = "both") {
            assocText := "user+sys"
            isAssocActive := true
            try dotAssoc.SetFont("c" th.green)
        } else if (assocScope != "") {
            assocText := assocScope
            isAssocActive := true
            try dotAssoc.SetFont("c" th.green)
        } else {
            assocText := "off"
            isAssocActive := false
            try dotAssoc.SetFont("c" th.amber)
        }
        btnAssocToggle.Text := isAssocActive ? "del" : "add"

        ps := UxPathStatus(rootDir)
        if (ps.user && ps.machine) {
            pathText := "user+sys"
            pathActiveScope := "both"
            isPathActive := true
            try dotPath.SetFont("c" th.green)
        } else if (ps.user) {
            pathText := "user"
            pathActiveScope := "user"
            isPathActive := true
            try dotPath.SetFont("c" th.green)
        } else if (ps.machine) {
            pathText := "machine"
            pathActiveScope := "machine"
            isPathActive := true
            try dotPath.SetFont("c" th.green)
        } else {
            pathText := "off"
            pathActiveScope := ""
            isPathActive := false
            try dotPath.SetFont("c" th.amber)
        }
        btnPathToggle.Text := isPathActive ? "del" : "add"

        scScope := UxShortcutsScope()
        shortcutsActiveScope := scScope
        if (scScope = "both") {
            scText := "user+sys"
            isShortcutsActive := true
            try dotShortcuts.SetFont("c" th.green)
        } else if (scScope != "") {
            scText := scScope
            isShortcutsActive := true
            try dotShortcuts.SetFont("c" th.green)
        } else {
            scText := "off"
            isShortcutsActive := false
            try dotShortcuts.SetFont("c" th.amber)
        }
        btnShortcutsToggle.Text := isShortcutsActive ? "del" : "add"

        txtAssoc.Text := assocText
        txtPath.Text := pathText
        txtShortcuts.Text := scText

        sysReady := (isAssocActive ? 1 : 0) + (isPathActive ? 1 : 0) + (isShortcutsActive ? 1 : 0)
        if (!hasAhk) {
            txtHealth.Text := "no ahk"
            try dotHealth.SetFont("c" th.amber)
        } else if (!isInstalled && sysReady = 0) {
            txtHealth.Text := "portable"
            try dotHealth.SetFont("c" th.oled)
        } else if (sysReady = 3) {
            txtHealth.Text := "3/3 ok"
            try dotHealth.SetFont("c" th.green)
        } else {
            txtHealth.Text := sysReady "/3 ok"
            try dotHealth.SetFont("c" th.amber)
        }
    }
    RefreshStatus()

    uacPollFn := ""
    registeredHotkeys := []
    shortcutMap := UxReadShortcuts()
    barVisible := true
    tooltips := Map()
    tipHoveredHwnd := 0
    tipShownHwnd := 0
    tipDelayFn := ""
    tipWatchFn := ""

    TipWithKey(desc, actionId := "") {
        if (actionId != "" && shortcutMap.Has(actionId) && shortcutMap[actionId] != "") {
            hint := UxFormatHotkeyHint(shortcutMap[actionId])
            if (hint != "") {
                return desc " (" hint ")"
            }
        }
        return desc
    }

    RebuildTooltips() {
        tooltips := Map()
        tooltips[btnNew.Hwnd] := TipWithKey("Create a new AutoHotkey script from a template", "new_script")
        tooltips[btnSpy.Hwnd] := TipWithKey("Launch Window Spy (inspect windows, controls & UIA)", "spy")
        tooltips[btnRun.Hwnd] := TipWithKey("Pick and run a script (normal or with DBGp debugger)", "run_script")
        tooltips[btnCompile.Hwnd] := TipWithKey("Compile an .ahk script into a standalone .exe", "compile")
        tooltips[btnAhkMcp.Hwnd] := TipWithKey("Launch ahk-mcp (auto-downloads/updates latest release)", "ahk_mcp")
        docsHint := (shortcutMap.Has("docs") && shortcutMap["docs"] != "") ? (" (" UxFormatHotkeyHint(shortcutMap["docs"]) ")") : ""
        mcpHint := (shortcutMap.Has("mcp_config") && shortcutMap["mcp_config"] != "") ? (" (" UxFormatHotkeyHint(shortcutMap["mcp_config"]) ")") : ""
        tooltips[btnDocs.Hwnd] := "Open Online Docs" docsHint " or MCP Client Config" mcpHint
        tooltips[btnSys.Hwnd] := TipWithKey("Expand or collapse system integration drawer", "toggle_sys")
        tooltips[btnMute.Hwnd] := TipWithKey("Mute or unmute SoundBeep UI audio cues", "toggle_mute")
        tooltips[btnClose.Hwnd] := "Close ahk Toolbar (Esc)"

        tooltips[btnInstall.Hwnd] := "Download & install or upgrade Rust ahk.exe from GitHub Releases"
        tooltips[btnAssocToggle.Hwnd] := "Register or remove .ahk file association and Explorer menu"
        tooltips[btnPathToggle.Hwnd] := "Add or remove ahk install folder from PATH"
        tooltips[btnShortcutsToggle.Hwnd] := "Create or remove Start Menu shortcuts (ahk Toolbar, Window Spy, Uninstall)"

        tooltips[btnEditor.Hwnd] := "Choose default script editor for Edit Script"
        tooltips[btnFolder.Hwnd] := "Open ahk install folder in Explorer"
        tooltips[btnUpdate.Hwnd] := "Check GitHub Releases for a newer version of ahk"
        tooltips[btnKeys.Hwnd] := TipWithKey("Customize keyboard shortcuts (global Show/Hide Bar & bar actions)", "shortcuts_dlg")
        tooltips[btnPin.Hwnd] := TipWithKey("Keep ahk Toolbar always on top of other windows", "toggle_pin")
        tooltips[btnThemeMenu.Hwnd] := TipWithKey("Switch between 14 hardware themes", "theme_menu")
        tooltips[btnUninstall.Hwnd] := "Detect and uninstall ahk cleanly"
    }
    RebuildTooltips()

    HideBarTooltip() {
        if (tipDelayFn != "") {
            try SetTimer(tipDelayFn, 0)
            tipDelayFn := ""
        }
        if (tipWatchFn != "") {
            try SetTimer(tipWatchFn, 0)
            tipWatchFn := ""
        }
        if (tipShownHwnd != 0) {
            try ToolTip()
            tipShownHwnd := 0
        }
        tipHoveredHwnd := 0
    }

    ShowPendingTooltip() {
        tipDelayFn := ""
        if (tipHoveredHwnd = 0 || !tooltips.Has(tipHoveredHwnd)) {
            HideBarTooltip()
            return
        }
        mWin := 0
        mCtrl := 0
        try MouseGetPos(, , &mWin, &mCtrl, 2)
        if (mWin = g.Hwnd && mCtrl = tipHoveredHwnd) {
            ToolTip(tooltips[tipHoveredHwnd])
            tipShownHwnd := tipHoveredHwnd
        } else {
            HideBarTooltip()
        }
    }

    WatchTooltipLeave() {
        if (tipHoveredHwnd = 0) {
            HideBarTooltip()
            return
        }
        mWin := 0
        mCtrl := 0
        try MouseGetPos(, , &mWin, &mCtrl, 2)
        if (mWin != g.Hwnd || mCtrl != tipHoveredHwnd) {
            HideBarTooltip()
        }
    }

    OnBarMouseMove(wParam, lParam, msg, hwnd) {
        if (tooltips.Has(hwnd)) {
            if (hwnd != tipHoveredHwnd) {
                HideBarTooltip()
                tipHoveredHwnd := hwnd
                tipDelayFn := ShowPendingTooltip
                SetTimer(tipDelayFn, -350)
                tipWatchFn := WatchTooltipLeave
                SetTimer(tipWatchFn, 150)
            }
        } else if (tipHoveredHwnd != 0 || tipShownHwnd != 0) {
            HideBarTooltip()
        }
    }
    OnMessage(0x0200, OnBarMouseMove)

    OnBarDrag(wParam, lParam, msg, hwnd) {
        HideBarTooltip()
        if (hwnd = g.Hwnd || dragHwnds.Has(hwnd)) {
            DllCall("user32\ReleaseCapture")
            DllCall("user32\PostMessageW", "Ptr", g.Hwnd, "UInt", 0x00A1, "Ptr", 2, "Ptr", 0)
        }
    }
    OnMessage(0x0201, OnBarDrag)

    UnregisterDashHotkeys() {
        for _, entry in registeredHotkeys {
            if (entry.global) {
                try HotIf()
            } else {
                try HotIfWinActive("ahk_id " g.Hwnd)
            }
            try Hotkey(entry.key, "Off")
        }
        try HotIf()
        registeredHotkeys := []
    }

    CleanupResources() {
        HideBarTooltip()
        if (uacPollFn) {
            try SetTimer(uacPollFn, 0)
            uacPollFn := ""
        }
        UnregisterDashHotkeys()
        try OnMessage(0x0200, OnBarMouseMove, 0)
        try OnMessage(0x0201, OnBarDrag, 0)
    }

    RebuildBar(statusMsg := "", postAction := "") {
        gx := ""
        gy := ""
        try g.GetPos(&gx, &gy)
        CleanupResources()
        g.Destroy()
        ShowDashGui(opts, rootDir, scope, ahkExe, ver, {
            expanded: expanded,
            pinned: pinned,
            x: gx,
            y: gy,
            status: (statusMsg != "") ? statusMsg : "Ready.",
            postAction: postAction
        })
    }

    SwitchTheme(newId) {
        UxWriteTheme(newId)
        opts.theme := newId
        UxPlayBeep("action", opts.mute)
        RebuildBar("Theme: " UxGetTheme(newId).name)
    }

    OnNextTheme(*) {
        SwitchTheme(UxNextThemeId(th.id))
    }

    OpenThemeMenu(*) {
        m := Menu()
        for _, item in UxThemes() {
            tid := item.id
            label := item.short " — " item.name
            m.Add(label, ((chosen, *) => SwitchTheme(chosen)).Bind(tid))
            if (tid = th.id) {
                try m.Check(label)
            }
        }
        m.Add()
        m.Add("customize shortcuts...", OpenShortcutsModal)
        m.Show()
    }
    btnThemeMenu.OnEvent("Click", OpenThemeMenu)
    g.OnEvent("ContextMenu", OpenThemeMenu)

    ToggleDrawer(*) {
        expanded := !expanded
        for _, ctrl in drawerCtrls {
            ctrl.Visible := expanded
        }
        btnSys.Text := expanded ? "sys ▴" : "sys ▾"
        UxPlayBeep(expanded ? "toggle_on" : "toggle_off", opts.mute)
        g.Show("w704 h" (expanded ? 168 : 56))
    }
    btnSys.OnEvent("Click", ToggleDrawer)

    TogglePin(*) {
        pinned := !pinned
        try g.Opt(pinned ? "+AlwaysOnTop" : "-AlwaysOnTop")
        btnPin.Text := pinned ? "pin ●" : "pin"
        UxPlayBeep(pinned ? "toggle_on" : "toggle_off", opts.mute)
        txtFooter.Text := pinned ? "Always on top enabled." : "Always on top disabled."
    }
    btnPin.OnEvent("Click", TogglePin)

    OnToggleMute(*) {
        opts.mute := !opts.mute
        btnMute.Text := UxMuteLabel(opts.mute)
        if (opts.mute) {
            txtFooter.Text := "Sound muted."
        } else {
            UxPlayBeep("unmute", false)
            txtFooter.Text := "Sound enabled."
        }
    }
    btnMute.OnEvent("Click", OnToggleMute)

    OnNewScript(*) {
        UxPlayBeep("action", opts.mute)
        ShowNewScriptDialog(g, (path) => (txtFooter.Text := "Created: " path), false, opts)
    }
    btnNew.OnEvent("Click", OnNewScript)

    EnsureRustAhkInstalled(featureName, postAction := "") {
        if (!UxIsRustAhkExe(ahkExe)) {
            ahkExe := DashAhkExe(rootDir)
        }
        if (UxIsRustAhkExe(ahkExe)) {
            return true
        }
        txtFooter.Text := "Downloading latest Rust ahk release..."
        UxPlayBeep("action", opts.mute)
        OpenInstallModal("", true, postAction, true)
        return false
    }

    OnSpy(*) {
        spyScript := UxFindSpyScript(rootDir)
        if (spyScript != "") {
            UxPlayBeep("action", opts.mute)
            runnerExe := (A_AhkPath != "" && FileExist(A_AhkPath)) ? A_AhkPath : ahkExe
            Run('"' runnerExe '" "' spyScript '" --theme=' th.id)
            return
        }
        if (!EnsureRustAhkInstalled("Window Spy", "spy")) {
            return
        }
        UxPlayBeep("action", opts.mute)
        Run('"' ahkExe '" --spy --theme=' th.id)
    }
    btnSpy.OnEvent("Click", OnSpy)

    OnCompile(*) {
        if (!EnsureRustAhkInstalled("Compile (.exe)", "compile")) {
            return
        }
        UxPlayBeep("tool", opts.mute)
        src := FileSelect(3, A_MyDocuments, "Select AutoHotkey script to compile", "AutoHotkey Scripts (*.ahk)")
        if (src = "") {
            return
        }
        SplitPath(src, , &dir, , &stem)
        defaultOut := UxJoinPath(dir, stem ".exe")
        out := FileSelect("S16", defaultOut, "Save compiled executable as", "Executables (*.exe)")
        if (out = "") {
            return
        }
        txtFooter.Text := "Compiling..."
        if (DashRunCompile(ahkExe, src, out, opts.dialect, false) = 0) {
            UxPlayBeep("install", opts.mute)
            txtFooter.Text := "Compiled: " out
        } else {
            UxPlayBeep("error", opts.mute)
            txtFooter.Text := "Compile failed."
        }
    }
    btnCompile.OnEvent("Click", OnCompile)

    LaunchAhkMcpTarget(exePath, workDir) {
        if (SubStr(StrLower(exePath), -4) = ".cmd") {
            Run('"' exePath '"', workDir, "Hide")
        } else {
            Run('"' exePath '"', workDir)
        }
    }

    OnAhkMcp(*) {
        btnAhkMcp.Enabled := false
        try {
            txtFooter.Text := "Checking ahk-mcp version..."
            found := UxDiscoverAhkMcp(rootDir)
            latestTag := ""
            try latestTag := UxFetchLatestReleaseTag(6000, UxAhkMcpRepoSlug())

            if (found.exe = "") {
                res := UxInstallAhkMcpLatest(UxAhkMcpDefaultDir(), (msg) => (txtFooter.Text := msg), latestTag)
                UxPlayBeep("install", opts.mute)
                LaunchAhkMcpTarget(res.exe, res.dir)
                txtFooter.Text := "Launched ahk-mcp " res.tag "."
            } else if (latestTag != "" && (found.tag = "" || UxCompareVersions(found.tag, latestTag) < 0)) {
                if (found.isInstaller || !UxCanWriteDir(found.dir)) {
                    up := UxUpgradeAhkMcpInstaller(latestTag, (msg) => (txtFooter.Text := msg))
                    if (up.fallbackZip) {
                        res := UxInstallAhkMcpLatest(UxAhkMcpDefaultDir(), (msg) => (txtFooter.Text := msg), latestTag)
                        UxPlayBeep("install", opts.mute)
                        LaunchAhkMcpTarget(res.exe, res.dir)
                        txtFooter.Text := "Updated & launched ahk-mcp " res.tag "."
                    } else if (up.cancelled) {
                        UxPlayBeep("action", opts.mute)
                        LaunchAhkMcpTarget(found.exe, found.dir)
                        txtFooter.Text := "ahk-mcp update cancelled; launched " (found.tag != "" ? found.tag : "existing") "."
                    } else if (up.ok) {
                        after := UxDiscoverAhkMcp(rootDir)
                        launchExe := (after.exe != "") ? after.exe : found.exe
                        launchDir := (after.dir != "") ? after.dir : found.dir
                        UxPlayBeep("install", opts.mute)
                        LaunchAhkMcpTarget(launchExe, launchDir)
                        txtFooter.Text := "Updated & launched ahk-mcp " latestTag "."
                    } else {
                        throw OSError("ahk-mcp installer exited with code " up.code ".")
                    }
                } else {
                    res := UxInstallAhkMcpLatest(found.dir, (msg) => (txtFooter.Text := msg), latestTag)
                    UxPlayBeep("install", opts.mute)
                    LaunchAhkMcpTarget(res.exe, res.dir)
                    txtFooter.Text := "Updated & launched ahk-mcp " res.tag "."
                }
            } else {
                UxPlayBeep("action", opts.mute)
                LaunchAhkMcpTarget(found.exe, found.dir)
                txtFooter.Text := "Launched ahk-mcp" (found.tag != "" ? (" " found.tag) : "") "."
            }
        } catch as err {
            UxPlayBeep("error", opts.mute)
            txtFooter.Text := "ahk-mcp launch failed."
            MsgBox("Failed to launch ahk-mcp:`n" err.Message, "ahk-mcp Launcher", 16)
        } finally {
            btnAhkMcp.Enabled := true
        }
    }
    btnAhkMcp.OnEvent("Click", OnAhkMcp)

    OnRunScript(*) {
        UxPlayBeep("tool", opts.mute)
        src := FileSelect(3, A_MyDocuments, "Select AutoHotkey script to run", "AutoHotkey Scripts (*.ahk)")
        if (src = "") {
            return
        }
        ans := MsgBox(
            "Launch script normally or with DBGp debugger?`n`nYes = Run normally`nNo = Run with DBGp (--debug=127.0.0.1:9000)`nCancel = Abort",
            "Run / Debug Script",
            3 + 32
        )
        if (ans = "Cancel") {
            return
        }
        useDbg := (ans = "No")
        if (useDbg && !EnsureRustAhkInstalled("DBGp Debugger", "run")) {
            return
        }
        UxPlayBeep("action", opts.mute)
        DashRunScript(ahkExe, src, opts.dialect, useDbg, "127.0.0.1:9000", false)
        txtFooter.Text := (useDbg ? "Debugging: " : "Running: ") src
    }
    btnRun.OnEvent("Click", OnRunScript)

    OnChooseEditor(*) {
        UxPlayBeep("tool", opts.mute)
        chosen := FileSelect(3, A_ProgramFiles, "Select default script editor (.exe)", "Executables (*.exe)")
        if (chosen = "") {
            return
        }
        UxWriteEditor(chosen)
        RefreshStatus()
        UxPlayBeep("toggle_on", opts.mute)
        txtFooter.Text := "Editor: " DashShortEditorName(chosen)
    }
    btnEditor.OnEvent("Click", OnChooseEditor)

    StartUacStatusPoll(action, prevAssoc, prevPath, prevShortcuts, targetScope) {
        if (uacPollFn) {
            try SetTimer(uacPollFn, 0)
        }
        ticks := 0
        PollUac() {
            ticks += 1
            RefreshStatus()
            changed := (InStr(action, "assoc-") && isAssocActive != prevAssoc)
                || (InStr(action, "path-") && isPathActive != prevPath)
                || (InStr(action, "shortcuts-") && isShortcutsActive != prevShortcuts)
            if (changed || ticks >= 30) {
                SetTimer(PollUac, 0)
                uacPollFn := ""
                if (changed) {
                    UxPlayBeep(InStr(action, "remove") ? "toggle_off" : "toggle_on", opts.mute)
                    txtFooter.Text := "Updated (" targetScope ")."
                }
            }
        }
        uacPollFn := PollUac
        SetTimer(PollUac, 500)
    }

    RunSysAction(action, targetScope := "") {
        if (InStr(action, "-add") && !EnsureRustAhkInstalled("System integration", "")) {
            return
        }
        useScope := (targetScope != "") ? targetScope : scope
        prevAssoc := isAssocActive
        prevPath := isPathActive
        prevShortcuts := isShortcutsActive
        try {
            msg := ExecuteDashAction(action, useScope, rootDir)
            if (msg = "elevated") {
                UxPlayBeep("action", opts.mute)
                txtFooter.Text := "Launched UAC prompt for " useScope " scope..."
                StartUacStatusPoll(action, prevAssoc, prevPath, prevShortcuts, useScope)
            } else {
                RefreshStatus()
                UxPlayBeep(InStr(action, "remove") ? "toggle_off" : "toggle_on", opts.mute)
                txtFooter.Text := msg
            }
        } catch as err {
            UxPlayBeep("error", opts.mute)
            MsgBox("Action failed:`n" err.Message, "ahk Toolbar", 16)
        }
    }
    btnAssocToggle.OnEvent("Click", (*) => RunSysAction(
        isAssocActive ? "assoc-remove" : "assoc-add",
        (isAssocActive && (assocActiveScope = "user" || assocActiveScope = "machine")) ? assocActiveScope : scope
    ))
    btnPathToggle.OnEvent("Click", (*) => RunSysAction(
        isPathActive ? "path-remove" : "path-add",
        (isPathActive && (pathActiveScope = "user" || pathActiveScope = "machine")) ? pathActiveScope : scope
    ))
    btnShortcutsToggle.OnEvent("Click", (*) => RunSysAction(
        isShortcutsActive ? "shortcuts-remove" : "shortcuts-add",
        (isShortcutsActive && (shortcutsActiveScope = "user" || shortcutsActiveScope = "machine")) ? shortcutsActiveScope : scope
    ))

    OnOpenFolder(*) {
        UxPlayBeep("action", opts.mute)
        Run('explorer.exe "' (DirExist(rootDir) ? rootDir : A_ScriptDir) '"')
    }
    btnFolder.OnEvent("Click", OnOpenFolder)

    OnOpenDocs(*) {
        UxPlayBeep("action", opts.mute)
        Run(UxDocsUrl())
    }

    OpenInstallModal(targetTag := "", autoStart := false, postAction := "", quietSuccess := false) {
        modalOpts := {
            silent: false,
            smoke: false,
            autoInstall: autoStart,
            quietSuccess: quietSuccess,
            scope: scope,
            dir: isInstalled ? rootDir : UxDefaultInstallDir(scope),
            tag: targetTag,
            addPath: true,
            associate: true,
            shortcuts: true,
            launchDash: false,
            noReg: opts.noReg,
            mute: opts.mute,
            theme: th.id
        }
        OnDone(res) {
            rootDir := res.dir
            scope := res.scope
            ahkExe := res.ahkExe
            ver := res.version
            if (postAction != "") {
                RebuildBar("Installed ahk v" res.version "!", postAction)
            } else {
                RebuildBar("Installed ahk v" res.version " to " res.dir)
            }
        }
        ShowInstallGui(modalOpts, g, OnDone)
    }

    OnCheckUpdates(*) {
        btnUpdate.Enabled := false
        txtFooter.Text := "Checking GitHub Releases..."
        try {
            tag := UxFetchLatestReleaseTag()
            latestVer := LTrim(tag, "vV")
            hasLocal := UxIsRustAhkExe(ahkExe) && ver != "" && ver != "unknown"
            cmp := hasLocal ? UxCompareVersions(ver, latestVer) : -1

            FinishUpdateCheck(playedAll := true) {
                btnUpdate.Enabled := true
                txtFooter.Text := "Update check complete."
                if (!hasLocal) {
                    ans := MsgBox("Latest Rust ahk release: " tag " (not installed yet).`n`nDownload and install now from GitHub Releases?", "ahk Updates", 4 + 64)
                    if (ans = "Yes") {
                        OpenInstallModal(tag, true)
                    }
                } else if (cmp < 0) {
                    ans := MsgBox("Update available: " tag " (installed: v" ver ").`n`nInstall/upgrade now from GitHub Releases?", "ahk Updates", 4 + 64)
                    if (ans = "Yes") {
                        OpenInstallModal(tag, true)
                    }
                } else {
                    MsgBox("You are up to date (installed: v" ver ", latest release: " tag ").", "ahk Updates", 64)
                }
            }

            if (opts.mute) {
                FinishUpdateCheck(false)
            } else {
                txtFooter.Text := "♫ Korobeiniki — " tag
                UxStartMelody(UxKorobeinikiNotes(), () => opts.mute, FinishUpdateCheck)
            }
        } catch as err {
            btnUpdate.Enabled := true
            UxPlayBeep("error", opts.mute)
            txtFooter.Text := "Update check failed."
            MsgBox("Failed to check updates:`n" err.Message, "ahk Updates", 16)
        }
    }
    btnUpdate.OnEvent("Click", OnCheckUpdates)

    OnInstallClick(*) {
        UxPlayBeep("action", opts.mute)
        OpenInstallModal()
    }
    btnInstall.OnEvent("Click", OnInstallClick)

    OnMcp(*) {
        if (!EnsureRustAhkInstalled("MCP Config", "mcp")) {
            return
        }
        UxPlayBeep("action", opts.mute)
        ShowMcpConfigDialog(ahkExe, g, (client) => (txtFooter.Text := "Copied " client " MCP config to clipboard."), opts)
    }

    OnDocsMenu(*) {
        UxPlayBeep("action", opts.mute)
        m := Menu()
        m.Add("online docs", OnOpenDocs)
        m.Add("mcp config...", OnMcp)
        m.Show()
    }
    btnDocs.OnEvent("Click", OnDocsMenu)

    OnUninstallClick(*) {
        UxPlayBeep("danger", opts.mute)
        uninstOpts := {
            silent: false,
            smoke: false,
            noReg: opts.noReg,
            autoUninstall: false,
            mute: opts.mute,
            dir: isInstalled ? rootDir : "",
            theme: th.id
        }
        RunUninstallMode(uninstOpts, g)
    }
    btnUninstall.OnEvent("Click", OnUninstallClick)

    ToggleBarVisibility(*) {
        if (barVisible && WinActive("ahk_id " g.Hwnd)) {
            g.Hide()
            barVisible := false
        } else {
            g.Show("w704 h" (expanded ? 168 : 56))
            try WinActivate("ahk_id " g.Hwnd)
            barVisible := true
        }
    }

    RegisterDashHotkeys(scMap) {
        UnregisterDashHotkeys()
        actionMap := Map(
            "toggle_bar", ToggleBarVisibility,
            "new_script", OnNewScript,
            "spy", OnSpy,
            "run_script", OnRunScript,
            "compile", OnCompile,
            "ahk_mcp", OnAhkMcp,
            "mcp_config", OnMcp,
            "docs", OnOpenDocs,
            "toggle_sys", ToggleDrawer,
            "next_theme", OnNextTheme,
            "theme_menu", OpenThemeMenu,
            "toggle_pin", TogglePin,
            "toggle_mute", OnToggleMute,
            "shortcuts_dlg", OpenShortcutsModal
        )
        seen := Map()
        for _, def in UxShortcutDefs() {
            hk := scMap.Has(def.id) ? Trim(scMap[def.id]) : ""
            if (hk = "" || !actionMap.Has(def.id)) {
                continue
            }
            norm := UxNormalizeHotkey(hk)
            if (norm = "" || seen.Has(norm)) {
                continue
            }
            seen[norm] := true
            if (def.global) {
                try HotIf()
            } else {
                try HotIfWinActive("ahk_id " g.Hwnd)
            }
            try {
                Hotkey(hk, actionMap[def.id], "On")
                registeredHotkeys.Push({ key: hk, global: def.global })
            }
        }
        try HotIf()
    }

    OpenShortcutsModal(*) {
        UxPlayBeep("action", opts.mute)
        UnregisterDashHotkeys()
        OnShortcutsSaved(newMap) {
            shortcutMap := newMap
            RebuildTooltips()
            RegisterDashHotkeys(shortcutMap)
            txtFooter.Text := "Shortcuts saved."
        }
        OnShortcutsClosed() {
            RegisterDashHotkeys(shortcutMap)
        }
        ShowShortcutsDialog(g, shortcutMap, OnShortcutsSaved, OnShortcutsClosed, opts)
    }
    btnKeys.OnEvent("Click", OpenShortcutsModal)

    OnCloseDash(*) {
        CleanupResources()
        ExitApp(0)
    }
    btnClose.OnEvent("Click", OnCloseDash)
    g.OnEvent("Close", OnCloseDash)
    g.OnEvent("Escape", OnCloseDash)

    if (opts.smoke) {
        CleanupResources()
        ExitApp(0)
    }
    showH := expanded ? 168 : 56
    if (state.x != "" && state.y != "") {
        g.Show("x" state.x " y" state.y " w704 h" showH)
    } else {
        g.Show("w704 h" showH " Center")
    }
    RegisterDashHotkeys(shortcutMap)
    if (state.HasOwnProp("postAction") && state.postAction != "") {
        pa := state.postAction
        if (pa = "spy") {
            SetTimer(OnSpy, -120)
        } else if (pa = "mcp") {
            SetTimer(OnMcp, -120)
        } else if (pa = "compile") {
            SetTimer(OnCompile, -120)
        } else if (pa = "run") {
            SetTimer(OnRunScript, -120)
        }
    }
}

; ============================================================================
; 6. ENTRYPOINT
; ============================================================================

Main() {
    opts := ParseArgs()
    rootDir := DashInstallRoot(opts.dir)
    scope := (opts.scope != "") ? opts.scope : DashActiveScope(rootDir)
    ahkExe := DashAhkExe(rootDir)
    ver := UxVersionOfExe(ahkExe)
    if (ver = "") {
        ver := UxVersion()
    }

    if (opts.uninstall) {
        RunUninstallMode(opts)
        return
    }
    if (opts.install) {
        if (opts.silent) {
            try {
                res := PerformInstall(opts)
                DashEmit("ahk Toolbar", "Installed ahk v" res.version " to " res.dir, true)
                ExitApp(0)
            } catch as err {
                FileAppend("Setup error: " err.Message "`n", "*")
                ExitApp(1)
            }
        }
        ShowInstallGui(opts)
        return
    }
    if (opts.help || opts.beep || opts.status || opts.hasSetEditor || opts.action != ""
        || opts.mcpConfig || opts.spy || opts.openFolder || opts.docs
        || opts.checkUpdate || opts.check || opts.compile || opts.run
        || (opts.newScript && opts.silent)) {
        RunDashCli(opts, rootDir, scope, ahkExe, ver)
        return
    }
    if (opts.newScript) {
        ShowNewScriptDialog("", "", opts.smoke, opts)
        return
    }
    ShowDashGui(opts, rootDir, scope, ahkExe, ver)
}

Main()

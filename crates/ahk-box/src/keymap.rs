//! Universal Linux keyboard layout resolution (`libxkbcommon.so.0` + built-in layouts).
//!
//! Translates Linux `evdev` keycodes (`KEY_*`) <-> Unicode characters in both
//! directions (`key_to_char` for `InputHook`/hotstrings, `char_to_key` for
//! `uinput` typing) for **any** XKB layout on Linux:
//!
//! 1. **Primary (all XKB layouts worldwide):** dynamically loads
//!    `libxkbcommon.so.0` via `dlopen` (zero build-time dependency) and queries
//!    `xkb_keymap_new_from_names` + `xkb_keymap_key_get_syms_by_level` +
//!    `xkb_keysym_to_utf32` for every `evdev` keycode `1..=248` across shift
//!    levels 0 (unshifted) and 1 (shifted).
//! 2. **Fallback (minimal/headless environments without `libxkbcommon`):**
//!    built-in keymaps covering `us`, `br` (ABNT2), `de` (QWERTZ), `fr`
//!    (AZERTY), `es`, `gb` (UK), `pt`, `it`, `dvorak`, and `colemak`.

use std::collections::BTreeMap;

/// Resolved bidirectional keymap between Linux `evdev` keycodes and characters.
#[derive(Clone, Debug)]
pub struct ActiveKeymap {
    pub layout: String,
    pub variant: String,
    evdev_to_char: BTreeMap<(u16, bool), char>,
    char_to_evdev: BTreeMap<char, (u16, bool)>,
}

impl Default for ActiveKeymap {
    fn default() -> Self {
        Self::for_spec("us", "")
    }
}

impl ActiveKeymap {
    /// Detect the active Linux session layout and build its keymap.
    ///
    /// Resolution order:
    /// 1. `AHK_KEYMAP` (e.g. `"de"`, `"fr"`, `"br"`, `"us(dvorak)"`, `"us(colemak)"`)
    /// 2. `XKB_DEFAULT_LAYOUT` + `XKB_DEFAULT_VARIANT`
    /// 3. `setxkbmap -query` (X11 / XWayland)
    /// 4. `localectl status` (systemd)
    /// 5. `"us"`
    pub fn detect() -> Self {
        let (layout, variant) = detect_layout_and_variant();
        Self::for_spec(&layout, &variant)
    }

    /// Parse a single spec string like `"fr"`, `"br"`, `"us(dvorak)"`, or
    /// `"de(nodeadkeys)"` and build its keymap.
    pub fn from_spec_str(spec: &str) -> Self {
        let (layout, variant) = parse_layout_spec(spec);
        Self::for_spec(&layout, &variant)
    }

    /// Build a keymap for an explicit `(layout, variant)` pair.
    pub fn for_spec(layout: &str, variant: &str) -> Self {
        let norm_layout = layout.trim().to_ascii_lowercase();
        let norm_variant = variant.trim().to_ascii_lowercase();
        let effective_layout = if norm_layout.is_empty() {
            "us".to_string()
        } else {
            norm_layout
        };

        // 1. Try universal `libxkbcommon.so.0` when present on Linux.
        #[cfg(target_os = "linux")]
        if let Some(km) = load_via_libxkbcommon(&effective_layout, &norm_variant) {
            return km;
        }

        // 2. Fallback to built-in tables (starts from US base + layout delta).
        build_builtin_keymap(&effective_layout, &norm_variant)
    }

    /// Translate an `evdev` keycode + shift state into its character.
    pub fn key_to_char(&self, code: u16, shifted: bool) -> Option<char> {
        self.evdev_to_char.get(&(code, shifted)).copied()
    }

    /// Translate a character into `(evdev_code, shifted)` for `uinput` typing.
    pub fn char_to_key(&self, ch: char) -> Option<(u16, bool)> {
        self.char_to_evdev.get(&ch).copied()
    }
}

/// Split `"us(dvorak),br"` into `("us", "dvorak")`.
pub fn parse_layout_spec(spec: &str) -> (String, String) {
    let first = spec.split(',').next().unwrap_or("").trim();
    if let Some((lay, rest)) = first.split_once('(') {
        let var = rest.trim_end_matches(')').trim();
        (lay.trim().to_ascii_lowercase(), var.to_ascii_lowercase())
    } else if let Some((lay, var)) = first.split_once(':') {
        (lay.trim().to_ascii_lowercase(), var.trim().to_ascii_lowercase())
    } else {
        (first.to_ascii_lowercase(), String::new())
    }
}

/// Detect `(layout, variant)` from environment and Linux session tools.
pub fn detect_layout_and_variant() -> (String, String) {
    if let Ok(val) = std::env::var("AHK_KEYMAP")
        && !val.trim().is_empty() {
            return parse_layout_spec(&val);
        }
    if let Ok(val) = std::env::var("XKB_DEFAULT_LAYOUT") {
        let (lay, mut var) = parse_layout_spec(&val);
        if var.is_empty()
            && let Ok(v) = std::env::var("XKB_DEFAULT_VARIANT") {
                var = v.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
            }
        if !lay.is_empty() {
            return (lay, var);
        }
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("DISPLAY").is_some()
            && let Ok(out) = std::process::Command::new("setxkbmap")
                .arg("-query")
                .output()
                && out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout);
                    if let Some(pair) = parse_setxkbmap_query(&text) {
                        return pair;
                    }
                }
        if let Ok(out) = std::process::Command::new("localectl")
            .arg("status")
            .output()
            && out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(pair) = parse_localectl_status(&text) {
                    return pair;
                }
            }
    }
    ("us".to_string(), String::new())
}

pub fn parse_setxkbmap_query(text: &str) -> Option<(String, String)> {
    let mut layout = String::new();
    let mut variant = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("layout:") {
            layout = rest.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
        } else if let Some(rest) = trimmed.strip_prefix("variant:") {
            variant = rest.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
        }
    }
    if layout.is_empty() {
        None
    } else {
        Some((layout, variant))
    }
}

pub fn parse_localectl_status(text: &str) -> Option<(String, String)> {
    let mut layout = String::new();
    let mut variant = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("X11 Layout:") {
            layout = rest.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
        } else if let Some(rest) = trimmed.strip_prefix("X11 Variant:") {
            variant = rest.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
        }
    }
    if layout.is_empty() {
        None
    } else {
        Some((layout, variant))
    }
}

// -- Dynamic `libxkbcommon.so.0` loader (universal XKB support) ----------------

#[cfg(target_os = "linux")]
fn load_via_libxkbcommon(layout: &str, variant: &str) -> Option<ActiveKeymap> {
    use std::ffi::{CString, c_char, c_int, c_uint, c_void};

    #[repr(C)]
    struct XkbRuleNames {
        rules: *const c_char,
        model: *const c_char,
        layout: *const c_char,
        variant: *const c_char,
        options: *const c_char,
    }

    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    use std::sync::OnceLock;
    const RTLD_LAZY: c_int = 1;
    static XKB: OnceLock<usize> = OnceLock::new();
    let handle = *XKB.get_or_init(|| unsafe { dlopen(c"libxkbcommon.so.0".as_ptr(), RTLD_LAZY) as usize })
        as *mut c_void;
    if handle.is_null() {
        return None;
    }

    let sym = |name: &std::ffi::CStr| -> Option<*mut c_void> {
        let p = unsafe { dlsym(handle, name.as_ptr()) };
        if p.is_null() { None } else { Some(p) }
    };

    let ctx_new: extern "C" fn(c_uint) -> *mut c_void =
        unsafe { std::mem::transmute(sym(c"xkb_context_new")?) };
    let ctx_unref: extern "C" fn(*mut c_void) =
        unsafe { std::mem::transmute(sym(c"xkb_context_unref")?) };
    let km_new: extern "C" fn(*mut c_void, *const XkbRuleNames, c_uint) -> *mut c_void =
        unsafe { std::mem::transmute(sym(c"xkb_keymap_new_from_names")?) };
    let km_unref: extern "C" fn(*mut c_void) =
        unsafe { std::mem::transmute(sym(c"xkb_keymap_unref")?) };
    let get_syms: extern "C" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        *mut *const u32,
    ) -> c_int = unsafe { std::mem::transmute(sym(c"xkb_keymap_key_get_syms_by_level")?) };
    let sym_to_utf32: extern "C" fn(u32) -> u32 =
        unsafe { std::mem::transmute(sym(c"xkb_keysym_to_utf32")?) };

    let c_layout = CString::new(layout).ok()?;
    let c_variant = if variant.is_empty() {
        None
    } else {
        CString::new(variant).ok()
    };

    let ctx = ctx_new(0);
    if ctx.is_null() {
        return None;
    }
    let names = XkbRuleNames {
        rules: std::ptr::null(),
        model: std::ptr::null(),
        layout: c_layout.as_ptr(),
        variant: c_variant
            .as_ref()
            .map(|c| c.as_ptr())
            .unwrap_or(std::ptr::null()),
        options: std::ptr::null(),
    };
    let keymap = km_new(ctx, &names, 0);
    if keymap.is_null() {
        ctx_unref(ctx);
        return None;
    }

    let mut evdev_to_char = BTreeMap::new();
    let mut char_to_evdev = BTreeMap::new();

    // XKB keycode = Linux evdev keycode + 8.
    for evdev in 1u16..=248u16 {
        let xkb_code = (evdev as u32) + 8;
        for (level, shifted) in [(0u32, false), (1u32, true)] {
            let mut syms_ptr: *const u32 = std::ptr::null();
            let count = get_syms(keymap, xkb_code, 0, level, &mut syms_ptr);
            if count == 1 && !syms_ptr.is_null() {
                let keysym = unsafe { *syms_ptr };
                let cp = sym_to_utf32(keysym);
                if (cp >= 0x20 || cp == 0x09)
                    && let Some(ch) = char::from_u32(cp) {
                        evdev_to_char.insert((evdev, shifted), ch);
                        char_to_evdev.entry(ch).or_insert((evdev, shifted));
                    }
            }
        }
    }

    km_unref(keymap);
    ctx_unref(ctx);

    if evdev_to_char.is_empty() {
        return None;
    }

    Some(ActiveKeymap {
        layout: layout.to_string(),
        variant: variant.to_string(),
        evdev_to_char,
        char_to_evdev,
    })
}

// -- Built-in keymap tables (fallback when `libxkbcommon.so.0` is absent) ------

const US_BASE: &[(u16, char, char)] = &[
    (2, '1', '!'),
    (3, '2', '@'),
    (4, '3', '#'),
    (5, '4', '$'),
    (6, '5', '%'),
    (7, '6', '^'),
    (8, '7', '&'),
    (9, '8', '*'),
    (10, '9', '('),
    (11, '0', ')'),
    (12, '-', '_'),
    (13, '=', '+'),
    (15, '\t', '\t'),
    (16, 'q', 'Q'),
    (17, 'w', 'W'),
    (18, 'e', 'E'),
    (19, 'r', 'R'),
    (20, 't', 'T'),
    (21, 'y', 'Y'),
    (22, 'u', 'U'),
    (23, 'i', 'I'),
    (24, 'o', 'O'),
    (25, 'p', 'P'),
    (26, '[', '{'),
    (27, ']', '}'),
    (30, 'a', 'A'),
    (31, 's', 'S'),
    (32, 'd', 'D'),
    (33, 'f', 'F'),
    (34, 'g', 'G'),
    (35, 'h', 'H'),
    (36, 'j', 'J'),
    (37, 'k', 'K'),
    (38, 'l', 'L'),
    (39, ';', ':'),
    (40, '\'', '"'),
    (41, '`', '~'),
    (43, '\\', '|'),
    (44, 'z', 'Z'),
    (45, 'x', 'X'),
    (46, 'c', 'C'),
    (47, 'v', 'V'),
    (48, 'b', 'B'),
    (49, 'n', 'N'),
    (50, 'm', 'M'),
    (51, ',', '<'),
    (52, '.', '>'),
    (53, '/', '?'),
    (57, ' ', ' '),
];

const BR_ABNT2_OVERRIDES: &[(u16, char, char)] = &[
    (26, '´', '`'),
    (27, '[', '{'),
    (39, 'ç', 'Ç'),
    (40, '~', '^'),
    (41, '\'', '"'),
    (43, ']', '}'),
    (53, ';', ':'),
    (86, '\\', '|'),
    (89, '/', '?'),
];

const DE_QWERTZ_OVERRIDES: &[(u16, char, char)] = &[
    (3, '2', '"'),
    (4, '3', '§'),
    (7, '6', '&'),
    (8, '7', '/'),
    (9, '8', '('),
    (10, '9', ')'),
    (11, '0', '='),
    (12, 'ß', '?'),
    (13, '´', '`'),
    (21, 'z', 'Z'),
    (26, 'ü', 'Ü'),
    (27, '+', '*'),
    (39, 'ö', 'Ö'),
    (40, 'ä', 'Ä'),
    (41, '^', '°'),
    (43, '#', '\''),
    (44, 'y', 'Y'),
    (51, ',', ';'),
    (52, '.', ':'),
    (53, '-', '_'),
    (86, '<', '>'),
];

const FR_AZERTY_OVERRIDES: &[(u16, char, char)] = &[
    (2, '&', '1'),
    (3, 'é', '2'),
    (4, '"', '3'),
    (5, '\'', '4'),
    (6, '(', '5'),
    (7, '-', '6'),
    (8, 'è', '7'),
    (9, '_', '8'),
    (10, 'ç', '9'),
    (11, 'à', '0'),
    (12, ')', '°'),
    (13, '=', '+'),
    (16, 'a', 'A'),
    (17, 'z', 'Z'),
    (26, '^', '¨'),
    (27, '$', '£'),
    (30, 'q', 'Q'),
    (39, 'm', 'M'),
    (40, 'ù', '%'),
    (41, '²', '~'),
    (43, '*', 'µ'),
    (44, 'w', 'W'),
    (50, ',', '?'),
    (51, ';', '.'),
    (52, ':', '/'),
    (53, '!', '§'),
    (86, '<', '>'),
];

const ES_OVERRIDES: &[(u16, char, char)] = &[
    (3, '2', '"'),
    (4, '3', '·'),
    (7, '6', '&'),
    (8, '7', '/'),
    (9, '8', '('),
    (10, '9', ')'),
    (11, '0', '='),
    (12, '\'', '?'),
    (13, '¡', '¿'),
    (26, '`', '^'),
    (27, '+', '*'),
    (39, 'ñ', 'Ñ'),
    (40, '´', '¨'),
    (41, 'º', 'ª'),
    (43, 'ç', 'Ç'),
    (51, ',', ';'),
    (52, '.', ':'),
    (53, '-', '_'),
    (86, '<', '>'),
];

const GB_UK_OVERRIDES: &[(u16, char, char)] = &[
    (3, '2', '"'),
    (4, '3', '£'),
    (40, '\'', '@'),
    (41, '`', '¬'),
    (43, '#', '~'),
    (86, '\\', '|'),
];

const PT_OVERRIDES: &[(u16, char, char)] = &[
    (3, '2', '"'),
    (4, '3', '#'),
    (7, '6', '&'),
    (8, '7', '/'),
    (9, '8', '('),
    (10, '9', ')'),
    (11, '0', '='),
    (12, '\'', '?'),
    (13, '«', '»'),
    (26, '+', '*'),
    (27, '´', '`'),
    (39, 'ç', 'Ç'),
    (40, 'º', 'ª'),
    (41, '\\', '|'),
    (43, '~', '^'),
    (51, ',', ';'),
    (52, '.', ':'),
    (53, '-', '_'),
    (86, '<', '>'),
];

const IT_OVERRIDES: &[(u16, char, char)] = &[
    (3, '2', '"'),
    (4, '3', '£'),
    (7, '6', '&'),
    (8, '7', '/'),
    (9, '8', '('),
    (10, '9', ')'),
    (11, '0', '='),
    (12, '\'', '?'),
    (13, 'ì', '^'),
    (26, 'è', 'é'),
    (27, '+', '*'),
    (39, 'ò', 'ç'),
    (40, 'à', '°'),
    (41, '\\', '|'),
    (43, 'ù', '§'),
    (51, ',', ';'),
    (52, '.', ':'),
    (53, '-', '_'),
    (86, '<', '>'),
];

const DVORAK_OVERRIDES: &[(u16, char, char)] = &[
    (12, '[', '{'),
    (13, ']', '}'),
    (16, '\'', '"'),
    (17, ',', '<'),
    (18, '.', '>'),
    (19, 'p', 'P'),
    (20, 'y', 'Y'),
    (21, 'f', 'F'),
    (22, 'g', 'G'),
    (23, 'c', 'C'),
    (24, 'r', 'R'),
    (25, 'l', 'L'),
    (26, '/', '?'),
    (27, '=', '+'),
    (30, 'a', 'A'),
    (31, 'o', 'O'),
    (32, 'e', 'E'),
    (33, 'u', 'U'),
    (34, 'i', 'I'),
    (35, 'd', 'D'),
    (36, 'h', 'H'),
    (37, 't', 'T'),
    (38, 'n', 'N'),
    (39, 's', 'S'),
    (40, '-', '_'),
    (44, ';', ':'),
    (45, 'q', 'Q'),
    (46, 'j', 'J'),
    (47, 'k', 'K'),
    (48, 'x', 'X'),
    (49, 'b', 'B'),
    (50, 'm', 'M'),
    (51, 'w', 'W'),
    (52, 'v', 'V'),
    (53, 'z', 'Z'),
];

const COLEMAK_OVERRIDES: &[(u16, char, char)] = &[
    (18, 'f', 'F'),
    (19, 'p', 'P'),
    (20, 'g', 'G'),
    (21, 'j', 'J'),
    (22, 'l', 'L'),
    (23, 'u', 'U'),
    (24, 'y', 'Y'),
    (25, ';', ':'),
    (31, 'r', 'R'),
    (32, 's', 'S'),
    (33, 't', 'T'),
    (34, 'd', 'D'),
    (36, 'n', 'N'),
    (37, 'e', 'E'),
    (38, 'i', 'I'),
    (39, 'o', 'O'),
    (49, 'k', 'K'),
];

fn build_builtin_keymap(layout: &str, variant: &str) -> ActiveKeymap {
    let mut table: BTreeMap<u16, (char, char)> = BTreeMap::new();
    for &(code, unshifted, shifted) in US_BASE {
        table.insert(code, (unshifted, shifted));
    }

    let overrides: &[(u16, char, char)] = match (layout, variant) {
        (_, "dvorak") | ("dvorak", _) => DVORAK_OVERRIDES,
        (_, "colemak") | ("colemak", _) => COLEMAK_OVERRIDES,
        ("br" | "abnt2" | "pt-br" | "pt_br" | "br-abnt2", _) => BR_ABNT2_OVERRIDES,
        ("de" | "at" | "ch", _) => DE_QWERTZ_OVERRIDES,
        ("fr" | "be", _) => FR_AZERTY_OVERRIDES,
        ("es" | "latam", _) => ES_OVERRIDES,
        ("gb" | "uk", _) => GB_UK_OVERRIDES,
        ("pt", _) => PT_OVERRIDES,
        ("it", _) => IT_OVERRIDES,
        _ => &[],
    };
    for &(code, unshifted, shifted) in overrides {
        table.insert(code, (unshifted, shifted));
    }

    let mut evdev_to_char = BTreeMap::new();
    let mut char_to_evdev = BTreeMap::new();
    for (code, (unshifted, shifted)) in table {
        evdev_to_char.insert((code, false), unshifted);
        evdev_to_char.insert((code, true), shifted);
        char_to_evdev.entry(unshifted).or_insert((code, false));
        char_to_evdev.entry(shifted).or_insert((code, true));
    }

    ActiveKeymap {
        layout: layout.to_string(),
        variant: variant.to_string(),
        evdev_to_char,
        char_to_evdev,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_multiple_international_and_ergonomic_layouts() {
        // German QWERTZ: Z and Y swapped, ü/ö/ä/ß
        let de = ActiveKeymap::for_spec("de", "");
        assert_eq!(de.key_to_char(21, false), Some('z'));
        assert_eq!(de.key_to_char(44, false), Some('y'));
        assert_eq!(de.key_to_char(12, false), Some('ß'));
        assert_eq!(de.char_to_key('ö'), Some((39, false)));

        // French AZERTY: A/Q, Z/W swapped, é/è/ç/à
        let fr = ActiveKeymap::for_spec("fr", "");
        assert_eq!(fr.key_to_char(16, false), Some('a'));
        assert_eq!(fr.key_to_char(30, false), Some('q'));
        assert_eq!(fr.key_to_char(39, false), Some('m'));
        assert_eq!(fr.char_to_key('é'), Some((3, false)));

        // Spanish: ñ/Ñ, ¡/¿
        let es = ActiveKeymap::for_spec("es", "");
        assert_eq!(es.key_to_char(39, false), Some('ñ'));
        assert_eq!(es.key_to_char(39, true), Some('Ñ'));
        assert_eq!(es.char_to_key('¿'), Some((13, true)));

        // UK (GB): £ on Shift+3, " on Shift+2
        let gb = ActiveKeymap::for_spec("gb", "");
        assert_eq!(gb.key_to_char(4, true), Some('£'));
        assert_eq!(gb.char_to_key('£'), Some((4, true)));

        // Brazilian ABNT2: ç/Ç, / on key 89
        let br = ActiveKeymap::for_spec("br", "");
        assert_eq!(br.key_to_char(39, false), Some('ç'));
        assert_eq!(br.char_to_key('?'), Some((89, true)));

        // Dvorak & Colemak via `layout(variant)` spec
        let dv = ActiveKeymap::from_spec_str("us(dvorak)");
        assert_eq!(dv.key_to_char(32, false), Some('e'));
        assert_eq!(dv.key_to_char(33, false), Some('u'));

        let cm = ActiveKeymap::from_spec_str("us(colemak)");
        assert_eq!(cm.key_to_char(18, false), Some('f'));
        assert_eq!(cm.key_to_char(36, false), Some('n'));
    }

    #[test]
    fn parses_setxkbmap_and_localectl_outputs() {
        let xkb = "rules:      evdev\nmodel:      pc105\nlayout:     de,us\nvariant:    nodeadkeys,\n";
        assert_eq!(
            parse_setxkbmap_query(xkb),
            Some(("de".to_string(), "nodeadkeys".to_string()))
        );
        let lc = "   System Locale: LANG=fr_FR.UTF-8\n       VC Keymap: fr\n      X11 Layout: fr\n     X11 Variant: oss\n";
        assert_eq!(
            parse_localectl_status(lc),
            Some(("fr".to_string(), "oss".to_string()))
        );
    }
}

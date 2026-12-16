//! The hotkeys of the script.
//!
//! The script registers the hotkeys it wants, and the runtime runs the
//! function of the one that was pressed. The desktop owns the watching of
//! the keyboard: the runtime asks it, between the statements of the
//! script, which hotkey was pressed, and the desktop answers with the
//! name of the hotkey it was given.
//!
//! The spelling of a hotkey is v2's: `^!+` for the modifiers, the name of
//! the key and the `Up` at the end. The cases at the end of this file pin
//! it, and the messages of the failures are the ones of v2.0.19, measured
//! on the binary.
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::ast::Node;
use crate::desktop::WindowAnswer;
use crate::keys;
use crate::runtime::{Route, Runtime, RuntimeError, RuntimeFailure, Value};

/// The name of the environment variable that says which device to watch.
///
/// The device of the keyboard is found by itself when the variable is not
/// set: the box has one physical keyboard, and the devices of the machine
/// say which one it is. The variable is there for the measurement: a
/// script that types with `Send` fires its own hotkey when the watcher
/// reads the device that the box writes.
pub const DEVICE_VARIABLE: &str = "AHK_HOTKEY_DEVICE";

/// Whether the options of a hotstring are the ones of the v2.
///
/// Measured on the binary of the v2.0.33: the options of a hotstring are
/// the `*`, the `?`, the `B`, the `C`, the `O`, the `R`, the `T`, the `X`
/// and the `Z`, each of them with a `0` or a `1` after it; the `K` and the
/// `P` with a number, that may have a sign; and the `S` with an `I`, an
/// `E`, a `P`, a `0` or a `1`. A space and a tab are ignored. The scan
/// stops at a colon, and an option that is not one of them is refused with
/// "Invalid option." and the text that is from it to the end of the options.
///
/// The v2.0.31 ignored an option that it does not know, and the v2.0.33
/// refuses it at the load.
pub(crate) fn the_options_of_a_hotstring_are_valid(options: &str) -> Result<(), String> {
    let chars: Vec<char> = options.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let letter = chars[index];
        if letter == ':' {
            break; // the options of a hotstring end at the colon.
        }
        let upper = letter.to_ascii_uppercase();
        if "*?BCORTXZ".contains(upper) {
            index += 1;
            if index < chars.len() && (chars[index] == '0' || chars[index] == '1') {
                index += 1;
            }
            continue;
        }
        match upper {
            ' ' | '\t' => index += 1,
            'K' | 'P' => {
                let mut at = index + 1;
                if at + 1 < chars.len()
                    && (chars[at] == '-' || chars[at] == '+')
                    && chars[at + 1].is_ascii_digit()
                {
                    at += 1; // the sign goes with the number.
                }
                while at < chars.len() && chars[at].is_ascii_digit() {
                    at += 1;
                }
                index = at;
            }
            'S' => {
                let mut at = index + 1;
                if at < chars.len() {
                    let sub = chars[at].to_ascii_uppercase();
                    if sub == 'I' || sub == 'E' || sub == 'P' || sub == '0' || sub == '1' {
                        at += 1;
                    }
                }
                index = at;
            }
            _ => return Err(chars[index..].iter().collect()),
        }
    }
    Ok(())
}

/// What an entry of the registry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A hotkey: a key the script watches for.
    Hotkey,
    /// A hotstring: a text the script watches for.
    Hotstring,
    /// The state that the hotkeys of the script share.
    ///
    /// The entry is not a hotkey: it is there so that a script that sets a
    /// condition before it has a hotkey keeps the condition.
    State,
}

/// A hotkey of the script.
#[derive(Debug, Clone)]
pub struct Hotkey {
    /// The name of the hotkey, as the script spelled it.
    pub name: String,
    /// The function the hotkey runs.
    pub function: String,
    /// Whether the hotkey is on.
    pub enabled: bool,
    /// What the entry is.
    pub kind: Kind,
    /// The line the hotkey was registered on.
    pub line: u32,
    /// The object of the class, which the callback receives.
    pub object: Option<Value>,
    /// The state the hotkeys of the script share.
    pub shared: Rc<RefCell<Shared>>,
    /// The condition of the hotkey, set by `HotIf`.
    pub condition: Option<Condition>,
    /// The callable of the condition, when the script set it with `HotIf`.
    pub condition_value: Option<Value>,
    /// Whether the callback of the hotkey takes the name of it.
    ///
    /// The callback of v2 always receives the name of the hotkey, and a
    /// callback that cannot take it is refused. The tree serves the two:
    /// a callback that takes nothing runs without the name.
    pub takes_name: bool,
    /// The action of a hotkey of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// v1 writes a hotkey in a line of its own, and the action of it is the
    /// label that comes after the line, or the command that the line
    /// carries. The action is the body of the hotkey, and it runs with the
    /// scope of the script.
    pub body: Option<Vec<Node>>,
    /// Whether the action of the hotkey is the name of a label.
    ///
    /// Read in the CHM of the v1.1.37.02 (`Hotkey.htm`) and measured on
    /// the binary of AutoHotkey v1.1.37.02: the second parameter of the
    /// `Hotkey` command of the v1 is the name of a label of the script,
    /// and the contents of the label run when the hotkey is pressed. The
    /// name may be written after the command that registered the hotkey,
    /// and so it is resolved when the hotkey fires and not when it is
    /// registered.
    pub action_is_a_label: bool,
    /// Optional replacement text for auto-replace hotstrings (`::btw::by the way`).
    pub replacement: Option<String>,
    /// Hotstrings options string (`"B0"`, `"C"`, `"?"`, `"*"`).
    pub hotstring_options: String,
    /// Optional callable object (`BoundFunc` or user `Call` object) for `Hotkey(...)`.
    pub callback: Option<Value>,
}

/// The hotkey that is registered: what the script asked for.
pub struct Shape {
    /// Whether it is a hotkey or a hotstring.
    pub kind: Kind,
    /// The name of it, as the script spelled it.
    pub name: String,
    /// The function it runs.
    pub function: String,
    /// Whether the callback takes the name of it.
    pub takes_name: bool,
    /// The options of it.
    pub options: String,
    /// The object of the class, which the callback receives.
    pub object: Option<Value>,
    /// Optional callable object (`BoundFunc` or user `Call` object).
    pub callback: Option<Value>,
}

/// The state the hotkeys of one script share.
///
/// The runtime has one registry of hotkeys and no room for anything else,
/// so the state that is not of one hotkey -- the hotkey that ran last, the
/// condition of the next one -- lives in the registry, and every entry
/// holds the same state.
#[derive(Debug, Default)]
pub struct Shared {
    /// The hotkey that ran last, and when it ran.
    pub prior: Option<(String, u64)>,
    /// The hotkey that is running, and when it started.
    pub current: Option<(String, u64)>,
    /// The condition of the next hotkey, set by `HotIf`.
    pub condition: Option<Condition>,
    /// The callable that the script handed to `HotIf`, when the condition
    /// is a function of the script.
    ///
    /// Measured on the binary of v2.1-alpha.39: the v2.1 keeps the object of
    /// the condition and not the name of it -- `A_HotIf` answers the
    /// function, and a call of `HotIf` answers the function that was in
    /// force before it. A condition that is not a function has no object
    /// here, and it is named by the text of it.
    pub condition_value: Option<Value>,
    /// `#HotIf <expr>` directives parsed in the current script, for `HotIf("expr")`.
    pub known_hotifs: Vec<(String, Node)>,
}

/// The condition of a hotkey.
///
/// `HotIf` sets the condition of the next hotkey that is registered, and
/// the window variants of it ask about a window. The question of a window
/// is asked when the hotkey is pressed, and not when the condition is
/// set: that is the way v2 does it, and the way a script that watches a
/// window expects it.
#[derive(Debug, Clone)]
pub enum Condition {
    /// The text of a condition, the way AHK writes it.
    ///
    /// The tree keeps the condition of a hotkey in one of the five forms it
    /// understands, and this is the text of it: the name of the function, or
    /// the window with the `WinActive` and the `WinExist` of v2.
    /// A function of the script: it is called when the hotkey is pressed.
    Function(String),
    /// The window with this title has to be the active one.
    WindowActive(String),
    /// The window with this title has to be there.
    WindowExists(String),
    /// The window with this title has not to be the active one.
    WindowNotActive(String),
    /// The window with this title has not to be there.
    WindowNotExist(String),
    /// An expression: it is evaluated when the hotkey is pressed, and
    /// the hotkey runs when the answer is true. The text is kept the way
    /// the script wrote it, for the `A_HotIf` that names it.
    Expression { node: Node, text: String },
}
pub(crate) fn the_text_of_a_condition(condition: &Condition) -> String {
    match condition {
        Condition::Function(name) => name.clone(),
        Condition::WindowActive(title) => format!("WinActive(\"{}\")", title),
        Condition::WindowExists(title) => format!("WinExist(\"{}\")", title),
        Condition::WindowNotActive(title) => format!("!WinActive(\"{}\")", title),
        Condition::WindowNotExist(title) => format!("!WinExist(\"{}\")", title),
        Condition::Expression { text, .. } => text.clone(),
    }
}

/// The spelling of a hotkey: what the script wrote.
#[derive(Debug, Clone)]
pub struct Spec {
    /// The modifiers that have to be down, by the name the runtime uses.
    pub modifiers: Vec<String>,
    /// The name of the key.
    pub key: String,
    /// The code of the key, the way the events of the machine carry it.
    pub code: u16,
    /// Whether the hotkey is the key coming up.
    pub up: bool,
    /// Whether the hotkey fires in the middle of a word / passes the key through (`~`).
    pub tilde: bool,
    /// Whether the hotkey fires for any combination of the modifiers (`*`).
    pub custom: bool,
    /// Whether the `$` prefix forces the keyboard hook instead of OS hotkey registration.
    pub use_hook: bool,
    /// The name of the other key, when the spelling is a custom combination.
    ///
    /// Measured on the binary of the v2.0.33: the spelling of a custom
    /// combination is two key names with an `&` between them, and the action
    /// of the hotkey runs when the second key is pressed while the first is
    /// held.
    pub combination: Option<String>,
}

/// The two keys of a custom combination, when the spelling is one.
///
/// Measured on the binary of the v2.0.33: the spelling of a custom
/// combination is two key names with an `&` between them, and the spaces
/// around the `&` are free: the `a & b` is one hotkey, and the `&` alone is
/// the hotkey of the modifier that is held. Three keys are not one hotkey:
/// the `a & b & c` is refused with "Unexpected ":"".
pub(crate) fn the_two_keys_of_a_combination(spec: &str) -> Option<(String, String)> {    let mut parts = spec.split('&');
    let first = parts.next()?.trim().to_string();
    let second = parts.next()?.trim().to_string();
    if parts.next().is_some() {
        // Three keys are not one hotkey.
        return None;
    }
    if first.is_empty() && second.is_empty() {
        // The `&` alone is the hotkey of the modifier that is held.
        return Some((first, second));
    }
    if first.is_empty() || second.is_empty() {
        return None;
    }
    // The two parts are the names of the two keys: they hold no space.
    if first.split_whitespace().count() > 1 || second.split_whitespace().count() > 1 {
        return None;
    }
    Some((first, second))
}

/// The name of a key, with the escapes of the dialect applied.
///
/// Measured on the binary of the v2.0.33: the backtick of the name of a
/// hotkey is the escape of the character that follows it, the same way it
/// is in a text: the "`;" is the semicolon key, and the "`a" is the key "a".
fn the_escaped_name(name: &str) -> String {
    let mut result = String::new();
    let mut characters = name.chars();
    while let Some(character) = characters.next() {
        if character == '`' {
            match characters.next() {
                Some(next) => result.push(next),
                None => result.push('`'),
            }
            continue;
        }
        result.push(character);
    }
    result
}

/// The spelling of a hotkey.
///
/// Measured on the binary of v2.0.19: `^` is the control,
/// `!` the alt, `+` the shift and `#` the windows key, `<` and `>` say
/// which side of the key, `~` and `*` are the two prefixes, and the ` Up`
/// at the end is the key coming up. A name that is not a key is refused
/// with "Invalid key name.", and a spelling that is not one key with
/// "Invalid hotkey.".
///
/// The `single_character_is_a_key` is the question of the dialect: the v2
/// takes any single character as the name of a key at the load, and the v1
/// refuses the name that is not a key.
pub fn parse(spec: &str, single_character_is_a_key: bool) -> Result<Spec, String> {
    let mut modifiers: Vec<String> = Vec::new();
    let mut tilde = false;
    let mut custom = false;
    let mut use_hook = false;
    let mut rest = spec;
    // The prefixes and the modifiers are at the front.
    let mut marks: Vec<char> = Vec::new();
    while let Some(first) = rest.chars().next() {
        match first {
            '~' if modifiers.is_empty() && !tilde => {
                tilde = true;
                rest = &rest[1..];
            }
            '*' if modifiers.is_empty() && !custom => {
                custom = true;
                rest = &rest[1..];
            }
            // The `$` prefix forces the keyboard hook so synthetic `Send` events
            // do not self-trigger the hotkey.
            '$' if modifiers.is_empty() => {
                use_hook = true;
                rest = &rest[1..];
            }
            '<' | '>' => {
                marks.push(first);
                rest = &rest[1..];
            }
            '^' | '!' | '+' | '#' => {
                marks.push(first);
                rest = &rest[1..];
            }
            _ => break,
        }
    }
    for (index, mark) in marks.iter().enumerate() {
        if !matches!(mark, '^' | '!' | '+' | '#') {
            continue;
        }
        let left = index > 0 && marks[index - 1] == '<';
        let right = (index > 0 && marks[index - 1] == '>')
            || (index + 1 < marks.len() && marks[index + 1] == '>');
        for name in sides(*mark, left, right) {
            modifiers.push(name);
        }
    }
    // The ` Up` at the end is the key coming up. v2 has no ` Down`: the
    // spelling is refused with "Invalid hotkey.".
    let mut up = false;
    if rest.len() > 3
        && rest.as_bytes()[rest.len() - 3..].eq_ignore_ascii_case(b" up")
        && !rest[..rest.len() - 3].trim_end().ends_with('&')
    {
        up = true;
        rest = &rest[..rest.len() - 3];
    }
    // A lone modifier is the key itself: `^` is the control key.
    if rest.is_empty() {
        let Some(modifier) = modifiers.pop() else {
            // Measured on the binary of the v2.0.33: a name of one character
            // is the name of a key, whatever the character is, and the
            // prefixes of the spelling are not read when the name is one
            // character: the `*::` is the key "*" and not the wildcard, and
            // the `$::` is the key "$" and not the mark of the hook.
            return the_key_of_a_single_character(spec, single_character_is_a_key);
        };
        if modifiers.is_empty() {
            let code =
                keys::resolve_name(&modifier).map_err(|_| "Invalid key name.".to_string())?;
            return Ok(Spec {
                modifiers,
                key: modifier,
                code,
                up,
                tilde,
                custom,
                use_hook,
                combination: None,
            });
        }
        if let Some(&last_char) = marks.last()
            && matches!(last_char, '^' | '!' | '+' | '#' | '<' | '>')
        {
            let key = last_char.to_string();
            let code = keys::resolve_name(&key).unwrap_or(0);
            return Ok(Spec {
                modifiers,
                key,
                code,
                up,
                tilde,
                custom,
                use_hook,
                combination: None,
            });
        }
        return Err("Invalid key name.".to_string());
    }
    // Measured on the binary of the v2.0.33: the spelling of a custom
    // combination is two key names with an `&` between them. The modifier
    // prefixes are refused (`^a & b`), but the tilde, the wildcard and the
    // hook mark are spellings of the combination itself (`~a & b`).
    if let Some((prefix, suffix)) = the_two_keys_of_a_combination(rest) {
        if !modifiers.is_empty() || custom {
            return Err("Invalid hotkey.".to_string());
        }
        if prefix.is_empty() {
            // The `&` alone is the hotkey of the modifier that is held, and
            // it watches no key of its own.
            return Ok(Spec {
                modifiers,
                key: String::new(),
                code: 0,
                up,
                tilde,
                custom,
                use_hook,
                combination: Some(prefix),
            });
        }
        let suffix = the_escaped_name(&suffix);
        let code = match keys::resolve_name(&suffix) {
            Ok(code) => code,
            Err(_) if single_character_is_a_key && suffix.chars().count() == 1 => 0,
            Err(_) => return Err("Invalid key name.".to_string()),
        };
        return Ok(Spec {
            modifiers,
            key: suffix,
            code,
            up,
            tilde,
            custom,
            use_hook,
            combination: Some(prefix),
        });
    }
    if rest.contains(' ') {
        return Err("Invalid hotkey.".to_string());
    }
    let rest = the_escaped_name(rest);
    // Measured on the binary of the v2.0.33: at the load, a name of one
    // character is the name of a key, whatever the character is: the `{::`,
    // the `(::`, the `?::` and the `|::` are hotkeys that the official
    // loads, and it only warns when the key cannot be registered on the
    // keyboard of the machine. The upstream says the same in its
    // `TextToKey`: "Any single character except '\0' can be a key name."
    let code = match keys::resolve_name(&rest) {
        Ok(code) => code,
        Err(_) if single_character_is_a_key && rest.chars().count() == 1 => 0,
        Err(_) => return Err("Invalid key name.".to_string()),
    };
    Ok(Spec {
        modifiers,
        key: rest.to_string(),
        code,
        up,
        tilde,
        custom,
        use_hook,
        combination: None,
    })
}

/// The key of a name that is one character.
///
/// Measured on the binary of the v2.0.33: at the load, a name of one
/// character is the name of a key, whatever the character is. The upstream
/// says the same in its `TextToKey`: "Any single character except '\0' can
/// be a key name."
///
/// The v1 refuses the name that is not a key: the `{::` is "Invalid key
/// name.".
fn the_key_of_a_single_character(spec: &str, single_character_is_a_key: bool) -> Result<Spec, String> {
    if !single_character_is_a_key {
        return Err("Invalid key name.".to_string());
    }
    let key = the_escaped_name(spec);
    if key.chars().count() != 1 {
        return Err("Invalid key name.".to_string());
    }
    let code = keys::resolve_name(&key).unwrap_or(0);
    Ok(Spec {
        modifiers: Vec::new(),
        key,
        code,
        up: false,
        tilde: false,
        custom: false,
        use_hook: false,
        combination: None,
    })
}

/// The names of the modifier, by the side of the key it is on.
///
/// The runtime names the four modifiers `ctrl`, `alt`, `shift` and `win`,
/// and the right ones have an `r` in front of them.
fn sides(marker: char, left: bool, right: bool) -> Vec<String> {
    let (name, right_name) = match marker {
        '^' => ("ctrl", "rctrl"),
        '!' => ("alt", "ralt"),
        '+' => ("shift", "rshift"),
        _ => ("win", "rwin"),
    };
    match (left, right) {
        (true, true) => vec![name.to_string(), right_name.to_string()],
        (true, false) => vec![name.to_string()],
        (false, true) => vec![right_name.to_string()],
        (false, false) => vec![name.to_string()],
    }
}

/// Parse a hotstring spelling into `(options, trigger_text)`.
///
/// Accepts:
/// - `:btw:` or `~a~` (matching non-alphanumeric delimiters -> `("", "btw")`)
/// - `:C:BTW:` or `:*?:btw:` (colon-wrapped with options -> `("C", "BTW")`)
/// - `::btw` or `:C:btw` (standard AHK v2 `Hotstring(":opts:trigger", ...)`)
pub fn parse_hotstring(name: &str) -> Option<(String, String)> {
    let mut chars = name.chars();
    let first = chars.next()?;
    if first.is_alphanumeric() {
        return None;
    }
    let count = name.chars().count();
    if count < 3 {
        return None;
    }
    let last = name.chars().last()?;
    if first == ':' {
        let rest = &name[1..];
        if last == ':' {
            let inner = &rest[..rest.len() - 1];
            if let Some((opts, trigger)) = inner.split_once(':')
                && !trigger.is_empty()
            {
                return Some((opts.to_string(), trigger.to_string()));
            }
            if !inner.is_empty() {
                return Some((String::new(), inner.to_string()));
            }
            return None;
        }
        if let Some((opts, trigger)) = rest.split_once(':')
            && !trigger.is_empty()
        {
            return Some((opts.to_string(), trigger.to_string()));
        }
        return None;
    }
    if first != last {
        return None;
    }
    let inner: String = name.chars().skip(1).take(count - 2).collect();
    if inner.is_empty() {
        None
    } else {
        Some((String::new(), inner))
    }
}

/// The characters that end a hotstring.
///
/// Read on the page of the hotstrings of the v2.0.33: a hotstring fires when
/// an ending character is typed after its trigger, unless the option `*` is
/// written. The characters are the ones of the page: `-()[]{}':;"/\,.?!`,
/// the space, the tab and the line break.
pub fn is_an_ending_character(character: char) -> bool {
    matches!(
        character,
        '-' | '(' | ')'
            | '['
            | ']'
            | '{'
            | '}'
            | '\''
            | ':'
            | ';'
            | '"'
            | '/'
            | '\\'
            | ','
            | '.'
            | '?'
            | '!'
            | ' '
            | '\t'
            | '\n'
            | '\r'
    )
}

/// The trigger of the name the desktop gave for a hotstring, and whether an
/// ending character came with it.
///
/// The desktop answers the text that was typed: the trigger, and the
/// ending character after it when the ending character is what fired the
/// hotstring.
/// The abbreviation that was typed, and the ending character that fired the
/// hotstring after it, read from what the desktop named.
///
/// The options of the hotstring say how to read the text: a hotstring that
/// needs no ending character (`*`) is named by its abbreviation alone -- an
/// abbreviation may end with a character that is an ending one, `:)` among
/// the smileys -- and the others are named by the abbreviation and the
/// ending character.
fn the_parts_of_the_fired<'a>(fired: &'a str, options: &str) -> (&'a str, Option<char>) {
    if hotstring_fires_without_an_end(options) {
        return (fired, None);
    }
    match fired.chars().next_back() {
        Some(last) if is_an_ending_character(last) => {
            (fired.strip_suffix(last).unwrap_or(fired), Some(last))
        }
        _ => (fired, None),
    }
}

/// The options of a hotstring entry: the ones the `Hotstring` of the script
/// gave, and the ones of its name otherwise.
fn the_options_of_the_hotstring(entry: &Hotkey) -> String {
    if !entry.hotstring_options.is_empty() {
        return entry.hotstring_options.clone();
    }
    parse_hotstring(&entry.name)
        .map(|(opts, _)| opts)
        .unwrap_or_default()
}

/// Whether the options of a hotstring make it fire with no ending character.
pub fn hotstring_fires_without_an_end(options: &str) -> bool {
    let bytes = options.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at].to_ascii_uppercase() {
            b'*' => {
                if bytes.get(at + 1) == Some(&b'0') {
                    return false;
                }
                return true;
            }
            b'B' | b'C' | b'K' | b'O' | b'P' | b'S' | b'X' | b'Z' => {
                at += if bytes.get(at + 1).is_some_and(|next| next.is_ascii_digit()) {
                    2
                } else {
                    1
                };
            }
            _ => at += 1,
        }
    }
    false
}

/// Whether the options of a hotstring omit the ending character.
pub fn hotstring_omits_the_end(options: &str) -> bool {
    let upper = options.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    (0..bytes.len()).any(|at| bytes[at] == b'O' && bytes.get(at + 1) != Some(&b'0'))
}

/// Parse a declarative hotstring line (`::btw::by the way`, `:*:btw::by the way`,
/// `:C:BTW::By The Way`, `:B0:foo::bar`) into `(options, trigger, replacement)`.
pub fn parse_hotstring_definition(line: &str) -> Option<(String, String, String)> {
    let whole = line.trim_end_matches('\r');
    let first_line = whole.split('\n').next().unwrap_or(whole);
    let (options, after) = if let Some(rest) = whole.strip_prefix("::") {
        (String::new(), rest)
    } else if whole.starts_with(':') {
        let rest_first = &first_line[1..];
        let colon = rest_first.find(':')?;
        let opts = &rest_first[..colon];
        if the_options_of_a_hotstring_are_valid(opts).is_err() {
            return None;
        }
        (opts.to_string(), &whole[1 + colon + 1..])
    } else {
        return None;
    };
    let at = after.find("::")?;
    let trigger = &after[..at];
    if trigger.is_empty() {
        return None;
    }
    let replacement = &after[at + 2..];
    Some((options, trigger.to_string(), replacement.to_string()))
}

/// Whether hotstring options disable automatic backspacing (`B0`).
pub fn hotstring_disables_backspace(options: &str) -> bool {
    let upper = options.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'B' && bytes.get(i + 1) == Some(&b'0') {
            return true;
        }
    }
    false
}

/// Backspace over the abbreviation of a hotstring, and type the replacement
/// after it: the way the reference does it (`hotkey.cpp`,
/// `Hotstring::DoReplace`).
///
/// `replacement` is the text of an auto-replace hotstring, and nothing for
/// the one whose body runs: the body runs after the backspaces.
///
/// Measured on the binary of v2.0.33 (`scripts/hook-probes/hs-send.ahk`,
/// read by `mark-of-the-send.py`): the `::btw::by the way` fires on a `btw`
/// and a space, the key of the space is taken by the hook -- the window
/// never sees it -- and the script sends three backspaces, the replacement,
/// and the space again after it. A hotstring that needs no ending character
/// (`:*:afk:`) has the key that completed the abbreviation taken the same
/// way, and backspaces over all of it but the last character. The option
/// `B0` sends no backspace, and the key is not taken; the option `O` leaves
/// the ending character out of the replacement.
///
/// The hook of a desktop that cannot take a key lets it through, and the
/// window has one character more: the count is made with it.
fn the_replacement_is_sent(
    rt: &mut Runtime<'_>,
    fired: &str,
    options: &str,
    replacement: Option<&str>,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let (abbreviation, end) = the_parts_of_the_fired(fired, options);
    let end_is_required = !hotstring_fires_without_an_end(options);
    // The keys are sent at the level zero: a replacement is a text and not
    // a hotkey, and it must not fire the hotkeys and the hotstrings of any
    // script -- the way the reference sends it. The level of the script is
    // put back after it.
    let level = crate::settings::the_send_level();
    crate::settings::the_send_level_is(0);
    let answer = the_keys_are_sent(rt, abbreviation, end, end_is_required, options, replacement, line);
    crate::settings::the_send_level_is(level);
    answer
}

fn the_keys_are_sent(
    rt: &mut Runtime<'_>,
    abbreviation: &str,
    end: Option<char>,
    end_is_required: bool,
    options: &str,
    replacement: Option<&str>,
    line: u32,
) -> Result<(), RuntimeFailure> {
    if !hotstring_disables_backspace(options) {
        let mut count = abbreviation.chars().count();
        // The key that made the match was taken by the hook, and is not in
        // the window: the ending character when one is required, and the
        // last character of the abbreviation otherwise.
        if !end_is_required {
            count = count.saturating_sub(1);
        }
        if !rt.desktop().the_hook_takes_the_key_of_a_hotstring() {
            count += 1;
        }
        for _ in 0..count {
            rt.desktop()
                .press_key("BackSpace", &[])
                .map_err(|reason| fail(&reason, line))?;
        }
    }
    let Some(replacement) = replacement else {
        return Ok(());
    };
    let mut text = the_replacement_in_the_case_of_the_abbreviation(replacement, abbreviation, options);
    let send_end_char = end_is_required && !hotstring_omits_the_end(options);
    let separate_h2_end =
        send_end_char && end.is_some() && rt.dialect().is_the_h() && !rt.dialect().is_the_v1();
    // The ending character completes the sequence: it comes after the
    // replacement, unless the option `O` leaves it out. Under AHK_H v2 (`h2`),
    // the ending character is sent separately at send level >= 1 so other
    // threads and chained hotstrings can observe it.
    if send_end_char && !separate_h2_end && let Some(end) = end {
        text.push(end);
    }
    if !text.is_empty() {
        // The keys of the layout write the replacement, the way the
        // reference sends it (`SendKeys` with the mode of the hotstring):
        // the option `R` sends it as it stands.
        let typed = if hotstring_is_raw(options) {
            rt.desktop().type_text(&text)
        } else {
            rt.desktop().type_keys(&text)
        };
        typed.map_err(|reason| fail(&reason, line))?;
    }
    if separate_h2_end && let Some(end) = end {
        let prev = crate::settings::the_send_level();
        crate::settings::the_send_level_is(prev.max(1));
        let end_text = end.to_string();
        let typed = if hotstring_is_raw(options) {
            rt.desktop().type_text(&end_text)
        } else {
            rt.desktop().type_keys(&end_text)
        };
        crate::settings::the_send_level_is(prev);
        typed.map_err(|reason| fail(&reason, line))?;
    }
    Ok(())
}

/// Whether the options of a hotstring send the replacement as it stands
/// (`R`).
pub fn hotstring_is_raw(options: &str) -> bool {
    let upper = options.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    (0..bytes.len()).any(|at| bytes[at] == b'R' && bytes.get(at + 1) != Some(&b'0'))
}

/// The replacement written in the case of the abbreviation, when the option
/// `C` asks for it (`hook.cpp`, `CollectHotstring`, and `DoReplace`).
///
/// An abbreviation with one letter that was typed in the upper case makes
/// the replacement begin with a capital; one with more letters makes the
/// replacement all capitals when every letter of it is a capital, and begin
/// with a capital when only the first one is. The option `C0` asks for
/// nothing.
fn the_replacement_in_the_case_of_the_abbreviation(
    replacement: &str,
    abbreviation: &str,
    options: &str,
) -> String {
    let upper = options.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    let conforms = (0..bytes.len()).any(|at| {
        bytes[at] == b'C'
            && (bytes.get(at + 1) == Some(&b'1') || !bytes.get(at + 1).is_some_and(|next| next.is_ascii_digit()))
    });
    if !conforms {
        return replacement.to_string();
    }
    let letters: Vec<char> = abbreviation
        .chars()
        .filter(|character| character.is_lowercase() || character.is_uppercase())
        .collect();
    let Some(first) = letters.first() else {
        return replacement.to_string();
    };
    if !first.is_uppercase() {
        return replacement.to_string();
    }
    if letters.len() == 1 || letters.iter().any(|letter| letter.is_lowercase()) {
        // The first capital only.
        let mut characters = replacement.chars();
        return match characters.next() {
            Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
            None => String::new(),
        };
    }
    replacement.to_uppercase()
}

/// The text of a hotstring, when the name is one.
///
/// A hotstring of v2 is written between two of the same character, or in the
/// `:opts:trigger` form: `:btw:`, `::btw` and `:C:btw:` all name the trigger
/// text `btw`. The text of a plain name is nothing, and the name is a hotkey.
pub fn hotstring_text(name: &str) -> Option<String> {
    parse_hotstring(name).map(|(_, text)| text)
}

/// The hotkey that was pressed, and the function that runs for it.
///
/// The desktop says which hotkey was pressed, and the runtime runs the
/// function of the script that the hotkey was registered with. The
/// callback of v2 receives the name of the hotkey, and the tree gives it
/// the same.
pub(crate) fn run_fired(rt: &mut Runtime<'_>, statements: &[Node]) -> Result<(), RuntimeFailure> {
    // A script with no hotkey has nothing to run, and the desktop is not
    // asked at all: a desktop that cannot watch the keyboard is not a
    // failure of a script that wants no hotkey.
    if !rt.hotkeys().iter().any(|entry| entry.kind != Kind::State) {
        return Ok(());
    }
    answer_pending_hotif(rt);
    let fired = match rt.desktop().fired_hotkey() {
        Ok(Some(name)) => name,
        Ok(None) => return Ok(()),
        Err(reason) => {
            if rt.dialect().the_hotkeys_are_of_the_v2() {
                rt.mark_hotkeys_not_watched(&reason);
                return Ok(());
            }
            return Err(fail(&reason, 0));
        }
    };
    answer_pending_hotif(rt);
    let candidates: Vec<Hotkey> = rt
        .hotkeys()
        .iter()
        .filter(|entry| entry.matches(&fired))
        .cloned()
        .collect();
    let mut matched = None;
    for candidate in candidates {
        if !candidate.enabled {
            continue;
        }
        if condition_holds(rt, &candidate)? {
            matched = Some(candidate);
            break;
        }
    }
    let Some(entry) = matched else {
        return Ok(());
    };
    // The hotkey that ran last is the one that ran before this one, and
    // the time of it is when it started.
    {
        let mut shared = entry.shared.borrow_mut();
        shared.prior = shared.current.clone();
        shared.current = Some((entry.name.clone(), rt.now_ms()));
    }
    // Auto-replace hotstring (`::btw::by the way` or `Hotstring("::btw", "by the way")`),
    // and the hotstring whose block of code runs.
    if entry.kind == Kind::Hotstring {
        let opts = the_options_of_the_hotstring(&entry);
        // The character that ended the abbreviation is the one the body
        // reads in `A_EndChar`, and there is none when the hotstring needs
        // no ending character.
        crate::settings::the_end_char_is(the_parts_of_the_fired(&fired, &opts).1.unwrap_or('\0'));
        if entry.body.is_some() {
            // The abbreviation is backspaced over before the body runs: the
            // body does not see it in the window that had the keys.
            the_replacement_is_sent(rt, &fired, &opts, None, entry.line)?;
        } else if let Some(ref replacement) = entry.replacement {
            return the_replacement_is_sent(rt, &fired, &opts, Some(replacement), entry.line);
        } else if !entry.function.is_empty()
            && entry.body.is_none()
            && !entry.action_is_a_label
            && entry.callback.is_none()
            && !rt.has_a_function(&entry.function)
        {
            return the_replacement_is_sent(rt, &fired, &opts, Some(&entry.function), entry.line);
        }
    }
    // The action of a hotkey of the v1 is the body that comes with it, and
    // it runs with the scope of the script and not with the scope of a
    // function of it.
    rt.a_thread_starts(0);
    let outcome = (|| -> Result<(), RuntimeFailure> {
        if let Some(body) = &entry.body {
            if rt.dialect().the_hotkeys_are_of_the_v2() {
                return rt.run_the_v2_body_of_a_hotkey(&entry.name, entry.line, body);
            }
            return rt.run_the_body_of_a_hotkey(body);
        }
        // The action of a hotkey of the v1 that the `Hotkey` command
        // registered is the name of a label of the script, and the name is
        // resolved now: the label may be written after the command.
        if entry.action_is_a_label {
            return run_the_label_of_the_v1(rt, &entry, statements);
        }
        if let Some(ref cb) = entry.callback {
            if entry.takes_name {
                rt.call_callback_target(cb, &[Value::Text(fired.clone().into())], entry.line)?;
            } else {
                rt.call_callback_target(cb, &[], entry.line)?;
            }
            return Ok(());
        }
        if entry.takes_name {
            rt.call_named(
                &entry.function,
                &[Value::Text(fired.into())],
                entry.line,
                Route::Written,
            )?;
        } else {
            rt.call_function_by_name(&entry.function, entry.line)?;
        }
        Ok(())
    })();
    rt.a_thread_ends();
    outcome
}

/// Evaluate pending synchronous `#HotIf` checks requested by an OS input hook.
pub(crate) fn answer_pending_hotif(rt: &mut Runtime<'_>) {
    let Some(candidates) = rt.desktop().pending_hotif_check() else {
        return;
    };
    let decision = (|| -> Option<(String, bool)> {
        let all: Vec<Hotkey> = rt.hotkeys().clone();
        for entry in all {
            if !entry.enabled || entry.kind == Kind::State {
                continue;
            }
            let matches_any = candidates
                .iter()
                .any(|c| c == &entry.name || entry.matches(c));
            if !matches_any {
                continue;
            }
            if matches!(condition_holds(rt, &entry), Ok(true)) {
                let tilde = parse(&entry.name, true)
                    .map(|spec| spec.tilde)
                    .unwrap_or_else(|_| entry.name.starts_with('~'));
                return Some((entry.name.clone(), !tilde));
            }
        }
        None
    })();
    rt.desktop().complete_hotif_check(decision);
}

/// Record a `#HotIf <expr>` condition seen during script loading so runtime
/// `HotIf("<expr>")` can match it.
pub(crate) fn record_known_hotif(rt: &mut Runtime<'_>, condition: &Condition) {
    if let Condition::Expression { text, node } = condition {
        let shared = shared_of(rt);
        let mut shared = shared.borrow_mut();
        let trimmed = text.trim();
        if !shared
            .known_hotifs
            .iter()
            .any(|(existing, _)| existing.trim().eq_ignore_ascii_case(trimmed))
        {
            shared.known_hotifs.push((text.clone(), node.clone()));
        }
    }
}

/// Run the label that is the action of a hotkey of the v1.
///
/// Read in the CHM of the v1.1.37.02 (`Hotkey.htm`) and measured on the
/// binary of AutoHotkey v1.1.37.02: the second parameter of the `Hotkey`
/// command is the name of a label of the script, and the contents of the
/// label are executed when the hotkey is pressed. The name of a function
/// of the script is accepted there as well, and then the function is the
/// one that runs -- the label comes first, the way the documentation of
/// the v1 says it.
fn run_the_label_of_the_v1(
    rt: &mut Runtime<'_>,
    entry: &Hotkey,
    statements: &[Node],
) -> Result<(), RuntimeFailure> {
    let name = entry.function.clone();
    // The label of the script: the contents of it run, and the `Return`
    // of it ends the hotkey and not the script.
    //
    // The statements of the script are the ones the pump of the machine
    // lends to the runtime while it runs: the body of the label is found
    // among them, and the label may be written after the command that
    // registered the hotkey.
    if rt.has_label(&name) {
        rt.run_the_body_of_a_label(&name, statements, entry.line)?;
        return Ok(());
    }
    // The name is the name of a function of the script: it runs without
    // arguments.
    rt.call_function_by_name(&name, entry.line)?;
    Ok(())
}

/// The hotkey of the v1: the line that defines it, and its action.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the hotkey
/// of the v1 is registered when the section of the script that runs reaches
/// it, and the action of it is the body that comes with it. The spelling of
/// the v1 is not the spelling of v2, and the desktop is the one that says
/// whether it can watch the key.
pub(crate) fn register_the_hotkey_of_the_v1(
    rt: &mut Runtime<'_>,
    name: &str,
    body: Vec<Node>,
    line: u32,
    condition: Option<Condition>,
) -> Result<(), RuntimeFailure> {
    // A hotkey makes the script persistent. Measured on the binary of
    // v1.1.37.02 (`scripts/persist-probes/persist-hotkey.ahk`): a script
    // whose auto-execute section ends at a hotkey label keeps running and
    // waits for the key, while the same script without the hotkey ends at
    // once (`persist-none.ahk`). The hotstring already asks for this
    // (`register_the_hotstring_of_a_definition`); a bare timer does not
    // keep the script alive (`persist-timer.ahk` ends on the binary too).
    rt.the_script_asked_to_stay(true);
    // The desktop watches the keyboard. A desktop that cannot watch says
    // so, and the script is told why: a hotkey that is registered and
    // never fires is a hotkey that does not work.
    rt.desktop()
        .register_hotkey_ex(name, condition.is_some())
        .map_err(|reason| fail(&reason, line))?;
    if let Some(ref cond) = condition {
        record_known_hotif(rt, cond);
    }
    let shared = shared_of(rt);
    rt.hotkeys().push(Hotkey {
        name: name.to_string(),
        function: String::new(),
        enabled: true,
        kind: Kind::Hotkey,
        line,
        object: None,
        shared,
        condition,
        condition_value: None,
        takes_name: false,
        body: Some(body),
        action_is_a_label: false,
        replacement: None,
        hotstring_options: String::new(),
        callback: None,
    });
    Ok(())
}

/// The hotkey of the v2 that the script writes in a line of its own.
///
/// Measured on the binary of v2.0.19: `F1::MsgBox "hi"` is a
/// hotkey whose action is the statement of the line, and `F1::{ ... }` one
/// whose action is the block. A desktop that cannot watch the keyboard does
/// not make the script fail: the v2 has no failure of the load for it, and a
/// script of this tree is still a script -- the note says why the hotkey is
/// not there, and the rest of it runs.
pub(crate) fn register_the_hotkey_of_the_v2(
    rt: &mut Runtime<'_>,
    name: &str,
    body: Vec<Node>,
    line: u32,
    condition: Option<Condition>,
) -> Result<(), RuntimeFailure> {
    if let Err(reason) = rt.desktop().register_hotkey_ex(name, condition.is_some()) {
        rt.note(format!(
            "the hotkey {name} is not watched on this desktop: {reason}"
        ));
        return Ok(());
    }
    if let Some(ref cond) = condition {
        record_known_hotif(rt, cond);
    }
    let shared = shared_of(rt);
    rt.hotkeys().push(Hotkey {
        name: name.to_string(),
        function: String::new(),
        enabled: true,
        kind: Kind::Hotkey,
        line,
        object: None,
        shared,
        condition,
        condition_value: None,
        takes_name: false,
        body: Some(body),
        action_is_a_label: false,
        replacement: None,
        hotstring_options: String::new(),
        callback: None,
    });
    Ok(())
}

/// Register a declarative hotstring (`::btw::by the way`, `:*:btw::...`, `:C:BTW::...`)
/// in v1, v2, or v2.1.
pub(crate) fn register_the_hotstring_of_a_definition(
    rt: &mut Runtime<'_>,
    text: &str,
    body: Vec<Node>,
    line: u32,
    condition: Option<Condition>,
) -> Result<(), RuntimeFailure> {
    let Some((options, trigger, replacement)) = parse_hotstring_definition(text) else {
        return Ok(());
    };
    // A hotstring that has a block of code runs the block, and its
    // replacement is nothing: the parser read the block as the body.
    let (replacement, body) = if body.is_empty() {
        (replacement, None)
    } else {
        (String::new(), Some(body))
    };
    let has_a_body = body.is_some();
    // The name of the hotstring is its definition up to the last `::`: the
    // `A_ThisHotkey` of the callback answers it. Measured on the binary of
    // v2.0.33 (`target/tmp/hs1.ahk`): the `::btw::` answers `::btw` and the
    // `:*:afk::` answers `:*:afk`.
    let reg_name = text
        .rfind("::")
        .map(|at| text[..at].to_string())
        .unwrap_or_else(|| format!(":{trigger}:"));
    rt.the_script_asked_to_stay(true);
    if let Err(reason) = rt.desktop().register_hotkey_ex(&reg_name, condition.is_some()) {
        rt.note(format!(
            "the hotstring {reg_name} is not watched on this desktop: {reason}"
        ));
        return Ok(());
    }
    if let Some(ref cond) = condition {
        record_known_hotif(rt, cond);
    }
    let shared = shared_of(rt);
    rt.hotkeys().push(Hotkey {
        name: reg_name,
        function: String::new(),
        enabled: true,
        kind: Kind::Hotstring,
        line,
        object: None,
        shared,
        condition,
        condition_value: None,
        takes_name: false,
        body,
        action_is_a_label: false,
        replacement: if has_a_body {
            None
        } else {
            Some(replacement)
        },
        hotstring_options: options,
        callback: None,
    });
    Ok(())
}

/// Whether the entry answers the name the desktop gave.
///
/// A hotkey answers to its own name, and a hotstring to the text that was
/// typed: the text of a hotstring is matched without its case, and the
/// name of the hotkey is not.
impl Hotkey {
    /// Whether the entry is the one the desktop named.
    fn matches(&self, fired: &str) -> bool {
        match self.kind {
            Kind::Hotstring => match parse_hotstring(&self.name) {
                Some((_, text)) => {
                    // The options say how the text is read: a hotstring that
                    // needs an ending character is named with it.
                    let opts = the_options_of_the_hotstring(self);
                    let fired = the_parts_of_the_fired(fired, &opts).0;
                    let upper = opts.to_ascii_uppercase();
                    let bytes = upper.as_bytes();
                    let case_sensitive = (0..bytes.len())
                        .any(|i| bytes[i] == b'C' && bytes.get(i + 1) != Some(&b'0'));
                    if case_sensitive {
                        text == fired
                    } else {
                        text.to_lowercase() == fired.to_lowercase()
                    }
                }
                None => false,
            },
            _ => self.name == fired,
        }
    }
}

/// Whether the condition of the hotkey lets it run.
///
/// A question the machine cannot answer fails with the reason: a hotkey
/// that waits for a window the desktop cannot see does not run, and the
/// script is told why.
fn condition_holds(rt: &mut Runtime<'_>, entry: &Hotkey) -> Result<bool, RuntimeFailure> {
    let Some(condition) = entry.condition.clone() else {
        return Ok(true);
    };
    // The mode of the matching of the titles is a setting of the script,
    // and it is handed to the desktop with the question.
    let mode = crate::settings::title_match_mode();
    match condition {
        Condition::Function(name) => {
            let value = rt.call_named(&name, &[], entry.line, Route::Written)?;
            Ok(value.truthy())
        }
        Condition::Expression { node, .. } => rt.the_truth_of_the_expression(&node),
        Condition::WindowActive(title) => match crate::builtins::the_title_names_the_active_window(rt, &title, mode) {
            Ok(WindowAnswer::Active) => Ok(true),
            // A window that is not there is not the active one.
            Ok(WindowAnswer::NotActive) | Ok(WindowAnswer::Absent) => Ok(false),
            Ok(WindowAnswer::Unknown(reason)) => Err(fail(&reason, entry.line)),
            Err(reason) => Err(fail(&reason, entry.line)),
        },
        Condition::WindowExists(title) => match crate::builtins::the_title_names_a_window(rt, &title, mode) {
            Ok(WindowAnswer::Active) | Ok(WindowAnswer::NotActive) => Ok(true),
            // A window that is not there is not there.
            Ok(WindowAnswer::Absent) => Ok(false),
            Ok(WindowAnswer::Unknown(reason)) => Err(fail(&reason, entry.line)),
            Err(reason) => Err(fail(&reason, entry.line)),
        },
        Condition::WindowNotActive(title) => match crate::builtins::the_title_names_the_active_window(rt, &title, mode) {
            Ok(WindowAnswer::Active) => Ok(false),
            // A window that is not there is not the active one, and so it
            // is not active.
            Ok(WindowAnswer::NotActive) | Ok(WindowAnswer::Absent) => Ok(true),
            Ok(WindowAnswer::Unknown(reason)) => Err(fail(&reason, entry.line)),
            Err(reason) => Err(fail(&reason, entry.line)),
        },
        Condition::WindowNotExist(title) => match crate::builtins::the_title_names_a_window(rt, &title, mode) {
            Ok(WindowAnswer::Active) | Ok(WindowAnswer::NotActive) => Ok(false),
            // A window that is not there is not there.
            Ok(WindowAnswer::Absent) => Ok(true),
            Ok(WindowAnswer::Unknown(reason)) => Err(fail(&reason, entry.line)),
            Err(reason) => Err(fail(&reason, entry.line)),
        },
    }
}

/// Register a hotkey of the script.
///
/// The name is the spelling of the script, the function is the name of
/// the function of the script that the hotkey runs, and the object is the
/// one of the class, which the callback receives.
pub(crate) fn register(
    rt: &mut Runtime<'_>,
    shape: Shape,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let Shape {
        kind,
        name,
        function,
        takes_name,
        options,
        object,
        callback,
    } = shape;
    // The spelling has to be one that v2 accepts.
    match kind {
        Kind::Hotkey => {
            parse(&name, rt.dialect().a_single_character_is_the_name_of_a_key())
                .map_err(|reason| fail(&reason, line))?;
        }
        Kind::Hotstring => {
            if hotstring_text(&name).is_none() {
                return Err(fail("Parameter #1 of Hotstring is invalid.", line));
            }
        }
        Kind::State => {}
    }
    check_options(&options, line)?;
    // A hotkey or hotstring keeps the script alive after its statements
    // end, the way the original AutoHotkey does.
    rt.the_script_asked_to_stay(true);
    // The options may turn the hotkey off, and a hotkey that is off is
    // not one the desktop watches.
    let mut enabled = true;
    for option in options.split_whitespace() {
        match option.to_lowercase().as_str() {
            "off" => enabled = false,
            "toggle" => enabled = !enabled,
            _ => {}
        }
    }
    // The condition of `HotIf` stays in force for the hotkeys that come
    // after it: it belongs to every hotkey until another `HotIf` changes
    // it, and not to the first one only. The callable goes with it.
    let shared = shared_of(rt);
    let (condition, condition_value) = {
        let shared = shared.borrow();
        (shared.condition.clone(), shared.condition_value.clone())
    };
    let hotstring_options = if kind == Kind::Hotstring {
        let mut combined = parse_hotstring(&name)
            .map(|(opts, _)| opts)
            .unwrap_or_default();
        if !options.is_empty() {
            combined.push_str(&options);
        }
        combined
    } else {
        String::new()
    };
    // A hotkey that is already there is updated and not duplicated: the
    // new action replaces the old one, and an `Off` with an action turns
    // the hotkey that is there off. A duplicate would leave the old entry
    // first, and the old entry is the one the fire would run.
    if let Some(at) = rt
        .hotkeys()
        .iter()
        .position(|entry| entry.kind == kind && entry.name == name)
    {
        let was_enabled = rt.hotkeys()[at].enabled;
        if enabled && !was_enabled {
            rt.desktop()
                .register_hotkey_ex(&name, condition.is_some())
                .map_err(|reason| fail(&reason, line))?;
        }
        if !enabled && was_enabled {
            rt.desktop()
                .unregister_hotkey(&name)
                .map_err(|reason| fail(&reason, line))?;
        }
        let entry = &mut rt.hotkeys()[at];
        // A new action replaces the old one; an omitted action leaves the
        // action (and the replacement of an auto-replace hotstring) as it
        // was: `Hotstring("::btw")` on a hotstring that replaces text does
        // not take the replacement away.
        if !function.is_empty() || callback.is_some() {
            entry.function = function;
            entry.takes_name = takes_name;
            entry.body = None;
            entry.action_is_a_label = false;
            entry.replacement = None;
            entry.callback = callback;
        }
        entry.enabled = enabled;
        entry.line = line;
        entry.object = object;
        entry.condition = condition;
        entry.condition_value = condition_value;
        entry.hotstring_options = hotstring_options;
        return Ok(());
    }
    // The desktop watches the keyboard. A desktop that cannot watch says
    // so, and the script is told why: a hotkey that is registered and
    // never fires is a hotkey that does not work.
    if enabled {
        rt.desktop()
            .register_hotkey_ex(&name, condition.is_some())
            .map_err(|reason| fail(&reason, line))?;
    }
    rt.hotkeys().push(Hotkey {
        name: name.clone(),
        function: function.clone(),
        enabled,
        kind,
        line,
        object,
        shared,
        condition,
        condition_value,
        takes_name,
        body: None,
        action_is_a_label: false,
        replacement: None,
        hotstring_options,
        callback,
    });
    Ok(())
}

/// The state the hotkeys of the script share.
///
/// The registry keeps it in an entry of its own, so that a script that
/// sets a condition before it has a hotkey keeps the condition.
/// The condition that the script set with `HotIf`, when it set one.
///
/// The condition of the next hotkey lives in the state the hotkeys share,
/// and not in a hotkey: a script that sets a condition before it has a
/// hotkey keeps the condition.
pub(crate) fn the_condition_of_the_script(rt: &mut Runtime<'_>) -> Option<Condition> {
    shared_of(rt).borrow().condition.clone()
}

/// The value of the condition that is in force: what `A_HotIf` answers, and
/// what a call of `HotIf` answers as the condition before it.
///
/// Measured on the binary of v2.1-alpha.39: a condition that is a function of
/// the script is the object of the function -- `Type(A_HotIf)` is `Func`, the
/// `Name` of it is the name of the function, and a concatenation of it is the
/// `TypeError` "Expected a String but got a Func.". A condition that carries
/// no object is named by the text of it, and a script that set no condition
/// has the empty text.
pub(crate) fn the_value_of_the_hotif(rt: &mut Runtime<'_>) -> Value {
    // The condition of the next hotkey is the one the script set last, and
    // the object it handed to `HotIf` is the value of it.
    if let Some(shared) = shared_state(rt) {
        let (set, value) = {
            let shared = shared.borrow();
            (shared.condition.is_some(), shared.condition_value.clone())
        };
        if set {
            return match value {
                Some(value) => value,
                None => Value::Text(rt.the_hotif().unwrap_or_default().into()),
            };
        }
    }
    // The condition of a hotkey is the one that applies to it, and the last
    // one that has it is the condition of the script.
    let mut answer = None;
    for entry in rt.hotkeys().iter() {
        if entry.condition.is_some() {
            answer = entry.condition_value.clone();
        }
    }
    match answer {
        Some(value) => value,
        None => Value::Text(rt.the_hotif().unwrap_or_default().into()),
    }
}
fn shared_of(rt: &mut Runtime<'_>) -> Rc<RefCell<Shared>> {
    if let Some(entry) = rt.hotkeys().iter().find(|entry| entry.kind == Kind::State) {
        return entry.shared.clone();
    }
    let shared = Rc::new(RefCell::new(Shared::default()));
    rt.hotkeys().push(Hotkey {
        name: String::new(),
        function: String::new(),
        enabled: false,
        kind: Kind::State,
        line: 0,
        object: None,
        shared: shared.clone(),
        condition: None,
        condition_value: None,
        takes_name: false,
        body: None,
        action_is_a_label: false,
        replacement: None,
        hotstring_options: String::new(),
        callback: None,
    });
    shared
}

/// The state the hotkeys of the script share, when there is one.
fn shared_state(rt: &mut Runtime<'_>) -> Option<Rc<RefCell<Shared>>> {
    rt.hotkeys()
        .iter()
        .find(|entry| entry.kind == Kind::State)
        .map(|entry| entry.shared.clone())
}

/// The options of a hotkey.
///
/// Measured on the binary of v2.0.19: the letters are B, I,
/// P, S and T, a letter may carry a number, and the words On, Off and
/// Toggle turn the hotkey on and off. Anything else is "Parameter #3 of
/// Hotkey is invalid.".
pub(crate) fn check_options(options: &str, line: u32) -> Result<(), RuntimeFailure> {
    for option in options.split_whitespace() {
        let lowered = option.to_lowercase();
        if lowered == "on" || lowered == "off" || lowered == "toggle" {
            continue;
        }
        let mut rest = lowered.as_str();
        while !rest.is_empty() {
            let letter = rest.chars().next().unwrap_or(' ');
            rest = &rest[letter.len_utf8()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            rest = &rest[digits.len()..];
            let known = match letter {
                'b' | 'i' | 'p' | 's' => true,
                // The threads of a hotkey are a number, and not a letter.
                't' => !digits.is_empty(),
                _ => false,
            };
            if !known {
                return Err(fail("Parameter #3 of Hotkey is invalid.", line));
            }
        }
    }
    Ok(())
}

/// The function of an action, with the range of the parameters it takes.
///
/// The action of a hotkey is a function of the script, and v2 refuses
/// anything else: a text that is not one of the three words is
/// "Parameter #2 of Hotkey is invalid.", and a built-in is
/// "Invalid callback function.".
///
/// Measured on the binary of v2.0.19: `Hotkey "a", "b"`
/// is refused, and so is `Hotkey "a", "MyFunc"` when the script has such
/// a function.
fn boundfunc_remaining_arity(object: &crate::runtime::Object) -> Option<(f64, f64, bool)> {
    let target = object.value_of(crate::runtime::BOUND_TARGET)?;
    let bound_count = match object.value_of(crate::runtime::BOUND_ARGS) {
        Some(Value::List(list)) => list.iter().filter(|v| !matches!(v, Value::Unset)).count() as f64,
        _ => 1.0,
    };
    let Value::Object(target_obj) = target else {
        // Method name from ObjBindMethod(obj, "Method", ...): conservative opt-in without throwing
        return Some((0.0, 0.0, false));
    };
    let target_borrowed = target_obj.borrow();
    if target_borrowed.class == "boundfunc" {
        return boundfunc_remaining_arity(&target_borrowed).map(|(min, max, var)| {
            ((min - bound_count).max(0.0), (max - bound_count).max(0.0), var)
        });
    }
    let min = target_borrowed
        .value_of("minparams")
        .and_then(|v| v.to_number())
        .unwrap_or(0.0);
    let max = target_borrowed
        .value_of("maxparams")
        .and_then(|v| v.to_number())
        .unwrap_or(0.0);
    let var = target_borrowed
        .value_of("isvariadic")
        .and_then(|v| v.to_number())
        .unwrap_or(0.0)
        != 0.0;
    Some(((min - bound_count).max(0.0), (max - bound_count).max(0.0), var))
}

fn the_function_of(value: &Value, line: u32) -> Result<(String, f64, f64, bool), RuntimeFailure> {
    let Value::Object(object) = value else {
        return Err(fail("Parameter #2 of Hotkey is invalid.", line));
    };
    let object = object.borrow();
    if object.class == "boundfunc" {
        let (min, max, var) = boundfunc_remaining_arity(&object).unwrap_or((0.0, 0.0, false));
        return Ok((String::new(), min, max, var));
    }
    if !matches!(object.class.as_str(), "func" | "closure") {
        return Err(fail("Parameter #2 of Hotkey is invalid.", line));
    }
    let builtin = object
        .value_of("builtin")
        .and_then(|value| value.to_number())
        .unwrap_or(0.0);
    if builtin != 0.0 {
        return Err(fail("Invalid callback function.", line));
    }
    let minimum = object
        .value_of("minparams")
        .and_then(|value| value.to_number())
        .unwrap_or(0.0);
    let maximum = object
        .value_of("maxparams")
        .and_then(|value| value.to_number())
        .unwrap_or(0.0);
    let is_variadic = object
        .value_of("isvariadic")
        .and_then(|value| value.to_number())
        .unwrap_or(0.0)
        != 0.0;
    let name = object
        .value_of("name")
        .map(|value| value.to_text())
        .unwrap_or_default();
    Ok((name, minimum, maximum, is_variadic))
}

/// The function a hotkey runs.
///
/// The callback of a hotkey receives the name of it, so the range of the
/// parameters of the function has to hold the one: a function that takes
/// none and a function that takes two are both "Invalid callback
/// function.", and a parameter that may be left out, a default and a
/// variadic tail are all taken.
///
/// Measured on the binaries of v2.0.33, of v2.1-alpha.39 and of the fork of
/// the v2-H: `Hotkey("F1", F)` is refused for `F()`, taken for `F(a)`,
/// refused for `F(a, b)`, taken for `F(a, b := 2)` and taken for
/// `F(a, b*)`.
pub(crate) fn action_of(value: &Value, line: u32) -> Result<(String, bool), RuntimeFailure> {
    let (name, minimum, maximum, is_variadic) = the_function_of(value, line)?;
    if minimum > 1.0 || (!is_variadic && maximum < 1.0) {
        return Err(fail("Invalid callback function.", line));
    }
    Ok((name, is_variadic || maximum >= 1.0))
}

/// Resolve a `Hotkey` action including `BoundFunc` or user callable objects.
pub(crate) fn action_of_callback(
    value: &Value,
    rt: &Runtime<'_>,
    line: u32,
) -> Result<(String, bool, Option<Value>), RuntimeFailure> {
    if let Value::Object(object) = value {
        let class = object.borrow().class.clone();
        if class == "boundfunc" {
            let (minimum, maximum, is_variadic) =
                boundfunc_remaining_arity(&object.borrow()).unwrap_or((0.0, 0.0, false));
            if minimum > 1.0 {
                return Err(fail("Invalid callback function.", line));
            }
            return Ok((String::new(), is_variadic || maximum >= 1.0, Some(value.clone())));
        }
        if matches!(class.as_str(), "func" | "closure") {
            let (name, takes_name) = action_of(value, line)?;
            // A closure or a nested function carries a name the global
            // table of the script does not have: calling that name when
            // the hotkey fires would call a nonexistent function. The
            // value itself is the callback then, the way the BoundFunc
            // is, and it runs with the scope it was made in.
            if name.is_empty() || !rt.has_a_function(&name) {
                return Ok((String::new(), takes_name, Some(value.clone())));
            }
            return Ok((name, takes_name, None));
        }
        if !matches!(class.as_str(), "func" | "closure") {
            let has_call = rt.find_method_on(value, "call").is_some()
                || object
                    .borrow()
                    .value_of("call")
                    .is_some_and(|v| rt.is_a_function(&v));
            if has_call {
                return Ok((String::new(), false, Some(value.clone())));
            }
        }
    }
    let (name, takes_name) = action_of(value, line)?;
    Ok((name, takes_name, None))
}

/// The action of a hotstring.
///
/// The action of a hotstring may also be a text: v2 takes the name of a
/// label of the script, and the tree has no labels -- the text is the name
/// of a function of the script, and a hotstring of a function that the
/// script does not have is a hotstring of nothing.
///
/// Measured on the binary of v2.0.19: `Hotstring ":btw:",
/// "b"` is taken, and `Hotstring ":btw:", 123` is taken as well.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the action of
/// a hotstring is not asked to take a parameter -- `Hotstring("::btw", F)`
/// is taken for `F()` and for `F(a, b)`.
pub(crate) fn hotstring_action_of(
    value: &Value,
    line: u32,
) -> Result<(String, bool), RuntimeFailure> {
    match value {
        Value::Text(text) => Ok((text.to_string(), false)),
        Value::Int(number) => Ok((number.to_string(), false)),
        other => {
            let (name, _minimum, maximum, is_variadic) = the_function_of(other, line)?;
            Ok((name, is_variadic || maximum >= 1.0))
        }
    }
}

/// The `Hotkey` command.
///
/// The command registers a hotkey: the key it watches for and the
/// function it runs. The class of the same name does the same thing and
/// gives the object of the hotkey back, and the runtime asks the class
/// types before it asks this table.
pub fn hotkey(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = text_argument(values.first(), "Parameter #1 of Hotkey is invalid.", line)?;
    if rt.dialect().is_the_v1()
        && matches!(
            name.trim().to_ascii_lowercase().as_str(),
            "ifwinactive" | "ifwinnotactive" | "ifwinexist" | "ifwinnotexist" | "if"
        )
    {
        rt.set_the_error_level(Value::Text("0".into()));
        return Ok(Value::Text("".into()));
    }
    // A hotkey without an action is a hotkey of nothing, and v2 says so.
    let Some(action) = values.get(1).cloned() else {
        return Err(RuntimeError {
            message: "Nonexistent hotkey.".to_string(),
            line,
        });
    };
    let options = match values.get(2) {
        Some(value) => value.to_text(),
        None => String::new(),
    };
    // Measured on the binary of v1.1.37.02: the literal "UseErrorLevel" of
    // the options of the `Hotkey` command turns the failures into the
    // `ErrorLevel`, and it is not an option of the hotkey itself: the
    // `Hotkey, #!F11, SomeLabel, UseErrorLevel` registers the hotkey and
    // leaves "0". The codes of the failure are the literal texts "1", "2",
    // ... ("2" is the invalid key name, "5" the hotkey that is not there),
    // and they do not follow the `SetFormat`: under `SetFormat, Integer,
    // H` they are "2" and not "0x2".
    let use_error_level = rt.dialect().is_the_v1()
        && options
            .split_whitespace()
            .any(|word| word.eq_ignore_ascii_case("useerrorlevel"));
    let options = if rt.dialect().is_the_v1() {
        options
            .split_whitespace()
            .filter(|word| !word.eq_ignore_ascii_case("useerrorlevel"))
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        options
    };
    let wrap_err = |rt: &mut Runtime<'_>, err: RuntimeError| -> Result<Value, RuntimeError> {
        if use_error_level {
            let code = if err.message.contains("Nonexistent hotkey") {
                5
            } else if err.message.contains("Invalid key") || err.message.contains("key name") {
                2
            } else {
                1
            };
            rt.set_the_error_level(Value::Text(code.to_string().into()));
            Ok(Value::Text("".into()))
        } else {
            Err(err)
        }
    };
    // The words On, Off and Toggle are not a function: they turn a
    // hotkey that is already there on and off.
    if let Value::Text(word) = &action {
        match word.to_lowercase().as_str() {
            "on" | "off" | "toggle" => {
                return match toggle(rt, &name, word, line) {
                    Ok(v) => {
                        if use_error_level {
                            rt.set_the_error_level(Value::Text("0".into()));
                        }
                        Ok(v)
                    }
                    Err(e) => wrap_err(rt, e),
                };
            }
            _ => {}
        }
    }
    if rt.dialect().legacy_commands()
        && let Value::Text(label) = &action
    {
        let label = rt
            .the_substitution_of_the_v1(label, line)
            .map_err(|failure| as_error(failure, line))?;
        let shape = Shape {
            kind: Kind::Hotkey,
            name,
            function: label,
            takes_name: false,
            options,
            object: None,
            callback: None,
        };
        return match register_the_label_of_the_v1(rt, shape, line) {
            Ok(()) => {
                if use_error_level {
                    rt.set_the_error_level(Value::Text("0".into()));
                }
                Ok(Value::Text("".into()))
            }
            Err(failure) => wrap_err(rt, as_error(failure, line)),
        };
    }
    let (function, takes_name, callback) =
        action_of_callback(&action, rt, line).map_err(|failure| as_error(failure, line))?;
    let shape = Shape {
        kind: Kind::Hotkey,
        name,
        function,
        takes_name,
        options,
        object: None,
        callback,
    };
    match register(rt, shape, line) {
        Ok(()) => {
            if use_error_level {
                rt.set_the_error_level(Value::Text("0".into()));
            }
            Ok(Value::Text("".into()))
        }
        Err(failure) => wrap_err(rt, as_error(failure, line)),
    }
}

/// Register a hotkey of the v1 whose action is a label of the script.
///
/// The name of the label is kept as the script wrote it, and it is
/// resolved when the hotkey fires: the label may be written after the
/// command that registered the hotkey.
fn register_the_label_of_the_v1(
    rt: &mut Runtime<'_>,
    shape: Shape,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let shape_name = shape.name.clone();
    register(rt, shape, line)?;
    // The entry that `register` kept is the one of this name: the action
    // of it is the label and not a function.
    if let Some(entry) = rt
        .hotkeys()
        .iter_mut()
        .find(|entry| entry.kind == Kind::Hotkey && entry.name == shape_name)
    {
        entry.action_is_a_label = true;
    }
    Ok(())
}

/// Turn a hotkey that is already there on or off.
pub(crate) fn toggle(
    rt: &mut Runtime<'_>,
    name: &str,
    word: &str,
    line: u32,
) -> Result<Value, RuntimeError> {
    let lowered = word.to_lowercase();
    let Some(entry) = rt
        .hotkeys()
        .iter()
        .find(|entry| entry.name == name)
        .cloned()
    else {
        return Err(RuntimeError {
            message: "Nonexistent hotkey.".to_string(),
            line,
        });
    };
    let on = match lowered.as_str() {
        "on" => true,
        "off" => false,
        _ => !entry.enabled,
    };
    set_enabled(rt, &entry, on).map_err(|failure| as_error(failure, line))?;
    Ok(Value::Text("".into()))
}

/// Update an already-registered hotkey when the action is omitted/empty.
pub(crate) fn update_options(
    rt: &mut Runtime<'_>,
    name: &str,
    options: &str,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    if !options.is_empty() {
        check_options(options, line)?;
    }
    let Some(entry) = rt
        .hotkeys()
        .iter()
        .find(|entry| entry.kind == Kind::Hotkey && entry.name == name)
        .cloned()
    else {
        return Err(fail("Nonexistent hotkey.", line));
    };
    for option in options.split_whitespace() {
        match option.to_ascii_lowercase().as_str() {
            "on" => set_enabled(rt, &entry, true)?,
            "off" => set_enabled(rt, &entry, false)?,
            "toggle" => set_enabled(rt, &entry, !entry.enabled)?,
            _ => {}
        }
    }
    Ok(Value::Text("".into()))
}

/// Turn a hotkey on or off, and tell the desktop about it.
///
/// A hotkey that is already in the state it is asked for is not told to
/// the desktop again: v2 starts a hotkey that is running, and it does
/// nothing.
pub(crate) fn set_enabled(
    rt: &mut Runtime<'_>,
    entry: &Hotkey,
    on: bool,
) -> Result<(), RuntimeFailure> {
    if entry.enabled == on {
        return Ok(());
    }
    if on {
        rt.desktop()
            .register_hotkey_ex(&entry.name, entry.condition.is_some())
            .map_err(|reason| fail(&reason, entry.line))?;
    } else {
        rt.desktop()
            .unregister_hotkey(&entry.name)
            .map_err(|reason| fail(&reason, entry.line))?;
    }
    for hotkey in rt.hotkeys().iter_mut() {
        if hotkey.kind == entry.kind && hotkey.name == entry.name {
            hotkey.enabled = on;
        }
    }
    Ok(())
}

/// The `Hotstring` command.
///
/// A hotstring is a text that fires a function when it is typed. The text
/// of v2 is written between two of the same character, and the character
/// is not part of it.
pub fn hotstring(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = match values.first() {
        Some(Value::Text(text)) => text.clone(),
        Some(_) => {
            return Err(RuntimeError {
                message:
                    "Parameter #1 of Hotstring requires a String, but received something else."
                        .to_string(),
                line,
            });
        }
        None => {
            return Err(RuntimeError {
                message: "Parameter #1 of Hotstring is invalid.".to_string(),
                line,
            });
        }
    };
    // Standard hotstring global configuration / reset subcommands in v2 & v2.1.
    match text.to_ascii_lowercase().as_str() {
        "endchars" => {
            let old = rt.hotstring_end_chars.clone();
            if let Some(new_val) = values.get(1)
                && !matches!(new_val, Value::Unset)
            {
                rt.hotstring_end_chars = new_val.to_text();
            }
            return Ok(Value::Text(old.into()));
        }
        "mousereset" => {
            let old = if rt.hotstring_mouse_reset { 1 } else { 0 };
            if let Some(new_val) = values.get(1)
                && !matches!(new_val, Value::Unset)
            {
                rt.hotstring_mouse_reset = new_val.truthy();
            }
            return Ok(Value::Int(old));
        }
        "reset" => return Ok(Value::Text("".into())),
        _ => {}
    }
    // v2 says which parameter is wrong first, and the name of the
    // hotstring comes before the action: measured on the binary of
    // v2.0.19, `Hotstring "btw", "b"` is "Parameter #1 of
    // Hotstring is invalid.".
    if hotstring_text(&text).is_none() {
        return Err(RuntimeError {
            message: "Parameter #1 of Hotstring is invalid.".to_string(),
            line,
        });
    }
    let options = match values.get(2) {
        Some(value) => value.to_text(),
        None => String::new(),
    };
    let toggle_word = options.trim().to_ascii_lowercase();
    if matches!(toggle_word.as_str(), "on" | "off" | "toggle") {
        let on = match toggle_word.as_str() {
            "on" => true,
            "off" => false,
            _ => !rt
                .hotkeys()
                .iter()
                .find(|h| h.kind == Kind::Hotstring && h.name == text.as_str())
                .map(|h| h.enabled)
                .unwrap_or(true),
        };
        let found = rt
            .hotkeys()
            .iter()
            .find(|h| h.kind == Kind::Hotstring && h.name == text.as_str())
            .cloned();
        if let Some(entry) = found {
            set_enabled(rt, &entry, on).map_err(|failure| as_error(failure, line))?;
        }
        return Ok(Value::Text("".into()));
    }
    // Measured on the binary of v2.1-alpha.39: the `Hotstring` command takes
    // an option it does not know without refusing (`:Q:btw`, `:Z9:btw`);
    // the refusal of an unknown option is the one of the load, of the
    // declarative line and of the `#Hotstring` directive. The option that
    // is not known is ignored when the hotstring fires.
    // A hotstring without an action runs nothing, and v2 takes it.
    let (function, takes_name) = match values.get(1) {
        Some(action) => {
            hotstring_action_of(action, line).map_err(|failure| as_error(failure, line))?
        }
        None => (String::new(), false),
    };
    let shape = Shape {
        kind: Kind::Hotstring,
        name: text.to_string(),
        function,
        takes_name,
        options,
        object: None,
        callback: None,
    };
    register(rt, shape, line).map_err(|failure| as_error(failure, line))?;
    Ok(Value::Text("".into()))
}

/// The `HotIf` command.
///
/// The condition of a hotkey is a function of the script, and it is
/// called when the hotkey is pressed. The command without an argument
/// takes the condition away.
pub fn hotif(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v2.1 answers the condition that was in force before the change:
    // the value `A_HotIf` would have answered just before this call.
    let previous = if rt.dialect().the_struct_keyword_is_known() {
        the_value_of_the_hotif(rt)
    } else {
        Value::Text("".into())
    };
    let shared = shared_of(rt);
    match values.first() {
        None => {
            let mut shared = shared.borrow_mut();
            shared.condition = None;
            shared.condition_value = None;
        }
        Some(Value::Text(expr)) => {
            let trimmed = expr.trim();
            if trimmed.is_empty() {
                let mut shared = shared.borrow_mut();
                shared.condition = None;
                shared.condition_value = None;
            } else {
                let matched_expr = {
                    let borrowed = shared.borrow();
                    borrowed
                        .known_hotifs
                        .iter()
                        .find(|(text, _)| text.trim().eq_ignore_ascii_case(trimmed))
                        .cloned()
                }
                .or_else(|| {
                    rt.hotkeys().iter().find_map(|entry| match &entry.condition {
                        Some(Condition::Expression { text, node })
                            if text.trim().eq_ignore_ascii_case(trimmed) =>
                        {
                            Some((text.clone(), node.clone()))
                        }
                        _ => None,
                    })
                });
                let Some((text, node)) = matched_expr else {
                    return Err(RuntimeError {
                        message: format!(
                            "Parameter #1 must match an existing #HotIf expression.\n     Specifically: {expr}"
                        ),
                        line,
                    });
                };
                let mut shared = shared.borrow_mut();
                shared.condition = Some(Condition::Expression {
                    node,
                    text: text.clone(),
                });
                shared.condition_value = Some(Value::Text(text.into()));
            }
        }
        Some(value) => {
            let Value::Object(object) = value else {
                return Err(RuntimeError {
                    message: "Parameter #1 must match an existing #HotIf expression.".to_string(),
                    line,
                });
            };
            let object = object.borrow();
            if !matches!(object.class.as_str(), "func" | "closure") {
                return Err(RuntimeError {
                    message: "Parameter #1 must match an existing #HotIf expression.".to_string(),
                    line,
                });
            }
            // Measured on the binaries of v2.0.33, of v2.1-alpha.39 and of
            // the fork of the v2-H: the callback of a `HotIf` receives the
            // name of the hotkey, so the range of the parameters of the
            // function has to hold the one. A function that takes none and
            // a function that takes two are both refused with "Invalid
            // callback function."; a parameter that may be left out, a
            // default and a variadic tail are all taken, and a method
            // counts its `this`.
            let is_variadic = object
                .value_of("isvariadic")
                .and_then(|value| value.to_number())
                .unwrap_or(0.0)
                != 0.0;
            if let (Some(minimum), Some(maximum)) = (
                object
                    .value_of("minparams")
                    .and_then(|value| value.to_number()),
                object
                    .value_of("maxparams")
                    .and_then(|value| value.to_number()),
            )
                && (minimum > 1.0 || (!is_variadic && maximum < 1.0))
            {
                return Err(RuntimeError {
                    message: "Invalid callback function.".to_string(),
                    line,
                });
            }
            let name = object
                .value_of("name")
                .map(|value| value.to_text())
                .unwrap_or_default();
            // The v2.1 keeps the object of the function: `A_HotIf` answers
            // it, and a call of `HotIf` answers the one that was in force.
            let mut shared = shared.borrow_mut();
            shared.condition = Some(Condition::Function(name));
            shared.condition_value = Some(value.clone());
        }
    }
    Ok(previous)
}

/// The `HotIfWin...` commands.
///
/// The variant says which window the condition is about: 0 is the active
/// one, 1 is a window that is there, 2 is the active one that must not
/// be there, and 3 is a window that must not be there.
pub fn hotif_window(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let previous = if rt.dialect().the_struct_keyword_is_known() {
        the_value_of_the_hotif(rt)
    } else {
        Value::Text("".into())
    };
    let shared = shared_of(rt);
    // A call without a title, or with an empty one, takes the condition
    // away: the hotkeys below it are unconditional, the way the `HotIf`
    // without an argument is. Measured on the binary of v2.1-alpha.39:
    // `HotIfWinActive()` and `HotIfWinActive ""` both run on, and the
    // script continues.
    let title = match values.first() {
        None | Some(Value::Unset) | Some(Value::Skipped) => String::new(),
        Some(value @ (Value::Text(_) | Value::Int(_) | Value::Float(_))) => value.to_text(),
        Some(_) => {
            return Err(RuntimeError {
                message: "Parameter #1 must match an existing #HotIf expression.".to_string(),
                line,
            });
        }
    };
    if title.is_empty() {
        let mut shared = shared.borrow_mut();
        shared.condition = None;
        shared.condition_value = None;
        return Ok(previous);
    }
    let condition = match variant {
        0 => Condition::WindowActive(title),
        1 => Condition::WindowExists(title),
        2 => Condition::WindowNotActive(title),
        _ => Condition::WindowNotExist(title),
    };
    // A window condition carries no object of a function: the object of the
    // condition that was in force before it does not stay with it.
    let mut shared = shared.borrow_mut();
    shared.condition = Some(condition);
    shared.condition_value = None;
    Ok(previous)
}

/// The `GetKeyState` command.
///
/// The command says whether a key is down right now, and it takes the mode
/// of the state as its second parameter: "T" is the state of the toggle and
/// "P" the one of the key being down.
///
/// Measured on the binary of v2.0.19: `GetKeyState("A")` and
/// `GetKeyState("A", "T")` and `GetKeyState("A", "P")` all answer 0, and a
/// mode that is neither "T" nor "P" throws "Parameter #2 of GetKeyState is
/// invalid." -- so the second parameter is carried, and only these two
/// words are right in it.
///
/// The three locks of a keyboard are the one case where the mode says
/// something new: `GetKeyState("CapsLock", "T")` answers the state of the
/// lamp -- one when the program turned it on with `SetCapsLockState("On")`
/// -- and `GetKeyState("CapsLock")` answers zero, because a lock key is
/// never down.
pub fn get_key_state(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if values.len() > 2 {
        return Err(RuntimeError {
            message: "Parameter #2 of GetKeyState is invalid.".to_string(),
            line,
        });
    }
    let mode = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let mode = mode.trim();
    if !mode.is_empty() && !mode.eq_ignore_ascii_case("T") && !mode.eq_ignore_ascii_case("P") {
        return Err(RuntimeError {
            message: "Parameter #2 of GetKeyState is invalid.".to_string(),
            line,
        });
    }
    let name = text_argument(
        values.first(),
        "Parameter #1 of GetKeyState is invalid.",
        line,
    )?;
    if keys::resolve_name(&name).is_err() {
        // The name of a joystick is a name of v2 as well, and the state
        // of a joystick is the state that the machine gives.
        //
        // Measured on the binary of v2.0.33: the `GetKeyState("1JoyX")`
        // of a machine with no joystick answers the empty text, and the
        // `GetKeyState("Zzz")` is refused with "Parameter #1 of
        // GetKeyState is invalid.".
        if let Some(joystick) = keys::the_joystick_of(&name) {
            return match rt.desktop().joystick_state(&joystick) {
                Ok(state) => Ok(Value::Text(state.into())),
                Err(reason) => Err(RuntimeError {
                    message: reason,
                    line,
                }),
            };
        }
        return Err(RuntimeError {
            message: "Parameter #1 of GetKeyState is invalid.".to_string(),
            line,
        });
    }
    // A lock: `"T"` checks toggle light; `"P"` checks physical key state;
    // logical mode checks desktop key state and defaults to `0` on headless mocks.
    if let Some(lock) = the_lock_of(&name) {
        if mode.eq_ignore_ascii_case("T") {
            return match rt.desktop().lock_light(lock) {
                Ok(Some(on)) => Ok(Value::Int(on as i64)),
                // A desktop that does not know the lock leaves the state open.
                Ok(None) => Ok(Value::Int(0)),
                Err(reason) => Err(RuntimeError {
                    message: reason,
                    line,
                }),
            };
        }
        if mode.eq_ignore_ascii_case("P") {
            return Ok(Value::Int(
                rt.desktop().key_is_down_physical(&name).unwrap_or(false) as i64,
            ));
        }
        return Ok(Value::Int(rt.desktop().key_is_down(&name).unwrap_or(false) as i64));
    }
    let down = if mode.eq_ignore_ascii_case("P") {
        rt.desktop().key_is_down_physical(&name)
    } else {
        rt.desktop().key_is_down(&name)
    };
    match down {
        Ok(down) => Ok(Value::Int(down as i64)),
        Err(reason) => Err(RuntimeError {
            message: reason,
            line,
        }),
    }
}

/// The `KeyHistory` command.
///
/// The command of v2 opens a window with the keys that were pressed. The
/// box has no window to open, and the script is told why.
/// The `KeyHistory` command.
///
/// The command of v2 opens a window with the history of the keys, and takes an
/// optional maximum number of events. Headless / non-windowed runs record a
/// note instead of failing so scripts run identically.
pub fn key_history(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if !rt.desktop().carries_the_gui() {
        rt.note("the command KeyHistory has no window in headless mode");
    }
    let _ = values;
    Ok(Value::Text("".into()))
}

/// The `ListHotkeys` command.
///
/// The command of v2 opens a window with the hotkeys of the script. Headless /
/// non-windowed runs record a note instead of failing so scripts run identically.
pub fn list_hotkeys(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if !rt.desktop().carries_the_gui() {
        rt.note("the command ListHotkeys has no window in headless mode");
    }
    Ok(Value::Text("".into()))
}

/// The `InstallKeybdHook` and `InstallMouseHook` commands.
///
/// The hooks of v2 are installed when a hotkey needs them, and the
/// commands say that they are there. The box watches the keyboard from
/// the first hotkey, and the mouse is not watched at all.
pub fn install_hook(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let is_truth = |v: &Value| {
        v.to_number()
            .map(|n| n != 0.0)
            .unwrap_or_else(|| !v.to_text().is_empty())
    };
    let install = values
        .first()
        .map(|v| {
            let t = v.to_text();
            t.trim().is_empty() || is_truth(v)
        })
        .unwrap_or(true);
    let force = values.get(1).is_some_and(is_truth);
    let res = if variant == 0 {
        rt.desktop().install_keybd_hook(install, force)
    } else {
        rt.desktop().install_mouse_hook(install, force)
    };
    if let Err(reason) = res {
        return Err(RuntimeError {
            message: reason,
            line,
        });
    }
    Ok(Value::Text("".into()))
}

/// The value of a built-in variable of the hotkeys.
///
/// The names are the ones of v2, without the `A_` that the table of the
/// variables of the runtime carries. The three numbers are the ones of
/// v2.0.19, measured on the binary.
pub fn variable(name: &str, rt: &mut Runtime<'_>) -> Option<Result<Value, RuntimeError>> {
    let spelled = name.to_lowercase();
    let name = spelled.strip_prefix("a_").unwrap_or(spelled.as_str());
    let value = match name {
        "hotkeyinterval" => Value::Int(2000),
        // Measured on the binary of v2.0.19: the timeout of
        // the change of a hotkey is fifty until a script writes another
        // one. The name is `A_HotkeyModifierTimeout`: the tree had measured
        // a name that does not exist, and it said that the variable had no
        // value.
        "hotkeymodifiertimeout" => Value::Int(50),
        "maxhotkeysperinterval" => Value::Int(70),
        "priorhotkey" => match shared_state(rt) {
            Some(shared) => match &shared.borrow().prior {
                Some((name, _)) => Value::Text(name.clone().into()),
                None => Value::Text("".into()),
            },
            None => Value::Text("".into()),
        },
        "priorkey" => Value::Text(rt.desktop().prior_key().unwrap_or_default().into()),
        "thishotkey" => match shared_state(rt) {
            Some(shared) => match &shared.borrow().current {
                Some((name, _)) => Value::Text(name.clone().into()),
                None => Value::Text("".into()),
            },
            None => Value::Text("".into()),
        },
        "timesincepriorhotkey" => match shared_state(rt) {
            Some(shared) => {
                let shared = shared.borrow();
                match &shared.prior {
                    Some((_, when)) => Value::Int(rt.now_ms() as i64 - *when as i64),
                    None => Value::Text("".into()),
                }
            }
            None => Value::Text("".into()),
        },
        "timesincethishotkey" => match shared_state(rt) {
            Some(shared) => {
                let shared = shared.borrow();
                match &shared.current {
                    Some((_, when)) => Value::Int(rt.now_ms() as i64 - *when as i64),
                    None => Value::Text("".into()),
                }
            }
            None => Value::Text("".into()),
        },
        _ => return None,
    };
    Some(Ok(value))
}

/// The text of an argument, or the failure of v2.
fn text_argument(value: Option<&Value>, message: &str, line: u32) -> Result<String, RuntimeError> {
    match value {
        Some(Value::Text(text)) => Ok(text.to_string()),
        _ => Err(RuntimeError {
            message: message.to_string(),
            line,
        }),
    }
}

/// A failure of a hotkey, with the message of v2.
fn fail(message: &str, line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: message.to_string(),
        line,
    })
}

/// A failure of a built-in, as the table of the built-ins wants it.
fn as_error(failure: RuntimeFailure, line: u32) -> RuntimeError {
    match failure {
        RuntimeFailure::Error(error) => error,
        RuntimeFailure::Detailed(error, _) => error,
        _ => RuntimeError {
            message: "the hotkey could not be registered.".to_string(),
            line,
        },
    }
}

/// The three locks of a keyboard, and the name of each of them.
fn the_lock_of(name: &str) -> Option<&'static str> {
    match name.trim().to_lowercase().as_str() {
        "capslock" => Some("CapsLock"),
        "numlock" => Some("NumLock"),
        "scrolllock" => Some("ScrollLock"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
use crate::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, TitleMatch, WindowAnswer, Windows, WindowsChange, WindowsRead};
    use crate::runtime::Clock;
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::time::Duration;

    /// A desktop that says which hotkey was pressed.
    ///
    /// The fake fires the first hotkey it was given, once: that is what
    /// a keyboard does when a key is pressed.
    struct Fake {
        fired: bool,
        registered: Vec<String>,
        down: Vec<String>,
        /// The hotkey that the fake fires.
        ///
        /// The first one that was registered is the one that fires when
        /// this is empty. A script that has a hotkey definition and a
        /// `Hotkey` command names the one it wants here.
        fires: Option<String>,
        /// Direct trigger text to fire (e.g. `"btw"` for a hotstring).
        fires_raw: Option<String>,
        /// Keys tapped via `press_key`.
        pressed: Vec<String>,
        /// Text typed via `type_text`.
        typed: Vec<String>,
    }

    impl Fake {
        fn new() -> Self {
            Fake {
                fired: false,
                registered: Vec::new(),
                down: Vec::new(),
                fires: None,
                fires_raw: None,
                pressed: Vec::new(),
                typed: Vec::new(),
            }
        }
    }

    impl Keyboard for Fake {
        fn type_text(&mut self, text: &str) -> Result<String, String> {
            self.typed.push(text.to_string());
            Ok(text.to_string())
        }

        fn press_key(&mut self, name: &str, _modifiers: &[String]) -> Result<String, String> {
            self.pressed.push(name.to_string());
            Ok(name.to_string())
        }

        fn key_is_down(&mut self, name: &str) -> Result<bool, String> {
            Ok(self.down.iter().any(|key| key == name))
        }
    }

    impl Pointer for Fake {
        fn click(
            &mut self,
            _x: i64,
            _y: i64,
            _button: &str,
            _count: u32,
        ) -> Result<String, String> {
            Ok(String::new())
        }
    }

    impl Screen for Fake {
        fn capture(
            &mut self,
            _x: i64,
            _y: i64,
            _w: i64,
            _h: i64,
            _filename: &str,
        ) -> Result<String, String> {
            Ok(String::new())
        }

        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".to_string())
        }
    }

    impl Processes for Fake {
        fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }

        impl Windows for Fake {}
    impl WindowsRead for Fake {
        fn window_active(
            &mut self,
            _title: &str,
            _mode: TitleMatch,
        ) -> Result<WindowAnswer, String> {
            // The fake has no window at all: every window is absent.
            Ok(WindowAnswer::Absent)
        }
        fn window_exists(
            &mut self,
            _title: &str,
            _mode: TitleMatch,
        ) -> Result<WindowAnswer, String> {
            Ok(WindowAnswer::Absent)
        }
    }
    impl WindowsChange for Fake {
    }
    impl Files for Fake {}
    impl Clipboard for Fake {}
    impl Timers for Fake {}

    impl Hotkeys for Fake {
        fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
            self.registered.push(name.to_string());
            Ok(name.to_string())
        }

        fn unregister_hotkey(&mut self, name: &str) -> Result<String, String> {
            Ok(name.to_string())
        }

        fn hotkeys(&mut self) -> Result<Vec<String>, String> {
            Ok(self.registered.clone())
        }

        fn the_hook_takes_the_key_of_a_hotstring(&mut self) -> bool {
            true
        }

        fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
            if self.fired {
                return Ok(None);
            }
            self.fired = true;
            if let Some(raw) = &self.fires_raw {
                return Ok(Some(raw.clone()));
            }
            match &self.fires {
                Some(wanted) => Ok(self
                    .registered
                    .iter()
                    .find(|name| *name == wanted)
                    .cloned()),
                None => Ok(self.registered.first().cloned()),
            }
        }
    }

    impl Native for Fake {}
    impl Com for Fake {}
    impl Desktop for Fake {}
    impl Pictures for Fake {}
    impl Network for Fake {}
    impl Sound for Fake {}
    impl Machine for Fake {}
    impl Dialogs for Fake {}

    /// A clock that does not move.
    struct TheClock;

    impl Clock for TheClock {
        fn now_ms(&self) -> u64 {
            0
        }

        fn sleep_ms(&mut self, _millis: u64) {}
    }

    /// The spelling of `^!a` is the two modifiers and the key.
    #[test]
    fn the_modifiers_are_read_from_the_front() {
        let spec = parse("^!a", true).unwrap();
        assert_eq!(spec.modifiers, vec!["ctrl".to_string(), "alt".to_string()]);
        assert_eq!(spec.key, "a");
        assert_eq!(spec.code, 30);
        assert!(!spec.up);
    }

    /// The shift is a `+` and the windows key is a `#`.
    #[test]
    fn the_shift_and_the_windows_key_are_read() {
        assert_eq!(
            parse("^+a", true).unwrap().modifiers,
            vec!["ctrl".to_string(), "shift".to_string()]
        );
        assert_eq!(parse("#a", true).unwrap().modifiers, vec!["win".to_string()]);
    }

    /// The `<` and the `>` say which side of the key the modifier is on.
    #[test]
    fn the_sides_of_the_modifiers_are_read() {
        assert_eq!(parse("<^a", true).unwrap().modifiers, vec!["ctrl".to_string()]);
        assert_eq!(parse("^>a", true).unwrap().modifiers, vec!["rctrl".to_string()]);
        assert_eq!(
            parse("<^>a", true).unwrap().modifiers,
            vec!["ctrl".to_string(), "rctrl".to_string()]
        );
    }

    /// The `~` and the `*` are the two prefixes, and they come first.
    #[test]
    fn the_prefixes_are_read() {
        let spec = parse("~^a", true).unwrap();
        assert!(spec.tilde);
        assert!(!spec.custom);
        let spec = parse("*^a", true).unwrap();
        assert!(spec.custom);
        assert!(!spec.tilde);
    }

    /// The ` Up` at the end is the key coming up.
    #[test]
    fn the_up_suffix_is_read() {
        let spec = parse("a Up", true).unwrap();
        assert!(spec.up);
        assert_eq!(spec.key, "a");
        let spec = parse("^a Up", true).unwrap();
        assert!(spec.up);
        assert_eq!(spec.modifiers, vec!["ctrl".to_string()]);
    }

    /// v2 has no ` Down`: the spelling is refused.
    #[test]
    fn the_down_suffix_is_refused() {
        assert_eq!(parse("a Down", true).unwrap_err(), "Invalid hotkey.");
    }

    /// A name that is not a key is refused.
    #[test]
    fn a_name_that_is_not_a_key_is_refused() {
        assert_eq!(parse("Foo", true).unwrap_err(), "Invalid key name.");
        assert_eq!(parse("", true).unwrap_err(), "Invalid key name.");
    }

    /// Two keys are not one hotkey.
    #[test]
    fn two_keys_are_refused() {
        assert_eq!(parse("a b", true).unwrap_err(), "Invalid hotkey.");
    }

    /// A lone modifier is the key itself.
    #[test]
    fn a_lone_modifier_is_the_key() {
        let spec = parse("^", true).unwrap();
        assert_eq!(spec.key, "ctrl");
        assert_eq!(spec.code, 29);
    }

    /// The options of v2 are the letters B, I, P, S and T, and the three
    /// words that turn a hotkey on and off.
    #[test]
    fn the_options_are_read() {
        assert!(check_options("B", 1).is_ok());
        assert!(check_options("S", 1).is_ok());
        assert!(check_options("P", 1).is_ok());
        assert!(check_options("I", 1).is_ok());
        assert!(check_options("T2", 1).is_ok());
        assert!(check_options("On", 1).is_ok());
        assert!(check_options("Off", 1).is_ok());
        assert!(check_options("Toggle", 1).is_ok());
        assert!(check_options("SS", 1).is_ok());
    }

    /// An option that v2 does not know is refused with its message.
    #[test]
    fn an_option_that_v2_does_not_know_is_refused() {
        let failure = check_options("X", 1).unwrap_err();
        let RuntimeFailure::Error(error) = failure else {
            panic!("the failure is not an error");
        };
        assert_eq!(error.message, "Parameter #3 of Hotkey is invalid.");
    }

    /// The text of a hotstring is between two of the same character.
    #[test]
    fn the_text_of_a_hotstring_is_read() {
        assert_eq!(hotstring_text(":btw:"), Some("btw".to_string()));
        assert_eq!(hotstring_text("abc"), None);
        assert_eq!(hotstring_text("~a~"), Some("a".to_string()));
        assert_eq!(hotstring_text("(a)"), None);
    }

    /// The name of a hotstring is checked before its action.
    #[test]
    fn the_name_of_a_hotstring_is_checked_before_its_action() {
        // Measured on the binary of v2.0.19.
        let script = "Hotstring(\"btw\", \"b\")\n";
        let statements = crate::parse(script).expect("the script parses");
        let mut desktop = Fake::new();
        let mut clock = TheClock;
        let report =
            Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10)).run(&statements);
        assert!(!report.ok, "the script was expected to fail");
        assert_eq!(
            report.error.unwrap(),
            "Parameter #1 of Hotstring is invalid."
        );
    }

    /// The action of a hotstring may be a text: it is the name of a
    /// function of the script.
    #[test]
    fn the_action_of_a_hotstring_may_be_a_text() {
        let script = "Callback(hk) {\n    MsgBox hk\n}\nHotstring(\":btw:\", \"Callback\")\n";
        let statements = crate::parse(script).expect("the script parses");
        let mut desktop = Fake::new();
        let mut clock = TheClock;
        let report =
            Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10)).run(&statements);
        assert!(report.ok, "the script failed: {:?}", report.error);
        assert_eq!(desktop.registered, vec![":btw:".to_string()]);
    }

    /// A hotkey that is registered is watched by the desktop, and the
    /// function of the script runs when the hotkey is pressed.
    ///
    /// The callback of v2 receives the name of the hotkey, and the tree
    /// gives it the same.
    #[test]
    fn the_hotkey_that_was_pressed_runs_its_function() {
        let script = "Callback(hk) {\n    MsgBox hk\n}\nHotkey(\"^a\", Callback)\n";
        let statements = crate::parse(script).expect("the script parses");
        let mut desktop = Fake::new();
        let mut clock = TheClock;
        let report =
            Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10)).run(&statements);
        assert!(report.ok, "the script failed: {:?}", report.error);
        assert_eq!(desktop.registered, vec!["^a".to_string()]);
        assert_eq!(report.output, vec!["^a".to_string()]);
    }

    /// The v1 names a label of the script in the second parameter of the
    /// `Hotkey` command, and the contents of the label run when the
    /// hotkey is pressed.
    ///
    /// Read in the CHM of the v1.1.37.02 (`Hotkey.htm`) and measured on
    /// the binary of AutoHotkey v1.1.37.02: the label may be written
    /// after the command that registered the hotkey, and the name of it
    /// is resolved when the hotkey fires.
    ///
    /// The `return` ends the section that runs, so the body of the label
    /// runs only when the hotkey fires.
    #[test]
    fn the_hotkey_of_the_v1_runs_the_label_of_the_script() {
        let script = "Hotkey, ^!a, theLabel\nreturn\ntheLabel:\n    MsgBox hi\n";
        let statements = crate::parse_with(script, crate::dialect::v1()).expect("the script parses");
        let mut desktop = Fake::new();
        desktop.fires = Some("^!a".to_string());
        let mut clock = TheClock;
        let report = Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10))
            .with_dialect(crate::dialect::v1())
            .run(&statements);
        assert!(report.ok, "the script failed: {:?}", report.error);
        assert!(
            desktop.registered.contains(&"^!a".to_string()),
            "the hotkey was not registered: {:?}",
            desktop.registered
        );
        assert_eq!(report.output, vec!["hi".to_string()]);
    }

    /// The v1 accepts the name of a function of the script in the second
    /// parameter of the `Hotkey` command, and the function runs when the
    /// hotkey is pressed.
    ///
    /// Read in the CHM of the v1.1.37.02 (`Hotkey.htm`): the parameter is
    /// the name of a label, and the name of a function is accepted there
    /// as well.
    #[test]
    fn the_hotkey_of_the_v1_runs_the_function_of_the_script() {
        let script = "Hotkey, ^!a, theFunc\nreturn\ntheFunc() {\n    MsgBox hi\n}\n";
        let statements = crate::parse_with(script, crate::dialect::v1()).expect("the script parses");
        let mut desktop = Fake::new();
        desktop.fires = Some("^!a".to_string());
        let mut clock = TheClock;
        let report = Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10))
            .with_dialect(crate::dialect::v1())
            .run(&statements);
        assert!(report.ok, "the script failed: {:?}", report.error);
        assert_eq!(report.output, vec!["hi".to_string()]);
    }

    /// The v2 refuses a text as the action of a hotkey.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: `Hotkey "a", "b"` is
    /// "Parameter #2 of Hotkey is invalid.", and the tree says the same.
    #[test]
    fn the_v2_refuses_a_text_as_the_action_of_a_hotkey() {
        let script = "Hotkey(\"^a\", \"b\")\n";
        let statements = crate::parse(script).expect("the script parses");
        let mut desktop = Fake::new();
        let mut clock = TheClock;
        let report =
            Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10)).run(&statements);
        assert!(!report.ok, "the script was expected to fail");
        assert_eq!(
            report.error.unwrap(),
            "Parameter #2 of Hotkey is invalid."
        );
    }

    /// A script with no hotkey never asks the desktop about one.
    #[test]
    fn a_script_with_no_hotkey_asks_nothing() {
        let script = "MsgBox \"hello\"\n";
        let statements = crate::parse(script).expect("the script parses");
        let mut desktop = Fake::new();
        let mut clock = TheClock;
        let report =
            Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10)).run(&statements);
        assert!(report.ok, "the script failed: {:?}", report.error);
        assert!(desktop.registered.is_empty());
    }

    /// A window that is not there is not there: the hotkey that asks for
    /// it does not run.
    #[test]
    fn a_hotkey_of_a_window_that_is_not_there_does_not_run() {
        let script =
            "Callback(hk) {\n    MsgBox hk\n}\nHotIfWinExist \"Steam\"\nHotkey(\"^a\", Callback)\n";
        let statements = crate::parse(script).expect("the script parses");
        let mut desktop = Fake::new();
        let mut clock = TheClock;
        let report =
            Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10)).run(&statements);
        assert!(report.ok, "the script failed: {:?}", report.error);
        assert_eq!(desktop.registered, vec!["^a".to_string()]);
        assert!(
            report.output.is_empty(),
            "the hotkey ran: {:?}",
            report.output
        );
    }

    /// A window that is not there is not the active one, and so it is not
    /// active: the hotkey that asks for the opposite runs.
    #[test]
    fn a_hotkey_of_a_window_that_is_not_active_runs() {
        let script = "Callback(hk) {\n    MsgBox hk\n}\nHotIfWinNotActive \"Steam\"\nHotkey(\"^a\", Callback)\n";
        let statements = crate::parse(script).expect("the script parses");
        let mut desktop = Fake::new();
        let mut clock = TheClock;
        let report =
            Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10)).run(&statements);
        assert!(report.ok, "the script failed: {:?}", report.error);
        assert_eq!(report.output, vec!["^a".to_string()]);
    }

    /// The numbers of v2 are the ones the binary has.
    #[test]
    fn the_numbers_of_the_hotkeys_are_the_ones_of_v2() {
        let mut desktop = Fake::new();
        let mut clock = TheClock;
        let mut rt = Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10));
        assert_eq!(
            variable("hotkeyinterval", &mut rt).unwrap().unwrap(),
            Value::Int(2000)
        );
        assert_eq!(
            variable("maxhotkeysperinterval", &mut rt).unwrap().unwrap(),
            Value::Int(70)
        );
        // Measured on the binary of v2.0.19: the timeout of
        // the change of a hotkey is fifty until a script writes another one.
        assert_eq!(
            variable("hotkeymodifiertimeout", &mut rt).unwrap().unwrap(),
            Value::Int(50)
        );
    }

    /// The variables of the hotkeys carry the state of the last one that
    /// ran.
    #[test]
    fn the_variables_carry_the_state_of_the_hotkeys() {
        let mut desktop = Fake::new();
        let mut clock = TheClock;
        let mut rt = Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10));
        // A script that has not run a hotkey has no hotkey to name.
        assert_eq!(
            variable("thishotkey", &mut rt).unwrap().unwrap(),
            Value::Text("".into())
        );
        assert_eq!(
            variable("priorhotkey", &mut rt).unwrap().unwrap(),
            Value::Text("".into())
        );
        assert_eq!(
            variable("timesincepriorhotkey", &mut rt).unwrap().unwrap(),
            Value::Text("".into())
        );
        let shared = shared_of(&mut rt);
        shared.borrow_mut().current = Some(("^a".to_string(), 0));
        shared.borrow_mut().prior = Some(("a".to_string(), 0));
        assert_eq!(
            variable("thishotkey", &mut rt).unwrap().unwrap(),
            Value::Text("^a".into())
        );
        assert_eq!(
            variable("priorhotkey", &mut rt).unwrap().unwrap(),
            Value::Text("a".into())
        );
        assert_eq!(
            variable("timesincethishotkey", &mut rt).unwrap().unwrap(),
            Value::Int(0)
        );
    }

    /// Declarative v2 hotstrings (`::btw::by the way`, `:B0:foo::bar`), v1
    /// hotstrings, and functional replacement `Hotstring("::btw", "by the way")`
    /// register with the desktop, backspace over the abbreviation (unless
    /// `:B0:`), and type the replacement with the ending character after it.
    ///
    /// Measured on the binary of v2.0.33 (`scripts/hook-probes/hs-send.ahk`,
    /// read by `mark-of-the-send.py`): the `btw` and a space make the script
    /// send three backspaces, `by the way`, and the space again.
    #[test]
    fn declarative_and_functional_hotstrings_replace_text_end_to_end() {
        // 1. Declarative v2 hotstring: `::btw::by the way`
        let script = "::btw::by the way\nx := 1\n";
        let statements = crate::parse(script).expect("parses");
        let mut desktop = Fake::new();
        desktop.fires_raw = Some("btw ".to_string());
        let mut clock = TheClock;
        let report =
            Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10)).run(&statements);
        assert!(report.ok, "v2 declarative hotstring failed: {:?}", report.error);
        assert_eq!(desktop.registered, vec!["::btw".to_string()]);
        assert_eq!(desktop.pressed, vec!["BackSpace", "BackSpace", "BackSpace"]);
        assert_eq!(desktop.typed, vec!["by the way ".to_string()]);

        // 2. Declarative v2 hotstring with `:B0:` skips automatic backspacing
        let script_b0 = ":B0:foo::bar\nx := 1\n";
        let statements_b0 = crate::parse(script_b0).expect("parses");
        let mut desktop_b0 = Fake::new();
        desktop_b0.fires_raw = Some("foo ".to_string());
        let report_b0 = Runtime::with_clock(&mut desktop_b0, &mut clock, Duration::from_secs(10))
            .run(&statements_b0);
        assert!(report_b0.ok, "B0 hotstring failed: {:?}", report_b0.error);
        assert_eq!(desktop_b0.registered, vec![":B0:foo".to_string()]);
        assert!(desktop_b0.pressed.is_empty());
        assert_eq!(desktop_b0.typed, vec!["bar ".to_string()]);

        // 3. Functional replacement `Hotstring("::btw", "by the way")`
        let script_fn = "Hotstring(\"::btw\", \"by the way\")\nx := 1\n";
        let statements_fn = crate::parse(script_fn).expect("parses");
        let mut desktop_fn = Fake::new();
        desktop_fn.fires_raw = Some("btw ".to_string());
        let report_fn = Runtime::with_clock(&mut desktop_fn, &mut clock, Duration::from_secs(10))
            .run(&statements_fn);
        assert!(report_fn.ok, "functional replacement failed: {:?}", report_fn.error);
        assert_eq!(desktop_fn.registered, vec!["::btw".to_string()]);
        assert_eq!(
            desktop_fn.pressed,
            vec!["BackSpace", "BackSpace", "BackSpace"]
        );
        assert_eq!(desktop_fn.typed, vec!["by the way ".to_string()]);

        // 4. Declarative v1 hotstring: `::btw::by the way`
        let script_v1 = "x := 1\n::btw::by the way\n";
        let statements_v1 =
            crate::parse_with(script_v1, crate::dialect::v1()).expect("v1 parses");
        let mut desktop_v1 = Fake::new();
        desktop_v1.fires_raw = Some("btw ".to_string());
        let report_v1 = Runtime::with_clock(&mut desktop_v1, &mut clock, Duration::from_secs(10))
            .with_dialect(crate::dialect::v1())
            .run(&statements_v1);
        assert!(report_v1.ok, "v1 declarative hotstring failed: {:?}", report_v1.error);
        assert_eq!(desktop_v1.registered, vec!["::btw".to_string()]);
        assert_eq!(
            desktop_v1.pressed,
            vec!["BackSpace", "BackSpace", "BackSpace"]
        );
        assert_eq!(desktop_v1.typed, vec!["by the way ".to_string()]);

        // 5. Hook prefix `$` and right-side prefix `>^`
        let hook_spec = parse("$^a", true).unwrap();
        assert!(hook_spec.use_hook);
        assert_eq!(hook_spec.modifiers, vec!["ctrl".to_string()]);
        let rctrl_spec = parse(">^a", true).unwrap();
        assert_eq!(rctrl_spec.modifiers, vec!["rctrl".to_string()]);
        assert!(parse("CapsLock & +", true).is_ok());

        // Multi-byte UTF-8 specs near the trailing 3-byte ` Up` check must not panic.
        assert!(parse("€a", false).is_err());
        assert!(parse("€a", true).is_err());
        assert!(parse("日本語a", false).is_err());
        assert!(parse("日本語a", true).is_err());
        let euro_up = parse("€ up", false);
        assert!(euro_up.is_err());
    }
}

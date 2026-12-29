//! The parameters of the v1 that want a number.
//!
//! Measured on the CHM of AutoHotkey v1.1.37.02 and on the binary the v1 does not check the kind of the arguments of a
//! built-in. The parameter that wants a number takes the number that the text
//! of it starts with -- "65abc" is 65 -- and the hex of the v1 is a number:
//! "0x10" is 16.
//!
//! The documentation of the v1 says which parameter is a number: "Numeric
//! parameters accept a literal number or an expression, and can be identified
//! by phrasing like 'This parameter can be an expression.'".
//!
//! The built-in that reads the number of its arguments by itself is not in
//! this table: the rule of it is the one of the built-in, and the rule of the
//! table is not its own. The math of the v1 and the `Chr` are such, and the
//! module of the math of the v1 reads the numbers by itself.

/// The parameters that want a number, by the name of the built-in and the
/// places of the parameters.
///
/// The places are the ones of the v1: the command of the v1 writes into a
/// variable of the script, and that variable is a parameter of its own.
const THE_NUMBERS: &[(&str, &[u8])] = &[
    // The commands of the v1.
    //
    // The number of the seconds that the command waits, and the number of
    // what it waits for.
    ("ClipWait", &[0, 1]),
    // The value of the arithmetic of a variable of the script.
    ("EnvAdd", &[1]),
    ("EnvDiv", &[1]),
    ("EnvMult", &[1]),
    ("EnvSub", &[1]),
    // The code that the script leaves.
    ("Exit", &[0]),
    ("ExitApp", &[0]),
    // Whether the file is written over the one that is there.
    ("FileCopy", &[2]),
    ("FileInstall", &[2]),
    ("FileMove", &[2]),
    // The place of the mouse, the number of the clicks and the speed.
    ("MouseClick", &[1, 2, 3, 4]),
    ("MouseClickDrag", &[1, 2, 3, 4, 5]),
    ("MouseMove", &[0, 1, 2]),
    // The place of the pixel.
    ("PixelGetColor", &[1, 2]),
    // The bounds of the number, and the seed of the generator.
    ("Random", &[1, 2, 3]),
    // The level of the keyboard.
    ("SendLevel", &[0]),
    // The message, its two parameters and the wait of the answer.
    ("SendMessage", &[0, 1, 2, 8]),
    ("PostMessage", &[0, 1, 2]),
    // The line that FileReadLine reads: the number is an expression, and
    // a text that is not a pure number is a variable of the v1 (the name
    // of a variable of the v1 may begin with a digit).
    ("FileReadLine", &[2]),
    // The speed of the mouse.
    ("SetDefaultMouseSpeed", &[0]),
    // The delay of the keyboard, and the duration of the press.
    ("SetKeyDelay", &[0, 1]),
    // The delay of the mouse.
    ("SetMouseDelay", &[0]),
    // The delay of the script.
    ("Sleep", &[0]),
    // The frequency of the sound, and its duration.
    ("SoundBeep", &[0, 1]),
    // Legacy String* commands whose position/count parameters accept expressions.
    ("StringMid", &[2, 3]),
    ("StringLeft", &[2]),
    ("StringRight", &[2]),
    ("StringTrimLeft", &[2]),
    ("StringTrimRight", &[2]),
    ("StringGetPos", &[4]),
    // The functions of the v1.
    //
    // The place where the search begins, and the occurrence that the caller
    // wants.
    ("InStr", &[3, 4]),
    // The number of the parts that the caller wants.
    ("StrSplit", &[3]),
    // The place where the text begins, and the number of the characters.
    ("SubStr", &[1, 2]),
    // The capacity that the caller asks for.
    ("VarSetCapacity", &[1]),
];

/// Whether the parameter at this place of this built-in wants a number.
///
/// The name of the built-in may come in any case: the parser writes it in
/// lower case, and the table of the built-ins writes it as it is spelled.
pub(crate) fn wants_a_number(name: &str, index: usize) -> bool {
    THE_NUMBERS.iter().any(|(built_in, places)| {
        built_in.eq_ignore_ascii_case(name) && places.contains(&(index as u8))
    })
}

/// Whether the parameter at this place of the `Transform` of the v1 wants a
/// number.
///
/// Read in the source of v1.1.37.02 (`script.cpp`, `ArgIsNumeric`): the
/// third and the fourth parameter of the `Transform` are expression-capable
/// for every sub-command but `Asc`, `Deref`, `Html` and the one that is not
/// a sub-command at all. The `Unicode` is not a sub-command of this build.
pub(crate) fn the_transform_wants_a_number(subcommand: &str, index: usize) -> bool {
    if index != 2 && index != 3 {
        return false;
    }
    let subcommand = subcommand.trim().to_ascii_lowercase();
    matches!(
        subcommand.as_str(),
        "chr"
            | "mod"
            | "exp"
            | "sqrt"
            | "log"
            | "ln"
            | "round"
            | "ceil"
            | "floor"
            | "abs"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "pow"
            | "bitnot"
            | "bitand"
            | "bitor"
            | "bitxor"
            | "bitshiftleft"
            | "bitshiftright"
    )
}

/// The output variables that may be blank, by the name of the command and
/// the places of the parameters.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `WinGetPos, , , w, h`
/// leaves the first two outputs out, and the load accepts it; the
/// `StringLen, , abc` is refused.
const THE_BLANK_OUTPUTS: &[(&str, &[u8])] = &[
    ("WinGetPos", &[0, 1, 2, 3]),
    ("MouseGetPos", &[0, 1, 2, 3]),
    ("ControlGetPos", &[0, 1, 2, 3]),
    ("FileGetShortcut", &[1, 2, 3, 4, 5, 6, 7]),
    ("SplitPath", &[1, 2, 3, 4, 5]),
    ("Random", &[0]),
    ("Run", &[3]),
    ("RunWait", &[3]),
    // Measured on the binary of v1.1.37.02: the two outputs of the
    // `PixelSearch` and of the `ImageSearch` may be left out: the
    // `PixelSearch, , , CenterX, 1, CenterX, 1, 0xF3F3F3, 0, Fast` loads,
    // and the `ImageSearch, , , , , a.png` is refused with the complaint
    // about the third through the seventh parameters.
    ("PixelSearch", &[0, 1]),
    ("ImageSearch", &[0, 1]),
];

/// Whether the output variable at this place of this command may be blank.
pub(crate) fn the_output_may_be_blank(name: &str, index: usize) -> bool {
    THE_BLANK_OUTPUTS.iter().any(|(built_in, places)| {
        built_in.eq_ignore_ascii_case(name) && places.contains(&(index as u8))
    })
}

/// The parameters that keep the text of them, by the name of the built-in and
/// the places of the parameters.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the amount
/// of the `EnvAdd` and of the `EnvSub` is the text of it when it is not an
/// expression, and the command reads the text: the "5abc" is not a number,
/// and the `EnvAdd` leaves the variable empty.
const THE_TEXTS: &[(&str, &[u8])] = &[
    // The amount of the arithmetic of a variable of the script.
    ("EnvAdd", &[1]),
    ("EnvDiv", &[1]),
    ("EnvMult", &[1]),
    ("EnvSub", &[1]),
    // The bounds of the `Random` of the v1: the handler reads the text of
    // them, because the float path is chosen when the text is a float
    // (`script.cpp`, `ACT_RANDOM`, `IsPureNumeric` of `ARG2`/`ARG3`).
    ("Random", &[1, 2]),
];

/// Whether the parameter at this place of this built-in keeps its text.
///
/// The name of the built-in may come in any case: the parser writes it in
/// lower case, and the table of the built-ins writes it as it is spelled.
pub(crate) fn keeps_its_text(name: &str, index: usize) -> bool {
    THE_TEXTS.iter().any(|(built_in, places)| {
        built_in.eq_ignore_ascii_case(name) && places.contains(&(index as u8))
    })
}

//! The dialects that the runtime speaks.
//!
//! The tree speaks AutoHotkey v2.0.34: that is the dialect of every script
//! that does not ask for another one, and the tables of `builtins.rs` and
//! `variables.rs` are its tables. The v1 is the legacy dialect of
//! AutoHotkey, measured on the binary of v1.1.37.02, and it
//! lives beside the v2: a table of its own names and a set of rules of its
//! own.
//!
//! A dialect is a trait, so the runtime and the parser ask the dialect
//! instead of asking the tables of the v2. The gate is the `--dialect=v1`
//! of the runner: without it the tree speaks the v2, and with it the tree
//! speaks the v1.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::ast::AssignOp;
use crate::builtins::Builtin;
use crate::runtime::{Runtime, RuntimeError, Value};

/// The name of a word of the dialect, with the first letter in upper case.
///
/// The words that want a parameter name themselves in the complaint that
/// they make: the name of the v2 is the word with the first letter in
/// upper case, and it is "If", "Until", "While" and "Goto".
fn the_name_of_the_word(word: &str) -> String {
    let mut characters = word.chars();
    match characters.next() {
        Some(first) => {
            let mut name = String::new();
            name.push_str(&first.to_uppercase().to_string());
            name.push_str(characters.as_str());
            name
        }
        None => String::new(),
    }
}

/// The refusal of the number of the parameters of a command.
///
/// The dialect answers with the complaint that it writes, and the parser
/// writes the text of the command that follows it.
#[derive(Debug, Clone, PartialEq)]
pub enum TheRefusalOfTheArity {
    /// The command does not have the parameters that it wants: the name of
    /// the command and the number of them are named.
    AtLeast {
        /// The name of the command, the way the dialect writes it.
        name: &'static str,
        /// The number of the parameters that the command wants.
        number: u8,
    },
    /// The parameter of this place has to be there.
    Required {
        /// The place of the parameter.
        number: u8,
    },
    /// The parameters of these places have to be there, the two of them
    /// together.
    RequiredTogether {
        /// The place of the first parameter.
        first: u8,
        /// The place of the second parameter.
        second: u8,
    },
}

/// The label that a parameter of a command names.
///
/// Measured on the binary of v1.1.37.02: the `GroupAdd` names
/// a label of the script in its fourth parameter, the `Hotkey` in its second
/// and the `SetTimer` in its first, and the label that is not there is
/// refused when the script loads. The action of a hotkey and the body of a
/// timer may be a function of the script, and the name of the function is
/// accepted there.
#[derive(Debug, Clone, PartialEq)]
pub enum TheLabelOfACommand {
    /// The parameter names a label of the script.
    Label(usize),
    /// The parameter names a label of the script or a function of it.
    LabelOrFunction(usize),
}

/// The dialect that the runtime speaks.
///
/// Every rule of the tree that is not the same in the two dialects is a
/// method of this trait, and the tree asks the dialect before it does
/// anything. The rules are the ones that were measured on the binaries.
pub trait Dialect: Sync {
    /// The name of the dialect, for the report of the runner.
    ///
    /// The dialects of this tree are `v2` and `v1`. They are names, not
    /// versions of a product: the `#Requires` directive compares against
    /// them, and a script that needs `v2` runs in the v2 dialect and is
    /// refused in the v1 one.
    fn name(&self) -> &'static str;

    /// The name that parses the script again: the one a worker thread
    /// uses to read the source on its own side. The default is the name;
    /// the dialects that share a name tell themselves apart here.
    fn the_name_to_parse_again(&self) -> &'static str {
        self.name()
    }

    /// Whether this is the legacy dialect, the v1.
    ///
    /// WHY: some names take their parameters in a different order in the two
    /// dialects -- the `FileInstall` of the v1 takes the overwrite flag as its
    /// fourth parameter and the v2 takes it as its third -- and the handler
    /// of such a name asks the dialect which of the two it is running.
    fn is_the_v1(&self) -> bool {
        false
    }

    /// Whether this dialect is KeySharp (`ks` or `ks20`).
    fn is_keysharp(&self) -> bool {
        false
    }

    /// The version of the interpreter that the dialect stands for.
    ///
    /// The `#Requires` directive of mainline AutoHotkey names a version and
    /// not a dialect -- `#Requires AutoHotkey v2.0.34` -- and the comparison
    /// is numeric. The numbers here are the versions of the binaries whose
    /// tables this tree carries: the surface of the v2 is the one of 2.0.34,
    /// and the surface of the v1 is the one of 1.1.37.02.
    ///
    /// Measured on the binary of v2.0.19: `v2.0.0` and `v2` are
    /// met, `v2.0.20` and `v2.1` are not, and a requirement of another major
    /// version is not met by the v2 -- `#Requires AutoHotkey v1.1` is refused
    /// by 2.0.19 even though 2.0.19 is the later version. The release of
    /// the tree is 2.0.34, and the comparison is the same: the numbers are
    /// compared, and the v2.0.32 meets a requirement of 2.0.0 and of v2.
    fn version(&self) -> (u16, u16, u16, u16) {
        (0, 0, 0, 0)
    }

    /// The interpreter that the dialect stands for, the way the upstream
    /// writes it in the message of a refused `#Requires`.
    ///
    /// Measured on the binaries of both dialects: the v2.0.33 writes "AutoHotkey
    /// v2.0.33 64-bit" and the v1.1.37.02 writes "AutoHotkey v1.1.37.02 Unicode
    /// 64-bit" -- the v1 names the encoding as well. The name is the one of the
    /// upstream, because the message is the one that a script of the other
    /// implementation reads.
    fn the_current_interpreter(&self) -> String {
        let (major, minor, patch, build) = self.version();
        let bits = core::mem::size_of::<usize>() * 8;
        if self.is_the_v1() {
            format!("AutoHotkey v{major}.{minor}.{patch}.{build:02} Unicode {bits}-bit")
        } else {
            format!("AutoHotkey v{major}.{minor}.{patch} {bits}-bit")
        }
    }

    /// Whether the newline that is inside a bracket does not end the
    /// expression.
    ///
    /// Measured on the binary of the v2.0.33: inside the parenthesis of a
    /// call and inside the bracket of an array, the newline is not the end of
    /// the expression, and the values of the line that follows are a part of
    /// it: the `f("a"` of one line and the `"b")` of the next is one
    /// argument, "ab".
    ///
    /// The v1 is the other way: the list of the arguments that is not closed
    /// does not go on to the line that comes next.
    fn the_newline_inside_a_bracket_continues_the_expression(&self) -> bool {
        true
    }

    /// Whether the list that a bracket opens ends at the end of the line.
    ///
    /// Measured on the binary of v1.1.37.02: the line that comes after a line
    /// whose bracket is not closed is a line of its own, unless it begins with
    /// a continuation line of the v1 -- `x := (1,` and `, 2)` is one line, and
    /// `x := (1` and `+ 2)` is one line. A line that begins with a value or
    /// with a bracket that closes nothing is a line of its own, and the v1
    /// refuses it when it holds no action.
    ///
    /// The v2 is the other way: the list may be written in more than one line.
    fn the_list_ends_at_the_end_of_the_line(&self) -> bool {
        false
    }

    /// Whether a line that begins with a bracket that closes nothing holds no
    /// action.
    ///
    /// Measured on the binary of v1.1.37.02: a line that begins with `)` or
    /// `]` -- and that does not close a section -- is refused at the load with
    /// "This line does not contain a recognized action." and the line itself,
    /// without its comment and without the whitespace around it.
    ///
    /// The v2 is the other way: the bracket is the end of the value of the line
    /// above it, or the "Unexpected" of a bracket that closes nothing.
    fn the_line_that_begins_with_a_closing_bracket_holds_no_action(&self) -> bool {
        false
    }

    /// Whether the escape that comes right after the name of a command is a
    /// part of the name.
    ///
    /// Measured on the binary of v1.1.37.02: the name of a command of the v1
    /// ends at the first delimiter that is not escaped, so the
    /// `` FileAppend`, hi, * `` is the name `` FileAppend`, `` and the
    /// `` FileAppend` , hi `` is the name `` FileAppend`  `` -- both are lines
    /// that hold no action, and the v1 names the whole line. The comma that
    /// follows the name of the `FileAppend, a`, b, *` is not escaped, so the
    /// command writes `a, b`.
    fn the_escape_after_the_name_of_a_command_is_a_part_of_the_name(&self) -> bool {
        false
    }

    /// Whether the refusal of a bracket that is not closed waits for the lines
    /// that come after it.
    ///
    /// Measured on the binary of v1.1.37.02: a line that holds no action is
    /// reported even when a line before it has a bracket that is not closed --
    /// `x := (1` and `)` is refused with the `)`, and `x := (1` and an action
    /// and `)` is refused with the `)` too. The refusal of the bracket is the
    /// one that is reported when no line that comes after it holds no action.
    fn the_refusal_of_a_bracket_that_is_not_closed_waits_for_the_lines_that_come(&self) -> bool {
        false
    }

    /// Whether the list of the parameters of a declaration may be written in
    /// more than one line.
    ///
    /// Measured on the binary of the v2.0.33: the list may be written in more
    /// than one line: the `F(a,` of one line and the `b := 0)` of the next is
    /// one declaration with two parameters, and the tree refused it with
    /// "Missing parameter name.".
    ///
    /// The v1 is the other way: the v1 refuses the list that is written in
    /// more than one line.
    fn the_list_of_the_parameters_may_be_written_in_more_than_one_line(&self) -> bool {
        true
    }

    /// Whether the name that the script builds may carry an index.
    ///
    /// Measured on the binary of the v2.0.33: the name that the script builds
    /// may carry an index: the `x.%a[1]%` is the variable whose name is the
    /// "a[1]", and the tree refused it with "Missing ending "%"" because the
    /// bracket was not a part of the operand of the percent sign.
    ///
    /// The v1 is the other way: the text that is between the percent signs of
    /// the v1 is the name of a variable and not an expression, and the v1
    /// refuses the `x.%a[1]%`.
    fn the_operand_of_the_percent_sign_may_carry_a_bracket(&self) -> bool {
        true
    }

    /// Whether the name that the percent sign opens and does not close is
    /// refused by the bracket that comes after it.
    ///
    /// Measured on the binary of the v2.0.33 on 2026-11-26: the name that the
    /// percent sign opens ends at the percent sign that closes it, and the
    /// bracket that closes nothing is the failure: the `msgbox % "[" str1
    /// "]")` is refused with "Unexpected ")" and the line, and not with the
    /// missing ending of the name. The bracket that opens and does not close is
    /// a failure too: the `x := % "a" [1` is refused with "Missing "]"" and
    /// the line.
    ///
    /// The v1 is the other way: the text that is between the percent signs of
    /// the v1 is the name of a variable and not an expression, and the v1
    /// refuses the name that is not closed with a complaint of its own.
    fn the_unclosed_name_is_refused_by_the_bracket(&self) -> bool {
        true
    }

    /// Whether the body of a hotkey is a scope of its own.
    ///
    /// Measured on the binary of the v2.0.33: the body of a hotkey is the
    /// body of a function, and the `local` and the `static` are declarations
    /// in it: the `F3:: { static lastActivated := "" }` is a script that
    /// loads, and the `static` alone is a declaration of no name that the
    /// body of a hotkey accepts too.
    ///
    /// The v1 is the other way: the body of a hotkey is the body of the
    /// script, and the `local` of it is a line that holds no action.
    fn the_body_of_a_hotkey_is_a_scope(&self) -> bool {
        true
    }

    /// Whether the line of a command that ends with a comma continues on the
    /// line that follows.
    ///
    /// Measured on the binary of the v2.0.33: the command of the v2 is a
    /// call whose parentheses are not written, and the line that ends with a
    /// comma continues on the line that follows: the `MsgBox "a",` of one
    /// line and the `"b",` of the next are one call with two arguments. The
    /// empty lines and the comments between the two are not a part of it.
    ///
    /// The line that does not end with a comma does not continue: the
    /// `MsgBox "a"` of one line and the `"b"` of the next are two lines, and
    /// the second one holds no action.
    ///
    /// The v1 is the other way: the command of the v1 is a command, and the
    /// comma at the end of its line does not open the line that follows.
    fn the_line_of_a_command_that_ends_with_a_comma_continues(&self) -> bool {
        true
    }

    /// Whether the hotkey carries the condition of the `#HotIf` that comes
    /// before it.
    ///
    /// Measured on the binary of the v2.0.33: the hotkey of the v2 is the
    /// name of it and the condition of the `#HotIf` that comes before it, and
    /// the condition is the text of it: the same name under two different
    /// conditions is two hotkeys, and the same name under the same condition
    /// is one hotkey written twice, which is refused with "Duplicate
    /// hotkey.". The `#HotIf` with no expression takes the condition away,
    /// and the hotkey that follows it is a hotkey without a condition.
    ///
    /// The v1 is the other way: the hotkey of the v1 is the name of it, and
    /// the name that is written twice is always a duplicate.
    fn the_hotkey_carries_the_condition_of_the_hot_if(&self) -> bool {
        true
    }

    /// The built-ins that the dialect carries.
    fn builtins(&self) -> &'static [Builtin];

    /// The table of the names of the dialect, and the table of the names
    /// that the tree does not carry yet.
    ///
    /// The tables are read when the crate is compiled, and the surface of
    /// the dialect is the list of its names.
    fn tables(&self) -> (&'static str, &'static str);

    /// Whether the dialect carries the built-in variable of this name.
    ///
    /// The name is the one that the dialect spells: `A_Clipboard` and not
    /// `Clipboard`.
    fn carries_variable(&self, name: &str) -> bool;

    /// Whether the name, as the script spells it at run time, is a
    /// built-in variable of the dialect.
    ///
    /// The surface asks `carries_variable` with the spelling of the table,
    /// which carries the names without the prefix; the runtime asks this
    /// one with the name the script wrote. The v2 spells every built-in
    /// variable with the prefix, so a local called `temp` is not the
    /// built-in `A_Temp`; the v1 takes the bare name as well.
    fn carries_variable_at_run_time(&self, name: &str) -> bool {
        self.carries_variable(name)
    }

    /// The reason the dialect does not answer the built-in variable.
    ///
    /// `None` means the dialect answers the name.
    fn refusal_of_variable(&self, name: &str) -> Option<&'static str>;

    /// The place of the argument of this function that asks for the name of a
    /// variable.
    ///
    /// Measured on the binary of v1.1.37.02: the `IsSet` of
    /// the v1 asks for the name of the variable and not for its value --
    /// `IsSet(x)` asks whether the variable `x` has a value -- and the
    /// dialect says so. The v2 has no function that asks for a name.
    fn the_place_of_the_argument_that_wants_the_name(&self, name: &str) -> Option<usize> {
        let _ = name;
        None
    }

    /// The place of the argument of this function that asks for the variable
    /// of the caller and not for its value.
    ///
    /// Measured on the binary of v1.1.37.02: the
    /// `VarSetCapacity` of the v1 takes the variable of the caller and not
    /// its value -- `VarSetCapacity(y, 100)` empties `y`, and a text that is
    /// not the name of a variable is refused with the number zero -- and the
    /// variable is the first argument. The `StrReplace` of the v1 writes the
    /// number of the replacements into the variable of the fourth argument.
    /// The v2 writes the reference in the call itself (`&y`).
    fn the_place_of_the_argument_that_wants_the_variable(&self, name: &str) -> Option<usize> {
        let _ = name;
        None
    }

    /// Whether every argument of this function that is a naked variable
    /// keeps the variable of the caller.
    ///
    /// Measured on the binary of v1.1.37.02: the `DllCall`
    /// of the v1 writes the answer of the machine into the variable that
    /// the parameter names, and the variable of the caller is the one
    /// that receives it. The source of the v1 says it at the line 13619 of
    /// `script2.cpp`: "Output parameters are copied back only if its
    /// counterpart parameter is a naked variable."
    ///
    /// A script of the v1 needs it: the
    /// `DllCall("gdiplus\GdipCreateFontFromDC", "UPtr", dc, "UPtr*",
    /// pfont)` leaves the pointer of the font in `pfont`, and without it
    /// the class of the button of image says "Couldn't get button's font!"
    /// and the button shows no icon.
    fn every_argument_that_is_a_variable_keeps_it(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// Whether a native call takes the buffer of the variable of the caller
    /// when the type of the argument is a text.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the
    /// `DllCall("kernel32\lstrlenW", "Str", x)` of a script whose `x` holds
    /// the number 1149 answers four -- the length of the text of the
    /// number -- and the machine writes its text into the buffer of the
    /// variable:
    /// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
    /// "1149.99", "Ptr", 0, "Str", Text1, "Int", 10)` leaves the currency in
    /// `Text1`.
    ///
    /// The v1 takes the variable of the caller for every argument of its
    /// native calls, and the tree asks it before it asks this.
    fn the_native_call_takes_the_buffer_of_the_variable(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case("DllCall")
    }

    /// Whether a native call refuses a text that is not null-terminated
    /// inside the buffer of the variable.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the
    /// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
    /// "1149.99", "Ptr", 0, "Str", Text1, "Int", 10)` of a script whose
    /// `Text1` holds "ab" is refused with "String not null-terminated.".
    ///
    /// The v1 does not refuse it: the call goes, and the buffer of the
    /// variable holds the text that the machine wrote.
    fn the_native_call_checks_that_the_text_is_terminated(&self) -> bool {
        true
    }

    /// Whether a native call keeps the length of the variable that it
    /// writes into.
    ///
    /// Measured on the binary of v1.1.37.02: the
    /// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
    /// "1149.99", "Ptr", 0, "Str", x, "Int", 10)` of a script whose `x` had a
    /// room of six characters leaves a variable of six characters, and the
    /// text in it is the text that fits in the room.
    ///
    /// The v2 gives the variable the text that the machine wrote.
    fn the_native_call_keeps_the_length_of_the_variable(&self) -> bool {
        false
    }

    /// Whether the index that has a comma is a chain.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `a[1, 2]` of the v1 is the item 2 of the item 1 of `a`, and the
    /// item of a value that is not an object is the empty text. The v2
    /// gives the item to the class of the script with the two parameters.
    fn the_index_with_a_comma_is_a_chain(&self) -> bool {
        false
    }

    /// Whether the dialect refuses the call of a function at the load.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 refuses
    /// the call of a name that is not a function at the load -- "Call to
    /// nonexistent function." -- and it refuses the number of the arguments
    /// that is wrong at the load too, and it names the call as it was
    /// written. The v2 refuses the two at the run, and a name that is not a
    /// function is a variable of the script whose value is called.
    fn refuses_the_call_of_a_function_at_the_load(&self) -> bool {
        false
    }

    /// Whether the number of the arguments of a call to a function that the
    /// script resolves is checked when the script loads.
    ///
    /// Measured on the binary of v2.0.19: the v2 checks the arity of a call
    /// to a built-in or to a function of the script at the load -- the
    /// `StrLen("a", "b")` is refused before the script runs -- while a call
    /// to a name that is a variable is checked at the run.
    fn the_arity_of_the_call_is_checked_at_the_load(&self) -> bool {
        false
    }

    /// Whether the command of the v1 has to be a command of the dialect.
    ///
    /// Measured on the binary of v1.1.37.02: a function of the
    /// v1 is not a command: `StrLen "abc"` is a line that holds no action,
    /// and the load refuses it with the text of the line. The v2 has no
    /// command at all.
    fn the_command_has_to_be_a_command(&self) -> bool {
        false
    }

    /// Whether the command of this name has a body.
    ///
    /// Measured on the binary of v1.1.37.02: the `IfInString`
    /// and the `IfMsgBox` of the v1 have an action: the command that is on
    /// the same line, the block, or the statement of the next line. The v2
    /// has no command that has a body.
    fn the_command_has_a_body(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// Whether the command of this name is the `else` of the v1.
    ///
    /// Measured on the binary of v1.1.37.02: the `else` of the
    /// v1 is a command of its own, and it takes no parameter. It is the
    /// action of the other side of the `if` that comes before it.
    fn the_command_is_the_else(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// Whether the word is the name of a command of the dialect that the
    /// parser reads as a statement.
    ///
    /// Measured on the binary of v1.1.37.02: the `break`, the `continue`,
    /// the `return` and the `goto` are commands of the v1, and the one that
    /// is the action of a command that has a body is the statement of the
    /// language and not a parameter of the command: the `IfMsgBox, No, break`
    /// runs the break and not a text of the `IfMsgBox`.
    fn the_statement_is_a_command(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// Whether the hotstring directive refuses an option that is not one of
    /// them.
    ///
    /// Measured on the binary of v2.0.33: the `#Hotstring` of the v2 refuses
    /// an option that is not one of them with "Invalid option." and the text
    /// that is from it to the end of the options.
    ///
    /// Measured on the binary of v1.1.37.02: the `#Hotstring` of the v1
    /// refuses nothing: the `#Hotstring, Bogus` loads.
    fn the_hotstring_directive_refuses_an_unknown_option(&self) -> bool {
        true
    }

    /// Whether the escape that carries a percent sign makes it a literal.
    ///
    /// Measured on the binary of v1.1.37.02: the escape of the v1 makes the
    /// character that it carries a literal, and the percent sign that it
    /// carries does not open the name of a variable: the `MsgBox `%x`` is the
    /// command with the text "%x".
    ///
    /// The v2 reads the escape of an operator as the operator itself, and the
    /// percent sign is not one of them.
    fn the_escaped_percent_sign_is_a_literal(&self) -> bool {
        false
    }

    /// Whether the `if` of the dialect takes the text that follows the
    /// condition on the line of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `if` of the v1 parses the text that follows the condition and does
    /// not run it -- the `if (1) FileDelete, marker.txt` leaves the file
    /// where it is -- and the body of the `if` is the line that comes next.
    /// The v2 refuses the text with "Unexpected \"If\"".
    fn the_if_may_carry_a_tail(&self) -> bool {
        false
    }

    /// Whether the `if` of the dialect may be the legacy one, that compares
    /// a variable with the text that comes after it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// legacy `if` of the v1 compares the value of a variable with the text
    /// that comes after the operator, and the text is not an expression: the
    /// `if x = 1 + 1` compares the value of `x` with the text "1 + 1". The
    /// v2 has no legacy `if`: the `x = 1` is a comparison of the value of `x`
    /// with the number 1.
    fn the_if_may_be_a_legacy_comparison(&self) -> bool {
        false
    }

    /// Whether the `if` and the `while` of the dialect may come inside the
    /// line of the condition of an `if`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// v1 accepts the `if (0) if (1) x := 1`, and the construct that comes
    /// inside the line has no body of its own: its condition is a part of
    /// the condition that holds it. The v2 refuses the `if` that comes
    /// inside an expression.
    fn the_control_flow_may_be_a_value(&self) -> bool {
        false
    }

    /// Whether the bracket that a message names is named alone.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the bracket and nothing else: the `x := (1` is a "Missing ")" and
    /// the line of the script is not under it. The v2 names the line of the
    /// script under it.
    fn the_bracket_is_named_alone(&self) -> bool {
        false
    }

    /// Whether the brace that closes a block names the text of its line.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the brace and nothing else: the `y := 2 }` of the line that comes
    /// after the `if (1) {` is an "Unexpected "}"" with no text under it. The
    /// v2 names the line of the script under it.
    fn the_closing_brace_names_the_text(&self) -> bool {
        true
    }

    /// Whether the body of a construct may be missing.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes none of them: the `if (1)` that is the last line of the script
    /// is a script that loads, and the `else` that has no body is a script
    /// that loads too. The v2 refuses the construct that has no body, and it
    /// says so in its own words: "Unexpected "If"".
    fn the_body_may_be_missing(&self) -> bool {
        false
    }

    /// Whether the assignment may have no value.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `y :=` writes the empty text, and the line that comes is a statement
    /// of its own: the `y :=` with a `3 + 4` under it is a line that holds
    /// no action. The v2 continues the assignment on the line that comes.
    fn the_assignment_may_have_no_value(&self) -> bool {
        false
    }

    /// Whether the assignment continues the tail of the `if`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `:=` at the end of the tail is an operator, and the tail takes the
    /// line that comes with it: the `if (0) x := 1, y :=` with a
    /// `FileAppend, A, done` under it does not run the body of the `if`.
    fn the_assignment_continues_the_tail(&self) -> bool {
        false
    }

    /// Whether the space between two values is what makes them one value.
    ///
    /// Measured on the binary of v2.0.19: two values side by
    /// side are one value, and the space between them is what makes it so.
    /// The v2 refuses the pair that has no space, and it names the value that
    /// came too close.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not ask for the space: the `x := "a""b"` is the text `a"b`.
    fn the_space_separates_the_values(&self) -> bool {
        true
    }

    /// Whether the quote of a text escapes itself.
    ///
    /// Measured on the binary of v2.0.19: the escape of the v2
    /// is the backtick, and the quote of the text is the character that
    /// closes it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// quote of the v1 escapes itself: the `"a""b"` is the text `a"b`.
    fn the_quote_escapes_the_quote(&self) -> bool {
        false
    }

    /// The escape of the dialect: the backtick and the character that follows.
    ///
    /// Measured on the binary of v2.0.19: `n is a linefeed, `r
    /// a carriage return, `t a tab, `s a space, and the character that is not
    /// an escape of the dialect is the character itself.
    fn the_escape_of_the_dialect(&self, next: char) -> char {
        match next {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'a' => '\u{7}',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'v' => '\u{b}',
            '0' => '\0',
            's' => ' ',
            other => other,
        }
    }

    /// Whether the escape of the dialect may be in a name.
    ///
    /// Measured on the binary of v1.1.37.02: the name of the v1
    /// may carry the escape, and the escape is expanded before the name is
    /// looked at: the `x := a`c` is the name "ac", and the `x := a`b` is the
    /// name "`a<backspace>`", which is not a legal name of a variable. The v2
    /// refuses the backtick outside of a text.
    fn the_escape_may_be_in_a_name(&self) -> bool {
        false
    }

    /// Whether the escape of the dialect protects the quote of a text.
    ///
    /// Measured on the binary of v1.1.37.02: the escape of the
    /// v1 does not protect the quote of a text: the `x := "a`"b"` is the text
    /// "a" and the name `b"`, which is not a legal name of a variable.
    fn the_escape_protects_the_quote_of_a_text(&self) -> bool {
        true
    }

    /// Whether the words of the language may be the name of a variable.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// words of the v1 may be the name of a variable: the `while := 5`
    /// writes the variable "while", and the `x := while` reads it. The v2
    /// refuses the words that it reserves.
    ///
    /// The words that keep their meaning in the v1 are the operators (`and`,
    /// `or` and `not`), the values (`true` and `false`) and the `if`, that is
    /// a command.
    fn the_words_may_be_the_name_of_a_variable(&self) -> bool {
        false
    }

    /// Whether the count of the loop is a number and not an expression.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// count of the `Loop` of the v1 is a number and not an expression: the
    /// `loop n` is skipped, and so are the `loop 1+1` and the `loop 2.7`.
    /// The v2 reads the count as an expression.
    fn the_count_of_the_loop_is_a_number(&self) -> bool {
        false
    }

    /// Whether the brace that opens the body of a loop is the one that is
    /// at the end of the line.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// brace that opens the body of the loop of the v1 is the one that is
    /// at the end of the line of it. The text that follows it on the line
    /// is the text of the count: the `loop { break }` is a loop of files
    /// whose pattern is the text "{ break }", and it has no turn.
    ///
    /// The v2 reads the body of the loop on the line of it, and the brace
    /// that is not at the end of the line is refused.
    fn the_brace_of_the_body_of_the_loop_is_at_the_end_of_the_line(&self) -> bool {
        false
    }

    /// Whether the `for` of the dialect is the one of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `for` of the v1 walks the keys of an array -- the `for i in [10,20]`
    /// gives 1 and 2 to the `i` -- and it walks nothing when the source is
    /// not an array: the `for i in 5` has no turn and it does not fail. The
    /// v2 gives the values to the name and refuses a source that is not an
    /// object. The v1 also names the word that is missing: "This \"For\" is
    /// missing its \"in\".".
    fn the_for_is_the_one_of_the_v1(&self) -> bool {
        false
    }

    /// Whether the name of a variable may not carry an illegal character.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name of the v1 may not carry a quote: the `x := a"b"` is refused with
    /// "The following variable name contains an illegal character: \"a\"b\"\"".
    /// The escape that the name carries is expanded before the name is looked
    /// at: the ``x := a`b`` is the name "`a<backspace>`", and it is refused the
    /// same way.
    ///
    /// The refusal is where the name is a variable. The name of a command of
    /// the v1 is a text, and the name of a function is not a variable: the
    /// `MsgBox, a"b"` is a command that runs, and the `a"b"(1)` is a call to
    /// a function that is not there.
    fn the_name_may_not_carry_an_illegal_character(&self) -> bool {
        false
    }

    /// Whether the single quote is not a delimiter of a text.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// single quote is not a text in the v1: it begins a symbol, and the
    /// symbol that begins with it is refused where an expression wants an
    /// operand -- the `x := 'abc'` is refused with "The leftmost character
    /// above is illegal in an expression.". The v2 reads the text between
    /// the single quotes.
    fn the_single_quote_is_not_a_text(&self) -> bool {
        false
    }

    /// Whether the refusal of an illegal character names the symbol.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// v1 names the symbol that begins at the character -- the `;c` of the
    /// `x := 1;c` -- and the v2 names the rest of the expression.
    fn the_illegal_character_names_the_symbol(&self) -> bool {
        false
    }

    /// Whether the refusal of an illegal character says that the character
    /// is the leftmost one.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// v1 says "The leftmost character above is illegal in an expression."
    /// and the v2 says "Illegal character in expression.".
    fn the_illegal_character_says_the_leftmost(&self) -> bool {
        false
    }

    /// Whether the text that is not closed is named alone, with the words of
    /// the dialect.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// says "Missing close-quote" and names the text that was read -- the
    /// `"abc` -- and the v2 says "Missing "\"" and names the line of the
    /// script.
    fn the_text_that_is_not_closed_is_named_alone(&self) -> bool {
        false
    }

    /// Whether the quote that is not closed is an error of the lexer.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// has no texts in the line of a command, and the quote that is not
    /// closed there is not an error: the `FileAppend, "abc, *` writes the text
    /// `"abc`. The v1 refuses the text when it reads it as an expression: the
    /// `x := "abc` is refused with "Missing close-quote".
    ///
    /// The v2 refuses the quote in the lexer, and the script does not load.
    fn the_quote_that_is_not_closed_is_an_error(&self) -> bool {
        true
    }

    /// Whether a text that is a number of the dialect is false when the
    /// number is zero.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text of a condition of the v1 is a number when the syntax of the v1
    /// accepts it, and the condition is false when that number is zero: the
    /// "00" is false, and the "0.0" is false. The v2 keeps the text as it
    /// was written: the "00" is true, and only the text "0" is false.
    fn the_text_that_is_a_number_is_false(&self) -> bool {
        false
    }

    /// Whether the text that was written between quotes is a string of the
    /// dialect, and not a number.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text that was written is a string, and a string is true when it is not
    /// empty: the `!("00")` is zero. The value of a variable is a number when
    /// it can be one, and the `!x` with `x` holding "00" is one. The v2 has
    /// no difference between the two.
    fn the_text_that_was_written_is_a_string(&self) -> bool {
        false
    }

    /// Whether the `&&` and the `||` of the dialect answer a number and not
    /// the operand.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `&&` and the `||` of the v1 answer one and zero, and not the operand:
    /// the `"a" && "b"` is 1. The v2 answers the operand: the last one that
    /// was true, or the first one that was not.
    fn the_operators_answer_a_number(&self) -> bool {
        false
    }

    /// The class of an object of the dialect.
    ///
    /// Measured on the binary of v1.1.37.02: the object of
    /// the v1 has no class, and its `__Class` is empty. The v2 has the
    /// base class, and the object of it is of that class.
    fn class_of_an_object(&self) -> &'static str;

    /// Whether the dialect has the class type of this name.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 has no
    /// class types at all, and the name `Func` of it is a function and not
    /// a class. The v2 has the class types of the runtime.
    ///
    /// The name is in lower case: the table of the names of the classes is
    /// looked up with it, and the case of a name is not a thing of the
    /// runtime.
    fn carries_the_class_of_the_runtime(&self, name: &str) -> bool;

    /// Whether the dialect adds the member to the class of this name.
    ///
    /// The members of the extensions of KeySharp are not in the surface of
    /// the v2.0.33, and the dialect of the v2.0.33 does not have them: the
    /// `ks` dialect is the one that has them.
    fn carries_the_member_of_the_extension(&self, class: &str, member: &str) -> bool {
        let _ = (class, member);
        false
    }

    /// The row of a built-in the dialect adds beside the table of the
    /// v2.0.33.
    ///
    /// The `ks` dialect adds the functions of the `Ks` module of KeySharp
    /// there, and the lookup of a built-in asks here when the table of the
    /// v2.0.33 does not have the name.
    fn the_builtin_of_the_extension(
        &self,
        name: &str,
    ) -> Option<&'static crate::builtins::Builtin> {
        let _ = name;
        None
    }

    /// Whether the dialect adds the class of this name.
    ///
    /// The `ks` dialect adds the classes of KeySharp that the tree carries:
    /// the `Thread` of the pseudo-thread, of which this runtime has the
    /// main one. The v2.0.33 has `Thread` as a command, and the class does
    /// not exist there.
    fn carries_the_class_of_the_extension(&self, name: &str) -> bool {
        let _ = name;
        false
    }
    /// Whether the dialect adds the built-in variable of this name.
    ///
    /// The variables of the extensions of KeySharp are not in the table of
    /// the v2.0.33, and the dialect of the v2.0.33 does not have them: the
    /// `ks` dialect is the one that has them.
    fn carries_the_variable_of_the_extension(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// The rows of the surface that the dialect adds to the table of the
    /// v2.0.33.
    ///
    /// The dialects of the AHK add none: their surfaces are the tables the
    /// binary carries. The `ks` dialect adds the rows of the extensions of
    /// KeySharp, and the surface of it lists them.
    fn the_extension_rows(&self) -> &'static str {
        ""
    }

    /// Whether the `OnMessage` of the dialect takes a window as its second
    /// parameter: `OnMessage(Msg, HWND, Fn, MaxThreads)`.
    ///
    /// The v2 takes three parameters and no window; the v2-H of the fork
    /// takes the window after the message.
    fn the_message_handler_takes_a_window(&self) -> bool {
        false
    }

    /// Whether the dialect answers the default value of the AHK_H for a
    /// property or an item that an object does not have.
    fn carries_the_default_of_an_object(&self) -> bool {
        false
    }

    /// Whether the dialect answers the `Map(obj)` of the AHK_H: a map that
    /// one object initializes, and the object can be an object, a map or an
    /// array. The v2 refuses a call of `Map` with one argument.
    fn carries_the_map_from_an_object(&self) -> bool {
        false
    }

    /// Whether the dialect reads the `macro ` prefix of a definition: the
    /// macro of the AHK_H, whose body runs in the scope of the caller.
    fn carries_the_macro_keyword(&self) -> bool {
        false
    }

    /// Whether the dialect reads a number in braces as the pause of a
    /// `Send`: the `Send 123{100}456` of the AHK_H, which sends 123, waits
    /// a hundred milliseconds and sends 456.
    fn carries_the_sleep_of_a_send(&self) -> bool {
        false
    }

    /// Whether the dialect takes the address of a quoted text with `&`:
    /// the `StrGet(&"Text")` of the v1-H. The plain v1 and the two v2
    /// gates refuse a text as the operand of the address operator.
    fn carries_the_address_of_a_text(&self) -> bool {
        false
    }

    /// Whether the dialect answers an instance of the `Struct` of the
    /// AHK_H: the field reads and writes and the methods of the page
    /// `Struct.htm`, behind the two H gates.
    fn carries_the_struct_instance(&self) -> bool {
        false
    }

    /// Whether the dialect carries the native-call family of the AHK_H:
    /// `DynaCall`, `MCodeH`, `WinApi` and `#DllImport`, behind the two H
    /// gates.
    fn carries_the_native_calls(&self) -> bool {
        false
    }

    /// Whether the name of a method of an object of a `DynaCall` is read as
    /// the type of the answer of the call, and the arguments of the call are
    /// the rest: the rule of the v1-H
    /// (`source/script2.cpp:13928-13939`). Measured on the binaries of the
    /// releases: the v1-H answers `f.Int(6, 7, 2)` with `MulDiv(6, 7, 2)`,
    /// and the v2-H has no such slot -- `f.Int(6, 7, 2)` is the call with
    /// `Int` for the first argument, `MulDiv(0, 6, 7)`.
    fn the_name_of_a_method_is_the_type_of_the_answer(&self) -> bool {
        false
    }

    /// Whether a number that comes after the point of a member is the
    /// number of an item and nothing more.
    ///
    /// The `Struct` of the AHK_H reaches an item behind a pointer with
    /// `s.1.1`, and the page writes `pt.1.1.x` too: the second point is
    /// the point of a member again. The v2.0.33 reads `1.1` there as one
    /// number, and the member it names is "1.1".
    fn the_item_after_the_member_point_is_a_whole_number(&self) -> bool {
        false
    }

    /// The most parameters a built-in takes in this dialect.
    ///
    /// The table of the built-ins is the one of the v2; a dialect that
    /// gives a name a longer form says so here.
    fn the_maximum_of_a_builtin(&self, _name: &str, max: u8) -> u8 {
        max
    }

    /// The fewest parameters a built-in takes in this dialect.
    ///
    /// The table of the built-ins is the one of the v2; a dialect whose
    /// gate resolves a name from a library of the dialect says so here --
    /// the guard of the run leaves the call to the handler, and the
    /// handler answers with the shape of the dialect.
    fn the_minimum_of_a_builtin(&self, _name: &str, min: u8) -> u8 {
        min
    }

    /// The two directives of the AHK_H that name the class of the windows.
    fn carries_the_directive_of_the_window_class(&self, _name: &str) -> bool {
        false
    }

    /// Whether the backslash is a letter of a name.
    ///
    /// Measured on the binary of v1.1.37.02: the backslash is a letter of
    /// a name of the v1: the `A\B := 1` is refused with "The following
    /// variable name contains an illegal character: \"A\\B\"", and the name
    /// of it is "A\B". The v2 refuses the backslash outside of a text.
    fn the_backslash_is_a_letter_of_a_name(&self) -> bool;

    /// Whether the dialect knows the operators that the v1 has and the v2
    /// does not.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// knows the `<>`, which is the `!=` of the v2, and the v2 does not know
    /// it: the `x <> 1` of the v2 is refused with a missing operand.
    fn the_lexer_knows_the_legacy_operators(&self) -> bool {
        false
    }

    /// The value of the built-in variable of this name, when the name is one.
    ///
    /// `None` means the name is not a built-in variable of the dialect: the
    /// runtime keeps it in the table of the script.
    fn lookup_variable(&self, name: &str, rt: &mut Runtime) -> Option<Result<Value, RuntimeError>>;

    /// The value that the write of the built-in variable of this name leaves.
    ///
    /// `None` means the name is not a built-in variable of the dialect, or
    /// that the dialect lets a script write it and the runtime keeps the
    /// value in the table of the script.
    fn write_variable(
        &self,
        name: &str,
        op: AssignOp,
        value: &Value,
        line: u32,
        rt: &mut Runtime,
    ) -> Option<Result<Value, RuntimeError>>;

    /// The legacy command: a name at the start of a line, a comma, and the
    /// parameters of the command. Measured on the binary of v1.1.37.02 `FileAppend, hello, *` writes `hello`, and the
    /// parameters of a command of the v1 are texts and not expressions.
    fn legacy_commands(&self) -> bool;

    /// A key of the registry that cannot be opened is not a failure: the
    /// loop of the registry has no turn and the script goes on.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02
    /// (`source/script.cpp`, the `PerformLoopReg`): when `RegOpenKeyEx`
    /// does not answer `ERROR_SUCCESS`, the v1 returns `OK` -- the loop
    /// does not run and nothing is said. The same is true of the
    /// `RegQueryInfoKey` that follows, and of the items that the
    /// enumeration cannot read: the v1 skips them and goes on.
    ///
    /// The v2 refuses: the `Loop Reg` of a key that is not there throws
    /// the failure of the machine.
    fn a_key_of_the_registry_that_cannot_be_opened_is_not_a_failure(&self) -> bool {
        false
    }

    /// The type of the warning that the name names.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19 and on the
    /// binary of AutoHotkey v1.1.37.02: the two dialects have
    /// their own types of the warning, and a name that is not one of them is
    /// refused at the load with "Parameter #1 invalid.".
    fn the_type_of_the_warning(&self, name: &str) -> Option<crate::warnings::WarningType>;

    /// The mode of the warning that the name names.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19 and on the
    /// binary of AutoHotkey v1.1.37.02: the modes are the
    /// "MsgBox", the "StdOut" and the "Off", and the "OutputDebug" is a mode
    /// of the v1 and not of the v2.
    fn the_mode_of_the_warning(&self, name: &str) -> Option<crate::warnings::WarningMode>;

    /// The types of the warning that the dialect has.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19 and on the
    /// binary of AutoHotkey v1.1.37.02: the type of the "All"
    /// is the type of every warning of the dialect.
    fn the_types_of_the_warning(&self) -> &'static [crate::warnings::WarningType];

    /// The mode of each warning when the script does not say.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the
    /// warnings of the v2 are on, and the mode of the "MsgBox" is the one of
    /// them, and the warnings of the "LocalSameAsGlobal" are off. Measured on
    /// the binary of AutoHotkey v1.1.37.02: the warnings of the
    /// v1 are off.
    fn the_default_warnings(&self) -> crate::warnings::TheModes;

    /// The parameters of a command that may not be left out.
    ///
    /// The numbers are the places of the parameters, counted from one.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name of the file of the `FileSetTime` of the v1 may be left out: the
    /// file of the loop that runs is the one that is changed.
    fn the_parameters_that_may_not_be_left_out(&self, name: &str) -> &'static [u8] {
        crate::builtins::required_parameters(name)
    }

    /// The equal sign assigns and does not compare. Measured on the binary
    /// of v1.1.37.02: `x = 5` leaves `x` at 5.
    fn assign_with_equal(&self) -> bool;

    /// Whether the value of a list in parentheses is the first of its items,
    /// and not the last.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script_expression.cpp`, the `SYM_COMMA` of the evaluation of the
    /// postfix array): the comma discards the operand that was popped and
    /// keeps the leftmost one, so `(1, 2)` is `1` and `(1, 2) + 10` is `11`.
    fn the_list_takes_the_first_item(&self) -> bool {
        false
    }

    /// Whether an item after the first of a list may be an assignment: the
    /// `b = 2` of `x := (a = 1, b = 2)` writes `b`.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, the conversion of the infix array): after a comma that
    /// separates statements, a `VAR =` becomes a `VAR :=`, and the scan
    /// cascades to the right while the pattern repeats. The first item is
    /// never converted, a property, an index and a built-in variable are not
    /// a `VAR`, and the comma of the parameters of a function is not one of
    /// these commas.
    fn the_items_after_the_first_may_assign(&self) -> bool {
        false
    }

    /// Whether the text of a continuation section is appended to the line
    /// above it without a space, and the commas of the section are escaped.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, the merge of the section): the line above is the line
    /// as it was read -- its trailing whitespace is gone --, the lines of the
    /// section are appended to it with no separator, and every comma of the
    /// body becomes an escaped comma unless the option `,` says otherwise.
    /// The v2 puts a space between two names and takes no escape.
    fn the_section_is_appended_without_a_space(&self) -> bool {
        false
    }

    /// Whether the line that continues the line of a command is joined with
    /// a space, and the lines that are blank or that carry only a comment are
    /// not a part of it.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, the continuation line): the line is trimmed at both
    /// ends, a space is written before it unless it begins with a comma, and
    /// the blank lines and the comment lines between the two are skipped.
    fn a_continuation_line_is_joined_with_a_space(&self) -> bool {
        false
    }

    /// Whether the starters of the line that continues the line of a command
    /// are the ones of the v1.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, `CONTINUATION_LINE_SYMBOLS` and the switch of the
    /// first character): `< > = / | ^ , : . + - * & ! ? ~`, the words `and`
    /// and `or`, and not `::`, `++` or `--`; a `.` and a `?` want a space
    /// after them; a line that ends with a colon is not one unless it begins
    /// with a comma; and a line that carries `::` is a hotkey or a hotstring
    /// when the two colons are not inside a quoted text.
    fn the_starters_of_a_continuation_line_are_the_ones_of_the_v1(&self) -> bool {
        false
    }

    /// Whether the `MsgBox` command takes the modes of its parameters: the
    /// commas of the first parameter are literal when the command is used
    /// with one parameter.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, the handling of the `MsgBox`): with one delimiter or
    /// less, or with a first parameter that is not a pure number, every
    /// comma of the first parameter is literal; with four parameters whose
    /// fourth is neither blank nor a number nor a deref that is followed by
    /// nothing but a number, and with more, the parameters from the fourth on
    /// are a part of the third unless the third is an expression.
    fn the_msgbox_takes_the_modes_of_its_parameters(&self) -> bool {
        false
    }

    /// The substitution of a parameter looks at the environment. Measured
    /// on the binary of v1.1.37.02: `%TEMP%` is the value of
    /// the environment when the script has no variable of that name, and
    /// the directive `#NoEnv` turns the lookup off.
    fn percent_looks_at_the_environment(&self) -> bool;

    /// The hotstring is a statement: `::btw::by the way`.
    fn hotstrings_are_statements(&self) -> bool;

    /// Whether the hotkeys of the dialect are written in a line of their own.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// writes a hotkey in a line of its own, and the action of it is the
    /// label that comes after the line, or the command that the line
    /// carries. The v2 writes the hotkey in a call, and the action of it is
    /// a function of the script.
    fn the_hotkeys_are_labels(&self) -> bool;

    /// Whether the hotkeys of the dialect are written with the two colons of
    /// the v2: `F1::`, and the action of the line or the block after it.
    ///
    /// Measured on the binary of v2.0.19: `F1::MsgBox "hi"`,
    /// `F1::{ ... }`, `F1::` with the block on the next line and
    /// `F1::return` are all accepted, and a name that is not a key is
    /// refused with "Invalid key name.".
    fn the_hotkeys_are_of_the_v2(&self) -> bool;

    /// Whether the declaration of the dialect may carry the equal sign of the
    /// v1 as the operator of the write.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 writes with the equal
    /// sign, and a declaration of it carries it: the `static var = 1` is a
    /// declaration with the value one.
    ///
    /// The v2 writes with the `:=`, and the equal sign of the v1 is not
    /// among the operators of a declaration there.
    fn the_declaration_may_carry_the_equal_sign(&self) -> bool {
        false
    }

    /// Whether the name of a label may carry any character.
    ///
    /// Measured on the binary of v1.1.37.02: the name of a label of the v1 is
    /// the text that comes before the colon, and it may carry any character
    /// but a space and a comma: the `Init$Vars:`, the `MyFunc():` and the
    /// `1)(miro#_r:` are labels that the official loads, and the `a b:` and
    /// the `a,b:` hold no action.
    ///
    /// Measured on the binary of v2.0.19: the name of a label of the v2 is of
    /// letters, of digits and of the underscore, and it may begin with a
    /// digit: the `1abc:` is a label, and the `a-b:` holds no action.
    fn the_name_of_a_label_may_carry_any_character(&self) -> bool {
        false
    }

    /// Whether a name of a hotkey that is one character is the name of a key.
    ///
    /// Measured on the binary of the v2.0.33: at the load, any single
    /// character is the name of a key, and the official only warns when the
    /// key cannot be registered on the keyboard of the machine: the `{::`,
    /// the `(::`, the `*::` and the `?::` are hotkeys that it loads. The
    /// upstream says the same in its `TextToKey`: "Any single character
    /// except '\0' can be a key name."
    ///
    /// Measured on the binary of v1.1.37.02: the v1 refuses the name that
    /// is not a key: the `{::` is "Invalid key name.".
    fn a_single_character_is_the_name_of_a_key(&self) -> bool {
        false
    }

    /// Whether a hotstring of the dialect is a line of its own:
    /// `::btw::by the way`.
    fn the_hotstrings_are_of_the_v2(&self) -> bool;

    /// Whether the section of the script that runs ends at the first hotkey
    /// or at the first hotstring.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// v1 runs the code that comes before the first hotkey or the first
    /// hotstring, and the hotkey itself is registered when the section
    /// reaches it. The v2 has no section of its own.
    fn the_section_that_runs_ends_at_the_hotkey(&self) -> bool;

    /// Whether the dialect knows the directive of this name.
    ///
    /// The name is the one of the directive without the hash, and the
    /// case of it does not matter. A directive that the dialect does not
    /// know is not a directive at all: the line that holds it holds no
    /// action, and it is refused at the load.
    fn carries_directive(&self, name: &str) -> bool;

    /// The words of the refusal of a library that is not there.
    ///
    /// Measured on the binary of the v2.0.33: a script that asks for a
    /// library that is not there is refused with "Script library not
    /// found.", and the line of the directive follows it.
    ///
    /// The v1 is the other way: measured on the binary of the v1.1.37.02,
    /// the words are "Function library not found.".
    fn the_words_of_the_missing_library(&self) -> &'static str {
        "Script library not found."
    }

    /// Whether the option of an `#Include` is looked for in the name of the
    /// file, which is what the quotes hold.
    ///
    /// Measured on the binary of the v2.0.33: the `#Include "*i a-file.ahk"`
    /// runs the script -- the file that is not there is skipped -- and the
    /// option is in the name of the file, which is the text that the quotes
    /// hold.
    ///
    /// The v1 is the other way: measured on the binary of the v1.1.37.02,
    /// the `#Include "*i a-file.ahk"` is refused with `#Include file
    /// ""*i a-file.ahk"" cannot be opened.` -- the name of the file is the
    /// text as it was written, the quotes included, and the option is looked
    /// for in it. The option of the v1 outside the quotes is the one of the
    /// v2: the `#Include *i a-file.ahk` runs the script.
    fn the_option_of_an_include_is_in_the_name_of_the_file(&self) -> bool {
        true
    }

    /// A value that is not there is a blank result and not a failure.
    /// Measured on the binary of v1.1.37.02: a variable that
    /// was never assigned is blank, and so is an index out of range.
    fn unset_is_blank(&self) -> bool;

    /// The division by zero is a blank result and not a failure. Measured
    /// on the binary of v1.1.37.02: `1/0` is blank.
    fn division_by_zero_is_blank(&self) -> bool;

    /// The sum of a text and a number is a concatenation. Measured on the
    /// binary of v1.1.37.02: `"5" + 1` is `51`.
    fn add_concatenates(&self) -> bool;

    /// A text that is not a number is a zero where a number is wanted.
    ///
    /// Measured on the binary of v1.1.37.02: the parameter
    /// of a `DllCall` that wants a number takes the blank variable and the
    /// text that is not a number, and both of them are a zero --
    /// `DllCall("user32\LoadCursorW", "UPtr", NULL, "Int", 32514, "UPtr")`
    /// answers the handle of the cursor, and the `NULL` of it is a blank
    /// variable. The v2 refuses the text that is not a number with
    /// "Expected a Number but got a String.".
    fn a_text_that_is_not_a_number_is_a_zero(&self) -> bool {
        false
    }

    /// The name of a variable that is the argument of a native call is the
    /// variable, and the native call writes into it.
    ///
    /// Measured on the binary of v1.1.37.02: the
    /// `DllCall("gdiplus\GdiplusStartup", "UPtr*", pToken, ...)` answers
    /// the token in `pToken`, and the `pToken+0` of the same place answers
    /// the token in the `pToken` of the name only. The v2 writes `&pToken`,
    /// and the name alone is the value of it.
    fn the_native_call_takes_the_name_of_the_variable(&self) -> bool {
        false
    }

    /// Whether the dialect formats the numbers.
    ///
    /// Measured on the binary of v1.1.37.02: the `SetFormat`
    /// of the v1 formats the numbers, and the v2 writes them the way they
    /// are.
    fn formats_the_numbers(&self) -> bool {
        false
    }

    /// Whether a number may be followed by a name.
    ///
    /// Measured on the binary of v1.1.37.02: the parameter of
    /// a command of the v1 is a text, and "2px" is a text there. The v2
    /// refuses the script at the load.
    fn the_number_may_be_followed_by_a_name(&self) -> bool {
        false
    }

    /// Whether a number of the dialect may be the name of a variable.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// names of the v1 may begin with a number, and the number alone is the
    /// name of a variable: the `0 := 9` writes the variable "0", and the
    /// `0 = 9` writes it too. The v2 refuses the number as the name of a
    /// variable.
    fn the_numbers_may_be_names(&self) -> bool {
        false
    }

    /// Whether the increment that comes after a number is an operator.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `++` and the `--` that come after a number are the increment of the
    /// v1, and the number that they follow is the name of a variable when the
    /// statement is about it: the `0++` is the increment of the variable "0".
    /// The v2 reads them as a subtraction: the `5--3` is five minus three.
    fn the_increment_after_a_number_is_an_operator(&self) -> bool {
        false
    }

    /// Whether the increment of a literal is the empty text.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not refuse the increment of a literal: the `x := ++5` is a script
    /// that runs, and the value of the expression is the empty text. The v2
    /// refuses it at the load.
    fn the_increment_of_a_literal_is_blank(&self) -> bool {
        false
    }

    /// Whether the exponent of a number needs a decimal point.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// scientific notation of the v1 needs a decimal point: the "1.0e4" is
    /// the number 10000, and the "1e2" is a name. The v2 reads the "1e2" as
    /// the number 100.
    fn the_exponent_needs_a_point(&self) -> bool {
        false
    }

    /// Whether a number keeps the text that was written.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// number of the v1 is a "pure number": it keeps the text that was
    /// written, and that text is what the value answers when it is read as a
    /// text -- the `x := 0x10` is "0x10", and the `StrLen(x)` is four. The
    /// whole number that does not fit in the machine is the largest one, and
    /// its text is the text of that number.
    fn the_number_keeps_the_text_that_was_written(&self) -> bool {
        false
    }

    /// Whether the class that a class holds is a member of the instance of
    /// it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `o.D` is the class that C holds, and o is an instance of C. The v2
    /// has the class only in the class value of C.
    fn the_nested_class_is_a_member_of_the_instance(&self) -> bool {
        false
    }

    /// Whether the static of a class is a member of the instance of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `Static MaxOptions := 10` of a class is read by the `This.MaxOptions`
    /// of a method of it, and the instance of the class sees it. The v2 has
    /// the static only in the class value of the class.
    fn the_static_of_a_class_is_a_member_of_the_instance(&self) -> bool {
        false
    }

    /// Whether the base of an object is the class of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `Base` of an
    /// object of the v1 is the class of it, and the statics of the class are
    /// read through it: the `o.Base.MaxOptions` is the `Static MaxOptions`
    /// of the class of o. The v2 has the base of an object as the prototype
    /// of its class.
    fn the_base_of_an_object_is_the_class_of_it(&self) -> bool {
        false
    }

    /// Whether the call of a class makes nothing.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// class of the v1 has no `Call`, and the call of it makes nothing: the
    /// `C.Call()` is the empty text, and so is the `C.D()` of the class
    /// that C holds. The instance of a class of the script is made with the
    /// `new`. The v2 calls the class, and the call of it makes an object of
    /// it.
    fn the_call_of_a_class_makes_nothing(&self) -> bool {
        false
    }

    /// Whether a value that is not a number makes the operation blank.
    ///
    /// Measured on the binary of v1.1.37.02: the value of a
    /// variable is a number when it can be one, and the operation that
    /// cannot have it is blank. The v2 refuses with the reason.
    fn a_value_that_is_not_a_number_is_blank(&self) -> bool {
        false
    }

    /// Whether the name of a function is a value.
    ///
    /// Measured on the binary of v1.1.37.02: the name of a
    /// function of the v1 is not a value -- `x := StrLen` is a blank text --
    /// and the name of a command of the v1 is not a value either. The v2
    /// hands the function over as a value, and the value is of the class
    /// `Func`.
    fn the_name_of_a_function_is_a_value(&self) -> bool {
        true
    }

    /// The most parameters that a built-in function takes.
    ///
    /// The number of the table is the answer for the v2. Measured on the
    /// binary of v1.1.37.02: the `MaxParams` of the `Func` of
    /// the v1 is ten thousand for a built-in that takes a variable number of
    /// arguments -- `Format` takes two in the table and ten thousand in the
    /// v1 -- and it is the number of the table for the others.
    fn the_maximum_of_the_parameters(&self, max: u8) -> u32 {
        max as u32
    }

    /// Whether a member that a value does not have is answered.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 does not
    /// refuse a member that is not there, and the answer is a blank text --
    /// the property of an object that does not have it, and the property of a
    /// value that is not an object. The v2 refuses with the reason.
    fn a_member_that_is_not_there_is_answered(&self) -> bool {
        false
    }

    /// Whether the name of a property of the literal of an object may be any
    /// text.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes the name of a property as the text that is written until the
    /// colon, and the quotes of a text are not part of it: the `a := {"b": 1}`
    /// has the property "b", and the `a.b` is one. The `{1.5: 1}` has the
    /// property "1.5", the `{1: 1}` has the property "1", and the `{: 1}` has
    /// the property of no name. The name of a property that is an expression
    /// is the text of it: the `{1 + 1: 1}` is accepted.
    ///
    /// The v2 refuses the name that is not a name with "Invalid property name
    /// in object literal.".
    fn the_name_of_a_property_may_be_any_text(&self) -> bool {
        false
    }

    /// Whether the name of a property that the script builds is refused.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses the name of a property that the script builds with "Quote marks
    /// are required around this key." and it names the text that is written
    /// from the percent sign on: the `a := {%x%: 1}` names the "%x%: 1}".
    ///
    /// The v2 builds the name: the `a := {%x%: 1}` is the property whose name
    /// is the value of `x`.
    fn the_name_of_a_property_that_the_script_builds_is_refused(&self) -> bool {
        false
    }

    /// Whether the literal of an object that is not closed names the
    /// statement with it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// says "Missing "}"" and it names no text. The v2 says "Missing "}"" and
    /// names the statement with it.
    fn the_literal_that_is_not_closed_names_the_statement(&self) -> bool {
        true
    }

    /// Whether the compound write of a thing that is not a number is
    /// dropped.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not write the property when the value that is there is not a
    /// number: the `a.b += 2` of the "abc" leaves the property as it was,
    /// and the `a[5] += 2` of an array of two leaves the place as it was
    /// too.
    ///
    /// The variable is not one of them: the `zz += 2` of the "abc" is the
    /// two, and the `zz += 2` of a variable that has no value makes the
    /// variable.
    fn the_compound_write_of_a_thing_that_is_not_a_number_is_dropped(&self) -> bool {
        false
    }

    /// Whether the object has the methods of the base object of the v2.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// object of the v1 has no method of the base object of the v2: the
    /// `a.HasOwnProp("b")` is ignored and the answer is the empty text, and
    /// the `a.HasProp("b")` is the same.
    ///
    /// The v2 has the eleven methods of the base object.
    fn the_object_has_the_methods_of_the_base_object(&self) -> bool {
        true
    }

    /// Whether the array has the methods of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// has the `Insert` and the `Remove`, and the v2 does not: the v2 has the
    /// `InsertAt` and the `RemoveAt`.
    fn the_array_has_the_methods_of_the_v1(&self) -> bool {
        false
    }

    /// Whether the value of a class hands over the methods of the class.
    ///
    /// The value of a class is the `this` of a static method of it, and
    /// the name of a method that is read on it is the method itself.
    ///
    /// Measured on the binary of the v1.1.37.02: the
    /// `RegisterCallback(this.MyMethod)` of the v1, where `this` is the
    /// value of the class, answers the address of the callback of the
    /// method. A script of the v1 asks for the callback of the method
    /// of its taskbar interface this way, and the tree answered the empty
    /// text.
    ///
    /// The v2 refuses it: the `Map.Say` is refused with 'This value of
    /// type "Map" has no property named "Say".'
    fn the_class_value_hands_over_its_methods(&self) -> bool {
        false
    }

    /// Whether the array has the length and the capacity of its own.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// array of the v1 has neither: the `a.Length` is the empty text, and
    /// the `a.Capacity` is the empty text too. The v1 counts the array with
    /// the `a.Length()` and the `a.Count()`.
    ///
    /// The v2 has both.
    fn the_array_has_the_length_and_the_capacity(&self) -> bool {
        true
    }

    /// Whether the item of an object is the property of that name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes the item of an object for the property of that name: the
    /// `a["b"]` reads the property "b", the `a["B"]` reads it too, and the
    /// `a["b"] := 5` writes it. The name of the property is the name of the
    /// key, and the key may be a number.
    ///
    /// The v2 asks the `__Item` of the object, and a plain object of it has
    /// no such thing.
    fn the_item_of_an_object_is_its_property(&self) -> bool {
        false
    }

    /// Whether the item of an array that is not there is the empty text.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not refuse the item of an array that is not there: the `a[5]` of
    /// an array of two is the empty text, and the `a[0]` is the empty text
    /// too.
    ///
    /// The v2 refuses with "Invalid index.".
    fn the_item_of_an_array_that_is_not_there_is_the_empty_text(&self) -> bool {
        false
    }

    /// Whether the array grows with the write of an item that is not there.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// makes the array grow: the `a[5] := 7` of an array of two is the
    /// seven, and the places that are not there are holes.
    ///
    /// The v2 refuses with "Invalid index.".
    fn the_array_grows_with_the_write_of_an_item(&self) -> bool {
        false
    }

    /// Whether the place of an array that has no value of its own is the
    /// empty text.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 has no
    /// place without a value -- the place that the literal leaves empty is
    /// the empty text: the `a[2]` of the `[1, , 3]` is "", and the
    /// `a[2] := 9` fills it.
    ///
    /// The v2 refuses with "Item has no value.".
    fn the_place_without_a_value_of_an_array_is_the_empty_text(&self) -> bool {
        false
    }

    /// Whether the item of an array with a key that is not a number is the
    /// property of that name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes the item of an array with a key that is not a number for the
    /// property of that name: the `a["b"]` reads the property "b", and the
    /// `a["b"] := 9` writes it. The places of the array are the ones of a
    /// number.
    ///
    /// The v2 refuses with "Invalid index.".
    fn the_item_of_an_array_with_a_key_that_is_not_a_number_is_its_property(&self) -> bool {
        false
    }

    /// Whether the name that the script builds and that is not there is
    /// answered.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not refuse the name that is not there: it creates the variable of
    /// that name and reads it, and the answer is the empty text. The `a := 1`
    /// and the `x := %a%` read the variable "1", and the `x` is the empty
    /// text; the `1 := 99` and the `x := %a%` read the variable "1", and the
    /// `x` is ninety-nine.
    ///
    /// The v2 refuses with "Variable not found." and the name in the `Extra`.
    fn the_name_that_the_script_builds_and_that_is_not_there_is_answered(&self) -> bool {
        false
    }

    /// Whether the name that the script builds is one that the dialect
    /// accepts.
    ///
    /// Measured on the binary of v1.1.37.02
    /// (the probe of the measurement): the name of a variable of the v1 may not have a
    /// space, a tab, or one of the characters that are special in an
    /// expression. The v1 refuses the name with "The following variable name
    /// contains an illegal character:" and the name in quotes, and the
    /// thread that made the name ends.
    ///
    /// The v2 takes any name that is not the name of a member.
    fn the_name_that_the_script_builds_is_legal(&self, name: &str) -> bool {
        let _ = name;
        true
    }

    /// Whether the write of a name that the script builds inside a function
    /// is refused.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses the write of a name that the script builds inside a function,
    /// and it refuses it whatever the variable of that name is: the `%a% := 7`
    /// inside a function opens a dialogue of the v1 and says "This dynamic
    /// variable is blank. If this variable was not intended to be dynamic,
    /// remove the % symbols from it.".
    ///
    /// The v2 refuses it with "This dynamic assignment requires a \"global\"
    /// declaration." and only when the name is not a local of the function
    /// and does not live in the script.
    fn the_dynamic_write_inside_a_function_is_refused(&self) -> bool {
        false
    }

    /// The message of the refusal of the write of a name that the script
    /// builds inside a function.
    fn the_message_of_the_dynamic_write_inside_a_function(&self) -> &'static str {
        "This dynamic assignment requires a \"global\" declaration."
    }

    /// Whether the name that the script builds and that is blank is
    /// refused.
    ///
    /// Measured on the binary of v1.1.37.02 (source/script.cpp:9090):
    /// the v1 refuses the name that the script builds and that has no
    /// letter in it -- the `%a%` of a variable that has no value -- with
    /// "This dynamic variable is blank. If this variable was not intended
    /// to be dynamic, remove the % symbols from it.", and the thread of
    /// the script ends with the refusal. The name is blank and it has no
    /// illegal letter in it, and the refusal is not the one of the name
    /// with a letter that the v1 does not carry.
    ///
    /// The v2 does not refuse it: the name that the script builds and
    /// that is blank is the name of a variable that does not exist.
    fn the_blank_dynamic_name_is_refused(&self) -> bool {
        false
    }

    /// The message of the refusal of the name that the script builds and
    /// that is blank.
    fn the_message_of_the_blank_dynamic_name(&self) -> &'static str {
        ""
    }

    /// Whether an object has no text.
    ///
    /// Measured on the binary of v1.1.37.02: the text of an
    /// object of the v1 is the empty text -- `Object()` is a blank text, and
    /// `Object() . "a"` is "a". The v2 gives the class of the object.
    fn an_object_has_no_text(&self) -> bool {
        false
    }

    /// Whether the `new` of the dialect makes an instance of a class.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 has the
    /// `new`, and the word is not reserved -- `new := 5` is a variable of
    /// the script. The v2 does not have it: the class is called there.
    fn the_new_makes_an_instance(&self) -> bool {
        false
    }

    /// Whether the method of the class object is a method of the class.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 calls
    /// `C.Say()`, and the `this` of the method is the class object. The v2
    /// refuses it: "This value of type \"Class\" has no method named
    /// \"Say\".".
    fn a_method_of_the_class_object_is_a_method_of_the_class(&self) -> bool {
        false
    }

    /// Whether the call of a method checks the number of the arguments.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 does not
    /// check it -- a method that is called with too few arguments takes the
    /// missing ones empty, and the `__Init` and the `__New` of a class are
    /// called the same way. The v2 refuses the call.
    fn the_call_of_a_method_checks_the_arity(&self) -> bool {
        true
    }

    /// Whether every value carries the class of it.
    ///
    /// Measured on the binary of v1.1.37.02: the `__Class` of
    /// the v1 is a property of an object: a value that is not an object has
    /// none, and the answer is the empty text. A class of the script is
    /// named after itself. The v2 gives every value a class: "Integer",
    /// "String", "Class" and the name of the class of the script.
    fn every_value_carries_its_class(&self) -> bool {
        true
    }

    /// Whether the built-in checks the kind of its arguments.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 does not
    /// check it -- the built-in of the v1 takes the text that holds a number
    /// and does not fail -- and the v2 refuses the value of another kind.
    fn the_built_in_checks_the_kind_of_its_arguments(&self) -> bool {
        true
    }

    /// Whether the parameter at this place of this built-in wants a number.
    ///
    /// Measured on the binary of v1.1.37.02: the parameter of
    /// the v1 that wants a number takes the number that the text of it starts
    /// with -- "65abc" is 65 -- and the hex of the v1 is a number: "0x10" is
    /// 16. The v2 refuses the value of another kind, and it does not read the
    /// number of a text: it wants the number itself.
    fn the_parameter_wants_a_number(&self, _name: &str, _index: usize) -> bool {
        false
    }

    /// Whether the parameter keeps the text of it when it is not an
    /// expression.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// amount of the `EnvAdd` and of the `EnvSub` of the v1 is the text of it
    /// when it is not an expression: the "5abc" is not a number, and the
    /// `EnvAdd` leaves the variable empty.
    fn the_parameter_keeps_its_text(&self, _name: &str, _index: usize) -> bool {
        false
    }

    /// Whether a whole number that does not fit is the largest one.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 keeps the
    /// whole numbers in sixty-four bits, and the number that is written and
    /// does not fit is the largest of them: `x := 100000000000000000000` is
    /// 9223372036854775807.
    fn a_whole_number_that_does_not_fit_is_the_largest_one(&self) -> bool {
        false
    }

    /// Whether the body of a class has one set of names.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses a name that is declared twice in the body of a class, and it
    /// does not care what the member is: a method and a variable with the
    /// same name are a duplicate, and so are a static member and one that is
    /// not. The v2 has a set for each kind of member.
    fn the_names_of_the_body_of_a_class_are_one_set(&self) -> bool {
        false
    }

    /// Whether the static method of a class is refused.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 has no
    /// static method, and it refuses it with "Invalid class variable
    /// declaration.\n     Specifically: __Init() {". The v2 has the static
    /// method.
    fn the_static_method_is_refused(&self) -> bool {
        false
    }

    /// Whether the body of the getter and of the setter may be an expression.
    ///
    /// Measured on the binary of v2.0.19: the body of the getter
    /// is an expression after the arrow, and a block of statements between
    /// braces.
    fn the_accessor_takes_an_expression(&self) -> bool {
        true
    }

    /// Whether the member of the property that has no body is a call.
    ///
    /// Measured on the binary of v2.0.19: the v2 refuses it with
    /// "Not a valid property getter/setter.\n     Specifically: get".
    fn the_member_of_an_accessor_without_a_body_is_a_call(&self) -> bool {
        false
    }

    /// Whether the member that is refused is named whole.
    ///
    /// Measured on the binary of v2.0.19: the member that is not
    /// a valid definition is named whole, and the newlines of it are spaces:
    /// "p { get { return 1 } }".
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the line of it: "p { get {".
    fn the_member_that_is_refused_is_named_whole(&self) -> bool {
        true
    }

    /// Whether the refusal of a duplicate names the member that was written.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the member: "Duplicate declaration.\n     Specifically: x". The
    /// v2 names the path of it: "C.Prototype.Foo".
    fn the_duplicate_names_the_member_that_was_written(&self) -> bool {
        false
    }

    /// Whether a class that is declared twice is refused with the words of
    /// the dialect.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses it with "Duplicate class definition.\n     Specifically: C",
    /// and the v2 with "This class declaration conflicts with an existing
    /// Class.".
    fn the_class_that_is_declared_twice_has_its_own_words(&self) -> bool {
        false
    }

    /// Whether the name of a class or the name of a function may be the
    /// output variable of an assignment.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes the name of a class and the name of a function of the machine as
    /// the name of a variable: `C := 5` and `Abs := 5` are accepted, and the
    /// value of the name is the one that was written. The v2 refuses the
    /// first one with "This Class cannot be used as an output variable." and
    /// the second one with "This Func cannot be used as an output
    /// variable.".
    fn the_name_of_a_class_or_of_a_function_may_be_assigned(&self) -> bool {
        false
    }

    /// Whether a class and a function may carry the same name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes a class and a function of the same name, in either order: the
    /// call goes to the function and the `new` goes to the class. The v2
    /// refuses the second one with "This function declaration conflicts with
    /// an existing Class.".
    fn a_class_and_a_function_may_have_the_same_name(&self) -> bool {
        false
    }

    /// Whether the function that is declared twice has the words of the
    /// dialect.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses it with "Duplicate function definition.\n     Specifically:
    /// C()", and the name is written with the parenthesis of the call and
    /// the way the script spelled it. The v2 refuses it with "This function
    /// declaration conflicts with an existing Func.".
    fn the_function_that_is_declared_twice_has_its_own_words(&self) -> bool {
        false
    }

    /// Whether the class of the dialect is a variable of the script.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// class of the v1 is a variable: the `new` reads the variable, and the
    /// name of a class that the script assigned something else makes
    /// nothing. The v2 has no `new`, and the name of a class is the name of
    /// a class.
    fn the_class_is_a_variable(&self) -> bool {
        false
    }

    /// Whether the call of a built-in wins over the variable that carries its
    /// name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes the name of a built-in as the name of a variable, and the call
    /// still goes to the built-in: `Abs := 5` and then `Abs(3)` answers 3.
    /// The v2 refuses the assignment, and the question does not arise.
    fn the_call_of_a_built_in_wins_over_the_variable(&self) -> bool {
        false
    }

    /// Whether the name of a class may be a word of the language.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes the name of a class as it is written, and a word of the language
    /// is a name of it: the `class if` is a class, and the `new if` makes an
    /// instance of it. The v2 refuses the name with "The following reserved
    /// word must not be used as a class name.".
    fn the_name_of_a_class_may_be_a_word_of_the_language(&self) -> bool {
        false
    }

    /// Whether the refusal of the brace that opens a class names the class.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the text that comes after the word "class": the `class C { }` is
    /// a "Missing \"{\"\n     Specifically: C { }". The v2 names the whole of
    /// the line.
    fn the_missing_brace_of_a_class_names_the_class(&self) -> bool {
        false
    }

    /// Whether the class that is not closed names the class.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses it with "Missing \"}\"\n     Specifically: C", and the name of
    /// the class is in it even when the file ends inside a method of it.
    fn the_class_that_is_not_closed_names_the_class(&self) -> bool {
        false
    }

    /// Whether the word "class" alone holds an action.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses the line with "This line does not contain a recognized
    /// action.\n     Specifically: class". The v2 reads the word as a class
    /// of the dialect.
    fn the_word_class_alone_holds_an_action(&self) -> bool {
        true
    }

    /// Whether the base of a class may be a class of the runtime.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// has no class types, and a base that is not a class of the script is
    /// refused with "Unknown class.\n     Specifically: Object".
    fn the_base_may_be_a_class_of_the_runtime(&self) -> bool {
        true
    }

    /// Whether the base of a class may lead back to the class itself.
    ///
    /// Measured on the binary of v2.0.33: a chain of bases that
    /// returns to where it began is refused at the load, with "Invalid base
    /// class." and the name of the last base of the chain in the reason. The
    /// changelog of v2.0.27 records the fix: "Fixed class declarations to not
    /// permit a class to subclass itself." Before that the binary of v2.0.19
    /// failed on the same script with a dialog and no report.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 runs the
    /// same script, and the class is its own base.
    fn the_class_may_extend_itself(&self) -> bool {
        false
    }

    /// The reason a body that has no head is refused with.
    ///
    /// `kind` is `Else`, `Catch` or `Finally`, which is the word the line
    /// began with. Measured on the binary of v2.0.33: the v2
    /// names the word it found -- `Unexpected "Catch"` -- and that is the
    /// whole of the reason.
    fn the_refusal_of_a_body_without_a_head(&self, kind: &str) -> String {
        format!("Unexpected \"{kind}\"")
    }

    /// Whether the scope of a function is its own.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// gives every function its own scope: the function does not see the
    /// scope of the script, nor the scopes around the call, and only the
    /// `global` declaration makes a name of the script visible in it. The v2
    /// reads the scope of the script when the name is only read.
    fn the_scope_of_a_function_is_its_own(&self) -> bool {
        false
    }

    /// The name of a member of a class of the script.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the method
    /// of the prototype is "A.Prototype.m", and the static method is "A.m".
    /// The getter of a property is "A.Prototype.p.get".
    fn the_name_of_a_member_of_a_class(
        &self,
        class: &str,
        member: &str,
        is_static: bool,
    ) -> String {
        if is_static {
            format!("{class}.{member}")
        } else {
            format!("{class}.Prototype.{member}")
        }
    }

    /// Whether the `base` of the dialect is the base of the class where the
    /// method was defined.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 has the
    /// `base`, and `base.Method()` calls the method of the base of the class
    /// where the method was defined. The v2 has the `super`, and the base
    /// of an object is the prototype of its class.
    fn the_base_is_the_base_of_the_class(&self) -> bool {
        false
    }

    /// Whether the static variables of the functions and of the classes are
    /// initialised when the script loads.
    ///
    /// Measured on the binary of v1.1.37.02: the v1
    /// initialises them when the script loads, and not when the function is
    /// called for the first time: the `static init := setup()` of a function
    /// runs before the first statement of the script, and the class that
    /// holds it is made before that.
    ///
    /// The v2 initialises them when the function is called for the first
    /// time.
    fn the_statics_are_initialised_at_load(&self) -> bool {
        false
    }

    /// Whether the default value of a parameter may be written with the
    /// equal sign.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 writes it
    /// with the equal sign as well -- `f(a = 5)` and `f(a := 5)` are the
    /// same -- and the v2 knows only the two points.
    fn the_default_of_a_parameter_may_be_written_with_the_equal_sign(&self) -> bool {
        false
    }

    /// Whether a parameter may carry the word `ByRef` before its name.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 writes the parameter by
    /// reference as `f(ByRef x)`, and the parameter is an alias of the
    /// variable the caller gives. The v2 writes the marker `&x` instead.
    fn the_byref_is_a_word_of_the_parameters(&self) -> bool {
        false
    }

    /// The refusal of a `global` that names a built-in variable.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 refuses
    /// it at the load -- "Built-in variables must not be declared.\n
    ///     Specifically: ErrorLevel" -- and the refusal names the variable.
    /// The v2 allows it: the global names the built-in variable of the
    /// dialect and not a variable of the script.
    ///
    /// `None` means that the dialect allows the global.
    fn the_refusal_of_a_global_of_a_built_in_variable(&self, _name: &str) -> Option<String> {
        None
    }

    /// The refusal of the write of a built-in variable.
    ///
    /// The refusal is at the load, and it names the variable as the script
    /// spelled it. `None` means that the dialect lets the script write the
    /// name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses the write of every built-in variable of the dialect, and the
    /// reason is the same for every operator -- "Not allowed as an output
    /// variable.\n     Specifically: A_AhkPath". The concat is the one that
    /// the v1 accepts: the built-in keeps the value that it had.
    fn the_refusal_of_the_write_of_a_built_in_variable(
        &self,
        _name: &str,
        _op: AssignOp,
    ) -> Option<String> {
        None
    }

    /// The refusal of the increment of a built-in variable.
    ///
    /// The refusal is at the load, and it names the variable as the script
    /// spelled it. `None` means that the dialect lets the script increment
    /// the name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// increment of a built-in variable of the v1 is refused with the reason
    /// of the write, and the refusal is the one of the line that is the
    /// increment alone: the increment that is inside an expression, or the
    /// one that has something after it, is accepted.
    fn the_refusal_of_the_increment_of_a_built_in_variable(&self, _name: &str) -> Option<String> {
        None
    }

    /// The refusal of a parameter of a command that the dialect does not
    /// want.
    ///
    /// The refusal is at the load, and it names the parameter and the text
    /// that the script wrote. The name is the name of the command as the
    /// script wrote it, and the parameters are the texts of the parameters,
    /// as they were written. `None` means that the dialect lets the command
    /// run with the parameter that it has.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// checks the parameter of some of its commands when the script loads,
    /// and the complaint of the v1 is "Parameter #N invalid." with the text
    /// that the script wrote in the second line of it. The v2 checks the
    /// value of the parameter when the command runs.
    fn the_refusal_of_an_invalid_parameter(
        &self,
        _name: &str,
        _parameters: &[String],
    ) -> Option<String> {
        None
    }

    /// Whether the name of a variable of the script may carry the "#", the
    /// "$" and the "@".
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the name of a
    /// variable of the v1 may carry them, and the v2 does not read them.
    fn accepts_a_hash_a_dollar_and_an_at_in_a_name(&self) -> bool {
        false
    }

    /// Whether the parameter of this place of this command has to be there.
    ///
    /// The place is the number of the parameter, and the name is the name
    /// of the command as the script wrote it. The parser refuses the
    /// parameter that is blank, and the complaint is the one of the v1:
    /// "\"X\" requires that parameter #N be non-blank.".
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// sub-command of a command of the v1 has to be there, and the v2 has
    /// no command that wants a parameter of its own.
    fn the_parameter_may_not_be_blank(&self, _name: &str, _place: usize) -> bool {
        false
    }

    /// Whether the output variable at this place of this command may be
    /// blank, counted from zero.
    ///
    /// Measured on the binary of v1.1.37.02: the `WinGetPos, , , w, h` leaves
    /// the first two outputs out and the load accepts it; most commands
    /// refuse a blank output.
    fn the_output_variable_may_be_blank(&self, _name: &str, _place: usize) -> bool {
        false
    }

    /// The label that a parameter of this command names.
    ///
    /// The number is the place of the parameter, counted from zero, and
    /// `None` means that the command does not name a label.
    ///
    /// Measured on the binary of v1.1.37.02: the `GroupAdd`
    /// names a label of the script in its fourth parameter, the `Hotkey` in
    /// its second and the `SetTimer` in its first, and the label that is not
    /// there is refused when the script loads. The v2 has no command that
    /// names a label.
    fn the_label_of_the_command(&self, _name: &str) -> Option<TheLabelOfACommand> {
        None
    }

    /// Whether the dialect refuses the goto whose label is not in the scope
    /// of the jump, with the labels of the script.
    ///
    /// Measured on the binary of v2.0.19: the v2 refuses the
    /// goto of a label that is not in the scope of the jump when the labels
    /// of the script are checked, and the complaint of it is "Label not
    /// found in current scope.". The v1 refuses the jump at the end of the
    /// load, with the complaint of the v1.
    fn the_goto_is_refused_with_the_labels(&self) -> bool {
        true
    }

    /// The complaint of the jump that may not be made.
    ///
    /// Measured on the binary of v2.0.19: the v2 says "A Goto
    /// must not jump into a block that doesn't enclose it.". The v1 says
    /// "A Goto/Gosub must not jump into a block that doesn't enclose it.".
    fn the_refusal_of_a_jump_into_a_block(&self) -> &'static str {
        "A Goto must not jump into a block that doesn't enclose it."
    }

    /// The refusal of the name of a variable of the script.
    ///
    /// The place is the number of the parameter, and the text is the text
    /// that the script wrote. `None` means that the dialect lets the command
    /// run with the name that it has.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1 checks the
    /// name of a variable when the script loads, and the complaint of the v1
    /// is its own. The v2 has no command that writes into a variable of the
    /// script, and the parser keeps its own complaint.
    fn the_refusal_of_the_name_of_a_variable(&self, _place: usize, _text: &str) -> Option<String> {
        None
    }

    /// The name that the dialect writes when the word that wants a parameter
    /// has none.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `if` of the v1 has no name of its own, and the complaint of the v1 is
    /// '"" requires at least 1 parameter. Specifically: if'. The other words
    /// name themselves: the `until` alone is refused with '"Until" requires
    /// at least 1 parameter. Specifically: until'.
    fn the_name_of_the_word_that_wants_a_parameter(&self, word: &str) -> String {
        the_name_of_the_word(word)
    }

    /// Whether the brace that follows a value opens the literal of an object.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses the brace at once, and it does not look for the brace that
    /// closes the literal: the `x := 1 {` is refused with "Unexpected "{"".
    /// The v2 looks for the closing brace first, and the literal that is not
    /// closed is a "Missing "}"".
    fn the_brace_after_a_value_opens_a_literal(&self) -> bool {
        true
    }

    /// Whether the parenthesis that closes the list of the arguments of a
    /// call is needed.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not need it when the name of the call is not a function: the
    /// `x := abc(c` is refused at the load with "Call to nonexistent
    /// function.\n     Specifically: abc(c", and the parse of it does not fail.
    /// The call of a name that is a function needs it, and the `x := f(1` is
    /// refused with "Missing ")"".
    ///
    /// The v2 needs it always.
    fn the_closing_parenthesis_of_a_call_is_needed(&self) -> bool {
        true
    }

    /// Whether the tail of a call to a name that is not a function is text.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// reads the rest of the line as text when the name of the call is not a
    /// function: the `MyFunc() { return 2 }` is refused at the load with
    /// "Call to nonexistent function.\n     Specifically: MyFunc() { return 2 }",
    /// and the brace of it is not refused. When the name is a function, the
    /// rest of the line is read: the `f(1) { return 2 }` is refused with
    /// "Unexpected "{"", and the name of the function may be one that the
    /// script defines further down.
    ///
    /// The v2 reads the rest of the line always.
    fn the_tail_of_a_call_to_a_name_that_is_not_a_function_is_text(&self) -> bool {
        false
    }

    /// Whether the tail of a list of a statement is text.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// reads the tail of a statement as a list of items, and an item that is
    /// not an expression is a text: it is the parameter of a command, and the
    /// v1 does not run it and does not refuse it. The `f(1) FileAppend,
    /// [tail], *` runs nothing and the load does not fail, and the items that
    /// come after the text do not run either.
    ///
    /// The v2 refuses the item that is not there with "Syntax error.\n
    /// Specifically: *".
    fn the_tail_of_a_list_is_text(&self) -> bool {
        false
    }

    /// Whether a comma at the start of a statement separates statements.
    ///
    /// Measured on the binary of v2.0.19: the comma at the
    /// level of a statement separates statements and not expressions --
    /// `x++, y++` runs the two increments, and `x := 1, y := 2` runs the two
    /// assignments -- and the value of the whole is the value of the last one.
    /// A line that begins with a comma continues the statement of the line
    /// before it: `x := 1` and then `, ++x` is one statement of two parts.
    ///
    /// The v1 reads the comma as the separator of the parameters of a command,
    /// and it does not have this.
    fn a_comma_separates_statements(&self) -> bool {
        false
    }

    /// The message of the brace that opens the body of a construct when the
    /// content of the block is on the line of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the brace: the `if 1 { return 2 }` is refused with
    /// "Unexpected "{"". The v2 names the construct: the `if (1) { return 2 }`
    /// is refused with "Unexpected "If"".
    fn the_message_of_the_brace_that_opens_the_body(&self) -> Option<&'static str> {
        None
    }

    /// Whether the operand that is not there is not refused.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not refuse the expression whose operand is not there: the `x := 1 +`
    /// and the `x := not` are accepted, and the value of the expression is the
    /// empty text. The operand that is not there poisons the operation that
    /// holds it, and the `&&` and the `||` are the exception: when the left
    /// side decides, the answer is one or zero.
    ///
    /// The v2 refuses it with "Missing operand.".
    fn the_operand_that_is_not_there_is_not_refused(&self) -> bool {
        false
    }

    /// Whether the operand that is not there poisons the value that holds it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// poisons the value that holds it: the `StrLen(1 +)` is the empty text,
    /// and not the zero that the `StrLen` of the empty text answers; the
    /// `o.Method(1 +)` is the empty text, and so is the `f(1 +).y` and the
    /// `f(1 +)[1]`. The literal of an array and the literal of an object that
    /// hold it are the empty text too, and they are not objects: the
    /// `IsObject(a)` of the `a := [1 +]` is zero.
    ///
    /// The v2 refuses the expression at the load.
    fn the_operand_that_is_not_there_poisons_the_value_that_holds_it(&self) -> bool {
        false
    }

    /// Whether the line that ends with an operator continues on the next one.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// merges the line that BEGINS with an operator with the one before it,
    /// and not the other way round: the `x := 1 +` and the `2` that comes
    /// after it are two lines, and the `2` is refused with "This line does
    /// not contain a recognized action.". The bracket and the comma do not
    /// continue the line either: the `x := 1,` and the `2` that comes after
    /// it are two lines.
    ///
    /// The v2 continues the line that ends with an operator, and the bracket
    /// and the comma too.
    fn a_line_that_ends_with_an_operator_continues(&self) -> bool {
        true
    }

    /// Whether the line that begins with the word holds no action.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// says that the line that begins with the `not` holds no action, and it
    /// names the whole line: the `not` names the "not", and the `not 1` names
    /// the "not 1". The same is true of the `and` and of the `or`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `true` and the `false` are the same: the line that begins with them
    /// holds no action, and it names the whole line: the `true` names the
    /// "true", and the `true + 1` names the "true + 1".
    ///
    /// The v2 names the call that the word wanted to make: "not()".
    fn the_line_that_begins_with_the_word_holds_no_action(&self, word: &str) -> bool {
        let _ = word;
        false
    }

    /// Whether a line that is a name that the script builds is a
    /// statement of its own.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the name that the
    /// script builds is a statement of its own, and it may be written to:
    /// `%name% := 1`.
    fn the_dynamic_name_is_a_statement_of_its_own(&self) -> bool {
        true
    }

    /// Whether the load of the script is a phase of its own, and the
    /// expressions of it are read after it.
    ///
    /// Measured on the binary of the v2.0.33 on 2026-11-26: the script is
    /// loaded in two phases -- the lines of it are read and classified, and
    /// the expressions of them are parsed after -- and the refusal of the
    /// load is the one that is reported, whatever the order of the lines.
    /// The probe is `scripts/measure-the-phases.py`.
    ///
    /// Measured on the binary of the v1.1.37.02: the v1 has no such phase.
    /// The first refusal in the order of the lines is the one that is
    /// reported, in every case that was measured.
    fn the_load_is_a_phase_of_its_own(&self) -> bool {
        true
    }

    /// Whether the refusal of a brace that closes nothing waits for the rest
    /// of the load.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 does not refuse the line
    /// at once. It reads the rest of the line as a statement and defers the
    /// `Unexpected "}"` behind every other refusal of the load: the refusal
    /// of the rest of the line comes first, then the refusal of the lines
    /// that come after it, and only then the brace.
    ///
    /// The v2 refuses the brace at once.
    fn the_stray_brace_waits_for_the_rest_of_the_load(&self) -> bool {
        false
    }

    /// The message of a declaration that the dialect refuses.
    ///
    /// The text is the declaration as the script wrote it: the "global", the
    /// "local", the "local x" and the "local x := 1".
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// says that the line holds no action, and it names the declaration.
    ///
    /// The v2 says "Unexpected declaration." and names the same text.
    fn the_message_of_the_refused_declaration(&self, text: &str) -> String {
        format!("Unexpected declaration.\n     Specifically: {text}")
    }

    /// What the newline of a declaration becomes in the text that the
    /// refusal of it names.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: a declaration that
    /// goes on to the line that comes is named with a space where the
    /// newline was -- the "static x" and the ", y := 1" are the "static x
    /// , y := 1".
    fn the_newline_of_a_declaration_becomes(&self) -> &'static str {
        " "
    }

    /// Whether the `local` alone is a declaration of no name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// accepts the `local` alone inside a function, and it refuses it at the
    /// top level of the script, where the line holds no action.
    ///
    /// The v2 refuses the `local` alone everywhere.
    fn the_bare_local_is_a_declaration_of_no_name(&self) -> bool {
        false
    }

    /// Whether the `global` alone is the mode of the script.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses the `global` alone at the top level of the script, and the
    /// line holds no action: the mode of a function is the `global` alone of
    /// its first line, and the script is not a function.
    ///
    /// The v2 accepts it at the top level of the script.
    fn the_bare_global_is_the_mode_of_the_script(&self) -> bool {
        true
    }

    /// Whether the declaration that has no name is the first statement of
    /// the body of the function.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// accepts the `local` alone and the `static` alone when they are the
    /// first statement of the body of the function, and it refuses them
    /// anywhere else: the line holds no action.
    ///
    /// The v2 accepts the `static` alone anywhere inside a function, and it
    /// refuses the `local` alone everywhere.
    fn the_declaration_with_no_name_is_the_first_statement(&self) -> bool {
        false
    }

    /// Whether the write of a property of a value that is not an object is
    /// dropped.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not refuse it: the `a.b := 5` is accepted when the `a` is not an
    /// object, and the write is dropped.
    ///
    /// The v2 refuses it with "This value of type "String" has no property
    /// named "b"."
    fn the_write_of_a_property_of_a_value_that_is_not_an_object_is_dropped(&self) -> bool {
        false
    }

    /// Whether the failure of the condition of a construct is not reported.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not report the failure of the condition of an `if` or of a
    /// `while`: the `if 1/0`, the `if x.y` and the `if x.y := 5` are
    /// accepted, the condition is false, and the body of the construct does
    /// not run.
    ///
    /// The v2 reports the failure.
    fn the_failure_of_a_condition_is_not_reported(&self) -> bool {
        false
    }

    /// Whether the failure of the condition of a construct is the refusal
    /// of the load.
    ///
    /// Measured on the binary of the v2.0.33 on 2026-11-27: the script is
    /// loaded in two phases -- the lines of it are read and classified, and
    /// the expressions of them are parsed after -- and the refusal of the
    /// load is the one that is reported. The condition of a construct that
    /// fails is the refusal of the load: the `if x is` of the v2 is refused
    /// with "Unexpected \"If\"" and the line of the `if`, and not with the
    /// complaint of the expression of it ("Missing operand.").
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1 does not
    /// report the failure of the condition of a construct at all.
    fn the_failure_of_a_condition_is_the_refusal_of_the_load(&self) -> bool {
        true
    }

    /// The complaint of the object literal that has no property.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// says "Missing \"key:\" in object literal." and the v2 says "Missing
    /// \"propertyname:\" in object literal.". The complaint of the v1 is the
    /// same when the name of the property is not there: the `{b: 1 c: 2}` is
    /// refused with "Missing \"key:\" in object literal.".
    fn the_refusal_of_the_object_literal(&self) -> &'static str {
        "Missing \"propertyname:\" in object literal."
    }

    /// Whether the blank parameter at the end of a list is refused.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses the `{b: 1,}` with "Blank parameter", and it names the whole
    /// literal. The v2 accepts the comma at the end of the literal: the
    /// `{b: 1,}` is an object of one property.
    fn the_blank_at_the_end_of_a_list_is_refused(&self) -> bool {
        false
    }

    /// Whether the comma at the end of a list is a parameter.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// counts the comma at the end of the list of the arguments of a call: the
    /// `f(1,)` is refused with "Too many parameters passed to function." when
    /// f takes one parameter, and the `f(,)` is refused with "Blank
    /// parameter". The v2 accepts it: the comma at the end of the list adds
    /// nothing.
    fn the_comma_at_the_end_of_a_list_is_a_parameter(&self) -> bool {
        false
    }

    /// Whether the parameter of the `return` is read before the refusal of
    /// the return.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// reads the parameter before it refuses the return: the `return a"b` is
    /// refused with "The following variable name contains an illegal
    /// character:\n\"a\"b\"", and the `return hello` is refused with
    /// "Return's parameter should be blank except inside a function.". The
    /// v1 has the rule of the blank parameter, and the name that is not
    /// legal is the first refusal.
    ///
    /// The v2 refuses the return before it reads the parameter.
    fn the_parameter_of_the_return_is_read_first(&self) -> bool {
        false
    }

    /// Whether a loop of the dialect that has no body ends the script.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes the body of a loop from the statement that comes next, and the
    /// script that has none ends at the loop: the `loop` that is the last
    /// line of the script ends the script at once, and the `while 1` that is
    /// the last line of it does the same. The `loop 3` that is the last line
    /// of the script goes on three times, and the script ends after them.
    ///
    /// The v2 refuses the loop that has no body, and the loop of the v2
    /// without a count goes on until a break.
    fn a_loop_without_a_body_ends_the_script(&self) -> bool {
        false
    }

    /// Whether the definition of a function of the dialect needs a body.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// definition of the v1 needs one: the `f(a) {` at the end of the file is
    /// a call, and it is refused with "Call to nonexistent function.\n
    /// Specifically: f(a)".
    ///
    /// The v2 does not ask.
    fn the_definition_needs_a_body(&self) -> bool {
        false
    }

    /// Whether the line that begins with a name and a list of parameters is a
    /// definition of a function.
    ///
    /// The v2 decides with the token that comes after the parenthesis: the
    /// brace and the fat arrow make a definition of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// decides with the rest of the line: the definition is the line `f(a) {`
    /// and the line `f(a)`, and when there is anything else after the
    /// parenthesis that closes the list, the line is a call. The `f(a) { return
    /// a }` is a call of the name "f", and it is refused with "Call to
    /// nonexistent function.".
    ///
    /// `rest` is the text of the line that comes after the parenthesis that
    /// closes the list, and the answer of `None` is that the dialect does not
    /// decide: the token that comes after the parenthesis does.
    fn a_line_is_a_definition(&self, _rest: &str) -> Option<bool> {
        None
    }

    /// The refusal of the `until` that has no loop.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `until` of the v1 that is not the condition of a loop is refused with
    /// "UNTIL with no matching LOOP", and it names nothing else. The v2
    /// crashes when the `until` has a condition, and the tree refuses it
    /// with 'Unexpected "Until"'.
    ///
    /// `None` means that the dialect has no such refusal.
    fn the_refusal_of_the_until_that_has_no_loop(&self) -> Option<String> {
        None
    }

    /// The refusal of the percent sign of a parameter of a command.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// checks the percent sign of every parameter of its commands when the
    /// script loads: the `FileAppend, a%b, *` is refused with "This parameter
    /// contains a variable name missing its ending percent sign.".
    ///
    /// The v2 has no command that takes a text, and the parser keeps its own
    /// complaint.
    fn the_refusal_of_the_percent_sign_of_a_parameter(
        &self,
        _place: usize,
        _text: &str,
    ) -> Option<String> {
        None
    }

    /// The refusal of the percent sign of the value of a legacy assignment
    /// when the value is an expression of the dialect.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the value of the
    /// legacy assignment that begins with a percent sign and a space is an
    /// expression of the v1, and the percent sign of it opens the name of a
    /// variable: the `x = % %` is refused with "This parameter contains a
    /// variable name missing its ending percent sign." and the operand "%".
    ///
    /// The v2 has no legacy assignment.
    fn the_refusal_of_the_percent_sign_of_an_expression_of_a_legacy_assignment(
        &self,
        _text: &str,
        _operand: &str,
    ) -> Option<String> {
        None
    }

    /// Whether the names of the tail of a list are checked.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// reads the tail of a list as symbols, and the name of each one of them
    /// is checked: the `x := 1, a"b"` is refused with the name of it, and so
    /// is the `x := 1, "a"b"` with the name "b"".
    ///
    /// The v2 does not have this check: the name of the v2 may not carry a
    /// quote at all.
    fn the_names_of_a_tail_are_checked(&self) -> bool {
        false
    }

    /// The refusal of the percent sign that opens a name in an expression.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// opens the name of a variable with the percent sign, and the name that
    /// is not closed is refused with "This parameter contains a variable name
    /// missing its ending percent sign." The name that is empty is refused
    /// with "Empty variable reference (%%).". The text that is named is the
    /// run of the name: the characters of the name and the percent signs that
    /// are glued to them.
    ///
    /// The `run` is the run of the name, and the `empty` says that the name
    /// that the percent sign opens is empty.
    ///
    /// The v2 does not have this refusal: the percent sign opens the double
    /// deref, and the parser keeps its own complaint.
    fn the_refusal_of_the_percent_sign_of_an_expression(
        &self,
        _run: &str,
        _empty: bool,
    ) -> Option<String> {
        None
    }

    /// The refusal of the point of the operand.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name that the script builds may not carry a point: the `x := a.b%c` is
    /// refused with "Ambiguous or invalid use of \".\"" and the text that it
    /// names is the operand from its first point to its end.
    ///
    /// The v2 does not have this refusal: the point is the point of a member,
    /// and the name of a member may be built by the script.
    fn the_refusal_of_the_point_of_an_operand(&self, _text: &str) -> Option<String> {
        None
    }

    /// The refusal of the text that is the name of a member.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name of a member of the v1 may not be a text: the `x := a."b"` is
    /// refused with "This character is not allowed here." and the rest of the
    /// line, from the quote.
    ///
    /// The v2 refuses the text with "Illegal character in expression." and the
    /// text as it was written, and the parser keeps that complaint.
    fn the_refusal_of_the_text_of_a_member(&self, _text: &str) -> Option<String> {
        None
    }

    /// The refusal of the number of the parameters of a command.
    ///
    /// `None` means that the dialect lets the command run with the number of
    /// the parameters that it has, and that the parser answers with its own
    /// complaint.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// has two forms of the complaint, and the command says which one is the
    /// one of it. The one that names the command is "\"X\" requires at least
    /// N parameter(s)." with the text of the command after it; the other one
    /// names the parameter that has to be there and has no text: "Parameter #N
    /// required". The v2 has no command, and the parser keeps the first form.
    fn the_refusal_of_the_arity_of_a_command(
        &self,
        _name: &str,
        _count: usize,
        _minimum: u8,
    ) -> Option<TheRefusalOfTheArity> {
        None
    }

    /// The defaults of the settings of the script.
    ///
    /// The v1 and the v2 do not begin with the same values: the mode of the
    /// coordinates of the v1 is the "Window" and the mode of the v2 is the
    /// "Client". The runtime asks the dialect when it is made, and the
    /// dialect writes the defaults of its own.
    fn the_defaults_of_the_settings(&self) {
        crate::settings::the_defaults_of_the_v2();
    }

    /// Whether the chain of accesses may be skipped when the left side has no
    /// value, the `?.`, `?[` and `?(` of the v2.1.
    ///
    /// Measured on the test suite of KeySharp (the corpus scripts
    /// `op-null-assign.ahk` and `class-ownprops.ahk`) and on the notes of
    /// v2.1-alpha: the `?` that is glued to the access asks whether the left
    /// side has a value, and the chain is the absent value when it has none --
    /// the read of the member, of the item and of the call of the absent value
    /// answers the absent value instead of failing, and a write through it is
    /// not written at all. The v2.0.33 has no such mark.
    fn the_chain_may_be_skipped(&self) -> bool {
        false
    }

    /// Whether `Throw` is a function of the dialect and not only the word
    /// that begins a statement.
    ///
    /// Measured on the documentation of the v2.1-alpha.39: `Throw` is a
    /// function there, and a function can be held in a variable and passed
    /// as a value. The v2.0.33 reserves the word for the statement, and a
    /// script that writes `f := Throw` is refused at the load. The gate is
    /// in the parser: the word at the head of a statement is still the
    /// statement, and the same word in an expression is the name of the
    /// built-in when the dialect carries it.
    fn a_throw_may_be_a_function(&self) -> bool {
        false
    }

    /// Whether `Type()` with no parameter is carried.
    ///
    /// Measured on the source of v2.1-alpha.39 (`source/script2.cpp`):
    /// `Type()` answers "unset", and the arity of the v2 is unchanged.
    fn a_type_may_be_called_without_a_parameter(&self) -> bool {
        false
    }

    /// Whether a function definition may be an expression.
    ///
    /// Measured on the source of v2.1-alpha.39: a function definition may
    /// be written inside a parenthesis, and the parenthesis may be called
    /// at once -- `(f() { return 5 })()` and `(() => 7)()`. The v2.0.33
    /// refuses the brace or the arrow inside the expression.
    fn a_function_definition_is_an_expression(&self) -> bool {
        false
    }

    /// Whether a required parameter may be written to the right of an
    /// optional one.
    ///
    /// Measured on the source of v2.1-alpha.39: the rule is relaxed there,
    /// and `F(a?, b)` is a definition whose first parameter may be omitted.
    /// The v2.0.33 refuses it with "Parameter default required."
    fn a_required_parameter_may_follow_an_optional_one(&self) -> bool {
        false
    }

    /// Whether the v2.1 mode of a function is carried.
    ///
    /// Measured on the source of v2.1-alpha.39 (`source/script.cpp`): a
    /// function that can return a value answers the absent one when it
    /// reaches its closing brace; a function that never names a return
    /// value answers the blank one. The v2.0.33 always answers the blank.
    fn the_v2_1_mode_is_carried(&self) -> bool {
        false
    }

    /// Whether the implicit `AHK` module is carried.
    ///
    /// Measured on the source of v2.1-alpha.39 (`source/script.cpp`): the
    /// built-in module holds the built-in names, and a script with
    /// `#Module AHK` reaches them as `AHK.MsgBox`. The tree carries the
    /// module implicitly behind the v2.1 gate: the name is a direct
    /// reference to the built-in, and the object of the member syntax is
    /// never passed to it.
    fn an_implicit_ahk_module_is_carried(&self) -> bool {
        false
    }

    /// Whether `#Import Export` re-exports the names of a module.
    ///
    /// Measured on the source of v2.1-alpha.39 (`source/script_module.cpp`,
    /// `ResolveImports`): the import carries an `is_export` flag, and the
    /// names it binds are marked exported in the module that imports them,
    /// so a module that imports that one sees them too. The v2 has no
    /// module directives at all.
    fn a_module_may_reexport_names(&self) -> bool {
        false
    }

    /// Whether the descriptor of a property can carry an `Enumerable` member.
    ///
    /// Measured on the source of v2.1-alpha.39 (`source/script_object.cpp`):
    /// a descriptor with `Enumerable: false` defines a property that is
    /// hidden from `Props` and the debugger. The v2.0.33 ignores the member
    /// of the descriptor and has no flag to carry.
    fn a_descriptor_may_carry_enumerability(&self) -> bool {
        false
    }

    /// Whether a property that holds a function is called as the method of its
    /// object.
    ///
    /// Measured on the binary of v2.0.19 and on the test suite of
    /// KeySharp (the corpus script `class-ownprops.ahk`) and on the notes of
    /// v2.1-alpha: the v2.0.19 refuses `o.p()` when `p` is a property that holds
    /// a function -- "This value of type ... has no method named p" -- and the
    /// v2.1 calls the function with `o` as its first parameter.
    fn a_property_that_holds_a_function_is_a_method(&self) -> bool {
        false
    }

    /// Whether the lexer knows the null assignment of the v2.1, `??=`.
    ///
    /// Measured on the binary of v2.0.19: `x ??= 5` is refused
    /// at the load, and the two signs are the `??` and the `=`; the v2.1 has
    /// the operator of its own, and the lexer is where the difference is: a
    /// script that the v2.0.19 runs may not see the token at all.
    fn the_lexer_knows_the_null_assignment(&self) -> bool {
        false
    }

    /// Whether the absent value may be the class of the `is`.
    ///
    /// Measured on the binary of v2.0.19: `x is unset` is a
    /// "Syntax error." at the load, because the absent value has no class. The
    /// v2.1 answers the question: the `is` of it is one when the left side has
    /// no value, and the left side is not read as a value of its own -- the
    /// `x is unset` of a name that has no value is one and not a failure.
    fn the_absent_value_may_be_the_class_of_the_is(&self) -> bool {
        false
    }

    /// Whether an operator refuses an operand that is the keyword `unset`.
    ///
    /// Measured on the binary of v2.1-alpha.39: the operand of an operator
    /// may not be the absent value, and the load refuses it -- "This
    /// operator's right operand must not be unset." for the operand on the
    /// right and "This operator's left operand must not be unset." for the
    /// one on the left. The spelling of the keyword is not the matter, and a
    /// group around it is the keyword. The `??` takes an unset on its left,
    /// and the `??=` takes one on its right.
    fn an_operator_refuses_the_unset_operand(&self) -> bool {
        false
    }

    /// Whether an expression may be the left side of the `??`.
    ///
    /// Measured on the binary of v2.0.19: only a variable may be
    /// on the left of the `??`, and `f() ?? 1` is a "Syntax error." at the
    /// load. The v2.1 takes any expression there: the answer of the left side
    /// that is the absent value is the right side.
    fn an_expression_may_be_the_left_of_the_maybe(&self) -> bool {
        false
    }

    /// Whether a `while` may carry the `Until` clause of the v2.1.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `flow-until.ahk`) and on the notes of v2.1-alpha: the `until` of a
    /// `while` comes after the body, the body runs before the condition is
    /// read on every turn, and the loop ends when it is true. The binary of
    /// v2.0.19 refuses the word with "Unexpected \"Until\"".
    fn a_while_may_carry_an_until(&self) -> bool {
        false
    }

    /// Whether the `struct` keyword defines a struct class of the v2.1.
    ///
    /// Measured on the binary of v2.1-alpha.39 and on the
    /// notes of v2.1-alpha.22: a struct is defined with `struct` instead of
    /// `class` and defaults to extending `Struct`. The v2.0.33 has no such
    /// keyword and reads `struct` as a name.
    fn the_struct_keyword_is_known(&self) -> bool {
        false
    }

    /// Whether the space separates the increment from the name.
    ///
    /// Measured on the binary of v2.0.19: the space is what
    /// tells the operator of the increment apart from the concat -- `x++` is
    /// the increment of `x`, and `x ++` is a call of `x`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// has no call without parentheses, and the space does not separate the
    /// operator: the `x ++` is the increment of `x`.
    fn the_space_separates_the_increment(&self) -> bool {
        true
    }

    /// Whether the increment of a built-in variable changes nothing.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not let a script write a built-in variable, and the increment of
    /// one changes nothing: the value is the one that the built-in has.
    fn the_increment_of_a_built_in_variable_changes_nothing(&self, _name: &str) -> bool {
        false
    }

    /// Whether the write of a built-in variable goes nowhere.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// accepts the concat on a built-in variable, and the built-in keeps the
    /// value that it had. The v2 refuses the write of the name.
    fn the_write_of_a_built_in_variable_goes_nowhere(&self, _name: &str, _op: AssignOp) -> bool {
        false
    }

    /// Whether the dialect is one of the AHK_H gates (`h1` or `h2`).
    fn is_the_h(&self) -> bool {
        false
    }
}

/// The dialect of the tree: AutoHotkey v2.0.33.
///
/// The struct carries the mechanisms of v2.1 as well, because the tree speaks
/// the v2.1 beside the v2.0.33: the `--dialect=v2.1` asks for them, and the
/// `extended` says which of the two is spoken. The names and the tables are
/// the ones of the v2 either way -- the v2.1 does not rename what the v2 has --
/// and only the mechanisms that the v2.1 adds are gated.
pub struct V2 {
    /// Whether the mechanisms of v2.1 are carried.
    pub extended: bool,
    /// Whether the extensions of KeySharp are carried.
    ///
    /// The names of them are not in the surface of the v2.0.33, and the
    /// dialect of the v2.0.33 stays pure: the extensions are behind the
    /// `--dialect=ks` and the v2.0.33 does not see them.
    pub keysharp: bool,
    /// Whether the additions of the AHK_H are carried: the `--dialect=h2`.
    ///
    /// The names of the fork are the contract of `crate::h`, and the
    /// surface of the v2.0.33 stays pure: a name of the fork is behind the
    /// gate and the plain dialect does not see it.
    pub h: bool,
}

/// The v2.0.33 of the tree, which is the dialect of every script that does not
/// ask for another one.
pub static THE_V2: V2 = V2 {
    extended: false,
    keysharp: false,
    h: false,
};

/// The v2.1 mechanisms beside the v2.0.33, behind the `--dialect=v2.1`.
///
/// Measured on the test suite of KeySharp and on the notes of v2.1-alpha: the
/// `Until` clause of a `while` is a mechanism that the v2.1 adds and that the
/// binary of v2.0.33 refuses.
pub static THE_V2_1: V2 = V2 {
    extended: true,
    keysharp: false,
    h: false,
};

/// The dialect of KeySharp: the v2.1 mechanisms and the extensions of
/// KeySharp beside them.
///
/// KeySharp states that it speaks the AutoHotkey v2.1-alpha.37, and it adds
/// names of its own to it. The tree speaks that dialect behind the
/// `--dialect=ks`: the v2.1 mechanisms are there, and the names of the
/// extensions of `extensions.rs` are there too.
pub static THE_KS: V2 = V2 {
    extended: true,
    keysharp: true,
    h: false,
};

/// The extensions of KeySharp on top of the v2.0.33, behind the
/// `--dialect=ks20`.
///
/// The two switches of the dialect are orthogonal, and this is the proof
/// of it: the names of KeySharp are there, and the mechanisms of the v2.1
/// are not. It is the dialect for the script that wants the names of
/// KeySharp and the exact grammar of the v2.0.33.
pub static THE_KS_20: V2 = V2 {
    extended: false,
    keysharp: true,
    h: false,
};

/// The additions of the AHK_H beside the v2.0.33, behind the
/// `--dialect=h2`.
///
/// The fork's v2 is a 2.0-beta base and the tree's v2 is the 2.0.33: the
/// tree carries the additions of the fork on its own base, and the
/// differences of the beta are recorded where the measurement finds them
/// (`docs/dialects/ahk-h-dialect.md`, the decision D5).
pub static THE_H2: V2 = V2 {
    extended: false,
    keysharp: false,
    h: true,
};

/// The legacy dialect: AutoHotkey v1.1.37.02, with the additions of the
/// AHK_H behind the `--dialect=h1`.
pub struct V1 {
    /// Whether the additions of the AHK_H are carried.
    pub h: bool,
}

/// The v1.1.37.02 of the tree.
pub static THE_V1: V1 = V1 { h: false };

/// The v1.1.37.02 with the additions of the AHK_H, behind the
/// `--dialect=h1`.
pub static THE_H1: V1 = V1 { h: true };

/// The dialect of the tree, which is the one of every script that does not
/// ask for another one.
pub fn v2() -> &'static dyn Dialect {
    &THE_V2
}

/// The v2.1 mechanisms beside the v2.0.33, behind the `--dialect=v2.1`.
pub fn v2_1() -> &'static dyn Dialect {
    &THE_V2_1
}

/// The legacy dialect, behind the gate of the `--dialect=v1`.
pub fn v1() -> &'static dyn Dialect {
    &THE_V1
}

/// The v1.1.37.02 with the additions of the AHK_H, behind the
/// `--dialect=h1`.
pub fn h1() -> &'static dyn Dialect {
    &THE_H1
}

/// The v2.0.33 with the additions of the AHK_H, behind the
/// `--dialect=h2`.
pub fn h2() -> &'static dyn Dialect {
    &THE_H2
}

/// The dialect of KeySharp, behind the gate of the `--dialect=ks`.
pub fn ks() -> &'static dyn Dialect {
    &THE_KS
}

/// The KeySharp without the mechanisms of the v2.1, behind the
/// `--dialect=ks20`.
pub fn ks_20() -> &'static dyn Dialect {
    &THE_KS_20
}

/// The requirement of a `#Requires`, and whether a dialect meets it.
///
/// The comparison of the versions is the one of `VerCompare`: a version
/// with a pre-release is older than the same version without it.
pub(crate) mod the_requirement {
    use crate::dialect::{self, Dialect};
    use alloc::vec::Vec;
    use core::cmp::Ordering;

    /// The range of versions that the requirement names.
    #[derive(Clone, Copy)]
    pub(super) enum Range {
        /// A version and every later one, whatever the major version is.
        AtLeast,
        /// A version and every later one of the same major version.
        ///
        /// This is the range of the requirement that names no operator: the
        /// `v2.0.19` and the `v2.0.19+` forms. Measured on the binary of
        /// v2.0.19: the v2 is not met by `v1.1` even though it
        /// is the later version, and it is not met by `v2.1` either.
        SameMajorAtLeast,
        /// A version that is later, and not the version itself.
        Greater,
        /// A version that is earlier.
        Less,
        /// A version that is earlier, and the version itself.
        AtMost,
        /// Exactly the version.
        Equal,
        /// Anything but the version.
        NotEqual,
    }

    /// A parsed version constraint such as `v2.1-alpha.16`, `>=2.1` or `<2.2`.
    pub(super) struct VersionConstraint {
        pub(super) range: Range,
        pub(super) parts: Vec<u32>,
        pub(super) pre_release: bool,
    }

    impl VersionConstraint {
        pub(super) fn met_by(&self, current: &(u16, u16, u16, u16)) -> bool {
            self.range.met_by(&self.parts, self.pre_release, current)
        }
    }

    /// A build, architecture, or encoding token accepted after `AutoHotkey`
    /// in `#Requires` (`source/script.cpp`).
    #[derive(Clone, Copy)]
    pub(super) enum BuildSpec {
        Bit64,
        Bit32,
        Unicode,
        Ansi,
        U64,
        U32,
        A32,
    }

    impl BuildSpec {
        fn parse(token: &str) -> Option<Self> {
            if token.eq_ignore_ascii_case("64-bit") {
                Some(Self::Bit64)
            } else if token.eq_ignore_ascii_case("32-bit") {
                Some(Self::Bit32)
            } else if token.eq_ignore_ascii_case("unicode") {
                Some(Self::Unicode)
            } else if token.eq_ignore_ascii_case("ansi") {
                Some(Self::Ansi)
            } else if token.eq_ignore_ascii_case("u64") {
                Some(Self::U64)
            } else if token.eq_ignore_ascii_case("u32") {
                Some(Self::U32)
            } else if token.eq_ignore_ascii_case("a32") {
                Some(Self::A32)
            } else {
                None
            }
        }

        fn met(self) -> bool {
            let is_64 = core::mem::size_of::<usize>() == 8;
            match self {
                Self::Bit64 | Self::U64 => is_64,
                Self::Bit32 | Self::U32 => !is_64,
                Self::Unicode => true,
                Self::Ansi | Self::A32 => false,
            }
        }
    }

    /// A parsed `#Requires` argument.
    pub(super) enum Parsed {
        /// The tree's own shorthand dialect name (`v1`, `v2`, `v2.1`, `ks`, `ks20`).
        Dialect(&'static dyn Dialect),
        /// Official `AutoHotkey [Version...] [Build...]` form.
        AutoHotkey {
            versions: Vec<VersionConstraint>,
            builds: Vec<BuildSpec>,
        },
    }

    /// Whether a shorthand dialect name is satisfied by `dialect`.
    pub(super) fn dialect_meets_shorthand(
        dialect: &'static dyn Dialect,
        wanted: &'static dyn Dialect,
    ) -> bool {
        let wanted_name = wanted.the_name_to_parse_again();
        if wanted_name == "v1" {
            dialect.is_the_v1()
        } else if wanted_name == "v2" {
            dialect.name().eq_ignore_ascii_case("v2")
        } else if wanted_name == "v2.1" {
            dialect.the_v2_1_mode_is_carried()
        } else {
            dialect
                .the_name_to_parse_again()
                .eq_ignore_ascii_case(wanted_name)
        }
    }

    /// Parse the argument of a `#Requires` directive.
    pub(super) fn parse_requirement(argument: &str) -> Option<Parsed> {
        let argument = argument.trim();
        let argument = argument.strip_prefix(',').map(str::trim).unwrap_or(argument);
        let fields: Vec<&str> = argument.split_whitespace().collect();
        if fields.is_empty() {
            return None;
        }
        // The dialect alone is the form of this tree, and the name of the
        // interpreter without a version asks for the interpreter itself.
        if fields.len() == 1 {
            let word = fields[0];
            if word.eq_ignore_ascii_case("autohotkey") {
                return Some(Parsed::AutoHotkey {
                    versions: Vec::new(),
                    builds: Vec::new(),
                });
            }
            if word.eq_ignore_ascii_case("v1") {
                return Some(Parsed::Dialect(dialect::v1()));
            }
            if word.eq_ignore_ascii_case("h1") {
                return Some(Parsed::Dialect(dialect::h1()));
            }
            if word.eq_ignore_ascii_case("v2") {
                return Some(Parsed::Dialect(dialect::v2()));
            }
            if word.eq_ignore_ascii_case("h2") {
                return Some(Parsed::Dialect(dialect::h2()));
            }
            if word.eq_ignore_ascii_case("v2.1") || word.eq_ignore_ascii_case("v2_1") {
                return Some(Parsed::Dialect(dialect::v2_1()));
            }
            if word.eq_ignore_ascii_case("ks") {
                return Some(Parsed::Dialect(dialect::ks()));
            }
            if word.eq_ignore_ascii_case("ks20") || word.eq_ignore_ascii_case("ks2.0") {
                return Some(Parsed::Dialect(dialect::ks_20()));
            }
            return None;
        }
        // The mainline form: the name of the interpreter followed by one or
        // more version constraints and/or build specifiers (`64-bit`, `32-bit`,
        // `Unicode`, `ANSI`, `U64`, `U32`, `A32`). An unknown word such as
        // `#Requires AutoHotkey v2 extra` is not a valid requirement.
        if !fields[0].eq_ignore_ascii_case("autohotkey") {
            return None;
        }
        let mut versions = Vec::new();
        let mut builds = Vec::new();
        for &token in &fields[1..] {
            if let Some(build) = BuildSpec::parse(token) {
                builds.push(build);
            } else if let Some((range, parts, pre_release)) = parse(token) {
                versions.push(VersionConstraint {
                    range,
                    parts,
                    pre_release,
                });
            } else {
                return None;
            }
        }
        Some(Parsed::AutoHotkey { versions, builds })
    }

    /// Whether the requirement is met by the dialect.
    pub fn met(dialect: &'static dyn Dialect, argument: &str) -> bool {
        let Some(parsed) = parse_requirement(argument) else {
            return false;
        };
        match parsed {
            Parsed::Dialect(wanted) => dialect_meets_shorthand(dialect, wanted),
            Parsed::AutoHotkey { versions, builds } => {
                let current = dialect.version();
                builds.iter().all(|build| build.met())
                    && versions
                        .iter()
                        .all(|constraint| constraint.met_by(&current))
            }
        }
    }

    /// Whether a met requirement asks for the v2.0 compatibility mode.
    ///
    /// The official v2.1 reads the version of a `#Requires AutoHotkey` line
    /// twice: once to see whether the interpreter meets it, and once to set
    /// the mode of the script (`source/script.cpp`, `#Requires`). A
    /// requirement that 2.0.x also meets leaves the v2.0 mode on; one that
    /// only 2.1 meets turns it off. The answer is `None` when the line does
    /// not name a version at all.
    pub fn the_mode_of(argument: &str) -> Option<bool> {
        let Parsed::AutoHotkey { versions, .. } = parse_requirement(argument)? else {
            return None;
        };
        if versions.is_empty() {
            return None;
        }
        let met_by_v2_0 = versions.iter().all(|c| c.met_by(&(2, 0, 34, 0)))
            || versions.iter().all(|c| c.met_by(&(2, 0, u16::MAX, 0)));
        Some(met_by_v2_0)
    }

    impl Range {
        /// Whether the version of the interpreter is in the range.
        fn met_by(
            self,
            required: &[u32],
            pre_release: bool,
            current: &(u16, u16, u16, u16),
        ) -> bool {
            let current = [
                current.0 as u32,
                current.1 as u32,
                current.2 as u32,
                current.3 as u32,
            ];
            let order = compare_versions(&current, required, pre_release);
            match self {
                Range::AtLeast => order.is_ge(),
                Range::SameMajorAtLeast => {
                    required.first().copied().unwrap_or(0) == current[0] && order.is_ge()
                }
                Range::Greater => order.is_gt(),
                Range::Less => order.is_lt(),
                Range::AtMost => order.is_le(),
                Range::Equal => order.is_eq(),
                Range::NotEqual => !order.is_eq(),
            }
        }
    }

    /// The range and the version of a requirement such as `>=2.0`, `v2.0.19+`
    /// or `2.0.19`.
    fn parse(requirement: &str) -> Option<(Range, Vec<u32>, bool)> {
        let mut text = requirement;
        let mut range = Range::SameMajorAtLeast;
        // The two-character operators are tried first: `>=` is not `>` and `=`.
        let operators: [(&str, Range); 6] = [
            ("<=", Range::AtMost),
            (">=", Range::AtLeast),
            ("<>", Range::NotEqual),
            ("<", Range::Less),
            (">", Range::Greater),
            ("=", Range::Equal),
        ];
        for (prefix, kind) in operators {
            if let Some(rest) = text.strip_prefix(prefix) {
                range = kind;
                text = rest;
                break;
            }
        }
        // A leading `+` is the same requirement as a trailing one.
        if let Some(rest) = text.strip_prefix('+') {
            range = Range::SameMajorAtLeast;
            text = rest;
        }
        if let Some(rest) = text.strip_suffix('+') {
            range = Range::SameMajorAtLeast;
            text = rest;
        }
        // The `v` of the version.
        if let Some(rest) = text.strip_prefix('v').or_else(|| text.strip_prefix('V')) {
            text = rest;
        }
        // The pre-release marker: everything from the first dash on is the
        // pre-release, and the numbers are what comes before it. A version
        // with a pre-release is older than the same version without it, the
        // rule of `VerCompare`: `>2.0.33-alpha.1` is met by the 2.0.33 and
        // `=2.0.33-alpha.1` is not, measured on the binary of v2.0.33. A bare trailing dash is a pre-release too.
        let pre_release = text.contains('-');
        if let Some(at) = text.find('-') {
            text = &text[..at];
        }
        let mut parts = Vec::new();
        for part in text.split('.') {
            if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            parts.push(part.parse::<u32>().ok()?);
        }
        // The version of a requirement is written with up to four parts; a
        // fifth is accepted by the binary when it is a zero. Nothing longer
        // is a version.
        if parts.is_empty() || parts.len() > 5 {
            return None;
        }
        Some((range, parts, pre_release))
    }

    /// The order of two versions, compared part by part.
    ///
    /// A part that is not written is a zero: `2.0` and `2.0.0` are the same
    /// version, and `v2` is the version `2.0.0.0`. When the numbers are
    /// equal, a required pre-release is older than the interpreter, which is
    /// a release, so the current version is the greater one.
    fn compare_versions(current: &[u32], required: &[u32], pre_release: bool) -> Ordering {
        let length = current.len().max(required.len());
        for index in 0..length {
            let here = current.get(index).copied().unwrap_or(0);
            let there = required.get(index).copied().unwrap_or(0);
            match here.cmp(&there) {
                Ordering::Equal => {}
                other => return other,
            }
        }
        if pre_release {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }
}

/// The dialect that a script asks for, when it says it.
///
/// Measured on the binaries of both dialects: the `#Requires` directive names
/// the version of the interpreter that the script needs, and the version
/// names the dialect -- the `v1.1` is the v1, the `v2.0` is the v2 and the
/// `v2.1` is the v2.1. The name of the interpreter alone (`#Requires
/// AutoHotkey`) or with only a build specifier (`#Requires AutoHotkey 64-bit`)
/// names no version, and a script that says nothing keeps the dialect that the
/// caller asked for.
///
/// All `#Requires` directives outside comments are considered together, so a
/// `#Requires AutoHotkey 64-bit` or an included `#Requires AutoHotkey v2.0`
/// before `#Requires AutoHotkey v2.1-alpha.16` still selects the v2.1.
///
/// The detection only chooses the dialect: the `#Requires` line is still
/// checked against it when the script runs, so a script that asks for a
/// version or build that the chosen dialect does not meet is refused the way
/// it was.
pub fn the_dialect_of_the_source(source: &str) -> Option<&'static dyn Dialect> {
    let mut shorthands: Vec<&'static dyn Dialect> = Vec::new();
    let mut versions: Vec<the_requirement::VersionConstraint> = Vec::new();
    for argument in the_requires_of_the_source(source) {
        let Some(parsed) = the_requirement::parse_requirement(argument) else {
            continue;
        };
        match parsed {
            the_requirement::Parsed::Dialect(dialect) => shorthands.push(dialect),
            the_requirement::Parsed::AutoHotkey { versions: mut vs, .. } => {
                versions.append(&mut vs);
            }
        }
    }
    if shorthands.is_empty() && versions.is_empty() {
        return the_v1_directive_in_the_source(source).then_some(v1());
    }

    let satisfies_all = |candidate: &'static dyn Dialect| -> bool {
        let current = candidate.version();
        shorthands
            .iter()
            .all(|wanted| the_requirement::dialect_meets_shorthand(candidate, *wanted))
            && versions
                .iter()
                .all(|constraint| constraint.met_by(&current))
    };

    // Prefer the default dialect (`v2`) when it satisfies every requirement,
    // then upgrade to `v2.1` when a 2.1 constraint is present, then `v1`, then
    // AHK_H (`h1`/`h2`) and KeySharp (`ks`/`ks20`) when named explicitly.
    for candidate in [v2(), v2_1(), v1(), h1(), h2(), ks(), ks_20()] {
        if satisfies_all(candidate) {
            return Some(candidate);
        }
    }

    // No dialect satisfies every constraint (for example a future version such
    // as `v2.1.1` or `v1.1.38`). When every version constraint points at one
    // known dialect family, pick that dialect so the refusal names it.
    if shorthands.is_empty() && !versions.is_empty() {
        if versions
            .iter()
            .all(|c| c.parts.first().copied() == Some(1))
        {
            return Some(v1());
        }
        if versions
            .iter()
            .all(|c| c.parts.first().copied() == Some(2))
            && versions
                .iter()
                .any(|c| c.parts.get(1).copied().unwrap_or(0) >= 1)
        {
            return Some(v2_1());
        }
    }
    None
}

/// Whether `source` carries an unmistakably v1-only directive (such as
/// `#NoEnv`, `#Persistent`, `#IfWinActive`, `#If`) and no v2/v2.1-only
/// directive (`#HotIf`, `#DllLoad`, `#Import`, `#Module`), matching the
/// official AutoHotkey Launcher's heuristic when no `#Requires` is present.
fn the_v1_directive_in_the_source(source: &str) -> bool {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut in_block_comment = false;
    let mut saw_v1_only = false;
    for raw in source.lines() {
        let mut line = raw.trim_start();
        if in_block_comment {
            if let Some(after_end) = line.strip_prefix("*/") {
                in_block_comment = false;
                line = after_end.trim_start();
            } else if line.trim_end().ends_with("*/") {
                in_block_comment = false;
                continue;
            } else {
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("/*") {
            if let Some(end) = rest.find("*/") {
                line = rest[end + 2..].trim_start();
            } else {
                in_block_comment = true;
                continue;
            }
        }
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let Some(after_hash) = line.strip_prefix('#') else {
            continue;
        };
        let end = after_hash
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(after_hash.len());
        let directive = &after_hash[..end];
        let rest = &after_hash[end..];
        if !rest.is_empty() && !rest.starts_with([' ', '\t', ',', ';']) {
            continue;
        }
        let lower = directive.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "hotif" | "hotiftimeout" | "dllload" | "import" | "module"
        ) {
            return false;
        }
        if matches!(
            lower.as_str(),
            "noenv"
                | "persistent"
                | "if"
                | "iftimeout"
                | "ifwinactive"
                | "ifwinnotactive"
                | "ifwinexist"
                | "ifwinnotexist"
                | "installkeybdhook"
                | "installmousehook"
                | "keyhistory"
                | "maxhotkeysperinterval"
                | "hotkeyinterval"
                | "menumaskkey"
                | "hotkeymodifiertimeout"
                | "maxmem"
                | "escapechar"
                | "commentflag"
                | "derefchar"
                | "delimiter"
                | "ltrim"
                | "allowsamelinecomments"
        ) {
            saw_v1_only = true;
        }
    }
    saw_v1_only
}

/// Strip an inline `;` comment from a directive argument, matching the lexer's
/// rule (`;` at the start of the argument or preceded by space/tab, outside `` ` ``
/// escapes).
fn strip_directive_comment(argument: &str) -> &str {
    let mut previous: Option<char> = None;
    let mut chars = argument.char_indices();
    while let Some((idx, current)) = chars.next() {
        if current == '`' {
            if let Some((_, escaped)) = chars.next() {
                previous = Some(escaped);
            }
            continue;
        }
        if current == ';' && matches!(previous, None | Some(' ') | Some('\t')) {
            return argument[..idx].trim_end();
        }
        previous = Some(current);
    }
    argument.trim_end()
}

/// The arguments of every `#Requires` directive in `source` outside comments.
fn the_requires_of_the_source(source: &str) -> Vec<&str> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut out = Vec::new();
    let mut in_block_comment = false;
    for raw_line in source.lines() {
        let mut line = raw_line.trim();
        loop {
            if in_block_comment {
                if let Some(after_end) = line.strip_prefix("*/") {
                    in_block_comment = false;
                    line = after_end.trim_start();
                    continue;
                }
                if line.ends_with("*/") {
                    in_block_comment = false;
                }
                line = "";
                break;
            }
            if let Some(after_open) = line.strip_prefix("/*") {
                if let Some(end) = after_open.find("*/") {
                    line = after_open[end + 2..].trim_start();
                    continue;
                }
                in_block_comment = true;
                line = "";
                break;
            }
            break;
        }
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let Some(rest) = line.strip_prefix('#') else {
            continue;
        };
        let rest = rest.trim_start();
        let (name, raw_argument) = match rest.find(|c: char| c.is_whitespace() || c == ',') {
            Some(at) => (&rest[..at], rest[at..].trim()),
            None => (rest, ""),
        };
        if name.eq_ignore_ascii_case("requires") {
            let argument = strip_directive_comment(raw_argument);
            let argument = argument.strip_prefix(',').map(str::trim).unwrap_or(argument);
            out.push(argument);
        }
    }
    out
}

/// The reason a name that the tree does not carry yet gives.
///
/// The `ObjBindMethod` was the last name of the surface of either dialect
/// that the tree did not carry, and it is carried now: no name of the
/// surface refuses with this reason any more.
pub const NOT_CARRIED_YET: &str = "this runtime does not carry that name yet.";

/// The reason a name that is about Windows gives on a machine that is not.
pub const NOT_A_WINDOWS: &str = "this name is about Windows, and this machine is not.";

impl Dialect for V2 {
    fn the_arity_of_the_call_is_checked_at_the_load(&self) -> bool {
        // The extensions of KeySharp carry their own classes -- the
        // `Thread()` of the current pseudo-thread takes no argument -- and
        // the arity of them is not the one of the table of the v2.
        !self.keysharp
    }

    fn the_hotkeys_are_of_the_v2(&self) -> bool {
        true
    }

    fn a_single_character_is_the_name_of_a_key(&self) -> bool {
        true
    }

    fn the_name_of_a_label_may_carry_any_character(&self) -> bool {
        false
    }

    fn the_hotstrings_are_of_the_v2(&self) -> bool {
        true
    }

    fn a_while_may_carry_an_until(&self) -> bool {
        // Measured on the binary of v2.1-alpha.39: the `Until` that follows
        // the body of a `while` is refused at the load with
        // "Unexpected \"Until\"", so the v2.1 does not carry the clause. The
        // KeySharp dialect keeps the clause its own corpus speaks of.
        self.extended && self.keysharp
    }

    fn the_struct_keyword_is_known(&self) -> bool {
        // The memory-backed structs are of the v2.1; the ks dialect keeps
        // its own typed numbers and Struct of the extensions.
        self.extended && !self.keysharp
    }

    fn the_lexer_knows_the_null_assignment(&self) -> bool {
        self.extended
    }

    fn the_chain_may_be_skipped(&self) -> bool {
        self.extended
    }

    fn a_throw_may_be_a_function(&self) -> bool {
        self.extended
    }

    fn a_descriptor_may_carry_enumerability(&self) -> bool {
        self.extended
    }

    fn an_implicit_ahk_module_is_carried(&self) -> bool {
        self.extended
    }

    fn a_module_may_reexport_names(&self) -> bool {
        self.extended
    }

    fn a_type_may_be_called_without_a_parameter(&self) -> bool {
        self.extended
    }

    fn a_function_definition_is_an_expression(&self) -> bool {
        self.extended
    }

    fn a_required_parameter_may_follow_an_optional_one(&self) -> bool {
        self.extended
    }

    fn the_v2_1_mode_is_carried(&self) -> bool {
        self.extended
    }

    fn the_absent_value_may_be_the_class_of_the_is(&self) -> bool {
        self.extended
    }

    fn an_operator_refuses_the_unset_operand(&self) -> bool {
        // Measured on the binary of v2.1-alpha.39; the ks dialect keeps the
        // reading of the alphas it states that it speaks.
        self.extended && !self.keysharp
    }

    fn a_property_that_holds_a_function_is_a_method(&self) -> bool {
        true
    }

    fn an_expression_may_be_the_left_of_the_maybe(&self) -> bool {
        self.extended
    }

    fn a_comma_separates_statements(&self) -> bool {
        // Measured on the binary of v2.0.19: the comma at the
        // level of a statement separates statements, and a line that begins
        // with a comma continues the statement of the line before it. The v2
        // has it, and the v1 does not: the comma there separates the
        // parameters of a command.
        true
    }

    fn name(&self) -> &'static str {
        "v2"
    }

    fn is_keysharp(&self) -> bool {
        self.keysharp
    }

    fn the_name_to_parse_again(&self) -> &'static str {
        if self.h {
            "h2"
        } else if self.keysharp {
            if self.extended {
                "ks"
            } else {
                "ks20"
            }
        } else if self.extended {
            "v2.1"
        } else {
            "v2"
        }
    }

    fn version(&self) -> (u16, u16, u16, u16) {
        // The mechanisms of the v2.1 are of the v2.1, and the version that the
        // script reads is the one of the dialect that runs: `A_AhkVersion` is
        // "2.0.34" in the v2.0.34 and "2.1.0" behind the gate of the v2.1.
        if self.extended {
            (2, 1, 0, 0)
        } else {
            (2, 0, 34, 0)
        }
    }

    fn builtins(&self) -> &'static [Builtin] {
        crate::builtins::BUILTINS
    }

    fn tables(&self) -> (&'static str, &'static str) {
        (crate::surface::SURFACE_V2, crate::surface::PENDING_V2)
    }

    fn carries_variable(&self, name: &str) -> bool {
        crate::variables::carries(name)
    }

    fn carries_variable_at_run_time(&self, name: &str) -> bool {
        // The v2 spells every built-in variable with the prefix: a name
        // without it is a variable of the script, and a local called
        // `temp` is not the built-in `A_Temp`. `carries` answers the bare
        // names too -- the surface asks with them -- so the runtime asks
        // `is_built_in`, which wants the prefix, plus any dialect extension
        // variables (which likewise require the `A_` prefix).
        crate::variables::is_built_in(name) || self.carries_the_variable_of_the_extension(name)
    }

    fn refusal_of_variable(&self, name: &str) -> Option<&'static str> {
        crate::variables::refusal_of(name)
    }

    fn the_refusal_of_the_write_of_a_built_in_variable(
        &self,
        name: &str,
        op: AssignOp,
    ) -> Option<String> {
        // Measured on the binary of v2.0.19: the dialect refuses
        // the name when the script writes it, and it names the name as the
        // script spelled it.
        if !crate::variables::is_read_only(name) {
            return None;
        }
        Some(crate::variables::read_only(name, op))
    }

    fn the_place_of_the_argument_that_wants_the_name(&self, _name: &str) -> Option<usize> {
        None
    }

    /// The argument of `IsSet` that asks for the variable itself.
    ///
    /// Measured on the binary of v2.0.19: `IsSet(Var)` asks
    /// whether the variable has a value, and the argument is a variable and
    /// not an expression -- `IsSet(1)` is refused with "IsSet requires a
    /// variable.". The value of the name is not read: a variable that has
    /// no value is the answer zero, and not a failure.
    fn the_place_of_the_argument_that_wants_the_variable(&self, name: &str) -> Option<usize> {
        if name.eq_ignore_ascii_case("IsSet") {
            return Some(0);
        }
        None
    }

    fn class_of_an_object(&self) -> &'static str {
        "Object"
    }

    fn carries_the_class_of_the_runtime(&self, name: &str) -> bool {
        // The `Module` of the v2.1 is a class of the runtime, and the
        // import of a module binds an instance of it.
        crate::classes::is_type_of_the_key(name)
            || (self.extended && name.eq_ignore_ascii_case("module"))
    }

    fn carries_the_member_of_the_extension(&self, class: &str, member: &str) -> bool {
        // The members of KeySharp are behind the `--dialect=ks`. The v2.1
        // adds `Props` to every object through the prototype of `Any`, and
        // the class of a plain object of this tree is `Object`.
        (self.keysharp && crate::extensions::carries_the_member(class, member))
            || (self.extended
                && member.eq_ignore_ascii_case("props")
                && class.eq_ignore_ascii_case("object"))
            // The `DefineDefault` of the AHK_H is a member of an object, a
            // map and an array, behind the `--dialect=h2`.
            || (self.h
                && member.eq_ignore_ascii_case("definedefault")
                && matches!(
                    class.to_ascii_lowercase().as_str(),
                    "object" | "map" | "array"
                ))
    }

    fn the_extension_rows(&self) -> &'static str {
        if self.h {
            crate::h::SURFACE
        } else if self.keysharp {
            crate::extensions::SURFACE_ROWS
        } else if self.extended {
            crate::extensions::V2_1_SURFACE_ROWS
        } else {
            ""
        }
    }

    /// The `OnMessage` of the v2-H takes the window after the message.
    fn the_message_handler_takes_a_window(&self) -> bool {
        self.h
    }

    /// The default value of the AHK_H answers for a property or an item
    /// that an object does not have, under the h2.
    fn carries_the_default_of_an_object(&self) -> bool {
        self.h
    }

    /// The `Map(obj)` of the AHK_H, under the h2.
    fn carries_the_map_from_an_object(&self) -> bool {
        self.h
    }

    /// The `macro ` prefix of a definition, under the h2.
    fn carries_the_macro_keyword(&self) -> bool {
        self.h
    }

    fn is_the_h(&self) -> bool {
        self.h
    }

    /// The pause of a `Send` in braces, under the h2.
    fn carries_the_sleep_of_a_send(&self) -> bool {
        self.h
    }

    /// The address of a quoted text is the v1-H's alone: the h2 keeps the
    /// refusal of the v2.
    fn carries_the_address_of_a_text(&self) -> bool {
        false
    }

    /// The fields and the methods of a `Struct`, under the h2.
    fn carries_the_struct_instance(&self) -> bool {
        self.h
    }

    /// The native-call family of the AHK_H, under the h2.
    fn carries_the_native_calls(&self) -> bool {
        self.h
    }

    /// The v2-H has no slot for the name of a method: the name is the first
    /// argument of the call.
    fn the_name_of_a_method_is_the_type_of_the_answer(&self) -> bool {
        false
    }

    /// `s.1.1` is the item behind the pointer, under the h2.
    fn the_item_after_the_member_point_is_a_whole_number(&self) -> bool {
        self.h
    }

    /// The two directives of the AHK_H that name the class of the windows.
    fn carries_the_directive_of_the_window_class(&self, name: &str) -> bool {
        self.h
            && (name.eq_ignore_ascii_case("windowclassmain")
                || name.eq_ignore_ascii_case("windowclassgui"))
    }

    /// The `OnMessage` of the v2-H takes four parameters.
    fn the_maximum_of_a_builtin(&self, name: &str, max: u8) -> u8 {
        if self.h && name.eq_ignore_ascii_case("onmessage") {
            4
        } else {
            max
        }
    }

    /// The `MCodeH` of the v2-H is resolved by the fork from its library
    /// (`*LIB\MCODEH.AHK`), and the fork checks a function of a library at
    /// the call and not before it: measured on the binary of the v2-H, the
    /// call with the definition that is missing throws at the creation and
    /// a `try` catches it. The guard of the run lets the call through and
    /// the handler throws the shape of the fork.
    fn the_minimum_of_a_builtin(&self, name: &str, min: u8) -> u8 {
        if self.h && name.eq_ignore_ascii_case("mcodeh") {
            1
        } else {
            min
        }
    }

    fn carries_the_variable_of_the_extension(&self, name: &str) -> bool {
        // The extensions of KeySharp are behind the `--dialect=ks`, and the
        // v2.0.33 does not carry them. The v2.1 adds three of the same
        // names, answered by the same table of the runtime. The variables
        // of the fork are behind the `--dialect=h2`.
        (self.h && crate::h::carries_the_variable(name, "h2"))
            || (self.keysharp && crate::extensions::carries_the_variable(name))
            || (self.extended && crate::extensions::carries_the_variable_v2_1(name))
    }

    fn carries_the_class_of_the_extension(&self, name: &str) -> bool {
        // The extensions of KeySharp are behind the `--dialect=ks`, and the
        // v2.0.33 has Thread as a command and not as a class. The v2.1
        // carries the struct classes and the virtual-reference classes.
        (self.keysharp
            && (name.eq_ignore_ascii_case("thread")
                || name.eq_ignore_ascii_case("propref")
                || name.eq_ignore_ascii_case("argumenterror")
                || name.eq_ignore_ascii_case("scriptprocess")
                || name.eq_ignore_ascii_case("script")
                || name.eq_ignore_ascii_case("task")
                || name.eq_ignore_ascii_case("timer")
                || name.eq_ignore_ascii_case("keyinfo")
                || name.eq_ignore_ascii_case("realthread")
                || name.eq_ignore_ascii_case("varref")
                || name.eq_ignore_ascii_case("unsupportederror")
                || crate::classes::typed::is_a_class(name)))
            || (self.extended && !self.keysharp && crate::structs::is_a_struct_class_name(name))
            || (self.extended
                && (name.eq_ignore_ascii_case("propref")
                    || name.eq_ignore_ascii_case("varref")))
            // The class of the `ObjByRef` of the AHK_H is behind the
            // `--dialect=h2`. Its name is not the name of the function: a
            // name the dialect carries as a class is taken as a
            // construction before the built-in is looked up, and the class
            // `JSON` is the one of the v2-H alone.
            || (self.h
                && (name.eq_ignore_ascii_case("byrefobject")
                    || name.eq_ignore_ascii_case("json")
                    || name.eq_ignore_ascii_case("sevenzip")))
    }
    fn the_builtin_of_the_extension(
        &self,
        name: &str,
    ) -> Option<&'static crate::builtins::Builtin> {
        // The extensions of KeySharp are behind the `--dialect=ks`, and the
        // function added by the v2.1 is behind `--dialect=v2.1`. The v2.0.33
        // carries neither: its `throw` is a statement and not a name. The
        // names of the fork are behind the `--dialect=h2`, and a round of
        // the plan moves the ones it answers into the table of `h`.
        let wanted = name.to_lowercase();
        if self.h {
            return crate::h::the_builtin(&wanted, "h2");
        }
        if self.keysharp {
            if let Some(found) = crate::extensions::KS_BUILTINS
                .iter()
                .find(|builtin| builtin.name.to_lowercase() == wanted)
            {
                return Some(found);
            }
            if self.extended {
                return crate::extensions::V2_1_BUILTINS
                    .iter()
                    .find(|builtin| builtin.name.to_lowercase() == wanted);
            }
            return None;
        }
        if self.extended {
            return crate::extensions::V2_1_BUILTINS
                .iter()
                .find(|builtin| builtin.name.to_lowercase() == wanted);
        }
        None
    }
    fn the_backslash_is_a_letter_of_a_name(&self) -> bool {
        // The v2 refuses the backslash outside of a text.
        false
    }

    fn lookup_variable(&self, name: &str, rt: &mut Runtime) -> Option<Result<Value, RuntimeError>> {
        crate::variables::lookup(name, rt)
    }

    fn write_variable(
        &self,
        name: &str,
        op: AssignOp,
        value: &Value,
        line: u32,
        rt: &mut Runtime,
    ) -> Option<Result<Value, RuntimeError>> {
        crate::variables::write(name, op, value, line, rt)
    }

    fn legacy_commands(&self) -> bool {
        false
    }

    fn the_type_of_the_warning(&self, name: &str) -> Option<crate::warnings::WarningType> {
        match name.to_lowercase().as_str() {
            "all" => Some(crate::warnings::WarningType::All),
            "varunset" => Some(crate::warnings::WarningType::VarUnset),
            "useunsetlocal" => Some(crate::warnings::WarningType::UseUnsetLocal),
            "useunsetglobal" => Some(crate::warnings::WarningType::UseUnsetGlobal),
            "useenv" => Some(crate::warnings::WarningType::UseEnv),
            "localsameasglobal" => Some(crate::warnings::WarningType::LocalSameAsGlobal),
            "classoverwrite" => Some(crate::warnings::WarningType::ClassOverwrite),
            "unreachable" => Some(crate::warnings::WarningType::Unreachable),
            // The v2.1-alpha.13 warns about bytes of a script file that
            // cannot be decoded as UTF-8. The name is a warning type of the
            // gate: the v2.0.33 refuses it at the load.
            "utf8" => self
                .the_struct_keyword_is_known()
                .then_some(crate::warnings::WarningType::Utf8),
            _ => None,
        }
    }

    fn the_mode_of_the_warning(&self, name: &str) -> Option<crate::warnings::WarningMode> {
        match name.to_lowercase().as_str() {
            "msgbox" => Some(crate::warnings::WarningMode::MsgBox),
            "stdout" => Some(crate::warnings::WarningMode::StdOut),
            "outputdebug" => Some(crate::warnings::WarningMode::OutputDebug),
            "off" => Some(crate::warnings::WarningMode::Off),
            _ => None,
        }
    }

    fn the_types_of_the_warning(&self) -> &'static [crate::warnings::WarningType] {
        if self.the_struct_keyword_is_known() {
            &[
                crate::warnings::WarningType::VarUnset,
                crate::warnings::WarningType::LocalSameAsGlobal,
                crate::warnings::WarningType::Unreachable,
                crate::warnings::WarningType::Utf8,
            ]
        } else {
            &[
                crate::warnings::WarningType::VarUnset,
                crate::warnings::WarningType::LocalSameAsGlobal,
                crate::warnings::WarningType::Unreachable,
            ]
        }
    }

    fn the_default_warnings(&self) -> crate::warnings::TheModes {
        let mut modes = crate::warnings::TheModes::the_defaults_of_the_v2();
        modes.utf8 = if self.the_struct_keyword_is_known() {
            crate::warnings::WarningMode::MsgBox
        } else {
            crate::warnings::WarningMode::Off
        };
        modes
    }

    fn assign_with_equal(&self) -> bool {
        false
    }

    fn percent_looks_at_the_environment(&self) -> bool {
        false
    }

    fn hotstrings_are_statements(&self) -> bool {
        false
    }

    fn the_hotkeys_are_labels(&self) -> bool {
        false
    }

    fn the_section_that_runs_ends_at_the_hotkey(&self) -> bool {
        false
    }

    fn carries_directive(&self, name: &str) -> bool {
        crate::lexer::carries_directive(name)
            // The v2.1 names the module directives and the packing of a
            // struct. The runtime answers each one with what it carries:
            // the implicit `AHK` module is there, and the loading of module
            // files and the packing are not.
            || (self.extended
                && matches!(
                    name.to_ascii_lowercase().as_str(),
                    "module" | "import" | "structpack"
                ))
            // The two directives of the AHK_H that name the class of the
            // windows of the script and of its GUIs.
            || self.carries_the_directive_of_the_window_class(name)
            // The directive of the AHK_H that gives the objects of the
            // script a default value.
            || (self.h && name.eq_ignore_ascii_case("definedefaultobjectvalue"))
            // The directive of the AHK_H that makes a function of the
            // script out of a native call.
            || (self.h && name.eq_ignore_ascii_case("dllimport"))
            // The two directives of the same page that the contract does not
            // carry -- the page documents them inside another page, so the
            // generator makes no row for them -- and the default of the case
            // of the maps.
            || (self.h
                && (name.eq_ignore_ascii_case("definedefaultarrayvalue")
                    || name.eq_ignore_ascii_case("definedefaultmapvalue")
                    || name.eq_ignore_ascii_case("mapcasesense")))
            // The two directives of the AHK_H that say whether a command
            // that finds no window or no control throws.
            || (self.h
                && (name.eq_ignore_ascii_case("targetwindowerror")
                    || name.eq_ignore_ascii_case("targetcontrolerror")))
            // The directive of the AHK_H that says whether the fork loads the
            // library scripts of its resources. **Measured on the release of
            // the v2-H**: the release loads a script that carries it bare,
            // with `On`, with `Off` and with a value that is none of them,
            // and the script goes on. The tree reads the line and carries no
            // library of the resources.
            || (self.h && name.eq_ignore_ascii_case("usestdlib"))
            // The directive of the AHK_H that gives the sleep time of a
            // critical object. **Measured on the release of the v2-H**: the
            // release loads a script that carries it bare, with the parameter
            // of its page (`1`) and with a value that is no number, and the
            // script goes on.
            || (self.h && name.eq_ignore_ascii_case("criticalobjectsleeptime"))
            // The directive of the AHK_H that gives the time a critical
            // object waits. **Measured on the release of the v2-H**: the
            // release loads a script that carries it bare, with the parameter
            // of its page (`1`) and with a value that is no number, and the
            // script goes on.
            || (self.h && name.eq_ignore_ascii_case("criticalobjecttimeout"))
    }

    fn unset_is_blank(&self) -> bool {
        false
    }

    fn division_by_zero_is_blank(&self) -> bool {
        false
    }

    fn add_concatenates(&self) -> bool {
        false
    }
}

impl Dialect for V1 {
    fn the_hotkeys_are_of_the_v2(&self) -> bool {
        false
    }

    /// The name that parses the script again: the H1 is the v1 with the
    /// additions of the fork, and the two are told apart here.
    fn the_name_to_parse_again(&self) -> &'static str {
        if self.h { "h1" } else { "v1" }
    }

    /// The rows of the contract of the AHK_H, behind the `--dialect=h1`.
    fn the_extension_rows(&self) -> &'static str {
        if self.h { crate::h::SURFACE } else { "" }
    }

    /// The names of the fork that the h1 carries: the phase H1 of the
    /// plan is the one that answers them.
    fn the_builtin_of_the_extension(
        &self,
        name: &str,
    ) -> Option<&'static crate::builtins::Builtin> {
        if self.h {
            crate::h::the_builtin(name, "h1")
        } else {
            None
        }
    }

    fn the_name_of_a_label_may_carry_any_character(&self) -> bool {
        true
    }

    fn the_declaration_may_carry_the_equal_sign(&self) -> bool {
        true
    }

    fn the_hotstrings_are_of_the_v2(&self) -> bool {
        false
    }
    fn name(&self) -> &'static str {
        "v1"
    }

    /// The variables of the fork, behind the `--dialect=h1`.
    fn carries_the_variable_of_the_extension(&self, name: &str) -> bool {
        self.h && crate::h::carries_the_variable(name, "h1")
    }

    /// The pause of a `Send` in braces, behind the `--dialect=h1`: the page
    /// of the features of the v1-H says that a number in braces pauses for
    /// that many milliseconds.
    fn carries_the_sleep_of_a_send(&self) -> bool {
        self.h
    }

    /// The address of a quoted text, behind the `--dialect=h1`: `&"Text"`
    /// answers the address of the block the runtime keeps for that text.
    fn carries_the_address_of_a_text(&self) -> bool {
        self.h
    }

    /// The fields and the methods of a `Struct`, under the h1.
    fn carries_the_struct_instance(&self) -> bool {
        self.h
    }

    /// The native-call family of the AHK_H, under the h1.
    fn carries_the_native_calls(&self) -> bool {
        self.h
    }

    fn is_the_h(&self) -> bool {
        self.h
    }

    /// The name of a method of an object of a `DynaCall` is the type of the
    /// answer of the call, under the h1.
    fn the_name_of_a_method_is_the_type_of_the_answer(&self) -> bool {
        self.h
    }

    /// `s.1.1` is the item behind the pointer, under the h1.
    fn the_item_after_the_member_point_is_a_whole_number(&self) -> bool {
        self.h
    }

    /// The class of the `ObjByRef`, behind the `--dialect=h1`.
    fn carries_the_class_of_the_extension(&self, name: &str) -> bool {
        self.h && name.eq_ignore_ascii_case("byrefobject")
    }

    fn is_the_v1(&self) -> bool {
        true
    }

    fn the_words_of_the_missing_library(&self) -> &'static str {
        // Measured on the binary of the v1.1.37.02: the v1 refuses a
        // library that is not there with "Function library not found.",
        // and not with the words of the v2.
        "Function library not found."
    }

    fn the_option_of_an_include_is_in_the_name_of_the_file(&self) -> bool {
        // Measured on the binary of the v1.1.37.02: the `#Include "*i
        // a-file.ahk"` of the v1 is refused with `#Include file
        // ""*i a-file.ahk"" cannot be opened.` -- the name of the file is
        // the text as it was written, the quotes included, and the option is
        // looked for in it.
        false
    }

    fn version(&self) -> (u16, u16, u16, u16) {
        (1, 1, 37, 2)
    }

    fn builtins(&self) -> &'static [Builtin] {
        crate::v1::BUILTINS
    }

    fn tables(&self) -> (&'static str, &'static str) {
        (crate::surface::SURFACE_V1, crate::surface::PENDING_V1)
    }

    fn carries_variable(&self, name: &str) -> bool {
        if crate::v1::variables::is_excluded_from_v1(name) {
            return false;
        }
        crate::variables::carries(name) || crate::v1::carries_variable(name)
    }

    fn carries_variable_at_run_time(&self, name: &str) -> bool {
        if crate::v1::variables::is_excluded_from_v1(name) {
            return false;
        }
        crate::v1::answers_with_the_value(name)
            || crate::variables::is_built_in(name)
            || self.carries_the_variable_of_the_extension(name)
    }

    fn refusal_of_variable(&self, name: &str) -> Option<&'static str> {
        if crate::variables::carries(name) {
            return crate::variables::refusal_of(name);
        }
        crate::v1::refusal_of_variable(name)
    }

    fn the_place_of_the_argument_that_wants_the_name(&self, name: &str) -> Option<usize> {
        crate::v1::the_place_of_the_argument_that_wants_the_name(name)
    }

    fn the_place_of_the_argument_that_wants_the_variable(&self, name: &str) -> Option<usize> {
        crate::v1::the_place_of_the_argument_that_wants_the_variable(name)
    }

    fn every_argument_that_is_a_variable_keeps_it(&self, name: &str) -> bool {
        crate::v1::every_argument_that_is_a_variable_keeps_it(name)
    }

    fn the_native_call_takes_the_buffer_of_the_variable(&self, name: &str) -> bool {
        // The v1 takes the variable of the caller for every argument of its
        // native calls, and the tree asks it before it asks this.
        let _ = name;
        false
    }

    fn the_native_call_checks_that_the_text_is_terminated(&self) -> bool {
        // The v1 does not refuse a text that is not null-terminated inside
        // the buffer of the variable: the call goes.
        false
    }

    fn the_native_call_keeps_the_length_of_the_variable(&self) -> bool {
        // The v1 keeps the length of the variable that a native call writes
        // into: the bytes of it change and the length does not.
        true
    }
    fn the_index_with_a_comma_is_a_chain(&self) -> bool {
        true
    }

    fn the_command_has_a_body(&self, name: &str) -> bool {
        crate::v1::the_command_has_a_body(name)
    }

    fn refuses_the_call_of_a_function_at_the_load(&self) -> bool {
        true
    }

    fn the_command_has_to_be_a_command(&self) -> bool {
        true
    }

    fn the_command_is_the_else(&self, name: &str) -> bool {
        crate::v1::the_command_is_the_else(name)
    }

    fn the_statement_is_a_command(&self, name: &str) -> bool {
        // Measured on the binary of v1.1.37.02: the `break`, the
        // `continue`, the `return` and the `goto` are commands of the v1,
        // matched case-insensitively (`IfEqual, A_Gui, PVwin, Return 0`).
        name.eq_ignore_ascii_case("break")
            || name.eq_ignore_ascii_case("continue")
            || name.eq_ignore_ascii_case("return")
            || name.eq_ignore_ascii_case("goto")
    }

    fn the_hotstring_directive_refuses_an_unknown_option(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the `#Hotstring` of the v1
        // refuses nothing: the `#Hotstring, Bogus` loads.
        false
    }

    fn the_escaped_percent_sign_is_a_literal(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the escape of the v1 makes
        // the percent sign that it carries a literal, and it does not open
        // the name of a variable: the `MsgBox `%x`` is the command with the
        // text "%x".
        true
    }

    fn the_if_may_carry_a_tail(&self) -> bool {
        true
    }

    fn the_if_may_be_a_legacy_comparison(&self) -> bool {
        true
    }

    fn the_control_flow_may_be_a_value(&self) -> bool {
        true
    }

    fn the_bracket_is_named_alone(&self) -> bool {
        // The v1 names the bracket and nothing else: the `x := (1` is a
        // "Missing ")" and the line of the script is not under it.
        true
    }

    fn the_closing_brace_names_the_text(&self) -> bool {
        // The v1 names the brace and nothing else: the `y := 2 }` is an
        // "Unexpected "}"" with no text under it.
        false
    }

    fn the_body_may_be_missing(&self) -> bool {
        // The v1 takes none of them: the `if (1)` that is the last line of
        // the script is a script that loads.
        true
    }

    fn the_assignment_may_have_no_value(&self) -> bool {
        // The `y :=` writes the empty text, and the line that comes is a
        // statement of its own.
        true
    }

    fn the_assignment_continues_the_tail(&self) -> bool {
        // The `:=` at the end of the tail is an operator, and the tail takes
        // the line that comes with it.
        true
    }

    fn the_space_separates_the_values(&self) -> bool {
        // The v1 does not ask for the space: the `x := "a""b"` is the text
        // `a"b`.
        false
    }

    fn the_quote_escapes_the_quote(&self) -> bool {
        // The quote of the v1 escapes itself: the `"a""b"` is the text `a"b`.
        true
    }

    fn the_escape_of_the_dialect(&self, next: char) -> char {
        // Measured on the binary of v1.1.37.02: the `a of the
        // v1 is a bell, and the `s is the letter itself: the v1 has no `s.
        // The `0 is the digit `0` too: the `FileAppend, a`0b, *` writes
        // `a0b`, and the fourth parameter of the `MsgBox` reads the digit.
        // Only the v2 reads the `0 as the character NUL.
        match next {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'v' => '\u{b}',
            '0' => '0',
            'a' => '\u{7}',
            other => other,
        }
    }

    fn the_escape_may_be_in_a_name(&self) -> bool {
        // The name of the v1 may carry the escape: the `x := a`c` is the name
        // "ac".
        true
    }

    fn the_escape_protects_the_quote_of_a_text(&self) -> bool {
        // The escape of the v1 does not protect the quote of a text: the
        // `x := "a`"b"` is the text "a" and the name `b"`.
        false
    }

    fn the_words_may_be_the_name_of_a_variable(&self) -> bool {
        // The words of the v1 may be the name of a variable: the `while := 5`
        // writes the variable "while", and the `x := while` reads it.
        true
    }

    fn the_count_of_the_loop_is_a_number(&self) -> bool {
        // The count of the `Loop` of the v1 is a number and not an
        // expression: the `loop n` is skipped.
        true
    }

    fn the_brace_of_the_body_of_the_loop_is_at_the_end_of_the_line(&self) -> bool {
        // The brace that opens the body of the loop of the v1 is the one
        // that is at the end of the line.
        true
    }

    fn the_for_is_the_one_of_the_v1(&self) -> bool {
        // The `for` of the v1 walks the keys of an array and nothing else,
        // and it names the word that is missing.
        true
    }

    fn the_name_may_not_carry_an_illegal_character(&self) -> bool {
        // The name of the v1 may not carry a quote, and the escape that it
        // carries is expanded before the name is looked at. The refusal is
        // where the name is a variable, and not where it is the name of a
        // command.
        true
    }

    fn the_single_quote_is_not_a_text(&self) -> bool {
        // The single quote is not a text in the v1: it begins a symbol, and
        // the symbol is refused where an expression wants an operand.
        true
    }

    fn the_illegal_character_names_the_symbol(&self) -> bool {
        // The v1 names the symbol that begins at the character: the `;c` of
        // the `x := 1;c`.
        true
    }

    fn the_illegal_character_says_the_leftmost(&self) -> bool {
        // The v1 says "The leftmost character above is illegal in an
        // expression.".
        true
    }

    fn the_text_that_is_not_closed_is_named_alone(&self) -> bool {
        // The v1 says "Missing close-quote" and names the text that was read.
        true
    }

    fn the_quote_that_is_not_closed_is_an_error(&self) -> bool {
        // The v1 has no texts in the line of a command, and the quote that is
        // not closed there is not an error: the parser refuses the text when
        // it reads it as an expression.
        false
    }

    fn the_text_that_is_a_number_is_false(&self) -> bool {
        true
    }

    fn the_text_that_was_written_is_a_string(&self) -> bool {
        true
    }

    fn the_operators_answer_a_number(&self) -> bool {
        true
    }

    fn class_of_an_object(&self) -> &'static str {
        // The v1 has no classes: the object of it has no class, and its
        // `__Class` is empty.
        ""
    }

    fn carries_the_class_of_the_runtime(&self, _name: &str) -> bool {
        // The v1 has no class types: the name `Func` of it is a function.
        false
    }

    fn the_backslash_is_a_letter_of_a_name(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the backslash is
        // a letter of a name of the v1: the `A\B := 1` is refused with the
        // name "A\B", and the name is not a legal name of a variable.
        true
    }

    fn the_lexer_knows_the_legacy_operators(&self) -> bool {
        // The v1 knows the `<>`, which is the `!=` of the v2.
        true
    }

    fn lookup_variable(&self, name: &str, rt: &mut Runtime) -> Option<Result<Value, RuntimeError>> {
        // The v1 carries the variables of the v2, and the ones of its own:
        // the name is the one that the dialect spells. The ones that the v1
        // spells in its own way come first: the flag of the v1 is the "On"
        // and the "Off", and the number one and zero of the v2.
        crate::v1::lookup_variable(name, rt)
    }

    fn write_variable(
        &self,
        name: &str,
        op: AssignOp,
        value: &Value,
        line: u32,
        rt: &mut Runtime,
    ) -> Option<Result<Value, RuntimeError>> {
        // Measured on the binary of v1.1.37.02: the v1 refuses
        // the write of a built-in variable with its own reason, and the rule
        // of the v1 is the wider one: it comes first.
        if crate::v1::variables::is_excluded_from_v1(name) {
            return None;
        }
        crate::v1::write_variable(name, op, value, line, rt)
            .or_else(|| crate::variables::write(name, op, value, line, rt))
    }

    fn legacy_commands(&self) -> bool {
        true
    }

    fn a_key_of_the_registry_that_cannot_be_opened_is_not_a_failure(&self) -> bool {
        // Measured on the binary of v1.1.37.02
        // (`source/script.cpp`, the `PerformLoopReg`): the `RegOpenKeyEx`
        // that does not answer `ERROR_SUCCESS` makes the v1 return `OK`,
        // and the loop of a key that is not there has no turn.
        true
    }

    fn the_type_of_the_warning(&self, name: &str) -> Option<crate::warnings::WarningType> {
        match name.to_lowercase().as_str() {
            "all" => Some(crate::warnings::WarningType::All),
            "useunsetlocal" => Some(crate::warnings::WarningType::UseUnsetLocal),
            "useunsetglobal" => Some(crate::warnings::WarningType::UseUnsetGlobal),
            "useenv" => Some(crate::warnings::WarningType::UseEnv),
            "localsameasglobal" => Some(crate::warnings::WarningType::LocalSameAsGlobal),
            "classoverwrite" => Some(crate::warnings::WarningType::ClassOverwrite),
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 carries the type "Unreachable" as well, and the text of
            // the warning is the one of the v2.
            "unreachable" => Some(crate::warnings::WarningType::Unreachable),
            _ => None,
        }
    }

    fn the_mode_of_the_warning(&self, name: &str) -> Option<crate::warnings::WarningMode> {
        match name.to_lowercase().as_str() {
            "msgbox" => Some(crate::warnings::WarningMode::MsgBox),
            "stdout" => Some(crate::warnings::WarningMode::StdOut),
            "outputdebug" => Some(crate::warnings::WarningMode::OutputDebug),
            "off" => Some(crate::warnings::WarningMode::Off),
            _ => None,
        }
    }

    fn the_types_of_the_warning(&self) -> &'static [crate::warnings::WarningType] {
        &[
            crate::warnings::WarningType::UseUnsetLocal,
            crate::warnings::WarningType::UseUnsetGlobal,
            crate::warnings::WarningType::UseEnv,
            crate::warnings::WarningType::LocalSameAsGlobal,
            crate::warnings::WarningType::ClassOverwrite,
            crate::warnings::WarningType::Unreachable,
        ]
    }

    fn the_default_warnings(&self) -> crate::warnings::TheModes {
        crate::warnings::TheModes::the_defaults_of_the_v1()
    }

    fn the_parameters_that_may_not_be_left_out(&self, name: &str) -> &'static [u8] {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // name of the file of the `FileSetTime` of the v1 may be left out: the
        // file of the loop that runs is the one that is changed, and there is
        // no such file outside of a loop.
        //
        // Measured on the binary of v1.1.37.02: the name of
        // the file of the `FileSetAttrib` of the v1 may be left out as well,
        // and the control of the `ControlGetPos` of the v1 may be left out:
        // the window that is the last one found is the one that is asked.
        if name.eq_ignore_ascii_case("FileSetTime")
            || name.eq_ignore_ascii_case("FileSetAttrib")
            || name.eq_ignore_ascii_case("ControlGetPos")
        {
            return &[];
        }
        crate::builtins::required_parameters(name)
    }

    fn assign_with_equal(&self) -> bool {
        true
    }

    fn the_list_takes_the_first_item(&self) -> bool {
        true
    }

    fn the_items_after_the_first_may_assign(&self) -> bool {
        true
    }

    fn the_section_is_appended_without_a_space(&self) -> bool {
        true
    }

    fn a_continuation_line_is_joined_with_a_space(&self) -> bool {
        true
    }

    fn the_starters_of_a_continuation_line_are_the_ones_of_the_v1(&self) -> bool {
        true
    }

    fn the_msgbox_takes_the_modes_of_its_parameters(&self) -> bool {
        true
    }

    fn the_list_ends_at_the_end_of_the_line(&self) -> bool {
        true
    }

    fn the_line_that_begins_with_a_closing_bracket_holds_no_action(&self) -> bool {
        true
    }

    fn the_refusal_of_a_bracket_that_is_not_closed_waits_for_the_lines_that_come(&self) -> bool {
        true
    }

    fn the_escape_after_the_name_of_a_command_is_a_part_of_the_name(&self) -> bool {
        true
    }

    fn percent_looks_at_the_environment(&self) -> bool {
        true
    }

    fn hotstrings_are_statements(&self) -> bool {
        true
    }

    fn the_hotkeys_are_labels(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 writes a hotkey in a line of its own.
        true
    }

    fn the_section_that_runs_ends_at_the_hotkey(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // code that comes after the first hotkey or the first hotstring of
        // the v1 does not run.
        true
    }

    fn carries_directive(&self, name: &str) -> bool {
        // V2-only directives do not exist in v1 / h1.
        if name.eq_ignore_ascii_case("dllload")
            || name.eq_ignore_ascii_case("hotif")
            || name.eq_ignore_ascii_case("hotiftimeout")
            || name.eq_ignore_ascii_case("suspendexempt")
        {
            return false;
        }
        crate::lexer::carries_directive(name)
            || crate::v1::carries_directive(name)
            // The directive of the v1-H that the page documents: the fork
            // shows no warning of an access violation for a continuable
            // exception when it is off, and this runtime shows none at all.
            || (self.h && name.eq_ignore_ascii_case("warncontinuableexception"))
            // The directive of the AHK_H that makes a function of the
            // script out of a native call.
            || (self.h && name.eq_ignore_ascii_case("dllimport"))
            // The two directives of the AHK_H that name the class of the
            // windows of the script and of its GUIs.
            || self.carries_the_directive_of_the_window_class(name)
    }

    /// The two directives of the AHK_H that name the class of the windows.
    fn carries_the_directive_of_the_window_class(&self, name: &str) -> bool {
        self.h
            && (name.eq_ignore_ascii_case("windowclassmain")
                || name.eq_ignore_ascii_case("windowclassgui"))
    }

    fn unset_is_blank(&self) -> bool {
        true
    }

    fn division_by_zero_is_blank(&self) -> bool {
        true
    }

    fn add_concatenates(&self) -> bool {
        true
    }

    fn a_text_that_is_not_a_number_is_a_zero(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the
        // DllCall of the v1 takes the blank variable for the parameter
        // that wants a number, and the number is a zero.
        true
    }

    fn the_native_call_takes_the_name_of_the_variable(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the name of
        // a variable in the place of the argument of a DllCall is the
        // variable, and the type that asks for the address of one writes
        // into it.
        true
    }

    fn formats_the_numbers(&self) -> bool {
        true
    }

    fn the_number_may_be_followed_by_a_name(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 reads
        // a name that begins with a number, and the parameter of a command
        // of the v1 is a text.
        true
    }

    fn the_numbers_may_be_names(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // names of the v1 may begin with a number, and the number alone is
        // the name of a variable.
        true
    }

    fn the_increment_after_a_number_is_an_operator(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `++` and the `--` that come after a number are the increment of the
        // v1: the `0++` is the increment of the variable "0".
        true
    }

    fn the_increment_of_a_literal_is_blank(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 does not refuse the increment of a literal, and the value of it
        // is the empty text.
        true
    }

    fn the_exponent_needs_a_point(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // scientific notation of the v1 needs a decimal point.
        true
    }

    fn the_number_keeps_the_text_that_was_written(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the number of
        // the v1 is a "pure number", and it keeps the text that was written.
        true
    }

    fn a_value_that_is_not_a_number_is_blank(&self) -> bool {
        true
    }

    fn the_nested_class_is_a_member_of_the_instance(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `o.D` is the class that C holds, and o is an instance of C.
        true
    }

    fn the_static_of_a_class_is_a_member_of_the_instance(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `Static MaxOptions := 10` of a class is read by the
        // `This.MaxOptions` of a method of it.
        true
    }

    fn the_base_of_an_object_is_the_class_of_it(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the `o.Base` is
        // the class of o, and the statics of the class are read through it.
        true
    }

    fn the_call_of_a_class_makes_nothing(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // class of the v1 has no `Call`, and the instance of it is made with
        // the `new`.
        true
    }

    fn the_name_of_a_function_is_a_value(&self) -> bool {
        // The name of a function of the v1 is not a value, and the name of a
        // command of the v1 is not a value either.
        false
    }

    fn the_maximum_of_the_parameters(&self, max: u8) -> u32 {
        // The table of the v1 says 255 when the built-in takes any number of
        // arguments, and the v1 counts ten thousand there.
        if max == 255 { 10000 } else { max as u32 }
    }

    fn a_member_that_is_not_there_is_answered(&self) -> bool {
        // The v1 answers a member that a value does not have.
        true
    }

    fn the_name_that_the_script_builds_and_that_is_not_there_is_answered(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // creates the variable of the name that the script builds and reads it.
        true
    }

    fn the_name_that_the_script_builds_is_legal(&self, name: &str) -> bool {
        // Measured on the binary of v1.1.37.02
        // (the probe of the measurement): the name of a variable of the v1 may not have a
        // space, a tab, or one of the characters that are special in an
        // expression. The `#`, the `$` and the `@` are legal in the name of
        // a variable, even though they are special somewhere else.
        !name
            .chars()
            .any(|letter| crate::v1::the_illegal_letters_of_a_name().contains(&letter))
    }

    fn the_name_of_a_property_may_be_any_text(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // takes the name of a property as the text that is written until the
        // colon.
        true
    }

    fn the_name_of_a_property_that_the_script_builds_is_refused(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // wants the name of a property between quotes.
        true
    }

    fn the_literal_that_is_not_closed_names_the_statement(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // names no text.
        false
    }

    fn the_item_of_an_object_is_its_property(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // takes the item of an object for the property of that name.
        true
    }

    fn the_object_has_the_methods_of_the_base_object(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // object of the v1 has no method of the base object of the v2.
        false
    }

    fn the_array_has_the_length_and_the_capacity(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // array of the v1 has neither the length nor the capacity.
        false
    }

    fn the_array_has_the_methods_of_the_v1(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // has the `Insert` and the `Remove`, and the v2 does not.
        true
    }

    fn the_compound_write_of_a_thing_that_is_not_a_number_is_dropped(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // does not write the property when the value that is there is not a
        // number.
        true
    }

    fn the_item_of_an_array_that_is_not_there_is_the_empty_text(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // does not refuse the item of an array that is not there.
        true
    }

    fn the_array_grows_with_the_write_of_an_item(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // makes the array grow with the write of an item that is not there.
        true
    }

    /// Whether the value of a class hands over the methods of the class.
    ///
    /// Measured on the binary of the v1.1.37.02: the
    /// `RegisterCallback(this.MyMethod)` of the v1, where `this` is the
    /// value of the class, answers the address of the callback of the
    /// method.
    fn the_class_value_hands_over_its_methods(&self) -> bool {
        true
    }

    fn the_item_of_an_array_with_a_key_that_is_not_a_number_is_its_property(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // takes the item of an array with a key that is not a number for the
        // property of that name.
        true
    }

    fn the_place_without_a_value_of_an_array_is_the_empty_text(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 has no
        // place without a value, and the place that the literal leaves empty
        // is the empty text.
        true
    }

    fn the_dynamic_write_inside_a_function_is_refused(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // write of a name that the script builds is not refused inside a
        // function -- `f() { n := "y", %n% := 3 }` writes the global `y`,
        // and `f(var) { %var% := 3 }` writes the variable that the
        // parameter names. What the v1 refuses is the name that is blank,
        // and the blank is the one of the variable that names it: inside a
        // function that variable is a local, and a local that was never
        // assigned is blank -- the `a := 1` of the script and the
        // `f() { %a% := 7 }` is "This dynamic variable is blank".
        false
    }

    fn the_message_of_the_dynamic_write_inside_a_function(&self) -> &'static str {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 says that the dynamic variable is blank.
        "This dynamic variable is blank. If this variable was not intended to be dynamic, remove the % symbols from it."
    }

    fn the_blank_dynamic_name_is_refused(&self) -> bool {
        // Measured on the binary of v1.1.37.02
        // (source/script.cpp:9090): the v1 refuses the name that the
        // script builds and that is blank, and it refuses it with the
        // same words as the write of a name inside a function.
        true
    }

    fn the_message_of_the_blank_dynamic_name(&self) -> &'static str {
        // Measured on the binary of v1.1.37.02
        // (source/script.cpp:9090): the v1 says that the dynamic
        // variable is blank.
        "This dynamic variable is blank. If this variable was not intended to be dynamic, remove the % symbols from it."
    }

    fn an_object_has_no_text(&self) -> bool {
        // The text of an object of the v1 is the empty text.
        true
    }

    fn the_refusal_of_a_global_of_a_built_in_variable(&self, name: &str) -> Option<String> {
        // Measured on the binary of v1.1.37.02: the v1 refuses
        // the `global` of a built-in variable.
        if crate::v1::may_not_be_declared(name) {
            return Some(format!(
                "Built-in variables must not be declared.\n     Specifically: {name}"
            ));
        }
        None
    }

    fn the_refusal_of_the_write_of_a_built_in_variable(
        &self,
        name: &str,
        op: AssignOp,
    ) -> Option<String> {
        // Measured on the binary of v1.1.37.02: the v1 refuses
        // the write of every built-in variable of the dialect -- the ones that
        // the v2 lets a script write as well -- and the reason is the same
        // for every operator. The concat is the one that the v1 accepts: the
        // built-in keeps the value that it had.
        if op == AssignOp::Concat {
            return None;
        }
        if !crate::v1::is_read_only(name) {
            return None;
        }
        Some(format!(
            "Not allowed as an output variable.\n     Specifically: {name}"
        ))
    }

    fn the_refusal_of_the_increment_of_a_built_in_variable(&self, name: &str) -> Option<String> {
        // Measured on the binary of v1.1.37.02: the increment of
        // a built-in variable of the v1 is refused at the load, and the reason
        // is the one of the write.
        if !crate::v1::is_read_only(name) {
            return None;
        }
        Some(format!(
            "Not allowed as an output variable.\n     Specifically: {name}"
        ))
    }

    fn the_refusal_of_an_invalid_parameter(
        &self,
        name: &str,
        parameters: &[String],
    ) -> Option<String> {
        // Measured on the binary of v1.1.37.02: the v1 checks
        // the parameter of its commands when the script loads, and the
        // complaint of the v1 is its own.
        crate::v1::the_refusal_of_a_parameter(name, parameters)
    }

    fn accepts_a_hash_a_dollar_and_an_at_in_a_name(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the name of a
        // variable of the v1 may carry the "#", the "$" and the "@".
        true
    }

    fn the_parameter_may_not_be_blank(&self, name: &str, place: usize) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // sub-command of a command of the v1 has to be there, and the
        // complaint of the v1 is the one of the parameter that may not be
        // blank.
        crate::v1::the_parameter_may_not_be_blank(name, place)
    }

    fn the_output_variable_may_be_blank(&self, name: &str, place: usize) -> bool {
        crate::v1::the_output_may_be_blank(name, place)
    }

    fn the_label_of_the_command(&self, name: &str) -> Option<TheLabelOfACommand> {
        // Measured on the binary of v1.1.37.02: the label that
        // a command of the v1 names is checked when the script loads.
        crate::v1::the_label_of_the_command(name)
    }

    fn the_goto_is_refused_with_the_labels(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 refuses
        // the jump at the end of the load, and not with the labels.
        false
    }

    fn the_refusal_of_a_jump_into_a_block(&self) -> &'static str {
        // Measured on the binary of v1.1.37.02: the v1 names
        // the `Gosub` as well.
        "A Goto/Gosub must not jump into a block that doesn't enclose it."
    }

    fn the_refusal_of_the_name_of_a_variable(&self, _place: usize, text: &str) -> Option<String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1 checks
        // the name of a variable of the script when the script loads, and
        // the complaint of the v1 is its own.
        crate::v1::the_refusal_of_the_name_of_a_variable(text)
    }

    fn the_refusal_of_the_percent_sign_of_a_parameter(
        &self,
        _place: usize,
        text: &str,
    ) -> Option<String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // checks the percent sign of every parameter of its commands when the
        // script loads.
        crate::v1::the_refusal_of_the_percent_sign_of_a_parameter(text)
    }

    fn the_names_of_a_tail_are_checked(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // reads the tail of a list as symbols, and the name of each one of
        // them is checked.
        true
    }

    fn the_refusal_of_the_percent_sign_of_an_expression(
        &self,
        run: &str,
        empty: bool,
    ) -> Option<String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 opens a name with the percent sign, and the name that is not
        // closed and the name that is empty have a complaint of their own.
        crate::v1::the_refusal_of_the_percent_sign_of_an_expression(run, empty)
    }

    fn the_refusal_of_the_percent_sign_of_an_expression_of_a_legacy_assignment(
        &self,
        text: &str,
        operand: &str,
    ) -> Option<String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the value of the
        // legacy assignment that begins with a percent sign and a space is an
        // expression of the v1, and the percent sign of it opens the name of
        // a variable: the `x = % %` is refused with the operand "%".
        if !crate::v1::the_text_is_an_expression_of_the_v1(text) {
            return None;
        }
        // The name that the percent sign opens has to close.
        let empty = operand == "%%";
        if !empty && operand.len() > 1 && operand.ends_with('%') {
            return None;
        }
        crate::v1::the_refusal_of_the_percent_sign_of_an_expression(operand, empty)
    }

    fn the_refusal_of_the_point_of_an_operand(&self, text: &str) -> Option<String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // name that the script builds may not carry a point.
        crate::v1::the_refusal_of_the_point_of_an_operand(text)
    }

    fn the_refusal_of_the_text_of_a_member(&self, text: &str) -> Option<String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // name of a member of the v1 may not be a text.
        crate::v1::the_refusal_of_the_text_of_a_member(text)
    }

    fn the_name_of_the_word_that_wants_a_parameter(&self, word: &str) -> String {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `if` of the v1 is a command that has no name of its own, and the
        // complaint of it is '"" requires at least 1 parameter. Specifically:
        // if'. The other words name themselves.
        if word == "if" {
            return String::new();
        }
        the_name_of_the_word(word)
    }

    fn the_refusal_of_the_until_that_has_no_loop(&self) -> Option<String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `until` of the v1 that no loop takes is refused with "UNTIL with no
        // matching LOOP", and it names nothing else.
        Some("UNTIL with no matching LOOP".to_string())
    }

    fn a_line_is_a_definition(&self, rest: &str) -> Option<bool> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // definition of the v1 is the line `f(a) {` and the line `f(a)` with
        // the brace on the line that comes next, and when there is anything
        // else after the parenthesis that closes the list, the line is a
        // call. The `f(a) { return a }` is a call of the name "f", and it is
        // refused with "Call to nonexistent function.".
        let rest = rest.trim();
        if rest.is_empty() {
            // The brace may be on the line that comes next, and the token
            // that comes after the parenthesis decides.
            return None;
        }
        Some(rest == "{")
    }

    fn the_definition_needs_a_body(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // definition of the v1 needs a body, and the `f(a) {` at the end of
        // the file is a call.
        true
    }

    fn the_failure_of_a_condition_is_not_reported(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 does not report the failure of the condition of an `if` or of a
        // `while`, and the condition is false.
        true
    }

    fn the_failure_of_a_condition_is_the_refusal_of_the_load(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1 does not
        // report the failure of the condition of a construct at all, and
        // there is no load that is refused by it.
        false
    }

    fn the_refusal_of_the_object_literal(&self) -> &'static str {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 names the key of the literal, and not the property of it.
        "Missing \"key:\" in object literal."
    }

    fn the_blank_at_the_end_of_a_list_is_refused(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 refuses the blank at the end of the list with "Blank parameter".
        true
    }

    fn the_comma_at_the_end_of_a_list_is_a_parameter(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 counts the comma at the end of the list of the arguments, and the
        // blank that it leaves is refused with "Blank parameter".
        true
    }

    fn the_parameter_of_the_return_is_read_first(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 reads the parameter of the return before it refuses the return.
        true
    }

    fn a_loop_without_a_body_ends_the_script(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 takes the body of a loop from the statement that comes next, and
        // the script that has none ends at the loop.
        true
    }

    fn the_write_of_a_property_of_a_value_that_is_not_an_object_is_dropped(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 drops the write of a property of a value that is not an object.
        true
    }

    fn the_operand_that_is_not_there_is_not_refused(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 does not refuse the expression whose operand is not there.
        true
    }

    fn the_operand_that_is_not_there_poisons_the_value_that_holds_it(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // call that takes the operand that is not there is the operand that is
        // not there, and so is the member of it and the literal that holds it.
        true
    }

    fn a_line_that_ends_with_an_operator_continues(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 merges the line that begins with an operator with the one before
        // it, and not the other way round.
        false
    }

    fn the_line_that_begins_with_the_word_holds_no_action(&self, word: &str) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // operators of the v1 are the words that hold no action when they
        // begin the line, and the `true` and the `false` are the same.
        matches!(word, "not" | "and" | "or" | "true" | "false")
    }

    fn the_message_of_the_refused_declaration(&self, text: &str) -> String {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 says that the line holds no action, and it names the
        // declaration.
        format!("This line does not contain a recognized action.\n     Specifically: {text}")
    }

    fn the_load_is_a_phase_of_its_own(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1 has no
        // phase of the load: the first refusal in the order of the lines is
        // the one that is reported, and the refusal of an expression stops
        // the load of the script.
        false
    }

    fn the_stray_brace_waits_for_the_rest_of_the_load(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1 reads the
        // rest of the line of a brace that closes nothing as a statement and
        // defers the `Unexpected "}"` behind every other refusal of the load.
        true
    }

    fn the_newline_of_a_declaration_becomes(&self) -> &'static str {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // declaration that goes on to the line that comes is named
        // without the newline in it -- the "Static x" and the ", y := 1"
        // are the "Static x, y := 1".
        ""
    }

    fn the_dynamic_name_is_a_statement_of_its_own(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: a line that is
        // a name that the script builds holds no action, and the v1
        // refuses it with the text of the line.
        false
    }

    fn the_bare_local_is_a_declaration_of_no_name(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 accepts the `local` alone inside a function.
        true
    }

    fn the_bare_global_is_the_mode_of_the_script(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 refuses the `global` alone at the top level of the script.
        false
    }

    fn the_declaration_with_no_name_is_the_first_statement(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 accepts the `local` alone and the `static` alone when they
        // are the first statement of the body of the function.
        true
    }

    fn the_closing_parenthesis_of_a_call_is_needed(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 does not need the parenthesis that closes the call of a name
        // that is not a function, and the call is refused at the load.
        false
    }

    /// The v1: the newline that is inside a bracket ends the expression.
    ///
    /// Measured on the binary of the v1.1.37.02: the list of the arguments
    /// that is not closed does not go on to the line that comes next.
    fn the_newline_inside_a_bracket_continues_the_expression(&self) -> bool {
        false
    }

    fn the_body_of_a_hotkey_is_a_scope(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the body of a
        // hotkey is the body of the script, and the `local` of it is a line
        // that holds no action. The v1 has no `static` at all.
        false
    }

    fn the_list_of_the_parameters_may_be_written_in_more_than_one_line(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1 refuses
        // the list of the parameters that is written in more than one line.
        false
    }

    fn the_operand_of_the_percent_sign_may_carry_a_bracket(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the text that is
        // between the percent signs of the v1 is the name of a variable and
        // not an expression, and the v1 refuses the `x.%a[1]%`.
        false
    }

    fn the_unclosed_name_is_refused_by_the_bracket(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the text that is
        // between the percent signs of the v1 is the name of a variable and
        // not an expression, and the v1 refuses the name that is not closed
        // with "This parameter contains a variable name missing its ending
        // percent sign." and not with the bracket that comes after it.
        false
    }

    fn the_line_of_a_command_that_ends_with_a_comma_continues(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the comma at the
        // end of the line of a command does not open the line that follows.
        false
    }

    fn the_hotkey_carries_the_condition_of_the_hot_if(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the hotkey of the
        // v1 is the name of it, and the name that is written twice is always
        // a duplicate.
        false
    }


    fn the_tail_of_a_call_to_a_name_that_is_not_a_function_is_text(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 reads the rest of the line as text when the name of the call is
        // not a function, and the refusal of the call is the only one of the
        // line.
        //
        // The H of the v1 calls the object that a variable holds by the name
        // of the variable -- the `TrueSleep(1000)` of the page of the
        // `DynaCall` -- and the arguments of a call end at the parenthesis
        // that closes them: the rest of the line is read. The name that is
        // no function, no function of the `WinApi` and no variable of the
        // script is refused at the end of the parse all the same.
        !self.h
    }

    fn the_tail_of_a_list_is_text(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 reads the tail of a statement as a list of items, and an item
        // that is not an expression is a text: it is the parameter of a
        // command, and the v1 does not run it and does not refuse it.
        true
    }

    fn the_message_of_the_brace_that_opens_the_body(&self) -> Option<&'static str> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 names the brace that opens the body, and the v2 names the
        // construct that opens it.
        Some("Unexpected \"{\"")
    }

    fn the_brace_after_a_value_opens_a_literal(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 refuses the brace that follows a value at once, and it does not
        // look for the brace that closes the literal of an object.
        false
    }

    fn the_refusal_of_the_arity_of_a_command(
        &self,
        name: &str,
        count: usize,
        _minimum: u8,
    ) -> Option<TheRefusalOfTheArity> {
        // Measured on the binary of v1.1.37.02: the v1 has two
        // forms of the complaint of the number of the parameters, and the
        // commands that are not in the table of the v1 answer with the one
        // that names the command.
        crate::v1::the_refusal_of_the_arity(name, count)
    }

    fn the_defaults_of_the_settings(&self) {
        // Measured on the binary of v1.1.37.02: the v1 begins
        // with the mode of the coordinates in the "Window", with the method
        // of the sending in the "Event" and with the mode of the matching of
        // the titles in 1.
        crate::settings::the_defaults_of_the_v1();
    }

    fn the_space_separates_the_increment(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // has no call without parentheses, and the space does not separate the
        // operator of the increment from the name.
        false
    }

    fn the_increment_of_a_built_in_variable_changes_nothing(&self, name: &str) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // does not let a script write a built-in variable, and the increment of
        // one changes nothing.
        crate::v1::is_read_only(name)
    }

    fn the_write_of_a_built_in_variable_goes_nowhere(&self, name: &str, op: AssignOp) -> bool {
        // Measured on the binary of v1.1.37.02: the concat on a
        // built-in variable of the v1 is accepted, and the built-in keeps the
        // value that it had: the write goes nowhere.
        op == AssignOp::Concat && crate::v1::is_read_only(name)
    }

    fn the_new_makes_an_instance(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 has
        // the `new`.
        true
    }

    fn a_method_of_the_class_object_is_a_method_of_the_class(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 calls
        // the method of the class object.
        true
    }

    fn the_call_of_a_method_checks_the_arity(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 does
        // not check the number of the arguments of a method.
        false
    }

    fn every_value_carries_its_class(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the `__Class`
        // of the v1 is a property of an object.
        false
    }

    fn the_built_in_checks_the_kind_of_its_arguments(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 does
        // not check the kind of the arguments.
        false
    }

    fn the_parameter_wants_a_number(&self, name: &str, index: usize) -> bool {
        // Measured on the binary of v1.1.37.02: the parameter
        // of the v1 that wants a number takes the number that the text of it
        // starts with.
        crate::v1::wants_a_number(name, index)
    }

    fn the_parameter_keeps_its_text(&self, name: &str, index: usize) -> bool {
        // Measured on the binary of v1.1.37.02: the amount of
        // the `EnvAdd` and of the `EnvSub` is the text of it when it is not
        // an expression.
        crate::v1::keeps_its_text(name, index)
    }

    fn a_whole_number_that_does_not_fit_is_the_largest_one(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the whole
        // number that is written and does not fit is the largest one.
        true
    }

    fn the_names_of_the_body_of_a_class_are_one_set(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the body of a
        // class of the v1 has one set of names.
        true
    }

    fn the_static_method_is_refused(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 has no
        // static method.
        true
    }

    fn the_accessor_takes_an_expression(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // body of the getter of the v1 is a block of statements, and the
        // expression is refused with "Not a valid property
        // getter/setter.\n     Specifically: get => 1".
        false
    }

    fn the_member_of_an_accessor_without_a_body_is_a_call(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 reads the member that has no body as a method of the property,
        // and it refuses it with "Missing "{".\n     Specifically: p.get()".
        true
    }

    fn the_member_that_is_refused_is_named_whole(&self) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 names the line of the member, and not the whole of it.
        false
    }

    fn the_duplicate_names_the_member_that_was_written(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the refusal
        // names the member that was written.
        true
    }

    fn the_class_that_is_declared_twice_has_its_own_words(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 refuses
        // the class that is declared twice with "Duplicate class
        // definition.".
        true
    }

    fn the_name_of_a_class_or_of_a_function_may_be_assigned(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 takes
        // the name of a class and the name of a function of the machine as
        // the name of a variable.
        true
    }

    fn a_class_and_a_function_may_have_the_same_name(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 takes a
        // class and a function of the same name, in either order.
        true
    }

    fn the_function_that_is_declared_twice_has_its_own_words(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 refuses
        // the function that is declared twice with "Duplicate function
        // definition.".
        true
    }

    fn the_class_is_a_variable(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the class of
        // the v1 is a variable of the script, and the `new` reads it.
        true
    }

    fn the_call_of_a_built_in_wins_over_the_variable(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 calls
        // the built-in and not the variable that carries its name.
        true
    }

    fn the_name_of_a_class_may_be_a_word_of_the_language(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 takes
        // the name of a class as it is written.
        true
    }

    fn the_missing_brace_of_a_class_names_the_class(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 names
        // the text that comes after the word "class".
        true
    }

    fn the_class_that_is_not_closed_names_the_class(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 names
        // the class when the brace that closes it is not there.
        true
    }

    fn the_word_class_alone_holds_an_action(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 refuses
        // the word alone.
        false
    }

    fn the_base_may_be_a_class_of_the_runtime(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 has no
        // class types, and the base of a class is a class of the script.
        false
    }

    fn the_class_may_extend_itself(&self) -> bool {
        // Measured on the binary of v1.1.37.02: a class that
        // extends itself runs, and the class is its own base.
        true
    }

    fn the_refusal_of_a_body_without_a_head(&self, kind: &str) -> String {
        // Measured on the binary of v1.1.37.02: the v1 says
        // what the body was missing, in capitals, and not the word it found.
        match kind {
            "Catch" => "CATCH with no matching TRY".into(),
            "Finally" => "FINALLY with no matching TRY or CATCH".into(),
            _ => "ELSE with no matching IF".into(),
        }
    }

    fn the_scope_of_a_function_is_its_own(&self) -> bool {
        // Measured on the binary of v1.1.37.02: every function
        // of the v1 has its own scope.
        true
    }

    fn the_name_of_a_member_of_a_class(
        &self,
        class: &str,
        member: &str,
        _is_static: bool,
    ) -> String {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // spells the method "A.m" and the getter "A.p.get".
        format!("{class}.{member}")
    }

    fn the_base_is_the_base_of_the_class(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 has
        // the `base`.
        true
    }

    fn the_statics_are_initialised_at_load(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1
        // initialises the static variables of the functions and of the
        // classes when the script loads.
        true
    }

    fn the_default_of_a_parameter_may_be_written_with_the_equal_sign(&self) -> bool {
        // Measured on the binary of v1.1.37.02: the v1 writes
        // the default value of a parameter with the equal sign as well.
        true
    }

    fn the_byref_is_a_word_of_the_parameters(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The version of a requirement names the dialect of the script.
    ///
    /// Measured on the binaries of both dialects: the `#Requires` directive
    /// names the version of the interpreter that the script needs, and the
    /// version names the dialect -- the `v1.1` is the v1, the `v2.0` is the
    /// v2 and the `v2.1` is the v2.1.
    #[test]
    fn the_version_of_a_requirement_names_the_dialect() {
        let cases = [
            ("#Requires AutoHotkey v1.1", "v1"),
            ("#Requires AutoHotkey v1", "v1"),
            ("#Requires AutoHotkey v1.1.33+ Unicode 64-bit", "v1"),
            ("#Requires AutoHotkey v2", "v2"),
            ("#Requires AutoHotkey v2.0", "v2"),
            ("#Requires AutoHotkey v2.0.33", "v2"),
            ("#Requires AutoHotkey v2.0.34", "v2"),
            ("#Requires AutoHotkey v2.0 64-bit", "v2"),
            ("#Requires AutoHotkey >=2.0 <2.1", "v2"),
            ("#Requires AutoHotkey v2.1", "v2.1"),
            ("#Requires AutoHotkey v2.1-a", "v2.1"),
            ("#Requires AutoHotkey v2.1-alpha.16", "v2.1"),
            ("#Requires AutoHotkey v2.1-alpha.18 64-bit", "v2.1"),
            ("#Requires AutoHotkey 64-bit v2.1-alpha.18", "v2.1"),
            ("#Requires AutoHotkey v2.1-alpha.16 Unicode", "v2.1"),
            ("#Requires AutoHotkey v2.1-alpha.16 U64", "v2.1"),
            ("#Requires AutoHotkey >=2.1", "v2.1"),
            ("#Requires AutoHotkey >=2.1-alpha.14 <2.2", "v2.1"),
            ("#Requires AutoHotkey >2.0.34", "v2.1"),
            ("#Requires AutoHotkey v2.1-alpha.16 ; needs v2.1", "v2.1"),
            ("#Requires, AutoHotkey v2.1-alpha.16", "v2.1"),
            ("\u{feff}#Requires AutoHotkey v2.1-alpha.16", "v2.1"),
            ("/*\n#Requires AutoHotkey v2.0\n*/\n#Requires AutoHotkey v2.1", "v2.1"),
            ("#Requires AutoHotkey 64-bit\n#Requires AutoHotkey v2.1-alpha.16", "v2.1"),
            ("#Requires AutoHotkey v2.0\n#Requires AutoHotkey v2.1-alpha.16", "v2.1"),
            ("#Requires AutoHotkey v2.0\n#Requires AutoHotkey <2.1", "v2"),
            ("#Requires v1", "v1"),
            ("#Requires v2", "v2"),
            ("#Requires v2.1", "v2.1"),
            ("#Requires ks", "ks"),
            ("#Requires ks20", "ks20"),
            // The `<` and the `<=` want an interpreter that is earlier, and
            // the v2 is the earlier one of the two v2 dialects.
            ("#Requires AutoHotkey <2.1", "v2"),
            ("#Requires AutoHotkey <=2.1", "v2"),
        ];
        for (source, expected) in cases {
            let dialect = the_dialect_of_the_source(source).expect("the dialect is named");
            assert_eq!(dialect.the_name_to_parse_again(), expected, "{source}");
        }
    }

    /// A script that names no dialect keeps the one of the caller.
    #[test]
    fn a_script_that_names_no_dialect_keeps_the_one_of_the_caller() {
        assert!(the_dialect_of_the_source("FileAppend(\"x\", \"*\")\n").is_none());
        // The name of the interpreter alone names no version.
        assert!(the_dialect_of_the_source("#Requires AutoHotkey\n").is_none());
        // A build specifier alone names no version.
        assert!(the_dialect_of_the_source("#Requires AutoHotkey 64-bit\n").is_none());
        // A line that is a comment is not a directive.
        assert!(the_dialect_of_the_source("; #Requires AutoHotkey v1.1\n").is_none());
        assert!(the_dialect_of_the_source("/*\n#Requires AutoHotkey v2.1\n*/\n").is_none());
        // A third word that is not a version or build specifier is not a requirement at all.
        assert!(the_dialect_of_the_source("#Requires AutoHotkey v1.1 extra\n").is_none());
    }

    /// Multi-token requirements, build specifiers, and the `v2.1` shorthand
    /// are checked accurately by `the_requirement::met` and `the_mode_of`.
    #[test]
    fn the_requirement_handles_multi_token_builds_ranges_and_v2_1_shorthand() {
        assert!(the_requirement::met(v2_1(), "v2.1"));
        assert!(the_requirement::met(ks(), "v2.1"));
        assert!(!the_requirement::met(v2(), "v2.1"));
        assert!(!the_requirement::met(ks_20(), "v2.1"));
        assert!(!the_requirement::met(v1(), "v2.1"));

        assert!(the_requirement::met(v2_1(), "AutoHotkey >=2.1-alpha.14 <2.2"));
        assert!(!the_requirement::met(v2(), "AutoHotkey >=2.1-alpha.14 <2.2"));
        assert!(the_requirement::met(v2(), "AutoHotkey >=2.0 <2.1"));
        assert!(!the_requirement::met(v2_1(), "AutoHotkey >=2.0 <2.1"));
        assert!(the_requirement::met(v2_1(), "AutoHotkey v2.1 Unicode"));
        assert!(!the_requirement::met(v2_1(), "AutoHotkey v2.1 ANSI"));
        assert!(!the_requirement::met(v2_1(), "AutoHotkey v2.1 extra"));

        if core::mem::size_of::<usize>() == 8 {
            assert!(the_requirement::met(v2_1(), "AutoHotkey v2.1-alpha.18 64-bit"));
            assert!(the_requirement::met(v2_1(), "AutoHotkey 64-bit v2.1-alpha.18"));
            assert!(the_requirement::met(v2_1(), "AutoHotkey v2.1 U64"));
            assert!(!the_requirement::met(v2_1(), "AutoHotkey v2.1 32-bit"));
            assert!(!the_requirement::met(v2_1(), "AutoHotkey v2.1 U32"));
        }

        assert_eq!(the_requirement::the_mode_of("AutoHotkey 2.0"), Some(true));
        assert_eq!(
            the_requirement::the_mode_of("AutoHotkey 64-bit v2.0"),
            Some(true)
        );
        assert_eq!(
            the_requirement::the_mode_of("AutoHotkey v2.1-alpha.16 64-bit"),
            Some(false)
        );
        assert_eq!(
            the_requirement::the_mode_of("AutoHotkey >=2.1-alpha.14 <2.2"),
            Some(false)
        );
        assert_eq!(the_requirement::the_mode_of("AutoHotkey 64-bit"), None);
    }
}

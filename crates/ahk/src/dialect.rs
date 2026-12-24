//! Dialect trait isolating the runtime and parser across AutoHotkey families
//! (default: v2.0.34; legacy: v1.1.37.02, plus v2.1, h1, h2, KeySharp).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::ast::AssignOp;
use crate::builtins::Builtin;
use crate::runtime::{Runtime, RuntimeError, Value};

/// Capitalize the first letter of a keyword for v2 error messages (`"If"`, `"Until"`, `"While"`, `"Goto"`).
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

/// Label parameter metadata for v1 commands (`GroupAdd`, `Hotkey`, `SetTimer`).
/// v1.1.37.02: missing labels fail at load; function names are accepted for hotkey/timer targets.
#[derive(Debug, Clone, PartialEq)]
pub enum TheLabelOfACommand {
    /// The parameter names a label of the script.
    Label(usize),
    /// The parameter names a label of the script or a function of it.
    LabelOrFunction(usize),
}

/// Exhaustive identity of each of the seven isolated dialects.
///
/// Unlike [`Dialect::name`], which returns `"v2"` for all five v2-family
/// dialects, `DialectId` unambiguously identifies every dialect and allows the
/// Rust compiler to enforce exhaustive handling across policy tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DialectId {
    V1,
    H1,
    V2_0,
    V2_1,
    H2,
    Ks,
    Ks20,
    Au3,
}

impl DialectId {
    /// Every dialect supported by this runtime, in canonical order.
    pub const ALL: [DialectId; 8] = [
        Self::V1,
        Self::H1,
        Self::V2_0,
        Self::V2_1,
        Self::H2,
        Self::Ks,
        Self::Ks20,
        Self::Au3,
    ];

    /// Canonical CLI/flag name (`"v1"`, `"h1"`, `"v2"`, `"v2.1"`, `"h2"`, `"ks"`, `"ks20"`, `"au3"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V1 => "v1",
            Self::H1 => "h1",
            Self::V2_0 => "v2",
            Self::V2_1 => "v2.1",
            Self::H2 => "h2",
            Self::Ks => "ks",
            Self::Ks20 => "ks20",
            Self::Au3 => "au3",
        }
    }

    /// Coarse dialect family (`"v1"`, `"v2"`, or `"au3"`).
    pub const fn family_name(self) -> &'static str {
        match self {
            Self::V1 | Self::H1 => "v1",
            Self::V2_0 | Self::V2_1 | Self::H2 | Self::Ks | Self::Ks20 => "v2",
            Self::Au3 => "au3",
        }
    }

    /// Whether this dialect belongs to the v1 family (`v1` or `h1`).
    pub const fn is_v1_family(self) -> bool {
        match self {
            Self::V1 | Self::H1 => true,
            Self::V2_0 | Self::V2_1 | Self::H2 | Self::Ks | Self::Ks20 | Self::Au3 => false,
        }
    }

    /// Whether this dialect belongs to the v2 family (`v2`, `v2.1`, `h2`, `ks`, `ks20`).
    pub const fn is_v2_family(self) -> bool {
        match self {
            Self::V1 | Self::H1 | Self::Au3 => false,
            Self::V2_0 | Self::V2_1 | Self::H2 | Self::Ks | Self::Ks20 => true,
        }
    }

    /// Whether this dialect is AutoIt v3 (`au3`).
    pub const fn is_au3(self) -> bool {
        matches!(self, Self::Au3)
    }

    /// Whether this dialect enables v2.1-alpha syntax/runtime mechanisms (`v2.1` or `ks`).
    pub const fn is_v2_1_extended(self) -> bool {
        match self {
            Self::V2_1 | Self::Ks => true,
            Self::V1 | Self::H1 | Self::V2_0 | Self::H2 | Self::Ks20 | Self::Au3 => false,
        }
    }

    /// Whether this dialect is KeySharp (`ks` or `ks20`).
    pub const fn is_keysharp(self) -> bool {
        match self {
            Self::Ks | Self::Ks20 => true,
            Self::V1 | Self::H1 | Self::V2_0 | Self::V2_1 | Self::H2 | Self::Au3 => false,
        }
    }

    /// Whether this dialect carries AHK_H extensions (`h1` or `h2`).
    pub const fn is_ahk_h(self) -> bool {
        match self {
            Self::H1 | Self::H2 => true,
            Self::V1 | Self::V2_0 | Self::V2_1 | Self::Ks | Self::Ks20 | Self::Au3 => false,
        }
    }
}

/// Return the static [`Dialect`] instance corresponding to `id`.
pub fn by_id(id: DialectId) -> &'static dyn Dialect {
    match id {
        DialectId::V1 => v1(),
        DialectId::H1 => h1(),
        DialectId::V2_0 => v2(),
        DialectId::V2_1 => v2_1(),
        DialectId::H2 => h2(),
        DialectId::Ks => ks(),
        DialectId::Ks20 => ks_20(),
        DialectId::Au3 => au3(),
    }
}

/// Per-dialect behavioral contract measured against official interpreters.
pub trait Dialect: Sync {
    /// Unambiguous dialect identity (exhaustive across all 7 dialects; no default).
    fn id(&self) -> DialectId;

    /// Explicit compile-time policy table for this dialect (no implicit defaults).
    fn policy(&self) -> &'static crate::dialect_policy::DialectPolicy;

    /// Family name (`"v1"` or `"v2"`) — prefer [`Dialect::id`] when distinguishing sub-dialects.
    fn name(&self) -> &'static str;

    /// The name that parses the script again: the one a worker thread
    /// uses to read the source on its own side. The default is the name;
    /// the dialects that share a name tell themselves apart here.
    fn the_name_to_parse_again(&self) -> &'static str {
        self.name()
    }

    /// True for v1-family dialects (e.g. `FileInstall` puts overwrite flag at arg #4 vs #3 in v2).
    fn is_the_v1(&self) -> bool {
        false
    }

    fn is_keysharp(&self) -> bool {
        false
    }

    /// Numeric interpreter version for `#Requires` (v2.0.34, v1.1.37.02).
    /// Major mismatch is rejected (e.g. v2.0.19 rejects `#Requires v1.1`, `v2.0.20`, and `v2.1`).
    fn version(&self) -> (u16, u16, u16, u16) {
        self.policy().runtime.version
    }

    /// The pre-release tag of the interpreter, when the dialect models one
    /// (`Some("alpha.40")` for the v2.1 dialect, which is the
    /// v2.1-alpha.40 binary). A pre-release sorts below the release of the
    /// same numbers, and the official alpha refuses a `#Requires
    /// AutoHotkey v2.1` that names the release (measured on
    /// v2.1-alpha.40). Every dialect of this tree models a release except
    /// the v2.1, and the audit of this default is that audit: `None` is
    /// right for the v1, the h1, the v2, the h2, the ks and the ks20, and
    /// the v2.1 carries the one override.
    fn the_pre_release_tag(&self) -> Option<&'static str> {
        None
    }

    /// Interpreter banner for rejected `#Requires` (e.g. `"AutoHotkey v2.0.33 64-bit"`, `"AutoHotkey v1.1.37.02 Unicode 64-bit"`).
    fn the_current_interpreter(&self) -> String {
        let (major, minor, patch, build) = self.version();
        let bits = core::mem::size_of::<usize>() * 8;
        // The tag of a pre-release answers the way the binary names itself
        // (measured on v2.1-alpha.40: "AutoHotkey v2.1-alpha.40 64-bit" --
        // no part of zero in the shape of a pre-release).
        let tag = match self.the_pre_release_tag() {
            Some(tag) if patch == 0 => format!("-{tag}"),
            Some(tag) => format!(".{patch}-{tag}"),
            None => format!(".{patch}"),
        };
        if self.is_the_v1() {
            format!("AutoHotkey v{major}.{minor}.{patch}.{build:02} Unicode {bits}-bit")
        } else {
            format!("AutoHotkey v{major}.{minor}{tag} {bits}-bit")
        }
    }

    /// True if newlines inside `(...)` or `[...]` continue the expression (v2.0.33: true; v1: false).
    fn the_newline_inside_a_bracket_continues_the_expression(&self) -> bool {
        true
    }

    /// True if an unclosed bracket ends at newline unless the next line starts with a continuation operator (v1.1.37.02).
    fn the_list_ends_at_the_end_of_the_line(&self) -> bool {
        false
    }

    /// True if a stray leading `)` or `]` is rejected as `"This line does not contain a recognized action."` (v1.1.37.02).
    fn the_line_that_begins_with_a_closing_bracket_holds_no_action(&self) -> bool {
        false
    }

    /// True if an escape immediately after a command name stays part of the name (v1.1.37.02: ``FileAppend`, hi, *``).
    fn the_escape_after_the_name_of_a_command_is_a_part_of_the_name(&self) -> bool {
        false
    }

    /// True if later unrecognized-action lines are reported before an earlier unclosed bracket (v1.1.37.02).
    fn the_refusal_of_a_bracket_that_is_not_closed_waits_for_the_lines_that_come(&self) -> bool {
        false
    }

    /// True if function parameter lists may span multiple lines (v2.0.33: true; v1: false).
    fn the_list_of_the_parameters_may_be_written_in_more_than_one_line(&self) -> bool {
        true
    }

    /// True if `%...%` dynamic names may contain index brackets (v2.0.33: `x.%a[1]%`; v1: false).
    fn the_operand_of_the_percent_sign_may_carry_a_bracket(&self) -> bool {
        true
    }

    /// True if an unclosed `%` reports a following mismatched/unclosed bracket instead (v2.0.33: `Unexpected ")"`, `Missing "]"`).
    fn the_unclosed_name_is_refused_by_the_bracket(&self) -> bool {
        true
    }

    /// True if hotkey bodies form function scopes allowing `local`/`static` (v2.0.33: true; v1: false).
    fn the_body_of_a_hotkey_is_a_scope(&self) -> bool {
        true
    }

    /// True if a trailing comma continues a parentheseless call onto the next line (v2.0.33: true; v1: false).
    fn the_line_of_a_command_that_ends_with_a_comma_continues(&self) -> bool {
        true
    }

    /// True if hotkey uniqueness includes the active `#HotIf` condition text (v2.0.33: true; v1: name-only).
    fn the_hotkey_carries_the_condition_of_the_hot_if(&self) -> bool {
        true
    }

    /// The built-ins that the dialect carries.
    fn builtins(&self) -> &'static [Builtin];

    /// Embedded `(supported_surface, pending_surface)` TSV tables.
    fn tables(&self) -> (&'static str, &'static str);

    /// Whether the dialect carries the built-in variable of this name.
    ///
    /// The name is the one that the dialect spells: `A_Clipboard` and not
    /// `Clipboard`.
    fn carries_variable(&self, name: &str) -> bool;

    /// Runtime built-in variable lookup with exact script spelling (v2 requires `A_` prefix; v1 accepts bare names).
    fn carries_variable_at_run_time(&self, name: &str) -> bool {
        self.carries_variable(name)
    }

    /// The reason the dialect does not answer the built-in variable.
    ///
    /// `None` means the dialect answers the name.
    fn refusal_of_variable(&self, name: &str) -> Option<&'static str>;

    /// 0-based index of an argument taking a variable name (v1.1.37.02 `IsSet(x)`; `None` in v2).
    fn the_place_of_the_argument_that_wants_the_name(&self, name: &str) -> Option<usize> {
        let _ = name;
        None
    }

    /// 0-based index of an implicit OutputVar/ByRef argument (v1.1.37.02: e.g. `VarSetCapacity` #0, `StrReplace` #3; v2 uses `&var`).
    fn the_place_of_the_argument_that_wants_the_variable(&self, name: &str) -> Option<usize> {
        let _ = name;
        None
    }

    /// True if naked-variable arguments keep caller VarRef binding for output copy-back
    /// (v1.1.37.02 `script2.cpp:13619`, e.g. `DllCall` pointer out-params).
    fn every_argument_that_is_a_variable_keeps_it(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// True if `"Str"` parameters in `DllCall` pass the caller variable's writable buffer (v2.0.33).
    fn the_native_call_takes_the_buffer_of_the_variable(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case("DllCall")
    }

    /// True if `DllCall` `"Str"` rejects buffers missing a null terminator (`"String not null-terminated."`, v2.0.33; v1: false).
    fn the_native_call_checks_that_the_text_is_terminated(&self) -> bool {
        true
    }

    /// True if `DllCall` `"Str"` output preserves the variable's pre-allocated length (v1.1.37.02; v2 truncates to written text).
    fn the_native_call_keeps_the_length_of_the_variable(&self) -> bool {
        false
    }

    /// True if `a[1, 2]` chains as `a[1][2]` (v1.1.37.02; v2 passes both args to `__Item`).
    fn the_index_with_a_comma_is_a_chain(&self) -> bool {
        false
    }

    /// True if unknown function calls and arity errors are rejected at load time (v1.1.37.02; v2 checks at runtime).
    fn refuses_the_call_of_a_function_at_the_load(&self) -> bool {
        false
    }

    /// True if statement-head calls must be commands, not functions (v1.1.37.02 rejects `StrLen "abc"`).
    fn the_command_has_to_be_a_command(&self) -> bool {
        false
    }

    /// True for v1 conditional commands with a body (`IfInString`, `IfMsgBox`, v1.1.37.02).
    fn the_command_has_a_body(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// True if `name` is the v1 `else` command (v1.1.37.02).
    fn the_command_is_the_else(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// True if `name` parses as a statement command inside another command's tail (v1.1.37.02: `IfMsgBox, No, break`).
    fn the_statement_is_a_command(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// True if `#Hotstring` rejects unknown options with `"Invalid option."` (v2.0.33: true; v1.1.37.02: false).
    fn the_hotstring_directive_refuses_an_unknown_option(&self) -> bool {
        true
    }

    /// True if `` `% `` emits a literal `%` without starting a deref (v1.1.37.02: ``MsgBox `%x`` -> `"%x"`; v2: false).
    fn the_escaped_percent_sign_is_a_literal(&self) -> bool {
        false
    }

    /// True if `if (cond) <tail>` parses and discards `<tail>` on the same line (v1.1.37.02; v2 rejects `"Unexpected \"If\""`).
    fn the_if_may_carry_a_tail(&self) -> bool {
        false
    }

    /// True if legacy `if x = literal` compares against unquoted text (v1.1.37.02; v2 parses expression comparison).
    fn the_if_may_be_a_legacy_comparison(&self) -> bool {
        false
    }

    /// True if `if`/`while` may appear inline inside an `if` condition (v1.1.37.02: `if (0) if (1) x := 1`; v2: false).
    fn the_control_flow_may_be_a_value(&self) -> bool {
        false
    }

    /// True if `Missing ")"` omits the offending line text (v1.1.37.02; v2 prints it).
    fn the_bracket_is_named_alone(&self) -> bool {
        false
    }

    /// True if `Unexpected "}"` prints the offending line text (v2: true; v1.1.37.02: false).
    fn the_closing_brace_names_the_text(&self) -> bool {
        true
    }

    /// True if `if`/`else` without a body load cleanly (v1.1.37.02; v2 rejects `Unexpected "If"`).
    fn the_body_may_be_missing(&self) -> bool {
        false
    }

    /// True if `y :=` assigns `""` instead of continuing onto the next line (v1.1.37.02).
    fn the_assignment_may_have_no_value(&self) -> bool {
        false
    }

    /// True if trailing `:=` inside a v1 `if` tail pulls in the next line (v1.1.37.02).
    fn the_assignment_continues_the_tail(&self) -> bool {
        false
    }

    /// True if implicit concatenation requires whitespace between values (v2.0.19: true; v1.1.37.02: false).
    fn the_space_separates_the_values(&self) -> bool {
        true
    }

    /// True if `""` escapes a literal quote inside strings (v1.1.37.02: true; v2.0.19 uses backtick).
    fn the_quote_escapes_the_quote(&self) -> bool {
        false
    }

    /// The escape of the dialect: the backtick and the character that follows.
    ///
    /// Measured on the binaries of v2.0.19, v2.0.33, v2.1-alpha.40, and h-v2:
    /// `n is a linefeed, `r a carriage return, `t a tab, `s a space, `0 is the
    /// digit '0' (not NUL), and any other character is itself.
    fn the_escape_of_the_dialect(&self, next: char) -> char {
        match next {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'a' => '\u{7}',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'v' => '\u{b}',
            's' => ' ',
            other => other,
        }
    }

    /// True if backtick escapes are permitted inside variable names (v1.1.37.02; v2 rejects).
    fn the_escape_may_be_in_a_name(&self) -> bool {
        false
    }

    /// True if `` `" `` escapes a quote inside strings (false in v1.1.37.02, which uses `""`).
    fn the_escape_protects_the_quote_of_a_text(&self) -> bool {
        true
    }

    /// True if keywords other than `and`/`or`/`not`/`true`/`false`/`if` are valid variable names (v1.1.37.02).
    fn the_words_may_be_the_name_of_a_variable(&self) -> bool {
        false
    }

    /// True if `Loop N` requires a literal count rather than an expression (v1.1.37.02).
    fn the_count_of_the_loop_is_a_number(&self) -> bool {
        false
    }

    /// True if loop `{` only opens a block at end-of-line (v1.1.37.02: `loop { break }` is a file pattern).
    fn the_brace_of_the_body_of_the_loop_is_at_the_end_of_the_line(&self) -> bool {
        false
    }

    /// True for v1 `for` semantics (iterates keys, silent no-op on non-objects, error `"This \"For\" is missing its \"in\"."`, v1.1.37.02).
    fn the_for_is_the_one_of_the_v1(&self) -> bool {
        false
    }

    /// True if variable names reject illegal characters after escape expansion (v1.1.37.02: e.g. `a"b"`, ``a`b``; commands/calls exempt).
    fn the_name_may_not_carry_an_illegal_character(&self) -> bool {
        false
    }

    /// True if `'` is not a string delimiter (v1.1.37.02: `"The leftmost character above is illegal in an expression."`).
    fn the_single_quote_is_not_a_text(&self) -> bool {
        false
    }

    /// True if illegal-char errors quote only the offending symbol (v1.1.37.02: `;c`; v2 prints rest of expr).
    fn the_illegal_character_names_the_symbol(&self) -> bool {
        false
    }

    /// True for v1 wording `"The leftmost character above is illegal in an expression."` (v2: `"Illegal character in expression."`).
    fn the_illegal_character_says_the_leftmost(&self) -> bool {
        false
    }

    /// True for v1 `"Missing close-quote"` quoting the text (v2: `Missing "\""` with line).
    fn the_text_that_is_not_closed_is_named_alone(&self) -> bool {
        false
    }

    /// True if unclosed quotes fail in the lexer (v2: true; v1.1.37.02 allows them in command args, rejects `"Missing close-quote"` in expressions).
    fn the_quote_that_is_not_closed_is_an_error(&self) -> bool {
        true
    }

    /// True if numeric strings equal to zero (e.g. `"00"`, `"0.0"`) are falsy (v1.1.37.02; v2 only treats `"0"` as falsy).
    fn the_text_that_is_a_number_is_false(&self) -> bool {
        false
    }

    /// True if quoted literals are always truthy when non-empty while variables coerce numerically (v1.1.37.02: `!("00")` == 0, `!x` == 1).
    fn the_text_that_was_written_is_a_string(&self) -> bool {
        false
    }

    /// True if `&&`/`||` return `1`/`0` (v1.1.37.02; v2 returns the deciding operand).
    fn the_operators_answer_a_number(&self) -> bool {
        false
    }

    /// Default `__Class` name for plain objects (`""` in v1.1.37.02; `"Object"` in v2).
    fn class_of_an_object(&self) -> &'static str {
        self.policy().runtime.class_of_an_object
    }

    /// Whether the dialect exposes runtime class type `name` (lowercase; v1.1.37.02 has none).
    fn carries_the_class_of_the_runtime(&self, name: &str) -> bool;

    /// True if dialect extends `class` with KeySharp member `member` (`ks`/`ks20`).
    fn carries_the_member_of_the_extension(&self, class: &str, member: &str) -> bool {
        let _ = (class, member);
        false
    }

    /// Extra built-in row provided by KeySharp extensions (`ks`/`ks20`).
    fn the_builtin_of_the_extension(
        &self,
        name: &str,
    ) -> Option<&'static crate::builtins::Builtin> {
        let _ = name;
        None
    }

    /// True if dialect exposes a KeySharp extension class (e.g. `Thread`, not present as a class in v2.0.33).
    fn carries_the_class_of_the_extension(&self, name: &str) -> bool {
        let _ = name;
        false
    }
    /// True if dialect exposes a KeySharp extension built-in variable.
    fn carries_the_variable_of_the_extension(&self, name: &str) -> bool {
        let _ = name;
        false
    }

    /// Additional surface TSV rows contributed by dialect extensions (KeySharp only).
    fn the_extension_rows(&self) -> &'static str {
        self.policy().runtime.extension_rows
    }

    /// True if `OnMessage(Msg, HWND, Fn, MaxThreads)` takes an HWND arg (v2-H only).
    fn the_message_handler_takes_a_window(&self) -> bool {
        self.policy().runtime.the_message_handler_takes_a_window
    }

    /// Whether the dialect answers the default value of the AHK_H for a
    /// property or an item that an object does not have.
    fn carries_the_default_of_an_object(&self) -> bool {
        self.policy().runtime.carries_the_default_of_an_object
    }

    /// Whether the dialect answers the `Map(obj)` of the AHK_H: a map that
    /// one object initializes, and the object can be an object, a map or an
    /// array. The v2 refuses a call of `Map` with one argument.
    fn carries_the_map_from_an_object(&self) -> bool {
        self.policy().runtime.carries_the_map_from_an_object
    }

    /// Whether the dialect reads the `macro ` prefix of a definition: the
    /// macro of the AHK_H, whose body runs in the scope of the caller.
    fn carries_the_macro_keyword(&self) -> bool {
        self.policy().lexer.carries_the_macro_keyword
    }

    /// Whether the dialect reads a number in braces as the pause of a
    /// `Send`: the `Send 123{100}456` of the AHK_H, which sends 123, waits
    /// a hundred milliseconds and sends 456.
    fn carries_the_sleep_of_a_send(&self) -> bool {
        self.policy().runtime.carries_the_sleep_of_a_send
    }

    /// Whether the dialect answers an instance of the `Struct` of the
    /// AHK_H: the field reads and writes and the methods of the page
    /// `Struct.htm`, behind the two H gates.
    fn carries_the_struct_instance(&self) -> bool {
        self.policy().runtime.carries_the_struct_instance
    }

    /// Whether the dialect carries the native-call family of the AHK_H:
    /// `DynaCall`, `MCodeH`, `WinApi` and `#DllImport`, behind the two H
    /// gates.
    fn carries_the_native_calls(&self) -> bool {
        self.policy().runtime.carries_the_native_calls
    }

    /// True if `DynaCall` method name selects return type (`f.Int(6, 7, 2)` in v1-H `script2.cpp:13928-13939`; v2-H passes `"Int"` as arg #1).
    fn the_name_of_a_method_is_the_type_of_the_answer(&self) -> bool {
        self.policy().runtime.the_name_of_a_method_is_the_type_of_the_answer
    }

    /// The most parameters a built-in takes in this dialect.
    ///
    /// The table of the built-ins is the one of the v2; a dialect that
    /// gives a name a longer form says so here.
    fn the_maximum_of_a_builtin(&self, _name: &str, max: u8) -> u8 {
        max
    }

    /// Override built-in minimum arity when the handler owns its own validation (e.g. v2-H `MCodeH`).
    fn the_minimum_of_a_builtin(&self, _name: &str, min: u8) -> u8 {
        min
    }

    /// The two directives of the AHK_H that name the class of the windows.
    fn carries_the_directive_of_the_window_class(&self, _name: &str) -> bool {
        false
    }

    /// True if legacy `<>` (`!=`) operator is accepted (v1.1.37.02; rejected in v2).
    fn the_lexer_knows_the_legacy_operators(&self) -> bool {
        false
    }

    /// The value of the built-in variable of this name, when the name is one.
    ///
    /// `None` means the name is not a built-in variable of the dialect: the
    /// runtime keeps it in the table of the script.
    fn lookup_variable(&self, name: &str, rt: &mut Runtime) -> Option<Result<Value, RuntimeError>>;

    /// Write built-in variable; `None` if unknown or stored directly in script variables.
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
    fn legacy_commands(&self) -> bool {
        self.policy().parser.legacy_commands
    }

    /// True if `Loop Reg` silently skips unreadable keys/items (v1.1.37.02 `script.cpp` `PerformLoopReg`; v2 throws).
    fn a_key_of_the_registry_that_cannot_be_opened_is_not_a_failure(&self) -> bool {
        false
    }

    /// Lookup `#Warn` type (v1.1.37.02/v2.0.19; unknown fails `"Parameter #1 invalid."`).
    fn the_type_of_the_warning(&self, name: &str) -> Option<crate::warnings::WarningType>;

    /// Lookup `#Warn` mode (`MsgBox`/`StdOut`/`Off`; `OutputDebug` is v1.1.37.02-only).
    fn the_mode_of_the_warning(&self, name: &str) -> Option<crate::warnings::WarningMode>;

    /// Warning types belonging to `"All"` in this dialect (v1.1.37.02 / v2.0.19).
    fn the_types_of_the_warning(&self) -> &'static [crate::warnings::WarningType];

    /// Default `#Warn` modes (v2.0.19: `MsgBox` except `LocalSameAsGlobal` off; v1.1.37.02: all off).
    fn the_default_warnings(&self) -> crate::warnings::TheModes;

    /// 1-based required command parameter indices (v1.1.37.02: `FileSetTime` allows omitted file).
    fn the_parameters_that_may_not_be_left_out(&self, name: &str) -> &'static [u8] {
        crate::builtins::required_parameters(name)
    }

    /// True if parenthesized comma-lists return their first item (v1.1.37.02 `script_expression.cpp`: `(1, 2) == 1`; v2 returns last).
    fn the_list_takes_the_first_item(&self) -> bool {
        false
    }

    /// True if `VAR =` after a comma converts to assignment `VAR :=` (v1.1.37.02 `script.cpp`: excludes first item, props, indices, built-ins, call args).
    fn the_items_after_the_first_may_assign(&self) -> bool {
        false
    }

    /// True if continuation sections concatenate without inserting a space and escape commas unless `,` option is set (v1.1.37.02 `script.cpp`).
    fn the_section_is_appended_without_a_space(&self) -> bool {
        false
    }

    /// True if command continuation lines trim both ends and join with a space unless starting with `,` (v1.1.37.02 `script.cpp`).
    fn a_continuation_line_is_joined_with_a_space(&self) -> bool {
        false
    }

    /// True for v1 continuation-line starters (`script.cpp` `CONTINUATION_LINE_SYMBOLS`:
    /// `< > = / | ^ , : . + - * & ! ? ~`, `and`/`or`; excludes `::`, `++`, `--`; `.`/`?` need trailing space).
    fn the_starters_of_a_continuation_line_are_the_ones_of_the_v1(&self) -> bool {
        false
    }

    /// True for v1 `MsgBox` parameter parsing (v1.1.37.02 `script.cpp`: literal commas in 1-arg / non-numeric arg #1; fold extra args into arg #3).
    fn the_msgbox_takes_the_modes_of_its_parameters(&self) -> bool {
        false
    }

    /// True for v2 `F1::` hotkey syntax (v2.0.19).
    fn the_hotkeys_are_of_the_v2(&self) -> bool {
        self.policy().parser.the_hotkeys_are_of_the_v2
    }

    /// True if `static`/`local`/`global` declarations accept `=` instead of `:=` (v1.1.37.02; v2 requires `:=`).
    fn the_declaration_may_carry_the_equal_sign(&self) -> bool {
        false
    }

    /// True if any single non-NUL char is a valid hotkey name at load (v2.0.33 `TextToKey`; v1.1.37.02 rejects `{::`).
    fn a_single_character_is_the_name_of_a_key(&self) -> bool {
        self.policy().runtime.a_single_character_is_the_name_of_a_key
    }

    /// Whether `#name` (case-insensitive, without `#`) is recognized by this dialect.
    fn carries_directive(&self, name: &str) -> bool;

    /// Whether `@name` is recognized as a built-in macro by this dialect (AutoIt `au3` only;
    /// audited across all 8 dialects: `V1`, `H1`, `V2_0`, `V2_1`, `H2`, `Ks`, `Ks20` have no `@` macros).
    fn carries_macro(&self, _name: &str) -> bool {
        false
    }

    /// Whether `name` is recognized as an `Opt` / `AutoItSetOption` key by this dialect
    /// (AutoIt `au3` only; audited across all 8 dialects).
    fn carries_option(&self, _name: &str) -> bool {
        false
    }

    /// Error text for missing `#Include <lib>` (v2.0.33: `"Script library not found."`; v1.1.37.02: `"Function library not found."`).
    fn the_words_of_the_missing_library(&self) -> &'static str {
        "Script library not found."
    }

    /// True if `#Include "*i file"` parses `*i` inside quotes (v2.0.33: true; v1.1.37.02 treats quotes literally).
    fn the_option_of_an_include_is_in_the_name_of_the_file(&self) -> bool {
        true
    }

    /// A value that is not there is a blank result and not a failure.
    /// Measured on the binary of v1.1.37.02: a variable that
    /// was never assigned is blank, and so is an index out of range.
    fn unset_is_blank(&self) -> bool {
        self.policy().runtime.unset_is_blank
    }

    /// True if non-numeric strings coerce to `0` in numeric `DllCall` args (v1.1.37.02; v2 throws `"Expected a Number but got a String."`).
    fn a_text_that_is_not_a_number_is_a_zero(&self) -> bool {
        false
    }

    /// True if bare variable names act as `DllCall` output pointers (v1.1.37.02: `"UPtr*", pToken`; v2 requires `&pToken`).
    fn the_native_call_takes_the_name_of_the_variable(&self) -> bool {
        false
    }

    /// True if `SetFormat` numeric formatting applies (v1.1.37.02).
    fn formats_the_numbers(&self) -> bool {
        false
    }

    /// True if a number may abut an identifier (`"2px"`, v1.1.37.02; rejected in v2).
    fn the_number_may_be_followed_by_a_name(&self) -> bool {
        false
    }

    /// True if numbers may serve as variable names (v1.1.37.02: `0 := 9`, `0 = 9`; rejected in v2).
    fn the_numbers_may_be_names(&self) -> bool {
        false
    }

    /// True if `++`/`--` bind to a preceding number as variable name (v1.1.37.02: `0++`; v2 parses `5--3` as `5 - -3`).
    fn the_increment_after_a_number_is_an_operator(&self) -> bool {
        false
    }

    /// True if `++5` yields `""` at runtime (v1.1.37.02; v2 rejects at load).
    fn the_increment_of_a_literal_is_blank(&self) -> bool {
        false
    }

    /// True if scientific notation requires `.` (v1.1.37.02: `1.0e4` float, `1e2` name; v2 parses `1e2`).
    fn the_exponent_needs_a_point(&self) -> bool {
        false
    }

    /// True if numeric literals retain their written text representation (v1.1.37.02: `StrLen(0x10) == 4`).
    fn the_number_keeps_the_text_that_was_written(&self) -> bool {
        false
    }

    /// True if nested classes are accessible on instances (`o.D`, v1.1.37.02; v2 exposes only on class).
    fn the_nested_class_is_a_member_of_the_instance(&self) -> bool {
        false
    }

    /// True if class statics are accessible on instances (`this.MaxOptions`, v1.1.37.02; v2 exposes only on class).
    fn the_static_of_a_class_is_a_member_of_the_instance(&self) -> bool {
        false
    }

    /// True if `obj.Base` points to the class object rather than its prototype (v1.1.37.02).
    fn the_base_of_an_object_is_the_class_of_it(&self) -> bool {
        false
    }

    /// True if calling a class directly returns `""` (v1.1.37.02: requires `new`; v2 constructs an instance).
    fn the_call_of_a_class_makes_nothing(&self) -> bool {
        false
    }

    /// True if non-numeric math operands yield `""` (v1.1.37.02; v2 throws).
    fn a_value_that_is_not_a_number_is_blank(&self) -> bool {
        false
    }

    /// True if bare function names evaluate to `Func` values (v2; v1.1.37.02 returns `""`).
    fn the_name_of_a_function_is_a_value(&self) -> bool {
        true
    }

    /// Built-in `MaxParams` (`10000` for variadic built-ins like `Format` in v1.1.37.02; table value in v2).
    fn the_maximum_of_the_parameters(&self, max: u8) -> u32 {
        max as u32
    }

    /// True if missing properties return `""` instead of throwing (v1.1.37.02).
    fn a_member_that_is_not_there_is_answered(&self) -> bool {
        false
    }

    /// True if object literal keys accept arbitrary text/numbers/expressions (v1.1.37.02; v2 rejects `"Invalid property name in object literal."`).
    fn the_name_of_a_property_may_be_any_text(&self) -> bool {
        false
    }

    /// True if `{ %x%: 1 }` fails with `"Quote marks are required around this key."` (v1.1.37.02; v2 evaluates `%x%`).
    fn the_name_of_a_property_that_the_script_builds_is_refused(&self) -> bool {
        false
    }

    /// True if unclosed `{` error includes the statement text (v2: true; v1.1.37.02: `"Missing \"}\""` alone).
    fn the_literal_that_is_not_closed_names_the_statement(&self) -> bool {
        true
    }

    /// True if compound assignment to a non-numeric property/element is a silent no-op (v1.1.37.02; plain variables coerce to `0`).
    fn the_compound_write_of_a_thing_that_is_not_a_number_is_dropped(&self) -> bool {
        false
    }

    /// True if plain objects expose v2 base methods (`HasOwnProp`, `HasProp`, etc.; v1.1.37.02 returns `""`).
    fn the_object_has_the_methods_of_the_base_object(&self) -> bool {
        true
    }

    /// True for v1 array methods (`Insert`/`Remove` vs v2 `InsertAt`/`RemoveAt`, v1.1.37.02).
    fn the_array_has_the_methods_of_the_v1(&self) -> bool {
        false
    }

    /// True if reading a method name on a class value yields the method object (v1.1.37.02: `RegisterCallback(this.MyMethod)`; v2 throws).
    fn the_class_value_hands_over_its_methods(&self) -> bool {
        false
    }

    /// True if arrays expose `.Length`/`.Capacity` properties (v2; v1.1.37.02 uses `.Length()`/`.Count()`).
    fn the_array_has_the_length_and_the_capacity(&self) -> bool {
        true
    }

    /// True if `obj[k]` accesses property `k` (case-insensitive, v1.1.37.02; v2 invokes `__Item`).
    fn the_item_of_an_object_is_its_property(&self) -> bool {
        false
    }

    /// True if out-of-range array indexing returns `""` (v1.1.37.02; v2 throws `"Invalid index."`).
    fn the_item_of_an_array_that_is_not_there_is_the_empty_text(&self) -> bool {
        false
    }

    /// True if out-of-range index assignment grows the array with holes (v1.1.37.02; v2 throws `"Invalid index."`).
    fn the_array_grows_with_the_write_of_an_item(&self) -> bool {
        false
    }

    /// True if unset array slots read as `""` (v1.1.37.02: `[1, , 3][2] == ""`; v2 throws `"Item has no value."`).
    fn the_place_without_a_value_of_an_array_is_the_empty_text(&self) -> bool {
        false
    }

    /// True if non-numeric array keys access object properties (v1.1.37.02; v2 throws `"Invalid index."`).
    fn the_item_of_an_array_with_a_key_that_is_not_a_number_is_its_property(&self) -> bool {
        false
    }

    /// True if reading an unset dynamic `%name%` creates it and returns `""` (v1.1.37.02; v2 throws `"Variable not found."`).
    fn the_name_that_the_script_builds_and_that_is_not_there_is_answered(&self) -> bool {
        false
    }

    /// Whether dynamic variable `name` is legal (v1.1.37.02 rejects whitespace/special chars with `"The following variable name contains an illegal character:"`).
    fn the_name_that_the_script_builds_is_legal(&self, name: &str) -> bool {
        let _ = name;
        true
    }

    /// True if dynamic `%a% := v` inside a function is rejected (v1.1.37.02: blank dynamic name dialog; v2: requires `global`).
    fn the_dynamic_write_inside_a_function_is_refused(&self) -> bool {
        false
    }

    /// The message of the refusal of the write of a name that the script
    /// builds inside a function.
    fn the_message_of_the_dynamic_write_inside_a_function(&self) -> &'static str {
        "This dynamic assignment requires a \"global\" declaration."
    }

    /// True if a blank dynamic variable name throws `"This dynamic variable is blank..."` (v1.1.37.02 `source/script.cpp:9090`; v2 treats as missing var).
    fn the_blank_dynamic_name_is_refused(&self) -> bool {
        false
    }

    /// The message of the refusal of the name that the script builds and
    /// that is blank.
    fn the_message_of_the_blank_dynamic_name(&self) -> &'static str {
        ""
    }

    /// True if objects stringify to `""` (v1.1.37.02; v2 yields class name).
    fn an_object_has_no_text(&self) -> bool {
        false
    }

    /// True if `new Class` constructs instances without reserving `new` (v1.1.37.02: `new := 5`).
    fn the_new_makes_an_instance(&self) -> bool {
        false
    }

    /// True if `Class.Method()` calls instance methods with `this = Class` (v1.1.37.02; v2 throws).
    fn a_method_of_the_class_object_is_a_method_of_the_class(&self) -> bool {
        false
    }

    /// True if method/`__Init`/`__New` calls enforce arity (v2; v1.1.37.02 fills missing args with `""`).
    fn the_call_of_a_method_checks_the_arity(&self) -> bool {
        true
    }

    /// True if primitives carry prototype classes (v2; v1.1.37.02 `__Class` is empty for non-objects).
    fn every_value_carries_its_class(&self) -> bool {
        true
    }

    /// True if built-ins enforce argument types (v2; v1.1.37.02 coerces numeric strings).
    fn the_built_in_checks_the_kind_of_its_arguments(&self) -> bool {
        true
    }

    /// True if built-in parameter `index` parses leading numbers/hex from strings (v1.1.37.02: `"65abc"` -> `65`).
    fn the_parameter_wants_a_number(&self, _name: &str, _index: usize) -> bool {
        false
    }

    /// True if non-expression param keeps raw text (v1.1.37.02 `EnvAdd`/`EnvSub`: `"5abc"` yields blank).
    fn the_parameter_keeps_its_text(&self, _name: &str, _index: usize) -> bool {
        false
    }

    /// True if overflowing integer literals saturate to `i64::MAX` (`9223372036854775807`, v1.1.37.02).
    fn a_whole_number_that_does_not_fit_is_the_largest_one(&self) -> bool {
        false
    }

    /// True if all class members share one namespace (v1.1.37.02; v2 separates static/instance/method).
    fn the_names_of_the_body_of_a_class_are_one_set(&self) -> bool {
        false
    }

    /// True if `static` methods are rejected (`"Invalid class variable declaration."`, v1.1.37.02).
    fn the_static_method_is_refused(&self) -> bool {
        false
    }

    /// True if property `get`/`set` accept fat-arrow expressions (v2.0.19).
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

    /// True if invalid member errors quote the full flattened definition (v2.0.19: `"p { get { return 1 } }"`; v1.1.37.02: first line only).
    fn the_member_that_is_refused_is_named_whole(&self) -> bool {
        true
    }

    /// True if duplicate-member errors name the bare member (v1.1.37.02: `x`; v2: `C.Prototype.Foo`).
    fn the_duplicate_names_the_member_that_was_written(&self) -> bool {
        false
    }

    /// True for v1 `"Duplicate class definition."` wording (v1.1.37.02; v2: conflicts with existing Class).
    fn the_class_that_is_declared_twice_has_its_own_words(&self) -> bool {
        false
    }

    /// True if class/function names may be assigned as variables (v1.1.37.02: `C := 5`, `Abs := 5`; v2 rejects output var).
    fn the_name_of_a_class_or_of_a_function_may_be_assigned(&self) -> bool {
        false
    }

    /// True if a class and function may share a name (v1.1.37.02; v2 rejects conflict).
    fn a_class_and_a_function_may_have_the_same_name(&self) -> bool {
        false
    }

    /// True for v1 duplicate-function wording (`"Duplicate function definition.\n     Specifically: C()"`, v1.1.37.02; v2: conflicts with existing Func).
    fn the_function_that_is_declared_twice_has_its_own_words(&self) -> bool {
        false
    }

    /// True if classes live in mutable script variables (`new` reads the variable, v1.1.37.02).
    fn the_class_is_a_variable(&self) -> bool {
        false
    }

    /// True if built-in call lookup ignores a variable with the same name (v1.1.37.02: `Abs := 5; Abs(3) == 3`).
    fn the_call_of_a_built_in_wins_over_the_variable(&self) -> bool {
        false
    }

    /// True if keywords may name classes (v1.1.37.02: `class if`; v2 rejects reserved word).
    fn the_name_of_a_class_may_be_a_word_of_the_language(&self) -> bool {
        false
    }

    /// True if `Missing "{"` names only the text after `class` (v1.1.37.02; v2 names the full line).
    fn the_missing_brace_of_a_class_names_the_class(&self) -> bool {
        false
    }

    /// True if unclosed class `Missing "}"` names the class (v1.1.37.02).
    fn the_class_that_is_not_closed_names_the_class(&self) -> bool {
        false
    }

    /// True if bare `class` is a recognized expression/class reference (v2; v1.1.37.02 rejects unrecognized action).
    fn the_word_class_alone_holds_an_action(&self) -> bool {
        true
    }

    /// True if `extends` may reference runtime class types (v2; v1.1.37.02 throws `"Unknown class."`).
    fn the_base_may_be_a_class_of_the_runtime(&self) -> bool {
        true
    }

    /// True if cyclic `extends` is permitted (v1.1.37.02: true; v2.0.27+/v2.0.33 rejects `"Invalid base class."`).
    fn the_class_may_extend_itself(&self) -> bool {
        false
    }

    /// Error wording for orphaned `Else`/`Catch`/`Finally` (v2.0.33: `Unexpected "<kind>"`).
    fn the_refusal_of_a_body_without_a_head(&self, kind: &str) -> String {
        format!("Unexpected \"{kind}\"")
    }

    /// True if functions are assume-local by default without outer reads (v1.1.37.02; v2 reads globals).
    fn the_scope_of_a_function_is_its_own(&self) -> bool {
        false
    }

    /// Format class member name (v2.0.19: `A.Prototype.m`, `A.m`, `A.Prototype.p.get`).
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

    /// True if `base.Method()` dispatches via the defining class's base (v1.1.37.02; v2 uses `super`).
    fn the_base_is_the_base_of_the_class(&self) -> bool {
        false
    }

    /// True if function/class statics initialize at load time (v1.1.37.02; v2 initializes lazily on first call).
    fn the_statics_are_initialised_at_load(&self) -> bool {
        false
    }

    /// True if parameter defaults accept `=` as well as `:=` (v1.1.37.02).
    fn the_default_of_a_parameter_may_be_written_with_the_equal_sign(&self) -> bool {
        false
    }

    /// True if `ByRef x` parameter syntax is allowed (v1.1.37.02; v2 uses `&x`).
    fn the_byref_is_a_word_of_the_parameters(&self) -> bool {
        false
    }

    /// Load-time error for `global <builtin>` (v1.1.37.02: `"Built-in variables must not be declared."`; `None` if allowed as in v2).
    fn the_refusal_of_a_global_of_a_built_in_variable(&self, _name: &str) -> Option<String> {
        None
    }

    /// Load-time error for writing a read-only built-in (v1.1.37.02: `"Not allowed as an output variable."`, `.=` accepted; `None` if allowed).
    fn the_refusal_of_the_write_of_a_built_in_variable(
        &self,
        _name: &str,
        _op: AssignOp,
    ) -> Option<String> {
        None
    }

    /// Load-time error for standalone `++`/`--` on a built-in (v1.1.37.02 reuses write error; allowed inside expressions).
    fn the_refusal_of_the_increment_of_a_built_in_variable(&self, _name: &str) -> Option<String> {
        None
    }

    /// Load-time `"Parameter #N invalid."` check for v1 commands (v1.1.37.02; v2 validates at runtime).
    fn the_refusal_of_an_invalid_parameter(
        &self,
        _name: &str,
        _parameters: &[String],
    ) -> Option<String> {
        None
    }

    /// True if `#`, `$`, `@` are allowed in variable names (v1.1.37.02; rejected in v2).
    fn accepts_a_hash_a_dollar_and_an_at_in_a_name(&self) -> bool {
        false
    }

    /// True if command parameter `place` must be non-blank (v1.1.37.02: `"\"X\" requires that parameter #N be non-blank."`).
    fn the_parameter_may_not_be_blank(&self, _name: &str, _place: usize) -> bool {
        false
    }

    /// True if 0-based output variable param `place` may be blank (v1.1.37.02: `WinGetPos, , , w, h`).
    fn the_output_variable_may_be_blank(&self, _name: &str, _place: usize) -> bool {
        false
    }

    /// 0-based label parameter for a v1 command (v1.1.37.02: `GroupAdd` #3, `Hotkey` #1, `SetTimer` #0; `None` in v2).
    fn the_label_of_the_command(&self, _name: &str) -> Option<TheLabelOfACommand> {
        None
    }

    /// True if missing `Goto` labels fail during label checking with `"Label not found in current scope."` (v2.0.19; v1 checks at end of load).
    fn the_goto_is_refused_with_the_labels(&self) -> bool {
        true
    }

    /// Error text for jumping into a non-enclosing block (v2.0.19: `Goto`; v1: `Goto/Gosub`).
    fn the_refusal_of_a_jump_into_a_block(&self) -> &'static str {
        "A Goto must not jump into a block that doesn't enclose it."
    }

    /// Load-time variable-name validation for v1 command output params (v1.1.37.02; `None` uses parser default).
    fn the_refusal_of_the_name_of_a_variable(&self, _place: usize, _text: &str) -> Option<String> {
        None
    }

    /// Keyword label printed in `"\"<name>\" requires at least 1 parameter."` (v1.1.37.02 prints `""` for `if`).
    fn the_name_of_the_word_that_wants_a_parameter(&self, word: &str) -> String {
        the_name_of_the_word(word)
    }

    /// True if `{` after a value parses as an object literal (v2; v1.1.37.02 rejects `Unexpected "{"`).
    fn the_brace_after_a_value_opens_a_literal(&self) -> bool {
        true
    }

    /// True if call `)` is always required (v2; v1.1.37.02 reports `"Call to nonexistent function."` first for unknown `abc(c`).
    fn the_closing_parenthesis_of_a_call_is_needed(&self) -> bool {
        true
    }

    /// True if trailing tokens after an unknown function call are skipped as text (v1.1.37.02: `MyFunc() { return 2 }`; known `f(1) {` fails).
    fn the_tail_of_a_call_to_a_name_that_is_not_a_function_is_text(&self) -> bool {
        false
    }

    /// True if non-expression items in a statement comma-tail are silently ignored as text (v1.1.37.02; v2 rejects `"Syntax error."`).
    fn the_tail_of_a_list_is_text(&self) -> bool {
        false
    }

    /// Override message for same-line block body (`v1.1.37.02`: `Unexpected "{"`; v2: `Unexpected "If"`).
    fn the_message_of_the_brace_that_opens_the_body(&self) -> Option<&'static str> {
        None
    }

    /// True if missing operands (e.g. `1 +`, `not`) parse and evaluate to `""` (v1.1.37.02; v2 rejects `"Missing operand."`).
    fn the_operand_that_is_not_there_is_not_refused(&self) -> bool {
        false
    }

    /// True if a missing operand poisons enclosing calls/member access/literals to `""` (v1.1.37.02: `IsObject([1 +]) == 0`).
    fn the_operand_that_is_not_there_poisons_the_value_that_holds_it(&self) -> bool {
        false
    }

    /// True if a trailing operator/bracket/comma continues onto the next line (v2; v1.1.37.02 only merges lines *starting* with an operator).
    fn a_line_that_ends_with_an_operator_continues(&self) -> bool {
        true
    }

    /// True if a statement starting with `word` (`not`, `and`, `or`, `true`, `false`) is rejected as unrecognized action (v1.1.37.02; v2 reports call `"not()"`).
    fn the_line_that_begins_with_the_word_holds_no_action(&self, word: &str) -> bool {
        let _ = word;
        false
    }

    /// True if a standalone `%name%` line is a valid statement/target (v2.0.19: `%name% := 1`).
    fn the_dynamic_name_is_a_statement_of_its_own(&self) -> bool {
        true
    }

    /// True for two-phase load (line classification before expression parsing, v2.0.33 `scripts/measure-the-phases.py`; v1.1.37.02 reports first line error).
    fn the_load_is_a_phase_of_its_own(&self) -> bool {
        true
    }

    /// True if stray `}` defers `"Unexpected \"}\""` behind all other load errors (v1.1.37.02; v2 reports immediately).
    fn the_stray_brace_waits_for_the_rest_of_the_load(&self) -> bool {
        false
    }

    /// Error message for rejected declarations (v1.1.37.02: unrecognized action; v2: `"Unexpected declaration."`).
    fn the_message_of_the_refused_declaration(&self, text: &str) -> String {
        format!("Unexpected declaration.\n     Specifically: {text}")
    }

    /// Separator replacing continuation newlines in declaration error text (v2.0.33: `" "`).
    fn the_newline_of_a_declaration_becomes(&self) -> &'static str {
        " "
    }

    /// True if bare `local` is allowed inside functions (v1.1.37.02; rejected everywhere in v2).
    fn the_bare_local_is_a_declaration_of_no_name(&self) -> bool {
        false
    }

    /// True if bare `global` is allowed at script top level (v2: true; v1.1.37.02 rejects as unrecognized action).
    fn the_bare_global_is_the_mode_of_the_script(&self) -> bool {
        true
    }

    /// True if bare `local`/`static` must be the first statement in a function (v1.1.37.02; v2 allows bare `static` anywhere, rejects bare `local`).
    fn the_declaration_with_no_name_is_the_first_statement(&self) -> bool {
        false
    }

    /// True if writing a property on a non-object is silently ignored (v1.1.37.02; v2 throws `"This value of type \"String\" has no property named \"b\"."`).
    fn the_write_of_a_property_of_a_value_that_is_not_an_object_is_dropped(&self) -> bool {
        false
    }

    /// True if `if`/`while` condition errors evaluate to false silently (v1.1.37.02: `if 1/0`, `if x.y`; v2 throws).
    fn the_failure_of_a_condition_is_not_reported(&self) -> bool {
        false
    }

    /// True if a failing `if`/`while` condition reports the load-phase error (`"Unexpected \"If\""`, v2.0.33) instead of the expression error.
    fn the_failure_of_a_condition_is_the_refusal_of_the_load(&self) -> bool {
        true
    }

    /// Object-literal missing-key wording (v1.1.37.02: `"Missing \"key:\"..."`; v2: `"Missing \"propertyname:\"..."`).
    fn the_refusal_of_the_object_literal(&self) -> &'static str {
        "Missing \"propertyname:\" in object literal."
    }

    /// True if trailing comma in `{b: 1,}` errors `"Blank parameter"` (v1.1.37.02; allowed in v2).
    fn the_blank_at_the_end_of_a_list_is_refused(&self) -> bool {
        false
    }

    /// True if a trailing comma in a call counts as an argument (v1.1.37.02: `f(1,)` too many args, `f(,)` blank parameter; v2 ignores it).
    fn the_comma_at_the_end_of_a_list_is_a_parameter(&self) -> bool {
        false
    }

    /// True if `return` validates its argument before rejecting top-level return (v1.1.37.02; v2 rejects `return` first).
    fn the_parameter_of_the_return_is_read_first(&self) -> bool {
        false
    }

    /// True if a bodyless `loop`/`while` at EOF ends the script (v1.1.37.02; `loop 3` still runs 3 times; v2 rejects missing body).
    fn a_loop_without_a_body_ends_the_script(&self) -> bool {
        false
    }

    /// True if `f(a) {` at EOF parses as a call rather than a definition (v1.1.37.02: `"Call to nonexistent function."`).
    fn the_definition_needs_a_body(&self) -> bool {
        false
    }

    /// Override function-definition detection from trailing `rest` text after `)` (v1.1.37.02: only empty or `{`; `None` defers to next token in v2).
    fn a_line_is_a_definition(&self, _rest: &str) -> Option<bool> {
        None
    }

    /// Error text for unmatched `until` (v1.1.37.02: `"UNTIL with no matching LOOP"`; `None` uses v2 `'Unexpected "Until"'`).
    fn the_refusal_of_the_until_that_has_no_loop(&self) -> Option<String> {
        None
    }

    /// Load-time error for unclosed `%` in a v1 command parameter (v1.1.37.02).
    fn the_refusal_of_the_percent_sign_of_a_parameter(
        &self,
        _place: usize,
        _text: &str,
    ) -> Option<String> {
        None
    }

    /// Load-time error for unclosed `%` in `x = % <expr>` (v1.1.37.02).
    fn the_refusal_of_the_percent_sign_of_an_expression_of_a_legacy_assignment(
        &self,
        _text: &str,
        _operand: &str,
    ) -> Option<String> {
        None
    }

    /// True if symbol names in comma-separated statement tails are validated for quotes (v1.1.37.02: `x := 1, a"b"`).
    fn the_names_of_a_tail_are_checked(&self) -> bool {
        false
    }

    /// Load-time error for unclosed `%` or empty `%%` in an expression (v1.1.37.02; `None` uses v2 parser error).
    fn the_refusal_of_the_percent_sign_of_an_expression(
        &self,
        _run: &str,
        _empty: bool,
    ) -> Option<String> {
        None
    }

    /// Load-time error for `.` inside a dynamic name (`x := a.b%c`, v1.1.37.02: `"Ambiguous or invalid use of \".\""`).
    fn the_refusal_of_the_point_of_an_operand(&self, _text: &str) -> Option<String> {
        None
    }

    /// Load-time error for quoted member name (`x := a."b"`, v1.1.37.02: `"This character is not allowed here."`; `None` uses v2 error).
    fn the_refusal_of_the_text_of_a_member(&self, _text: &str) -> Option<String> {
        None
    }

    /// Load-time arity error format for commands (v1.1.37.02: `"\"X\" requires at least N parameter(s)."` or `"Parameter #N required"`).
    fn the_refusal_of_the_arity_of_a_command(
        &self,
        _name: &str,
        _count: usize,
        _minimum: u8,
    ) -> Option<TheRefusalOfTheArity> {
        None
    }

    /// Initialize dialect-specific default settings (e.g. `CoordMode`: v1 `Window`, v2 `Client`).
    fn the_defaults_of_the_settings(&self) {
        crate::settings::the_defaults_of_the_v2();
    }

    /// True for v2.1/KeySharp short-circuiting `?.`, `?[`, `?(` (reads yield unset, writes are no-ops; v2.0.33 lacks them).
    fn the_chain_may_be_skipped(&self) -> bool {
        self.policy().parser.the_chain_may_be_skipped
    }

    /// Whether `Type()` with no parameter is carried.
    ///
    /// Measured on the source of v2.1-alpha.39 (`source/script2.cpp`):
    /// `Type()` answers "unset", and the arity of the v2 is unchanged.
    fn a_type_may_be_called_without_a_parameter(&self) -> bool {
        self.policy().runtime.a_type_may_be_called_without_a_parameter
    }

    /// True if functions returning values yield `unset` on fall-through (v2.1-alpha.39 `script.cpp`; v2.0.33 returns `""`).
    fn the_v2_1_mode_is_carried(&self) -> bool {
        self.policy().runtime.the_v2_1_mode_is_carried
    }

    /// True if `#Import Export` re-exports imported bindings (v2.1-alpha.39 `script_module.cpp` `ResolveImports`).
    fn a_module_may_reexport_names(&self) -> bool {
        self.policy().runtime.a_module_may_reexport_names
    }

    /// True if `x is unset` is valid without reading `x` (v2.1; v2.0.19 rejects `"Syntax error."`).
    fn the_absent_value_may_be_the_class_of_the_is(&self) -> bool {
        self.policy().runtime.the_absent_value_may_be_the_class_of_the_is
    }

    /// True if `struct` defines a struct extending `Struct` (v2.1-alpha.22/39; identifier in v2.0.33).
    fn the_struct_keyword_is_known(&self) -> bool {
        self.policy().parser.the_struct_keyword_is_known
    }

    /// True if whitespace breaks `x ++` into a call instead of postfix increment (v2.0.19: true; v1.1.37.02: false).
    fn the_space_separates_the_increment(&self) -> bool {
        true
    }

    /// True if incrementing a built-in variable is a no-op (v1.1.37.02).
    fn the_increment_of_a_built_in_variable_changes_nothing(&self, _name: &str) -> bool {
        false
    }

    /// True if writing a built-in variable is a no-op (v1.1.37.02 allows `.=`; v2 rejects).
    fn the_write_of_a_built_in_variable_goes_nowhere(&self, _name: &str, _op: AssignOp) -> bool {
        false
    }

    /// Whether the dialect is one of the AHK_H gates (`h1` or `h2`).
    fn is_the_h(&self) -> bool {
        self.policy().runtime.is_the_h
    }
}

/// Base v2-family dialect (`--dialect=v2`, `v2.1`, `ks`, `ks20`, `h2`).
pub struct V2 {
    /// Whether the mechanisms of v2.1 are carried.
    pub extended: bool,
    /// Enables KeySharp extensions (`--dialect=ks` / `ks20`).
    pub keysharp: bool,
    /// Enables AHK_H v2 additions from `crate::h` (`--dialect=h2`).
    pub h: bool,
}

/// The v2.0.33 of the tree, which is the dialect of every script that does not
/// ask for another one.
pub static THE_V2: V2 = V2 {
    extended: false,
    keysharp: false,
    h: false,
};

/// AutoHotkey v2.1 dialect (`--dialect=v2.1`; adds `Until` on `while`, optional chaining, structs, modules).
pub static THE_V2_1: V2 = V2 {
    extended: true,
    keysharp: false,
    h: false,
};

/// KeySharp dialect (`--dialect=ks`: v2.1-alpha.37 mechanisms + `extensions.rs`).
pub static THE_KS: V2 = V2 {
    extended: true,
    keysharp: true,
    h: false,
};

/// KeySharp extensions on top of strict v2.0.33 grammar (`--dialect=ks20`).
pub static THE_KS_20: V2 = V2 {
    extended: false,
    keysharp: true,
    h: false,
};

/// AHK_H v2 additions on top of v2.0.33 (`--dialect=h2`; see `docs/dialects/ahk-h-dialect.md`, D5).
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

/// AutoIt v3.3.18.0 dialect (`--dialect=au3`, alias `autoit`).
pub struct Au3;

/// The AutoIt v3.3.18.0 dialect instance.
pub static THE_AU3: Au3 = Au3;

/// The AutoIt v3.3.18.0 dialect, behind `--dialect=au3` (alias `autoit`).
pub fn au3() -> &'static dyn Dialect {
    &THE_AU3
}

impl Dialect for Au3 {
    fn id(&self) -> DialectId {
        DialectId::Au3
    }

    fn policy(&self) -> &'static crate::dialect_policy::DialectPolicy {
        &crate::dialect_policy::AU3_POLICY
    }

    fn name(&self) -> &'static str {
        "au3"
    }

    fn the_current_interpreter(&self) -> String {
        let (major, minor, patch, build) = self.version();
        let bits = core::mem::size_of::<usize>() * 8;
        format!("AutoIt v{major}.{minor}.{patch}.{build} {bits}-bit")
    }

    fn builtins(&self) -> &'static [Builtin] {
        crate::au3::BUILTINS
    }

    fn tables(&self) -> (&'static str, &'static str) {
        (crate::surface::SURFACE_AU3, crate::surface::PENDING_AU3)
    }

    fn carries_variable(&self, name: &str) -> bool {
        crate::au3::carries_variable(name)
    }

    fn refusal_of_variable(&self, _name: &str) -> Option<&'static str> {
        None
    }

    fn carries_the_class_of_the_runtime(&self, _name: &str) -> bool {
        false
    }

    fn lookup_variable(&self, name: &str, rt: &mut Runtime) -> Option<Result<Value, RuntimeError>> {
        crate::au3::lookup_variable(name, rt)
    }

    fn write_variable(
        &self,
        name: &str,
        op: AssignOp,
        value: &Value,
        line: u32,
        rt: &mut Runtime,
    ) -> Option<Result<Value, RuntimeError>> {
        crate::au3::write_variable(name, op, value, line, rt)
    }

    fn the_type_of_the_warning(&self, _name: &str) -> Option<crate::warnings::WarningType> {
        None
    }

    fn the_mode_of_the_warning(&self, _name: &str) -> Option<crate::warnings::WarningMode> {
        None
    }

    fn the_types_of_the_warning(&self) -> &'static [crate::warnings::WarningType] {
        &[]
    }

    fn the_default_warnings(&self) -> crate::warnings::TheModes {
        crate::warnings::TheModes::the_defaults_of_the_v1()
    }

    fn carries_directive(&self, name: &str) -> bool {
        crate::au3::carries_directive(name)
    }

    fn carries_macro(&self, name: &str) -> bool {
        crate::au3::carries_macro(name)
    }

    fn carries_option(&self, name: &str) -> bool {
        crate::au3::carries_option(name)
    }
}

/// The requirement of a `#Requires`, and whether a dialect meets it.
///
/// The comparison of the versions is the one of `VerCompare`: a version
/// with a pre-release is older than the same version without it.
///
/// # The requirement of this tree beside the requirement of the binaries
///
/// Three shapes were measured on 2026-12-20, and the tree answers one of
/// them the way the binaries do not:
///
/// - `#Requires AutoHotkey <specifier>`: the build specifier is read by the
///   dialect (`BuildSpec::met`), which refuses `Unicode` on the v2 family and
///   every specifier on the AHK_H v2, as the binaries measured below do.
/// - `#Requires, AutoHotkey <version>`: the comma is a part of the name of
///   the directive for the v2 family, which refuses the line as no action;
///   the v1 family runs it (`the_comma_holds_no_action`).
/// - `#Requires v2.1`: the bare shorthand of this tree. Measured on
///   v2.1-alpha.40 and v2.0.33: the binary reads the single word as the name
///   of the interpreter, and refuses the line -- "This script requires v2.1."
///   / "This script requires v2." -- because no version follows it. The tree
///   keeps the shorthand, because `#Requires ks` and `#Requires ks20`, the
///   dialects no binary carries, have no other spelling, and a script of this
///   tree that says `#Requires v2.1` runs here and not there. This is a
///   deliberate divergence, measured and kept, not an unverified guess.
pub(crate) mod the_requirement {
    use crate::dialect::{self, Dialect};
    use alloc::string::{String, ToString};
    use alloc::vec::Vec;
    use core::cmp::Ordering;

    /// The range of versions that the requirement names.
    #[derive(Clone, Copy)]
    pub(super) enum Range {
        /// A version and every later one, whatever the major version is.
        AtLeast,
        /// Same major, >= required version (`v2.0.19` / `v2.0.19+`; v2.0.19 rejects `v1.1` and `v2.1`).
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
        /// The text of the pre-release tag of the constraint, when it
        /// carries one (`Some("alpha.16")` for `v2.1-alpha.16`).
        pub(super) tag: Option<String>,
    }

    impl VersionConstraint {
        pub(super) fn met_by(
            &self,
            current: &(u16, u16, u16, u16),
            current_tag: Option<&str>,
        ) -> bool {
            self.range.met_by(
                &self.parts,
                self.pre_release,
                self.tag.as_deref(),
                current,
                current_tag,
            )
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

        /// Whether the build the specifier names is the build of the
        /// interpreter `dialect` speaks for.
        ///
        /// # The measured matrix
        ///
        /// Every cell below was measured through the isolated desktop of the
        /// oracle hub on 2026-12-20, with `#Requires AutoHotkey <specifier>`
        /// alone and beside `v2.0`, `v2.1-alpha.16`, `v2.1-alpha` and
        /// `v2.1-alpha.50`, x64 and x86, on v1.1.37.02, v2.0.33,
        /// v2.1-alpha.40, AHK_H 1.1.37.02-H and AHK_H 2.0-beta.1. The
        /// specifier sits anywhere among the words of the requirement, and it
        /// may repeat.
        ///
        /// - `64-bit` and `32-bit` are understood by the v1 family, the v2
        ///   family and the AHK_H v1, and they are met by the bitness of the
        ///   interpreter: v1.1.37.02 x64 runs `64-bit` and refuses `32-bit`;
        ///   v2-x86 runs `32-bit` and refuses `64-bit`.
        /// - `Unicode` is understood by the v1 family and the AHK_H v1 only:
        ///   v1.1.37.02 x64 and x86 both run `AutoHotkey Unicode`, and
        ///   v2.0.33 and v2.1-alpha.40 both refuse it -- the v2 reads the word
        ///   as a version it cannot parse.
        /// - `ANSI`, `U64`, `U32` and `A32` are met by no release at all:
        ///   v1.1.37.02 and v2.0.33 refuse `U64` on a 64-bit build and `ANSI`
        ///   on a Unicode one, and there is no ANSI build of the v2 to try.
        /// - The AHK_H v2 meets no build specifier at all: AHK_H 2.0-beta.1
        ///   refuses `64-bit` on its x64 build and `32-bit` on its x86 build.
        fn met(self, dialect: &'static dyn Dialect) -> bool {
            let is_64 = core::mem::size_of::<usize>() == 8;
            let name = dialect.the_name_to_parse_again();
            // The AHK_H v2 reads no specifier: measured on 2.0-beta.1, x64
            // and x86, where `64-bit` and `32-bit` are both refused.
            if name == "h2" {
                return false;
            }
            match self {
                Self::Bit64 => is_64,
                Self::Bit32 => !is_64,
                Self::Unicode => name == "v1" || name == "h1",
                Self::Ansi | Self::U64 | Self::U32 | Self::A32 => false,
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
            } else if let Some((range, parts, pre_release, tag)) = parse(token) {
                versions.push(VersionConstraint {
                    range,
                    parts,
                    pre_release,
                    tag,
                });
            } else {
                return None;
            }
        }
        Some(Parsed::AutoHotkey { versions, builds })
    }

    /// Whether the comma after `#Requires` makes the line no action at all.
    ///
    /// Measured on 2026-12-20 (isolated desktop): v2.1-alpha.40 and v2.0.33
    /// refuse `#Requires, AutoHotkey v2.0` with "This line does not contain a
    /// recognized action." and the text of the line, the v2 family reading the
    /// comma as a part of the name of the directive; the AHK_H v2 refuses it
    /// the same way. v1.1.37.02 and AHK_H 1.1.37.02-H run the line, x64 and
    /// x86, so the v1 family keeps the comma it accepts -- the one the tree
    /// has always stripped here.
    pub fn the_comma_holds_no_action(dialect: &'static dyn Dialect, argument: &str) -> bool {
        let name = dialect.the_name_to_parse_again();
        let the_v2_family = matches!(name, "v2" | "v2.1" | "h2" | "ks" | "ks20");
        the_v2_family && argument.trim_start().starts_with(',')
    }

    /// Whether the requirement is met by the dialect.
    pub fn met(dialect: &'static dyn Dialect, argument: &str) -> bool {
        // The line the v2 family does not read as an action carries no
        // requirement that could be met.
        if the_comma_holds_no_action(dialect, argument) {
            return false;
        }
        let Some(parsed) = parse_requirement(argument) else {
            return false;
        };
        match parsed {
            Parsed::Dialect(wanted) => dialect_meets_shorthand(dialect, wanted),
            Parsed::AutoHotkey { versions, builds } => {
                let current = dialect.version();
                let current_tag = dialect.the_pre_release_tag();
                builds.iter().all(|build| build.met(dialect))
                    && versions
                        .iter()
                        .all(|constraint| constraint.met_by(&current, current_tag))
            }
        }
    }

    /// Whether a satisfied `#Requires` enables v2.0 compat mode (`source/script.cpp`; `None` if no version specified).
    pub fn the_mode_of(argument: &str) -> Option<bool> {
        let Parsed::AutoHotkey { versions, .. } = parse_requirement(argument)? else {
            return None;
        };
        if versions.is_empty() {
            return None;
        }
        let met_by_v2_0 = versions.iter().all(|c| c.met_by(&(2, 0, 34, 0), None))
            || versions.iter().all(|c| c.met_by(&(2, 0, u16::MAX, 0), None));
        Some(met_by_v2_0)
    }

    impl Range {
        /// Whether the version of the interpreter is in the range.
        fn met_by(
            self,
            required: &[u32],
            pre_release: bool,
            tag: Option<&str>,
            current: &(u16, u16, u16, u16),
            current_tag: Option<&str>,
        ) -> bool {
            let current = [
                current.0 as u32,
                current.1 as u32,
                current.2 as u32,
                current.3 as u32,
            ];
            let order =
                compare_versions(&current, required, pre_release, tag, current_tag);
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
    fn parse(requirement: &str) -> Option<(Range, Vec<u32>, bool, Option<String>)> {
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
        // Pre-release (`-`, including trailing `-`) sorts older than release (v2.0.33 `VerCompare`).
        let pre_release = text.contains('-');
        let tag = pre_release.then(|| {
            let at = text.find('-').expect("the pre-release carries a dash");
            text[at + 1..].to_string()
        });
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
        Some((range, parts, pre_release, tag))
    }

    /// Compare dotted versions (missing parts are `0`; a pre-release sorts
    /// below the release of the same numbers, and two pre-releases compare
    /// by their tags the way the `VerCompare` of the official reads them).
    fn compare_versions(
        current: &[u32],
        required: &[u32],
        required_pre_release: bool,
        required_tag: Option<&str>,
        current_tag: Option<&str>,
    ) -> Ordering {
        let length = current.len().max(required.len());
        for index in 0..length {
            let here = current.get(index).copied().unwrap_or(0);
            let there = required.get(index).copied().unwrap_or(0);
            match here.cmp(&there) {
                Ordering::Equal => {}
                other => return other,
            }
        }
        match (required_pre_release, current_tag.is_some()) {
            (false, false) => Ordering::Equal,
            // The release of the same numbers sorts above the pre-release:
            // the alpha of the tree does not meet the requirement of its
            // own release (`v2.1-alpha.40` refuses `AutoHotkey v2.1`,
            // measured).
            (false, true) => Ordering::Less,
            (true, false) => Ordering::Greater,
            (true, true) => compare_pre_tags(
                current_tag.unwrap_or_default(),
                required_tag.unwrap_or_default(),
            ),
        }
    }

    /// Compare the tag of the current interpreter against the tag of the
    /// requirement, segment by segment: a segment of numbers compares by
    /// the number, a segment of numbers sorts below a segment of words,
    /// and words compare without their case.
    fn compare_pre_tags(required: &str, current: &str) -> Ordering {
        let mut left = required.split('.');
        let mut right = current.split('.');
        loop {
            match (left.next(), right.next()) {
                (None, None) => return Ordering::Equal,
                (None, Some(_)) => return Ordering::Less,
                (Some(_), None) => return Ordering::Greater,
                (Some(a), Some(b)) => {
                    let a_number = a.parse::<u32>().ok();
                    let b_number = b.parse::<u32>().ok();
                    let order = match (a_number, b_number) {
                        (Some(x), Some(y)) => x.cmp(&y),
                        (Some(_), None) => Ordering::Less,
                        (None, Some(_)) => Ordering::Greater,
                        (None, None) => a.to_lowercase().cmp(&b.to_lowercase()),
                    };
                    if order != Ordering::Equal {
                        return order;
                    }
                }
            }
        }
    }
}

/// Pick a dialect from `#Requires AutoHotkey` directives outside comments (considers all together,
/// so `v2.0` followed by `v2.1-alpha.16` selects v2.1). Full `#Requires` validation still runs later.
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
                .all(|constraint| constraint.met_by(&current, None))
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

/// Fallback error string for unimplemented surface names (currently unused).
pub const NOT_CARRIED_YET: &str = "this runtime does not carry that name yet.";

/// The reason a name that is about Windows gives on a machine that is not.
pub const NOT_A_WINDOWS: &str = "this name is about Windows, and this machine is not.";

impl Dialect for V2 {
    fn policy(&self) -> &'static crate::dialect_policy::DialectPolicy {
        crate::dialect_policy::policy_for(self.id())
    }

    /// The v2.1 dialect is the v2.1-alpha.40 binary, and it says so: the
    /// requirement of a release of the same numbers sorts above it.
    fn the_pre_release_tag(&self) -> Option<&'static str> {
        if self.id() == DialectId::V2_1 {
            Some("alpha.40")
        } else {
            None
        }
    }

    fn id(&self) -> DialectId {
        if self.h {
            DialectId::H2
        } else if self.keysharp {
            if self.extended {
                DialectId::Ks
            } else {
                DialectId::Ks20
            }
        } else if self.extended {
            DialectId::V2_1
        } else {
            DialectId::V2_0
        }
    }

    fn name(&self) -> &'static str {
        "v2"
    }

    fn is_keysharp(&self) -> bool {
        self.keysharp
    }

    fn the_name_to_parse_again(&self) -> &'static str {
        self.id().as_str()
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
        // Require `A_` prefix at runtime (unlike surface lookups, which accept bare names).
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

    /// `IsSet(Var)` takes the variable itself without reading it (v2.0.19: `IsSet(1)` rejects).
    fn the_place_of_the_argument_that_wants_the_variable(&self, name: &str) -> Option<usize> {
        if name.eq_ignore_ascii_case("IsSet") {
            return Some(0);
        }
        None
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

    /// v2-H validates `MCodeH` at call time inside the handler so `try` catches missing definitions.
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
            // `ObjByRef` and `JSON` are gated under `--dialect=h2` (checked as classes before built-ins).
            || (self.h
                && (name.eq_ignore_ascii_case("byrefobject")
                    || name.eq_ignore_ascii_case("json")
                    || name.eq_ignore_ascii_case("sevenzip")))
    }
    fn the_builtin_of_the_extension(
        &self,
        name: &str,
    ) -> Option<&'static crate::builtins::Builtin> {
        // Gate extensions cleanly behind `ks`, `v2.1`, and `h2`.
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

    fn the_type_of_the_warning(&self, name: &str) -> Option<crate::warnings::WarningType> {
        match name.to_lowercase().as_str() {
            "all" => Some(crate::warnings::WarningType::All),
            "varunset" => Some(crate::warnings::WarningType::VarUnset),
            "localsameasglobal" => Some(crate::warnings::WarningType::LocalSameAsGlobal),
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
            // Accepted with any/no arg in v2-H (resource stdlib is not bundled here).
            || (self.h && name.eq_ignore_ascii_case("usestdlib"))
            // Accepted bare or with any arg in v2-H.
            || (self.h && name.eq_ignore_ascii_case("criticalobjectsleeptime"))
            // Accepted bare or with any arg in v2-H.
            || (self.h && name.eq_ignore_ascii_case("criticalobjecttimeout"))
    }
}

impl Dialect for V1 {
    fn id(&self) -> DialectId {
        if self.h { DialectId::H1 } else { DialectId::V1 }
    }

    fn policy(&self) -> &'static crate::dialect_policy::DialectPolicy {
        crate::dialect_policy::policy_for(self.id())
    }

    /// The name that parses the script again: the H1 is the v1 with the
    /// additions of the fork, and the two are told apart here.
    fn the_name_to_parse_again(&self) -> &'static str {
        self.id().as_str()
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

    fn the_declaration_may_carry_the_equal_sign(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "v1"
    }

    /// The variables of the fork, behind the `--dialect=h1`.
    fn carries_the_variable_of_the_extension(&self, name: &str) -> bool {
        self.h && crate::h::carries_the_variable(name, "h1")
    }

    /// `ByRefObject` is an h2-only class (measured on official `h-v1 1.1.37.02-H`).
    fn carries_the_class_of_the_extension(&self, _name: &str) -> bool {
        false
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
        // v1.1.37.02 keeps quotes verbatim in `#Include "*i a-file.ahk"`.
        false
    }

    fn builtins(&self) -> &'static [Builtin] {
        crate::v1::BUILTINS
    }

    fn tables(&self) -> (&'static str, &'static str) {
        (crate::surface::SURFACE_V1, crate::surface::PENDING_V1)
    }

    fn carries_variable(&self, name: &str) -> bool {
        crate::v1::variables::carries_surface_variable(name)
            || (self.h && crate::h::carries_the_variable(name, "h1"))
    }

    fn carries_variable_at_run_time(&self, name: &str) -> bool {
        crate::v1::variables::carries_runtime_variable(name)
            || self.carries_the_variable_of_the_extension(name)
    }

    fn refusal_of_variable(&self, name: &str) -> Option<&'static str> {
        crate::v1::variables::refusal_of_shared_or_v1(name)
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
        // The `0 is the digit `0` across all AutoHotkey dialects (measured on
        // v1.1.37.02, v2.0.33, v2.1-alpha.40, and h-v2 2.0-beta.1).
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

    fn carries_the_class_of_the_runtime(&self, _name: &str) -> bool {
        // The v1 has no class types: the name `Func` of it is a function.
        false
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
        crate::v1::write_variable(name, op, value, line, rt)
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
        // v1.1.37.02: omitted target defaults to active loop file (`FileSetTime`/`FileSetAttrib`) or last-found window (`ControlGetPos`).
        if name.eq_ignore_ascii_case("FileSetTime")
            || name.eq_ignore_ascii_case("FileSetAttrib")
            || name.eq_ignore_ascii_case("ControlGetPos")
        {
            return &[];
        }
        crate::builtins::required_parameters(name)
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

    fn carries_directive(&self, name: &str) -> bool {
        crate::v1::carries_v1_directive(name)
            // The directive of the v1-H that the page documents: the fork
            // shows no warning of an access violation for a continuable
            // exception when it is off, and this runtime shows none at all.
            || (self.h && name.eq_ignore_ascii_case("warncontinuableexception"))
            || (self.h && name.eq_ignore_ascii_case("dllimport"))
            || self.carries_the_directive_of_the_window_class(name)
    }

    fn carries_the_directive_of_the_window_class(&self, name: &str) -> bool {
        self.h
            && (name.eq_ignore_ascii_case("windowclassmain")
                || name.eq_ignore_ascii_case("windowclassgui"))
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
        // v1.1.37.02 allows `#`, `$`, `@` in variable names; rejects spaces/tabs/expression specials.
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

    /// v1.1.37.02: `RegisterCallback(this.MyMethod)` resolves methods on class values.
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
        // v1.1.37.02 allows dynamic writes in functions; only blank dynamic names fail
        // (`f() { %a% := 7 }` when local `a` is unassigned).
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
        if crate::v1::may_not_be_declared(name) || (self.h && crate::h::carries_the_variable(name, "h1")) {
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
        // v1.1.37.02 permits `.=` on built-ins as a no-op; other writes fail.
        if op == AssignOp::Concat {
            return None;
        }
        if !crate::v1::is_read_only(name) && !(self.h && crate::h::carries_the_variable(name, "h1")) {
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
        if !crate::v1::is_read_only(name) && !(self.h && crate::h::carries_the_variable(name, "h1")) {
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
        // v1.1.37.02: only `f(a) {` or `f(a)` starts a definition; trailing body text makes it a call.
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
        // v1.1.37.02 reports missing closing `%` rather than following bracket errors.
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
        // v1.1.37.02 skips the rest of the line after an unknown call; AHK_H parses it because
        // variables can hold callable objects (`DynaCall`).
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
        crate::v1::is_read_only(name) || (self.h && crate::h::carries_the_variable(name, "h1"))
    }

    fn the_write_of_a_built_in_variable_goes_nowhere(&self, name: &str, op: AssignOp) -> bool {
        // Measured on the binary of v1.1.37.02: the concat on a
        // built-in variable of the v1 is accepted, and the built-in keeps the
        // value that it had: the write goes nowhere.
        op == AssignOp::Concat
            && (crate::v1::is_read_only(name) || (self.h && crate::h::carries_the_variable(name, "h1")))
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

    /// `#Requires` version maps to `v1.1` -> v1, `v2.0` -> v2, `v2.1` -> v2.1.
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
        // Measured on the binary of v2.1-alpha.40 (2026-12-20): the alpha
        // sorts below the release of the same numbers, so the range that
        // ends before 2.1 takes it in, and the binary runs the script.
        assert!(the_requirement::met(v2_1(), "AutoHotkey >=2.0 <2.1"));
        // Measured on the binary of v2.1-alpha.40 (2026-12-20): the
        // requirement of the release sorts above the alpha of the same
        // numbers, so the alpha refuses `AutoHotkey v2.1`, with and without
        // a build specifier beside it -- and `Unicode` is a word the v2
        // family does not read at all (see
        // `the_build_specifier_is_read_by_the_dialect_the_way_the_binaries_read_it`).
        // The shorthand `v2.1` is the name of this tree, and it still meets.
        assert!(!the_requirement::met(v2_1(), "AutoHotkey v2.1"));
        assert!(!the_requirement::met(v2_1(), "AutoHotkey v2.1 Unicode"));
        assert!(!the_requirement::met(v2_1(), "AutoHotkey v2.1 ANSI"));
        assert!(!the_requirement::met(v2_1(), "AutoHotkey v2.1 extra"));

        if core::mem::size_of::<usize>() == 8 {
            assert!(the_requirement::met(v2_1(), "AutoHotkey v2.1-alpha.18 64-bit"));
            assert!(the_requirement::met(v2_1(), "AutoHotkey 64-bit v2.1-alpha.18"));
            // Measured on the binary of v2.1-alpha.40 (2026-12-20): the
            // requirement of the release refuses the alpha whatever the
            // build specifier beside it says.
            assert!(!the_requirement::met(v2_1(), "AutoHotkey v2.1 U64"));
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

    /// Every cell of the build-specifier matrix, measured on the binaries.
    ///
    /// Measured on 2026-12-20 through the isolated desktop of the oracle hub:
    /// v1.1.37.02 and v2.0.33, x64 and x86, v2.1-alpha.40, x64 and x86, AHK_H
    /// 1.1.37.02-H and AHK_H 2.0-beta.1, x64 and x86.
    #[test]
    fn the_build_specifier_is_read_by_the_dialect_the_way_the_binaries_read_it() {
        let is_64 = core::mem::size_of::<usize>() == 8;

        // `Unicode` is a word of the v1 family only: v1.1.37.02 runs
        // `AutoHotkey Unicode` on both builds, and v2.0.33 / v2.1-alpha.40
        // refuse it on both builds.
        assert!(the_requirement::met(v1(), "AutoHotkey Unicode"));
        assert!(the_requirement::met(v1(), "AutoHotkey v1.1 Unicode"));
        assert!(the_requirement::met(h1(), "AutoHotkey Unicode"));
        assert!(!the_requirement::met(v2(), "AutoHotkey Unicode"));
        assert!(!the_requirement::met(v2(), "AutoHotkey v2.0 Unicode"));
        assert!(!the_requirement::met(
            v2_1(),
            "AutoHotkey v2.1-alpha.16 Unicode"
        ));

        // `ANSI`, `U64`, `U32` and `A32` are met by no release: v1.1.37.02
        // and v2.0.33 refuse `U64` on a 64-bit Unicode build.
        for dialect in [v1(), h1(), v2(), v2_1(), ks(), ks_20(), h2()] {
            let name = dialect.the_name_to_parse_again();
            for specifier in ["AutoHotkey ANSI", "AutoHotkey U64", "AutoHotkey U32", "AutoHotkey A32"] {
                assert!(
                    !the_requirement::met(dialect, specifier),
                    "{name} meets {specifier}"
                );
            }
        }

        // The bitness is the one of the interpreter, except for the AHK_H v2,
        // which reads no specifier at all: measured on AHK_H 2.0-beta.1, x64
        // and x86, where `64-bit` and `32-bit` are both refused.
        for dialect in [v1(), h1(), v2(), v2_1(), ks(), ks_20()] {
            let name = dialect.the_name_to_parse_again();
            assert_eq!(
                the_requirement::met(dialect, "AutoHotkey 64-bit"),
                is_64,
                "{name}"
            );
            assert_eq!(
                the_requirement::met(dialect, "AutoHotkey 32-bit"),
                !is_64,
                "{name}"
            );
        }
        assert!(!the_requirement::met(h2(), "AutoHotkey 64-bit"));
        assert!(!the_requirement::met(h2(), "AutoHotkey 32-bit"));

        // The specifier sits anywhere among the words and may repeat:
        // measured on v2.1-alpha.40, which runs `AutoHotkey 64-bit
        // v2.1-alpha.16` and `AutoHotkey v2.1-alpha.16 64-bit 64-bit`.
        assert_eq!(
            the_requirement::met(v2_1(), "AutoHotkey 64-bit v2.1-alpha.16"),
            is_64
        );
        assert_eq!(
            the_requirement::met(v2_1(), "AutoHotkey v2.1-alpha.16 64-bit 64-bit"),
            is_64
        );
    }

    /// The comma of the v2 family is a part of the name of the directive.
    ///
    /// Measured on 2026-12-20: v2.0.33 and v2.1-alpha.40 refuse
    /// `#Requires, AutoHotkey v2.0` as no action, and v1.1.37.02 runs
    /// `#Requires, AutoHotkey v1.1`, x64 and x86.
    #[test]
    fn the_comma_is_no_action_for_the_v2_family_and_a_requirement_for_the_v1() {
        assert!(the_requirement::the_comma_holds_no_action(
            v2(),
            ", AutoHotkey v2.0"
        ));
        assert!(the_requirement::the_comma_holds_no_action(
            v2_1(),
            ", AutoHotkey v2.1-alpha.16"
        ));
        assert!(!the_requirement::met(v2(), ", AutoHotkey v2.0"));
        assert!(!the_requirement::the_comma_holds_no_action(
            v1(),
            ", AutoHotkey v1.1"
        ));
        assert!(the_requirement::met(v1(), ", AutoHotkey v1.1"));
    }
}

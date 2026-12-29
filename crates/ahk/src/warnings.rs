//! The warnings of a script.
//!
//! Measured on the binary of AutoHotkey v2.0.19 and on the
//! binary of AutoHotkey v1.1.37.02: the `#Warn` directive takes
//! the type of the warning and the mode of it, and the two dialects have
//! their own types. The type that is not one of them is refused at the load
//! with "Parameter #1 invalid." and the source of the directive, and the mode
//! that is not one of them with "Parameter #2 invalid." and the text that was
//! written.
//!
//! The tree has no dialog, and the warnings go to the report. The mode of the
//! "StdOut" writes them to the standard output as well, the way the v2 does:
//! the line of the script and the text of the warning.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::ast::Node;
use crate::ast::UnaryOp;
use crate::dialect::Dialect;

/// The type of a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningType {
    /// Every warning of the dialect.
    All,
    /// A variable that is read and never written.
    VarUnset,
    /// A variable of the script that is read and never written.
    UseUnsetGlobal,
    /// A variable of a function that is read and never written.
    UseUnsetLocal,
    /// An environment variable that is accessed.
    UseEnv,
    /// A local variable that has the name of a global one.
    LocalSameAsGlobal,
    /// A class that is overwritten by a variable.
    ClassOverwrite,
    /// A line that comes after a statement that leaves the level.
    Unreachable,
    /// A byte of the source that cannot be decoded as UTF-8.
    ///
    /// The v2.1-alpha.13 gives this warning when a script file that is read
    /// as UTF-8 has a byte that is not part of a valid sequence. The byte is
    /// replaced with U+FFFD in the text of the script, and that is what the
    /// runtime of the tree reads.
    Utf8,
}

/// The way a warning is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningMode {
    /// The warning is a dialog of the machine. The tree has no dialog, and
    /// the warning goes to the report.
    MsgBox,
    /// The warning goes to the standard output.
    StdOut,
    /// The warning goes to the debug output of the machine. The tree has
    /// none, and the warning goes to the report.
    OutputDebug,
    /// There is no warning.
    Off,
}

/// The mode of the warnings of each type.
///
/// Measured on the binary of AutoHotkey v2.0.19: the warnings
/// of the v2 are on when the script does not say, and they use the mode of the
/// "MsgBox", and the warnings of the "LocalSameAsGlobal" are off.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// warnings of the v1 are off when the script does not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TheModes {
    /// The mode of the warning of the variable that is read and never
    /// written.
    pub var_unset: WarningMode,
    /// The mode of the warning of the variable of the script that is read and
    /// never written.
    pub use_unset_global: WarningMode,
    /// The mode of the warning of the variable of a function that is read and
    /// never written.
    pub use_unset_local: WarningMode,
    /// The mode of the warning of the environment variable that is accessed.
    pub use_env: WarningMode,
    /// The mode of the warning of the local that has the name of a global.
    pub local_same_as_global: WarningMode,
    /// The mode of the warning of the class that is overwritten.
    pub class_overwrite: WarningMode,
    /// The mode of the warning of the line that never runs.
    pub unreachable: WarningMode,
    /// The mode of the warning of an undecodable byte of the source.
    pub utf8: WarningMode,
}

impl TheModes {
    /// The modes of the v2 when the script does not say.
    pub fn the_defaults_of_the_v2() -> TheModes {
        TheModes {
            var_unset: WarningMode::MsgBox,
            use_unset_global: WarningMode::Off,
            use_unset_local: WarningMode::Off,
            use_env: WarningMode::Off,
            local_same_as_global: WarningMode::Off,
            class_overwrite: WarningMode::Off,
            unreachable: WarningMode::MsgBox,
            // The dialect turns this one on when it carries the gate.
            utf8: WarningMode::Off,
        }
    }

    /// The modes of the v1 when the script does not say.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// warnings of the v1 are off when the script does not say.
    pub fn the_defaults_of_the_v1() -> TheModes {
        TheModes {
            var_unset: WarningMode::Off,
            use_unset_global: WarningMode::Off,
            use_unset_local: WarningMode::Off,
            use_env: WarningMode::Off,
            local_same_as_global: WarningMode::Off,
            class_overwrite: WarningMode::Off,
            unreachable: WarningMode::Off,
            utf8: WarningMode::Off,
        }
    }

    /// The mode of the type of the warning.
    pub fn the_mode_of(&self, kind: WarningType) -> WarningMode {
        match kind {
            WarningType::All => WarningMode::Off,
            WarningType::VarUnset => self.var_unset,
            WarningType::UseUnsetGlobal => self.use_unset_global,
            WarningType::UseUnsetLocal => self.use_unset_local,
            WarningType::UseEnv => self.use_env,
            WarningType::LocalSameAsGlobal => self.local_same_as_global,
            WarningType::ClassOverwrite => self.class_overwrite,
            WarningType::Unreachable => self.unreachable,
            WarningType::Utf8 => self.utf8,
        }
    }

    /// The mode of the type of the warning is written.
    pub fn write(&mut self, kind: WarningType, mode: WarningMode) {
        match kind {
            WarningType::All => {
                self.var_unset = mode;
                self.use_unset_global = mode;
                self.use_unset_local = mode;
                self.use_env = mode;
                self.local_same_as_global = mode;
                self.class_overwrite = mode;
                self.unreachable = mode;
                self.utf8 = mode;
            }
            WarningType::VarUnset => self.var_unset = mode,
            WarningType::UseUnsetGlobal => self.use_unset_global = mode,
            WarningType::UseUnsetLocal => self.use_unset_local = mode,
            WarningType::UseEnv => self.use_env = mode,
            WarningType::LocalSameAsGlobal => self.local_same_as_global = mode,
            WarningType::ClassOverwrite => self.class_overwrite = mode,
            WarningType::Unreachable => self.unreachable = mode,
            WarningType::Utf8 => self.utf8 = mode,
        }
    }
}

/// The types of the warning that the tree carries.
///
/// Measured on the binary of AutoHotkey v2.0.19 and on the
/// binary of AutoHotkey v1.1.37.02: the tree warns about the
/// variable that is read and never written, about the environment variable
/// that is accessed, and about the line that never runs. The two warnings
/// that are read out of the script -- the local that has the name of a global
/// and the class that is overwritten -- are not carried yet, and the report
/// says so.
pub fn the_types_that_are_carried() -> &'static [WarningType] {
    &[
        WarningType::VarUnset,
        WarningType::UseUnsetGlobal,
        WarningType::UseUnsetLocal,
        WarningType::UseEnv,
        WarningType::LocalSameAsGlobal,
        WarningType::ClassOverwrite,
        WarningType::Unreachable,
        WarningType::Utf8,
    ]
}

/// The name of the type of the warning, the way the v2 writes it.
pub fn the_name_of_the_type(kind: WarningType) -> &'static str {
    match kind {
        WarningType::All => "All",
        WarningType::VarUnset => "VarUnset",
        WarningType::UseUnsetGlobal => "UseUnsetGlobal",
        WarningType::UseUnsetLocal => "UseUnsetLocal",
        WarningType::UseEnv => "UseEnv",
        WarningType::LocalSameAsGlobal => "LocalSameAsGlobal",
        WarningType::ClassOverwrite => "ClassOverwrite",
        WarningType::Unreachable => "Unreachable",
        WarningType::Utf8 => "UTF8",
    }
}

/// A warning of the script.
#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    /// The line of the script that the warning names.
    pub line: u32,
    /// The text of the warning.
    pub message: String,
}

/// The type and the mode that the argument of the `#Warn` names.
///
/// The type is the text that comes before the comma, and the mode is the text
/// that comes after it. The type that is not one of them is named by the
/// caller, and the mode that is not one of them is named by the caller too.
pub fn the_kind_and_the_mode(
    argument: &str,
    dialect: &dyn Dialect,
) -> (Option<WarningType>, Option<WarningMode>) {
    let (kind, mode) = the_parts_of_the_argument(argument);
    if mode.is_empty()
        && dialect.the_struct_keyword_is_known()
        && !kind.is_empty()
        && dialect.the_type_of_the_warning(kind).is_none()
        && let Some(resolved_mode) = dialect.the_mode_of_the_warning(kind)
    {
        return (Some(WarningType::All), Some(resolved_mode));
    }
    let kind = if kind.is_empty() {
        None
    } else {
        dialect.the_type_of_the_warning(kind)
    };
    let mode = if mode.is_empty() {
        None
    } else {
        dialect.the_mode_of_the_warning(mode)
    };
    (kind, mode)
}

/// The texts of the type and of the mode of the argument of the `#Warn`.
///
/// The type is the text that comes before the comma, and the mode is the text
/// that comes after it. A text that is empty is not a name, and the caller
/// asks the tree whether the name is one of them.
pub fn the_parts_of_the_argument(argument: &str) -> (&str, &str) {
    match argument.split_once(',') {
        Some((kind, mode)) => (kind.trim(), mode.trim()),
        None => (argument.trim(), ""),
    }
}

/// The modes of the warnings of the script.
///
/// The directives are read before the script runs, the way the v2 reads them,
/// and the last `#Warn` is the one that counts.
pub fn the_modes_of_the_script(
    statements: &[Node],
    dialect: &dyn Dialect,
    v2_1_mode: bool,
) -> TheModes {
    let mut modes = dialect.the_default_warnings();
    the_modes_of_the_level(statements, &mut modes, dialect, v2_1_mode);
    modes
}

fn the_modes_of_the_level(
    statements: &[Node],
    modes: &mut TheModes,
    dialect: &dyn Dialect,
    v2_1_mode: bool,
) {
    for statement in statements {
        if let Node::Directive { name, argument, .. } = statement
            && name.eq_ignore_ascii_case("warn") {
                // The bare `#Warn` has no type and no mode: both binaries
                // read it as the reset of every warning to the default
                // reporting mode. The v2.1 keeps LocalSameAsGlobal off when
                // it does so (`source/script.cpp`, `warnType ==
                // INVALID_WARN_TYPE`), while the v2 turns it on with the
                // rest.
                if argument.trim().is_empty() {
                    modes.write(WarningType::All, WarningMode::MsgBox);
                    if v2_1_mode {
                        modes.write(WarningType::LocalSameAsGlobal, WarningMode::Off);
                    }
                }
                let (kind, mode) = the_kind_and_the_mode(argument, dialect);
                if let Some(kind) = kind
                    && let Some(mode) = mode {
                        modes.write(kind, mode);
                    }
            }
        for body in the_bodies_of(statement) {
            the_modes_of_the_level(body, modes, dialect, v2_1_mode);
        }
    }
}

/// The types of the warning that the script asks for.
///
/// The directives are read before the script runs, and the type of the "All"
/// is the type of every warning of the dialect.
pub fn the_types_of_the_script(statements: &[Node], dialect: &dyn Dialect) -> Vec<WarningType> {
    let mut types = Vec::new();
    the_types_of_the_level(statements, &mut types, dialect);
    types
}

fn the_types_of_the_level(
    statements: &[Node],
    types: &mut Vec<WarningType>,
    dialect: &dyn Dialect,
) {
    for statement in statements {
        if let Node::Directive { name, argument, .. } = statement
            && name.eq_ignore_ascii_case("warn") {
                let (kind, _) = the_kind_and_the_mode(argument, dialect);
                if let Some(kind) = kind {
                    // The type of the "All" is the type of every warning of
                    // the dialect.
                    let kinds = if kind == WarningType::All {
                        dialect.the_types_of_the_warning().to_vec()
                    } else {
                        vec![kind]
                    };
                    for kind in kinds {
                        if !types.contains(&kind) {
                            types.push(kind);
                        }
                    }
                }
            }
        for body in the_bodies_of(statement) {
            the_types_of_the_level(body, types, dialect);
        }
    }
}

/// The warnings of the statements of the script.
///
/// Measured on the binary of AutoHotkey v2.0.19: the warning of
/// the unreachable line is given for the line that comes right after a
/// `Return`, a `Break`, a `Continue`, a `Throw` or a `Goto` of the same level,
/// and the label that is the target of the jump is not warned about.
pub fn the_warnings_of_the_script(statements: &[Node]) -> Vec<Warning> {
    let mut warnings = Vec::new();
    the_warnings_of_the_level(statements, &mut warnings, true);
    warnings
}

pub fn the_warnings_of_the_script_in(
    statements: &[Node],
    dialect: &dyn Dialect,
) -> Vec<Warning> {
    let throw_is_unreachable = !dialect.the_struct_keyword_is_known();
    let mut warnings = Vec::new();
    the_warnings_of_the_level(statements, &mut warnings, throw_is_unreachable);
    warnings
}

fn the_warnings_of_the_level(
    statements: &[Node],
    warnings: &mut Vec<Warning>,
    throw_is_unreachable: bool,
) {
    let mut after: Option<&'static str> = None;
    for statement in statements {
        // Measured on v2.0.33, v2.1-alpha.40, and v1.1.37.02: a label can be
        // jumped to via Goto, so it makes subsequent statements reachable again.
        if matches!(statement, Node::Label { .. }) {
            after = None;
            continue;
        }
        if let Some(word) = after {
            // The warning is of the line that comes right after the statement
            // that leaves the level, and not of the lines that come after that
            // one. Hoisted declarations (labels, nested functions, and classes)
            // are not executable statements and are never warned about.
            //
            // Measured on the binary of AutoHotkey v2.0.33: a nested function
            // defined after `return` (such as `GetProcessHandles`'s helpers)
            // produces no unreachable warning.
            if !matches!(
                statement,
                Node::Label { .. } | Node::FunctionDef(..) | Node::ClassDef(..)
            ) {
                after = None;
                warnings.push(Warning {
                    line: statement.line(),
                    message: format!("This line will never execute, due to {word} preceding it."),
                });
            }
        }
        if !matches!(
            statement,
            Node::Label { .. } | Node::FunctionDef(..) | Node::ClassDef(..)
        ) {
            after = the_word_that_leaves_the_level(statement, throw_is_unreachable);
        }
        for body in the_bodies_of(statement) {
            the_warnings_of_the_level(body, warnings, throw_is_unreachable);
        }
    }
}

/// The word of the statement that leaves the level, when it leaves it.
fn the_word_that_leaves_the_level(
    statement: &Node,
    throw_is_unreachable: bool,
) -> Option<&'static str> {
    match statement {
        Node::Break { .. } => Some("Break"),
        Node::Continue { .. } => Some("Continue"),
        Node::Return { .. } => Some("Return"),
        Node::Throw { .. } if throw_is_unreachable => Some("Throw"),
        Node::Goto { .. } => Some("Goto"),
        Node::Gosub { .. } => Some("Gosub"),
        _ => None,
    }
}

/// The bodies of a statement: the levels of their own.
/// The bodies of a loop: the body itself, and the body of its `Else`.
///
/// Measured on the binary of v2.0.19: the `else` of a loop is a
/// body of the loop statement, and the names that are read and written in it
/// are the ones of the statement.
fn the_bodies_of_a_loop<'a>(body: &'a [Node], otherwise: &'a Option<Vec<Node>>) -> Vec<&'a [Node]> {
    match otherwise {
        Some(otherwise) => vec![body, otherwise.as_slice()],
        None => vec![body],
    }
}

fn the_bodies_of(statement: &Node) -> Vec<&[Node]> {
    match statement {
        Node::Block { body, .. } => vec![body],
        Node::If {
            branches,
            otherwise,
            ..
        } => {
            let mut bodies: Vec<&[Node]> = branches
                .iter()
                .map(|branch| branch.body.as_slice())
                .collect();
            bodies.push(otherwise);
            bodies
        }
        Node::Switch { cases, .. } => cases.iter().map(|case| case.body.as_slice()).collect(),
        Node::While(while_node) => the_bodies_of_a_loop(&while_node.body, &while_node.otherwise),
        Node::Loop(loop_node) => the_bodies_of_a_loop(&loop_node.body, &loop_node.otherwise),
        Node::For(for_node) => the_bodies_of_a_loop(&for_node.body, &for_node.otherwise),
        Node::FunctionDef(func_def) => vec![&func_def.body],
        Node::Try(try_node) => {
            let mut bodies: Vec<&[Node]> =
                vec![&try_node.body, &try_node.otherwise, &try_node.finally];
            bodies.extend(try_node.catches.iter().map(|catch| catch.body.as_slice()));
            bodies
        }
        Node::ClassDef(class_def) => {
            let mut bodies: Vec<&[Node]> = class_def
                .methods
                .iter()
                .map(|method| method.body.as_slice())
                .collect();
            for class in &class_def.nested {
                bodies.extend(the_bodies_of(class));
            }
            bodies
        }
        Node::LegacyIf(legacy_if) => vec![&legacy_if.body, &legacy_if.otherwise],
        Node::HotkeyDefinition { body, .. } => vec![body],
        _ => Vec::new(),
    }
}

/// The warning of the local variable that has the name of a global one.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 and on the
/// binary of AutoHotkey v2.0.19: the warning is given once,
/// when the script is read, and the text of it names the variable and the
/// function of it -- "x  (in function f)". The v1 names the line that opens
/// the body of the function, and the v2 names the line of the write of the
/// local.
///
/// A local that is declared global is not a local, and a local that has the
/// name of a variable of the script is warned about. The parameters of the
/// function are declared, and they are not warned about.
pub fn the_warnings_of_the_locals_that_are_globals(
    statements: &[Node],
    dialect: &dyn Dialect,
) -> Vec<Warning> {
    let globals = the_globals_of_the_script(statements, !dialect.is_the_v1());
    let mut warnings = Vec::new();
    the_warnings_of_the_locals_of_the_level(statements, &globals, dialect, &mut warnings);
    warnings
}

fn the_warnings_of_the_locals_of_the_level(
    statements: &[Node],
    globals: &BTreeSet<String>,
    dialect: &dyn Dialect,
    warnings: &mut Vec<Warning>,
) {
    for statement in statements {
        match statement {
            Node::FunctionDef(func_def) => {
                let scope = TheScope {
                    name: &func_def.name,
                    parameters: &func_def.parameters,
                    body: &func_def.body,
                    declarations: &func_def.declarations,
                    body_line: func_def.body_line,
                };
                the_warnings_of_the_locals_of_a_scope(scope, globals, dialect, warnings);
            }
            Node::ClassDef(class_def) => {
                the_warnings_of_the_locals_of_a_class(
                    &class_def.name,
                    &class_def.methods,
                    &class_def.accessors,
                    &class_def.nested,
                    globals,
                    dialect,
                    warnings,
                );
            }
            _ => {}
        }
        for body in the_bodies_of_the_level(statement) {
            the_warnings_of_the_locals_of_the_level(body, globals, dialect, warnings);
        }
    }
}

/// The scope whose locals are warned about.
///
/// It is a function of the script, a method of a class or the body of a
/// getter.
struct TheScope<'a> {
    /// The name of the scope, the way the warning names it.
    name: &'a str,
    /// The parameters of the scope.
    parameters: &'a [crate::ast::Parameter],
    /// The statements of the scope.
    body: &'a [Node],
    /// The declarations of the scope.
    declarations: &'a crate::ast::Declarations,
    /// The line of the brace that opens the body.
    body_line: u32,
}

/// The warnings of the locals of a function or of a method.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// names the line that opens the body of the function, and the v2 names the
/// line of the write of the local.
fn the_warnings_of_the_locals_of_a_scope(
    scope: TheScope<'_>,
    globals: &BTreeSet<String>,
    dialect: &dyn Dialect,
    warnings: &mut Vec<Warning>,
) {
    let TheScope {
        name,
        parameters,
        body,
        declarations,
        body_line,
    } = scope;
    let mut writes = Vec::new();
    the_writes_of_a_level(body, &mut writes, false);
    // The locals of the scope are the names that it writes, and the names
    // that it only reads as well when the scope of a function is its own.
    let mut locals = writes;
    if dialect.the_scope_of_a_function_is_its_own() {
        let mut reads = TheReads::default();
        the_reads_of_a_level(body, &mut reads);
        locals.extend(reads.names);
        locals.sort_by_key(|(_, line)| *line);
    }
    let mut seen = BTreeSet::new();
    for (local, the_line) in locals {
        if !seen.insert(local.to_lowercase()) {
            continue;
        }
        if declarations
            .globals
            .iter()
            .chain(declarations.locals.iter())
            .chain(declarations.statics.iter())
            .any(|name| name.to_lowercase() == local.to_lowercase())
        {
            continue;
        }
        if parameters
            .iter()
            .any(|parameter| parameter.name.to_lowercase() == local.to_lowercase())
        {
            continue;
        }
        if !globals.contains(&local.to_lowercase()) {
            continue;
        }
        if crate::variables::is_built_in(&local) {
            continue;
        }
        // The v1 names the line that opens the body of the function, and the
        // v2 names the line of the write of the local.
        let line = if dialect.the_scope_of_a_function_is_its_own() {
            body_line
        } else {
            the_line
        };
        warnings.push(Warning {
            line,
            message: format!(
                "This local variable has the same name as a global variable.\n     Specifically: {local}  (in function {name})"
            ),
        });
    }
}

/// The warnings of the locals of the members of a class.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// names the method "A.m" -- the class and the method -- and the class that is
/// nested is "A.B.m". Measured on the binary of AutoHotkey v2.0.19 the v2 names the method of the prototype "A.Prototype.m", and
/// the static method is "A.m".
fn the_warnings_of_the_locals_of_a_class(
    path: &str,
    methods: &[crate::ast::MethodDef],
    accessors: &[crate::ast::AccessDef],
    nested: &[Node],
    globals: &BTreeSet<String>,
    dialect: &dyn Dialect,
    warnings: &mut Vec<Warning>,
) {
    for method in methods {
        let name = dialect.the_name_of_a_member_of_a_class(path, &method.name, method.is_static);
        let scope = TheScope {
            name: &name,
            parameters: &method.parameters,
            body: &method.body,
            declarations: &method.declarations,
            body_line: method.body_line,
        };
        the_warnings_of_the_locals_of_a_scope(scope, globals, dialect, warnings);
    }
    for accessor in accessors {
        for (kind, body) in [("get", &accessor.getter), ("set", &accessor.setter)] {
            let Some(body) = body else { continue };
            let name = dialect.the_name_of_a_member_of_a_class(
                path,
                &format!("{}.{kind}", accessor.name),
                accessor.is_static,
            );
            let scope = TheScope {
                name: &name,
                parameters: &accessor.parameters,
                body: &body.body,
                declarations: &body.declarations,
                body_line: body.line,
            };
            the_warnings_of_the_locals_of_a_scope(scope, globals, dialect, warnings);
        }
    }
    for class in nested {
        if let Node::ClassDef(class_def) = class {
            let nested_path = if class_def.name.contains('.') {
                class_def.name.clone()
            } else {
                format!("{path}.{}", class_def.name)
            };
            the_warnings_of_the_locals_of_a_class(
                &nested_path,
                &class_def.methods,
                &class_def.accessors,
                &class_def.nested,
                globals,
                dialect,
                warnings,
            );
        }
    }
}

/// The names that a scope reads.
///
/// The names are the ones that the scope reads, with the line of the read,
/// and the references are the names that a reference writes: the `&x` of a
/// call is a write of the variable of the caller, and not a read of it.
///
/// Measured on the binary of AutoHotkey v2.0.33: the `Give(&y)` of a script
/// is not warned about, and neither is the `VarSetStrCapacity(&y, 10)` of a
/// function of it.
#[derive(Debug, Default)]
struct TheReads {
    /// The names that are read, and the lines of the reads.
    names: Vec<(String, u32)>,
    /// The names that a reference writes.
    references: Vec<String>,
}

impl core::ops::Deref for TheReads {
    type Target = Vec<(String, u32)>;

    fn deref(&self) -> &Self::Target {
        &self.names
    }
}

impl core::ops::DerefMut for TheReads {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.names
    }
}

/// The names that the level reads, and the lines of the reads.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the scope of
/// a function of the v1 is its own, and the name that it only reads is a local
/// of it: the `f() { y := x }` has a local "x" when the script has a global
/// "x". The name of a variable of the v1 is between two percent signs, and the
/// escape of the v1 -- the backtick -- carries a percent sign that does not
/// open a name.
fn the_reads_of_a_level(statements: &[Node], reads: &mut TheReads) {
    for statement in statements {
        the_reads_of_a_node(statement, reads);
        for body in the_bodies_of_the_level(statement) {
            the_reads_of_a_level(body, reads);
        }
    }
}

/// The names that a node reads, and the lines of the reads.
///
/// The match has an arm for every node of the tree of the script, so that a
/// node that is added later is not forgotten here.
/// The names that a node reads, for the test of a capture.
///
/// Measured on the binary of v2.0.19: a function that reads a
/// local variable of the function that has it is a `Closure`, and one that
/// reads no such variable is a `Func`.
pub(crate) fn the_names_that_a_node_reads(node: &Node) -> Vec<String> {
    let mut reads = TheReads::default();
    the_reads_of_a_node(node, &mut reads);
    reads.names.into_iter().map(|(name, _)| name).collect()
}

fn the_reads_of_a_node(node: &Node, reads: &mut TheReads) {
    match node {
        Node::Literal { .. } => {}
        Node::Var { name, line } => reads.push((name.clone(), *line)),
        Node::VarRef { name, line } => reads.push((name.clone(), *line)),
        // The reference of the v2 is a write and not a read: the variable of
        // it is written by the call that takes it.
        //
        // Measured on the binary of AutoHotkey v2.0.33: the `Give(&y)` of a
        // script is not warned about, and neither is the
        // `VarSetStrCapacity(&y, 10)` of a function of it.
        Node::Unary {
            op: UnaryOp::Address,
            operand,
            ..
        } => match operand.as_ref() {
            Node::Var { name, .. } => reads.references.push(name.clone()),
            Node::Assign { name, value, .. } => {
                reads.references.push(name.clone());
                the_reads_of_a_node(value, reads);
            }
            other => the_reads_of_a_node(other, reads),
        },
        Node::Unary { operand, .. } => the_reads_of_a_node(operand, reads),
        Node::Binary { left, right, .. } => {
            the_reads_of_a_node(left, reads);
            the_reads_of_a_node(right, reads);
        }
        Node::Unset { .. } => {}
        Node::GotoComputed { value, .. } => the_reads_of_a_node(value, reads),
        Node::Maybe { value, .. } => the_reads_of_a_node(value, reads),
        Node::CallValue {
            target, arguments, ..
        }
        | Node::ConcatCall {
            target, arguments, ..
        } => {
            the_reads_of_a_node(target, reads);
            for argument in arguments {
                the_reads_of_a_node(argument, reads);
            }
        }
        Node::MethodCallByKey {
            target,
            key,
            arguments,
            ..
        } => {
            the_reads_of_a_node(target, reads);
            the_reads_of_a_node(key, reads);
            for argument in arguments {
                the_reads_of_a_node(argument, reads);
            }
        }
        Node::CallDynamic {
            name, arguments, ..
        } => {
            for piece in name {
                the_reads_of_a_piece(piece, reads);
            }
            for argument in arguments {
                the_reads_of_a_node(argument, reads);
            }
        }
        Node::Ternary {
            condition,
            then,
            otherwise,
            ..
        } => {
            the_reads_of_a_node(condition, reads);
            the_reads_of_a_node(then, reads);
            the_reads_of_a_node(otherwise, reads);
        }
        Node::DynamicName { pieces, .. } => {
            for piece in pieces {
                the_reads_of_a_piece(piece, reads);
            }
        }
        Node::AssignDynamic { name, value, .. } => {
            for piece in name {
                the_reads_of_a_piece(piece, reads);
            }
            the_reads_of_a_node(value, reads);
        }
        Node::Assign { value, .. } => the_reads_of_a_node(value, reads),
        Node::LegacyAssign { text, line, .. } => the_names_of_a_text(text, *line, reads),
        Node::LegacyComparison {
            left, text, line, ..
        } => {
            the_reads_of_a_node(left, reads);
            the_names_of_a_text(text, *line, reads);
        }
        Node::LegacyMatch {
            left, texts, line, ..
        } => {
            the_reads_of_a_node(left, reads);
            for text in texts {
                the_names_of_a_text(text, *line, reads);
            }
        }
        Node::LegacyControl { condition, .. } => the_reads_of_a_node(condition, reads),
        Node::Index { target, index, .. } => {
            the_reads_of_a_node(target, reads);
            the_reads_of_a_node(index, reads);
        }
        Node::Call {
            name, arguments, ..
        } => {
            // `IsSet(x)` and `IsSetRef(&x)` explicitly query whether a variable
            // is assigned and suppress `VarUnset` warnings for `x` in the scope.
            if name.eq_ignore_ascii_case("isset") || name.eq_ignore_ascii_case("issetref") {
                for argument in arguments {
                    match argument {
                        Node::Var { name, .. } | Node::VarRef { name, .. } => {
                            reads.references.push(name.clone());
                        }
                        other => the_reads_of_a_node(other, reads),
                    }
                }
            } else {
                for argument in arguments {
                    the_reads_of_a_node(argument, reads);
                }
            }
        }
        Node::New { arguments, .. } => {
            for argument in arguments {
                the_reads_of_a_node(argument, reads);
            }
        }
        Node::LegacyCall {
            parameters, line, ..
        } => {
            for parameter in parameters {
                match parameter {
                    crate::ast::LegacyParameter::Text(text) => {
                        the_names_of_a_text(text, *line, reads)
                    }
                    crate::ast::LegacyParameter::Expression(value) => {
                        the_reads_of_a_node(value, reads)
                    }
                }
            }
        }
        Node::LegacyIf(legacy_if) => {
            for text in &legacy_if.parameters {
                the_names_of_a_text(text, legacy_if.line, reads);
            }
        }
        Node::Expression { value, .. } => the_reads_of_a_node(value, reads),
        Node::LegacyExpression { value, .. } => the_reads_of_a_node(value, reads),
        Node::Block { .. } => {}
        Node::If { branches, .. } => {
            for branch in branches {
                the_reads_of_a_node(&branch.condition, reads);
                for item in &branch.tail {
                    the_reads_of_a_node(item, reads);
                }
            }
        }
        Node::Switch { subject, cases, .. } => {
            if let Some(subject) = subject {
                the_reads_of_a_node(subject, reads);
            }
            for case in cases {
                for value in &case.values {
                    the_reads_of_a_node(value, reads);
                }
            }
        }
        Node::While(while_node) => the_reads_of_a_node(&while_node.condition, reads),
        Node::Loop(loop_node) => {
            for argument in &loop_node.arguments {
                the_reads_of_a_node(argument, reads);
            }
            if let Some(until) = &loop_node.until {
                the_reads_of_a_node(until, reads);
            }
        }
        Node::Directive { .. } => {}
        Node::Break { .. } => {}
        Node::Continue { .. } => {}
        Node::Return { value, .. } => {
            if let Some(value) = value {
                the_reads_of_a_node(value, reads);
            }
        }
        Node::ExitApp { code, .. } => {
            if let Some(code) = code {
                the_reads_of_a_node(code, reads);
            }
        }
        Node::FunctionDef(..) => {}
        Node::ClassDef(..) => {}
        Node::MethodCall {
            target, arguments, ..
        } => {
            the_reads_of_a_node(target, reads);
            for argument in arguments {
                the_reads_of_a_node(argument, reads);
            }
        }
        Node::Property { target, name, .. } => {
            the_reads_of_a_node(target, reads);
            the_reads_of_a_member_name(name, reads);
        }
        Node::AssignProperty {
            target,
            name,
            value,
            ..
        } => {
            the_reads_of_a_node(target, reads);
            the_reads_of_a_member_name(name, reads);
            the_reads_of_a_node(value, reads);
        }
        Node::AssignCall { call, value, .. } => {
            the_reads_of_a_node(call, reads);
            the_reads_of_a_node(value, reads);
        }
        Node::AssignIndex {
            target,
            index,
            value,
            ..
        } => {
            the_reads_of_a_node(target, reads);
            the_reads_of_a_node(index, reads);
            the_reads_of_a_node(value, reads);
        }
        Node::ArrayLiteral { items, .. } => {
            for item in items.iter().flatten() {
                the_reads_of_a_node(item, reads);
            }
        }
        Node::Group { items, .. } => {
            for item in items {
                the_reads_of_a_node(item, reads);
            }
        }
        Node::Empty { .. } => {}
        Node::Spread { value, .. } => the_reads_of_a_node(value, reads),
        Node::Legacy { items, .. } => {
            for item in items {
                the_reads_of_a_node(item, reads);
            }
        }
        Node::ObjectLiteral { items, .. } => {
            for item in items {
                match item {
                    crate::ast::ObjectItem::Property(name, value) => {
                        the_reads_of_a_member_name(name, reads);
                        the_reads_of_a_node(value, reads);
                    }
                    crate::ast::ObjectItem::LegacyKey(key, value) => {
                        the_reads_of_a_node(key, reads);
                        the_reads_of_a_node(value, reads);
                    }
                    crate::ast::ObjectItem::Value(value) => the_reads_of_a_node(value, reads),
                }
            }
        }
        Node::Lambda {
            name,
            parameters,
            body,
            ..
        } => {
            for parameter in parameters {
                if let Some(default) = &parameter.default {
                    the_reads_of_a_node(default, reads);
                }
            }
            let mut inner = TheReads::default();
            the_reads_of_a_node(body, &mut inner);
            let mut own = TheNames::new();
            if let Some(fn_name) = name {
                own.insert(fn_name.to_lowercase());
            }
            for parameter in parameters {
                own.insert(parameter.name.to_lowercase());
            }
            let mut writes = Vec::new();
            the_writes_of_an_expression(body, &mut writes);
            for (name, _) in writes {
                own.insert(name.to_lowercase());
            }
            for (name, line) in inner.names {
                if !own.contains(&name.to_lowercase()) {
                    reads.names.push((name, line));
                }
            }
            for reference in inner.references {
                if !own.contains(&reference.to_lowercase()) {
                    reads.references.push(reference);
                }
            }
        }
        Node::Try(..) => {}
        Node::Throw { value, .. } => {
            if let Some(value) = value {
                the_reads_of_a_node(value, reads);
            }
        }
        Node::Declare { names, .. } => {
            for declared in names {
                if let Some(value) = &declared.value {
                    the_reads_of_a_node(value, reads);
                }
            }
        }
        Node::Super { .. } => {}
        Node::For(for_node) => {
            the_reads_of_a_node(&for_node.source, reads);
            if let Some(until) = &for_node.until {
                the_reads_of_a_node(until, reads);
            }
        }
        Node::Label { .. } => {}
        Node::Goto { .. } => {}
        Node::Gosub { .. } => {}
        Node::HotkeyDefinition { .. } => {}
        Node::Au3Stmt(..) => {}
    }
}

/// The names that a piece of a name that the script builds reads.
fn the_reads_of_a_piece(piece: &crate::ast::DynamicPiece, reads: &mut TheReads) {
    if let crate::ast::DynamicPiece::Value(value) = piece {
        the_reads_of_a_node(value, reads);
    }
}

/// The names that a member of a value reads.
fn the_reads_of_a_member_name(name: &crate::ast::MemberName, reads: &mut TheReads) {
    if let crate::ast::MemberName::Dynamic(pieces) = name {
        for piece in pieces {
            the_reads_of_a_piece(piece, reads);
        }
    }
}

/// The names that a text of the v1 reads.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the escape
/// of the v1 makes the character that follows it a literal, and the percent
/// sign that it carries does not close the name of a variable.
fn the_names_of_a_text(text: &str, line: u32, reads: &mut TheReads) {
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '`' {
            index += 2;
            continue;
        }
        if chars[index] == '%'
            && let Some(close) = the_closing_percent(&chars, index + 1) {
                let name: String = chars[index + 1..close].iter().collect();
                reads.push((name.trim().to_string(), line));
                index = close + 1;
                continue;
            }
        index += 1;
    }
}

/// The place of the percent sign that closes the name of a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the escape
/// of the v1 makes the character that follows it a literal, and the percent
/// sign that it carries does not close the name of a variable.
fn the_closing_percent(chars: &[char], from: usize) -> Option<usize> {
    let mut index = from;
    while index < chars.len() {
        match chars[index] {
            '`' => index += 2,
            '%' => return Some(index),
            _ => index += 1,
        }
    }
    None
}

/// The names of a scope: the ones that it writes and the ones that it reads.
type TheNames = BTreeSet<String>;

/// The warning of the variable that is read and never written.
///
/// Measured on the binary of AutoHotkey v2.0.19: the warning is
/// given when the script is read, and not when the variable is read: the
/// `if 0 { x := nope }` is warned about, and the read of it never happens.
///
/// The names of the script are the globals: the scopes that the script holds
/// see them, and the scope of a function does not see the names of another
/// function. The warning is given once for each name of each scope.
pub fn the_warnings_of_the_variables_that_are_never_written(
    statements: &[Node],
    dialect: &dyn Dialect,
) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let mut globals = TheNames::new();
    the_warnings_of_the_reads_of_the_script(statements, &mut globals, &mut warnings, dialect);
    warnings
}

/// The warnings of the reads of the script and of the scopes that it holds.
///
/// The script is a scope of its own, and the scopes that it holds are seen in
/// the order of the code: a name that the script has read before the scope is
/// a global one.
fn the_warnings_of_the_reads_of_the_script(
    statements: &[Node],
    globals: &mut TheNames,
    warnings: &mut Vec<Warning>,
    dialect: &dyn Dialect,
) {
    // The names that the script writes are the globals.
    let mut writes = Vec::new();
    the_writes_of_a_level(statements, &mut writes, false);
    for (name, _) in writes {
        globals.insert(name.to_lowercase());
    }
    // The function and the class of the script are names and not variables:
    // `OnError(Backstop)` hands the function over, and `Store()` calls the
    // class. The read of one is not the read of a variable that has no
    // value.
    //
    // Measured on the binary of v2.0.19: a script that defines
    // `Backstop` and passes it to `OnError` is not warned about, and the same
    // script without the definition is warned about `Backstop`. The tree
    // warned about both.
    the_function_and_class_names(statements, globals);
    the_global_writes_of_nested_scopes(statements, globals);
    let empty = BTreeSet::new();
    for statement in statements {
        match statement {
            Node::FunctionDef(func_def) => {
                let mut own = TheNames::new();
                // The parameters are declared, and they are not names that have
                // no value.
                for parameter in &func_def.parameters {
                    own.insert(parameter.name.to_lowercase());
                }
                // The names that the function writes are the locals of it.
                let mut writes = Vec::new();
                the_writes_of_a_level(&func_def.body, &mut writes, false);
                for (name, _) in writes {
                    own.insert(name.to_lowercase());
                }
                the_nested_writes_into_declared_locals(
                    &func_def.body,
                    &func_def.declarations.locals,
                    &mut own,
                );
                let mut reads = TheReads::default();
                the_reads_of_a_level(&func_def.body, &mut reads);
                the_warnings_of_the_reads_of_a_scope(
                    &reads,
                    &mut own,
                    Some(&mut *globals),
                    &func_def.declarations.globals,
                    false,
                    warnings,
                    dialect,
                );
            }
            Node::ClassDef(class_def) => {
                let crate::ast::ClassDefNode {
                    properties,
                    methods,
                    accessors,
                    nested,
                    ..
                } = class_def.as_ref();
                // The body of the class: the values of the properties are read
                // there, and the properties themselves are not variables of the
                // scope.
                let mut own = TheNames::new();
                // The `this` of a class is the value that the class holds, and
                // it is not a variable.
                //
                // Measured on the binary of v2.0.19: the `this`
                // of the body of a class is not warned about, and the `this`
                // of a function is.
                own.insert("this".to_string());
                let mut reads = TheReads::default();
                for property in properties {
                    if let Some(value) = &property.value {
                        the_reads_of_a_node(value, &mut reads);
                    }
                }
                the_warnings_of_the_reads_of_a_scope(
                    &reads,
                    &mut own,
                    Some(&mut *globals),
                    &empty,
                    false,
                    warnings,
                    dialect,
                );
                for method in methods {
                    let mut own = TheNames::new();
                    for parameter in &method.parameters {
                        own.insert(parameter.name.to_lowercase());
                    }
                    // The `this` of a method is the value that the method was
                    // called on, and it is not a variable.
                    //
                    // Measured on the binary of v2.0.19: the
                    // `this` of a method and the one of a static method are
                    // not warned about.
                    own.insert("this".to_string());
                    let mut writes = Vec::new();
                    the_writes_of_a_level(&method.body, &mut writes, false);
                    for (name, _) in writes {
                        own.insert(name.to_lowercase());
                    }
                    the_nested_writes_into_declared_locals(
                        &method.body,
                        &method.declarations.locals,
                        &mut own,
                    );
                    let mut reads = TheReads::default();
                    the_reads_of_a_level(&method.body, &mut reads);
                    the_warnings_of_the_reads_of_a_scope(
                        &reads,
                        &mut own,
                        Some(&mut *globals),
                        &method.declarations.globals,
                        false,
                        warnings,
                        dialect,
                    );
                }
                for accessor in accessors {
                    for (body, is_the_setter) in [
                        (accessor.getter.as_ref(), false),
                        (accessor.setter.as_ref(), true),
                    ] {
                        let Some(body) = body else { continue };
                        let mut own = TheNames::new();
                        for parameter in &accessor.parameters {
                            own.insert(parameter.name.to_lowercase());
                        }
                        // The `this` of a getter is the value that it was
                        // called on, and it is not a variable.
                        //
                        // Measured on the binary of v2.0.19: the
                        // `this` of a getter is not warned about.
                        own.insert("this".to_string());
                        // The setter takes the value that is written after the
                        // parameters of the property, and the name of it is
                        // "value".
                        //
                        // Measured on the binary of v2.0.19: the
                        // value of the setter is a parameter of it, and the v2
                        // does not warn about it.
                        if is_the_setter {
                            own.insert("value".to_string());
                        }
                        let mut writes = Vec::new();
                        the_writes_of_a_level(&body.body, &mut writes, false);
                        for (name, _) in writes {
                            own.insert(name.to_lowercase());
                        }
                        the_nested_writes_into_declared_locals(
                            &body.body,
                            &body.declarations.locals,
                            &mut own,
                        );
                        let mut reads = TheReads::default();
                        the_reads_of_a_level(&body.body, &mut reads);
                        the_warnings_of_the_reads_of_a_scope(
                            &reads,
                            &mut own,
                            Some(&mut *globals),
                            &body.declarations.globals,
                            false,
                            warnings,
                            dialect,
                        );
                    }
                }
                for class in nested {
                    if let Node::ClassDef(..) = class {
                        the_warnings_of_the_reads_of_the_script(
                            core::slice::from_ref(class),
                            globals,
                            warnings,
                            dialect,
                        );
                    }
                }
            }
            _ => {
                // The body of the script.
                let mut reads = TheReads::default();
                the_reads_of_a_level(core::slice::from_ref(statement), &mut reads);
                the_warnings_of_the_reads_of_a_scope(&reads, globals, None, &empty, true, warnings, dialect);
            }
        }
    }
}

/// The warnings of the reads of a scope.
///
/// The scope is the script itself, a function, a method or the body of a
/// class. The names of the script are the globals, and the scope of a function
/// does not see the names of another function.
fn the_warnings_of_the_reads_of_a_scope(
    reads: &TheReads,
    own: &mut TheNames,
    mut globals: Option<&mut TheNames>,
    declared_global: &BTreeSet<String>,
    the_script: bool,
    warnings: &mut Vec<Warning>,
    dialect: &dyn Dialect,
) {
    // The names that a reference writes are the names that the scope
    // writes: the call that takes the reference may write into the
    // variable, and the tree does not warn about a variable that it
    // writes.
    //
    // Measured on the binary of AutoHotkey v2.0.33: the `Give(&y)` of a
    // script is not warned about, and neither is the
    // `VarSetStrCapacity(&y, 10)` of a function of it.
    for reference in &reads.references {
        let key = reference.to_lowercase();
        match globals.as_deref_mut() {
            Some(globals) if the_script || declared_global.contains(&key) => {
                globals.insert(key);
            }
            _ => {
                own.insert(key);
            }
        }
    }
    for (name, line) in &reads.names {
        let key = name.to_lowercase();
        if own.contains(&key) {
            continue;
        }
        if key == "unset"
            || key == "a_args"
            || dialect.carries_variable_at_run_time(name)
            // A built-in function is a value held by the dialect, and not a
            // variable the script forgot to assign. Check the active dialect's
            // own builtins rather than hardcoding v2's table.
            || crate::builtins::the_builtin_in_the_dialect(dialect, &key).is_some()
            // The extensions of the dialects add built-in variables that the
            // table of the v2 does not carry: `A_HotIf` and the two hook
            // variables of the v2.1, and the names of KeySharp. They are
            // values that the dialect holds, and not variables that the
            // script forgot to assign.
            || dialect.carries_the_variable_of_the_extension(name)
            // Built-in classes (`Object`, `Array`, `String`, `Func`, `ComObjArray`,
            // `VarRef`, `Gui`, ...) are read-only values of the dialect in v2, not
            // variables that the script forgot to assign.
            || (!dialect.is_the_v1() && crate::classes::is_a_name_of_a_class(name))
            || dialect.carries_the_class_of_the_extension(name)
            // Built-in v2.1 struct classes (`Struct`, `Int32`, `UInt32`, ...) and
            // `Module` are carried by the dialect as well.
            || (dialect.the_struct_keyword_is_known()
                && (crate::structs::is_a_struct_class_name(name)
                    || name.eq_ignore_ascii_case("module")))
            // The v1 has built-in variables of its own that the table of the
            // v2 does not carry: `A_DefaultGui`, `A_ExitReason`, `A_OSType`,
            // `A_ThisLabel` and the rest. They are values of the v1, and the
            // v1 reads them at the run and not at the load -- but the script
            // may turn the warning on with `#Warn VarUnset`, and the name of
            // a built-in variable is not a variable that has no value. The
            // four names that the v1 spells without the prefix -- the
            // `Clipboard`, the `ComSpec`, the `ErrorLevel` and the
            // `ProgramFiles` -- are values of it too.
            || (dialect.is_the_v1() && crate::v1::answers_with_the_value(name))
        {
            continue;
        }
        // Measured on the binary of AutoHotkey v2.0.19: the name
        // that the script has seen is a global one.
        if let Some(globals) = globals.as_deref_mut()
            && globals.contains(&key) {
                continue;
            }
        // A dotted reference (`Mod.Member` or `WebView2.BOUNDS_MODE`) reads a
        // member of its leading module/class/variable, not an unset local.
        if let Some((head, _)) = key.split_once('.')
            && (own.contains(head)
                || globals.as_deref().is_some_and(|g| g.contains(head))
                || crate::modules::carries(head)
                || (!dialect.is_the_v1() && crate::classes::is_a_name_of_a_class(head))
                || dialect.carries_the_class_of_the_extension(head)
                || (dialect.the_struct_keyword_is_known()
                    && (crate::structs::is_a_struct_class_name(head)
                        || head.eq_ignore_ascii_case("module"))))
        {
            continue;
        }
        // Measured on the binary of AutoHotkey v2.0.19: the name
        // that a function declares global is a global one.
        let is_global = the_script || declared_global.contains(&key);
        let message = if is_global {
            format!(
                "This global variable appears to never be assigned a value.\n     Specifically: {name}"
            )
        } else {
            format!(
                "This local variable appears to never be assigned a value.\n     Specifically: {name}"
            )
        };
        // The name is seen now, and the scope that sees it is the scope of it.
        match globals.as_deref_mut() {
            Some(globals) if is_global => globals.insert(key),
            _ => own.insert(key),
        };
        warnings.push(Warning {
            line: *line,
            message,
        });
    }
}

/// The warning of the class that a variable overwrites.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text of
/// it is "Class may be overwritten." and the name of the class, and it is
/// given at the line of the write that overwrites it.
pub fn the_warnings_of_the_classes_that_are_overwritten(statements: &[Node]) -> Vec<Warning> {
    let mut classes = BTreeSet::new();
    the_classes_of_the_script(statements, &mut classes);
    let mut warnings = Vec::new();
    let mut writes = Vec::new();
    the_class_overwrite_writes(statements, &mut writes);
    for (name, line) in writes {
        if !classes.contains(&name.to_lowercase()) {
            continue;
        }
        warnings.push(Warning {
            line,
            message: format!("Class may be overwritten.\n     Specifically: {name}"),
        });
    }
    warnings
}

/// Collect writes that can overwrite a top-level class name (skipping writes
/// shadowed by an explicit `local`, `static`, or parameter declaration,
/// measured on AutoHotkey v1.1.37.02).
fn the_class_overwrite_writes(statements: &[Node], writes: &mut Vec<(String, u32)>) {
    let mut direct = Vec::new();
    the_writes_of_a_level(statements, &mut direct, false);
    writes.extend(direct);
    the_nested_class_overwrite_writes(statements, writes);
}

fn the_nested_class_overwrite_writes(statements: &[Node], writes: &mut Vec<(String, u32)>) {
    for statement in statements {
        match statement {
            Node::FunctionDef(func_def) => {
                let mut inner = Vec::new();
                the_class_overwrite_writes(&func_def.body, &mut inner);
                for (name, line) in inner {
                    let key = name.to_lowercase();
                    let shadowed = func_def
                        .declarations
                        .locals
                        .iter()
                        .chain(func_def.declarations.statics.iter())
                        .any(|d| d.to_lowercase() == key)
                        || func_def
                            .parameters
                            .iter()
                            .any(|p| p.name.to_lowercase() == key);
                    if !shadowed {
                        writes.push((name, line));
                    }
                }
            }
            Node::ClassDef(class_def) => {
                for method in &class_def.methods {
                    let mut inner = Vec::new();
                    the_class_overwrite_writes(&method.body, &mut inner);
                    for (name, line) in inner {
                        let key = name.to_lowercase();
                        let shadowed = method
                            .declarations
                            .locals
                            .iter()
                            .chain(method.declarations.statics.iter())
                            .any(|d| d.to_lowercase() == key)
                            || method
                                .parameters
                                .iter()
                                .any(|p| p.name.to_lowercase() == key);
                        if !shadowed {
                            writes.push((name, line));
                        }
                    }
                }
                the_class_overwrite_writes(&class_def.nested, writes);
            }
            _ => {
                for body in the_bodies_of_the_level(statement) {
                    the_nested_class_overwrite_writes(body, writes);
                }
            }
        }
    }
}

/// The names of the variables of the script.
///
/// The names that the script writes at its level are the variables of the
/// script, and in v2/v2.1 the classes of the script are variables too
/// (measured on v1.1.37.02 vs v2.0.33: `LocalSameAsGlobal` warns for class
/// names in v2 but not in v1).
fn the_globals_of_the_script(statements: &[Node], include_classes: bool) -> BTreeSet<String> {
    let mut globals = BTreeSet::new();
    let mut writes = Vec::new();
    the_writes_of_a_level(statements, &mut writes, false);
    for (name, _line) in writes {
        globals.insert(name.to_lowercase());
    }
    let mut classes = BTreeSet::new();
    the_classes_of_the_script(statements, &mut classes);
    if include_classes {
        for name in classes {
            globals.insert(name);
        }
    } else {
        // Measured on v1.1.37.02: `LocalSameAsGlobal` does not warn for class
        // names even when assigned at top level (`MyCls := 5`).
        for name in classes {
            globals.remove(&name);
        }
    }
    globals
}

/// The names of the classes of the script.
fn the_classes_of_the_script(statements: &[Node], classes: &mut BTreeSet<String>) {
    for statement in statements {
        if let Node::ClassDef(class_def) = statement {
            classes.insert(class_def.name.to_lowercase());
        }
        for body in the_bodies_of_the_level(statement) {
            the_classes_of_the_script(body, classes);
        }
    }
}

/// Record writes performed inside nested functions and lambdas that target
/// variables declared `local` in the enclosing function (and not shadowed by
/// the nested function's own parameters or declarations).
fn the_nested_writes_into_declared_locals(
    statements: &[Node],
    declared_locals: &BTreeSet<String>,
    own: &mut TheNames,
) {
    if declared_locals.is_empty() {
        return;
    }
    for statement in statements {
        match statement {
            Node::FunctionDef(func_def) => {
                let mut inner_writes = Vec::new();
                the_writes_of_a_level(&func_def.body, &mut inner_writes, true);
                for (name, _) in inner_writes {
                    let key = name.to_lowercase();
                    if declared_locals.contains(&key)
                        && !func_def.declarations.locals.contains(&key)
                        && !func_def.declarations.statics.contains(&key)
                        && !func_def.declarations.globals.contains(&key)
                        && !func_def
                            .parameters
                            .iter()
                            .any(|p| p.name.eq_ignore_ascii_case(&key))
                    {
                        own.insert(key);
                    }
                }
            }
            other => {
                for body in the_bodies_of_the_level(other) {
                    the_nested_writes_into_declared_locals(body, declared_locals, own);
                }
            }
        }
    }
}

/// The names written directly in a function or method body (excluding nested
/// functions and classes), used to compute v2 implicit local variables.
pub(crate) fn the_written_names_of_a_body(body: &[Node]) -> Vec<String> {
    let mut writes: Vec<(String, u32)> = Vec::new();
    the_writes_of_a_level(body, &mut writes, false);
    writes.into_iter().map(|(name, _)| name).collect()
}

/// The names that the level writes, and the lines of the writes.
///
/// The names that a function writes are the locals of it, and the walk does
/// not go into the functions when the names that are wanted are the variables
/// of the script.
fn the_writes_of_a_level(statements: &[Node], writes: &mut Vec<(String, u32)>, deep: bool) {
    for statement in statements {
        match statement {
            Node::Assign {
                name, value, line, ..
            } => {
                writes.push((name.clone(), *line));
                the_writes_of_an_expression(value, writes);
            }
            Node::LegacyAssign { name, line, .. } => writes.push((name.clone(), *line)),
            Node::Declare { names, line, .. } => {
                for declared in names {
                    if let Some(value) = &declared.value {
                        writes.push((declared.name.clone(), *line));
                        the_writes_of_an_expression(value, writes);
                    }
                }
            }
            Node::For(for_node) => {
                for name in &for_node.variables {
                    writes.push((name.clone(), for_node.line));
                }
                the_writes_of_an_expression(&for_node.source, writes);
                if let Some(until) = &for_node.until {
                    the_writes_of_an_expression(until, writes);
                }
            }
            Node::LegacyCall {
                name,
                parameters,
                line,
            } if name.eq_ignore_ascii_case("VarSet") => {
                // The `VarSet` of the v1 writes the variable of its first
                // parameter, and the parameter is a text.
                if let Some(crate::ast::LegacyParameter::Text(text)) = parameters.first()
                    && !text.contains('%') {
                        writes.push((text.clone(), *line));
                    }
            }
            // The variable of a catch is written by the catch, and it is not
            // a variable that the script reads and never writes.
            //
            // Measured on the binary of v2.0.19: a script that
            // reads the value a `catch as error` holds is not warned about.
            // The tree warned about it.
            Node::Try(try_node) => {
                for catch in &try_node.catches {
                    if let Some(variable) = &catch.variable {
                        writes.push((variable.clone(), try_node.line));
                    }
                }
            }
            // The variable of a reference is written by the call that takes
            // it: the call may write into it, and the tree does not warn
            // about a variable that the script never writes.
            //
            // Measured on the binary of AutoHotkey v2.0.33: the
            // `Give(&y)` of a script is not warned about, and neither is
            // the `VarSetStrCapacity(&y, 10)` of a function of it.
            Node::Call { arguments, .. } | Node::New { arguments, .. } => {
                for argument in arguments {
                    the_writes_of_an_expression(argument, writes);
                }
            }
            Node::If { branches, .. } => {
                for branch in branches {
                    the_writes_of_an_expression(&branch.condition, writes);
                    for item in &branch.tail {
                        the_writes_of_an_expression(item, writes);
                    }
                }
            }
            Node::While(while_node) => {
                the_writes_of_an_expression(&while_node.condition, writes)
            }
            Node::Loop(loop_node) => {
                for argument in &loop_node.arguments {
                    the_writes_of_an_expression(argument, writes);
                }
                if let Some(until) = &loop_node.until {
                    the_writes_of_an_expression(until, writes);
                }
            }
            Node::Switch { subject, cases, .. } => {
                if let Some(subject) = subject {
                    the_writes_of_an_expression(subject, writes);
                }
                for case in cases {
                    for value in &case.values {
                        the_writes_of_an_expression(value, writes);
                    }
                }
            }
            Node::Return { value, .. } | Node::Throw { value, .. } => {
                if let Some(value) = value {
                    the_writes_of_an_expression(value, writes);
                }
            }
            Node::Expression { value, .. } | Node::LegacyExpression { value, .. } => {
                the_writes_of_an_expression(value, writes);
            }
            Node::MethodCall {
                target, arguments, ..
            }
            | Node::CallValue {
                target, arguments, ..
            }
            | Node::ConcatCall {
                target, arguments, ..
            } => {
                the_writes_of_an_expression(target, writes);
                for argument in arguments {
                    the_writes_of_an_expression(argument, writes);
                }
            }
            Node::MethodCallByKey {
                target,
                key,
                arguments,
                ..
            } => {
                the_writes_of_an_expression(target, writes);
                the_writes_of_an_expression(key, writes);
                for argument in arguments {
                    the_writes_of_an_expression(argument, writes);
                }
            }
            Node::AssignProperty { target, value, .. } => {
                the_writes_of_an_expression(target, writes);
                the_writes_of_an_expression(value, writes);
            }
            Node::AssignIndex {
                target,
                index,
                also,
                value,
                ..
            } => {
                the_writes_of_an_expression(target, writes);
                the_writes_of_an_expression(index, writes);
                for item in also {
                    the_writes_of_an_expression(item, writes);
                }
                the_writes_of_an_expression(value, writes);
            }
            Node::AssignCall { call, value, .. } => {
                the_writes_of_an_expression(call, writes);
                the_writes_of_an_expression(value, writes);
            }
            Node::Group { items, .. } | Node::Legacy { items, .. } => {
                for item in items {
                    the_writes_of_an_expression(item, writes);
                }
            }
            Node::Unary { .. }
            | Node::Binary { .. }
            | Node::Ternary { .. }
            | Node::CallDynamic { .. } => {
                the_writes_of_an_expression(statement, writes);
            }
            _ => {}
        }
        let bodies = if deep {
            the_bodies_of(statement)
        } else {
            the_bodies_of_the_level(statement)
        };
        for body in bodies {
            the_writes_of_a_level(body, writes, deep);
        }
    }
}

/// The names written inside an expression: nested assignments (`if !(x := ...)`),
/// VarRef arguments (`&x` and `&x := 0`), and compound sub-expressions.
fn the_writes_of_an_expression(node: &Node, writes: &mut Vec<(String, u32)>) {
    match node {
        Node::Assign {
            name, value, line, ..
        } => {
            writes.push((name.clone(), *line));
            the_writes_of_an_expression(value, writes);
        }
        Node::Unary {
            op: UnaryOp::Address,
            operand,
            line,
        } => match operand.as_ref() {
            Node::Var { name, .. } => writes.push((name.clone(), *line)),
            Node::Assign { name, value, .. } => {
                writes.push((name.clone(), *line));
                the_writes_of_an_expression(value, writes);
            }
            other => the_writes_of_an_expression(other, writes),
        },
        Node::Unary {
            op: UnaryOp::PreIncrement
                | UnaryOp::PreDecrement
                | UnaryOp::PostIncrement
                | UnaryOp::PostDecrement,
            operand,
            line,
        } => {
            if let Node::Var { name, .. } = operand.as_ref() {
                writes.push((name.clone(), *line));
            }
            the_writes_of_an_expression(operand, writes);
        }
        Node::Unary { operand, .. } => the_writes_of_an_expression(operand, writes),
        Node::Binary { left, right, .. } => {
            the_writes_of_an_expression(left, writes);
            the_writes_of_an_expression(right, writes);
        }
        Node::Ternary {
            condition,
            then,
            otherwise,
            ..
        } => {
            the_writes_of_an_expression(condition, writes);
            the_writes_of_an_expression(then, writes);
            the_writes_of_an_expression(otherwise, writes);
        }
        Node::Group { items, .. } | Node::Legacy { items, .. } => {
            for item in items {
                the_writes_of_an_expression(item, writes);
            }
        }
        Node::Call { arguments, .. }
        | Node::New { arguments, .. }
        | Node::CallDynamic { arguments, .. } => {
            for argument in arguments {
                the_writes_of_an_expression(argument, writes);
            }
        }
        Node::CallValue {
            target, arguments, ..
        }
        | Node::ConcatCall {
            target, arguments, ..
        }
        | Node::MethodCall {
            target, arguments, ..
        } => {
            the_writes_of_an_expression(target, writes);
            for argument in arguments {
                the_writes_of_an_expression(argument, writes);
            }
        }
        Node::MethodCallByKey {
            target,
            key,
            arguments,
            ..
        } => {
            the_writes_of_an_expression(target, writes);
            the_writes_of_an_expression(key, writes);
            for argument in arguments {
                the_writes_of_an_expression(argument, writes);
            }
        }
        Node::Index { target, index, .. } => {
            the_writes_of_an_expression(target, writes);
            the_writes_of_an_expression(index, writes);
        }
        Node::Property { target, .. } => the_writes_of_an_expression(target, writes),
        Node::Maybe { value, .. } | Node::Spread { value, .. } => {
            the_writes_of_an_expression(value, writes);
        }
        Node::ArrayLiteral { items, .. } => {
            for item in items.iter().flatten() {
                the_writes_of_an_expression(item, writes);
            }
        }
        Node::ObjectLiteral { items, .. } => {
            for item in items {
                match item {
                    crate::ast::ObjectItem::Property(_, value)
                    | crate::ast::ObjectItem::Value(value) => {
                        the_writes_of_an_expression(value, writes);
                    }
                    crate::ast::ObjectItem::LegacyKey(key, value) => {
                        the_writes_of_an_expression(key, writes);
                        the_writes_of_an_expression(value, writes);
                    }
                }
            }
        }
        Node::AssignProperty { target, value, .. } => {
            the_writes_of_an_expression(target, writes);
            the_writes_of_an_expression(value, writes);
        }
        Node::AssignIndex {
            target,
            index,
            also,
            value,
            ..
        } => {
            the_writes_of_an_expression(target, writes);
            the_writes_of_an_expression(index, writes);
            for item in also {
                the_writes_of_an_expression(item, writes);
            }
            the_writes_of_an_expression(value, writes);
        }
        Node::AssignCall { call, value, .. } => {
            the_writes_of_an_expression(call, writes);
            the_writes_of_an_expression(value, writes);
        }
        Node::AssignDynamic { value, .. } => the_writes_of_an_expression(value, writes),
        _ => {}
    }
}

/// The bodies of a statement, without the bodies of the functions.
///
/// The functions of the script have a scope of their own, and the variables
/// that they write are the locals of them.
fn the_bodies_of_the_level(statement: &Node) -> Vec<&[Node]> {
    match statement {
        Node::Block { body, .. } => vec![body],
        Node::If {
            branches,
            otherwise,
            ..
        } => {
            let mut bodies: Vec<&[Node]> = branches
                .iter()
                .map(|branch| branch.body.as_slice())
                .collect();
            bodies.push(otherwise);
            bodies
        }
        Node::Switch { cases, .. } => cases.iter().map(|case| case.body.as_slice()).collect(),
        Node::While(while_node) => the_bodies_of_a_loop(&while_node.body, &while_node.otherwise),
        Node::Loop(loop_node) => the_bodies_of_a_loop(&loop_node.body, &loop_node.otherwise),
        Node::For(for_node) => the_bodies_of_a_loop(&for_node.body, &for_node.otherwise),
        Node::Try(try_node) => {
            let mut bodies: Vec<&[Node]> =
                vec![&try_node.body, &try_node.otherwise, &try_node.finally];
            bodies.extend(try_node.catches.iter().map(|catch| catch.body.as_slice()));
            bodies
        }
        Node::LegacyIf(legacy_if) => vec![&legacy_if.body, &legacy_if.otherwise],
        Node::HotkeyDefinition { body, .. } => vec![body],
        _ => Vec::new(),
    }
}

/// The names of the functions and of the classes that the script defines.///
/// A function and a class are names that a script reads as values --
/// `OnError(Handler)` hands the function over, and `Handler()` and
/// `Store()` are the call of one -- and they are not variables, so the read
/// of one is not the read of a variable that has no value.
///
/// The names are collected before the reads are checked, and the walk goes
/// into the bodies of the functions and of the classes, because a function
/// that a scope holds is a name of that scope. A name that is collected here
/// only stops a warning; it never makes one.
fn the_function_and_class_names(statements: &[Node], names: &mut TheNames) {
    for statement in statements {
        match statement {
            Node::FunctionDef(func_def) => {
                names.insert(func_def.name.to_lowercase());
            }
            Node::ClassDef(class_def) => {
                names.insert(class_def.name.to_lowercase());
            }
            Node::Directive { name, argument, .. } if name.eq_ignore_ascii_case("import") => {
                the_names_of_an_import(argument, names);
            }
            _ => {}
        }
        for body in the_bodies_of(statement) {
            the_function_and_class_names(body, names);
        }
    }
}

/// Record variables declared `global` (or written in assume-global scopes)
/// inside functions, methods, and property accessors so reads of those globals
/// in other functions do not trigger false-positive `VarUnset` warnings.
fn the_global_writes_of_nested_scopes(statements: &[Node], globals: &mut TheNames) {
    let record_scope = |parameters: &[crate::ast::Parameter],
                        body: &[Node],
                        declarations: &crate::ast::Declarations,
                        globals: &mut TheNames| {
        if declarations.globals.is_empty() && !declarations.assume_global {
            return;
        }
        let mut writes = Vec::new();
        the_writes_of_a_level(body, &mut writes, false);
        for (name, _) in writes {
            let key = name.to_lowercase();
            let is_global = declarations.globals.contains(&key)
                || (declarations.assume_global
                    && !declarations.locals.contains(&key)
                    && !declarations.statics.contains(&key)
                    && !parameters
                        .iter()
                        .any(|p| p.name.eq_ignore_ascii_case(&key)));
            if is_global {
                globals.insert(key);
            }
        }
    };
    for statement in statements {
        match statement {
            Node::FunctionDef(func_def) => {
                record_scope(
                    &func_def.parameters,
                    &func_def.body,
                    &func_def.declarations,
                    globals,
                );
                the_global_writes_of_nested_scopes(&func_def.body, globals);
            }
            Node::ClassDef(class_def) => {
                let crate::ast::ClassDefNode {
                    methods,
                    accessors,
                    nested,
                    ..
                } = class_def.as_ref();
                for method in methods {
                    record_scope(&method.parameters, &method.body, &method.declarations, globals);
                    the_global_writes_of_nested_scopes(&method.body, globals);
                }
                for accessor in accessors {
                    for body in [accessor.getter.as_ref(), accessor.setter.as_ref()]
                        .into_iter()
                        .flatten()
                    {
                        record_scope(&accessor.parameters, &body.body, &body.declarations, globals);
                        the_global_writes_of_nested_scopes(&body.body, globals);
                    }
                }
                the_global_writes_of_nested_scopes(nested, globals);
            }
            other => {
                for body in the_bodies_of_the_level(other) {
                    the_global_writes_of_nested_scopes(body, globals);
                }
            }
        }
    }
}

/// The names bound by a v2.1 `#Import` directive (the module binding itself
/// plus any explicitly imported names/aliases inside `{ ... }`).
fn the_names_of_an_import(argument: &str, names: &mut TheNames) {
    let text = argument.trim();
    let header = text.split('{').next().unwrap_or_default().trim();
    let words: Vec<&str> = header.split_whitespace().collect();
    let first = if words
        .first()
        .is_some_and(|word| word.eq_ignore_ascii_case("export"))
    {
        1
    } else {
        0
    };
    if let Some(spec) = words.get(first) {
        let spec = spec.trim_matches(['"', '\'']);
        if !spec.is_empty() {
            let mut binding = crate::modules::the_name_of_a_module(spec).to_lowercase();
            if let Some(at) = words.iter().position(|w| w.eq_ignore_ascii_case("as"))
                && let Some(alias) = words.get(at + 1)
            {
                binding = alias.to_lowercase();
            }
            if !binding.is_empty() {
                names.insert(binding);
            }
        }
    }
    if let Some(open) = text.find('{') {
        let list = text[open + 1..].trim_end_matches('}').trim();
        for item in list.split(',') {
            let item = item.trim();
            if item.is_empty() || item == "*" {
                continue;
            }
            let parts: Vec<&str> = item.split_whitespace().collect();
            let bound = if let Some(at) = parts.iter().position(|w| w.eq_ignore_ascii_case("as")) {
                parts.get(at + 1).copied().unwrap_or_default()
            } else {
                parts.first().copied().unwrap_or_default()
            };
            if !bound.is_empty() {
                names.insert(bound.to_lowercase());
            }
        }
    }
}

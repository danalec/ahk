use super::*;

/// The type of a value.
///
/// AutoHotkey v2 has four of them, and every value carries the tag of
/// the one it is. The tag is what the diagnostics name, so the name
/// here and the name in the message are the same word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeName {
    /// Text.
    String,
    /// A whole number.
    Integer,
    /// A number with a point.
    Float,
    /// An object: a class instance, an array, a map.
    Object,
    /// A reference to a variable: `&x`.
    ///
    /// v2 names the kind a VarRef, and it is a value of its own: the
    /// operations that want a number or a text say that they got one.
    VarRef,
    /// A number: what the maths wants.
    ///
    /// No value carries this tag -- a whole number is an Integer and a
    /// number with a point is a Float -- but a parameter that wants a
    /// number names it in the message that says it got something else.
    Number,
    /// A class: what the `is` operator wants.
    ///
    /// The value of a class is an object of the tree, and the tag is
    /// what the message about the `is` operator names.
    Class,
    /// A value of COM.
    ///
    /// The tree carries none, and the name is here for the message of
    /// the dialect: "Parameter #1 of ComObjValue requires a ComValue,
    /// but received a VarRef.".
    ComValue,
}

impl TypeName {
    /// The name, the way the diagnostics spell it.
    ///
    /// The names are the ones of v2: a value carries the tag of its
    /// kind, and the tag is the word the diagnostics use.
    pub fn name(self) -> &'static str {
        match self {
            TypeName::String => "String",
            TypeName::Integer => "Integer",
            TypeName::Float => "Float",
            TypeName::Object => "Object",
            TypeName::VarRef => "VarRef",
            TypeName::Number => "Number",
            TypeName::Class => "Class",
            TypeName::ComValue => "ComValue",
        }
    }

    /// The name in lower case.
    ///
    /// v2 spells the kind of a value in two ways: the message about a
    /// built-in says "an Integer", and the message about a parameter of
    /// a function of the script says "an integer".
    pub fn lowercase(self) -> &'static str {
        match self {
            TypeName::String => "string",
            TypeName::Integer => "integer",
            TypeName::Float => "float",
            TypeName::Object => "object",
            TypeName::VarRef => "varref",
            TypeName::Number => "number",
            TypeName::Class => "class",
            TypeName::ComValue => "comvalue",
        }
    }

    /// The letter that goes with the name: "a string", "an integer".
    pub fn article(self) -> &'static str {
        match self {
            TypeName::Integer | TypeName::Object => "n",
            _ => "",
        }
    }

    /// The type as a sentence says it: "an integer".
    pub fn phrase(self) -> String {
        format!("a{} {}", self.article(), self.name())
    }
}

/// The message v2 gives when a value of the wrong type arrives.
///
/// The template is the one in the binary: "Expected a%s %s but got a%s
/// %s.". The two letters are the articles, and the article of an
/// integer or of an object is an "n".
pub fn expected_type(expected: TypeName, got: TypeName) -> String {
    format!(
        "Expected a{} {} but got a{} {}.",
        expected.article(),
        expected.name(),
        got.article(),
        got.name()
    )
}

/// Ensure runtime failures from fast-path builtin calls carry the builtin's `What`.
pub(super) fn with_builtin_what(failure: RuntimeFailure, what: &str) -> RuntimeFailure {
    match failure {
        RuntimeFailure::Error(error) => RuntimeFailure::Detailed(
            error,
            Detail {
                what: what.to_string(),
                extra: String::new(),
            },
        ),
        RuntimeFailure::Detailed(error, mut detail) => {
            if detail.what.is_empty() {
                detail.what = what.to_string();
            }
            RuntimeFailure::Detailed(error, detail)
        }
        other => other,
    }
}

/// The message v2 gives when a value of the wrong kind arrives.
///
/// The kind of the value that arrived is the name of its class: "an
/// Object", "an Array", "a Map", "a Func", "a Thing".
pub fn expected_the_kind(expected: TypeName, got: &str) -> String {
    format!(
        "Expected a{} {} but got a{} {}.",
        expected.article(),
        expected.name(),
        the_article_of(got),
        got
    )
}

/// The message v2 gives when the class of a value is not the one wanted.
///
/// The kind of the value is the name of its class: "Expected an Array but
/// got a Prototype.". The article follows the first letter of the name.
pub fn expected_the_class(expected: &str, got: &str) -> String {
    format!(
        "Expected a{} {} but got a{} {}.",
        the_article_of(expected),
        expected,
        the_article_of(got),
        got
    )
}

/// The article that goes with the name of a kind: "an Object", "a String".
pub(super) fn the_article_of(name: &str) -> &'static str {
    match name.chars().next() {
        Some(first) if "AEIOU".contains(first.to_ascii_uppercase()) => "n",
        _ => "",
    }
}

/// The number that a text holds when it is a hexadecimal number.
///
/// Measured on the binary of v2.0.19: a text of the form
/// "0x1F" -- with an optional sign, either case of the prefix, and the
/// spaces around it -- is a number: "0x1" + 0 is 1, "0X1F" + 0 is 31,
/// "-0x10" + 0 is -16, " 0x10 " + 0 is 16 and `~"0x1"` is -2. A text that
/// says "0x" and no digit, or that holds a character which is not a
/// hexadecimal one, is not a number: "0x" + 0 and "0xzz" + 0 are the
/// "Expected a Number but got a String." of the other strings.
pub(crate) fn the_hexadecimal_of_a_text(text: &str) -> Option<i64> {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let digits = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    // A value that does not fit in the sixty-four bits is the largest one:
    // measured on the binary of v2.0.19, "0x7FFFFFFFFFFFFFFF"
    // plus zero is 9223372036854775807.
    let magnitude = u64::from_str_radix(digits, 16).unwrap_or(u64::MAX);
    let value = if magnitude > i64::MAX as u64 {
        i64::MAX
    } else {
        magnitude as i64
    };
    Some(if negative { -value } else { value })
}

/// The number that a text holds at its front.
///
/// Measured on the binary of v2.0.19: "20x" is 20, "x20" is
/// 0, " 30 " is 30, "1.9" is 1, "1e3" is 1000, "1,5" is 1 and "+7" is 7.
pub(crate) fn the_number_of_the_text(text: &str) -> f64 {
    let text = text.trim();
    let bytes = text.as_bytes();
    let mut end = 0;
    if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
        end += 1;
    }
    let mut digits = 0;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
        digits += 1;
    }
    if end < bytes.len() && bytes[end] == b'.' {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    // The exponent: "1e3" is a thousand.
    if end < bytes.len() && (bytes[end] == b'e' || bytes[end] == b'E') {
        let mut next = end + 1;
        if next < bytes.len() && (bytes[next] == b'+' || bytes[next] == b'-') {
            next += 1;
        }
        let mut exponent = 0;
        while next < bytes.len() && bytes[next].is_ascii_digit() {
            next += 1;
            exponent += 1;
        }
        if exponent > 0 {
            end = next;
        }
    }
    text[..end].parse::<f64>().unwrap_or(0.0)
}

/// The capacity of a text, the way the allocator of the binary answers.
///
/// Measured on the binary of v2.0.19: the capacity of the
/// string of a variable is a number of the allocator -- 3, 7, 63, and the
/// length of the text itself for a longer one.
pub(super) fn the_capacity_of_a_text(text: &str) -> i64 {
    let length = text.chars().count() as i64;
    if length == 0 {
        0
    } else if length <= 3 {
        3
    } else if length <= 7 {
        7
    } else if length <= 63 {
        63
    } else {
        length + 1
    }
}

/// Whether a node is the `unset` keyword.
///
/// Measured on the binary of v2.0.19: `u := unset` takes the
/// value of the variable away. The lexer of the tree has no token for the
/// keyword yet, so the name arrives as a variable of the script; the name
/// is the keyword here, because a script of v2 cannot have a variable of
/// that name: it is a keyword of the dialect.
pub(super) fn the_node_is_unset(node: &Node) -> bool {
    match node {
        Node::Unset { .. } => true,
        Node::Var { name, .. } => name.eq_ignore_ascii_case("unset"),
        _ => false,
    }
}

/// The line of a call, when the node is one: the call of a function or of a
/// built-in, the call of a method, and the call of the value an expression
/// answers.
///
/// The line is the one the failure of a value that was not returned names.
pub(super) fn the_line_of_a_call(node: &Node) -> Option<u32> {
    match node {
        Node::Call { line, .. } | Node::MethodCall { line, .. } | Node::CallValue { line, .. } => {
            Some(*line)
        }
        _ => None,
    }
}

/// Whether the node is a list of the v1 that holds nothing.
///
/// Measured on the binary of v1.1.37.02: the list that holds nothing -- the
/// `()` and the `(())` that wraps one -- is the operand that is not there of
/// the operation that holds it, and the operand that comes after it still
/// runs. A list that holds an item that is not there is not one of these: the
/// `(1,,2)` and the `((),)` stop the line at once.
pub(super) fn the_list_of_the_v1_holds_nothing(node: &Node) -> bool {
    match node {
        Node::Group { items, .. } => {
            items.is_empty()
                || (items.len() == 1 && the_list_of_the_v1_holds_nothing(&items[0]))
        }
        _ => false,
    }
}

/// Whether the item of a list of the v1 is not there.
///
/// Measured on the binary of v1.1.37.02: the item that is not there keeps
/// its place in the list of the v1, and a list that holds nothing is the
/// item that is not there when it is an item of another list -- the
/// `((), F())` runs `F()` and stops the line, as the `(, F())` does.
pub(super) fn the_item_of_the_v1_is_not_there(node: &Node) -> bool {
    match node {
        Node::Empty { .. } => true,
        Node::Group { .. } => the_list_of_the_v1_holds_nothing(node),
        _ => false,
    }
}

/// The bodies of a statement, without the bodies of the functions and of the
/// classes: the variables of a function are its own.
pub(super) fn the_bodies_of_a_statement_of_the_v1(statement: &Node) -> Vec<&[Node]> {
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
        Node::While(w) => match &w.otherwise {
            Some(otherwise) => vec![&w.body, otherwise.as_slice()],
            None => vec![&w.body],
        },
        Node::Loop(l) => match &l.otherwise {
            Some(otherwise) => vec![&l.body, otherwise.as_slice()],
            None => vec![&l.body],
        },
        Node::For(f) => match &f.otherwise {
            Some(otherwise) => vec![&f.body, otherwise.as_slice()],
            None => vec![&f.body],
        },
        Node::Try(t) => {
            let mut bodies: Vec<&[Node]> = vec![&t.body, &t.otherwise, &t.finally];
            bodies.extend(t.catches.iter().map(|catch| catch.body.as_slice()));
            bodies
        }
        Node::LegacyIf(li) => vec![&li.body, &li.otherwise],
        Node::HotkeyDefinition { body, .. } => vec![body],
        _ => Vec::new(),
    }
}

/// Whether the parameter of that place of that command of the v1 is the name
/// of a variable of the caller: the `Variable` that the command reads and the
/// `Output` that it writes.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text of such a
/// parameter is a name of the table of the variables of the function, and the
/// v1 refuses the script when the text is not a name -- the `StringLen, n,
/// abc x5 def` is "The following variable name contains an illegal character".
/// The text of a parameter that is not one of them is not a name: the
/// `MsgBox, x5` does not make `x5` a variable of the function.
pub(super) fn the_parameter_of_the_v1_is_the_name_of_a_variable(name: &str, index: usize) -> bool {
    crate::v1::BUILTINS
        .iter()
        .find(|builtin| builtin.name.eq_ignore_ascii_case(name))
        .and_then(|builtin| builtin.parameters.get(index))
        .is_some_and(|parameter| {
            matches!(
                parameter,
                crate::builtins::Parameter::Variable | crate::builtins::Parameter::Output
            )
        })
}

/// The names of the variables that the parameters of a command of the v1
/// name.
pub(super) fn the_names_of_the_variables_of_the_parameters_of_the_v1(
    statement: &Node,
    names: &mut BTreeSet<String>,
) {
    match statement {
        Node::LegacyCall {
            name, parameters, ..
        } => {
            for (index, parameter) in parameters.iter().enumerate() {
                if let crate::ast::LegacyParameter::Text(text) = parameter
                    && the_parameter_of_the_v1_is_the_name_of_a_variable(name, index)
                {
                    names.insert(the_key_of(text));
                }
            }
        }
        Node::LegacyIf(li) => {
            for (index, text) in li.parameters.iter().enumerate() {
                if the_parameter_of_the_v1_is_the_name_of_a_variable(&li.name, index) {
                    names.insert(the_key_of(text));
                }
            }
        }
        _ => {}
    }
}

/// The names that the level reads, and the names that the levels inside it
/// read.
pub(super) fn the_names_that_the_level_reads(statements: &[Node], names: &mut BTreeSet<String>) {
    for statement in statements {
        for name in crate::warnings::the_names_that_a_node_reads(statement) {
            names.insert(the_key_of(&name));
        }
        the_names_of_the_variables_of_the_parameters_of_the_v1(statement, names);
        for body in the_bodies_of_a_statement_of_the_v1(statement) {
            the_names_that_the_level_reads(body, names);
        }
    }
}

/// The names that the body of a function holds in its table of variables:
/// the names it reads and the names it writes, anywhere in the body.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the table is made when
/// the script loads, so a name that a line reads that never runs is in it
/// too, and a name that is only called as a function (`x5()`) and a name
/// that is only inside the text of an expression (`"%x5%"`) are not.
pub(super) fn the_names_of_the_body_of_the_v1(body: &[Node]) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    for name in crate::warnings::the_written_names_of_a_body(body) {
        names.insert(the_key_of(&name));
    }
    the_names_that_the_level_reads(body, &mut names);
    names
}

/// Whether an operator compares two values.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// value of a comparison is materialized twice by the v1, and a variable
/// that has no value is warned about once for each of them. The value of
/// a sum, of a concatenation and of a condition is materialized once.
pub(super) fn the_operator_is_a_comparison(op: &BinaryOp) -> bool {
    matches!(
        op,
        BinaryOp::Equal
            | BinaryOp::NotEqual
            | BinaryOp::StrictEqual
            | BinaryOp::StrictNotEqual
            | BinaryOp::Less
            | BinaryOp::Greater
            | BinaryOp::LessEqual
            | BinaryOp::GreaterEqual
    )
}

/// The message v2 gives when a maths operation gets something that is
/// not a number.
///
/// The template is the one in the binary: "Expected a%s %s but got a%s
/// %s.". A number is not one of the kinds a value carries: it is what
/// the operation wants, and the value it got is one of them.
pub fn expected_number(value: &Value) -> String {
    format!("Expected a Number but got {}.", the_kind_of(value))
}

/// The message v2 gives when a built-in gets a value of the wrong type.
///
/// The template is the one in the binary: "Parameter #%i of %s requires
/// a%s %s, but received a%s %s.". The type that was wanted and the type
/// that arrived are both named.
pub fn requires(index: usize, name: &str, wants: TypeName, value: &Value) -> String {
    format!(
        "Parameter #{index} of {name} requires a{} {}, but received {}.",
        wants.article(),
        wants.name(),
        the_kind_of(value)
    )
}

/// The message v2 gives when the body of a function checks the kind of a
/// value.
///
/// The template is the one of the binary: "Expected a%s %s but got a%s
/// %s.". The kind that was wanted is named as it is, and the kind that
/// arrived is the name of the class of the value: "Expected an Object
/// but got an empty string.".
pub fn expects_a_kind(kind: TypeName, value: &Value) -> String {
    format!(
        "Expected a{} {} but got {}.",
        kind.article(),
        kind.name(),
        the_kind_of(value)
    )
}

/// Whether a value is the kind that a parameter declares.
///
/// The dialect converts the value to the kind that the parameter
/// declares: a parameter that wants a text takes a number, and one that
/// wants a number takes a text that holds one.
pub fn accepts(kind: TypeName, value: &Value) -> bool {
    match kind {
        TypeName::String => matches!(value, Value::Text(_) | Value::Int(_) | Value::Float(_)),
        TypeName::Number | TypeName::Integer => value.to_number_strict().is_ok(),
        TypeName::Object => matches!(value, Value::Object(_)),
        // Measured on the binary of v2.0.19: a parameter that
        // the table declares as a value of the kind `VarRef` takes a
        // reference and nothing else -- `MonitorGet(1, 9)` is "Parameter #2
        // of MonitorGet requires a VarRef, but received an Integer.".
        TypeName::VarRef => matches!(value, Value::Reference(_)),
        // The values of the COM are the objects of the class `ComValue` (and its
        // subclasses `ComObjArray` and `ComValueRef`), and nothing else is one.
        TypeName::ComValue => matches!(
            value,
            Value::Object(object)
                if matches!(
                    object.borrow().class.as_str(),
                    "comvalue" | "comobjarray" | "comvalueref"
                )
        ),
        _ => true,
    }
}

/// Whether a value is the kind that the body of a function checks.
///
/// The check is the kind of the value itself: a number is not a text.
pub fn is_of_the_kind(kind: TypeName, value: &Value) -> bool {
    match kind {
        TypeName::String => matches!(value, Value::Text(_)),
        TypeName::Object => matches!(value, Value::Object(_)),
        _ => true,
    }
}

/// The kind of a value, as the message of a built-in names it.
///
/// A text is a String, and an empty one is an empty string; a number is
/// an Integer or a Float; an object is an Object; a reference is a
/// VarRef.
pub fn the_kind_of(value: &Value) -> String {
    match value {
        Value::Text(text) if text.is_empty() => "an empty string".to_string(),
        other => {
            let kind = other.the_kind();
            format!("a{} {}", the_article_of(&kind), kind)
        }
    }
}

/// The message v2 gives for a parameter that has no value.
///
/// A parameter that is an alias of a variable of the caller says that
/// it is the parameter that has no value, and not the variable.
pub fn unassigned_parameter() -> String {
    "This parameter has not been assigned a value.".to_string()
}

/// The mark of a value that has no value of its own.
///
/// The dialect has no value that means "nothing", and the tree carries the
/// mark of it: a list of one number, and the number is zero. The mark is not
/// a value that a script can hold, and the place of an array that has no
/// value of its own carries it.
pub(crate) fn the_mark_of_a_value_without_one() -> Value {
    Value::List(vec![Value::Int(0)])
}

/// Whether a value is the mark of a value that has no value of its own.
pub(crate) fn is_a_value_without_one(value: &Value) -> bool {
    matches!(value, Value::List(items) if items.len() == 1 && items[0] == Value::Int(0))
}

/// The message v2 gives for a parameter that cannot be used.
pub fn invalid_parameter(index: usize, name: &str) -> String {
    format!("Parameter #{index} of {name} is invalid.")
}

/// The message v2 gives when a parameter wants a reference and gets
/// something else.
///
/// The wording is the one of the handler that raises it: the built-in
/// that writes the pieces of a path says "a variable reference" and the
/// one that writes the place of the pointer says "a VarRef".
///
/// Measured on the binary of v2.0.19: the message ends
/// with the kind of the value, and the value that was there is in the
/// `Extra` of the failure, and not in the message. The kind is the name
/// of the class of the value: "an Integer", "an Array", "an empty
/// string".
pub fn wants_a_reference(index: usize, name: &str, wants: &str, value: &Value) -> String {
    format!(
        "Parameter #{index} of {name} requires {wants}, but received {}.",
        the_kind_of(value)
    )
}

/// The boolean of a directive that takes one: `#SuspendExempt [OnOff]`.
///
/// Measured on the binary of v2.0.19: `#SuspendExempt`,
/// `#SuspendExempt True` and `#SuspendExempt 1` all turn it on,
/// `#SuspendExempt False` and `#SuspendExempt 0` turn it off, and a word that
/// is none of them is the load failure "Parameter #1 invalid." with the whole
/// line in the `Specifically:`.
pub(super) fn the_condition_of_a_hotif(
    argument: &str,
    dialect: &'static dyn crate::dialect::Dialect,
) -> Result<Option<Condition>, ()> {
    let text = argument.trim();
    if text.is_empty() {
        return Ok(None);
    }
    // The window forms with a literal title, and the call of a function
    // with no arguments, are read first: they are the shapes the tree
    // keeps as a condition of their own.
    if let Some(open) = text.find('(') {
        let name = text[..open].trim().to_lowercase();
        if let Some(close) = text.rfind(')')
            && close > open {
                let inside = text[open + 1..close].trim();
                if inside.is_empty() {
                    if !name.is_empty()
                        && name
                            .chars()
                            .all(|letter| letter.is_alphanumeric() || letter == '_')
                    {
                        return Ok(Some(Condition::Function(name)));
                    }
                } else if let Some(title) = inside
                    .strip_prefix('"')
                    .and_then(|rest| rest.strip_suffix('"'))
                    && !title.contains('"') {
                        let condition = match name.as_str() {
                            "winactive" => Some(Condition::WindowActive(title.into())),
                            "winexist" => Some(Condition::WindowExists(title.into())),
                            "winnotactive" => Some(Condition::WindowNotActive(title.into())),
                            "winnotexist" => Some(Condition::WindowNotExist(title.into())),
                            _ => None,
                        };
                        if let Some(condition) = condition {
                            return Ok(Some(condition));
                        }
                    }
            }
    }
    // Every other shape is an expression: it is evaluated when the hotkey
    // is pressed, and the hotkey runs when the answer is true.
    match crate::parser::parse_the_expression(text, dialect) {
        Ok(node) => Ok(Some(Condition::Expression {
            node,
            text: text.to_string(),
        })),
        Err(_) => Err(()),
    }
}

/// The condition of a `#If` or a `#IfWinActive` of the v1.
///
/// The `#If` takes an expression, the same forms as the `#HotIf` of the
/// v2. The `#IfWinActive` takes the title of the window as its first
/// field, the way the legacy commands do; an empty title clears the
/// condition.
pub(super) fn the_condition_of_a_v1_if(
    name: &str,
    argument: &str,
    dialect: &'static dyn crate::dialect::Dialect,
) -> Result<Option<Condition>, ()> {
    match name {
        "if" => the_condition_of_a_hotif(argument, dialect),
        "ifwinactive" => {
            let title = argument.split(',').next().unwrap_or("").trim();
            let title = title.trim_matches('"');
            if title.is_empty() {
                return Ok(None);
            }
            Ok(Some(Condition::WindowActive(title.into())))
        }
        _ => Ok(None),
    }
}
/// Whether the word of a directive of the targets turns its flag on.
///
/// Measured on the binary of the v2-H: `On` and `1` turn it on -- the case
/// of the word does not matter -- and any other word, a second word and no
/// word at all turn it off.
pub(super) fn the_word_of_a_directive_of_the_targets(argument: &str) -> bool {
    let word = argument.trim();
    word.eq_ignore_ascii_case("on") || word == "1"
}

/// The directives of the targets that the statements carry.
///
/// The walk goes through every body that a statement may hold -- a block, a
/// branch of an `if`, a case of a `switch`, the body of a loop, the blocks of
/// a `try`, the body of a function, of a method, of a getter, of a setter and
/// of a hotkey, and the class that a class holds -- because the fork reads
/// them all when it loads the script. The answer is the line, whether the
/// directive is the one of the window, and the word of it.
pub(super) fn the_directives_of_the_targets_of(statements: &[Node], found: &mut Vec<(u32, bool, bool)>) {
    for statement in statements {
        match statement {
            Node::Directive {
                name,
                argument,
                line,
            } => {
                let is_the_window = if name.eq_ignore_ascii_case("targetwindowerror") {
                    true
                } else if name.eq_ignore_ascii_case("targetcontrolerror") {
                    false
                } else {
                    continue;
                };
                found.push((
                    *line,
                    is_the_window,
                    the_word_of_a_directive_of_the_targets(argument),
                ));
            }
            Node::Block { body, .. } | Node::HotkeyDefinition { body, .. } => {
                the_directives_of_the_targets_of(body, found)
            }
            Node::FunctionDef(fd) => the_directives_of_the_targets_of(&fd.body, found),
            Node::If {
                branches,
                otherwise,
                ..
            } => {
                for branch in branches {
                    the_directives_of_the_targets_of(&branch.body, found);
                }
                the_directives_of_the_targets_of(otherwise, found);
            }
            Node::Switch { cases, .. } => {
                for case in cases {
                    the_directives_of_the_targets_of(&case.body, found);
                }
            }
            Node::While(w) => {
                the_directives_of_the_targets_of(&w.body, found);
                if let Some(otherwise) = &w.otherwise {
                    the_directives_of_the_targets_of(otherwise, found);
                }
            }
            Node::Loop(l) => {
                the_directives_of_the_targets_of(&l.body, found);
                if let Some(otherwise) = &l.otherwise {
                    the_directives_of_the_targets_of(otherwise, found);
                }
            }
            Node::For(f) => {
                the_directives_of_the_targets_of(&f.body, found);
                if let Some(otherwise) = &f.otherwise {
                    the_directives_of_the_targets_of(otherwise, found);
                }
            }
            Node::Try(t) => {
                the_directives_of_the_targets_of(&t.body, found);
                for catch in &t.catches {
                    the_directives_of_the_targets_of(&catch.body, found);
                }
                the_directives_of_the_targets_of(&t.otherwise, found);
                the_directives_of_the_targets_of(&t.finally, found);
            }
            Node::ClassDef(cd) => {
                for method in &cd.methods {
                    the_directives_of_the_targets_of(&method.body, found);
                }
                for accessor in &cd.accessors {
                    if let Some(getter) = &accessor.getter {
                        the_directives_of_the_targets_of(&getter.body, found);
                    }
                    if let Some(setter) = &accessor.setter {
                        the_directives_of_the_targets_of(&setter.body, found);
                    }
                }
                the_directives_of_the_targets_of(&cd.nested, found);
            }
            Node::LegacyIf(li) => {
                the_directives_of_the_targets_of(&li.body, found);
                the_directives_of_the_targets_of(&li.otherwise, found);
            }
            Node::Return { tail, .. } => the_directives_of_the_targets_of(tail, found),
            _ => {}
        }
    }
}

pub(super) fn the_boolean_of_a_directive(argument: &str) -> Option<bool> {
    let argument = argument.trim();
    if argument.is_empty() {
        return Some(true);
    }
    match argument.to_ascii_lowercase().as_str() {
        "true" | "on" | "1" => Some(true),
        "false" | "off" | "0" => Some(false),
        _ => None,
    }
}

/// The number that the argument of a diretiva carries.
///
/// The argument that is not a number is refused with "Parameter #1
/// invalid.", which is the word of the binary.
pub(super) fn the_number_of_a_directive(
    argument: &str,
    name: &str,
    line: u32,
) -> Result<f64, RuntimeFailure> {
    let argument = argument.trim();
    // The v1 writes the comma of the command: the `#MaxThreads, 255`.
    let argument = argument.strip_prefix(',').unwrap_or(argument).trim();
    match argument.parse::<f64>() {
        Ok(number) => Ok(number),
        Err(_) => Err(RuntimeFailure::Error(RuntimeError {
            message: format!("Parameter #1 of {name} is invalid."),
            line,
        })),
    }
}

/// The reason the runtime refuses the directive of this name, when it does.
///
/// The directive is answered at the run, and the reason is the one of the
/// category of the directive: the hotkeys, the memory limits, the comment
/// flags. A directive that the runtime carries answers with `None`.
///
/// The surface asks this question, and the answer is the one that the run
/// gives: the table of the names and the run are the same truth.
pub fn refusal_of_directive(_name: &str) -> Option<&'static str> {
    // Every directive the surface names is carried by the run: the includes
    // are resolved by the runner before the language reads the script, and
    // `#DllLoad` preloads the library. None is refused for lack of a machine.
    None
}

/// The name of a file: the part of the path after the last separator.
///
/// The separator is the slash of a Linux path and the backslash of a
/// Windows one: a script may carry either.
pub(super) fn the_name_of(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(at) => &path[at + 1..],
        None => path,
    }
}

/// The folder a file is in: the part of the path before the last
/// separator.
pub(super) fn the_folder_of(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(at) => &path[..at],
        None => "",
    }
}

/// Whether a path is an absolute one.
///
/// Measured on the binaries of v1.1.37.02, v2.0.33 and v2.1-alpha.39: the path
/// of a turn of a loop of the files is the whole path of the file when the
/// pattern of the loop is absolute, and the path that is relative to the
/// folder the script runs in when it is not. A path of Windows is absolute
/// when it carries the drive of it -- the "C:\" of "C:\probe\*.txt" -- or when
/// it is a path of the network -- the "\\server\share" -- and a path that
/// begins with a slash is the absolute one of a machine that is not Windows.
pub(super) fn the_path_is_absolute(path: &str) -> bool {
    let letters: Vec<char> = path.chars().take(2).collect();
    (letters.len() == 2 && letters[0].is_ascii_alphabetic() && letters[1] == ':')
        || path.starts_with("\\\\")
        || path.starts_with('/')
}

/// The separator that joins a folder and a path that carries none of its own:
/// the one of the path when it carries one, and the one of the folder when it
/// does not.
pub(super) fn the_separator_of(path: &str, folder: &str) -> char {
    if path.contains('\\') || folder.contains('\\') {
        '\\'
    } else {
        '/'
    }
}

/// The path of a file that is relative to the folder that the script runs in.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the path
/// of a file of the loop of the v1 is the one that is relative to the folder
/// that the script runs in: the "a.txt" of the folder itself, and the
/// "sub/d.txt" of a folder of it.
pub(super) fn the_path_that_is_relative_to(file: &str, folder: &str) -> String {
    if folder.is_empty() {
        return file.to_string();
    }
    let Some(rest) = file.strip_prefix(folder) else {
        return file.to_string();
    };
    if !folder.ends_with(['/', '\\']) && !rest.is_empty() && !rest.starts_with(['/', '\\']) {
        return file.to_string();
    }
    rest.trim_start_matches(['/', '\\']).to_string()
}

/// The extension of a file: the part of the name after the last dot.
///
/// A dot that opens the name is not one: a file that begins with a dot
/// has no extension.
pub(super) fn the_extension_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(at) if at > 0 => &name[at + 1..],
        _ => "",
    }
}

/// The letter of the mode of the loop of the files that the mode does not
/// carry.
///
/// Measured on the binary of AutoHotkey v2.0.19 and on the
/// binary of AutoHotkey v1.1.37.02: the mode is a set of
/// letters -- the "R" walks into the folders, the "D" and the "K" give the
/// folders, the "F" and the "V" give the files -- and the spaces and the tabs
/// between them are ignored. The letter "A" is not one of them, and a number
/// is not one either.
pub(super) fn the_letter_that_the_mode_does_not_carry(mode: &str) -> Option<char> {
    mode.chars().find(|letter| {
        !matches!(
            letter,
            'R' | 'r' | 'D' | 'd' | 'F' | 'f' | 'V' | 'v' | 'K' | 'k' | ' ' | '\t'
        )
    })
}

/// The key the base of an object lives under.
///
/// The base is not a property of the object: v2 does not see it, and the
/// tree keeps it out of the way of the properties of the script. The key
/// has a space in it, so that a script cannot reach it by name.
pub(crate) const BASE: &str = "object base";

/// The class of the descriptor of a property.
///
/// The descriptor of v2 is an object with the members `Value`, `Get`,
/// `Set` and `Call`. The tree keeps the descriptor under a class of its
/// own, so that the read, the write and the call of the property know
/// that it is a descriptor and not a value.
pub(crate) const DESCRIPTOR: &str = "property descriptor";

/// The class that has the method a reference points at.
///
/// The key has a space in it, so that a script cannot reach it by name.
pub(crate) const METHOD_CLASS: &str = "method class";

/// The name of the method a reference points at.
pub(crate) const METHOD_NAME: &str = "method name";

/// Whether a method reference points at a static method rather than an instance method.
pub(crate) const METHOD_IS_STATIC: &str = "method is static";

/// The object that a function is bound to.
///
/// The key has a space in it, so that a script cannot reach it by name.
pub(crate) const BOUND: &str = "bound object";

/// What a function that is bound to an object calls.
///
/// The value is the name of a method of the object, or the function that is
/// bound. The key has a space in it, so that a script cannot reach it by
/// name.
pub(crate) const BOUND_TARGET: &str = "bound target";

/// The arguments a function was bound with, when there is more than one.
///
/// `Bind` keeps the place of an argument the call left out: the call of
/// the bound value fills those places with the arguments it is given,
/// in the order of them (`DllCall.Bind("SetWindowLongPtr", "ptr",, ...)`).
pub(crate) const BOUND_ARGS: &str = "bound arguments";

/// The name under which the runtime keeps a closure.
///
/// The name of a closure of v2 is empty, and the name the runtime keeps it
/// under is not one a script can reach.
pub(crate) const CLOSURE: &str = "function closure";

/// The flags of the parameters of a function, for the `IsOptional` and the
/// `IsByRef` of v2.
///
/// Measured on the binary of v2.0.19: `f.IsOptional(2)` is one
/// for the `b?` of `f(a, b?)` and zero for the `a`; a parameter that carries
/// a default is optional too, and `IsByRef(1)` is one for the `&x` of the
/// definition. The flags of a method start with the `this` that the
/// reference takes as its first parameter. The value is a list of numbers:
/// the bit 0 is the ByRef marker and the bit 1 the optional one.
pub(crate) const PARAMETERS: &str = "parameter flags";

/// The value that answers for a property or an item that an object does not
/// have: the `DefineDefault` of the AHK_H. The key begins with the mark of
/// the hidden properties, so the enumeration does not show it.
pub(crate) const THE_DEFAULT_OF_AN_OBJECT: &str = "\u{1}default value";

/// The flags of the parameters of a function, as the list the `Func` keeps.
pub(super) fn the_flags_of_the_parameters(parameters: &[crate::ast::Parameter], this: bool) -> Value {
    let mut flags: Vec<Value> = Vec::new();
    if this {
        flags.push(Value::Int(0));
    }
    flags.extend(parameters.iter().map(|parameter| {
        Value::Int((parameter.by_ref as i64) | (((!parameter.is_required()) as i64) << 1))
    }));
    Value::List(flags)
}

/// The key the name of a class lives under.
///
/// v2 does not show the name of a class: a class value has no property
/// named `Name`, and a prototype has none either. The tree keeps the name
/// out of the way of the properties of the script. The key has a space in
/// it, so that a script cannot reach it by name.
pub(crate) const CLASS_NAME: &str = "class name";

/// Where a variable lives.
///
/// The scopes of the script are a stack: the global one is under the
/// ones of the functions. A reference says which one it points at.
/// A scope of the runtime: the names of a function.
///
/// The table is shared: a function that is written inside another one
/// closes over the scope of the one around it, and the write of the
/// closure is seen by the scope it closes over.
/// A cell of the script that is shared across threads with the std, and
/// single-threaded without it.
///
/// With the std the cell is a reentrant lock: the script holds a borrow of
/// an object while it calls a function that borrows the same object again,
/// and the borrow of the same thread must not deadlock on itself. Another
/// thread waits until the cell is free. Without the std there are no
/// threads, and the cell is the `Rc<RefCell>` whose borrow is the one the
/// code already keeps.
#[cfg(feature = "std")]
pub struct SharedCell<T>(std::sync::Arc<ReentrantInner<T>>);
#[cfg(not(feature = "std"))]
pub struct SharedCell<T>(alloc::rc::Rc<core::cell::RefCell<T>>);

#[cfg(feature = "std")]
pub(super) static SHARED_CELL_MULTITHREADED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
#[cfg(feature = "std")]
pub(super) static SINGLE_THREAD_OWNER: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// Flip [`SharedCell`] from its atomic-free single-thread fast path into
/// reentrant multi-thread locking before spawning worker / AHK_H threads.
pub fn enable_shared_cell_multithreading() {
    #[cfg(feature = "std")]
    {
        let _ = SINGLE_THREAD_OWNER.compare_exchange(
            0,
            current_fast_thread_id(),
            std::sync::atomic::Ordering::SeqCst,
            std::sync::atomic::Ordering::SeqCst,
        );
        SHARED_CELL_MULTITHREADED.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(feature = "std")]
pub(super) struct WaitBucket {
    pub(super) mutex: std::sync::Mutex<()>,
    pub(super) ready: std::sync::Condvar,
}

#[cfg(feature = "std")]
#[inline]
pub(super) fn wait_bucket_for(addr: usize) -> &'static WaitBucket {
    static WAIT_TABLE: std::sync::OnceLock<[WaitBucket; 64]> = std::sync::OnceLock::new();
    let table = WAIT_TABLE.get_or_init(|| {
        core::array::from_fn(|_| WaitBucket {
            mutex: std::sync::Mutex::new(()),
            ready: std::sync::Condvar::new(),
        })
    });
    &table[(addr >> 6) & 63]
}

#[cfg(feature = "std")]
pub(super) fn current_fast_thread_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    std::thread_local! {
        static THIS_ID: u64 = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    }
    THIS_ID.with(|id| *id)
}

#[cfg(feature = "std")]
pub(super) struct ReentrantInner<T> {
    pub(super) data: core::cell::UnsafeCell<T>,
    pub(super) owner: std::sync::atomic::AtomicU64,
    /// Borrow state for the owning thread: `0` = unlocked, `> 0` = active shared
    /// readers, `-1` = active exclusive writer.
    pub(super) borrow_state: core::sync::atomic::AtomicIsize,
    pub(super) waiters: std::sync::atomic::AtomicUsize,
}

// The lock keeps the threads apart, so the cell is shared across them.
#[cfg(feature = "std")]
unsafe impl<T: Send> Send for ReentrantInner<T> {}
#[cfg(feature = "std")]
unsafe impl<T: Send> Sync for ReentrantInner<T> {}

/// Shared reader guard of a [`SharedCell`].
#[cfg(feature = "std")]
pub struct SharedGuard<'a, T> {
    pub(super) inner: &'a ReentrantInner<T>,
    pub(super) _not_send: core::marker::PhantomData<*mut ()>,
}

#[cfg(feature = "std")]
impl<T> core::ops::Deref for SharedGuard<'_, T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        unsafe { &*self.inner.data.get() }
    }
}

#[cfg(feature = "std")]
impl<T> Drop for SharedGuard<'_, T> {
    #[inline]
    fn drop(&mut self) {
        use std::sync::atomic::Ordering;
        let multithreaded = SHARED_CELL_MULTITHREADED.load(Ordering::Acquire);
        let next = if !multithreaded {
            let next = self.inner.borrow_state.load(Ordering::Relaxed) - 1;
            self.inner.borrow_state.store(next, Ordering::Relaxed);
            next
        } else {
            self.inner.borrow_state.fetch_sub(1, Ordering::AcqRel) - 1
        };
        if next == 0 {
            let had_owner = self.inner.owner.load(Ordering::Acquire) != 0;
            if had_owner {
                self.inner.owner.store(0, Ordering::SeqCst);
            } else if multithreaded {
                std::sync::atomic::fence(Ordering::SeqCst);
            }
            if (had_owner || multithreaded)
                && self.inner.waiters.load(Ordering::SeqCst) != 0
            {
                let bucket = wait_bucket_for(self.inner as *const _ as usize);
                let _guard = bucket.mutex.lock().unwrap_or_else(|e| e.into_inner());
                bucket.ready.notify_all();
            }
        }
    }
}

/// Exclusive mutable guard of a [`SharedCell`].
#[cfg(feature = "std")]
pub struct SharedGuardMut<'a, T> {
    pub(super) inner: &'a ReentrantInner<T>,
    pub(super) _not_send: core::marker::PhantomData<*mut ()>,
}

#[cfg(feature = "std")]
impl<T> core::ops::Deref for SharedGuardMut<'_, T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        unsafe { &*self.inner.data.get() }
    }
}

#[cfg(feature = "std")]
impl<T> core::ops::DerefMut for SharedGuardMut<'_, T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.inner.data.get() }
    }
}

#[cfg(feature = "std")]
impl<T> Drop for SharedGuardMut<'_, T> {
    #[inline]
    fn drop(&mut self) {
        use std::sync::atomic::Ordering;
        let multithreaded = SHARED_CELL_MULTITHREADED.load(Ordering::Acquire);
        if !multithreaded {
            self.inner.borrow_state.store(0, Ordering::Relaxed);
            return;
        }
        self.inner.borrow_state.store(0, Ordering::Release);
        let had_owner = self.inner.owner.load(Ordering::Acquire) != 0;
        if had_owner {
            self.inner.owner.store(0, Ordering::SeqCst);
        } else {
            std::sync::atomic::fence(Ordering::SeqCst);
        }
        if self.inner.waiters.load(Ordering::SeqCst) != 0 {
            let bucket = wait_bucket_for(self.inner as *const _ as usize);
            let _guard = bucket.mutex.lock().unwrap_or_else(|e| e.into_inner());
            bucket.ready.notify_all();
        }
    }
}

/// The guard of a borrow of a shared cell.
#[cfg(feature = "std")]
pub type CellGuard<'a, T> = SharedGuard<'a, T>;
#[cfg(not(feature = "std"))]
pub type CellGuard<'a, T> = core::cell::Ref<'a, T>;
#[cfg(feature = "std")]
pub type CellGuardMut<'a, T> = SharedGuardMut<'a, T>;
#[cfg(not(feature = "std"))]
pub type CellGuardMut<'a, T> = core::cell::RefMut<'a, T>;

impl<T> SharedCell<T> {
    /// Make a shared cell of a value.
    pub fn new(value: T) -> Self {
        #[cfg(feature = "std")]
        return SharedCell(std::sync::Arc::new(ReentrantInner {
            data: core::cell::UnsafeCell::new(value),
            owner: std::sync::atomic::AtomicU64::new(0),
            borrow_state: core::sync::atomic::AtomicIsize::new(0),
            waiters: std::sync::atomic::AtomicUsize::new(0),
        }));
        #[cfg(not(feature = "std"))]
        return SharedCell(alloc::rc::Rc::new(core::cell::RefCell::new(value)));
    }

    /// Borrow the cell to read it.
    #[inline]
    pub fn borrow(&self) -> CellGuard<'_, T> {
        #[cfg(feature = "std")]
        return self.lock_shared();
        #[cfg(not(feature = "std"))]
        return self.0.borrow();
    }

    /// Borrow the cell to write it.
    #[inline]
    pub fn borrow_mut(&self) -> CellGuardMut<'_, T> {
        #[cfg(feature = "std")]
        return self.lock_mut();
        #[cfg(not(feature = "std"))]
        return self.0.borrow_mut();
    }

    /// Current strong reference count of the shared cell.
    #[inline]
    pub fn strong_count(this: &Self) -> usize {
        #[cfg(feature = "std")]
        return std::sync::Arc::strong_count(&this.0);
        #[cfg(not(feature = "std"))]
        return alloc::rc::Rc::strong_count(&this.0);
    }

    #[cfg(feature = "std")]
    #[inline(always)]
    pub(super) fn acquire_thread_ownership(&self) {
        use std::sync::atomic::Ordering;
        if !SHARED_CELL_MULTITHREADED.load(Ordering::Acquire) {
            return;
        }
        let me = current_fast_thread_id();
        let owner = self.0.owner.load(Ordering::Acquire);
        if owner == me {
            return;
        }
        if owner == 0
            && (self.0.borrow_state.load(Ordering::Acquire) == 0
                || me == SINGLE_THREAD_OWNER.load(Ordering::Acquire))
            && self
                .0
                .owner
                .compare_exchange(0, me, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        {
            return;
        }
        self.lock_slow(me);
    }

    #[cfg(feature = "std")]
    #[inline]
    pub(super) fn lock_shared(&self) -> SharedGuard<'_, T> {
        use std::sync::atomic::Ordering;
        if !SHARED_CELL_MULTITHREADED.load(Ordering::Acquire) {
            let state = self.0.borrow_state.load(Ordering::Relaxed);
            assert!(state >= 0, "SharedCell already mutably borrowed");
            self.0.borrow_state.store(state + 1, Ordering::Relaxed);
            return SharedGuard {
                inner: &self.0,
                _not_send: core::marker::PhantomData,
            };
        }
        self.acquire_thread_ownership();
        let state = self.0.borrow_state.load(Ordering::Acquire);
        assert!(state >= 0, "SharedCell already mutably borrowed");
        self.0.borrow_state.store(state + 1, Ordering::Release);
        SharedGuard {
            inner: &self.0,
            _not_send: core::marker::PhantomData,
        }
    }

    #[cfg(feature = "std")]
    #[inline]
    pub(super) fn lock_mut(&self) -> SharedGuardMut<'_, T> {
        use std::sync::atomic::Ordering;
        if !SHARED_CELL_MULTITHREADED.load(Ordering::Acquire) {
            let state = self.0.borrow_state.load(Ordering::Relaxed);
            assert!(state == 0, "SharedCell already borrowed");
            self.0.borrow_state.store(-1, Ordering::Relaxed);
            return SharedGuardMut {
                inner: &self.0,
                _not_send: core::marker::PhantomData,
            };
        }
        self.acquire_thread_ownership();
        let state = self.0.borrow_state.load(Ordering::Acquire);
        assert!(state == 0, "SharedCell already borrowed");
        self.0.borrow_state.store(-1, Ordering::Release);
        SharedGuardMut {
            inner: &self.0,
            _not_send: core::marker::PhantomData,
        }
    }

    #[cfg(feature = "std")]
    #[cold]
    pub(super) fn lock_slow(&self, me: u64) {
        use std::sync::atomic::Ordering;
        let bucket = wait_bucket_for(&*self.0 as *const _ as usize);
        let mut guard = bucket.mutex.lock().unwrap_or_else(|e| e.into_inner());
        self.0.waiters.fetch_add(1, Ordering::SeqCst);
        loop {
            if self.0.owner.load(Ordering::Acquire) == 0
                && (self.0.borrow_state.load(Ordering::Acquire) == 0
                    || me == SINGLE_THREAD_OWNER.load(Ordering::Acquire))
                && self
                    .0
                    .owner
                    .compare_exchange(0, me, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
            {
                self.0.waiters.fetch_sub(1, Ordering::SeqCst);
                drop(guard);
                return;
            }
            guard = bucket.ready.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Try the lock of the cell without waiting: for the writing of a cell
    /// that is already borrowed by another thread, the answer is none.
    #[cfg(feature = "std")]
    #[inline]
    pub(super) fn try_lock(&self) -> Option<SharedGuard<'_, T>> {
        use std::sync::atomic::Ordering;
        if !SHARED_CELL_MULTITHREADED.load(Ordering::Acquire) {
            let state = self.0.borrow_state.load(Ordering::Relaxed);
            if state < 0 {
                return None;
            }
            self.0.borrow_state.store(state + 1, Ordering::Relaxed);
            return Some(SharedGuard {
                inner: &self.0,
                _not_send: core::marker::PhantomData,
            });
        }
        let me = current_fast_thread_id();
        let owner = self.0.owner.load(Ordering::Acquire);
        if owner == me {
            let state = self.0.borrow_state.load(Ordering::Acquire);
            if state < 0 {
                return None;
            }
            self.0.borrow_state.store(state + 1, Ordering::Release);
            return Some(SharedGuard {
                inner: &self.0,
                _not_send: core::marker::PhantomData,
            });
        }
        if owner == 0
            && (self.0.borrow_state.load(Ordering::Acquire) == 0
                || me == SINGLE_THREAD_OWNER.load(Ordering::Acquire))
            && self
                .0
                .owner
                .compare_exchange(0, me, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        {
            let state = self.0.borrow_state.load(Ordering::Acquire);
            if state >= 0 {
                self.0.borrow_state.store(state + 1, Ordering::Release);
                return Some(SharedGuard {
                    inner: &self.0,
                    _not_send: core::marker::PhantomData,
                });
            }
            if state == 0 || me != SINGLE_THREAD_OWNER.load(Ordering::Acquire) {
                self.0.owner.store(0, Ordering::SeqCst);
                if self.0.waiters.load(Ordering::SeqCst) != 0 {
                    let bucket = wait_bucket_for(&*self.0 as *const _ as usize);
                    let _guard = bucket.mutex.lock().unwrap_or_else(|e| e.into_inner());
                    bucket.ready.notify_all();
                }
            }
        }
        None
    }

    /// Whether two cells are the same cell.
    pub(crate) fn ptr_eq(a: &Self, b: &Self) -> bool {
        #[cfg(feature = "std")]
        return std::sync::Arc::ptr_eq(&a.0, &b.0);
        #[cfg(not(feature = "std"))]
        return alloc::rc::Rc::ptr_eq(&a.0, &b.0);
    }

    /// Pointer identity of the underlying shared allocation, for cache keys.
    #[inline]
    pub(crate) fn identity(&self) -> usize {
        #[cfg(feature = "std")]
        return std::sync::Arc::as_ptr(&self.0) as usize;
        #[cfg(not(feature = "std"))]
        return alloc::rc::Rc::as_ptr(&self.0) as usize;
    }

    /// Exclusive mutable access to the inner value when this handle is the
    /// sole reference to the cell (used to clear and recycle call scopes).
    #[inline]
    pub(crate) fn get_mut_if_unique(&mut self) -> Option<&mut T> {
        #[cfg(feature = "std")]
        {
            let inner = std::sync::Arc::get_mut(&mut self.0)?;
            debug_assert_eq!(*inner.borrow_state.get_mut(), 0);
            Some(inner.data.get_mut())
        }
        #[cfg(not(feature = "std"))]
        {
            let cell = alloc::rc::Rc::get_mut(&mut self.0)?;
            Some(cell.get_mut())
        }
    }

    /// Create a non-owning weak handle to the shared cell.
    #[cfg_attr(not(feature = "std"), allow(dead_code))]
    pub(crate) fn downgrade(&self) -> WeakCell<T> {
        #[cfg(feature = "std")]
        return WeakCell {
            inner: std::sync::Arc::downgrade(&self.0),
        };
        #[cfg(not(feature = "std"))]
        return WeakCell {
            inner: alloc::rc::Rc::downgrade(&self.0),
        };
    }
}

/// Non-owning weak handle to a [`SharedCell`].
#[cfg_attr(not(feature = "std"), allow(dead_code))]
pub struct WeakCell<T> {
    #[cfg(feature = "std")]
    pub(super) inner: std::sync::Weak<ReentrantInner<T>>,
    #[cfg(not(feature = "std"))]
    pub(super) inner: alloc::rc::Weak<core::cell::RefCell<T>>,
}

impl<T> Clone for WeakCell<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

#[cfg_attr(not(feature = "std"), allow(dead_code))]
impl<T> WeakCell<T> {
    pub(crate) fn upgrade(&self) -> Option<SharedCell<T>> {
        self.inner.upgrade().map(SharedCell)
    }

    pub(crate) fn is_alive(&self) -> bool {
        self.inner.strong_count() > 0
    }

    pub(crate) fn ptr_eq(a: &Self, b: &Self) -> bool {
        #[cfg(feature = "std")]
        return std::sync::Weak::ptr_eq(&a.inner, &b.inner);
        #[cfg(not(feature = "std"))]
        return alloc::rc::Weak::ptr_eq(&a.inner, &b.inner);
    }
}

impl<T> Clone for SharedCell<T> {
    fn clone(&self) -> Self {
        SharedCell(self.0.clone())
    }
}

impl<T: PartialEq> PartialEq for SharedCell<T> {
    fn eq(&self, other: &Self) -> bool {
        // The same cell is equal to itself without the lock: the lock of
        // the two would be the same lock twice.
        if Self::ptr_eq(self, other) {
            return true;
        }
        *self.borrow() == *other.borrow()
    }
}

impl<T: core::fmt::Debug> core::fmt::Debug for SharedCell<T> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        #[cfg(feature = "std")]
        match self.try_lock() {
            Some(guard) => guard.fmt(formatter),
            None => formatter.write_str("SharedCell { locked }"),
        }
        #[cfg(not(feature = "std"))]
        match self.0.try_borrow() {
            Ok(guard) => guard.fmt(formatter),
            Err(_) => formatter.write_str("SharedCell { borrowed }"),
        }
    }
}

pub(super) const INLINE_TEXT_CAP: usize = 22;
pub(super) const INLINE_NON_ASCII_BIT: u8 = 0x80;
pub(super) const INLINE_LEN_MASK: u8 = 0x7F;

#[repr(C)]
pub(super) struct SharedStrHeader {
    #[cfg(feature = "std")]
    pub(super) count: std::sync::atomic::AtomicUsize,
    #[cfg(not(feature = "std"))]
    pub(super) count: core::cell::Cell<usize>,
    pub(super) len: usize,
    pub(super) cap: usize,
    #[cfg(feature = "std")]
    pub(super) ascii_state: std::sync::atomic::AtomicU8,
    #[cfg(not(feature = "std"))]
    pub(super) ascii_state: core::cell::Cell<u8>,
}

pub(super) struct SharedStr(core::ptr::NonNull<u8>);

#[cfg(feature = "std")]
unsafe impl Send for SharedStr {}
#[cfg(feature = "std")]
unsafe impl Sync for SharedStr {}

impl SharedStr {
    #[inline]
    pub(super) fn layout_for(cap: usize) -> core::alloc::Layout {
        let size = core::mem::size_of::<SharedStrHeader>()
            .checked_add(cap)
            .expect("string length overflow");
        core::alloc::Layout::from_size_align(size, core::mem::align_of::<SharedStrHeader>())
            .expect("string layout overflow")
    }

    pub(super) fn with_capacity(cap: usize, ascii_state: u8) -> Self {
        let layout = Self::layout_for(cap);
        // SAFETY: `size_of::<SharedStrHeader>() > 0` and alignment is valid.
        let raw = unsafe { alloc::alloc::alloc(layout) };
        let Some(ptr) = core::ptr::NonNull::new(raw) else {
            alloc::alloc::handle_alloc_error(layout);
        };
        unsafe {
            ptr.cast::<SharedStrHeader>().as_ptr().write(SharedStrHeader {
                #[cfg(feature = "std")]
                count: std::sync::atomic::AtomicUsize::new(1),
                #[cfg(not(feature = "std"))]
                count: core::cell::Cell::new(1),
                len: 0,
                cap,
                #[cfg(feature = "std")]
                ascii_state: std::sync::atomic::AtomicU8::new(ascii_state),
                #[cfg(not(feature = "std"))]
                ascii_state: core::cell::Cell::new(ascii_state),
            });
        }
        SharedStr(ptr)
    }

    pub(super) fn from_slice(s: &str) -> Self {
        let len = s.len();
        let shared = Self::with_capacity(len, 0);
        unsafe {
            (*shared.0.cast::<SharedStrHeader>().as_ptr()).len = len;
            core::ptr::copy_nonoverlapping(
                s.as_ptr(),
                shared.0.as_ptr().add(core::mem::size_of::<SharedStrHeader>()),
                len,
            );
        }
        shared
    }

    #[inline(always)]
    pub(super) fn is_unique(&self) -> bool {
        #[cfg(feature = "std")]
        unsafe {
            let header = self.0.cast::<SharedStrHeader>().as_ref();
            header.count.load(std::sync::atomic::Ordering::Acquire) == 1
        }
        #[cfg(not(feature = "std"))]
        unsafe {
            self.0.cast::<SharedStrHeader>().as_ref().count.get() == 1
        }
    }

    #[inline]
    pub(super) fn is_ascii_fast(&self) -> bool {
        let header = unsafe { self.0.cast::<SharedStrHeader>().as_ref() };
        #[cfg(feature = "std")]
        {
            use std::sync::atomic::Ordering;
            let state = header.ascii_state.load(Ordering::Relaxed);
            if state != 0 {
                return state == 1;
            }
            let ascii = self.as_str().is_ascii();
            header
                .ascii_state
                .store(if ascii { 1 } else { 2 }, Ordering::Relaxed);
            ascii
        }
        #[cfg(not(feature = "std"))]
        {
            let state = header.ascii_state.get();
            if state != 0 {
                return state == 1;
            }
            let ascii = self.as_str().is_ascii();
            header.ascii_state.set(if ascii { 1 } else { 2 });
            ascii
        }
    }

    #[inline(always)]
    pub(super) fn as_str(&self) -> &str {
        unsafe {
            let header = self.0.cast::<SharedStrHeader>().as_ref();
            let bytes = core::slice::from_raw_parts(
                self.0.as_ptr().add(core::mem::size_of::<SharedStrHeader>()),
                header.len,
            );
            core::str::from_utf8_unchecked(bytes)
        }
    }

    #[cold]
    pub(super) unsafe fn dealloc_ptr(ptr: core::ptr::NonNull<u8>, cap: usize) {
        let layout = Self::layout_for(cap);
        unsafe {
            alloc::alloc::dealloc(ptr.as_ptr(), layout);
        }
    }
}

impl Clone for SharedStr {
    #[inline]
    fn clone(&self) -> Self {
        #[cfg(feature = "std")]
        unsafe {
            let header = self.0.cast::<SharedStrHeader>().as_ref();
            use std::sync::atomic::Ordering;
            let old = header.count.fetch_add(1, Ordering::Relaxed);
            if old > isize::MAX as usize {
                std::process::abort();
            }
        }
        #[cfg(not(feature = "std"))]
        unsafe {
            let header = self.0.cast::<SharedStrHeader>().as_ref();
            header.count.set(header.count.get() + 1);
        }
        SharedStr(self.0)
    }
}

impl Drop for SharedStr {
    #[inline]
    fn drop(&mut self) {
        #[cfg(feature = "std")]
        unsafe {
            let header = self.0.cast::<SharedStrHeader>().as_ref();
            use std::sync::atomic::Ordering;
            if header.count.fetch_sub(1, Ordering::Release) != 1 {
                return;
            }
            std::sync::atomic::fence(Ordering::Acquire);
            Self::dealloc_ptr(self.0, header.cap);
        }
        #[cfg(not(feature = "std"))]
        unsafe {
            let header = self.0.cast::<SharedStrHeader>().as_ref();
            let c = header.count.get();
            if c > 1 {
                header.count.set(c - 1);
                return;
            }
            Self::dealloc_ptr(self.0, header.cap);
        }
    }
}

#[derive(Clone)]
pub(super) enum TextRepr {
    Inline {
        len: u8,
        bytes: [u8; INLINE_TEXT_CAP],
    },
    Shared(SharedStr),
}

/// Shared, copy-on-write text carried by [`Value::Text`] and string literals.
///
/// Short strings (`<= 22` bytes) live inline without touching the allocator;
/// longer strings share a reference-counted heap slice with geometric growth
/// for unique in-place concatenation and cached ASCII status.
#[derive(Clone)]
pub struct Text(TextRepr);

impl Text {
    /// An empty text, with no allocation.
    #[inline(always)]
    pub const fn new() -> Self {
        Text(TextRepr::Inline {
            len: 0,
            bytes: [0; INLINE_TEXT_CAP],
        })
    }

    /// Construct an inline text at compile time from a short string literal.
    #[inline(always)]
    pub const fn from_static_short(s: &'static str) -> Self {
        assert!(s.len() <= INLINE_TEXT_CAP);
        let src = s.as_bytes();
        let mut bytes = [0u8; INLINE_TEXT_CAP];
        let mut i = 0;
        let mut non_ascii = 0u8;
        while i < src.len() {
            bytes[i] = src[i];
            if src[i] >= 0x80 {
                non_ascii = INLINE_NON_ASCII_BIT;
            }
            i += 1;
        }
        Text(TextRepr::Inline {
            len: (src.len() as u8) | non_ascii,
            bytes,
        })
    }

    /// Construct a shared text from a string slice.
    #[inline]
    pub fn from_str_slice(s: &str) -> Self {
        let len = s.len();
        if len <= INLINE_TEXT_CAP {
            let mut bytes = [0u8; INLINE_TEXT_CAP];
            bytes[..len].copy_from_slice(s.as_bytes());
            let flag = if s.is_ascii() { 0 } else { INLINE_NON_ASCII_BIT };
            Text(TextRepr::Inline {
                len: (len as u8) | flag,
                bytes,
            })
        } else {
            Text(TextRepr::Shared(SharedStr::from_slice(s)))
        }
    }

    /// Whether the text is pure ASCII, using the cached flag when available.
    #[inline]
    pub fn is_ascii_fast(&self) -> bool {
        match &self.0 {
            TextRepr::Inline { len, .. } => (*len & INLINE_NON_ASCII_BIT) == 0,
            TextRepr::Shared(shared) => shared.is_ascii_fast(),
        }
    }

    /// Append `other` in place when this text holds the sole reference.
    pub(crate) fn push_str(&mut self, other: &str) {
        if other.is_empty() {
            return;
        }
        let add_len = other.len();
        match &mut self.0 {
            TextRepr::Inline { len, bytes } => {
                let cur_len = (*len & INLINE_LEN_MASK) as usize;
                let new_len = cur_len + add_len;
                if new_len <= INLINE_TEXT_CAP {
                    bytes[cur_len..new_len].copy_from_slice(other.as_bytes());
                    let non_ascii = (*len & INLINE_NON_ASCII_BIT)
                        | if other.is_ascii() {
                            0
                        } else {
                            INLINE_NON_ASCII_BIT
                        };
                    *len = (new_len as u8) | non_ascii;
                    return;
                }
                let new_cap = new_len.next_power_of_two().max(64);
                let cur_non_ascii = (*len & INLINE_NON_ASCII_BIT) != 0;
                let ascii_state = if !cur_non_ascii && other.is_ascii() {
                    1
                } else {
                    2
                };
                let shared = SharedStr::with_capacity(new_cap, ascii_state);
                unsafe {
                    let dst = shared.0.as_ptr().add(core::mem::size_of::<SharedStrHeader>());
                    core::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, cur_len);
                    core::ptr::copy_nonoverlapping(other.as_ptr(), dst.add(cur_len), add_len);
                    (*shared.0.cast::<SharedStrHeader>().as_ptr()).len = new_len;
                }
                self.0 = TextRepr::Shared(shared);
            }
            TextRepr::Shared(shared) => {
                if shared.is_unique() {
                    unsafe {
                        let hdr = shared.0.cast::<SharedStrHeader>().as_mut();
                        let cur_len = hdr.len;
                        let new_len = cur_len
                            .checked_add(add_len)
                            .expect("string length overflow");
                        if new_len > hdr.cap {
                            let old_cap = hdr.cap;
                            let new_cap = old_cap.saturating_mul(2).max(new_len).max(64);
                            let old_layout = SharedStr::layout_for(old_cap);
                            let new_layout = SharedStr::layout_for(new_cap);
                            let raw = alloc::alloc::realloc(
                                shared.0.as_ptr(),
                                old_layout,
                                new_layout.size(),
                            );
                            let Some(ptr) = core::ptr::NonNull::new(raw) else {
                                alloc::alloc::handle_alloc_error(new_layout);
                            };
                            shared.0 = ptr;
                            (*shared.0.cast::<SharedStrHeader>().as_ptr()).cap = new_cap;
                        }
                        let hdr = shared.0.cast::<SharedStrHeader>().as_mut();
                        let dst = shared.0.as_ptr().add(core::mem::size_of::<SharedStrHeader>());
                        core::ptr::copy_nonoverlapping(other.as_ptr(), dst.add(cur_len), add_len);
                        hdr.len = new_len;
                        #[cfg(feature = "std")]
                        {
                            let st = hdr.ascii_state.load(std::sync::atomic::Ordering::Relaxed);
                            if st == 1 && !other.is_ascii() {
                                hdr.ascii_state
                                    .store(2, std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                        #[cfg(not(feature = "std"))]
                        {
                            if hdr.ascii_state.get() == 1 && !other.is_ascii() {
                                hdr.ascii_state.set(2);
                            }
                        }
                    }
                    return;
                }
                let cur_str = shared.as_str();
                let cur_len = cur_str.len();
                let new_len = cur_len
                    .checked_add(add_len)
                    .expect("string length overflow");
                let new_cap = new_len.next_power_of_two().max(64);
                let new_shared = SharedStr::with_capacity(new_cap, 0);
                unsafe {
                    let dst = new_shared
                        .0
                        .as_ptr()
                        .add(core::mem::size_of::<SharedStrHeader>());
                    core::ptr::copy_nonoverlapping(cur_str.as_ptr(), dst, cur_len);
                    core::ptr::copy_nonoverlapping(other.as_ptr(), dst.add(cur_len), add_len);
                    (*new_shared.0.cast::<SharedStrHeader>().as_ptr()).len = new_len;
                }
                self.0 = TextRepr::Shared(new_shared);
            }
        }
    }

    /// View the text as a `&str`.
    #[inline(always)]
    pub fn as_str(&self) -> &str {
        match &self.0 {
            TextRepr::Inline { len, bytes } => {
                // SAFETY: `Inline` is only constructed from valid UTF-8 `&str`
                // slices with `(len & INLINE_LEN_MASK) <= INLINE_TEXT_CAP`.
                unsafe {
                    core::str::from_utf8_unchecked(
                        bytes.get_unchecked(..(*len & INLINE_LEN_MASK) as usize),
                    )
                }
            }
            TextRepr::Shared(shared) => shared.as_str(),
        }
    }

    /// Convert into an owned `String`.
    #[inline]
    pub fn into_string(self) -> String {
        self.as_str().to_string()
    }
}

impl Default for Text {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl core::ops::Deref for Text {
    type Target = str;
    #[inline(always)]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for Text {
    #[inline(always)]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<[u8]> for Text {
    #[inline(always)]
    fn as_ref(&self) -> &[u8] {
        self.as_str().as_bytes()
    }
}

impl core::borrow::Borrow<str> for Text {
    #[inline(always)]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq for Text {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        if let (TextRepr::Shared(a), TextRepr::Shared(b)) = (&self.0, &other.0)
            && a.0 == b.0 {
                return true;
            }
        self.as_str() == other.as_str()
    }
}

impl Eq for Text {}

impl PartialEq<str> for Text {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Text {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for Text {
    #[inline]
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<Text> for str {
    #[inline]
    fn eq(&self, other: &Text) -> bool {
        self == other.as_str()
    }
}

impl PartialEq<Text> for &str {
    #[inline]
    fn eq(&self, other: &Text) -> bool {
        *self == other.as_str()
    }
}

impl PartialEq<Text> for String {
    #[inline]
    fn eq(&self, other: &Text) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialOrd for Text {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Text {
    #[inline]
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl core::hash::Hash for Text {
    #[inline]
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl core::fmt::Debug for Text {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), formatter)
    }
}

impl core::fmt::Display for Text {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl From<&str> for Text {
    #[inline]
    fn from(s: &str) -> Self {
        Self::from_str_slice(s)
    }
}

impl From<&mut str> for Text {
    #[inline]
    fn from(s: &mut str) -> Self {
        Self::from_str_slice(s)
    }
}

impl From<&String> for Text {
    #[inline]
    fn from(s: &String) -> Self {
        Self::from_str_slice(s.as_str())
    }
}

impl From<String> for Text {
    #[inline]
    fn from(s: String) -> Self {
        Self::from_str_slice(s.as_str())
    }
}

impl From<Box<str>> for Text {
    #[inline]
    fn from(s: Box<str>) -> Self {
        Self::from_str_slice(&s)
    }
}

impl From<alloc::borrow::Cow<'_, str>> for Text {
    #[inline]
    fn from(s: alloc::borrow::Cow<'_, str>) -> Self {
        Self::from_str_slice(&s)
    }
}

impl From<char> for Text {
    #[inline]
    fn from(c: char) -> Self {
        let mut buf = [0u8; 4];
        Self::from_str_slice(c.encode_utf8(&mut buf))
    }
}

impl From<Text> for String {
    #[inline]
    fn from(text: Text) -> Self {
        text.as_str().to_string()
    }
}

pub(super) const THIS_TEXT: Text = Text::from_static_short("this");

#[inline]
pub(super) fn the_lower_text(name: &str) -> Text {
    let key = the_borrowed_key(name);
    Text::from_str_slice(&key)
}

/// Flat key-value storage for a function or method call scope.
///
/// Typical scopes hold one to four local bindings (`this` and parameters), so
/// a contiguous vector keeps entries in L1 cache and retains its heap buffer
/// across pooled calls without per-call node allocations.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ScopeMap {
    pub(super) entries: Vec<(Text, Value)>,
}

impl ScopeMap {
    #[inline]
    pub(super) fn with_capacity(cap: usize) -> Self {
        Self {
            entries: Vec::with_capacity(cap),
        }
    }

    #[inline]
    pub(super) fn get(&self, key: &str) -> Option<&Value> {
        for (k, v) in &self.entries {
            if k.as_str() == key {
                return Some(v);
            }
        }
        None
    }

    #[inline]
    pub(super) fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        for (k, v) in &mut self.entries {
            if k.as_str() == key {
                return Some(v);
            }
        }
        None
    }

    #[inline]
    pub(super) fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    #[inline]
    pub(super) fn insert(&mut self, key: impl Into<Text>, value: Value) {
        let key: Text = key.into();
        for (k, v) in &mut self.entries {
            if k.as_str() == key.as_str() {
                *v = value;
                return;
            }
        }
        self.entries.push((key, value));
    }

    #[inline]
    pub(super) fn replace(&mut self, key: impl Into<Text>, value: Value) -> Option<Value> {
        let key: Text = key.into();
        for (k, v) in &mut self.entries {
            if k.as_str() == key.as_str() {
                return Some(core::mem::replace(v, value));
            }
        }
        self.entries.push((key, value));
        None
    }

    #[inline]
    pub(super) fn drain_values(&mut self) -> Vec<Value> {
        self.entries.drain(..).map(|(_, v)| v).collect()
    }

    #[inline]
    pub(super) fn push_unique(&mut self, key: Text, value: Value) {
        self.entries.push((key, value));
    }

    #[inline]
    pub(super) fn remove(&mut self, key: &str) -> Option<Value> {
        let pos = self.entries.iter().position(|(k, _)| k.as_str() == key)?;
        Some(self.entries.swap_remove(pos).1)
    }

    #[inline]
    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }
}

pub(crate) type ScopeTable = SharedCell<ScopeMap>;

/// The memory of the variables whose capacity the v1 asked for.
///
/// The `VarSetCapacity(var, n)` allocates n real bytes, and the `&var`,
/// the `NumPut` and the `NumGet` read and write them. The block is kept
/// alive here so its address stays valid, the way the binary keeps the
/// memory of a variable. The key is the depth of the scope and the name of
/// the variable.
///
/// The block is a cell the `Buffer` of a `Struct` of the AHK_H can share:
/// `Struct("x,y",&pointMem)` is the page's way to give a structure the
/// memory of a variable, and a write through the structure is read by the
/// `NumGet` of the variable.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum VariableMemoryKey {
    Scope(usize, String),
    Static(Text, String),
}

pub(super) type TheMemoryOfTheVariables = RefCell<BTreeMap<VariableMemoryKey, SharedCell<Vec<u8>>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The global scope of the script.
    Global,
    /// A local scope, by its place in the stack.
    Local(usize),
}

/// A reference to a variable: `&x`.
///
/// The reference is a value of its own kind, and v2 names it a VarRef.
#[derive(Debug, Clone)]
pub struct Reference {
    /// The name of the variable.
    pub name: String,
    /// Where the variable lives.
    pub scope: Scope,
    /// Whether the reference is an alias of the variable.
    ///
    /// A parameter written `&x` in the definition of a function is an
    /// alias: reading it reads the variable of the caller, and writing
    /// it writes there. A reference that is only a value is read as
    /// itself, and the operations that want a number or a text say that
    /// they got a VarRef.
    pub alias: bool,
    /// The function that owns the variable, when the variable is a static.
    ///
    /// A static belongs to the function that declares it, and it is not in
    /// the scope of the call: a parameter written `ByRef` that receives
    /// one names the function that owns it, so that the read and the
    /// write of it go to the table of that function.
    ///
    /// Measured on the binary of v1.1.37.02: the `f(ByRef x)` of a
    /// function whose caller has a `Static x` reads the static of the
    /// caller, and the write of the parameter writes it.
    pub owner: Option<Text>,
    /// The captured local scope table when `scope` is `Scope::Local(_)`, so
    /// closures or outliving `VarRef` values always read/write the exact cell
    /// even when the call stack layout shifts or returns.
    pub(crate) scope_cell: Option<ScopeTable>,
    /// When a v2.1+ `ByRef` parameter (`&r`) is bound to a `PropRef`, this
    /// holds the underlying `PropRef` object so reads/writes/re-references
    /// delegate to the property getter/setter rather than a variable slot.
    pub(crate) prop_ref: Option<Value>,
}

impl PartialEq for Reference {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.scope == other.scope
            && self.alias == other.alias
            && self.owner == other.owner
            && self.prop_ref == other.prop_ref
            && match (&self.scope_cell, &other.scope_cell) {
                (Some(a), Some(b)) => SharedCell::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

/// A value a script can hold.
///
/// AutoHotkey v2 has no boolean: `true` is the integer 1 and `false` is
/// the integer 0. The tree keeps no boolean either, so that the tag on
/// the value is one of the kinds v2 has.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A whole number.
    Int(i64),
    Float(f64),
    /// Text.
    Text(Text),
    /// A list of values: what `MouseGetPos` and `PixelSearch` return.
    List(Vec<Value>),
    /// The bytes of a buffer: a block of memory that the script and the
    /// machine read and write.
    ///
    /// The bytes are held behind a reference, because they are the memory
    /// of the buffer: the address of them is the `Ptr` of the buffer, and
    /// the machine writes into them without a copy in between.
    Bytes(SharedCell<Vec<u8>>),
    /// The indexed backing storage of a `Map`.
    MapData(SharedCell<crate::classes::map::MapData>),
    /// An object: an instance of a class.
    ///
    /// The object is held behind a reference, because an object in a
    /// script is a reference too: writing a property of it is seen by
    /// everyone who holds it.
    Object(SharedCell<Object>),
    /// A reference to a variable: `&x`.
    ///
    /// The operator is carried by the arguments of a call, and the
    /// value of a reference is the value of the variable it points at.
    Reference(Box<Reference>),
    /// The value of an access that the mark of the v2.1 passed over.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `op-null-assign.ahk`) and on the notes of v2.1-alpha, two kinds of
    /// absence are told apart: the value the script may hold (`unset`, which
    /// is `Value::Unset`) and the result of a skipped access, which every
    /// access after it passes over -- `holder.Prop?.Inner` has no value and
    /// does not fail, and `(holder?.Prop)?.Inner` is the failure of the value
    /// the script holds. The script cannot write this one: it is made by the
    /// mark and by the access that follows it.
    Skipped,
    /// The absent value of the keyword `unset`.
    ///
    /// Measured on the binary of v2.0.19: a parameter that
    /// is given `unset` is given no value at all -- a required parameter
    /// answers "Missing a required parameter.", a parameter with a default
    /// takes the default, and a parameter that holds an output variable is
    /// not written -- and the value of a property of an object literal is
    /// left out when it is `unset`.
    Unset,
}

const _: () = assert!(core::mem::size_of::<Value>() <= 32);

pub(super) enum IndexKeys {
    One([Value; 1]),
    Many(Vec<Value>),
}

impl IndexKeys {
    #[inline]
    pub(super) fn into_vec(self) -> Vec<Value> {
        match self {
            IndexKeys::One([v]) => alloc::vec![v],
            IndexKeys::Many(v) => v,
        }
    }
}

impl core::ops::Deref for IndexKeys {
    type Target = [Value];
    #[inline]
    fn deref(&self) -> &[Value] {
        match self {
            IndexKeys::One(pair) => pair.as_slice(),
            IndexKeys::Many(vec) => vec.as_slice(),
        }
    }
}

/// What the operand of the v1 that is not there did to the line that holds
/// it.
///
/// Measured on the binary of v1.1.37.02: the item of a list that is not
/// there stops the line -- nothing that comes after it in the line runs,
/// and the value of the line is blank. The list that holds nothing poisons
/// the value that holds it: the line goes on, the call that holds the list
/// is not made, and the value of what holds the list is blank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum TheBlankOfTheLine {
    /// No operand of the line is missing.
    #[default]
    No,
    /// The list holds nothing: the value that holds it is blank.
    Poisons,
    /// The item of a list is not there: the line stops there.
    Stops,
}

/// An object: an instance of a class.
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    /// The name of the class the object is an instance of.
    pub class: String,
    /// The properties of the object.
    ///
    /// The key of the table is the name in lower case, and the name itself
    /// is kept beside the value: v2 gives the name as the script wrote it,
    /// and the first write is the one that fixes the case of it.
    pub properties: BTreeMap<String, Property>,
}

/// A property of an object: the name as the script wrote it, and the value.
#[derive(Debug, Clone)]
pub struct Property {
    /// The name of the property, as the script wrote it.
    pub name: String,
    /// The value of the property.
    pub value: Value,
    /// Whether `Props` and the debugger enumerate the property.
    ///
    /// Measured on the source of v2.1-alpha.39
    /// (`source/script_object.cpp`): a descriptor that carries
    /// `Enumerable: false` defines a property that is hidden from the
    /// enumeration; a descriptor without the member is enumerable.
    pub enumerable: bool,
    /// The place of the write that made the property, in the order of the
    /// writes of the whole run.
    ///
    /// The objects the AHK_H makes unsorted (`UObject`, `UArray`, `UMap`)
    /// enumerate their properties by it; a write over a property that is
    /// there keeps the place of the first one, because it is not an
    /// addition.
    pub sequence: usize,
}

/// Two properties are the same when they hold the same thing: the place of
/// the write is not a part of what a property is.
impl PartialEq for Property {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.value == other.value
            && self.enumerable == other.enumerable
    }
}

/// The place of the next property a write makes, in the order of the writes
/// of the run.
pub(super) static THE_WRITES: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(1);

/// The key that says that an object keeps its properties in the order they
/// were written: the `UObject` of the AHK_H. The key begins with the mark of
/// the hidden properties, so the enumeration does not show it. A map and an
/// array keep the flag in their state instead, so that the fast paths of one
/// property stay.
pub(crate) const THE_UNSORTED_OF_AN_OBJECT: &str = "\u{1}unsorted";

/// The properties of an object in the order the object keeps them: the order
/// of the writes for an unsorted object, and the order of the names for the
/// others.
pub(crate) fn the_properties_in_the_order_of_the_object(
    object: &Object,
) -> Vec<(&String, &Property)> {
    let mut properties: Vec<(&String, &Property)> = object.properties.iter().collect();
    if the_object_is_unsorted(object) {
        properties.sort_by_key(|(_, property)| property.sequence);
    }
    properties
}

/// Whether an object keeps its properties in the order they were written.
pub(crate) fn the_object_is_unsorted(object: &Object) -> bool {
    match object.class.as_str() {
        "map" => crate::classes::map::is_unsorted_of(object),
        "array" => crate::classes::array::is_unsorted_of(object),
        _ => object.value_of(THE_UNSORTED_OF_AN_OBJECT).is_some(),
    }
}

/// Put a property in a table: the key is the name in lower case, and the name
/// is the one that was written.
///
/// Measured on the binary of v2.0.19: the first write is the
/// one that fixes the case of the name -- `o.X := 1` and then `o.x := 2`
/// gives the name "X".
pub(crate) fn put(properties: &mut BTreeMap<String, Property>, name: &str, value: Value) {
    put_with(properties, name, value, true);
}

/// Put a property, and say whether it is one that the enumeration sees.
///
/// The v2.1 hides a property whose descriptor carried `Enumerable: false`.
pub(crate) fn put_with(
    properties: &mut BTreeMap<String, Property>,
    name: &str,
    value: Value,
    enumerable: bool,
) {
    let key = the_borrowed_key(name);
    if let Some(property) = properties.get_mut(&*key) {
        property.value = value;
        property.enumerable = enumerable;
        return;
    }
    properties.insert(
        key.into_owned(),
        Property {
            name: name.to_string(),
            value,
            enumerable,
            sequence: THE_WRITES.fetch_add(1, core::sync::atomic::Ordering::Relaxed),
        },
    );
}

impl Object {
    /// The value of a property, by the key of it.
    pub fn value_of(&self, key: &str) -> Option<Value> {
        self.properties
            .get(key)
            .map(|property| property.value.clone())
    }

    /// The value of a property, by the key of it, without a copy of it.
    ///
    /// The copy of a value that holds a row of values is a copy of the row
    /// itself: the owner of a row of many values asks for it without a copy
    /// when it writes one place of it.
    pub fn value_ref(&self, key: &str) -> Option<&Value> {
        self.properties.get(key).map(|property| &property.value)
    }

    /// The value of a property, by the key of it, for the writing.
    pub fn value_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.properties.get_mut(key).map(|property| &mut property.value)
    }

    /// Put a property in, and keep the name that was written.
    pub fn put(&mut self, name: &str, value: Value) {
        put(&mut self.properties, name, value);
    }
}

/// A class: the methods, the properties, and the class it extends.
/// A compiled class method carrying precomputed call metadata so repeated
/// method calls avoid AST deep-clones, body scans, and per-call set allocations.
#[derive(Clone)]
pub struct CompiledMethod {
    pub def: MethodDef,
    /// The names that the body of the method holds in its table of
    /// variables, for the write of a name that the script builds.
    pub(super) names_of_the_body: Rc<BTreeSet<String>>,
    pub(super) param_keys: Vec<Text>,
    pub(super) distinct_params: bool,
    pub(super) param_names: Rc<BTreeSet<String>>,
    pub(super) declarations: Rc<Declarations>,
    pub(super) labels: Rc<Vec<String>>,
    pub(super) force_local: bool,
    pub(super) has_nested_functions: bool,
    /// The same rule as a function: the blank return of the v2.1 mode
    /// becomes the absent one when the method can return a value.
    pub(super) has_explicit_return: bool,
    pub(super) required_params: usize,
    pub(super) is_variadic: bool,
    pub(super) has_by_ref: bool,
    pub(super) has_optional: bool,
    pub(super) has_numget_param: bool,
    /// The name of the method, with the class in front of it.
    ///
    /// The name is built when the method is called the first time, and it is
    /// the same in every call: the frame of the call carries it, and the
    /// frame is made in every call.
    pub(super) the_name: RefCell<Option<Text>>,
}

impl CompiledMethod {
    pub(super) fn new(def: MethodDef) -> Rc<Self> {
        let param_keys: Vec<Text> = def
            .parameters
            .iter()
            .map(|p| the_lower_text(&p.name))
            .collect();
        let distinct_params = !param_keys.iter().any(|k| k.as_str() == "this")
            && (0..param_keys.len()).all(|i| !param_keys[..i].contains(&param_keys[i]));
        let param_names = Rc::new(the_names_of_the_parameters(&def.parameters));
        let declarations = Rc::new(def.declarations.clone());
        let labels = Rc::new(the_labels_of(&def.body));
        let force_local = the_body_is_in_the_force_local_mode(&def.body);
        let names_of_the_body = Rc::new(the_names_of_the_body_of_the_v1(&def.body));
        let has_nested_functions = body_has_nested_functions(&def.body);
        let has_explicit_return = body_has_an_explicit_return(&def.body);
        let required_params = def.parameters.iter().filter(|p| p.is_required()).count();
        let is_variadic = def.parameters.iter().any(|p| p.variadic);
        let has_by_ref = def.parameters.iter().any(|p| p.by_ref);
        let has_optional = def.parameters.iter().any(|p| p.optional);
        let has_numget_param = def
            .parameters
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case("numget"));
        Rc::new(Self {
            def,
            param_keys,
            distinct_params,
            param_names,
            declarations,
            labels,
            force_local,
            has_nested_functions,
            has_explicit_return,
            required_params,
            is_variadic,
            has_by_ref,
            has_optional,
            has_numget_param,
            the_name: RefCell::new(None),
            names_of_the_body,
        })
    }
}

impl core::ops::Deref for CompiledMethod {
    type Target = MethodDef;
    #[inline]
    fn deref(&self) -> &MethodDef {
        &self.def
    }
}

#[derive(Clone)]
pub struct Class {
    /// The name of the class.
    pub name: String,
    /// The class this one extends.
    pub extends: Option<String>,
    /// The instance methods of the class, by their name in lower case.
    pub methods: BTreeMap<String, Rc<CompiledMethod>>,
    /// The static methods of the class, by their name in lower case.
    pub static_methods: BTreeMap<String, Rc<CompiledMethod>>,
    /// The properties of the class.
    pub properties: Vec<PropertyDef>,
    /// The properties that have a getter or a setter, by their name in
    /// lower case.
    pub accessors: BTreeMap<String, AccessDef>,
    /// The classes that the class holds, by their name in lower case.
    pub nested: Vec<String>,
    /// Whether the class is a struct of the v2.1.
    pub is_struct: bool,
    /// The typed fields of a struct of the v2.1, in order of definition.
    pub fields: Vec<crate::ast::FieldDef>,
    /// The packing of the struct, from its `#StructPack` directive.
    pub pack: u8,
}

/// The number that a text holds, the way v2 reads one.
///
/// Measured on the binary of v2.0.19: a text holds a number when
/// it is written the way the dialect writes one -- the hex of the `0x` prefix,
/// and the decimal or the exponent of the rest -- with the spaces around it
/// dropped, and it holds no number otherwise.
pub(super) fn the_number_of_a_text(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        if hex.is_empty() || !hex.chars().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        return u128::from_str_radix(hex, 16)
            .ok()
            .map(|number| number as f64);
    }
    text.parse::<f64>().ok()
}

/// Whether the text is a number and that number is zero.
///
/// Measured on the binary of v2.0.19: the truth of a text is the
/// truth of the number it holds, and a text that is not a number is true when
/// it is not empty. The number may be written the way the dialect writes one:
/// `0`, `00`, `0x0`, `0.0`, `0e0`, `-0` and ` 0` are all zero.
pub(super) fn the_zero_of_a_text(text: &str) -> Option<bool> {
    the_number_of_a_text(text).map(|number| number == 0.0)
}
impl Value {
    /// Construct a `Value::Text` from anything convertible into [`Text`].
    #[inline]
    pub fn text(text: impl Into<Text>) -> Value {
        Value::Text(text.into())
    }

    /// Whether the value counts as true.
    pub fn truthy(&self) -> bool {
        match self {
            // Measured on the binary of v2.0.19: a text that is
            // a number is false when the number is zero -- "0", "00", "0x0",
            // "0.0" and " 0" are false -- and a text that is not a number is
            // true when it is not empty.
            Value::Text(text) => match the_zero_of_a_text(text) {
                Some(is_zero) => !is_zero,
                None => !text.is_empty(),
            },
            Value::Int(number) => *number != 0,
            Value::Float(number) => *number != 0.0,
            Value::List(items) => !items.is_empty(),
            // The bytes of a buffer are true when there is one of them.
            Value::Bytes(bytes) => !bytes.borrow().is_empty(),
            Value::MapData(data) => !data.borrow().is_empty(),
            // The absent value is refused before a condition reads it -- the
            // dialect has no operator that takes it -- and it counts as false
            // here.
            Value::Unset | Value::Skipped => false,
            // An object is always true.
            Value::Object(_) => true,
            // A reference points at something, and that is true.
            Value::Reference(_) => true,
        }
    }

    /// The type of the value, the way v2 names it.
    pub fn type_name(&self) -> TypeName {
        match self {
            Value::Int(_) => TypeName::Integer,
            Value::Float(_) => TypeName::Float,
            Value::Text(_) => TypeName::String,
            Value::List(_) | Value::Object(_) | Value::Bytes(_) | Value::MapData(_) => {
                TypeName::Object
            }
            // The kind of the absent value is never named: the dialect
            // refuses it before a message names it.
            Value::Unset | Value::Skipped => TypeName::String,
            Value::Reference(_) => TypeName::VarRef,
        }
    }

    /// The value as text.
    pub fn to_text(&self) -> String {
        match self {
            Value::Int(number) => number.to_string(),
            // A float keeps its point: `2.0` is not `2` in v2, and a
            // script that prints one wants to see it. The digits are the
            // ones of v2, not the shortest text that reads back as the
            // same number; the rule is in `float_text`.
            Value::Float(number) => crate::float_text::the_text_of(*number),
            Value::Text(text) => text.as_str().to_string(),
            // The text of the absent value is never asked: the dialect
            // refuses it before.
            Value::Unset | Value::Skipped => String::new(),
            Value::List(items) => items
                .iter()
                .map(|item| item.to_text())
                .collect::<Vec<String>>()
                .join(","),
            // The bytes of a buffer are the text of them, the way the
            // machine reads them.
            Value::Bytes(bytes) => {
                let bytes = bytes.borrow();
                String::from_utf8_lossy(&bytes).into_owned()
            }
            Value::MapData(_) => "map".to_string(),
            // An object has no text of its own: what it says is the
            // class it is an instance of.
            Value::Object(object) => object.borrow().class.clone(),
            // A reference has no text of its own either: what it says
            // is the name of the variable it points at.
            Value::Reference(reference) => reference.name.clone(),
        }
    }

    /// The value as text, in the format of the dialect that runs.
    ///
    /// Measured on the binary of v1.1.37.02: the conversion of a number to
    /// a text follows the `SetFormat` of the moment of the conversion --
    /// the argument of the `StrLen(255 + 0)` under `SetFormat, Integer,
    /// H` is "0xFF" and its length is four. The v2 writes the numbers the
    /// way they are.
    pub(crate) fn to_text_in(&self, rt: &Runtime<'_>) -> String {
        rt.the_text_of(self)
    }

    /// The value as text, when it is one.
    ///
    /// A reference is not a text: the operations that want one say that
    /// they got a VarRef.
    pub fn as_text(&self) -> Result<String, TypeName> {
        match self {
            Value::Reference(_) => Err(TypeName::VarRef),
            other => Ok(other.to_text()),
        }
    }

    /// The kind of the value, the way v2 names it.
    ///
    /// An object is named after its class: "Object", "Map", "Func", the
    /// name of the class of the script. An array is an "Array". A class is
    /// a class of its own kind, and a prototype is of its own too.
    pub fn the_kind(&self) -> String {
        match self {
            Value::Int(_) => "Integer".to_string(),
            Value::Float(_) => "Float".to_string(),
            Value::Text(_) => "String".to_string(),
            Value::List(_) => "Array".to_string(),
            Value::Bytes(_) => "Buffer".to_string(),
            Value::MapData(_) => "Map".to_string(),
            Value::Reference(_) => "VarRef".to_string(),
            // The absent value is never named: the dialect refuses it before.
            Value::Unset | Value::Skipped => String::new(),
            Value::Object(object) => {
                let borrowed = object.borrow();
                // Measured on the binary of v2.0.19: the
                // prototype is of its own kind, and a class is a class of
                // its own kind.
                if borrowed.class == "prototype" {
                    return "Prototype".to_string();
                }
                // A class holds its prototype, and an instance does not.
                if borrowed.properties.contains_key("prototype") {
                    return "Class".to_string();
                }
                let mut name = borrowed.class.clone();
                if name.is_empty() {
                    // An object without a class is an object: the v1 has no
                    // classes, and the name of the kind of it is the one of
                    // the base.
                    name = "Object".to_string();
                }
                // The classes of the runtime have a spelling of their own:
                // the `ComValue` is not `Comvalue`.
                crate::classes::the_spelling_of(&name)
            }
        }
    }

    /// The value as a number, when it is one.
    ///
    /// A string that does not hold a number is not a number: the maths
    /// operations ask for the difference between the two.
    pub fn to_number(&self) -> Option<f64> {
        match self {
            Value::Int(number) => Some(*number as f64),
            Value::Float(number) => Some(*number),
            Value::Text(text) => text.trim().parse::<f64>().ok(),
            Value::List(_)
            | Value::Object(_)
            | Value::Reference(_)
            | Value::Bytes(_)
            | Value::MapData(_) => None,
            Value::Unset | Value::Skipped => None,
        }
    }

    /// The value as a number, the way a maths operation wants it.
    ///
    /// A string that holds a number is a number. A string that holds
    /// anything else is a string, and the type it actually is comes back
    /// with the failure, so that the message can name it.
    pub fn to_number_strict(&self) -> Result<f64, TypeName> {
        match self {
            Value::Int(number) => Ok(*number as f64),
            Value::Float(number) => Ok(*number),
            Value::Text(text) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    return Err(TypeName::String);
                }
                if let Some(number) = the_hexadecimal_of_a_text(trimmed) {
                    return Ok(number as f64);
                }
                trimmed
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .ok_or(TypeName::String)
            }
            Value::List(_) | Value::Object(_) | Value::Bytes(_) | Value::MapData(_) => {
                Err(TypeName::Object)
            }
            Value::Reference(_) => Err(TypeName::VarRef),
            Value::Unset | Value::Skipped => Err(TypeName::String),
        }
    }

    /// The value as a number, the way a setting takes it.
    ///
    /// Measured on the binary of v2.0.19: a text holds the
    /// number it carries at its front, and a text that holds no number is
    /// zero: "20x" is 20 and "x20" is 0.
    pub fn to_number_lenient(&self) -> f64 {
        match self {
            Value::Int(number) => *number as f64,
            Value::Float(number) => *number,
            Value::Text(text) => the_number_of_the_text(text),
            _ => 0.0,
        }
    }

    /// A number as a whole number when it is one.
    pub fn from_number(number: f64) -> Value {
        if fract(number) == 0.0 && number.abs() < 9.0e15 {
            Value::Int(number as i64)
        } else {
            Value::Float(number)
        }
    }
}


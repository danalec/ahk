use super::*;

/// The remap of the v1: the action of a hotkey that is written in one
/// line is the name of a key.
///
/// Measured on the binary of v1.1.37.02: the `a::b` is a remap, and the
/// `a::b, c` is not one: the name of the key is one word.
#[test]
fn the_remap_of_the_v1_is_a_hotkey() {
    let statements =
        crate::parse_with("a::b", crate::dialect::v1()).expect("the script parses");
    assert!(matches!(statements[0], Node::HotkeyDefinition { .. }));
}

/// The action of the v1 that is not the name of a key is not a remap.
///
/// Measured on the binary of v1.1.37.02: the `a::b, c` holds no action,
/// and the v1 refuses it with the text of it.
#[test]
fn the_action_of_the_v1_that_is_not_a_key_is_not_a_remap() {
    let error =
        crate::parse_with("a::b, c", crate::dialect::v1()).expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: b, c"
    );
}

/// The action of a command of the v1 that has a body is the statement of
/// the language.
///
/// Measured on the binary of v1.1.37.02: the `break`, the `continue`,
/// the `return` and the `goto` are commands of the v1, and the one that
/// is the action of a command that has a body is the statement of the
/// language and not a parameter of the command: the `IfMsgBox, No, break`
/// runs the break.
#[test]
fn the_break_of_the_v1_that_is_the_action_of_a_command_is_a_statement() {
    let error = crate::parse_with("IfMsgBox, No, break", crate::dialect::v1())
        .expect_err("does not parse");
    assert_eq!(error.message, "Break/Continue must be enclosed by a Loop.");
}

/// The goto of the v1 that is the action of a command is checked at the
/// load, and the complaint of it is the one of the v1.
///
/// Measured on the binary of v1.1.37.02: the `IfMsgBox, No, goto
/// nowhere` is refused with "Target label does not exist." and the label
/// after it.
#[test]
fn the_goto_of_the_v1_that_is_the_action_of_a_command_is_checked() {
    let error = crate::parse_with("IfMsgBox, No, goto nowhere", crate::dialect::v1())
        .expect_err("does not parse");
    assert_eq!(
        error.message,
        "Target label does not exist.\n     Specifically: nowhere"
    );
}

/// The absent value has no class, and the `is` of it is refused at the
/// load.
///
/// Measured on the binary of v2.0.19: `x is unset` is a
/// "Syntax error." at the load.
#[test]
fn the_class_of_the_absent_value_is_refused() {
    let error = parse("y := x is unset").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.");
}

#[test]
fn a_syntax_error_carries_the_line_and_the_column() {
    let error = parse("Send \"a\"\nif (x) { y := 1 }\n").expect_err("fails");
    assert_eq!(error.line, 2);
}

#[test]
fn the_line_that_begins_with_a_comma_at_the_start_of_the_script_is_refused() {
    // Measured on the binary of v2.0.19: a line that begins
    // with a comma continues the statement of the line before it, and
    // there is no line before it at the start of the script.
    let error = parse(", y := 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: , y := 2"
    );
}

#[test]
fn what_a_declaration_may_carry_after_the_name_is_an_operator() {
    // Measured on the binary of v2.0.19: `global n++` is an
    // "Invalid variable declaration.", and so are `global n 1` and
    // `global n ? 1`, and the refusal names the name and the rest of the
    // line.
    for source in ["global n++", "global n 1", "global n ? 1"] {
        let error = parse(source).expect_err("does not parse");
        assert!(
            error.message.starts_with("Invalid variable declaration."),
            "{}: {}",
            source,
            error.message
        );
    }
}

#[test]
fn the_null_assignment_is_not_an_operator_of_a_declaration_of_the_v2() {
    // Measured on the binary of v2.0.19: the null
    // assignment of the v2.1 is not an operator of the v2.0.19, and
    // `global n ??= 1` is an "Invalid variable declaration." there.
    let error = parse("global n ??= 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid variable declaration.\n     Specifically: n ??= 1"
    );
}

#[test]
fn the_dot_that_ends_the_line_without_a_space_is_not_the_concat() {
    // Measured on the binary of v2.0.19: the dot that ends
    // the line without a space before it reaches into the value, and the
    // name of the member is not there.
    let error = parse("x := \"asdf\"\nz := x.\n").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: .");
}

#[test]
fn the_statements_of_a_script_are_in_order() {
    let statements = parse("x := 1\nSend \"a\"\nSleep 100").expect("parses");
    assert_eq!(statements.len(), 3);
    assert!(matches!(statements[0], Node::Assign { .. }));
    assert!(matches!(&statements[1], Node::Call { name, .. } if name == "Send"));
    assert!(matches!(&statements[2], Node::Call { name, .. } if name == "Sleep"));
}

#[test]
fn a_key_in_a_send_is_a_text() {
    // Measured on the binary of v2.0.19: the key of the
    // v2 is a text, and the braces of it are part of the text.
    let statements = parse("Send \"{Enter}\"").expect("parses");
    let Node::Call { arguments, .. } = &statements[0] else {
        panic!("a send")
    };
    assert!(
        matches!(&arguments[0], Node::Literal { value: LiteralValue::Text(text), .. } if text == "{Enter}")
    );
}

#[test]
fn a_brace_that_opens_an_argument_opens_an_object() {
    // Measured on the binary of v2.0.19: the brace that
    // opens an argument of a command opens the literal of an object,
    // and not a key: `Send {Enter}` is refused at the load.
    let error = parse("Send {Enter}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"propertyname:\" in object literal."
    );
}

#[test]
fn a_function_may_be_written_as_a_call_statement() {
    // The v2 documentation: the parentheses may be left out when the
    // answer is not needed and the name is at the start of the line.
    let statements = parse("Abs 5").expect("parses");
    assert!(
        matches!(&statements[0], Node::Call { name, arguments, .. } if name == "Abs" && arguments.len() == 1)
    );
}

#[test]
fn the_rest_of_the_arguments_may_have_no_name() {
    // Measured on the binary of v2.0.19: `f(*)` is a
    // function of v2, and the arguments that it takes go nowhere.
    let statements = parse("f(*) {\n    return 1\n}").expect("parses");
    let Node::FunctionDef(fd) = &statements[0] else {
        panic!("a function")
    };
    let parameters = &fd.parameters;
    assert_eq!(parameters.len(), 1);
    assert!(parameters[0].variadic);
    assert!(parameters[0].name.is_empty());
}

#[test]
fn a_function_of_the_script_may_be_written_as_a_call_statement() {
    // The script may define the function further down: the check of
    // the name comes at the end of the parse.
    let statements = parse("MyFunc\n\nMyFunc() {\n    return 7\n}").expect("parses");
    assert!(matches!(&statements[0], Node::Call { name, .. } if name == "MyFunc"));
}

#[test]
fn a_name_that_is_neither_a_built_in_nor_a_function_is_a_call() {
    // Measured on the binary of v2.0.19: the name of a
    // call statement is not refused at the load. It is a variable of
    // the script, and v2 reads it and calls its value.
    let statements = parse("Nonsense 1").expect("parses");
    assert!(matches!(&statements[0], Node::Call { name, .. } if name == "Nonsense"));
}

#[test]
fn an_unknown_statement_is_a_call_of_a_variable() {
    // Measured on the binary of v2.0.19: the name of a
    // call statement is not refused at the load.
    assert!(parse("Nonsense 1").is_ok());
}

#[test]
fn an_else_if_is_a_branch_of_the_same_if() {
    // Measured on the binary of v2.0.19: the branch of an
    // `if` is written with two words, and the `elseif` is a name like
    // any other.
    let statements = parse("If a {\n} Else If b {\n} Else {\n}").expect("parses");
    let Node::If {
        branches,
        otherwise,
        ..
    } = &statements[0]
    else {
        panic!("an if")
    };
    assert_eq!(branches.len(), 2);
    assert_eq!(otherwise.len(), 0);
}

#[test]
fn an_elseif_is_a_name_and_not_a_branch() {
    // Measured on the binary of v2.0.19: the `elseif` is a
    // name in v2, and a script may write to it.
    let statements = parse("ElseIf := 1").expect("parses");
    assert!(matches!(&statements[0], Node::Assign { name, .. } if name == "ElseIf"));
}

#[test]
fn a_switch_holds_its_cases() {
    let statements =
        parse("Switch x {\n  Case 1:\n    MsgBox \"one\"\n  Default:\n    MsgBox \"other\"\n}")
            .expect("parses");
    let Node::Switch { cases, .. } = &statements[0] else {
        panic!("a switch")
    };
    assert_eq!(cases.len(), 2);
    assert!(cases[1].values.is_empty());
}

#[test]
fn a_case_may_name_many_values() {
    // Measured on the binary of v2.0.19: a case may name
    // many values, and it matches when the subject of the switch is one
    // of them.
    let statements =
        parse("Switch x {\n  Case 1, 2, 3:\n    MsgBox \"one\"\n}").expect("parses");
    let Node::Switch { cases, .. } = &statements[0] else {
        panic!("a switch")
    };
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].values.len(), 3);
}

#[test]
fn a_case_of_v2_has_no_brace() {
    // Measured on the binary of v2.0.19: the body of a
    // case is the statements under it, and a brace is not one.
    let error = parse("Switch x {\n  Case 1 {\n    MsgBox \"one\"\n  }\n}")
        .expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: Case 1 {"
    );
}

#[test]
fn a_case_can_be_written_with_a_colon() {
    let statements =
        parse("Switch x {\n  Case 1:\n    MsgBox \"one\"\n  Default:\n    MsgBox \"other\"\n}")
            .expect("parses");
    let Node::Switch { cases, .. } = &statements[0] else {
        panic!("a switch")
    };
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0].body.len(), 1);
}

#[test]
fn the_body_of_a_function_begins_on_the_next_line() {
    // Measured on the binary of v2.0.19: the body of a
    // block begins on the next line, and the function names the brace.
    let error = parse("f() { x := 1 }").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"{\"");
}

#[test]
fn the_body_of_a_class_begins_on_the_next_line() {
    let error = parse("class Thing { x := 1 }").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"{\"\n     Specifically: class Thing { x := 1 }"
    );
}

#[test]
fn the_body_of_a_statement_begins_on_the_next_line() {
    let error = parse("if (x) { y := 1 }").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"If\"");
}

#[test]
fn the_brace_that_closes_a_block_is_alone_on_its_line() {
    let error = parse("if (x) {\n    y := 1 }").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected \"}\"\n     Specifically: y := 1 }"
    );
}

#[test]
fn the_brace_that_opens_a_block_may_be_on_a_line_of_its_own() {
    let statements = parse("f()\n{\n    x := 1\n}").expect("parses");
    assert_eq!(statements.len(), 1);
}

#[test]
fn a_function_definition_is_not_a_call() {
    let statements = parse("Add(a, b) {\n  return a + b\n}").expect("parses");
    let Node::FunctionDef(fd) = &statements[0] else {
        panic!("a definition")
    };
    let FunctionDefNode {
        name, parameters, ..
    } = fd.as_ref();
    assert_eq!(name, "Add");
    let names: Vec<&str> = parameters
        .iter()
        .map(|parameter| parameter.name.as_str())
        .collect();
    assert_eq!(names, vec!["a", "b"]);
    assert!(
        parameters
            .iter()
            .all(|parameter| parameter.default.is_none())
    );
    assert!(parameters.iter().all(|parameter| !parameter.variadic));
}

#[test]
fn a_parameter_may_carry_a_default() {
    let statements = parse("Add(a, b := 1) {\n  return a + b\n}").expect("parses");
    let Node::FunctionDef(fd) = &statements[0] else {
        panic!("a definition")
    };
    let parameters = &fd.parameters;
    assert!(parameters[0].default.is_none());
    assert!(parameters[1].default.is_some());
}

#[test]
fn a_parameter_may_take_the_rest_of_the_arguments() {
    let statements = parse("Add(a, rest*) {\n  return a\n}").expect("parses");
    let Node::FunctionDef(fd) = &statements[0] else {
        panic!("a definition")
    };
    let parameters = &fd.parameters;
    assert!(!parameters[0].variadic);
    assert!(parameters[1].variadic);
}

#[test]
fn a_parameter_may_be_written_by_reference() {
    // The ByRef marker of v2: the caller must pass a reference, and
    // the parameter is an alias of the variable of the caller.
    let statements = parse("Add(&a) {\n  return a\n}").expect("parses");
    let Node::FunctionDef(fd) = &statements[0] else {
        panic!("a definition")
    };
    let parameters = &fd.parameters;
    assert!(parameters[0].by_ref);
    assert_eq!(parameters[0].name, "a");
}

#[test]
fn the_keyword_of_a_class_and_the_class_type_are_told_apart() {
    // Measured on the binary of v2.0.19: a name after the
    // word `class` makes a declaration, and anything else makes a call
    // of the class type.
    let statements = parse("class Foo {\n}").expect("parses");
    assert!(matches!(&statements[0], Node::ClassDef(..)));
    let statements = parse("Class Foo {\n}").expect("parses");
    assert!(matches!(&statements[0], Node::ClassDef(..)));
    let statements = parse("Class(1)").expect("parses");
    assert!(
        matches!(&statements[0], Node::Call { name, arguments, .. } if name == "Class" && arguments.len() == 1)
    );
    let statements = parse("Class").expect("parses");
    assert!(
        matches!(&statements[0], Node::Call { name, arguments, .. } if name == "Class" && arguments.is_empty())
    );
}

#[test]
fn two_values_side_by_side_need_a_space() {
    // Measured on the binary of v2.0.19: two values side by
    // side are one value, and the space between them is what makes it so.
    let statements = parse("x := \"a\" \"b\"").expect("parses");
    assert!(
        matches!(&statements[0], Node::Assign { value, .. } if matches!(value.as_ref(), Node::Binary { op: BinaryOp::Concat, .. }))
    );
    let error = parse("x := \"a\"\"b\"").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing space or operator before this.\n     Specifically: \"b\""
    );
    let error = parse("x := \"a\"1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing space or operator before this.\n     Specifically: 1"
    );
    // The text of the other kind is named with its own quote.
    let error = parse("x := \"a\"'b'").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing space or operator before this.\n     Specifically: 'b'"
    );
}

#[test]
fn a_call_in_a_statement_is_a_call() {
    let statements = parse("DoThing(1, 2)").expect("parses");
    assert!(
        matches!(&statements[0], Node::Call { name, arguments, .. } if name == "DoThing" && arguments.len() == 2)
    );
}

#[test]
fn the_precedence_table_is_the_one_of_v2() {
    // The order, from the loosest to the tightest, is the one in the
    // v2 documentation. The numbers are what the parser compares, so
    // the order of the numbers is the order of the binding.
    let order = [
        (precedence::COMMA, ","),
        (precedence::ASSIGN, ":="),
        (precedence::TERNARY, "?"),
        (precedence::COALESCE, "??"),
        (precedence::OR, "or"),
        (precedence::AND, "and"),
        (precedence::NOT, "not"),
        (precedence::MEMBERSHIP, "is"),
        (precedence::EQUAL, "="),
        (precedence::COMPARE, ">"),
        (precedence::REGEX, "~="),
        (precedence::CONCAT, "."),
        (precedence::BIT_OR, "|"),
        (precedence::BIT_XOR, "^"),
        (precedence::BIT_AND, "&"),
        (precedence::SHIFT, "<<"),
        (precedence::ADDITIVE, "+"),
        (precedence::MULTIPLICATIVE, "*"),
        (precedence::UNARY, "!"),
        (precedence::POWER, "**"),
        (precedence::INCREMENT, "++"),
    ];
    for pair in order.windows(2) {
        assert!(
            pair[0].0 < pair[1].0,
            "{} and {} are the wrong way round",
            pair[0].1,
            pair[1].1
        );
    }
}

#[test]
fn the_multiplication_binds_tighter_than_the_addition() {
    let statements = parse("x := 1 + 2 * 3").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::Binary { op, right, .. } = value.as_ref() else {
        panic!("an addition")
    };
    assert_eq!(*op, BinaryOp::Add);
    assert!(matches!(
        right.as_ref(),
        Node::Binary {
            op: BinaryOp::Multiply,
            ..
        }
    ));
}

#[test]
fn the_power_binds_to_the_right() {
    let statements = parse("x := 2 ** 3 ** 2").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::Binary { op, right, .. } = value.as_ref() else {
        panic!("a power")
    };
    assert_eq!(*op, BinaryOp::Power);
    assert!(matches!(
        right.as_ref(),
        Node::Binary {
            op: BinaryOp::Power,
            ..
        }
    ));
}

#[test]
fn the_power_binds_tighter_than_the_unary_minus() {
    // Measured on the binary of v2.0.19: `-2 ** 2` is
    // -4 there, and not 4.
    let statements = parse("x := -2 ** 2").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::Unary { op, operand, .. } = value.as_ref() else {
        panic!("a negation")
    };
    assert_eq!(*op, UnaryOp::Negate);
    assert!(matches!(
        operand.as_ref(),
        Node::Binary {
            op: BinaryOp::Power,
            ..
        }
    ));
}

#[test]
fn the_word_not_binds_looser_than_the_comparison() {
    let statements = parse("x := not a = 3").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::Unary { op, operand, .. } = value.as_ref() else {
        panic!("a not")
    };
    assert_eq!(*op, UnaryOp::NotWord);
    assert!(matches!(
        operand.as_ref(),
        Node::Binary {
            op: BinaryOp::Equal,
            ..
        }
    ));
}

#[test]
fn the_ternary_takes_the_branch_that_holds() {
    let statements = parse("x := a ? 1 : 2").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    assert!(matches!(value.as_ref(), Node::Ternary { .. }));
}

#[test]
fn a_function_with_a_keyword_name_can_be_called() {
    let statements = parse("x := PixelGet(10, 20)").expect("parses");
    assert!(
        matches!(&statements[0], Node::Assign { value, .. } if matches!(value.as_ref(), Node::Call { name, .. } if name == "PixelGet"))
    );
}

#[test]
fn the_empty_brackets_are_the_empty_array() {
    let statements = parse("x := []").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::ArrayLiteral { items, .. } = value.as_ref() else {
        panic!("an array")
    };
    assert_eq!(items.len(), 0);
}

#[test]
fn an_array_holds_its_values_in_the_order_they_are_written() {
    let statements = parse("x := [1, 2, 3]").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::ArrayLiteral { items, .. } = value.as_ref() else {
        panic!("an array")
    };
    assert_eq!(items.len(), 3);
    assert!(
        matches!(items[0].as_ref(), Some(Node::Literal { value: LiteralValue::Integer(number), .. }) if *number == 1)
    );
    assert!(
        matches!(items[2].as_ref(), Some(Node::Literal { value: LiteralValue::Integer(number), .. }) if *number == 3)
    );
}

#[test]
fn an_array_holds_expressions() {
    let statements = parse("x := [a + b, c * d]").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::ArrayLiteral { items, .. } = value.as_ref() else {
        panic!("an array")
    };
    assert_eq!(items.len(), 2);
    assert!(matches!(
        items[0].as_ref(),
        Some(Node::Binary {
            op: BinaryOp::Add,
            ..
        })
    ));
    assert!(matches!(
        items[1].as_ref(),
        Some(Node::Binary {
            op: BinaryOp::Multiply,
            ..
        })
    ));
}

#[test]
fn an_array_may_hold_another_array() {
    let statements = parse("x := [[1], [2]]").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::ArrayLiteral { items, .. } = value.as_ref() else {
        panic!("an array")
    };
    assert_eq!(items.len(), 2);
    assert!(
        matches!(items[0].as_ref(), Some(Node::ArrayLiteral { items, .. }) if items.len() == 1)
    );
}

#[test]
fn an_array_may_hold_a_place_without_a_value() {
    // Measured on the binary of v2.0.19: the literal may
    // have a hole, and the hole is a comma that follows a comma.
    let statements = parse("x := [1, , 3]").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::ArrayLiteral { items, .. } = value.as_ref() else {
        panic!("an array")
    };
    assert_eq!(items.len(), 3);
    assert!(items[1].is_none());
}

#[test]
fn an_array_may_hold_many_places_without_a_value() {
    let statements = parse("x := [1, , , 2]").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::ArrayLiteral { items, .. } = value.as_ref() else {
        panic!("an array")
    };
    assert_eq!(items.len(), 4);
    assert!(items[1].is_none());
    assert!(items[2].is_none());
}

#[test]
fn the_place_without_a_value_that_is_the_last_one_is_dropped() {
    // Measured on the binary of v2.0.19: the commas at
    // the end of the list add nothing, and the place that has no value
    // of its own and that is the last one is dropped with them.
    let statements = parse("x := [1, 2, , ]").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::ArrayLiteral { items, .. } = value.as_ref() else {
        panic!("an array")
    };
    assert_eq!(items.len(), 2);
    let statements = parse("x := [,]").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::ArrayLiteral { items, .. } = value.as_ref() else {
        panic!("an array")
    };
    assert_eq!(items.len(), 0);
}

#[test]
fn the_suffixes_reach_into_an_array_literal() {
    // The literal is a primary, and the suffixes follow it the way
    // they follow a variable.
    let statements = parse("x := [1, 2].Length").expect("parses");
    let Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment")
    };
    let Node::Property { target, name, .. } = value.as_ref() else {
        panic!("a property")
    };
    assert_eq!(name, "Length");
    assert!(matches!(target.as_ref(), Node::ArrayLiteral { items, .. } if items.len() == 2));
}

#[test]
fn an_array_may_be_an_argument_of_a_call() {
    let statements = parse("DoThing([1, 2])").expect("parses");
    let Node::Call { arguments, .. } = &statements[0] else {
        panic!("a call")
    };
    assert!(matches!(&arguments[0], Node::ArrayLiteral { items, .. } if items.len() == 2));
}

#[test]
fn a_call_statement_may_take_an_array() {
    // The space is the reason: `DoThing[1, 2]` is the item of the
    // value `DoThing`, and `DoThing [1, 2]` is a call whose argument
    // is the array.
    let statements = parse("f(a) {\n}\nf [1, 2]").expect("parses");
    let Node::Call { arguments, .. } = &statements[1] else {
        panic!("a call")
    };
    assert!(matches!(&arguments[0], Node::ArrayLiteral { items, .. } if items.len() == 2));
}

#[test]
fn a_bracket_without_a_space_is_the_item_of_the_value() {
    let statements = parse("x[1] := 2").expect("parses");
    let Node::AssignIndex { index, .. } = &statements[0] else {
        panic!("an index")
    };
    assert!(
        matches!(index.as_ref(), Node::Literal { value: LiteralValue::Integer(number), .. } if *number == 1)
    );
}

#[test]
fn a_bracket_that_is_never_closed_is_an_error() {
    assert!(parse("x := [1, 2").is_err());
}

#[test]
fn a_for_loop_walks_what_the_object_enumerates() {
    let statements = parse("for x in items {\n  total += x\n}").expect("parses");
    let Node::For(f) = &statements[0] else {
        panic!("a for")
    };
    let ForNode {
        variables,
        source,
        body,
        ..
    } = f.as_ref();
    assert_eq!(variables.len(), 1);
    assert_eq!(variables[0], "x");
    assert!(matches!(source.as_ref(), Node::Var { name, .. } if name == "items"));
    assert_eq!(body.len(), 1);
}

#[test]
fn a_for_loop_may_take_two_names() {
    let statements = parse("for key, value in items {\n}").expect("parses");
    let Node::For(f) = &statements[0] else {
        panic!("a for")
    };
    let variables = &f.variables;
    assert_eq!(variables.len(), 2);
    assert_eq!(variables[0], "key");
    assert_eq!(variables[1], "value");
}

#[test]
fn a_for_loop_may_leave_the_first_name_out() {
    // The name that is left out is the empty string.
    let statements = parse("for , value in map {\n}").expect("parses");
    let Node::For(f) = &statements[0] else {
        panic!("a for")
    };
    let variables = &f.variables;
    assert_eq!(variables.len(), 2);
    assert_eq!(variables[0], "");
    assert_eq!(variables[1], "value");
}

#[test]
fn a_for_loop_may_take_no_name_at_all() {
    let statements = parse("for in map {\n}").expect("parses");
    let Node::For(f) = &statements[0] else {
        panic!("a for")
    };
    let ForNode {
        variables, source, ..
    } = f.as_ref();
    assert!(variables.is_empty());
    assert!(matches!(source.as_ref(), Node::Var { name, .. } if name == "map"));
}

#[test]
fn the_names_of_a_for_loop_may_be_written_between_parentheses() {
    let statements = parse("for (x in items) {\n}").expect("parses");
    let Node::For(f) = &statements[0] else {
        panic!("a for")
    };
    let ForNode {
        variables,
        source,
        body,
        ..
    } = f.as_ref();
    assert_eq!(variables.len(), 1);
    assert_eq!(variables[0], "x");
    assert!(matches!(source.as_ref(), Node::Var { name, .. } if name == "items"));
    assert_eq!(body.len(), 0);
}

#[test]
fn a_for_loop_may_be_written_with_a_double_colon() {
    // The `::` that may introduce a block is accepted the way it is
    // accepted by the other loops.
    let statements = parse("for x in items :: {\n}").expect("parses");
    let Node::For(f) = &statements[0] else {
        panic!("a for")
    };
    let ForNode {
        variables, body, ..
    } = f.as_ref();
    assert_eq!(variables[0], "x");
    assert_eq!(body.len(), 0);
}

#[test]
fn a_for_without_the_in_is_an_error() {
    assert!(parse("for x {\n}").is_err());
}

#[test]
fn a_for_whose_variable_is_not_a_name_is_an_error() {
    assert!(parse("for 1 in items {\n}").is_err());
}

#[test]
fn v2_for_accepts_multiple_variables_with_dialect_isolation() {
    let statements = parse("for a, b, c, d in obj {\n}").expect("v2 accepts 4 loop vars");
    let Node::For(f) = &statements[0] else {
        panic!("expected For");
    };
    let variables = &f.variables;
    assert_eq!(variables, &["a", "b", "c", "d"]);

    assert!(parse_with("for a, b, c in obj {\n}", crate::dialect::v1()).is_err());
}

#[test]
fn v1_legacy_comma_and_command_syntax_is_dialect_isolated() {
    let v1 = crate::dialect::v1();
    let v2 = crate::dialect::v2();

    assert!(parse_with("Loop 2 {\n  Break, 1\n  Continue, 1\n}\n", v1).is_ok());
    assert!(parse_with("Loop 2 {\n  Break, 1\n}\n", v2).is_err());
    assert!(parse_with("Loop 2 {\n  Continue, 1\n}\n", v2).is_err());

    assert!(parse_with("For, k, v in obj\n  x := k\n", v1).is_ok());
    assert!(parse_with("For, k, v in obj {\n  x := k\n}\n", v2).is_err());

    assert!(parse_with("throw , \"err\"\n", v1).is_ok());
    assert!(parse_with("throw , \"err\"\n", v2).is_err());

    assert!(parse_with("continue := 1\ny := continue\n", v1).is_ok());
    assert!(parse_with("continue := 1\n", v2).is_err());

    assert!(parse_with("StringSplit, label, A_LoopField, :\n", v1).is_ok());
    assert!(parse_with("x := ComObjEnwrap(9, 0, 1)\n", v1).is_ok());
    assert!(v1.builtins().iter().any(|b| b.name == "ComObjEnwrap"));
    assert!(!v2.builtins().iter().any(|b| b.name == "ComObjEnwrap"));

    assert!(parse_with("class A {\n}\nx := new A().Start()\n", v1).is_ok());
    assert!(parse_with("class A {\n}\nnew A().Start()\n", v1).is_ok());
}

#[test]
fn wave2_hotkeys_up_suffix_and_sc0x_are_accepted() {
    let v1 = crate::dialect::v1();
    let v2 = crate::dialect::v2();
    let v21 = crate::dialect::v2_1();

    assert!(parse_with("NumpadUp::Return\n", v1).is_ok());
    assert!(parse_with("*~NumpadUp Up::a++\n", v1).is_ok());
    assert!(parse_with("sc0x114::Return\n", v1).is_ok());
    assert!(parse_with("AppsKey & Up::MsgBox(1)\n", v2).is_ok());
    assert!(parse_with("AppsKey & Up::Send(\"{Blind}^{Up}\")\n", v21).is_ok());
    assert!(parse_with("AppsKey & Up Up::MsgBox(1)\n", v2).is_ok());
    assert!(crate::hotkeys::parse("AppsKey & Up", true).is_ok());
    assert!(crate::hotkeys::parse("AppsKey & Up Up", true).is_ok());
}

#[test]
fn wave2_named_fat_arrow_spaced_constructs_and_bang_ternary() {
    let v1 = crate::dialect::v1();
    let v2 = crate::dialect::v2();
    let v21 = crate::dialect::v2_1();

    // Named fat-arrow & v2.1 named brace function expressions.
    assert!(parse_with("f := fn(p) => p + 1\n", v2).is_ok());
    assert!(parse_with("class C {\n  m := mf(a, b) => a * b\n}\n", v2).is_ok());
    assert!(parse_with("f := fn(p) => p + 1\n", v1).is_err());
    assert!(parse_with("SetTimer(tick() => 1, 1000)\n", v21).is_ok());
    assert!(parse_with("SetTimer(tick() {\n  return 1\n}, 1000)\n", v21).is_ok());

    // Spaced construct bodies allowed, unspaced rejected.
    assert!(parse_with("try (a := 1)\n", v2).is_ok());
    assert!(parse_with("if 0\n  a := 1\nelse (b := 2)\n", v2).is_ok());
    assert!(parse_with("try\n  a := 1\nfinally (b := 2)\n", v2).is_ok());
    assert!(parse_with("try(a := 1)\n", v2).is_err());
    assert!(parse_with("if 0\n  a := 1\nelse(b := 2)\n", v2).is_err());

    // Standalone `!expr ? a : b` ternary in v2/v2.1, while `!x` alone stays invalid.
    assert!(parse_with("!x ? f() : 0\n", v2).is_ok());
    assert!(parse_with("!x\n", v2).is_err());
    assert!(parse_with("!x && f()\n", v2).is_err());
}

#[test]
fn wave2_classes_structs_and_fields_respect_dialect_rules() {
    let v1 = crate::dialect::v1();
    let v2 = crate::dialect::v2();
    let v21 = crate::dialect::v2_1();

    assert!(parse_with("class Outer {\n  class Class {\n  }\n}\n", v2).is_ok());
    assert!(parse_with("class Class {\n}\n", v2).is_err());
    assert!(parse_with("struct Boolean8 extends UInt8 {\n}\n", v21).is_ok());
    assert!(parse_with("class Bad extends UInt8 {\n}\n", v21).is_err());

    assert!(parse_with("class C {\n  static A := 1,\n    B := 2\n}\n", v2).is_ok());
    assert!(parse_with("class C {\n  static Template := {}\n  static Template.Framework := \"x\"\n}\n", v2).is_ok());
    assert!(parse_with("class C {\n  static id,buttons,TME\n    ,hovered,pressed\n}\n", v1).is_ok());
    assert!(parse_with("class C {\n  bus := Array(), recorder := , option :=\n    , cb :=\n}\n", v1).is_ok());
}

#[test]
fn wave2_v1_commas_variadics_members_and_builtins() {
    let v1 = crate::dialect::v1();
    let h1 = crate::dialect::h1();
    let v2 = crate::dialect::v2();

    assert!(parse_with("throw Exception(\"e\"), DllCall(\"CloseHandle\", \"ptr\", 0)\n", v1).is_ok());
    assert!(parse_with("throw Error(\"e\"), x := 1\n", v2).is_err());

    assert!(parse_with("++depth, obj := obj.base\n", v1).is_ok());
    assert!(parse_with("class C {\n  m(args*) {\n    this.__Data[args*] := val\n  }\n}\n", v1).is_ok());
    assert!(parse_with("f(c) {\n  return c.MaxIndex() ? c : , ErrorLevel := 0\n}\nx := 1 ? 2 :\n", v1).is_ok());
    assert!(parse_with("x := 1 ? 2 :\n", v2).is_err());

    assert!(parse_with("%NewRowNum%.Insert(v)\n%Class%.h[1] := &this\n", v1).is_ok());
    assert!(parse_with("\"\".base.__Call := \"Default__Warn\"\n", v1).is_ok());
    assert!(parse_with("\"\".base[v] := DynaCall(\"u\\\\f\")\n", h1).is_ok());

    assert!(parse_with("LV_Insert(1, \"\", \"a\")\nLV_InsertCol(1, \"\", \"Col\")\nLV_DeleteCol(1)\n", v1).is_ok());
    assert!(v1.builtins().iter().any(|b| b.name == "LV_Insert"));
    assert!(v1.builtins().iter().any(|b| b.name == "LV_InsertCol"));
    assert!(v1.builtins().iter().any(|b| b.name == "LV_DeleteCol"));
    assert!(parse_with("DynaCall(\"user32\\\\MessageBoxW\")\n", h1).is_ok());
}

#[test]
fn wave3_class_members_extends_class_and_v2_maybe_super() {
    let v1 = crate::dialect::v1();
    let v2 = crate::dialect::v2();
    let v21 = crate::dialect::v2_1();

    assert!(parse_with("class C {\n  Class => 1\n  Static := false\n}\n", v2).is_ok());
    assert!(parse_with("class C {\n  Class => this.m\n}\n", v21).is_ok());
    assert!(parse_with("class C extends Class {\n}\n", v2).is_ok());
    assert!(parse_with("class C extends Class {\n}\n", v1).is_err());

    assert!(parse_with("#Import AHK {ComObject as HarnessReal_ComObject}\nclass C extends HarnessReal_ComObject {\n}\n", v21).is_ok());

    assert!(parse_with("f(Buf?) => { Buf: Buf? }\n", v2).is_ok());
    assert!(parse_with("f(Ptr, Buf?) => { Ptr: Ptr, Buf: Buf? }\n", v21).is_ok());
    assert!(parse_with("f() {\n  x := y?\n}\n", v2).is_err());

    assert!(parse_with("class B {\n  __Delete() {\n  }\n}\nclass C extends B {\n  __Delete() {\n    super.__Delete(), this.errCode := 1\n  }\n}\n", v21).is_ok());
}

#[test]
fn wave3_v1_decls_commas_index_question_and_strings() {
    let v1 = crate::dialect::v1();
    let h1 = crate::dialect::h1();
    let v2 = crate::dialect::v2();

    assert!(parse_with("class C {\n  static a := 1, b, c := 2\n}\n", v1).is_ok());
    assert!(parse_with("f() {\n  Static 1\n  1 := \"a\"\n}\n", v1).is_ok());
    assert!(parse_with("f() {\n  static a, b\n    := 1\n}\n", v1).is_ok());
    assert!(parse_with("f(a) {\n  If (a)\n    , x := 1\n    , y := 2\n}\n", v1).is_ok());
    assert!(parse_with("f(a\n  , b=\"\") {\n}\n", v1).is_ok());
    assert!(parse_with("%x%y --\n", v1).is_ok());
    assert!(parse_with("class C {\n  m(k) {\n    this[k] = this[k].Sub()\n  }\n}\n", v1).is_ok());
    assert!(parse_with("f(a) {\n  a\n  ? MsgBox(1)\n  : MsgBox(2)\n}\nMsgBox(x) {\n}\n", v1).is_ok());
    assert!(parse_with("s := \"1,2\n  ,3,4\"\n", v1).is_ok());
    assert!(parse_with("s := \"abc\ndef\n", v1).is_err());
    assert!(parse_with("s := \"1,2\n  ,3,4\"\n", h1).is_ok());
    assert!(parse_with("s := \"1,2\n  ,3,4\"\n", v2).is_err());
}

#[test]
fn wave4_v2_v2_1_and_v1_rules() {
    let v1 = crate::dialect::v1();
    let v2 = crate::dialect::v2();
    let v21 = crate::dialect::v2_1();

    // v2/v2.1 fixes: leading array comma across newlines, ternary continuation, empty fat-arrow, IsSet((a,b)).
    assert!(parse_with("a := [\n  , 1\n  , 2\n]\n", v21).is_ok());
    assert!(parse_with("x := (1 ? obj.prop\n  : 2)\n", v2).is_ok());
    assert!(parse_with("IsSet((a, b))\n", v21).is_ok());
    assert!(parse_with("f(() =>)\n", v21).is_ok());

    // v1 fixes: shadowed builtin, multi-block switch, labeled break, object literal keys,
    // continuation ops, keyword vars, %a%_%b% := % %b%, SetFormat .2, EnvSub 1970.
    assert!(parse_with("func() {\n  return 1\n}\nfunc()\n", v1).is_ok());
    assert!(parse_with("f(n) {\n  switch n {\n    default: {\n      x := 1\n    }\n    {\n      x := 2\n    }\n  }\n}\n", v1).is_ok());
    assert!(parse_with("Loop {\n  Break, Outer\n}\n", v1).is_ok());
    assert!(parse_with("x := {-2:0, 1:3:2:4, (\"a\"): 1}\n", v1).is_ok());
    assert!(parse_with("a\n  := 1\nvar :=\n  !2\nx := \"m_\" ++ id\n", v1).is_ok());
    assert!(parse_with("Class=Win32\nSwitch = 0\nf() {\n  Local this, local that\n  local Global, x\n}\nfor k, 0 in obj {\n}\n", v1).is_ok());
    assert!(parse_with("%a%_%b% := % %b%\nSetFormat, FloatFast, .2\nEnvSub, t, 1970, seconds\n", v1).is_ok());
    assert!(parse_with("f() {\n  Goto(1)\n  path ?: path=%A_ScriptDir%\n  this[k](true) := tmp\n}\nGoto(x) {\n  return x\n}\n", v1).is_ok());
    // Dialect isolation: v1-only forms remain refused in v2.
    assert!(parse_with("path ?: path := 1\n", v2).is_err());
    assert!(parse_with("Loop {\n  Break, Outer\n}\n", v2).is_err());
}

#[test]
fn a_declaration_names_a_variable_and_may_give_it_a_value() {
let statements = parse("global g, h := 1").expect("parses");
let Node::Declare { scope, names, .. } = &statements[0] else {
    panic!("a declaration")
};
assert_eq!(*scope, DeclareKind::Global);
assert_eq!(names.len(), 2);
assert_eq!(names[0].name, "g");
assert!(names[0].value.is_none());
assert_eq!(names[1].name, "h");
assert!(names[1].value.is_some());
}

#[test]
fn a_bare_global_is_the_mode_of_the_function() {
let statements = parse("f() {\n  global\n  g := 1\n}").expect("parses");
let Node::FunctionDef(fd) = &statements[0] else {
    panic!("a definition")
};
let declarations = &fd.declarations;
assert!(declarations.assume_global);
assert!(declarations.globals.is_empty());
}

#[test]
fn a_class_with_an_init_and_variables_is_an_error() {
// Measured on the binary of v2.0.19: v2 makes the
// `__Init` that carries the variables, and the two cannot both be
// there.
let error =
    parse("class Thing {\n  value := 1\n  __Init() {\n  }\n}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: Thing.Prototype.__Init"
);
// The line of the failure is the line of the declaration of the
// method, the line of the name.
assert_eq!(error.line, 3);
}

#[test]
fn the_properties_that_come_after_the_init_are_taken() {
// Measured on the binary of v2.0.19: the `__Init` that
// carries the properties is made when the properties come before the
// `__Init`, and the ones that come after it are taken.
parse("class Thing {\n  __Init() {\n  }\n  value := 1\n}").expect("parses");
}

#[test]
fn a_class_with_a_static_init_is_an_error() {
// Measured on the binary of v2.0.19: every class has
// an automatic initialiser, and a static `__Init` of its own is a
// duplicate of it.
let error = parse("class Thing {\n  static __Init() {\n  }\n}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: Thing.__Init"
);
// The line of the failure is the line of the declaration of the
// method, the line of the name.
assert_eq!(error.line, 2);
// The instance `__Init` is another thing: it is the constructor of
// the class, and v2 takes it.
parse("class Thing {\n  __Init() {\n  }\n}").expect("parses");
}

#[test]
fn a_class_with_two_methods_of_the_same_name_is_an_error() {
// Measured on the binary of v2.0.19: a name may be
// declared only once, and the failure is at the second one.
let error =
    parse("class Thing {\n  Foo() {\n  }\n  Foo() {\n  }\n}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: Thing.Prototype.Foo"
);
assert_eq!(error.line, 4);
}

#[test]
fn a_class_with_two_static_methods_of_the_same_name_is_an_error() {
// Measured on the binary of v2.0.19: a method of the
// class and a method of an instance are two names and not one, and
// the name of a method of the class is the name of the class and the
// name of it.
let error = parse("class Thing {\n  static Foo() {\n  }\n  static Foo() {\n  }\n}")
    .expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: Thing.Foo"
);
assert_eq!(error.line, 4);
}

#[test]
fn a_class_with_two_properties_of_the_same_name_is_an_error() {
// Measured on the binary of v2.0.19: the name of a
// property is the name of it, and not the name of the class with it.
let error = parse("class Thing {\n  value := 1\n  value := 2\n}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: value"
);
assert_eq!(error.line, 3);
}

#[test]
fn a_class_with_two_static_properties_of_the_same_name_is_an_error() {
let error = parse("class Thing {\n  static value := 1\n  static value := 2\n}")
    .expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: value"
);
assert_eq!(error.line, 3);
}

#[test]
fn the_case_of_a_name_does_not_count() {
// Measured on the binary of v2.0.19: the names of a
// class are the names in lower case, and the failure names the one
// that was written.
let error =
    parse("class Thing {\n  Foo() {\n  }\n  foo() {\n  }\n}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: Thing.Prototype.foo"
);
}

#[test]
fn a_method_and_a_property_of_the_same_name_are_taken() {
// Measured on the binary of v2.0.19: the methods and
// the properties of a class are two tables and not one.
parse("class Thing {\n  Foo() {\n  }\n  Foo := 1\n}").expect("parses");
parse("class Thing {\n  Foo := 1\n  Foo() {\n  }\n}").expect("parses");
}

#[test]
fn a_static_method_and_an_instance_method_of_the_same_name_are_taken() {
// Measured on the binary of v2.0.19: the methods of the
// class and the methods of an instance are two tables and not one.
parse("class Thing {\n  Foo() {\n  }\n  static Foo() {\n  }\n}").expect("parses");
}

#[test]
fn the_first_duplicate_of_the_body_is_the_one_that_is_reported() {
// Measured on the binary of v2.0.19: the duplicates are
// refused while the body is read, and the first one of them is the
// one that is reported.
let error = parse("class Thing {\n  Foo() {\n  }\n  Foo() {\n  }\n  static __Init() {\n  }\n}")
    .expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: Thing.Prototype.Foo"
);
assert_eq!(error.line, 4);
}

#[test]
fn a_class_with_two_inits_is_an_error() {
// Measured on the binary of v2.0.19: the `__Init` of an
// instance is a name of the prototype, and it may be declared once.
let error = parse("class Thing {\n  __Init() {\n  }\n  __Init() {\n  }\n}")
    .expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: Thing.Prototype.__Init"
);
assert_eq!(error.line, 4);
}

#[test]
fn a_super_outside_a_class_is_an_error() {
// Measured on the binary of v2.0.19.
let error = parse("super.m()").expect_err("does not parse");
assert_eq!(
    error.message,
    "\"Super\" is valid only inside a class.\n     Specifically: super.m()"
);
}

#[test]
fn the_text_of_a_refused_super_is_the_source() {
let error = parse("super.m(1, 2)").expect_err("does not parse");
assert_eq!(
    error.message,
    "\"Super\" is valid only inside a class.\n     Specifically: super.m(1, 2)"
);
}

#[test]
fn the_text_of_a_refused_super_keeps_the_quotes() {
let error = parse("super[\"x\"]").expect_err("does not parse");
assert_eq!(
    error.message,
    "\"Super\" is valid only inside a class.\n     Specifically: super[\"x\"]"
);
}

#[test]
fn a_super_that_has_no_member_is_an_error() {
let error = parse("class C {\n  m() {\n    return super\n  }\n}").expect_err("does not parse");
assert_eq!(error.message, "Syntax error.\n     Specifically: super");
}

#[test]
fn a_super_alone_outside_a_class_is_the_call_of_the_keyword() {
let error = parse("super").expect_err("does not parse");
assert_eq!(
    error.message,
    "\"Super\" is valid only inside a class.\n     Specifically: super()"
);
}

#[test]
fn the_super_of_an_expression_names_the_text_that_was_written() {
// Measured on the binary of v2.0.19: in an expression
// the text of the `super` is the source, and the parentheses of a
// call are not there.
let error = parse("x := super.x").expect_err("does not parse");
assert_eq!(
    error.message,
    "\"Super\" is valid only inside a class.\n     Specifically: super.x"
);
}

#[test]
fn a_dot_with_a_space_before_it_reaches_into_the_value() {
// Measured on the binary of v2.0.19: the space that
// comes after the dot is what tells, and the one that comes before
// it does not matter.
let statements = parse("y := o .x").expect("parses");
assert!(
    matches!(&statements[0], Node::Assign { value, .. } if matches!(&**value, Node::Property { name, .. } if name == "x"))
);
}

#[test]
fn a_name_that_is_a_statement_calls_the_method() {
// Measured on the binary of v2.0.19: a name that is a
// statement is a call, and the parentheses may be left out.
let statements = parse("o .x").expect("parses");
assert!(
    matches!(&statements[0], Node::MethodCall { name, arguments, .. } if name == "x" && arguments.is_empty())
);
}

#[test]
fn a_dot_with_a_space_after_it_joins_two_values() {
let statements = parse("x := a . b").expect("parses");
assert!(
    matches!(&statements[0], Node::Assign { value, .. } if matches!(&**value, Node::Binary { op: BinaryOp::Concat, .. }))
);
}

#[test]
fn a_dot_with_a_space_after_it_and_none_before_it_is_an_error() {
// v2 refuses the line: "This line does not contain a recognized
// action.\n     Specifically: o. x := 1".
let error = parse("o. x := 1").expect_err("does not parse");
assert!(!error.message.is_empty());
}

#[test]
fn a_bare_global_that_is_not_the_first_line_is_an_error() {
// Measured on the binary of v2.0.19.
let error = parse("f() {\n  x := 1\n  global\n}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Unexpected declaration.\n     Specifically: global"
);
}

#[test]
fn a_bare_local_is_an_error() {
let error = parse("f() {\n  local\n}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Unexpected declaration.\n     Specifically: local"
);
}

#[test]
fn a_local_outside_a_function_is_an_error() {
let error = parse("local l").expect_err("does not parse");
assert_eq!(
    error.message,
    "Unexpected declaration.\n     Specifically: local l"
);
}

#[test]
fn a_declaration_of_a_parameter_is_an_error() {
let error = parse("f(p) {\n  global p\n}").expect_err("does not parse");
assert_eq!(
    error.message,
    "This global variable declaration conflicts with an existing parameter.\n     Specifically: p"
);
}

#[test]
fn the_names_of_a_declaration_are_read_when_the_script_is_read() {
// A declaration inside a block takes effect for the whole function.
let statements = parse("f() {\n  if 1 {\n    global g\n  }\n}").expect("parses");
let Node::FunctionDef(fd) = &statements[0] else {
    panic!("a definition")
};
let declarations = &fd.declarations;
assert!(declarations.globals.contains("g"));
}

#[test]
fn a_label_is_a_statement_of_its_own() {
// Measured on the binary of v2.0.19: a label is a
// name and a colon, and it names a line of the script.
let statements = parse("done:").expect("parses");
assert!(matches!(&statements[0], Node::Label { name, .. } if name == "done"));
}

#[test]
fn the_name_of_a_label_may_begin_with_a_number() {
// Measured on the binary of v2.0.19: the name of a
// label is of letters, of digits and of the underscore, and it may
// begin with a digit.
let statements = parse("1abc:").expect("parses");
assert!(matches!(&statements[0], Node::Label { name, .. } if name == "1abc"));
}

#[test]
fn the_name_of_a_label_may_carry_any_character_that_is_not_ascii() {
// Measured on the binary of the v2.0.33: the name of a label carries any
// character that is not ASCII, and the `_1★a★b★c:` is a label that the
// official loads. The upstream says the same in its
// `IS_IDENTIFIER_CHAR`: a character above the ASCII is one.
let statements = parse("_1★a★b★c:").expect("parses");
assert!(matches!(&statements[0], Node::Label { name, .. } if name == "_1★a★b★c"));
}

#[test]
fn a_label_with_a_name_that_is_not_one_holds_no_action() {
// Measured on the binary of v2.0.19: a name with a
// dash is not the name of a label, and the line that holds it holds
// no action.
let error = parse("a-b:").expect_err("does not parse");
assert_eq!(
    error.message,
    "This line does not contain a recognized action.\n     Specifically: a-b:"
);
}

#[test]
fn a_label_with_a_space_before_the_colon_holds_no_action() {
let error = parse("done :").expect_err("does not parse");
assert_eq!(
    error.message,
    "This line does not contain a recognized action.\n     Specifically: done :"
);
}

#[test]
fn a_label_with_other_code_on_its_line_holds_no_action() {
let error = parse("done: x := 1").expect_err("does not parse");
assert_eq!(
    error.message,
    "This line does not contain a recognized action.\n     Specifically: done: x := 1"
);
}

#[test]
fn a_label_that_is_written_twice_is_refused() {
// Measured on the binary of v2.0.19: the load
// refuses the second label of a name.
let error = parse("done:\ndone:").expect_err("does not parse");
assert_eq!(error.message, "Duplicate label.\n     Specifically: done");
assert_eq!(error.line, 2);
}

#[test]
fn a_label_of_another_scope_may_have_the_name_of_one() {
let statements = parse("f() {\n  done:\n}\ndone:").expect("parses");
assert_eq!(statements.len(), 2);
}

#[test]
fn a_goto_needs_a_parameter() {
// Measured on the binary of v2.0.19: the load
// refuses the `Goto` that has none.
let error = parse("Goto").expect_err("does not parse");
assert_eq!(
    error.message,
    "\"Goto\" requires at least 1 parameter.\n     Specifically: Goto"
);
}

#[test]
fn a_goto_takes_one_parameter() {
let error = parse("Goto a, b").expect_err("does not parse");
assert_eq!(
    error.message,
    "\"Goto\" accepts at most 1 parameter.\n     Specifically: Goto a, b"
);
}

#[test]
fn a_class_may_not_be_declared_inside_a_function() {
// Measured on the binary of v2.0.19: a function may
// not contain a class, and the line of the class is the one that is
// named.
let error = parse("F() {\n    class C {\n    }\n}\n").expect_err("does not parse");
assert_eq!(
    error.message,
    "Functions cannot contain classes.\n     Specifically: class C {"
);
assert_eq!(error.line, 2);
// A method is a function too.
let error = parse("class C {\n    Make() {\n        class D {\n        }\n    }\n}\n")
    .expect_err("does not parse");
assert_eq!(
    error.message,
    "Functions cannot contain classes.\n     Specifically: class D {"
);
// A class at the top level is fine, and so is one inside a block.
parse("class C {\n}\n").expect("parses");
parse("try {\n    class C {\n    }\n} catch Any as err {\n}\n").expect("parses");
}

#[test]
fn a_class_may_be_declared_inside_a_class() {
// Measured on the binary of v2.0.19: the name of a
// class inside a class is the name of the class that holds it and
// the name of it.
let statements = parse("class Outer {\n    class Inner {\n    }\n}\n").expect("parses");
let Node::ClassDef(cd) = &statements[0] else {
    panic!("a class")
};
assert_eq!(cd.name, "Outer");
assert_eq!(cd.nested.len(), 1);
let Node::ClassDef(inner) = &cd.nested[0] else {
    panic!("a class")
};
assert_eq!(inner.name, "Outer.Inner");
}

#[test]
fn a_property_of_a_class_may_have_a_getter_and_a_setter() {
// Measured on the binary of v2.0.19: the body of the
// getter and of the setter is an expression after the arrow of v2,
// and a block of statements between braces.
let statements = parse("class C {\n    value {\n        get => 1\n    }\n}\n").expect("parses");
let Node::ClassDef(cd) = &statements[0] else {
    panic!("a class")
};
let accessors = &cd.accessors;
assert_eq!(accessors.len(), 1);
assert_eq!(accessors[0].name, "value");
assert!(accessors[0].getter.is_some());
assert!(accessors[0].setter.is_none());
// The getter without a body is refused.
let error =
    parse("class C {\n    value {\n        get\n    }\n}\n").expect_err("does not parse");
assert_eq!(
    error.message,
    "Not a valid property getter/setter.\n     Specifically: get"
);
// The duplicate of a property is refused. Measured on the binary of
// v2.0.33: the refusal names the class, the prototype and the accessor.
let error =
        parse("class C {\n    value {\n        get => 1\n    }\n    value {\n        get => 2\n    }\n}\n")
            .expect_err("does not parse");
assert_eq!(
    error.message,
    "Duplicate declaration.\n     Specifically: C.Prototype.value.get"
);
}

#[test]
fn the_name_of_a_label_is_the_text_of_the_parameter() {
// Measured on the binary of v2.0.19: the parameter of
// a `Goto` is not an expression: it is the name of a label, and it
// is read as the text of it.
//
// Measured on the binary of v2.0.19: the label that is
// not there is refused at the load, and the text of the parameter is
// the name that the refusal carries.
let error = parse("Goto \"done\"").expect_err("does not parse");
assert_eq!(
    error.message,
    "Label not found in current scope.\n     Specifically: \"done\""
);
// Measured on the binary of v2.0.19: the parenthesis that is
// not spaced is the expression whose value is the label, and the load does
// not resolve it -- `Goto(done)` is the jump of a computed label, and the
// `Goto (done)` of the spaced parenthesis is the literal label "(done)",
// which is the refusal above with the parenthesis in the name.
let statements = parse("Goto(done)").expect("parses");
assert!(matches!(statements[0], Node::GotoComputed { .. }));
}

#[test]
fn the_break_that_has_no_loop_around_it_is_refused() {
// Measured on the binary of v2.0.19: the `break` and
// the `continue` need a loop around them, and the script is refused
// at the load when there is none.
let error = parse("break").expect_err("does not parse");
assert_eq!(error.message, "Break/Continue must be enclosed by a Loop.");
let error = parse("continue").expect_err("does not parse");
assert_eq!(error.message, "Break/Continue must be enclosed by a Loop.");
// The body of a function is a scope of its own: the loop that holds
// the function is not around the `break` of it.
let error = parse("f() {\n    break\n}").expect_err("does not parse");
assert_eq!(error.message, "Break/Continue must be enclosed by a Loop.");
}

#[test]
fn the_break_inside_a_loop_is_not_refused() {
parse("Loop 3 {\n    break\n}").expect("parses");
parse("x := 0\nwhile (x < 3) {\n    x += 1\n    break\n}").expect("parses");
parse("for v in [1, 2] {\n    break\n}").expect("parses");
parse("Loop 3 {\n    if (1) {\n        break\n    }\n}").expect("parses");
}

#[test]
fn the_question_that_has_no_colon_says_so() {
// Measured on the binary of v2.0.19: the question
// that has no colon says so, and the text that is named begins at
// the question mark.
let error = parse("x := 1 ? 2").expect_err("does not parse");
assert_eq!(
    error.message,
    "A \"?\" is missing its \":\"\n     Specifically: ? 2"
);
}

#[test]
fn the_colon_that_is_left_over_says_so() {
// Measured on the binary of v2.0.19: the colon that is
// left over after an expression is the colon of a question that is
// not there.
let error = parse("x := 1 : 2").expect_err("does not parse");
assert_eq!(error.message, "A \":\" is missing its \"?\"");
}

#[test]
fn the_definition_of_the_fat_arrow_that_has_no_body_is_refused() {
// Measured on the binary of v2.0.19: the definition
// that has no body says so, and the text that is named is the
// definition.
let error = parse("f(a) =>").expect_err("does not parse");
assert_eq!(
    error.message,
    "Invalid function declaration.\n     Specifically: f(a) =>"
);
}

#[test]
fn the_reserved_word_that_may_not_be_the_name_of_a_variable_says_so() {
// Measured on the binary of v2.0.19: the word `until`
// is reserved and may not be the name of a variable; the words that
// are not operators are a "Syntax error."; and the words that are
// reserved for a future of v2 say "Unexpected reserved word.". The
// text that is named is the word alone.
let error = parse("until := 1").expect_err("does not parse");
assert_eq!(
    error.message,
    "The following reserved word must not be used as a variable name:\n\"until\""
);
let error = parse("not := 1").expect_err("does not parse");
assert_eq!(error.message, "Syntax error.\n     Specifically: not");
let error = parse("as := 1").expect_err("does not parse");
assert_eq!(
    error.message,
    "Unexpected reserved word.\n     Specifically: as"
);
}

#[test]
fn the_bare_until_wants_a_condition() {
// Measured on the binary of v2.0.19: the bare `until`
// wants a condition, and it says so in its own words.
let error = parse("until").expect_err("does not parse");
assert_eq!(
    error.message,
    "\"Until\" requires at least 1 parameter.\n     Specifically: until"
);
// The binary crashes when the `until` has a condition, and the tree
// refuses it there.
let error = parse("until (1)").expect_err("does not parse");
assert_eq!(error.message, "Unexpected \"Until\"");
}

#[test]
fn the_reserved_word_that_is_not_wanted_names_itself() {
// Measured on the binary of v2.0.19: the words that
// may not be the name of a variable say so.
let error = parse("x := 1 else").expect_err("does not parse");
assert_eq!(
    error.message,
    "The following reserved word must not be used as a variable name:\n\"else\""
);
}

#[test]
fn the_reserved_word_of_the_future_of_v2_is_named() {
// Measured on the binary of v2.0.19: `in` and
// `contains` are reserved for a future of v2, and the text that is
// named is the rest of the line, from the word.
let error = parse("x := 1 in").expect_err("does not parse");
assert_eq!(
    error.message,
    "Unexpected reserved word.\n     Specifically: in"
);
}

#[test]
fn the_word_that_is_not_an_operator_is_a_syntax_error() {
// Measured on the binary of v2.0.19: `not` and `super`
// are not operators, and the text that is named is the rest of the
// line, from the word.
let error = parse("x := 1 not").expect_err("does not parse");
assert_eq!(error.message, "Syntax error.\n     Specifically: not");
}

#[test]
fn v2_has_no_cast() {
// Measured on the binary of v2.0.19: the word `as` is
// a reserved word, and v2 has no cast.
let error = parse("x := 1 as Integer").expect_err("does not parse");
assert_eq!(
    error.message,
    "Unexpected reserved word.\n     Specifically: as Integer"
);
}

#[test]
fn the_parenthesis_holds_a_list_of_the_values() {
// Measured on the binary of v2.0.19: a parenthesis
// holds a list of the values, and the value of the list is the last
// of them.
let statements = parse("x := (\"a\", \"b\")").expect("parses");
let Node::Assign { value, .. } = &statements[0] else {
    panic!("an assignment");
};
assert!(matches!(&**value, Node::Group { items, .. } if items.len() == 2));
// The list of one item is the value of that item.
let statements = parse("x := (\"a\")").expect("parses");
let Node::Assign { value, .. } = &statements[0] else {
    panic!("an assignment");
};
assert!(matches!(&**value, Node::Literal { .. }));
}

#[test]
fn the_group_of_nothing_is_a_syntax_error() {
// Measured on the binary of v2.0.19: the list of
// nothing is a "Syntax error.", and the parenthesis that closes it
// is named.
let error = parse("x := ()").expect_err("does not parse");
assert_eq!(error.message, "Syntax error.\n     Specifically: )");
}

#[test]
fn the_comma_at_the_end_of_a_list_is_a_syntax_error() {
// Measured on the binary of v2.0.19: a comma at the
// end of the list is a "Syntax error.", and the parenthesis that
// closes the list is named.
let error = parse("x := (\"a\",)").expect_err("does not parse");
assert_eq!(error.message, "Syntax error.\n     Specifically: )");
}

#[test]
fn the_name_with_a_space_and_a_parenthesis_is_a_command() {
// Measured on the binary of v2.0.19: the parenthesis
// that is spaced is not the list of the arguments of a call, and the
// group is one parameter of the command.
let statements = parse("MyFunc (\"a\", \"b\")").expect("parses");
let Node::Call {
    name, arguments, ..
} = &statements[0]
else {
    panic!("a call");
};
assert_eq!(name, "MyFunc");
assert_eq!(arguments.len(), 1);
assert!(matches!(&arguments[0], Node::Group { items, .. } if items.len() == 2));
// The call that is written without the space keeps its arguments.
let statements = parse("MyFunc(\"a\", \"b\")").expect("parses");
let Node::Call {
    name, arguments, ..
} = &statements[0]
else {
    panic!("a call");
};
assert_eq!(name, "MyFunc");
assert_eq!(arguments.len(), 2);
}

#[test]
fn the_parameter_that_is_not_there_keeps_its_place() {
// Measured on the binary of v2.0.19: the parameter
// that is not there keeps its place, and it has no value.
let statements = parse("MyFunc \"a\",, \"b\"").expect("parses");
let Node::Call {
    name, arguments, ..
} = &statements[0]
else {
    panic!("a call");
};
assert_eq!(name, "MyFunc");
assert_eq!(arguments.len(), 3);
assert!(matches!(&arguments[1], Node::Empty { .. }));
// The commas at the end of the parameters add nothing.
let statements = parse("MyFunc \"a\",,").expect("parses");
let Node::Call {
    name, arguments, ..
} = &statements[0]
else {
    panic!("a call");
};
assert_eq!(name, "MyFunc");
assert_eq!(arguments.len(), 1);
}

#[test]
fn the_value_that_is_not_there_in_a_group_is_a_syntax_error() {
// Measured on the binary of v2.0.19: the value that
// is not there in the list of a group is a "Syntax error.", and the
// comma that follows it is named.
let error = parse("x := (\"a\",, \"c\")").expect_err("does not parse");
assert_eq!(error.message, "Syntax error.\n     Specifically: , \"c\")");
let error = parse("x := (,\"c\")").expect_err("does not parse");
assert_eq!(error.message, "Syntax error.\n     Specifically: ,\"c\")");
}

#[test]
fn the_comma_ends_the_expression_of_a_statement() {
// Measured on the binary of v2.0.19: the expression of
// a statement ends at the comma, and the rest of the line is the
// list of v1.
let statements = parse("x := 1, 2").expect("parses");
assert_eq!(statements.len(), 2);
assert!(matches!(&statements[0], Node::Assign { .. }));
let Node::Legacy { items, .. } = &statements[1] else {
    panic!("the list of v1");
};
assert_eq!(items.len(), 1);
// The call of a statement is one too.
let statements = parse("f(), 2").expect("parses");
assert_eq!(statements.len(), 2);
assert!(matches!(&statements[0], Node::Call { .. }));
let Node::Legacy { items, .. } = &statements[1] else {
    panic!("the list of v1");
};
assert_eq!(items.len(), 1);
}

#[test]
fn the_expression_of_a_statement_goes_on() {
// Measured on the binary of v2.0.19: the expression of
// a statement begins with the call, and the operators that follow
// it are a part of it.
let statements = parse("f() + 1").expect("parses");
let Node::Expression { value, .. } = &statements[0] else {
    panic!("an expression");
};
assert!(matches!(
    &**value,
    Node::Binary {
        op: BinaryOp::Add,
        ..
    }
));
}

#[test]
fn the_name_with_a_comma_is_a_call_that_is_not_written() {
// Measured on the binary of v2.0.19: the name of a
// command of v2 is followed by a space or a parenthesis, and the
// comma that is there instead of the space is refused.
let error = parse("x, 2").expect_err("does not parse");
assert_eq!(
    error.message,
    "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: x, 2"
);
}

#[test]
fn the_number_that_is_at_the_start_of_a_statement_is_a_call() {
// Measured on the binary of v2.0.19: the number that is
// at the start of a statement and that is followed by a comma is a
// call of v2 that is not written.
let error = parse("1, 2").expect_err("does not parse");
assert_eq!(
    error.message,
    "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: 1, 2"
);
// The number that carries a point is not a name, and the line holds
// no action.
let error = parse("1.5, 2").expect_err("does not parse");
assert_eq!(
    error.message,
    "This line does not contain a recognized action.\n     Specifically: 1.5, 2"
);
}

#[test]
fn the_member_that_has_parentheses_is_an_expression() {
// Measured on the binary of v2.0.19: the member that
// has parentheses is an expression, and the comma ends it.
let statements = parse("t.Method(), 2").expect("parses");
assert_eq!(statements.len(), 2);
assert!(matches!(&statements[0], Node::MethodCall { .. }));
let Node::Legacy { items, .. } = &statements[1] else {
    panic!("the list of v1");
};
assert_eq!(items.len(), 1);
}

#[test]
fn the_member_that_has_no_parentheses_is_a_command() {
// Measured on the binary of v2.0.19: the member that
// has no parentheses is a command of v2, and the rest of the line is
// the list of its arguments.
let statements = parse("t.Method 2").expect("parses");
let Node::MethodCall { arguments, .. } = &statements[0] else {
    panic!("a method");
};
assert_eq!(arguments.len(), 1);
// The comma that comes right after the member with no space is not
// one of the arguments, and the line holds no action.
let error = parse("t.Method, 2").expect_err("does not parse");
assert_eq!(
    error.message,
    "This line does not contain a recognized action.\n     Specifically: t.Method, 2"
);
}

#[test]
fn the_line_that_ends_with_a_comma_continues_on_the_next_one() {
// Measured on the binary of v2.0.19: the line that
// ends with a comma continues on the next one, and the list of v1
// goes on with it.
let statements = parse("x := 1,\n2").expect("parses");
assert_eq!(statements.len(), 2);
assert!(matches!(&statements[0], Node::Assign { .. }));
let Node::Legacy { items, .. } = &statements[1] else {
    panic!("the list of v1");
};
assert_eq!(items.len(), 1);
}

#[test]
fn the_parameter_that_is_not_there_in_a_call_keeps_its_place() {
// Measured on the binary of v2.0.19: the parameter
// that is not there keeps its place in the list of the arguments of
// a call, and it has no value.
let statements = parse("MyFunc(\"a\",, \"b\")").expect("parses");
let Node::Call { arguments, .. } = &statements[0] else {
    panic!("a call");
};
assert_eq!(arguments.len(), 3);
assert!(matches!(&arguments[1], Node::Empty { .. }));
// The one that is the last is dropped: the commas at the end of the
// list add nothing.
let statements = parse("MyFunc(\"a\",)").expect("parses");
let Node::Call { arguments, .. } = &statements[0] else {
    panic!("a call");
};
assert_eq!(arguments.len(), 1);
let statements = parse("MyFunc(,)").expect("parses");
let Node::Call { arguments, .. } = &statements[0] else {
    panic!("a call");
};
assert_eq!(arguments.len(), 0);
}

#[test]
fn the_object_literal_may_be_written_in_more_than_one_line() {
// Measured on the binary of v2.0.19: the literal of an
// object may be written in more than one line: the property may be
// on the line that follows the brace that opens it, and the brace
// that closes it may be on a line of its own.
parse("x := {\n}").expect("parses");
parse("x := {a: 1\n}").expect("parses");
parse("x := {\na: 1}").expect("parses");
parse("x := {a: 1,\nb: 2}").expect("parses");
}

#[test]
fn the_properties_of_an_object_are_separated_by_commas() {
// Measured on the binary of v2.0.19: the newline is
// not a separator between the properties of an object, and the token
// that is there instead of the comma is the name of a property that
// is not there.
let error = parse("x := {a: 1 b: 2}").expect_err("does not parse");
assert_eq!(error.message, "Invalid property name in object literal.");
let error = parse("x := {a: 1\nb: 2}").expect_err("does not parse");
assert_eq!(error.message, "Invalid property name in object literal.");
}

#[test]
fn the_name_of_a_property_may_be_built_by_the_script() {
// Measured on the binary of v2.0.33: the name of a property may be the
// text that is written and the value of an expression, joined without a
// space between them: the `{key%var%: 1}` is the property "keyC" when the
// value of `var` is "C".
parse("x := {key%var%: 1}").expect("parses");
parse("x := {%var%: 1}").expect("parses");
// The space between the name and the percent sign is what tells that the
// name is over.
let error = parse("x := {key %var%: 1}").expect_err("does not parse");
assert_eq!(error.message, "Invalid property name in object literal.");
}

#[test]
fn a_word_that_begins_a_name_that_the_script_builds_is_not_an_operator() {
// Measured on the binary of the v2.0.33: a word of the language that is
// followed by a percent sign is not an operator: it is the beginning of a
// name that the script builds. The `is%mytype%(3)` is the call of the
// name "isInteger" when the value of `mytype` is "Integer", and the
// `IsInteger(3)` is the function of the v2 that answers it.
parse("x := is%mytype%(3)").expect("parses");
parse("x := and%i%").expect("parses");
parse("x := or%i%").expect("parses");
parse("x := true%i%").expect("parses");
parse("x := class%i%").expect("parses");
parse("x := if%i%").expect("parses");
parse("x := return%i%").expect("parses");
// The space between the word and the percent sign is what tells that the
// name is over: the `is %i%` is the operator and the value.
parse("x := 1 is %i%").expect("parses");
}

#[test]
fn the_name_of_the_property_that_is_not_there() {
// Measured on the binary of v2.0.19: the comma that
// opens the list of the properties is the name that is not there,
// and the name that is not a name is refused.
let error = parse("x := {, a: 1}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Missing \"propertyname:\" in object literal."
);
let error = parse("x := {1.5: 1}").expect_err("does not parse");
assert_eq!(error.message, "Invalid property name in object literal.");
}

#[test]
fn the_brace_that_follows_a_value_opens_the_literal_of_an_object() {
// Measured on the binary of v2.0.19: the brace that
// follows a value opens the literal of an object, and not a block:
// the literal that is not closed is the failure.
let error = parse("x := 1 {").expect_err("does not parse");
assert_eq!(error.message, "Missing \"}\"\n     Specifically: x := 1 {");
let error = parse("Two (a, b) {").expect_err("does not parse");
assert_eq!(
    error.message,
    "Missing \"}\"\n     Specifically: Two (a, b) {"
);
}

#[test]
fn the_brace_that_follows_a_value_and_that_is_closed_is_unexpected() {
// Measured on the binary of v2.0.19: the literal that
// is closed is a second value in a row, and the brace is the one that
// is not wanted. The properties inside it are not read: the brace is
// the failure, and not them.
let error = parse("x := 1 {}").expect_err("does not parse");
assert_eq!(error.message, "Unexpected \"{\"");
let error = parse("x := 1 { a: 1 }").expect_err("does not parse");
assert_eq!(error.message, "Unexpected \"{\"");
}

#[test]
fn the_character_that_is_illegal_says_what_it_is() {
// Measured on the binary of v2.0.19: the hash and the
// semicolon that are glued to a token are illegal characters in an
// expression, and the text that is named begins at them.
let error = parse("x := 1#c").expect_err("does not parse");
assert_eq!(
    error.message,
    "Illegal character in expression.\n     Specifically: #c"
);
let error = parse("x := 1;c").expect_err("does not parse");
assert_eq!(
    error.message,
    "Illegal character in expression.\n     Specifically: ;c"
);
// The one that is inside a parenthesis names the text of the
// expression that holds it.
let error = parse("if (x#c) {").expect_err("does not parse");
assert_eq!(
    error.message,
    "Illegal character in expression.\n     Specifically: #c)"
);
// The one that begins a statement is a line that holds no action.
let error = parse("f() {\n}#c").expect_err("does not parse");
assert_eq!(
    error.message,
    "This line does not contain a recognized action.\n     Specifically: #c"
);
// The one that is glued to the name that opens the statement is a
// part of it, and the whole line is named.
let error = parse("x#y := 1").expect_err("does not parse");
assert_eq!(
    error.message,
    "This line does not contain a recognized action.\n     Specifically: x#y := 1"
);
}

#[test]
fn the_brace_that_opens_a_line_opens_a_block() {
// Measured on the binary of v2.0.19: the brace that
// opens a line is a block of its own, and the statements between the
// braces run. The content may be on the line of the brace that opens
// it, and the brace that closes it is alone in its line -- unless the
// block is empty, and then the brace may be written where it is.
let statements = parse("{\n}").expect("parses");
let Node::Block { body, .. } = &statements[0] else {
    panic!("a block")
};
assert!(body.is_empty());
let statements = parse("{\nx := 1\n}").expect("parses");
let Node::Block { body, .. } = &statements[0] else {
    panic!("a block")
};
assert_eq!(body.len(), 1);
// The empty block may be written in one line.
parse("{}").expect("parses");
parse("{ }").expect("parses");
// The content may be on the line of the brace that opens it.
let statements = parse("{x := 1\n}").expect("parses");
let Node::Block { body, .. } = &statements[0] else {
    panic!("a block")
};
assert_eq!(body.len(), 1);
}

#[test]
fn the_brace_that_closes_the_block_is_alone_in_its_line() {
// Measured on the binary of v2.0.19: the brace that
// closes the block is alone in its line, and the v2 says so before it
// reads the content of the block. The text that is named is the line
// of the brace.
let error = parse("{x := 1}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Unexpected \"}\"\n     Specifically: x := 1}"
);
let error = parse("{\nx := 1 }").expect_err("does not parse");
assert_eq!(
    error.message,
    "Unexpected \"}\"\n     Specifically: x := 1 }"
);
// The block that is not closed is named, and the line that is named
// is the line of the brace that opens it.
let error = parse("{\nx := 1").expect_err("does not parse");
assert_eq!(error.message, "Missing \"}\"");
assert_eq!(error.line, 1);
}

#[test]
fn the_literal_of_an_object_is_closed_before_it_is_read() {
// Measured on the binary of v2.0.19: the v2 looks for
// the brace that closes the literal before it reads the properties
// of it, and the literal that is not closed swallows the rest of the
// script.
let error = parse("x := {\na: 1").expect_err("does not parse");
assert_eq!(
    error.message,
    "Missing \"}\"\n     Specifically: x := { a: 1"
);
assert_eq!(error.line, 1);
// The property that is not there does not hide the brace that is
// not there.
let error = parse("Send {\nEnter").expect_err("does not parse");
assert_eq!(
    error.message,
    "Missing \"}\"\n     Specifically: Send { Enter"
);
// The failures of the literal are named with the line of the brace
// that opens it, and not with the line of the property that failed.
let error = parse("x := {\na\n}").expect_err("does not parse");
assert_eq!(
    error.message,
    "Missing \"propertyname:\" in object literal."
);
assert_eq!(error.line, 1);
}

#[test]
fn the_or_maybe_wants_a_variable_on_its_left() {
// Measured on the binary of v2.0.19: the v2 refuses
// the script at the load when the left side of the or-maybe is
// another value, and it names the operator.
let error = parse("x := 1 ?? 2").expect_err("does not parse");
assert_eq!(error.message, "Syntax error.\n     Specifically: ?? 2");
let error = parse("x := o.a ?? 2").expect_err("does not parse");
assert_eq!(error.message, "Syntax error.\n     Specifically: ?? 2");
// The variable is the left side that the v2 accepts.
parse("x := y ?? 2").expect("parses");
}

#[test]
fn the_three_way_comparison_is_refused_with_the_text_of_the_signs() {
// Measured on the binary of v2.0.19: the three signs
// are the `==` and the `=`, and the operand that the comparison
// wants is not there. The text that is named begins at the operator.
let error = parse("x := 1 === 1").expect_err("does not parse");
assert_eq!(error.message, "Missing operand.\n     Specifically: === 1");
}

#[test]
fn wave5_v21_struct_module_export_and_continuation_fixes() {
let v21 = crate::dialect::v2_1();
// Struct typed array expression & empty bounds accepted in v2.1
parse_with("class S {\n    buf : u8[16 + 4]\n    dyn : u8[]\n}\n", v21).expect("v2.1 struct arrays");
// Static typed field & empty field type rejected
assert!(parse_with("class S {\n    static x : i32\n}\n", v21).is_err());
assert!(parse_with("class S {\n    x :\n}\n", v21).is_err());
// Empty #Module & invalid braced #Import rejected
assert!(parse_with("#Module\n", v21).is_err());
assert!(parse_with("#Import {MsgBox as RealMsgBox} from AHK\n", v21).is_err());
// Export variable list & reserved keyword guard
parse_with("#Module Foo\nx := 1\ny := 2\nExport x, y\n", v21).expect("export list");
assert!(parse_with("Export global x := 1\n", v21).is_err());
// v2.1 continuations: ??=, ?. on next line, (x)\n => ...
parse_with("x\n    ??= 1\n", v21).expect("v2.1 coalesce assign cont");
parse_with("o := { a: { b: 1 } }\nx := o\n    ?.a\n    ?.b\n", v21).expect("v2.1 opt dot cont");
parse_with("f := (x)\n    => x + 1\n", v21).expect("v2.1 fat arrow newline");
// Negated dialect isolation: v2 rejects ??= continuation and optional chaining
assert!(parse("x := o\n    ?.a\n").is_err());
}

#[test]
fn wave5_v2_pareto_parser_fixes() {
// 1. Maybe-unset ? before newline inside call/array
parse("f(a, b?)\n{\n    g(\n        a,\n        b?\n    )\n}\ng(x, y?) => x\n").expect("maybe unset newline");
// 2. Method named or()/and() after fat-arrow member
parse("class Big {\n    foo() => 1\n    or(x) {\n        return x\n    }\n}\n").expect("or method");
assert!(parse("a := 1\nb := 2\nx := a\nor(b)\n").is_err());
// 3. Expression statement starting with pure binary op
parse("gui_update := 1\ngui_update == 1 ? f() : g()\nf() => 1\ng() => 2\n").expect("eq ternary stmt");
// 4. Return expr inside v2 hotkey scope; comma-separated return rejected in v2
parse("INSERT::\n{\n    return Send(\"{INSERT}\")\n}\n").expect("return in hotkey");
assert!(parse("f() {\n    return 1, 2\n}\n").is_err());
// 5. Dotted catch class name
parse("class E {\n    class Err extends Error {\n    }\n}\nf() {\n    try x := 1\n    catch E.Err\n        return\n}\n").expect("dotted catch");
// 6. v2 key remap duplicate tolerance vs non-remap duplicate error
parse("a::b\nA::b\n").expect("remap case variant");
assert!(parse("a::return\nA::return\n").is_err());
// 7. Trailing empty array commas and index omitted commas
parse("x := [1, , , , ]\ny := t[\"a\", ]\nz := t[, \"b\"]\n").expect("array/index commas");
// 8. Comma-chained call property assignment
parse("f() => { a: 1 }\nf().a := 1, f().a := 2\n").expect("chained prop assign");
// 9. Stacked v2 hotstrings sharing a block vs orphan empty hotstring error
parse("#Hotstring B0\n::align::\n::assign::\n{\n    return\n}\n").expect("stacked hotstrings");
assert!(parse("::align::\n::assign::\n").is_err());
// 10. #Warn OutputDebug, spaced postfix ++, multiline string concat, global Class, top-level { global }, single-quote remap, class multiline assign
parse("#Warn All, OutputDebug\n").expect("warn outputdebug");
parse("f(g, k) {\n    g.Has(k) ? g[k] ++ : g[k] := 1\n}\n").expect("spaced postfix inc");
parse("i := 0\n++ i\n--\ti\n").expect("spaced prefix inc statement");
parse("g('a'\n'b'\n'c')\ng(s) => s\n").expect("multiline implicit concat");
parse_with(
    "class LOGFONT {\n    lfFaceNamePtr : 32\n}\n",
    crate::dialect::v2_1(),
)
.expect("v2.1 numeric struct size field");
parse("f() {\n    global Array, Class, Map\n}\n").expect("global Class");
assert!(parse("{\n    global\n}\n").is_err());
parse("q::' ; comment\n").expect("single-quote remap");
parse("class C {\n    setting\n        := 1\n}\n").expect("class multiline assign");
}

#[test]
fn wave5_v1_pareto_parser_fixes() {
let v1 = crate::dialect::v1();
// #LTrim directive
parse_with("#LTrim\n", v1).expect("v1 #LTrim");
// Dotted class field initializers & multiline :=
parse_with("class C {\n    static keys := {}\n    keys.Unidentified := 1\n    setting\n        := 2\n}\n", v1).expect("v1 class dotted/multiline");
// for k, v in % arr
parse_with("for k, v in % this.getVars\n    x := v\n", v1).expect("v1 for forced expr");
// Loop, %RegRoot%, %RegKey%, 2
parse_with("Loop, %RegRoot%, %RegKey%, 2\n{\n}\n", v1).expect("v1 loop % reg mode 2");
assert!(parse_with("Loop, %RegRoot%, %RegKey%, 3\n{\n}\n", v1).is_err());
}

#[test]
fn wave6_v21_reverse_parity_fixes() {
let v21 = crate::dialect::v2_1();
// Export OTB with class must fail in v2.1
assert!(parse_with("Export class Foo {\n}\n", v21).is_err());
// Spaced prefix ++ after non-lvalue fails with Invalid assignment, while postfix works in v2.1
assert!(parse_with("x := 0 ++ i\n", v21).is_err());
parse_with("f(i) {\n    x := i ++ 1\n}\n", v21).expect("v2.1 spaced postfix");
// Shadowed local/param/method avoids global builtin arity check & Nested arity priority
parse_with("f(StrLen) {\n    return StrLen()\n}\n", v21).expect("v2.1 shadowed builtin");
// Dynamic export/class/module-level constructs + pre-inc targets
parse_with("i := 0\n(i := IsSet(i) ? i : 0)++\n", v21).expect("v2.1 group assign postfix");
parse_with("v := 0\nw := ++v := 5\n", v21).expect("v2.1 chained preinc assign");
parse_with("f() {\n    Send \"+=\"\n}\n", v21).expect("v2.1 Send += string");
}

#[test]
fn wave6_v2_pareto_parser_fixes() {
let v2 = crate::dialect::v2();
// Hotstrings with trailing comments, braces, and stacked hotkeys
parse_with(":C:abc::xyz ; trailing comment\n", v2).expect("v2 hotstring C option + comment");
parse_with(":X:run::\n{\n    MsgBox 1\n}\n", v2).expect("v2 hotstring block body");
parse_with("^a::\n::b::\n{\n    return\n}\n", v2).expect("v2 stacked hotkey before hotstring");
// Bare true/false expression statements
parse_with("f() {\n    true\n    false\n}\n", v2).expect("v2 bare true/false statements");
// Dynamic property assignment with = and method-command comma chains
parse_with("o := {}\no.%k% = 1\n", v2).expect("v2 dynamic prop single-equal");
parse_with("o := { m: (a) => a }\no.m 1, x := 2\n", v2).expect("v2 method command legacy list");
// Multiline Map(\n), static comma continuation, label non-control keyword, for-in comma chain, multiline assign
parse_with("m := Map(\n)\n", v2).expect("v2 empty multiline Map");
parse_with("f() {\n    static a := 1,\n    b := 2\n}\n", v2).expect("v2 static comma op continuation");
parse_with("f() {\n    ExitApp:\n    return\n}\n", v2).expect("v2 ExitApp label in fn");
parse_with("arr := [1, 2]\nfor v in arr, list := [] {\n}\n", v2).expect("v2 for-in comma chain");
parse_with("f() {\n    x\n        := 1 + 2\n}\n", v2).expect("v2 multiline assign");
// Colon-hotkey split only at line start (`;:::` inside code vs key::: remap)
parse_with("Send \";:::\"\n", v2).expect("v2 semicolon triple colon in string");
parse_with("    q::'\n", v2).expect("v2 indented quote remap");
parse_with("if 1 {\n} #HotIf\n", v2).expect("v2 closing brace before #HotIf");
}

#[test]
fn wave6_v1_pareto_parser_fixes() {
let v1 = crate::dialect::v1();
// Contiguous #EscapeChar \ \/\/ and \/\=, plus backtick-quote in merged/op & `""
parse_with("#EscapeChar \\\nx := a \\/\\/ b\ny \\/\\= 2\n", v1).expect("v1 #EscapeChar // and /=");
parse_with("x :=\n(\n`\"abc`\"\n)\n", v1).expect("v1 merged continuation backtick quotes");
parse_with(r#"x := "explorer.exe /select,`"" path "`""
"#, v1).expect("v1 `\"\" escaped quote");
assert!(parse_with("x := \"a`\"b\"\n", v1).is_err());
// Continuation section after /* ... */ block comment and */(
parse_with("Var =\n/*\nx\n*/(\nTest\n)\n", v1).expect("v1 continuation section after block comment");
// Forced expression quoted % should not trigger illegal variable name
parse_with("FileAppend, % \"HyperSearch%20Lite/READ%20ME\", *\n", v1).expect("v1 forced expr % inside quotes");
// Closing bracket hotkey ]::=, control remap, escaped { remap
parse_with("]::=\n~*Control::return\n^!7::`{\n", v1).expect("v1 bracket hotkey, control, escaped brace remap");
// Hotstring label target & Gosub(L) & Foo (a, b) spaced expr call
parse_with("::pass::hello\nGosub, ::pass\n", v1).expect("v1 hotstring Gosub label");
parse_with("Gosub(L) {\n    return L\n}\nx := Gosub(1)\n", v1).expect("v1 glued Gosub() call");
parse_with("Foo(a, b) {\n    return a + b\n}\nFoo (1, 2)\n", v1).expect("v1 spaced call expr");
// A_PtrSize comma-chained vs standalone
parse_with("A_PtrSize := 4, Ptr := \"UInt\"\n", v1).expect("v1 A_PtrSize in comma chain");
assert!(parse_with("A_PtrSize := 4\n", v1).is_err());
// }Decrement(){, if..in trailing - before {, While(...) comma continuation, Loop..Else,, and :=, ternary ?
parse_with("If 1\n{\n}Decrement(){\n}\n", v1).expect("v1 }Func(){");
parse_with("if i in -lh0-,-lh1-\n{\n}\n", v1).expect("v1 if-in trailing dash before {");
parse_with("While(A_Index < 2)\n , (x := 1){\n}\n", v1).expect("v1 While comma continuation");
parse_with("Loop, 1 {\n}\nElse, x := 1\n", v1).expect("v1 Loop Else comma body");
parse_with("x := \"a\"\nand := \"b\"\n", v1).expect("v1 next-line and :=");
parse_with("stat := ?\"Pass\":\"Fail\"\n", v1).expect("v1 leading ? ternary");
parse_with("x := \"abc\n . (\"\n", v1).expect("v1 multiline string . ( continuation");
parse_with("x := \"abc\"\n. (\"def\")\n", v1).expect("v1 op + ( continuation");
}

#[test]
fn wave7_tail_closure_fixes() {
let v21 = crate::dialect::v2_1();
let v2 = crate::dialect::v2();
let v1 = crate::dialect::v1();

// 1. Semicolon immediately after :: is not a comment in hotstrings
parse_with(":?:; btu::; but\n::; btu::; but\n", v2).expect("v2 hotstring semicolon trigger/replacement");
// 2. Stacked v2 hotstrings sharing a subsequent named function body
parse_with(":C:BTW::  ; all-caps\n: :btw::  ; lower\n    case_conform_btw(*) {\n        return\n    }\n", v2)
    .expect("v2 stacked hotstrings into named function");
// 3. Hotkey remap to `}`
parse_with("^!0::}\nNumpadSub & NumpadUp::}\n", v2).expect("v2 remap to }");
parse_with("^!0::}\n", v1).expect("v1 remap to }");
// 4. Quoted string starting with "::" inside delimiters or with odd quotes
parse_with("arr := [\n    \"::btw::by the way   `; trailing comment\",\n]\n", v2)
    .expect("v2 quoted hotstring inside array");
// 5. `{::` hotkey right after a call does not confuse definition lookahead
parse_with("+9:: StrWrap(\"()\", \"\")\n{:: StrWrap(\"{}\", \"\")\nStrWrap(a, b) => a\n", v2)
    .expect("v2 +9:: call followed by {::");
// 6. Multiline comma continuation in Loop Parse
parse_with("f() {\n    Static TextEnc := \"\"\n    Loop Parse \"a\"\n        . \"b\"\n        , \"|\"\n        MsgBox A_LoopField\n}\n", v2)
    .expect("v2 Loop Parse multiline comma continuation");
// 7. Spaced postfix `--` in expression statement (`Create --- myfunc:=cs.Func()`) vs standalone `i ++`
parse_with("Create --- myfunc:=cs.Func()\n", v2).expect("v2 spaced postfix in binary expr");
assert!(parse_with("i := 0\ni ++\n", v2).is_err());
// 8. 254+ char identifier rejected at parse time in v2.1 / v2
let long_ident = "a".repeat(254);
assert!(parse_with(&format!("{long_ident}\n"), v21).is_err());
// 9. Switch cases share one label block in v1
parse_with("Switch x {\n    Case 1:\n        L1:\n        return\n    Default:\n        Goto L1\n}\n", v1)
    .expect("v1 Switch shared Goto scope");
// 10. Quoted hotkey prefix `^"::` in v1 & OTB `{` after v1 `if` comma tail & `<::`, `2498(0,8)`
parse_with("^\"::\n. & \"::\nreturn\n", v1).expect("v1 quoted hotkey ^\"::");
parse_with("<::return\n>::return\n", v1).expect("v1 <:: and >:: hotkeys");
parse_with("2498(0,8)\n", v1).expect("v1 all-digit call");
parse_with("launcher --add=myscript.ahk\n", v21).expect("v2.1 command --add=");
parse_with("Persistent --runCount > 0\n", v2).expect("v2 command --var > 0");
parse_with("if 1 {\n    if 1 {\n    }}if(a),b:=1{\n        x := 1\n    }\n", v1)
    .expect("v1 }}if(cond),tail{ OTB");
}

#[test]
fn v1_deferred_call_error_source_preserves_continuation_and_escapes() {
let v1 = crate::dialect::v1();

let err = parse_with("MissingFn(1\n, 2)\n", v1).unwrap_err();
assert_eq!(
    err.message,
    "Call to nonexistent function.\n     Specifically: MissingFn(1, 2)"
);

let err_brace = parse_with("x := MissingFn(1) ; comment\n", v1).unwrap_err();
assert_eq!(
    err_brace.message,
    "Call to nonexistent function.\n     Specifically: MissingFn(1)"
);

let err_arity = parse_with("OkFn(a) {\n    return a\n}\nOkFn(1, 2)\n", v1).unwrap_err();
assert_eq!(
    err_arity.message,
    "Too many parameters passed to function.\n     Specifically: OkFn(1, 2)"
);

let mut big = String::from("Id(x) {\n    return x\n}\n");
for i in 0..5_000 {
    big.push_str(&format!("r{i} := Id({i})\n"));
}
parse_with(&big, v1).expect("5000 v1 calls parse cleanly");
}

#[test]
fn deep_chained_assignment_parses_without_stack_overflow() {
let mut chain = String::new();
for i in 1..=100 {
    chain.push_str(&format!("v{i} := "));
}
chain.push_str("42\n");

let v1_nodes = parse_with(&chain, crate::dialect::v1()).expect("100-var v1 chain parses");
assert_eq!(v1_nodes.len(), 1);
assert!(matches!(&v1_nodes[0], Node::Assign { name, .. } if name == "v1"));

let v2_nodes = parse_with(&chain, crate::dialect::v2()).expect("100-var v2 chain parses");
assert_eq!(v2_nodes.len(), 1);
assert!(matches!(&v2_nodes[0], Node::Assign { name, .. } if name == "v1"));
}

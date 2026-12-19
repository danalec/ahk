use super::*;

impl<'a> Runtime<'a> {
    // -- expressions ---------------------------------------------------------------

    /// Whether the value of the operand is true in the dialect of the run.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text that was written between quotes is a string of the v1, and a
    /// string is true when it is not empty: the `!("00")` is zero. The value
    /// of a variable is a number when it can be one, and the `!x` with `x`
    /// holding "00" is one.
    pub(super) fn the_node_is_a_string_operand(node: &Node) -> bool {
        match node {
            Node::Literal {
                value: LiteralValue::Text(_),
                ..
            }
            | Node::Binary {
                op: BinaryOp::Concat,
                ..
            } => true,
            Node::Group { items, .. } if items.len() == 1 => {
                Self::the_node_is_a_string_operand(&items[0])
            }
            _ => false,
        }
    }

    pub(super) fn the_operand_is_true(&self, node: &Node, value: &Value) -> bool {
        if self.dialect.the_text_that_was_written_is_a_string()
            && (Self::the_node_is_a_string_operand(node) || self.last_eval_was_v1_string)
        {
            return match value {
                Value::Text(text) => !text.is_empty(),
                other => other.truthy(),
            };
        }
        self.the_value_is_true(value)
    }

    /// The answer of the `&&` and of the `||`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `&&` and the `||` of the v1 answer one and zero, and not the operand:
    /// the `"a" && "b"` is 1. The v2 answers the operand.
    pub(super) fn the_answer_of_the_boolean(&self, node: &Node, value: &Value) -> Value {
        if self.dialect.the_operators_answer_a_number() {
            return Value::Int(self.the_operand_is_true(node, value) as i64);
        }
        value.clone()
    }

    /// Whether the value is true in the dialect of the run.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text of a condition of the v1 is a number when the syntax of the v1
    /// accepts it, and the condition is false when that number is zero: the
    /// "00" is false, and the "0.0" is false. The v2 keeps the text as it
    /// was written: the "00" is true, and only the text "0" is false.
    pub(crate) fn the_value_is_true(&self, value: &Value) -> bool {
        if self.dialect.the_text_that_is_a_number_is_false()
            && let Value::Text(text) = value {
                return match crate::v1::the_number_of_a_text(text) {
                    Some(number) => number.truthy(),
                    None => !text.is_empty(),
                };
            }
        if self.dialect.policy().runtime.is_the_h
            && !self.dialect.is_the_v1()
            && let Some(truth) = crate::classes::comvalue::the_truth_of_a_com_value(value)
        {
            return truth;
        }
        value.truthy()
    }

    /// The value of the condition of a construct.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not report the failure of the condition of an `if` or of a
    /// `while`: the `if 1/0`, the `if x.y` and the `if x.y := 5` are
    /// accepted, the condition is false, and the body of the construct does
    /// not run.
    ///
    /// The failure that a throw carries, the failure that no catch takes and
    /// the timeout are not the failure of a condition, and they are reported.
    pub(super) fn the_value_of_the_condition(&mut self, condition: &Node) -> Result<Value, RuntimeFailure> {
        self.the_refusal_of_a_native_name = false;
        match self.evaluate(condition) {
            Ok(value) => Ok(value),
            Err(failure) => {
                // Measured on the binary of the v1-H: the refusal of a name
                // of a method of a `DynaCall` that is no type of the answer
                // is raised out of the condition of an `if` and of a
                // `while`, and a `catch` takes it.
                if core::mem::take(&mut self.the_refusal_of_a_native_name) {
                    return Err(failure);
                }
                if !self.dialect.the_failure_of_a_condition_is_not_reported() {
                    return Err(failure);
                }
                if !matches!(
                    failure,
                    RuntimeFailure::Error(_) | RuntimeFailure::Detailed(_, _)
                ) {
                    return Err(failure);
                }
                Ok(Value::Int(0))
            }
        }
    }

    /// The truth of an expression, for the condition of a hotkey.
    ///
    /// The `#HotIf` and the `#If` may carry an expression: it is evaluated
    /// when the hotkey is pressed, and the answer's truth says whether the
    /// hotkey runs.
    pub(crate) fn the_truth_of_the_expression(
        &mut self,
        node: &Node,
    ) -> Result<bool, RuntimeFailure> {
        let value = self.evaluate(node)?;
        Ok(self.the_value_is_true(&value))
    }

    /// The value of a node.
    ///
    /// Measured on the binary of v1.1.37.02: the item of a list that is not
    /// there stops the line that holds it -- nothing that comes after it in
    /// the line runs -- and the value of the line is blank. The list that
    /// holds nothing poisons the value that holds it: the line goes on, and
    /// the value of what holds the list is blank.
    pub(super) fn evaluate(&mut self, node: &Node) -> Result<Value, RuntimeFailure> {
        if self.the_blank_of_the_line == TheBlankOfTheLine::Stops {
            return Ok(Value::Text("".into()));
        }
        // The tolerance of a value that was not returned is taken here, so
        // that it reaches the call of this node and no other one: an
        // argument of that call is read without it.
        let the_no_value_is_tolerated = core::mem::take(&mut self.the_no_value_is_tolerated);
        self.last_call_was_blank_return = false;
        self.last_call_was_compat_unset = false;
        let value = self.evaluate_the_node(node, the_no_value_is_tolerated)?;
        if self.the_blank_of_the_line != TheBlankOfTheLine::No {
            self.last_eval_was_v1_string = false;
            return Ok(Value::Text("".into()));
        }
        if self.dialect.the_text_that_was_written_is_a_string() {
            match node {
                Node::Literal {
                    value: LiteralValue::Text(_),
                    ..
                }
                | Node::Binary {
                    op: BinaryOp::Concat,
                    ..
                } => self.last_eval_was_v1_string = true,
                Node::Ternary { .. } | Node::Group { .. } => {}
                _ => self.last_eval_was_v1_string = false,
            }
        }
        // Measured on the binary of v2.1-alpha.39: the value of a call that
        // answered `unset` is not a value. `IsSet` reads it and answers
        // zero, the `??` takes its right side, and a statement that throws
        // it away reads nothing; every other use of it -- an assignment, an
        // argument, an item of a literal, a condition, a return -- is the
        // `UnsetError` "No value was returned.".
        if let Some(line) = the_line_of_a_call(node)
            && matches!(value, Value::Unset)
            && !the_no_value_is_tolerated
            && self.dialect.policy().runtime.the_v2_1_mode_is_carried
        {
            if !self.the_v2_1_mode_is_carried()
                && core::mem::take(&mut self.last_call_was_compat_unset)
            {
                return Ok(Value::Text("".into()));
            }
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "No value was returned.".to_string(),
                line,
            }));
        }
        Ok(value)
    }

    pub(super) fn index_with_tolerance(
        &mut self,
        target: &Value,
        keys: &[Value],
        line: u32,
        tolerated: bool,
    ) -> Result<Value, RuntimeFailure> {
        self.the_no_value_is_tolerated = tolerated;
        let result = self.index_a_value(target, keys, line);
        self.the_no_value_is_tolerated = false;
        result
    }

    pub(super) fn evaluate_the_node(
        &mut self,
        node: &Node,
        tolerated: bool,
    ) -> Result<Value, RuntimeFailure> {
        match node {
            // The reference of a variable, named by the script: the
            // argument of a `DllCall` of the v1 that the native call
            // writes back into the variable.
            Node::VarRef { name, .. } => {
                if let Some(prop_ref) = self.propref_alias_of(name) {
                    return Ok(prop_ref);
                }
                let scope = self.the_scope_of(name);
                Ok(Value::Reference(Box::new(Reference {
                    name: name.clone(),
                    scope,
                    alias: false,
                    owner: self.the_owner_of_the_static(name),
                    scope_cell: self.scope_cell_of(scope),
                    prop_ref: None,
                })))
            }
            Node::Unset { .. } => {
                // Measured on the binary of AutoHotkey v1.1.37.02 the value of the expression whose operand is
                // not there is the empty text.
                Ok(Value::Text("".into()))
            }
            // The call of the value that the expression answers.
            //
            // Measured on the binary of v2.0.19: `(f)(2, 3)` is
            // the call of the function that `f` holds, and an object is called
            // through its `Call` method.
            Node::CallValue {
                target,
                arguments,
                line,
            } => {
                let value = self.evaluate(target)?;
                self.call_the_value_of(value, arguments, *line)
            }
            // The implicit concatenation of the v1: the text of the value
            // with the first argument, every argument being read. The text
            // of an object is the empty text, the way the concatenation of
            // the v1 reads it.
            Node::ConcatCall {
                target,
                arguments,
                line,
            } => {
                let value = self.evaluate(target)?;
                let mut text = self.the_text_of_the_concat(&value, *line)?;
                for (at, argument) in arguments.iter().enumerate() {
                    let value = self.evaluate(argument)?;
                    if at == 0 {
                        text.push_str(&self.the_text_of_the_concat(&value, *line)?);
                    }
                }
                Ok(Value::Text(text.into()))
            }
            Node::Assign {
                name,
                op,
                value,
                line,
            } => {
                // The assignment with no target of the v1: the value is
                // evaluated, the write goes nowhere, and the answer is the
                // empty text.
                if name.is_empty() {
                    self.evaluate(value)?;
                    return Ok(Value::Text("".into()));
                }
                // Measured on the binary of v2.0.19: the
                // `x := unset` takes the value of the variable away, and the
                // value of the assignment is the empty text.
                if *op == AssignOp::Set && the_node_is_unset(value) {
                    self.unset_variable(name);
                    return Ok(Value::Text("".into()));
                }
                if *op == AssignOp::CoalesceSet
                    && let Some(existing) = self.lookup_variable(name)
                    && !matches!(existing, Value::Unset | Value::Skipped)
                {
                    return Ok(existing);
                }
                // The assignment of v2 is an expression, and the value of
                // it is the value that was written.
                let value = self.the_value_of_an_assignment(name, value)?;
                self.write_a_variable(name, *op, value, *line)
            }
            Node::LegacyComparison {
                left,
                op,
                text,
                line,
            } => {
                // The comparison of the legacy `if` of the v1: the right side
                // of it is the text of the rest of the line.
                self.the_comparison_of_a_legacy_if(left, *op, text, *line)
            }
            Node::LegacyMatch {
                left,
                form,
                texts,
                negated,
                line,
            } => {
                // The forms of the legacy `if` of the v1 that are not a
                // comparison: the `between`, the `in` and the `contains`.
                self.the_match_of_a_legacy_if(left, *form, texts, *negated, *line)
            }
            Node::AssignProperty {
                target,
                name,
                op,
                value,
                line,
            } => self.write_a_property_node(target, name, *op, value, *line),
            Node::AssignCall {
                call,
                op,
                value,
                line,
            } => self.write_assign_call(call, *op, value, *line),
            Node::AssignIndex {
                target,
                index,
                also,
                op,
                value,
                line,
            } => {
                if let Node::Super { .. } = &**target {
                    let keys = self.the_keys_of_an_index(index, also)?;
                    return self.write_the_item_of_the_base(&keys, *op, value, *line);
                }
                if let Node::Property { .. } = &**target {
                    let prev_com_quoted = if self.dialect.is_the_v1() {
                        let mut flags = vec![self.the_node_is_a_quoted_text(index)];
                        flags.extend(also.iter().map(|n| self.the_node_is_a_quoted_text(n)));
                        flags.push(self.the_node_is_a_quoted_text(value));
                        Some(core::mem::replace(&mut self.com_quoted_args, flags))
                    } else {
                        None
                    };
                    let res = self.write_the_property_of_a_parameterised_item(
                        target, index, also, *op, value, *line,
                    );
                    if let Some(prev) = prev_com_quoted {
                        self.com_quoted_args = prev;
                    }
                    return res;
                }
                let target_value = self.evaluate(target)?;
                if self.dialect.policy().parser.the_chain_may_be_skipped && matches!(target_value, Value::Unset) {
                    return Ok(Value::Unset);
                }
                let keys = self.the_keys_of_an_index(index, also)?;
                let prev_com_quoted = if self.dialect.is_the_v1()
                    && (crate::classes::comvalue::the_object_of(&target_value).is_some()
                        || matches!(
                            &target_value,
                            Value::Object(object) if object.borrow().class == "comobjarray"
                        ))
                {
                    let mut flags = vec![self.the_node_is_a_quoted_text(index)];
                    flags.extend(also.iter().map(|n| self.the_node_is_a_quoted_text(n)));
                    flags.push(self.the_node_is_a_quoted_text(value));
                    Some(core::mem::replace(&mut self.com_quoted_args, flags))
                } else {
                    None
                };
                let res = self.write_an_index_node(&target_value, &keys, *op, value, *line);
                if let Some(prev) = prev_com_quoted {
                    self.com_quoted_args = prev;
                }
                res
            }
            Node::Literal { value, line } => Ok(match value {
                // The shape of the literal is the shape of the value: the
                // whole number of v2 is a whole number, and a number with
                // a point or with an exponent is a float.
                LiteralValue::Integer(number) => Value::Int(*number),
                LiteralValue::Float(number) => Value::Float(*number),
                // Measured on the binary of v1.1.37.02: the
                // number of the v1 is a "pure number": it keeps the text
                // that was written, and that text is the value of it. The
                // whole number that does not fit in the machine is the
                // one that fits, and the number that is a number and not
                // a pure number follows the format of the dialect.
                LiteralValue::Number(text) => {
                    let text = crate::v1::the_text_of_the_number_that_fits(text);
                    if crate::v1::the_number_is_a_number(&text) {
                        return Ok(match crate::v1::the_number_of_a_text(&text) {
                            Some(Value::Int(number)) => {
                                Value::Text(self.integer_format.the_text_of(number).into())
                            }
                            Some(Value::Float(number)) => {
                                Value::Text(self.float_format.the_text_of(number).into())
                            }
                            _ => Value::Text(text.into()),
                        });
                    }
                    Value::Text(text.into())
                }
                // A string is read where it is written: the names it
                // holds are the names of the scope that writes it.
                LiteralValue::Text(text) => {
                    if text.contains('%') {
                        Value::Text(self.interpolate(text, *line)?.into())
                    } else {
                        Value::Text(text.clone())
                    }
                }
                LiteralValue::Bool(flag) => Value::Int(*flag as i64),
            }),
            Node::ObjectLiteral { items, line } => {
                // The literal of an object of v2: an object of the base
                // class with the properties it writes. The names of the
                // properties do not know their case, and a name that the
                // script builds is the name of the property.
                //
                // The v1 has no classes, and the object of it has no class
                // either: measured on the binary of v1.1.37.02 the `__Class` of the object of the v1 is
                // empty.
                let object = crate::classes::object(self.dialect.policy().runtime.class_of_an_object);
                if let Value::Object(cell) = &object {
                    for item in items {
                        match item {
                            ObjectItem::Property(name, value) => {
                                let name = self.the_name_of_the_member(name, *line)?;
                                self.the_warning_of_the_unset_read = None;
                                let the_value = self.evaluate(value)?;
                                // Measured on the binary of AutoHotkey
                                // v1.1.37.02: the value of
                                // an object is materialized twice by the v1,
                                // and a variable that has no value is
                                // warned about once for each of them.
                                self.warn_the_unset_read_again(value);
                                let the_value =
                                    self.the_value_of_a_literal_in_a_container(value, the_value);
                                let value = the_value;
                                // Measured on the binary of v2.0.19 a property whose value is the
                                // absent value is not a property of the object
                                // at all. Measured on the binary of
                                // v2.1-alpha.39: the object of the v2.1 leaves
                                // it out as well -- the `{prop: unset}` has no
                                // property "prop", and the read of it is the
                                // `PropertyError` of a property that is not
                                // there.
                                if matches!(value, Value::Unset | Value::Skipped)
                                    && (!self.dialect.policy().parser.the_chain_may_be_skipped
                                        || self.dialect.policy().parser.the_struct_keyword_is_known)
                                {
                                    continue;
                                }
                                if name.eq_ignore_ascii_case("base") {
                                    if !self.dialect.is_the_v1() {
                                        if !matches!(value, Value::Object(_)) {
                                            return Err(RuntimeFailure::Error(RuntimeError {
                                                message: expected_type(
                                                    TypeName::Object,
                                                    value.type_name(),
                                                ),
                                                line: *line,
                                            }));
                                        }
                                        self.set_base_of(&object, value, *line)
                                            .map_err(RuntimeFailure::Error)?;
                                        continue;
                                    } else if matches!(value, Value::Object(_)) {
                                        self.set_base_of(&object, value, *line)
                                            .map_err(RuntimeFailure::Error)?;
                                        continue;
                                    }
                                }
                                if self.dialect.is_the_v1() && cell.borrow().value_of(BASE).is_some()
                                {
                                    self.write_property(&object, &name, value, *line)?;
                                } else {
                                    if name.eq_ignore_ascii_case("__delete") {
                                        self.has_destructors = true;
                                    }
                                    put(&mut cell.borrow_mut().properties, &name, value);
                                }
                            }
                            ObjectItem::LegacyKey(key, value) => {
                                // Measured on the binary of AutoHotkey
                                // v1.1.37.02: the key of the v1
                                // is the value of the expression that is
                                // written until the colon: the `{1 + 1: 1}`
                                // has the integer key `2`, `{1: "int"}`
                                // keeps integer `1` separate from `{"1": "str"}`.
                                let key_is_quoted_text = matches!(
                                    key,
                                    Node::Literal {
                                        value: LiteralValue::Text(_),
                                        ..
                                    }
                                );
                                let int_key = if !key_is_quoted_text {
                                    match key {
                                        Node::Literal {
                                            value: LiteralValue::Integer(n),
                                            ..
                                        } => Some(*n),
                                        Node::Literal {
                                            value: LiteralValue::Number(text),
                                            ..
                                        } => {
                                            let trimmed = text.trim();
                                            if !trimmed.contains('.')
                                                && !trimmed.contains('e')
                                                && !trimmed.contains('E')
                                            {
                                                if let Some(Value::Int(n)) =
                                                    crate::v1::the_number_of_a_text(
                                                        &crate::v1::the_text_of_the_number_that_fits(
                                                            trimmed,
                                                        ),
                                                    )
                                                {
                                                    Some(n)
                                                } else {
                                                    None
                                                }
                                            } else {
                                                None
                                            }
                                        }
                                        _ => None,
                                    }
                                } else {
                                    None
                                };
                                let key_val = self.evaluate(key)?;
                                let the_value = self.evaluate(value)?;
                                let the_value =
                                    self.the_value_of_a_literal_in_a_container(value, the_value);
                                let effective_int = if key_is_quoted_text {
                                    None
                                } else {
                                    int_key.or_else(|| match &key_val {
                                        Value::Int(n) => Some(*n),
                                        Value::Text(t) => {
                                            let trimmed = t.trim();
                                            if !trimmed.is_empty()
                                                && !trimmed.contains('.')
                                                && !trimmed.contains('e')
                                                && !trimmed.contains('E')
                                            {
                                                trimmed.parse::<i64>().ok()
                                            } else {
                                                None
                                            }
                                        }
                                        _ => None,
                                    })
                                };
                                if let Some(n) = effective_int
                                    && self.dialect.the_item_of_an_object_is_its_property()
                                {
                                    let field = format!("\u{2}int:{n}");
                                    let note = {
                                        let borrowed = cell.borrow();
                                        self.dialect.is_the_v1()
                                            && borrowed.class.is_empty()
                                            && !borrowed.properties.contains_key(&field)
                                    };
                                    if note {
                                        let count = the_count_of_the_v1_fields(&cell.borrow());
                                        note_the_insert_of_a_v1_field(cell, count);
                                    }
                                    cell.borrow_mut().properties.insert(
                                        field,
                                        Property {
                                            name: n.to_string(),
                                            value: the_value,
                                            enumerable: true,
                                            sequence: THE_WRITES.fetch_add(
                                                1,
                                                core::sync::atomic::Ordering::Relaxed,
                                            ),
                                        },
                                    );
                                } else {
                                    let name = key_val.to_text();
                                    let note = {
                                        let borrowed = cell.borrow();
                                        self.dialect.is_the_v1()
                                            && borrowed.class.is_empty()
                                            && !borrowed
                                                .properties
                                                .contains_key(&name.to_lowercase())
                                    };
                                    if note {
                                        let count = the_count_of_the_v1_fields(&cell.borrow());
                                        note_the_insert_of_a_v1_field(cell, count);
                                    }
                                    put(&mut cell.borrow_mut().properties, &name, the_value);
                                }
                            }
                            ObjectItem::Value(value) => {
                                // Measured on the binary of AutoHotkey
                                // v1.1.37.02: a value that has
                                // no name is evaluated, and it is dropped: the
                                // `a := {, 1}` is an object of no property.
                                self.evaluate(value)?;
                            }
                        }
                    }
                }
                Ok(object)
            }
            Node::Lambda {
                parameters,
                body,
                line,
            } => {
                // The arrow function of v2: a function that closes over the
                // scope where it was written, and whose body is an
                // expression.
                let static_key = self.nested_static_key("__closure", *line);
                let body_nodes = vec![Node::Return {
                    value: Some(Box::new((**body).clone())),
                    tail: Vec::new(),
                    line: *line,
                    fat_arrow: true,
                }];
                let declarations =
                    crate::parser::the_declarations_of_a_body(&body_nodes, self.dialect)
                        .unwrap_or_default();
                let mut function = Function::new(
                    Text::new(),
                    parameters.clone(),
                    body_nodes,
                    declarations,
                    self.lexical_scopes(),
                    self.lexical_frames(),
                    self.lexical_declarations(),
                    false,
                );
                Rc::make_mut(&mut function).static_key = static_key;
                // Measured on the binary of v2.0.19: the arrow
                // that reads a local variable of the function that has it is a
                // `Closure`, and one that reads no such variable -- and the
                // same arrow at the top of the script -- is a `Func`.
                let captures = crate::warnings::the_names_that_a_node_reads(body)
                    .iter()
                    .any(|name| self.the_scope_around_has(name));
                let name = self.make_a_closure(function.clone());
                Ok(closure_value(&name, &function, captures))
            }
            Node::ArrayLiteral { items, line } => {
                // The literal is the array the `Array` built-in makes:
                // the values go in, in the order they are written. The hole
                // of the literal is a place of the array that has no value
                // of its own.
                let mut values = Vec::new();
                for item in items {
                    match item {
                        // Measured on the binary of v2.0.19: the
                        // last item of the literal may carry a star, and the
                        // items of the value it names take its place: `[a*]`
                        // is the items of `a`, the way a `for` loop walks them.
                        Some(Node::Spread { value, line }) => {
                            let spread = self.evaluate(value)?;
                            for item in self.the_items_of_a_spread(&spread, *line)? {
                                if is_a_value_without_one(&item) || matches!(item, Value::Unset) {
                                    values.push(None);
                                } else {
                                    values.push(Some(item));
                                }
                            }
                        }
                        Some(item) => {
                            let value = self.evaluate(item)?;
                            values.push(Some(
                                self.the_value_of_a_literal_in_a_container(item, value),
                            ));
                        }
                        None => values.push(None),
                    }
                }
                Ok(crate::classes::array::construct_with_holes(
                    &values, self, *line,
                ))
            }
            Node::Maybe {
                value,
                from_a_group,
                ..
            } => {
                // Measured on the binary of v2.0.19: the value
                // of the name that has none is the absent value, and every
                // other failure is the failure.
                //
                // Measured on the test suite of KeySharp (the corpus script
                // `op-null-assign.ahk`) and on the notes of v2.1-alpha, the
                // mark of the chain tolerates the one access it follows and no
                // other: `holder.Missing?.Inner` is the absent value, and
                // `holder.Missing.Inner?.Value` is the `PropertyError` of the
                // access before the mark, which is not the one the mark
                // follows. The access of the marked value is read here with its
                // target read the ordinary way, so the failure of the target is
                // the failure, and the failure of the access itself is the
                // absent value.
                if !from_a_group && self.dialect.policy().parser.the_chain_may_be_skipped {
                    match &**value {
                        Node::Property { target, name, line } => {
                            let target_value = self.evaluate(target)?;
                            // A piece of a built name that carries the mark
                            // and has no value skips the access: no member
                            // of the target, `__Get` included, is asked.
                            let name = match self.the_name_of_the_member(name, *line) {
                                Ok(name) => name,
                                Err(failure) if the_failure_skips_the_dynamic_name(&failure) => {
                                    return Ok(Value::Skipped);
                                }
                                Err(failure) => return Err(failure),
                            };
                            return match self.read_property(&target_value, &name, *line) {
                                // The answer of the access the mark follows may
                                // be the absent value, and the mark turns it
                                // into the result of a skipped access, which
                                // the access after it passes over.
                                Ok(Value::Unset) => Ok(Value::Skipped),
                                Ok(value) => Ok(value),
                                Err(failure) if the_member_is_not_there(&failure) => {
                                    Ok(Value::Skipped)
                                }
                                Err(failure) => Err(failure),
                            };
                        }
                        Node::Index {
                            target,
                            index,
                            also,
                            line,
                        } => {
                            // The brackets of the marked access: the target is
                            // read the way the item reads it -- a property that
                            // takes parameters is read with them, and its
                            // failure is the failure -- and the item itself is
                            // the one the mark tolerates.
                            if let Node::Property {
                                target: object,
                                name,
                                line: property_line,
                            } = &**target
                            {
                                let object_value = self.evaluate(object)?;
                                let name = match self.the_name_of_the_member(name, *property_line) {
                                    Ok(name) => name,
                                    Err(failure)
                                        if the_failure_skips_the_dynamic_name(&failure) =>
                                    {
                                        return Ok(Value::Skipped);
                                    }
                                    Err(failure) => return Err(failure),
                                };
                                // The parameters are not read when the name
                                // the script built carries no value.
                                let keys = self.the_keys_of_an_index(index, also)?;
                                let (held, by_meta) = self.read_property_fully(
                                    &object_value,
                                    &name,
                                    &keys,
                                    *property_line,
                                )?;
                                // The answer of the access the mark follows is the
                                // absent value, and the item of the absent value is the
                                // result of a skipped access.
                                if matches!(held, Value::Unset | Value::Skipped) {
                                    return Ok(Value::Skipped);
                                }
                                if by_meta {
                                    return Ok(held);
                                }
                                return match self.index_a_value(&held, &keys, *line) {
                                    Ok(Value::Unset) => Ok(Value::Skipped),
                                    Ok(value) => Ok(value),
                                    Err(failure) if the_member_is_not_there(&failure) => {
                                        Ok(Value::Skipped)
                                    }
                                    Err(failure) => Err(failure),
                                };
                            }
                            let target_value = self.evaluate(target)?;
                            if matches!(target_value, Value::Unset | Value::Skipped) {
                                return Ok(Value::Skipped);
                            }
                            let keys = self.the_keys_of_an_index(index, also)?;
                            return match self.index_a_value(&target_value, &keys, *line) {
                                Ok(Value::Unset) => Ok(Value::Skipped),
                                Ok(value) => Ok(value),
                                Err(failure) if the_member_is_not_there(&failure) => {
                                    Ok(Value::Unset)
                                }
                                Err(failure) => Err(failure),
                            };
                        }
                        _ => {}
                    }
                }
                // Measured on the binary of v2.1-alpha.39: the mark tolerates
                // the value of the call it follows -- `F()?.Missing` is a
                // skipped access for a function `F` that answers `unset` --
                // and the failure of a call that answers no value inside the
                // function is the failure (`G()?.Missing` for a function `G`
                // that answers the value of `F()`).
                if !*from_a_group {
                    self.the_no_value_is_tolerated = true;
                }
                match self.evaluate(value) {
                    // The value of a group keeps the absent value it has: the
                    // parenthesis is not the access that the mark tolerates, so
                    // a use of it after the mark is the failure of the value
                    // the script holds.
                    Ok(Value::Unset) if *from_a_group => Ok(Value::Unset),
                    Ok(Value::Unset) => Ok(Value::Skipped),
                    Ok(value) => Ok(value),
                    Err(failure) => {
                        // The mark of a group is the chain on a value, and the
                        // failure of the value is the failure: only the mark that
                        // follows a name or an access tolerates it.
                        if !*from_a_group
                            && (the_failure_is_an_unset_variable(&failure)
                                || the_member_is_not_there(&failure)
                                || the_failure_skips_the_dynamic_name(&failure))
                        {
                            Ok(Value::Skipped)
                        } else {
                            Err(failure)
                        }
                    }
                }
            }
            Node::Group { items, .. } => {
                // Measured on the binary of v2.0.19: the value
                // of a parenthesized list is the last of its items, and
                // every item of it runs. The v1 keeps the first one: measured
                // on the binary of v1.1.37.02 and read in the source of the
                // v1 (`script_expression.cpp`, the `SYM_COMMA` of the
                // evaluation of the postfix array), which discards the
                // operand that was popped and keeps the leftmost one.
                let takes_the_first = self.dialect.the_list_takes_the_first_item();
                if self.dialect.is_the_v1() {
                    // Measured on the binary of v1.1.37.02: the item that is
                    // not there keeps its place, and it stops the line: the
                    // items that come before it run, and nothing that comes
                    // after it in the line runs. When the item that is not
                    // there is the first one of the list, the item that
                    // follows it runs and the line stops there -- the
                    // `(, F(), G())` runs `F()` alone, and the `(,, F())`
                    // runs nothing. The list that holds nothing poisons the
                    // value that holds it, and the line goes on.
                    if the_list_of_the_v1_holds_nothing(node) {
                        self.the_blank_of_the_line = TheBlankOfTheLine::Poisons;
                        return Ok(Value::Text("".into()));
                    }
                    let mut value = Value::Text("".into());
                    let mut first_was_v1_string = false;
                    let mut at = 0;
                    while at < items.len() {
                        let item = &items[at];
                        if the_item_of_the_v1_is_not_there(item) {
                            // When the item that is not there is the first
                            // one of the list, the item that follows it runs
                            // and the line stops there: the `(, F(), G())`
                            // runs `F()` alone, and the `(,, F())` runs
                            // nothing.
                            if at == 0
                                && items.len() > 1
                                && !the_item_of_the_v1_is_not_there(&items[1])
                            {
                                self.evaluate(&items[1])?;
                            }
                            self.the_blank_of_the_line = TheBlankOfTheLine::Stops;
                            return Ok(Value::Text("".into()));
                        }
                        let answer = self.evaluate(item)?;
                        if at == 0 {
                            value = answer;
                            first_was_v1_string = self.last_eval_was_v1_string;
                        }
                        at += 1;
                    }
                    self.last_eval_was_v1_string = first_was_v1_string;
                    return Ok(value);
                }
                let mut value = Value::Text("".into());
                for (at, item) in items.iter().enumerate() {
                    let answer = self.evaluate(item)?;
                    if at == 0 || !takes_the_first {
                        value = answer;
                    }
                }
                Ok(value)
            }
            Node::Empty { .. } => {
                // Measured on the binary of v2.0.19: the
                // parameter that is not there keeps its place, and the
                // parameter has no value. The call that takes it gives it
                // the default of the parameter, or refuses the call with
                // "Missing a required parameter.".
                //
                // The value here is the one that a built-in sees, and the
                // built-in of v2 has a default of its own for it.
                Ok(Value::Text("".into()))
            }
            Node::Legacy { items, .. } => {
                // Measured on the binary of v2.0.19: the list
                // of v1 is evaluated, and its value is thrown away.
                let mut value = Value::Text("".into());
                for item in items {
                    value = self.evaluate(item)?;
                }
                Ok(value)
            }
            Node::LegacyControl { condition, .. } => {
                // Measured on the binary of AutoHotkey v1.1.37.02 the construct that comes inside the line of the
                // condition of an `if` has no body of its own, and the value
                // of it is the value of its condition.
                self.evaluate(condition)
            }
            Node::For(f) => {
                // A for loop is a statement: the parser never gives one
                // where an expression is asked for.
                Err(RuntimeFailure::Error(RuntimeError {
                    message: "the for loop is not an expression.".into(),
                    line: f.line,
                }))
            }
            Node::Declare { line, .. } => {
                // A declaration is a statement: the parser never gives one
                // where an expression is asked for.
                Err(RuntimeFailure::Error(RuntimeError {
                    message: "a declaration is not an expression.".into(),
                    line: *line,
                }))
            }
            Node::Super { line } => {
                // A static method may name `super` alone: it is the base
                // class object. Otherwise a `super` with no member is refused.
                if let Some(class_object) = self.the_super_class_object() {
                    return Ok(class_object);
                }
                Err(RuntimeFailure::Error(RuntimeError {
                    message: "Syntax error.\n     Specifically: super".into(),
                    line: *line,
                }))
            }
            Node::Var { name, line } => {
                // `unset` names the absent value, and it is not a variable of
                // the script. Measured on the binary of v2.0.19.
                if name.eq_ignore_ascii_case("unset") {
                    return Ok(Value::Unset);
                }
                // A read inside a macro of the AHK_H answers the global of
                // the name rather than the variable of the caller; a
                // `local`, the right side of an assignment to the name and a
                // `return` of the name alone answer the caller's variable.
                if let Some(value) = self.the_read_of_a_name_of_a_macro(name) {
                    return Ok(value);
                }
                if let Some(prop_ref) = self.propref_alias_of(name) {
                    return match crate::classes::propref::read_value(&prop_ref, self, *line) {
                        Some(res) => res,
                        None => Ok(Value::Unset),
                    };
                }
                match self.lookup(name) {
                    Some(value) => {
                        // A class of v2 is initialised when it is first used.
                        if let Value::Object(object) = &value
                            && !self.classes.is_empty()
                                && self.initialised.borrow().len() < self.classes.len()
                            {
                                let class = object.borrow().class.clone();
                                self.initialise_the_class(&class, *line)?;
                            }
                        Ok(value)
                    }
                    // The name may be one of the built-in variables: the
                    // table of them knows whether it is one, and the runtime
                    // may not be able to answer it.
                    None => match self.the_built_in_variable(name) {
                        Some(Ok(value)) => Ok(value),
                        Some(Err(error)) => Err(RuntimeFailure::Error(RuntimeError {
                            message: error.message,
                            line: *line,
                        })),
                        None => {
                            // The two short names of the files are the names of the desktop:
                            // the script that reads one of them is told when the desktop
                            // cannot tell them, and the tree does not make up a name for
                            // the file.
                            if let Some(reason) =
                                self.the_reason_of_the_short_names_of_the_files(name)
                            {
                                return Err(RuntimeFailure::Error(RuntimeError {
                                    message: reason.to_string(),
                                    line: *line,
                                }));
                            }
                            match self.the_value_of_a_variable_of_the_runtime(name) {
                                Some(value) => Ok(value),
                                None => {
                                    if self.dialect.policy().runtime.percent_looks_at_the_environment
                                        && !self.no_env
                                        && let Ok(Some(value)) = self.desktop().env_get(name)
                                    {
                                        self.warn_about_the_environment_that_is_accessed(
                                            name, *line,
                                        );
                                        return Ok(Value::Text(value.into()));
                                    }
                                    // Measured on the binary of AutoHotkey v2.0.19 the warning of the variable that
                                    // is read and never written is given before
                                    // the failure of the run.
                                    self.warn_about_the_variable_that_has_no_value(name, *line);
                                    // Measured on the binary of v1.1.37.02 a variable of the v1 that has no
                                    // value is blank, and it is not a failure.
                                    if self.dialect.policy().runtime.unset_is_blank {
                                        return Ok(self.the_value_of_an_unset_variable(name));
                                    }
                                    Err(match self.alias_of(name) {
                                        // A parameter that is an alias says that it is
                                        // the parameter that has no value.
                                        Some(_) => RuntimeFailure::Error(RuntimeError {
                                            message: unassigned_parameter(),
                                            line: *line,
                                        }),
                                        None => self.the_unassigned_failure(name, *line),
                                    })
                                }
                            }
                        }
                    },
                }
            }
            Node::Unary { op, operand, line } => match op {
                // The four increments move a variable and answer a value.
                UnaryOp::PreIncrement
                | UnaryOp::PreDecrement
                | UnaryOp::PostIncrement
                | UnaryOp::PostDecrement => self.increment(*op, operand, *line),
                // `!` and `not` are the same operation: the word binds
                // looser, and the parser keeps them apart for that.
                UnaryOp::Not | UnaryOp::NotWord => {
                    let value = self.evaluate(operand)?;
                    if self.dialect.policy().parser.the_chain_may_be_skipped
                        && matches!(value, Value::Unset | Value::Skipped)
                    {
                        return Ok(Value::Skipped);
                    }
                    Ok(Value::Int(!self.the_operand_is_true(operand, &value) as i64))
                }
                // The word that is an operator and that has no left operand.
                //
                // Measured on the binary of AutoHotkey v1.1.37.02 the word takes the value of the right side, and
                // it answers the truth of it as a number: the `x := and 2` is
                // one, and the `x := or 2` is one.
                UnaryOp::Boolean => {
                    let value = self.evaluate(operand)?;
                    Ok(self.the_answer_of_the_boolean(operand, &value))
                }

                // A whole number stays a whole number: `-3` is the
                // integer -3, the way AutoHotkey v2 has it.
                UnaryOp::Negate => {
                    let value = self.evaluate(operand)?; // Measured on the test suite of KeySharp (the corpus script
                    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the
                    // operation of the absent value is the absent value, and it
                    // does not fail.
                    if self.dialect.policy().parser.the_chain_may_be_skipped
                        && matches!(value, Value::Unset | Value::Skipped)
                    {
                        return Ok(self.the_absent_answer_of(&value));
                    }
                    // Measured on the binary of v1.1.37.02:
                    // the value of the v1 is a number when it can be one --
                    // the "5" is 5, and the "0x10" is 16 -- and the whole
                    // number stays a whole number: the `-x` of the "5" is
                    // "-5". The value that is not a number makes the
                    // operation blank.
                    if self.dialect.a_value_that_is_not_a_number_is_blank() {
                        return Ok(match self.the_number_of_the_v1(operand, &value) {
                            Some(Value::Int(number)) => Value::Int(number.wrapping_neg()),
                            Some(Value::Float(number)) => Value::Float(-number),
                            _ => Value::Text("".into()),
                        });
                    }
                    Ok(match self.the_number_value(&value, *line)? {
                        Value::Int(number) => Value::Int(number.wrapping_neg()),
                        Value::Float(number) => Value::Float(-number),
                        other => other,
                    })
                }
                // The unary plus turns a numeric string into a number.
                UnaryOp::Plus => {
                    let value = self.evaluate(operand)?; // Measured on the test suite of KeySharp (the corpus script
                    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the
                    // operation of the absent value is the absent value, and it
                    // does not fail.
                    if self.dialect.policy().parser.the_chain_may_be_skipped
                        && matches!(value, Value::Unset | Value::Skipped)
                    {
                        return Ok(self.the_absent_answer_of(&value));
                    }
                    // Measured on the binary of v1.1.37.02: the
                    // plus of the v1 changes nothing: the `+x` of the
                    // "0x10" is "0x10", and the `+x` of the "abc" is "abc".
                    if self.dialect.a_value_that_is_not_a_number_is_blank() {
                        return Ok(value);
                    }
                    // Measured on the binary of v2.0.19: the
                    // plus of the v2 makes the number of the value, and a
                    // whole number stays one: `x := "5"`, `+x` is 5.
                    self.the_number_value(&value, *line)
                }
                // The bitwise not works on the bits of a whole number.
                UnaryOp::BitwiseNot => {
                    let value = self.evaluate(operand)?; // Measured on the test suite of KeySharp (the corpus script
                    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the
                    // operation of the absent value is the absent value, and it
                    // does not fail.
                    if self.dialect.policy().parser.the_chain_may_be_skipped
                        && matches!(value, Value::Unset | Value::Skipped)
                    {
                        return Ok(self.the_absent_answer_of(&value));
                    }
                    // The bits of the v1: a number that is not a number is
                    // the empty text; a whole number that is not negative
                    // and fits in thirty-two bits is negated in thirty-two
                    // bits, and the rest in sixty-four
                    // (`script_expression.cpp`, `SYM_BITNOT`).
                    if self.dialect.is_the_v1() {
                        let Some(whole) = self.the_bitwise_operand_of_the_v1(&value) else {
                            return Ok(Value::Text("".into()));
                        };
                        return Ok(Value::Int(if whole < 0 || whole > u32::MAX as i64 {
                            !whole
                        } else {
                            (!(whole as u32)) as i64
                        }));
                    }
                    // v2 says that the bitwise not wants a number here, and
                    // not a whole one: the message is the one of the number.
                    Ok(Value::Int(!self.the_whole_number(
                        &value,
                        *line,
                        TypeName::Number,
                    )?))
                }
                UnaryOp::Deref => {
                    let value = self.evaluate(operand)?;
                    if self.dialect.is_the_v1() {
                        // Measured on the binary of v1.1.37.02 and read in
                        // `script_expression.cpp` (`SYM_DEREF`): a quoted
                        // text or a text that is not a number answers the
                        // empty text, an address below 4096 answers zero,
                        // and the other address answers the byte that is
                        // there.
                        if self.the_node_is_a_quoted_text(operand) {
                            return Ok(Value::Text("".into()));
                        }
                        let Some(address) = self.the_bitwise_operand_of_the_v1(&value) else {
                            return Ok(Value::Text("".into()));
                        };
                        if address < 4096 {
                            return Ok(Value::Int(0));
                        }
                        let mut byte = [0u8; 1];
                        if let Some(n) = self.read_bytes_at_an_address(address, &mut byte)
                            && n > 0
                        {
                            return Ok(Value::Int(byte[0] as i64));
                        }
                        return match self.desktop().read_memory(address, 1) {
                            Ok(bytes) if !bytes.is_empty() => {
                                Ok(Value::Int(bytes[0] as i64))
                            }
                            _ => Ok(Value::Text("".into())),
                        };
                    }
                    let Some(addr) = value.to_number().map(|n| n as usize) else {
                        return Ok(Value::Text("".into()));
                    };
                    if addr == 0 {
                        return Ok(Value::Text("".into()));
                    }
                    let byte = unsafe { *(addr as *const u8) };
                    Ok(Value::Int(byte as i64))
                }
                // The reference operator: `&x`.
                //
                // The operator is carried by the arguments of a call, and
                // it points at the variable of the scope that is running:
                // a function has variables of its own, the way v2 has
                // them.
                UnaryOp::Address => {
                    // `&var := value` initializes the variable and takes its
                    // reference: the assignment runs first, and the reference
                    // is the one of the variable that was written.
                    // The v2.1 virtual reference of a property or an item:
                    // the target is read now, and the reference holds the
                    // name and the arguments of the access.
                    if self.dialect.policy().parser.the_struct_keyword_is_known {
                        match operand.as_ref() {
                            Node::Property { target, name, .. } => {
                                let target_value = self.evaluate(target)?;
                                let member = self.the_name_of_the_member(name, *line)?;
                                return Ok(crate::classes::propref::make(
                                    &target_value, &member, &[], self
                                ));
                            }
                            Node::Index { target, index, .. } => {
                                let target_value = self.evaluate(target)?;
                                let values = vec![self.evaluate(index)?];
                                // The item of an array is reached through
                                // its `__Item` member; the index is the
                                // parameter of the access.
                                return Ok(crate::classes::propref::make(
                                    &target_value, "__Item", &values, self
                                ));
                            }
                            _ => {}
                        }
                    }
                    // The v1-H takes the address of a quoted text: the
                    // source of the fork (`script_expression.cpp`,
                    // `SYM_ADDRESS`) gives the pointer of the buffer of a
                    // string token that is not empty, and the blank for an
                    // empty one or for an operand that is not a text.
                    if self.dialect.policy().runtime.carries_the_address_of_a_text
                        && matches!(operand.as_ref(), Node::Literal { .. })
                    {
                        return Ok(match operand.as_ref() {
                            Node::Literal {
                                value: LiteralValue::Text(text),
                                ..
                            } if !text.is_empty() => {
                                Value::Int(self.the_address_of_a_text(text))
                            }
                            _ => Value::Text("".into()),
                        });
                    }
                    let name = match operand.as_ref() {
                        Node::Var { name, .. } => name,
                        // The v1 takes the address of the variable whose
                        // name the script builds: `&b%i%` is the address of
                        // the variable `b1` when `i` is one. Measured on the
                        // binary of v1.1.37.02: the `NumPut` and the `StrGet`
                        // of `&b%i%` write and read the memory of `b1`.
                        Node::DynamicName {
                            pieces,
                            line: at,
                        } if self.dialect.is_the_v1() => {
                            let dynamic = self.the_name_of_the_pieces(pieces, *at)?;
                            let scope = self.the_scope_of(&dynamic);
                            let owner = self.the_owner_of_the_static(&dynamic);
                            let scope_cell = self.scope_cell_of(scope);
                            let reference = Reference {
                                name: dynamic,
                                scope,
                                alias: false,
                                owner,
                                scope_cell,
                                prop_ref: None,
                            };
                            let address = self.the_variable_address(&reference);
                            return Ok(Value::Int(address));
                        }
                        Node::Assign { name, .. } => {
                            self.evaluate(operand)?;
                            name
                        }
                        _ => {
                            // Measured on the binary of v1.1.37.02: the `&`
                            // of a value that is not a variable answers the
                            // empty text, and the parser takes the `&` of a
                            // text literal as this one: `"5abc" & 3` is the
                            // concatenation of the text and the empty text.
                            if self.dialect.is_the_v1() {
                                return Ok(Value::Text("".into()));
                            }
                            return Err(RuntimeFailure::Error(RuntimeError {
                                message: "\"&\" requires a variable.".into(),
                                line: *line,
                            }));
                        }
                    };
                    // The v1 answers the address of the memory of the
                    // variable, a number the `NumPut` and the `DllCall`
                    // write to; in v1 `&var` is valid for any variable name
                    // including names that are built-in classes/functions in
                    // v2 (`&Buffer`, `&ErrorLevel`, `&StrLen`).
                    if self.dialect.is_the_v1() {
                        let scope = self.the_scope_of(name);
                        let reference = Reference {
                            name: name.clone(),
                            scope,
                            alias: false,
                            owner: self.the_owner_of_the_static(name),
                            scope_cell: self.scope_cell_of(scope),
                            prop_ref: None,
                        };
                        let address = self.the_variable_address(&reference);
                        return Ok(Value::Int(address));
                    }
                    // A built-in variable, a function and a class cannot
                    // have their reference taken, and v2 says which one
                    // of them it is.
                    if let Some(kind) = self.cannot_be_referenced(name) {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!(
                                "This {kind} cannot have its reference taken.\n     Specifically: {name}"
                            ),
                            line: *line,
                        }));
                    }
                    if let Some(prop_ref) = self.propref_alias_of(name) {
                        return Ok(prop_ref);
                    }
                    // Measured on the binary of AutoHotkey v2.0.33: `&var`
                    // and `&var := value` refer to the variable that `var`
                    // resolves to in the current scope (global when declared
                    // global, enclosing local in a nested function closure,
                    // or local of the current function).
                    let scope = self.the_scope_of(name);
                    Ok(Value::Reference(Box::new(Reference {
                        name: name.clone(),
                        scope,
                        alias: false,
                        owner: self.the_owner_of_the_static(name),
                        scope_cell: self.scope_cell_of(scope),
                        prop_ref: None,
                    })))
                }
            },
            Node::Binary {
                op,
                left,
                right,
                line,
            } => {
                let line = *line;
                // The or-maybe is about a variable that may have no value
                // at all, so its left side is not read the way the other
                // operators read their left side.
                if *op == BinaryOp::Coalesce {
                    if let Node::Var { name, .. } = left.as_ref() {
                        if let Some(value) = self.lookup(name) {
                            return Ok(value);
                        }
                        return self.evaluate(right);
                    }
                    if let Node::DynamicName {
                        pieces,
                        line: name_line,
                    } = left.as_ref()
                    {
                        let name = self.the_name_of_the_pieces(pieces, *name_line)?;
                        if let Some(value) = self.the_variable_of_the_name(&name, *name_line)? {
                            return Ok(value);
                        }
                        return self.evaluate(right);
                    }
                    // Measured on the test suite of KeySharp (the corpus
                    // scripts `assign-unset.ahk` and `class-ownprops.ahk`) and
                    // on the notes of v2.1-alpha: the v2.1 takes any expression
                    // on the left of the `??`, and an answer that is the absent
                    // value -- or a name that has none -- is the right side.
                    if !self.dialect.policy().parser.an_expression_may_be_the_left_of_the_maybe {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: "the left side of ?? must be a variable".into(),
                            line,
                        }));
                    }
                    // In v2.1, `o.missing ?? d` and `m["missing"] ?? d` carry
                    // an implicit maybe on the final member/item lookup: if the
                    // target evaluates cleanly but the property/item itself is
                    // missing, fall back to `right`.
                    //
                    // The left side is read by the `??` itself, so the value
                    // of a call that answered no value is tolerated there:
                    // measured on the binary of v2.1-alpha.39, `(F() ?? 7)`
                    // answers `7` for a function `F` that answers `unset`.
                    self.the_no_value_is_tolerated = true;
                    let left_result = match left.as_ref() {
                        Node::Property {
                            target,
                            name,
                            line: prop_line,
                        } => match self.evaluate(target) {
                            Ok(Value::Unset) | Ok(Value::Skipped) => Ok(Value::Unset),
                            Ok(target_value) => match self.the_name_of_the_member(name, *prop_line) {
                                Ok(member) => {
                                    match self.read_property(&target_value, &member, *prop_line) {
                                        Err(failure) if the_member_is_missing(&failure) => {
                                            Ok(Value::Unset)
                                        }
                                        other => other,
                                    }
                                }
                                Err(failure)
                                    if the_failure_skips_the_dynamic_name(&failure) =>
                                {
                                    Ok(Value::Unset)
                                }
                                Err(failure) => Err(failure),
                            },
                            Err(failure) => Err(failure),
                        },
                        Node::Index {
                            target,
                            index,
                            also,
                            line: idx_line,
                        } => match self.evaluate(target) {
                            Ok(Value::Unset) | Ok(Value::Skipped) => Ok(Value::Unset),
                            // Measured on the binary of v2.1-alpha.39: the
                            // implicit maybe of the v2.1 is on the member of an
                            // object and not on an item. An item that is not
                            // there, an item that holds no value, an index that
                            // is not a number and a target that has no `__Item`
                            // are all of them the failure of the read, and the
                            // `??` does not answer its right side for them.
                            Ok(target_value) => match self.the_keys_of_an_index(index, also) {
                                Ok(keys) => {
                                    self.index_with_tolerance(&target_value, &keys, *idx_line, true)
                                }
                                Err(failure) => Err(failure),
                            },
                            Err(failure) => Err(failure),
                        },
                        _ => self.evaluate(left),
                    };
                    return match left_result {
                        // Measured on the test suite of KeySharp (the corpus
                        // script `op-null-assign.ahk`) and on the notes of
                        // v2.1-alpha: the right side of the `??` is the answer
                        // for the absent value of the script and for the result
                        // of an access that the mark of the chain passed over.
                        Ok(Value::Unset) | Ok(Value::Skipped) => self.evaluate(right),
                        Ok(value) => Ok(value),
                        Err(failure) if the_failure_is_an_unset_variable(&failure) => {
                            self.evaluate(right)
                        }
                        Err(failure) => Err(failure),
                    };
                }
                // Measured on the test suite of KeySharp (the corpus script
                // `assign-unset.ahk`) and on the notes of v2.1-alpha: the
                // comparison with the keyword of the absent value asks whether
                // the other side has a value, and that side is not read as a
                // value of its own -- `x = unset` is one when `x` has no value,
                // and `unset = x` is the same question.
                if self.dialect.policy().runtime.the_absent_value_may_be_the_class_of_the_is
                    && matches!(
                        op,
                        BinaryOp::Equal
                            | BinaryOp::StrictEqual
                            | BinaryOp::NotEqual
                            | BinaryOp::StrictNotEqual
                    )
                {
                    let the_keyword_of_the_absent_value = |node: &Node| matches!(node, Node::Var { name, .. } if name.eq_ignore_ascii_case("unset"));
                    let right_is_the_keyword = the_keyword_of_the_absent_value(right);
                    let left_is_the_keyword = the_keyword_of_the_absent_value(left);
                    if right_is_the_keyword || left_is_the_keyword {
                        let other = if right_is_the_keyword {
                            left.as_ref()
                        } else {
                            right.as_ref()
                        };
                        let absent = self.the_expression_is_absent(other)?;
                        let answer = match op {
                            BinaryOp::Equal | BinaryOp::StrictEqual => absent,
                            _ => !absent,
                        };
                        return Ok(Value::Int(answer as i64));
                    }
                }
                // Measured on the test suite of KeySharp (the corpus scripts
                // `flow-if.ahk`, `func-global-static.ahk` and
                // `op-logical-not.ahk`) and on the notes of v2.1-alpha: the
                // `is` of the absent value asks whether the left side has a
                // value at all, and the left side is not read as a value of its
                // own -- the read of a name that has none is the answer, and
                // not a failure.
                if *op == BinaryOp::Is
                    && self.dialect.policy().runtime.the_absent_value_may_be_the_class_of_the_is
                    && matches!(right.as_ref(), Node::Var { name, .. } if name.eq_ignore_ascii_case("unset"))
                {
                    let answer = match left.as_ref() {
                        Node::Var { name, .. } => self.lookup(name).is_none(),
                        _ => match self.evaluate(left) {
                            // Measured on the test suite of KeySharp (the corpus
                            // script `op-null-assign.ahk`) and on the notes of
                            // v2.1-alpha: the result of an access that the mark
                            // of the chain passed over has no value, and
                            // `x?.a is unset` is one for it.
                            Ok(Value::Unset) | Ok(Value::Skipped) => true,
                            Ok(_) => false,
                            Err(failure) if the_failure_is_an_unset_variable(&failure) => true,
                            Err(failure) => return Err(failure),
                        },
                    };
                    return Ok(Value::Int(answer as i64));
                }
                // Flatten left-associative concatenation chains (`"a" "b" "c" ...`)
                // iteratively so multi-line string concatenations use O(1) stack
                // depth and a single output buffer instead of recursing per line.
                if *op == BinaryOp::Concat {
                    let mut parts: Vec<(&Node, u32)> = Vec::new();
                    let mut cur: &Node = node;
                    while let Node::Binary {
                        op: BinaryOp::Concat,
                        left,
                        right,
                        line: concat_line,
                    } = cur
                    {
                        parts.push((right.as_ref(), *concat_line));
                        cur = left.as_ref();
                    }
                    // Measured on the binary of v1.1.37.02: the operand that
                    // comes after a list that holds nothing still runs -- the
                    // `() . F()` runs `F()` --, and the line stops there: the
                    // `() . F() . G()` runs `F()` alone, and the answer is
                    // blank.
                    if self.dialect.is_the_v1()
                        && self.the_blank_of_the_line == TheBlankOfTheLine::No
                        && the_list_of_the_v1_holds_nothing(cur)
                    {
                        if let Some((part, _)) = parts.last() {
                            self.evaluate(part)?;
                        }
                        self.the_blank_of_the_line = TheBlankOfTheLine::Stops;
                        return Ok(Value::Text("".into()));
                    }
                    let mut combined = String::new();
                    self.the_warning_of_the_unset_read = None;
                    let first = self.evaluate(cur)?;
                    if self.dialect.policy().parser.the_chain_may_be_skipped
                        && matches!(first, Value::Unset | Value::Skipped)
                    {
                        return Ok(self.the_absent_answer_of(&first));
                    }
                    let first_line = parts.last().map(|(_, l)| *l).unwrap_or(line);
                    combined.push_str(&self.the_text_of_the_concat(&first, first_line)?);
                    for (part, part_line) in parts.into_iter().rev() {
                        if self.dialect.is_the_v1() {
                            self.the_warning_of_the_unset_read = None;
                        }
                        let value = self.evaluate(part)?;
                        if self.dialect.policy().parser.the_chain_may_be_skipped
                            && matches!(value, Value::Unset | Value::Skipped)
                        {
                            return Ok(self.the_absent_answer_of(&value));
                        }
                        combined.push_str(&self.the_text_of_the_concat(&value, part_line)?);
                    }
                    return Ok(Value::Text(combined.into()));
                }
                self.the_warning_of_the_unset_read = None;
                // Measured on the binary of v1.1.37.02: the list that holds
                // nothing is the operand that is not there of the operation
                // that holds it, and the operand that comes after it still
                // runs -- the `() + F()` runs `F()`, and so do the
                // `() * F()`, the `() = F()`, the `() / F()` and the
                // `() + f.Method()`. The line stops after that operand: the
                // `() + F() + G()` runs `F()` alone, and the answer is
                // blank. The `&&` and the `||` are the exception: they answer
                // the truth of the side that comes after the list, and the
                // line goes on.
                if self.dialect.is_the_v1()
                    && self.the_blank_of_the_line == TheBlankOfTheLine::No
                    && the_list_of_the_v1_holds_nothing(left)
                {
                    let right_value = self.evaluate(right)?;
                    if self.the_blank_of_the_line != TheBlankOfTheLine::No {
                        self.the_blank_of_the_line = TheBlankOfTheLine::Stops;
                        return Ok(Value::Text("".into()));
                    }
                    return Ok(match op {
                        BinaryOp::And | BinaryOp::Or => {
                            self.the_answer_of_the_boolean(right, &right_value)
                        }
                        _ => {
                            self.the_blank_of_the_line = TheBlankOfTheLine::Stops;
                            Value::Text("".into())
                        }
                    });
                }
                let left_value = self.evaluate(left)?;
                // Measured on the binary of AutoHotkey v1.1.37.02 the value of a comparison is materialized
                // twice by the v1, and a variable that has no value is
                // warned about once for each of them.
                if self.dialect.is_the_v1() && the_operator_is_a_comparison(op) {
                    self.warn_the_unset_read_again(left);
                }
                // Measured on the test suite of KeySharp (the corpus script
                // `op-null-assign.ahk`) and on the notes of v2.1-alpha: an
                // operator that has the absent value for an operand answers the
                // absent value, and the other operand is not read --
                // `missing?.value + Bump2()` does not call `Bump2()`. The
                // operators that ask about the absent value are the ones that
                // were answered above: the coalesce, the `is` of it and the
                // comparison with the keyword.
                if self.dialect.policy().parser.the_chain_may_be_skipped
                    && matches!(left_value, Value::Unset | Value::Skipped)
                {
                    return Ok(self.the_absent_answer_of(&left_value));
                }
                match op {
                    // `and` and `or` answer the operand and not a truth:
                    // v2 hands back the last one that was true, or the
                    // first one that was not.
                    //
                    // Measured on the binary of AutoHotkey v1.1.37.02 the `&&` and the `||` of the v1 answer
                    // one and zero, and not the operand: the `"a" && "b"`
                    // is 1.
                    BinaryOp::And => {
                        if !self.the_operand_is_true(left, &left_value) {
                            return Ok(self.the_answer_of_the_boolean(left, &left_value));
                        }
                        // Measured on the binary of AutoHotkey v1.1.37.02 the operand that is not there poisons
                        // the operation that holds it: the `1 and` is the
                        // empty text, and not the zero that the `1 and ""`
                        // answers.
                        if matches!(right.as_ref(), Node::Unset { .. }) {
                            return Ok(Value::Text("".into()));
                        }
                        let right_value = self.evaluate(right)?;
                        return Ok(self.the_answer_of_the_boolean(right, &right_value));
                    }
                    BinaryOp::Or => {
                        if self.the_operand_is_true(left, &left_value) {
                            return Ok(self.the_answer_of_the_boolean(left, &left_value));
                        }
                        if matches!(right.as_ref(), Node::Unset { .. }) {
                            return Ok(Value::Text("".into()));
                        }
                        let right_value = self.evaluate(right)?;
                        return Ok(self.the_answer_of_the_boolean(right, &right_value));
                    }
                    _ => {}
                }
                if self.dialect.is_the_v1() {
                    self.the_warning_of_the_unset_read = None;
                }
                let right_value = self.evaluate(right)?;
                // Fast path: v2 integer comparisons and basic arithmetic avoid
                // v1 coercion checks and generic `values_equal_with` dispatch.
                if !self.dialect.a_value_that_is_not_a_number_is_blank()
                    && let (Value::Int(a), Value::Int(b)) = (&left_value, &right_value) {
                        match op {
                            BinaryOp::Equal | BinaryOp::StrictEqual => {
                                return Ok(Value::Int((a == b) as i64));
                            }
                            BinaryOp::NotEqual | BinaryOp::StrictNotEqual => {
                                return Ok(Value::Int((a != b) as i64));
                            }
                            BinaryOp::Less => return Ok(Value::Int((a < b) as i64)),
                            BinaryOp::Greater => return Ok(Value::Int((a > b) as i64)),
                            BinaryOp::LessEqual => return Ok(Value::Int((a <= b) as i64)),
                            BinaryOp::GreaterEqual => return Ok(Value::Int((a >= b) as i64)),
                            BinaryOp::Add => return Ok(Value::Int(a.wrapping_add(*b))),
                            BinaryOp::Subtract => return Ok(Value::Int(a.wrapping_sub(*b))),
                            BinaryOp::Multiply => return Ok(Value::Int(a.wrapping_mul(*b))),
                            _ => {}
                        }
                    }
                // Measured on the binary of AutoHotkey v1.1.37.02 the value of a comparison is materialized
                // twice by the v1, and a variable that has no value is
                // warned about once for each of them.
                if self.dialect.is_the_v1() && the_operator_is_a_comparison(op) {
                    self.warn_the_unset_read_again(right);
                }
                // Measured on the test suite of KeySharp (the corpus script
                // `op-null-assign.ahk`) and on the notes of v2.1-alpha: an
                // operand that has no value makes the operation the absent
                // value.
                if self.dialect.policy().parser.the_chain_may_be_skipped
                    && matches!(right_value, Value::Unset | Value::Skipped)
                {
                    return Ok(self.the_absent_answer_of(&right_value));
                }
                // The arithmetic of the v1 is not the one of the v2: the text
                // that is written between quotes is a string, and the value
                // of a variable is a number when it can be one.
                if self.dialect.is_the_v1()
                    && matches!(
                        op,
                        BinaryOp::Equal
                            | BinaryOp::NotEqual
                            | BinaryOp::StrictEqual
                            | BinaryOp::StrictNotEqual
                    )
                {
                    // Measured on the binary of v1.1.37.02 and read in its
                    // source (`script_expression.cpp`): when either side of
                    // an equality is an object, the answer is the identity
                    // of the two objects: the same object is equal to
                    // itself, and an object is equal to no other value.
                    let left_is_object = matches!(left_value, Value::Object(_));
                    let right_is_object = matches!(right_value, Value::Object(_));
                    if left_is_object || right_is_object {
                        let same = match (&left_value, &right_value) {
                            (Value::Object(left), Value::Object(right)) => {
                                SharedCell::ptr_eq(left, right)
                            }
                            _ => false,
                        };
                        let positive = matches!(
                            op,
                            BinaryOp::Equal | BinaryOp::StrictEqual
                        );
                        return Ok(Value::Int((positive == same) as i64));
                    }
                }
                let (left_value, right_value) = if self
                    .dialect
                    .a_value_that_is_not_a_number_is_blank()
                {
                    // The sum of a text that is written is a concatenation.
                    if *op == BinaryOp::Add && self.the_node_is_a_bare_quoted_text(left) {
                        let text =
                            format!("{}{}", left_value.to_text(), self.the_text_of(&right_value));
                        return Ok(Value::Text(text.into()));
                    }
                    // The comparison is a number when both sides are numbers,
                    // and a text otherwise.
                    if matches!(
                        op,
                        BinaryOp::Less
                            | BinaryOp::Greater
                            | BinaryOp::LessEqual
                            | BinaryOp::GreaterEqual
                    ) {
                        let answer = self.the_comparison_of_the_v1(
                            left,
                            right,
                            &left_value,
                            &right_value,
                            op,
                        );
                        return Ok(Value::Int(answer as i64));
                    }
                    if matches!(
                        op,
                        BinaryOp::Equal
                            | BinaryOp::NotEqual
                            | BinaryOp::StrictEqual
                            | BinaryOp::StrictNotEqual
                    ) {
                        // Measured on the binary of v1.1.37.02 (`script_expression.cpp`):
                        // BOTH `=`/`!=` and `==`/`!==` compare numerically when both sides
                        // are non-quoted-literal numeric values (e.g. `a := "01", b := "1";
                        // a == b` is `1`, while `"01" == "1"` is `0`). When falling back to
                        // text comparison, `==`/`!==` are always case-sensitive, `=` uses
                        // `the_method_of_the_equal_sign`, and `!=` follows `StringCaseSense`.
                        let method = match op {
                            BinaryOp::Equal => self.case_sense.the_method_of_the_equal_sign(),
                            BinaryOp::StrictEqual | BinaryOp::StrictNotEqual => {
                                CaseMethod::Exact
                            }
                            _ => self.case_sense.the_method(),
                        };
                        let same = match (
                            self.the_number_of_the_v1(left, &left_value),
                            self.the_number_of_the_v1(right, &right_value),
                        ) {
                            (Some(one), Some(other)) => the_same_number(&one, &other),
                            _ => {
                                the_same_text(&left_value.to_text(), &right_value.to_text(), method)
                            }
                        };
                        let answer = match op {
                            BinaryOp::Equal | BinaryOp::StrictEqual => same,
                            _ => !same,
                        };
                        return Ok(Value::Int(answer as i64));
                    }
                    if matches!(
                        op,
                        BinaryOp::StrictEqual
                            | BinaryOp::StrictNotEqual
                            | BinaryOp::Concat
                            | BinaryOp::RegexMatch
                            | BinaryOp::RegexNotMatch
                    ) {
                        // The equality compares the values as they are, and
                        // the concatenation wants the text of them.
                        (left_value, right_value)
                    } else {
                        // The operands of the arithmetic are numbers: the text
                        // that is written between quotes is not one, and the
                        // value of a variable is one when it can be.
                        let left = self.the_number_of_the_v1(left, &left_value);
                        let right = self.the_number_of_the_v1(right, &right_value);
                        match (left, right) {
                            (Some(left), Some(right)) => (left, right),
                            // A value that is not a number makes the operation
                            // blank, and it is not a failure.
                            _ => return Ok(Value::Text("".into())),
                        }
                    }
                } else {
                    (left_value, right_value)
                };
                Ok(match op {
                    BinaryOp::Equal => {
                        Value::Int(values_equal(&left_value, &right_value, false) as i64)
                    }
                    BinaryOp::NotEqual => {
                        Value::Int(!values_equal(&left_value, &right_value, false) as i64)
                    }
                    BinaryOp::StrictEqual => {
                        Value::Int(values_equal(&left_value, &right_value, true) as i64)
                    }
                    BinaryOp::StrictNotEqual => {
                        Value::Int(!values_equal(&left_value, &right_value, true) as i64)
                    }
                    BinaryOp::Less => {
                        let a = self.number(&left_value, line)?;
                        let b = self.number(&right_value, line)?;
                        Value::Int((a < b) as i64)
                    }
                    BinaryOp::Greater => {
                        let a = self.number(&left_value, line)?;
                        let b = self.number(&right_value, line)?;
                        Value::Int((a > b) as i64)
                    }
                    BinaryOp::LessEqual => {
                        let a = self.number(&left_value, line)?;
                        let b = self.number(&right_value, line)?;
                        Value::Int((a <= b) as i64)
                    }
                    BinaryOp::GreaterEqual => {
                        let a = self.number(&left_value, line)?;
                        let b = self.number(&right_value, line)?;
                        Value::Int((a >= b) as i64)
                    }
                    BinaryOp::Add => {
                        // Measured on the binary of v1.1.37.02:
                        // the sum of the v1 joins a text and a number: `"5" +
                        // 1` is `51`, and the sum of two numbers is a number.
                        //
                        // Measured on the binary of v1.1.37.02:
                        // the whole number that does not fit in the machine
                        // wraps the way the machine does: the sum of the
                        // 9223372036854775807 and the one is
                        // -9223372036854775808, and the product of it and the
                        // two is -2.
                        if self.dialect.policy().runtime.add_concatenates
                            && (matches!(left_value, Value::Text(_))
                                || matches!(right_value, Value::Text(_)))
                        {
                            Value::Text((format!(
                                "{}{}",
                                left_value.to_text(),
                                right_value.to_text()
                            )).into())
                        } else {
                            // Measured on the binary of v2.0.19:
                            // a text that holds a whole number adds as a whole
                            // number -- `x := "2"`, `x + 1` is 3, and `x :=
                            // "0x10"`, `x + 1` is 17 -- and a text that holds
                            // a float adds as one.
                            let a = self.the_number_value(&left_value, line)?;
                            let b = self.the_number_value(&right_value, line)?;
                            match (&a, &b) {
                                (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_add(*b)),
                                _ => Value::Float(
                                    a.to_number().unwrap_or(0.0) + b.to_number().unwrap_or(0.0),
                                ),
                            }
                        }
                    }
                    BinaryOp::Subtract => {
                        let a = self.the_number_value(&left_value, line)?;
                        let b = self.the_number_value(&right_value, line)?;
                        match (&a, &b) {
                            (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_sub(*b)),
                            _ => Value::Float(
                                a.to_number().unwrap_or(0.0) - b.to_number().unwrap_or(0.0),
                            ),
                        }
                    }
                    BinaryOp::Multiply => {
                        let a = self.the_number_value(&left_value, line)?;
                        let b = self.the_number_value(&right_value, line)?;
                        match (&a, &b) {
                            (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_mul(*b)),
                            _ => Value::Float(
                                a.to_number().unwrap_or(0.0) * b.to_number().unwrap_or(0.0),
                            ),
                        }
                    }
                    BinaryOp::Divide => {
                        let a = self.number(&left_value, line)?;
                        let b = self.number(&right_value, line)?;
                        if b == 0.0 {
                            // Measured on the binary of v1.1.37.02:
                            // the division by zero of the v1 is a blank result
                            // and not a failure.
                            if self.dialect.policy().runtime.division_by_zero_is_blank {
                                return Ok(Value::Text("".into()));
                            }
                            return Err(RuntimeFailure::Error(RuntimeError {
                                message: "Divide by zero.".into(),
                                line,
                            }));
                        }
                        Value::Float(a / b)
                    }
                    BinaryOp::IntegerDivide => {
                        // Measured on the binary of v1.1.37.02:
                        // the `//` of the v1 takes the floats and answers
                        // the whole part of the division -- the `10//1.7` is
                        // five -- while the `//` of the v2 wants the two of
                        // them whole and refuses the float with "Expected an
                        // Integer but got a Float.".
                        if self.dialect.is_the_v1() {
                            if let (Value::Int(a), Value::Int(b)) = (&left_value, &right_value) {
                                if *b == 0 {
                                    if self.dialect.policy().runtime.division_by_zero_is_blank {
                                        return Ok(Value::Text("".into()));
                                    }
                                    return Err(RuntimeFailure::Error(RuntimeError {
                                        message: "Divide by zero.".into(),
                                        line,
                                    }));
                                }
                                return Ok(Value::Int(a.wrapping_div(*b)));
                            }
                            let a = left_value.to_number().ok_or_else(|| {
                                RuntimeFailure::Error(RuntimeError {
                                    message: expected_number(&left_value),
                                    line,
                                })
                            })?;
                            let b = right_value.to_number().ok_or_else(|| {
                                RuntimeFailure::Error(RuntimeError {
                                    message: expected_number(&right_value),
                                    line,
                                })
                            })?;
                            if b == 0.0 {
                                if self.dialect.policy().runtime.division_by_zero_is_blank {
                                    return Ok(Value::Text("".into()));
                                }
                                return Err(RuntimeFailure::Error(RuntimeError {
                                    message: "Divide by zero.".into(),
                                    line,
                                }));
                            }
                            // The float branch of `SYM_FLOORDIVIDE` of the
                            // v1 is the floor of the quotient and always a
                            // float: `-5.5 // 2` is `-3.000000`.
                            return Ok(Value::Float(crate::runtime::floor(a / b)));
                        }
                        let a = self.integer(&left_value, line)?;
                        let b = self.integer(&right_value, line)?;
                        if b == 0 {
                            return Err(RuntimeFailure::Error(RuntimeError {
                                message: "Divide by zero.".into(),
                                line,
                            }));
                        }
                        Value::Int(a.wrapping_div(b))
                    }
                    BinaryOp::Power => {
                        if self.dialect.is_the_v1() {
                            // Measured on the binary of v1.1.37.02 and read
                            // in `script_expression.cpp` (`SYM_POWER`): the
                            // zero with a negative exponent, and a negative
                            // base with an exponent that is not a whole
                            // number, answer the empty text; a negative base
                            // with a whole exponent is the positive power
                            // negated when the exponent is odd; and a
                            // negative exponent gives a float.
                            if let (Value::Int(base), Value::Int(exponent)) =
                                (&left_value, &right_value)
                            {
                                if *base == 0 && *exponent < 0 {
                                    return Ok(Value::Text("".into()));
                                }
                                if *exponent < 0 {
                                    let negative = *base < 0 && *exponent % 2 != 0;
                                    let mut answer =
                                        powf((*base as f64).abs(), *exponent as f64);
                                    if negative {
                                        answer = -answer;
                                    }
                                    return Ok(Value::Float(answer));
                                }
                                if *exponent <= 63
                                    && let Some(power) = base.checked_pow(*exponent as u32)
                                {
                                    return Ok(Value::Int(power));
                                }
                                return Ok(Value::Float(powf(
                                    *base as f64,
                                    *exponent as f64,
                                )));
                            }
                            let a = left_value.to_number().unwrap_or(0.0);
                            let b = right_value.to_number().unwrap_or(0.0);
                            let left_was_negative = a < 0.0;
                            if (a == 0.0 && b < 0.0)
                                || (left_was_negative && (b % 1.0) != 0.0)
                            {
                                return Ok(Value::Text("".into()));
                            }
                            let mut answer =
                                powf(if left_was_negative { -a } else { a }, b);
                            if left_was_negative && (b % 2.0).abs() == 1.0 {
                                answer = -answer;
                            }
                            return Ok(Value::Float(answer));
                        }
                        let a = self.the_number_value(&left_value, line)?;
                        let b = self.the_number_value(&right_value, line)?;
                        // Two whole numbers with a whole exponent give a
                        // whole number; a negative exponent gives a float.
                        if let (Value::Int(base), Value::Int(exponent)) = (&a, &b)
                            && *exponent >= 0 && *exponent <= 63
                                && let Some(power) = base.checked_pow(*exponent as u32) {
                                    return Ok(Value::Int(power));
                                }
                        Value::Float(powf(
                            a.to_number().unwrap_or(0.0),
                            b.to_number().unwrap_or(0.0),
                        ))
                    }
                    BinaryOp::BitwiseAnd => {
                        if self.dialect.is_the_v1() {
                            return Ok(self.the_bitwise_binary_of_the_v1(
                                &left_value,
                                &right_value,
                                BinaryOp::BitwiseAnd,
                            ));
                        }
                        let a = self.integer(&left_value, line)?;
                        let b = self.integer(&right_value, line)?;
                        Value::Int(a & b)
                    }
                    BinaryOp::BitwiseOr => {
                        if self.dialect.is_the_v1() {
                            return Ok(self.the_bitwise_binary_of_the_v1(
                                &left_value,
                                &right_value,
                                BinaryOp::BitwiseOr,
                            ));
                        }
                        let a = self.integer(&left_value, line)?;
                        let b = self.integer(&right_value, line)?;
                        Value::Int(a | b)
                    }
                    BinaryOp::BitwiseXor => {
                        if self.dialect.is_the_v1() {
                            return Ok(self.the_bitwise_binary_of_the_v1(
                                &left_value,
                                &right_value,
                                BinaryOp::BitwiseXor,
                            ));
                        }
                        let a = self.integer(&left_value, line)?;
                        let b = self.integer(&right_value, line)?;
                        Value::Int(a ^ b)
                    }
                    BinaryOp::ShiftLeft => {
                        if self.dialect.is_the_v1() {
                            return Ok(self.the_bitwise_binary_of_the_v1(
                                &left_value,
                                &right_value,
                                BinaryOp::ShiftLeft,
                            ));
                        }
                        let a = self.integer(&left_value, line)?;
                        let b = self.shift(&right_value, line)?;
                        Value::Int(a.wrapping_shl(b))
                    }
                    BinaryOp::ShiftRight => {
                        if self.dialect.is_the_v1() {
                            return Ok(self.the_bitwise_binary_of_the_v1(
                                &left_value,
                                &right_value,
                                BinaryOp::ShiftRight,
                            ));
                        }
                        let a = self.integer(&left_value, line)?;
                        let b = self.shift(&right_value, line)?;
                        Value::Int(a.wrapping_shr(b))
                    }
                    BinaryOp::ShiftRightUnsigned => {
                        if self.dialect.is_the_v1() {
                            return Ok(self.the_bitwise_binary_of_the_v1(
                                &left_value,
                                &right_value,
                                BinaryOp::ShiftRightUnsigned,
                            ));
                        }
                        let a = self.integer(&left_value, line)? as u64;
                        let b = self.shift(&right_value, line)?;
                        Value::Int((a >> b) as i64)
                    }
                    BinaryOp::Concat => {
                        let left_text = self.the_text_of_the_concat(&left_value, line)?;
                        let right_text = self.the_text_of_the_concat(&right_value, line)?;
                        Value::Text((format!("{left_text}{right_text}")).into())
                    }
                    BinaryOp::RegexMatch => {
                        let text = self.the_text_of_the_concat(&left_value, line)?;
                        let pattern = self.the_text_of_the_concat(&right_value, line)?;
                        let regex = self.the_regex_of(&pattern).map_err(|reason| {
                            RuntimeFailure::Error(RuntimeError {
                                message: reason,
                                line,
                            })
                        })?;
                        let chars: Vec<char> = text.chars().collect();
                        let mut scratch = crate::regex::MatchScratch::new();
                        match crate::builtins::regex_find_with_callouts(
                            self,
                            &regex,
                            &text,
                            &chars,
                            &pattern,
                            0,
                            false,
                            &mut scratch,
                            line,
                        ) {
                            Ok(Some(found)) => {
                                let utf16_pos: usize = chars[..found.span().0]
                                    .iter()
                                    .map(|c| c.len_utf16())
                                    .sum();
                                Value::Int((utf16_pos + 1) as i64)
                            }
                            Ok(None) => Value::Int(0),
                            Err(err) => return Err(RuntimeFailure::Error(err)),
                        }
                    }
                    BinaryOp::RegexNotMatch => {
                        let text = self.the_text_of_the_concat(&left_value, line)?;
                        let pattern = self.the_text_of_the_concat(&right_value, line)?;
                        let regex = self.the_regex_of(&pattern).map_err(|reason| {
                            RuntimeFailure::Error(RuntimeError {
                                message: reason,
                                line,
                            })
                        })?;
                        let chars: Vec<char> = text.chars().collect();
                        let mut scratch = crate::regex::MatchScratch::new();
                        match crate::builtins::regex_find_with_callouts(
                            self,
                            &regex,
                            &text,
                            &chars,
                            &pattern,
                            0,
                            false,
                            &mut scratch,
                            line,
                        ) {
                            Ok(Some(_)) => Value::Int(0),
                            Ok(None) => Value::Int(1),
                            Err(err) => return Err(RuntimeFailure::Error(err)),
                        }
                    }
                    BinaryOp::Is => {
                        // The type specifier `Type[Count]` of the v2.1 is a
                        // class of the language, and the tree holds it as a
                        // structured array. Two of them are the same class
                        // when the element class and the count are the
                        // same: `z.y is Int32[10]` answers one.
                        if self.dialect.policy().parser.the_struct_keyword_is_known
                            && let Value::Object(right_object) = &right_value
                                && (right_object.borrow().class == "structarray"
                                    || (right_object.borrow().value_of("array class").is_some()
                                        && right_object.borrow().value_of("array count").is_some()))
                                {
                                    let the_type = |value: &Value| {
                                        let Value::Object(object) = value else {
                                            return None;
                                        };
                                        let borrowed = object.borrow();
                                        let elem = borrowed
                                            .value_of("array class")?
                                            .to_text()
                                            .to_lowercase();
                                        let count = borrowed
                                            .value_of("array count")?
                                            .to_number()? as i64;
                                        Some((elem, count))
                                    };
                                    let left_is_inst = matches!(&left_value, Value::Object(o) if o.borrow().class == "structarray");
                                    let answer = left_is_inst && the_type(&right_value) == the_type(&left_value);
                                    return Ok(Value::Int(answer as i64));
                                }
                        // The right side has to be a class, and v2 says so
                        // when it is not.
                        //
                        // Measured on the binary of v2.0.19:
                        // the value that arrived goes in the `Extra` of the
                        // failure, and the `What` is empty.
                        let Some(class) = self.class_name_of(&right_value) else {
                            return Err(RuntimeFailure::Detailed(
                                RuntimeError {
                                    message: expected_type(
                                        TypeName::Class,
                                        right_value.type_name(),
                                    ),
                                    line,
                                },
                                Detail {
                                    what: String::new(),
                                    extra: the_extra_of_the_value(&right_value),
                                },
                            ));
                        };
                        let answer = if matches!(&left_value, Value::Object(o) if o.borrow().class == "structarray")
                            && class == "struct.array"
                        {
                            true
                        } else if self.class_name_of(&left_value).is_some() {
                            // Measured on the binary of v2.0.19 a class is an Object and a Class,
                            // and it is not an instance of itself -- `C is
                            // Class` is 1, `C is Object` is 1, `C is C` is 0
                            // -- and none of the classes is a Primitive.
                            class == "class" || class == "object" || class == "any"
                        } else {
                            match &left_value {
                                Value::Object(object) => {
                                    let has_explicit_base =
                                        object.borrow().value_of(BASE).is_some();
                                    if has_explicit_base {
                                        let mut matched = class == "any";
                                        if !matched {
                                            for base_obj in self.the_chain_of_the_bases(&left_value)
                                            {
                                                let base_val = Value::Object(base_obj);
                                                if let Some(proto_cls) =
                                                    self.the_class_of_the_prototype(&base_val)
                                                    && (proto_cls == class
                                                        || self
                                                            .class_chain(&proto_cls)
                                                            .contains(&class))
                                                {
                                                    matched = true;
                                                    break;
                                                }
                                            }
                                        }
                                        matched
                                    } else if let Some(proto_owner) =
                                        self.the_class_of_the_prototype(&left_value)
                                    {
                                        // Measured on v2.0.33 and v2.1-alpha.40:
                                        // `C.Prototype is Base` tests whether `Base` is a strict
                                        // ancestor of `C` (`HasBase(C.Prototype, Base.Prototype)`),
                                        // so `Array.Prototype is Array` is 0, `Any.Prototype is Any`
                                        // is 0, `Pair.Prototype is Struct` is 1, and
                                        // `Pair.Prototype is Object` is 0.
                                        let mut matched = false;
                                        let mut cur = self.the_base_of_the_class_name(&proto_owner);
                                        for _ in 0..32 {
                                            let Some(base_cls) = cur else { break };
                                            if base_cls == class {
                                                matched = true;
                                                break;
                                            }
                                            cur = self.the_base_of_the_class_name(&base_cls);
                                        }
                                        matched
                                    } else {
                                        let name = object.borrow().class.clone();
                                        let chain = self.class_chain(&name);
                                        // `ComValue`, `VarRef`, `PropRef`, v2.1 `Struct` (and any
                                        // class whose root is `Any` without `Object`) derive
                                        // directly from `Any`, not `Object`.
                                        let directly_under_any = chain
                                            .last()
                                            .is_some_and(|root| root == "any")
                                            && !chain.iter().any(|c| c == "object");
                                        class == "any"
                                            || (class == "object" && !directly_under_any)
                                            || chain.contains(&class)
                                    }
                                }
                                // A number and a text are not objects, and v2
                                // still knows their classes: `3 is Integer` is
                                // one and `3 is Object` is zero. The class of the
                                // value is the one of the kinds of v2, and the
                                // chain of it goes up through the `Number` and
                                // the `Primitive` to the `Any`.
                                _ => {
                                    let name = left_value.type_name().name().to_lowercase();
                                    class == "any"
                                        || class == name
                                        || self.class_chain(&name).contains(&class)
                                }
                            }
                        };
                        Value::Int(answer as i64)
                    }
                    BinaryOp::And | BinaryOp::Or | BinaryOp::Coalesce => {
                        unreachable!("handled above")
                    }
                })
            }
            Node::Call {
                name,
                arguments,
                line,
            } => {
                if !self.numget_shadowed
                    && !self.dialect.is_the_v1()
                    && name.eq_ignore_ascii_case("NumGet")
                    && (arguments.len() == 2 || arguments.len() == 3)
                    && self.builtin_values.borrow().is_empty()
                    && let Some(answer) = self.eval_num_get_fast(arguments, *line) {
                        return answer;
                    }
                self.call(name, arguments, *line)
            }
            Node::CallDynamic {
                name,
                arguments,
                line,
            } => self.the_call_of_a_dynamic_name(name, arguments, *line),
            Node::New {
                path,
                arguments,
                line,
            } => self.new_instance(path, arguments, *line),
            Node::MethodCall {
                target,
                name,
                arguments,
                line,
            } => {
                // `super.m()`: the method of the base.
                if let Node::Super { .. } = &**target {
                    let name = self.the_name_of_the_member(name, *line)?;
                    return self.call_the_method_of_the_base(&name, arguments, *line);
                }
                let name = self.the_name_of_the_member(name, *line)?;
                self.call_the_method_of_a_target(target, &name, arguments, *line)
            }
            // The v1: `x[key](args)` is the call of the method whose name
            // is the key. The name is the text of the key, and the blank
            // name is the method whose name is the empty text.
            Node::MethodCallByKey {
                target,
                key,
                arguments,
                line,
            } => {
                let value = self.evaluate(target)?;
                let name = self.evaluate(key)?.to_text();
                self.call_method_on(&value, &name, arguments, *line)
            }
            Node::Property { target, name, line } => {
                // `super.value`: the property of the base.
                if let Node::Super { .. } = &**target {
                    let name = self.the_name_of_the_member(name, *line)?;
                    return self.read_the_property_of_the_base(&name, *line);
                }
                let target_value = self.evaluate(target)?;
                let name = self.the_name_of_the_member(name, *line)?;
                self.read_property(&target_value, &name, *line)
            }
            Node::Index {
                target,
                index,
                also,
                line,
            } => {
                // Measured on the test suite of KeySharp (the corpus script
                // `assign-unset.ahk`) and on the notes of v2.1-alpha: the item
                // of the chain that has no value is the absent value, and the
                // parameters of the item are not evaluated when the left side
                // has none -- `o.%n?%[f()]` does not call `f`. The target is
                // read before the parameters here, and the two are read in the
                // order that the plain item uses when the chain is not marked.
                if matches!(&**target, Node::Maybe { .. })
                    && self.dialect.policy().parser.the_chain_may_be_skipped
                {
                    let value = self.evaluate(target)?;
                    if matches!(value, Value::Unset | Value::Skipped) {
                        return Ok(self.the_absent_answer_of(&value));
                    }
                    let keys = self.the_keys_of_an_index(index, also)?;
                    return self.index_with_tolerance(&value, &keys, *line, tolerated);
                }
                // The `Struct` of the AHK_H reads a field with the keys in the
                // brackets after it, with the point or with the brackets:
                // `string["char"][2]` is the second character of the field.
                if let Node::Index {
                    target: inner,
                    index: inner_index,
                    also: inner_also,
                    line: inner_line,
                } = &**target
                    && self.dialect.policy().runtime.carries_the_struct_instance
                    && !matches!(inner.as_ref(), Node::Super { .. } | Node::Property { .. })
                {
                    let value = self.evaluate(inner)?;
                    if crate::h::struct_object::is_an_instance(&value) {
                        let mut all = self.the_keys_of_an_index(inner_index, inner_also)?.into_vec();
                        all.extend(self.the_keys_of_an_index(index, also)?.into_vec());
                        return crate::h::struct_object::the_keys(&value, &all, self, *inner_line);
                    }
                    let inner_keys = self.the_keys_of_an_index(inner_index, inner_also)?;
                    let item = self.index_a_value(&value, &inner_keys, *inner_line)?;
                    let keys = self.the_keys_of_an_index(index, also)?;
                    return self.index_a_value(&item, &keys, *line);
                }
                let keys = self.the_keys_of_an_index(index, also)?;
                // `MyStruct["",""]` of the AHK_H: the keys of one pair of
                // brackets go into the instance together.
                if keys.len() > 1
                    && self.dialect.policy().runtime.carries_the_struct_instance
                    && !matches!(&**target, Node::Super { .. } | Node::Property { .. })
                {
                    let value = self.evaluate(target)?;
                    if crate::h::struct_object::is_an_instance(&value) {
                        return crate::h::struct_object::the_keys(&value, &keys, self, *line);
                    }
                    // The keys of one pair of brackets of an object of a
                    // `DynaCall` are the arguments of one call.
                    if let Some(result) =
                        self.the_call_of_the_index_of_a_dynacall(&value, index, also, &keys, *line)
                    {
                        return result;
                    }
                    return self.index_with_tolerance(&value, &keys, *line, tolerated);
                }
                // `super["value"]`: the item of the base.
                if let Node::Super { .. } = &**target {
                    return self.read_the_item_of_the_base(&keys, *line);
                } // `x.y[z]`: the `__Get` of `x.y` is asked with the
                // parameters of the access, and the value it answers is
                // the one that is indexed.
                if let Node::Property {
                    target: object,
                    name,
                    line: property_line,
                } = &**target
                {
                    if matches!(&**object, Node::Super { .. }) {
                        let name = self.the_name_of_the_member(name, *property_line)?;
                        let (value, by_meta) =
                            self.read_the_property_of_the_base_with(&name, &keys, *property_line)?;
                        if by_meta {
                            return Ok(value);
                        }
                        return self.index_with_tolerance(&value, &keys, *line, tolerated);
                    }
                    let object_value = self.evaluate(object)?;
                    let name = self.the_name_of_the_member(name, *property_line)?;
                    let prev_com_quoted = if self.dialect.is_the_v1()
                        && crate::classes::comvalue::the_object_of(&object_value).is_some()
                    {
                        let mut flags = vec![self.the_node_is_a_quoted_text(index)];
                        flags.extend(also.iter().map(|n| self.the_node_is_a_quoted_text(n)));
                        Some(core::mem::replace(&mut self.com_quoted_args, flags))
                    } else {
                        None
                    };
                    let prop_res =
                        self.read_property_fully(&object_value, &name, &keys, *property_line);
                    if let Some(prev) = prev_com_quoted {
                        self.com_quoted_args = prev;
                    }
                    let (value, by_meta) = prop_res?;
                    // The meta-function of a class handles the whole
                    // access: the brackets are its parameters and its
                    // answer is the answer.
                    if by_meta {
                        return Ok(value);
                    }
                    return self.index_with_tolerance(&value, &keys, *line, tolerated);
                }
                let target = self.evaluate(target)?;
                // The keys of one pair of brackets of an object of a
                // `DynaCall` are the arguments of one call, and a bare
                // variable in the place of a parameter that writes one is
                // written through the brackets.
                if let Some(result) =
                    self.the_call_of_the_index_of_a_dynacall(&target, index, also, &keys, *line)
                {
                    return result;
                }
                let prev_com_quoted = if self.dialect.is_the_v1()
                    && crate::classes::comvalue::the_object_of(&target).is_some()
                {
                    let mut flags = vec![self.the_node_is_a_quoted_text(index)];
                    flags.extend(also.iter().map(|n| self.the_node_is_a_quoted_text(n)));
                    Some(core::mem::replace(&mut self.com_quoted_args, flags))
                } else {
                    None
                };
                let res = self.index_with_tolerance(&target, &keys, *line, tolerated);
                if let Some(prev) = prev_com_quoted {
                    self.com_quoted_args = prev;
                }
                res
            }
            Node::Ternary { .. } => {
                // Evaluate chained ternaries (`a ? b : c ? d : e`) iteratively
                // so deeply nested chains never exhaust small stacks (e.g.,
                // 1 MiB default stack on Windows or 2 MiB on Rust test threads).
                let mut current = node;
                loop {
                    let Node::Ternary {
                        condition,
                        then,
                        otherwise,
                        ..
                    } = current
                    else {
                        self.the_no_value_is_tolerated = tolerated;
                        return self.evaluate(current);
                    };
                    // Measured on the binary of v1.1.37.02: the condition
                    // that is a list that holds nothing takes the branch
                    // that comes right after it -- the `() ? F() : 1` runs
                    // `F()` and answers what `F()` answers --, the other
                    // branch does not run, and the line goes on. A branch
                    // that is a list that holds nothing poisons the ternary
                    // and stops the line.
                    if self.dialect.is_the_v1()
                        && self.the_blank_of_the_line == TheBlankOfTheLine::No
                        && the_list_of_the_v1_holds_nothing(condition)
                    {
                        let answer = self.evaluate(then)?;
                        if self.the_blank_of_the_line != TheBlankOfTheLine::No {
                            self.the_blank_of_the_line = TheBlankOfTheLine::Stops;
                            return Ok(Value::Text("".into()));
                        }
                        return Ok(answer);
                    }
                    let value = self.evaluate(condition)?;
                    // Measured on the test suite of KeySharp (the corpus script
                    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the
                    // question that has no value is the absent value, and neither
                    // branch of it is read.
                    if self.dialect.policy().parser.the_chain_may_be_skipped
                        && matches!(value, Value::Unset | Value::Skipped)
                    {
                        return Ok(self.the_absent_answer_of(&value));
                    }
                    current = if self.the_operand_is_true(condition, &value) {
                        then
                    } else {
                        otherwise
                    };
                }
            }
            Node::DynamicName { pieces, line } => {
                // In v2 / v2.1 / h2, `%ref%` dereferences a `VarRef` (`Value::Reference`)
                // directly against its target scope instead of looking up `reference.name`
                // in the current function's scope; in v2.1 it also dereferences `PropRef`.
                let name = if !self.dialect.is_the_v1()
                    && pieces.len() == 1
                    && let DynamicPiece::Value(piece) = &pieces[0]
                {
                    let marked = self.dialect.policy().parser.the_chain_may_be_skipped
                        && matches!(**piece, Node::Maybe { .. });
                    let value = self.evaluate(piece)?;
                    if marked && matches!(value, Value::Unset | Value::Skipped) {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: THE_SKIPPED_DYNAMIC_NAME.into(),
                            line: *line,
                        }));
                    }
                    if let Value::Reference(ref reference) = value {
                        return match self.read_reference(reference) {
                            Some(Value::Unset | Value::Skipped) | None => {
                                Err(RuntimeFailure::Detailed(
                                    RuntimeError {
                                        message: "This variable has not been assigned a value."
                                            .to_string(),
                                        line: *line,
                                    },
                                    Detail {
                                        what: String::new(),
                                        extra: reference.name.clone(),
                                    },
                                ))
                            }
                            Some(v) => Ok(v),
                        };
                    }
                    if self.dialect.policy().runtime.the_v2_1_mode_is_carried
                        && let Some(result) =
                            crate::classes::propref::read_value(&value, self, *line)
                    {
                        return result;
                    }
                    self.the_name_of_a_single_value(&value, *line)?
                } else {
                    // Measured on the binary of v2.0.19: the name
                    // of the variable is the one that the pieces make, and a name
                    // that is not a variable fails with "Variable not found." and
                    // the name in the `Extra`.
                    self.the_name_of_the_pieces(pieces, *line)?
                };
                // The name that the script builds has rules of its own, and
                // the super-global of the script is not among them.
                let built = self.the_name_is_built;
                self.the_name_is_built = true;
                let answer = self.the_variable_of_the_name(&name, *line);
                self.the_name_is_built = built;
                match answer? {
                    Some(value) => Ok(value),
                    None => {
                        // Measured on the binary of AutoHotkey v1.1.37.02 the v1 resolves the name that the
                        // double deref carries in the scope of the script
                        // when the function has no local of that name. The
                        // global of the script is the answer, and the
                        // super-global of the script is a global too.
                        if self.dialect.is_the_v1()
                            && let Some(value) = self.the_global_of_the_dynamic_name(&name) {
                                return Ok(value);
                            }
                        // Measured on the binary of AutoHotkey v1.1.37.02 the v1 does not refuse the name that is
                        // not there: it creates the variable of that name and
                        // reads it, and the answer is the empty text.
                        if self
                            .dialect
                            .the_name_that_the_script_builds_and_that_is_not_there_is_answered()
                        {
                            return Ok(Value::Text("".into()));
                        }
                        Err(RuntimeFailure::Detailed(
                            RuntimeError {
                                message: "Variable not found.".to_string(),
                                line: *line,
                            },
                            Detail {
                                what: String::new(),
                                extra: name,
                            },
                        ))
                    }
                }
            }
            Node::AssignDynamic {
                name,
                op,
                value,
                line,
            } => {
                let (_resolved, stored) = self.assign_dynamic_pieces(name, *op, value, *line)?;
                Ok(stored)
            }
            // The v2.1 makes a function definition an expression whose
            // value is the function itself. Top-level named definitions keep
            // their collected function identity; anonymous or nested block
            // definitions construct a function/closure on evaluation so they
            // work in any expression context and capture enclosing locals.
            Node::FunctionDef(fd) if self.dialect.policy().parser.a_function_definition_is_an_expression => {
                let crate::ast::FunctionDefNode {
                    name,
                    parameters,
                    body,
                    declarations,
                    line,
                    is_macro,
                    ..
                } = fd.as_ref();
                if self.scopes.is_empty() {
                    if let Some(function) = self.functions.get(&name.to_lowercase()).cloned() {
                        return Ok(func_value(name, &function));
                    }
                    let function = Function::new(
                        name.as_str(),
                        parameters.clone(),
                        body.clone(),
                        declarations.clone(),
                        Vec::new(),
                        None,
                        Vec::new(),
                        *is_macro,
                    );
                    self.functions.insert(name.to_lowercase(), function.clone());
                    return Ok(func_value(name, &function));
                }
                let static_key = self.nested_static_key(name, *line);
                let mut function = Function::new(
                    name.as_str(),
                    parameters.clone(),
                    body.clone(),
                    declarations.clone(),
                    self.lexical_scopes(),
                    self.lexical_frames(),
                    self.lexical_declarations(),
                    *is_macro,
                );
                Rc::make_mut(&mut function).static_key = static_key;
                let captures = body.iter().any(|stmt| {
                    crate::warnings::the_names_that_a_node_reads(stmt)
                        .iter()
                        .any(|ident| self.the_scope_around_has(ident))
                });
                let closure_name = self.make_a_closure(function.clone());
                Ok(closure_value(&closure_name, &function, captures))
            }
            Node::FunctionDef(fd) => Err(RuntimeFailure::Error(RuntimeError {
                message: "this is a statement, not an expression".into(),
                line: fd.line,
            })),
            Node::Expression { .. }
            | Node::LegacyExpression { .. }
            | Node::Block { .. }
            | Node::LegacyCall { .. }
            | Node::LegacyIf(..)
            | Node::LegacyAssign { .. }
            | Node::If { .. }
            | Node::Switch { .. }
            | Node::While(..)
            | Node::Try(..)
            | Node::Throw { .. }
            | Node::Loop(..)
            | Node::Break { .. }
            | Node::Continue { .. }
            | Node::Spread { .. }
            | Node::Label { .. }
            | Node::Goto { .. }
            | Node::Gosub { .. }
            | Node::GotoComputed { .. }
            | Node::HotkeyDefinition { .. }
            | Node::Return { .. }
            | Node::ExitApp { .. }
            | Node::Directive { .. }
            | Node::ClassDef(..) => Err(RuntimeFailure::Error(RuntimeError {
                message: "this is a statement, not an expression".into(),
                line: node.line(),
            })),
        }
    }

    /// Replace `%name%` with the value of the name.
    ///
    /// AutoHotkey's way of putting a variable in a string. A `%` that is
    /// not a complete `%name%` is left alone, so a path with a percent
    /// sign in it survives. A name that is not set is left alone too.
    ///
    /// The name may be a path: `%object.property%` is the property of
    /// the object, and the path may go deeper. The string is read where
    /// it is written, so the name that answers is the name of the scope
    /// that is writing it.
    ///
    /// A name that the runtime cannot answer fails the statement with
    /// the reason, the way the bare name does.
    pub(crate) fn interpolate(&mut self, text: &str, line: u32) -> Result<String, RuntimeError> {
        if !text.contains('%') {
            return Ok(text.to_string());
        }
        let mut out = String::with_capacity(text.len());
        let chars: Vec<char> = text.chars().collect();
        let mut index = 0usize;
        while index < chars.len() {
            if chars[index] == '%' {
                if let Some(offset) = chars[index + 1..].iter().position(|c| *c == '%') {
                    let close = index + 1 + offset;
                    let reference: String = chars[index + 1..close].iter().collect();
                    if let Some(value) = self.resolve_reference(reference.trim(), line)? {
                        let text = value.as_text().map_err(|got| RuntimeError {
                            message: expected_type(TypeName::String, got),
                            line,
                        })?;
                        out.push_str(&text);
                        index = close + 1;
                        continue;
                    }
                    out.push_str(&chars[index..=close].iter().collect::<String>());
                    index = close + 1;
                    continue;
                }
                out.extend(&chars[index..]);
                break;
            }
            out.push(chars[index]);
            index += 1;
        }
        Ok(out)
    }

    /// The write of a property that takes parameters, when the target of an
    /// item write is a property: `o.Writable[1] := v`.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `op-null-assign.ahk`) and on the notes of v2.1-alpha: the brackets after
    /// the name of a property that takes parameters are the parameters of the
    /// property, and the write of them is the write of the property -- the
    /// setter is run with them -- and not the write of an item of the value of
    /// the property.
    pub(super) fn write_the_property_of_a_parameterised_item(
        &mut self,
        property: &Node,
        index: &Node,
        also: &[Node],
        op: AssignOp,
        value: &Node,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let Node::Property {
            target,
            name,
            line: property_line,
        } = property
        else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "the target of the write is not a property".into(),
                line,
            }));
        };
        let object_value = self.evaluate(target)?;
        // Measured on the test suite of KeySharp (the corpus script
        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the write
        // through the chain that has no value is skipped with the parameters of
        // the property and the value that is written.
        if self.dialect.policy().parser.the_chain_may_be_skipped
            && matches!(object_value, Value::Unset | Value::Skipped)
        {
            return Ok(self.the_absent_answer_of(&object_value));
        }
        let name = self.the_name_of_the_member(name, *property_line)?;
        // The property that declares no parameters holds the value whose item
        // the brackets name: `o.p[1] := v` writes the item of the value of `p`.
        // COM objects support parameterized properties (e.g. `dict.Item[key] := val`)
        // natively via DISPATCH_PROPERTYPUT with key+value parameters.
        // When the property has no own value / accessor on `object_value` and
        // the object's class defines `__Set`, `obj.prop[k] := v` invokes
        // `__Set("prop", [k], v)` directly without evaluating `obj.prop` first.
        let has_meta_set_target = match &object_value {
            Value::Object(obj) => {
                let borrowed = obj.borrow();
                let lower = name.to_lowercase();
                !borrowed.properties.contains_key(&lower)
                    && self.the_accessor_of(&object_value, &name).is_none()
                    && self.find_method_in(&borrowed.class, "__set").is_some()
            }
            _ => false,
        };
        if crate::classes::comvalue::the_object_of(&object_value).is_none()
            && !has_meta_set_target
            && !self
                .the_accessor_of(&object_value, &name)
                .map(|access| !access.parameters.is_empty())
                .unwrap_or(false)
        {
            let (held, _) = self.read_property_fully(&object_value, &name, &[], *property_line)?;
            let keys = self.the_keys_of_an_index(index, also)?;
            let value = self.evaluate(value)?;
            return self.set_item(&held, &keys, op, value, line);
        }
        let keys = self.the_keys_of_an_index(index, also)?;
        let value = self.evaluate(value)?;
        // The write of the property is the setter with the value that is
        // written; the getter is asked only by the operator that reads the
        // value that is there -- `+=` and the others -- because the read of the
        // getter may have a side effect of its own, and v2.1 does not take one
        // that the write does not need.
        let stored = match op {
            AssignOp::Set => value,
            _ => {
                let (current, _) =
                    self.read_property_fully(&object_value, &name, &keys, *property_line)?;
                self.apply_assign(op, &name, Some(current), value, line)?
            }
        };
        self.write_property_with(&object_value, &name, &keys, stored.clone(), line)?;
        Ok(stored)
    }

    /// Write an item of a value: `obj[key] := value`.
    ///
    /// The write goes to the class that owns the value: the map and the
    /// array know how to write an item of theirs. A class of the script
    /// has no way to write one, and v2.0.19 asks nothing else of it:
    /// the meta-functions answer for the properties that are not there,
    /// and `x[y]` asks only the `__Item` property.
    pub(crate) fn set_item(
        &mut self,
        target: &Value,
        keys: &[Value],
        op: AssignOp,
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the test suite of KeySharp (the corpus script
        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the item of the
        // absent value is written to nothing, and the value of the write is the
        // value that was written.
        if self.dialect.policy().parser.the_chain_may_be_skipped {
            match target {
                Value::Skipped => return Ok(value),
                Value::Unset => return Err(self.the_failure_of_an_absent_value(line)),
                _ => {}
            }
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // write of the item of a value that is not an object is dropped by
        // the v1.
        let Value::Object(object) = target else {
            if self.dialect.the_item_of_an_object_is_its_property()
                && self
                    .dialect
                    .the_write_of_a_property_of_a_value_that_is_not_an_object_is_dropped()
            {
                return Ok(value);
            }
            return Err(self.no_item(target, line));
        };
        // A write into an element of a structured array goes into the
        // buffer of the array, at the offset of that element.
        if object.borrow().class == "structarray" && keys.len() == 1 {
            let (owner, base, stride, element, index) = {
                let borrowed = object.borrow();
                (
                    borrowed
                        .value_of("struct owner")
                        .unwrap_or_else(|| target.clone()),
                    borrowed
                        .value_of("struct offset")
                        .map(|value| value.to_number().unwrap_or(0.0) as i64)
                        .unwrap_or(0),
                    borrowed
                        .value_of("array stride")
                        .map(|value| value.to_number().unwrap_or(0.0) as i64)
                        .unwrap_or(0),
                    borrowed
                        .value_of("array class")
                        .map(|value| value.to_text().to_string())
                        .unwrap_or_default(),
                    keys[0].to_number().unwrap_or(0.0) as i64,
                )
            };
            let kind = crate::structs::numeric(&element).ok_or_else(|| {
                RuntimeFailure::Error(RuntimeError {
                    message: format!("{element} is not a numeric struct class"),
                    line,
                })
            })?;
            crate::classes::buffer::write_numbers(
                &owner,
                base + (index - 1).max(0) * stride,
                &[(kind, value.clone())],
                line,
            )?;
            return Ok(value);
        }
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // writing `a[k1, k2, ...] := val` chains through intermediate objects,
        // auto-creating nested objects when an intermediate slot is not yet an
        // object (equivalent to `if !IsObject(a[k1]) a[k1] := []; a[k1][k2] := val`).
        if self.dialect.the_index_with_a_comma_is_a_chain()
            && keys.len() > 1
            && !matches!(target, Value::Object(object) if object.borrow().class == "comobjarray")
        {
            let mut current = target.clone();
            for key in &keys[..keys.len() - 1] {
                let next = self.index_a_value(&current, core::slice::from_ref(key), line)?;
                current = match next {
                    Value::Object(_) => next,
                    _ => {
                        let nested = crate::classes::array::of_items(Vec::new());
                        self.set_item(
                            &current,
                            core::slice::from_ref(key),
                            AssignOp::Set,
                            nested.clone(),
                            line,
                        )?;
                        nested
                    }
                };
            }
            let last = keys.last().expect("keys has at least two elements");
            return self.set_item(&current, core::slice::from_ref(last), op, value, line);
        }
        // Fast path for single-key plain assignment on built-in Map / Array:
        // avoids cloning `object.class` on every `m[k] := v` or `a[i] := v`.
        if keys.len() == 1 && matches!(op, AssignOp::Set) {
            let builtin_class = match object.borrow().class.as_str() {
                "map" => Some("map"),
                "array" => Some("array"),
                _ => None,
            };
            if let Some(cls) = builtin_class
                && let Some(result) =
                    crate::classes::set_item(cls, &keys[0], target, value.clone(), self, line)
                {
                    result?;
                    return Ok(value);
                }
        }
        let class = object.borrow().class.clone();
        // The compound operators read what is there before they write.
        let value = match op {
            AssignOp::Set => value,
            AssignOp::CoalesceSet => {
                self.the_no_value_is_tolerated = self.the_v2_1_mode_is_carried();
                let read_res = self.read_item(target, keys, line);
                self.the_no_value_is_tolerated = false;
                match read_res {
                    Ok(Value::Unset) | Ok(Value::Skipped) => value,
                    Ok(existing) => return Ok(existing),
                    // Measured on the binary of v2.1-alpha.39: the `??=` of an
                    // item that holds no value is the `UnsetItemError` of the
                    // read, and it does not write. A property that holds no
                    // value is not an item, and the `??=` of it writes.
                    Err(failure)
                        if the_member_is_missing(&failure)
                            && !(self.dialect.policy().runtime.the_v2_1_mode_is_carried
                                && the_item_has_no_value(&failure)) =>
                    {
                        value
                    }
                    Err(failure) => return Err(failure),
                }
            }
            other => {
                let current = self.read_item(target, keys, line)?;
                if self
                    .dialect
                    .the_compound_write_of_a_thing_that_is_not_a_number_is_dropped()
                    && !matches!(op, AssignOp::Set | AssignOp::Concat)
                    && !self.the_value_is_a_number_of_the_v1(&current)
                {
                    return Ok(current);
                }
                self.apply_assign(other, "the item", Some(current), value, line)?
            }
        };
        // Multi-dimensional `ComObjArray` indexing (`arr[i, j] := v`).
        if class == "comobjarray"
            && keys.len() > 1
            && let Some(result) =
                crate::classes::comvalue::set_array_item(keys, target, value.clone(), self, line)
        {
            result?;
            return Ok(value);
        }
        // Measured on the binary of v2.0.19: an item with more
        // than one parameter is the `__Item` of a class of the script with all
        // of them, and the class types take one: a map and an array answer
        // "Too many parameters passed to function." with the accessor in the
        // `Extra`.
        if keys.len() > 1 && !self.dialect.the_item_of_an_object_is_its_property() {
            if let Some(access) = self.the_accessor_of(target, "__Item") {
                let Some(setter) = &access.setter else {
                    return Err(self.no_item(target, line));
                };
                self.call_the_body_of_an_accessor(
                    target,
                    &access,
                    setter,
                    line,
                    keys,
                    Some(&value),
                )?;
                return Ok(value);
            }
            if crate::classes::is_type(&class) {
                return Err(self.too_many_parameters_of_an_item(&class, true, line));
            }
        }
        let Some(key) = keys.first() else {
            return Err(self.too_few_parameters_of_an_item(&class, true, line));
        };
        if let Some(result) =
            crate::classes::set_item(&class, key, target, value.clone(), self, line)
        {
            result?;
            return Ok(value);
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // item of an object of the v1 is the property of that name.
        // Compound operators were already applied above, so plain `:=` does
        // not invoke `__Get` before writing.
        if self.dialect.the_item_of_an_object_is_its_property() {
            if let Value::Int(n) = key
                && self.find_method_in(&class, "__set").is_none()
                && !self.classes.contains_key(&class)
            {
                let field = format!("\u{2}int:{n}");
                let note = {
                    let borrowed = object.borrow();
                    self.dialect.is_the_v1()
                        && borrowed.class.is_empty()
                        && !borrowed.properties.contains_key(&field)
                };
                if note {
                    let count = the_count_of_the_v1_fields(&object.borrow());
                    note_the_insert_of_a_v1_field(object, count);
                }
                object.borrow_mut().properties.insert(
                    field,
                    Property {
                        name: n.to_string(),
                        value: value.clone(),
                        enumerable: true,
                        sequence: THE_WRITES.fetch_add(1, core::sync::atomic::Ordering::Relaxed),
                    },
                );
                return Ok(value);
            }
            let name = key.to_text();
            self.write_property(target, &name, value.clone(), line)?;
            return Ok(value);
        }
        // The item of an object of a class of the script is the property
        // `__Item` of it, and the setter takes the parameters and the value.
        if let Some(access) = self.the_accessor_of(target, "__Item") {
            let Some(setter) = &access.setter else {
                return Err(self.no_item(target, line));
            };
            self.call_the_body_of_an_accessor(target, &access, setter, line, keys, Some(&value))?;
            return Ok(value);
        }
        if let Some(base) = self.the_builtin_base_of(&class)
            && let Some(result) =
                crate::classes::set_item(&base, key, target, value.clone(), self, line)
        {
            result?;
            return Ok(value);
        }
        Err(self.no_item(target, line))
    }
    /// The value of an item of an object: `obj[key]`.
    pub(super) fn read_item(
        &mut self,
        target: &Value,
        keys: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the test suite of KeySharp (the corpus scripts
        // `op-null-assign.ahk` and `class-ownprops.ahk`) and on the notes of
        // v2.1-alpha: the item of the absent value is the absent value in the
        // dialect that carries the chain of the v2.1.
        if self.dialect.policy().parser.the_chain_may_be_skipped {
            match target {
                Value::Skipped => return Ok(Value::Skipped),
                Value::Unset => return Err(self.the_failure_of_an_absent_value(line)),
                _ => {}
            }
        }
        // The structured array of the v2.1: a class of a struct indexed with
        // a number makes an array of that many instances, `Int32[10]`.
        if self.dialect.policy().parser.the_struct_keyword_is_known && keys.len() == 1
            && let Some(class) = self.class_name_of(target).map(|name| name.to_string()) {
                let is_a_struct = class.eq_ignore_ascii_case("struct")
                    || crate::structs::numeric(&class).is_some()
                    || self
                        .classes
                        .get(&class.to_lowercase())
                        .is_some_and(|definition| definition.is_struct);
                if is_a_struct {
                    let count = keys[0].to_number().unwrap_or(0.0) as usize;
                    return self.the_struct_array_class(&class, count, line);
                }
            }
        let Value::Object(object) = target else {
            if self.dialect.a_member_that_is_not_there_is_answered() {
                return Ok(Value::Text("".into()));
            }
            return Err(self.no_item(target, line));
        };
        // An item of a structured array is a view into its buffer at the
        // offset of that element.
        if object.borrow().class == "structarray" && keys.len() == 1 {
            let borrowed = object.borrow();
            let owner = borrowed
                .value_of("struct owner")
                .unwrap_or_else(|| target.clone());
            let base = borrowed
                .value_of("struct offset")
                .map(|value| value.to_number().unwrap_or(0.0) as i64)
                .unwrap_or(0);
            let stride = borrowed
                .value_of("array stride")
                .map(|value| value.to_number().unwrap_or(0.0) as i64)
                .unwrap_or(0);
            let element = borrowed
                .value_of("array class")
                .map(|value| value.to_text().to_string())
                .unwrap_or_default();
            let index = keys[0].to_number().unwrap_or(0.0) as i64;
            // The positions of a script count from one, and the bytes
            // count from nought.
            let place = base + (index - 1).max(0) * stride;
            // Measured on the binary of v2.1-alpha.39: the item of an array of
            // a numeric type is the number it holds, and not a box of it.
            if let Some(kind) = crate::structs::numeric(&element) {
                return crate::classes::buffer::read_number(&owner, place, kind, line);
            }
            let view = self.the_object_of_a_class(&element);
            if let Value::Object(cell) = &view {
                let mut cell = cell.borrow_mut();
                put(&mut cell.properties, "struct owner", owner);
                put(&mut cell.properties, "struct offset", Value::Int(place));
            }
            return Ok(view);
        }
        // Fast path for single-key read on built-in Map / Array when no user
        // classes could override `__Item`: skips `class.clone()`, accessor
        // lookup, and method table search.
        if keys.len() == 1 {
            let builtin_class = match object.borrow().class.as_str() {
                "map" if !self.classes.contains_key("map") => Some("map"),
                "array" if !self.classes.contains_key("array") => Some("array"),
                _ => None,
            };
            if let Some(cls) = builtin_class {
                // Measured on the binary of v2.1-alpha.39: the key of an array
                // that is not a number is the `IndexError` of the item that is
                // not there, and the key of a map that is not there is the
                // `UnsetItemError` of an item that holds no value.
                if let Some(result) = crate::classes::item(cls, &keys[0], target, self, line) {
                    return result;
                }
            }
        }
        let class = object.borrow().class.clone();
        // The DynaCall of the AHK_H: the keys of one pair of brackets are
        // the arguments of the call -- `AHKCMD[65305]` is `AHKCMD(65305)`.
        // The values that come here hold no reference, so a parameter that
        // writes a variable is not written through them; the index that is
        // read from its nodes asks `the_call_of_the_index_of_a_dynacall`
        // first, and that one builds the references. Under the h1 a text key
        // is the number at its start, and nought when it does not start with
        // one; under the h2 the keys are read like the arguments of a call.
        if class == crate::h::dynacall::THE_CLASS
            && let Some(result) =
                crate::h::dynacall::called_with_the_keys(target, keys, self, line)
        {
            return result;
        }
        // Measured on the binary of v2.0.19: the item of an
        // object of a class of the script is the property `__Item` of it, and
        // the getter of it takes the parameters of the index.
        if let Some(access) = self.the_accessor_of(target, "__Item") {
            let Some(getter) = &access.getter else {
                if let Some(base) = self.the_builtin_base_of(&class)
                    && let Some(key) = keys.first()
                    && let Some(result) = crate::classes::item(&base, key, target, self, line)
                {
                    return result;
                }
                return Err(self.no_item(target, line));
            };
            let empty_brackets = keys.len() == 1 && matches!(keys[0], Value::Unset);
            let effective_keys: &[Value] = if empty_brackets { &[] } else { keys };
            if access.parameters.is_empty() {
                if effective_keys.is_empty() {
                    let value =
                        self.call_the_body_of_an_accessor(target, &access, getter, line, &[], None)?;
                    return Ok(value);
                }
                if keys.len() > 1 {
                    return Err(self.too_many_parameters_of_an_item(&class, false, line));
                }
                let value =
                    self.call_the_body_of_an_accessor(target, &access, getter, line, &[], None)?;
                return self.read_item(&value, keys, line);
            }
            let is_variadic = access.parameters.iter().any(|parameter| parameter.variadic);
            if !is_variadic && effective_keys.len() > access.parameters.len() {
                return Err(self.too_many_parameters_of_an_item(&class, false, line));
            }
            let value = self.call_the_body_of_an_accessor(
                target,
                &access,
                getter,
                line,
                effective_keys,
                None,
            )?;
            return Ok(value);
        }
        // Measured on the binary of v2.0.19: `obj[3]` is a
        // function whose name is "C.Prototype.__Item" when the class declares
        // a method of that name.
        if let Some((defining, method)) = self.find_method_in(&class, "__item") {
            return Ok(self.method_reference(&defining, &method));
        }
        // Multi-dimensional `ComObjArray` indexing (`arr[i, j]`).
        if class == "comobjarray"
            && keys.len() > 1
            && let Some(result) = crate::classes::comvalue::array_item(keys, target, self, line)
        {
            return result;
        }
        // The class types of the runtime take the item with one parameter,
        // and the one that has more is the measured failure.
        if keys.len() > 1
            && !self.dialect.the_item_of_an_object_is_its_property()
            && crate::classes::is_type(&class)
        {
            return Err(self.too_many_parameters_of_an_item(&class, false, line));
        }

        let Some(key) = keys.first() else {
            return Err(self.too_few_parameters_of_an_item(&class, false, line));
        };
        if let Some(result) = crate::classes::item(&class, key, target, self, line) {
            return result;
        }
        if let Some(base) = self.the_builtin_base_of(&class)
            && let Some(result) = crate::classes::item(&base, key, target, self, line)
        {
            return result;
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // item of an object of the v1 is the property of that name.
        if self.dialect.the_item_of_an_object_is_its_property() {
            if let Value::Int(n) = key
                && let Value::Object(object) = target
            {
                match self.find_v1_int_key_in_chain(object, *n) {
                    Ok(Some(value)) => return Ok(value),
                    Ok(None) => return Ok(Value::Text("".into())),
                    Err(()) => {}
                }
            }
            let name = key.to_text();
            return self.read_property(target, &name, line);
        }
        // The `__Item` of the class is the method behind the index syntax,
        // and a class that has one answers it with the parameters of the
        // index.
        if let Some(result) = crate::classes::call(&class, "__item", target, keys, self, line) {
            return result;
        }
        // The default value of the AHK_H answers for an item that the
        // object does not have.
        if let Some(value) = self.the_default_value_of_an_object(target) {
            return Ok(value);
        }
        if self.dialect.a_member_that_is_not_there_is_answered() {
            return Ok(Value::Text("".into()));
        }
        Err(self.no_item(target, line))
    }
    /// The value of a reference: a name, or a path of names.
    ///
    /// `p.x` is the property `x` of the object `p`, and the path may go
    /// deeper. A name that is not set has no value, and a path that
    /// breaks has none either: the text is left alone, the way
    /// AutoHotkey leaves it alone.
    ///
    /// A name that is one of the built-in variables is answered by the
    /// table of them, and one that the runtime cannot answer fails with
    /// the reason.
    pub(super) fn resolve_reference(
        &mut self,
        reference: &str,
        line: u32,
    ) -> Result<Option<Value>, RuntimeError> {
        let mut parts = reference.split('.');
        let Some(name) = parts.next() else {
            return Ok(None);
        };
        let found = self.lookup(name);
        let mut value = match found {
            Some(value) => value,
            // The name may be one of the built-in variables: the table of
            // them knows whether it is one, and the runtime may not be
            // able to answer it.
            None => match self.the_built_in_variable(name) {
                Some(Ok(value)) => value,
                Some(Err(error)) => {
                    return Err(RuntimeError {
                        message: error.message,
                        line,
                    });
                }
                // A name that is not set is left alone.
                None => return Ok(None),
            },
        };
        for part in parts {
            let Ok(next) = self.read_property(&value, part, line) else {
                return Ok(None);
            };
            value = next;
        }
        // A virtual reference is dereferenced by the write of `%ref%`: the
        // value is the one of the place the reference names.
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && let Some(value_ref) = crate::classes::propref::read_value(&value, self, line) {
                return match value_ref {
                    Ok(value) => Ok(Some(value)),
                    Err(RuntimeFailure::Error(error)) => Err(error),
                    Err(RuntimeFailure::Detailed(error, _)) => Err(error),
                    Err(_) => Ok(None),
                };
            }
        Ok(Some(value))
    }

    pub(super) fn validate_dynamic_name(
        &self,
        name: &str,
        line: u32,
        allow_blank: bool,
    ) -> Result<(), RuntimeFailure> {
        if name.is_empty() {
            if !allow_blank && self.dialect.the_blank_dynamic_name_is_refused() {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: self
                        .dialect
                        .the_message_of_the_blank_dynamic_name()
                        .to_string(),
                    line,
                }));
            }
            return Ok(());
        }
        if !self.dialect.the_name_that_the_script_builds_is_legal(name) {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "The following variable name contains an illegal character:\n\"{name}\""
                ),
                line,
            }));
        }
        Ok(())
    }

    /// Validate a single already-evaluated piece as a dynamic variable name.
    pub(super) fn the_name_of_a_single_value(
        &self,
        value: &Value,
        line: u32,
    ) -> Result<String, RuntimeFailure> {
        self.the_name_of_a_single_value_inner(value, line, false)
    }

    pub(super) fn the_name_of_a_single_value_inner(
        &self,
        value: &Value,
        line: u32,
        allow_blank: bool,
    ) -> Result<String, RuntimeFailure> {
        let name = match value {
            Value::Text(text) => text.to_string(),
            Value::Int(_) | Value::Float(_) => value.to_text(),
            Value::Reference(reference) => reference.name.clone(),
            other => {
                let kind = other.the_kind();
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: format!(
                        "Expected a String or VarRef but got a{} {}.",
                        the_article_of(&kind),
                        kind
                    ),
                    line,
                }));
            }
        };
        self.validate_dynamic_name(&name, line, allow_blank)?;
        Ok(name)
    }

    /// The call of the v1 whose name the script builds: `%c%(args)`.
    ///
    /// Measured on the binary of the v1-H: when the name is one value that
    /// holds a function, a bound function or an object of a `DynaCall`, the
    /// fork calls the value instead of building a name -- `%c%(3)` with
    /// `c := Func("MyFunc")` answers `6`, `%c%(6, 7, 2)` with
    /// `c := DynaCall("kernel32\MulDiv", "iii")` answers `21`, and `%b%(2)`
    /// with `b := ObjBindMethod(f, "Int", 6, 7)` answers `21` as well. A
    /// name that pieces make is built the way it was: `c := "MyFunc"` calls
    /// `MyFunc(3)`, and `%a%%b%(3)` calls the function of the name the two
    /// pieces make.
    ///
    /// The value of the piece is read once here, so that a piece that has a
    /// side effect is not read twice.
    pub(super) fn the_call_of_a_dynamic_name(
        &mut self,
        pieces: &[DynamicPiece],
        arguments: &[Node],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let allow_blank = self.dialect.is_the_v1();
        if self.dialect.is_the_v1()
            && pieces.len() == 1
            && let DynamicPiece::Value(piece) = &pieces[0]
        {
            let value = self.evaluate(piece)?;
            if the_value_is_called_by_the_fork(&value) {
                return self.call_the_value_of(value, arguments, line);
            }
            let name = self.the_name_of_a_single_value_inner(&value, line, allow_blank)?;
            return self.call(&name, arguments, line);
        }
        let resolved = self.the_name_of_the_pieces_inner(pieces, line, allow_blank)?;
        self.call(&resolved, arguments, line)
    }

    /// The name that the pieces of the script make.
    ///
    /// Measured on the binary of v2.0.19: the value of a
    /// piece is a text or a reference, and a value of another kind is
    /// refused with the kind of it.
    pub(super) fn the_name_of_the_pieces(
        &mut self,
        pieces: &[DynamicPiece],
        line: u32,
    ) -> Result<String, RuntimeFailure> {
        self.the_name_of_the_pieces_inner(pieces, line, false)
    }

    pub(super) fn the_name_of_the_pieces_inner(
        &mut self,
        pieces: &[DynamicPiece],
        line: u32,
        allow_blank: bool,
    ) -> Result<String, RuntimeFailure> {
        let mut name = String::new();
        for piece in pieces {
            match piece {
                DynamicPiece::Text(text) => name.push_str(text),
                DynamicPiece::Value(piece) => {
                    // A piece marked with `?` carries its own absent value:
                    // the name cannot be built, and the access that follows
                    // is skipped before any property of the object is read.
                    let marked = self.dialect.policy().parser.the_chain_may_be_skipped
                        && matches!(**piece, Node::Maybe { .. });
                    let value = self.evaluate(piece)?;
                    if marked && matches!(value, Value::Unset | Value::Skipped) {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: THE_SKIPPED_DYNAMIC_NAME.into(),
                            line,
                        }));
                    }
                    match &value {
                        Value::Text(text) => name.push_str(text),
                        Value::Int(_) | Value::Float(_) => name.push_str(&value.to_text()),
                        Value::Reference(reference) => name.push_str(&reference.name),
                        other => {
                            let kind = other.the_kind();
                            return Err(RuntimeFailure::Error(RuntimeError {
                                message: format!(
                                    "Expected a String or VarRef but got a{} {}.",
                                    the_article_of(&kind),
                                    kind
                                ),
                                line,
                            }));
                        }
                    }
                }
            }
        }
        // Measured on the binary of v1.1.37.02 (source/script.cpp:9090):
        // the name that the script builds and that is blank is a refusal
        // of the v1 -- "This dynamic variable is blank. If this variable
        // was not intended to be dynamic, remove the % symbols from it."
        // -- and the thread of the script ends with it. When resolving a
        // v1 dynamic call (`%fn%()`), official v1 evaluates args and returns
        // "" if the target name is blank or missing.
        self.validate_dynamic_name(&name, line, allow_blank)?;
        Ok(name)
    }

    /// The name of a member, when the script builds it.
    ///
    /// Measured on the binary of v2.0.19: the name of the
    /// member is the text that is written and the values of the
    /// expressions, and `m.%x%` is the member whose name is the value of
    /// `x`.
    pub(super) fn the_name_of_the_member<'b>(
        &mut self,
        name: &'b MemberName,
        line: u32,
    ) -> Result<alloc::borrow::Cow<'b, str>, RuntimeFailure> {
        match name {
            MemberName::Text(text) => Ok(alloc::borrow::Cow::Borrowed(text.as_str())),
            MemberName::Dynamic(pieces) => self
                .the_name_of_the_pieces(pieces, line)
                .map(alloc::borrow::Cow::Owned),
        }
    }

    /// The value of the variable of that name.
    ///
    /// Measured on the binary of v2.0.19: the name of a
    /// dynamic variable reference is the name of a variable, and not a path
    /// of names: `%m.a%` is the variable `m.a`, and it is not there. The
    /// name is looked up the way a name that is written is looked up: a
    /// function of the script and a class are values too.
    pub(super) fn the_variable_of_the_name(
        &mut self,
        name: &str,
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        if let Some(value) = self.lookup(name) {
            return Ok(Some(value));
        }
        match self.the_built_in_variable(name) {
            Some(Ok(value)) => Ok(Some(value)),
            Some(Err(error)) => Err(RuntimeFailure::Error(RuntimeError {
                message: error.message,
                line,
            })),
            None => Ok(None),
        }
    }

    /// The value of the global of the script that a name that the script
    /// builds carries, in the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// double deref of an expression resolves the name that it carries in
    /// the scope of the script when the function that runs has no local of
    /// that name.
    /// - the `plain := "plain-global"` of the top level and the
    ///   `out := %nm%` of a function that is called with "plain" give
    ///   "plain-global";
    /// - the `Global super := "super-global"` of the top level gives
    ///   "super-global", and a super-global is a global of the script;
    /// - the local that the function made wins: the `plain := "the-local"`
    ///   of the function and the `out := %nm%` of the same function give
    ///   "the-local";
    /// - the parameter that the function takes wins: the `out := %nm%` of
    ///   a function that takes "plain" gives the value of the parameter;
    /// - the global that another function made is the answer: the
    ///   `global made` of a function and the `out := %nm%` of another one
    ///   give "made-by-f6";
    /// - a name that is not there at all is the empty text.
    ///
    /// The rule is the one of the source of the v1 (`script.cpp:9254-9267`):
    /// "v1: Each *dynamic* variable reference may resolve to a global if
    /// one exists."
    pub(super) fn the_global_of_the_dynamic_name(&self, name: &str) -> Option<Value> {
        let key = the_borrowed_key(name);
        // A local that the function declares and that has no value yet wins
        // over the global of the script: the answer is the empty text and
        // not the value of the global.
        if self.is_declared_local(&key) {
            return Some(Value::Text("".into()));
        }
        // The same is true of a parameter of the function that the scope of
        // the call does not carry.
        if self.the_frame_takes_the_name(&key) {
            return Some(Value::Text("".into()));
        }
        if let Some(value) = self.read_shared_global(&key) {
            return Some(value);
        }
        self.variables.get(&*key).cloned()
    }

    /// The value of the variable of that name that the function that runs
    /// holds: the parameter or the local of the scope of the call, or the
    /// static of the function.
    ///
    /// The scope of the script is not asked: the name that the script builds
    /// is written in the variable of the function that runs when the function
    /// holds one of that name.
    pub(super) fn the_value_of_the_scope_of_the_function(&self, key: &str) -> Option<Value> {
        if let Some(scope) = self.scopes.last() {
            match scope.borrow().get(key) {
                Some(Value::Reference(reference)) if reference.alias => {
                    return self.read_reference(reference);
                }
                Some(value) => return Some(value.clone()),
                None => {}
            }
        }
        if self.is_declared_static(key) {
            return self.the_static_of_the_frame(key);
        }
        None
    }

    /// The write of the variable of that name in the scope of the function
    /// that runs: the static of the function, or the parameter or the local of
    /// the scope of the call.
    ///
    /// A parameter that is an alias of a variable of the caller writes there:
    /// the alias and the variable are the same thing.
    pub(super) fn write_the_scope_of_the_function(&mut self, key: &str, value: Value) {
        // A variable that gets a value again is not one to show as unset.
        self.unset_variable_names.remove(key);
        if self.is_declared_static(key) {
            let statics = self.the_statics_of_the_frame();
            if let Some(slot) = statics.get_mut(key) {
                *slot = value;
            } else {
                statics.insert(key.to_string(), value);
            }
            return;
        }
        let Some(scope) = self.scopes.last() else {
            return;
        };
        let mut map = scope.borrow_mut();
        if let Some(slot) = map.get_mut(key) {
            if let Value::Reference(reference) = slot
                && reference.alias
            {
                let target = reference.clone();
                drop(map);
                self.write_reference(&Value::Reference(target), value);
                return;
            }
            *slot = value;
            return;
        }
        map.insert(key.to_string(), value);
    }

    /// Whether the name is a variable of the function that runs, for the
    /// write of a name that the script builds.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the table of the
    /// variables of a function is made when the script loads, so a name that
    /// a line of the body reads is a variable of the function even when that
    /// line never runs, and a name that the body only calls as a function
    /// (`x5()`) or only writes inside the text of an expression (`"%x5%"`)
    /// is not one.
    pub(super) fn the_name_is_a_variable_of_the_function_that_runs(&self, key: &str) -> bool {
        let Some(declarations) = self.declarations.last() else {
            return false;
        };
        if declarations.globals.contains(key) {
            return false;
        }
        let Some(frame) = self.frames.last() else {
            return false;
        };
        if frame.parameters.contains(key) {
            return true;
        }
        if declarations.statics.contains(key) || declarations.locals.contains(key) {
            return true;
        }
        if declarations.assume_global {
            return false;
        }
        frame.force_local || frame.names_of_the_body.contains(key)
    }

    pub(super) fn assign_dynamic_pieces(
        &mut self,
        pieces: &[DynamicPiece],
        op: AssignOp,
        value_node: &Node,
        line: u32,
    ) -> Result<(String, Value), RuntimeFailure> {
        if !self.dialect.is_the_v1()
            && pieces.len() == 1
            && let DynamicPiece::Value(piece) = &pieces[0]
        {
            let target = self.evaluate(piece)?;
            let rhs = self.evaluate(value_node)?;
            if let Value::Reference(ref reference) = target {
                let stored = if op == AssignOp::Set {
                    rhs
                } else {
                    let current = self.read_reference(reference);
                    self.apply_assign(op, &reference.name, current, rhs, line)?
                };
                self.write_reference(&target, stored.clone());
                return Ok((reference.name.clone(), stored));
            }
            if self.dialect.policy().runtime.the_v2_1_mode_is_carried
                && op == AssignOp::Set
                && let Some(result) =
                    crate::classes::propref::write_value(&target, rhs.clone(), self, line)
            {
                result?;
                return Ok((String::new(), rhs));
            }
            let resolved = self.the_name_of_a_single_value(&target, line)?;
            let stored = self.write_a_dynamic_name(&resolved, op, rhs, line)?;
            return Ok((resolved, stored));
        }
        let resolved = self.the_name_of_the_pieces(pieces, line)?;
        let rhs = self.evaluate(value_node)?;
        let stored = self.write_a_dynamic_name(&resolved, op, rhs, line)?;
        Ok((resolved, stored))
    }

    /// The write of a name that the script builds.
    ///
    /// Measured on the binary of v2.0.19: the variable has to
    /// be there, and a function that writes a name of the script says that
    /// it wants a global declaration.
    ///
    /// The name that the script builds has rules of its own, and the
    /// super-global of the script is not among them: the flag keeps it out
    /// of the way of the write.
    pub(super) fn write_a_dynamic_name(
        &mut self,
        name: &str,
        op: AssignOp,
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let built = self.the_name_is_built;
        self.the_name_is_built = true;
        let answer = self.write_the_name_that_the_script_builds(name, op, value, line);
        self.the_name_is_built = built;
        answer
    }

    /// The write of a name that the script builds, with the flag of the
    /// name that the script builds set.
    pub(super) fn write_the_name_that_the_script_builds(
        &mut self,
        name: &str,
        op: AssignOp,
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let key = the_key_of(name);
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // name that the script builds is a name that is there. Inside a
        // function the name that names it is a local, and a local that was
        // never assigned is blank -- the `a := 1` of the script and the
        // `f() { %a% := 7 }` is "This dynamic variable is blank", and the
        // `f() { n := "y", %n% := 3 }` writes the global `y`.
        if self.dialect.is_the_v1() && name.is_empty() {
            return Err(RuntimeFailure::Detailed(
                RuntimeError {
                    message: self
                        .dialect
                        .the_message_of_the_dynamic_write_inside_a_function()
                        .to_string(),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: name.to_string(),
                },
            ));
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 refuses the write of a name that the script builds inside a
        // function, and it refuses it whatever the variable of that name is.
        if self.declarations.last().is_some()
            && self
                .dialect
                .the_dynamic_write_inside_a_function_is_refused()
        {
            return Err(RuntimeFailure::Detailed(
                RuntimeError {
                    message: self
                        .dialect
                        .the_message_of_the_dynamic_write_inside_a_function()
                        .to_string(),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: name.to_string(),
                },
            ));
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1 decides
        // where a name that the script builds is written with the table of the
        // variables of the function that runs. A name that the function holds
        // -- a parameter, a name it declares local or static, a name it names
        // anywhere in its body, even in a line that never runs, or any name
        // when the body is in the force-local mode -- is written in the scope
        // of the function; a name that the function does not hold is written
        // in the scope of the script. The `f() { a := 5  x%a% = 7 }` writes
        // the global `x5`, and the `f() { local x5  a := 5  x%a% = 7 }`, the
        // `f(x5) { a := 5  x%a% = 7 }`, the
        // `f() { static x5  a := 5  x%a% = 7 }` and the
        // `f() { a := 5  x%a% = 7  r := x5 }` write the variable of the
        // function and leave the global `x5` alone. A name that the function
        // declares global, and any name when the body assumes the scope of the
        // script, is written in the scope of the script; a parameter and a
        // static still win over the bare `global`.
        if self.declarations.last().is_some() && self.dialect.is_the_v1() {
            if self.the_name_is_a_variable_of_the_function_that_runs(&key) {
                let current = self.the_value_of_the_scope_of_the_function(&key);
                let stored = self.apply_assign(op, name, current, value, line)?;
                self.write_the_scope_of_the_function(&key, stored.clone());
                return Ok(stored);
            }
            let current = self.variables.get(&key).cloned();
            let stored = self.apply_assign(op, name, current, value, line)?;
            self.write_the_global(&key, stored.clone());
            self.write_shared_global(&key, &stored);
            return Ok(stored);
        }
        // A dynamic reference does not create a variable: the one that is
        // written has to be there.
        let exists = self.lookup_variable(name).is_some() || self.variables.contains_key(&key);
        if !exists {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 creates the variable of the name that the script builds
            // and writes it: the `a := 1` and the `%a% := 7` write the
            // variable "1".
            if self
                .dialect
                .the_name_that_the_script_builds_and_that_is_not_there_is_answered()
            {
                self.assign(name, Value::Text("".into()));
            } else {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: "Variable not found.".to_string(),
                        line,
                    },
                    Detail {
                        what: String::new(),
                        extra: name.to_string(),
                    },
                ));
            }
        }
        // A function that writes a name of the script says that it wants a
        // global declaration: the name is not a local of the function.
        let is_local = self
            .scopes
            .last()
            .map(|scope| scope.borrow().contains_key(&key))
            .unwrap_or(false)
            || self.is_declared_local(&key);
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // write of a name that the script builds is a write of the scope of
        // the script when the name is not a local of the function. The v2
        // asks for the `global` declaration, and the v1 writes the global.
        if self.declarations.last().is_some() && !is_local && !self.lives_in_the_script(&key) {
            if self.dialect.is_the_v1() {
                let current = self.lookup_variable(&key);
                let stored = self.apply_assign(op, name, current, value, line)?;
                let stored = self.the_value_kept_by_a_variable(stored);
                self.write_the_global(&key, stored.clone());
                self.write_shared_global(&key, &stored);
                return Ok(stored);
            }
            return Err(RuntimeFailure::Detailed(
                RuntimeError {
                    message: "This dynamic assignment requires a \"global\" declaration."
                        .to_string(),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: name.to_string(),
                },
            ));
        }
        // The compound operators read the variable before they write it.
        let current = self.lookup_variable(name);
        let stored = self.apply_assign(op, name, current, value, line)?;
        let stored = self.the_value_kept_by_a_variable(stored);
        self.assign(name, stored.clone());
        Ok(stored)
    }

    /// The name of a `Func` that takes at least ONE parameter, for a callback
    /// that is called with one value. `OnClipboardChange` is that shape:
    /// measured on the binary of v2.0.19, the function is called
    /// with 1. `the_callback` asks for two, which is the shape of OnExit and
    /// OnError, so this one is asked here instead.
    pub(crate) fn the_callback_with_one_argument(
        &self,
        value: Option<&Value>,
        name: &str,
        line: u32,
    ) -> Result<Callback, RuntimeError> {
        let Some(value) = value else {
            return Err(RuntimeError {
                message: format!(
                    "Parameter #1 of {name} requires an Object, but received nothing."
                ),
                line,
            });
        };
        let Value::Object(object) = value else {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(1, name, "an Object", value),
                line,
            });
        };
        let object = object.borrow();
        if !matches!(object.class.as_str(), "func" | "closure") {
            return Err(RuntimeError {
                message: format!(
                    "This value of type \"{}\" has no method named \"Call\".",
                    value.type_name().name()
                ),
                line,
            });
        }
        let function_name = match object.value_of(CLOSURE) {
            Some(Value::Text(text)) => text.into_string(),
            _ => match object.value_of("name") {
                Some(Value::Text(text)) => text.into_string(),
                _ => String::new(),
            },
        };
        let takes_one = match self.functions.get(&function_name.to_lowercase()) {
            Some(function) => {
                !function.parameters.is_empty()
                    || function
                        .parameters
                        .iter()
                        .any(|parameter| parameter.variadic)
            }
            None => {
                number_of(&object.properties, "maxparams") >= 1
                    || number_of(&object.properties, "isvariadic") != 0
            }
        };
        if !takes_one {
            return Err(RuntimeError {
                message: "Invalid callback function.".into(),
                line,
            });
        }
        Ok(Callback {
            name: function_name,
            target: Some(value.clone()),
            line,
        })
    }

    /// The name of the variables of the script, with their values as text.
    ///
    /// For `ListVars`: a window of v2 shows them, and this runtime shows what a
    /// window would show in the `output` of the report, which is where a
    /// `MsgBox` goes. The names are the keys the runtime keeps them under, which
    /// are the names of the script without their case -- the script may write
    /// `MyVar` and the key is `myvar`, and a listing that showed the key would
    /// be wrong about the spelling.
    pub fn variable_names(&self) -> Vec<(String, String)> {
        self.variables
            .iter()
            .map(|(name, value)| (name.clone(), value.to_text()))
            .collect()
    }

    /// The names of the variables the script left without a value.
    ///
    /// `ListVars` of the v2.1 shows them as `name: unset` (alpha.3), where
    /// the v2 has no line at all for a name without a value.
    pub fn the_names_of_the_unset_variables(&self) -> &BTreeSet<String> {
        &self.unset_variable_names
    }

    /// The function to call when the script writes the clipboard, if any.
    pub fn the_clipboard_watcher(&self) -> Option<&str> {
        self.clipboard_watcher.as_deref()
    }

    /// Register the function `OnClipboardChange` named, or take it away.
    ///
    /// Measured on the binary of v2.0.19: a second argument of
    /// zero removes the callback, and one adds it; the name answers the empty
    /// text either way.
    pub fn set_the_clipboard_watcher(&mut self, name: Option<String>) {
        self.clipboard_watcher = name;
    }

    /// The file of the icon of the script, and the number of the icon in it.
    pub fn the_icon_of_the_script(&self) -> Option<&(String, i64)> {
        self.icon_of_the_script.as_ref()
    }

    /// Put the icon of the script, the way `TraySetIcon` does.
    ///
    /// Measured on the binary of v2.0.19: the built-in
    /// variables carry the icon afterwards.
    pub fn set_the_icon_of_the_script(&mut self, file: String, number: i64) {
        self.icon_of_the_script = Some((file, number));
    }

    /// Remember the window of the splash of the script, the way
    /// `SplashTextOn` does.
    pub fn set_the_splash_of_the_script(&mut self, handle: u64) {
        self.splash_of_the_script = Some(handle);
    }

    /// The window of the splash of the script, and whether there is one.
    ///
    /// Measured on the binary of v1.1.37.02: the `SplashTextOff` takes
    /// away the window that the `SplashTextOn` made, and with no splash
    /// it does nothing at all.
    pub fn take_the_splash_of_the_script(&mut self) -> Option<u64> {
        self.splash_of_the_script.take()
    }

    /// Take a list of images away, and say whether it was there.
    pub fn take_an_image_list(&mut self, address: i64) -> bool {
        let before = self.image_lists.len();
        self.image_lists.retain(|(held, _)| *held != address);
        before != self.image_lists.len()
    }

    /// Put an image in a list of images, and answer its place in it.
    ///
    /// `None` is a number that names no list of images.
    pub fn put_an_image_in_a_list(&mut self, address: i64, image: i64) -> Option<i64> {
        let list = self
            .image_lists
            .iter_mut()
            .find(|(held, _)| *held == address)?;
        list.1.push(image);
        Some(list.1.len() as i64)
    }

    /// Make a list of images, and answer the number that names it.
    ///
    /// Measured on the binary of v2.0.19: `IL_Create` answers
    /// the number that names the list it made.
    pub fn make_an_image_list(&mut self) -> i64 {
        self.image_list_addresses += 1;
        let address = IMAGE_LIST_ADDRESS_BASE + self.image_list_addresses;
        self.image_lists.push((address, Vec::new()));
        address
    }

    /// The identifier of the window a `Win*` call last found, if one was found.
    pub fn the_last_window(&self) -> Option<&str> {
        self.last_window.as_deref()
    }

    /// The menus of the v1, by their names.
    ///
    /// The v1 has the `Menu` as a command, and each menu of it has a name
    /// and a number that names it. The list is the state of them all.
    pub(crate) fn the_menus_of_the_v1(&mut self) -> &mut Vec<crate::v1::menus::TheMenu> {
        &mut self.menus_of_the_v1
    }

    /// Put the name of the function of the script that an item of a menu
    /// of the v1 runs in the queue of the callbacks.
    ///
    /// The v1 runs the label of the item as a new thread. The tree runs
    /// it between the statements of the script, the way the timers and
    /// the hotkeys run.
    pub(crate) fn the_callback_of_a_menu_is_waiting(&mut self, callback: String) {
        self.the_callback_of_a_menu_that_is_waiting = Some(callback);
    }

    /// The name of the function of the script that an item of a menu of
    /// the v1 runs, when there is one waiting.
    pub(crate) fn the_waiting_callback_of_a_menu(&mut self) -> Option<String> {
        self.the_callback_of_a_menu_that_is_waiting.take()
    }

    /// Remember the window a `Win*` call just found.
    pub fn remember_the_last_window(&mut self, id: &str) {
        self.last_window = Some(id.to_string());
    }

    /// The identifier of the window the v1 last found, if one was found.
    ///
    /// The v1 keeps the window that a command found, and the `WinGet`
    /// without a title asks about it. Measured on the binary of
    /// v1.1.37.02: it is empty at the start of a script.
    pub(crate) fn the_last_window_of_the_v1(&self) -> Option<&str> {
        self.last_window_of_the_v1.as_deref()
    }

    /// The code of the last error of the machine, as the script keeps it.
    ///
    /// It is the error that the last native call of the script left, and
    /// it is the one that the `OSError` of the v2 carries when the script
    /// does not name the code of it.
    pub(crate) fn the_last_error(&self) -> i64 {
        self.last_error
    }

    /// The error of the machine that the last native call left is kept.
    pub(crate) fn remember_the_last_error(&mut self, code: i64) {
        self.last_error = code;
        self.variables.remove("a_lasterror");
    }

    /// Write a variable of a pseudo-array of the v1.
    ///
    /// The v1 makes a pseudo-array out of a family of variables: the
    /// `WinGet, out, List` leaves the number of the windows in `out` and
    /// the identifier of each one of them in `out1`, `out2` and so on.
    /// Each one of them is a variable of its own, and it lives where a
    /// variable of that name lives: measured on the binary of v1.1.37.02
    ///, a pseudo-array inside a function is local, unless
    /// the name is declared global.
    pub(crate) fn assign_the_variable_of_the_pseudo_array(&mut self, name: &str, value: Value) {
        self.assign(name, value);
    }

    /// Remember the window the v1 just found.
    ///
    /// The `WinWait` that finds a window and the `WinExist` that finds
    /// one put it here: measured on the binary of v1.1.37.02 the `WinGet` without a title answers the window that
    /// the wait found.
    pub(crate) fn remember_the_last_window_of_the_v1(&mut self, id: &str) {
        self.last_window_of_the_v1 = Some(id.to_string());
    }

    /// The window of the v1 that is the one of the thread.
    ///
    /// The `Gui, Name: Default` makes the window that the name names the
    /// one of the thread, and the commands of the v1 that carry no name
    /// are about it.
    pub(crate) fn remember_the_default_window_of_the_v1(&mut self, name: &str) {
        self.default_window_of_the_v1 = name.to_string();
    }

    /// The window of the v1 that is the one of the thread.
    pub(crate) fn the_default_window_of_the_v1(&self) -> &str {
        &self.default_window_of_the_v1
    }

    /// The control the `LV_*` of the v1 write to, and the window it is in.
    pub(crate) fn the_default_listview_of_the_v1(&self) -> Option<(String, u64)> {
        self.default_listview_of_the_v1.clone()
    }

    /// The control the `TV_*` of the v1 write to, and the window it is in.
    pub(crate) fn the_default_treeview_of_the_v1(&self) -> Option<(String, u64)> {
        self.default_treeview_of_the_v1.clone()
    }

    /// The list view that was added last is the default one.
    pub(crate) fn remember_the_listview_of_the_v1(&mut self, window: &str, number: u64) {
        self.default_listview_of_the_v1 = Some((window.to_string(), number));
    }

    /// The tree view that was added last is the default one.
    pub(crate) fn remember_the_treeview_of_the_v1(&mut self, window: &str, number: u64) {
        self.default_treeview_of_the_v1 = Some((window.to_string(), number));
    }

    /// The control the `SB_*` of the v1 write to, and the window it is in.
    pub(crate) fn the_default_statusbar_of_the_v1(&self) -> Option<(String, u64)> {
        self.default_statusbar_of_the_v1.clone()
    }

    /// The status bar that was added last is the default one.
    pub(crate) fn remember_the_statusbar_of_the_v1(&mut self, window: &str, number: u64) {
        self.default_statusbar_of_the_v1 = Some((window.to_string(), number));
    }

    /// Clear tracked default controls belonging to a v1 GUI window that was destroyed.
    pub(crate) fn forget_the_v1_window_controls(&mut self, window: &str) {
        if self
            .default_listview_of_the_v1
            .as_ref()
            .is_some_and(|(w, _)| w.eq_ignore_ascii_case(window))
        {
            self.default_listview_of_the_v1 = None;
        }
        if self
            .default_treeview_of_the_v1
            .as_ref()
            .is_some_and(|(w, _)| w.eq_ignore_ascii_case(window))
        {
            self.default_treeview_of_the_v1 = None;
        }
        if self
            .default_statusbar_of_the_v1
            .as_ref()
            .is_some_and(|(w, _)| w.eq_ignore_ascii_case(window))
        {
            self.default_statusbar_of_the_v1 = None;
        }
    }

    /// The window group of this name, when the script has added one.
    ///
    /// The names are read without a case.
    pub fn the_window_group(&self, name: &str) -> Option<&crate::desktop::WindowGroup> {
        self.groups
            .iter()
            .find(|group| group.name.eq_ignore_ascii_case(name))
    }

    /// The window groups of the script, for the filter that asks a membership.
    pub fn the_window_groups(&self) -> &[crate::desktop::WindowGroup] {
        &self.groups
    }

    /// Add a window specification to a group, creating the group if it is
    /// not there.
    ///
    /// Measured on the binary of v1.1.37.02 (`scripts/v1-probes/probe-wingroup.ahk`):
    /// the same four parts twice is one entry -- the `WinGet, Count` of a
    /// group that received the same specification twice is 2 and not 4 --
    /// and the comparison of the parts keeps the case of each letter
    /// (source `WinGroup::AddWindow` of it: "All are case sensitive"). The
    /// label is the fourth parameter of the v1, and it is kept with the
    /// group; the v2 has no label, and the `None` leaves the one that is
    /// there.
    pub fn add_a_window_spec(
        &mut self,
        name: &str,
        spec: crate::desktop::WindowSpec,
        label: Option<&str>,
    ) {
        let spec = spec.with_the_rule_of_the_empty_one();
        match self
            .groups
            .iter_mut()
            .find(|group| group.name.eq_ignore_ascii_case(name))
        {
            Some(group) => {
                if let Some(label) = label {
                    group.label = Some(label.to_string());
                }
                if !group.specs.contains(&spec) {
                    group.specs.push(spec);
                }
            }
            None => self.groups.push(crate::desktop::WindowGroup {
                name: name.to_string(),
                specs: alloc::vec![spec],
                label: label.map(|label| label.to_string()),
                ..Default::default()
            }),
        }
    }

    /// The window group of this name, to write the state of the traversal of it.
    pub fn the_window_group_mut(&mut self, name: &str) -> Option<&mut crate::desktop::WindowGroup> {
        self.groups
            .iter_mut()
            .find(|group| group.name.eq_ignore_ascii_case(name))
    }

    /// The window group the script walked last, when it walked one.
    pub fn the_last_group_used(&self) -> Option<&str> {
        self.the_last_group_used.as_deref()
    }

    /// Write the state of the traversal of a group, and name it the group
    /// the script walked last.
    pub fn the_group_is_walked_through(&mut self, group: &crate::desktop::WindowGroup) {
        self.the_last_group_used = Some(group.name.clone());
        if let Some(held) = self
            .groups
            .iter_mut()
            .find(|held| held.name.eq_ignore_ascii_case(&group.name))
        {
            *held = group.clone();
        }
    }

    /// Run the subroutine of a label from a command, the way `Gosub` does:
    /// the statements after the label run until the `Return`, and the
    /// command goes on.
    ///
    /// WHY the flows are written into the state of the runtime: a command
    /// answers with a value or with an error, and the body of the label may
    /// end another way -- `ExitApp`, `Reload`, or a `Goto` that jumps to
    /// another label and returns from there to the command. The exit and
    /// the reload are the state the executor reads after the statement (the
    /// same state the standard item of the menu of the tray writes), and a
    /// `Goto` runs the label it names. A `Break` or a `Continue` that
    /// escapes a subroutine has no loop to go to, and it is an error.
    pub(crate) fn the_label_is_run(&mut self, name: &str, line: u32) -> Result<(), RuntimeError> {
        let statements = self.the_statements_of_the_script.clone();
        let Some(place) = the_place_of_the_label(statements.as_slice(), name) else {
            return Err(RuntimeError {
                message: self.the_message_of_a_label_that_is_not_there(name),
                line,
            });
        };
        let body = the_body_of_a_label(statements.as_slice(), place);
        match self.run_block(&body) {
            Ok(()) | Err(RuntimeFailure::Flow(Flow::Return(_))) => Ok(()),
            Err(RuntimeFailure::Flow(Flow::Exit(code))) => {
                self.exit_requested = Some(code);
                Ok(())
            }
            Err(RuntimeFailure::Flow(Flow::Reload)) => {
                self.reload_requested = true;
                Ok(())
            }
            Err(RuntimeFailure::Flow(Flow::Goto {
                name: target,
                line: at,
                ..
            })) => self.the_label_is_run(&target, at),
            Err(RuntimeFailure::Flow(Flow::Break(_)) | RuntimeFailure::Flow(Flow::Continue(_))) => {
                Err(RuntimeError {
                    message: format!(
                        "The subroutine of the label {name} did not end with a return."
                    ),
                    line,
                })
            }
            Err(other) => Err(RuntimeError {
                message: crate::builtins::the_message_of(other),
                line,
            }),
        }
    }

    /// Whether two callback objects refer to the same `OnMessage` listener.
    ///
    /// Matches by object identity (`SharedCell::ptr_eq`) AND by named non-closure
    /// `Func` name (since referencing a function by name or `Func("Name")` yields
    /// distinct wrapper objects representing the same function).
    pub(crate) fn same_message_callback(a: &Value, b: &Value) -> bool {
        let (Value::Object(oa), Value::Object(ob)) = (a, b) else {
            return false;
        };
        if SharedCell::ptr_eq(oa, ob) {
            return true;
        }
        let ba = oa.borrow();
        let bb = ob.borrow();
        if ba.class.eq_ignore_ascii_case("func")
            && bb.class.eq_ignore_ascii_case("func")
            && !ba.properties.contains_key("function closure")
            && !bb.properties.contains_key("function closure")
            && let (Some(na), Some(nb)) = (ba.value_of("name"), bb.value_of("name"))
        {
            let sa = na.to_text();
            let sb = nb.to_text();
            if !sa.is_empty() && sa.eq_ignore_ascii_case(&sb) {
                return true;
            }
        }
        false
    }

    /// The first handler of a message, if one is registered for it.
    pub fn the_message_handler(&self, number: i64) -> Option<&Value> {
        self.message_handlers.get(&number).and_then(|v| v.first())
    }

    /// All handlers registered for a message, in dispatch order.
    pub fn the_message_handlers(&self, number: i64) -> &[Value] {
        self.message_handlers
            .get(&number)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Register the handler of a message, the way `OnMessage` does (append).
    pub fn remember_a_message_handler(&mut self, number: i64, function: Value) {
        self.remember_a_message_handler_with_order(number, function, 1);
    }

    /// Register, reorder, or remove a message handler according to `add_remove`:
    /// - `0`: remove only this callback from `number`
    /// - `< 0`: prepend this callback before existing handlers for `number`
    /// - `> 0`: append this callback after existing handlers for `number` (if not already present)
    pub fn remember_a_message_handler_with_order(
        &mut self,
        number: i64,
        function: Value,
        add_remove: i64,
    ) {
        if !matches!(function, Value::Object(_)) {
            return;
        }
        if add_remove == 0 {
            self.forget_a_specific_message_handler(number, &function);
            return;
        }
        let list = self.message_handlers.entry(number).or_default();
        if add_remove < 0 {
            list.retain(|existing| !Self::same_message_callback(existing, &function));
            list.insert(0, function);
        } else if !list
            .iter()
            .any(|existing| Self::same_message_callback(existing, &function))
        {
            list.push(function);
        }
    }

    /// Remove a specific callback registered for `number`, leaving other handlers intact.
    pub fn forget_a_specific_message_handler(&mut self, number: i64, function: &Value) {
        if let Some(list) = self.message_handlers.get_mut(&number) {
            list.retain(|existing| !Self::same_message_callback(existing, function));
            if list.is_empty() {
                self.message_handlers.remove(&number);
            }
        }
    }

    /// Remove all handlers registered for `number`.
    pub fn forget_a_message_handler(&mut self, number: i64) {
        self.message_handlers.remove(&number);
    }

    /// The first handler of a message for one window, if one is registered for
    /// the pair: the form of the v2-H of the fork.
    pub fn the_message_handler_of_a_window(&self, number: i64, hwnd: i64) -> Option<&Value> {
        self.message_handlers_of_a_window
            .get(&(number, hwnd))
            .and_then(|v| v.first())
    }

    /// All handlers of a message for one window, in dispatch order.
    pub fn the_message_handlers_of_a_window(&self, number: i64, hwnd: i64) -> &[Value] {
        self.message_handlers_of_a_window
            .get(&(number, hwnd))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Register the handler of a message for one window.
    pub fn remember_a_message_handler_of_a_window(
        &mut self,
        number: i64,
        hwnd: i64,
        function: Value,
    ) {
        self.remember_a_message_handler_of_a_window_with_order(number, hwnd, function, 1);
    }

    /// Register, reorder, or remove a per-window message handler.
    pub fn remember_a_message_handler_of_a_window_with_order(
        &mut self,
        number: i64,
        hwnd: i64,
        function: Value,
        add_remove: i64,
    ) {
        if !matches!(function, Value::Object(_)) {
            return;
        }
        if add_remove == 0 {
            if let Some(list) = self.message_handlers_of_a_window.get_mut(&(number, hwnd)) {
                list.retain(|existing| !Self::same_message_callback(existing, &function));
                if list.is_empty() {
                    self.message_handlers_of_a_window.remove(&(number, hwnd));
                }
            }
            return;
        }
        let list = self
            .message_handlers_of_a_window
            .entry((number, hwnd))
            .or_default();
        if add_remove < 0 {
            list.retain(|existing| !Self::same_message_callback(existing, &function));
            list.insert(0, function);
        } else if !list
            .iter()
            .any(|existing| Self::same_message_callback(existing, &function))
        {
            list.push(function);
        }
    }

    /// Take every handler of a message for one window away: the page says
    /// that omitting `Fn` with `MaxThreads` of zero deletes all for the
    /// pair.
    pub fn forget_the_message_handlers_of_a_window(&mut self, number: i64, hwnd: i64) {
        self.message_handlers_of_a_window.remove(&(number, hwnd));
    }

    /// The name of the handler that the script registered by name for a
    /// message: the legacy monitor of the v1.
    pub fn the_legacy_message_handler(&self, number: i64) -> Option<&str> {
        self.legacy_message_handlers
            .get(&number)
            .map(String::as_str)
    }

    /// Register the handler of a message by name: the legacy monitor of the
    /// v1.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 keeps at
    /// most one monitor by name for each number of message, and the name it
    /// keeps is the name of the function of the script -- not the spelling
    /// that the script wrote.
    pub fn remember_a_legacy_message_handler(&mut self, number: i64, name: String) {
        self.legacy_message_handlers.insert(number, name);
    }

    /// Take the legacy monitor of a message away, and give back the name it
    /// had: the v1 answers that name when the monitor is removed.
    pub fn forget_a_legacy_message_handler(&mut self, number: i64) -> Option<String> {
        self.legacy_message_handlers.remove(&number)
    }

    /// The function of the script that a name names, with the name it has
    /// and the number of the parameters that the call must give it.
    ///
    /// The v1 refuses a monitor whose callback is not a function of the
    /// script, and the name it keeps is the name of the function -- so the
    /// two come together here.
    ///
    /// The number of the parameters is the number of the ones that are
    /// **required**: the v1 refuses a function that needs more than four of
    /// them, and a parameter with a default may be left out.
    /// The method of a class that a name names, when the name is the name
    /// of the class and the name of the method, with a dot between them.
    ///
    /// The v1: the `RegisterCallback("MyClass.MyMethod")` of the v1
    /// answers the address of the callback of the method.
    ///
    /// Measured on the binary of the v1.1.37.02: the
    /// `RegisterCallback("MyClass.OtherMethod")` of the v1 answers the
    /// address of the callback of the method, and the tree answered the
    /// empty text.
    #[cfg(feature = "std")]
    pub(crate) fn the_method_of_the_qualified_name(&self, name: &str) -> Option<Value> {
        let (class, method) = name.rsplit_once('.')?;
        let class = class.trim();
        let method = method.trim().to_lowercase();
        if class.is_empty() || method.is_empty() {
            return None;
        }
        for one in self.class_chain(&class.to_lowercase()) {
            let Some(definition) = self.classes.get(&one) else {
                continue;
            };
            let Some(found) = definition
                .methods
                .get(&method)
                .or_else(|| definition.static_methods.get(&method))
            else {
                continue;
            };
            return Some(self.method_reference(&one, found));
        }
        None
    }

    pub fn the_function_named(&self, name: &str) -> Option<(&str, usize)> {
        let function = self.functions.get(&name.to_lowercase())?;
        let required = function
            .parameters
            .iter()
            .filter(|parameter| parameter.is_required())
            .count();
        Some((function.name.as_str(), required))
    }

    /// Collect registered `OnMessage` handlers (legacy, per-window, global) for
    /// `(number, hwnd)` along with arity-adjusted argument slices.
    pub(super) fn collect_message_handlers(
        &self,
        number: i64,
        wparam: i64,
        lparam: i64,
        hwnd: i64,
    ) -> Vec<(Value, Vec<Value>)> {
        let arguments = [
            Value::Int(wparam),
            Value::Int(lparam),
            Value::Int(number),
            Value::Int(hwnd),
        ];
        let mut handlers: Vec<(Value, Vec<Value>)> = Vec::new();
        if let Some(legacy) = self.the_legacy_message_handler(number) {
            let handler = Value::Text(legacy.to_string().into());
            let args = self.the_arguments_of_the_handler(&handler, &arguments);
            handlers.push((handler, args));
        }
        let window_fns: Vec<Value> = self.the_message_handlers_of_a_window(number, hwnd).to_vec();
        for function in window_fns {
            let args = self.the_arguments_of_the_handler(&function, &arguments);
            handlers.push((function, args));
        }
        let global_fns: Vec<Value> = self.the_message_handlers(number).to_vec();
        for function in global_fns {
            let args = self.the_arguments_of_the_handler(&function, &arguments);
            handlers.push((function, args));
        }
        handlers
    }

    /// Execute `OnMessage` handlers in order inside a dedicated event thread
    /// frame, returning the first non-empty result if any handler suppressed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_on_message_chain(
        &mut self,
        hwnd: i64,
        number: i64,
        wparam: i64,
        lparam: i64,
        handlers: Vec<(Value, Vec<Value>)>,
        gui_name: &str,
        ctrl_name: &str,
        line: u32,
    ) -> Result<Option<Value>, RuntimeError> {
        crate::trace::gui_message(hwnd, number, wparam, lparam);
        let saved = self.the_built_ins_of_the_event_are_saved();
        self.a_thread_starts(0);
        if !gui_name.is_empty() {
            self.set_global("A_Gui", Value::Text(gui_name.to_string().into()));
        }
        if !ctrl_name.is_empty() {
            self.set_global("A_GuiControl", Value::Text(ctrl_name.to_string().into()));
        }
        let mut suppressed: Option<Value> = None;
        let mut fatal: Option<RuntimeError> = None;
        for (handler, arguments) in handlers {
            let answer = match self.the_message_handler_runs(&handler, &arguments, line) {
                Ok(answer) => answer,
                Err(failure) => match the_failure_of_a_handler(failure, line) {
                    Some(error) => {
                        fatal = Some(error);
                        break;
                    }
                    None => continue,
                },
            };
            let Some(answer) = answer else { continue };
            if !answer.to_text().is_empty() {
                suppressed = Some(answer);
                break;
            }
        }
        self.a_thread_ends();
        self.the_built_ins_of_the_event_are_given_back(saved);
        if let Some(error) = fatal {
            return Err(error);
        }
        Ok(suppressed)
    }

    /// Synchronously invoke `OnMessage` handlers (legacy + per-window + global)
    /// unless deferred by an active callback or `Critical`.
    pub fn the_on_message_runs(
        &mut self,
        msg: i64,
        wparam: i64,
        lparam: i64,
        hwnd: i64,
        gui_name: &str,
        ctrl_name: &str,
    ) -> Option<Option<i64>> {
        if self.callbacks_running > 0 || self.the_thread_is_critical() {
            return None;
        }
        let handlers = self.collect_message_handlers(msg, wparam, lparam, hwnd);
        if handlers.is_empty() {
            return Some(None);
        }
        self.callbacks_running += 1;
        let outcome = self.run_on_message_chain(
            hwnd, msg, wparam, lparam, handlers, gui_name, ctrl_name, 0,
        );
        self.callbacks_running -= 1;
        match outcome {
            Ok(Some(value)) => Some(Some(value.to_number().unwrap_or(0.0) as i64)),
            Ok(None) | Err(_) => Some(None),
        }
    }

    /// A message of the machine arrived at a window of the script while a
    /// modal dialog pumps the messages of the thread: the handler that
    /// `OnMessage` registered runs now, with (wParam, lParam, msg, hwnd) --
    /// the shape of the reference -- and the number it answers is the
    /// answer of the window procedure. A handler that answers nothing (or
    /// fails) leaves the message to the procedure of the machine.
    pub fn the_message_runs(
        &mut self,
        msg: i64,
        wparam: i64,
        lparam: i64,
        hwnd: i64,
    ) -> Option<i64> {
        let mut chain: Vec<Value> = self.the_message_handlers_of_a_window(msg, hwnd).to_vec();
        chain.extend(self.the_message_handlers(msg).iter().cloned());
        if chain.is_empty() {
            return None;
        }
        let raw_arguments = [
            Value::Int(wparam),
            Value::Int(lparam),
            Value::Int(msg),
            Value::Int(hwnd),
        ];
        self.callbacks_running += 1;
        let mut result = None;
        for function in chain {
            let arguments = self.the_arguments_of_the_handler(&function, &raw_arguments);
            let answer = crate::classes::func::call_the_value(&function, &arguments, self, 0);
            if let Some(Ok(value)) = answer
                && !value.to_text().is_empty()
            {
                result = value.to_number().map(|number| number as i64);
                break;
            }
        }
        self.callbacks_running -= 1;
        result
    }

    /// The number of parameters that the handler of a message declares.
    ///
    /// The v1 calls the handler of a message with the four parameters it
    /// has, and a handler that declares fewer takes only the ones it
    /// declares: a handler that takes none is run by the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1 builds the
    /// four parameters (wParam, lParam, msg, hwnd) and calls the handler
    /// with them (`MsgMonitor` of `source/application.cpp`), and the
    /// handler that declares fewer takes only the first ones.
    pub(super) fn the_parameters_of_the_handler(&self, handler: &Value) -> Option<usize> {
        let name = match handler {
            Value::Object(object) => {
                let borrowed = object.borrow();
                let kept = borrowed.value_of(CLOSURE).map(|value| value.to_text());
                match kept {
                    Some(kept) if !kept.is_empty() => kept,
                    _ => borrowed.value_of("name").map(|value| value.to_text())?,
                }
            }
            _ => handler.to_text(),
        };
        if name.is_empty() {
            return None;
        }
        self.functions
            .get(&name.to_lowercase())
            .map(|function| function.parameters.len())
    }

    /// The arguments of the handler of a message: the ones that it
    /// declares.
    ///
    /// The v1 gives the handler the four parameters of the message, and a
    /// handler that declares fewer takes only the first ones. The tree
    /// gave the four of them to every handler, and a handler that takes
    /// none was refused with "Too many parameters passed to function." --
    /// the script died with it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the handler of a
    /// message that takes none runs, and the one that takes one takes the
    /// wParam of the message. The handler runs on the thread of the
    /// script, and the four parameters are (wParam, lParam, msg, hwnd).
    ///
    /// Measured on the binary of AutoHotkey v2.1-alpha.39: the v2 refuses
    /// the registration of a handler that does not take the four
    /// parameters -- "Invalid callback function." -- and the tree keeps
    /// the four of them for the v2, which is what the v2 expects.
    pub(super) fn the_arguments_of_the_handler(&self, handler: &Value, arguments: &[Value]) -> Vec<Value> {
        if !self.dialect.policy().parser.legacy_commands {
            return arguments.to_vec();
        }
        match self.the_parameters_of_the_handler(handler) {
            Some(count) => arguments.iter().take(count).cloned().collect(),
            None => arguments.to_vec(),
        }
    }

    /// The windows of the script that have been remembered.
    pub fn the_guis(&self) -> &[Value] {
        &self.guis
    }

    /// First address minted for script object pointers (`>= 65536` per v2 rules).
    pub const OBJECT_POINTER_BASE: i64 = 0x10000;

    /// The object that a number names, if the number is one of them.
    pub fn the_object_of(&self, number: i64) -> Option<Value> {
        let index = number - Self::OBJECT_POINTER_BASE;
        if index < 0 {
            return None;
        }
        self.pointers.get(index as usize).map(|held| held.0.clone())
    }

    /// The number that names an object, giving it one if it has none.
    ///
    /// The same object always gets the same number, which is what makes
    /// `ObjFromPtr` an inverse of `ObjPtr`.
    pub fn the_pointer_of(&mut self, value: &Value) -> i64 {
        let found = self
            .pointers
            .iter()
            .position(|held| match (&held.0, value) {
                (Value::Object(first), Value::Object(second)) => SharedCell::ptr_eq(first, second),
                _ => held.0 == *value,
            });
        let index = match found {
            Some(index) => index,
            None => {
                self.pointers.push((value.clone(), 1));
                self.pointers.len() - 1
            }
        };
        // An address-shaped number (`>= 65536`), so scripts see a pointer-like integer.
        Self::OBJECT_POINTER_BASE + index as i64
    }

    /// `ObjPtrAddRef`: mints (or reuses) the object pointer and increments its refcount.
    pub fn the_pointer_of_add_ref(&mut self, value: &Value) -> i64 {
        let ptr = self.the_pointer_of(value);
        let index = (ptr - Self::OBJECT_POINTER_BASE) as usize;
        if let Some(entry) = self.pointers.get_mut(index) {
            entry.1 = entry.1.saturating_add(1);
        }
        ptr
    }

    /// Increments the refcount of a registered script object pointer, if known.
    pub fn add_ref_object_pointer(&mut self, number: i64) -> Option<i64> {
        if number < Self::OBJECT_POINTER_BASE {
            return None;
        }
        let entry = self
            .pointers
            .get_mut((number - Self::OBJECT_POINTER_BASE) as usize)?;
        entry.1 = entry.1.saturating_add(1);
        Some(entry.1)
    }

    /// Decrements the refcount of a registered script object pointer, if known.
    pub fn release_object_pointer(&mut self, number: i64) -> Option<i64> {
        if number < Self::OBJECT_POINTER_BASE {
            return None;
        }
        let entry = self
            .pointers
            .get_mut((number - Self::OBJECT_POINTER_BASE) as usize)?;
        entry.1 = (entry.1 - 1).max(0);
        Some(entry.1)
    }

    /// The events of the windows of the script that the machine gives.
    ///
    /// The desktop pumps the messages of the thread of the script while it
    /// answers, and the machine may call the script back while it does: a
    /// hook of the messages of the script (`SetWindowsHookEx` with the
    /// procedure of the script) is called for every message of the thread.
    /// The runtime is kept for the thread while the desktop answers, so
    /// that the callback of the machine finds it and runs the function of
    /// the script.
    ///
    /// The desktop is called by its pointer, so that the runtime is not
    /// borrowed while a callback may run: the callback reads the runtime
    /// back for the time of the call, and the caller does not use it until
    /// the call comes back. The way of the native calls of the script is
    /// the one of `the_native_call_with_the_callbacks` of the built-ins.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02:
    /// the hook of the messages of a script of the v1
    /// (`SetWindowsHookEx` with the type 4 and the procedure of the
    /// script) runs for every message of the thread of the script. The
    /// tree did not run the callback of the hook at all before: the
    /// runtime was kept for the thread only for the time of a native call
    /// of the script, and the messages of the machine are pumped by the
    /// runtime, not by a native call. The probe is the one of the hook:
    /// the callback ran 44 times under `AutoHotkeyU64.exe`, and it ran 0
    /// times under the tree before this change.
    #[cfg(feature = "std")]
    pub(super) fn the_events_of_the_machine_are_taken(&mut self) -> Result<Vec<String>, String> {
        if let Some(runner) = self.desktop().prepare_gui_events() {
            let raw = {
                let _guard = crate::callback::guard_current(self);
                runner()
            };
            return Ok(self.desktop().resolve_gui_events(raw?));
        }
        let desktop: *mut (dyn crate::runtime::Desktop + 'a) = self.desktop();
        let _guard = crate::callback::guard_current(self);
        unsafe { (*desktop).gui_events() }
    }

    /// The events of the machine, and the runtime is not kept for the
    /// thread: the target of the tree has no callback of the machine.
    #[cfg(not(feature = "std"))]
    pub(super) fn the_events_of_the_machine_are_taken(&mut self) -> Result<Vec<String>, String> {
        self.desktop().gui_events()
    }

    /// Answer the events of the windows of the script that have happened.
    ///
    /// The helper speaks first, and what it said is read here -- one name each:
    /// `close`, `escape`, or a click on a control. The handler is the function
    /// the `Gui` kept for that name, and it is called by its **name**, which is
    /// the one the function value carries. An event with no handler is dropped
    /// and not queued, because an event that happened before the handler existed
    /// is not a thing a later handler expects to receive.
    pub fn the_events_are_answered(
        &mut self,
        statements: &[Node],
        line: u32,
    ) -> Result<(), RuntimeError> {
        // A callback of the machine is running: the runtime does not pump
        // the messages of the machine while it runs. The pump of the outer
        // run is the pump of the callback -- a hook of the messages of the
        // script must not fire again while the callback of the machine is
        // still running.
        if self.callbacks_running > 0 {
            #[cfg(feature = "std")]
            if std::env::var_os("AHK_DEBUG_CALLBACK").is_some() {
                eprintln!("the pump of the machine is skipped: a callback of the machine runs");
            }
            return Ok(());
        }
        // While `Critical` is active, still drain Win32/OS messages into
        // `the_events_that_wait` so windows stay responsive without re-entering
        // AHK callbacks until criticality ends.
        if self.the_thread_is_critical() {
            if let Ok(mut events) = self.the_events_of_the_machine_are_taken() {
                self.the_events_that_wait.append(&mut events);
            }
            return Ok(());
        }
        // The item of a menu of the v1 that the user chose: the label of
        // it runs as a new thread, and the thread of the `Menu, Show` is
        // at its end.
        if let Some(callback) = self.the_waiting_callback_of_a_menu()
            && let Err(failure) =
                self.run_the_callback_of_the_v1_menu(&callback, statements, line)
                && let Some(error) = the_failure_of_a_handler(failure, line) {
                    return Err(error);
                }
        let Ok(mut events) = self.the_events_of_the_machine_are_taken() else {
            return Ok(());
        };
        // The events that waited for the thread to stop being critical run
        // first: the thread that is critical does not run their handlers,
        // and the events are not lost.
        if !self.the_events_that_wait.is_empty() {
            let mut waiting = core::mem::take(&mut self.the_events_that_wait);
            waiting.append(&mut events);
            events = waiting;
        }
        let mut pending: Vec<(Value, Vec<Value>)> = Vec::new();
        // The handlers of the messages, one list for each message that
        // arrived: the v1 calls the handlers of a message one by one, and
        // stops at the first one that answers something. The facts of the
        // message travel with the list, and the trace of it needs them.
        let mut messages: Vec<TheMessage> = Vec::new();
        for event in events {
            let mut pieces = event.splitn(2, ':');
            let name = pieces.next().unwrap_or("").to_lowercase();
            let number = pieces.next().map(str::to_string);
            if name.is_empty() {
                continue;
            }
            // The Exit of the tray of the script was chosen: the run ends,
            // the way `ExitApp` ends it.
            if name == "tray-exit" {
                self.exit_requested = Some(0);
                continue;
            }
            // A command of the bar of the main window: the built-in of the
            // number runs, the way the reference runs it (Reload, Edit,
            // Pause, Suspend, the views of View, and Help opens the page).
            if name == "__maincmd" {
                let Some(id) = number.as_deref().and_then(|n| n.parse::<u32>().ok()) else {
                    continue;
                };
                let (builtin, args): (&str, Vec<Value>) = match id {
                    65400 => ("Reload", vec![]),
                    65401 => ("Edit", vec![]),
                    65403 => ("Pause", vec![]),
                    65404 => ("Suspend", vec![]),
                    65406 | 65410 => ("ListLines", vec![]),
                    65407 => ("ListVars", vec![]),
                    65408 => ("ListHotkeys", vec![]),
                    65409 => ("KeyHistory", vec![]),
                    65411 => ("Run", vec![Value::Text("https://www.autohotkey.com/docs/v2/".into())]),
                    65412 => ("Run", vec![Value::Text("https://www.autohotkey.com/".into())]),
                    _ => continue,
                };
                let _ = self.call_builtin(builtin, &args, line, Route::Written);
                continue;
            }
            // A menu event carries the name of the item that was chosen:
            // the bar is kept on the window under `on:menu`, and the item's
            // callback is called with (ItemName, ItemPos, MyMenu), the shape
            // documented on v2.0.19.
            if name == "menu" {
                let Some(item) = &number else { continue };
                let found = self.the_guis().iter().find_map(|gui| {
                    let Value::Object(window) = gui else {
                        return None;
                    };
                    let menu = window.borrow().properties.get("on:menu")?.value.clone();
                    let (function, position) =
                        crate::classes::menu::the_callback_of(&menu, item, line)?;
                    Some((
                        function,
                        vec![Value::Text(item.clone().into()), Value::Int(position), menu],
                    ))
                });
                if let Some(found) = found {
                    pending.push(found);
                }
                continue;
            }
            // A click on an item of the menu bar of the v1: the callback
            // is the name the item carries, and it is called by it, the
            // way the timers call the functions of the script.
            if name == "v1menu" {
                let Some(callback) = &number else { continue };
                if callback.is_empty() {
                    continue;
                }
                if let Err(failure) =
                    self.run_the_callback_of_the_v1_menu(callback, statements, line)
                    && let Some(error) = the_failure_of_a_handler(failure, line) {
                        #[cfg(feature = "std")]
                        if std::env::var_os("AHK_DEBUG_CALLBACK").is_some() {
                            eprintln!(
                                "v1menu {callback:?} failed: {} (line {})",
                                error.message, error.line
                            );
                        }
                        return Err(error);
                    }
                continue;
            }
            // A v1 GUI control event (`gLabel` on Button, Picture, Text, Edit, Tab, ListView, etc.).
            if name == "v1ctrl" {
                let Some(payload) = &number else { continue };
                let mut parts = payload.splitn(6, ':');
                let ctrl_hwnd: i64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
                let callback = parts.next().unwrap_or("").to_string();
                let gui_name = parts.next().unwrap_or("").to_string();
                let ctrl_name = parts.next().unwrap_or("").to_string();
                let event_name = parts.next().unwrap_or("Normal").to_string();
                let event_info: i64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
                if callback.is_empty() {
                    continue;
                }
                let saved = self.the_built_ins_of_the_event_are_saved();
                self.a_thread_starts(0);
                self.set_global("A_Gui", Value::Text(gui_name.into()));
                self.set_global("A_GuiControl", Value::Text(ctrl_name.into()));
                self.set_global("A_GuiEvent", Value::Text(event_name.clone().into()));
                self.set_global("A_GuiControlEvent", Value::Text(event_name.clone().into()));
                self.set_global("A_EventInfo", Value::Int(event_info));
                // In AutoHotkey v1, if `gLabel` resolves to a label, jump to
                // the label; if it resolves to a function, pass
                // `(CtrlHwnd, GuiEvent, EventInfo, ErrLevel)` truncated to the
                // function's declared parameter count.
                let result = if the_place_of_the_label(statements, &callback).is_some() {
                    self.run_the_callback_of_the_v1_menu(&callback, statements, line)
                } else if let Some(func) = self.functions.get(&callback.to_lowercase()).cloned() {
                    let event_args = [
                        Value::Int(ctrl_hwnd),
                        Value::Text(event_name.into()),
                        Value::Int(event_info),
                        Value::Text("".into()),
                    ];
                    let is_variadic = func.parameters.last().is_some_and(|p| p.variadic);
                    let take = if is_variadic {
                        event_args.len()
                    } else {
                        event_args.len().min(func.parameters.len())
                    };
                    self.call_named(&callback, &event_args[..take], line, Route::Written)
                        .map(|_| ())
                } else {
                    Ok(())
                };
                self.a_thread_ends();
                self.the_built_ins_of_the_event_are_given_back(saved);
                if let Err(failure) = result
                    && let Some(error) = the_failure_of_a_handler(failure, line) {
                        #[cfg(feature = "std")]
                        if std::env::var_os("AHK_DEBUG_CALLBACK").is_some() {
                            eprintln!(
                                "v1ctrl {callback:?} failed: {} (line {})",
                                error.message, error.line
                            );
                        }
                        return Err(error);
                    }
                continue;
            }
            // A v1 GUI context menu (`WM_CONTEXTMENU` -> `<Name>GuiContextMenu` / `GuiContextMenu`).
            if name == "v1ctxmenu" {
                let Some(payload) = &number else { continue };
                let mut parts = payload.splitn(7, ':');
                let gui_name = parts.next().unwrap_or("").to_string();
                let label_prefix = parts.next().unwrap_or("").to_string();
                let gui_hwnd: i64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
                let ctrl_hwnd: i64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
                let is_right_click: i64 = parts.next().unwrap_or("1").parse().unwrap_or(1);
                let x: i64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
                let y: i64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
                let target_label = if !label_prefix.is_empty() {
                    format!("{label_prefix}ContextMenu")
                } else if gui_name.is_empty() || gui_name == "1" {
                    "GuiContextMenu".to_string()
                } else {
                    format!("{gui_name}GuiContextMenu")
                };
                let is_label = the_place_of_the_label(statements, &target_label).is_some();
                let func = self.functions.get(&target_label.to_lowercase()).cloned();
                if is_label || func.is_some() {
                    let saved = self.the_built_ins_of_the_event_are_saved();
                    self.a_thread_starts(0);
                    self.set_global("A_Gui", Value::Text(gui_name.into()));
                    self.set_global(
                        "A_GuiEvent",
                        Value::Text(if is_right_click != 0 { "RightClick" } else { "Normal" }.into()),
                    );
                    self.set_global("A_GuiX", Value::Int(x));
                    self.set_global("A_GuiY", Value::Int(y));
                    let result = if is_label {
                        self.run_the_callback_of_the_v1_menu(&target_label, statements, line)
                    } else if let Some(func) = func {
                        let event_args = [
                            Value::Int(gui_hwnd),
                            Value::Int(ctrl_hwnd),
                            Value::Int(0),
                            Value::Int(is_right_click),
                            Value::Int(x),
                            Value::Int(y),
                        ];
                        let is_variadic = func.parameters.last().is_some_and(|p| p.variadic);
                        let take = if is_variadic {
                            event_args.len()
                        } else {
                            event_args.len().min(func.parameters.len())
                        };
                        self.call_named(&target_label, &event_args[..take], line, Route::Written)
                            .map(|_| ())
                    } else {
                        Ok(())
                    };
                    self.a_thread_ends();
                    self.the_built_ins_of_the_event_are_given_back(saved);
                    if let Err(failure) = result
                        && let Some(error) = the_failure_of_a_handler(failure, line)
                    {
                        #[cfg(feature = "std")]
                        if std::env::var_os("AHK_DEBUG_CALLBACK").is_some() {
                            eprintln!(
                                "v1ctxmenu {target_label:?} failed: {} (line {})",
                                error.message, error.line
                            );
                        }
                        return Err(error);
                    }
                }
                continue;
            }
            // A v1 GUI window close (`WM_CLOSE` -> `<Name>GuiClose` / `GuiClose`,
            // or hide the window when no handler is defined).
            if name == "v1close" {
                let Some(payload) = &number else { continue };
                let mut parts = payload.splitn(3, ':');
                let gui_name = parts.next().unwrap_or("").to_string();
                let label_prefix = parts.next().unwrap_or("").to_string();
                let target_label = if !label_prefix.is_empty() {
                    format!("{label_prefix}Close")
                } else if gui_name.is_empty() || gui_name == "1" {
                    "GuiClose".to_string()
                } else {
                    format!("{gui_name}GuiClose")
                };
                let has_handler = self.functions.contains_key(&target_label.to_lowercase())
                    || the_place_of_the_label(statements, &target_label).is_some();
                if has_handler {
                    let saved = self.the_built_ins_of_the_event_are_saved();
                    self.a_thread_starts(0);
                    self.set_global("A_Gui", Value::Text(gui_name.into()));
                    let result =
                        self.run_the_callback_of_the_v1_menu(&target_label, statements, line);
                    self.a_thread_ends();
                    self.the_built_ins_of_the_event_are_given_back(saved);
                    if let Err(failure) = result
                        && let Some(error) = the_failure_of_a_handler(failure, line) {
                            #[cfg(feature = "std")]
                            if std::env::var_os("AHK_DEBUG_CALLBACK").is_some() {
                                eprintln!(
                                    "v1close {target_label:?} failed: {} (line {})",
                                    error.message, error.line
                                );
                            }
                            return Err(error);
                        }
                } else {
                    let _ = self.desktop().v1_gui_hide(&gui_name);
                }
                continue;
            }
            // A v1 GUI Escape key (`VK_ESCAPE` -> `<Name>GuiEscape` / `GuiEscape`,
            // only dispatched when a handler exists).
            if name == "v1escape" {
                let Some(payload) = &number else { continue };
                let mut parts = payload.splitn(3, ':');
                let gui_name = parts.next().unwrap_or("").to_string();
                let label_prefix = parts.next().unwrap_or("").to_string();
                let target_label = if !label_prefix.is_empty() {
                    format!("{label_prefix}Escape")
                } else if gui_name.is_empty() || gui_name == "1" {
                    "GuiEscape".to_string()
                } else {
                    format!("{gui_name}GuiEscape")
                };
                let has_handler = self.functions.contains_key(&target_label.to_lowercase())
                    || the_place_of_the_label(statements, &target_label).is_some();
                if has_handler {
                    let saved = self.the_built_ins_of_the_event_are_saved();
                    self.a_thread_starts(0);
                    self.set_global("A_Gui", Value::Text(gui_name.into()));
                    let result =
                        self.run_the_callback_of_the_v1_menu(&target_label, statements, line);
                    self.a_thread_ends();
                    self.the_built_ins_of_the_event_are_given_back(saved);
                    if let Err(failure) = result
                        && let Some(error) = the_failure_of_a_handler(failure, line)
                    {
                        #[cfg(feature = "std")]
                        if std::env::var_os("AHK_DEBUG_CALLBACK").is_some() {
                            eprintln!(
                                "v1escape {target_label:?} failed: {} (line {})",
                                error.message, error.line
                            );
                        }
                        return Err(error);
                    }
                }
                continue;
            }
            // A window of the v1 that is resized runs the label
            // `<name>GuiSize` of the script, with the handle of the
            // window, the kind of the change and the size of the client
            // area of it.
            //
            // Measured on the binary of v1.1.37.02: the
            // main window of a script of the v1 has the label
            // `PVwinGuiSize`, and the tree never ran it: the bar of the
            // menu of the window is built there.
            if name == "v1size" {
                let Some(item) = &number else { continue };
                let mut parts = item.split(':');
                let label = parts.next().unwrap_or("").to_string();
                if label.is_empty() {
                    continue;
                }
                let kind = parts.next().and_then(|it| it.parse::<i64>().ok()).unwrap_or(1);
                let width = parts.next().and_then(|it| it.parse::<i64>().ok()).unwrap_or(0);
                let height = parts.next().and_then(|it| it.parse::<i64>().ok()).unwrap_or(0);
                let handle = parts.next().and_then(|it| it.parse::<i64>().ok()).unwrap_or(0);
                // The kind of the change: the v1 says 1 when the window
                // is resized, 2 when it is minimized and 3 when it is
                // maximized.
                // The v1: the kind of the change is 0 when the window
                // is resized, 1 when it is minimized and 2 when it is
                // maximized.
                //
                // Measured on the binary of v1.1.37.02:
                // the label `GuiSize` of the script answers 0 for a
                // window that is resized.
                let kind = match kind {
                    1 | 6 => 1,
                    2 | 7 => 2,
                    _ => 0,
                };
                // The tree makes the window of the script with the size of
                // zero and sizes it after: the window sends a `WM_SIZE`
                // with a client area of zero, and the v1 does not send it.
                //
                // Measured on the binary of v1.1.37.02: the v1 calls the
                // label of the event once for the `Gui, Show` and once for
                // every resize of the window, and never with a client area
                // of zero.
                if kind == 0 && width == 0 && height == 0 {
                    continue;
                }
                let arguments = [
                    Value::Int(handle),
                    Value::Int(kind),
                    Value::Int(width),
                    Value::Int(height),
                ];
                // The facts of the event go into the built-in variables: the
                // label of the v1 takes no parameters, and the function of
                // it reads the same variables.
                //
                // Measured on the binary of v1.1.37.02: the label
                // `PVwinGuiSize` of a window that is resized reads
                // `A_GuiWidth` and `A_GuiHeight` with the size of the
                // client area, `A_EventInfo` and `ErrorLevel` with the kind
                // of the change, and `A_Gui` with the name of the window.
                let saved = self.the_built_ins_of_the_event_are_saved();
                self.a_thread_starts(0);
                self.set_global("A_GuiWidth", Value::Int(width));
                self.set_global("A_GuiHeight", Value::Int(height));
                self.set_global("A_EventInfo", Value::Int(kind));
                self.set_the_error_level(Value::Int(kind));
                self.set_global("A_Gui", Value::Text(the_name_of_the_gui(&label).into()));
                // The v1: the label of the event is the one that the window
                // of the script calls, and the function of the same name is
                // the one that runs when the label is not there.
                //
                // Measured on the binary of v1.1.37.02: a script with the
                // label `PVwinGuiSize` and the function `PVwinGuiSize` runs
                // the label, and the function is not called.
                let script = self.the_statements_of_the_script.clone();
                let outcome = if the_place_of_the_label(script.as_slice(), &label).is_some() {
                    // The label of the script runs as the body of a hotkey:
                    // it runs with the scope of the script, and the `return`
                    // of it ends the label and not the script.
                    self.the_labels_that_run.push(TheLabelThatRuns {
                        name: label.clone(),
                        frames: self.frames.len(),
                        a_thread_of_its_own: false,
                    });
                    let answer =
                        self.run_the_body_of_a_label(&label, script.as_slice(), line);
                    self.the_labels_that_run.pop();
                    answer
                } else if let Some(func) = self.functions.get(&label.to_lowercase()).cloned() {
                    // The function of the event: the v1 calls it with up to the
                    // number of parameters that the function declares (leaving
                    // out trailing event args for 0-param handlers like
                    // `fdTreeGuiaGuiSize()` and `QuickMenuSearchGUIAGuiSize()`).
                    let is_variadic = func.parameters.last().is_some_and(|p| p.variadic);
                    let take = if is_variadic {
                        arguments.len()
                    } else {
                        arguments.len().min(func.parameters.len())
                    };
                    self.call_named(&label, &arguments[..take], line, Route::Written)
                        .map(|_| ())
                } else {
                    // The label that is not there is not a failure: the v1
                    // does not call a label that the script does not have.
                    Ok(())
                };
                // The thread of the event gives the built-in variables back
                // to the script.
                self.a_thread_ends();
                self.the_built_ins_of_the_event_are_given_back(saved);
                let error = match outcome {
                    Ok(()) => None,
                    Err(failure) => the_failure_of_a_handler(failure, line),
                };
                if let Some(error) = error {
                    return Err(error);
                }
                continue;
            }
            // A message event carries the number of the message and the
            // parameters of the window procedure: the handler that
            // `OnMessage` registered is called with (wParam, lParam, msg,
            // hwnd), the shape of the reference.
            //
            // The v1 keeps two kinds of handler for a message: the legacy
            // one, which the script registered by name, and the ones that
            // are objects. The legacy one comes first: the script that
            // registers by name registers it before the objects, and the
            // order is the order of the registration.
            if name == "message" {
                let Some(item) = &number else { continue };
                let mut parts = item.splitn(6, ':');
                let Ok(number) = parts.next().unwrap_or("").parse::<i64>() else {
                    continue;
                };
                let wparam = parts.next().and_then(|p| p.parse::<i64>().ok()).unwrap_or(0);
                let lparam = parts.next().and_then(|p| p.parse::<i64>().ok()).unwrap_or(0);
                let hwnd = parts.next().and_then(|p| p.parse::<i64>().ok()).unwrap_or(0);
                let gui_name = parts.next().unwrap_or("").to_string();
                let ctrl_name = parts.next().unwrap_or("").to_string();
                let handlers = self.collect_message_handlers(number, wparam, lparam, hwnd);
                if handlers.is_empty() {
                    continue;
                }
                messages.push((hwnd, number, wparam, lparam, gui_name, ctrl_name, handlers));
                continue;
            }
            // A click on the icon of the tray is the item by default of the
            // menu of the script: the `A_TrayMenu` is the menu of the tray,
            // and the item by default of it is the one that runs.
            if name == "tray" {
                let menu = self.the_tray_menu(line);
                let Some(default) = crate::classes::menu::the_default_of(&menu) else {
                    continue;
                };
                let (function, position) =
                    match crate::classes::menu::the_callback_of(&menu, &default, line) {
                        Some(found) => found,
                        None => continue,
                    };
                pending.push((
                    function,
                    vec![Value::Text(default.into()), Value::Int(position), menu],
                ));
                continue;
            }
            // An event of a window of the v2: the name says which one and the
            // handle of the window travels with it -- `v2close:73892`,
            // `v2escape:73892`, `v2size:73892:0:244:101`. The `Gui` of the
            // handle is found among the windows the script remembers, and
            // the callbacks of it run in the order of the registration.
            //
            // Measured on the binary of v2.0.33
            // (`target/probes/win/g21.ahk`, `g22.ahk` and `g23.ahk`): a
            // callback that **answers a value** -- any value, a zero too --
            // is the last one to run, and one that answers the empty text or
            // nothing leaves the next one to run; a close hides the window
            // unless a callback answered a value that is not a zero -- the
            // window is not destroyed, and a `Show()` puts it on the screen
            // again --; an escape does nothing by itself; and the callbacks
            // of a size take the `Gui`, the mode (-1 minimized, 0 restored,
            // 1 maximized) and the client size of the window.
            if matches!(name.as_str(), "v2close" | "v2escape" | "v2size") {
                let Some(payload) = &number else {
                    continue;
                };
                let mut parts = payload.split(':');
                let handle: i64 = parts
                    .next()
                    .and_then(|part| part.parse().ok())
                    .unwrap_or(0);
                let event = &name[2..];
                let found = self
                    .the_guis()
                    .iter()
                    .find(|gui| {
                        crate::classes::object_get_slot(gui, "hwnd") == Some(Value::Int(handle))
                    })
                    .cloned();
                let Some(gui) = found else {
                    continue;
                };
                let callbacks = crate::classes::gui::the_callbacks_of(&gui, event);
                let mut arguments = vec![gui.clone()];
                if event == "size" {
                    for _ in 0..3 {
                        let number = parts
                            .next()
                            .and_then(|part| part.parse().ok())
                            .unwrap_or(0);
                        arguments.push(Value::Int(number));
                    }
                }
                let event_obj = crate::classes::object_get_slot(&gui, "__event_obj")
                    .filter(|v| !matches!(v, Value::Unset));
                let mut keeps_the_window = false;
                for callback in callbacks {
                    let result = if let (Value::Text(method_name), Some(target)) =
                        (&callback, &event_obj)
                    {
                        self.call_a_method_of_an_object(target, method_name, &arguments, line)
                            .map(Some)
                    } else {
                        self.the_message_handler_runs(&callback, &arguments, line)
                    };
                    let answer = match result {
                        Ok(answer) => answer,
                        Err(failure) => match the_failure_of_a_handler(failure, line) {
                            Some(error) => return Err(error),
                            // The `return` of a callback ends it and not
                            // the run.
                            None => continue,
                        },
                    };
                    let Some(answer) = answer else {
                        continue;
                    };
                    // The empty text and the value that is not there are
                    // the two answers that leave the next callback to run.
                    if matches!(answer, Value::Unset)
                        || (matches!(answer, Value::Text(_)) && answer.to_text().is_empty())
                    {
                        continue;
                    }
                    keeps_the_window = answer.to_number() != Some(0.0);
                    break;
                }
                if event == "close" && !keeps_the_window {
                    // The default of a close: the window is hidden. A
                    // callback that took it away already is not asked twice.
                    if crate::classes::object_get_slot(&gui, "hwnd") == Some(Value::Int(handle)) {
                        let _ = self.desktop().gui_use(handle as u64);
                        let _ = self.desktop().gui_hide();
                    }
                }
                continue;
            }
            if name == "v2ctrl" {
                let Some(payload) = &number else {
                    continue;
                };
                let mut parts = payload.split(':');
                let ctrl_hwnd: i64 = parts
                    .next()
                    .and_then(|part| part.parse().ok())
                    .unwrap_or(0);
                let event = parts.next().unwrap_or("");
                let info: i64 = parts
                    .next()
                    .and_then(|part| part.parse().ok())
                    .unwrap_or(0);
                let found = self
                    .gui_controls
                    .iter()
                    .find(|(_, _, ctrl)| {
                        crate::classes::object_get_slot(ctrl, "hwnd")
                            == Some(Value::Int(ctrl_hwnd))
                    })
                    .map(|(_, gui, ctrl)| (gui.clone(), ctrl.clone()));
                let Some((gui, ctrl)) = found else {
                    continue;
                };
                let event_obj = crate::classes::object_get_slot(&gui, "__event_obj")
                    .filter(|v| !matches!(v, Value::Unset));
                let callbacks = crate::classes::gui::the_callbacks_of(&ctrl, event);
                let arguments = vec![ctrl.clone(), Value::Int(info)];
                for callback in callbacks {
                    let result = if let (Value::Text(method_name), Some(target)) =
                        (&callback, &event_obj)
                    {
                        self.call_a_method_of_an_object(target, method_name, &arguments, line)
                            .map(Some)
                    } else {
                        self.the_message_handler_runs(&callback, &arguments, line)
                    };
                    let answer = match result {
                        Ok(answer) => answer,
                        Err(failure) => match the_failure_of_a_handler(failure, line) {
                            Some(error) => return Err(error),
                            None => continue,
                        },
                    };
                    if let Some(answer) = answer
                        && !matches!(answer, Value::Unset)
                        && !(matches!(answer, Value::Text(_)) && answer.to_text().is_empty())
                    {
                        break;
                    }
                }
                continue;
            }
            let key = format!("on:{name}");
            let found = self.the_guis().iter().find_map(|gui| {
                let Value::Object(window) = gui else {
                    return None;
                };
                let window = window.borrow();
                // A click is about one control of the window, and the control is
                // the side that keeps the handler. Every other event is about the
                // window itself.
                let (holder, about) = match &number {
                    Some(number) => {
                        let held = window.properties.get(&format!("control:{number}"))?;
                        (held.value.clone(), Some(held.value.clone()))
                    }
                    None => (gui.clone(), None),
                };
                let Value::Object(object) = &holder else {
                    return None;
                };
                let handler = object.borrow().properties.get(&key)?.value.clone();
                let Value::Object(_) = &handler else {
                    return None;
                };
                // The handler is the VALUE of the function and not its name:
                // a closure has no name in v2, and only the value of it can
                // be called.
                Some((handler, about))
            });
            if let Some((function, about)) = found {
                pending.push((function, about.into_iter().collect()));
            }
        }
        for (function, arguments) in pending {
            // A handler that is a value is called as a value: a closure has
            // no name in v2, and only the value of it can be called. A
            // handler that is a name is called by it.
            self.a_thread_starts(0);
            let outcome = match &function {
                Value::Object(_) => crate::classes::func::call_the_value(&function, &arguments, self, line),
                _ => Some(
                    self.call_function_by_name_with(&function.to_text(), &arguments, line)
                        .map(|()| Value::Text("".into())),
                ),
            };
            self.a_thread_ends();
            if let Some(Err(failure)) = outcome
                && let Some(error) = the_failure_of_a_handler(failure, line)
            {
                return Err(error);
            }
        }
        // The handlers of a message run one by one, and the chain stops at
        // the first one that answers something: the answer of the handler is
        // the answer of the message, and the message is not processed by the
        // window any further.
        //
        // Measured on the binary of v1.1.37.02: the v1 calls
        // the handlers of a message in the order of the registration, and a
        // handler that answers nothing leaves the message to the procedure
        // of the window.
        for (hwnd, message, wparam, lparam, gui_name, ctrl_name, handlers) in messages {
            self.run_on_message_chain(
                hwnd, message, wparam, lparam, handlers, &gui_name, &ctrl_name, line,
            )?;
        }
        Ok(())
    }

    /// Call the handler of a message, and give back what it answered.
    ///
    /// A handler that is a value is called as a value: a closure has no
    /// name, and only the value of it can be called. A handler that is a
    /// name is called by it -- the way the legacy monitor of the v1 is
    /// called.
    pub(super) fn the_message_handler_runs(
        &mut self,
        handler: &Value,
        arguments: &[Value],
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        match handler {
            Value::Object(_) => match crate::classes::func::call_the_value(handler, arguments, self, line)
            {
                Some(result) => result.map(Some),
                None => Ok(None),
            },
            _ => self
                .call_named(&handler.to_text(), arguments, line, Route::Written)
                .map(Some),
        }
    }

    /// Call a function of the script by name, with the arguments, and give back
    /// a `RuntimeError` -- the shape a built-in variable needs.
    ///
    /// `OnClipboardChange` uses this: a function registered for the clipboard
    /// is called with `1` when the script itself writes `A_Clipboard`.
    /// Measured on the binary of v2.0.19.
    pub(crate) fn call_a_function_for_a_built_in(
        &mut self,
        name: &str,
        arguments: &[Value],
        line: u32,
    ) -> Result<(), RuntimeError> {
        self.call_named(name, arguments, line, Route::Written)
            .map(|_| ())
            .map_err(|failure| match failure {
                RuntimeFailure::Error(error) => error,
                RuntimeFailure::Detailed(error, _) => error,
                RuntimeFailure::Fatal(error) => error,
                _ => RuntimeError {
                    message: "the function of the clipboard change could not be called."
                        .to_string(),
                    line,
                },
            })
    }

    /// Call a function of the script by its name, with the arguments of a call.
    pub(super) fn call_function_by_name_with(
        &mut self,
        name: &str,
        arguments: &[Value],
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        self.call_named(name, arguments, line, Route::Written)
            .map(|_answer| ())
    }

    /// The menu of the tray icon, made the first time a script asks for it.
    ///
    /// Measured on the binary of v2.0.19: `A_TrayMenu` answers
    /// a Menu object -- the SAME one for the life of the script, so it is
    /// made once and kept -- whose `Default` is "&Open" before any item is
    /// added to it, and whose `Add` works like any menu's.
    pub fn the_tray_menu(&mut self, line: u32) -> Value {
        if let Some(menu) = &self.tray_menu {
            return menu.clone();
        }
        let _ = line;
        let menu = crate::classes::object_with("Menu", Vec::new());
        crate::classes::menu::attach_state(&menu, "&Open", true);
        if self.desktop().carries_the_gui()
            && let Ok(id) = self.desktop().menu_create()
        {
            crate::classes::object_set_slot(&menu, "menu id", Value::Int(id as i64));
            for (name, callback) in crate::classes::menu::V2_STANDARD_ITEMS {
                let _ = self.desktop().menu_add(id, name, callback);
            }
            let _ = self.desktop().menu_set_default(id, "&Open");
            let _ = self.desktop().the_menu_of_the_tray_of_the_script(id);
        }
        self.remember_a_menu(&menu);
        self.tray_menu = Some(menu.clone());
        menu
    }

    /// Remember a window of the script, so that an event can find the handler.
    ///
    /// The same object is asked for many things, and it is remembered once.
    pub fn remember_a_gui(&mut self, object: &Value) {
        let already = self.guis.iter().any(|held| match (held, object) {
            (Value::Object(first), Value::Object(second)) => SharedCell::ptr_eq(first, second),
            _ => false,
        });
        if !already {
            self.guis.push(object.clone());
        }
    }

    /// Remove a destroyed GUI window from the tracked list.
    pub fn forget_a_gui(&mut self, object: &Value) {
        let Value::Object(target) = object else {
            return;
        };
        self.guis.retain(|held| match held {
            Value::Object(cell) => !SharedCell::ptr_eq(cell, target),
            _ => true,
        });
    }

    /// Whether any live GUI window keeps the script resident.
    pub fn has_live_gui(&self) -> bool {
        !self.guis.is_empty()
    }

    /// Whether a live GUI tracked by this runtime owns `handle`.
    pub fn has_gui_handle(&self, handle: i64) -> bool {
        self.guis
            .iter()
            .any(|g| crate::classes::object_get_slot(g, "hwnd") == Some(Value::Int(handle)))
    }

    /// Tracked menu objects created by the script (`Menu()`, `MenuBar()`, `A_TrayMenu`).
    pub fn the_menus(&self) -> &[Value] {
        &self.menus
    }

    /// Release desktop handles for menu objects that are no longer referenced anywhere
    /// outside `self.menus`, cascading through submenus until a fixed point.
    pub fn prune_dead_menus(&mut self) {
        let tray_cell = match &self.tray_menu {
            Some(Value::Object(cell)) => Some(cell.clone()),
            _ => None,
        };
        loop {
            let mut ids_to_release = Vec::new();
            self.menus.retain(|held| {
                let Value::Object(cell) = held else {
                    return false;
                };
                if let Some(tray) = &tray_cell
                    && SharedCell::ptr_eq(cell, tray)
                {
                    return true;
                }
                if SharedCell::strong_count(cell) == 1 {
                    if let Some(Value::Int(id)) = cell
                        .borrow()
                        .properties
                        .get("menu id")
                        .map(|prop| &prop.value)
                        && *id > 0
                    {
                        ids_to_release.push(*id as u64);
                    }
                    return false;
                }
                true
            });
            if ids_to_release.is_empty() {
                break;
            }
            for id in ids_to_release {
                let _ = self.desktop().menu_release(id);
            }
        }
    }

    /// Remember a menu of the script so `MenuFromHandle` can recover it.
    pub fn remember_a_menu(&mut self, object: &Value) {
        let already = self.menus.iter().any(|held| match (held, object) {
            (Value::Object(first), Value::Object(second)) => SharedCell::ptr_eq(first, second),
            _ => false,
        });
        if !already {
            self.menus.push(object.clone());
        }
    }
}

// -- the arithmetic -------------------------------------------------------------
//
// `f64::sqrt` and its neighbours live in `std`: they call the platform's
// library. A target with no `std` takes the same numbers from `math`, the
// same maths in this crate, so the language answers the same on both.

/// The square root of `value`.
#[cfg(feature = "std")]
pub(crate) fn sqrt(value: f64) -> f64 {
    value.sqrt()
}

/// The square root of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn sqrt(value: f64) -> f64 {
    crate::math::sqrt(value)
}

/// The largest whole number that is not greater than `value`.
#[cfg(feature = "std")]
pub(crate) fn floor(value: f64) -> f64 {
    value.floor()
}

/// The largest whole number that is not greater than `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn floor(value: f64) -> f64 {
    crate::math::floor(value)
}

/// The smallest whole number that is not less than `value`.
#[cfg(feature = "std")]
pub(crate) fn ceil(value: f64) -> f64 {
    value.ceil()
}

/// The smallest whole number that is not less than `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn ceil(value: f64) -> f64 {
    crate::math::ceil(value)
}

/// The power of two numbers.
///
/// The same shape as the square root: `std` has it, and `math` has it
/// for a target that has no `std`.
#[cfg(feature = "std")]
pub(crate) fn powf(base: f64, exponent: f64) -> f64 {
    base.powf(exponent)
}

/// The power of two numbers.
#[cfg(not(feature = "std"))]
pub(crate) fn powf(base: f64, exponent: f64) -> f64 {
    crate::math::pow(base, exponent)
}

/// The arc cosine of `value`.
#[cfg(feature = "std")]
pub(crate) fn acos(value: f64) -> f64 {
    value.acos()
}

/// The arc cosine of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn acos(value: f64) -> f64 {
    crate::math::acos(value)
}

/// The arc sine of `value`.
#[cfg(feature = "std")]
pub(crate) fn asin(value: f64) -> f64 {
    value.asin()
}

/// The arc sine of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn asin(value: f64) -> f64 {
    crate::math::asin(value)
}

/// The arc tangent of `value`.
#[cfg(feature = "std")]
pub(crate) fn atan(value: f64) -> f64 {
    value.atan()
}

/// The arc tangent of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn atan(value: f64) -> f64 {
    crate::math::atan(value)
}

/// The cosine of `value`.
#[cfg(feature = "std")]
pub(crate) fn cos(value: f64) -> f64 {
    value.cos()
}

/// The cosine of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn cos(value: f64) -> f64 {
    crate::math::cos(value)
}

/// The sine of `value`.
#[cfg(feature = "std")]
pub(crate) fn sin(value: f64) -> f64 {
    value.sin()
}
/// The arc whose tangent is `y / x`, in the quadrant the signs name.
#[cfg(feature = "std")]
pub(crate) fn atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}

/// The arc whose tangent is `y / x`, in the quadrant the signs name.
#[cfg(not(feature = "std"))]
pub(crate) fn atan2(y: f64, x: f64) -> f64 {
    crate::math::atan2(y, x)
}

/// The hyperbolic sine of `value`.
#[cfg(feature = "std")]
pub(crate) fn sinh(value: f64) -> f64 {
    value.sinh()
}

/// The hyperbolic sine of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn sinh(value: f64) -> f64 {
    crate::math::sinh(value)
}

/// The hyperbolic cosine of `value`.
#[cfg(feature = "std")]
pub(crate) fn cosh(value: f64) -> f64 {
    value.cosh()
}

/// The hyperbolic cosine of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn cosh(value: f64) -> f64 {
    crate::math::cosh(value)
}

/// The hyperbolic tangent of `value`.
#[cfg(feature = "std")]
pub(crate) fn tanh(value: f64) -> f64 {
    value.tanh()
}

/// The hyperbolic tangent of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn tanh(value: f64) -> f64 {
    crate::math::tanh(value)
}

/// The sine of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn sin(value: f64) -> f64 {
    crate::math::sin(value)
}

/// The tangent of `value`.
#[cfg(feature = "std")]
pub(crate) fn tan(value: f64) -> f64 {
    value.tan()
}

/// The tangent of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn tan(value: f64) -> f64 {
    crate::math::tan(value)
}

/// The exponential of `value`.
#[cfg(feature = "std")]
pub(crate) fn exp(value: f64) -> f64 {
    value.exp()
}

/// The exponential of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn exp(value: f64) -> f64 {
    crate::math::exp(value)
}

/// The natural logarithm of `value`.
#[cfg(feature = "std")]
pub(crate) fn ln(value: f64) -> f64 {
    value.ln()
}

/// The natural logarithm of `value`.
#[cfg(not(feature = "std"))]
pub(crate) fn ln(value: f64) -> f64 {
    crate::math::ln(value)
}

/// The logarithm of `value` in base ten.
#[cfg(feature = "std")]
pub(crate) fn log10(value: f64) -> f64 {
    value.log10()
}

/// The logarithm of `value` in base ten.
#[cfg(not(feature = "std"))]
pub(crate) fn log10(value: f64) -> f64 {
    crate::math::log10(value)
}

/// The fractional part of `value`: it keeps the sign of the value.
#[cfg(feature = "std")]
pub(crate) fn fract(value: f64) -> f64 {
    value.fract()
}

/// The fractional part of `value`: it keeps the sign of the value.
#[cfg(not(feature = "std"))]
pub(crate) fn fract(value: f64) -> f64 {
    value - crate::math::trunc(value)
}

/// The whole part of `value`: the number without its fraction.
#[cfg(feature = "std")]
pub(super) fn trunc(value: f64) -> f64 {
    value.trunc()
}

/// The whole part of `value`: the number without its fraction.
#[cfg(not(feature = "std"))]
pub(super) fn trunc(value: f64) -> f64 {
    crate::math::trunc(value)
}

/// `value` raised to a whole power.
///
/// The loop is the same in both configurations, so the two answers agree
/// to the last bit: the dialect cannot depend on the target.
pub(crate) fn powi(value: f64, exponent: i32) -> f64 {
    let mut result = 1.0f64;
    let mut factor = value;
    let mut rest = exponent.unsigned_abs();
    while rest > 0 {
        if rest & 1 == 1 {
            result *= factor;
        }
        factor *= factor;
        rest >>= 1;
    }
    if exponent < 0 { 1.0 / result } else { result }
}

/// The value of a function: an object of the class `Func`.
///
/// A function in a script is a value, and `Func` is the class of it.
pub(super) fn func_value(name: &str, function: &Function) -> Value {
    // The fewest parameters are the ones that have no default, and the
    // most are all of them.
    let fewest = function
        .parameters
        .iter()
        .filter(|parameter| parameter.is_required())
        .count();
    let mut properties: BTreeMap<String, Property> = BTreeMap::new();
    put(&mut properties, "name", Value::Text(name.to_string().into()));
    put(&mut properties, "minparams", Value::Int(fewest as i64));
    let is_variadic = function.is_variadic;
    let non_variadic = function
        .parameters
        .iter()
        .filter(|parameter| !parameter.variadic)
        .count();
    put(
        &mut properties,
        "maxparams",
        Value::Int(non_variadic as i64),
    );
    put(&mut properties, "isbuiltin", Value::Int(0));
    put(&mut properties, "isvariadic", Value::Int(is_variadic as i64));
    put(
        &mut properties,
        PARAMETERS,
        the_flags_of_the_parameters(&function.parameters, false),
    );
    Value::Object(SharedCell::new(Object {
        class: "func".to_string(),
        properties,
    }))
}

/// The value of a closure: an object of the class `Func`.
///
/// The name of a closure of v2 is empty, and the name under which the
/// runtime keeps it is in the object and not in the name.
pub(super) fn closure_value(name: &str, function: &Function, captures: bool) -> Value {
    let value = func_value("", function);
    if let Value::Object(object) = &value {
        let mut object = object.borrow_mut();
        // Measured on the binary of v2.0.19: the class of a
        // function that reads a local of the function that has it is
        // "Closure", and it is a `Func` as well; the class of the other one is
        // "Func".
        if captures {
            object.class = "closure".to_string();
        }
        object.put(CLOSURE, Value::Text(name.to_string().into()));
    }
    value
}

/// Whether a property of a function value is one the runtime carries of
/// its own making -- the name, the number of the parameters, the flags,
/// the closure it keeps -- and not one the script wrote.
///
/// `OwnProps` and `HasOwnProp` do not count these: the own properties of
/// a fresh function are none. A property the script defines over the
/// function (`DefineProp`) is not one of these, and counts as its own.
pub(super) fn the_intrinsic_member_of_a_function(name: &str) -> bool {
    matches!(
        name,
        "name"
            | "minparams"
            | "maxparams"
            | "isbuiltin"
            | "isvariadic"
            | PARAMETERS
            | CLOSURE
            | BOUND
            | BOUND_TARGET
            | METHOD_CLASS
            | METHOD_NAME
            | METHOD_IS_STATIC
    )
}

/// The value of a built-in: an object of the class `Func`.
///
/// A built-in is a function of the runtime, and it is a value like any
/// other: it can be held in a variable and called through it.
///
/// The most parameters that it takes is the one of the dialect: the v1
/// counts ten thousand for a built-in that takes a variable number of
/// arguments.
pub(super) fn builtin_value(name: &str, min: u8, max: u32, is_variadic: bool, v2_1: bool) -> Value {
    let mut properties: BTreeMap<String, Property> = BTreeMap::new();
    put(&mut properties, "name", Value::Text(name.to_string().into()));
    put(&mut properties, "minparams", Value::Int(min as i64));
    put(&mut properties, "maxparams", Value::Int(max as i64));
    put(&mut properties, "isbuiltin", Value::Int(1));
    put(
        &mut properties,
        "isvariadic",
        Value::Int(is_variadic as i64),
    );
    put(
        &mut properties,
        PARAMETERS,
        Value::List(crate::builtins::builtin_param_flags(name, min, max, v2_1)),
    );
    Value::Object(SharedCell::new(Object {
        class: "func".to_string(),
        properties,
    }))
}

/// The value of a class: an object of the class itself.
pub(super) fn class_value(name: &str, class: &Class) -> Value {
    let mut properties: BTreeMap<String, Property> = BTreeMap::new();
    put(&mut properties, CLASS_NAME, Value::Text(class.name.clone().into()));
    put(&mut properties, "prototype", prototype_value(&class.name));
    Value::Object(SharedCell::new(Object {
        class: name.to_lowercase(),
        properties,
    }))
}

/// The value of the parameter that a failure names.
///
/// The text of a parameter of a command of the v1.
///
/// The parameter that wants the name of a variable is a text, and the
/// parameter that is an expression has no name: the shape of the command
/// says which one it is.
pub(super) fn the_text_of_the_parameter(parameter: &crate::ast::LegacyParameter) -> String {
    match parameter {
        crate::ast::LegacyParameter::Text(text) => text.trim().to_string(),
        crate::ast::LegacyParameter::Expression(_) => String::new(),
    }
}

/// v2 carries the value that a built-in complained about in the `Extra`
/// of the error: the message names the parameter, and the value is the
/// one that was given to it.
pub(super) fn the_parameter_that_failed(message: &str, values: &[Value]) -> String {
    let Some(rest) = message.strip_prefix("Parameter #") else {
        return String::new();
    };
    let Some((number, _)) = rest.split_once(" of ") else {
        return String::new();
    };
    let Ok(number) = number.parse::<usize>() else {
        return String::new();
    };
    values
        .get(number.saturating_sub(1))
        .map(the_extra_of_the_value)
        .unwrap_or_default()
}

/// The value in the `Extra` of a failure.
///
/// v2 carries the value that arrived, and a text and a number have a text
/// of their own: an object, an array and a function have none.
pub(crate) fn the_extra_of_the_value(value: &Value) -> String {
    match value {
        // Measured on the binary of v2.0.19: a text that is
        // empty is named "empty string" in the `Extra` of a failure, the way
        // the message of the kind of a value names it.
        Value::Text(text) if text.is_empty() => "empty string".to_string(),
        Value::Text(text) => text.to_string(),
        Value::Int(_) | Value::Float(_) => value.to_text(),
        Value::List(_)
        | Value::Object(_)
        | Value::Reference(_)
        | Value::Bytes(_)
        | Value::MapData(_) => String::new(),
        // The absent value has no text of its own, and the dialect refuses it
        // before an Extra carries it.
        Value::Unset | Value::Skipped => String::new(),
    }
}

/// Whether `AHK_TRACE` asks for the line of every statement on stderr.
///
/// The trace is the way into a run that hangs: the statement that never
/// returns is the last line that the trace names.
#[cfg(feature = "std")]
pub(super) fn the_trace_is_asked() -> bool {
    static THE_ANSWER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *THE_ANSWER.get_or_init(|| std::env::var_os("AHK_TRACE").is_some())
}

/// The milliseconds that a statement may take before the diagnostic names it.
///
/// `AHK_SLOW=200` names on stderr every statement that takes 200
/// milliseconds or more, with the line and the time of it. The diagnostic
/// is off when the variable is not there, and the cost of it when it is
/// there is one reading of the clock per statement.
#[cfg(feature = "std")]
pub(super) fn the_slow_threshold() -> u64 {
    static THE_ANSWER: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *THE_ANSWER.get_or_init(|| {
        std::env::var("AHK_SLOW")
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(0)
    })
}

#[cfg(not(feature = "std"))]
pub(super) fn the_slow_threshold() -> u64 {
    0
}

/// The value in the `Extra` of a failure of the maths.
///
/// Measured on the binary of v2.0.19: the operation that wants a number
/// carries the value that arrived, but an empty text carries nothing --
/// `~""` answers "Expected a Number but got an empty string." with an
/// empty `Extra`, while the parameter of a command carries "empty string".
pub(crate) fn the_extra_of_the_value_in_the_maths(value: &Value) -> String {
    match value {
        Value::Text(text) if text.is_empty() => String::new(),
        _ => the_extra_of_the_value(value),
    }
}

/// The prototype of a class: the object that holds its methods.
///
/// v2 gives every class one, and the base of an instance is the prototype
/// of its class.
pub(crate) fn prototype_value(name: &str) -> Value {
    let mut properties: BTreeMap<String, Property> = BTreeMap::new();
    put(&mut properties, CLASS_NAME, Value::Text(name.to_string().into()));
    Value::Object(SharedCell::new(Object {
        class: "prototype".to_string(),
        properties,
    }))
}

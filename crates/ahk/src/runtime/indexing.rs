use super::*;

impl<'a> Runtime<'a> {
    /// The values of an index: the one that is written, and the ones after it.
    ///
    /// Measured on the binary of v2.0.19: `obj[a, b]` is the
    /// item of `obj` with two parameters, and a class of the script sees both
    /// in its `__Item`; a map and an array take one and refuse the rest with
    /// "Too many parameters passed to function." with the accessor in the
    /// `Extra`.
    pub(super) fn the_keys_of_an_index(
        &mut self,
        index: &Node,
        also: &[Node],
    ) -> Result<IndexKeys, RuntimeFailure> {
        let evaluate_index_node = |rt: &mut Self, node: &Node| -> Result<Value, RuntimeFailure> {
            if !rt.dialect.is_the_v1() && the_node_is_unset(node) {
                return Ok(Value::Unset);
            }
            if rt.dialect.the_item_of_an_object_is_its_property() {
                match node {
                    Node::Literal {
                        value: LiteralValue::Integer(n),
                        ..
                    } => return Ok(Value::Int(*n)),
                    Node::Literal {
                        value: LiteralValue::Number(text),
                        ..
                    } => {
                        if let Some(n) = Self::parse_v1_int_key(text) {
                            return Ok(Value::Int(n));
                        }
                    }
                    _ => {}
                }
                let val = rt.evaluate(node)?;
                if !Self::is_v1_pure_string_expr(node)
                    && let Value::Text(ref t) = val
                    && let Some(n) = Self::parse_v1_int_key(t)
                {
                    return Ok(Value::Int(n));
                }
                return Ok(val);
            }
            rt.evaluate(node)
        };
        if also.is_empty() && !matches!(index, Node::Spread { .. }) {
            let key = evaluate_index_node(self, index)?;
            return Ok(IndexKeys::One([key]));
        }
        let mut keys = Vec::with_capacity(1 + also.len());
        // Measured on the binary of v2.1-alpha.39: the last key of an index
        // may carry a star -- the `o[arr*]` gives `__Item` every item of
        // `arr` -- and the keys that the spread gives take the place of the
        // one that carries it.
        for item in core::iter::once(index).chain(also.iter()) {
            if let Node::Spread { value, line } = item {
                let spread = self.evaluate(value)?;
                for elem in self.the_items_of_a_spread(&spread, *line)? {
                    keys.push(if is_a_value_without_one(&elem) {
                        Value::Unset
                    } else {
                        elem
                    });
                }
            } else {
                keys.push(evaluate_index_node(self, item)?);
            }
        }
        Ok(IndexKeys::Many(keys))
    }

    /// The literal node of a value, for a call that takes the values of an
    /// index as its parameters.
    pub(super) fn the_node_of_a_value(value: &Value, line: u32) -> Node {
        match value {
            Value::Unset => Node::Unset { line },
            Value::Int(number) => Node::Literal {
                value: LiteralValue::Integer(*number),
                line,
            },
            Value::Float(number) => Node::Literal {
                value: LiteralValue::Float(*number),
                line,
            },
            _ => Node::Literal {
                value: LiteralValue::Text(value.to_text().into()),
                line,
            },
        }
    }

    /// The failure of an item with more parameters than the accessor takes.
    pub(super) fn too_many_parameters_of_an_item(&self, class: &str, set: bool, line: u32) -> RuntimeFailure {
        let accessor = if set { "__Item.Set" } else { "__Item.Get" };
        RuntimeFailure::Detailed(
            RuntimeError {
                message: "Too many parameters passed to function.".into(),
                line,
            },
            Detail {
                what: String::new(),
                extra: crate::classes::the_name_of(class, accessor),
            },
        )
    }

    /// The failure of an item with fewer parameters than the accessor takes.
    pub(super) fn too_few_parameters_of_an_item(&self, class: &str, set: bool, line: u32) -> RuntimeFailure {
        let accessor = if set { "__Item.Set" } else { "__Item.Get" };
        RuntimeFailure::Detailed(
            RuntimeError {
                message: "Too few parameters passed to function.".into(),
                line,
            },
            Detail {
                what: String::new(),
                extra: crate::classes::the_name_of(class, accessor),
            },
        )
    }

    /// The item of a value, at a position.    ///
    /// An object is asked for its item: the class of the script first,
    /// and then the class types of the runtime. The other values have no
    /// item, and v2 refuses the index of one.
    pub(crate) fn index_a_value(
        &mut self,
        target: &Value,
        keys: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the test suite of KeySharp (the corpus scripts
        // `op-null-assign.ahk` and `class-ownprops.ahk`) and on the notes of
        // v2.1-alpha: the item of the absent value is the absent value in the
        // dialect that carries the chain of the v2.1 -- `x?[1]` asks whether
        // `x` has a value, and answers the absent value when it has none.
        if self.dialect.policy().parser.the_chain_may_be_skipped {
            match target {
                Value::Skipped => return Ok(Value::Skipped),
                Value::Unset => return Err(self.the_failure_of_an_absent_value(line)),
                _ => {}
            }
        }
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // the index of the v1 that has a comma is a chain: the `a[1, 2]` is
        // the item 2 of the item 1 of `a`. A script of the v1 needs
        // it: the `Options[1, A_Index]` of the class of the button of
        // image is the option `A_Index` of the first set of options.
        //
        // The keys of one pair of brackets of an object of a `DynaCall` are
        // the arguments of one call, under both gates of the AHK_H: measured
        // on the binaries of the releases, `f[6, 7, 2]` is `MulDiv(6, 7, 2)`.
        if self.dialect.the_index_with_a_comma_is_a_chain()
            && keys.len() > 1
            && !matches!(target, Value::Object(object) if object.borrow().class == "comobjarray")
            && !(self.dialect.policy().runtime.carries_the_native_calls
                && matches!(target, Value::Object(object) if object.borrow().class == crate::h::dynacall::THE_CLASS))
        {
            let mut current = target.clone();
            for key in keys {
                current = self.index_a_value(&current, core::slice::from_ref(key), line)?;
            }
            return Ok(current);
        }
        if let Value::Object(_) = target {
            return self.read_item(target, keys, line);
        }
        // The value that is not an object takes one parameter, and the one
        // that is written is the position of the item.
        let Some(key) = keys.first() else {
            return Err(self.no_item(target, line));
        };
        let position = key.to_number().unwrap_or(0.0) as i64; // The positions count from one, the way AutoHotkey counts them.
        let position = position.max(1) as usize;
        match target {
            Value::List(items) => items.get(position - 1).cloned().ok_or_else(|| {
                RuntimeFailure::Error(RuntimeError {
                    message: "Invalid index.".into(),
                    line,
                })
            }),
            // A text has no item, and v2 refuses the index of one:
            // `SubStr` is the way to take a letter out.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 does not refuse the index of a value that is not an
            // object, and the answer is a blank text.
            _ => {
                if self.dialect.a_member_that_is_not_there_is_answered() {
                    return Ok(Value::Text("".into()));
                }
                Err(self.no_item(target, line))
            }
        }
    }

    /// The failure of a variable that has no value.
    ///
    /// Measured on the binary of v2.0.19: the name of the
    /// variable goes in the `Extra` of the error, and the `What` is empty.
    pub(super) fn the_unassigned_failure(&self, name: &str, line: u32) -> RuntimeFailure {
        RuntimeFailure::Detailed(
            RuntimeError {
                message: self.the_unassigned(name),
                line,
            },
            Detail {
                what: String::new(),
                extra: name.to_string(),
            },
        )
    }

    /// The failure of a parameter that has no value.
    ///
    /// Measured on the binary of v2.0.19: the name of the
    /// parameter is in the `Extra` of the failure, and the `What` is empty.
    pub(super) fn the_missing_parameter(&self, name: &str, line: u32) -> RuntimeFailure {
        RuntimeFailure::Detailed(
            RuntimeError {
                message: "Missing a required parameter.".into(),
                line,
            },
            Detail {
                what: String::new(),
                extra: name.to_string(),
            },
        )
    }

    /// Whether omitting argument `index` (zero-based) on `builtin` violates arity.
    pub(super) fn builtin_omitted_arg_is_missing(
        &self,
        builtin: &crate::builtins::Builtin,
        index: usize,
    ) -> bool {
        if index >= builtin.min as usize {
            return false;
        }
        let allow_optional_leading = self.dialect.policy().parser.a_required_parameter_may_follow_an_optional_one
            && matches!(
                builtin.name.to_ascii_lowercase().as_str(),
                "imagesearch" | "pixelsearch" | "menuselect"
            );
        !(allow_optional_leading && index < 2)
    }

    /// The value of a variable that has to be there.
    pub(crate) fn assigned(
        &self,
        name: &str,
        value: Option<Value>,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        value.ok_or_else(|| self.the_unassigned_failure(name, line))
    }

    /// The value as a number, the way the maths operations want it.
    ///
    /// The message names the kind of the value that arrived, and the value
    /// itself goes in the `Extra` of the failure.
    pub(crate) fn number(&self, value: &Value, line: u32) -> Result<f64, RuntimeFailure> {
        value.to_number_strict().map_err(|_| {
            RuntimeFailure::Detailed(
                RuntimeError {
                    // The name of the kind is the one of v2, and an empty
                    // text has a name of its own.
                    message: expected_number(value),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: the_extra_of_the_value_in_the_maths(value),
                },
            )
        })
    }

    /// The value as the number v2 makes of it: a whole number stays whole, and a
    /// text that holds a whole number becomes one.
    ///
    /// Measured on the binary of v2.0.19: `x := "2"`, `x + 1` is
    /// the whole 3 and not the float 3.0, `x := "0x10"`, `x + 1` is 17, while
    /// `x := "1e3"`, `x + 0` is the float 1000.0 and `x := "1.5"`, `x + 1` is
    /// 2.5.
    pub(super) fn the_number_value(&self, value: &Value, line: u32) -> Result<Value, RuntimeFailure> {
        match value {
            Value::Int(number) => Ok(Value::Int(*number)),
            Value::Float(number) => Ok(Value::Float(*number)),
            Value::Text(text) => {
                let trimmed = text.trim();
                if let Some(number) = the_hexadecimal_of_a_text(trimmed) {
                    return Ok(Value::Int(number));
                }
                if let Ok(whole) = trimmed.parse::<i64>() {
                    return Ok(Value::Int(whole));
                }
                self.number(value, line).map(Value::Float)
            }
            _ => self.number(value, line).map(Value::Float),
        }
    }

    /// The value as a whole number, the way the integer-only operators (`//`,
    /// `&=`, bitwise, shifts) want it in v2.
    ///
    /// Measured on the binary of v2.0.33: a `Value::Float` (even `5.0`) and a
    /// numeric string with a decimal point or exponent (`"5.0"`, `"1e2"`) are
    /// refused with `"Expected an Integer but got a Float."` / `"Expected an
    /// Integer but got a String."`; a non-numeric value fails first with
    /// `"Expected a Number..."`.
    pub(crate) fn integer(&self, value: &Value, line: u32) -> Result<i64, RuntimeFailure> {
        self.the_whole_number(value, line, TypeName::Integer)
    }

    /// The value as a whole number with float truncation, the way `Array` and
    /// `Map` index/length/capacity parameters accept numbers in v2.
    ///
    /// Measured on the binary of v2.0.33: `a.Get(1.0)`, `a.Get(1.5)`,
    /// `a.Length := 2.5`, and `m.Capacity := 4.5` truncate toward zero rather
    /// than throwing `TypeError`.
    pub(crate) fn integer_truncating(&self, value: &Value, line: u32) -> Result<i64, RuntimeFailure> {
        if let Value::Int(number) = value {
            return Ok(*number);
        }
        let number = self.number(value, line)?;
        Ok(trunc(number) as i64)
    }

    /// The operand of a bitwise operator of the v1.
    ///
    /// Measured on the binary of v1.1.37.02 and read in
    /// `script_expression.cpp`: the bitwise operators take the whole number
    /// of a number (a float is truncated), and a text that holds a pure
    /// number is that number. A text that is not a number is not an
    /// operand, and the operator answers the empty text.
    pub(super) fn the_bitwise_operand_of_the_v1(&self, value: &Value) -> Option<i64> {
        match value {
            Value::Int(number) => Some(*number),
            Value::Float(number) => Some(crate::builtins::double_to_int64(*number)),
            Value::Text(text) => match crate::v1::the_number_of_a_text(text) {
                Some(Value::Int(number)) => Some(number),
                Some(Value::Float(number)) => Some(crate::builtins::double_to_int64(number)),
                _ => None,
            },
            _ => None,
        }
    }

    /// A binary bitwise operation of the v1.
    pub(super) fn the_bitwise_binary_of_the_v1(
        &self,
        left: &Value,
        right: &Value,
        op: BinaryOp,
    ) -> Value {
        let (Some(a), Some(b)) = (
            self.the_bitwise_operand_of_the_v1(left),
            self.the_bitwise_operand_of_the_v1(right),
        ) else {
            return Value::Text("".into());
        };
        Value::Int(match op {
            BinaryOp::BitwiseAnd => a & b,
            BinaryOp::BitwiseOr => a | b,
            BinaryOp::BitwiseXor => a ^ b,
            // The shift count of the machine is the low six bits: the
            // `1 << 64` of the v1 is the one of the zero shift, and the
            // `1 << -1` is the one of the shift of sixty-three.
            BinaryOp::ShiftLeft => a.wrapping_shl((b & 63) as u32),
            BinaryOp::ShiftRight => a.wrapping_shr((b & 63) as u32),
            BinaryOp::ShiftRightUnsigned => ((a as u64) >> ((b & 63) as u32)) as i64,
            _ => 0,
        })
    }

    /// The value as a whole number, and the name of the kind it wants.
    ///
    /// Measured on the binary of v2.0.33: `//` and binary bitwise operators
    /// require an integer (`wants = TypeName::Integer`) and reject floats
    /// (including `5.0`) and float-formatted strings (`"5.0"`, `"1e2"`), while
    /// unary `~` rejects floats and float strings with `wants = TypeName::Number`.
    pub(super) fn the_whole_number(
        &self,
        value: &Value,
        line: u32,
        wants: TypeName,
    ) -> Result<i64, RuntimeFailure> {
        match self.the_number_value(value, line)? {
            Value::Int(number) => Ok(number),
            _ => Err(RuntimeFailure::Detailed(
                RuntimeError {
                    message: expected_the_kind(wants, &self.the_type_of(value)),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: the_extra_of_the_value(value),
                },
            )),
        }
    }

    /// The place of an item, the way the index of an array wants it.
    ///
    /// v2 wants a number: a text that holds a number is a number, and a
    /// number with a point is taken as the whole one before it. A value
    /// that is not a number is not a place at all.
    pub(crate) fn the_place_of_an_item(&self, value: &Value) -> Option<i64> {
        value.to_number().map(|number| trunc(number) as i64)
    }

    /// The text of a value in a concatenation.
    ///
    /// v2 wants a text or a number: an object, an array and a function are
    /// refused, and the message names the kind of the value that arrived.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 does not
    /// refuse the object, and the text of it is the empty text -- the
    /// concatenation of an object and of "a" is "a".
    pub(super) fn the_text_of_the_concat(&self, value: &Value, line: u32) -> Result<String, RuntimeFailure> {
        match value {
            Value::Text(text) => Ok(text.to_string()),
            // The numbers of the v1 are formatted by the `SetFormat` when
            // they become a text.
            Value::Int(_) | Value::Float(_) => Ok(self.the_text_of(value)),
            Value::Object(_) if self.dialect.an_object_has_no_text() => Ok(String::new()),
            other => Err(RuntimeFailure::Detailed(
                RuntimeError {
                    message: expected_the_kind(TypeName::String, &self.the_type_of(other)),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: String::new(),
                },
            )),
        }
    }

    /// The number of a value in the v1, when it can be one.
    ///
    /// Measured on the binary of v1.1.37.02: the text that is
    /// written between quotes is a string, and it is never a number. The
    /// value of a variable is a number when it can be one: "5" is 5, and
    /// "0x10" is 16, and " 5 " is 5.
    pub(super) fn the_number_of_the_v1(&self, node: &Node, value: &Value) -> Option<Value> {
        match value {
            Value::Int(number) => Some(Value::Int(*number)),
            Value::Float(number) => Some(Value::Float(*number)),
            Value::Text(text) => {
                if self.the_node_is_a_quoted_text(node) {
                    return None;
                }
                crate::v1::the_number_of_a_text(text)
            }
            _ => None,
        }
    }

    /// Whether the node is a text that is written between quotes.
    ///
    /// Measured on the binary of v1.1.37.02: the text that is
    /// written between quotes is a string, and the arithmetic of the v1
    /// never turns it into a number: `"5" + 1` is "51".
    pub(super) fn the_node_is_a_quoted_text(&self, node: &Node) -> bool {
        match node {
            Node::Literal {
                value: LiteralValue::Text(_),
                ..
            } => true,
            Node::Group { items, .. } if items.len() == 1 => {
                self.the_node_is_a_quoted_text(&items[0])
            }
            _ => false,
        }
    }

    /// Whether the node is the bare text between quotes, with no group.
    pub(super) fn the_node_is_a_bare_quoted_text(&self, node: &Node) -> bool {
        matches!(
            node,
            Node::Literal {
                value: LiteralValue::Text(_),
                ..
            }
        )
    }

    /// The comparison of the v1.
    ///
    /// Measured on the binary of v1.1.37.02: the comparison is
    /// a number when both sides are numbers, and a text otherwise: "abc" > 1
    /// is true, and "abc" < 1 is false. The sense of the case says whether
    /// the letters of the texts are the same.
    pub(super) fn the_comparison_of_the_v1(
        &self,
        left_node: &Node,
        right_node: &Node,
        left: &Value,
        right: &Value,
        op: &BinaryOp,
    ) -> bool {
        let numbers = match (
            self.the_number_of_the_v1(left_node, left),
            self.the_number_of_the_v1(right_node, right),
        ) {
            (Some(left), Some(right)) => Some((
                left.to_number().unwrap_or(0.0),
                right.to_number().unwrap_or(0.0),
            )),
            _ => None,
        };
        self.the_order_of_the_v1(numbers, &left.to_text(), &right.to_text(), op)
    }

    /// The order of the v1: the numbers when both sides are numbers, and the
    /// texts otherwise.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// comparison is a number when both sides are numbers, and a text
    /// otherwise: "abc" > 1 is true, and "abc" < 1 is false. The sense of the
    /// case says whether the letters of the texts are the same.
    pub(crate) fn the_order_of_the_v1(
        &self,
        numbers: Option<(f64, f64)>,
        left: &str,
        right: &str,
        op: &BinaryOp,
    ) -> bool {
        match numbers {
            Some((left, right)) => match op {
                BinaryOp::Less => left < right,
                BinaryOp::Greater => left > right,
                BinaryOp::LessEqual => left <= right,
                BinaryOp::GreaterEqual => left >= right,
                _ => false,
            },
            // The texts are compared, and the sense of the case says whether
            // the letters of them are the same.
            None => {
                let order = the_order_of_the_texts(left, right, self.case_sense.the_method());
                match op {
                    BinaryOp::Less => order == core::cmp::Ordering::Less,
                    BinaryOp::Greater => order == core::cmp::Ordering::Greater,
                    BinaryOp::LessEqual => order != core::cmp::Ordering::Greater,
                    BinaryOp::GreaterEqual => order != core::cmp::Ordering::Less,
                    _ => false,
                }
            }
        }
    }

    /// Execute `call := value` (v1 assignment onto a call expression), routing
    /// parameterized COM calls (`d.Item("k") := v`) to `DISPATCH_PROPERTYPUT`
    /// and falling back to writing the default member (`DISPID_VALUE`).
    pub(super) fn write_assign_call(
        &mut self,
        call: &Node,
        op: AssignOp,
        value_node: &Node,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if op == AssignOp::Set
            && let Node::MethodCall {
                target,
                name,
                arguments,
                line: call_line,
            } = call
            && !arguments.is_empty()
        {
            let target_val = self.evaluate(target)?;
            if crate::classes::comvalue::the_object_of(&target_val).is_some() {
                let member = self.the_name_of_the_member(name, *call_line)?;
                let args = self.evaluate_all(arguments)?;
                let val = self.evaluate(value_node)?;
                let prev_com_quoted = if self.dialect.is_the_v1()
                    && !arguments.iter().any(|n| matches!(n, Node::Spread { .. }))
                {
                    let mut flags: Vec<bool> = arguments
                        .iter()
                        .map(|n| self.the_node_is_a_quoted_text(n))
                        .collect();
                    flags.push(self.the_node_is_a_quoted_text(value_node));
                    Some(core::mem::replace(&mut self.com_quoted_args, flags))
                } else {
                    None
                };
                let set_res = crate::classes::comvalue::set_property_with_params(
                    &member,
                    &args,
                    &target_val,
                    val.clone(),
                    self,
                    line,
                );
                if let Some(prev) = prev_com_quoted {
                    self.com_quoted_args = prev;
                }
                if let Some(Ok(())) = set_res {
                    return Ok(val);
                }
                let returned =
                    self.call_a_method_of_an_object(&target_val, &member, &args, *call_line)?;
                return self.the_default_member_is_written(&returned, op, val, line);
            }
        }
        let target = self.evaluate(call)?;
        let value = self.evaluate(value_node)?;
        self.the_default_member_is_written(&target, op, value, line)
    }

    /// The write of the default member of the object a call answers: the
    /// `Call(args) := value` of the v1. The object of the COM takes the
    /// write in its `DISPID_VALUE`; a value that is not one takes it
    /// nowhere, the way the v1 leaves it.
    pub(super) fn the_default_member_is_written(
        &mut self,
        target: &Value,
        _op: AssignOp,
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if let Some(object) = crate::classes::comvalue::the_object_of(target) {
            let com = crate::classes::comvalue::the_com_value_of(&value);
            self.desktop()
                .com_default_is_written(&object, com)
                .map_err(|reason| {
                    RuntimeFailure::Error(RuntimeError {
                        message: reason,
                        line,
                    })
                })?;
        }
        Ok(value)
    }

    /// The value of a variable of the v1 that has no value.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: a
    /// variable of the v1 that has no value is blank, and the variable
    /// that is named "0" is the exception: it holds the text "0". The
    /// `if 0 = 0` is true because of it, and the `0 := 9` turns the
    /// `if 0 = 0` into a false condition.
    pub(super) fn the_value_of_an_unset_variable(&self, name: &str) -> Value {
        if name == "0" {
            return Value::Text((String::from("0")).into());
        }
        Value::Text("".into())
    }

    /// The comparison of the legacy `if` of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02:
    ///
    /// - The right side of the comparison is the text of the rest of the
    ///   line, and the text goes through the legacy substitution: the
    ///   `if x = %y%` compares the value of `x` with the value of `y`.
    /// - The `=` and the `!=` ignore the case, and they are a number when
    ///   both sides are numbers: the `if x = 1` is true when the value of
    ///   `x` is the number 1, and the `if x = 01` is true as well.
    /// - The order compares the numbers when both sides are numbers, and the
    ///   texts otherwise.
    ///
    /// The legacy `if` has no strict comparison: the `==` of the v2 is the
    /// `=` of the legacy `if`, and the second equal sign is a part of the
    /// text.
    pub(super) fn the_comparison_of_a_legacy_if(
        &mut self,
        left: &Node,
        op: BinaryOp,
        text: &str,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let left_value = self.evaluate(left)?;
        // The text of the right side is the text of the script, and the
        // `%name%` of it is the value of the variable of that name.
        let right_text = self.the_substitution_of_the_v1(text, line)?;
        // The number of the right side: the text is a number when it can be
        // one, the way the value of a variable is.
        let right_number = crate::v1::the_number_of_a_text(&right_text);
        let left_number = self.the_number_of_the_v1(left, &left_value);
        let answer = match op {
            BinaryOp::Equal | BinaryOp::NotEqual => {
                // The equal sign of the legacy `if` follows the sense of the
                // case, and the not equal sign is its opposite.
                //
                // Measured on the binary of AutoHotkey v1.1.37.02 the equal sign of the legacy `if` is the
                // comparison of the sense of the case, and not the one of the
                // equal sign of an expression: the `if x = abc` is false when
                // the sense of the case is On and the value of `x` is "ABC".
                let method = self.case_sense.the_method();
                let same = match (left_number, right_number) {
                    (Some(one), Some(other)) => the_same_number(&one, &other),
                    _ => the_same_text(&left_value.to_text(), &right_text, method),
                };
                match op {
                    BinaryOp::Equal => same,
                    _ => !same,
                }
            }
            _ => {
                // The order of the v1.
                let numbers = match (left_number, right_number) {
                    (Some(one), Some(other)) => Some((
                        one.to_number().unwrap_or(0.0),
                        other.to_number().unwrap_or(0.0),
                    )),
                    _ => None,
                };
                self.the_order_of_the_v1(numbers, &left_value.to_text(), &right_text, &op)
            }
        };
        Ok(Value::Int(answer as i64))
    }

    /// The forms of the legacy `if` of the v1 that are not a comparison:
    /// the `between`, the `in` and the `contains`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02:
    ///
    /// - The `between` compares the numbers when the value and the two
    ///   bounds are numbers, and the texts otherwise. The bounds are in
    ///   the range: the `if x between 1 and 3` holds when the value of
    ///   `x` is 1.
    /// - The `in` compares the text of the value with the text of the
    ///   item, and the comparison is always a comparison of texts: the
    ///   "11" does not match the item "11.0".
    /// - The `contains` asks whether the text of the value has the text
    ///   of the item in it.
    /// - The texts of the form go through the legacy substitution, and
    ///   the sense of the case says whether the letters of them are the
    ///   same.
    pub(super) fn the_match_of_a_legacy_if(
        &mut self,
        left: &Node,
        form: LegacyForm,
        texts: &[String],
        negated: bool,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let left_value = self.evaluate(left)?;
        let text_of_the_value = left_value.to_text();
        // The texts of the form are the texts of the script, and the
        // `%name%` of them is the value of the variable of that name.
        // For `in`/`contains`, expanded `%var%` values split on unescaped
        // commas (`,,` becomes literal `,`) just like literal matchlists.
        let mut items = Vec::new();
        for text in texts {
            let expanded = self.the_substitution_of_the_v1(text, line)?;
            if matches!(form, LegacyForm::In | LegacyForm::Contains) && text.contains('%') {
                split_v1_matchlist(&expanded, &mut items);
            } else {
                items.push(expanded);
            }
        }
        let holds = match form {
            LegacyForm::Between => {
                let low = items.first().map(String::as_str).unwrap_or_default();
                let high = items.get(1).map(String::as_str).unwrap_or_default();
                // The numbers when the value and the two bounds are
                // numbers, and the texts otherwise.
                let numbers = match (
                    self.the_number_of_the_v1(left, &left_value),
                    crate::v1::the_number_of_a_text(low),
                    crate::v1::the_number_of_a_text(high),
                ) {
                    (Some(value), Some(low), Some(high)) => Some((
                        value.to_number().unwrap_or(0.0),
                        low.to_number().unwrap_or(0.0),
                        high.to_number().unwrap_or(0.0),
                    )),
                    _ => None,
                };
                match numbers {
                    Some((value, low, high)) => value >= low && value <= high,
                    None => {
                        // The order of the texts, and the bounds are in
                        // the range.
                        let method = self.case_sense.the_method();
                        let at_the_low = the_order_of_the_texts(&text_of_the_value, low, method);
                        let at_the_high = the_order_of_the_texts(&text_of_the_value, high, method);
                        at_the_low != core::cmp::Ordering::Less
                            && at_the_high != core::cmp::Ordering::Greater
                    }
                }
            }
            LegacyForm::In => {
                // The comparison of the texts follows the sense of the case.
                let method = self.case_sense.the_method();
                items
                    .iter()
                    .any(|item| the_same_text(&text_of_the_value, item, method))
            }
            LegacyForm::Contains => {
                let method = self.case_sense.the_method();
                items
                    .iter()
                    .any(|item| the_text_contains(&text_of_the_value, item, method))
            }
            LegacyForm::Is => {
                let kind = items.first().map(String::as_str).unwrap_or_default();
                crate::v1::the_value_is_of_the_type(
                    &text_of_the_value,
                    kind,
                    self.case_sense == CaseSense::Locale,
                )
            }
        };
        Ok(Value::Int(if negated { !holds } else { holds } as i64))
    }

    /// The amount of a shift: a whole number between zero and sixty-three.
    ///
    /// Measured on the binaries of v2.0.33 and v2.1-alpha.40: an out-of-range
    /// shift count (`< 0` or `>= 64`) throws `Error: Error evaluating expression.`.
    pub(super) fn shift(&self, value: &Value, line: u32) -> Result<u32, RuntimeFailure> {
        let count = self.integer(value, line)?;
        if !(0..64).contains(&count) {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Error evaluating expression.".into(),
                line,
            }));
        }
        Ok(count as u32)
    }

    /// Exact 64-bit integer-preserving numeric comparison (`<`, `>`, `<=`, `>=`)
    /// shared by the AST evaluator and the fast-loop VM so `9007199254740993 > "9007199254740992"`
    /// never suffers 53-bit `f64` precision loss (measured on v2.0.33 and v2.1-alpha.40).
    pub(super) fn compare_ordered(
        &self,
        left: &Value,
        right: &Value,
        op: BinaryOp,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let a = self.the_number_value(left, line)?;
        let b = self.the_number_value(right, line)?;
        let holds = match (&a, &b) {
            (Value::Int(x), Value::Int(y)) => match op {
                BinaryOp::Less => x < y,
                BinaryOp::Greater => x > y,
                BinaryOp::LessEqual => x <= y,
                BinaryOp::GreaterEqual => x >= y,
                _ => false,
            },
            _ => {
                let x = a.to_number().unwrap_or(0.0);
                let y = b.to_number().unwrap_or(0.0);
                match op {
                    BinaryOp::Less => x < y,
                    BinaryOp::Greater => x > y,
                    BinaryOp::LessEqual => x <= y,
                    BinaryOp::GreaterEqual => x >= y,
                    _ => false,
                }
            }
        };
        Ok(Value::Int(holds as i64))
    }

    /// Exact v2/v2.1 exponentiation (`**`) shared by the AST evaluator and the
    /// fast-loop VM (measured on v2.0.33 and v2.1-alpha.40):
    /// - `0 ** 0` (int or float) -> `Error: Error evaluating expression.`
    /// - `0 ** negative` (int or float) -> `ZeroDivisionError: Divide by zero.`
    /// - `negative ** non-integer` -> `Error: Error evaluating expression.`
    /// - `Int ** (Int >= 0)` -> wrapping 64-bit integer exponentiation (`O(log exp)`).
    /// - Otherwise -> IEEE-754 `f64` `powf`.
    pub(super) fn eval_v2_power(
        &self,
        left: &Value,
        right: &Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let a = self.the_number_value(left, line)?;
        let b = self.the_number_value(right, line)?;
        let af = a.to_number().unwrap_or(0.0);
        let bf = b.to_number().unwrap_or(0.0);
        if af == 0.0 {
            if bf == 0.0 {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Error evaluating expression.".into(),
                    line,
                }));
            }
            if bf < 0.0 {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Divide by zero.".into(),
                    line,
                }));
            }
        }
        if af < 0.0 && fract(bf) != 0.0 {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Error evaluating expression.".into(),
                line,
            }));
        }
        if let (Value::Int(base), Value::Int(exponent)) = (&a, &b)
            && *exponent >= 0
        {
            let mut result: i64 = 1;
            let mut factor: i64 = *base;
            let mut exp: u64 = *exponent as u64;
            while exp > 0 {
                if (exp & 1) != 0 {
                    result = result.wrapping_mul(factor);
                }
                exp >>= 1;
                if exp > 0 {
                    factor = factor.wrapping_mul(factor);
                }
            }
            return Ok(Value::Int(result));
        }
        Ok(Value::Float(powf(af, bf)))
    }

    /// `x++`, `x--`, `++x`, `--x`.
    ///
    /// The operator after the name answers the value the variable had
    /// before; the one before it answers the value it has now.
    pub(super) fn increment(
        &mut self,
        op: UnaryOp,
        operand: &Node,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let step = match op {
            UnaryOp::PreIncrement | UnaryOp::PostIncrement => 1,
            _ => -1,
        };
        match operand {
            Node::Var { name, .. } => {
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 does not let a script write a built-in
                // variable, and the increment of one changes nothing: the
                // value is the empty text, and the built-in keeps the value
                // that it had.
                if self
                    .dialect
                    .the_increment_of_a_built_in_variable_changes_nothing(name)
                {
                    return Ok(Value::Text("".into()));
                }
                let current = match self.lookup(name) {
                    Some(current) => current,
                    // Measured on the binary of AutoHotkey v1.1.37.02 the increment of a variable of the v1 that
                    // has no value is the increment of the blank: the `0++`
                    // writes the variable "0" with the value 1.
                    None if self.dialect.policy().runtime.unset_is_blank => {
                        self.the_value_of_an_unset_variable(name)
                    }
                    None => return Err(self.the_unassigned_failure(name, line)),
                };
                if self.dialect.is_the_v1() {
                    // Measured on the binary of v1.1.37.02 and read in
                    // `script_expression.cpp` (`SYM_PRE_INCREMENT` and the
                    // company): a variable that is not a pure number is
                    // made blank and the result is the empty text; a pure
                    // whole number adds one as a whole number and a pure
                    // float as a float, and the post operator answers the
                    // number that the variable held (a float is formatted
                    // with the six digits of the v1).
                    let number = match &current {
                        Value::Int(number) => Some(Value::Int(*number)),
                        Value::Float(number) => Some(Value::Float(*number)),
                        Value::Text(text) => crate::v1::the_number_of_a_text(text),
                        _ => None,
                    };
                    let Some(number) = number else {
                        self.assign(name, Value::Text("".into()));
                        return Ok(Value::Text("".into()));
                    };
                    let (old, updated) = match number {
                        Value::Int(number) => {
                            (Value::Int(number), Value::Int(number.wrapping_add(step)))
                        }
                        Value::Float(number) => (
                            Value::Float(number),
                            Value::Float(number + step as f64),
                        ),
                        other => (other.clone(), other),
                    };
                    let stored = self.the_value_kept_by_a_variable(updated);
                    self.assign(name, stored.clone());
                    return Ok(match op {
                        UnaryOp::PreIncrement | UnaryOp::PreDecrement => stored,
                        _ => old,
                    });
                }
                let stored = self.the_number_after(&current, step, line)?;
                let stored = self.the_value_kept_by_a_variable(stored);
                self.assign(name, stored.clone());
                Ok(match op {
                    UnaryOp::PreIncrement | UnaryOp::PreDecrement => stored,
                    _ => current,
                })
            }
            // Measured on the binary of v2.0.19: the increment
            // of a property and of an item writes to them.
            Node::Property {
                target,
                name,
                line: property_line,
            } => {
                let target_value = self.evaluate(target)?;
                if self.dialect.policy().parser.the_chain_may_be_skipped
                    && matches!(target_value, Value::Unset | Value::Skipped)
                {
                    return Ok(Value::Unset);
                }
                let name = self.the_name_of_the_member(name, *property_line)?;
                let current = self.read_property(&target_value, &name, *property_line)?;
                let stored = self.the_number_after(&current, step, *property_line)?;
                // Measured on the binary of v2.0.19: the object
                // that holds the property is read once -- `a.b.c.d++` calls the
                // getter of `c` one time -- and the write goes to the value that
                // was read, and not through the expression again.
                self.write_property(&target_value, &name, stored.clone(), *property_line)?;
                Ok(match op {
                    UnaryOp::PreIncrement | UnaryOp::PreDecrement => stored,
                    _ => current,
                })
            }
            Node::Index {
                target,
                index,
                also,
                line: item_line,
            } => {
                let target_value = self.evaluate(target)?;
                let keys = self.the_keys_of_an_index(index, also)?;
                let current = self.index_a_value(&target_value, &keys, *item_line)?;
                let stored = self.the_number_after(&current, step, *item_line)?;
                self.set_item(
                    &target_value,
                    &keys,
                    AssignOp::Set,
                    stored.clone(),
                    *item_line,
                )?;
                Ok(match op {
                    UnaryOp::PreIncrement | UnaryOp::PreDecrement => stored,
                    _ => current,
                })
            }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the increment of a literal of the v1 is the empty text: the
            // `x := 5++` is a script that runs, and the value of the
            // expression is the empty text.
            Node::Literal { .. } if self.dialect.the_increment_of_a_literal_is_blank() => {
                Ok(Value::Text("".into()))
            }
            // Measured on the binary of v2.0.19: the increment
            // of a name that the script builds writes the variable the name
            // points at -- `y%x%++` answers the old value and stores the new
            // one -- and a name that has no variable is the unset one.
            Node::DynamicName {
                pieces,
                line: name_line,
            } => {
                if !self.dialect.is_the_v1()
                    && pieces.len() == 1
                    && let crate::ast::DynamicPiece::Value(piece) = &pieces[0]
                {
                    let val = self.evaluate(piece)?;
                    if let Value::Reference(ref reference) = val {
                        let current = match self.read_reference(reference) {
                            Some(Value::Unset | Value::Skipped) | None => {
                                return Err(RuntimeFailure::Detailed(
                                    RuntimeError {
                                        message: "This variable has not been assigned a value."
                                            .to_string(),
                                        line,
                                    },
                                    Detail {
                                        what: String::new(),
                                        extra: reference.name.clone(),
                                    },
                                ));
                            }
                            Some(v) => v,
                        };
                        let stored = self.the_number_after(&current, step, line)?;
                        self.write_reference(&val, stored.clone());
                        return Ok(match op {
                            UnaryOp::PreIncrement | UnaryOp::PreDecrement => stored,
                            _ => current,
                        });
                    }
                    let name = self.the_name_of_a_single_value(&val, *name_line)?;
                    let current = match self.the_variable_of_the_name(&name, *name_line)? {
                        Some(current) => current,
                        None if self.dialect.policy().runtime.unset_is_blank => {
                            self.the_value_of_an_unset_variable(&name)
                        }
                        None => return Err(self.the_unassigned_failure(&name, line)),
                    };
                    let stored = self.the_number_after(&current, step, line)?;
                    self.write_a_dynamic_name(&name, AssignOp::Set, stored.clone(), line)?;
                    return Ok(match op {
                        UnaryOp::PreIncrement | UnaryOp::PreDecrement => stored,
                        _ => current,
                    });
                }
                let name = self.the_name_of_the_pieces(pieces, *name_line)?;
                let current = match self.the_variable_of_the_name(&name, *name_line)? {
                    Some(current) => current,
                    None if self.dialect.policy().runtime.unset_is_blank => {
                        self.the_value_of_an_unset_variable(&name)
                    }
                    None => return Err(self.the_unassigned_failure(&name, line)),
                };
                let stored = self.the_number_after(&current, step, line)?;
                self.write_a_dynamic_name(&name, AssignOp::Set, stored.clone(), line)?;
                Ok(match op {
                    UnaryOp::PreIncrement | UnaryOp::PreDecrement => stored,
                    _ => current,
                })
            }
            _ => Err(RuntimeFailure::Error(RuntimeError {
                message: "the operator needs a variable to work on".into(),
                line,
            })),
        }
    }

    /// The value that comes after the increment of a value.
    pub(super) fn the_number_after(
        &mut self,
        current: &Value,
        step: i64,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the binary of v1.1.37.02: the value of
        // the v1 is a number when it can be one -- the "5" is 5 -- and the
        // whole number stays a whole number: the `x++` of the "5" is 6.
        //
        // Measured on the binary of v1.1.37.02: the increment
        // reads the value that is there as a number, the way the operators
        // that write a variable read it: the text that is not a number is the
        // number zero, and the `a++` of the "abc" is one, and the `a++` of a
        // variable that has no value is one too.
        if self.dialect.a_value_that_is_not_a_number_is_blank() {
            return Ok(match self.the_number_of_a_value_of_the_v1(current) {
                Value::Int(number) => Value::Int(number.wrapping_add(step)),
                Value::Float(number) => Value::Float(number + step as f64),
                other => other,
            });
        }
        Ok(match current {
            Value::Int(number) => Value::Int(number.wrapping_add(step)),
            other => Value::Float(self.number(other, line)? + step as f64),
        })
    }

    /// Direct fast path for v2 `NumGet(Source [, Offset], Type)` when `NumGet`
    /// is unshadowed and `Type` is a literal string (eliminating per-call
    /// `String` allocation for `"UInt"` and redundant table lookups in `call()`).
    pub(super) fn eval_num_get_fast(
        &mut self,
        arguments: &[Node],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        let type_node = if arguments.len() == 3 {
            &arguments[2]
        } else {
            &arguments[1]
        };
        let Node::Literal {
            value: LiteralValue::Text(type_text),
            ..
        } = type_node
        else {
            return None;
        };
        let kind = crate::classes::buffer::number_type(type_text)?;
        if arguments
            .iter()
            .any(|arg| matches!(arg, Node::Spread { .. } | Node::Empty { .. }))
        {
            return None;
        }
        let source = match &arguments[0] {
            Node::Var { name, .. } if !name.eq_ignore_ascii_case("unset") => {
                match self.lookup(name) {
                    Some(v @ Value::Int(_)) => v,
                    Some(v @ Value::Object(_)) if self.classes.is_empty() => v,
                    _ => match self.evaluate(&arguments[0]) {
                        Ok(v) => v,
                        Err(e) => return Some(Err(e)),
                    },
                }
            }
            other => match self.evaluate(other) {
                Ok(v) => v,
                Err(e) => return Some(Err(e)),
            },
        };
        let offset = if arguments.len() == 3 {
            match &arguments[1] {
                Node::Literal {
                    value: LiteralValue::Integer(n),
                    ..
                } => *n,
                other => match self.evaluate(other) {
                    Ok(Value::Int(n)) => n,
                    Ok(Value::Float(n)) => n as i64,
                    Ok(_) => return None,
                    Err(e) => return Some(Err(e)),
                },
            }
        } else {
            0
        };
        match &source {
            Value::Int(address) => {
                crate::classes::buffer::read_number_at_address(*address, offset, kind, line)
                    .map(|r| r.map_err(|f| crate::classes::named(f, "NumGet")))
            }
            Value::Object(_) => Some(
                crate::classes::buffer::read_number(&source, offset, kind, line)
                    .map_err(|f| crate::classes::named(f, "NumGet")),
            ),
            _ => None,
        }
    }

}

/// Split an expanded v1 `If var in/contains %list%` value on single commas
/// while unescaping `,,` to a literal `,`.
fn split_v1_matchlist(input: &str, out: &mut Vec<String>) {
    let mut current = String::new();
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == ',' {
            if chars.peek() == Some(&',') {
                chars.next();
                current.push(',');
            } else {
                out.push(core::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    out.push(current);
}

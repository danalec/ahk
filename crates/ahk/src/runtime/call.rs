use super::*;

pub(super) fn target_contains_maybe(node: &Node) -> bool {
    match node {
        Node::Maybe { .. } => true,
        Node::Property { target, .. } | Node::Index { target, .. } => {
            target_contains_maybe(target)
        }
        _ => false,
    }
}

impl<'a> Runtime<'a> {
    // -- calls ----------------------------------------------------------------------

    /// Call a function: the one the script defined, or one of the builtins.
    pub(super) fn call(&mut self, name: &str, arguments: &[Node], line: u32) -> Result<Value, RuntimeFailure> {
        // The first call or read of a name of a module runs the statements at
        // the top of its file, once, before the name is used.
        if let Some((prefix, rest)) = name.split_once('.')
            && let Some(actual) = self.the_module_of(prefix)
        {
            if !actual.eq_ignore_ascii_case(prefix) {
                let rewritten = format!("{actual}.{rest}");
                return self.call(&rewritten, arguments, line);
            }
            self.execute_the_module(&actual);
            let qualified_key = format!("{actual}.{rest}").to_lowercase();
            if !self.functions.contains_key(&qualified_key)
                && let Some(target) = self.lookup_variable(prefix)
            {
                let is_module =
                    matches!(&target, Value::Object(o) if o.borrow().class == "module");
                if !is_module {
                    let target_node = Node::Var {
                        name: prefix.to_string(),
                        line,
                    };
                    return self.call_the_method_of_a_target(&target_node, rest, arguments, line);
                }
            }
        }
        let key = the_borrowed_key(name);
        // In v2, a local variable of the current function (explicit `local`,
        // implicitly local via assignment in an assume-local function, or a
        // parameter/local bound in the current scope) shadows global functions,
        // built-ins, and classes.
        if !self.dialect.is_the_v1() {
            let local_shadows = self.is_local_binding(&key)
                || self
                    .scopes
                    .last()
                    .is_some_and(|scope| scope.borrow().contains_key(&key));
            if local_shadows {
                let Some(value) = self.lookup_variable_key(&key) else {
                    return Err(self.the_unassigned_failure(name, line));
                };
                if let Value::Object(object) = &value {
                    let mut method_ref: Option<(String, String, bool)> = None;
                    let mut held_fn: Option<Rc<Function>> = None;
                    {
                        let borrowed = object.borrow();
                        if matches!(borrowed.class.as_str(), "func" | "closure") {
                            if let (Some(class), Some(method)) = (
                                borrowed.value_of(METHOD_CLASS),
                                borrowed.value_of(METHOD_NAME),
                            ) {
                                method_ref = Some((
                                    class.to_text(),
                                    method.to_text(),
                                    borrowed.value_of(METHOD_IS_STATIC).is_some(),
                                ));
                            } else if let Some(closure) = borrowed.value_of(CLOSURE) {
                                let text = closure.to_text();
                                let ckey = the_borrowed_key(&text);
                                held_fn = self.functions.get(&*ckey).cloned();
                            } else if let Some(fn_name) = borrowed.value_of("name") {
                                let text = fn_name.to_text();
                                let fkey = the_borrowed_key(&text);
                                held_fn = self.functions.get(&*fkey).cloned();
                            }
                        }
                    }
                    if let Some((class, method, is_static)) = method_ref {
                        let values = self.evaluate_all(arguments)?;
                        return self.call_a_method_reference(&class, &method, is_static, false, &values, line);
                    }
                    if let Some(function) = held_fn {
                        return self.call_function(&function, arguments, line, Route::ThroughValue);
                    }
                }
                return self.call_the_value_of(value, arguments, line);
            }
        }
        if let Some(module) = self.the_module_being_executed.as_deref()
            && !key.contains('.')
            && let Some(function) = self.functions.get(&format!("{module}.{}", &*key)).cloned()
        {
            return self.call_function(&function, arguments, line, Route::Written);
        }
        if !self.functions.is_empty()
            && let Some(function) = self.functions.get(&*key).cloned() {
                return self.call_function(&function, arguments, line, Route::Written);
            }
        // The name of a class makes an object. The class types of the
        // runtime are classes too: the script cannot extend one, but it
        // can make one.
        //
        // The v1 has no class types: the name `Func` of it is a function,
        // and not a class. Measured on the binary of v1.1.37.02.
        if (!self.classes.is_empty() && self.classes.contains_key(&*key))
            || self.dialect.carries_the_class_of_the_runtime(&key)
            || self.dialect.carries_the_class_of_the_extension(name)
            || (self.dialect.policy().parser.the_struct_keyword_is_known
                && crate::structs::is_a_struct_class_name(name))
        {
            return self.construct(name, arguments, line);
        }
        // Look up the variable once instead of repeating the scope walk for
        // method references, closures, and callable objects.
        let from_the_script = self.lookup_variable(name);
        if let Some(Value::Object(object)) = &from_the_script {
            let mut method_ref: Option<(String, String, bool)> = None;
            let mut held_fn: Option<Rc<Function>> = None;
            {
                let borrowed = object.borrow();
                if matches!(borrowed.class.as_str(), "func" | "closure") {
                    if let (Some(class), Some(method)) = (
                        borrowed.value_of(METHOD_CLASS),
                        borrowed.value_of(METHOD_NAME),
                    ) {
                        method_ref = Some((
                            class.to_text(),
                            method.to_text(),
                            borrowed.value_of(METHOD_IS_STATIC).is_some(),
                        ));
                    } else if let Some(closure) = borrowed.value_of(CLOSURE) {
                        let text = closure.to_text();
                        let ckey = the_borrowed_key(&text);
                        held_fn = self.functions.get(&*ckey).cloned();
                    } else if let Some(fn_name) = borrowed.value_of("name") {
                        let text = fn_name.to_text();
                        let fkey = the_borrowed_key(&text);
                        held_fn = self.functions.get(&*fkey).cloned();
                    }
                }
            }
            // A method of a class of the script that is held in a variable
            // is called through the reference to it: the first argument of
            // the call is `this`.
            if let Some((class, method, is_static)) = method_ref {
                let values = self.evaluate_all(arguments)?;
                return self.call_a_method_reference(&class, &method, is_static, false, &values, line);
            }
            // A function that is held in a variable is called through it.
            if let Some(function) = held_fn {
                return self.call_function(&function, arguments, line, Route::ThroughValue);
            }
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 takes the name of a built-in as the name of a variable, and the
        // call still goes to the built-in: `Abs := 5` and then `Abs(3)`
        // answers 3.
        if self.dialect.the_call_of_a_built_in_wins_over_the_variable()
            && self.builtin(name).is_some()
        {
            return self.call_a_builtin_by_name(name, arguments, line);
        }
        // The v2.1 `HotIf` is a function, and its name is also the bare form
        // of the `A_HotIf` variable. A call of the name reaches the function
        // and not the value of the variable.
        if self.dialect.policy().parser.the_struct_keyword_is_known && name.eq_ignore_ascii_case("hotif") {
            return self.call_a_builtin_by_name(name, arguments, line);
        }
        // The value of the name is what the call asks for: a variable of
        // the script, or a built-in variable of the dialect.
        let value = match from_the_script {
            Some(value) => Some(Ok(value)),
            None => self.the_built_in_variable(name),
        };
        // An object that is called is asked through its `Call` method:
        // v2 does not ask the `__Call` of the class when the object
        // itself is called.
        if let Some(value) = value {
            let value = value.map_err(|error| {
                RuntimeFailure::Error(RuntimeError {
                    message: error.message,
                    line,
                })
            })?;
            return self.call_the_value_of(value, arguments, line);
        }
        // A built-in whose `Call` a script rewrote (`DefineProp("Call",
        // {Call: ...})`, as a script themes the MsgBox) is called by the
        // rewrite: `MsgBox(...)` is `MsgBox.Call(...)` in v2. Only check when
        // the built-in value object has actually been materialized.
        let kept_builtin = {
            let kept = self.builtin_values.borrow();
            if kept.is_empty() {
                None
            } else {
                kept.get(&*key).cloned()
            }
        };
        if let Some(value) = kept_builtin
            && self.the_call_of_the_descriptor(&value, "Call").is_some() {
            return self.call_the_value_of(value, arguments, line);
        }
        // AHK_H resource library auto-include (`LIB\<NAME>.AHK` when `#UseStdLib`
        // is enabled, only for unresolved names that are not built-in functions,
        // checked before `WinApi` so library overrides take precedence).
        if self.dialect.policy().runtime.is_the_h
            && self.use_std_lib
            && self
                .the_builtin_of_the_kind(name, crate::builtins::BuiltinKind::Function)
                .is_none()
            && let Some(found) = self.the_function_of_the_resource_lib(name, line)
        {
            let function = found?;
            return self.call_function(&function, arguments, line, Route::Written);
        }
        // The `WinApi` of the AHK_H: a name that is neither a function nor
        // a variable is a function of the machine when the table has it.
        // The function of the script that calls it is written now and
        // stays with the functions, so the next call of the name is found
        // at the top of this function.
        if self.dialect.policy().runtime.carries_the_native_calls
            && let Some(found) = self.the_function_of_the_winapi(name, line)
        {
            let function = found?;
            return self.call_function(&function, arguments, line, Route::Written);
        }
        self.call_a_builtin_by_name(name, arguments, line)
    }

    /// The value of the reference of a variable that a call of a `DynaCall`
    /// writes.
    pub(super) fn the_alias_of_a_variable(&self, name: &str) -> Value {
        let scope = self.the_scope_of(name);
        Value::Reference(Box::new(Reference {
            name: name.to_string(),
            scope,
            alias: true,
            owner: self.the_owner_of_the_static(name),
            scope_cell: self.scope_cell_of(scope),
            prop_ref: None,
        }))
    }

    /// The refusal of a name of a method of a `DynaCall` that is no type of
    /// the answer, with the `What` of the line that runs.
    ///
    /// Measured on the binary of the v1-H: the refusal is raised with
    /// `ScriptError`, and the exception has no `What` of its own -- it is
    /// the name of the action of the line
    /// (`source/script.cpp:18640-18647`). The fork raises it out of the
    /// condition of an `if` and of a `while`, where the v1 does not report
    /// the failure of a condition, and a `catch` takes it there.
    ///
    /// Only the refusal is `Detailed`: the failure of the call of the
    /// library itself is an `Error`, and it keeps the condition of an `if`
    /// unreported.
    pub(super) fn the_refusal_of_a_name_that_is_no_type(
        &mut self,
        failure: RuntimeFailure,
    ) -> RuntimeFailure {
        match failure {
            RuntimeFailure::Detailed(error, mut detail) => {
                self.the_refusal_of_a_native_name = true;
                detail.what = self.the_action_of_the_line.to_string();
                RuntimeFailure::Detailed(error, detail)
            }
            other => other,
        }
    }

    /// The call of a method of an object of a `DynaCall` with the arguments
    /// of the script, which are not read yet, after the arguments that
    /// `ObjBindMethod` bound.
    ///
    /// The name is read the way the dialect reads it
    /// (`crate::h::dynacall::the_native_of_a_method`), and a bare variable
    /// in the place of a parameter that writes a variable is the reference
    /// of the variable, so that the call writes it.
    pub(super) fn the_call_of_a_method_of_a_dynacall(
        &mut self,
        method: &str,
        target: &Value,
        prefix: &[Value],
        arguments: &[Node],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        if !self.dialect.policy().runtime.carries_the_native_calls {
            return None;
        }
        let (native, name) =
            match crate::h::dynacall::the_native_of_a_method(method, target, self, line)? {
                Ok(read) => read,
                Err(failure) => {
                    return Some(Err(self.the_refusal_of_a_name_that_is_no_type(failure)));
                }
            };
        // The places of the call that are not in the nodes: the name of the
        // method, when the dialect reads it as the first argument, and the
        // arguments that were bound. The variable that takes the answer of
        // a parameter is then the argument that comes after the one that
        // gives the value.
        let the_name_is_an_argument = name.is_some();
        let before = usize::from(the_name_is_an_argument) + prefix.len();
        let mut values = Vec::with_capacity(arguments.len() + before);
        if let Some(name) = name {
            values.push(name);
        }
        values.extend_from_slice(prefix);
        let first_node = values.len();
        match self.the_arguments_of_a_native_call(
            &native,
            arguments,
            before,
            the_name_is_an_argument,
            line,
        ) {
            Ok(rest) => values.extend(rest),
            Err(failure) => return Some(Err(failure)),
        }
        // Under the h2 the place of a parameter that writes one may be the
        // name or one of the arguments that were bound: its room starts
        // with the value of that argument, and what the call leaves there
        // goes into the variable of the argument that comes after it.
        // Measured on the binary of the v2-H: `ObjBindMethod(g, "Int", h)`
        // followed by `b(code)` answers `0` and `code` is `4294967295`.
        if the_name_is_an_argument {
            for place in native.the_output_places() {
                if place >= first_node || place + 1 < first_node {
                    continue;
                }
                let Some(Node::Var { name, .. }) = arguments.get(place + 1 - first_node) else {
                    continue;
                };
                let reference = self.the_alias_of_a_variable(name);
                let value = values[place].clone();
                self.write_reference(&reference, value);
                values[place] = reference;
            }
        }
        Some(native.call(self, &values, line).map_err(RuntimeFailure::Error))
    }

    /// The call of the method of an object of a `DynaCall` that a value of
    /// the class `BoundFunc` carries.
    ///
    /// Measured on the binaries of the releases: the fork binds the method
    /// with `ObjBindMethod` and calls the bound value through the same
    /// `Invoke` (`source/script_object_bif.cpp:1816-1832` and
    /// `source/script_object.cpp:2003-2033`), so the name is read the way a
    /// method call reads it and a bare variable in the place of a parameter
    /// that writes one is written: under the v1-H
    /// `ObjBindMethod(g, "Int").Call(h, code)` answers `1` and `code` is
    /// `259`. The call of the name that holds the value is refused at the
    /// load under the v1-H, and it is the call of the bound method under the
    /// v2-H, where the name is the first argument.
    pub(super) fn the_call_of_a_bound_method_of_a_dynacall(
        &mut self,
        bound: &Value,
        arguments: &[Node],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        if !self.dialect.policy().runtime.carries_the_native_calls {
            return None;
        }
        let Value::Object(object) = bound else {
            return None;
        };
        let (target, name, prefix) = {
            let borrowed = object.borrow();
            if borrowed.class != "boundfunc" {
                return None;
            }
            let prefix = match borrowed.value_of(BOUND_ARGS) {
                Some(Value::List(args)) => args,
                _ => Vec::new(),
            };
            (
                borrowed.value_of(BOUND)?.clone(),
                borrowed.value_of(BOUND_TARGET)?.clone(),
                prefix,
            )
        };
        let Value::Text(name) = name else {
            return None;
        };
        self.the_call_of_a_method_of_a_dynacall(&name, &target, &prefix, arguments, line)
    }

    /// The call of an object of a `DynaCall` that one pair of brackets makes:
    /// the keys are the arguments of the call.
    ///
    /// Measured on the binaries of the releases: `f[6, 7, 2]` is
    /// `MulDiv(6, 7, 2)` under both gates -- the keys of one pair of brackets
    /// are one call, and not a chain -- and a bare variable in the place of a
    /// parameter that writes one is written: `getexit[h, code]` answers `1`
    /// and `code` is `259`. The keys are read before the target, the way the
    /// index of any value is read, and the reference is built from the node
    /// of the key. A text key is the number at its start under the h1 alone
    /// (the v1-H answers `abs(6)` for `m["6"]` and `abs(0)` for `m["Int"]`,
    /// with `m := DynaCall("msvcrt\abs", "i")`); under the h2 the v2-H passes
    /// the address of the text, as it does for an argument of a call, and the
    /// key goes through the reading of an argument here.
    pub(super) fn the_call_of_the_index_of_a_dynacall(
        &mut self,
        target: &Value,
        index: &Node,
        also: &[Node],
        keys: &[Value],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        if !self.dialect.policy().runtime.carries_the_native_calls {
            return None;
        }
        let native = crate::h::dynacall::of_the_object(target)?;
        let outputs = native.the_output_places();
        let the_h1 = self.dialect.policy().runtime.the_name_of_a_method_is_the_type_of_the_answer;
        let mut values = Vec::with_capacity(keys.len());
        for (place, key) in keys.iter().enumerate() {
            let node = if place == 0 { Some(index) } else { also.get(place - 1) };
            if outputs.contains(&place)
                && let Some(Node::Var { name, .. }) = node
            {
                values.push(self.the_alias_of_a_variable(name));
                continue;
            }
            let value = if the_h1 {
                crate::h::dynacall::the_value_of_a_key(&native, place, key)
            } else {
                key.clone()
            };
            values.push(value);
        }
        Some(native.call(self, &values, line).map_err(RuntimeFailure::Error))
    }

    /// The arguments of a call of a `DynaCall` object of the AHK_H.
    ///
    /// `before` is the number of places of the call that are not in the
    /// nodes: the name of the method, when the call is `Msg.NewText(...)`.
    /// A bare variable in the place of a parameter that writes a variable
    /// is the reference of the variable, and the call writes it.
    ///
    /// `the_next_holds_the_reference` says that the variable a parameter
    /// that writes one is written to is the argument that comes **after** the
    /// one that gives the value, and that the room of the parameter starts
    /// with that value: measured on the binary of the v2-H, where the name of
    /// the method is the first argument of the call, `g.Int(a, b)` leaves
    /// `a` alone and writes into `b` -- `g.Int(12345, code)` answers `0` and
    /// `code` is `12345` -- and a `&b` in that place is refused with "This
    /// value of type \"VarRef\" has no property named \"Ptr\".".
    ///
    /// An argument that is not there keeps its place and gives no value:
    /// the parameter of the function takes its default, or the value the
    /// page gives to a parameter that is left out.
    pub(super) fn the_arguments_of_a_native_call(
        &mut self,
        native: &crate::h::native::TheNative,
        arguments: &[Node],
        before: usize,
        the_next_holds_the_reference: bool,
        line: u32,
    ) -> Result<Vec<Value>, RuntimeFailure> {
        let outputs = native.the_output_places();
        // Every value is read before a variable is written: the variable
        // that takes the answer of a parameter may be the one that gives
        // the value of another.
        let mut values = Vec::with_capacity(arguments.len());
        for argument in arguments {
            if matches!(argument, Node::Empty { .. }) {
                values.push(Value::Unset);
                continue;
            }
            values.push(self.evaluate(argument)?);
        }
        for (index, argument) in arguments.iter().enumerate() {
            if !outputs.contains(&(index + before)) {
                continue;
            }
            if the_next_holds_the_reference {
                match arguments.get(index + 1) {
                    Some(Node::Var { name, .. }) => {
                        let reference = self.the_alias_of_a_variable(name);
                        // The room of the parameter starts with the value of
                        // the argument of its place, and what the call leaves
                        // there goes into the variable of the next argument.
                        let value = match &values[index] {
                            Value::Reference(held) => self
                                .read_reference(held)
                                .unwrap_or_else(|| Value::Text("".into())),
                            other => other.clone(),
                        };
                        self.write_reference(&reference, value);
                        values[index] = reference;
                    }
                    Some(Node::VarRef { .. })
                    | Some(Node::Unary {
                        op: UnaryOp::Address,
                        ..
                    }) => {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message:
                                "This value of type \"VarRef\" has no property named \"Ptr\"."
                                    .to_string(),
                            line,
                        }));
                    }
                    _ => {}
                }
                continue;
            }
            if let Node::Var { name, .. } = argument {
                values[index] = self.the_alias_of_a_variable(name);
            }
        }
        Ok(values)
    }

    /// The function of the `WinApi` of the AHK_H: the row of the table
    /// for the name, written as a function of the script whose body is one
    /// call of `DllCall`.
    ///
    /// `None` when the table has no such name. The function is kept with
    /// the functions of the script: the name is not looked for in the
    /// table again.
    pub(super) fn the_function_of_the_winapi(
        &mut self,
        name: &str,
        line: u32,
    ) -> Option<Result<Rc<Function>, RuntimeError>> {
        let (dll, function, letters) = crate::h::winapi::the_row_of(name)?;
        let made = match crate::h::native::the_function_of_the_winapi(name, dll, function, letters, line) {
            Ok(node) => node,
            Err(message) => {
                return Some(Err(RuntimeError {
                    message: format!("WinApi: {message}"),
                    line,
                }));
            }
        };
        let Node::FunctionDef(fd) = made else {
            unreachable!("the row makes a function")
        };
        let crate::ast::FunctionDefNode {
            name: spelled,
            parameters,
            body,
            declarations,
            is_macro,
            ..
        } = *fd;
        let kept = Function::new(
            spelled.as_str(),
            parameters,
            body,
            declarations,
            Vec::new(),
            None,
            Vec::new(),
            is_macro,
        );
        self.functions.insert(spelled.to_lowercase(), kept.clone());
        Some(Ok(kept))
    }

    /// Auto-load a function from an embedded `LIB\<NAME>.AHK` executable
    /// resource under AHK_H (`#UseStdLib`).
    pub(super) fn the_function_of_the_resource_lib(
        &mut self,
        name: &str,
        line: u32,
    ) -> Option<Result<Rc<Function>, RuntimeError>> {
        let key = name.to_ascii_lowercase();
        if !self.tried_resource_libs.insert(key.clone()) {
            return None;
        }
        let exe = self.desktop().executable().ok()?;
        if exe.is_empty() {
            return None;
        }
        let upper = name.to_ascii_uppercase();
        let candidates = [
            (
                crate::desktop::TheNameOfAResource::Text(format!("LIB\\{upper}.AHK")),
                crate::desktop::TheNameOfAResource::Id(10), // RT_RCDATA
            ),
            (
                crate::desktop::TheNameOfAResource::Text(format!("{upper}.AHK")),
                crate::desktop::TheNameOfAResource::Text("LIB".to_string()),
            ),
            (
                crate::desktop::TheNameOfAResource::Text(upper.clone()),
                crate::desktop::TheNameOfAResource::Text("LIB".to_string()),
            ),
        ];
        let mut raw_bytes = None;
        for (res_name, res_kind) in &candidates {
            if let Ok(crate::desktop::TheResourceOfAFile::Bytes(bytes)) =
                self.desktop().resource_read(&exe, res_name, res_kind, None)
                && !bytes.is_empty()
            {
                raw_bytes = Some(bytes);
                break;
            }
        }
        let bytes = raw_bytes?;
        let source = decode_resource_lib_text(&bytes);
        let parsed = match crate::parse_with(&source, self.dialect) {
            Ok(nodes) => nodes,
            Err(err) => {
                return Some(Err(RuntimeError {
                    message: format!("LIB\\{upper}.AHK: {}", err.message),
                    line,
                }));
            }
        };
        for node in parsed {
            if let Node::FunctionDef(fd) = node {
                let crate::ast::FunctionDefNode {
                    name: spelled,
                    parameters,
                    body,
                    declarations,
                    is_macro,
                    ..
                } = *fd;
                let kept = Function::new(
                    spelled.as_str(),
                    parameters,
                    body,
                    declarations,
                    Vec::new(),
                    None,
                    Vec::new(),
                    is_macro,
                );
                self.functions.insert(spelled.to_lowercase(), kept);
            }
        }
        self.functions.get(&key).cloned().map(Ok)
    }
}

/// Decode resource library bytes (UTF-8 with optional BOM, UTF-16LE with BOM,
/// or Latin-1 fallback) into an AHK source string.
pub(super) fn decode_resource_lib_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Ok(text) = core::str::from_utf8(bytes) {
        return text.to_string();
    }
    bytes.iter().map(|&b| b as char).collect()
}

impl<'a> Runtime<'a> {

    /// The address of the machine code of a text.
    ///
    /// The text is the hexadecimal digits of the code, `[the code of 32
    /// bits]:[the code of 64 bits]` when the two are written: the half of
    /// the width of the machine is the one placed. The desktop keeps the
    /// block the code is in for as long as it lives -- a block that went
    /// with the object that holds its address would go under a copy of the
    /// object the script made.
    pub(crate) fn the_address_of_the_code(&mut self, code: &str, line: u32) -> Result<u64, RuntimeError> {
        let digits = match (code.split_once(':'), crate::h::native::the_machine_is_64()) {
            (Some((_of_32, of_64)), true) => of_64,
            (Some((of_32, _)), false) => of_32,
            (None, _) => code,
        };
        let bytes = crate::h::native::the_bytes_of_the_code(digits).map_err(|message| RuntimeError {
            message: format!("the machine code is not read: {message}"),
            line,
        })?;
        if bytes.is_empty() {
            return Err(RuntimeError {
                message: "the machine code has no byte".to_string(),
                line,
            });
        }
        // The call gives the desktop the bytes and asks nothing of the
        // runtime: no callback of the machine can run while it is made.
        self.desktop()
            .the_code_is_placed(&bytes)
            .map_err(|reason| RuntimeError {
                message: format!("this machine does not hold the code of a script: {reason}"),
                line,
            })
    }

    /// The call of a value: a function is called through itself, an object
    /// through its `Call` method, and a value that is neither is refused.
    ///
    /// Measured on the binary of v2.0.19: `(f)(2, 3)` calls the
    /// function that `f` holds, `(o)(7)` calls the `Call` method of the object,
    /// and `(5)(1)` is "This value of type "Integer" has no method named
    /// "Call"." of the class `MethodError`. A class is called to make an
    /// object of it.
    pub(super) fn call_the_value_of(
        &mut self,
        value: Value,
        arguments: &[Node],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the test suite of KeySharp (the corpus scripts
        // `op-null-assign.ahk` and `class-ownprops.ahk`) and on the notes of
        // v2.1-alpha: the call of the absent value is the absent value in the
        // dialect that carries the chain of the v2.1 -- `f?()` asks whether
        // the name has a value, and answers the absent value when it has none.
        if self.dialect.policy().parser.the_chain_may_be_skipped {
            match &value {
                Value::Skipped => return Ok(Value::Skipped),
                Value::Unset => return Err(self.the_failure_of_an_absent_value(line)),
                _ => {}
            }
        }
        // The method of an object of a `DynaCall` that `ObjBindMethod` bound:
        // the call of the bound value is the call of the method, and a bare
        // variable in the place of a parameter that writes one is written.
        if let Some(result) =
            self.the_call_of_a_bound_method_of_a_dynacall(&value, arguments, line)
        {
            return result;
        }
        if let Value::Object(object) = &value {
            // A class is a value, and the call of it makes an object of that
            // class. Measured on the binary of v2.0.19:
            // `c := Map; c()` makes a map, the way `Map()` does, and the
            // `Any` is refused because it is not a class that can be made.
            if let Some(class) = self.class_name_of(&value) {
                return self.construct(&class, arguments, line);
            }
            let class = object.borrow().class.clone();
            // The DynaCall of the AHK_H is called with the arguments of the
            // call, and a bare variable in the place of a parameter that
            // writes one is the reference of the variable, the way it is
            // for the output of a built-in of the v1.
            if class == crate::h::dynacall::THE_CLASS
                && let Some(native) = crate::h::dynacall::of_the_object(&value)
            {
                let values =
                    self.the_arguments_of_a_native_call(&native, arguments, 0, false, line)?;
                return native.call(self, &values, line).map_err(RuntimeFailure::Error);
            }
            if let Some((defining, method)) = self.find_method_in(&class, "call") {
                return self.call_method(&defining, &method, &value, arguments, line);
            }
            // A property of the object that holds a function is the `Call`
            // method of the object: measured on the binary of v2.0.19 `o := {Call: (this, x) => "called " x}` and
            // `(o)(7)` answers "called 7", with the object as the `this` of
            // the function. A function is not asked for its own `Call`: the
            // call of a value carries no name of a method in its failure.
            if !matches!(class.as_str(), "func" | "closure" | "boundfunc")
                && let Ok(function) = self.read_property(&value, "Call", line)
                    && matches!(&function, Value::Object(the) if matches!(the.borrow().class.as_str(), "func" | "closure")) {
                        let values = self.evaluate_all(arguments)?;
                        return self.call_the_function(&function, &value, &values, line);
                    }
            let (values, holes) = self.evaluate_the_arguments(arguments)?;
            if holes.iter().any(|&h| h) {
                self.the_holes_of_the_arguments = holes.into_vec();
            }
            let call_result = crate::classes::call_the_value(&class, &value, &values, self, line);
            if !self.the_holes_of_the_arguments.is_empty() {
                self.the_holes_of_the_arguments.clear();
            }
            if let Some(result) = call_result {
                return result;
            }
            if self.dialect.a_member_that_is_not_there_is_answered() {
                return Ok(Value::Text("".into()));
            }
            return Err(self.no_method(&value, "Call", line));
        }
        // Measured on the binary of v1.1.37.02 (`probe-dynamic-the-name-of-a-function-is-not-called`):
        // calling a non-object value (`H.(1)` where `H` is `""`) answers the empty text.
        if self.dialect.a_member_that_is_not_there_is_answered() {
            return Ok(Value::Text("".into()));
        }
        // Measured on the binary of v2.0.19: a value that is not
        // an object cannot be called either, and v2 names the kind of it.
        Err(self.no_method(&value, "Call", line))
    }
    /// The call of a built-in: the arguments are read, and the built-in
    /// answers.
    ///
    /// Measured on the binary of v2.0.19: the number of the
    /// arguments is checked before the arguments are evaluated: v2 refuses
    /// the script when it loads, and the refusal of the arity comes before
    /// the failure of an argument.
    pub(super) fn call_a_builtin_by_name(
        &mut self,
        name: &str,
        arguments: &[Node],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let Some(builtin) =
            self.the_builtin_of_the_kind(name, crate::builtins::BuiltinKind::Function)
        else {
            // Measured on AutoHotkeyU64.exe v1.1.37.02: dynamic calls to an
            // empty or nonexistent function name evaluate arguments and return
            // an empty string without raising a runtime error.
            if self.dialect.is_the_v1() {
                let _ = self.evaluate_all(arguments)?;
                return Ok(Value::Text("".into()));
            }
            return Err(self.the_unassigned_failure(name, line));
        };
        // Measured on the binary of v2.0.19: the number of the
        // arguments is checked before the arguments are evaluated: v2
        // refuses the script when it loads, and the refusal of the arity
        // comes before the failure of an argument.
        //
        // Measured on the binary of v2.0.19: a call that
        // carries a spread is read first, because the number of the
        // arguments is the number the spread gives, and the failure of the
        // number is the one of a call that is read at the run.
        if arguments
            .iter()
            .any(|argument| matches!(argument, Node::Spread { .. }))
        {
            let values = self.evaluate_all(arguments)?;
            // Measured on the binaries of v2.0.33 and v2.1-alpha.39: the
            // argument that a spread gives to `IsSet` is a value and not a
            // variable reference. The v2.1 takes the call that has no
            // parameter at all, so the spread that gives none is answered
            // there before the arity is asked.
            if builtin.name.eq_ignore_ascii_case("IsSet") {
                if self.dialect.policy().parser.the_chain_may_be_skipped && values.is_empty() {
                    return Ok(Value::Int(0));
                }
                self.the_arity_of_a_builtin(builtin, values.len(), line, Route::ThroughValue)?;
                return self.the_answer_of_is_set_through_a_spread(&values, line);
            }
            self.the_arity_of_a_builtin(builtin, values.len(), line, Route::ThroughValue)?;
            if self.the_blank_of_the_line != TheBlankOfTheLine::No {
                return Ok(Value::Text("".into()));
            }
            return self.call_the_row(builtin, &values, line, Route::ThroughValue);
        }
        // The parameter that the call leaves out is a hole, and a hole
        // in the place of a parameter that is needed is its absence:
        // the v2 refuses the script when it loads it.
        //
        // Measured on the binary of v2.0.33: the `SubStr("abc", , 3)` is
        // refused at the load with "Missing a required parameter.", and not
        // at the run.
        for (index, argument) in arguments.iter().enumerate() {
            if !matches!(argument, Node::Empty { .. }) {
                continue;
            }
            if self.builtin_omitted_arg_is_missing(builtin, index) {
                return Err(self.the_missing_parameter("", line));
            }
        }
        self.the_arity_of_a_builtin(builtin, arguments.len(), line, Route::Written)?;
        // Measured on the binaries of v2.0.33 and v2.1-alpha.39: the `%y%`
        // that is the argument of `IsSet` is not read -- the question is
        // asked of the variable whose name is the value of the pieces.
        if builtin.name.eq_ignore_ascii_case("IsSet")
            && let Some(Node::DynamicName { pieces, line: at }) = arguments.first()
        {
            return self.the_answer_of_is_set_of_a_name_that_the_script_builds(pieces, *at);
        }
        // Measured on the test suite of KeySharp (the corpus script
        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: `IsSet` of an
        // expression asks whether the expression has a value -- `IsSet(f())`
        // is one when `f()` answers a value and zero when it answers the
        // absent value -- and a name is still asked for its variable.
        if builtin.name.eq_ignore_ascii_case("IsSet") && self.dialect.policy().parser.the_chain_may_be_skipped
            && let Some(argument) = arguments.first()
                && !matches!(argument, Node::Var { .. }) {
                    let answer = self.the_value_of_the_expression_is_set(argument)?;
                    return Ok(Value::Int(answer as i64));
                }
        // Fast path: evaluate up to 4 plain arguments on the stack without a
        // heap `Vec` allocation (covers `NumGet`, `NumPut`, `StrGet`, `SubStr`,
        // `InStr`, etc.).
        let wants_the_name = self
            .dialect
            .the_place_of_the_argument_that_wants_the_name(builtin.name);
        let wants_the_variable = self
            .dialect
            .the_place_of_the_argument_that_wants_the_variable(builtin.name);
        let keeps_the_variable = self
            .dialect
            .every_argument_that_is_a_variable_keeps_it(builtin.name);
        let takes_the_buffer = self
            .dialect
            .the_native_call_takes_the_buffer_of_the_variable(builtin.name);
        // A parameter that the table of a builtin gives as an output is the
        // variable of the call: the `StrPutVar("AB", var)` of the fork
        // writes `var`, and the runtime hands the handler the same
        // `Value::Reference` that the commands of the v1 get. No builtin of
        // the plain dialects declares one in a call -- the v1 commands have
        // a path of their own -- so the shape belongs to the tables of the
        // extensions.
        //
        // A call that spreads its arguments does not write back: measured,
        // the `HexToBin([back, "4142"]*)` answers "Too few parameters
        // passed to function." under the h1 and "This global variable has
        // not been assigned a value." under the h2, because the spread
        // evaluates every argument before the call.
        let the_output_of_the_v1 = builtin
            .parameters
            .iter()
            .any(|parameter| matches!(parameter, crate::builtins::Parameter::Output));
        let the_outputs: crate::bpath_prim::SmallBuf<usize, 4> = if the_output_of_the_v1 {
            builtin
                .parameters
                .iter()
                .enumerate()
                .filter(|(_, parameter)| matches!(parameter, crate::builtins::Parameter::Output))
                .map(|(index, _)| index)
                .collect()
        } else {
            crate::bpath_prim::SmallBuf::new()
        };
        let quoted_object_flags = if self.dialect.is_the_v1()
            && (builtin.name.eq_ignore_ascii_case("object")
                || builtin.name.eq_ignore_ascii_case("objhaskey")
                || builtin.name.eq_ignore_ascii_case("objrawget")
                || builtin.name.eq_ignore_ascii_case("objrawset")
                || builtin.name.eq_ignore_ascii_case("objdelete")
                || builtin.name.eq_ignore_ascii_case("objremove"))
            && !arguments.iter().any(|n| matches!(n, Node::Spread { .. }))
        {
            Some(
                arguments
                    .iter()
                    .map(|n| {
                        self.the_node_is_a_quoted_text(n)
                            || (!builtin.name.eq_ignore_ascii_case("object")
                                && Self::is_v1_pure_string_expr(n))
                    })
                    .collect::<Vec<bool>>(),
            )
        } else {
            None
        };
        if arguments.len() <= 8
            && !keeps_the_variable
            && wants_the_variable.is_none()
            && wants_the_name.is_none()
            && !takes_the_buffer
            && !the_output_of_the_v1
        {
            let mut inline: crate::bpath_prim::SmallBuf<Value, 8> =
                crate::bpath_prim::SmallBuf::new();
            for argument in arguments {
                if matches!(argument, Node::Empty { .. }) {
                    inline.push(Value::Unset);
                } else {
                    inline.push(self.evaluate(argument)?);
                }
            }
            if self.the_blank_of_the_line != TheBlankOfTheLine::No {
                return Ok(Value::Text("".into()));
            }
            let prev_quoted = quoted_object_flags
                .map(|flags| core::mem::replace(&mut self.com_quoted_args, flags));
            let res = self.call_the_row(builtin, &inline, line, Route::Written);
            if let Some(prev) = prev_quoted {
                self.com_quoted_args = prev;
            }
            return res;
        }
        let mut values: crate::bpath_prim::SmallBuf<Value, 8> =
            crate::bpath_prim::SmallBuf::with_capacity(arguments.len());
        for (index, argument) in arguments.iter().enumerate() {
            if keeps_the_variable
                && let Node::Var { name, .. } = argument {
                    let scope = self.the_scope_of(name);
                    values.push(Value::Reference(Box::new(Reference {
                        name: name.clone(),
                        scope,
                        alias: false,
                        owner: self.the_owner_of_the_static(name),
                        scope_cell: self.scope_cell_of(scope),
                        prop_ref: None,
                    })));
                    continue;
                }
            if wants_the_variable == Some(index)
                && let Node::Var { name, .. } = argument {
                    let scope = self.the_scope_of(name);
                    values.push(Value::Reference(Box::new(Reference {
                        name: name.clone(),
                        scope,
                        alias: true,
                        owner: self.the_owner_of_the_static(name),
                        scope_cell: self.scope_cell_of(scope),
                        prop_ref: None,
                    })));
                    continue;
                }
            if wants_the_name == Some(index) {
                if let Node::Var { name, .. } = argument {
                    values.push(Value::Text(name.clone().into()));
                    continue;
                }
                if builtin.name.eq_ignore_ascii_case("isset") {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Parameter #1 invalid.".to_string(),
                        line,
                    }));
                }
            }
            // The output of the v1: the variable of the call is the one the
            // handler writes, and the reference is the one of the commands
            // of the legacy dialect.
            if the_output_of_the_v1
                && the_outputs.contains(&index)
                && let Node::Var { name, .. } = argument {
                    let scope = self.the_scope_of(name);
                    values.push(Value::Reference(Box::new(Reference {
                        name: name.clone(),
                        scope,
                        alias: true,
                        owner: self.the_owner_of_the_static(name),
                        scope_cell: self.scope_cell_of(scope),
                        prop_ref: None,
                    })));
                    continue;
                }
            // The text of a native call is the buffer of the variable of
            // the caller: the machine writes into it, and the text comes
            // back into it.
            //
            // Measured on the binary of AutoHotkey v2.0.33: the
            // `DllCall("kernel32\lstrlenW", "Str", x)` of a script whose `x`
            // holds the number 1149 answers four -- the length of the text
            // of the number -- and the machine writes its text into the
            // buffer of the variable.
            if takes_the_buffer && index >= 2 && index % 2 == 0
                && let Node::Var { name, .. } = argument
                    && the_type_is_a_text(&values[index - 1]) {
                        let scope = self.the_scope_of(name);
                        values.push(Value::Reference(Box::new(Reference {
                            name: name.clone(),
                            scope,
                            alias: false,
                            owner: self.the_owner_of_the_static(name),
                            scope_cell: self.scope_cell_of(scope),
                            prop_ref: None,
                        })));
                        continue;
                    }
            // Measured on the binary of v2.0.19: an argument that
            // the call leaves out -- the hole between two commas -- is the
            // absent value, the way a parameter that the call does not give a
            // value to has none.
            if matches!(argument, Node::Empty { .. }) {
                values.push(Value::Unset);
                continue;
            }
            values.push(self.evaluate(argument)?);
        }
        if self.the_blank_of_the_line != TheBlankOfTheLine::No {
            return Ok(Value::Text("".into()));
        }
        let prev_quoted =
            quoted_object_flags.map(|flags| core::mem::replace(&mut self.com_quoted_args, flags));
        let res = self.call_the_row(builtin, &values, line, Route::Written);
        if let Some(prev) = prev_quoted {
            self.com_quoted_args = prev;
        }
        res
    }

    /// The number of the arguments of the call of a built-in.
    ///
    /// Measured on the binary of v2.0.19: the arity is in the
    /// table, so the check is the same for every built-in and it says what
    /// AutoHotkey says.
    pub(super) fn the_arity_of_a_builtin(
        &self,
        builtin: &crate::builtins::Builtin,
        count: usize,
        line: u32,
        route: Route,
    ) -> Result<(), RuntimeFailure> {
        // A dialect may resolve a name from a library of its own -- the
        // `MCodeH` of the h2 -- and check the call at the handler, the way
        // the fork checks a function of a library at the call.
        let least = self.dialect.the_minimum_of_a_builtin(builtin.name, builtin.min);
        if count < least as usize {
            return Err(self.the_arity_failure(
                "Too few parameters passed to function.",
                builtin.name,
                route,
                line,
            ));
        }
        // The table says 255 when the built-in takes any number of them.
        let max = self
            .dialect
            .the_maximum_of_a_builtin(builtin.name, builtin.max);
        if max < 255 && count > max as usize {
            return Err(self.the_arity_failure(
                "Too many parameters passed to function.",
                builtin.name,
                route,
                line,
            ));
        }
        Ok(())
    }

    /// Call a function the script defined.
    pub(super) fn call_function(
        &mut self,
        function: &Function,
        arguments: &[Node],
        line: u32,
        route: Route,
    ) -> Result<Value, RuntimeFailure> {
        let mut has_spread = false;
        let mut has_empty = false;
        for arg in arguments {
            match arg {
                Node::Spread { .. } => {
                    has_spread = true;
                    break;
                }
                Node::Empty { .. } => has_empty = true,
                _ => {}
            }
        }
        if has_spread {
            let (values, missing) = self.evaluate_the_arguments(arguments)?;
            self.the_arity_of_a_call(function, values.len(), line, Route::ThroughValue)?;
            return self.call_function_with(function, &values, line, Route::ThroughValue, &missing);
        }
        self.the_arity_of_a_call(function, arguments.len(), line, route)?;
        if !has_empty && arguments.len() <= 8 && !self.dialect.is_the_v1() {
            return match arguments {
                [] => self.call_function_with(function, &[], line, route, &[]),
                [a0] => {
                    let v0 = self.evaluate(a0)?;
                    self.call_function_with(function, &[v0], line, route, &[])
                }
                [a0, a1] => {
                    let v0 = self.evaluate(a0)?;
                    let v1 = self.evaluate(a1)?;
                    self.call_function_with(function, &[v0, v1], line, route, &[])
                }
                [a0, a1, a2] => {
                    let v0 = self.evaluate(a0)?;
                    let v1 = self.evaluate(a1)?;
                    let v2 = self.evaluate(a2)?;
                    self.call_function_with(function, &[v0, v1, v2], line, route, &[])
                }
                _ => {
                    let mut buf: [Value; 8] = core::array::from_fn(|_| Value::Unset);
                    for (slot, argument) in buf.iter_mut().zip(arguments.iter()) {
                        *slot = self.evaluate(argument)?;
                    }
                    self.call_function_with(
                        function,
                        &buf[..arguments.len()],
                        line,
                        route,
                        &[],
                    )
                }
            };
        }
        if self.dialect.is_the_v1() {
            // Measured on the binary of v1.1.37.02: the arguments that come
            // after the one that poisons the line still run, and the call
            // that holds them is not made: the answer is the empty text, and
            // nothing that comes after the call in the line runs.
            let (mut values, missing, poison) =
                self.the_arguments_of_a_call_of_the_v1(arguments, false)?;
            if poison != TheBlankOfTheLine::No {
                self.the_blank_of_the_line = TheBlankOfTheLine::Stops;
                return Ok(Value::Text("".into()));
            }
            self.the_aliases_of_the_v1(arguments, &mut values, &function.parameters);
            let missing_slice = if has_empty || has_spread { missing.as_slice() } else { &[] };
            return self.call_function_with(function, &values, line, route, missing_slice);
        }
        let mut values = self.evaluate_all(arguments)?;
        self.the_aliases_of_the_v1(arguments, &mut values, &function.parameters);
        let missing: crate::bpath_prim::SmallBuf<bool, 8> = arguments
            .iter()
            .map(|argument| matches!(argument, Node::Empty { .. }))
            .collect();
        self.call_function_with(function, &values, line, route, &missing)
    }

    /// The values of a call of the v1 with the aliases of its ByRef
    /// parameters: an argument that is a variable of the caller becomes a
    /// reference to it, and the parameter reads and writes the variable
    /// itself. An argument that is not a variable keeps its value.
    pub(super) fn the_aliases_of_the_v1(
        &mut self,
        arguments: &[Node],
        values: &mut [Value],
        parameters: &[crate::ast::Parameter],
    ) {
        if !self.dialect.is_the_v1() {
            return;
        }
        for (index, parameter) in parameters.iter().enumerate() {
            if !parameter.by_ref || index >= values.len() {
                continue;
            }
            if let Some(Node::Var { name, .. }) = arguments.get(index) {
                let scope = self.the_scope_of(name);
                // A static variable of the caller is not in the scope of
                // the call: the alias names the function that owns it, so
                // that the read and the write of it go to its table.
                let owner = self.the_owner_of_the_static(name);
                values[index] = Value::Reference(Box::new(Reference {
                    name: name.clone(),
                    scope,
                    alias: true,
                    owner,
                    scope_cell: self.scope_cell_of(scope),
                    prop_ref: None,
                }));
            }
        }
    }

    /// The number of the arguments of a call, checked the way v2 checks it.
    ///
    /// Measured on the binary of v2.0.19: a call that the
    /// script wrote is checked when the script loads, and the failure names
    /// the function: "Too few parameters passed to function.\n     Specifically:
    /// Abs". A call that goes through a value is checked when the call runs,
    /// and it says so in other words: the name of the parameter that is
    /// missing goes in the `Extra`.
    #[inline]
    pub(super) fn the_arity_of_a_call(
        &self,
        function: &Function,
        count: usize,
        line: u32,
        route: Route,
    ) -> Result<(), RuntimeFailure> {
        if count < function.required_params {
            if matches!(route, Route::Written) {
                return Err(self.the_arity_failure(
                    "Too few parameters passed to function.",
                    &function.name,
                    route,
                    line,
                ));
            }
            let missing = function
                .parameters
                .iter()
                .filter(|parameter| parameter.is_required())
                .nth(count)
                .map(|parameter| parameter.name.clone())
                .unwrap_or_default();
            return Err(self.the_missing_parameter(&missing, line));
        }
        if !function.is_variadic && count > function.parameters.len() {
            return Err(self.the_arity_failure(
                "Too many parameters passed to function.",
                &function.name,
                route,
                line,
            ));
        }
        Ok(())
    }

    /// The call of a function, with the values of the arguments already
    /// there: a function held in a variable is called with values.
    pub(super) fn call_function_with(
        &mut self,
        function: &Function,
        values: &[Value],
        line: u32,
        route: Route,
        missing: &[bool],
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the binary of v1.1.37.02: the call that holds the
        // operand that is not there is not made -- the `f((1,,2))` does not
        // run `f`, and the `f(())` does not run it either. The command of the
        // v1 is not a call: it runs, and the parameter that holds the operand
        // that is not there is blank.
        if self.the_blank_of_the_line != TheBlankOfTheLine::No {
            return Ok(Value::Text("".into()));
        }
        if function.is_macro {
            return self.call_a_macro(function, values, line, route, missing);
        }
        if self.dialect.is_the_v1()
            && matches!(route, Route::ThroughTheCall | Route::ThroughValue)
        {
            // Measured on the binary of v1.1.37.02: the `Call` of a function
            // of the v1 checks no number of arguments -- the `g.Call(1, 2, 3)`
            // of a function that takes none is made, and the `g.Call(1)` of a
            // function that takes two is not -- and the function runs only
            // when every parameter that has no default has a value: a hole in
            // the place of one of them, or an argument that is not there,
            // keeps the call from being made, and the answer is the empty
            // text. The parameters that come after a hole take their default.
            for (index, parameter) in function.parameters.iter().enumerate() {
                let is_missing = missing.get(index).copied().unwrap_or(false);
                if (is_missing || values.get(index).is_none()) && parameter.is_required() {
                    return Ok(Value::Text("".into()));
                }
            }
        } else {
            self.the_arity_of_a_call(function, values.len(), line, route)?;
        }
        if let Some(outcome) = self.try_run_fast_int_fn(function, values, line) {
            return outcome;
        }
        if function.has_numget_param {
            self.numget_shadowed = true;
        }
        self.enter_call(line)?;
        let scope_cell = self.take_scope();
        for closed in &function.closure {
            self.scopes.push(closed.clone());
        }
        self.scopes.push(scope_cell.clone());
        #[cfg(feature = "std")]
        let fn_entry_line = function.body.first().map(|n| n.line()).unwrap_or(line);
        self.frames.push(Frame {
            name: function.name.clone(),
            static_key: function.static_key.clone(),
            line,
            closed_frames: function.closure_frames.clone(),
            closure_depth: function.closure.len(),
            own_scope: Some(self.scopes.len() - 1),
            closed_declarations: function.closure_declarations.clone(),
            parameters: function.param_names.clone(),
            names_of_the_body: function.names_of_the_body.clone(),
            force_local: function.force_local,
            binding_parameters: true,
        });
        self.declarations.push(function.declarations.clone());
        let saved_module = if let Some((prefix, _)) = function.name.split_once('.') {
            let mkey = prefix.to_lowercase();
            if self.module_nodes.contains_key(&mkey) {
                self.execute_the_module(&mkey);
                Some(self.the_module_being_executed.replace(mkey))
            } else {
                None
            }
        } else {
            None
        };
        if let Err(err) = self.bind_the_parameters(function, values, line, missing, &scope_cell) {
            drop(scope_cell);
            if let Some(previous) = saved_module {
                self.the_module_being_executed = previous;
            }
            self.frames.pop();
            self.declarations.pop();
            self.pop_and_recycle_scope();
            for _ in &function.closure {
                self.scopes.pop();
            }
            self.forget_the_capacities_beyond_the_stack();
            self.leave_call();
            return Err(err);
        }
        drop(scope_cell);
        if let Some(frame) = self.frames.last_mut() {
            frame.binding_parameters = false;
        }
        #[cfg(feature = "std")]
        if self.trace_recorder.is_some() {
            let depth = (self.frames.len() + 1) as u16;
            let (file_index, orig_line) = self.trace_loc_for(fn_entry_line);
            if let Some(rec) = self.trace_recorder.as_mut() {
                rec.record_call_enter_in_file(file_index, function.name.as_str(), orig_line, depth);
            }
        }
        if function.has_nested_functions {
            self.collect_the_nested_functions(&function.body);
        }
        self.label_scopes.push(function.labels.clone());
        let outcome = self.run_block(&function.body);
        if let Some(previous) = saved_module {
            self.the_module_being_executed = previous;
        }
        self.label_scopes.pop();
        self.frames.pop();
        #[cfg(feature = "std")]
        if let Some(rec) = self.trace_recorder.as_mut() {
            rec.record_call_leave((self.frames.len() + 1) as u16);
        }
        self.declarations.pop();
        self.pop_and_recycle_scope();
        for _ in &function.closure {
            self.scopes.pop();
        }
        self.forget_the_capacities_beyond_the_stack();
        self.leave_call();
        match outcome {
            Ok(()) => {
                let answer = self.the_blank_return_of(function.has_explicit_return);
                self.last_call_was_blank_return = matches!(answer, Value::Unset);
                self.last_call_returned_value = false;
                Ok(answer)
            }
            Err(RuntimeFailure::Flow(Flow::Return(None))) => {
                let answer = self.the_blank_return_of(function.has_explicit_return);
                self.last_call_was_blank_return = matches!(answer, Value::Unset);
                self.last_call_returned_value = self.dialect.is_the_v1();
                Ok(answer)
            }
            Err(RuntimeFailure::Flow(Flow::Return(Some(value)))) => {
                let is_fat_arrow_blank = matches!(value, Value::Unset)
                    && function.body.len() == 1
                    && matches!(&function.body[0], Node::Return { fat_arrow: true, .. })
                    && self.last_call_was_blank_return;
                self.last_call_was_blank_return = is_fat_arrow_blank;
                self.last_call_returned_value = true;
                Ok(self.the_compat_translation(value))
            }
            // The jump of a `Goto` that leaves the function: the label is
            // not in the scope of the function.
            Err(RuntimeFailure::Flow(Flow::Goto {
                name,
                line,
                computed,
            })) => {
                if computed {
                    Err(self.the_failure_of_a_computed_jump(&name, &function.body, line))
                } else {
                    Err(RuntimeFailure::Fatal(self.the_label_is_not_there(
                        &name,
                        &function.body,
                        line,
                    )))
                }
            }
            Err(other) => Err(other),
        }
    }

    /// The parameters of a call, in the table of the call.
    ///
    /// A function binds them in the scope of the call and a macro of the
    /// AHK_H in its overlay: the two are the same table, and only the place
    /// of it is not the same.
    pub(super) fn bind_the_parameters(
        &mut self,
        function: &Function,
        values: &[Value],
        line: u32,
        missing: &[bool],
        scope_cell: &ScopeTable,
    ) -> Result<(), RuntimeFailure> {
        let any_unset = values
            .iter()
            .any(|value| matches!(value, Value::Unset | Value::Skipped));
        if missing.is_empty()
            && !any_unset
            && !function.has_by_ref
            && !function.has_optional
            && !function.is_variadic
            && values.len() == function.parameters.len()
        {
            let mut scope = scope_cell.borrow_mut();
            if function.distinct_params {
                for (key, value) in function.param_keys.iter().zip(values.iter()) {
                    let value = self.the_value_kept_by_a_variable(value.clone());
                    scope.push_unique(key.clone(), value);
                }
            } else {
                for (key, value) in function.param_keys.iter().zip(values.iter()) {
                    let value = self.the_value_kept_by_a_variable(value.clone());
                    scope.insert(key.clone(), value);
                }
            }
            return Ok(());
        }
        let the_parameter_is_missing = |index: usize| {
            missing.get(index).copied().unwrap_or(false)
                || matches!(values.get(index), Some(Value::Unset | Value::Skipped))
        };
        for (index, parameter) in function.parameters.iter().enumerate() {
            if the_parameter_is_missing(index) && parameter.is_required() {
                return Err(self.the_missing_parameter(&parameter.name, line));
            }
        }
        for (index, parameter) in function.parameters.iter().enumerate() {
            let given = values.get(index);
            let is_missing = the_parameter_is_missing(index);
            if parameter.optional && (is_missing || given.is_none()) {
                // The v2.1 holds the absent value in an omitted optional
                // parameter, and `IsSet(a)` answers zero. The v2 leaves
                // it unassigned, and a read of it is an UnsetError.
                if self.dialect.policy().runtime.the_v2_1_mode_is_carried {
                    scope_cell
                        .borrow_mut()
                        .insert(function.param_keys[index].clone(), Value::Unset);
                }
                continue;
            }
            let value = match given {
                Some(value) if !is_missing => value.clone(),
                _ => match &parameter.default {
                    Some(default) => self.evaluate(default)?,
                    None => Value::Text("".into()),
                },
            };
            if parameter.by_ref && given.is_some() && !is_missing {
                match value {
                    Value::Reference(reference) => {
                        let mut alias = reference;
                        alias.alias = true;
                        scope_cell.borrow_mut().insert(
                            function.param_keys[index].clone(),
                            Value::Reference(alias),
                        );
                        continue;
                    }
                    Value::Object(ref object)
                        if self.dialect.policy().parser.the_struct_keyword_is_known
                            && object.borrow().class.eq_ignore_ascii_case("propref") =>
                    {
                        scope_cell.borrow_mut().insert(
                            function.param_keys[index].clone(),
                            Value::Reference(Box::new(Reference {
                                name: String::new(),
                                scope: Scope::Global,
                                alias: true,
                                owner: None,
                                scope_cell: None,
                                prop_ref: Some(value),
                            })),
                        );
                        continue;
                    }
                    value if self.dialect.is_the_v1() => {
                        scope_cell
                            .borrow_mut()
                            .insert(function.param_keys[index].clone(), value);
                        continue;
                    }
                    value => {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: wants_a_reference(
                                index + 1,
                                &function.name,
                                "a variable reference",
                                &value,
                            ),
                            line,
                        }));
                    }
                }
            }
            let value = self.the_value_kept_by_a_variable(value);
            scope_cell
                .borrow_mut()
                .insert(function.param_keys[index].clone(), value);
        }
        if function.is_variadic
            && let Some(index) = function
                .parameters
                .iter()
                .position(|parameter| parameter.variadic)
        {
            // Measured on the binary of v1.1.37.02: the hole of a call that
            // goes through a value is an item of the rest that is not there --
            // the `for` over the rest skips it, `Length()` counts it and
            // `Count()` does not -- and the read of the place is the empty
            // text. The v2.0.33 and the v2.1-alpha.39 hold the same absent
            // item, and the read of its place fails there.
            let rest: Vec<Option<Value>> = values
                .iter()
                .skip(index)
                .enumerate()
                .map(|(offset, value)| {
                    if missing.get(index + offset).copied().unwrap_or(false)
                        || matches!(value, Value::Unset | Value::Skipped)
                    {
                        None
                    } else {
                        Some(value.clone())
                    }
                })
                .collect();
            let array = crate::classes::array::construct_with_holes(&rest, self, line);
            scope_cell
                .borrow_mut()
                .insert(function.param_keys[index].clone(), array);
        }
        Ok(())
    }

    /// The call of a macro of the AHK_H.
    ///
    /// The page says that a macro uses the scope of the caller for every
    /// variable except its parameters, which are local, and that dynamic
    /// references use the scope of the caller as well. The body therefore
    /// runs with no scope, no frame and no declarations of its own: the
    /// parameters -- and the names the macro declares `local` -- live in an
    /// overlay that is asked before the scope of the caller, and everything
    /// else is resolved the way the frame of the caller resolves it.
    ///
    /// **Not measured against the fork:** the tree does not push a frame, so
    /// `A_ThisFunc` and the stack of an error name the caller, and the
    /// statics of the caller's frame are visible to the macro.
    pub(super) fn call_a_macro(
        &mut self,
        function: &Function,
        values: &[Value],
        line: u32,
        route: Route,
        missing: &[bool],
    ) -> Result<Value, RuntimeFailure> {
        self.the_arity_of_a_call(function, values.len(), line, route)?;
        if function.has_numget_param {
            self.numget_shadowed = true;
        }
        let overlay = self.take_scope();
        self.bind_the_parameters(function, values, line, missing, &overlay)?;
        // **Measured on the release of the v2-H:** a `local` declared in a
        // macro is the variable of the caller -- the macro writes the `w` of
        // the function that called it and reads it back (`macro-w|macro-w`),
        // where the tree answered `macro-w|caller-w` while it kept a local of
        // its own in the overlay. The parameters are the only names that are
        // the macro's own, which is what the page of the fork says: "will use
        // caller's scope for all variables except for parameters".
        self.enter_call(line)?;
        self.macro_overlays.push(overlay.clone());
        self.macro_reads
            .push((self.frames.len(), function.declarations.clone()));
        self.label_scopes.push(function.labels.clone());
        if function.has_nested_functions {
            self.collect_the_nested_functions(&function.body);
        }
        let outcome = self.run_block(&function.body);
        self.label_scopes.pop();
        self.macro_overlays.pop();
        self.macro_reads.pop();
        self.recycle_the_scope(overlay);
        self.forget_the_capacities_beyond_the_stack();
        self.leave_call();
        match outcome {
            Ok(()) => {
                let answer = self.the_blank_return_of(function.has_explicit_return);
                self.last_call_was_blank_return = matches!(answer, Value::Unset);
                self.last_call_returned_value = false;
                Ok(answer)
            }
            Err(RuntimeFailure::Flow(Flow::Return(None))) => {
                let answer = self.the_blank_return_of(function.has_explicit_return);
                self.last_call_was_blank_return = matches!(answer, Value::Unset);
                self.last_call_returned_value = self.dialect.is_the_v1();
                Ok(answer)
            }
            Err(RuntimeFailure::Flow(Flow::Return(Some(value)))) => {
                let is_fat_arrow_blank = matches!(value, Value::Unset)
                    && function.body.len() == 1
                    && matches!(&function.body[0], Node::Return { fat_arrow: true, .. })
                    && self.last_call_was_blank_return;
                self.last_call_was_blank_return = is_fat_arrow_blank;
                self.last_call_returned_value = true;
                Ok(self.the_compat_translation(value))
            }
            // The jump of a `Goto` that leaves the macro: the label is not
            // in the scope of the macro.
            Err(RuntimeFailure::Flow(Flow::Goto {
                name,
                line,
                computed,
            })) => {
                if computed {
                    Err(self.the_failure_of_a_computed_jump(&name, &function.body, line))
                } else {
                    Err(RuntimeFailure::Fatal(self.the_label_is_not_there(
                        &name,
                        &function.body,
                        line,
                    )))
                }
            }
            Err(other) => Err(other),
        }
    }

    /// Give a scope back to the pool of the scopes.
    pub(super) fn recycle_the_scope(&mut self, mut cell: ScopeTable) {
        if let Some(map) = cell.get_mut_if_unique() {
            map.clear();
            if self.scope_pool.len() < 64 {
                self.scope_pool.push(cell);
            }
        }
    }

    /// Keep a closure under a name of its own, and answer with the name.
    ///
    /// The name of a closure of v2 is empty, and the runtime keeps it under
    /// a name that a script cannot reach.
    /// Whether a scope around the call has a variable of that name.
    ///
    /// It is the test of the capture of a closure: a name that a scope of a
    /// function holds is a local of that function, and a name of the script is
    /// not -- the variables of the script are not in a scope of a call.
    pub(super) fn the_scope_around_has(&self, name: &str) -> bool {
        let name = the_key_of(name);
        self.lexical_scopes()
            .iter()
            .any(|scope| scope.borrow().contains_key(&name))
            || self.lexical_declarations().iter().any(|decl| {
                decl.locals.contains(&name)
                    || (!decl.assume_global && decl.implicit_locals.contains(&name))
            })
    }

    pub(super) fn make_a_closure(&mut self, function: Rc<Function>) -> String {
        self.closures += 1;
        let name = format!("\u{1}closure {}", self.closures);
        self.functions.insert(name.to_lowercase(), function);
        name
    }

    /// Set a variable in the innermost scope, and not in the scope around
    /// it.
    ///
    /// The name of a function that is written inside another one is local
    /// to the function that has it.
    pub(super) fn assign_in_the_scope(&mut self, name: &str, value: Value) {
        let name = the_key_of(name);
        if name == "numget" {
            self.numget_shadowed = true;
        }
        match self.scopes.last() {
            Some(scope) => {
                scope.borrow_mut().insert(name, value);
            }
            None => {
                self.write_shared_global(&name, &value);
                self.variables.insert(name, value);
            }
        }
    }

    /// The write of a variable, and the value that was written.
    ///
    /// A built-in variable that is not a variable of the script is written
    /// where it lives, and not in the table of the script: the clipboard is
    /// the one.
    pub(super) fn write_global_builtin_variable(
        &mut self,
        name: &str,
        op: AssignOp,
        value: &Value,
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        if !self.dialect.is_the_v1() && name.eq_ignore_ascii_case("a_index") {
            let current = self.current_a_index.clone().or(Some(Value::Int(0)));
            let stored = match self.apply_assign(op, name, current, value.clone(), line) {
                Ok(v) => v,
                Err(e) => return Some(Err(e)),
            };
            let stored = match crate::variables::the_kind_of_the_write(name) {
                Some(kind) => match crate::variables::the_written_value(kind, &stored, line) {
                    Ok(v) => v,
                    Err(e) => return Some(Err(RuntimeFailure::Error(e))),
                },
                None => stored,
            };
            self.current_a_index = Some(stored.clone());
            return Some(Ok(stored));
        }
        // A setting of the runtime is written where it lives: the setting
        // changes, and the compound operators read it before they write it.
        if let Some(spelled) = crate::variables::spelled(name)
            && let Some(Ok(current)) = crate::settings::value_of(&spelled)
        {
            let stored = match self.apply_assign(op, name, Some(current), value.clone(), line) {
                Ok(v) => v,
                Err(e) => return Some(Err(e)),
            };
            let written = match crate::settings::write_of(&spelled, &stored) {
                Some(w) => w,
                None => {
                    return Some(Err(RuntimeFailure::Error(RuntimeError {
                        message: "the runtime keeps no such setting.".into(),
                        line,
                    })));
                }
            };
            let out = match written {
                Ok(v) => v,
                Err(message) => {
                    return Some(Err(RuntimeFailure::Error(RuntimeError { message, line })));
                }
            };
            if spelled == "allowmainwindow" {
                self.desktop().main_window_is_shown(out.truthy());
            }
            return Some(Ok(out));
        }
        self.the_write_of_the_built_in_variable(name, op, value, line)
            .map(|written| {
                written.map_err(|mut error| {
                    if error.line == 0 {
                        error.line = line;
                    }
                    RuntimeFailure::Error(error)
                })
            })
    }

    pub(super) fn write_builtin_reference(
        &mut self,
        reference: &Reference,
        op: AssignOp,
        value: Value,
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        if self.dialect.is_the_v1() {
            return None;
        }
        let resolved = self.the_variable_of_the_reference(reference);
        if resolved.owner.is_some()
            || resolved.scope_cell.is_some()
            || !matches!(resolved.scope, Scope::Global)
        {
            return None;
        }
        if !crate::variables::is_built_in(&resolved.name)
            && !self.dialect.carries_variable_at_run_time(&resolved.name)
        {
            return None;
        }
        let current = if matches!(op, AssignOp::Set) {
            None
        } else {
            match self.read_reference_or_builtin(&resolved, line) {
                Ok(cur) => cur,
                Err(e) => return Some(Err(e)),
            }
        };
        let stored = match self.apply_assign(op, &resolved.name, current, value, line) {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        };
        if let Some(res) = self.write_global_builtin_variable(&resolved.name, AssignOp::Set, &stored, line) {
            return Some(res);
        }
        let stored = match crate::variables::the_kind_of_the_write(&resolved.name) {
            Some(kind) => match crate::variables::the_written_value(kind, &stored, line) {
                Ok(v) => v,
                Err(e) => return Some(Err(RuntimeFailure::Error(e))),
            },
            None => stored,
        };
        let stored = self.the_value_kept_by_a_variable(stored);
        let key = the_key_of(&resolved.name);
        if stored != Value::Unset {
            self.unset_variable_names.remove(&key);
        }
        self.write_shared_global(&key, &stored);
        self.write_the_global(&key, stored.clone());
        Some(Ok(stored))
    }

    pub(super) fn write_a_variable(
        &mut self,
        name: &str,
        op: AssignOp,
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Fast path: in-place integer `+=` / `-=` on an existing local variable
        // (such as `Addr += 0x28` in tight loops). Skips built-in variable
        // checks, `lookup()`, `apply_assign()`, and a second scope borrow.
        // The v1 formats the numbers when they go into a variable, so the
        // fast path that keeps the integer in the scope is the one of the
        // v2 only.
        if !self.dialect.formats_the_numbers()
            && matches!(op, AssignOp::Add | AssignOp::Subtract)
            && let Value::Int(rhs) = value {
                let b = name.as_bytes();
                let is_a_prefix = b.len() >= 2 && (b[0] == b'a' || b[0] == b'A') && b[1] == b'_';
                if !is_a_prefix && !self.scopes.is_empty() {
                    let key = the_borrowed_key(name);
                    let plain_local = self
                        .declarations
                        .last()
                        .map(|frame| {
                            frame.statics.is_empty()
                                && frame.globals.is_empty()
                                && !frame.assume_global
                        })
                        .unwrap_or(true)
                        && self.super_globals.is_empty();
                    if (plain_local || (!self.is_declared_static(&key) && !self.lives_in_the_script(&key)))
                        && let Some(scope) = self.scopes.last() {
                            let mut map = scope.borrow_mut();
                            if let Some(Value::Int(lhs)) = map.get_mut(&key) {
                                let updated = if matches!(op, AssignOp::Add) {
                                    lhs.wrapping_add(rhs)
                                } else {
                                    lhs.wrapping_sub(rhs)
                                };
                                *lhs = updated;
                                return Ok(Value::Int(updated));
                            }
                        }
                }
            }
        // Measured on the binary of v1.1.37.02: the concat on a
        // built-in variable of the v1 is accepted, and the built-in keeps the
        // value that it had: the write goes nowhere. The rule is asked here,
        // because the settings of the run are written where they live, and
        // the settings of the v2 are built-in variables of the v1.
        if self
            .dialect
            .the_write_of_a_built_in_variable_goes_nowhere(name, op)
        {
            return Ok(value);
        }
        if let Some(res) = self.write_global_builtin_variable(name, op, &value, line) {
            return res;
        }
        if let Some(target) = self.alias_of(name)
            && let Some(res) = self.write_builtin_reference(&target, op, value.clone(), line)
        {
            return res;
        }
        if let Some(prop_ref) = self.propref_alias_of(name) {
                    let stored = if matches!(op, AssignOp::Set) {
                        value
                    } else {
                        let current = match crate::classes::propref::read_value(&prop_ref, self, line) {
                            Some(Ok(v)) => Some(v),
                            Some(Err(err)) => return Err(err),
                            None => None,
                        };
                        self.apply_assign(op, name, current, value, line)?
                    };
                    if let Some(res) =
                        crate::classes::propref::write_value(&prop_ref, stored.clone(), self, line)
                    {
                        res?;
                    }
                    return Ok(stored);
                }
                if matches!(op, AssignOp::Concat)
                    && !self.an_alias_was_made
                    && self.string_capacities.is_empty()
                    && crate::variables::the_kind_of_the_write(name).is_none()
                    && !crate::trace::the_vars_are_asked()
                {
                    let b = name.as_bytes();
                    let is_a_prefix =
                        b.len() >= 2 && (b[0] == b'a' || b[0] == b'A') && b[1] == b'_';
                    let has_shared = {
                        #[cfg(feature = "std")]
                        {
                            self.shared_globals.is_some()
                        }
                        #[cfg(not(feature = "std"))]
                        {
                            false
                        }
                    };
                    if !is_a_prefix
                        && !has_shared
                        && (matches!(&value, Value::Text(_))
                            || (!self.dialect.policy().parser.legacy_commands
                                && matches!(&value, Value::Int(_) | Value::Float(_))))
                    {
                        let key = the_borrowed_key(name);
                        if self.scopes.is_empty() {
                            if let Some(Value::Text(lhs)) = self.variables.get_mut(&*key) {
                                match &value {
                                    Value::Text(rhs) => lhs.push_str(rhs.as_str()),
                                    other => lhs.push_str(&other.to_text()),
                                }
                                return Ok(Value::Text(lhs.clone()));
                            }
                        } else {
                            let plain_local = self.macro_overlays.is_empty()
                                && self
                                    .declarations
                                    .last()
                                    .map(|frame| {
                                        frame.statics.is_empty()
                                            && frame.globals.is_empty()
                                            && !frame.assume_global
                                    })
                                    .unwrap_or(true)
                                && self.super_globals.is_empty()
                                && !self.the_scopes_around_are_shared();
                            if plain_local
                                && let Some(scope) = self.scopes.last()
                            {
                                let mut map = scope.borrow_mut();
                                if let Some(Value::Text(lhs)) = map.get_mut(&key) {
                                    match &value {
                                        Value::Text(rhs) => lhs.push_str(rhs.as_str()),
                                        other => lhs.push_str(&other.to_text()),
                                    }
                                    return Ok(Value::Text(lhs.clone()));
                                }
                            }
                        }
                    }
                }
                // The value that is there before the write: the variable
                // of the script, or the built-in variable of the same
                // name. The plain write does not read it: `x := 0` puts the
                // value without asking what was there, and a loop of plain
                // writes does not pay for a read on every turn.
                let current = if matches!(op, AssignOp::Set) {
                    None
                } else {
                    match self.lookup(name) {
                        Some(value) => Some(value),
                        None => match self.the_built_in_variable(name) {
                            Some(Ok(value)) => Some(value),
                            // A name that the runtime owns has a value before the
                            // first loop runs: the index of the turn is zero.
                            // Measured on the binary of v2.0.19,
                            // the compound operator reads the value that is
                            // there, and it does not say that the variable has
                            // no value.
                            _ => self.the_value_of_a_variable_of_the_runtime(name),
                        },
                    }
                };
                let stored = self.apply_assign(op, name, current, value, line)?;
                // A built-in variable that the dialect lets a script write
                // is converted the way the dialect converts it: the value
                // that is written is the value the name keeps.
                let stored = match crate::variables::the_kind_of_the_write(name) {
                    Some(kind) => crate::variables::the_written_value(kind, &stored, line)
                        .map_err(RuntimeFailure::Error)?,
                    None => stored,
                };
                let stored = self.the_value_kept_by_a_variable(stored);
                // The buffer and the capacity are written before the value:
                // the capacity that the variable had when the text does not
                // fit is the capacity of the value that it held before.
                self.the_text_is_written_into_the_buffer(name, &stored);
                self.assign(name, stored.clone());
                Ok(stored)
    }

    /// The write of a property, and the value that was written.
    /// Whether `class` is a plain `Object` or an accessor-free, non-struct
    /// user class without inheritance, allowing direct own-property reads/writes
    /// of scalar values without walking accessors or class chains.
    #[inline]
    pub(super) fn class_has_no_accessors(&self, class: &str) -> bool {
        if class == "object" {
            return true;
        }
        if let Some(def) = self.classes.get(class) {
            return !def.is_struct && def.accessors.is_empty() && def.extends.is_none();
        }
        false
    }

    /// Execute a property assignment node, handling optional chaining skip
    /// (`?.`) and v2.1 null-coalescing assignment (`o.a ??= expr`) with
    /// missing-property initialization and RHS short-circuiting.
    pub(super) fn write_a_property_node(
        &mut self,
        target: &Node,
        name: &MemberName,
        op: AssignOp,
        value: &Node,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let prefetched_target = if target_contains_maybe(target) {
            let target_value = self.evaluate(target)?;
            if self.dialect.policy().parser.the_chain_may_be_skipped
                && matches!(target_value, Value::Unset | Value::Skipped)
            {
                return Ok(Value::Unset);
            }
            Some(target_value)
        } else {
            None
        };
        if op == AssignOp::CoalesceSet {
            let target_value = match prefetched_target {
                Some(val) => val,
                None => self.evaluate(target)?,
            };
            if self.dialect.policy().parser.the_chain_may_be_skipped
                && matches!(target_value, Value::Unset | Value::Skipped)
            {
                return Ok(Value::Unset);
            }
            let member = self.the_name_of_the_member(name, line)?;
            match self.read_property(&target_value, &member, line) {
                Ok(Value::Unset) | Ok(Value::Skipped) => {}
                Ok(existing) => return Ok(existing),
                Err(failure) if the_member_is_missing(&failure) => {}
                Err(failure) => return Err(failure),
            }
            let evaluated = self.evaluate(value)?;
            let prev_com_quoted = if self.dialect.is_the_v1() {
                let flags = vec![self.the_node_is_a_quoted_text(value)];
                Some(core::mem::replace(&mut self.com_quoted_args, flags))
            } else {
                None
            };
            let write_res = self.write_property(&target_value, &member, evaluated.clone(), line);
            if let Some(prev) = prev_com_quoted {
                self.com_quoted_args = prev;
            }
            write_res?;
            return Ok(evaluated);
        }
        let evaluated = self.evaluate(value)?;
        let member = self.the_name_of_the_member(name, line)?;
        let prev_com_quoted = if self.dialect.is_the_v1() {
            let flags = vec![self.the_node_is_a_quoted_text(value)];
            Some(core::mem::replace(&mut self.com_quoted_args, flags))
        } else {
            None
        };
        let write_res = self.write_a_property(target, &member, op, evaluated, prefetched_target, line);
        if let Some(prev) = prev_com_quoted {
            self.com_quoted_args = prev;
        }
        write_res
    }

    /// Execute an index assignment node, short-circuiting the RHS for v2.1
    /// `??=` when the item is already set, and initializing missing keys/slots.
    /// The method a call names, on the value the target of the call is.
    ///
    /// A field of an instance of the `Struct` of the AHK_H takes the call
    /// itself: `str.name.GetCapacity()` asks the field, and not the text
    /// the field reads as.
    pub(super) fn call_the_method_of_a_target(
        &mut self,
        target: &Node,
        name: &str,
        arguments: &[Node],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if let Node::Property {
            target: inner,
            name: MemberName::Text(field),
            line: field_line,
        } = target
            && self.dialect.policy().runtime.carries_the_struct_instance
            && !matches!(inner.as_ref(), Node::Super { .. })
        {
            let value = self.evaluate(inner)?;
            if crate::h::struct_object::is_an_instance(&value) {
                let values = self.evaluate_all(arguments)?;
                if let Some(result) =
                    crate::h::struct_object::call_on(&value, field, name, &values, self, *field_line)
                {
                    return result;
                }
                return Err(self.no_method(&value, name, line));
            }
            let field = self.read_property(&value, field, *field_line)?;
            return self.call_method_on(&field, name, arguments, line);
        }
        let target_value = self.evaluate(target)?;
        self.call_method_on(&target_value, name, arguments, line)
    }

    pub(super) fn write_an_index_node(
        &mut self,
        target_value: &Value,
        keys: &[Value],
        op: AssignOp,
        value: &Node,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if op == AssignOp::CoalesceSet {
            self.the_no_value_is_tolerated = self.the_v2_1_mode_is_carried();
            let read_res = self.read_item(target_value, keys, line);
            self.the_no_value_is_tolerated = false;
            match read_res {
                Ok(Value::Unset) | Ok(Value::Skipped) => {}
                Ok(existing) => return Ok(existing),
                Err(failure)
                    if the_member_is_missing(&failure)
                        && !(self.dialect.policy().runtime.the_v2_1_mode_is_carried
                            && the_item_has_no_value(&failure)) => {}
                Err(failure) => return Err(failure),
            }
            let evaluated = self.evaluate(value)?;
            return self.set_item(target_value, keys, AssignOp::Set, evaluated, line);
        }
        let evaluated = self.evaluate(value)?;
        self.set_item(target_value, keys, op, evaluated, line)
    }

    pub(super) fn write_the_property_of_the_base(
        &mut self,
        name: &str,
        op: AssignOp,
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if let Some(class_object) = self.the_super_class_object() {
            let this = self.the_this();
            let stored = match op {
                AssignOp::Set => value,
                _ => {
                    let (current, _) =
                        self.read_the_property_of_the_base_with(name, &[], line)?;
                    self.apply_assign(op, name, Some(current), value, line)?
                }
            };
            if let Some(base) = self.the_base_of_the_running_method()
                && let Some((defining, access)) = self.find_accessor_in(&base, name, true)
            {
                let Some(setter) = &access.setter else {
                    return Err(RuntimeFailure::Detailed(
                        RuntimeError {
                            message: "Property is read-only.".to_string(),
                            line,
                        },
                        Detail {
                            what: String::new(),
                            extra: name.to_string(),
                        },
                    ));
                };
                self.call_the_body_of_an_accessor_in(
                    &defining,
                    &this,
                    &access,
                    setter,
                    line,
                    &[],
                    Some(&stored),
                )?;
                return Ok(stored);
            }
            if let Some(prop) = self.find_class_chain_property(&class_object, name)
                && matches!(&prop, Value::Object(obj) if obj.borrow().class == DESCRIPTOR)
            {
                self.the_write_of_the_descriptor(&prop, &this, stored.clone(), name, line)?;
                return Ok(stored);
            }
            self.write_property(&class_object, name, stored.clone(), line)?;
            return Ok(stored);
        }
        let stored = match op {
            AssignOp::Set => value,
            _ => {
                let current = self.read_the_property_of_the_base(name, line)?;
                self.apply_assign(op, name, Some(current), value, line)?
            }
        };
        let base = self.the_base_of_the_running_method();
        let this = self.the_this();
        if let Some(base) = base {
            if let Some((defining, access)) = self.find_accessor_in(&base, name, false) {
                let Some(setter) = &access.setter else {
                    return Err(RuntimeFailure::Detailed(
                        RuntimeError {
                            message: "Property is read-only.".to_string(),
                            line,
                        },
                        Detail {
                            what: String::new(),
                            extra: name.to_string(),
                        },
                    ));
                };
                self.call_the_body_of_an_accessor_in(
                    &defining,
                    &this,
                    &access,
                    setter,
                    line,
                    &[],
                    Some(&stored),
                )?;
                return Ok(stored);
            }
            if let Some((defining, method)) = self.find_method_in(&base, "__set") {
                let args = if self.dialect.is_the_v1() {
                    vec![Value::Text(name.to_string().into()), stored.clone()]
                } else {
                    let params = self.the_params(&[], line)?;
                    vec![Value::Text(name.to_string().into()), params, stored.clone()]
                };
                self.call_method_with(&defining, &method, &this, &args, line)?;
                return Ok(stored);
            }
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: format!(
                "This value of type \"{}\" has no property named \"{name}\".",
                self.the_class_of_this()
            ),
            line,
        }))
    }

    pub(super) fn write_a_property(
        &mut self,
        target: &Node,
        name: &str,
        op: AssignOp,
        value: Value,
        prefetched_target: Option<Value>,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if let Node::Super { .. } = target {
            return self.write_the_property_of_the_base(name, op, value, line);
        }
        let target_value = match prefetched_target {
            Some(val) => val,
            None => self.evaluate(target)?,
        };
        // Fast path: in-place integer `+=` / `-=` on an existing scalar
        // property of a plain `Object` or accessor-free user class instance.
        if matches!(op, AssignOp::Add | AssignOp::Subtract)
            && let (Value::Object(object), Value::Int(rhs)) = (&target_value, &value) {
                let key = the_borrowed_key(name);
                if &*key != "base" && &*key != "__class" {
                    let mut borrowed = object.borrow_mut();
                    if borrowed.class != "prototype"
                        && !borrowed.properties.contains_key(CLASS_NAME)
                        && self.class_has_no_accessors(&borrowed.class)
                        && let Some(prop) = borrowed.properties.get_mut(&*key)
                            && let Value::Int(lhs) = &mut prop.value {
                                let updated = if matches!(op, AssignOp::Add) {
                                    lhs.wrapping_add(*rhs)
                                } else {
                                    lhs.wrapping_sub(*rhs)
                                };
                                *lhs = updated;
                                return Ok(Value::Int(updated));
                            }
                }
            }
        // Measured on the binary of v2.0.19: the compound
        // operators read the property before they write it, and a property
        // that is not there is an error that names the property: the write
        // never happens, and the setter of the object is not called.
        // Plain `:=` does not read the old value (which would also invoke a
        // getter unnecessarily).
        let current = match op {
            AssignOp::Set => None,
            _ => Some(self.read_property(&target_value, name, line)?),
        };
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 does not write the property when the value that is there is not
        // a number: the `a.b += 2` of the "abc" leaves the property as it
        // was.
        if self
            .dialect
            .the_compound_write_of_a_thing_that_is_not_a_number_is_dropped()
            && !matches!(op, AssignOp::Set | AssignOp::Concat)
            && let Some(current) = &current
                && !self.the_value_is_a_number_of_the_v1(current) {
                    return Ok(current.clone());
                }
        let stored = self.apply_assign(op, name, current, value, line)?;
        self.write_property(&target_value, name, stored.clone(), line)?;
        if self.dialect.is_the_v1()
            && let Some(meta_ret) = self.v1_set_return.take()
        {
            return Ok(meta_ret);
        }
        Ok(stored)
    }

    /// The recursion is a rail: a script that calls itself for ever stops
    /// here, and says so.
    ///
    /// There are two bounds. The depth is the one of the tree: the tree
    /// stops at 1 000 nested calls, with "Function recursion limit
    /// exceeded." -- the words of the release. The stack is the other
    /// one: the frames of the tree are heavier than the ones of v2, and
    /// a host with a small stack would run out of it before the depth
    /// says so.
    pub(super) fn enter_call(&mut self, line: u32) -> Result<(), RuntimeFailure> {
        if self.depth >= Self::MAX_DEPTH || self.stack_used() > self.stack_budget {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Function recursion limit exceeded.".into(),
                line,
            }));
        }
        self.depth += 1;
        Ok(())
    }

    /// The call is over: the depth goes down.
    pub(super) fn leave_call(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// How much stack the run has used since the runtime was made.
    pub(super) fn stack_used(&self) -> usize {
        self.stack_base.abs_diff(Self::stack_here())
    }

    /// Where the stack is right now.
    ///
    /// The address of a local is the address of the stack: the marker is
    /// not read, and the compiler is told that it may not fold the address
    /// away.
    pub(super) fn stack_here() -> usize {
        let marker = 0u8;
        core::hint::black_box(&marker) as *const u8 as usize
    }

    /// The call of a name, with the values of the arguments already
    /// there.
    ///
    /// The name may be a function of the script or a built-in.
    /// The number of the parameters of a function value.
    ///
    /// A callback is called with the parameters it has: one written with a
    /// single parameter is called with the item alone, and one written with
    /// two is called with the item and the place of it. The count is read
    /// out of the function itself, and not out of the object that holds it,
    /// because a closure keeps its function under a name of its own and the
    /// object does not carry the flags of the parameters.
    /// The function that a function value holds, if the runtime knows it.
    ///
    /// A callback is the function itself: the metadata of it -- the names
    /// of the parameters -- is read out of the function, and not out of the
    /// object that holds it.
    pub(crate) fn the_names_of_the_parameters_of_a_function(&self, value: &Value) -> Vec<String> {
        let Value::Object(object) = value else {
            return Vec::new();
        };
        let name = {
            let borrowed = object.borrow();
            match borrowed.value_of(CLOSURE).map(|value| value.to_text()) {
                Some(kept) => kept,
                None => borrowed
                    .value_of("name")
                    .map(|value| value.to_text())
                    .unwrap_or_default(),
            }
        };
        let function = self
            .function_in_a_variable(&name)
            .or_else(|| self.functions.get(&name.to_lowercase()).cloned());
        match function {
            Some(function) => function
                .parameters
                .iter()
                .map(|parameter| parameter.name.clone())
                .collect(),
            None => Vec::new(),
        }
    }

    pub(crate) fn the_count_of_the_parameters_of_a_function(&self, value: &Value) -> usize {
        let Value::Object(object) = value else {
            return 0;
        };
        // The object carries the numbers of the parameters as properties:
        // the smallest and the largest, and the largest is the count of the
        // parameters the call may give, the optional ones included.
        if let Some(count) = object
            .borrow()
            .value_of("maxparams")
            .and_then(|value| value.to_text().trim().parse::<usize>().ok())
        {
            return count;
        }
        let name = {
            let borrowed = object.borrow();
            match borrowed.value_of(CLOSURE).map(|value| value.to_text()) {
                Some(kept) => kept,
                None => borrowed
                    .value_of("name")
                    .map(|value| value.to_text())
                    .unwrap_or_default(),
            }
        };
        if let Some(function) = self.function_in_a_variable(&name) {
            return function.parameters.len();
        }
        if let Some(function) = self.functions.get(&name.to_lowercase()).cloned() {
            return function.parameters.len();
        }
        // A built-in or the reference of a method: the object carries the
        // flags of its parameters, one for each of them.
        if let Some(Value::List(flags)) = object.borrow().value_of(PARAMETERS) {
            return flags.len();
        }
        0
    }

    /// The number of the parameters that the callback of a function gets
    /// when the count is left out.
    ///
    /// The `RegisterCallback` uses it when the number of the parameters
    /// is left out: the callback takes the parameters that the function
    /// requires, and the ones that the function declares as optional are
    /// left out.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the hook of a
    /// `WH_GETMESSAGE` whose function declares three parameters and one
    /// optional gets three parameters from the machine, and the fourth
    /// is empty. A hook of a script says the same thing of itself:
    /// "without the count, the optional hwnd is never passed".
    pub fn the_number_of_parameters_of(&self, name: &str) -> Option<usize> {
        self.functions
            .get(&name.to_lowercase())
            .map(|function| {
                function
                    .parameters
                    .iter()
                    .filter(|parameter| parameter.is_required())
                    .count()
            })
    }

    /// The number of the parameters that a function of the script
    /// declares, the optional ones included.
    ///
    /// The `RegisterCallback` refuses a count that is bigger than this
    /// one, and the count that it takes when the script leaves it out is
    /// the number of the parameters that the function requires.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the callback of
    /// a function of two parameters is refused when the script asks for
    /// four, and the callback of a function of two required parameters
    /// and two optional ones is accepted when the script asks for four.
    pub fn the_declared_parameters_of(&self, name: &str) -> Option<usize> {
        self.functions
            .get(&name.to_lowercase())
            .map(|function| function.parameters.len())
    }

    pub(crate) fn call_named(
        &mut self,
        name: &str,
        values: &[Value],
        line: u32,
        route: Route,
    ) -> Result<Value, RuntimeFailure> {
        self.call_named_with_the_holes(name, values, &[], line, route)
    }

    /// The call of a function by its name, with the places of the arguments
    /// that are holes.
    pub(crate) fn call_named_with_the_holes(
        &mut self,
        name: &str,
        values: &[Value],
        missing: &[bool],
        line: u32,
        route: Route,
    ) -> Result<Value, RuntimeFailure> {
        // A function that is written inside another one is a variable of
        // the scope around it, and the call finds it there.
        if let Some(function) = self.function_in_a_variable(name) {
            return self.call_function_with(&function, values, line, route, missing);
        }
        if let Some(function) = self.functions.get(&name.to_lowercase()).cloned() {
            return self.call_function_with(&function, values, line, route, missing);
        }
        self.call_builtin(name, values, line, route)
    }

    /// The places of the arguments of the call of a method of a class of the
    /// runtime that are holes.
    pub(crate) fn take_the_holes_of_the_arguments(&mut self) -> Vec<bool> {
        core::mem::take(&mut self.the_holes_of_the_arguments)
    }

    pub(crate) fn set_the_holes_of_the_arguments(&mut self, holes: Vec<bool>) {
        self.the_holes_of_the_arguments = holes;
    }

    /// The function a variable holds, if it holds one.
    pub(super) fn function_in_a_variable(&self, name: &str) -> Option<Rc<Function>> {
        let value = self.lookup_variable(name)?;
        let Value::Object(object) = &value else {
            return None;
        };
        let object = object.borrow();
        if !matches!(object.class.as_str(), "func" | "closure") {
            return None;
        }
        // A closure is kept under a name of its own.
        if let Some(closure) = object.value_of(CLOSURE) {
            return self
                .functions
                .get(&closure.to_text().to_lowercase())
                .cloned();
        }
        let function_name = object.value_of("name")?.to_text().to_lowercase();
        self.functions.get(&function_name).cloned()
    }

    /// The failure of a call that does not have the number of the
    /// arguments the function wants.
    ///
    /// A call that the script wrote is checked when the script loads,
    /// and the failure names the function: "Too few parameters passed
    /// to function.\n     Specifically: Abs". A call that goes through a
    /// value is checked when the call runs, and the failure is the one
    /// of the run: the name of the function goes in the `Extra`.
    pub(crate) fn the_arity_failure(
        &self,
        message: &str,
        name: &str,
        route: Route,
        line: u32,
    ) -> RuntimeFailure {
        match route {
            Route::Written => RuntimeFailure::Error(RuntimeError {
                message: format!("{message}\n     Specifically: {name}"),
                line,
            }),
            Route::ThroughValue => RuntimeFailure::Detailed(
                RuntimeError {
                    message: message.to_string(),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: name.to_string(),
                },
            ),
            Route::ThroughTheCall => RuntimeFailure::Detailed(
                RuntimeError {
                    message: message.to_string(),
                    line,
                },
                // The call went through the `Call` method of a value, and
                // v2 names that method in the `What`.
                Detail {
                    what: "Func.Prototype.Call".to_string(),
                    extra: name.to_string(),
                },
            ),
        }
    }

    /// The legacy command of the v1: `Msg, text`.
    ///
    /// The parameters of a command of the v1 are texts, and the shape of
    /// the command says what each one of them is: the value of an
    /// expression, the name of a variable of the script, or the name of
    /// the variable that the command writes into.
    ///
    /// Measured on the binary of v1.1.37.02: `StringLen, n,
    /// hello` is five when `hello` is a variable of the script, and zero
    /// when it is not: the second parameter of that command is the *name*
    /// of a variable.
    pub(crate) fn the_legacy_command(
        &mut self,
        name: &str,
        parameters: &[crate::ast::LegacyParameter],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // The `Critical` of the v1: the thread of the run is critical, and
        // nothing interrupts it while it is -- the hotkeys, the timers and
        // the handlers of the messages wait for it to end.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02 (the case
        // `ACT_CRITICAL` of `script.cpp`): the word that is omitted or
        // blank is the same as "On", the word "On" is the same as "On",
        // a number that is not a zero is the same as "On", and everything
        // else -- "Off", the zero and any other text -- turns it off.
        if self.dialect.is_the_v1() && name.eq_ignore_ascii_case("critical") {
            let word = match parameters.first() {
                Some(crate::ast::LegacyParameter::Text(text)) => text.trim().to_string(),
                Some(crate::ast::LegacyParameter::Expression(node)) => {
                    self.evaluate(node)?.to_text().trim().to_string()
                }
                None => String::new(),
            };
            let flag = if word.is_empty() || word.eq_ignore_ascii_case("on") {
                16
            } else {
                the_leading_number_of(&word).unwrap_or(0)
            };
            self.set_the_critical_flag(flag);
            return Ok(Value::Int(0));
        }
        let Some(builtin) =
            self.the_builtin_of_the_kind(name, crate::builtins::BuiltinKind::Command)
        else {
            // The name is not a command of the dialect: the line holds no
            // action, and it is named.
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "This line does not contain a recognized action.\n     Specifically: {name}"
                ),
                line,
            }));
        };
        // Measured on v1.1.37.02: `SetEnv, Var, Value` applies `AutoTrim` only
        // when the value parameter is legacy text (`SetEnv, a, %x%`), NEVER
        // when it is a forced expression (`SetEnv, a, % "  hi  "` or `% x`).
        if self.dialect.is_the_v1() && name.eq_ignore_ascii_case("setenv") {
            let target = match parameters.first() {
                Some(param) => self.the_parameter_of_a_legacy_command(builtin, 0, param, line)?,
                None => {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "the output of the SetEnv is missing.".to_string(),
                        line,
                    }));
                }
            };
            let answer = match parameters.get(1) {
                None => Value::Text("".into()),
                Some(crate::ast::LegacyParameter::Expression(node)) => self.evaluate(node)?,
                Some(crate::ast::LegacyParameter::Text(raw)) => {
                    self.the_value_of_a_legacy_assignment(raw, line)?
                }
            };
            self.write_reference(&target, answer.clone());
            return Ok(answer);
        }
        let values = self.the_parameters_of_a_legacy_command(builtin, parameters, line)?;
        self.call_the_row(builtin, &values, line, Route::Written)
    }

    /// The values of the parameters of a command of the v1.
    ///
    /// The shape of the command says what the text of each one of them is.
    pub(crate) fn the_parameters_of_a_legacy_command(
        &mut self,
        builtin: &'static crate::builtins::Builtin,
        parameters: &[crate::ast::LegacyParameter],
        line: u32,
    ) -> Result<Vec<Value>, RuntimeFailure> {
        let mut values = Vec::with_capacity(parameters.len());
        for (index, parameter) in parameters.iter().enumerate() {
            values.push(self.the_parameter_of_a_legacy_command(builtin, index, parameter, line)?);
            // Measured on the binary of v1.1.37.02: the operand that is not
            // there stops the parameter that holds it, and the command goes
            // on with the parameters that come after it -- the
            // `StringReplace, out, % (1,,2), % F2(), x` runs `F2()`, and the
            // command itself runs.
            self.the_blank_of_the_line = TheBlankOfTheLine::No;
        }
        Ok(values)
    }

    /// The condition of a command of the v1 that has a body.
    ///
    /// The row of the command answers the condition, and the shape of the
    /// command says what the text of each parameter of it is.
    pub(super) fn the_condition_of_a_legacy_if(
        &mut self,
        name: &str,
        parameters: &[String],
        line: u32,
    ) -> Result<bool, RuntimeFailure> {
        let Some(builtin) = self.builtin(name) else {
            return Ok(false);
        };
        // The command of the v1 that has a body takes texts: the haystack
        // and the needle are texts.
        let parameters: Vec<crate::ast::LegacyParameter> = parameters
            .iter()
            .map(|text| crate::ast::LegacyParameter::Text(text.clone()))
            .collect();
        let values = self.the_parameters_of_a_legacy_command(builtin, &parameters, line)?;
        let answer = self.call_the_row(builtin, &values, line, Route::Written)?;
        Ok(answer.truthy())
    }

    /// The value of a parameter of a command of the v1.
    ///
    /// The shape of the command says what the text of the parameter is.
    pub(super) fn the_parameter_of_a_legacy_command(
        &mut self,
        builtin: &'static crate::builtins::Builtin,
        index: usize,
        parameter: &crate::ast::LegacyParameter,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        match builtin.parameters.get(index) {
            // The name of a variable of the script: the command writes into
            // it, and the reference is the alias of that variable.
            //
            // The v1: the name can be dereferenced -- the `IniRead, %var%, ...`
            // writes into the variable whose name is the value of `var`.
            //
            // Measured on the binary of v1.1.37.02: the
            // `IniRead, %var%, ...` of a key that is not there writes the
            // default into the variable that `var` names, and the `RegRead,
            // %var%, ...` of a value that is not there writes the empty text
            // into it. Before this, the tree wrote the answer into a variable
            // whose name was the text `%var%`, and a script of the v1
            // lost every setting that it reads with that form -- the
            // `ShowAdvToolbar` among them, and with it the toolbar of the
            // viewer.
            Some(crate::builtins::Parameter::Output) => {
                // Measured on the binary of v1.1.37.02: the name of the
                // output variable written as `%var%` alone is the value of
                // `var` (the double dereference of the script), while a name
                // that only holds substitutions -- `%pref%%i%` -- is the
                // substituted text and writes in the scope of the function
                // that runs: inside a function the `StringLen, %pref%%i%,
                // abc` writes the local `loc1` and leaves the global empty.
                let raw = the_text_of_the_parameter(parameter);
                let trimmed = raw.trim();
                let one_dereference = trimmed
                    .strip_prefix('%')
                    .and_then(|rest| rest.strip_suffix('%'))
                    .is_some_and(|inner| !inner.contains('%'));
                let (name, dereferenced) = if one_dereference {
                    self.the_name_of_the_output(trimmed, line)?
                } else {
                    let text = match parameter {
                        crate::ast::LegacyParameter::Text(text) => {
                            self.the_substitution_of_the_v1(text, line)?
                        }
                        other => the_text_of_the_parameter(other).to_string(),
                    };
                    (text.trim().to_string(), false)
                };
                // The v1: the double dereference writes into the scope of the
                // script, and not into the scope of the function that runs.
                //
                // Measured on the binary of v1.1.37.02: the
                // `IniRead, %var%, ...` of a function writes into the variable
                // of the script that `var` names, and the local of the
                // function keeps its value.
                let (scope, owner) = if dereferenced {
                    (Scope::Global, None)
                } else {
                    (self.the_scope_of(&name), self.the_owner_of_the_static(&name))
                };
                Ok(Value::Reference(Box::new(Reference {
                    name,
                    scope,
                    alias: true,
                    owner,
                    scope_cell: self.scope_cell_of(scope),
                    prop_ref: None,
                })))
            }
            // The name of a variable of the script: the value of it is the
            // parameter.
            Some(crate::builtins::Parameter::Variable) => {
                // Measured on the binary of v1.1.37.02: the parameter that
                // is written with the percent sign and the space is an
                // expression, and the command reads the text of the value
                // of it and not a variable of that name: `s := "abc"` and
                // `StringLen, n, % s` is three, `StringLen, n, % "xyz"` is
                // three, and `StringLen, n, % 255 + 0` under `SetFormat,
                // Integer, H` counts the "0xFF" (four).
                if let crate::ast::LegacyParameter::Expression(node) = parameter {
                    let value = self.evaluate(node)?;
                    let text = self.the_text_of(&value);
                    return Ok(Value::Text(text.into()));
                }
                // Measured on the binary of v1.1.37.02: the name of the
                // input variable takes the substitution of the v1:
                // `name := "s"` and `StringLen, n, %name%` reads the
                // variable `s`.
                let name = match parameter {
                    crate::ast::LegacyParameter::Text(text) => {
                        self.the_substitution_of_the_v1(text, line)?
                    }
                    other => the_text_of_the_parameter(other).to_string(),
                };
                match self.lookup(&name) {
                    Some(value) => Ok(value),
                    // A built-in variable is a variable of the script too:
                    // the `IfEqual, A_Gui, name` reads the value of A_Gui.
                    None => match self.the_built_in_variable(&name) {
                        Some(Ok(value)) => Ok(value),
                        Some(Err(error)) => Err(RuntimeFailure::Error(error)),
                        // Measured on the binary of v1.1.37.02: a
                        // variable that has no value is blank, and it is not a
                        // failure.
                        None if self.dialect.policy().runtime.unset_is_blank => Ok(Value::Text("".into())),
                        None => Err(self.the_unassigned_failure(&name, line)),
                    },
                }
            }
            // Measured on the binary of v1.1.37.02: the
            // parameter that wants a number is an expression: the `Sleep,
            // 100+50` waits for a hundred and fifty milliseconds.
            _ => match parameter {
                crate::ast::LegacyParameter::Expression(node) => self.evaluate(node),
                // The text of the parameter, with the substitution of the v1.
                crate::ast::LegacyParameter::Text(text) => {
                    Ok(Value::Text((self.the_substitution_of_the_v1(text, line)?).into()))
                }
            },
        }
    }

    /// The name of the variable that the output of a command writes into.
    ///
    /// The v1: the name of the output can be dereferenced. The `IniRead,
    /// %var%, ...` writes into the variable whose name is the value of
    /// `var`, and not into a variable whose name is the text `%var%`.
    ///
    /// Measured on the binary of v1.1.37.02: the `IniRead,
    /// %var%, ...` of a key that is not there writes the default into the
    /// variable that `var` names, and the `RegRead, %var%, ...` of a value
    /// that is not there writes the empty text into it.
    ///
    /// A name that has no value names no variable: the answer goes nowhere,
    /// and the v1 says nothing about it.
    ///
    /// The answer carries whether the name was dereferenced: the double
    /// dereference of the v1 writes into the scope of the script.
    pub(super) fn the_name_of_the_output(
        &mut self,
        text: &str,
        line: u32,
    ) -> Result<(String, bool), RuntimeFailure> {
        let trimmed = text.trim();
        let inner = trimmed
            .strip_prefix('%')
            .and_then(|rest| rest.strip_suffix('%'))
            .map(|name| name.trim())
            .filter(|name| !name.is_empty());
        let Some(inner) = inner else {
            return Ok((trimmed.to_string(), false));
        };
        Ok((
            match self.the_value_of_the_substitution(inner, line)? {
                Some(value) => self.the_text_of(&value).trim().to_string(),
                None => String::new(),
            },
            true,
        ))
    }

    /// The count of the loop.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// count of the `Loop` of the v1 is the text that the script wrote, with
    /// the substitution of the v1, and the loop is skipped when the text is
    /// not a number: the `loop n` is skipped.
    pub(super) fn the_count_of_the_loop(&mut self, node: &Node, line: u32) -> Result<i64, RuntimeFailure> {
        if self.dialect.the_count_of_the_loop_is_a_number()
            && let Node::Literal {
                value: crate::ast::LiteralValue::Text(text),
                ..
            } = node
            {
                let text = self.the_substitution_of_the_v1(text, line)?;
                return Ok(crate::v1::the_count_of_the_loop(&text));
            }
        Ok(self.evaluate(node)?.to_number().unwrap_or(0.0) as i64)
    }
}

impl<'a> Runtime<'a> {

    /// The functions the language carries.
    pub(super) fn call_builtin(
        &mut self,
        name: &str,
        values: &[Value],
        line: u32,
        route: Route,
    ) -> Result<Value, RuntimeFailure> {
        let Some(builtin) =
            self.the_builtin_of_the_kind(name, crate::builtins::BuiltinKind::Function)
        else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Call to nonexistent function.".into(),
                line,
            }));
        };
        // Measured on the binary of v1.1.37.02: a built-in that the `Call` of
        // a value reaches checks no number of arguments -- the
        // `Func("StrLen").Call(1, 2)` and the `Func("StrLen").Call(1, 2, 3)`
        // both answer the length of the first argument, and the
        // `Func("SubStr").Call("abcdef", 2)` answers what it answers when the
        // parameter that has a default is left out. The call is made only
        // when every parameter that has no default has an argument: the
        // `Func("StrLen").Call()` and the `Func("SubStr").Call("abcdef")` are
        // not made, and the answer is the empty text. The hole of an argument
        // is the empty text: the `Func("StrLen").Call(,,2)` answers zero and
        // the `Func("StrLen").Call(1,,2)` answers one.
        if self.dialect.is_the_v1()
            && matches!(route, Route::ThroughTheCall | Route::ThroughValue)
        {
            if values.len() < builtin.min as usize {
                return Ok(Value::Text("".into()));
            }
            // The arguments that the built-in does not take are left out: the
            // table says 255 when it takes any number of them.
            let max = self
                .dialect
                .the_maximum_of_a_builtin(builtin.name, builtin.max);
            let keep = if max < 255 { max as usize } else { usize::MAX };
            let values: Vec<Value> = values.iter().take(keep).cloned().collect();
            return self.call_the_row(builtin, &values, line, route);
        }
        self.call_the_row(builtin, values, line, route)
    }

    /// The call of the built-in of this row.
    ///
    /// The row is the one of the dialect that runs, and its column of the
    /// shape says what each parameter is: a value, a reference that the
    /// caller passes, the name of a variable of the script, or the name of
    /// the variable that the built-in writes into.
    pub(super) fn call_the_row(
        &mut self,
        builtin: &'static crate::builtins::Builtin,
        values: &[Value],
        line: u32,
        route: Route,
    ) -> Result<Value, RuntimeFailure> {
        // The arity is in the table, so the check is the same for every
        // built-in and it says what AutoHotkey says. A dialect may resolve a
        // name from a library of its own -- the `MCodeH` of the h2 -- and
        // check the call at the handler, the way the fork checks a function
        // of a library at the call.
        let least = self.dialect.the_minimum_of_a_builtin(builtin.name, builtin.min);
        if values.len() < least as usize {
            return Err(self.the_arity_failure(
                "Too few parameters passed to function.",
                builtin.name,
                route,
                line,
            ));
        }
        // The table says 255 when the built-in takes any number of them, and
        // the v1 has no complaint for a command that takes more parameters
        // than it needs.
        let max = self
            .dialect
            .the_maximum_of_a_builtin(builtin.name, builtin.max);
        if max < 255 && values.len() > max as usize {
            return Err(self.the_arity_failure(
                "Too many parameters passed to function.",
                builtin.name,
                route,
                line,
            ));
        }
        // A reference is for the parameters that are written back: the
        // rest want a value, and v2 says which parameter got one and what
        // the built-in wanted there.
        //
        // The column of the shape says which parameters are written back:
        // the reference of the v2, and the output of the v1.
        // The built-in that says itself which parameters take a reference
        // asks in its own handler.
        //
        // Measured on the binary of v1.1.37.02: the v1 does
        // not check the kind of the arguments -- the built-in of the v1
        // takes the text that holds a number, and it does not fail -- so the
        // two checks below are the ones of the v2.
        // Measured on the binary of v2.0.19: an argument that is
        // the absent value `unset` gives the parameter no value at all -- a
        // required parameter is missing, and a parameter that is left out takes
        // its default. A parameter that the call leaves out is the absent value
        // too: the hole between two commas. The built-in reads it the way it
        // reads a parameter that is not there -- the text of it is the empty
        // text and the number of it is none -- and the one that has a default
        // of its own for a parameter (`StrReplace` for the case of the case and
        // for the limit) reads the default.
        if values.iter().any(|value| matches!(value, Value::Unset)) {
            for (index, value) in values.iter().enumerate() {
                if !matches!(value, Value::Unset) {
                    continue;
                }
                if self.builtin_omitted_arg_is_missing(builtin, index) {
                    return Err(self.the_missing_parameter("", line));
                }
            }
        }
        let checks_the_kind = self.dialect.the_built_in_checks_the_kind_of_its_arguments();
        // The v1 does not check the kind of the arguments, and the parameter
        // that wants a number takes the number that the text of it starts
        // with: the dialect converts the arguments before the body of the
        // built-in runs.
        //
        // Measured on the binary of v1.1.37.02.
        let converted = if checks_the_kind {
            None
        } else {
            self.the_numbers_that_the_arguments_hold(builtin.name, values)
        };
        let values = converted.as_deref().unwrap_or(values);
        if checks_the_kind && crate::builtins::has_wants(builtin.name) {
            let decides = crate::builtins::decides_references(builtin.name);
            for (index, value) in values.iter().enumerate() {
                if !matches!(value, Value::Reference(_))
                    || builtin.writes_back(index)
                    || decides
                    || crate::builtins::refuses_itself(builtin.name)
                {
                    continue;
                }
                if matches!(
                    crate::builtins::wants(builtin.name, index),
                    crate::builtins::Wants::Declared(TypeName::VarRef)
                ) {
                    continue;
                }
                let message = match crate::builtins::wants(builtin.name, index) {
                    crate::builtins::Wants::Declared(kind) => {
                        requires(index + 1, builtin.name, kind, value)
                    }
                    crate::builtins::Wants::Checked(kind) => expects_a_kind(kind, value),
                    crate::builtins::Wants::Reference(_) => continue,
                    crate::builtins::Wants::Value => continue,
                };
                return Err(RuntimeFailure::Detailed(
                    RuntimeError { message, line },
                    Detail {
                        what: builtin.name.to_string(),
                        extra: String::new(),
                    },
                ));
            }
            for (index, value) in values.iter().enumerate() {
                if matches!(value, Value::Reference(_) | Value::Unset) {
                    continue;
                }
                let message = match crate::builtins::wants(builtin.name, index) {
                    crate::builtins::Wants::Declared(kind) => {
                        if accepts(kind, value) {
                            continue;
                        }
                        if kind == TypeName::String
                            && matches!(value, Value::Object(_))
                            && self.dialect.an_object_has_no_text()
                        {
                            continue;
                        }
                        requires(index + 1, builtin.name, kind, value)
                    }
                    crate::builtins::Wants::Checked(kind) => {
                        if is_of_the_kind(kind, value) {
                            continue;
                        }
                        expects_a_kind(kind, value)
                    }
                    crate::builtins::Wants::Reference(wants) => {
                        if self.dialect.policy().parser.the_struct_keyword_is_known
                            && matches!(value, Value::Object(object) if object.borrow().class.eq_ignore_ascii_case("propref"))
                        {
                            continue;
                        }
                        wants_a_reference(index + 1, builtin.name, wants, value)
                    }
                    crate::builtins::Wants::Value => continue,
                };
                let what = match crate::builtins::wants(builtin.name, index) {
                    crate::builtins::Wants::Reference(_) => String::new(),
                    _ => builtin.name.to_string(),
                };
                return Err(RuntimeFailure::Detailed(
                    RuntimeError { message, line },
                    Detail {
                        what,
                        extra: the_extra_of_the_value(value),
                    },
                ));
            }
        }
        // A command may declare fewer parameters than it needs: the table
        // of the binary says how many the command takes, and the command
        // says which one it cannot do without. The refusal of v2 names
        // the parameter and not the count, and it comes after the kind of
        // the values that are there: the dialect converts the arguments
        // before the body of the function runs.
        for number in self
            .dialect
            .the_parameters_that_may_not_be_left_out(builtin.name)
        {
            if values.len() < *number as usize {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: format!(
                            "Parameter #{number} of {} must not be omitted in this case.",
                            builtin.name
                        ),
                        line,
                    },
                    // The name of the built-in goes in the `What` of the
                    // failure, the way it goes in the failure of a value
                    // that is not the one that was wanted.
                    //
                    // Measured on the binary of v2.0.19.
                    Detail {
                        what: builtin.name.to_string(),
                        extra: String::new(),
                    },
                ));
            }
        }
        let answered = (builtin.handler)(self, values, line, builtin.variant);
        if let Err(error) = answered {
            // A command that found no target answers the empty text when the
            // script turned the failure of a target off.
            if self.the_target_error_is_off(&error.message) {
                return Ok(Value::Text("".into()));
            }
            // A built-in that throws a value does not answer: the value
            // waits for the caller, and the failure of the built-in is
            // not the reason the script stopped.
            if let Some(value) = self.take_the_thrown_value() {
                return Err(RuntimeFailure::Thrown(value, error.line));
            }
            // The failure of a built-in carries the name of the built-in
            // in the `What`, and the value of the parameter that failed
            // in the `Extra`.
            let extra = self.the_extra_of_the_failure(builtin, &error, values);
            return Err(RuntimeFailure::Detailed(
                error,
                Detail {
                    what: builtin.name.to_string(),
                    extra,
                },
            ));
        }
        Ok(self.the_compat_translation(answered.unwrap()))
    }

    /// The numbers that the arguments of the built-in hold.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 does not
    /// check the kind of the arguments, and the parameter that wants a number
    /// takes the number that the text of it starts with -- "65abc" is 65 --
    /// and the hex of the v1 is a number: "0x10" is 16.
    ///
    /// The answer is nothing when every argument that wants a number already
    /// holds one.
    pub(super) fn the_numbers_that_the_arguments_hold(
        &self,
        name: &str,
        values: &[Value],
    ) -> Option<Vec<Value>> {
        let mut numbers: Option<Vec<Value>> = None;
        for (index, value) in values.iter().enumerate() {
            if !self.dialect.the_parameter_wants_a_number(name, index) {
                continue;
            }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the parameter that keeps its text is not a number, and the
            // command reads the text of it: the amount of the `EnvAdd` that
            // is "5abc" is not a number.
            if self.dialect.the_parameter_keeps_its_text(name, index) {
                continue;
            }
            // The hole of the second parameter of the `VarSetCapacity` is
            // the `SYM_MISSING` of the v1: the built-in fills the capacity
            // that the variable has, and not the zero. Keep the absent
            // value so that the handler sees the hole.
            if matches!(value, Value::Unset) && name.eq_ignore_ascii_case("VarSetCapacity") {
                continue;
            }
            // A number is the number that it is.
            if matches!(value, Value::Int(_) | Value::Float(_)) {
                continue;
            }
            // The count of the `StringMid` that is blank is the count that
            // is left out: the L mode takes the start for it, and the zero
            // is the count zero. The other parameters that want a number
            // take the blank as the zero (`SetDefaultMouseSpeed, abc` of a
            // variable that is not there is the zero).
            if name.eq_ignore_ascii_case("StringMid")
                && index == 3
                && self.the_text_of(value).trim().is_empty()
            {
                continue;
            }
            // Measured on the binary of v1.1.37.02: the parameter that wants
            // a number reads the number of a command of the v1 -- the hex
            // when the text starts with "0x", and the digits at the start of
            // the text otherwise: the "1.5e1" of the `StringGetPos` offset is
            // one and the "2abc" is two. The seconds of the `ClipWait` are
            // the ones of the machine clock, and the fraction of them counts:
            // the "0.5" is half a second.
            let text = self.the_text_of(value);
            let number = if name.eq_ignore_ascii_case("ClipWait") && index == 0 {
                crate::v1::the_number_at_the_start_of_a_text(&text).unwrap_or(Value::Int(0))
            } else {
                Value::Int(crate::v1::the_whole_number_at_the_start_of_a_text(&text).unwrap_or(0))
            };
            let numbers = numbers.get_or_insert_with(|| values.to_vec());
            numbers[index] = number;
        }
        numbers
    }

    /// The desktop the script drives.
    pub(crate) fn desktop(&mut self) -> &mut (dyn crate::runtime::Desktop + 'a) {
        unsafe { &mut *self.desktop }
    }

    /// The menu of the script is shown at a place, and the callback of the
    /// item that was chosen is the answer.
    ///
    /// The runtime is kept in a place of the thread while the menu is
    /// shown: the machine calls the callbacks of the script while the
    /// menu is open (the hook of the messages of a script of the v1
    /// sees the `WM_INITMENUPOPUP` of the dropdown), and the callbacks
    /// run the script.
    ///
    /// The re-entry is the one of a callback of a foreign interface: the
    /// machine is busy with the menu while the callback runs, and the
    /// runtime is not used by the caller until the menu goes away.
    #[cfg(feature = "std")]
    pub(crate) fn the_menu_of_the_script_is_shown(
        &mut self,
        menu: u64,
        x: Option<i32>,
        y: Option<i32>,
    ) -> Result<Option<String>, String> {
        let position = x.zip(y);
        if let Some(prepared) = self.desktop().prepare_menu_show(menu, position) {
            let runner = prepared?;
            let chosen = {
                let _guard = crate::callback::guard_current(self);
                runner()
            };
            return Ok(chosen?.and_then(|id| self.desktop().resolve_menu_chosen(menu, id)));
        }
        let desktop: *mut (dyn crate::runtime::Desktop + 'a) = self.desktop();
        let _guard = crate::callback::guard_current(self);
        match (x, y) {
            (Some(x), Some(y)) => unsafe { (*desktop).menu_show_at(menu, x, y) },
            _ => unsafe { (*desktop).menu_show(menu) },
        }
    }

    /// The menu of the script is shown, and the runtime is kept for the
    /// thread while it is shown: the machine calls the script back while
    /// the menu is open, and the callback of the machine finds the runtime
    /// and runs the function of the script.
    ///
    /// The target of the tree has no thread of the machine and no callback
    /// of it, and the runtime is not kept for it.
    #[cfg(not(feature = "std"))]
    pub(crate) fn the_menu_of_the_script_is_shown(
        &mut self,
        menu: u64,
        x: Option<i32>,
        y: Option<i32>,
    ) -> Result<Option<String>, String> {
        match (x, y) {
            (Some(x), Some(y)) => self.desktop().menu_show_at(menu, x, y),
            _ => self.desktop().menu_show(menu),
        }
    }

    /// The directory where the run started, when the runtime knows it.
    ///
    /// The desktop says it when the runtime is made, and the runtime keeps
    /// it: a script that changes the working directory does not change the
    /// one where the run began.
    pub(crate) fn initial_working_dir(&self) -> Option<&str> {
        self.initial_working_dir.as_deref()
    }

    /// The file of the file-reading loop that runs, when it has one.
    ///
    /// Measured on the binary of v2.0.19: the name of the
    /// file of a `FileAppend` may be left out inside the body of a `Loop
    /// Read` that has a file of its own, and the text goes to that file.
    pub(crate) fn the_output_file_of_the_loop(&self) -> Option<&str> {
        self.loop_output_files
            .last()
            .map(|path| path.as_str())
            .filter(|path| !path.is_empty())
    }

    /// The file of the loop of the files that runs.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name of the file of the commands of the files of the v1 may be left
    /// out, and the file of the loop that runs is the one that is used.
    pub(crate) fn the_file_of_the_loop(&self) -> Option<String> {
        self.lookup("A_LoopFileLongPath")
            .map(|value| value.to_text())
            .filter(|path| !path.is_empty())
    }

    /// The pause the script asked for.
    pub(crate) fn sleep_ms(&mut self, millis: u64) {
        // While the script waits, the events of the COM arrive: the
        // machine calls the script by the queue of the thread of the
        // apartment, and the queue only moves when the thread looks at
        // it.
        if let Err(failure) = self.run_the_events_of_the_com(millis) {
            // A failure of the function of an event during the wait does
            // not stop the script: the tree says it in a note and goes
            // on with the wait.
            let message = the_message_of(&failure);
            self.note(format!("the function of the event failed: {message}"));
        }
        self.clock.sleep_ms(millis)
    }

    /// The events of the COM that the machine gave.
    ///
    /// The apartment of the thread of the script pumps the messages of the
    /// thread while it waits (`CoWaitForMultipleHandles` with the flag of
    /// the input), and the machine may call the script back while it does:
    /// the runtime is kept for the thread, so that the callback of the
    /// machine finds it and runs the function of the script.
    ///
    /// The desktop is called by its pointer, the way
    /// `the_events_of_the_machine_are_taken` calls it.
    #[cfg(feature = "std")]
    pub(super) fn the_events_of_the_com_are_taken(&mut self, wait_ms: u64) -> Vec<crate::desktop::ComEvent> {
        if let Some(pump) = self.desktop().prepare_com_events_pump(wait_ms) {
            {
                let _guard = crate::callback::guard_current(self);
                pump();
            }
            return self.desktop().drain_com_events();
        }
        let desktop: *mut (dyn crate::runtime::Desktop + 'a) = self.desktop();
        let _guard = crate::callback::guard_current(self);
        unsafe { (*desktop).com_events_are_taken(wait_ms) }
    }

    /// The events of the COM, and the runtime is not kept for the thread:
    /// the target of the tree has no callback of the machine.
    #[cfg(not(feature = "std"))]
    pub(super) fn the_events_of_the_com_are_taken(&mut self, wait_ms: u64) -> Vec<crate::desktop::ComEvent> {
        self.desktop().com_events_are_taken(wait_ms)
    }

    /// The events of the COM that the machine gave, and the functions of
    /// the script that receive them.
    ///
    /// The name of the event is the prefix of the connection and the name
    /// of the member, and the function of the script that takes it is the
    /// one with that name.
    pub(crate) fn run_the_events_of_the_com(&mut self, wait_ms: u64) -> Result<(), RuntimeFailure> {
        let events = self.the_events_of_the_com_are_taken(wait_ms);
        for event in events {
            let Some(function) = self.the_function_of_the_script(&event.name) else {
                // The machine gave an event that the script does not
                // take: the v2 lets it pass.
                continue;
            };
            // The arguments of the call, and the object that fired the
            // event goes last -- the way the v2.0.33 puts it in the
            // first place of the reversed array of the machine.
            let object = crate::classes::comvalue::the_value(event.object, event.kind, 0);
            let mut values: Vec<Value> = event
                .arguments
                .iter()
                .map(|argument| match argument {
                    crate::desktop::ComValue::Number(number) => {
                        // The truncation is the one of the crate: the
                        // standard library is not always there.
                        if *number == crate::math::trunc(*number)
                            && number.abs() < (i64::MAX as f64)
                        {
                            Value::Int(*number as i64)
                        } else {
                            Value::Float(*number)
                        }
                    }
                    crate::desktop::ComValue::Text(text) => Value::Text(text.clone().into()),
                    crate::desktop::ComValue::Pointer(pointer) => Value::Int(*pointer as i64),
                })
                .collect();
            values.push(object);
            let answer = crate::classes::func::call_the_value(&function, &values, self, 0);
            match answer {
                Some(Ok(_)) | None => {}
                Some(Err(failure)) => return Err(failure),
            }
        }
        Ok(())
    }

    /// The milliseconds the clock says, for a built-in that needs a
    /// number that is not the same every time.
    ///
    /// The clock is the one the host gave us: on a hosted platform it is
    /// the monotonic clock, and on a target with no `std` it is
    /// whatever the embedder supplied. It is not a wall clock, so a
    /// built-in that wants the date and the time cannot use it.
    pub(crate) fn now_ms(&self) -> u64 {
        self.clock.now_ms()
    }

    /// The milliseconds since the machine was started, and the clock of the
    /// run on a platform that does not say.
    pub(crate) fn tick_count(&self) -> u64 {
        self.clock.since_the_machine_started().unwrap_or_else(|| self.clock.now_ms())
    }

    /// The hotkeys of the script.
    pub(crate) fn hotkeys(&mut self) -> &mut Vec<crate::hotkeys::Hotkey> {
        &mut self.hotkeys
    }

    /// Run the body of a label of the script.
    ///
    /// The statements are the ones of the script: the pump of the machine
    /// lends them to the runtime while it runs, and the body of a label is
    /// found among them. A label that the script does not have is a
    /// failure with the reason of the v1.
    pub(crate) fn run_the_body_of_a_label(
        &mut self,
        name: &str,
        statements: &[Node],
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let Some(place) = the_place_of_the_label(statements, name) else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: self.the_message_of_a_label_that_is_not_there(name),
                line,
            }));
        };
        let body = the_body_of_a_label(statements, place);
        // The subroutine of the label of a hotkey of the v1 runs in a thread
        // of its own, the way the subroutine of a timer does.
        self.the_labels_that_run.push(TheLabelThatRuns {
            name: name.to_string(),
            frames: self.frames.len(),
            a_thread_of_its_own: true,
        });
        let answer = self.run_the_body_of_a_hotkey(&body);
        self.the_labels_that_run.pop();
        answer
    }

    /// The hotkeys of the script, for reading.
    ///
    /// The runner has no keyboard of its own, so the table is what a test can
    /// read after `Suspend`: the command is observable through this, through
    /// `A_IsSuspended`, and not through a firing.
    pub fn the_hotkeys(&self) -> &[crate::hotkeys::Hotkey] {
        &self.hotkeys
    }

    /// Whether the hotkeys of the script are suspended.
    pub fn is_suspended(&self) -> bool {
        self.suspended
    }

    /// Whether the script is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Whether the thread of the script is critical.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: `A_IsCritical` is
    /// sixteen when the thread is critical and zero when it is not -- the
    /// number is the flag of the thread and not a boolean.
    pub fn is_critical(&self) -> bool {
        self.the_thread_is_critical()
    }

    /// Suspend the hotkeys of the script, or resume them.
    ///
    /// Measured on the binary of v2.0.19: `Suspend 1` stops a
    /// hotkey that is not exempt from firing, and a hotkey of a
    /// `#SuspendExempt` section keeps firing; `Suspend 0` gives every hotkey
    /// back the state it had before the suspend, which is the state the
    /// `Hotkey` function may have set to Off.
    ///
    /// The runner has no keyboard, so nothing fires here: the table and
    /// `A_IsSuspended` are what says the command did what it asked for.
    pub fn set_suspended(&mut self, suspended: bool) {
        if suspended == self.suspended {
            return;
        }
        self.suspended = suspended;
        for (at, hotkey) in self.hotkeys.iter_mut().enumerate() {
            let exempt = self.hotkey_is_exempt.get(at).copied().unwrap_or(false);
            if suspended {
                if let Some(was) = self.hotkey_was_enabled.get_mut(at) {
                    *was = hotkey.enabled;
                }
                if !exempt {
                    hotkey.enabled = false;
                }
            } else if let Some(was) = self.hotkey_was_enabled.get(at) {
                hotkey.enabled = *was;
            }
        }
    }

    /// Pause the script, or unpause it.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// The function the script asks to run when it ends.
    ///
    /// The name is the one the script wrote, and the line is the line of
    /// the statement that registered it.
    ///
    /// v2 keeps one entry for a callback: registering the same function
    /// again does not make it run twice.
    pub(crate) fn set_exit_callback(&mut self, name: &str, line: u32) {
        self.set_exit_callback_value(Callback {
            name: name.to_string(),
            target: None,
            line,
        });
    }

    /// Register a resolved callback value for exit, deduplicating by target/name.
    pub(crate) fn set_exit_callback_value(&mut self, callback: Callback) {
        match self
            .exit_callbacks
            .iter_mut()
            .find(|existing| existing.matches(&callback))
        {
            Some(existing) => {
                existing.line = callback.line;
                if callback.target.is_some() {
                    existing.target = callback.target;
                }
            }
            None => self.exit_callbacks.push(callback),
        }
    }

    /// The function the script asks to run when a failure is not caught.
    pub(crate) fn set_error_callback(&mut self, name: &str, line: u32) {
        self.set_error_callback_value(Callback {
            name: name.to_string(),
            target: None,
            line,
        });
    }

    /// Register a resolved callback value for errors, deduplicating by target/name.
    pub(crate) fn set_error_callback_value(&mut self, callback: Callback) {
        match self
            .error_callbacks
            .iter_mut()
            .find(|existing| existing.matches(&callback))
        {
            Some(existing) => {
                existing.line = callback.line;
                if callback.target.is_some() {
                    existing.target = callback.target;
                }
            }
            None => self.error_callbacks.push(callback),
        }
    }

    /// The callback of the exit that has this name is not called any more.
    pub(crate) fn remove_exit_callback(&mut self, name: &str) {
        let probe = Callback {
            name: name.to_string(),
            target: None,
            line: 0,
        };
        self.remove_exit_callback_value(&probe);
    }

    /// Remove a resolved exit callback registration.
    pub(crate) fn remove_exit_callback_value(&mut self, callback: &Callback) {
        self.exit_callbacks
            .retain(|existing| !existing.matches(callback));
    }

    /// The callback of the error that has this name is not called any more.
    pub(crate) fn remove_error_callback(&mut self, name: &str) {
        let probe = Callback {
            name: name.to_string(),
            target: None,
            line: 0,
        };
        self.remove_error_callback_value(&probe);
    }

    /// Remove a resolved error callback registration.
    pub(crate) fn remove_error_callback_value(&mut self, callback: &Callback) {
        self.error_callbacks
            .retain(|existing| !existing.matches(callback));
    }

    /// Put a callback before the ones that are registered, or after them.
    pub(crate) fn order_exit_callback(&mut self, name: &str, before: bool) {
        let probe = Callback {
            name: name.to_string(),
            target: None,
            line: 0,
        };
        self.order_exit_callback_value(&probe, before);
    }

    /// Reorder a resolved exit callback registration.
    pub(crate) fn order_exit_callback_value(&mut self, callback: &Callback, before: bool) {
        let Some(at) = self
            .exit_callbacks
            .iter()
            .position(|existing| existing.matches(callback))
        else {
            return;
        };
        let entry = self.exit_callbacks.remove(at);
        if before {
            self.exit_callbacks.insert(0, entry);
        } else {
            self.exit_callbacks.push(entry);
        }
    }

    pub(crate) fn order_error_callback(&mut self, name: &str, before: bool) {
        let probe = Callback {
            name: name.to_string(),
            target: None,
            line: 0,
        };
        self.order_error_callback_value(&probe, before);
    }

    /// Reorder a resolved error callback registration.
    pub(crate) fn order_error_callback_value(&mut self, callback: &Callback, before: bool) {
        let Some(at) = self
            .error_callbacks
            .iter()
            .position(|existing| existing.matches(callback))
        else {
            return;
        };
        let entry = self.error_callbacks.remove(at);
        if before {
            self.error_callbacks.insert(0, entry);
        } else {
            self.error_callbacks.push(entry);
        }
    }

    /// The function of the script that a callback names.
    ///
    /// v2 wants a function object, and the prototype of the function has
    /// to take the two parameters of the callback: the reason and the code
    /// for the exit, the value and the mode for the error.
    ///
    /// The three refusals are the ones of v2, measured on its binary: a
    /// value that is not an object, a value that cannot be called, and a
    /// prototype that does not take the two parameters.
    pub(crate) fn the_callback(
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
        // A value that is not an object is refused with the kind of the
        // value it is.
        let Value::Object(object) = value else {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(1, name, "an Object", value),
                line,
            });
        };
        let class = object.borrow().class.clone();
        // v2 accepts `Func`, `Closure`, `BoundFunc`, or any object implementing
        // a callable `Call` method/property.
        if !matches!(class.as_str(), "func" | "closure" | "boundfunc") {
            let has_call_method = self.find_method_on(value, "call").is_some();
            let has_call_prop = {
                let borrowed = object.borrow();
                borrowed
                    .value_of("call")
                    .is_some_and(|v| self.is_a_function(&v))
                    || self.the_call_of_the_descriptor(value, "call").is_some()
            };
            if !has_call_method && !has_call_prop {
                return Err(RuntimeError {
                    message: format!(
                        "This value of type \"{}\" has no method named \"Call\".",
                        value.type_name().name()
                    ),
                    line,
                });
            }
            return Ok(Callback {
                name: String::new(),
                target: Some(value.clone()),
                line,
            });
        }
        if class == "boundfunc" {
            return Ok(Callback {
                name: String::new(),
                target: Some(value.clone()),
                line,
            });
        }
        let borrowed = object.borrow();
        let function_name = match borrowed.value_of(CLOSURE) {
            Some(Value::Text(text)) => text.into_string(),
            _ => match borrowed.value_of("name") {
                Some(Value::Text(text)) => text.into_string(),
                _ => String::new(),
            },
        };
        // The prototype has to take the two parameters of the callback. A
        // parameter that takes the rest fits: it takes what is left.
        let takes_two = match self.functions.get(&function_name.to_lowercase()) {
            Some(function) => {
                let fewest = function
                    .parameters
                    .iter()
                    .filter(|parameter| parameter.is_required())
                    .count();
                let variadic = function
                    .parameters
                    .iter()
                    .any(|parameter| parameter.variadic);
                fewest <= 2 && (variadic || function.parameters.len() >= 2)
            }
            // A built-in has its own arity, and the same rule is asked of
            // it.
            None => {
                let fewest = number_of(&borrowed.properties, "minparams");
                let most = number_of(&borrowed.properties, "maxparams");
                let is_variadic = number_of(&borrowed.properties, "isvariadic") != 0;
                fewest <= 2 && (is_variadic || most >= 2)
            }
        };
        if !takes_two {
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

    /// Invoke a registered callback target (function, closure, boundfunc, or
    /// custom callable object implementing `Call`).
    pub(crate) fn call_callback_target(
        &mut self,
        target: &Value,
        values: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if self.is_a_function(target)
            && let Some(result) = crate::classes::func::call_the_value(target, values, self, line)
        {
            return result;
        }
        if let Some((defining, method)) = self.find_method_on(target, "call") {
            return self.call_method_with(&defining, &method, target, values, line);
        }
        if let Some(call) = self.the_call_of_the_descriptor(target, "call") {
            return self.call_the_function(&call, target, values, line);
        }
        if let Ok(held) = self.read_property(target, "Call", line)
            && self.is_a_function(&held)
        {
            return self.call_the_function(&held, target, values, line);
        }
        Err(self.no_method(target, "Call", line))
    }

    /// The functions that asked to see the failure, and what they said.
    ///
    /// The answers are the ones of v2: 0 lets the failure go on, 1 hides
    /// it, and -1 hides it and lets the thread continue.
    pub(super) fn ask_the_error_callbacks(&mut self, failure: &RuntimeFailure) -> TheError {
        let is_recursion_limit = matches!(
            failure,
            RuntimeFailure::Error(error) if error.message == "Function recursion limit exceeded."
        );
        // While the body of a `try` runs, the functions of the error are
        // not called: the catch of the script takes the failure first, and
        // the functions of the error are called only when no catch took
        // it. Recursion limit (`ExitApp`) bypasses `try/catch` (measured on
        // v2.0.33), unwinds to `depth == 0` so the Rust stack is freed before
        // invoking user callbacks, and notifies `OnError` exactly once.
        if self.error_callbacks_notified
            || self.error_callbacks.is_empty()
            || (is_recursion_limit && self.depth > 0)
            || (self.try_active > 0 && !is_recursion_limit)
        {
            return TheError::Goes;
        }
        let (value, mode) = match failure {
            // Recursion limit stops the program (`ExitApp`), measured on v2.0.33.
            RuntimeFailure::Error(error) if is_recursion_limit => {
                (self.error_value(error), "ExitApp")
            }
            // A failure of the runtime is a continuable one: the thread
            // goes on when a function says so.
            RuntimeFailure::Error(error) => (self.error_value(error), "Return"),
            RuntimeFailure::Detailed(error, detail) => {
                (self.error_value_with(error, detail), "Return")
            }
            // A value that the script threw is not a continuable failure.
            RuntimeFailure::Thrown(value, _) => (value.clone(), "Exit"),
            // The timeout of the tree stops the program.
            RuntimeFailure::Timeout(timeout) => (
                self.error_value(&RuntimeError {
                    message: timeout.to_string(),
                    line: 0,
                }),
                "ExitApp",
            ),
            _ => return TheError::Goes,
        };
        let prev_notified = self.error_callbacks_notified;
        self.error_callbacks_notified = true;
        let mut answer = 0;
        let callbacks = self.error_callbacks.clone();
        for callback in callbacks {
            // The v1 hands the handler one value: the thrown one. The mode
            // of the handler is a thing of the v2, and the callback of the
            // v1 that takes two parameters is refused when it is
            // registered.
            //
            // Measured on the binary of v1.1.37.02: the handler of the v1
            // is called with the thrown value alone.
            let values = if self.dialect.is_the_v1() {
                vec![value.clone()]
            } else {
                vec![value.clone(), Value::Text(mode.to_string().into())]
            };
            // A function that fails does not hide the failure.
            let result = if let Some(target) = &callback.target {
                self.call_callback_target(target, &values, callback.line)
            } else {
                self.call_named(&callback.name, &values, callback.line, Route::Written)
            };
            if let Ok(said) = result {
                let said = said.to_number().unwrap_or(0.0) as i64;
                if said != 0 {
                    answer = said;
                    // A function that answered stops the ones that come
                    // after it.
                    break;
                }
            }
        }
        let decision = match answer {
            1 => TheError::Hidden,
            -1 if mode == "Return" => TheError::Continues,
            -1 => TheError::Hidden,
            _ => TheError::Goes,
        };
        if matches!(decision, TheError::Continues) {
            self.error_callbacks_notified = prev_notified;
        }
        decision
    }

    /// Call a function of the script by name, with no arguments.
    ///
    /// A name that is not a function of the script is a name that does
    /// nothing: the caller of this is a hotkey, and the hotkey of a
    /// function that the script does not have is a hotkey of nothing.
    pub(crate) fn call_function_by_name(
        &mut self,
        name: &str,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let Some(function) = self.functions.get(&name.to_lowercase()).cloned() else {
            return Ok(());
        };
        self.call_function(&function, &[], line, Route::Written)
            .map(|_| ())
    }

    /// The date and the time of the machine, when the clock knows them.
    pub(crate) fn wall_clock(&self) -> Option<crate::date::WallClock> {
        self.clock.wall_clock()
    }

    /// A variable of the script, by name.
    pub(crate) fn set_global(&mut self, name: &str, value: Value) {
        let key = the_borrowed_key(name);
        if &*key == "a_index" {
            self.current_a_index = Some(value);
            return;
        }
        if &*key == "numget" {
            self.numget_shadowed = true;
        }
        self.write_shared_global(&key, &value);
        self.write_the_global(&key, value);
    }

    /// A line of the report, from the script.
    pub(crate) fn push_output(&mut self, text: String) {
        self.output.push(text);
    }

    /// The text that the script wrote to the console of the machine.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the console of the
    /// official is a text, and the writes of it are appended to that
    /// text: the `FileAppend("a", "*")` and the `FileAppend("b", "*")`
    /// leave the "ab" there, and the write that ends with a line break
    /// is not a line and an empty line. The report of the tree is a list
    /// of lines, and the console of the tree is the text of the writes.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: two writes are one
    /// text, and the line break of the first one is not a blank line
    /// between them.
    pub(crate) fn write_to_the_console(&mut self, text: String) {
        self.output.push(text.clone());
        self.console.push_str(&text);
    }

    /// Append text written to standard error (`**`).
    pub(crate) fn write_to_stderr(&mut self, text: String) {
        self.output.push(text.clone());
        self.stderr_console.push_str(&text);
    }

    /// The output of the report: the dialogs of the machine, and the
    /// writes of the console.
    ///
    /// The tree has no dialog of its own, and the text of a `MsgBox` goes
    /// to the output of the report; the console of the tree is the text
    /// that the script wrote to it, and it is in the report beside the
    /// output.
    pub(super) fn the_output_of_the_report(&mut self) -> Vec<String> {
        core::mem::take(&mut self.output)
    }

}

use super::*;

/// Methods defined on `Object.Prototype` (not `Any.Prototype`), excluded from
/// v2.1+ `Struct` instances and prototypes which derive directly from `Any`.
#[inline]
pub(super) fn is_object_only_base_method(lower: &str) -> bool {
    matches!(
        lower,
        "clone" | "ownprops" | "hasownprop" | "defineprop" | "deleteprop" | "getownpropdesc"
    )
}

/// Shallow-clone a property entry, duplicating `DefineProp` descriptor cells
/// so mutations on a cloned object's descriptor property do not leak back to
/// the original object (measured on v2.0.33).
fn clone_property_entry(property: &Property) -> Property {
    let mut cloned = property.clone();
    if let Value::Object(desc) = &property.value {
        let borrowed = desc.borrow();
        if borrowed.class == DESCRIPTOR {
            cloned.value = Value::Object(SharedCell::new(borrowed.clone()));
        }
    }
    cloned
}

impl<'a> Runtime<'a> {
    /// The base of the class where the method that runs was defined.
    pub(super) fn the_base_of_the_running_method(&self) -> Option<String> {
        let class = self.current_classes.last()?;
        self.class_chain(class).get(1).cloned()
    }

    /// The value the method that runs was called on.
    pub(super) fn the_this(&self) -> Value {
        for scope in self.scopes.iter().rev() {
            if let Some(value) = scope.borrow().get("this") {
                return value.clone();
            }
        }
        Value::Text("".into())
    }

    /// The class of the value the method that runs was called on.
    ///
    /// The name is the one the class was written with: v2 names the class
    /// of the value in its refusals.
    pub(super) fn the_class_of_this(&self) -> String {
        self.class_of(&self.the_this()).unwrap_or_default()
    }

    /// `super` in a static method is the base class object.
    ///
    /// Measured on the binary of v2.0.33 and read in its
    /// expression evaluator: `super` is resolved from the class of the method
    /// that runs. In a static method `this` is the class itself, and `super`
    /// is the class it extends -- so `super.Prototype` and the static members
    /// of the base are reached as the members of that class object. In an
    /// instance method `super` is the base prototype, read through its
    /// meta-functions, and this answers None.
    pub(super) fn the_super_class_object(&self) -> Option<Value> {
        // The class object as `this` is the mark of the static method.
        self.class_name_of(&self.the_this())?;
        let base = self.the_base_of_the_running_method()?;
        self.class_value_of(&base)
    }

    /// Find an own or inherited property stored directly on a class object
    /// chain (used by static `super` so `this` stays the caller subclass).
    pub(super) fn find_class_chain_property(&self, class_object: &Value, name: &str) -> Option<Value> {
        let lower = name.to_lowercase();
        let mut current = Some(class_object.clone());
        let mut depth = 0usize;
        while let Some(value) = current {
            if depth >= 64 {
                break;
            }
            depth += 1;
            if let Value::Object(object) = &value
                && let Some(found) = object.borrow().value_of(&lower)
            {
                return Some(found);
            }
            current = self.the_base_of_the_value(&value);
        }
        None
    }

    /// The method of the base of the class where the method was defined.
    ///
    /// `super.m()` is this one.
    pub(super) fn call_the_method_of_the_base(
        &mut self,
        name: &str,
        arguments: &[Node],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on AutoHotkey v2.0.33: in a static method, `super.M()` resolves
        // on the base class object while preserving `this` as the caller subclass
        // (including `super.__New()`, inherited static methods, callable properties,
        // and static `__Call`).
        if let Some(class_object) = self.the_super_class_object() {
            let this = self.the_this();
            let base = self.the_base_of_the_running_method();
            if let Some(base) = base.as_deref()
                && let Some((defining, method)) = self.find_the_static_method_in(base, name)
            {
                return self.call_method(&defining, &method, &this, arguments, line);
            }
            if let Some(prop) = self.find_class_chain_property(&class_object, name) {
                let resolved = match self.the_value_of_the_descriptor(&prop, &this, name, line)? {
                    Some(answer) => answer,
                    None => prop,
                };
                if self.is_a_function(&resolved) {
                    let values = self.evaluate_all(arguments)?;
                    return self.call_the_function(&resolved, &this, &values, line);
                }
            }
            if let Some(base) = base.as_deref()
                && let Some((defining, method)) = self.find_the_static_method_in(base, "__call")
            {
                let values = self.evaluate_all(arguments)?;
                let params = self.the_params(&values, line)?;
                let args = vec![Value::Text(name.to_string().into()), params];
                return self.call_method_with(&defining, &method, &this, &args, line);
            }
            return self.call_method_on(&class_object, name, arguments, line);
        }
        // Every class of v2 has an `__Init`: the automatic one that carries
        // the variables of the class. So `super.__Init()` runs the one of
        // the base, and it never fails for want of a method.
        if name.eq_ignore_ascii_case("__init") {
            let this = self.the_this();
            if let Some(base) = self.the_base_of_the_running_method() {
                let chain = self.class_chain(&base);
                self.call_the_init_of(&chain, &this, line)?;
            }
            return Ok(Value::Text("".into()));
        }
        let base_name = self.the_base_of_the_running_method();
        // Measured on AutoHotkey v1.1.37.02 and h-v1 1.1.37.02-H: `base.__New()`
        // keeps the instance as `this`, whereas `base.M()` calls the base method
        // with the base class object as `this` (unlike v2 `super.M()`).
        if self.dialect.is_the_v1()
            && !name.eq_ignore_ascii_case("__new")
            && let Some(base) = base_name.as_deref()
            && let Some(class_object) = self.class_value_of(base)
        {
            return self.call_method_on(&class_object, name, arguments, line);
        }
        let found = base_name
            .as_deref()
            .and_then(|base| self.find_method_in(base, name));
        if let Some((defining, method)) = found {
            let this = self.the_this();
            return self.call_method(&defining, &method, &this, arguments, line);
        }
        // When a user class extends a built-in class (e.g. `OrderedMap extends Map`),
        // `super.__New(...)`, `super.Clear()`, `super.Clone()`, etc. dispatch to
        // the built-in base class (or Object.Prototype methods).
        if let Some(base) = base_name {
            let this = self.the_this();
            let values = self.evaluate_all(arguments)?;
            let mut cur = Some(base.to_lowercase());
            let mut steps = 0usize;
            while let Some(cname) = cur {
                if steps >= 16 {
                    break;
                }
                steps += 1;
                if let Some(result) = crate::classes::call(&cname, name, &this, &values, self, line)
                {
                    return result;
                }
                cur = self.the_base_class_of(&cname);
            }
            if let Some(result) = self.the_base_method(&this, name, &values, line) {
                return result;
            }
            // Measured live on v2.0.33: `super.%name%(params*)` and `super.Missing(...)`
            // fall back to the base class chain's `__Call` meta-function.
            if !self.dialect.is_the_v1()
                && let Some((defining, method)) = self.find_method_in(&base, "__call")
            {
                let params = self.the_params(&values, line)?;
                let args = vec![Value::Text(name.to_string().into()), params];
                return self.call_method_with(&defining, &method, &this, &args, line);
            }
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: format!(
                "This value of type \"{}\" has no method named \"{name}\".",
                self.the_class_of_this()
            ),
            line,
        }))
    }

    /// Walk a user-defined class's `extends` chain to find the first built-in
    /// runtime class it derives from (e.g. `OrderedMap extends Map` -> `"map"`).
    pub(super) fn the_builtin_base_of(&self, class: &str) -> Option<String> {
        let mut current = class.to_lowercase();
        let mut depth = 0usize;
        while depth < 16 {
            let Some(def) = self.classes.get(&current) else {
                return (depth > 0 && crate::classes::is_type(&current)).then_some(current);
            };
            let Some(extends) = &def.extends else {
                return None;
            };
            current = extends.to_lowercase();
            depth += 1;
        }
        None
    }

    /// The property of the base, the way v2 reads it.
    ///
    /// `super.value` is this one: the base has to have the getter, and the
    /// value of the object alone is not enough.
    pub(super) fn read_the_property_of_the_base(
        &mut self,
        name: &str,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        self.read_the_property_of_the_base_with(name, &[], line)
            .map(|(value, _)| value)
    }

    /// Reads a base/super property with optional bracket parameters, returning
    /// `(value, by_meta)` so callers know whether `params` were already consumed
    /// by a parameterized property accessor or `__Get`.
    pub(super) fn read_the_property_of_the_base_with(
        &mut self,
        name: &str,
        params: &[Value],
        line: u32,
    ) -> Result<(Value, bool), RuntimeFailure> {
        // Measured on AutoHotkey v2.0.33: in a static method, `super.P` resolves
        // getters and `DefineProp` descriptors on the base class object while
        // keeping `this` as the caller subclass; plain data properties read from
        // the base class object itself.
        if let Some(class_object) = self.the_super_class_object() {
            let this = self.the_this();
            if let Some(base) = self.the_base_of_the_running_method()
                && let Some((defining, access)) = self.find_accessor_in(&base, name, true)
            {
                if let Some(getter) = &access.getter {
                    let takes_params = !access.parameters.is_empty();
                    let given = if takes_params { params } else { &[][..] };
                    let value = self.call_the_body_of_an_accessor_in(
                        &defining, &this, &access, getter, line, given, None,
                    )?;
                    return Ok((value, takes_params));
                }
                return Err(self.no_property(&this, name, line));
            }
            if let Some(value) = self.find_class_chain_property(&class_object, name) {
                if let Some(answer) =
                    self.the_value_of_the_descriptor(&value, &this, name, line)?
                {
                    return Ok((answer, false));
                }
                return Ok((value, false));
            }
            return self.read_property_fully(&class_object, name, params, line);
        }
        let base = self.the_base_of_the_running_method();
        let this = self.the_this();
        if let Some(base) = base {
            // Check base class chain for a declared property accessor (`Prop { get => ... }`)
            // before falling back to `__Get`.
            if let Some((defining, access)) = self.find_accessor_in(&base, name, false) {
                if let Some(getter) = &access.getter {
                    let takes_params = !access.parameters.is_empty();
                    let given = if takes_params { params } else { &[][..] };
                    let value = self.call_the_body_of_an_accessor_in(
                        &defining, &this, &access, getter, line, given, None,
                    )?;
                    return Ok((value, takes_params));
                }
                return Err(self.no_property(&this, name, line));
            }
            // The base has to have the getter: the property of the object
            // alone is not enough. Measured on the binary of v2.0.19 `super.value` refuses when the base only has
            // `this.value := ...`.
            if let Some((defining, method)) = self.find_method_in(&base, "__get") {
                let args = if self.dialect.is_the_v1() {
                    let mut v = vec![Value::Text(name.to_string().into())];
                    v.extend(params.iter().cloned());
                    v
                } else {
                    let p = self.the_params(params, line)?;
                    vec![Value::Text(name.to_string().into()), p]
                };
                return self
                    .call_method_with(&defining, &method, &this, &args, line)
                    .map(|value| (value, true));
            }
        }
        if self.dialect.a_member_that_is_not_there_is_answered() {
            return Ok((Value::Text("".into()), false));
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: format!(
                "This value of type \"{}\" has no property named \"{name}\".",
                self.the_class_of_this()
            ),
            line,
        }))
    }

    /// The item of the base, the way v2 reads it.
    ///
    /// `super["value"]` is this one.
    pub(super) fn read_the_item_of_the_base(
        &mut self,
        keys: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // A static method indexes the base class object.
        if let Some(class_object) = self.the_super_class_object() {
            return self.index_a_value(&class_object, keys, line);
        }
        let base = self.the_base_of_the_running_method();
        let this = self.the_this();
        if let Some(base) = base {
            if let Some((defining, access)) = self.find_accessor_in(&base, "__item", false) {
                if let Some(getter) = &access.getter {
                    return self.call_the_body_of_an_accessor_in(
                        &defining, &this, &access, getter, line, keys, None,
                    );
                }
                return Err(self.no_property(&this, "__Item", line));
            }
            if let Some((defining, method)) = self.find_method_in(&base, "__item") {
                let arguments: Vec<Node> = keys
                    .iter()
                    .map(|key| Self::the_node_of_a_value(key, line))
                    .collect();
                return self.call_method(&defining, &method, &this, &arguments, line);
            }
            if let Some(key) = keys.first() {
                let builtin = if crate::classes::is_type(&base) {
                    Some(base)
                } else {
                    self.the_builtin_base_of(&base)
                };
                if let Some(builtin) = builtin
                    && let Some(result) = crate::classes::item(&builtin, key, &this, self, line)
                {
                    return result;
                }
            }
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: format!(
                "This value of type \"{}\" has no property named \"__Item\".",
                self.the_class_of_this()
            ),
            line,
        }))
    }

    /// Write an indexed item through `super[key] := value` on the base class.
    pub(super) fn write_the_item_of_the_base(
        &mut self,
        keys: &[Value],
        op: AssignOp,
        value_node: &Node,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let rhs = self.evaluate(value_node)?;
        let stored = if op == AssignOp::Set {
            rhs
        } else {
            let current = self.read_the_item_of_the_base(keys, line)?;
            self.apply_assign(op, "__Item", Some(current), rhs, line)?
        };
        let Some(base) = self.the_base_of_the_running_method() else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "This value of type \"{}\" has no property named \"__Item\".",
                    self.the_class_of_this()
                ),
                line,
            }));
        };
        let this = self.the_this();
        if let Some((defining, access)) = self.find_accessor_in(&base, "__item", false) {
            let Some(setter) = &access.setter else {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: "Property is read-only.".to_string(),
                        line,
                    },
                    Detail {
                        what: String::new(),
                        extra: "__Item".to_string(),
                    },
                ));
            };
            self.call_the_body_of_an_accessor_in(
                &defining,
                &this,
                &access,
                setter,
                line,
                keys,
                Some(&stored),
            )?;
            return Ok(stored);
        }
        if let Some(key) = keys.first() {
            let builtin = if crate::classes::is_type(&base) {
                Some(base)
            } else {
                self.the_builtin_base_of(&base)
            };
            if let Some(builtin) = builtin
                && let Some(result) =
                    crate::classes::set_item(&builtin, key, &this, stored.clone(), self, line)
            {
                result?;
                return Ok(stored);
            }
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: format!(
                "This value of type \"{}\" has no property named \"__Item\".",
                self.the_class_of_this()
            ),
            line,
        }))
    }

    /// A method, called on a value.
    ///
    /// The class of the script answers first. A class type of the
    /// runtime answers for itself, and the two never overlap: the
    /// script cannot extend a class type of the runtime.
    pub(super) fn call_method_on(
        &mut self,
        target: &Value,
        name: &str,
        arguments: &[Node],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        self.call_method_on_inner(target, name, arguments, None, line)
    }

    pub(super) fn call_method_on_with_values(
        &mut self,
        target: &Value,
        name: &str,
        values: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        self.call_method_on_inner(target, name, &[], Some(values), line)
    }

    pub(super) fn call_method_on_inner(
        &mut self,
        target: &Value,
        name: &str,
        arguments: &[Node],
        pre_evaluated: Option<&[Value]>,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // The proxy of the decision D6 answers before anything else: the
        // calls of `ThreadObj`, of `A_ParentThread` and of the proxy of
        // `ObjShare` are calls of the script of another thread.
        #[cfg(feature = "std")]
        if crate::h::proxy::any_created() && crate::h::proxy::is_a_proxy(target) {
            let owned;
            let values = match pre_evaluated {
                Some(v) => v,
                None => {
                    owned = self.evaluate_all(arguments)?;
                    owned.as_slice()
                }
            };
            if let Some(result) = crate::h::proxy::call(name, target, values, self, line) {
                return result;
            }
        }
        if pre_evaluated.is_none() && crate::h::dynacall::any_created() {
            // The DynaCall of the AHK_H: the name of the method is the type of
            // the answer of the call under the h1, and the first argument of the
            // call under the h2. A bare variable in the place of a parameter
            // that writes one is the reference of the variable, and the call
            // writes it.
            if let Some(result) =
                self.the_call_of_a_method_of_a_dynacall(name, target, &[], arguments, line)
            {
                return result;
            }
            // The method of an object of a `DynaCall` that `ObjBindMethod` bound:
            // the `Call` of the bound value is the call of the method.
            if name.eq_ignore_ascii_case("call")
                && let Some(result) =
                    self.the_call_of_a_bound_method_of_a_dynacall(target, arguments, line)
            {
                return result;
            }
        }
        // Measured on the test suite of KeySharp and on the notes of v2.1-alpha:
        // the method of the absent value is the absent value in the dialect that
        // carries the chain of the v2.1 -- `o?.m()` does not ask for the method
        // when `o` has no value.
        // Measured on the test suite of KeySharp (the corpus script
        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the result of an
        // access that the mark passed over is passed over by the method too, and
        // the absent value that the script holds is the failure of the use.
        if self.dialect.policy().parser.the_chain_may_be_skipped {
            match target {
                Value::Skipped => return Ok(Value::Skipped),
                Value::Unset => return Err(self.the_failure_of_an_absent_value(line)),
                _ => {}
            }
        }
        // The alpha.10 `__Ref`: `obj.__Ref(name, args...)` makes a virtual
        // reference to a property or an item of the object.
        if self.dialect.policy().parser.the_struct_keyword_is_known && name.eq_ignore_ascii_case("__ref") {
            let owned;
            let values = match pre_evaluated {
                Some(v) => v,
                None => {
                    owned = self.evaluate_all(arguments)?;
                    owned.as_slice()
                }
            };
            let member = values
                .first()
                .map(|value| value.to_text().to_string())
                .unwrap_or_default();
            return Ok(crate::classes::propref::make(
                target,
                &member,
                values.get(1..).unwrap_or(&[]),
                self,
            ));
        }
        // A module is a namespace, not an object with methods: `m.F()` finds
        // the function of the module under `F` and calls it without passing
        // the module as a `this` (`ScriptModule::Invoke`, `source/script_module.cpp`).
        if let Value::Object(object) = target {
            let mod_class = {
                let borrowed = object.borrow();
                borrowed
                    .class
                    .eq_ignore_ascii_case("module")
                    .then(|| borrowed.class.clone())
            };
            if let Some(class) = mod_class
                && let Some(found) = crate::classes::module::property(&class, name, target, self, line)
            {
                let func = found?;
                if let Some(values) = pre_evaluated {
                    return if let Value::Object(fn_obj) = &func {
                        let fn_class = fn_obj.borrow().class.clone();
                        if let Some((defining, method)) = self.find_method_in(&fn_class, "call") {
                            self.call_method_with(&defining, &method, &func, values, line)
                        } else {
                            crate::classes::call_the_value(&fn_class, &func, values, self, line)
                                .unwrap_or_else(|| Err(self.no_method(&func, "Call", line)))
                        }
                    } else {
                        Err(self.no_method(&func, "Call", line))
                    };
                }
                return self.call_the_value_of(func, arguments, line);
            }
        }
        // Fast path for `arr.Push(...)` on a live Array instance without own
        // property shadowing or spread arguments: avoids method/accessor/descriptor
        // resolution and heap-allocating an argument `Vec<Value>`.
        if pre_evaluated.is_none()
            && name.eq_ignore_ascii_case("push")
            && arguments.len() <= 4
            && !self.classes.contains_key("array")
            && self.builtin_prototype_is_clean("array")
            && !arguments
                .iter()
                .any(|arg| matches!(arg, Node::Spread { .. } | Node::Empty { .. }))
            && let Value::Object(object) = target
        {
            let is_plain_array = {
                let borrowed = object.borrow();
                borrowed.class == "array"
                    && !borrowed.properties.contains_key(CLASS_NAME)
                    && !borrowed.properties.contains_key("push")
            };
            if is_plain_array {
                let mut buf: [Value; 4] = core::array::from_fn(|_| Value::Unset);
                for (slot, argument) in buf.iter_mut().zip(arguments.iter()) {
                    *slot = self.evaluate(argument)?;
                }
                let still_plain = !self.classes.contains_key("array")
                    && self.builtin_prototype_is_clean("array")
                    && {
                        let borrowed = object.borrow();
                        borrowed.class == "array"
                            && !borrowed.properties.contains_key(CLASS_NAME)
                            && !borrowed.properties.contains_key("push")
                    };
                let args_slice = &buf[..arguments.len()];
                if still_plain {
                    crate::classes::array::push_fast(target, args_slice);
                    // Measured on the binary of v1.1.37.02: the `Push` of
                    // the array of the v1 answers the new last key; in v2 it returns "".
                    if self.dialect.is_the_v1() {
                        return Ok(Value::Int(
                            crate::classes::array::the_number_of_the_places(target) as i64,
                        ));
                    }
                    return Ok(Value::Text("".into()));
                }
                return self.call_method_on_with_values(target, name, args_slice, line);
            }
        }
        if let Some((defining, method)) = self.find_method_on(target, name) {
            return match pre_evaluated {
                Some(values) => self.call_method_with(&defining, &method, target, values, line),
                None => self.call_method(&defining, &method, target, arguments, line),
            };
        }
        // A class is not an instance of itself: the call of a class value
        // makes an object of the class, the way `Map()` does, and the
        // copy of a class is a class and not an object of it.
        //
        // Measured on the binary of v2.0.19.
        if self.class_name_of(target).is_some() {
            if name.eq_ignore_ascii_case("call") {
                let class = self.class_name_of(target).unwrap_or_default();
                // Measured on the binary of AutoHotkey v1.1.37.02 the class of the v1 has no `Call`, and the
                // call of it makes nothing: the `C.Call()` is the empty
                // text. The instance of a class of the script is made with
                // the `new`.
                if self.dialect.the_call_of_a_class_makes_nothing() {
                    return Ok(Value::Text("".into()));
                }
                return self.construct(&class, arguments, line);
            }
            if name.eq_ignore_ascii_case("clone") {
                return Ok(self.clone_of_a_class(target));
            }
            // The methods of a class are the static ones, and the tree
            // hands them over as values.
            //
            // Measured on the binary of v2.0.19.
            if name.eq_ignore_ascii_case("getmethod") {
                let values = self.evaluate_all(arguments)?;
                return self.the_static_method(target, &values, line);
            }
            // A class that the class holds is a class of its own, and the
            // call of it makes an object of it.
            //
            // Measured on the binary of v2.0.19:
            // `Outer.Inner()` is an object of the class inside `Outer`.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the class of the v1 has no `Call`, and the call of the class
            // that a class holds makes nothing: the `C.D()` is the empty
            // text. The instance is made with the `new`.
            if let Some(value) = self.the_class_that_a_class_holds(target, name) {
                if self.dialect.the_call_of_a_class_makes_nothing() {
                    return Ok(Value::Text("".into()));
                }
                let class = self.class_name_of(&value).unwrap_or_default();
                return self.construct(&class, arguments, line);
            }
        }
        // A property of the class that has a getter and that takes
        // parameters: the call of it invokes the getter, and the parameters
        // of the property are the ones of the index.
        //
        // Measured on the binary of v2.0.19: `obj.value("a")`
        // is refused with "Missing a required parameter." when the property
        // takes parameters, and a property without parameters is not called
        // at all.
        if let Some(access) = self.the_accessor_of(target, name)
            && !access.parameters.is_empty() {
                let Some(getter) = &access.getter else {
                    return Err(self.no_method(target, name, line));
                };
                return self.call_the_body_of_an_accessor(target, &access, getter, line, &[], None);
            }
        // The automatic `__Init` of the class, the one that carries the
        // variables: `d.__Init()` runs it again.
        if name.eq_ignore_ascii_case("__init")
            && let Value::Object(object) = target {
                let class = object.borrow().class.clone();
                let chain = self.class_chain(&class);
                self.call_the_init_of(&chain, target, line)?;
                return Ok(Value::Text("".into()));
            }
        // Measured on the binary of AutoHotkey v1.1.37.02: the `HasKey` of
        // the v1 tells a number from its text: the `[1, 2]` has the key 1
        // and has not the key "1", and the key that is a text is the name
        // of a property.
        //
        // The number of the v1 is its text, and the value that the parser
        // gives does not tell the number from the text: the literal of the
        // argument does.
        let the_v1_match_object = matches!(
            target,
            Value::Object(object)
                if object
                    .borrow()
                    .value_of(crate::classes::regexmatchinfo::THE_STATE_OF_THE_V1)
                    .is_some()
        );
        let has_v1_base_call = self.has_v1_meta_call_on(target, name);
        if !has_v1_base_call
            && self.dialect.the_item_of_an_object_is_its_property()
            && name.eq_ignore_ascii_case("haskey")
            && !the_v1_match_object
            && let Some(answer) = self.the_haskey_of_the_v1(target, arguments, line)? {
                return Ok(answer);
            }
        if !has_v1_base_call
            && self.dialect.the_item_of_an_object_is_its_property()
            && (name.eq_ignore_ascii_case("delete") || name.eq_ignore_ascii_case("remove"))
            && let Value::Object(object) = target
            && !object.borrow().properties.contains_key("array state")
            && let Some(answer) = self.the_delete_of_the_v1(target, name, arguments, line)?
        {
            return Ok(answer);
        }
        // Measured on the binary of v1.1.37.02: every argument of a call
        // that goes through a value runs -- the `g.Call((), F())` runs `F()`
        // -- and the call is not made when one of them poisons the line: the
        // answer is the empty text, and nothing that comes after the call in
        // the line runs. The places of the arguments that are holes are kept
        // for the `Call` of a `Func`, which tells a hole from an argument
        // that is the empty text.
        let owned_values;
        let inline_one: [Value; 1];
        let inline_two: [Value; 2];
        let (values_slice, holes) = match pre_evaluated {
            Some(values) => (values, crate::bpath_prim::SmallBuf::new()),
            None if !self.dialect.is_the_v1()
                && arguments.is_empty() =>
            {
                (&[][..], crate::bpath_prim::SmallBuf::new())
            }
            None if !self.dialect.is_the_v1()
                && arguments.len() == 1
                && !matches!(arguments[0], Node::Spread { .. } | Node::Empty { .. }) =>
            {
                inline_one = [self.evaluate(&arguments[0])?];
                (&inline_one[..], crate::bpath_prim::SmallBuf::new())
            }
            None if !self.dialect.is_the_v1()
                && arguments.len() == 2
                && !matches!(arguments[0], Node::Spread { .. } | Node::Empty { .. })
                && !matches!(arguments[1], Node::Spread { .. } | Node::Empty { .. }) =>
            {
                inline_two = [self.evaluate(&arguments[0])?, self.evaluate(&arguments[1])?];
                (&inline_two[..], crate::bpath_prim::SmallBuf::new())
            }
            None => {
                let (values, holes) = if self.dialect.is_the_v1() {
                    let (values, missing, poison) =
                        self.the_arguments_of_a_call_of_the_v1(arguments, true)?;
                    if poison != TheBlankOfTheLine::No {
                        self.the_blank_of_the_line = TheBlankOfTheLine::Stops;
                        return Ok(Value::Text("".into()));
                    }
                    (values, missing)
                } else {
                    self.evaluate_the_arguments(arguments)?
                };
                owned_values = values;
                (owned_values.as_slice(), holes)
            }
        };
        let values = values_slice;
        // A property that is a descriptor may have a call of its own: the
        // property of the object shadows the method of the class.
        if let Some(call) = self.the_call_of_the_descriptor(target, name) {
            return self.call_the_function(&call, target, values, line);
        }
        // A property that has no call of its own may be a function: v2
        // asks the getter for the value of it and calls that.
        if let Some(value) = self.the_value_of_the_descriptor_for_a_call(target, name, line)?
            && self.is_a_function(&value) {
                return self.call_the_function(&value, target, values, line);
            }

        let class = match target {
            Value::Object(object) => object.borrow().class.clone(),
            _ => String::new(),
        };
        // The number of the arguments is checked here: v2 checks it when
        // the script writes the call, and the failure carries the name of
        // the method.
        let arity = crate::classes::the_arity_of(&class, name).or_else(|| {
            self.dialect
                .carries_the_member_of_the_extension(&class, name)
                .then(|| {
                    crate::extensions::the_method_of(&class, name).map(|(_, min, max)| (min, max))
                })
                .flatten()
        });
        if let Some((min, mut max)) = arity {
            if class.eq_ignore_ascii_case("array")
                && name.eq_ignore_ascii_case("delete")
                && self.dialect.the_array_has_the_methods_of_the_v1()
            {
                max = 2;
            }
            let count = values.len() as i64;
            if count < min || (max >= 0 && count > max) {
                let message = if count < min {
                    "Too few parameters passed to function."
                } else {
                    "Too many parameters passed to function."
                };
                return Err(crate::classes::the_arity_failure(
                    &class, name, message, line,
                ));
            }
        }
        // A class value is not an instance of its class: the methods of the
        // class do not answer it.
        //
        // Measured on the binary of v2.0.19: `Map.Get("a")` and
        // `Map.Clear()` are refused.
        // The classes of the `ks` dialect answer their own static
        // methods on the class value as well: `Struct.At` is a method
        // of the class itself, the way KeySharp answers it.
        if self.class_name_of(target).is_some()
            && let Some(result) = self.the_static_call_of_a_struct(&class, name, values, line) {
                return result;
            }
        if self.class_name_of(target).is_none()
            || self.dialect.carries_the_class_of_the_extension(&class)
        {
            // The `Call` of a `Func` of the v1 takes the places of the holes
            // of the arguments of the call from here, and gives them back
            // empty: no other method of a class of the runtime reads them.
            let owned_with_unset;
            let class_lower = class.to_ascii_lowercase();
            let method_lower = name.to_ascii_lowercase();
            let preserve_holes = (matches!(class_lower.as_str(), "array" | "uarray")
                && matches!(method_lower.as_str(), "push" | "__new" | "insertat"))
                || (!self.dialect.is_the_v1()
                    && ((matches!(class_lower.as_str(), "map" | "umap")
                        && matches!(method_lower.as_str(), "set" | "__new"))
                        || class_lower == "gui"
                        || class_lower.starts_with("gui.")
                        || matches!(
                            class_lower.as_str(),
                            "menu" | "menubar" | "inputhook"
                        )));
            let call_values = if self.dialect.is_the_v1()
                && class_lower == "enumerator"
                && method_lower == "next"
            {
                let mut refs = Vec::with_capacity(arguments.len());
                for (idx, arg) in arguments.iter().enumerate() {
                    if let Node::Var { name, .. } = arg {
                        let scope = self.the_scope_of(name);
                        refs.push(Value::Reference(Box::new(Reference {
                            name: name.clone(),
                            scope,
                            alias: false,
                            owner: self.the_owner_of_the_static(name),
                            scope_cell: self.scope_cell_of(scope),
                            prop_ref: None,
                        })));
                    } else if let Some(val) = values.get(idx) {
                        refs.push(val.clone());
                    }
                }
                owned_with_unset = refs;
                owned_with_unset.as_slice()
            } else if preserve_holes && holes.iter().any(|h| *h) {
                let start = if method_lower == "insertat" { 1 } else { 0 };
                let mut patched = values.to_vec();
                for (idx, (val, hole)) in patched.iter_mut().zip(holes.iter()).enumerate() {
                    if idx >= start && *hole {
                        *val = Value::Unset;
                    }
                }
                owned_with_unset = patched;
                owned_with_unset.as_slice()
            } else {
                if ((self.dialect.is_the_v1()
                    && class.eq_ignore_ascii_case("func")
                    && name.eq_ignore_ascii_case("call"))
                    || (matches!(
                        class.to_ascii_lowercase().as_str(),
                        "func" | "closure" | "boundfunc"
                    ) && matches!(name.to_ascii_lowercase().as_str(), "call" | "bind")))
                    && holes.iter().any(|&h| h)
                {
                    self.the_holes_of_the_arguments = holes.into_vec();
                }
                values
            };
            let prev_com_quoted = if self.dialect.is_the_v1()
                && crate::classes::comvalue::the_object_of(target).is_some()
                && !arguments.iter().any(|n| matches!(n, Node::Spread { .. }))
            {
                let flags: Vec<bool> = arguments
                    .iter()
                    .map(|n| self.the_node_is_a_quoted_text(n))
                    .collect();
                Some(core::mem::replace(&mut self.com_quoted_args, flags))
            } else {
                None
            };
            let result = crate::classes::call(&class, name, target, call_values, self, line)
                .or_else(|| {
                    self.the_builtin_base_of(&class).and_then(|base| {
                        crate::classes::call(&base, name, target, call_values, self, line)
                    })
                });
            if let Some(prev) = prev_com_quoted {
                self.com_quoted_args = prev;
            }
            if !self.the_holes_of_the_arguments.is_empty() {
                self.the_holes_of_the_arguments.clear();
            }
            if let Some(result) = result {
                return result;
            }
        }
        // The control object of the AHK_H (the phase H5): the exports of
        // the executable are the members of it, and the tree answers them
        // here, the way it answers the methods of a `DynaCall` above.
        if let Some(result) = crate::h::control::call(name, target, values, self, line) {
            return result;
        }
        // Measured on the binary of v2.0.33: a property that
        // holds a function is called as the method of its object --
        // `o.Hello := (*) => "hi"` and then `o.Hello()` answers "hi", and a
        // member grafted onto `Class.Prototype` is called on the instances the
        // same way. The prototype itself is apart: an instance method cannot be
        // called on it, so the property-as-function path does not answer it and
        // the refusal of the prototype below is the one that speaks.
        if self.dialect.policy().runtime.a_property_that_holds_a_function_is_a_method
            && self.the_class_of_the_prototype(target).is_none()
            && let Some(held) = self.read_held_property_without_meta(target, &name.to_lowercase(), line)?
            && self.is_a_function(&held)
        {
            return self.call_the_function(&held, target, values, line);
        }
        // The prototype of an `Any`, of a `ComObject` and of a `ComValue` is
        // not a prototype: it has no method at all.
        //
        // Measured on the binary of v2.0.19: the refusal says
        // 'This value of type "Prototype" has no method named "OwnProps".',
        // and the name of the member is not in it.
        if let Some(class) = self.the_class_of_the_prototype(target)
            && crate::classes::the_prototype_is_not_an_object(&class)
            && !matches!(
                name.to_lowercase().as_str(),
                "hasprop" | "hasmethod" | "getmethod" | "hasbase"
            )
        {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: format!(
                            "This value of type \"{}\" has no method named \"{}\".",
                            self.the_type_of(target),
                            name
                        ),
                        line,
                    },
                    Detail {
                        what: String::new(),
                        extra: String::new(),
                    },
                ));
            }
        // A method of the class cannot be called on the prototype of it: the
        // value is not an instance of the class.
        //
        // Measured on the binary of v2.0.19:
        // `Map.Prototype.Get("a")` is refused with "Expected a Map but got a
        // Prototype.".
        if let Some(class) = self.the_class_of_the_prototype(target)
            && self.the_class_has_the_method(&class, name) {
                // A method of a class of the script runs on the prototype:
                // v2 calls it, and `this` is the prototype.
                //
                // Measured on the binary of v2.0.19:
                // `D.Prototype.Say()` answers 1, and the class of the
                // value that it answers is the class of the prototype.
                if self.classes.contains_key(&class)
                    && let Some((defining, method)) = self.find_the_instance_method_in(&class, name)
                    {
                        return self.call_method_with(&defining, &method, target, values, line);
                    }
                let spelled = self.the_spelling_of_the_method_of_a_class(&class, name);
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: expected_the_class(
                            &self.the_spelling_of_the_class(&class),
                            "Prototype",
                        ),
                        line,
                    },
                    Detail {
                        what: self.the_name_of_a_member(&class, &spelled),
                        extra: String::new(),
                    },
                ));
            }
        // In v1 (measured on AutoHotkey v1.1.37.02 vs v2.0.34), both plain
        // objects with a `base` chain and class instances defining `__Call`
        // dispatch `__Call(MethodName, Args...)` BEFORE built-in v1 `Object`
        // methods (`Count`, `HasKey`, `Delete`, `Clone`, `Length`, `_NewEnum`,
        // etc.); if no `__Call` handler executes an explicit `return <expr>`,
        // execution falls through to the built-in v1 methods below.
        if self.dialect.is_the_v1() {
            if let Value::Object(obj) = target
                && obj.borrow().value_of(BASE).is_some()
                && !obj.borrow().properties.contains_key(&name.to_lowercase())
            {
                let mut flat = Vec::with_capacity(1 + values.len());
                flat.push(Value::Text(name.to_string().into()));
                flat.extend(values.iter().cloned());
                for base_obj in self.the_chain_of_the_bases(target) {
                    let handler = base_obj.borrow().value_of("__call");
                    if let Some(handler) = handler
                        && self.is_a_function(&handler)
                    {
                        let ans = self.call_the_function(&handler, target, &flat, line)?;
                        if self.last_call_returned_value {
                            return Ok(ans);
                        }
                    }
                }
            }
            let chain_methods = if let Some(class_name) = self.class_name_of(target) {
                self.find_all_methods_in(&class_name, "__call", true)
            } else {
                let meta_class = self
                    .the_class_of_the_prototype(target)
                    .unwrap_or_else(|| class.clone());
                self.find_all_methods_in(&meta_class, "__call", false)
            };
            if !chain_methods.is_empty() {
                let mut flat = Vec::with_capacity(1 + values.len());
                flat.push(Value::Text(name.to_string().into()));
                flat.extend(values.iter().cloned());
                for (defining, method) in chain_methods {
                    let ans = self.call_method_with(&defining, &method, target, &flat, line)?;
                    if self.last_call_returned_value {
                        return Ok(ans);
                    }
                }
            }
            if has_v1_base_call
                && self.dialect.the_item_of_an_object_is_its_property()
                && name.eq_ignore_ascii_case("haskey")
                && !the_v1_match_object
                && let Some(answer) = self.the_haskey_of_the_v1(target, arguments, line)?
            {
                return Ok(answer);
            }
            if has_v1_base_call
                && self.dialect.the_item_of_an_object_is_its_property()
                && (name.eq_ignore_ascii_case("delete") || name.eq_ignore_ascii_case("remove"))
                && let Value::Object(object) = target
                && !object.borrow().properties.contains_key("array state")
                && let Some(answer) = self.the_delete_of_the_v1(target, name, arguments, line)?
            {
                return Ok(answer);
            }
        }
        // Every object has the methods of the base object, except v2.1+
        // `Struct` instances and prototypes which derive directly from `Any`
        // (measured on v2.1-alpha.40) and therefore do not inherit
        // `Object.Prototype` methods (`OwnProps`, `HasOwnProp`, `Clone`,
        // `DefineProp`, `DeleteProp`, `GetOwnPropDesc`).
        if !(self.is_non_object_struct(target)
            && is_object_only_base_method(&name.to_lowercase()))
            && let Some(result) = self.base_method(target, name, values, line)
        {
            return result;
        }
        // The members that the `ks` dialect adds to the text.
        //
        // The class of a value that is not an object is the empty text, and
        // the table of the classes is asked with it -- so the members of a
        // text are asked here, with the name of the class that the dialect
        // names. The arm is after the methods of the base object, so that
        // `HasProp` and the rest of them keep working on a text.
        if matches!(target, Value::Text(_))
            && self
                .dialect
                .carries_the_member_of_the_extension("string", name)
            && let Some(result) = crate::classes::call("string", name, target, values, self, line)
            {
                return result;
            }
        // `__Call` is asked in v2 when the method is not there (v1 already ran
        // `__Call` ahead of `base_method` above).
        if !self.dialect.is_the_v1() {
            let meta_call = if let Some(class_name) = self.class_name_of(target) {
                self.find_the_static_method_in(&class_name, "__call")
            } else {
                let meta_class = self
                    .the_class_of_the_prototype(target)
                    .unwrap_or_else(|| class.clone());
                self.find_method_in(&meta_class, "__call")
            };
            if let Some((defining, method)) = meta_call {
                let params = self.the_params(values, line)?;
                let args = vec![Value::Text(name.to_string().into()), params];
                return self.call_method_with(&defining, &method, target, &args, line);
            }
        }
        // Measured on the binary of v1.1.37.02: the v1 does
        // not refuse the method that a value does not have, and the answer
        // is a blank text.
        if self.dialect.a_member_that_is_not_there_is_answered() {
            return Ok(Value::Text("".into()));
        }
        Err(self.no_method(target, name, line))
    }

    /// A method, called on a value.
    pub(super) fn call_method(
        &mut self,
        class: &str,
        method: &CompiledMethod,
        this: &Value,
        arguments: &[Node],
        line: u32,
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
            self.the_arity_of_a_method_at(class, method, values.len(), &missing, line)?;
            return self.call_method_with_missing(class, method, this, &values, line, &missing);
        }
        if !has_empty && arguments.len() <= 8 && !self.dialect.is_the_v1() {
            if self.dialect.the_call_of_a_method_checks_the_arity() {
                if !method.is_variadic && arguments.len() > method.parameters.len() {
                    let extra = self.the_name_of_the_method(class, method);
                    return Err(RuntimeFailure::Detailed(
                        RuntimeError {
                            message: "Too many parameters passed to function.".into(),
                            line,
                        },
                        Detail {
                            what: String::new(),
                            extra,
                        },
                    ));
                }
                if arguments.len() < method.required_params {
                    self.the_arity_of_a_method_at(class, method, arguments.len(), &[], line)?;
                }
            }
            return match arguments {
                [] => self.call_method_with_missing(class, method, this, &[], line, &[]),
                [a0] => {
                    let v0 = self.evaluate(a0)?;
                    self.call_method_with_missing(class, method, this, &[v0], line, &[])
                }
                [a0, a1] => {
                    let v0 = self.evaluate(a0)?;
                    let v1 = self.evaluate(a1)?;
                    self.call_method_with_missing(class, method, this, &[v0, v1], line, &[])
                }
                [a0, a1, a2] => {
                    let v0 = self.evaluate(a0)?;
                    let v1 = self.evaluate(a1)?;
                    let v2 = self.evaluate(a2)?;
                    self.call_method_with_missing(class, method, this, &[v0, v1, v2], line, &[])
                }
                _ => {
                    let mut buf: [Value; 8] = core::array::from_fn(|_| Value::Unset);
                    for (slot, argument) in buf.iter_mut().zip(arguments.iter()) {
                        *slot = self.evaluate(argument)?;
                    }
                    self.call_method_with_missing(
                        class,
                        method,
                        this,
                        &buf[..arguments.len()],
                        line,
                        &[],
                    )
                }
            };
        }
        self.the_arity_of_a_method(class, method, arguments, line)?;
        if self.dialect.is_the_v1() {
            // Measured on the binary of v1.1.37.02: every argument of a
            // method runs -- the `f.Method((), F())` runs `F()` -- and the
            // method is not made when one of them poisons the line: the
            // answer is the empty text, and nothing that comes after the call
            // in the line runs.
            let (mut values, missing, poison) =
                self.the_arguments_of_a_call_of_the_v1(arguments, true)?;
            if poison != TheBlankOfTheLine::No {
                self.the_blank_of_the_line = TheBlankOfTheLine::Stops;
                return Ok(Value::Text("".into()));
            }
            self.the_aliases_of_the_v1(arguments, &mut values, &method.parameters);
            let missing_slice = if has_empty || has_spread { missing.as_slice() } else { &[] };
            return self.call_method_with_missing(class, method, this, &values, line, missing_slice);
        }
        let mut values: crate::bpath_prim::SmallBuf<Value, 8> =
            crate::bpath_prim::SmallBuf::with_capacity(arguments.len());
        for argument in arguments {
            values.push(self.evaluate(argument)?);
        }
        self.the_aliases_of_the_v1(arguments, &mut values, &method.parameters);
        let missing: crate::bpath_prim::SmallBuf<bool, 8> = arguments
            .iter()
            .map(|argument| matches!(argument, Node::Empty { .. }))
            .collect();
        self.call_method_with_missing(class, method, this, &values, line, &missing)
    }

    /// The number of the arguments of the call of a method.
    ///
    /// Measured on the binary of v2.0.19: the failure of the
    /// arity of a method carries the name of the method in the `Extra`, and
    /// the parameter that is missing carries the name of it.
    pub(super) fn the_arity_of_a_method(
        &self,
        class: &str,
        method: &MethodDef,
        arguments: &[Node],
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let missing: Vec<bool> = arguments
            .iter()
            .map(|argument| matches!(argument, Node::Empty { .. }))
            .collect();
        self.the_arity_of_a_method_at(class, method, arguments.len(), &missing, line)
    }

    /// The number of the arguments of a method, with the count and the
    /// places that are missing already read.
    ///
    /// The count of a call that carries a spread is only known when the
    /// spread is read, and the check is the same one: a call that gives a
    /// method more arguments than it has parameters is refused, and a
    /// parameter that has no default is required.
    pub(super) fn the_arity_of_a_method_at(
        &self,
        class: &str,
        method: &MethodDef,
        count: usize,
        missing: &[bool],
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        // Measured on the binary of v1.1.37.02: the v1 does
        // not check the number of the arguments of a method, and the
        // parameters that the call does not give a value to are empty.
        if !self.dialect.the_call_of_a_method_checks_the_arity() {
            return Ok(());
        }
        // The rest of the arguments may be any number of them, and a
        // method that has one has no maximum.
        let variadic = method.parameters.iter().any(|parameter| parameter.variadic);
        if !variadic && count > method.parameters.len() {
            let extra = self.the_name_of_the_method(class, method);
            return Err(RuntimeFailure::Detailed(
                RuntimeError {
                    message: "Too many parameters passed to function.".into(),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra,
                },
            ));
        }
        // A parameter that has no default is required: v2 refuses the call
        // and says that the parameter is missing.
        for (index, parameter) in method.parameters.iter().enumerate() {
            let is_missing = missing.get(index).copied().unwrap_or(false);
            if (is_missing || index >= count) && parameter.is_required() {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: "Missing a required parameter.".into(),
                        line,
                    },
                    Detail {
                        what: String::new(),
                        extra: parameter.name.clone(),
                    },
                ));
            }
        }
        Ok(())
    }

    /// A method, called with the values of the arguments.
    ///
    /// The number of the arguments is checked the way v2 checks it: a
    /// parameter that has no default is required, and the call cannot
    /// give more arguments than the method has parameters.
    pub(super) fn call_method_with(
        &mut self,
        class: &str,
        method: &CompiledMethod,
        this: &Value,
        values: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        self.call_method_with_missing(class, method, this, values, line, &[])
    }

    /// A method, called with the values of the arguments, and with the
    /// parameters that the call does not give a value to.
    ///
    /// Measured on the binary of v2.0.19: a parameter that
    /// the command does not give a value to is a missing one, and the call
    /// is refused with "Missing a required parameter." -- the name of the
    /// parameter is in the `Extra`. A parameter that has a default takes
    /// it.
    pub(super) fn call_method_with_missing(
        &mut self,
        class: &str,
        method: &CompiledMethod,
        this: &Value,
        values: &[Value],
        line: u32,
        missing: &[bool],
    ) -> Result<Value, RuntimeFailure> {
        let variadic = method.is_variadic;
        // Measured on the binary of v1.1.37.02: the v1 does
        // not check the number of the arguments of a method.
        if self.dialect.the_call_of_a_method_checks_the_arity() {
            if !variadic && values.len() > method.parameters.len() {
                let extra = self.the_name_of_the_method(class, method);
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: "Too many parameters passed to function.".into(),
                        line,
                    },
                    Detail {
                        what: String::new(),
                        extra,
                    },
                ));
            }
            // A parameter that has no default is required: v2 refuses the
            // call and says that the parameter is missing.
            let any_unset = values
                .iter()
                .any(|value| matches!(value, Value::Unset | Value::Skipped));
            if !missing.is_empty() || any_unset || values.len() < method.required_params {
                for (index, parameter) in method.parameters.iter().enumerate() {
                    let is_missing = missing.get(index).copied().unwrap_or(false)
                        || matches!(values.get(index), Some(Value::Unset | Value::Skipped));
                    if (is_missing || values.get(index).is_none()) && parameter.is_required() {
                        return Err(RuntimeFailure::Detailed(
                            RuntimeError {
                                message: "Missing a required parameter.".into(),
                                line,
                            },
                            Detail {
                                what: String::new(),
                                extra: parameter.name.clone(),
                            },
                        ));
                    }
                }
            }
        } else {
            // Measured on the binary of v1.1.37.02: the v1
            // calls the method only when the call gives a value to every
            // parameter that has no default. Otherwise the method does not
            // run, and the answer of the call is the empty text.
            for (index, parameter) in method.parameters.iter().enumerate() {
                let is_missing = missing.get(index).copied().unwrap_or(false)
                    || matches!(values.get(index), Some(Value::Unset | Value::Skipped));
                if (is_missing || values.get(index).is_none()) && parameter.is_required() {
                    return Ok(Value::Text("".into()));
                }
            }
        }
        if method.has_numget_param {
            self.numget_shadowed = true;
        }
        let frame = self.the_name_of_a_compiled_method(class, method);
        self.enter_call(line)?;
        let scope_cell = self.take_scope();
        let any_unset = values
            .iter()
            .any(|value| matches!(value, Value::Unset | Value::Skipped));
        if missing.is_empty()
            && !any_unset
            && !method.has_by_ref
            && !method.has_optional
            && !variadic
            && values.len() == method.parameters.len()
        {
            {
                let mut scope = scope_cell.borrow_mut();
                scope.push_unique(THIS_TEXT, this.clone());
                if method.distinct_params {
                    for (key, value) in method.param_keys.iter().zip(values.iter()) {
                        scope.push_unique(key.clone(), value.clone());
                    }
                } else {
                    for (key, value) in method.param_keys.iter().zip(values.iter()) {
                        scope.insert(key.clone(), value.clone());
                    }
                }
            }
            self.scopes.push(scope_cell);
            self.current_classes.push(the_lower_text(class));
            self.frames.push(Frame {
                name: frame.clone(),
                static_key: frame,
                line,
                closed_frames: None,
                closure_depth: 0,
                own_scope: Some(self.scopes.len() - 1),
                closed_declarations: Vec::new(),
                parameters: method.param_names.clone(),
                names_of_the_body: method.names_of_the_body.clone(),
                force_local: method.force_local,
                binding_parameters: false,
            });
            self.declarations.push(method.declarations.clone());
        } else {
            scope_cell.borrow_mut().push_unique(THIS_TEXT, this.clone());
            self.scopes.push(scope_cell);
            let scope_idx = self.scopes.len() - 1;
            self.current_classes.push(the_lower_text(class));
            self.frames.push(Frame {
                name: frame.clone(),
                static_key: frame,
                line,
                closed_frames: None,
                closure_depth: 0,
                own_scope: Some(scope_idx),
                closed_declarations: Vec::new(),
                parameters: method.param_names.clone(),
                names_of_the_body: method.names_of_the_body.clone(),
                force_local: method.force_local,
                binding_parameters: true,
            });
            self.declarations.push(method.declarations.clone());
            let bind_outcome: Result<(), RuntimeFailure> = (|| {
                // The parameters that the call does not give a value to take
                // their default, and the ones that have none are empty.
                for (index, parameter) in method.parameters.iter().enumerate() {
                    let given = values.get(index);
                    let is_missing = missing.get(index).copied().unwrap_or(false)
                        || matches!(given, Some(Value::Unset | Value::Skipped));
                    if parameter.optional && (is_missing || given.is_none()) {
                        if self.dialect.policy().runtime.the_v2_1_mode_is_carried {
                            self.scopes[scope_idx]
                                .borrow_mut()
                                .insert(method.param_keys[index].clone(), Value::Unset);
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
                                self.scopes[scope_idx].borrow_mut().insert(
                                    method.param_keys[index].clone(),
                                    Value::Reference(alias),
                                );
                                continue;
                            }
                            Value::Object(ref object)
                                if self.dialect.policy().parser.the_struct_keyword_is_known
                                    && object.borrow().class.eq_ignore_ascii_case("propref") =>
                            {
                                self.scopes[scope_idx].borrow_mut().insert(
                                    method.param_keys[index].clone(),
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
                                self.scopes[scope_idx]
                                    .borrow_mut()
                                    .insert(method.param_keys[index].clone(), value);
                                continue;
                            }
                            value => {
                                return Err(RuntimeFailure::Error(RuntimeError {
                                    message: wants_a_reference(
                                        index + 1,
                                        &method.name,
                                        "a variable reference",
                                        &value,
                                    ),
                                    line,
                                }));
                            }
                        }
                    }
                    self.scopes[scope_idx]
                        .borrow_mut()
                        .insert(method.param_keys[index].clone(), value);
                }
                // The parameter that takes the rest of the arguments takes them as
                // an array, the way v2 has it.
                if variadic
                    && let Some(index) = method
                        .parameters
                        .iter()
                        .position(|parameter| parameter.variadic)
                {
                    // Measured on the binary of v1.1.37.02: the hole of a call
                    // that goes through a value is an item of the rest that is
                    // not there -- the `for` over the rest skips it, `Length()`
                    // counts it and `Count()` does not -- and the read of the
                    // place is the empty text.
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
                    self.scopes[scope_idx]
                        .borrow_mut()
                        .insert(method.param_keys[index].clone(), array);
                }
                Ok(())
            })();
            if let Err(failure) = bind_outcome {
                self.frames.pop();
                self.current_classes.pop();
                self.declarations.pop();
                self.pop_and_recycle_scope();
                self.leave_call();
                return Err(failure);
            }
            if let Some(frame) = self.frames.last_mut() {
                frame.binding_parameters = false;
            }
        }
        #[cfg(feature = "std")]
        let frame_entry_line = method.body.first().map(|n| n.line()).unwrap_or(line);
        #[cfg(feature = "std")]
        if self.trace_recorder.is_some() {
            let depth = (self.frames.len() + 1) as u16;
            let (file_index, orig_line) = self.trace_loc_for(frame_entry_line);
            let fn_name = self.frames.last().map(|f| f.name.clone()).unwrap_or_default();
            if let Some(rec) = self.trace_recorder.as_mut() {
                rec.record_call_enter_in_file(file_index, &fn_name, orig_line, depth);
            }
        }
        // The functions that are written inside the method are there
        // before the body runs.
        if method.has_nested_functions {
            self.collect_the_nested_functions(&method.body);
        }
        // The labels of the method are the scope of the method.
        self.label_scopes.push(method.labels.clone());
        let outcome = self.run_block(&method.body);
        self.label_scopes.pop();
        self.frames.pop();
        #[cfg(feature = "std")]
        if let Some(rec) = self.trace_recorder.as_mut() {
            rec.record_call_leave((self.frames.len() + 1) as u16);
        }
        self.current_classes.pop();
        self.declarations.pop();
        self.pop_and_recycle_scope();
        self.forget_the_capacities_beyond_the_stack();
        self.leave_call();
        match outcome {
            Ok(()) => {
                let answer = self.the_blank_return_of(method.has_explicit_return);
                self.last_call_was_blank_return = matches!(answer, Value::Unset);
                self.last_call_returned_value = false;
                Ok(answer)
            }
            // Measured on AutoHotkey v1.1.37.02: an explicit bare `return` in
            // `__Get`/`__Set`/`__Call` returns blank and stops propagation,
            // whereas falling off the end continues to parent handlers.
            Err(RuntimeFailure::Flow(Flow::Return(None))) => {
                let answer = self.the_blank_return_of(method.has_explicit_return);
                self.last_call_was_blank_return = matches!(answer, Value::Unset);
                self.last_call_returned_value = self.dialect.is_the_v1();
                Ok(answer)
            }
            Err(RuntimeFailure::Flow(Flow::Return(Some(value)))) => {
                let is_fat_arrow_blank = matches!(value, Value::Unset)
                    && method.body.len() == 1
                    && matches!(&method.body[0], Node::Return { fat_arrow: true, .. })
                    && self.last_call_was_blank_return;
                self.last_call_was_blank_return = is_fat_arrow_blank;
                self.last_call_returned_value = true;
                Ok(self.the_compat_translation(value))
            }
            // The jump of a `Goto` that leaves the method: the label is not
            // in the scope of the method.
            Err(RuntimeFailure::Flow(Flow::Goto {
                name,
                line,
                computed,
            })) => {
                if computed {
                    Err(self.the_failure_of_a_computed_jump(&name, &method.body, line))
                } else {
                    Err(RuntimeFailure::Fatal(self.the_label_is_not_there(
                        &name,
                        &method.body,
                        line,
                    )))
                }
            }
            Err(other) => Err(other),
        }
    }

    /// The base of a value.
    ///
    /// Measured on the binary of v2.0.19: the base of an
    /// object is the prototype of its class, the base of a class is the
    /// class that it extends, and the base of a prototype is the
    /// prototype of the class that it extends.
    pub(crate) fn the_base_of_the_value(&self, target: &Value) -> Option<Value> {
        let Value::Object(object) = target else {
            return None;
        };
        let class = object.borrow().class.clone();
        // The prototype of a class: its base is either an explicit base set by
        // the script (`Array.Prototype.base := Array2`) or the prototype of
        // the class that the class extends.
        if class == "prototype" {
            if let Some(base) = self.stored_base_of(target) {
                return matches!(base, Value::Object(_)).then_some(base);
            }
            let name = object
                .borrow()
                .value_of(CLASS_NAME)
                .map(|value| value.to_text().to_lowercase())?;
            // The chain of the `DynaCall` of the AHK_H has a prototype of the
            // `Object` of its own: measured on the binary of the v2-H,
            // `f.base.base` is not the base of an object of the script.
            if name == crate::h::dynacall::THE_CLASS {
                return self.the_prototype_of_the_object_of_the_dynacall();
            }
            let base = self.the_base_of_the_class_name(&name)?;
            return self.the_prototype_of(&base);
        }
        // A class is not an instance of itself: the base of a class is
        // the class that it extends. A base that the script wrote is the
        // base of the class, and it is an object and not a class.
        //
        // Measured on the binary of v2.0.19.
        if let Some(name) = self.class_name_of(target) {
            if let Some(base) = self.stored_base_of(target) {
                return matches!(base, Value::Object(_)).then_some(base);
            }
            return self.the_base_of_the_class(&name);
        }
        self.base_of(target)
    }

    /// The class of an instance: the class value of it.
    ///
    /// The value is the class of the script that the instance is of, and
    /// not the prototype of it: the statics of the class live in it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `Base` of an
    /// instance is the class of it, and the statics of the class are read
    /// through it.
    pub(super) fn the_class_of_an_instance(&self, target: &Value) -> Option<Value> {
        let Value::Object(object) = target else {
            return None;
        };
        // A class is not an instance of itself: the base of a class is the
        // class that it extends.
        if self.class_name_of(target).is_some() {
            return None;
        }
        let class = object.borrow().class.clone();
        if class == "prototype" {
            return None;
        }
        // A class of the runtime is not a class of the script: the base of
        // it is the base object of the v2.
        if !self.classes.contains_key(&class) {
            return None;
        }
        self.class_value_of(&class)
    }

    /// The base of a class: the class that it extends.
    ///
    /// A class of the script extends the class it names, and the base
    /// object when it names none. A class of the runtime has the bases of
    /// v2: the errors of v2 are a tree, and the `Any` is the root of it.
    pub(super) fn the_base_of_the_class(&self, name: &str) -> Option<Value> {
        if name.eq_ignore_ascii_case("any") {
            return self.the_prototype_of("class");
        }
        let base = self.the_base_of_the_class_name(name)?;
        self.class_value_of(&base)
    }

    /// The name of the class that a class extends.
    pub(super) fn the_base_of_the_class_name(&self, name: &str) -> Option<String> {
        let name = name.to_lowercase();
        if let Some(definition) = self.classes.get(&name) {
            let base = definition
                .extends
                .clone()
                .unwrap_or_else(|| "object".to_string());
            return Some(base.to_lowercase());
        }
        if self.dialect.policy().parser.the_struct_keyword_is_known {
            if name == "struct" {
                // Measured on v2.1-alpha.40: `Struct.Base == Any` and
                // `ObjGetBase(Struct.Prototype) == Any.Prototype`.
                return Some("any".to_string());
            }
            if name == "struct.ptr"
                || crate::structs::numeric(&name).is_some()
                || name == "struct.array"
            {
                return Some("struct".to_string());
            }
            if name.ends_with(".ptr") {
                // Measured on v2.1-alpha.40: `Pt.Ptr.Base == Struct.Ptr` and
                // `Pt.Ptr() is Struct.Ptr` is 1.
                return Some("struct.ptr".to_string());
            }
        }
        crate::classes::the_base_class_of_a_class(&name).map(|base| base.to_string())
    }

    /// The chain of the bases of a class.
    ///
    /// Measured on the binary of v2.0.19: the chain of a
    /// class is the chain of the classes that it extends, and it begins at
    /// the base of the class: a class is not a base of itself. A base that
    /// the script wrote replaces the chain.
    pub(super) fn the_chain_of_the_class_bases(&self, target: &Value) -> Vec<Value> {
        let mut chain: Vec<Value> = Vec::new();
        let Some(name) = self.class_name_of(target) else {
            return chain;
        };
        if self.stored_base_of(target).is_some() {
            return chain;
        }
        let mut current = self.the_base_of_the_class_name(&name);
        while let Some(class) = current {
            let Some(value) = self.class_value_of(&class) else {
                break;
            };
            let Value::Object(object) = &value else { break };
            // A class that extends itself would loop for ever.
            if chain.iter().any(|seen| match seen {
                Value::Object(other) => SharedCell::ptr_eq(other, object),
                _ => false,
            }) {
                break;
            }
            chain.push(value);
            current = self.the_base_of_the_class_name(&class);
        }
        chain
    }

    /// The prototype of a class.
    pub(crate) fn the_prototype_of(&self, class: &str) -> Option<Value> {
        let Value::Object(value) = self.class_value_of(class)? else {
            return None;
        };
        value.borrow().value_of("prototype")
    }

    /// The static method of a class, as a value.
    ///
    /// Measured on the binary of v2.0.19: every class has
    /// the methods of the base object as static ones -- `HasProp`,
    /// `HasMethod`, `GetMethod`, `HasBase`, `OwnProps`, `HasOwnProp`,
    /// `DefineProp`, `DeleteProp`, `GetOwnPropDesc` and `Clone` -- and
    /// the call of the class is one of them.
    pub(super) fn optional_param_count(arguments: &[Value]) -> Option<i64> {
        match arguments.get(1) {
            None | Some(Value::Unset | Value::Skipped) => None,
            Some(value) => Some(value.to_number().unwrap_or(0.0) as i64),
        }
    }

    pub(crate) fn method_accepts_param_count(
        method_val: &Value,
        param_count: i64,
        includes_this: bool,
    ) -> bool {
        if param_count < 0 {
            return false;
        }
        let Value::Object(obj) = method_val else {
            return true;
        };
        let borrowed = obj.borrow();
        let min = borrowed
            .value_of("minparams")
            .and_then(|v| v.to_number().map(|n| n as i64));
        let max = borrowed
            .value_of("maxparams")
            .and_then(|v| v.to_number().map(|n| n as i64));
        let (Some(min), Some(max)) = (min, max) else {
            return true;
        };
        let is_variadic = borrowed
            .value_of("isvariadic")
            .and_then(|v| v.to_number())
            .is_some_and(|n| n != 0.0);
        let effective = param_count + i64::from(includes_this);
        effective >= min && (is_variadic || effective <= max)
    }

    pub(crate) fn the_static_method(
        &self,
        target: &Value,
        arguments: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let result = self.the_static_method_inner(target, arguments, line)?;
        if !matches!(result, Value::Unset)
            && let Some(count) = Self::optional_param_count(arguments)
            && !Self::method_accepts_param_count(&result, count, true)
        {
            return Err(crate::classes::named(
                RuntimeFailure::Error(RuntimeError {
                    message: "Invalid callback function.".to_string(),
                    line,
                }),
                "GetMethod",
            ));
        }
        Ok(result)
    }

    pub(super) fn the_static_method_inner(
        &self,
        target: &Value,
        arguments: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let Some(name) = arguments.first().map(|value| value.to_text()) else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "GetMethod needs a name.".to_string(),
                line,
            }));
        };
        let lower = name.to_lowercase();
        // The prototype of a class is a property of it, and the `GetMethod`
        // of it fails with the words of the prototype.
        //
        // Measured on the binary of v2.0.19: "This value of
        // type \"Prototype\" has no method named \"Call\"."
        if lower == "prototype" {
            return Err(crate::classes::named(
                RuntimeFailure::Error(RuntimeError {
                    message: "This value of type \"Prototype\" has no method named \"Call\"."
                        .to_string(),
                    line,
                }),
                "GetMethod",
            ));
        }
        // A static method that the class declares is its own, and the
        // `GetMethod` of a class hands it over.
        //
        // Measured on the binary of v2.0.19:
        // `C.GetMethod("Say")` is a function whose name is "C.Say".
        if let Some(class) = self.class_name_of(target)
            && let Some((defining, method)) = self.find_the_static_method_in(&class, &lower) {
                return Ok(self.static_method_reference(&defining, &method));
            }
        if lower == "at"
            && let Some(class) = self.class_name_of(target)
            && self.is_struct_class_key(&class.to_lowercase())
        {
            return Ok(self.struct_at_method_reference());
        }
        if !crate::classes::the_static_methods_of_a_class().contains(&lower.as_str()) {
            if self.the_v2_1_mode_is_carried() {
                return Ok(Value::Unset);
            }
            // The class does not have the method: the words of the
            // dialect say so, and the name of the method goes in the
            // `What`.
            return Err(crate::classes::named(
                self.no_method(target, &name, line),
                "GetMethod",
            ));
        }
        // The name of the method is the way v2 spells it, and the object
        // is one of the arguments of the call.
        let spelled = if lower == "call" {
            let class = self.class_name_of(target).unwrap_or_default();
            format!("{}.Call", crate::classes::the_spelling_of(&class))
        } else {
            crate::classes::the_name_of_a_method_of_the_base_object(&lower)
        };
        let (min, max, is_variadic) = if lower == "call" {
            if self.dialect.policy().parser.the_struct_keyword_is_known {
                (0, 2, true)
            } else {
                (1, 1, true)
            }
        } else {
            let (min, max) = crate::classes::the_arity_of("object", &lower).unwrap_or((0, 0));
            (min + 1, max + 1, false)
        };
        Ok(self.method_reference_of_the_base_object_with(
            &spelled,
            &lower,
            min,
            max,
            is_variadic,
        ))
    }

    pub(super) fn is_struct_class_key(&self, class: &str) -> bool {
        self.dialect.policy().parser.the_struct_keyword_is_known
            && (class == "struct"
                || crate::structs::numeric(class).is_some()
                || self.classes.get(class).is_some_and(|d| d.is_struct))
    }

    /// True when `target` is a v2.1+ `Struct` instance, `Struct.Array`
    /// instance, or `Struct` class prototype whose class chain derives from
    /// `Struct` (and thus directly from `Any` rather than `Object`, measured
    /// on v2.1-alpha.40). A `class` with typed properties derives from `Object`,
    /// not `Struct`, and returns `false`.
    pub(super) fn is_non_object_struct(&self, target: &Value) -> bool {
        if !self.dialect.policy().parser.the_struct_keyword_is_known {
            return false;
        }
        let Value::Object(object) = target else {
            return false;
        };
        if self.class_name_of(target).is_some() {
            return false;
        }
        let class = if let Some(proto_class) = self.the_class_of_the_prototype(target) {
            proto_class
        } else {
            object.borrow().class.clone()
        };
        if class == "structarray" || class == "struct.array" || class.ends_with(".ptr") {
            return true;
        }
        self.class_chain(&class).iter().any(|c| c == "struct")
    }

    pub(super) fn struct_at_method_reference(&self) -> Value {
        let mut properties = BTreeMap::new();
        put(&mut properties, "name", Value::Text("Struct.At".into()));
        put(&mut properties, "minparams", Value::Int(2));
        put(&mut properties, "maxparams", Value::Int(2));
        put(&mut properties, "isbuiltin", Value::Int(1));
        put(&mut properties, "isvariadic", Value::Int(0));
        put(&mut properties, METHOD_CLASS, Value::Text("struct".into()));
        put(&mut properties, METHOD_NAME, Value::Text("at".into()));
        put(&mut properties, METHOD_IS_STATIC, Value::Int(1));
        Value::Object(SharedCell::new(Object {
            class: "func".to_string(),
            properties,
        }))
    }

    /// The static methods of a class value.
    ///
    /// Measured on the binary of v2.0.19: a class has the
    /// methods of the base object, the call of the class, and the static
    /// methods that it declares. The methods of its instances are not its
    /// own.
    pub(super) fn the_static_methods_of_a_class_value(&self, target: &Value) -> Vec<String> {
        let mut names: Vec<String> = crate::classes::the_static_methods_of_a_class()
            .iter()
            .map(|name| name.to_string())
            .collect();
        if let Some(cls) = self.class_name_of(target)
            && self.is_struct_class_key(&cls.to_lowercase())
            && !names.iter().any(|n| n == "at")
        {
            names.push("at".to_string());
        }
        for name in self.the_static_methods_declared_by_a_class(target) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The static methods that a class declares.
    ///
    /// Measured on the binary of v2.0.19: they are the own
    /// properties of the class value, the way the call of the class is.
    pub(super) fn the_static_methods_declared_by_a_class(&self, target: &Value) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let Some(class) = self.class_name_of(target) else {
            return names;
        };
        for class in self.class_chain(&class) {
            let Some(definition) = self.classes.get(&class) else {
                continue;
            };
            for name in definition.static_methods.keys() {
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
        }
        names
    }

    /// The static method of a class value, as a value.
    ///
    /// Measured on the binary of v2.0.19: a class has the
    /// methods of the base object and the static methods that it declares,
    /// and v2 hands them over as values: `Map.Call` is a function whose
    /// name is "Map.Call", and `C.Say` is one whose name is "C.Say".
    pub(super) fn the_static_method_of_a_class_value(
        &mut self,
        target: &Value,
        name: &str,
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        let lower = name.to_lowercase();
        if !self
            .the_static_methods_of_a_class_value(target)
            .contains(&lower)
        {
            return Ok(None);
        }
        // The static methods that the class of the script declares.
        if let Some(class) = self.class_name_of(target)
            && let Some((defining, method)) = self.find_the_static_method_in(&class, &lower) {
                return Ok(Some(self.static_method_reference(&defining, &method)));
            }
        // The methods of the base object.
        let values = [Value::Text(name.to_string().into())];
        Ok(Some(self.the_static_method(target, &values, line)?))
    }

    /// The class that a value is the prototype of.
    ///
    /// The prototype of a class holds the members of the class, and the name
    /// of the class is under the key of it.
    pub(crate) fn the_class_of_the_prototype(&self, target: &Value) -> Option<String> {
        let Value::Object(object) = target else {
            return None;
        };
        if object.borrow().class != "prototype" {
            return None;
        }
        object
            .borrow()
            .value_of(CLASS_NAME)
            .map(|name| name.to_text().to_lowercase())
    }

    /// The name of a class, the way v2 spells it.
    ///
    /// The class of the runtime has a spelling of its own, and the class of
    /// the script is spelled the way the script wrote it.
    pub(super) fn the_spelling_of_the_class(&self, class: &str) -> String {
        self.classes
            .get(class)
            .map(|definition| definition.name.clone())
            .unwrap_or_else(|| crate::classes::the_spelling_of(class))
    }

    /// The name of a member of a class, the way v2 names it in a failure.
    ///
    /// The name of the class, the name of the prototype, and the name of the
    /// member.
    pub(super) fn the_name_of_a_member(&self, class: &str, member: &str) -> String {
        format!(
            "{}.Prototype.{}",
            self.the_spelling_of_the_class(class),
            member
        )
    }

    /// The name of a method of a class, the way v2 spells it.
    pub(super) fn the_spelling_of_the_method_of_a_class(&self, class: &str, name: &str) -> String {
        let lower = name.to_lowercase();
        if let Some(definition) = self.classes.get(class)
            && let Some(method) = definition
                .methods
                .get(&lower)
                .or_else(|| definition.static_methods.get(&lower))
        {
            return method.name.clone();
        }
        crate::classes::the_method_of(class, &lower)
            .map(|(spelled, _, _)| spelled.to_string())
            .unwrap_or_else(|| name.to_string())
    }

    /// Whether the class has a method of that name.
    ///
    /// The methods of the base object are the ones every object has, and the
    /// prototype of a class answers for them.
    pub(super) fn the_class_has_the_method(&self, class: &str, name: &str) -> bool {
        let lower = name.to_lowercase();
        if class.eq_ignore_ascii_case("object") && crate::classes::the_base_object_has_the_method(&lower) {
            return false;
        }
        if self.classes.contains_key(class) {
            // A static method is not a method of the prototype.
            //
            // Measured on the binary of v2.0.19:
            // `C.Prototype.Say()` is refused with 'This value of type
            // "Prototype" has no method named "Say".' when `Say` is a
            // static method of the class.
            return self.find_the_instance_method_in(class, &lower).is_some();
        }
        crate::classes::the_methods_of_the_prototype_and_its_base(class)
            .iter()
            .any(|method| method.to_lowercase() == lower)
    }

    /// Whether the prototype of a class has a member of that name.
    ///
    /// The members of a class of the runtime are in the table of the
    /// prototype, and the class of the script declares the methods of it.
    pub(super) fn the_prototype_has_the_member(&self, class: &str, name: &str) -> bool {
        let lower = name.to_lowercase();
        if let Some(definition) = self.classes.get(class) {
            return definition
                .methods
                .values()
                .any(|method| !method.is_static && method.name.to_lowercase() == lower)
                || definition
                    .accessors
                    .values()
                    .any(|access| !access.is_static && access.name.to_lowercase() == lower);
        }
        crate::classes::the_members_of_the_prototype_and_its_base(class)
            .iter()
            .any(|member| member.to_lowercase() == lower)
    }

    /// The own properties of a prototype.
    ///
    /// Measured on the binary of v2.0.19: the prototype of a
    /// class owns the class of the value and the members that the class
    /// declares -- the methods of it and the properties of it. The prototype
    /// of the base object owns the six members of the base object, and the
    /// prototype of a class of the script owns the methods that the class
    /// declares itself.
    pub(super) fn the_own_properties_of_a_prototype(&self, target: &Value) -> Vec<String> {
        let mut names = vec!["__Class".to_string()];
        let Some(class) = self.the_class_of_the_prototype(target) else {
            return names;
        };
        if let Value::Object(object) = target {
            let borrowed = object.borrow();
            for (key, property) in &borrowed.properties {
                if key != CLASS_NAME && key != BASE && !key.starts_with('\u{1}') {
                    names.push(property.name.clone());
                }
            }
        }
        match self.classes.get(&class) {
            // A class of the script: the methods that it declares itself.
            // The static ones belong to the class and not to its prototype.
            Some(definition) => {
                for method in definition.methods.values() {
                    if !method.is_static {
                        names.push(method.name.clone());
                    }
                }
                for access in definition.accessors.values() {
                    if !access.is_static {
                        names.push(access.name.clone());
                    }
                }
                // The automatic `__Init` is own of the prototype when the
                // class has variables of its own: it is the one that
                // carries them.
                //
                // Measured on the binary of v2.0.19: the
                // prototype of a class with a property owns "__Init".
                if !definition.methods.contains_key("__init")
                    && definition
                        .properties
                        .iter()
                        .any(|property| !property.is_static)
                {
                    names.push("__Init".to_string());
                }
            }
            // A class of the runtime: the members of the class type.
            None => {
                let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
                let is_gui = class == "gui" || crate::classes::gui::the_nested(&class).is_some();
                for name in crate::classes::the_members_of_the_prototype(&class) {
                    if !v2_1
                        && is_gui
                        && (name.eq_ignore_ascii_case("onmessage")
                            || name.eq_ignore_ascii_case("setcue")
                            || name.eq_ignore_ascii_case("fonthandle"))
                    {
                        continue;
                    }
                    names.push((*name).to_string());
                }
                if v2_1 {
                    match class.as_str() {
                        "any" => names.push("Props".to_string()),
                        "comvalueref" => names.push("__Value".to_string()),
                        "error" => names.push("Show".to_string()),
                        "gui" => {
                            names.push("FontHandle".to_string());
                            names.push("OnMessage".to_string());
                        }
                        "gui.control" => names.push("OnMessage".to_string()),
                        "gui.edit" | "gui.combobox" => names.push("SetCue".to_string()),
                        "object" => names.push("__Ref".to_string()),
                        "module" => names.push("__Ref".to_string()),
                        "propref" => names.push("__Value".to_string()),
                        "struct" => {
                            names.push("__New".to_string());
                            names.push("__Ref".to_string());
                            names.push("Ptr".to_string());
                            names.push("Size".to_string());
                        }
                        "varref" => names.push("__Value".to_string()),
                        c if crate::structs::numeric(c).is_some() => {
                            names.push("__Value".to_string());
                        }
                        _ => {}
                    }
                }
                if self.dialect.is_keysharp() && class == "varref" {
                    names.push("Name".to_string());
                }
            }
        }
        // The names are in the order of v2, and the case of them does not
        // count.
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        names
    }

    /// The value of an own property of a prototype.
    ///
    /// The class of the value is its own property, and a method of the class
    /// is handed over as a function. A property of the class cannot be read
    /// on the prototype of it, and the value of it is empty.
    pub(super) fn the_value_of_an_own_property_of_a_prototype(&self, target: &Value, name: &str) -> Value {
        let lower = name.to_lowercase();
        if lower == "__class" {
            return Value::Text(self.the_class_of_the_value(target).into());
        }
        if let Value::Object(object) = target
            && let Some(value) = object.borrow().value_of(&lower)
            && lower != CLASS_NAME
            && lower != BASE
        {
            return value;
        }
        let Some(class) = self.the_class_of_the_prototype(target) else {
            return Value::Text("".into());
        };
        // A method of a class of the script.
        if let Some((defining, method)) = self.find_method_in(&class, &lower) {
            return self.method_reference(&defining, &method);
        }
        // A method of a class of the runtime.
        let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
        if let Some((spelled, min, max, is_variadic)) =
            crate::classes::the_method_of_in_dialect(&class, &lower, v2_1).or_else(|| {
                self.the_extension_method(&class, &lower)
                    .map(|(s, mn, mx)| (s, mn, mx, false))
            })
        {
            return self.method_reference_of_a_class_type_with(
                &class,
                spelled,
                min,
                max,
                is_variadic,
            );
        }
        // A method of the base object.
        if crate::classes::the_base_object_has_the_method(&lower) {
            let spelled = crate::classes::the_name_of_a_method_of_the_base_object(&lower);
            let (min, max) = crate::classes::the_arity_of("object", &lower).unwrap_or((0, 0));
            return self.method_reference_of_the_base_object(&spelled, &lower, min + 1, max + 1);
        }
        Value::Text("".into())
    }

    /// The own properties of a class value.
    ///
    /// Measured on the binary of v2.0.19: the class value of
    /// a class of the runtime owns the call of the class and the prototype,
    /// and the class value of a class of the script owns the initialiser of
    /// the class, the prototype and the static methods that the class
    /// declares.
    pub(super) fn the_own_properties_of_a_class_value(&self, target: &Value) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let Some(class) = self.class_name_of(target) else {
            return names;
        };
        match self.classes.get(&class) {
            Some(definition) => {
                // A class of the script: the initialiser of it, the static
                // methods that it declares, and the classes that it holds.
                //
                // Measured on the binary of v2.0.19: the own
                // properties of `Outer` are "__Init", "Inner" and
                // "Prototype".
                names.push("__Init".to_string());
                for method in definition.static_methods.values() {
                    names.push(method.name.clone());
                }
                for access in definition.accessors.values() {
                    if access.is_static {
                        names.push(access.name.clone());
                    }
                }
                for nested in &definition.nested {
                    names.push(self.the_name_of_a_class(nested));
                }
            }
            // A class of the runtime: the call of it, when the class is one
            // that a script calls.
            //
            // Measured on the binary of v2.0.19: the class
            // value of the `Map` owns the call and the prototype, and the
            // class value of the `Error` owns the prototype alone.
            None => {
                if crate::classes::the_class_owns_the_call(&class) {
                    names.push("Call".to_string());
                }
                if self.dialect.policy().parser.the_struct_keyword_is_known {
                    if class == "struct" {
                        names.push("At".to_string());
                        names.push("Array".to_string());
                        names.push("Ptr".to_string());
                        names.push("__Item".to_string());
                        names.push("Call".to_string());
                    } else if crate::structs::numeric(&class).is_some() || class == "struct.array"
                    {
                        names.push("Call".to_string());
                    }
                }
                // The classes of the controls of a window are nested
                // classes of the class `Gui`, and the class value of the
                // `Gui` owns them.
                //
                // Measured on the binary of v2.0.33: the own
                // properties of the class value of the `Gui` are the
                // twenty-five classes of the controls, the call of the
                // class and the prototype.
                if class == "gui" {
                    for nested in crate::classes::gui::the_nested_names() {
                        // The name of a nested class is the name of the
                        // class without the `Gui` in front: the member of
                        // the class value of the `Gui` is the `Control`,
                        // and not the `Gui.Control`.
                        let member = nested
                            .strip_prefix("Gui.")
                            .unwrap_or(nested)
                            .to_string();
                        names.push(member);
                    }
                }
            }
        }
        names.push("Prototype".to_string());
        names
    }

    /// Build a lazy `OwnProps` enumerator for a `Prototype` object.
    ///
    /// Measured on v2.0.33: 1-variable `Prototype.OwnProps()` and
    /// `ObjOwnPropCount()` yield all own names (`__Class`, methods, `__Init`,
    /// accessors, and plain/value properties), while 2-variable iteration yields
    /// only `__Class` and plain/`Value` own properties.
    pub(super) fn prototype_own_props_enumerator(&self, target: &Value) -> Value {
        let mut pairs: Vec<(Value, Value)> = Vec::new();
        for name in self.the_own_properties_of_a_prototype(target) {
            let lower = name.to_lowercase();
            let value = if lower == "__class" {
                self.the_value_of_an_own_property_of_a_prototype(target, &name)
            } else if let Value::Object(object) = target
                && let Some(stored) = object.borrow().value_of(&lower)
            {
                if !self.is_a_descriptor(&stored) {
                    stored
                } else if let Value::Object(desc) = &stored
                    && let Some(held) = desc.borrow().value_of("value")
                {
                    held
                } else {
                    Value::Object(SharedCell::new(Object {
                        class: DESCRIPTOR.to_string(),
                        properties: BTreeMap::new(),
                    }))
                }
            } else {
                Value::Object(SharedCell::new(Object {
                    class: DESCRIPTOR.to_string(),
                    properties: BTreeMap::new(),
                }))
            };
            pairs.push((Value::Text(name.into()), value));
        }
        crate::classes::enumerator::make_own_props(
            target.clone(),
            pairs,
            crate::classes::enumerator::Alone::TheKey,
        )
    }

    /// The value of an own property of a class value.
    pub(super) fn the_value_of_an_own_property_of_a_class_value(
        &self,
        target: &Value,
        name: &str,
        line: u32,
    ) -> Value {
        let lower = name.to_lowercase();
        match lower.as_str() {
            "call" => self
                .the_static_method(target, &[Value::Text(name.to_string().into())], line)
                .unwrap_or_else(|_| Value::Text("".into())),
            "__init" => self.the_init_of_a_class_value(target),
            "prototype" => match target {
                Value::Object(object) => object
                    .borrow()
                    .value_of("prototype")
                    .unwrap_or_else(|| Value::Text("".into())),
                _ => Value::Text("".into()),
            },
            // A static method that the class declares, or a class that the
            // class holds.
            _ => {
                let Some(class) = self.class_name_of(target) else {
                    return Value::Text("".into());
                };
                if let Some(value) = self.the_class_that_a_class_holds(target, name) {
                    return value;
                }
                match self.find_the_static_method_in(&class, &lower) {
                    Some((defining, method)) => self.static_method_reference(&defining, &method),
                    None => Value::Text("".into()),
                }
            }
        }
    }

    /// The initialiser of a class, as a value.
    ///
    /// Measured on the binary of v2.0.19: every class has an
    /// automatic initialiser, and it is a member of the class value. The
    /// name of it is "C.__Init" for a class of the script, and it is empty
    /// for a class of the runtime -- and the initialiser of a class of the
    /// runtime is a built-in, and the one of a class of the script is not.
    pub(super) fn the_init_of_a_class_value(&self, target: &Value) -> Value {
        let mut properties: BTreeMap<String, Property> = BTreeMap::new();
        let mut name = String::new();
        let mut built_in = 1;
        if let Some(class) = self.class_name_of(target)
            && let Some(definition) = self.classes.get(&class) {
                name = format!("{}.__Init", definition.name);
                built_in = 0;
            }
        put(&mut properties, "name", Value::Text(name.into()));
        // The first parameter of the reference is `this`.
        put(&mut properties, "minparams", Value::Int(1));
        put(&mut properties, "maxparams", Value::Int(1));
        put(&mut properties, "isbuiltin", Value::Int(built_in));
        put(&mut properties, "isvariadic", Value::Int(0));
        Value::Object(SharedCell::new(Object {
            class: "func".to_string(),
            properties,
        }))
    }

    /// The value of a static method of a class of the script.
    ///
    /// A static method belongs to the class and not to its prototype, and
    /// the name of the value carries the class and the method.
    pub(super) fn static_method_reference(&self, class: &str, method: &MethodDef) -> Value {
        let owner = self
            .classes
            .get(class)
            .map(|definition| definition.name.clone())
            .unwrap_or_else(|| class.to_string());
        let mut properties: BTreeMap<String, Property> = BTreeMap::new();
        put(
            &mut properties,
            "name",
            Value::Text((format!("{owner}.{}", method.name)).into()),
        );
        let required = method
            .parameters
            .iter()
            .filter(|parameter| parameter.is_required())
            .count();
        put(
            &mut properties,
            "minparams",
            Value::Int(required as i64 + 1),
        );
        let is_variadic = method.parameters.iter().any(|parameter| parameter.variadic);
        let non_variadic = method
            .parameters
            .iter()
            .filter(|parameter| !parameter.variadic)
            .count();
        put(
            &mut properties,
            "maxparams",
            Value::Int(non_variadic as i64 + 1),
        );
        put(&mut properties, "isbuiltin", Value::Int(0));
        put(&mut properties, "isvariadic", Value::Int(is_variadic as i64));
        put(
            &mut properties,
            PARAMETERS,
            the_flags_of_the_parameters(&method.parameters, true),
        );
        // The class and the name of the method: the reference calls them.
        put(
            &mut properties,
            METHOD_CLASS,
            Value::Text(class.to_string().into()),
        );
        put(
            &mut properties,
            METHOD_NAME,
            Value::Text(method.name.clone().into()),
        );
        put(&mut properties, METHOD_IS_STATIC, Value::Int(1));
        Value::Object(SharedCell::new(Object {
            class: "func".to_string(),
            properties,
        }))
    }

    /// The reference of a static method of a class.
    ///
    /// The reference is the method, and the object is one of the
    /// arguments of the call.
    pub(super) fn method_reference_of_the_base_object(
        &self,
        spelled: &str,
        method: &str,
        min: i64,
        max: i64,
    ) -> Value {
        self.method_reference_of_the_base_object_with(spelled, method, min, max, false)
    }

    pub(super) fn method_reference_of_the_base_object_with(
        &self,
        spelled: &str,
        method: &str,
        min: i64,
        max: i64,
        is_variadic: bool,
    ) -> Value {
        let mut properties = BTreeMap::new();
        put(&mut properties, "name", Value::Text(spelled.to_string().into()));
        put(&mut properties, "minparams", Value::Int(min));
        put(&mut properties, "maxparams", Value::Int(max));
        put(&mut properties, "isbuiltin", Value::Int(1));
        put(
            &mut properties,
            "isvariadic",
            Value::Int(is_variadic as i64),
        );
        put(
            &mut properties,
            METHOD_CLASS,
            Value::Text("object".into()),
        );
        put(
            &mut properties,
            METHOD_NAME,
            Value::Text(method.to_string().into()),
        );
        Value::Object(SharedCell::new(Object {
            class: "func".to_string(),
            properties,
        }))
    }

    /// The copy of an object: the state of it is copied, and the class of
    /// it is the same.
    ///
    /// Measured on v2.0.33: `DefineProp` descriptors are copied per object so
    /// mutating `c.q` on a clone does not mutate `o.q` on the original.
    pub(super) fn clone_of_an_object(&self, target: &Value) -> Value {
        let Value::Object(object) = target else {
            return target.clone();
        };
        let class = object.borrow().class.clone();
        let mut properties = BTreeMap::new();
        for (key, property) in object.borrow().properties.iter() {
            properties.insert(key.clone(), clone_property_entry(property));
        }
        Value::Object(SharedCell::new(Object { class, properties }))
    }

    /// The copy of a class: a class of its own, and not an object of it.
    ///
    /// Measured on the binary of v2.0.19: the copy of a
    /// class is a class, and it is not the class it was copied from.
    pub(super) fn clone_of_a_class(&self, target: &Value) -> Value {
        let Value::Object(object) = target else {
            return target.clone();
        };
        let class = object.borrow().class.clone();
        let mut properties = BTreeMap::new();
        for (key, property) in object.borrow().properties.iter() {
            properties.insert(key.clone(), clone_property_entry(property));
        }
        let key = format!("{} copy {}", class, self.class_values.borrow().len());
        let copy = Value::Object(SharedCell::new(Object { class, properties }));
        // The copy is a class too, and the tree keeps it in the list of
        // the classes it made: that is what tells a class from an
        // instance of one.
        self.class_values.borrow_mut().insert(key, copy.clone());
        copy
    }

    /// A method every object has.
    ///
    /// The methods of the base object are the same for every class: they
    /// ask about the object itself. The class of the script inherits them
    /// without writing them.
    pub(crate) fn base_method(
        &mut self,
        target: &Value,
        name: &str,
        arguments: &[Value],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        let answer = self.the_base_method(target, name, arguments, line);
        // Measured on the binary of v2.0.19: the failure of
        // a method of the base object carries the name of the method in
        // the `What`, the way v2 does.
        answer.map(|result| {
            result.map_err(|failure| {
                crate::classes::named(
                    failure,
                    &crate::classes::the_name_of_a_method_of_the_base_object(name),
                )
            })
        })
    }

    /// The methods of the object of the v1: the `Count()`, the `Length()`,
    /// the `MinIndex()` and the `MaxIndex()`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `a.Count()` is the number of the members of the object -- the property
    /// "b" of the `{b: 1}` is one, the items of an array are members as
    /// well, and the places that are not there are not members. The
    /// `a.Length()` is the number of the items of the object: the `{b: 1}` is
    /// zero, and the `[1, 2]` is two.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `a.MinIndex()` is the lowest index of the array that has a value, and
    /// the `a.MaxIndex()` is the highest one: the `[1, 2, 3]` with the fifth
    /// one written is the one and the five, and the array that has only its
    /// third one is the three and the three. An array that has no value at
    /// all -- and an object that is not an array -- answers the empty text
    /// for the two of them.
    /// Whether the object of the v1 is an array: the array of the v1 keeps
    /// its places in a state of its own.
    pub(super) fn the_target_is_a_v1_array(&self, target: &Value) -> bool {
        match target {
            Value::Object(object) => object.borrow().properties.contains_key("array state"),
            _ => false,
        }
    }

    /// Reads an integer slot directly from a v1 array's state without meta fallback.
    pub(crate) fn v1_raw_get_array(&self, array: &Value, index: i64) -> Option<Value> {
        crate::classes::array::v1_raw_get(array, index)
    }

    /// Whether `target` in `v1` has a `__Call` meta-handler (either via a `base`
    /// object chain or via its script class definition) when `method_name` is not
    /// directly defined as a method or own property.
    pub(super) fn has_v1_meta_call_on(&self, target: &Value, method_name: &str) -> bool {
        if !self.dialect.is_the_v1() {
            return false;
        }
        let Value::Object(object) = target else {
            return false;
        };
        if self.find_method_on(target, method_name).is_some()
            || object
                .borrow()
                .properties
                .contains_key(&method_name.to_lowercase())
        {
            return false;
        }
        if object.borrow().value_of(BASE).is_some()
            && self.the_chain_of_the_bases(target).into_iter().any(|base_obj| {
                base_obj
                    .borrow()
                    .value_of("__call")
                    .is_some_and(|h| self.is_a_function(&h))
            })
        {
            return true;
        }
        if let Some(class_name) = self.class_name_of(target) {
            !self
                .find_all_methods_in(&class_name, "__call", true)
                .is_empty()
        } else {
            let class = object.borrow().class.clone();
            let meta_class = self
                .the_class_of_the_prototype(target)
                .unwrap_or(class);
            !self
                .find_all_methods_in(&meta_class, "__call", false)
                .is_empty()
        }
    }

    /// `ObjRawGet(Object, Key)` in `v1`: reads integer (`\u{2}int:`), object
    /// (`\u{2}obj:`), or case-insensitive string keys directly without `__Get`.
    pub(crate) fn v1_raw_get(
        &self,
        object: &Value,
        key: Option<&Value>,
        key_quoted: bool,
    ) -> Value {
        let Value::Object(obj) = object else {
            return Value::Text("".into());
        };
        if let Some(k @ Value::Object(_)) = key {
            let Some(ptr) = self.lookup_pointer_of(k) else {
                return Value::Text("".into());
            };
            return obj
                .borrow()
                .value_of(&the_v1_obj_key_name(ptr))
                .unwrap_or_else(|| Value::Text("".into()));
        }
        let int_key = if key_quoted {
            None
        } else {
            match key {
                Some(Value::Int(n)) => Some(*n),
                Some(Value::Text(t)) => Self::parse_v1_int_key(t),
                _ => None,
            }
        };
        if let Some(index) = int_key {
            if obj.borrow().properties.contains_key("array state") {
                return self
                    .v1_raw_get_array(object, index)
                    .unwrap_or_else(|| Value::Text("".into()));
            }
            if let Some(val) = obj.borrow().value_of(&the_v1_int_key_name(index)) {
                return val;
            }
            if let Some(val) = obj.borrow().value_of(&index.to_string()) {
                return val;
            }
            return Value::Text("".into());
        }
        let text = key.map(|v| self.the_text_of(v)).unwrap_or_default();
        obj.borrow()
            .value_of(&text.to_lowercase())
            .unwrap_or_else(|| Value::Text("".into()))
    }

    /// `ObjRawSet(Object, Key, Value)` in `v1`: writes integer (`\u{2}int:`),
    /// object (`\u{2}obj:`), or case-insensitive string keys directly without `__Set`.
    pub(crate) fn v1_raw_set(
        &mut self,
        object: &Value,
        key: Option<&Value>,
        key_quoted: bool,
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeError> {
        let Value::Object(obj) = object else {
            return Ok(Value::Text("".into()));
        };
        if let Some(k @ Value::Object(_)) = key {
            let ptr = self.the_pointer_of(k);
            let field = the_v1_obj_key_name(ptr);
            let note = {
                let borrowed = obj.borrow();
                borrowed.class.is_empty() && !borrowed.properties.contains_key(&field)
            };
            if note {
                let count = the_count_of_the_v1_fields(&obj.borrow());
                note_the_insert_of_a_v1_field(obj, count);
            }
            put_a_v1_obj_field(&mut obj.borrow_mut(), ptr, value.clone());
            return Ok(value);
        }
        let int_key = if key_quoted {
            None
        } else {
            match key {
                Some(Value::Int(n)) => Some(*n),
                Some(Value::Text(t)) => Self::parse_v1_int_key(t),
                _ => None,
            }
        };
        if let Some(index) = int_key {
            if obj.borrow().properties.contains_key("array state") {
                if let Some(res) = crate::classes::set_item(
                    "array",
                    &Value::Int(index),
                    object,
                    value.clone(),
                    self,
                    line,
                ) {
                    res.map_err(|f| crate::runtime::as_error(f, line))?;
                }
                return Ok(value);
            }
            let field = the_v1_int_key_name(index);
            let note = {
                let borrowed = obj.borrow();
                borrowed.class.is_empty() && !borrowed.properties.contains_key(&field)
            };
            if note {
                let count = the_count_of_the_v1_fields(&obj.borrow());
                note_the_insert_of_a_v1_field(obj, count);
            }
            put_a_v1_int_field(&mut obj.borrow_mut(), index, value.clone());
            return Ok(value);
        }
        let text = key.map(|v| self.the_text_of(v)).unwrap_or_default();
        let lower = text.to_lowercase();
        let note = {
            let borrowed = obj.borrow();
            borrowed.class.is_empty() && !borrowed.properties.contains_key(&lower)
        };
        if note {
            let count = the_count_of_the_v1_fields(&obj.borrow());
            note_the_insert_of_a_v1_field(obj, count);
        }
        obj.borrow_mut().put(&text, value.clone());
        Ok(value)
    }

    /// Reads an object-identity key (`obj[objKey]`) in `v1` (measured on v1.1.37.02).
    pub(super) fn read_v1_object_key(
        &mut self,
        target: &Value,
        key: &Value,
        extra_params: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let Value::Object(object) = target else {
            return Ok(Value::Text("".into()));
        };
        if let Some(ptr) = self.lookup_pointer_of(key) {
            let field = the_v1_obj_key_name(ptr);
            if let Some(val) = object.borrow().value_of(&field) {
                return if extra_params.is_empty() {
                    Ok(val)
                } else {
                    self.index_a_value(&val, extra_params, line)
                };
            }
        }
        if object.borrow().value_of(BASE).is_some() {
            let mut flat = Vec::with_capacity(1 + extra_params.len());
            flat.push(key.clone());
            flat.extend(extra_params.iter().cloned());
            for base_obj in self.the_chain_of_the_bases(target) {
                let handler = base_obj.borrow().value_of("__get");
                if let Some(handler) = handler
                    && self.is_a_function(&handler)
                {
                    let ans = self.call_the_function(&handler, target, &flat, line)?;
                    if self.last_call_returned_value {
                        return Ok(ans);
                    }
                }
            }
        }
        if let Some(ptr) = self.lookup_pointer_of(key) {
            let field = the_v1_obj_key_name(ptr);
            let mut base = self.the_base_of_the_value(target);
            let mut depth = 0usize;
            while let Some(current) = base {
                if depth >= 64 {
                    break;
                }
                depth += 1;
                if let Value::Object(base_obj) = &current
                    && let Some(val) = base_obj.borrow().value_of(&field)
                {
                    return if extra_params.is_empty() {
                        Ok(val)
                    } else {
                        self.index_a_value(&val, extra_params, line)
                    };
                }
                base = self.the_base_of_the_value(&current);
            }
        }
        let class = object.borrow().class.clone();
        let get_meta_class = self
            .the_class_of_the_prototype(target)
            .unwrap_or(class);
        let meta_methods = self.find_all_methods_in(&get_meta_class, "__get", false);
        if !meta_methods.is_empty() {
            let mut flat = Vec::with_capacity(1 + extra_params.len());
            flat.push(key.clone());
            flat.extend(extra_params.iter().cloned());
            for (defining, method) in meta_methods {
                let val = self.call_method_with(&defining, &method, target, &flat, line)?;
                if self.last_call_returned_value {
                    return Ok(val);
                }
            }
        }
        Ok(Value::Text("".into()))
    }

    /// Writes an object-identity key (`obj[objKey] := val`) in `v1` (measured on v1.1.37.02).
    pub(super) fn write_v1_object_key(
        &mut self,
        target: &Value,
        key: &Value,
        extra_params: &[Value],
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let Value::Object(object) = target else {
            return Ok(value);
        };
        let ptr = self.the_pointer_of(key);
        let field = the_v1_obj_key_name(ptr);
        let has_own = object.borrow().properties.contains_key(&field);
        if !has_own {
            if object.borrow().value_of(BASE).is_some() {
                let mut flat = Vec::with_capacity(2 + extra_params.len());
                flat.push(key.clone());
                flat.extend(extra_params.iter().cloned());
                flat.push(value.clone());
                for base_obj in self.the_chain_of_the_bases(target) {
                    let handler = base_obj.borrow().value_of("__set");
                    if let Some(handler) = handler
                        && self.is_a_function(&handler)
                    {
                        let ret = self.call_the_function(&handler, target, &flat, line)?;
                        if self.last_call_returned_value {
                            return Ok(ret);
                        }
                    }
                }
            }
            let class = object.borrow().class.clone();
            let set_meta_class = self
                .the_class_of_the_prototype(target)
                .unwrap_or(class);
            let meta_methods = self.find_all_methods_in(&set_meta_class, "__set", false);
            if !meta_methods.is_empty() {
                let mut flat = Vec::with_capacity(2 + extra_params.len());
                flat.push(key.clone());
                flat.extend(extra_params.iter().cloned());
                flat.push(value.clone());
                for (defining, method) in meta_methods {
                    let ret = self.call_method_with(&defining, &method, target, &flat, line)?;
                    if self.last_call_returned_value {
                        return Ok(ret);
                    }
                }
            }
        }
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
        put_a_v1_obj_field(&mut object.borrow_mut(), ptr, value.clone());
        Ok(value)
    }

    /// The integer keys of a plain object of the v1, in order.
    pub(super) fn the_integer_keys_of_the_v1(&self, target: &Value) -> Vec<i64> {
        let Value::Object(object) = target else {
            return Vec::new();
        };
        let borrowed = object.borrow();
        let mut keys: Vec<i64> = borrowed
            .properties
            .keys()
            .filter_map(|name| name.strip_prefix("\u{2}int:"))
            .filter_map(|rest| rest.parse::<i64>().ok())
            .collect();
        keys.sort_unstable();
        keys
    }

    /// Inserts the values at the integer key of a plain object of the v1,
    /// and moves the integer keys from that key onward up by the count of
    /// the values (`Object::InsertAt` of `script_object.cpp`).
    pub(super) fn insert_the_values_at_the_v1_key(&mut self, target: &Value, key: i64, values: &[Value]) {
        let Value::Object(object) = target else {
            return;
        };
        let count = values.len() as i64;
        if count == 0 {
            return;
        }
        let before = the_count_of_the_v1_fields(&object.borrow());
        let current_capacity = the_capacity_of_the_v1_fields(&object.borrow());
        if before + count > current_capacity {
            set_the_capacity_of_the_v1_fields(object, before + count);
        }
        let existing: Vec<(i64, Property)> = {
            let borrowed = object.borrow();
            let mut list: Vec<(i64, Property)> = borrowed
                .properties
                .iter()
                .filter_map(|(name, property)| {
                    name.strip_prefix("\u{2}int:")
                        .and_then(|rest| rest.parse::<i64>().ok())
                        .map(|number| (number, property.clone()))
                })
                .collect();
            list.sort_by_key(|(number, _)| *number);
            list
        };
        let mut borrowed = object.borrow_mut();
        for (number, _) in &existing {
            if *number >= key {
                borrowed.properties.remove(&the_v1_int_key_name(*number));
            }
        }
        for (number, property) in existing {
            if number >= key {
                let mut moved = property;
                moved.name = (number + count).to_string();
                borrowed
                    .properties
                    .insert(the_v1_int_key_name(number + count), moved);
            }
        }
        for (at, value) in values.iter().enumerate() {
            put_a_v1_int_field(&mut borrowed, key + at as i64, value.clone());
        }
    }

    /// The `RemoveAt(index [, count])` of a plain object of the v1
    /// (`Object::_RemoveAt` and `_Remove_impl` of `script_object.cpp`).
    pub(super) fn remove_the_v1_fields_at_at_key(
        &mut self,
        target: &Value,
        arguments: &[Value],
        _line: u32,
    ) -> Value {
        let Value::Object(object) = target else {
            return Value::Text("".into());
        };
        let Some(index) = arguments
            .first()
            .and_then(the_v1_argument_is_a_pure_integer)
        else {
            return Value::Text("".into());
        };
        let mut borrowed = object.borrow_mut();
        if let Some(count_argument) = arguments.get(1) {
            let Some(count) = the_v1_argument_is_a_pure_integer(count_argument) else {
                return Value::Int(0);
            };
            if count <= 0 {
                return Value::Int(0);
            }
            let last = index + count - 1;
            let mut removed = 0i64;
            for number in index..=last {
                if borrowed
                    .properties
                    .remove(&the_v1_int_key_name(number))
                    .is_some()
                {
                    removed += 1;
                }
            }
            let higher: Vec<(i64, Property)> = {
                let mut list: Vec<(i64, Property)> = borrowed
                    .properties
                    .iter()
                    .filter_map(|(name, property)| {
                        name.strip_prefix("\u{2}int:")
                            .and_then(|rest| rest.parse::<i64>().ok())
                            .filter(|number| *number > last)
                            .map(|number| (number, property.clone()))
                    })
                    .collect();
                list.sort_by_key(|(number, _)| *number);
                list
            };
            for (number, _) in &higher {
                borrowed.properties.remove(&the_v1_int_key_name(*number));
            }
            for (number, property) in higher {
                let mut moved = property;
                moved.name = (number - count).to_string();
                borrowed
                    .properties
                    .insert(the_v1_int_key_name(number - count), moved);
            }
            return Value::Int(removed);
        }
        let removed = borrowed
            .properties
            .remove(&the_v1_int_key_name(index))
            .map(|property| property.value)
            .unwrap_or_else(|| Value::Text("".into()));
        let higher: Vec<(i64, Property)> = {
            let mut list: Vec<(i64, Property)> = borrowed
                .properties
                .iter()
                .filter_map(|(name, property)| {
                    name.strip_prefix("\u{2}int:")
                        .and_then(|rest| rest.parse::<i64>().ok())
                        .filter(|number| *number > index)
                        .map(|number| (number, property.clone()))
                })
                .collect();
            list.sort_by_key(|(number, _)| *number);
            list
        };
        for (number, _) in &higher {
            borrowed.properties.remove(&the_v1_int_key_name(*number));
        }
        for (number, property) in higher {
            let mut moved = property;
            moved.name = (number - 1).to_string();
            borrowed
                .properties
                .insert(the_v1_int_key_name(number - 1), moved);
        }
        removed
    }

    pub(super) fn the_method_of_the_v1(
        &mut self,
        target: &Value,
        name: &str,
        arguments: &[Value],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        match name.to_lowercase().as_str() {
            "count" => Some(Ok(Value::Int(self.the_members_of_the_v1(target) as i64))),
            "length" => {
                if self.the_target_is_a_v1_array(target) {
                    let max = crate::classes::array::the_indexes_with_a_value(target)
                        .last()
                        .copied()
                        .unwrap_or(0);
                    return Some(Ok(Value::Int(max.max(0))));
                }
                // `script_object.cpp`, Object::_Length: the largest integer
                // key when it is positive, and zero otherwise.
                let max = self
                    .the_integer_keys_of_the_v1(target)
                    .last()
                    .copied()
                    .unwrap_or(0);
                Some(Ok(Value::Int(max.max(0))))
            }
            "minindex" => {
                if self.the_target_is_a_v1_array(target) {
                    return Some(Ok(the_index_of_the_v1(
                        crate::classes::array::the_indexes_with_a_value(target)
                            .first()
                            .copied(),
                    )));
                }
                Some(Ok(the_index_of_the_v1(
                    self.the_integer_keys_of_the_v1(target).first().copied(),
                )))
            }
            "maxindex" => {
                if self.the_target_is_a_v1_array(target) {
                    return Some(Ok(the_index_of_the_v1(
                        crate::classes::array::the_indexes_with_a_value(target)
                            .last()
                            .copied(),
                    )));
                }
                Some(Ok(the_index_of_the_v1(
                    self.the_integer_keys_of_the_v1(target).last().copied(),
                )))
            }
            "clone" => {
                let cloned = self.clone_of_an_object(target);
                if let (Value::Object(original), Value::Object(copy)) = (target, &cloned)
                    && original.borrow().class.is_empty()
                {
                    let fields = the_count_of_the_v1_fields(&original.borrow());
                    set_the_capacity_of_the_v1_fields(copy, fields);
                }
                Some(Ok(cloned))
            }
            "push" => {
                // `script_object.cpp`, Object::_Push: the values are put
                // after the last integer key, and the answer is the new
                // last key.
                let last = self.the_integer_keys_of_the_v1(target).last().copied();
                let first = last.map(|key| key + 1).unwrap_or(1);
                let Value::Object(object) = target else {
                    return Some(Ok(Value::Int(0)));
                };
                let count = arguments.len() as i64;
                if count > 0 {
                    let before = the_count_of_the_v1_fields(&object.borrow());
                    note_the_insert_of_a_v1_field(object, before);
                }
                for (at, value) in arguments.iter().enumerate() {
                    put_a_v1_int_field(
                        &mut object.borrow_mut(),
                        first + at as i64,
                        value.clone(),
                    );
                }
                Some(Ok(Value::Int(first + count - 1)))
            }
            "pop" => {
                let Some(last) = self.the_integer_keys_of_the_v1(target).last().copied() else {
                    return Some(Ok(Value::Text("".into())));
                };
                let Value::Object(object) = target else {
                    return Some(Ok(Value::Text("".into())));
                };
                let removed = object
                    .borrow_mut()
                    .properties
                    .remove(&the_v1_int_key_name(last))
                    .map(|property| property.value)
                    .unwrap_or_else(|| Value::Text("".into()));
                Some(Ok(removed))
            }
            "insert" => {
                // `script_object.cpp`, Object::_Insert.
                if arguments.is_empty() {
                    return Some(Ok(Value::Text("".into())));
                }
                let Value::Object(object) = target else {
                    return Some(Ok(Value::Text("".into())));
                };
                if arguments.len() == 1
                    || the_v1_argument_is_a_pure_integer(&arguments[0]).is_some()
                {
                    let key = if arguments.len() == 1 {
                        let last = self.the_integer_keys_of_the_v1(target).last().copied();
                        last.map(|key| key + 1).unwrap_or(1)
                    } else {
                        the_v1_argument_is_a_pure_integer(&arguments[0]).unwrap_or(1)
                    };
                    let values = if arguments.len() == 1 {
                        arguments
                    } else {
                        &arguments[1..]
                    };
                    self.insert_the_values_at_the_v1_key(target, key, values);
                } else {
                    let key = arguments[0].to_text();
                    let value = arguments
                        .get(1)
                        .cloned()
                        .unwrap_or_else(|| Value::Text("".into()));
                    let existed = object
                        .borrow()
                        .properties
                        .contains_key(&key.to_lowercase());
                    if !existed {
                        let before = the_count_of_the_v1_fields(&object.borrow());
                        note_the_insert_of_a_v1_field(object, before);
                    }
                    put(&mut object.borrow_mut().properties, &key, value);
                }
                Some(Ok(Value::Int(1)))
            }
            "insertat" => {
                if arguments.len() < 2 {
                    return Some(Err(RuntimeFailure::Error(RuntimeError {
                        message: "Too few parameters passed to function.".to_string(),
                        line,
                    })));
                }
                let Some(key) = the_v1_argument_is_a_pure_integer(&arguments[0]) else {
                    return Some(Err(RuntimeFailure::Error(RuntimeError {
                        message: "Parameter #1 invalid.".to_string(),
                        line,
                    })));
                };
                self.insert_the_values_at_the_v1_key(target, key, &arguments[1..]);
                Some(Ok(Value::Text("".into())))
            }
            "removeat" => Some(Ok(self.remove_the_v1_fields_at_at_key(target, arguments, line))),
            "remove" => {
                let Value::Object(object) = target else {
                    return Some(Ok(Value::Text("".into())));
                };
                if arguments.is_empty() {
                    let Some(last) = self.the_integer_keys_of_the_v1(target).last().copied() else {
                        return Some(Ok(Value::Text("".into())));
                    };
                    let removed = object
                        .borrow_mut()
                        .properties
                        .remove(&the_v1_int_key_name(last))
                        .map(|property| property.value)
                        .unwrap_or_else(|| Value::Text("".into()));
                    return Some(Ok(removed));
                }
                if arguments.len() >= 2 {
                    if let (Some(first), Some(last)) = (
                        the_v1_argument_is_a_pure_integer(&arguments[0]),
                        the_v1_argument_is_a_pure_integer(&arguments[1]),
                    ) {
                        if first > last {
                            return Some(Ok(Value::Int(0)));
                        }
                        let count = last - first + 1;
                        return Some(Ok(self.remove_the_v1_fields_at_at_key(
                            target,
                            &[Value::Int(first), Value::Int(count)],
                            line,
                        )));
                    }
                    let first = arguments[0].to_text().to_lowercase();
                    let last = arguments[1].to_text().to_lowercase();
                    if first > last {
                        return Some(Ok(Value::Int(0)));
                    }
                    let mut borrowed = object.borrow_mut();
                    let to_remove: Vec<String> = borrowed
                        .properties
                        .keys()
                        .filter(|k| {
                            !k.starts_with('\u{1}')
                                && !k.starts_with("\u{2}int:")
                                && *k != "base"
                                && *k != crate::runtime::CLASS_NAME
                                && **k >= first
                                && **k <= last
                        })
                        .cloned()
                        .collect();
                    let count = to_remove.len() as i64;
                    for k in to_remove {
                        borrowed.properties.remove(&k);
                    }
                    return Some(Ok(Value::Int(count)));
                }
                if let Some(index) = the_v1_argument_is_a_pure_integer(&arguments[0]) {
                    return Some(Ok(self.remove_the_v1_fields_at_at_key(
                        target,
                        &[Value::Int(index)],
                        line,
                    )));
                }
                let prop_key = arguments[0].to_text().to_lowercase();
                let removed = object
                    .borrow_mut()
                    .properties
                    .remove(&prop_key)
                    .map(|prop| prop.value)
                    .unwrap_or_else(|| Value::Text("".into()));
                Some(Ok(removed))
            }
            "delete" => {
                let Value::Object(object) = target else {
                    return Some(Ok(Value::Text("".into())));
                };
                if arguments.is_empty() {
                    return Some(Ok(Value::Text("".into())));
                }
                if arguments.len() >= 2 {
                    let mut borrowed = object.borrow_mut();
                    if let (Ok(first), Ok(last)) = (
                        arguments[0].to_text().trim().parse::<i64>(),
                        arguments[1].to_text().trim().parse::<i64>(),
                    ) {
                        if first > last {
                            return Some(Ok(Value::Int(0)));
                        }
                        let to_remove: Vec<String> = borrowed
                            .properties
                            .keys()
                            .filter(|k| {
                                if let Some(rest) = k.strip_prefix("\u{2}int:")
                                    && let Ok(n) = rest.parse::<i64>()
                                {
                                    return n >= first && n <= last;
                                }
                                false
                            })
                            .cloned()
                            .collect();
                        let count = to_remove.len() as i64;
                        for k in to_remove {
                            borrowed.properties.remove(&k);
                        }
                        return Some(Ok(Value::Int(count)));
                    }
                    let first = arguments[0].to_text().to_lowercase();
                    let last = arguments[1].to_text().to_lowercase();
                    if first > last {
                        return Some(Ok(Value::Int(0)));
                    }
                    let to_remove: Vec<String> = borrowed
                        .properties
                        .keys()
                        .filter(|k| {
                            !k.starts_with('\u{1}')
                                && !k.starts_with("\u{2}int:")
                                && !k.starts_with("\u{2}obj:")
                                && *k != "base"
                                && *k != crate::runtime::CLASS_NAME
                                && **k >= first
                                && **k <= last
                        })
                        .cloned()
                        .collect();
                    let count = to_remove.len() as i64;
                    for k in to_remove {
                        borrowed.properties.remove(&k);
                    }
                    return Some(Ok(Value::Int(count)));
                }
                let key = &arguments[0];
                let prop_key = match key {
                    Value::Int(n) => format!("\u{2}int:{n}"),
                    Value::Object(_) => match self.lookup_pointer_of(key) {
                        Some(ptr) => the_v1_obj_key_name(ptr),
                        None => return Some(Ok(Value::Text("".into()))),
                    },
                    other => other.to_text().to_lowercase(),
                };
                let removed = object
                    .borrow_mut()
                    .properties
                    .remove(&prop_key)
                    .map(|prop| prop.value)
                    .unwrap_or_else(|| Value::Text("".into()));
                Some(Ok(removed))
            }
            "setcapacity" => {
                let Value::Object(object) = target else {
                    return Some(Ok(Value::Text("".into())));
                };
                if self.the_target_is_a_v1_array(target) && arguments.len() == 1 {
                    let Some(number) = arguments[0].to_number() else {
                        return Some(Ok(Value::Text("".into())));
                    };
                    let desired = number as i64;
                    let count = self.the_members_of_the_v1(target) as i64;
                    let wanted = desired.max(count).max(0);
                    crate::classes::array::set_the_capacity(target, wanted);
                    return Some(Ok(Value::Int(wanted)));
                }
                if arguments.len() >= 2 {
                    let key_name = arguments[0].to_text().to_lowercase();
                    let size = arguments[1]
                        .to_number()
                        .map(|n| n as i64)
                        .unwrap_or(0)
                        .max(0);
                    let buf = match crate::classes::buffer::construct(
                        &[Value::Int(size), Value::Int(0)],
                        self,
                        line,
                    ) {
                        Ok(b) => b,
                        Err(e) => return Some(Err(e)),
                    };
                    put(
                        &mut object.borrow_mut().properties,
                        &format!("\u{1}v1_key_buf:{key_name}"),
                        buf,
                    );
                    return Some(Ok(Value::Int(size)));
                }
                let Some(number) = arguments.first().and_then(|v| v.to_number()) else {
                    return Some(Ok(Value::Text("".into())));
                };
                let desired = number as i64;
                let count = the_count_of_the_v1_fields(&object.borrow());
                let wanted = desired.max(count).max(0);
                set_the_capacity_of_the_v1_fields(object, wanted);
                Some(Ok(Value::Int(wanted)))
            }
            "getcapacity" => {
                let Value::Object(object) = target else {
                    return Some(Ok(Value::Text("".into())));
                };
                if arguments.is_empty() && self.the_target_is_a_v1_array(target) {
                    return Some(Ok(Value::Int(
                        crate::classes::array::the_capacity_of(target),
                    )));
                }
                if let Some(key) = arguments.first() {
                    let key_name = key.to_text().to_lowercase();
                    let buf_key = format!("\u{1}v1_key_buf:{key_name}");
                    if let Some(buf) = object.borrow().value_of(&buf_key) {
                        return Some(Ok(Value::Int(
                            crate::classes::buffer::try_ptr_or_size(&buf, "size").unwrap_or(0),
                        )));
                    }
                    let text_len = match key {
                        Value::Int(n) => object
                            .borrow()
                            .properties
                            .get(&format!("\u{2}int:{n}"))
                            .map(|p| p.value.to_text()),
                        _ => object.borrow().value_of(&key_name).map(|v| v.to_text()),
                    };
                    return Some(Ok(match text_len {
                        Some(s) => Value::Int((s.encode_utf16().count() * 2) as i64),
                        None => Value::Text("".into()),
                    }));
                }
                Some(Ok(Value::Int(
                    the_capacity_of_the_v1_fields(&object.borrow()),
                )))
            }
            "getaddress" => {
                let Value::Object(object) = target else {
                    return Some(Ok(Value::Text("".into())));
                };
                let Some(key) = arguments.first() else {
                    return Some(Ok(Value::Text("".into())));
                };
                let key_name = key.to_text().to_lowercase();
                let buf_key = format!("\u{1}v1_key_buf:{key_name}");
                if let Some(buf) = object.borrow().value_of(&buf_key) {
                    return Some(crate::classes::buffer::ptr_of(&buf, line).map(Value::Int));
                }
                Some(Ok(Value::Text("".into())))
            }
            "haskey" => {
                // The `HasKey` of the v1: the answer is 1 when the object has
                // the key, and 0 when it has not.
                //
                // Measured on the binary of v1.1.37.02: the
                // `{BLACK: 0}` has the key "black" (the names do not know
                // their case) and has not the key "nope"; the `[1, 2]` has
                // the key 1 and has not the key 5, and has not the key "1"
                // (a text is not an index); the instance of a class has the
                // key of the property of it, and the name of it does not
                // know its case either. The call without a key answers the
                // empty text, and the key that is not a text is not there.
                let Some(key) = arguments.first() else {
                    return Some(Ok(Value::Text("".into())));
                };
                Some(Ok(Value::Int(
                    self.the_key_of_the_v1_is_there(target, key) as i64
                )))
            }
            "_newenum" => match self.the_pairs_of_the_v1(target, line) {
                Ok(Some(pairs)) => Some(Ok(crate::classes::enumerator::make(
                    pairs,
                    crate::classes::enumerator::Alone::TheKey,
                ))),
                Ok(None) => Some(Ok(Value::Text("".into()))),
                Err(failure) => Some(Err(failure)),
            },
            _ => None,
        }
    }

    pub(crate) fn v1_arg_is_quoted(&self, index: usize) -> bool {
        self.com_quoted_args.get(index).copied().unwrap_or(false)
    }

    /// Returns whether an expression is a pure string literal or concatenation
    /// in v1 (so its quoted/string identity is preserved rather than coerced
    /// to an integer object key).
    pub(super) fn is_v1_pure_string_expr(node: &Node) -> bool {
        match node {
            Node::Literal {
                value: LiteralValue::Text(_),
                ..
            } => true,
            Node::Binary {
                op: BinaryOp::Concat,
                left,
                right,
                ..
            } => Self::is_v1_pure_string_expr(left) || Self::is_v1_pure_string_expr(right),
            _ => false,
        }
    }

    /// Parses a v1 text value as an integer key when it is a valid decimal
    /// integer or hexadecimal integer (no decimal point or decimal exponent).
    pub(super) fn parse_v1_int_key(text: &str) -> Option<i64> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        let unsigned = trimmed
            .strip_prefix('+')
            .or_else(|| trimmed.strip_prefix('-'))
            .unwrap_or(trimmed);
        let is_hex = unsigned.starts_with("0x") || unsigned.starts_with("0X");
        if !is_hex && (trimmed.contains('.') || trimmed.contains('e') || trimmed.contains('E')) {
            return None;
        }
        match crate::v1::the_number_of_a_text(trimmed) {
            Some(Value::Int(n)) => Some(n),
            _ => None,
        }
    }

    /// Walks a v1 object and its `base` prototype chain for `\u{2}int:{n}`.
    ///
    /// Returns `Ok(Some(v))` if found on a plain object, `Ok(None)` if the
    /// plain chain ended without finding it, and `Err(())` if any link in the
    /// chain is a script class or defines `__Get` (meaning the caller should
    /// fall back to `read_property`).
    pub(super) fn find_v1_int_key_in_chain(
        &self,
        object: &SharedCell<Object>,
        number: i64,
    ) -> Result<Option<Value>, ()> {
        let int_key = format!("\u{2}int:{number}");
        let mut current = object.clone();
        for _ in 0..64 {
            let borrowed = current.borrow();
            let class = borrowed.class.to_lowercase();
            if self.classes.contains_key(&class)
                || self.find_method_in(&class, "__get").is_some()
                || (!class.is_empty() && class != "object")
            {
                return Err(());
            }
            if let Some(prop) = borrowed.properties.get(&int_key) {
                return Ok(Some(prop.value.clone()));
            }
            let Some(next) = borrowed.properties.get("base").map(|p| p.value.clone()) else {
                return Ok(None);
            };
            drop(borrowed);
            let Value::Object(next_obj) = next else {
                return Ok(None);
            };
            current = next_obj;
        }
        Ok(None)
    }

    /// The answer of the `HasKey` of the v1, when the key is a literal.
    ///
    /// Measured on the binary of v1.1.37.02: the `HasKey` of the v1 tells
    /// a number from its text: the `[1, 2]` has the key 1 and has not the
    /// key "1", and the `{BLACK: 0}` has the key "black" and has not the
    /// key "BLACK".
    ///
    /// The number of the v1 is its text, and the value that the parser
    /// gives does not tell the number from the text: the literal of the
    /// argument does. The array of the v1 keeps the items under the
    /// numeric keys and the properties under the text ones, and the answer
    /// is read from the table that the kind of the key names.
    ///
    /// The object of the v1 has one table for the properties, and the
    /// number and the text of a name are the same name there: the answer
    /// of an object is the one of the table of the properties.
    pub(super) fn the_haskey_of_the_v1(
        &mut self,
        target: &Value,
        arguments: &[Node],
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        let Some(argument) = arguments.first() else {
            return Ok(None);
        };
        let key = match argument {
            Node::Literal {
                value: LiteralValue::Integer(number),
                ..
            } => TheKeyOfTheV1::Number(*number),
            Node::Literal {
                value: LiteralValue::Number(text),
                ..
            } => match Self::parse_v1_int_key(text) {
                Some(number) => TheKeyOfTheV1::Number(number),
                None => return Ok(None),
            },
            Node::Literal {
                value: LiteralValue::Text(text),
                ..
            } => TheKeyOfTheV1::Text(self.interpolate(text, line)?),
            other if Self::is_v1_pure_string_expr(other) => {
                TheKeyOfTheV1::Text(self.evaluate(other)?.to_text())
            }
            other => match self.evaluate(other)? {
                Value::Int(number) => TheKeyOfTheV1::Number(number),
                val @ Value::Object(_) => match self.lookup_pointer_of(&val) {
                    Some(ptr) => TheKeyOfTheV1::Object(ptr),
                    None => return Ok(Some(Value::Int(0))),
                },
                Value::Text(text) => match Self::parse_v1_int_key(&text) {
                    Some(number) => TheKeyOfTheV1::Number(number),
                    None => TheKeyOfTheV1::Text(text.as_str().to_string()),
                },
                val => TheKeyOfTheV1::Text(val.to_text()),
            },
        };
        let Value::Object(object) = target else {
            return Ok(None);
        };
        // The array of the v1 has the items under the numeric keys, and
        // the properties under the text ones.
        let answer = if object.borrow().properties.contains_key("array state") {
            match key {
                TheKeyOfTheV1::Number(number) => crate::classes::array::has_the_key(target, number),
                TheKeyOfTheV1::Object(ptr) => object
                    .borrow()
                    .properties
                    .contains_key(&the_v1_obj_key_name(ptr)),
                TheKeyOfTheV1::Text(text) => object
                    .borrow()
                    .properties
                    .contains_key(&text.to_lowercase()),
            }
        } else {
            // Non-array v1 objects keep unquoted integer and object keys separate from quoted text keys.
            match key {
                TheKeyOfTheV1::Number(number) => object
                    .borrow()
                    .properties
                    .contains_key(&format!("\u{2}int:{number}")),
                TheKeyOfTheV1::Object(ptr) => object
                    .borrow()
                    .properties
                    .contains_key(&the_v1_obj_key_name(ptr)),
                TheKeyOfTheV1::Text(text) => object
                    .borrow()
                    .properties
                    .contains_key(&text.to_lowercase()),
            }
        };
        Ok(Some(Value::Int(answer as i64)))
    }

    pub(super) fn the_delete_of_the_v1(
        &mut self,
        target: &Value,
        name: &str,
        arguments: &[Node],
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        let mut values = Vec::with_capacity(arguments.len());
        for arg in arguments {
            match arg {
                Node::Literal {
                    value: LiteralValue::Integer(n),
                    ..
                } => values.push(Value::Int(*n)),
                Node::Literal {
                    value: LiteralValue::Number(text),
                    ..
                } => {
                    if let Some(n) = Self::parse_v1_int_key(text) {
                        values.push(Value::Int(n));
                    } else {
                        values.push(self.evaluate(arg)?);
                    }
                }
                other => {
                    let evaluated = self.evaluate(other)?;
                    if !Self::is_v1_pure_string_expr(other)
                        && let Value::Text(ref t) = evaluated
                        && let Some(n) = Self::parse_v1_int_key(t)
                    {
                        values.push(Value::Int(n));
                    } else {
                        values.push(evaluated);
                    }
                }
            }
        }
        Ok(match self.the_method_of_the_v1(target, name, &values, line) {
            Some(res) => Some(res?),
            None => None,
        })
    }

    /// Whether the object of the v1 has the key.
    ///
    /// The array has the indexes of it, and the number is the index: the
    /// object has the names of the properties of it, and the name does not
    /// know its case.
    ///
    /// Measured on the binary of v1.1.37.02: the `[1, 2]` has
    /// the key 1 and has not the key "1", and the `{BLACK: 0}` has the key
    /// "black" and has not the key 1.
    pub(super) fn the_key_of_the_v1_is_there(&self, target: &Value, key: &Value) -> bool {
        let Value::Object(object) = target else {
            return false;
        };
        // The array of the v1 has the indexes, and the number is the index.
        if object.borrow().properties.contains_key("array state") {
            if matches!(key, Value::Object(_)) {
                return self.lookup_pointer_of(key).is_some_and(|ptr| {
                    object
                        .borrow()
                        .properties
                        .contains_key(&the_v1_obj_key_name(ptr))
                });
            }
            // The key of an array of the v1 is a number. The tree reads the
            // key of the `HasKey` as a text, and the text of a number is the
            // number of it: the key and the text of it are the same key in
            // the tree, and two keys in the v1.
            let Some(index) = the_index_of_the_key_of_the_v1(key) else {
                // The key that is not a number is the name of a property of
                // the array: the v1 keeps the item of a text key there.
                let name = key.to_text().to_lowercase();
                return object.borrow().properties.contains_key(&name);
            };
            // The item under the key is asked for, and the array is not
            // walked: the key of an array of the v1 is a number, and the
            // text of it is another key.
            return crate::classes::array::has_the_key(target, index);
        }
        if matches!(key, Value::Object(_)) {
            return self.lookup_pointer_of(key).is_some_and(|ptr| {
                object
                    .borrow()
                    .properties
                    .contains_key(&the_v1_obj_key_name(ptr))
            });
        }
        if let Value::Int(number) = key {
            return object
                .borrow()
                .properties
                .contains_key(&format!("\u{2}int:{number}"));
        }
        let name = key.to_text();
        object
            .borrow()
            .properties
            .contains_key(&name.to_lowercase())
    }

    /// The static of the class of a value, when the value is an instance of
    /// a class of the script.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `Static MaxOptions := 10` of a class is read by the `This.MaxOptions`
    /// of a method of it, and the instance of the class sees it. The static
    /// lives in the class value of the class, and every instance of it reads
    /// the same one.
    ///
    /// The statics of the classes of the chain are statics of the class too:
    /// the `This.MaxOptions` of an instance of a class that extends another
    /// reads the static of the class that it extends when the class does not
    /// declare one of its own.
    pub(super) fn the_static_of_the_class_of_the_value(&self, target: &Value, name: &str) -> Option<Value> {
        let Value::Object(object) = target else {
            return None;
        };
        let class = object.borrow().class.clone();
        let class_value = self.class_value_of(&class)?;
        let Value::Object(class_object) = &class_value else {
            return None;
        };
        if let Some(value) = class_object.borrow().value_of(name) {
            return Some(value);
        }
        // The chain of the classes: the static of the class that the class
        // extends is a static of the class.
        let mut base = self.the_base_of_the_value(&class_value);
        let mut depth = 0;
        while let Some(current) = base {
            if depth >= 64 {
                break;
            }
            depth += 1;
            if let Value::Object(base_object) = &current
                && let Some(value) = base_object.borrow().value_of(name) {
                    return Some(value);
                }
            base = self.the_base_of_the_value(&current);
        }
        None
    }

    /// The members of an object of the v1: the properties that it owns and
    /// the items of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `{b: 1}` has one member, and the `[1, 2]` has two, and the `[1, 2]`
    /// with the property "b" has three.
    pub(super) fn the_members_of_the_v1(&self, target: &Value) -> usize {
        let Value::Object(object) = target else {
            return 0;
        };
        let mut count = 0;
        for name in object.borrow().properties.keys() {
            // The names that the runtime owns are not members of the object.
            if name.as_str() == BASE
                || name.as_str() == CLASS_NAME
                || name.as_str() == "prototype"
                || name.as_str() == "array state"
                || name.starts_with('\u{1}')
            {
                continue;
            }
            count += 1;
        }
        count + crate::classes::array::the_number_of_the_items(target)
    }

    /// A method every object has, and the name of it is not in the
    /// failure.
    pub(super) fn the_base_method(
        &mut self,
        target: &Value,
        name: &str,
        arguments: &[Value],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        if matches!(
            target,
            Value::Int(_) | Value::Float(_) | Value::Text(_) | Value::Reference(_)
        ) {
            if !self.dialect.the_object_has_the_methods_of_the_base_object() {
                return None;
            }
            let prim_class = match target {
                Value::Int(_) => "integer",
                Value::Float(_) => "float",
                Value::Text(_) => "string",
                Value::Reference(_) => "varref",
                _ => unreachable!(),
            };
            let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
            let method = name.to_string();
            let missing = || {
                RuntimeFailure::Error(RuntimeError {
                    message: format!("{method} needs a name."),
                    line,
                })
            };
            return match name.to_lowercase().as_str() {
                "hasprop" => {
                    let Some(prop_name) = arguments.first().map(|v| v.to_text()) else {
                        return Some(Err(missing()));
                    };
                    if prop_name.eq_ignore_ascii_case("__class")
                        || prop_name.eq_ignore_ascii_case("base")
                        || prop_name.eq_ignore_ascii_case("__init")
                    {
                        return Some(Ok(Value::Int(1)));
                    }
                    let lower_prop = prop_name.to_lowercase();
                    let mut found = false;
                    let mut cur = Some(prim_class.to_string());
                    for _ in 0..16 {
                        let Some(c) = cur else { break };
                        if let Some(proto_val) = self.the_prototype_of(&c) {
                            if self
                                .the_own_properties_of_a_prototype(&proto_val)
                                .iter()
                                .any(|member| member.eq_ignore_ascii_case(&prop_name))
                            {
                                found = true;
                                break;
                            }
                            if let Value::Object(proto_obj) = &proto_val
                                && proto_obj.borrow().value_of(&lower_prop).is_some()
                                && lower_prop != CLASS_NAME
                                && lower_prop != BASE
                            {
                                found = true;
                                break;
                            }
                        }
                        cur = self.the_base_of_the_class_name(&c);
                    }
                    Some(Ok(Value::Int(found as i64)))
                }
                "hasmethod" => {
                    let method_name = match arguments.first() {
                        None | Some(Value::Unset | Value::Skipped) => "Call".to_string(),
                        Some(v) => v.to_text(),
                    };
                    let lower_m = method_name.to_lowercase();
                    let mut found = matches!(
                        lower_m.as_str(),
                        "hasprop" | "hasmethod" | "hasbase" | "getmethod" | "__init"
                    ) || (v2_1 && lower_m == "props")
                        || self.the_extension_method(prim_class, &method_name).is_some();
                    if !found {
                        let mut cur = Some(prim_class.to_string());
                        for _ in 0..16 {
                            let Some(c) = cur else { break };
                            if let Some(proto_val) = self.the_prototype_of(&c)
                                && self.has_callable_descriptor_on(&proto_val, &method_name)
                            {
                                found = true;
                                break;
                            }
                            cur = self.the_base_of_the_class_name(&c);
                        }
                    }
                    Some(Ok(Value::Int(found as i64)))
                }
                "hasbase" => {
                    let Some(base) = arguments.first() else {
                        return Some(Err(missing()));
                    };
                    if !matches!(base, Value::Object(_)) {
                        return Some(Err(RuntimeFailure::Error(RuntimeError {
                            message: format!("Expected an object but got {}.", the_kind_of(base)),
                            line,
                        })));
                    }
                    let target_proto = self.the_class_of_the_prototype(base);
                    let mut matched = false;
                    if let Some(target_cls) = target_proto.as_deref() {
                        let mut cur = Some(prim_class.to_string());
                        for _ in 0..16 {
                            let Some(c) = cur else { break };
                            if c == target_cls {
                                matched = true;
                                break;
                            }
                            cur = self.the_base_of_the_class_name(&c);
                        }
                    }
                    Some(Ok(Value::Int(matched as i64)))
                }
                "getmethod" => {
                    let method_name = match arguments.first() {
                        None | Some(Value::Unset | Value::Skipped) => "Call".to_string(),
                        Some(v) => v.to_text(),
                    };
                    let lower_m = method_name.to_lowercase();
                    if matches!(
                        lower_m.as_str(),
                        "hasprop" | "hasmethod" | "hasbase" | "getmethod"
                    ) {
                        let spelled =
                            crate::classes::the_name_of_a_method_of_the_base_object(&lower_m);
                        let (min, max) =
                            crate::classes::the_arity_of("object", &lower_m).unwrap_or((0, 0));
                        return Some(Ok(self.method_reference_of_the_base_object_with(
                            &spelled,
                            &lower_m,
                            min + 1,
                            max + 1,
                            false,
                        )));
                    }
                    if v2_1 && lower_m == "props" {
                        return Some(Ok(self.method_reference_of_the_base_object_with(
                            "Props", "props", 1, 1, false,
                        )));
                    }
                    let mut cur = Some(prim_class.to_string());
                    for _ in 0..16 {
                        let Some(c) = cur else { break };
                        if let Some(proto_val) = self.the_prototype_of(&c)
                            && let Some(callable) =
                                self.the_call_of_the_descriptor(&proto_val, &method_name)
                        {
                            return Some(Ok(callable));
                        }
                        cur = self.the_base_of_the_class_name(&c);
                    }
                    if self.the_v2_1_mode_is_carried() {
                        Some(Ok(Value::Unset))
                    } else {
                        Some(Err(crate::classes::named(
                            self.no_method(target, &method_name, line),
                            "GetMethod",
                        )))
                    }
                }
                _ => None,
            };
        }
        let Value::Object(object) = target else {
            return None;
        };
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // object of the v1 has no method of the base object of the v2, and it
        // has the `Count()` and the `Length()`.
        if !self.dialect.the_object_has_the_methods_of_the_base_object() {
            return self.the_method_of_the_v1(target, name, arguments, line);
        }
        let class = object.borrow().class.clone();
        let method = name.to_string();
        let missing = || {
            RuntimeFailure::Error(RuntimeError {
                message: format!("{method} needs a name."),
                line,
            })
        };
        match name.to_lowercase().as_str() {
            "props"
                if self.the_v2_1_mode_is_carried()
                    || self
                        .dialect
                        .carries_the_member_of_the_extension("object", "props") =>
            {
                let pairs = self.the_properties_of_a_value(target, line)?;
                Some(Ok(crate::classes::enumerator::make(
                    pairs,
                    crate::classes::enumerator::Alone::TheKey,
                )))
            }
            "clone" => {
                // Measured on the binary of v2.0.19: the
                // copy of an object is an object of the same class, and
                // the state of it is copied. The copy of the base object
                // refuses an object of a class of the runtime that has a
                // copy of its own: the type of the argument is not the
                // one that is wanted.
                //
                // The copy of a prototype is refused the same way: the
                // prototype is not an object that can be copied.
                //
                // Measured on the binary of v2.1-alpha.39: the v2.1 copies the
                // prototype of a class of the script whose chain carries no
                // `Clone` of its own -- typed properties and all -- and the
                // prototype of a struct has no `Clone` at all: "This value of
                // type "Prototype" has no method named "Clone".".
                if class == "prototype" {
                    if self.dialect.policy().parser.the_struct_keyword_is_known
                        && let Some(owner) = self.the_class_of_the_prototype(target)
                    {
                        if crate::structs::is_a_struct_class_name(&owner)
                            || self
                                .classes
                                .get(&owner)
                                .is_some_and(|definition| definition.is_struct)
                        {
                            return Some(Err(self.no_method(target, "Clone", line)));
                        }
                        if self.classes.contains_key(&owner)
                            && !self
                                .class_chain(&owner)
                                .iter()
                                .any(|base| crate::classes::the_method_of(base, "clone").is_some())
                        {
                            return Some(Ok(self.clone_of_an_object(target)));
                        }
                    }
                    return Some(Err(RuntimeFailure::Error(RuntimeError {
                        message: "Type mismatch.".to_string(),
                        line,
                    })));
                }
                if crate::classes::the_method_of(&class, "clone").is_some() {
                    return Some(Err(RuntimeFailure::Error(RuntimeError {
                        message: "Type mismatch.".to_string(),
                        line,
                    })));
                }
                // The alpha.34 change: an object with typed properties has no
                // meaningful copy, so the v2.1 refuses it instead of making
                // one whose fields no longer belong to the layout.
                if self.dialect.policy().parser.the_struct_keyword_is_known
                    && let Value::Object(object) = target
                        && object.borrow().properties.values().any(|property| {
                            matches!(&property.value, Value::Object(cell)
                                if cell.borrow().class == crate::runtime::DESCRIPTOR
                                    && cell.borrow().value_of("type").is_some())
                        }) {
                            let value = crate::classes::error::construct(
                                "typeerror",
                                &[Value::Text("This object has typed properties and cannot be cloned.".into())],
                                self,
                                line,
                            );
                            return Some(match value {
                                Ok(value) => {
                                    self.throw_the_value(value);
                                    Err(RuntimeFailure::Error(RuntimeError {
                                        message: "the value was thrown".into(),
                                        line,
                                    }))
                                }
                                Err(failure) => Err(failure),
                            });
                        }
                Some(Ok(self.clone_of_an_object(target)))
            }
            "call" => {
                // The call of a class value makes an object of the class:
                // the static method of a class is the call of it.
                //
                // Measured on the binary of v2.0.19.
                let class = self.class_name_of(target)?;
                Some(self.construct_with_values(&class, arguments, line))
            }
            "hasprop" => {
                let Some(name) = arguments.first().map(|value| value.to_text()) else {
                    return Some(Err(missing()));
                };
                let found = object.borrow().properties.contains_key(&name.to_lowercase())
                    // Every value carries its class, and the base object
                    // has the property of it.
                    || name.eq_ignore_ascii_case("__class")
                    // Every object has a base.
                    //
                    // Measured on the binary of v2.0.19:
                    // `obj.HasProp("Base")` answers 1.
                    || name.eq_ignore_ascii_case("base")
                    // The methods of the class are the properties of the
                    // object, and a static method is not one of them.
                    //
                    // Measured on the binary of v2.0.19:
                    // `obj.HasProp("Say")` answers 1 when `Say` is a method
                    // of the class, and 0 when it is a static one.
                    || self.find_the_instance_method_in(&class, &name).is_some()
                    || crate::classes::the_method_of(&class, &name).or_else(|| self.the_extension_method(&class, &name)).is_some()
                    // The properties that have a getter are the properties
                    // of the object.
                    || self.the_accessor_of(target, &name).is_some()
                    || self.has_prop_on_base(target, &name)
                    || (self.is_struct_instance(target)
                        && (name.eq_ignore_ascii_case("ptr")
                            || name.eq_ignore_ascii_case("size")
                            || self.the_struct_layout(&class).is_some_and(|l| {
                                l.fields
                                    .iter()
                                    .any(|f| f.name.eq_ignore_ascii_case(&name))
                            })))
                    // Every class has an initialiser, and it is a member of
                    // the class.
                    || name.eq_ignore_ascii_case("__init")
                    || (crate::classes::the_base_object_has_the_method(&name)
                        && !(self.is_non_object_struct(target)
                            && is_object_only_base_method(&name.to_lowercase())))
                    // v2.1+ prototype-defined built-in properties (such as
                    // `PropRef.__Value`, `ComValueRef.__Value`, `Struct.Ptr`/`Size`).
                    || (self.dialect.policy().parser.the_struct_keyword_is_known
                        && self.the_prototype_of(&class).is_some_and(|proto_val| {
                            self.the_own_properties_of_a_prototype(&proto_val)
                                .iter()
                                .any(|member| member.eq_ignore_ascii_case(&name))
                        }));
                // The prototype of a class has the properties of the class.
                //
                // Measured on the binary of v2.0.19:
                // `Map.Prototype.HasProp("Count")` answers 1.
                let found = if let Some(class) = self.the_class_of_the_prototype(target) {
                    // The prototype of a class has the methods of the class
                    // and the ones of its base, and not the properties of
                    // the class.
                    //
                    // Measured on the binary of v2.0.19:
                    // `Map.Prototype.HasProp("Count")` answers 1, and
                    // `C.Prototype.HasProp("value")` answers 0 when `value`
                    // is a variable of the class.
                    let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
                    let mut in_proto_chain = false;
                    let mut cur = Some(class.clone());
                    for _ in 0..16 {
                        let Some(c) = cur else { break };
                        if let Some(proto_val) = self.the_prototype_of(&c)
                            && self
                                .the_own_properties_of_a_prototype(&proto_val)
                                .iter()
                                .any(|member| member.eq_ignore_ascii_case(&name))
                        {
                            in_proto_chain = true;
                            break;
                        }
                        cur = self.the_base_of_the_class_name(&c);
                    }
                    in_proto_chain
                        || crate::classes::the_members_of_the_prototype_and_its_base(&class)
                            .iter()
                            .any(|member| {
                                member.eq_ignore_ascii_case(&name)
                                    && (v2_1
                                        || !(name.eq_ignore_ascii_case("onmessage")
                                            || name.eq_ignore_ascii_case("setcue")))
                            })
                        || self.find_the_instance_method_in(&class, &name).is_some()
                        // The properties that have a getter are the members
                        // of the prototype.
                        || self.the_accessor_of(target, &name).is_some()
                        || name.eq_ignore_ascii_case("__init")
                        || name.eq_ignore_ascii_case("__class")
                        || (!crate::classes::the_prototype_is_not_one(&class)
                            && name.eq_ignore_ascii_case("base"))
                        || (class == "clipboardall"
                            && (name.eq_ignore_ascii_case("ptr")
                                || name.eq_ignore_ascii_case("size")))
                        || (class == "comvalue" && name.eq_ignore_ascii_case("ptr"))
                        || (v2_1 && class == "gui" && name.eq_ignore_ascii_case("fonthandle"))
                        || self
                            .dialect
                            .carries_the_member_of_the_extension(&class, &name)
                } else if self.class_name_of(target).is_some() {
                    // A class value has the prototype, the base and the
                    // static methods, and every value carries its class.
                    // The properties of the class are not its own.
                    //
                    // Measured on the binary of v2.0.19:
                    // `C.HasProp("__Init")` answers 1, and the initialiser
                    // is an own property of the class value.
                    let mut in_class_chain = false;
                    let mut cur = self.class_name_of(target);
                    for _ in 0..16 {
                        let Some(c) = cur else { break };
                        if let Some(cls_val) = self.class_value_of(&c)
                            && self
                                .the_own_properties_of_a_class_value(&cls_val)
                                .iter()
                                .any(|own| own.eq_ignore_ascii_case(&name))
                        {
                            in_class_chain = true;
                            break;
                        }
                        cur = self.the_base_of_the_class_name(&c);
                    }
                    in_class_chain
                        || object
                            .borrow()
                            .properties
                            .contains_key(&name.to_lowercase())
                        || name.eq_ignore_ascii_case("base")
                        || self
                            .the_static_methods_of_a_class_value(target)
                            .iter()
                            .any(|method| *method == name.to_lowercase())
                        || name.eq_ignore_ascii_case("__class")
                } else {
                    found
                };
                Some(Ok(Value::Int(found as i64)))
            }
            "hasmethod" => {
                let name_omitted =
                    matches!(arguments.first(), None | Some(Value::Unset | Value::Skipped));
                let name = match arguments.first() {
                    None | Some(Value::Unset | Value::Skipped) => "Call".to_string(),
                    Some(value) => value.to_text(),
                };
                let param_count = Self::optional_param_count(arguments);
                // The methods of the base object are the methods of every
                // object, and the methods of a class of the runtime are the
                // methods of its instances. A class has the methods of the
                // base object, and not the methods of the class it is.
                // The prototype of a class carries the methods of the class
                // it is the prototype of.
                let class = if class == "prototype" {
                    object
                        .borrow()
                        .value_of(CLASS_NAME)
                        .map(|name| name.to_text().to_lowercase())
                        .unwrap_or(class)
                } else {
                    class
                };
                let found = if let Some(cls) = self.class_name_of(target) {
                    if cls.eq_ignore_ascii_case("any") && name.eq_ignore_ascii_case("call") {
                        false
                    } else {
                        // A class has the static methods, and the methods of its
                        // instances are not its own.
                        self.the_static_methods_of_a_class_value(target)
                            .contains(&name.to_lowercase())
                            || (self
                                .dialect
                                .carries_the_member_of_the_extension(&cls, &name)
                                && crate::extensions::the_method_of(&cls, &name).is_some())
                    }
                } else if let Some(class) = self.the_class_of_the_prototype(target) {
                    // The prototype of a class has the methods of the class
                    // and the ones of its base, and not the static ones.
                    //
                    // Measured on the binary of v2.0.19:
                    // `C.Prototype.HasMethod("Say")` answers 1 when `Say` is
                    // a method of the class, and 0 when it is a static one.
                    let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
                    self.find_the_instance_method_in(&class, &name).is_some()
                        || (crate::classes::the_methods_of_the_prototype_and_its_base(&class)
                            .iter()
                            .any(|method| method.to_lowercase() == name.to_lowercase())
                            && (v2_1
                                || !((name.eq_ignore_ascii_case("onmessage")
                                    || name.eq_ignore_ascii_case("setcue"))
                                    && (class == "gui"
                                        || crate::classes::gui::the_nested(&class).is_some()))))
                        || (!crate::classes::the_prototype_is_not_one(&class)
                            && crate::classes::the_method_of_in_dialect(&class, &name, v2_1)
                                .is_some())
                        || (!crate::classes::the_prototype_is_not_one(&class)
                            && crate::classes::the_base_object_has_the_method(&name)
                            && !(self.is_non_object_struct(target)
                                && is_object_only_base_method(&name.to_lowercase())))
                        || (self
                            .dialect
                            .carries_the_member_of_the_extension(&class, &name)
                            && crate::extensions::the_method_of(&class, &name).is_some())
                } else {
                    // A static method is not a member of an instance.
                    //
                    // Measured on the binary of v2.0.19:
                    // `obj.HasMethod("Say")` answers 0 when `Say` is a
                    // static method of the class of the object.
                    self.find_method_on(target, &name).is_some()
                        || crate::classes::the_method_of_in_dialect(
                            &class,
                            &name,
                            self.dialect.policy().parser.the_struct_keyword_is_known,
                        )
                        .or_else(|| {
                            self.the_extension_method(&class, &name)
                                .map(|(s, mn, mx)| (s, mn, mx, false))
                        })
                        .is_some()
                        || (crate::classes::the_base_object_has_the_method(&name)
                            && !(self.is_non_object_struct(target)
                                && is_object_only_base_method(&name.to_lowercase())))
                };
                // Every class has an initialiser, and it is a method of the
                // class and of its instances.
                //
                // Measured on the binary of v2.0.19:
                // `m.HasMethod("__Init")` answers 1, and so does
                // `C.HasMethod("__Init")`.
                let found = found
                    || name.eq_ignore_ascii_case("__init")
                    || self.has_callable_descriptor_on(target, &name);
                let found = if found
                    && let Some(count) = param_count
                {
                    if matches!(class.as_str(), "func" | "closure" | "boundfunc")
                        && name.eq_ignore_ascii_case("call")
                    {
                        Self::method_accepts_param_count(target, count, false)
                    } else if let Some(cls) = self.class_name_of(target) {
                        if let Some((defining, method)) =
                            self.find_the_static_method_in(&cls, &name.to_lowercase())
                        {
                            Self::method_accepts_param_count(
                                &self.static_method_reference(&defining, &method),
                                count,
                                true,
                            )
                        } else if let Ok(method_val) = self.the_static_method_inner(
                            target,
                            &[Value::Text(name.clone().into())],
                            line,
                        ) && !matches!(method_val, Value::Unset)
                        {
                            Self::method_accepts_param_count(&method_val, count, true)
                        } else {
                            count >= 0
                        }
                    } else if let Some(proto_cls) = self.the_class_of_the_prototype(target) {
                        let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
                        if let Some((defining, method)) =
                            self.find_the_instance_method_in(&proto_cls, &name)
                        {
                            Self::method_accepts_param_count(
                                &self.method_reference(&defining, &method),
                                count,
                                true,
                            )
                        } else if let Some((spelled, min, max, is_variadic)) =
                            (!crate::classes::the_prototype_is_not_one(&proto_cls))
                                .then(|| {
                                    crate::classes::the_method_of_in_dialect(
                                        &proto_cls, &name, v2_1,
                                    )
                                })
                                .flatten()
                                .or_else(|| {
                                    self.the_extension_method(&proto_cls, &name)
                                        .map(|(s, mn, mx)| (s, mn, mx, false))
                                })
                        {
                            Self::method_accepts_param_count(
                                &self.method_reference_of_a_class_type_with(
                                    &proto_cls,
                                    spelled,
                                    min,
                                    max,
                                    is_variadic,
                                ),
                                count,
                                true,
                            )
                        } else if crate::classes::the_base_object_has_the_method(&name) {
                            let (min, max) =
                                crate::classes::the_arity_of("object", &name).unwrap_or((0, 0));
                            let effective = count + 1;
                            count >= 0 && effective > min && effective <= max + 1
                        } else {
                            count >= 0
                        }
                    } else {
                        let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
                        if let Some((defining, method)) =
                            self.find_the_instance_method_in(&class, &name)
                        {
                            Self::method_accepts_param_count(
                                &self.method_reference(&defining, &method),
                                count,
                                true,
                            )
                        } else if !name_omitted
                            && let Some(callable) = self.callable_descriptor_or_prop_on(target, &name)
                        {
                            Self::method_accepts_param_count(&callable, count, true)
                        } else if let Some((spelled, min, max, is_variadic)) =
                            crate::classes::the_method_of_in_dialect(&class, &name, v2_1).or_else(
                                || {
                                    self.the_extension_method(&class, &name)
                                        .map(|(s, mn, mx)| (s, mn, mx, false))
                                },
                            )
                        {
                            Self::method_accepts_param_count(
                                &self.method_reference_of_a_class_type_with(
                                    &class,
                                    spelled,
                                    min,
                                    max,
                                    is_variadic,
                                ),
                                count,
                                true,
                            )
                        } else if crate::classes::the_base_object_has_the_method(&name) {
                            let (min, max) =
                                crate::classes::the_arity_of("object", &name).unwrap_or((0, 0));
                            let effective = count + 1;
                            count >= 0 && effective > min && effective <= max + 1
                        } else {
                            count >= 0
                        }
                    }
                } else {
                    found
                };
                Some(Ok(Value::Int(found as i64)))
            }
            "getmethod" => {
                let Some(name) = arguments.first().map(|value| value.to_text()) else {
                    return Some(Err(missing()));
                };
                let param_count = Self::optional_param_count(arguments);
                let check_arity = |val: Value, includes_this: bool| -> Result<Value, RuntimeFailure> {
                    if let Some(count) = param_count
                        && !Self::method_accepts_param_count(&val, count, includes_this)
                    {
                        return Err(crate::classes::named(
                            RuntimeFailure::Error(RuntimeError {
                                message: "Invalid callback function.".to_string(),
                                line,
                            }),
                            "GetMethod",
                        ));
                    }
                    Ok(val)
                };
                if matches!(class.as_str(), "func" | "closure")
                    && name.eq_ignore_ascii_case("call")
                    && let Some(count) = param_count
                    && !Self::method_accepts_param_count(target, count, false)
                {
                    return Some(Err(crate::classes::named(
                        RuntimeFailure::Error(RuntimeError {
                            message: "Invalid callback function.".to_string(),
                            line,
                        }),
                        "GetMethod",
                    )));
                }
                // The prototype of a class holds the methods of the class.
                //
                // Measured on the binary of v2.0.19:
                // `Map.Prototype.GetMethod("Get")` is the method of the `Map`,
                // and `Object.Prototype.GetMethod("Clone")` is the method of
                // the base object.
                if let Some(class) = self.the_class_of_the_prototype(target) {
                    // A method of a class of the script. The static ones are
                    // not the methods of the prototype.
                    //
                    // Measured on the binary of v2.0.19:
                    // `C.Prototype.GetMethod("Say")` is refused when `Say` is
                    // a static method of the class.
                    if name.eq_ignore_ascii_case("__init")
                        && !crate::classes::the_prototype_is_not_one(&class)
                    {
                        return Some(check_arity(self.the_init_of_a_class_value(target), true));
                    }
                    if let Some((defining, method)) =
                        self.find_the_instance_method_in(&class, &name)
                    {
                        return Some(check_arity(self.method_reference(&defining, &method), true));
                    }
                    // A method of a class type of the runtime.
                    let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
                    if let Some((spelled, min, max, is_variadic)) =
                        (!crate::classes::the_prototype_is_not_one(&class))
                            .then(|| crate::classes::the_method_of_in_dialect(&class, &name, v2_1))
                            .flatten()
                            .or_else(|| {
                                self.the_extension_method(&class, &name)
                                    .map(|(s, mn, mx)| (s, mn, mx, false))
                            })
                    {
                        let reference = self.method_reference_of_a_class_type_with(
                            &class,
                            spelled,
                            min,
                            max,
                            is_variadic,
                        );
                        return Some(check_arity(reference, true));
                    }
                    if crate::classes::the_base_object_has_the_method(&name)
                        && !(self.is_non_object_struct(target)
                            && is_object_only_base_method(&name.to_lowercase()))
                    {
                        let spelled =
                            crate::classes::the_name_of_a_method_of_the_base_object(&name);
                        let (min, max) =
                            crate::classes::the_arity_of("object", &name).unwrap_or((0, 0));
                        let reference = self.method_reference_of_the_base_object(
                            &spelled,
                            &name,
                            min + 1,
                            max + 1,
                        );
                        return Some(check_arity(reference, true));
                    }
                    if self.the_v2_1_mode_is_carried() {
                        return Some(Ok(Value::Unset));
                    }
                    return Some(Err(self.no_method(target, &name, line)));
                }
                // A method of a class of the script. A static method is
                // not a member of an instance.
                //
                // Measured on the binary of v2.0.19:
                // `obj.GetMethod("Say")` is refused when `Say` is a static
                // method of the class.
                if let Some((defining, method)) = self.find_the_instance_method_in(&class, &name) {
                    return Some(check_arity(self.method_reference(&defining, &method), true));
                }
                if let Some(callable) = self.callable_descriptor_or_prop_on(target, &name) {
                    return Some(check_arity(callable, true));
                }
                // A method of a class type of the runtime.
                //
                // Measured on the binary of v2.0.19:
                // `m.GetMethod("Get")` is the method of the `Map`.
                let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
                if let Some((spelled, min, max, is_variadic)) =
                    crate::classes::the_method_of_in_dialect(&class, &name, v2_1).or_else(|| {
                        self.the_extension_method(&class, &name)
                            .map(|(s, mn, mx)| (s, mn, mx, false))
                    })
                {
                    let reference = self.method_reference_of_a_class_type_with(
                        &class,
                        spelled,
                        min,
                        max,
                        is_variadic,
                    );
                    return Some(check_arity(reference, true));
                }
                // A method of the base object.
                //
                // Measured on the binary of v2.0.19:
                // `o.GetMethod("Clone")` is the method of the base object.
                if crate::classes::the_base_object_has_the_method(&name)
                    && !(self.is_non_object_struct(target)
                        && is_object_only_base_method(&name.to_lowercase()))
                {
                    let spelled = crate::classes::the_name_of_a_method_of_the_base_object(&name);
                    let (min, max) =
                        crate::classes::the_arity_of("object", &name).unwrap_or((0, 0));
                    let reference =
                        self.method_reference_of_the_base_object(&spelled, &name, min + 1, max + 1);
                    return Some(check_arity(reference, true));
                }
                if self.the_v2_1_mode_is_carried() {
                    return Some(Ok(Value::Unset));
                }
                Some(Err(self.no_method(target, &name, line)))
            }
            "hasbase" => {
                // Measured on the binary of v2.0.19: the base
                // is an object, and the question is whether the base of the
                // object is it.
                let Some(base) = arguments.first() else {
                    return Some(Err(missing()));
                };
                let Value::Object(base) = base else {
                    return Some(Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Expected an object but got {}.", the_kind_of(base)),
                        line,
                    })));
                };
                // A class value is a class and not an instance of one: the
                // chain of a class is the chain of the classes that it
                // extends.
                //
                // Measured on the binary of v2.0.19.
                if self.class_name_of(target).is_some() {
                    let chain = self.the_chain_of_the_class_bases(target);
                    return Some(Ok(Value::Int(chain.iter().any(|object| match object {
                        Value::Object(one) => SharedCell::ptr_eq(one, base),
                        _ => false,
                    }) as i64)));
                }
                let chain = self.the_chain_of_the_bases(target);
                Some(Ok(Value::Int(
                    chain.iter().any(|object| SharedCell::ptr_eq(object, base)) as i64,
                )))
            }
            "hasownprop" => {
                let Some(name) = arguments.first().map(|value| value.to_text()) else {
                    return Some(Err(missing()));
                };
                let lower = name.to_lowercase();
                // The prototype of a class owns the members of the class.
                //
                // Measured on the binary of v2.0.19: the
                // prototype of a `Map` owns the class of the value and the
                // twelve members of the class.
                if let Some(class) = self.the_class_of_the_prototype(target) {
                    // The prototype of an `Any`, of a `ComObject` and of a
                    // `ComValue` is not a prototype: it has no method at all.
                    if crate::classes::the_prototype_is_not_one(&class) {
                        return Some(Err(RuntimeFailure::Detailed(
                            RuntimeError {
                                message: format!(
                                    "This value of type \"{}\" has no method named \"HasOwnProp\".",
                                    self.the_type_of(target)
                                ),
                                line,
                            },
                            Detail {
                                what: String::new(),
                                extra: String::new(),
                            },
                        )));
                    }
                    let own = self
                        .the_own_properties_of_a_prototype(target)
                        .iter()
                        .any(|name| name.to_lowercase() == lower);
                    return Some(Ok(Value::Int(own as i64)));
                }
                // The members a function carries of its own making (its
                // name, the number of its parameters, the flags) are not
                // properties the script wrote, and are not own. A property
                // the script defines over a function (`DefineProp`, as a
                // script rewrites the `Call` of a built-in) is its own.
                let own = if matches!(object.borrow().class.as_str(), "func" | "closure") {
                    object.borrow().properties.contains_key(&lower)
                        && !the_intrinsic_member_of_a_function(&lower)
                } else if self.class_name_of(target).is_some() {
                    // The table of a class value is the tree's own, and the
                    // name of the class and the base and the prototype are
                    // not properties of it. The names that the script wrote
                    // are its own properties.
                    object.borrow().properties.contains_key(&lower)
                        && lower != CLASS_NAME
                        && lower != BASE
                        && lower != "prototype"
                } else {
                    object.borrow().properties.contains_key(&lower)
                };
                // The call of a class is its own property, and so are the
                // static methods that the class declares. The methods of
                // the base object are inherited, and not own.
                //
                // Measured on the binary of v2.0.19.
                // A class value owns the members that v2 gives it, and the
                // methods of the base object are inherited, and not own.
                //
                // Measured on the binary of v2.0.19.
                let own = own
                    || (self.class_name_of(target).is_some()
                        && self
                            .the_own_properties_of_a_class_value(target)
                            .iter()
                            .any(|name| name.to_lowercase() == lower));
                Some(Ok(Value::Int(own as i64)))
            }
            "ownprops" => {
                // Measured on the binary of v2.0.19: the own
                // properties of v2 are an enumerator, and it gives the name
                // when the caller wants one value. The value of a property
                // that is a descriptor is the value of the property, and
                // not the descriptor.
                // The prototype of a class owns the members of the class.
                //
                // Measured on the binary of v2.0.19: the
                // prototype of a `Map` owns the class of the value and the
                // twelve members of the class.
                if let Some(class) = self.the_class_of_the_prototype(target) {
                    if crate::classes::the_prototype_is_not_one(&class) {
                        return Some(Err(RuntimeFailure::Detailed(
                            RuntimeError {
                                message: format!(
                                    "This value of type \"{}\" has no method named \"OwnProps\".",
                                    self.the_type_of(target)
                                ),
                                line,
                            },
                            Detail {
                                what: String::new(),
                                extra: String::new(),
                            },
                        )));
                    }
                    return Some(Ok(self.prototype_own_props_enumerator(target)));
                }
                // A class value owns the members that v2 gives it.
                //
                // Measured on the binary of v2.0.19: the class
                // value of a class of the runtime owns the call of the class
                // and the prototype, and the class value of a class of the
                // script owns the initialiser of the class, the prototype
                // and the static methods that the class declares.
                if self.class_name_of(target).is_some() {
                    let mut pairs: Vec<(Value, Value)> = Vec::new();
                    for name in self.the_own_properties_of_a_class_value(target) {
                        let lower = name.to_lowercase();
                        let static_access = self
                            .class_name_of(target)
                            .and_then(|class| self.classes.get(&class))
                            .and_then(|def| def.accessors.get(&lower))
                            .filter(|access| access.is_static)
                            .cloned();
                        let value = if let Some(access) = static_access {
                            let desc = self.accessor_descriptor_table(&access);
                            Value::Object(SharedCell::new(Object {
                                class: DESCRIPTOR.to_string(),
                                properties: desc,
                            }))
                        } else {
                            let raw = self.the_value_of_an_own_property_of_a_class_value(
                                target, &name, line,
                            );
                            // Measured on v2.0.33: class methods (`__Init`, static methods)
                            // appear in 1-variable `OwnProps()` and `ObjOwnPropCount()`, and
                            // are skipped in 2-variable `OwnProps()` like `Call` descriptors.
                            if lower == "__init"
                                || (lower != "prototype"
                                    && self.the_class_that_a_class_holds(target, &name).is_none()
                                    && self.is_a_function(&raw))
                            {
                                let mut desc = BTreeMap::new();
                                put(&mut desc, "call", raw);
                                Value::Object(SharedCell::new(Object {
                                    class: DESCRIPTOR.to_string(),
                                    properties: desc,
                                }))
                            } else {
                                raw
                            }
                        };
                        pairs.push((Value::Text(name.into()), value));
                    }
                    // The properties that the script wrote are own as well.
                    for (name, property) in object.borrow().properties.iter() {
                        if name.as_str() == BASE
                            || name.as_str() == CLASS_NAME
                            || name.as_str() == "prototype"
                            || name.starts_with('\u{1}')
                        {
                            continue;
                        }
                        pairs.push((Value::Text(property.name.clone().into()), property.value.clone()));
                    }
                    // The names are in the order of v2, and the case of them
                    // does not count.
                    pairs.sort_by(|left, right| {
                        left.0
                            .to_text()
                            .to_lowercase()
                            .cmp(&right.0.to_text().to_lowercase())
                    });
                    return Some(Ok(crate::classes::enumerator::make_own_props(
                        target.clone(),
                        pairs,
                        crate::classes::enumerator::Alone::TheKey,
                    )));
                }
                // The members a function carries of its own making are not
                // own properties; a property the script defines over it is.
                // The names are the ones that the script wrote, and they
                // are in the order of v2: the case of them does not count.
                //
                // Measured on the binary of v2.0.19: `o.X := 1`
                // gives the own property the name "X", and the first write
                // is the one that fixes the case of it.
                let the_class = object.borrow().class.clone();
                let is_a_function = matches!(the_class.as_str(), "func" | "closure");
                let own: Vec<(String, Value)> = {
                    let borrowed = object.borrow();
                    let mut own: Vec<(String, Value)> =
                        the_properties_in_the_order_of_the_object(&borrowed)
                            .into_iter()
                            .filter(|(name, _)| {
                                name.as_str() != BASE
                                    && name.as_str() != CLASS_NAME
                                    // The keys the tree keeps for itself begin with
                                    // the mark of the hidden properties: the
                                    // enumeration of v2 does not show them.
                                    && !name.starts_with('\u{1}')
                                    && !(is_a_function
                                        && the_intrinsic_member_of_a_function(name))
                            })
                            .map(|(_, property)| (property.name.clone(), property.value.clone()))
                            .collect();
                    // The order of v2 is the order of the names; an unsorted
                    // object of the AHK_H keeps the order of the writes.
                    if !the_object_is_unsorted(&borrowed) {
                        own.sort_by_key(|(name, _)| name.to_lowercase());
                    }
                    own
                };
                let pairs: Vec<(Value, Value)> = own
                    .into_iter()
                    .map(|(name, value)| (Value::Text(name.into()), value))
                    .collect();
                Some(Ok(crate::classes::enumerator::make_own_props(
                    target.clone(),
                    pairs,
                    crate::classes::enumerator::Alone::TheKey,
                )))
            }
            "defineprop" => {
                let Some(name) = arguments.first().map(|value| value.to_text()) else {
                    return Some(Err(missing()));
                };
                // Measured on the binary of v2.0.19: the
                // second parameter is a descriptor, and a value that is
                // not one is refused with the reason.
                let descriptor = match self.the_descriptor(arguments.get(1), line) {
                    Ok(descriptor) => descriptor,
                    Err(failure) => return Some(Err(failure)),
                };
                // Measured on the binary of v2.1-alpha.39: a typed property is
                // not added to an object that is not a struct.
                if self.dialect.policy().parser.the_struct_keyword_is_known
                    && !self.is_struct_instance(target)
                    && let Value::Object(given) = &descriptor
                    && given.borrow().value_of("type").is_some()
                {
                    return Some(Err(RuntimeFailure::Error(RuntimeError {
                        message: "Cannot add typed property.".to_string(),
                        line,
                    })));
                }
                // Measured on the source of v2.1-alpha.39: the descriptor
                // carries an `Enumerable` member, and a false answer defines
                // a property that `Props` and the debugger do not enumerate.
                // A descriptor without the member is enumerable.
                let enumerable = if self.dialect.policy().runtime.a_descriptor_may_carry_enumerability {
                    match arguments.get(1) {
                        Some(Value::Object(given)) => given
                            .borrow()
                            .value_of("enumerable")
                            .map(|value| self.the_value_is_true(&value))
                            .unwrap_or(true),
                        _ => true,
                    }
                } else {
                    true
                };
                // Measured on the test suite of KeySharp (the corpus script
                // `class-ownprops.ahk`) and on the notes of v2.1-alpha: a
                // descriptor that names only one of the two accessors of a
                // property that is already described keeps the other one --
                // `DefineProp("a", {set: ...})` over a property that has a getter
                // keeps the getter, and the read answers what the getter
                // answered before.
                if self.dialect.policy().runtime.a_property_that_holds_a_function_is_a_method {
                    // A descriptor that carries a value is a property of its own
                    // and replaces the one before it; one that carries only
                    // accessors keeps the accessor the previous one has.
                    if matches!(&descriptor, Value::Object(fresh) if fresh.borrow().value_of("value").is_some())
                    {
                        put_with(
                            &mut object.borrow_mut().properties,
                            &name,
                            descriptor,
                            enumerable,
                        );
                        return Some(Ok(target.clone()));
                    }
                    let old = object.borrow().value_of(&name.to_lowercase());
                    if let (Some(old), Value::Object(fresh)) = (old, &descriptor)
                        && self.is_a_descriptor(&old)
                            && let Value::Object(before) = &old {
                                for key in ["get", "set"] {
                                    if fresh.borrow().value_of(key).is_some() {
                                        continue;
                                    }
                                    if let Some(held) = before.borrow().value_of(key) {
                                        put(&mut fresh.borrow_mut().properties, key, held);
                                    }
                                }
                            }
                }
                put_with(
                    &mut object.borrow_mut().properties,
                    &name,
                    descriptor,
                    enumerable,
                );
                // The answer of v2 is the object itself.
                Some(Ok(target.clone()))
            }
            "deleteprop" => {
                let Some(name) = arguments.first().map(|value| value.to_text()) else {
                    return Some(Err(missing()));
                };
                let gone = object
                    .borrow_mut()
                    .properties
                    .remove(&name.to_lowercase())
                    .map(|property| property.value);
                // Measured on v2.0.33 (`v2_deleteprop_matrix`): `DeleteProp`
                // returns the removed plain value or descriptor `Value`, and
                // returns empty string (or `unset` in v2.1) for `Get`/`Set`/`Call`
                // descriptors or missing properties without invoking getters or
                // leaking the internal `"Property descriptor"` object.
                Some(Ok(match gone {
                    None => self.the_dialect_unset(),
                    Some(value) if self.is_a_descriptor(&value) => match value {
                        Value::Object(desc) => desc
                            .borrow()
                            .value_of("value")
                            .unwrap_or_else(|| self.the_dialect_unset()),
                        _ => self.the_dialect_unset(),
                    },
                    Some(value) => value,
                }))
            }
            "getownpropdesc" => {
                let Some(name) = arguments.first().map(|value| value.to_text()) else {
                    return Some(Err(missing()));
                };
                let key = name.to_lowercase();
                let value = object.borrow().value_of(&key);
                match value {
                    Some(value) => {
                        // Measured on the binary of v2.0.19:
                        // the descriptor that comes back is an object with
                        // the members of it, and not a class of its own.
                        let table = match self.the_members_of_a_descriptor(&value) {
                            Some(members) => members,
                            None => {
                                let mut table = BTreeMap::new();
                                put(&mut table, "value", value);
                                table
                            }
                        };
                        Some(Ok(Value::Object(SharedCell::new(Object {
                            class: "object".to_string(),
                            properties: table,
                        }))))
                    }
                    None => {
                        if let Some(descriptor_table) =
                            self.the_class_or_proto_own_prop_desc(target, &name, &key, line)
                        {
                            return Some(Ok(Value::Object(SharedCell::new(Object {
                                class: "object".to_string(),
                                properties: descriptor_table,
                            }))));
                        }
                        // In v2.1, a struct class prototype exposes its typed
                        // fields via `GetOwnPropDesc`, reporting `Type`,
                        // `Offset`, and `Pack` (`StructPack_01.ahk`).
                        if self.dialect.policy().parser.the_struct_keyword_is_known
                            && let Some(proto_class) = self.the_class_of_the_prototype(target) {
                                let _ = self.resolve_struct_field_types(&proto_class, line);
                                if let Some(layout) = self.the_struct_layout(&proto_class)
                                    && let Some(field) = layout
                                        .fields
                                        .iter()
                                        .find(|f| f.name.eq_ignore_ascii_case(&key))
                                    {
                                        let mut table = BTreeMap::new();
                                        let def_field = self
                                            .classes
                                            .get(&proto_class.to_lowercase())
                                            .and_then(|c| {
                                                c.fields
                                                    .iter()
                                                    .find(|f| f.name.eq_ignore_ascii_case(&key))
                                            });
                                        let type_name = def_field
                                            .map(|f| f.type_name.clone())
                                            .unwrap_or_else(|| match &field.field_type {
                                                crate::structs::FieldType::Numeric(k) => {
                                                    format!("{k:?}")
                                                }
                                                crate::structs::FieldType::Struct(s) => s.clone(),
                                                crate::structs::FieldType::Array(e, n) => {
                                                    format!("{e}[{n}]")
                                                }
                                                crate::structs::FieldType::Pointer(p) => {
                                                    format!("{p}.Ptr")
                                                }
                                            });
                                        let type_val = self
                                            .class_value_of(&type_name)
                                            .unwrap_or_else(|| Value::Text(type_name.into()));
                                        put(&mut table, "type", type_val);
                                        put(&mut table, "offset", Value::Int(field.offset as i64));
                                        let effective_pack = def_field
                                            .map(|f| f.pack)
                                            .filter(|&p| p > 0)
                                            .or_else(|| {
                                                self.classes
                                                    .get(&proto_class.to_lowercase())
                                                    .map(|c| c.pack)
                                                    .filter(|&p| p > 0)
                                            });
                                        if let Some(pack) = effective_pack {
                                            put(&mut table, "pack", Value::Int(pack as i64));
                                        }
                                        return Some(Ok(Value::Object(SharedCell::new(Object {
                                            class: "object".to_string(),
                                            properties: table,
                                        }))));
                                    }
                            }
                        if self.the_v2_1_mode_is_carried() {
                            return Some(Ok(Value::Unset));
                        }
                        Some(Err(self.no_property(target, &name, line)))
                    }
                }
            }
            _ => None,
        }
    }

    /// The name of the type of a value, the way v2 writes it.
    ///
    /// An object is named after its class, and the other values after their
    /// kind: "Integer", "String", "Object".
    pub(crate) fn the_type_of(&self, value: &Value) -> String {
        // A class is a value of its own kind, and v2 names it "Class".
        if self.class_name_of(value).is_some() {
            return "Class".to_string();
        }
        match self.class_of(value) {
            Some(name) => name,
            None => value.the_kind(),
        }
    }

    /// The class of a value, the way v2 names it.
    ///
    /// Every value carries the class of it, and the `__Class` of the
    /// value is the name of that class: "Integer", "Float", "String",
    /// "Array", "VarRef", the name of the class of the script, and
    /// "Class" for a class itself. The prototype of a class is of the
    /// class it is the prototype of.
    pub(super) fn the_class_of_the_value(&self, value: &Value) -> String {
        // Measured on the binary of v1.1.37.02: the `__Class`
        // of the v1 is a property of an object: a value that is not an
        // object has none, and the answer is the empty text. A class of the
        // script is named after itself.
        if !self.dialect.every_value_carries_its_class() {
            // Measured on the binary of v1.1.37.02: the object that the `O)`
            // mode of `RegExMatch` writes is a plain object whose `__Class`
            // is the empty text, while it still answers the methods of the
            // match (`Value`, `Pos`, `Len`, `Name`, `Count` and `Mark`).
            if let Value::Object(object) = value
                && object
                    .borrow()
                    .value_of(crate::classes::regexmatchinfo::THE_STATE_OF_THE_V1)
                    .is_some()
            {
                return String::new();
            }
            return self.class_of(value).unwrap_or_default();
        }
        // A class is a value of its own kind, and v2 names it "Class".
        if self.class_name_of(value).is_some() {
            return "Class".to_string();
        }
        if let Value::Object(object) = value {
            if object.borrow().class == "prototype" {
                let name = object
                    .borrow()
                    .value_of(CLASS_NAME)
                    .map(|value| value.to_text())
                    .unwrap_or_default();
                if let Some(def) = self.classes.get(&name.to_lowercase()) {
                    return def.name.clone();
                }
                return crate::classes::the_spelling_of(&name);
            }
            if let Some(Value::Object(base_obj)) = object.borrow().value_of(BASE)
                && base_obj.borrow().class == "prototype"
                && let Some(name) = base_obj
                    .borrow()
                    .value_of(CLASS_NAME)
                    .map(|value| value.to_text())
                && !name.is_empty()
            {
                if let Some(def) = self.classes.get(&name.to_lowercase()) {
                    return def.name.clone();
                }
                return crate::classes::the_spelling_of(&name);
            }
        }
        match value {
            Value::Int(_) => "Integer".to_string(),
            Value::Float(_) => "Float".to_string(),
            Value::Text(_) => "String".to_string(),
            Value::List(_) => "Array".to_string(),
            Value::Bytes(_) => "Buffer".to_string(),
            Value::MapData(_) => "Map".to_string(),
            Value::Reference(_) => "VarRef".to_string(),
            // The absent value is never named: the dialect refuses it before.
            Value::Unset | Value::Skipped => String::new(),
            Value::Object(_) => self.the_type_of(value),
        }
    }

    /// The refusal of a property that a value does not have.
    pub(crate) fn no_property(&self, target: &Value, name: &str, line: u32) -> RuntimeFailure {
        let kind = self.the_type_of(target);
        // A class that this runtime does not carry is not refused with the
        // words of the dialect: the name is there, and the tree does not
        // carry it. A class value is a class of the dialect, and the
        // refusal of a member that is not there keeps the words of the
        // dialect.
        if self.class_name_of(target).is_none()
            && !(kind.eq_ignore_ascii_case("inputhook")
                && matches!(target, Value::Object(object) if object.borrow().value_of("__ih_live").is_some()))
            && let Some(reason) = crate::classes::the_reason_of_a_class_that_is_not_carried(&kind) {
                return RuntimeFailure::Error(RuntimeError {
                    message: reason.to_string(),
                    line,
                });
            }
        RuntimeFailure::Error(RuntimeError {
            message: format!("This value of type \"{kind}\" has no property named {name:?}."),
            line,
        })
    }

    /// The message of the refusal of a property that a value does not have.
    ///
    /// Measured on the binary of v2.0.19: v2 reads the
    /// property "Ptr" of the value that it writes, and an object has none:
    /// 'This value of type "Map" has no property named "Ptr".'.
    pub(crate) fn the_message_of_no_property(
        &self,
        target: &Value,
        name: &str,
        line: u32,
    ) -> String {
        match self.no_property(target, name, line) {
            RuntimeFailure::Error(error) => error.message,
            RuntimeFailure::Detailed(error, _) => error.message,
            _ => format!(
                "This value of type \"{}\" has no property named {name:?}.",
                self.the_type_of(target)
            ),
        }
    }

    /// The descriptor of a property, out of the value that was given.
    ///
    /// v2 wants an object with one or more of the members `Value`, `Get`,
    /// `Set` and `Call`, and refuses anything else with "Parameter #2 of
    /// Object.Prototype.DefineProp is invalid.". A descriptor that carries
    /// a value and an accessor at the same time is refused as well.
    pub(crate) fn the_descriptor(
        &self,
        value: Option<&Value>,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the binary of v2.0.19: the value that
        // is not a descriptor goes in the `Extra` of the failure.
        let invalid = || {
            RuntimeFailure::Detailed(
                RuntimeError {
                    message: "Parameter #2 of Object.Prototype.DefineProp is invalid.".into(),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: value.map(|value| value.to_text()).unwrap_or_default(),
                },
            )
        };
        let Some(Value::Object(object)) = value else {
            return Err(invalid());
        };
        let table = object.borrow();
        let mut members: BTreeMap<String, Property> = BTreeMap::new();
        for key in ["value", "get", "set", "call", "type", "pack", "offset"] {
            if let Some(member) = table.properties.get(key) {
                members.insert(key.to_string(), member.clone());
            }
        }
        // A value and an accessor at the same time is not a descriptor. A
        // typed descriptor names a class and may name a pack and an offset,
        // and it does not name a value or an accessor (`Object::DefineProp`,
        // `source/script_object.cpp`).
        let is_typed = members.contains_key("type");
        let has_an_accessor = ["value", "get", "set", "call"]
            .iter()
            .any(|key| members.contains_key(*key));
        if members.is_empty()
            || (members.contains_key("value") && has_an_accessor && members.len() > 1)
            || (is_typed && has_an_accessor)
        {
            return Err(invalid());
        }
        if is_typed
            && let Some(pack) = members.get("pack").and_then(|member| member.value.to_number())
                && !matches!(pack as i64, 0 | 1 | 2 | 4 | 8) {
                    return Err(invalid());
                }
        Ok(Value::Object(SharedCell::new(Object {
            class: DESCRIPTOR.to_string(),
            properties: members,
        })))
    }

    /// Add a typed field to a struct class from a descriptor of `DefineProp`.
    ///
    /// The target is the prototype of the class, and a descriptor that names
    /// a `Type` makes a field of the struct: its pack caps the alignment of
    /// the field the way `#StructPack` caps the alignment of the class.
    pub(crate) fn define_a_typed_field(
        &mut self,
        target: &Value,
        name: &str,
        descriptor: &Value,
    ) -> bool {
        let Value::Object(prototype) = target else {
            return false;
        };
        if !prototype.borrow().class.eq_ignore_ascii_case("prototype") {
            return false;
        }
        let Some(class) = prototype
            .borrow()
            .value_of(CLASS_NAME)
            .map(|value| value.to_text().to_lowercase())
        else {
            return false;
        };
        let Value::Object(description) = descriptor else {
            return false;
        };
        let (type_name, pack) = {
            let borrowed = description.borrow();
            let Some(kind) = borrowed.value_of("type") else {
                return false;
            };
            let pack = borrowed
                .value_of("pack")
                .map(|value| value.to_number().unwrap_or(0.0) as u8)
                .unwrap_or(0);
            let resolved_type = if let Some(cls) = self.class_name_of(&kind) {
                cls
            } else if let Value::Object(arr_obj) = &kind {
                let arr_borrowed = arr_obj.borrow();
                if arr_borrowed.class == "structarray" {
                    let elem = arr_borrowed
                        .value_of("array class")
                        .map(|v| v.to_text())
                        .unwrap_or_default();
                    let count = arr_borrowed
                        .value_of("array count")
                        .map(|v| v.to_number().unwrap_or(0.0) as usize)
                        .unwrap_or(0);
                    format!("{elem}[{count}]")
                } else {
                    kind.to_text().to_string()
                }
            } else {
                kind.to_text().to_string()
            };
            (resolved_type, pack)
        };
        if let Some(definition) = self.classes.get_mut(&class)
            && definition.is_struct {
                definition.fields.push(crate::ast::FieldDef {
                    name: name.to_lowercase(),
                    type_name,
                    initializer: None,
                    line: 0,
                    union: 0,
                    pack,
                    count_var: None,
                    count_expr: None,
                    type_expr: None,
                });
                return true;
            }
        false
    }

    /// Whether a value is the descriptor of a property.
    pub(crate) fn is_a_descriptor(&self, value: &Value) -> bool {
        let Value::Object(object) = value else {
            return false;
        };
        object.borrow().class == DESCRIPTOR
    }

    /// The members of a descriptor, when the value is one.
    pub(crate) fn the_members_of_a_descriptor(
        &self,
        value: &Value,
    ) -> Option<BTreeMap<String, Property>> {
        if !self.is_a_descriptor(value) {
            return None;
        }
        let Value::Object(object) = value else {
            return None;
        };
        Some(object.borrow().properties.clone())
    }

    /// Build a callable `Func` wrapper for an `AccessBody` (`Get` or `Set`)
    /// returned inside `GetOwnPropDesc`.
    pub(super) fn accessor_descriptor_func(
        &mut self,
        access: &AccessDef,
        body: &AccessBody,
        is_setter: bool,
    ) -> Value {
        let mut params = Vec::with_capacity(1 + usize::from(is_setter) + access.parameters.len());
        params.push(Parameter {
            name: "this".to_string(),
            default: None,
            variadic: false,
            by_ref: false,
            optional: false,
        });
        if is_setter {
            params.push(Parameter {
                name: "value".to_string(),
                default: None,
                variadic: false,
                by_ref: false,
                optional: false,
            });
        }
        params.extend(access.parameters.iter().cloned());
        let function = Function::new(
            Text::new(),
            params,
            body.body.clone(),
            body.declarations.clone(),
            Vec::new(),
            None,
            Vec::new(),
            false,
        );
        let name = self.make_a_closure(function.clone());
        closure_value(&name, &function, false)
    }

    /// Build a `{Get, Set}` property table from an `AccessDef`.
    pub(super) fn accessor_descriptor_table(&mut self, access: &AccessDef) -> BTreeMap<String, Property> {
        let mut table = BTreeMap::new();
        if let Some(getter) = &access.getter {
            let g = self.accessor_descriptor_func(access, getter, false);
            put(&mut table, "get", g);
        }
        if let Some(setter) = &access.setter {
            let s = self.accessor_descriptor_func(access, setter, true);
            put(&mut table, "set", s);
        }
        table
    }

    /// Resolve an own property descriptor for class values (static methods/accessors,
    /// `Prototype`, `__Init`, nested classes) and prototypes (methods/accessors).
    pub(super) fn the_class_or_proto_own_prop_desc(
        &mut self,
        target: &Value,
        name: &str,
        key: &str,
        line: u32,
    ) -> Option<BTreeMap<String, Property>> {
        if let Some(class) = self.class_name_of(target) {
            let mut access_info = None;
            let mut has_static_method = false;
            if let Some(def) = self.classes.get(&class) {
                has_static_method = def.static_methods.contains_key(key);
                if let Some(access) = def.accessors.get(key)
                    && access.is_static
                {
                    access_info = Some(access.clone());
                }
            }
            if let Some(access) = access_info {
                return Some(self.accessor_descriptor_table(&access));
            }
            if has_static_method
                || self
                    .the_own_properties_of_a_class_value(target)
                    .iter()
                    .any(|own| own.eq_ignore_ascii_case(key))
            {
                let mut table = BTreeMap::new();
                let value = self.the_value_of_an_own_property_of_a_class_value(target, key, line);
                if key == "prototype" || self.the_class_that_a_class_holds(target, name).is_some() {
                    put(&mut table, "value", value);
                } else {
                    put(&mut table, "call", value);
                }
                return Some(table);
            }
        }
        if let Some(class) = self.the_class_of_the_prototype(target) {
            let mut access_info = None;
            let mut has_method = false;
            if let Some(def) = self.classes.get(&class) {
                has_method = def.methods.contains_key(key);
                if let Some(access) = def.accessors.get(key)
                    && !access.is_static
                {
                    access_info = Some(access.clone());
                }
            }
            if let Some(access) = access_info {
                return Some(self.accessor_descriptor_table(&access));
            }
            if has_method
                || self
                    .the_own_properties_of_a_prototype(target)
                    .iter()
                    .any(|own| own.eq_ignore_ascii_case(key))
            {
                let mut table = BTreeMap::new();
                let value = self.the_value_of_an_own_property_of_a_prototype(target, key);
                if self.is_a_function(&value) {
                    put(&mut table, "call", value);
                } else {
                    put(&mut table, "value", value);
                }
                return Some(table);
            }
        }
        None
    }

    /// The value of a property that is a descriptor.
    ///
    /// v2 asks the getter of the descriptor for the value, and the value of
    /// the descriptor is the value of the property when there is no getter.
    /// A descriptor with no getter and no value is not a property that can
    /// be read: v2 says that the property is not there.
    pub(crate) fn the_value_of_the_descriptor(
        &mut self,
        value: &Value,
        target: &Value,
        written: &str,
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        if !self.is_a_descriptor(value) {
            return Ok(None);
        }
        let Value::Object(object) = value else {
            return Ok(None);
        };
        let getter = object.borrow().value_of("get");
        let held = object.borrow().value_of("value");
        let call = object.borrow().value_of("call");
        if let Some(getter) = getter {
            // The getter is asked with the object as its first parameter.
            return Ok(Some(self.call_the_function(&getter, target, &[], line)?));
        }
        if let Some(held) = held {
            return Ok(Some(held));
        }
        if let Some(call) = call {
            return Ok(Some(call));
        }
        Err(self.no_property(target, written, line))
    }

    /// The call of a property that is a descriptor.
    pub(super) fn the_call_of_the_descriptor(&self, target: &Value, name: &str) -> Option<Value> {
        let key = name.to_lowercase();
        if let Value::Object(object) = target
            && let Some(current) = object.borrow().value_of(&key)
            && self.is_a_descriptor(&current)
            && let Value::Object(descriptor) = &current
            && let Some(call) = descriptor.borrow().value_of("call")
        {
            return Some(call);
        }
        for base in self.the_chain_of_the_bases(target) {
            if let Some(current) = base.borrow().value_of(&key)
                && self.is_a_descriptor(&current)
                && let Value::Object(descriptor) = &current
                && let Some(call) = descriptor.borrow().value_of("call")
            {
                return Some(call);
            }
        }
        None
    }

    /// The value of a property that is called.
    ///
    /// v2 asks the getter of the descriptor for the value of the property,
    /// and calls it when it is a function. A property that is not a
    /// descriptor is not here: the class of the object answers for it.
    pub(super) fn the_value_of_the_descriptor_for_a_call(
        &mut self,
        target: &Value,
        name: &str,
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        let Value::Object(object) = target else {
            return Ok(None);
        };
        let Some(current) = object.borrow().value_of(&name.to_lowercase()) else {
            return Ok(None);
        };
        if !self.is_a_descriptor(&current) {
            return Ok(None);
        }
        let Value::Object(descriptor) = &current else {
            return Ok(None);
        };
        let getter = descriptor.borrow().value_of("get");
        let Some(getter) = getter else {
            return Ok(None);
        };
        Ok(Some(self.call_the_function(&getter, target, &[], line)?))
    }

    /// Whether a value is a function of the script.
    pub(crate) fn is_a_function(&self, value: &Value) -> bool {
        let Value::Object(object) = value else {
            return false;
        };
        matches!(
            object.borrow().class.as_str(),
            "func" | "boundfunc" | "closure"
        )
    }

    /// The write of a property that is a descriptor.
    ///
    /// v2 asks the setter of the descriptor for the write, and a
    /// descriptor that carries a value is written straight away. A
    /// descriptor with neither of them is read-only.
    pub(super) fn the_write_of_the_descriptor(
        &mut self,
        descriptor: &Value,
        target: &Value,
        value: Value,
        written: &str,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let Value::Object(object) = descriptor else {
            return Ok(());
        };
        let setter = object.borrow().value_of("set");
        if let Some(setter) = setter {
            // The setter is asked with the object and the value that is
            // written as its two first parameters.
            self.call_the_function(&setter, target, &[value], line)?;
            return Ok(());
        }
        let holds = object.borrow().properties.contains_key("value");
        if holds {
            object.borrow_mut().put("value", value);
            return Ok(());
        }
        Err(RuntimeFailure::Detailed(
            RuntimeError {
                message: "Property is read-only.".to_string(),
                line,
            },
            Detail {
                what: String::new(),
                extra: written.to_string(),
            },
        ))
    }

    /// The call of a function of the script, with the values of its
    /// arguments.
    ///
    /// The first argument of the call is the object the function belongs
    /// to: v2 asks the getter and the setter of a descriptor with it.
    pub(crate) fn call_the_function(
        &mut self,
        function: &Value,
        target: &Value,
        arguments: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let mut values = Vec::with_capacity(arguments.len() + 1);
        values.push(target.clone());
        values.extend_from_slice(arguments);
        match crate::classes::func::call_the_value(function, &values, self, line) {
            Some(result) => result,
            None => Err(self.no_method(target, "Call", line)),
        }
    }

    /// A function value whose `Call` was rewritten is called by the
    /// rewrite: `f(...)` is `f.Call(...)` in v2, and a `DefineProp("Call",
    /// {Call: ...})` over a built-in shadows the call of the machine. The
    /// function object goes in as the first argument, the `this` of the
    /// rewrite. `None` when the value carries no rewrite of its call.
    pub(crate) fn the_rewritten_call_of(
        &mut self,
        target: &Value,
        arguments: &[Value],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        let call = self.the_call_of_the_descriptor(target, "Call")?;
        Some(self.call_the_function(&call, target, arguments, line))
    }

    /// Run a function the machine called back (`CallbackCreate`): the
    /// native callback dispatcher re-enters the runtime here with the
    /// function and the parameters the caller passed.
    ///
    /// The callback of the machine runs the runtime again, and the run of
    /// the callback does not pump the messages of the machine: the pump
    /// of the outer run is the pump of the callback.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `RegisterCallback` of the v1 makes a native callback, and the
    /// callback of the script runs in the thread of the script; the
    /// number that the function answers is the answer that the caller of
    /// the address gets. The probe is the one of the hook.
    pub fn the_callback_runs(
        &mut self,
        function: &Value,
        arguments: &[Value],
    ) -> Result<Value, RuntimeError> {
        self.callbacks_running += 1;
        let answer = crate::classes::func::call_the_value(function, arguments, self, 0);
        self.callbacks_running -= 1;
        match answer {
            Some(result) => result.map_err(|failure| as_error(failure, 0)),
            None => Err(RuntimeError {
                message: "the callback is not a function.".to_string(),
                line: 0,
            }),
        }
    }

    /// Run a function the machine called back **by its name**
    /// (`RegisterCallback`): the native callback dispatcher re-enters the
    /// runtime here with the name of the function and the parameters the
    /// caller passed.
    ///
    /// The counter of the callbacks that run grows here, the way it grows
    /// for the callback of a value: the pump of the events of the machine
    /// looks at it, and the run of the callback must not pump the messages
    /// of the machine again.
    ///
    /// The counter did not grow here before, and the hook of the messages
    /// of a script of the v1 is a `RegisterCallback`: the pump of the
    /// tree did not see the callback of the hook, and the callback of the
    /// machine could re-enter the runtime that was running it.
    pub fn the_callback_of_a_name_runs(
        &mut self,
        name: &str,
        arguments: &[Value],
    ) -> Result<Value, RuntimeError> {
        self.callbacks_running += 1;
        let answer = self.call_named(name, arguments, 0, crate::runtime::Route::Written);
        self.callbacks_running -= 1;
        answer.map_err(|failure| as_error(failure, 0))
    }

    /// The refusal of a method that a value does not have.
    pub(crate) fn no_method(&self, target: &Value, name: &str, line: u32) -> RuntimeFailure {
        let kind = self.the_type_of(target);
        if self.class_name_of(target).is_none()
            && !(kind.eq_ignore_ascii_case("inputhook")
                && matches!(target, Value::Object(object) if object.borrow().value_of("__ih_live").is_some()))
            && let Some(reason) = crate::classes::the_reason_of_a_class_that_is_not_carried(&kind) {
                return RuntimeFailure::Error(RuntimeError {
                    message: reason.to_string(),
                    line,
                });
            }
        RuntimeFailure::Error(RuntimeError {
            message: format!("This value of type \"{kind}\" has no method named {name:?}."),
            line,
        })
    }

    /// The refusal of an item that a value does not have.
    ///
    /// The item of a value is the `__Item` of it, and that is the name the
    /// refusal carries.
    pub(super) fn no_item(&self, target: &Value, line: u32) -> RuntimeFailure {
        RuntimeFailure::Error(RuntimeError {
            message: format!(
                "This value of type \"{}\" has no property named \"__Item\".",
                self.the_type_of(target)
            ),
            line,
        })
    }

    /// The name of a method, the way v2 names it.
    ///
    /// The name of the class, the name of the prototype, and the name of
    /// the method.
    pub(super) fn the_name_of_the_method(&self, class: &str, method: &MethodDef) -> String {
        let owner = self
            .classes
            .get(class)
            .map(|definition| definition.name.clone())
            .unwrap_or_else(|| class.to_string());
        format!("{owner}.Prototype.{}", method.name)
    }

    /// The name of a method of a class, with the class in front of it.
    ///
    /// The name is built when the method is called the first time, and it is
    /// kept: the frame of the call carries it, and the frame is made in
    /// every call.
    ///
    /// Measured: the name was built in every call, and the building of it
    /// (the lookup of the class, the copy of its name and the text of it) was
    /// a sixth of the call.
    pub(super) fn the_name_of_a_compiled_method(&self, class: &str, method: &CompiledMethod) -> Text {
        if let Some(name) = method.the_name.borrow().as_ref() {
            return name.clone();
        }
        let name = Text::from_str_slice(&self.the_name_of_the_method(class, &method.def));
        *method.the_name.borrow_mut() = Some(name.clone());
        name
    }

    /// The value of a method of a class of the script.
    ///
    /// v2 hands a method over as a function whose first parameter is
    /// `this`: the reference is the method itself, and the object is one
    /// of the arguments of the call.
    pub(super) fn method_reference(&self, class: &str, method: &MethodDef) -> Value {
        let mut properties: BTreeMap<String, Property> = BTreeMap::new();
        put(
            &mut properties,
            "name",
            Value::Text(self.the_name_of_the_method(class, method).into()),
        );
        let required = method
            .parameters
            .iter()
            .filter(|parameter| parameter.is_required())
            .count();
        put(
            &mut properties,
            "minparams",
            Value::Int(required as i64 + 1),
        );
        let is_variadic = method.parameters.iter().any(|parameter| parameter.variadic);
        let non_variadic = method
            .parameters
            .iter()
            .filter(|parameter| !parameter.variadic)
            .count();
        put(
            &mut properties,
            "maxparams",
            Value::Int(non_variadic as i64 + 1),
        );
        put(&mut properties, "isbuiltin", Value::Int(0));
        put(&mut properties, "isvariadic", Value::Int(is_variadic as i64));
        put(
            &mut properties,
            PARAMETERS,
            the_flags_of_the_parameters(&method.parameters, true),
        );
        put(
            &mut properties,
            METHOD_CLASS,
            Value::Text(class.to_string().into()),
        );
        put(
            &mut properties,
            METHOD_NAME,
            Value::Text(method.name.clone().into()),
        );
        Value::Object(SharedCell::new(Object {
            class: "func".to_string(),
            properties,
        }))
    }

    /// The value of a function that is bound to an object.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the
    /// `ObjBindMethod` hands over a value of the class `BoundFunc`, and the
    /// name of it is empty. The target is what the call of the value calls:
    /// the name of a method of the object, or the function that is bound.
    ///
    /// The v1 makes the binding too, and it does not check the name of the
    /// method: the `ObjBindMethod(t, "Nope")` is made, and the call of it
    /// fails.
    pub(crate) fn bound_function(&self, object: Value, target: Value) -> Value {
        let mut properties: BTreeMap<String, Property> = BTreeMap::new();
        put(&mut properties, "name", Value::Text("".into()));
        put(&mut properties, "minparams", Value::Int(0));
        put(&mut properties, "maxparams", Value::Int(0));
        put(&mut properties, "isbuiltin", Value::Int(0));
        put(
            &mut properties,
            "isvariadic",
            Value::Int(self.dialect.the_object_has_the_methods_of_the_base_object() as i64),
        );
        // The object and the target: the call of the value calls them.
        put(&mut properties, BOUND, object);
        put(&mut properties, BOUND_TARGET, target);
        Value::Object(SharedCell::new(Object {
            class: "boundfunc".to_string(),
            properties,
        }))
    }

    /// A function bound with more than one argument: the places of the
    /// arguments are kept, and the call of the value fills the ones that
    /// were left out with the arguments it is given.
    pub(crate) fn bound_function_with_args(&self, args: Vec<Value>, target: Value) -> Value {
        let first = args.first().cloned().unwrap_or(Value::Text("".into()));
        let value = self.bound_function(first, target);
        if let Value::Object(object) = &value {
            put(
                &mut object.borrow_mut().properties,
                BOUND_ARGS,
                Value::List(args),
            );
        }
        value
    }

    /// The object that `MCodeH` made for a code, when it made one.
    pub(crate) fn the_object_of_the_mcode(&self, code: &str) -> Option<Value> {
        self.the_objects_of_the_mcode.get(code).cloned()
    }

    /// Keep the object that `MCodeH` made for a code.
    pub(crate) fn keep_the_object_of_the_mcode(&mut self, code: &str, object: Value) {
        self.the_objects_of_the_mcode.insert(code.to_string(), object);
    }

    /// The method of an object that `ObjBindMethod` binds, with the
    /// arguments that come after the name.
    ///
    /// Measured on the binaries of the releases: the fork puts the arguments
    /// that were bound before the ones of the call
    /// (`source/script_object.cpp:2014-2024`), so
    /// `ObjBindMethod(f, "Int", 6, 7)` followed by `b.Call(2)` is
    /// `MulDiv(6, 7, 2)` under the v1-H.
    pub(crate) fn bound_method_with_args(
        &self,
        object: Value,
        method: String,
        args: Vec<Value>,
    ) -> Value {
        let value = self.bound_function(object, Value::Text(method.into()));
        if !args.is_empty()
            && let Value::Object(object) = &value
        {
            put(
                &mut object.borrow_mut().properties,
                BOUND_ARGS,
                Value::List(args),
            );
        }
        value
    }

    /// The call of a function bound with several arguments: the places
    /// that were left out (the empty text a hole evaluates to) take the
    /// arguments of the call in order, and the rest stay as they were
    /// bound. The target is called with the arguments made whole.
    pub(crate) fn call_the_bound_args(
        &mut self,
        bound: &[Value],
        target: &Value,
        arguments: &[Value],
        missing: &[bool],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let mut merged: Vec<Value> = Vec::with_capacity(bound.len() + arguments.len());
        let mut merged_missing: Vec<bool> = Vec::with_capacity(bound.len() + arguments.len());
        let mut idx = 0usize;
        let is_v1 = self.dialect.is_the_v1();
        for slot in bound {
            if matches!(slot, Value::Unset) {
                if !is_v1 && let Some(val) = arguments.get(idx) {
                    let is_miss = missing.get(idx).copied().unwrap_or(false);
                    merged.push(val.clone());
                    merged_missing.push(is_miss);
                    idx += 1;
                } else {
                    merged.push(if is_v1 {
                        Value::Text("".into())
                    } else {
                        Value::Unset
                    });
                    merged_missing.push(true);
                }
            } else {
                merged.push(slot.clone());
                merged_missing.push(false);
            }
        }
        while idx < arguments.len() {
            merged.push(arguments[idx].clone());
            merged_missing.push(missing.get(idx).copied().unwrap_or(false));
            idx += 1;
        }
        self.set_the_holes_of_the_arguments(merged_missing);
        let class = match target {
            Value::Object(object) => object.borrow().class.clone(),
            _ => String::new(),
        };
        match crate::classes::call_the_value(&class, target, &merged, self, line) {
            Some(result) => result,
            None => Err(self.no_method(target, &target.to_text(), line)),
        }
    }

    /// Callable descriptor (`{call: ...}`) or callable own value property on
    /// `target` or its base chain (for `GetMethod`).
    pub(super) fn callable_descriptor_or_prop_on(&self, target: &Value, name: &str) -> Option<Value> {
        let lower = name.to_lowercase();
        if lower == CLASS_NAME || lower == BASE {
            return None;
        }
        let extract = |object: &SharedCell<Object>| -> Option<Value> {
            let borrowed = object.borrow();
            let prop = borrowed.properties.get(&lower)?;
            let Value::Object(desc) = &prop.value else {
                return None;
            };
            let desc_borrowed = desc.borrow();
            if desc_borrowed.class == DESCRIPTOR {
                return desc_borrowed.value_of("call");
            }
            drop(desc_borrowed);
            if self.is_a_function(&prop.value) {
                Some(prop.value.clone())
            } else {
                None
            }
        };
        if let Value::Object(object) = target {
            if let Some(callable) = extract(object) {
                return Some(callable);
            }
            let mut visited: Vec<SharedCell<Object>> = Vec::new();
            let mut cur_base = self.the_base_of_the_value(target);
            while let Some(cur_val) = cur_base {
                let Value::Object(base_obj) = &cur_val else {
                    break;
                };
                if visited.len() >= 64
                    || visited.iter().any(|seen| SharedCell::ptr_eq(seen, base_obj))
                {
                    break;
                }
                visited.push(base_obj.clone());
                if let Some(callable) = extract(base_obj) {
                    return Some(callable);
                }
                cur_base = self.the_base_of_the_value(&cur_val);
            }
            return None;
        }
        for base_obj in self.the_chain_of_the_bases(target) {
            if let Some(callable) = extract(&base_obj) {
                return Some(callable);
            }
        }
        None
    }

    /// Whether `target` (or its base chain) holds a `DefineProp(..., {call: ...})` descriptor
    /// or a callable own value property (function/closure/boundfunc/callable object) for `name`.
    pub(super) fn has_callable_descriptor_on(&self, target: &Value, name: &str) -> bool {
        self.callable_descriptor_or_prop_on(target, name).is_some()
    }

    /// The reference to a method of a class type of the runtime.
    ///
    /// v2 hands a method over as a function whose first parameter is
    /// `this`: the reference is the method itself, and the object is one
    /// of the arguments of the call.
    /// The member of the extension dialect that a class answers, if it does.
    ///
    /// The `ks` dialect adds the members of KeySharp beside the classes of
    /// the runtime, and the lookup of a member asks here when the table of
    /// the class does not have the name.
    pub(super) fn the_extension_method(&self, class: &str, member: &str) -> Option<(&'static str, i64, i64)> {
        if !self
            .dialect
            .carries_the_member_of_the_extension(class, member)
        {
            return None;
        }
        crate::extensions::the_method_of(class, member)
    }

    pub(crate) fn method_reference_of_a_class_type_with(
        &self,
        class: &str,
        spelled: &str,
        min: i64,
        max: i64,
        is_variadic: bool,
    ) -> Value {
        let mut properties = BTreeMap::new();
        let owner = crate::classes::the_spelling_of(class);
        put(
            &mut properties,
            "name",
            Value::Text((format!("{owner}.Prototype.{spelled}")).into()),
        );
        put(&mut properties, "minparams", Value::Int(min));
        put(&mut properties, "maxparams", Value::Int(max));
        put(&mut properties, "isbuiltin", Value::Int(1));
        put(
            &mut properties,
            "isvariadic",
            Value::Int(is_variadic as i64),
        );
        put(
            &mut properties,
            METHOD_CLASS,
            Value::Text(class.to_string().into()),
        );
        put(
            &mut properties,
            METHOD_NAME,
            Value::Text(spelled.to_string().into()),
        );
        Value::Object(SharedCell::new(Object {
            class: "func".to_string(),
            properties,
        }))
    }

    /// A method of a class of the script, called through the reference to it.
    ///
    /// The reference is the method itself: the first argument of the
    /// call is `this`, and the rest are the arguments of the method.
    pub(crate) fn call_a_method_reference(
        &mut self,
        class: &str,
        method: &str,
        is_static: bool,
        through_call: bool,
        arguments: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && class.eq_ignore_ascii_case("struct")
            && method.eq_ignore_ascii_case("at")
        {
            if arguments.len() != 2 {
                let message = if arguments.len() < 2 {
                    "Too few parameters passed to function."
                } else {
                    "Too many parameters passed to function."
                };
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: message.to_string(),
                        line,
                    },
                    Detail {
                        what: "Struct.At".to_string(),
                        extra: String::new(),
                    },
                ));
            }
            let target_cls = self
                .class_name_of(&arguments[0])
                .unwrap_or_else(|| "struct".to_string());
            let address = arguments[1].to_number().unwrap_or(0.0) as i64;
            return self.the_struct_at(&target_cls, address, line);
        }
        // A method of a class type of the runtime is answered by the
        // class that owns it, and not by the runtime.
        if crate::classes::is_type(class) {
            let arity_fail = |message: &str| {
                if through_call {
                    crate::classes::the_arity_failure_of_a_method(class, method, message, line)
                } else {
                    crate::classes::the_arity_failure(class, method, message, line)
                }
            };
            // The number of the arguments is checked here: the call goes
            // through a value, and the object is one of the arguments of
            // it.
            if let Some((min, max)) = crate::classes::the_arity_of(class, method) {
                let count = arguments.len() as i64;
                if count < min + 1 || (max >= 0 && count > max + 1) {
                    let message = if count < min + 1 {
                        "Too few parameters passed to function."
                    } else {
                        "Too many parameters passed to function."
                    };
                    return Err(arity_fail(message));
                }
            }
            let Some((this, rest)) = arguments.split_first() else {
                return Err(arity_fail("Too few parameters passed to function."));
            };
            let class_lower = class.to_lowercase();
            let target_matches = class_lower == "object"
                || class_lower == "any"
                || match this {
                    Value::Object(obj) => {
                        let actual = obj.borrow().class.to_lowercase();
                        actual == class_lower
                            || (class_lower == "array" && actual == "uarray")
                            || (class_lower == "map" && actual == "umap")
                            || (class_lower == "gui.control" && actual.starts_with("gui."))
                            || (class_lower == "gui.list"
                                && matches!(
                                    actual.as_str(),
                                    "gui.listbox" | "gui.combobox" | "gui.ddl" | "gui.tab"
                                ))
                            || (class_lower == "error"
                                && (crate::classes::error::the_spelling_of(&actual).is_some()
                                    || crate::classes::error::the_message_of_the_extension(&actual)
                                        .is_some()))
                            || self
                                .class_chain(&actual)
                                .iter()
                                .any(|c| c.eq_ignore_ascii_case(&class_lower))
                            || self
                                .the_builtin_base_of(&actual)
                                .is_some_and(|b| b.eq_ignore_ascii_case(&class_lower))
                    }
                    _ => false,
                };
            if !target_matches {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: expected_the_class(
                        &crate::classes::the_spelling_of(class),
                        &self.the_type_of(this),
                    ),
                    line,
                }));
            }
            return match crate::classes::call(class, method, this, rest, self, line) {
                Some(result) => result,
                None => Err(self.no_method(this, method, line)),
            };
        }
        let found = if is_static {
            self.find_the_static_method_in(class, method)
        } else {
            self.find_the_instance_method_in(class, method)
                .or_else(|| self.find_the_static_method_in(class, method))
        };
        let Some((defining, definition)) = found else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!("There is no method named {method:?} in this class."),
                line,
            }));
        };
        // The object is the first argument: the reference is the method,
        // and the method takes the object as `this`.
        let Some((this, rest)) = arguments.split_first() else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Missing a required parameter.".into(),
                line,
            }));
        };
        self.call_method_with(&defining, &definition, this, rest, line)
    }

    /// The call of a function that is bound to an object.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the
    /// object is the first argument of the call of the function that is
    /// bound, and the arguments of the call are the rest.
    pub(crate) fn call_a_bound_function(
        &mut self,
        bound: &Value,
        target: &Value,
        arguments: &[Value],
        missing: &[bool],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        match target {
            // The name of a method of the object: the method is looked for
            // when the call runs, and the object is its `this`.
            Value::Text(method) => {
                if !missing.is_empty() {
                    self.set_the_holes_of_the_arguments(missing.to_vec());
                }
                self.call_a_method_of_an_object(bound, method, arguments, line)
            }
            // The function that is bound: the object is its first argument.
            _ => {
                let mut all = Vec::with_capacity(arguments.len() + 1);
                all.push(bound.clone());
                all.extend_from_slice(arguments);
                if !missing.is_empty() {
                    let mut all_missing = Vec::with_capacity(arguments.len() + 1);
                    all_missing.push(false);
                    for i in 0..arguments.len() {
                        all_missing.push(missing.get(i).copied().unwrap_or(false));
                    }
                    self.set_the_holes_of_the_arguments(all_missing);
                }
                let class = match target {
                    Value::Object(object) => object.borrow().class.clone(),
                    _ => String::new(),
                };
                match crate::classes::call_the_value(&class, target, &all, self, line) {
                    Some(result) => result,
                    None => Err(self.no_method(bound, &target.to_text(), line)),
                }
            }
        }
    }

    /// The call of a method of an object.
    ///
    /// The method is looked for when the call runs: the `ObjBindMethod` does
    /// not check the name of it when it makes the value.
    /// Walks an object and its `base` chain for a stored non-descriptor property value.
    pub(super) fn own_or_base_property_value(&self, target: &Value, name: &str) -> Option<Value> {
        let key = name.to_lowercase();
        let mut current = target.clone();
        for _ in 0..32 {
            let Value::Object(object) = current else {
                return None;
            };
            let borrowed = object.borrow();
            if let Some(value) = borrowed.value_of(&key) {
                return Some(value);
            }
            let next = borrowed.value_of("base")?;
            current = next;
        }
        None
    }

    /// Calls `method` on `target`, keeping `target` as implicit `this` for script/bound functions.
    pub(crate) fn call_a_method_of_an_object(
        &mut self,
        target: &Value,
        method: &str,
        arguments: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        match self.call_a_method_of_an_object_strict(target, method, arguments, line) {
            Ok(val) => Ok(val),
            // Measured on v1.1.37.02 and h-v1 1.1.37.02-H: calling a bound
            // missing method (e.g. `ObjBindMethod(o, "", 7).Call()`) answers `""`.
            Err(_) if self.dialect.a_member_that_is_not_there_is_answered() => {
                Ok(Value::Text("".into()))
            }
            Err(failure) => Err(failure),
        }
    }

    /// Same as `call_a_method_of_an_object` without the v1 missing-method `""`
    /// fallback, so `v1::controls::v1_obj_method` can fall through to `base_method`.
    pub(crate) fn call_a_method_of_an_object_strict(
        &mut self,
        target: &Value,
        method: &str,
        arguments: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        #[cfg(feature = "std")]
        if let Some(result) = crate::h::proxy::call(method, target, arguments, self, line) {
            return result;
        }
        // A method of a class of the script.
        if let Some((defining, definition)) = self.find_method_on(target, method) {
            return self.call_method_with(&defining, &definition, target, arguments, line);
        }
        // A property descriptor with a `call` callable or getter returning a function (`DefineProp`).
        if let Some(call) = self.the_call_of_the_descriptor(target, method) {
            return self.call_the_function(&call, target, arguments, line);
        }
        if let Some(value) = self.the_value_of_the_descriptor_for_a_call(target, method, line)?
            && self.is_a_function(&value)
        {
            return self.call_the_function(&value, target, arguments, line);
        }
        // Own or base-inherited regular property storing a callable Func/BoundFunc
        // object (e.g., `o := {v: 10, m: Func("fn")}; ObjBindMethod(o, "m", 5)`).
        if let Some(prop_val) = self.own_or_base_property_value(target, method)
            && self.is_a_function(&prop_val)
        {
            return self.call_the_function(&prop_val, target, arguments, line);
        }
        // The DynaCall of the AHK_H: the name of the method is the type of
        // the answer of the call under the h1, and the first argument of
        // the call under the h2. The fork binds a method with
        // `ObjBindMethod` and calls the bound value through the same
        // `Invoke` (`source/script_object_bif.cpp:1816-1832` and
        // `source/script_object.cpp:2003-2033`).
        if self.dialect.policy().runtime.carries_the_native_calls
            && let Value::Object(object) = target
            && object.borrow().class == crate::h::dynacall::THE_CLASS
            && let Some(result) =
                crate::h::dynacall::the_call_of_a_method(method, target, arguments, self, line)
        {
            return result.map_err(|failure| self.the_refusal_of_a_name_that_is_no_type(failure));
        }
        // The control object of the AHK_H (the phase H5): a member of it that
        // `ObjBindMethod` bound is the member of the object, the way the
        // library of the fork binds the exports.
        if let Some(result) = crate::h::control::call(method, target, arguments, self, line) {
            return result;
        }
        // A method of a class type of the runtime.
        let class = match target {
            Value::Object(object) => object.borrow().class.clone(),
            _ => String::new(),
        };
        if crate::classes::is_type(&class) {
            if let Some((min, max)) = crate::classes::the_arity_of(&class, method) {
                let count = arguments.len() as i64;
                if count < min || (max >= 0 && count > max) {
                    let message = if count < min {
                        "Too few parameters passed to function."
                    } else {
                        "Too many parameters passed to function."
                    };
                    return Err(crate::classes::the_arity_failure(
                        &class, method, message, line,
                    ));
                }
            }
            return match crate::classes::call(&class, method, target, arguments, self, line) {
                Some(result) => result,
                None => Err(self.no_method(target, method, line)),
            };
        }
        if crate::classes::the_base_object_has_the_method(&method.to_lowercase()) {
            return match self.base_method(target, &method.to_lowercase(), arguments, line) {
                Some(result) => result,
                None => Err(self.no_method(target, method, line)),
            };
        }
        Err(self.no_method(target, method, line))
    }

}

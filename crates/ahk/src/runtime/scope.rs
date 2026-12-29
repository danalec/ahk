use super::*;

impl<'a> Runtime<'a> {
    // -- scopes ---------------------------------------------------------------------

    /// The value of a variable, from the innermost scope outwards.
    ///
    /// A function and a class are values too: a script can hold one and
    /// hand it on, and `Func` is the class of a function.
    ///
    /// Measured on the binary of v1.1.37.02: the name of a
    /// function of the v1 is not a value, and the name of a command of the
    /// v1 is not a value either -- `x := StrLen` is a blank text -- and the
    /// dialect says so.
    pub(crate) fn lookup(&self, name: &str) -> Option<Value> {
        // Measured on the binary of v2.0.19: a `static z` that
        // has no value shadows a name of the script that has the same name --
        // the `z` of the function is a local variable with no value, and it is
        // not the global `z := 3` -- and the read of it fails the way a local
        // variable that has not been assigned a value fails.
        let key = the_borrowed_key(name);
        // The parameters of a macro of the AHK_H come before everything
        // else: a parameter of the macro shadows a static of the frame of
        // the caller and a name of the scope of the caller.
        if let Some(value) = self.the_value_of_the_overlay_of_a_macro(&key) {
            return Some(value);
        }
        if !self.the_frame_takes_the_name(&key)
            && self
                .declarations
                .last()
                .is_some_and(|frame| !frame.statics.is_empty() && frame.statics.contains(&*key))
            && self.the_static_of_the_frame(&key).is_none()
        {
            return None;
        }
        if let Some(value) = self.lookup_variable_key(&key) {
            return Some(value);
        }
        // In v2, an unassigned local variable (explicit `local` or implicitly
        // local via assignment in an assume-local function) shadows global
        // functions, built-in functions, and classes.
        if self.is_local_binding(&key) {
            return None;
        }
        if let Some(module) = self.the_module_being_executed.as_deref()
            && !key.contains('.')
        {
            let qualified = format!("{module}.{}", &*key);
            if let Some(value) = self.module_variables.get(&qualified).cloned() {
                return Some(value);
            }
            if let Some(function) = self.functions.get(&qualified) {
                if !self.dialect.the_name_of_a_function_is_a_value() {
                    return Some(Value::Text("".into()));
                }
                return Some(self.func_value_of(&function.name, function));
            }
        }
        if let Some(function) = self.functions.get(&*key) {
            if !self.dialect.the_name_of_a_function_is_a_value() {
                return Some(Value::Text("".into()));
            }
            return Some(self.func_value_of(&function.name, function));
        }
        // A built-in is a function, and a function is a value. The name
        // of it comes before the class: the `Hotkey` is a function of the
        // dialect, and the class of a hotkey is the class of the object
        // that the function makes.
        if !(self.dialect.policy().runtime.is_the_h && !self.dialect.is_the_v1() && &*key == "sevenzip")
            && let Some(builtin) = self.builtin(&key)
        {
            if !self.dialect.the_name_of_a_function_is_a_value() {
                return Some(Value::Text("".into()));
            }
            return Some(self.the_builtin_value_kept(builtin.name, builtin.min, builtin.max as u32));
        }
        // The classes of the `ks` dialect are classes too, and the name of
        // one is the class itself. Built-in v2 classes (`Map`, `Buffer`,
        // `Error`, `File`, `String`, ...) do not exist as globals in v1/h1.
        if self.classes.contains_key(&*key)
            || (!self.dialect.is_the_v1() && crate::classes::is_type_of_the_key(&key))
            || self.dialect.carries_the_class_of_the_extension(&key)
            || (self.dialect.policy().parser.the_struct_keyword_is_known
                && crate::structs::is_a_struct_class_name(&key))
            // Measured on v2.1-alpha.40 and Keysharp.exe 0.0.0.19: `Module` is
            // a runtime class (`Type(Module) == "Class"`, `IsSet(Module) == 1`).
            || (self.dialect.carries_the_class_of_the_runtime(&key)
                && key.eq_ignore_ascii_case("module"))
        {
            return self.class_value_of(&key);
        }
        None
    }

    /// Whether a class is one the script wrote.
    ///
    /// The classes of the runtime are not in the table of the script: the
    /// dump of an object (`ObjDump`) carries the properties of an instance
    /// of a class of the script, and refuses the objects of the runtime.
    pub(crate) fn the_class_is_of_the_script(&self, name: &str) -> bool {
        self.classes.contains_key(&name.to_lowercase())
    }

    /// Persistent `Func` object for a user-defined function so custom properties
    /// (`trace.Enabled := false`) and `DefineProp("call", ...)` survive across
    /// reads of the function's name.
    pub(super) fn func_value_of(&self, name: &str, function: &Function) -> Value {
        let key = name.to_lowercase();
        if let Some(value) = self.func_values.borrow().get(&key) {
            return value.clone();
        }
        let value = func_value(name, function);
        self.func_values.borrow_mut().insert(key, value.clone());
        value
    }

    /// The value of a class: the class itself.
    ///
    /// The class is one object for the whole run, so that the `is`
    /// operator and the base of an object can tell a class from an
    /// instance of one.
    pub(crate) fn class_value_of(&self, name: &str) -> Option<Value> {
        let key = name.to_lowercase();
        if let Some(value) = self.class_values.borrow().get(&key) {
            return Some(value.clone());
        }
        let value = if let Some(class) = self.classes.get(&key) {
            class_value(&key, class)
        } else if (self.dialect.policy().parser.the_struct_keyword_is_known
            && crate::structs::is_a_struct_class_name(&key))
            || crate::classes::is_type(&key)
        {
            if self.dialect.policy().parser.the_struct_keyword_is_known && key.contains('.') {
                let spelled = self.the_canonical_class_name(&key);
                let mut properties: BTreeMap<String, Property> = BTreeMap::new();
                put(&mut properties, CLASS_NAME, Value::Text(spelled.clone().into()));
                put(&mut properties, "prototype", prototype_value(&spelled));
                Value::Object(SharedCell::new(Object {
                    class: "class".to_string(),
                    properties,
                }))
            } else {
                crate::classes::class_value(&key)
            }
        } else if self.dialect.carries_the_class_of_the_extension(&key) {
            // The classes of the `ks` dialect are classes too, and the value
            // of one is the class itself.
            crate::classes::class_value(&key)
        } else if self.dialect.carries_the_class_of_the_runtime(&key)
            && key.eq_ignore_ascii_case("module")
        {
            // Measured on v2.1-alpha.40 and Keysharp.exe 0.0.0.19: `Type(Module)`
            // answers `Class` and `Module.Prototype.__Class` answers `Module`.
            crate::classes::class_value(&key)
        } else if self.dialect.policy().parser.the_struct_keyword_is_known
            && key.eq_ignore_ascii_case("struct.ptr")
        {
            let mut properties: BTreeMap<String, Property> = BTreeMap::new();
            put(&mut properties, CLASS_NAME, Value::Text("Struct.Ptr".into()));
            put(&mut properties, "prototype", prototype_value("Struct.Ptr"));
            Value::Object(SharedCell::new(Object {
                class: "struct.ptr".to_string(),
                properties,
            }))
        } else if self.dialect.policy().parser.the_struct_keyword_is_known
            && key.eq_ignore_ascii_case("struct.array")
        {
            let mut properties: BTreeMap<String, Property> = BTreeMap::new();
            put(&mut properties, CLASS_NAME, Value::Text("Struct.Array".into()));
            put(&mut properties, "prototype", prototype_value("Struct.Array"));
            Value::Object(SharedCell::new(Object {
                class: "struct.array".to_string(),
                properties,
            }))
        } else {
            return None;
        };
        self.class_values.borrow_mut().insert(key, value.clone());
        Some(value)
    }

    /// The name of the class of an object, the way v2 names it.
    ///
    /// An object is named after the class it is an instance of, and a
    /// class is named after itself.
    pub(crate) fn class_of(&self, target: &Value) -> Option<String> {
        let Value::Object(object) = target else {
            return None;
        };
        let class = object.borrow().class.clone();
        if class == "structarray" {
            let borrowed = object.borrow();
            let elem = borrowed
                .value_of("array class")
                .map(|v| self.the_canonical_class_name(&v.to_text()))
                .unwrap_or_else(|| "Struct".to_string());
            let count = borrowed
                .value_of("array count")
                .and_then(|v| v.to_number())
                .unwrap_or(0.0) as i64;
            return Some(format!("{elem}[{count}]"));
        }
        // An unnamed dynamic class created by `Class(BaseClass)` has no name
        // of its own: measured on the binary of v2.1-alpha.39, the `Type` and
        // the `__Class` of its instance are the empty text, and not the name
        // of the nearest named base.
        if class.starts_with("__dyn_class_")
            && let Some(def) = self.classes.get(&class) {
                if !def.name.is_empty() && !def.name.starts_with("__dyn_class_") {
                    return Some(def.name.clone());
                }
                return Some(String::new());
            }
        if !self.dialect.is_the_v1() {
            // Measured on v2.0.33 and v2.1-alpha.40: any non-Class object that
            // owns a `__Class` property (data or dynamic) has `Type(obj) == "Prototype"`.
            if class != "prototype"
                && self.class_name_of(target).is_none()
                && object.borrow().properties.contains_key("__class")
            {
                return Some("Prototype".to_string());
            }
            if let Some(Value::Object(mut cur_base)) = object.borrow().value_of(BASE) {
                for _ in 0..16 {
                    let next_base = {
                        let borrowed = cur_base.borrow();
                        if borrowed.class == "prototype"
                            && let Some(name) = borrowed.value_of(CLASS_NAME)
                        {
                            return Some(name.to_text());
                        }
                        if let Some(prop) = borrowed.properties.get("__class") {
                            if let Value::Text(text) = &prop.value {
                                return Some(text.to_string());
                            }
                            // Measured on v2.0.33 vs v2.1-alpha.40: when a base's
                            // own `__Class` is not a string (e.g., number or dynamic
                            // property), v2.0 returns `""` while v2.1 falls back to
                            // the object's native class name (e.g. `"Object"`).
                            if self.dialect.policy().parser.the_struct_keyword_is_known {
                                break;
                            }
                            return Some(String::new());
                        }
                        match borrowed.value_of(BASE) {
                            Some(Value::Object(next)) if !SharedCell::ptr_eq(&cur_base, &next) => {
                                Some(next)
                            }
                            _ => None,
                        }
                    };
                    match next_base {
                        Some(next) => cur_base = next,
                        None => break,
                    }
                }
            }
        } else if class == "object"
            && let Some(Value::Object(base_obj)) = object.borrow().value_of(BASE)
        {
            let borrowed = base_obj.borrow();
            if borrowed.class == "prototype"
                && let Some(name) = borrowed.value_of(CLASS_NAME)
            {
                return Some(name.to_text());
            }
            if let Some(name) = borrowed.value_of("__class") {
                return Some(name.to_text());
            }
        }
        // The name the class was written with, when the runtime knows it.
        if let Some(Value::Object(class)) = self.class_value_of(&class)
            && let Some(name) = class.borrow().value_of(CLASS_NAME) {
                return Some(name.to_text());
            }
        if class.contains('.') {
            return Some(self.the_canonical_class_name(&class));
        }
        // The other objects are named after the class they carry.
        Some(crate::classes::the_spelling_of(&class))
    }

    /// Canonical casing for a class name (preserving user `class PT` casing,
    /// built-in numeric struct names like `Int32`, and `.Ptr`/`.Array` suffixes).
    pub(super) fn the_canonical_class_name(&self, name: &str) -> String {
        if let Some(spelled) = crate::classes::gui::the_spelling_of(&name.to_lowercase()) {
            return spelled.to_string();
        }
        if let Some((base, suffix)) = name.split_once('.') {
            let base_canon = self.the_canonical_class_name(base);
            let suffix_canon = if suffix.eq_ignore_ascii_case("ptr") {
                "Ptr".to_string()
            } else if suffix.eq_ignore_ascii_case("array") {
                "Array".to_string()
            } else {
                crate::classes::the_spelling_of(suffix)
            };
            return format!("{base_canon}.{suffix_canon}");
        }
        if let Some(def) = self.classes.get(&name.to_lowercase())
            && !def.name.is_empty()
            && !def.name.starts_with("__dyn_class_")
        {
            return def.name.clone();
        }
        crate::classes::the_spelling_of(name)
    }

    pub(super) fn parse_struct_array_spec(spec: &str) -> Option<(&str, usize)> {
        let trimmed = spec.strip_suffix(']')?;
        let open = trimmed.rfind('[')?;
        let elem = &trimmed[..open];
        let count = trimmed[open + 1..].parse::<usize>().ok()?;
        Some((elem, count))
    }

    /// The name of the class a value is, when the value is a class.
    ///
    /// The classes the runtime made are known to it, and it can tell one
    /// of them from an instance of one.
    pub(crate) fn class_name_of(&self, value: &Value) -> Option<String> {
        let Value::Object(object) = value else {
            return None;
        };
        let borrowed = object.borrow();
        if borrowed.class == "prototype" {
            return None;
        }
        borrowed
            .value_ref(CLASS_NAME)
            .map(|name| name.to_text().to_lowercase())
    }

    /// The base of an object: the prototype of its class.
    ///
    /// v2 gives every object a base, and the base of an instance is the
    /// prototype of the class it is an instance of. A script may set
    /// another one with `ObjSetBase`.
    pub(crate) fn base_of(&self, target: &Value) -> Option<Value> {
        let Value::Object(object) = target else {
            return None;
        };
        // A base that the script set is the base of the object.
        // In v1, clearing a base stores an empty-text sentinel so class
        // instances stop falling back to their original class.
        if let Some(base) = object.borrow().value_of(BASE) {
            return match base {
                Value::Object(_) => Some(base),
                _ => None,
            };
        }
        let class = object.borrow().class.clone();
        // The `DynaCall` of the AHK_H under the h2: the fork answers the
        // prototype of the class of the object. Under the h1 the name is the
        // first argument of a call and the read never comes here.
        if class == crate::h::dynacall::THE_CLASS
            && !self.dialect.policy().runtime.the_name_of_a_method_is_the_type_of_the_answer
        {
            return self.the_prototype_of_the_dynacall();
        }
        let Value::Object(class) = self.class_value_of(&class)? else {
            return None;
        };
        class.borrow().value_of("prototype")
    }

    /// The prototype of the class of a `DynaCall` of the AHK_H, under the h2.
    ///
    /// Measured on the binary of the v2-H: `f.base` is an object whose
    /// `Type` is `Prototype` and whose `__Class` is `DynaCall`; it is one
    /// object for the whole run (`f.base = f.base` is 1) and it is not the
    /// base of an object of the script (`f.base = o.base` is 0). The tree
    /// has no class value for the class of a `DynaCall` -- the name of the
    /// class carries the mark of the hidden names -- so the prototype is
    /// made here and kept with the class values of the run.
    pub(super) fn the_prototype_of_the_dynacall(&self) -> Option<Value> {
        let key = "\u{1}dynacall prototype";
        if let Some(value) = self.class_values.borrow().get(key) {
            return Some(value.clone());
        }
        let value = prototype_value(crate::h::dynacall::THE_CLASS);
        self.class_values
            .borrow_mut()
            .insert(key.to_string(), value.clone());
        Some(value)
    }

    /// The prototype of the `Object` of the chain of a `DynaCall`.
    ///
    /// Measured on the binary of the v2-H: `f.base.base` is a prototype
    /// whose `__Class` is `Object`, and it is **not** the base of an object
    /// of the script (`f.base.base = o.base` is 0); the base of that one is
    /// the prototype of the `Any`, the object the chain of an object of the
    /// script reaches as well (`f.base.base.base = o.base.base` is 1).
    pub(super) fn the_prototype_of_the_object_of_the_dynacall(&self) -> Option<Value> {
        let key = "\u{1}dynacall object prototype";
        if let Some(value) = self.class_values.borrow().get(key) {
            return Some(value.clone());
        }
        let value = prototype_value("object");
        self.class_values
            .borrow_mut()
            .insert(key.to_string(), value.clone());
        Some(value)
    }

    /// The base of an object that the script set, if it set one.
    ///
    /// An object of a script has no base of its own until `ObjSetBase`
    /// gives it one: the prototype of its class is what `ObjGetBase`
    /// answers with.
    pub(crate) fn stored_base_of(&self, target: &Value) -> Option<Value> {
        let Value::Object(object) = target else {
            return None;
        };
        object.borrow().value_of(BASE)
    }

    /// A method of the base object, asked of an object.
    ///
    /// The class of the object answers first when it owns the whole of
    /// its properties: the state of a map is not one of them.
    pub(crate) fn own_method(
        &mut self,
        target: &Value,
        name: &str,
        arguments: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeError> {
        let Value::Object(object) = target else {
            return Err(RuntimeError {
                message: expected_type(TypeName::Object, target.type_name()),
                line,
            });
        };
        // A class value of the runtime: the own properties of it are the
        // ones that v2 gives it, and not the table that the tree keeps.
        //
        // Measured on the binary of v2.0.19: the own
        // properties of the class value of the `Map` are "Call" and
        // "Prototype".
        if name == "ownprops" {
            if self.class_name_of(target).is_some() {
                return self.base_object(target, name, arguments, line);
            }
            if self.the_class_of_the_prototype(target).is_some() {
                return Ok(self.prototype_own_props_enumerator(target));
            }
        }
        if name == "hasownprop" && self.the_class_of_the_prototype(target).is_some() {
            let prop_name = arguments.first().map(|v| v.to_text()).unwrap_or_default();
            let has = self
                .the_own_properties_of_a_prototype(target)
                .iter()
                .any(|prop| prop.eq_ignore_ascii_case(&prop_name));
            return Ok(Value::Int(if has { 1 } else { 0 }));
        }
        let class = object.borrow().class.clone();
        match crate::classes::call(&class, name, target, arguments, self, line) {
            Some(Ok(value)) => Ok(value),
            Some(Err(failure)) => Err(as_error(failure, line)),
            None => self.base_object(target, name, arguments, line),
        }
    }

    /// The property of an object, when it has one.
    pub(crate) fn property_of(&mut self, target: &Value, name: &str, line: u32) -> Option<Value> {
        self.read_property(target, name, line).ok()
    }

    /// The property of an object, written.
    pub(crate) fn write_property_of(
        &mut self,
        target: &Value,
        name: &str,
        value: Value,
        line: u32,
    ) -> Result<(), RuntimeError> {
        self.write_property(target, name, value, line)
            .map_err(|failure| as_error(failure, line))
    }

    /// The base of an object, set to another one.
    ///
    /// Measured on the binary of v2.0.19: the base of an
    /// object of a class type of the runtime cannot be written -- the
    /// prototype of the class is there -- and the refusal says "Invalid
    /// base.". The base of a plain object, of an error, of a prototype, of
    /// a class value and of an instance of a class of the script can be
    /// written.
    pub(crate) fn set_base_of(
        &mut self,
        target: &Value,
        base: Value,
        line: u32,
    ) -> Result<(), RuntimeError> {
        let Value::Object(object) = target else {
            return Err(RuntimeError {
                message: expected_type(TypeName::Object, target.type_name()),
                line,
            });
        };
        let class = object.borrow().class.clone();
        // A class value is not an instance of its class, and the base of it
        // is the class that it extends: the write of it is the write of the
        // `ObjSetBase` of a class.
        //
        // Measured on the binary of v2.0.19.
        if self.class_name_of(target).is_none()
            && matches!(
                class.as_str(),
                "array" | "buffer" | "enumerator" | "file" | "func" | "gui" | "map" | "menu"
            )
        {
            return Err(RuntimeError {
                message: "Invalid base.".to_string(),
                line,
            });
        }
        // Measured on AutoHotkey v2.0.33 and v2.1-alpha.40: setting an object's
        // base to itself or to any object whose prototype chain leads back to
        // `target` throws `ValueError: Invalid base.`. In v1 (measured on
        // v1.1.37.02), `ObjSetBase` / `.base :=` permits cycles at assignment
        // time and detaches a class instance from its previous class.
        if !self.dialect.is_the_v1() {
            if !matches!(base, Value::Object(_)) {
                return Err(RuntimeError {
                    message: expects_a_kind(TypeName::Object, &base),
                    line,
                });
            }
            let mut visited = alloc::collections::BTreeSet::new();
            let mut cursor = Some(base.clone());
            while let Some(Value::Object(cur)) = cursor {
                if SharedCell::ptr_eq(&cur, object) {
                    return Err(RuntimeError {
                        message: "Invalid base.".to_string(),
                        line,
                    });
                }
                if !visited.insert(cur.identity()) {
                    break;
                }
                cursor = self.the_base_of_the_value(&Value::Object(cur));
            }
        } else if self.classes.contains_key(&class) {
            object.borrow_mut().class.clear();
        }
        object.borrow_mut().put(BASE, base);
        Ok(())
    }

    /// Reads the base object of a v1 object (`ObjGetBase`), returning empty
    /// text when the object has no base or its base was cleared.
    ///
    /// Measured on AutoHotkey v1.1.37.02: `ObjGetBase(new Foo()) == Foo`,
    /// `ObjGetBase({}) == ""`, and after `f.base := ""` or `ObjSetBase(f, "")`
    /// both `ObjGetBase(f)` and `f.base` return `""`.
    pub(crate) fn v1_get_base_of(&self, target: &Value) -> Value {
        if let Some(stored) = self.stored_base_of(target) {
            return match stored {
                Value::Object(_) => stored,
                _ => Value::Text("".into()),
            };
        }
        if self.dialect.the_base_of_an_object_is_the_class_of_it()
            && let Some(class_value) = self.the_class_of_an_instance(target)
        {
            return class_value;
        }
        Value::Text("".into())
    }

    /// Clears the base of a v1 object (`a.base := ""` / `ObjSetBase(a, "")`).
    ///
    /// Measured on AutoHotkey v1.1.37.02: clearing the base detaches the object
    /// from any previous base or class so subsequent reads stop inheriting.
    pub(crate) fn v1_clear_base_of(&mut self, target: &Value) {
        if let Value::Object(object) = target {
            let mut guard = object.borrow_mut();
            guard.put(BASE, Value::Text("".into()));
            if self.classes.contains_key(&guard.class) {
                guard.class.clear();
            }
        }
    }

    /// The value that a name read inside an expression of a macro of the
    /// AHK_H answers, and `None` when the read is the ordinary one.
    ///
    /// **Measured on the release of the v2-H**
    /// (`scripts/contract-close-probes`, the fourteen probes `x-macro-*` and
    /// the answer beside each one):
    ///
    /// * a parameter is the macro's own cell, and the overlay answers it
    ///   (`x-macro-param-write`: `x||before`);
    /// * a name that the macro writes is the empty text, and the write went
    ///   to the variable of the caller (`x-macro-compound`: `M||before!`);
    /// * a name that the macro does not write is the global of the script,
    ///   and never the local of the caller (`x-macro-global-and-local`:
    ///   `M|GLOBAL|local`);
    /// * a `local` that the macro declares is the variable of the caller
    ///   (`h_macro.rs`: `macro-w|macro-w`), and so are the right side of an
    ///   assignment to the name and the name that a `return` answers alone
    ///   (`x-macro-write-twice`: `before!?`; `y-macro-bare-return`:
    ///   `before`).
    pub(super) fn the_read_of_a_name_of_a_macro(&self, name: &str) -> Option<Value> {
        let (depth, declarations) = self.macro_reads.last()?;
        // The function that the macro calls reads its own variables: only
        // the body of the macro answers the rule.
        if *depth != self.frames.len() {
            return None;
        }
        let key = the_borrowed_key(name);
        // The parameter is the macro's own: the overlay is asked first.
        if self
            .macro_overlays
            .last()
            .is_some_and(|overlay| overlay.borrow().contains_key(&key))
        {
            return None;
        }
        // The reads whose value is the caller's: the right side of an
        // assignment to the name, and the name that a `return` answers.
        if self.macro_reads_of_the_caller.last().is_some_and(
            |(target_depth, target)| {
                *target_depth == self.frames.len() && target.eq_ignore_ascii_case(name)
            },
        ) {
            return None;
        }
        // A `local` of the macro is the variable of the caller.
        if declarations.locals.contains(&*key) {
            return None;
        }
        // A name that the macro writes is read as the empty text: the write
        // is the variable of the caller, and the read is not that cell.
        if declarations.implicit_locals.contains(&*key) {
            return Some(Value::Text("".into()));
        }
        // Every other name is the global of the script.
        if let Some(value) = self.read_shared_global(key.as_ref()) {
            return Some(value);
        }
        if let Some(value) = self.variables.get(&*key) {
            return Some(value.clone());
        }
        // The variable of the caller is not read, and a name that the
        // caller has is the empty text. A name that the caller has not --
        // a built-in variable, a function, a class -- is read the ordinary
        // way.
        if self.lookup_variable_key(&key).is_some() {
            return Some(Value::Text("".into()));
        }
        None
    }

    /// The value of an assignment whose target is `name`.
    ///
    /// **Measured on the release of the v2-H:** the right side of an
    /// assignment to the name reads the variable of the caller while a
    /// macro runs, so the two writes of `x-macro-write-twice` reach
    /// `before!?`; the other reads of the name are the global of it.
    pub(super) fn the_value_of_an_assignment(
        &mut self,
        name: &str,
        value: &Node,
    ) -> Result<Value, RuntimeFailure> {
        if self.macro_reads.is_empty() {
            return self.evaluate(value);
        }
        self.macro_reads_of_the_caller
            .push((self.frames.len(), name.to_string()));
        let evaluated = self.evaluate(value);
        self.macro_reads_of_the_caller.pop();
        evaluated
    }

    /// The value of a name in the overlay of the macro that runs, when a
    /// macro of the AHK_H runs and the name is one of its parameters or of
    /// the names it declares `local`.
    pub(super) fn the_value_of_the_overlay_of_a_macro(&self, key: &str) -> Option<Value> {
        let overlay = self.macro_overlays.last()?;
        match overlay.borrow().get(key) {
            Some(Value::Reference(reference)) if reference.alias => self.read_reference(reference),
            Some(value) => Some(value.clone()),
            None => None,
        }
    }

    /// The value of a variable, from the innermost scope outwards.
    ///
    /// The functions and the classes are not variables, and this is the
    /// lookup that says so.
    ///
    /// A parameter that is an alias of a variable of the caller reads
    /// that variable: the alias and the variable are the same thing.
    pub(crate) fn lookup_variable(&self, name: &str) -> Option<Value> {
        let key = the_borrowed_key(name);
        self.lookup_variable_key(&key)
    }

    pub(super) fn lookup_variable_key(&self, name: &str) -> Option<Value> {
        // The overlay of the macro that runs comes first: the parameters of
        // a macro of the AHK_H, and the names it declares `local`.
        if let Some(value) = self.the_value_of_the_overlay_of_a_macro(name) {
            return Some(value);
        }
        // The scope of the call is the last one: the parameters of the
        // function are there.
        if let Some(scope) = self.scopes.last() {
            match scope.borrow().get(name) {
                Some(Value::Reference(reference)) if reference.alias => {
                    return self.read_reference(reference);
                }
                Some(value) => return Some(value.clone()),
                None => {}
            }
        }
        // The static of the function that runs belongs to it: it is not in
        // the scope of the call, and it is read before the scopes around
        // the call.
        if !self.statics.is_empty()
            && let Some(value) = self.the_static_of_the_frame(name) {
            // A static that the `Alias` of the AHK_H made an alias is read
            // as the variable it names, the way a parameter that is an
            // alias is.
            if self.an_alias_was_made
                && let Value::Reference(reference) = &value
                && !reference.name.is_empty()
                && reference.alias
            {
                return self.read_reference(reference);
            }
            return Some(value);
        }
        // Measured on the binary of AutoHotkey v1.1.37.02 and v2.0.33: the
        // v1 does not share the scopes around the call, and v2 shares only
        // lexical closure scopes (not dynamic callers on the call stack).
        let enclosing = self.the_enclosing_scope_count();
        if enclosing > 0
            && self.the_scopes_around_are_shared()
            && !self.is_declared_local(name)
            && !self.the_frame_takes_the_name(name)
        {
            for scope in self.scopes.iter().rev().skip(1).take(enclosing) {
                match scope.borrow().get(name) {
                    Some(Value::Reference(reference)) if reference.alias => {
                        return self.read_reference(reference);
                    }
                    Some(value) => return Some(value.clone()),
                    None => continue,
                }
            }
        }
        // A name that the function declares local is the local one, and not
        // the global of the script: a local that has no value yet has no
        // value at all.
        //
        // Measured on the binary of v2.0.19: `local g` and a
        // global `g` are two names, and the local is the one that the
        // function reads.
        if self.declarations.last().is_some_and(|frame| {
            (!frame.locals.is_empty() && frame.locals.contains(name))
                || (!self.dialect.is_the_v1()
                    && !frame.assume_global
                    && !frame.implicit_locals.is_empty()
                    && frame.implicit_locals.contains(name))
        }) || (!self.dialect.is_the_v1() && self.the_frame_takes_the_name(name))
        {
            return None;
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 does not fall back to the scope of the script either: the name
        // of the script is not visible in a function, and only the `global`
        // declaration makes it visible.
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // variables that the runtime owns are not the variables of the script,
        // and they are seen in a function: the `A_LineNumber` is the line of
        // the statement that runs, and the `A_ThisFunc` is the name of the
        // function that runs.
        if self.dialect.the_scope_of_a_function_is_its_own()
            && !self.scopes.is_empty()
            && !self.lives_in_the_script(name)
        {
            let owned = crate::variables::spelled(name)
                .map(|rest| crate::variables::THE_RUNTIME_OWNS.contains(&rest.as_str()))
                .unwrap_or(false)
                || THE_BUILT_INS_OF_THE_EVENT.contains(&name);
            if !owned {
                return None;
            }
        }
        if name.starts_with("a_") {
            if name == "a_index" {
                return self.current_a_index.clone();
            }
            if name == "a_linenumber" {
                return self.current_line.map(|line| Value::Int(line as i64));
            }
            if name == "a_linefile"
                && let Some(line) = self.current_line
                && let Some(path) = self.the_line_file_of(line)
            {
                return Some(Value::Text(path.into()));
            }
        }
        if let Some(value) = self.read_shared_global(name) {
            return Some(value);
        }
        // Measured on v2.1-alpha.40: code running inside a `#Module` resolves
        // non-builtin globals in its own module namespace rather than leaking
        // into `__Main`'s user variables.
        if let Some(module) = self.the_module_being_executed.as_deref()
            && !module.eq_ignore_ascii_case("__main")
            && !the_runtime_owns_the_variable(name)
        {
            return self.module_variables.get(&format!("{module}.{name}")).cloned();
        }
        // A variable of the script that the `Alias` of the AHK_H made an
        // alias holds the reference of another: it is read as that other
        // variable, the way a parameter that is an alias is read. The empty
        // reference of KeySharp (`VarRef.Empty`) is a value of its own that
        // a variable may hold, and it names no variable: it is not followed.
        match self.variables.get(name) {
            Some(Value::Reference(reference))
                if self.an_alias_was_made && !reference.name.is_empty() && reference.alias =>
            {
                self.read_reference(reference)
            }
            Some(value) => Some(value.clone()),
            None => None,
        }
    }

    /// Whether the scopes around the call are shared with it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not share them: every function of the v1 has its own scope, and
    /// the name of an outer call is not visible in it. The v2 shares the name
    /// that a scope around the call has.
    pub(super) fn the_scopes_around_are_shared(&self) -> bool {
        !self.dialect.the_scope_of_a_function_is_its_own()
    }

    /// How many enclosing lexical scopes on `self.scopes` the current frame
    /// closes over (`0` for top-level functions and methods).
    pub(super) fn the_enclosing_scope_count(&self) -> usize {
        self.frames
            .last()
            .map(|frame| frame.closure_depth)
            .unwrap_or(0)
    }

    /// The lexical scopes visible to the current frame, from outermost to
    /// innermost (its captured closure scopes followed by its own scope).
    pub(super) fn lexical_scopes(&self) -> Vec<ScopeTable> {
        if self.scopes.is_empty() {
            return Vec::new();
        }
        let count = 1 + self.the_enclosing_scope_count();
        let start = self.scopes.len().saturating_sub(count);
        self.scopes[start..].to_vec()
    }

    /// The `Declarations` corresponding 1-to-1 with `lexical_scopes()`,
    /// outermost first.
    pub(super) fn lexical_declarations(&self) -> Vec<Rc<Declarations>> {
        let Some(current) = self.declarations.last() else {
            return Vec::new();
        };
        let mut decls = self
            .frames
            .last()
            .map(|frame| frame.closed_declarations.clone())
            .unwrap_or_default();
        decls.push(current.clone());
        decls
    }

    #[inline]
    pub(super) fn take_scope(&mut self) -> ScopeTable {
        self.scope_pool
            .pop()
            .unwrap_or_else(|| SharedCell::new(ScopeMap::with_capacity(8)))
    }

    #[inline]
    pub(super) fn pop_and_recycle_scope(&mut self) {
        if let Some(mut cell) = self.scopes.pop() {
            if self.has_destructors && SharedCell::strong_count(&cell) == 1 {
                let values = cell.borrow_mut().drain_values();
                for val in values {
                    self.maybe_destroy_value(val);
                }
            }
            if let Some(map) = cell.get_mut_if_unique() {
                map.clear();
                if self.scope_pool.len() < 64 {
                    self.scope_pool.push(cell);
                }
            }
        }
    }

    /// Invoke `__Delete()` deterministically when the last strong reference to
    /// an object is released (matching AutoHotkey reference-counting semantics).
    pub(super) fn maybe_destroy_value(&mut self, value: Value) {
        if !self.has_destructors {
            return;
        }
        let Value::Object(cell) = value else {
            return;
        };
        if SharedCell::strong_count(&cell) != 1 {
            return;
        }
        let ptr = {
            let b = cell.borrow();
            (&*b as *const Object) as usize
        };
        if self.deleting_objects.contains(&ptr) {
            return;
        }
        let (class, has_explicit_base) = {
            let b = cell.borrow();
            (b.class.clone(), b.value_of(BASE).is_some())
        };
        // Never run instance destructors on Class or Prototype singletons.
        if class == "prototype" || cell.borrow().properties.contains_key(CLASS_NAME) {
            return;
        }
        let obj_val = Value::Object(cell.clone());
        let mut class_method: Option<(Text, Rc<CompiledMethod>)> = None;
        let mut callable_handler: Option<Value> = None;
        if has_explicit_base {
            for base_obj in self.the_chain_of_the_bases(&obj_val) {
                let base_val = Value::Object(base_obj.clone());
                if let Some(proto_cls) = self.the_class_of_the_prototype(&base_val)
                    && let Some(found) = self.find_the_instance_method_in(&proto_cls, "__delete")
                {
                    class_method = Some(found);
                    break;
                }
                if let Some(h) = base_obj.borrow().value_of("__delete")
                    && self.is_a_function(&h)
                {
                    callable_handler = Some(h);
                    break;
                }
            }
        } else if let Some(found) = self.find_the_instance_method_in(&class, "__delete") {
            class_method = Some(found);
        }
        self.deleting_objects.push(ptr);
        if let Some((defining, method)) = class_method {
            let _ = self.call_method_with(&defining, &method, &obj_val, &[], 0);
        } else if let Some(handler) = callable_handler {
            let _ = self.call_the_function(&handler, &obj_val, &[], 0);
        }
        self.deleting_objects.pop();
        drop(obj_val);
        // Cascade destruction into owned property values if the object was not
        // resurrected by `__Delete`.
        if SharedCell::strong_count(&cell) == 1 {
            let children: Vec<Value> = {
                let mut borrowed = cell.borrow_mut();
                let mut vals = Vec::new();
                for (k, prop) in core::mem::take(&mut borrowed.properties) {
                    if k != BASE && matches!(prop.value, Value::Object(_)) {
                        vals.push(prop.value);
                    }
                }
                vals
            };
            drop(cell);
            for child in children {
                self.maybe_destroy_value(child);
            }
        }
    }

    /// The lexical enclosing frame names visible to a nested function or
    /// closure created inside the current frame (for static variable capture).
    pub(super) fn lexical_frames(&self) -> Option<Rc<[Text]>> {
        let frame = self.frames.last()?;
        let mut names: Vec<Text> = frame
            .closed_frames
            .as_deref()
            .map(|s| s.to_vec())
            .unwrap_or_default();
        names.push(frame.static_key.clone());
        Some(names.into())
    }

    pub(super) fn nested_static_key(&self, name: &str, line: u32) -> Text {
        match self.frames.last() {
            Some(parent) => format!("{}::{}@{}", parent.static_key, name, line).into(),
            None => Text::from(name),
        }
    }

    pub(crate) fn scope_cell_of(&self, scope: Scope) -> Option<ScopeTable> {
        match scope {
            Scope::Global => None,
            Scope::Local(depth) => self.scopes.get(depth).cloned(),
        }
    }

    /// Whether the name is one that the function that runs declares
    /// static.
    ///
    /// A name that the function declares static is not a local one: it
    /// lives in the storage of the function.
    pub(super) fn is_declared_static(&self, name: &str) -> bool {
        if self.the_frame_takes_the_name(name) {
            return false;
        }
        let Some(frame) = self.declarations.last() else {
            return false;
        };
        frame.statics.contains(name)
    }

    /// The function that owns the static variable of this name, when the
    /// function that runs declares it.
    ///
    /// A static lives in the table of the function that declares it, and
    /// not in the scope of the call: a reference to one names its owner.
    pub(crate) fn the_owner_of_the_static(&self, name: &str) -> Option<Text> {
        let key = the_key_of(name);
        if self.is_declared_static(&key) {
            return self.frames.last().map(|frame| frame.static_key.clone());
        }
        let frame = self.frames.last()?;
        if self.is_declared_local(&key) || self.the_frame_takes_the_name(&key) {
            return None;
        }
        if let Some(closed_frames) = frame.closed_frames.as_deref() {
            for (closed_frame, decls) in closed_frames
                .iter()
                .zip(frame.closed_declarations.iter())
                .rev()
            {
                if decls.statics.contains(key.as_str()) {
                    return Some(closed_frame.clone());
                }
                if decls.locals.contains(key.as_str()) {
                    return None;
                }
            }
        }
        None
    }

    /// The value of the built-in variable of this name, when the name is one.
    ///
    /// The dialect is asked, and not the table of the v2: the v1 has names
    /// of its own, and the two tables meet in the dialect.
    pub(super) fn the_built_in_variable(&mut self, name: &str) -> Option<Result<Value, RuntimeError>> {
        // The proxy of the decision D6: `A_ParentThread` of a thread of the
        // AHK_H is the proxy of the thread that made it, and it is not a
        // name of the main thread.
        #[cfg(feature = "std")]
        if let Some(answer) = crate::h::proxy::the_variable_of_a_thread(name, self) {
            return Some(answer);
        }
        let dialect = self.dialect;
        dialect.lookup_variable(name, self)
    }

    /// The value that the write of the built-in variable of this name leaves.
    ///
    /// The dialect is asked, and not the table of the v2: the v1 has names
    /// of its own, and the two tables meet in the dialect.
    pub(super) fn the_write_of_the_built_in_variable(
        &mut self,
        name: &str,
        op: AssignOp,
        value: &Value,
        line: u32,
    ) -> Option<Result<Value, RuntimeError>> {
        let dialect = self.dialect;
        dialect.write_variable(name, op, value, line, self)
    }

    /// Whether a variable of this name has a value.
    ///
    /// The name is the one that the dialect spells, and the built-in
    /// variables of the dialect are the ones that its table carries.
    pub(crate) fn has_a_value(&mut self, name: &str) -> bool {
        if self.lookup_variable(name).is_some() {
            return true;
        }
        self.dialect.carries_variable_at_run_time(name)
    }

    /// Whether the script has a function of this name.
    pub(crate) fn has_a_function(&self, name: &str) -> bool {
        self.functions.contains_key(&name.to_lowercase())
    }

    /// The value of the built-in function of this name.
    ///
    /// The v1 asks for it: the `Func` of the v1 is a reference to a function,
    /// and the reference of a built-in carries the name of it and the number
    /// of its parameters. Measured on the binary of v1.1.37.02.
    ///
    /// The name that is a command and a function at the same time -- the
    /// `GetKeyState` of the v1 -- is a function: the table has a row for
    /// each of them, and the row of the function is the one that answers.
    pub(crate) fn the_builtin_function(&self, name: &str) -> Option<Value> {
        let builtin = self
            .the_builtin_of_the_kind(name, crate::builtins::BuiltinKind::Function)
            .filter(|b| b.kind == crate::builtins::BuiltinKind::Function)?;
        Some(self.the_builtin_value_kept(builtin.name, builtin.min, builtin.max as u32))
    }

    /// The value of a built-in function, kept as one object of the run.
    ///
    /// A built-in is a single function: the name of it answers the same
    /// object every time, so a property a script defines over it stays
    /// there for the life of the run, the way the reference carries one
    /// object for each built-in.
    pub(super) fn the_builtin_value_kept(&self, name: &str, min: u8, raw_max: u32) -> Value {
        let key = name.to_lowercase();
        let mut kept = self.builtin_values.borrow_mut();
        if let Some(value) = kept.get(&key) {
            return value.clone();
        }
        let (max, is_variadic) = if self.dialect.is_the_v1() {
            let max = match key.as_str() {
                "sb_setparts" => 255,
                "objbindmethod" => 10001,
                _ => self.dialect.the_maximum_of_the_parameters(raw_max as u8),
            };
            (max, false)
        } else if raw_max == 255 {
            (min as u32, true)
        } else {
            (raw_max, false)
        };
        let value = builtin_value(
            name,
            min,
            max,
            is_variadic,
            self.dialect.policy().parser.the_struct_keyword_is_known,
        );
        kept.insert(key, value.clone());
        value
    }

    /// Whether the variable of this name is a reference.
    pub(crate) fn is_a_reference(&self, name: &str) -> bool {
        let key = the_borrowed_key(name);
        if let Some(scope) = self.scopes.last()
            && let Some(Value::Reference(reference)) = scope.borrow().get(&key)
        {
            return reference.alias;
        }
        matches!(self.lookup_variable_key(&key), Some(Value::Reference(_)))
    }

    /// The value of the function of the script of this name.
    ///
    /// Measured on the binary of v1.1.37.02: the `Func` of
    /// the v1 hands the function of the script over as a value, and the
    /// value carries the name of it and the number of its parameters.
    pub(crate) fn the_function_of_the_script(&self, name: &str) -> Option<Value> {
        let function = self.functions.get(&name.to_lowercase())?;
        Some(func_value(&function.name, function))
    }

    /// The function of the script of this name when it may be the callback
    /// of the `F` option of the `Sort` of the v1.
    ///
    /// Read in `script2.cpp`, PerformSort: the function has to be a
    /// function the script wrote (a built-in is not one), it has to take
    /// two or three parameters, and its first two parameters have to be
    /// taken by value -- a function of any other shape stops the sort.
    pub(crate) fn the_sort_callback_of_the_v1(&self, name: &str) -> Option<Value> {
        let function = self.functions.get(&name.to_lowercase())?;
        if function.parameters.len() < 2
            || function.parameters.len() > 3
            || function.parameters[0].by_ref
            || function.parameters[1].by_ref
        {
            return None;
        }
        Some(func_value(&function.name, function))
    }

    /// The fewest parameters that the function of the script of this name
    /// takes.
    ///
    /// The fewest are the parameters that have no default: a function that
    /// takes them has to be called with at least that many values.
    ///
    /// Measured on the binary of v1.1.37.02: the `OnExit` of the v1 wants
    /// a callback that takes at most two parameters, and the `OnError` and
    /// the `OnClipboardChange` want one that takes at most one.
    pub(crate) fn the_fewest_parameters_of_the_function(&self, name: &str) -> Option<usize> {
        let function = self.functions.get(&name.to_lowercase())?;
        Some(
            function
                .parameters
                .iter()
                .filter(|parameter| parameter.is_required())
                .count(),
        )
    }

    /// The static variables of the function that runs.
    ///
    /// The frame is the name of the function or of the method that runs,
    /// and the table of the function is under it.
    pub(super) fn the_statics_of_the_frame(&mut self) -> &mut BTreeMap<String, Value> {
        let frame = self
            .frames
            .last()
            .map(|frame| frame.static_key.clone())
            .unwrap_or_default();
        self.statics.entry(frame).or_default()
    }

    /// The value of a static variable of the function that runs.
    pub(super) fn the_static_of_the_frame(&self, name: &str) -> Option<Value> {
        let frame = self.frames.last()?;
        if let Some(value) = self
            .statics
            .get(&frame.static_key)
            .and_then(|held| held.get(name))
            .cloned()
        {
            return Some(value);
        }
        // A function written inside another one sees the statics of the
        // functions around it: the closure carries their names, and the
        // innermost enclosing one is asked first.
        if let Some(closed_frames) = frame.closed_frames.as_deref() {
            for closed in closed_frames.iter().rev() {
                if let Some(value) = self.statics.get(closed).and_then(|held| held.get(name)).cloned() {
                    return Some(value);
                }
            }
        }
        None
    }

    /// The value of a static variable of a function of the script, by the
    /// name of its frame: a definition of the `Struct` of the AHK_H names
    /// it with `MyFunc(POINT)`.
    pub(crate) fn the_static_of_a_function(&self, function: &str, name: &str) -> Option<Value> {
        // The table of the function is under the name of its frame, and the
        // names are not cased: the lookup of the name of the static is.
        let held = self
            .statics
            .get(function)
            .or_else(|| {
                self.statics
                    .iter()
                    .find(|(frame, _)| frame.as_str().eq_ignore_ascii_case(function))
                    .map(|(_, held)| held)
            })?;
        held.get(&the_key_of(name)).cloned()
    }

    /// Whether the value of a static declaration already ran.
    ///
    /// The value of a static declaration runs the first time that
    /// declaration is reached.
    pub(super) fn the_static_already_ran(&self, line: u32, name: &str) -> bool {
        let Some(frame) = self.frames.last() else {
            return false;
        };
        let Some(ran) = self.statics_run.get(&frame.static_key) else {
            return false;
        };
        ran.contains(&the_key_of_a_declaration(line, name))
    }

    /// Mark the value of a static declaration as one that ran.
    pub(super) fn mark_the_static_as_ran(&mut self, line: u32, name: &str) {
        let frame = self
            .frames
            .last()
            .map(|frame| frame.static_key.clone())
            .unwrap_or_default();
        self.statics_run
            .entry(frame)
            .or_default()
            .insert(the_key_of_a_declaration(line, name));
    }

    /// Whether the name is one that the function that runs declares local.
    ///
    /// A name that the function declares global is not one of them, and a
    /// name that the function does not name is not one either: a function
    /// that assumes the scope of the script says it for every name it does
    /// not name.
    pub(super) fn is_declared_local(&self, name: &str) -> bool {
        let Some(frame) = self.declarations.last() else {
            return false;
        };
        frame.locals.contains(name)
    }

    /// Whether `name` (lowercased) is bound as a local variable in the current
    /// v2 function frame (either explicitly declared `local` or implicitly
    /// local because the assume-local function body assigns to it).
    pub(super) fn is_local_binding(&self, name: &str) -> bool {
        if self.dialect.is_the_v1() {
            return false;
        }
        self.declarations.last().is_some_and(|frame| {
            (!frame.locals.is_empty() && frame.locals.contains(name))
                || (!frame.assume_global
                    && !frame.implicit_locals.is_empty()
                    && frame.implicit_locals.contains(name))
        }) || self.the_frame_takes_the_name(name)
    }

    /// Whether a global variable, function, built-in, or class exists under
    /// `name` (lowercased), so an unset implicit local can suggest a `global`
    /// declaration.
    pub(super) fn has_global_binding_with_name(&self, name: &str) -> bool {
        self.variables.contains_key(name)
            || self.read_shared_global(name).is_some()
            || self.functions.contains_key(name)
            || self.builtin(name).is_some()
            || self.classes.contains_key(name)
            || crate::classes::is_type_of_the_key(name)
            || self.dialect.carries_the_class_of_the_extension(name)
            || (self.dialect.policy().parser.the_struct_keyword_is_known
                && crate::structs::is_a_struct_class_name(name))
    }

    /// The alias of this name, if the name is one.
    ///
    /// A parameter written `&x` in the definition of a function is an
    /// alias of the variable of the caller.
    pub(super) fn alias_of(&self, name: &str) -> Option<Reference> {
        let name = the_key_of(name);
        let visible = if self.the_scopes_around_are_shared()
            && !self.is_declared_local(&name)
            && !self.the_frame_takes_the_name(&name)
        {
            1 + self.the_enclosing_scope_count()
        } else {
            1
        };
        for scope in self.scopes.iter().rev().take(visible) {
            let Some(found) = scope.borrow().get(&name).cloned() else {
                continue;
            };
            if let Value::Reference(reference) = found
                && reference.alias {
                    return Some(*reference);
                }
            return None;
        }
        None
    }

    /// The value of the variable a reference points at.
    ///
    /// The answer is nothing when the variable has no value: that is the
    /// difference between a variable that is set and one that is not.
    ///
    /// A parameter that is an alias of a variable of the caller is that
    /// variable: the chain of the aliases ends at the variable that the
    /// script named, and the value that is read is the value of it.
    ///
    /// Measured on the binary of v1.1.37.02: the
    /// `Gdip_GetImageDimension(pBitmap, ByRef w, ByRef h)` of the Quick
    /// A script of the v1 is called by a `Gdip_GetImageDimensions(pBitmap, ByRef
    /// Width, ByRef Height)`, which is called by a
    /// `trGdip_GetImageDimensions(pBitmap, ByRef W, ByRef H)`: the value of
    /// the `w` is the value of the variable of the caller of the three.
    pub(crate) fn read_reference(&self, reference: &Reference) -> Option<Value> {
        let mut target = reference.clone();
        for _ in 0..Self::MAX_ALIAS_DEPTH {
            match self.read_the_variable(&target) {
                Some(Value::Reference(inner)) if inner.alias => target = *inner,
                other => return other,
            }
        }
        None
    }

    /// Whether the variable a reference names has a value, the way the read
    /// of that name answers.
    ///
    /// The tables of the script answer first, and the built-in variables
    /// answer when the script holds nothing under that name: the dialect
    /// carries its table, and the runtime owns the ones of the loops.
    ///
    /// Measured on the binaries of v2.0.33 and v2.1-alpha.39: `IsSet` of a
    /// built-in variable is one when the read of it gives a value and zero
    /// when the read of it fails. The `A_ScriptDir` is one; the
    /// `A_HotIfTimeout` of a script that sets no timeout is zero; the
    /// `A_HotIf` of the v2.0.33 is zero and the one of the v2.1-alpha.39 is
    /// one; the `A_LoopRegValue` is zero, because the dialect of v2 has no
    /// `Loop Reg`; a name that is not a built-in variable at all is zero.
    ///
    /// A built-in variable that answers the absent value is not set, the way
    /// a variable of the script that holds it is not.
    ///
    /// A built-in variable whose value the machine cannot hand over -- the
    /// read of it fails with the reason of the machine -- is one: the
    /// variable is there, and the reference answers one for every built-in
    /// variable that is there. Measured on this box: the `A_AppDataCommon`
    /// and the `A_TrayMenu` are ones of those.
    /// Return the underlying `PropRef` object when `name` is a v2.1+ `ByRef`
    /// parameter bound to a `PropRef`.
    pub(super) fn propref_alias_of(&self, name: &str) -> Option<Value> {
        self.alias_of(name).and_then(|r| r.prop_ref)
    }

    pub(crate) fn the_reference_has_a_value(&mut self, reference: &Reference) -> bool {
        let resolved = self.the_variable_of_the_reference(reference);
        if let Some(prop_ref) = resolved.prop_ref {
            return matches!(
                crate::classes::propref::read_value(&prop_ref, self, 0),
                Some(Ok(v)) if !matches!(v, Value::Unset | Value::Skipped)
            );
        }
        match self.read_reference(reference) {
            // Measured on the test suite of KeySharp (the corpus script
            // `op-null-assign.ahk`) and on the notes of v2.1-alpha: a variable
            // that holds the absent value, or the result of an access that the
            // mark of the v2.1 passed over, does not have a value.
            Some(Value::Unset) | Some(Value::Skipped) => false,
            Some(_) => true,
            None => {
                let reference = self.the_variable_of_the_reference(reference);
                if reference.name.is_empty() || reference.owner.is_some() {
                    return false;
                }
                let key = the_borrowed_key(&reference.name);
                let is_current_scope = reference.scope_cell.as_ref().is_none_or(|c| {
                    self.scopes.last().is_some_and(|top| SharedCell::ptr_eq(c, top))
                });
                // Measured on the binaries of v2.0.33 and v2.1-alpha.39: the
                // reference of the argument of `IsSet` is made with the scope
                // the write of the name goes to, and the read of a name is not
                // the read of that scope alone: a name that the function does
                // not hold is read in the scopes around it and in the scope of
                // the script. `IsSet` of the name of a global variable is one
                // inside a function and inside a fat arrow function, and
                // `IsSet` of the name of a function is one as well; a name that
                // the function declares local, declares static, or binds as an
                // optional parameter and never writes is zero.
                if let Some(value) = self.lookup(&reference.name) {
                    return !matches!(value, Value::Unset | Value::Skipped);
                }
                if is_current_scope
                    && (self.is_local_binding(&key)
                        || (!self.the_frame_takes_the_name(&key)
                            && self.declarations.last().is_some_and(|frame| {
                                !frame.statics.is_empty() && frame.statics.contains(&*key)
                            })))
                {
                    return false;
                }
                match self.the_built_in_variable(&reference.name) {
                    Some(Ok(Value::Unset)) | Some(Ok(Value::Skipped)) => false,
                    Some(Ok(_)) => true,
                    Some(Err(_)) => true,
                    None => self
                        .the_value_of_a_variable_of_the_runtime(&reference.name)
                        .is_some(),
                }
            }
        }
    }

    /// The answer of `IsSet` for the argument that a spread gives.
    ///
    /// Measured on the binary of v2.0.33: the value that a spread gives is
    /// refused with the words of a parameter that wants a variable reference
    /// -- the kind of the value is named, and the value itself is in the
    /// `Specifically:` when it has a text of its own. An object and a
    /// function have none.
    ///
    /// Measured on the binary of v2.1-alpha.39: the argument that a spread
    /// gives is a value that is there, and the answer is one.
    pub(super) fn the_answer_of_is_set_through_a_spread(
        &mut self,
        values: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let Some(value) = values.first() else {
            return Ok(Value::Int(0));
        };
        if self.dialect.policy().parser.the_chain_may_be_skipped {
            return Ok(Value::Int(1));
        }
        let reason = wants_a_reference(1, "IsSet", "a variable reference", value);
        let message = match value {
            Value::Text(_) | Value::Int(_) | Value::Float(_) => {
                format!("{reason}\n     Specifically: {}", value.to_text())
            }
            _ => reason,
        };
        Err(RuntimeFailure::Error(RuntimeError { message, line }))
    }

    /// The answer of `IsSet` for a name that the script builds.
    ///
    /// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the `%y%` that
    /// is the argument of `IsSet` is not read -- the question is asked of the
    /// variable whose name is the value of the pieces, and the read of a
    /// piece that has no value is the failure. A built-in variable is a
    /// variable that has a value.
    pub(super) fn the_answer_of_is_set_of_a_name_that_the_script_builds(
        &mut self,
        pieces: &[DynamicPiece],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let name = if !self.dialect.is_the_v1()
            && pieces.len() == 1
            && let DynamicPiece::Value(piece) = &pieces[0]
        {
            let value = self.evaluate(piece)?;
            if let Value::Reference(ref reference) = value {
                let built = self.the_name_is_built;
                self.the_name_is_built = true;
                let answer = self.the_reference_has_a_value(reference);
                self.the_name_is_built = built;
                return Ok(Value::Int(answer as i64));
            }
            self.the_name_of_a_single_value(&value, line)?
        } else {
            self.the_name_of_the_pieces(pieces, line)?
        };
        let scope = self.the_scope_of(&name);
        let reference = Reference {
            name: name.clone(),
            scope,
            alias: true,
            owner: self.the_owner_of_the_static(&name),
            scope_cell: self.scope_cell_of(scope),
            prop_ref: None,
        };
        let built = self.the_name_is_built;
        self.the_name_is_built = true;
        let answer = self.the_reference_has_a_value(&reference);
        self.the_name_is_built = built;
        Ok(Value::Int(answer as i64))
    }

    /// The reference that points at the variable itself.
    ///
    /// A parameter that is an alias of a variable of the caller is that
    /// variable: the chain of the aliases ends at the variable that the
    /// script named, and that variable is the one that a native call writes
    /// into.
    ///
    /// Measured on the binary of v1.1.37.02: the
    /// `DllCall("user32\GetWindowThreadProcessId", "UPtr", hwnd, "UInt*",
    /// w)` of a `f(ByRef w)` writes into the variable of the caller -- the
    /// width of the caller is the pid of the process after the call.
    pub(crate) fn the_variable_of_the_reference(&self, reference: &Reference) -> Reference {
        let mut target = reference.clone();
        if target.prop_ref.is_some() {
            return target;
        }
        for _ in 0..Self::MAX_ALIAS_DEPTH {
            match self.read_the_variable(&target) {
                Some(Value::Reference(inner)) if inner.alias => {
                    target = *inner;
                    if target.prop_ref.is_some() {
                        break;
                    }
                }
                _ => break,
            }
        }
        target
    }

    pub(crate) fn read_reference_or_builtin(
        &mut self,
        reference: &Reference,
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        if let Some(value) = self.read_reference(reference) {
            return Ok(Some(value));
        }
        let target = self.the_variable_of_the_reference(reference);
        if !self.dialect.is_the_v1()
            && target.owner.is_none()
            && target.scope_cell.is_none()
            && matches!(target.scope, Scope::Global)
        {
            if target.name.eq_ignore_ascii_case("a_index") {
                return Ok(self.current_a_index.clone().or(Some(Value::Int(0))));
            }
            if let Some(result) = self.the_built_in_variable(&target.name) {
                return result
                    .map(Some)
                    .map_err(|e| RuntimeFailure::Error(RuntimeError { message: e.message, line }));
            }
            if let Some(value) = self.the_value_of_a_variable_of_the_runtime(&target.name) {
                return Ok(Some(value));
            }
        }
        Ok(None)
    }

    /// The value of the variable, without the chain of the aliases.
    pub(super) fn read_the_variable(&self, reference: &Reference) -> Option<Value> {
        if reference.name.is_empty() {
            // The reference that points at no variable -- the
            // `VarRef.Empty` of KeySharp -- has no value to read.
            return None;
        }
        let name = the_key_of(&reference.name);
        if let Some(owner) = &reference.owner {
            return self
                .statics
                .get(owner)
                .and_then(|held| held.get(&name))
                .cloned();
        }
        if let Some(cell) = &reference.scope_cell {
            return cell.borrow().get(&name).cloned();
        }
        match reference.scope {
            Scope::Global => self
                .read_shared_global(&name)
                .or_else(|| self.variables.get(&name).cloned())
                .or_else(|| {
                    if !self.dialect.is_the_v1()
                        && reference.owner.is_none()
                        && reference.scope_cell.is_none()
                    {
                        if name == "a_index" {
                            return self.current_a_index.clone().or(Some(Value::Int(0)));
                        }
                        if let Some(spelled) = crate::variables::spelled(&name)
                            && let Some(Ok(val)) = crate::settings::value_of(&spelled)
                        {
                            return Some(val);
                        }
                    }
                    None
                }),
            Scope::Local(depth) => self.scopes.get(depth)?.borrow().get(&name).cloned(),
        }
    }

    /// Write into the variable a reference points at.
    ///
    /// This is what a built-in does with the variable of the caller that
    /// it was given by reference.
    ///
    /// A parameter that is an alias of a variable of the caller is that
    /// variable: the write goes into the variable of the caller, and the
    /// alias stays an alias of it.
    ///
    /// Measured on the binary of v1.1.37.02: the `w := 0`
    /// of a `f(ByRef w)` writes into the variable of the caller, and the
    /// `w` is still that variable after the call.
    pub(crate) fn write_reference_checked(
        &mut self,
        value: &Value,
        written: Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        if let Value::Reference(reference) = value
            && let Some(res) = self.write_builtin_reference(reference, AssignOp::Set, written.clone(), line)
        {
            return res.map(|_| ());
        }
        self.write_reference(value, written);
        Ok(())
    }

    pub(crate) fn write_reference(&mut self, value: &Value, written: Value) {
        if let Value::Object(object) = value
            && self.dialect.policy().parser.the_struct_keyword_is_known
            && object.borrow().class.eq_ignore_ascii_case("propref")
        {
            let _ = crate::classes::propref::write_value(value, written, self, 0);
            return;
        }
        let Value::Reference(reference) = value else {
            return;
        };
        let written = self.the_value_kept_by_a_variable(written);
        // The chain of the aliases ends at the variable that the script
        // named: that variable is the one that is written.
        let reference = self.the_variable_of_the_reference(reference);
        if let Some(prop_ref) = reference.prop_ref {
            let _ = crate::classes::propref::write_value(&prop_ref, written, self, 0);
            return;
        }
        if reference.name.is_empty() {
            // The write into the reference that points at no variable
            // goes nowhere, the way the empty VarRef of KeySharp drops
            // it.
            return;
        }
        if let Some(res) = self.write_builtin_reference(&reference, AssignOp::Set, written.clone(), 0) {
            let _ = res;
            return;
        }
        let name = the_key_of(&reference.name);
        // A write through a reference gives the variable a value again.
        if written != Value::Unset {
            self.unset_variable_names.remove(&name);
        }
        if let Some(owner) = &reference.owner {
            self.statics
                .entry(owner.clone())
                .or_default()
                .insert(name, written);
            return;
        }
        if let Some(cell) = &reference.scope_cell {
            cell.borrow_mut().insert(name, written);
            return;
        }
        match reference.scope {
            Scope::Global => {
                self.write_shared_global(&name, &written);
                self.write_the_global(&name, written);
            }
            Scope::Local(depth) => {
                if let Some(scope) = self.scopes.get(depth) {
                    scope.borrow_mut().insert(name, written);
                }
            }
        }
    }

    /// Write a value into a pseudo-array sibling variable (`<ref><suffix>`) in
    /// the same scope as `value`, as v1 `RegExMatch` does for subpatterns.
    pub(crate) fn write_reference_suffix(&mut self, value: &Value, suffix: &str, written: Value) {
        let Value::Reference(reference) = value else {
            return;
        };
        let written = self.the_value_kept_by_a_variable(written);
        let reference = self.the_variable_of_the_reference(reference);
        if reference.name.is_empty() {
            return;
        }
        let name = the_key_of(&format!("{}{}", reference.name, suffix));
        if let Some(cell) = &reference.scope_cell {
            cell.borrow_mut().insert(name, written);
            return;
        }
        match reference.scope {
            Scope::Global => {
                self.write_shared_global(&name, &written);
                self.write_the_global(&name, written);
            }
            Scope::Local(depth) => {
                if let Some(scope) = self.scopes.get(depth) {
                    scope.borrow_mut().insert(name, written);
                }
            }
        }
    }

    /// The alias a static of the function that runs is, when its slot holds
    /// one. The name is the key of the static, in lower case.
    ///
    /// The slot is read by its reference: the value of the static is not
    /// cloned unless it is an alias.
    pub(super) fn the_alias_of_the_static(&self, name: &str) -> Option<Reference> {
        let frame = self.frames.last()?;
        let held = self.statics.get(&frame.static_key)?;
        match held.get(name) {
            Some(Value::Reference(reference)) if !reference.name.is_empty() && reference.alias => {
                Some((**reference).clone())
            }
            _ => None,
        }
    }

    /// The alias the variable a reference names is, when its slot holds one.
    pub(super) fn the_alias_at(&self, reference: &Reference) -> Option<Reference> {
        match self.read_the_variable(reference) {
            Some(Value::Reference(inner)) if inner.alias => Some(*inner),
            _ => None,
        }
    }

    /// Whether making a variable an alias of the variable the reference
    /// names would close a ring of aliases.
    ///
    /// The `Alias(a, b)` of the AHK_H and then the `Alias(b, a)` would make
    /// each of the two read the other for ever. The ring is closed when the
    /// reference names the variable itself, or when the chain of the aliases
    /// behind the reference comes back to it.
    pub(crate) fn the_alias_would_be_a_ring(&self, of: &Reference, target: &Reference) -> bool {
        let is_the_variable = |reached: &Reference| {
            reached.name.eq_ignore_ascii_case(&of.name)
                && reached.owner == of.owner
                && match (&reached.scope_cell, &of.scope_cell) {
                    (Some(a), Some(b)) => SharedCell::ptr_eq(a, b),
                    (None, None) => reached.scope == of.scope,
                    _ => false,
                }
        };
        let mut reached = target.clone();
        for _ in 0..=Self::MAX_ALIAS_DEPTH {
            if is_the_variable(&reached) {
                return true;
            }
            match self.read_the_variable(&reached) {
                Some(Value::Reference(inner)) if inner.alias => reached = *inner,
                _ => return false,
            }
        }
        // A chain longer than the limit is not walked to its end: no read
        // gets through it, and it is taken for a ring.
        true
    }

    /// The scope of a reference that is kept after the call that made it:
    /// the handle of `GetVar` and the alias of the `Alias`, of the AHK_H.
    ///
    /// A reference of a call (`&x`, a parameter that is an alias) is made in
    /// the frame of the caller and read in the frame of the callee, so the
    /// depth of its scope is the one the caller saw. A handle and an alias
    /// are kept after the frame that made them returned. A closure pushes
    /// the scopes it captured above the scope of its own call, and those
    /// are the tables of the function that made the closure: the same table
    /// is on the stack twice while the closure runs, and the upper place
    /// goes away with the call. So the kept reference names the lowest place
    /// of the table.
    ///
    /// `None` when the table is not the scope of a frame that is on the
    /// stack: the only places it has are the ones the calls of closures
    /// pushed, the function that owns the table has returned, and its place
    /// changes with every call of the closure. Nothing can be kept of a
    /// variable there.
    pub(crate) fn the_kept_scope_of(&self, reference: &Reference) -> Option<Scope> {
        // A static of a function is read in the table of the function, and
        // not by the depth of a scope.
        if reference.owner.is_some() {
            return Some(reference.scope);
        }
        let Scope::Local(depth) = reference.scope else {
            return Some(reference.scope);
        };
        let wanted = self.scopes.get(depth)?;
        let lowest = self
            .scopes
            .iter()
            .position(|scope| SharedCell::ptr_eq(scope, wanted))
            .unwrap_or(depth);
        // A table keeps its place only as the scope of a frame that is on
        // the stack: the frames below that frame cannot return before it
        // does. A table that a call of a closure pushed is at another place
        // with every call, and a table that no frame owns -- the scope of
        // the initialiser of an instance -- goes away with the expression.
        let owned = self
            .frames
            .iter()
            .any(|frame| frame.own_scope == Some(lowest));
        if !owned {
            return None;
        }
        Some(Scope::Local(lowest))
    }

    /// Whether a variable that is made an alias would live longer than the
    /// variable it names.
    ///
    /// An alias is kept as long as the variable that is one lives, and it
    /// names the other by its place in the stack of the scopes. So the alias
    /// may not outlive the variable it names: a global, a static and a local
    /// of an outer function are not made aliases of a local of an inner one.
    pub(crate) fn the_alias_outlives_the_variable(
        &self,
        the_alias: &Reference,
        target: &Reference,
    ) -> bool {
        // A static is read in the table of its function and a global in the
        // scope of the script: neither goes away with a frame.
        let target_is_a_local = matches!(target.scope, Scope::Local(_))
            && target.owner.is_none()
            && !self.is_declared_static(&the_key_of(&target.name));
        if !target_is_a_local {
            return false;
        }
        let the_alias_lives_long = matches!(the_alias.scope, Scope::Global)
            || self.is_declared_static(&the_key_of(&the_alias.name));
        the_alias_lives_long
            || matches!((the_alias.scope, target.scope), (Scope::Local(of), Scope::Local(named)) if named > of)
    }

    /// The reference of the variable a name names, for a name the script
    /// gives as a text: the `GetVar("var")` of the AHK_H.
    ///
    /// The scope is the one a write of the name goes to.
    pub(crate) fn the_reference_of_a_variable(&self, name: &str) -> Reference {
        let scope = self.the_scope_of(name);
        Reference {
            name: name.to_string(),
            scope,
            alias: false,
            owner: self.the_owner_of_the_static(name),
            scope_cell: self.scope_cell_of(scope),
            prop_ref: None,
        }
    }

    /// Make the variable of the name an alias of the variable the reference
    /// names: the `Alias` of the AHK_H.
    ///
    /// From then on the variable holds the reference of the other, the way a
    /// parameter written `&x` holds the reference of the variable of the
    /// caller: a read of the name reads the other variable, and a write of
    /// the name writes there. The alias is written where a read of the name
    /// finds the name -- the scope of the call, the statics of the function
    /// that runs, a scope around a closure that has it, or the scope of the
    /// script -- and a name that is nowhere yet is made where a write of it
    /// makes it. A name that is an alias already is pointed at the other
    /// variable: the alias is replaced, and the variable it named is not
    /// written.
    pub(crate) fn the_variable_is_made_an_alias(&mut self, name: &str, target: Reference) {
        let key = the_key_of(name);
        let alias = Value::Reference(Box::new(Reference {
            alias: true,
            ..target
        }));
        // From here on the reads and the writes of the scope of the script
        // and of the statics ask whether the variable they found is an
        // alias.
        self.an_alias_was_made = true;
        if let Some(scope) = self.scopes.last() {
            let mut map = scope.borrow_mut();
            if let Some(slot) = map.get_mut(key.as_str()) {
                *slot = alias;
                return;
            }
        }
        // A static variable belongs to the function that declares it, and it
        // is written in the table of the function.
        if self.is_declared_static(&key) {
            self.the_statics_of_the_frame().insert(key.to_string(), alias);
            return;
        }
        // A name that a lexical scope around the closure has is shared with
        // it, unless the function declares it local or takes it as a
        // parameter.
        let enclosing = self.the_enclosing_scope_count();
        if self.the_scopes_around_are_shared()
            && enclosing > 0
            && !self.is_declared_local(&key)
            && !self.the_frame_takes_the_name(&key)
        {
            for scope in self.scopes.iter().rev().skip(1).take(enclosing) {
                let mut map = scope.borrow_mut();
                if let Some(slot) = map.get_mut(key.as_str()) {
                    *slot = alias;
                    return;
                }
            }
        }
        // The scope of the script. The alias itself goes straight into the
        // table: `write_the_global` follows an alias, and this is the one
        // write that must not. The shared table of the threads holds values
        // and not aliases.
        if self.scopes.is_empty() || self.lives_in_the_script(&key) {
            self.write_shared_global(&key, &Value::Unset);
            self.variables.insert(key.to_string(), alias);
            return;
        }
        // A name that is nowhere yet is a local of the function that runs.
        if let Some(scope) = self.scopes.last() {
            scope.borrow_mut().insert(key.as_str(), alias);
        }
    }

    pub(crate) fn the_alias_of_a_variable_is_removed(&mut self, name: &str) {
        let key = the_key_of(name);
        if let Some(scope) = self.scopes.last() {
            let mut map = scope.borrow_mut();
            if matches!(map.get(key.as_str()), Some(Value::Reference(r)) if r.alias) {
                map.insert(key.as_str(), Value::Text("".into()));
                return;
            }
        }
        if self.is_declared_static(&key) {
            let statics = self.the_statics_of_the_frame();
            if matches!(statics.get(key.as_str()), Some(Value::Reference(r)) if r.alias) {
                statics.insert(key.to_string(), Value::Text("".into()));
                return;
            }
        }
        let enclosing = self.the_enclosing_scope_count();
        if self.the_scopes_around_are_shared()
            && enclosing > 0
            && !self.is_declared_local(&key)
            && !self.the_frame_takes_the_name(&key)
        {
            for scope in self.scopes.iter().rev().skip(1).take(enclosing) {
                let mut map = scope.borrow_mut();
                if matches!(map.get(key.as_str()), Some(Value::Reference(r)) if r.alias) {
                    map.insert(key.as_str(), Value::Text("".into()));
                    return;
                }
            }
        }
        if matches!(self.variables.get(&*key), Some(Value::Reference(r)) if r.alias) {
            self.variables.insert(key.to_string(), Value::Text("".into()));
        }
    }

    /// Take the value of the variable a reference points at away.
    ///
    /// The variable is left without a value: the enumeration of a place that
    /// has no value of its own writes nothing into it.
    pub(crate) fn unset_reference(&mut self, value: &Value) {
        let Value::Reference(reference) = value else {
            return;
        };
        let reference = self.the_variable_of_the_reference(reference);
        if reference.name.is_empty() {
            // The reference that points at no variable has nothing to
            // take away.
            return;
        }
        let name = the_key_of(&reference.name);
        self.unset_variable_names.insert(name.clone());
        if let Some(owner) = &reference.owner {
            if let Some(held) = self.statics.get_mut(owner) {
                held.remove(name.as_str());
            }
            return;
        }
        if let Some(cell) = &reference.scope_cell {
            cell.borrow_mut().remove(name.as_str());
            return;
        }
        match reference.scope {
            Scope::Global => {
                self.write_shared_global(&name, &Value::Unset);
                self.variables.remove(name.as_str());
            }
            Scope::Local(depth) => {
                if let Some(scope) = self.scopes.get(depth) {
                    scope.borrow_mut().remove(name.as_str());
                }
            }
        }
    }

    /// The number of the scope of a variable, for the tables that are keyed
    /// by the variable and not by the value of it.
    pub(super) fn the_scope_number(scope: Scope) -> usize {
        match scope {
            Scope::Global => 0,
            Scope::Local(depth) => depth.saturating_add(1),
        }
    }

    /// The scope of a number of the scope of a variable.
    ///
    /// The number of a scope is the place of it: the global scope is zero,
    /// and the local scope of the first place is one.
    pub(super) fn the_scope_of_the_number(number: usize) -> Scope {
        match number {
            0 => Scope::Global,
            other => Scope::Local(other.saturating_sub(1)),
        }
    }

    /// The capacity of the string of a variable.
    ///
    /// The capacity is the number of the characters the buffer of the
    /// string holds besides the terminator. Measured on the binary of
    /// v2.0.19: the capacity of a variable is the one that
    /// `VarSetStrCapacity` gave it, and a variable that was never asked
    /// for one answers the size class of the text it holds -- 3 for up to
    /// three characters, 7 up to seven, 63 up to sixty-three, and the
    /// length of the text itself after that. The size classes are the
    /// allocator of the binary, and a script that reads one is reading the
    /// machine; the tree keeps the classes and not the addresses.
    pub(crate) fn string_capacity(&self, reference: &Reference) -> i64 {
        let reference = self.the_variable_of_the_reference(reference);
        let key = Self::the_variable_memory_key(&reference);
        if let Some(capacity) = self.string_capacities.get(&key) {
            return *capacity;
        }
        match self.read_reference(&reference) {
            Some(Value::Text(text)) => the_capacity_of_a_text(&text),
            Some(_) => 0,
            None => 0,
        }
    }

    /// Keep the capacity of the string of a variable.
    pub(crate) fn set_string_capacity(&mut self, reference: &Reference, capacity: i64) {
        let reference = self.the_variable_of_the_reference(reference);
        let key = Self::the_variable_memory_key(&reference);
        self.string_capacities.insert(key, capacity);
    }

    /// The byte capacity of a text of the v1 (the terminator included).
    ///
    /// The numbers are the ones of `Var::AssignString` of the source of the
    /// v1.1.37.02 (`var.cpp`): a short text lives in the SimpleHeap with
    /// the classes of 8, 16 and 128 bytes, and a longer one comes from the
    /// heap with the margins of the source.
    pub(super) fn the_byte_capacity_of_a_text_of_the_v1(units: usize) -> u64 {
        if units == 0 {
            return 0;
        }
        let space = (units as u64).saturating_add(1).saturating_mul(2);
        if space <= 128 {
            if space <= 8 {
                8
            } else if space <= 16 {
                16
            } else {
                128
            }
        } else {
            Self::the_heap_byte_capacity_of_the_v1(space, false)
        }
    }

    /// The byte capacity of an allocation from the heap of the v1.
    ///
    /// With `exact` the size is the space that is needed (`aExactSize` of
    /// `Var::AssignString`); without it the margins of the source are
    /// added.
    pub(super) fn the_heap_byte_capacity_of_the_v1(space: u64, exact: bool) -> u64 {
        if exact {
            return space;
        }
        let mut size = space;
        if size < 32 {
            size = 32;
        } else if size < 520 {
            size = 520;
        } else if size < 327_680 {
            size = (size as f64 * 1.1) as u64;
        } else if size < 3_276_800 {
            size += 32_768;
        } else if size < 13_107_200 {
            size += size / 100;
        } else {
            size += 131_072;
        }
        size
    }

    /// The byte capacity of a variable of the v1 (the terminator included).
    pub(super) fn the_byte_capacity_of_the_key_of_the_v1(&self, key: &VariableMemoryKey) -> u64 {
        if let Some(buffer) = self.variable_memory.borrow().get(key) {
            // The block holds the bytes of the `ByteCapacity` of the v1:
            // the characters and the two bytes of the terminator.
            let bytes = buffer.borrow().len();
            if bytes > 0 {
                return bytes as u64;
            }
        }
        if let Some(capacity) = self.string_capacities.get(key)
            && *capacity > 0
        {
            return (*capacity as u64).saturating_add(2);
        }
        let reference = self.reference_from_memory_key(key);
        match self.read_reference(&reference) {
            Some(Value::Text(text)) => {
                Self::the_byte_capacity_of_a_text_of_the_v1(text.encode_utf16().count())
            }
            _ => 0,
        }
    }

    /// The script capacity of a variable of the v1, in bytes.
    ///
    /// Measured on the binary of v1.1.37.02: the answer of the
    /// `VarSetCapacity(var)` is the `ByteCapacity` of the variable less the
    /// terminator, and it is zero when the variable has no memory.
    pub(crate) fn the_capacity_of_a_variable_of_the_v1(&self, reference: &Reference) -> i64 {
        let reference = self.the_variable_of_the_reference(reference);
        let key = Self::the_variable_memory_key(&reference);
        let byte_capacity = self.the_byte_capacity_of_the_key_of_the_v1(&key);
        if byte_capacity >= 2 {
            (byte_capacity - 2) as i64
        } else {
            0
        }
    }

    /// Clear the first character of the capacity buffer of a variable.
    pub(super) fn clear_the_first_character_of_the_buffer_of_a_variable_of_the_v1(
        &self,
        key: &VariableMemoryKey,
    ) {
        if let Some(cell) = self.variable_memory.borrow().get(key) {
            let mut block = cell.borrow_mut();
            if block.len() >= 2 {
                block[0] = 0;
                block[1] = 0;
            }
        }
    }

    /// `VarSetCapacity(var, n [, fill])` of the v1, without the `-1`.
    ///
    /// Measured on the binary of v1.1.37.02 and read in its source
    /// (`script2.cpp`, `BIF_VarSetCapacity`; `var.cpp`, `Var::AssignString`,
    /// `Var::Free`, `Var::SetCapacity`):
    ///
    /// - the request is in bytes, the number of the characters is half of it
    ///   rounded up, and the terminator takes one character;
    /// - a variable that fits the request keeps the capacity it had, and the
    ///   fill writes the whole capacity of it;
    /// - a capacity that is not asked for leaves the memory of the variable
    ///   as it is; the `0` frees the memory from the heap and keeps the
    ///   memory of the SimpleHeap, blanking the contents;
    /// - a missing second parameter (`VarSetCapacity(v, , b)`) fills the
    ///   capacity that the variable has;
    /// - the unsigned wrap of the `-2` and of the `-3` asks for zero bytes,
    ///   blanks the contents and answers the capacity; the other negatives
    ///   are the "Out of memory." of the source.
    pub(crate) fn set_the_capacity_of_a_variable_of_the_v1(
        &mut self,
        reference: &Reference,
        requested: u64,
        missing: bool,
        fill: Option<u8>,
        line: u32,
    ) -> Result<i64, RuntimeError> {
        // The tree cannot hold the memory of a variable of the machine that
        // is out of its address space, and the binary fails the allocation
        // of a request that large too.
        const THE_LIMIT_OF_AN_ALLOCATION: u64 = 1 << 30;
        let reference = self.the_variable_of_the_reference(reference);
        let key = Self::the_variable_memory_key(&reference);
        let current = self.the_byte_capacity_of_the_key_of_the_v1(&key);
        let heap = self.heap_allocated_variables.contains(&key);
        let requested = if missing && requested == 0 {
            current.saturating_sub(2)
        } else {
            requested
        };
        if requested == 0 {
            // The `Var::Free` of the source: the SimpleHeap memory is kept
            // and only its contents are blanked; the memory from the heap is
            // freed.
            if heap {
                self.variable_memory.borrow_mut().remove(&key);
                self.owned_memory.borrow_mut().remove(&key);
                self.string_capacities.insert(key, 0);
                self.write_reference(
                    &Value::Reference(Box::new(reference)),
                    Value::Text("".into()),
                );
                return Ok(0);
            }
            if current < 2 {
                self.string_capacities.insert(key, 0);
                self.write_reference(
                    &Value::Reference(Box::new(reference)),
                    Value::Text("".into()),
                );
                return Ok(0);
            }
            let script_capacity = (current - 2) as i64;
            self.string_capacities.insert(key.clone(), script_capacity);
            self.the_capacity_buffer(&reference, script_capacity + 2, None);
            self.clear_the_first_character_of_the_buffer_of_a_variable_of_the_v1(&key);
            self.write_reference(
                &Value::Reference(Box::new(reference)),
                Value::Text("".into()),
            );
            return Ok(script_capacity);
        }
        // The unsigned wrap is the one of the source: the `-2` and the `-3`
        // ask for zero bytes and reach the branch above the allocation.
        let a_length = (requested >> 1).wrapping_add(requested & 1);
        let space_chars = a_length.wrapping_add(1);
        let space_bytes = space_chars.wrapping_mul(2);
        let byte_capacity;
        if space_bytes > current {
            if !heap && space_bytes <= 128 {
                byte_capacity = if space_bytes <= 8 { 8 } else { space_bytes };
            } else {
                if (space_bytes as i64) < 0 || space_bytes > THE_LIMIT_OF_AN_ALLOCATION {
                    return Err(RuntimeError {
                        message: "Out of memory.".to_string(),
                        line,
                    });
                }
                self.heap_allocated_variables.insert(key.clone());
                byte_capacity = space_bytes;
            }
        } else {
            byte_capacity = current;
        }
        if byte_capacity < 2 {
            return Err(RuntimeError {
                message: "Out of memory.".to_string(),
                line,
            });
        }
        let script_capacity = (byte_capacity - 2) as i64;
        self.string_capacities.insert(key.clone(), script_capacity);
        // The block holds the script capacity and the two bytes of the
        // terminator, and the fill writes only the script capacity.
        self.the_capacity_buffer(&reference, script_capacity + 2, fill);
        if fill.is_some()
            && let Some(cell) = self.variable_memory.borrow().get(&key)
        {
            let mut block = cell.borrow_mut();
            let len = block.len();
            if len >= 2 {
                block[len - 2] = 0;
                block[len - 1] = 0;
            }
        }
        let text = if let Some(byte) = fill {
            if byte != 0 {
                let block = self
                    .variable_memory
                    .borrow()
                    .get(&key)
                    .map(|cell| cell.borrow().clone())
                    .unwrap_or_default();
                let want = (script_capacity as usize).min(block.len());
                crate::dll::decode(&block[..want], crate::dll::NativeType::WStr)
            } else {
                String::new()
            }
        } else {
            self.clear_the_first_character_of_the_buffer_of_a_variable_of_the_v1(&key);
            String::new()
        };
        self.write_reference(
            &Value::Reference(Box::new(reference)),
            Value::Text(text.into()),
        );
        Ok(script_capacity)
    }

    /// The capacity of a variable of the v1 after an assignment.
    ///
    /// Measured on the binary of v1.1.37.02 and read in its source
    /// (`var.cpp`, `Var::AssignString`): the assignment of a text grows the
    /// memory of the variable when the text does not fit and never shrinks
    /// it; an empty text frees only a memory from the heap that is larger
    /// than 4096 bytes and keeps the capacity of the others; the assignment
    /// of a number leaves the memory as it is until the text of it is read.
    pub(super) fn the_capacity_of_a_variable_is_updated_by_an_assignment_of_the_v1(
        &mut self,
        key: &VariableMemoryKey,
        value: &Value,
    ) {
        let Value::Text(text) = value else {
            return;
        };
        let current = self.the_byte_capacity_of_the_key_of_the_v1(key);
        let heap = self.heap_allocated_variables.contains(key);
        let units = text.encode_utf16().count();
        if units == 0 {
            if heap && current > 4096 {
                self.variable_memory.borrow_mut().remove(key);
                self.owned_memory.borrow_mut().remove(key);
                self.string_capacities.insert(key.clone(), 0);
            } else if current >= 2 {
                self.string_capacities
                    .insert(key.clone(), (current - 2) as i64);
            }
            return;
        }
        let space_bytes = (units as u64).saturating_add(1).saturating_mul(2);
        let mut byte_capacity = current;
        if space_bytes > current {
            if !heap && space_bytes <= 128 {
                byte_capacity = if space_bytes <= 8 {
                    8
                } else if space_bytes <= 16 {
                    16
                } else {
                    128
                };
            } else {
                self.heap_allocated_variables.insert(key.clone());
                byte_capacity = Self::the_heap_byte_capacity_of_the_v1(space_bytes, false);
            }
        }
        if byte_capacity >= 2 {
            let script_capacity = (byte_capacity - 2) as i64;
            self.string_capacities.insert(key.clone(), script_capacity);
            if let Some(cell) = self.variable_memory.borrow().get(key) {
                let mut block = cell.borrow_mut();
                let want = script_capacity as usize + 2;
                if block.len() != want {
                    let mut rebuilt = vec![0u8; want.saturating_add(64)];
                    rebuilt.truncate(want);
                    *block = rebuilt;
                }
            }
        }
    }

    /// Forget the capacities of the variables of the scopes that have ended.
    ///
    /// A local variable lives as long as the call it belongs to: the
    /// capacity of it goes away with the call, so that a second call of the
    /// same function does not find the capacity of the first one.
    pub(super) fn forget_the_capacities_beyond_the_stack(&mut self) {
        if self.string_capacities.is_empty()
            && self.heap_allocated_variables.is_empty()
            && self.variable_memory.borrow().is_empty()
            && self.owned_memory.borrow().is_empty()
        {
            return;
        }
        let deepest = if self.scopes.is_empty() {
            0
        } else {
            Self::the_scope_number(Scope::Local(self.scopes.len() - 1))
        };
        if !self.string_capacities.is_empty() {
            self.string_capacities.retain(|key, _| match key {
                VariableMemoryKey::Scope(scope, _) => *scope <= deepest,
                VariableMemoryKey::Static(_, _) => true,
            });
        }
        if !self.heap_allocated_variables.is_empty() {
            self.heap_allocated_variables.retain(|key| match key {
                VariableMemoryKey::Scope(scope, _) => *scope <= deepest,
                VariableMemoryKey::Static(_, _) => true,
            });
        }
        if !self.variable_memory.borrow().is_empty() {
            self.variable_memory.borrow_mut().retain(|key, _| match key {
                VariableMemoryKey::Scope(scope, _) => *scope <= deepest,
                VariableMemoryKey::Static(_, _) => true,
            });
        }
        if !self.owned_memory.borrow().is_empty() {
            self.owned_memory.borrow_mut().retain(|key, _| match key {
                VariableMemoryKey::Scope(scope, _) => *scope <= deepest,
                VariableMemoryKey::Static(_, _) => true,
            });
        }
    }

    /// The key of the memory of a variable: static owner + name when static,
    /// or scope number + name otherwise.
    pub(super) fn the_variable_memory_key(reference: &Reference) -> VariableMemoryKey {
        if let Some(owner) = &reference.owner {
            VariableMemoryKey::Static(owner.clone(), the_key_of(&reference.name))
        } else {
            VariableMemoryKey::Scope(
                Self::the_scope_number(reference.scope),
                the_key_of(&reference.name),
            )
        }
    }

    /// Reconstruct a `Reference` pointing to the variable named by a memory key.
    pub(super) fn reference_from_memory_key(&self, key: &VariableMemoryKey) -> Reference {
        match key {
            VariableMemoryKey::Scope(scope, name) => {
                let scope = Self::the_scope_of_the_number(*scope);
                Reference {
                    name: name.clone(),
                    scope,
                    alias: false,
                    owner: None,
                    scope_cell: self.scope_cell_of(scope),
                    prop_ref: None,
                }
            }
            VariableMemoryKey::Static(owner, name) => Reference {
                name: name.clone(),
                scope: Scope::Global,
                alias: false,
                owner: Some(owner.clone()),
                scope_cell: None,
                prop_ref: None,
            },
        }
    }

    /// The room of the buffer of a variable, in bytes.
    ///
    /// The `VarSetCapacity(var, n)` of the v1 gives the variable a buffer of
    /// n bytes, and the buffer is the room that the machine writes into when
    /// a native call takes the variable.
    pub(crate) fn the_room_of_the_buffer_of_a_variable(&self, reference: &Reference) -> usize {
        let reference = self.the_variable_of_the_reference(reference);
        let key = Self::the_variable_memory_key(&reference);
        self.variable_memory
            .borrow()
            .get(&key)
            .map(|buffer| buffer.borrow().len().saturating_sub(2))
            .unwrap_or(0)
    }

    /// The capacity buffer of a variable, allocated or freed.
    ///
    /// The `VarSetCapacity(var, n, fill)` of the v1 allocates n real bytes
    /// and fills them; a negative n frees the buffer. The answer is the
    /// address of the buffer, or zero when it was freed.
    pub(crate) fn the_capacity_buffer(
        &mut self,
        reference: &Reference,
        capacity: i64,
        fill: Option<u8>,
    ) -> i64 {
        // The variable that is an alias is the variable of the caller: the
        // `VarSetCapacity(PointF, 8, 0)` of a function whose parameter is
        // `ByRef PointF` gives the memory to the variable of the caller.
        let reference = self.the_variable_of_the_reference(reference);
        let key = Self::the_variable_memory_key(&reference);
        // The capacity of the variable takes the place of the memory that
        // its address made: the v1 gives the variable a new buffer, and
        // the address that named the old one is not the address of the
        // variable any more.
        self.owned_memory.borrow_mut().remove(&key);
        if capacity <= 0 {
            self.variable_memory.borrow_mut().remove(&key);
            return 0;
        }
        // Reserve 64 zero-initialized guard bytes past `capacity` (keeping
        // `len == capacity` for reporting): matches AHK v1's guarantee of a
        // trailing internal NUL terminator beyond RequestedCapacity and
        // absorbs minor WinAPI struct growth (e.g. Win11 PROCESS_MEMORY_COUNTERS_EX2
        // writing 96 bytes into an 80-byte buffer) without heap corruption.
        let cap = capacity as usize;
        let fill_byte = fill.unwrap_or(0);
        let make_block = || {
            let mut v = vec![0u8; cap.saturating_add(64)];
            v[..cap].fill(fill_byte);
            v.truncate(cap);
            v
        };
        let mut memory = self.variable_memory.borrow_mut();
        let buffer = memory
            .entry(key)
            .or_insert_with(|| SharedCell::new(make_block()));
        let mut block = buffer.borrow_mut();
        if block.len() != cap || block.capacity() < cap.saturating_add(64) {
            *block = make_block();
        } else if let Some(byte) = fill {
            block[..cap].fill(byte);
        }
        drop(block);
        buffer.borrow().as_ptr() as i64
    }

    /// Return the full raw byte buffer (from offset 0) backing a variable, if any.
    pub(crate) fn the_bytes_of_variable_memory(&self, reference: &Reference) -> Option<Vec<u8>> {
        let reference = self.the_variable_of_the_reference(reference);
        let key = Self::the_variable_memory_key(&reference);
        self.variable_memory
            .borrow()
            .get(&key)
            .map(|buffer| buffer.borrow().clone())
            .or_else(|| {
                self.owned_memory
                    .borrow()
                    .get(&key)
                    .map(|buffer| buffer.borrow().clone())
            })
    }

    /// The text of a variable that has a capacity buffer is written into
    /// the buffer.
    ///
    /// Measured on the binary of v1.1.37.02: the
    /// `VarSetCapacity(si, 24, 0), si := Chr(1)` leaves the first two
    /// bytes of the buffer at one and zero, and `&si` is the address of
    /// that buffer -- the `GdiplusStartup` of a script of the v1 reads
    /// the version of the structure from it. The buffer keeps its size,
    /// and the text that is longer than it does not fit.
    pub(super) fn the_text_is_written_into_the_buffer(&mut self, name: &str, value: &Value) {
        if !self.dialect.is_the_v1() {
            return;
        }
        let key = if let Some(owner) = self.the_owner_of_the_static(name) {
            VariableMemoryKey::Static(owner, the_key_of(name))
        } else {
            VariableMemoryKey::Scope(
                Self::the_scope_number(self.the_scope_of(name)),
                the_key_of(name),
            )
        };
        self.the_capacity_of_a_variable_is_updated_by_an_assignment_of_the_v1(&key, value);
        let text = value.to_text();
        // The memory that the address of the variable made grows with the
        // text: the v1 gives the variable a string that grows.
        {
            let mut memory = self.owned_memory.borrow_mut();
            if let Some(buffer) = memory.get_mut(&key) {
                let mut bytes = Vec::new();
                for unit in text.encode_utf16() {
                    bytes.extend_from_slice(&unit.to_le_bytes());
                }
                bytes.extend_from_slice(&[0, 0]);
                let mut block = buffer.borrow_mut();
                if bytes.len() > block.len() {
                    *block = bytes;
                } else {
                    block[..bytes.len()].copy_from_slice(&bytes);
                }
                return;
            }
        }
        let mut memory = self.variable_memory.borrow_mut();
        let Some(buffer) = memory.get_mut(&key) else {
            return;
        };
        let mut block = buffer.borrow_mut();
        let mut offset = 0;
        let character_room = block.len().saturating_sub(2);
        for unit in text.encode_utf16() {
            if offset + 2 > character_room {
                break;
            }
            let bytes = unit.to_le_bytes();
            block[offset] = bytes[0];
            block[offset + 1] = bytes[1];
            offset += 2;
        }
        // The text of a variable of the v1 ends at a zero character, and
        // what is left of the buffer keeps what it had.
        if offset + 2 <= block.len() {
            block[offset] = 0;
            block[offset + 1] = 0;
        }
    }

    /// The address of the memory of a variable, for the `&var` of the v1
    /// and the target of a `NumPut`/`NumGet`.
    ///
    /// A variable whose capacity was asked for answers the address of its
    /// capacity buffer; a text answers the address of its UTF-16 buffer;
    /// any other value is held as its text and answers that address.
    pub(crate) fn the_variable_address(&mut self, reference: &Reference) -> i64 {
        // The variable that is an alias is the variable of the caller: the
        // `NumPut(x, PointF, 0, dtype)` of a function whose parameter is
        // `ByRef PointF` writes into the variable of the caller, and the
        // `&PointF` of the same function is the address of the variable of
        // the caller.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // the `CreatePointF(pt, 39, 7, "uint")` of a script of the v1
        // -- a function whose parameter is `ByRef PointF` -- leaves the
        // point of the caller with 39 and 7 in it. The tree wrote the
        // numbers in the parameter of the function, and the point of the
        // caller kept what the memory had: the `UpdateLayeredWindow` of
        // the program moved the window of the picture to the place of that
        // memory, and the background of the program was not seen.
        let reference = self.the_variable_of_the_reference(reference);
        let key = Self::the_variable_memory_key(&reference);
        if let Some(buffer) = self.variable_memory.borrow().get(&key) {
            return buffer.borrow().as_ptr() as i64;
        }
        // A variable holding a `Buffer` object resolves `&var` directly to the
        // buffer's storage pointer and registers it so `the_bytes_at_an_address`
        // (`NumGet`, `StrGet`, `ResPut`, `BinRun`, archives) reads/writes the
        // real buffer bytes rather than the class name text.
        if let Some(value) = self.read_reference(&reference) {
            if let Some(ptr) = crate::classes::buffer::try_ptr_or_size(&value, "ptr") {
                self.remember_a_buffer_at(ptr, value);
                return ptr;
            }
            // Measured on AutoHotkey v1.1.37.02: `&var` on a variable holding an
            // Object returns the object's pointer (matching `Object(var)` without
            // `AddRef`), which `Object(&var)` / `Object(A_EventInfo)` converts back.
            if self.dialect.is_the_v1() && matches!(value, Value::Object(_)) {
                return self.the_pointer_of(&value);
            }
        }
        let text = match self.read_reference(&reference) {
            Some(value) => value.to_text(),
            None => String::new(),
        };
        // The v1 gives the variable a memory of its own when its address
        // is asked for: the address names the variable, and not the text
        // that it holds.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the `&a` and
        // the `&b` of two variables that hold the same text are two
        // addresses, and the machine that writes into the memory of one
        // of them leaves the other with what it had.
        if self.dialect.is_the_v1() {
            if let Some(buffer) = self.owned_memory.borrow().get(&key) {
                return buffer.borrow().as_ptr() as i64;
            }
            return self.the_block_of_the_variable(&key, &text);
        }
        self.the_address_of_a_text(&text)
    }

    /// The block of the memory of a variable, made when its address is
    /// asked for.
    ///
    /// The block holds the content of the variable -- its text, in the
    /// encoding of the v1 -- and it belongs to that variable alone: the
    /// address of it is the address of the variable, and the machine that
    /// writes into it writes into the variable and into nothing else.
    pub(super) fn the_block_of_the_variable(&mut self, key: &VariableMemoryKey, text: &str) -> i64 {
        let mut bytes = Vec::new();
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        // The terminator of the text, and the room that the text of the
        // variable may grow into.
        bytes.extend_from_slice(&[0, 0]);
        bytes.resize(bytes.len() + 64, 0);
        let mut memory = self.owned_memory.borrow_mut();
        let buffer = memory
            .entry(key.clone())
            .or_insert_with(|| SharedCell::new(bytes));
        buffer.borrow().as_ptr() as i64
    }

    /// The bytes that the machine left in the memory of a variable come
    /// back into the variable.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `DllCall("f", "Ptr", &v)` writes into the variable itself -- the
    /// `v` of the script holds the bytes that the callee left there, and
    /// not the value that it had before the call. The length of the
    /// variable does not change: the binary keeps the length of the
    /// string and changes the bytes of it.
    pub(crate) fn the_variable_at_an_address_is_read_back(&mut self, address: i64) {
        let Some((key, _)) = self.the_key_and_the_place_at_an_address(address) else {
            return;
        };
        let reference = self.reference_from_memory_key(&key);
        let length = self
            .read_reference(&reference)
            .map(|value| value.to_text().chars().count())
            .unwrap_or(0);
        if length == 0 {
            return;
        }
        let reference = self.the_variable_of_the_reference(&reference);
        let resolved_key = Self::the_variable_memory_key(&reference);
        let needed_bytes = length.saturating_mul(2).saturating_add(2);
        let cell = self
            .variable_memory
            .borrow()
            .get(&resolved_key)
            .cloned()
            .or_else(|| self.owned_memory.borrow().get(&resolved_key).cloned());
        let Some(buffer) = cell else {
            return;
        };
        let text = {
            let block = buffer.borrow();
            let bytes = &block[..needed_bytes.min(block.len())];
            crate::dll::decode(bytes, crate::dll::NativeType::WStr)
        };
        let text: String = text.chars().take(length).collect();
        self.write_reference(&Value::Reference(Box::new(reference)), Value::Text(text.into()));
    }

    /// The key of the variable whose memory holds an address, and the
    /// place of the address in the block of it.
    ///
    /// The memory of a variable is the block of its capacity, or the block
    /// that the address of it made. The address may be a place inside the
    /// block: `&buf+4` is four bytes after the start of it.
    pub(super) fn the_key_and_the_place_at_an_address(
        &self,
        address: i64,
    ) -> Option<(VariableMemoryKey, usize)> {
        for memory in [&self.variable_memory, &self.owned_memory] {
            let memory = memory.borrow();
            for (key, buffer) in memory.iter() {
                let block = buffer.borrow();
                let start = block.as_ptr() as i64;
                if address >= start && address < start + block.len() as i64 {
                    return Some((key.clone(), (address - start) as usize));
                }
            }
        }
        None
    }

    /// The block of the memory of a variable that holds an address, and
    /// the place of the address in it.
    ///
    /// A `Struct` of the AHK_H is made over it: the block is shared, so
    /// the structure and the variable read and write the same bytes.
    pub(crate) fn the_variable_memory_at(
        &self,
        address: i64,
    ) -> Option<(SharedCell<Vec<u8>>, usize)> {
        let (key, at) = self.the_key_and_the_place_at_an_address(address)?;
        self.variable_memory
            .borrow()
            .get(&key)
            .cloned()
            .or_else(|| self.owned_memory.borrow().get(&key).cloned())
            .map(|cell| (cell, at))
    }

    /// The buffer a `Struct` of the AHK_H is made of over the memory of a
    /// variable, and the place of the address in it.
    pub(crate) fn the_variable_buffer_at(&mut self, address: i64) -> Option<(Value, usize)> {
        let (cell, at) = self.the_variable_memory_at(address)?;
        let id = cell.identity();
        let mut buffers = self.variable_buffers.borrow_mut();
        if let Some((_, buffer)) = buffers.get(&id) {
            return Some((buffer.clone(), at));
        }
        let buffer = crate::classes::buffer::of_a_cell(cell.clone());
        buffers.insert(id, (cell, buffer.clone()));
        Some((buffer, at))
    }

    /// The bytes of the memory of the script at an address.
    ///
    /// The memory of a variable with a capacity is the block of it, and the
    /// answer starts at the place of the address in the block. The memory
    /// of a text is the block of the text, in UTF-16, and the memory of a
    /// buffer is the block of it.
    ///
    /// The answer is `None` when the address is not one of the tree: it is
    /// the memory of the machine, and the desktop is asked for it.
    pub(crate) fn the_bytes_at_an_address(&self, address: i64) -> Option<Vec<u8>> {
        if let Some((key, at)) = self.the_key_and_the_place_at_an_address(address) {
            if let Some(buffer) = self.variable_memory.borrow().get(&key) {
                return Some(buffer.borrow()[at..].to_vec());
            }
            if let Some(buffer) = self.owned_memory.borrow().get(&key) {
                return Some(buffer.borrow()[at..].to_vec());
            }
            return None;
        }
        // The block of a text is a block of units of two bytes. An address
        // inside it answers the bytes from that place on, the way one inside
        // the memory of a variable does: the `StrGet` of the v1 reads raw
        // memory, and an interior address that fell through to the machine
        // ran past the end of the block. Measured with `StrGet(&"AB" + 2)`
        // under the h1, which used to kill the runner.
        let buffers = self.string_buffers.borrow();
        for block in buffers.iter().flatten() {
            let start = block.as_ptr() as i64;
            let size = block.len() as i64 * 2;
            if address >= start && address - start < size {
                let mut bytes = Vec::with_capacity(size as usize);
                for unit in block.iter() {
                    bytes.extend_from_slice(&unit.to_le_bytes());
                }
                return Some(bytes[(address - start) as usize..].to_vec());
            }
        }
        // A buffer whose address the script holds: the block a `SetCapacity`
        // of a pointer of a `Struct` made, or a `Buffer` whose `Ptr` was
        // asked for. An address inside it answers the bytes from that place
        // on, the way one inside the memory of a variable does.
        if let Some((buffer, at)) = self.the_buffer_at_an_address(address) {
            return crate::classes::buffer::raw_bytes_from(&buffer, at, 0).ok();
        }
        None
    }

    /// Zero-allocation bounded read of up to `dst.len()` bytes at `address` inside
    /// script-managed memory. Returns `Some(written)` when `address` falls inside
    /// `variable_memory`, `owned_memory`, `string_buffers`, or a `Buffer`/`Struct` mirror.
    pub(crate) fn read_bytes_at_an_address(&self, address: i64, dst: &mut [u8]) -> Option<usize> {
        let max_len = dst.len();
        for memory in [&self.variable_memory, &self.owned_memory] {
            let memory = memory.borrow();
            for buffer in memory.values() {
                let block = buffer.borrow();
                let start = block.as_ptr() as i64;
                if address >= start && address < start + block.len() as i64 {
                    let at = (address - start) as usize;
                    let end = at.saturating_add(max_len).min(block.len());
                    let n = end - at;
                    dst[..n].copy_from_slice(&block[at..end]);
                    return Some(n);
                }
            }
        }
        {
            let buffers = self.string_buffers.borrow();
            for block in buffers.iter().flatten() {
                let start = block.as_ptr() as i64;
                let size = block.len() as i64 * 2;
                if address >= start && address - start < size {
                    let at = (address - start) as usize;
                    let end = at.saturating_add(max_len).min(size as usize);
                    return Some(copy_u16_window(block, at, end, dst));
                }
            }
        }
        if let Some((buffer, at)) = self.the_buffer_at_an_address(address) {
            if let Some(cell) = crate::classes::buffer::live_cell(&buffer) {
                let block = cell.borrow();
                let available = block.get(at..).unwrap_or(&[]);
                let n = available.len().min(max_len);
                dst[..n].copy_from_slice(&available[..n]);
                return Some(n);
            }
            let full = crate::classes::buffer::raw_bytes_from(&buffer, at, 0).ok()?;
            let n = full.len().min(max_len);
            dst[..n].copy_from_slice(&full[..n]);
            return Some(n);
        }
        None
    }

    /// Bounded read of up to `max_len` bytes at `address` inside script-managed memory.
    pub(crate) fn the_bytes_at_an_address_bounded(
        &self,
        address: i64,
        max_len: usize,
    ) -> Option<Vec<u8>> {
        for memory in [&self.variable_memory, &self.owned_memory] {
            let memory = memory.borrow();
            for buffer in memory.values() {
                let block = buffer.borrow();
                let start = block.as_ptr() as i64;
                if address >= start && address < start + block.len() as i64 {
                    let at = (address - start) as usize;
                    let end = at.saturating_add(max_len).min(block.len());
                    return Some(block[at..end].to_vec());
                }
            }
        }
        let buffers = self.string_buffers.borrow();
        for block in buffers.iter().flatten() {
            let start = block.as_ptr() as i64;
            let size = block.len() as i64 * 2;
            if address >= start && address - start < size {
                let at = (address - start) as usize;
                let end = at.saturating_add(max_len).min(size as usize);
                return Some(slice_u16_window(block, at, end));
            }
        }
        if let Some((buffer, at)) = self.the_buffer_at_an_address(address) {
            if let Some(cell) = crate::classes::buffer::live_cell(&buffer) {
                let block = cell.borrow();
                let end = at.saturating_add(max_len).min(block.len());
                return Some(block.get(at..end).unwrap_or(&[]).to_vec());
            }
            let mut full = crate::classes::buffer::raw_bytes_from(&buffer, at, 0).ok()?;
            full.truncate(max_len);
            return Some(full);
        }
        None
    }

    /// Bounded C-string read at `address` inside script-managed memory, stopping
    /// cleanly at the first NUL unit (or `max_bytes`) without cloning the tail of
    /// large buffers.
    pub(crate) fn the_cstr_bytes_at_an_address(
        &self,
        address: i64,
        unit_size: usize,
        max_bytes: usize,
    ) -> Option<Vec<u8>> {
        for memory in [&self.variable_memory, &self.owned_memory] {
            let memory = memory.borrow();
            for buffer in memory.values() {
                let block = buffer.borrow();
                let start = block.as_ptr() as i64;
                if address >= start && address < start + block.len() as i64 {
                    let at = (address - start) as usize;
                    let len = cstr_prefix_len(&block[at..], unit_size, max_bytes);
                    return Some(block[at..at + len].to_vec());
                }
            }
        }
        let buffers = self.string_buffers.borrow();
        for block in buffers.iter().flatten() {
            let start = block.as_ptr() as i64;
            let size = block.len() as i64 * 2;
            if address >= start && address - start < size {
                let at = (address - start) as usize;
                let end = at.saturating_add(max_bytes).min(size as usize);
                let window = slice_u16_window(block, at, end);
                let len = cstr_prefix_len(&window, unit_size, max_bytes);
                return Some(window[..len].to_vec());
            }
        }
        if let Some((buffer, at)) = self.the_buffer_at_an_address(address) {
            if let Some(cell) = crate::classes::buffer::live_cell(&buffer) {
                let block = cell.borrow();
                let slice = block.get(at..).unwrap_or(&[]);
                let len = cstr_prefix_len(slice, unit_size, max_bytes);
                return Some(slice[..len].to_vec());
            }
            let full = crate::classes::buffer::raw_bytes_from(&buffer, at, 0).ok()?;
            let len = cstr_prefix_len(&full, unit_size, max_bytes);
            return Some(full[..len].to_vec());
        }
        None
    }

    /// The buffer whose bytes hold an address, and the place of the address
    /// in it.
    ///
    /// The buffers are the ones the machine has the address of -- `Buffer.Ptr`
    /// and the block of a pointer of a `Struct` -- and the ones the runtime
    /// remembers under an address.
    pub(crate) fn the_buffer_at_an_address(&self, address: i64) -> Option<(Value, usize)> {
        if let Some((buffer, distance)) = crate::classes::buffer::the_buffer_at(address, 0) {
            return Some((buffer, distance.max(0) as usize));
        }
        self.buffer_addresses
            .range(..=address)
            .rev()
            .find_map(|(_, buffer)| {
                let base = crate::classes::buffer::ptr_of(buffer, 0).ok()?;
                let size = crate::classes::buffer::size_of(buffer, 0).ok()?;
                (address >= base && address < base.saturating_add(size))
                    .then(|| (buffer.clone(), (address - base) as usize))
            })
    }

    /// Write bytes into the buffer whose bytes hold an address.
    ///
    /// The answer is `false` when no buffer holds the address. The write
    /// stops at the end of the buffer, the way one into the memory of a
    /// variable does.
    pub(crate) fn the_bytes_are_written_into_a_buffer_at_an_address(
        &self,
        address: i64,
        bytes: &[u8],
    ) -> bool {
        let Some((buffer, at)) = self.the_buffer_at_an_address(address) else {
            return false;
        };
        let Some(cell) = crate::classes::buffer::live_cell(&buffer) else {
            return true;
        };
        let mut block = cell.borrow_mut();
        let room = block.len().saturating_sub(at);
        let count = bytes.len().min(room);
        block[at..at + count].copy_from_slice(&bytes[..count]);
        true
    }

    /// Write bytes into the memory of the script at an address.
    ///
    /// The answer is the variable whose memory was written, when the
    /// address was the memory of a variable: the value of the variable is
    /// not changed here, and the caller knows what was written.
    ///
    /// The write stops at the end of the block: the binary writes past the
    /// end of the memory of the variable when the text is longer than it,
    /// and the tree does not.
    pub(crate) fn the_bytes_are_written_at_an_address(
        &mut self,
        address: i64,
        bytes: &[u8],
    ) -> Option<Reference> {
        let (key, at) = self.the_key_and_the_place_at_an_address(address)?;
        {
            let mut memory = self.variable_memory.borrow_mut();
            if let Some(buffer) = memory.get_mut(&key) {
                let mut block = buffer.borrow_mut();
                let room = block.len().saturating_sub(at);
                let count = bytes.len().min(room);
                block[at..at + count].copy_from_slice(&bytes[..count]);
                return Some(self.reference_from_memory_key(&key));
            }
        }
        {
            let mut memory = self.owned_memory.borrow_mut();
            let buffer = memory.get_mut(&key)?;
            let mut block = buffer.borrow_mut();
            let room = block.len().saturating_sub(at);
            let count = bytes.len().min(room);
            block[at..at + count].copy_from_slice(&bytes[..count]);
        }
        Some(self.reference_from_memory_key(&key))
    }

    /// Write bytes into the block of a text.
    ///
    /// The block of a text holds units of two bytes, and only a text of
    /// whole units goes into it.
    pub(crate) fn the_bytes_are_written_at_a_text(&mut self, address: i64, bytes: &[u8]) -> bool {
        let mut buffers = self.string_buffers.borrow_mut();
        for block in buffers.iter_mut().flatten() {
            let start = block.as_ptr() as i64;
            let size = block.len() as i64 * 2;
            if address >= start && address - start < size {
                let offset = (address - start) as usize;
                let room = (block.len() * 2).saturating_sub(offset);
                let count = bytes.len().min(room);
                for (i, &byte) in bytes[..count].iter().enumerate() {
                    let pos = offset + i;
                    let mut pair = block[pos / 2].to_le_bytes();
                    pair[pos % 2] = byte;
                    block[pos / 2] = u16::from_le_bytes(pair);
                }
                return true;
            }
        }
        false
    }

    /// The value of an expression written as a text: the target of a
    /// `NumPut`/`NumGet` of the v1 that is not a bare variable is an
    /// expression whose number is the address.
    pub(crate) fn the_value_of_the_expression_text(
        &mut self,
        text: &str,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let node = crate::parser::parse_the_expression(text, self.dialect).map_err(|error| {
            RuntimeFailure::Error(RuntimeError {
                message: error.message,
                line,
            })
        })?;
        self.evaluate(&node)
    }

    /// The address of the text of a string, for `StrPtr`.
    ///
    /// A string of the tree lives in the machine of Rust and has no address
    /// that a script may use. The runtime keeps one for each text that a
    /// script asks for, and the same text answers the same address: two
    /// reads of a variable answer one pointer, the way the buffer of the
    /// variable does in the binary.
    pub(crate) fn the_address_of_a_text(&mut self, text: &str) -> i64 {
        let wide: Vec<u16> = text.encode_utf16().chain(core::iter::once(0)).collect();
        let place = {
            let mut memory = self.string_memory.borrow_mut();
            let buffers = self.string_buffers.borrow();
            let existing = memory.iter().enumerate().find_map(|(idx, candidate)| {
                (candidate == text
                    && buffers
                        .get(idx)
                        .and_then(|slot| slot.as_deref())
                        .is_some_and(|slice| slice == wide.as_slice()))
                .then_some(idx)
            });
            match existing {
                Some(place) => place,
                None => {
                    memory.push(text.to_string());
                    memory.len() - 1
                }
            }
        };
        let mut buffers = self.string_buffers.borrow_mut();
        while buffers.len() <= place {
            buffers.push(None);
        }
        if buffers[place].is_none() {
            buffers[place] = Some(wide.into_boxed_slice());
        }
        buffers[place].as_ref().expect("the block was just made").as_ptr() as i64
    }

    /// The text at an address that the runtime keeps for one.
    ///
    /// `None` means the address is not one of the texts of a script: it is
    /// the address of the machine, and the tree cannot read it.
    /// Remember that a buffer answers to this address.
    ///
    /// `Buffer.Ptr` answers the address of the storage of the buffer, and
    /// `StrGet` is given that address back: the buffer has to be found by it.
    pub(crate) fn remember_a_buffer_at(&mut self, address: i64, buffer: Value) {
        self.buffer_addresses.entry(address).or_insert(buffer);
    }

    /// The buffer an address names, if `Buffer.Ptr` gave that address.
    pub(crate) fn the_buffer_at(&self, address: i64) -> Option<Value> {
        self.buffer_addresses.get(&address).cloned()
    }
    pub(crate) fn the_text_at_an_address(&self, address: i64) -> Option<String> {
        let buffers = self.string_buffers.borrow();
        let block = buffers.iter().flatten().find(|block| block.as_ptr() as i64 == address)?;
        // The letters are read from the block itself, and not from the
        // text it was made of: the machine may have written into it.
        let end = block.iter().position(|&letter| letter == 0).unwrap_or(block.len());
        Some(String::from_utf16_lossy(&block[..end]))
    }

    /// Set a variable of the script, and let the scope of the dialect
    /// decide where it goes.
    ///
    /// The v1: the handle of a window and the contents of a control go
    /// into a variable of the script, and the variable follows the scope of
    /// its name: it is the global one when a `global` declaration outside
    /// of any function declared it, and the local one of the function
    /// otherwise.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `Gui, Z: +hwndhv` of a function writes the global `hv` when the
    /// `Global hv` of the top level of the script declared it, and the
    /// local `hv` of the function when it did not.
    pub(crate) fn assign_the_variable(&mut self, name: &str, value: Value) {
        self.assign(name, value);
    }

    /// Set a variable: in the innermost scope when there is one, in the
    /// global one otherwise. A function that assigns a name creates a local
    /// one, the way AutoHotkey v2 does.
    /// A parameter that is an alias of a variable of the caller writes
    /// there: the alias and the variable are the same thing.
    pub(super) fn assign(&mut self, name: &str, value: Value) {
        let key = the_borrowed_key(name);
        // The numbers of the v1 become their text when they go into a
        // variable. Measured on the binary of v1.1.37.02: the A_Index of
        // a turn reads in the format of the moment of the read, and not
        // of the moment the loop wrote it.
        let value = if &*key == "a_index" {
            value
        } else {
            self.the_value_kept_by_a_variable(value)
        };
        // A variable that gets a value again is not one to show as unset.
        self.unset_variable_names.remove(&*key);
        // The parameters of a macro of the AHK_H come before everything
        // else; a name that is not one of them is the caller's, and it is
        // written the way the frame of the caller writes it.
        if let Some(overlay) = self.macro_overlays.last().cloned() {
            let mut map = overlay.borrow_mut();
            if let Some(slot) = map.get_mut(&key) {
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
        }
        if &*key == "a_index" {
            self.current_a_index = Some(value);
            return;
        }
        if &*key == "numget" {
            self.numget_shadowed = true;
        }
        let enclosing = self.the_enclosing_scope_count();
        let share_enclosing = self.the_scopes_around_are_shared()
            && enclosing > 0
            && !self.is_declared_local(&key)
            && !self.the_frame_takes_the_name(&key);
        // Fast path: check the innermost scope directly for an alias or an
        // existing local slot, avoiding a second borrow and avoiding a key
        // allocation when overwriting an existing variable.
        if !self.is_declared_static(&key) && !self.lives_in_the_script(&key)
            && let Some(scope) = self.scopes.last() {
                let mut map = scope.borrow_mut();
                if let Some(slot) = map.get_mut(&key) {
                    if let Value::Reference(reference) = slot
                        && reference.alias {
                            let target = reference.clone();
                            drop(map);
                            self.write_reference(&Value::Reference(target), value);
                            return;
                        }
                    let old = core::mem::replace(slot, value);
                    drop(map);
                    self.maybe_destroy_value(old);
                    return;
                }
                if !share_enclosing {
                    map.insert(&*key, value);
                    return;
                }
            }
        if let Some(reference) = self.alias_of(name) {
            self.write_reference(&Value::Reference(Box::new(reference)), value);
            return;
        }
        // A static variable belongs to the function that declares it: it is
        // written in the table of the function, and it is not in the scope
        // of the call.
        //
        // Measured on the binary of v2.0.19: the static
        // shadows a global of the same name inside the function.
        if self.is_declared_static(&key) {
            // A static that the `Alias` of the AHK_H made an alias is
            // written into the variable it names.
            if self.an_alias_was_made
                && let Some(reference) = self.the_alias_of_the_static(&key)
            {
                self.write_reference(&Value::Reference(Box::new(reference)), value);
                return;
            }
            let old = {
                let statics = self.the_statics_of_the_frame();
                if let Some(slot) = statics.get_mut(&*key) {
                    Some(core::mem::replace(slot, value))
                } else {
                    statics.insert(key.into_owned(), value);
                    None
                }
            };
            if let Some(old) = old {
                self.maybe_destroy_value(old);
            }
            return;
        }
        // A name that a function declares global lives in the scope of the
        // script, and a name that it declares local lives in the scope of
        // the function. A function that assumes the scope of the script
        // says it for every name it does not name.
        if self.lives_in_the_script(&key) {
            self.write_shared_global(&key, &value);
            self.write_the_global(&key, value);
            return;
        }
        // A name that a lexical scope around the closure has is shared with
        // it: v2 writes there, and not in the scope of the function that
        // closes over it, unless the closure takes it as a parameter or
        // declares it local.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02 and v2.0.33: the
        // v1 does not share them, and v2 shares only lexical closure scopes
        // (not dynamic callers on the call stack).
        if share_enclosing {
            if let Some(owner) = self.the_owner_of_the_static(&key) {
                let old = {
                    let statics = self.statics.entry(owner).or_default();
                    if let Some(slot) = statics.get_mut(&*key) {
                        Some(core::mem::replace(slot, value))
                    } else {
                        statics.insert(key.into_owned(), value);
                        None
                    }
                };
                if let Some(old) = old {
                    self.maybe_destroy_value(old);
                }
                return;
            }
            let closed_decls = self
                .frames
                .last()
                .map(|frame| frame.closed_declarations.as_slice())
                .unwrap_or(&[]);
            for (idx, scope) in self.scopes.iter().rev().skip(1).take(enclosing).enumerate() {
                let mut map = scope.borrow_mut();
                if let Some(slot) = map.get_mut(&key) {
                    if let Value::Reference(reference) = slot
                        && reference.alias {
                            let target = reference.clone();
                            drop(map);
                            self.write_reference(&Value::Reference(target), value);
                            return;
                        }
                    let old = core::mem::replace(slot, value);
                    drop(map);
                    self.maybe_destroy_value(old);
                    return;
                }
                if let Some(decl) = closed_decls
                    .len()
                    .checked_sub(1 + idx)
                    .and_then(|i| closed_decls.get(i))
                    && (decl.locals.contains(&*key)
                        || (!decl.assume_global && decl.implicit_locals.contains(&*key)))
                    {
                        map.insert(&*key, value);
                        return;
                    }
            }
        }
        match self.scopes.last() {
            Some(scope) => {
                let old = scope.borrow_mut().replace(&*key, value);
                if let Some(old) = old {
                    self.maybe_destroy_value(old);
                }
            }
            None => {
                self.write_shared_global(&key, &value);
                self.write_the_global(&key, value);
            }
        }
    }

    /// Write a global variable, borrowing the key when it is already there.
    ///
    /// A loop writes the same variable on every turn: the key of it is
    /// borrowed and the value is put where it lives, and a copy of the key
    /// is made only the first time, when the variable is not there yet.
    pub(super) fn write_the_global(&mut self, name: &str, value: Value) {
        // Measured on v2.1-alpha.40: `global x; x := ...` (and top-level
        // assignments / `#Import` bindings) inside a `#Module` write to that
        // module's namespace rather than `__Main`'s global table.
        if let Some(module) = self.the_module_being_executed.as_deref()
            && !module.eq_ignore_ascii_case("__main")
            && !the_runtime_owns_the_variable(name)
        {
            let key = format!("{module}.{name}");
            if let Some(slot) = self.module_variables.get_mut(&key) {
                let old = core::mem::replace(slot, value);
                self.maybe_destroy_value(old);
            } else {
                self.module_variables.insert(key, value);
            }
            return;
        }
        // A variable of the script that the `Alias` of the AHK_H made an
        // alias holds the reference of another: the write goes into that
        // other variable, the way the write of a parameter that is an alias
        // goes into the variable of the caller. The alias itself is written
        // by the one that makes it, straight into the table.
        //
        // The flag is asked for first: the write of a global is a hot path,
        // and no script of a plain dialect makes an alias.
        if self.an_alias_was_made
            && let Some(Value::Reference(reference)) = self.variables.get(name)
            && !reference.name.is_empty()
            && reference.alias
        {
            // The chain of the aliases ends at the variable that is not one.
            let target = self.the_variable_of_the_reference(reference);
            if self.the_alias_at(&target).is_none() {
                // The shared table of the threads holds values and not
                // aliases: what a caller put under the name of the alias
                // before this write is taken away.
                self.write_shared_global(name, &Value::Unset);
                self.write_reference(&Value::Reference(Box::new(target)), value);
                return;
            }
            // A ring of aliases: `Alias` refuses to close one, and should one
            // be here all the same, the write ends it -- the alias is
            // replaced by the value below, and the write is not followed
            // round the ring for ever.
            self.write_shared_global(name, &value);
        }
        // The trace of the globals: the value of a global that changed is
        // written, and a change of a global is rare.
        if crate::trace::the_vars_are_asked()
            && !the_runtime_owns_the_variable(name)
            && self.variables.get(name) != Some(&value)
        {
            crate::trace::variable(name, &value.to_text());
        }
        if let Some(slot) = self.variables.get_mut(name) {
            let old = core::mem::replace(slot, value);
            self.maybe_destroy_value(old);
        } else {
            self.variables.insert(name.to_string(), value);
        }
    }

    /// Whether a name lives in the scope of the script.
    ///
    /// The frame of the function that runs says: the innermost one that
    /// names the variable decides, and a function that assumes the scope
    /// of the script says it for every name it does not name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: a
    /// parameter of the function that runs is the variable of the function
    /// and not the variable of the script, and it wins over the mode that
    /// assumes the scope of the script -- the `f(a) { global  a := 42 }`
    /// writes the parameter and not the global.
    pub(super) fn lives_in_the_script(&self, name: &str) -> bool {
        let Some(frame) = self.declarations.last() else {
            return false;
        };
        if frame.globals.contains(name) {
            return true;
        }
        if frame.locals.contains(name) {
            return false;
        }
        if self.the_frame_takes_the_name(name) {
            return false;
        }
        if frame.assume_global {
            return true;
        }
        // The v1: a name that a `global` declaration outside of any
        // function declared is global in every function of the script.
        self.the_name_is_a_super_global(name)
    }

    /// Whether the function that runs takes the name as a parameter.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// parameter is the variable of the function, and the name of a
    /// super-global of the script does not take it away.
    pub(super) fn the_frame_takes_the_name(&self, name: &str) -> bool {
        let Some(frame) = self.frames.last() else {
            return false;
        };
        frame.parameters.contains(name)
    }

    /// Whether the name is a super-global of the script.
    ///
    /// A super-global is a name that a `global` declaration outside of any
    /// function declared: the CHM of the v1.1.37.02 (`Functions.htm`,
    /// "Global Variables") calls it a "super-global" and says that it
    /// "takes effect for all functions by default (excluding force-local
    /// functions)".
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02:
    /// - the `Global gv := 1` of the top level of the script and the
    ///   `gv := 42` of a function leave the global at 42: the name of the
    ///   function is the global one;
    /// - the `gv := 1` of the top level of the script, without the
    ///   declaration, and the `gv := 42` of a function leave the global at
    ///   1: the name of the function is the local one, and a global that
    ///   exists is not enough;
    /// - the `gv := 42` of a function that is called by another function
    ///   writes the global as well;
    /// - the `global` declaration inside the function makes the name global
    ///   for the whole function, and the name is global even when no
    ///   global of that name exists yet;
    /// - the `local` declaration inside the function makes the name local,
    ///   and the global keeps its value;
    /// - the name that a global has and that the function reads before it
    ///   writes it is the global one: the read sees the value of the
    ///   global and the write goes to it;
    /// - the `static` of the function is the static of the function, and
    ///   the global keeps its value;
    /// - the bare `local` of the first line of the body is the force-local
    ///   mode, and the super-global is not reachable in it;
    /// - a parameter of the function wins over the super-global.
    pub(super) fn the_name_is_a_super_global(&self, name: &str) -> bool {
        if !self.dialect.is_the_v1() {
            return false;
        }
        // The name that the script builds has rules of its own, and the
        // super-global of the script is not among them.
        if self.the_name_is_built {
            return false;
        }
        let Some(frame) = self.frames.last() else {
            return false;
        };
        if frame.force_local {
            return false;
        }
        self.super_globals.contains(name)
    }

    /// The kind of a name whose reference cannot be taken.
    ///
    /// A built-in variable, a function and a class are not variables of
    /// the script, and v2 says which one of them it is.
    pub(super) fn cannot_be_referenced(&self, name: &str) -> Option<&'static str> {
        let key = name.to_lowercase();
        let refuse_builtin = if self.dialect.policy().parser.the_struct_keyword_is_known {
            crate::variables::is_read_only(name)
        } else {
            crate::variables::is_built_in(name) || self.dialect.carries_variable_at_run_time(name)
        };
        if refuse_builtin {
            return Some("built-in variable");
        }
        if !matches!(self.the_scope_of(name), Scope::Global) {
            return None;
        }
        if self.functions.contains_key(&key) || self.builtin(&key).is_some() {
            return Some("Func");
        }
        if self.classes.contains_key(&key) || crate::classes::is_type(&key) {
            return Some("Class");
        }
        None
    }

    /// The chain of the bases of an object.
    ///
    /// The base of an object is the prototype of its class, and the base of
    /// a prototype is the prototype of the class that the class extends.
    /// Every chain ends at the prototype of the base object.
    pub(super) fn the_chain_of_the_bases(&self, target: &Value) -> Vec<SharedCell<Object>> {
        let mut chain: Vec<SharedCell<Object>> = Vec::new();
        let Value::Object(object) = target else {
            let mut class = match target {
                Value::Text(_) => "string".to_string(),
                Value::Int(_) => "integer".to_string(),
                Value::Float(_) => "float".to_string(),
                _ => return chain,
            };
            while let Some(prototype) = self.the_prototype_of_the_class(&class) {
                if chain.iter().any(|seen| SharedCell::ptr_eq(seen, &prototype)) {
                    break;
                }
                chain.push(prototype);
                let Some(base) = self.the_base_class_of(&class) else {
                    break;
                };
                class = base;
            }
            return chain;
        };
        if self.class_name_of(target).is_some() {
            let mut class = object.borrow().class.clone();
            let Some(base) = self.the_base_class_of(&class) else {
                return chain;
            };
            class = base;
            if let Some(Value::Object(base)) = object.borrow().value_of(BASE) {
                chain.push(base.clone());
                class = base.borrow().class.clone();
            }
            while let Some(prototype) = self.the_prototype_of_the_class(&class) {
                if chain.iter().any(|seen| SharedCell::ptr_eq(seen, &prototype)) {
                    break;
                }
                chain.push(prototype);
                let Some(base) = self.the_base_class_of(&class) else {
                    break;
                };
                class = base;
            }
            return chain;
        }
        let mut current = self.the_base_of_the_value(target);
        let mut depth = 0usize;
        while let Some(Value::Object(base_obj)) = current {
            if depth >= 64
                || chain.iter().any(|seen| SharedCell::ptr_eq(seen, &base_obj))
            {
                break;
            }
            depth += 1;
            let next_val = Value::Object(base_obj.clone());
            chain.push(base_obj);
            current = self.the_base_of_the_value(&next_val);
        }
        chain
    }

    /// The prototype of a class, the object that holds its methods.
    pub(super) fn the_prototype_of_the_class(&self, class: &str) -> Option<SharedCell<Object>> {
        let Some(Value::Object(value)) = self.class_value_of(class) else {
            return None;
        };
        let prototype = value.borrow().value_of("prototype");
        let Some(Value::Object(prototype)) = prototype else {
            return None;
        };
        Some(prototype)
    }

    /// The class that a class extends.
    ///
    /// Every class of the script and every class of the runtime derives
    /// from the base object, and the enumerator and the errors have a base
    /// of their own.
    pub(super) fn the_base_class_of(&self, class: &str) -> Option<String> {
        if let Some(definition) = self.classes.get(class) {
            if let Some(base) = &definition.extends {
                return Some(base.to_lowercase());
            }
            return Some("object".to_string());
        }
        if let Some(base) = crate::classes::the_base_of(class) {
            return Some(base.to_string());
        }
        Some("object".to_string())
    }

    /// The names of a class and of the classes it extends, the class
    /// first.
    pub(crate) fn class_chain(&self, name: &str) -> Vec<String> {
        let mut chain: Vec<String> = Vec::new();
        let mut current = Some(name.to_lowercase());
        while let Some(class) = current {
            // A class that extends itself, directly or through another,
            // would loop forever.
            if chain.contains(&class) {
                break;
            }
            chain.push(class.clone());
            current = match self.classes.get(&class) {
                Some(definition) => definition.extends.clone().map(|base| base.to_lowercase()),
                // The class types of the runtime have their own bases: the
                // errors of v2 are a tree, and every one of them is an
                // `Error`. In v2.1+, `Struct` derives directly from `Any`
                // (not `Object`), and typed numeric/pointer/array structs
                // derive from `Struct` (measured on v2.1-alpha.40).
                None => {
                    if self.dialect.policy().parser.the_struct_keyword_is_known {
                        if class == "struct" {
                            Some("any".to_string())
                        } else if class == "struct.ptr"
                            || crate::structs::numeric(&class).is_some()
                            || class == "struct.array"
                        {
                            Some("struct".to_string())
                        } else if class.ends_with(".ptr") {
                            Some("struct.ptr".to_string())
                        } else {
                            crate::classes::the_base_of(&class)
                                .or_else(|| {
                                    crate::classes::the_base_of_the_primitive_of_the_class(&class)
                                })
                                .map(|base| base.to_string())
                        }
                    } else {
                        crate::classes::the_base_of(&class)
                            .or_else(|| {
                                // The primitive types of v2 are a tree of their own,
                                // and the chain of them is the one of the `is`.
                                crate::classes::the_base_of_the_primitive_of_the_class(&class)
                            })
                            .map(|base| base.to_string())
                    }
                }
            };
        }
        chain
    }

    pub(super) fn find_method_in_hierarchy(
        &self,
        class: &str,
        name: &str,
        static_method: bool,
    ) -> Option<(Text, Rc<CompiledMethod>)> {
        if self.classes.is_empty() {
            return None;
        }
        let key = the_borrowed_key(name);
        fn pick<'a>(
            definition: &'a Class,
            key: &str,
            static_method: bool,
        ) -> Option<&'a Rc<CompiledMethod>> {
            if static_method {
                definition.static_methods.get(key)
            } else {
                definition.methods.get(key)
            }
        }
        enum CurName<'a> {
            Borrowed(&'a str),
            Scratch,
        }
        let mut scratch = String::new();
        let mut cur = if class.bytes().any(|b| !b.is_ascii() || b.is_ascii_uppercase()) {
            scratch = class.to_lowercase();
            CurName::Scratch
        } else {
            CurName::Borrowed(class)
        };
        let same_as_start = |candidate: &str| {
            if class.is_ascii() {
                candidate.eq_ignore_ascii_case(class)
            } else {
                candidate == class.to_lowercase()
            }
        };
        for _ in 0..16 {
            let next_raw: &str = {
                let cur_ref = match cur {
                    CurName::Borrowed(s) => s,
                    CurName::Scratch => scratch.as_str(),
                };
                match self.classes.get(cur_ref) {
                    Some(definition) => {
                        if let Some(method) = pick(definition, &key, static_method) {
                            return Some((Text::from_str_slice(cur_ref), method.clone()));
                        }
                        definition.extends.as_deref()?
                    }
                    None => crate::classes::the_base_of(cur_ref).or_else(|| {
                        crate::classes::the_base_of_the_primitive_of_the_class(cur_ref)
                    })?,
                }
            };
            if next_raw.bytes().any(|b| !b.is_ascii() || b.is_ascii_uppercase()) {
                scratch = next_raw.to_lowercase();
                if same_as_start(&scratch) {
                    return None;
                }
                cur = CurName::Scratch;
            } else {
                if same_as_start(next_raw) {
                    return None;
                }
                cur = CurName::Borrowed(next_raw);
            }
        }
        let start = match cur {
            CurName::Borrowed(s) => s,
            CurName::Scratch => scratch.as_str(),
        };
        for ancestor in self.class_chain(start) {
            if let Some(definition) = self.classes.get(&ancestor)
                && let Some(method) = pick(definition, &key, static_method)
            {
                return Some((Text::from_str_slice(&ancestor), method.clone()));
            }
        }
        None
    }

    /// The method a name asks for, on a class, and the class that has it.
    ///
    /// The class matters: `super` asks the base of the class where the
    /// method was defined, and not the base of the class of the object.
    pub(super) fn find_method_in(&self, class: &str, name: &str) -> Option<(Text, Rc<CompiledMethod>)> {
        self.find_method_in_hierarchy(class, name, false)
    }

    /// Collect all matching methods along `class`'s inheritance chain from
    /// subclass to superclass (used by v1 `__Get`/`__Set`/`__Call` fallthrough).
    pub(super) fn find_all_methods_in(
        &self,
        class: &str,
        name: &str,
        static_method: bool,
    ) -> Vec<(Text, Rc<CompiledMethod>)> {
        if self.classes.is_empty() {
            return Vec::new();
        }
        let key = the_borrowed_key(name);
        let mut found = Vec::new();
        for ancestor in self.class_chain(class) {
            if let Some(definition) = self.classes.get(&ancestor) {
                let table = if static_method {
                    &definition.static_methods
                } else {
                    &definition.methods
                };
                if let Some(method) = table.get(&*key) {
                    found.push((Text::from_str_slice(&ancestor), method.clone()));
                }
            }
        }
        found
    }

    /// The method a name asks for, on a value.
    ///
    /// A static method belongs to the class and not to its instances, and
    /// the prototype of a class carries the methods of the class.
    pub(crate) fn find_method_on(&self, target: &Value, name: &str) -> Option<(Text, Rc<CompiledMethod>)> {
        if self.classes.is_empty() {
            return None;
        }
        let Value::Object(object) = target else {
            return None;
        };
        let (class, is_class_value) = {
            let borrowed = object.borrow();
            let is_proto = borrowed.class == "prototype";
            if is_proto {
                let proto_class = borrowed
                    .value_ref(CLASS_NAME)
                    .map(|n| the_lower_text(&n.to_text()))?;
                (proto_class, false)
            } else {
                let is_class_value = borrowed.properties.contains_key(CLASS_NAME);
                (Text::from_str_slice(&borrowed.class), is_class_value)
            }
        };
        if is_class_value {
            if self
                .dialect
                .a_method_of_the_class_object_is_a_method_of_the_class()
            {
                return self.find_the_instance_method_in(&class, name);
            }
            return self.find_the_static_method_in(&class, name);
        }
        if let Some(found) = self.find_the_instance_method_in(&class, name) {
            return Some(found);
        }
        // Walk the full base chain (`the_base_of_the_value`) so custom `.Base`
        // assignments on prototypes or instances (e.g. `Array.Prototype.base := Array2`
        // or `ctl.Base := PicButton.Prototype`) dispatch through both prototype
        // instance methods and class-object static methods.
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
            let base_class = {
                let borrowed = base_obj.borrow();
                if borrowed.class == "prototype" {
                    borrowed
                        .value_ref(CLASS_NAME)
                        .map(|n| (the_lower_text(&n.to_text()), false))
                } else if borrowed.properties.contains_key(CLASS_NAME) {
                    borrowed
                        .value_ref(CLASS_NAME)
                        .map(|n| (the_lower_text(&n.to_text()), true))
                } else {
                    Some((Text::from_str_slice(&borrowed.class), false))
                }
            };
            if let Some((bc, base_is_class)) = base_class {
                let found = if base_is_class
                    && !self
                        .dialect
                        .a_method_of_the_class_object_is_a_method_of_the_class()
                {
                    self.find_the_static_method_in(&bc, name)
                } else {
                    self.find_the_instance_method_in(&bc, name)
                };
                if let Some(found) = found {
                    return Some(found);
                }
            }
            cur_base = self.the_base_of_the_value(&cur_val);
        }
        None
    }

    /// Whether any base in `target`'s chain (including dynamic `.Base` on
    /// built-in prototypes) provides a method named `name`.
    pub(crate) fn has_method_on_base(&self, target: &Value, name: &str) -> bool {
        if self.find_method_on(target, name).is_some() {
            return true;
        }
        let lower = name.to_lowercase();
        for base in self.the_chain_of_the_bases(target) {
            if let Some(held) = base.borrow().value_of(&lower) {
                if self.is_a_function(&held) {
                    return true;
                }
                if self.is_a_descriptor(&held)
                    && let Value::Object(desc) = &held
                    && desc.borrow().value_of("call").is_some()
                {
                    return true;
                }
            }
        }
        false
    }

    /// Whether any base in `target`'s chain (including dynamic `.Base` on
    /// built-in prototypes) provides a property or method named `name`.
    pub(crate) fn has_prop_on_base(&self, target: &Value, name: &str) -> bool {
        if self.the_accessor_of(target, name).is_some() || self.has_method_on_base(target, name) {
            return true;
        }
        let lower = name.to_lowercase();
        if lower == CLASS_NAME || lower == BASE {
            return false;
        }
        for base in self.the_chain_of_the_bases(target) {
            if base.borrow().value_of(&lower).is_some() {
                return true;
            }
        }
        false
    }

    /// Read a property or descriptor value along `target`'s base/prototype chain.
    pub(crate) fn read_inherited_property(
        &mut self,
        target: &Value,
        name: &str,
        line: u32,
    ) -> Option<Value> {
        let lower = name.to_lowercase();
        for base in self.the_chain_of_the_bases(target) {
            if let Some(value) = base.borrow().value_of(&lower) {
                if let Ok(Some(answer)) = self.the_value_of_the_descriptor(&value, target, name, line) {
                    return Some(answer);
                }
                return Some(value);
            }
        }
        None
    }
    /// The count of a typed array field, read from a simple expression.
    ///
    /// The layout is computed without changing the run, so the expression
    /// is limited to a number, a name and the four arithmetic operators.
    pub(super) fn the_count_of(&self, node: &Node) -> Option<usize> {
        match node {
            Node::Literal {
                value: LiteralValue::Integer(number),
                ..
            } => Some((*number).max(0) as usize),
            Node::Literal {
                value: LiteralValue::Float(number),
                ..
            } => Some((*number).max(0.0) as usize),
            Node::Var { name, .. } => self
                .lookup(name)
                .and_then(|value| value.to_number())
                .map(|number| number.max(0.0) as usize),
            Node::Binary { op, left, right, .. } => {
                let (a, b) = (self.the_count_of(left)?, self.the_count_of(right)?);
                match op {
                    BinaryOp::Add => Some(a.saturating_add(b)),
                    BinaryOp::Subtract => Some(a.saturating_sub(b)),
                    BinaryOp::Multiply => Some(a.saturating_mul(b)),
                    BinaryOp::Divide if b != 0 => Some(a / b),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Resolve any pending call-expression type specifiers on a struct class
    /// (such as `str : CString(32, "UTF-8")`) and recursively on any nested
    /// struct field types. Once evaluated, each field's `type_name` is updated
    /// to the resolved class name (preserving any `[count]` suffix) and its
    /// `type_expr` is cleared so the factory runs only once.
    pub(crate) fn resolve_struct_field_types(
        &mut self,
        class: &str,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let mut visited = BTreeSet::new();
        self.resolve_struct_field_types_inner(class, line, &mut visited)
    }

    fn resolve_struct_field_types_inner(
        &mut self,
        class: &str,
        line: u32,
        visited: &mut BTreeSet<String>,
    ) -> Result<(), RuntimeFailure> {
        if !self.dialect.policy().parser.the_struct_keyword_is_known {
            return Ok(());
        }
        let key = class.to_lowercase();
        if !visited.insert(key.clone()) {
            return Ok(());
        }
        let (extends_parent, pending): (Option<String>, Vec<(usize, crate::ast::Node, String)>) = {
            let Some(definition) = self.classes.get(&key) else {
                return Ok(());
            };
            if !definition.is_struct {
                return Ok(());
            }
            (
                definition
                    .extends
                    .as_ref()
                    .map(|p| p.to_lowercase())
                    .filter(|p| p != &key),
                definition
                    .fields
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, field)| {
                        field
                            .type_expr
                            .as_ref()
                            .map(|expr| (idx, (**expr).clone(), field.type_name.clone()))
                    })
                    .collect(),
            )
        };
        if let Some(ref parent) = extends_parent {
            self.resolve_struct_field_types_inner(parent, line, visited)?;
        }
        for (idx, expr, old_type_name) in pending {
            let value = self.evaluate(&expr)?;
            let resolved_base = if let Some(cls) = self.class_name_of(&value) {
                cls
            } else if let Value::Object(arr_obj) = &value {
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
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Expected a Class for struct field type.".to_string(),
                        line,
                    }));
                }
            } else {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Expected a Class for struct field type.".to_string(),
                    line,
                }));
            };
            let suffix = old_type_name
                .find('[')
                .map(|at| &old_type_name[at..])
                .unwrap_or("");
            let final_type_name = if !suffix.is_empty() && !resolved_base.contains('[') {
                format!("{resolved_base}{suffix}")
            } else {
                resolved_base
            };
            if let Some(definition) = self.classes.get_mut(&key)
                && let Some(field) = definition.fields.get_mut(idx) {
                    field.type_name = final_type_name;
                    field.type_expr = None;
                }
        }
        // Validate and resolve plain-identifier field types (including variable
        // aliases such as `MyT := Int32`), rejecting unknown/unset type names
        // and non-struct classes rather than silently returning layout size 0
        // (measured on v2.1-alpha.40).
        let field_specs: Vec<(usize, String)> = {
            let Some(definition) = self.classes.get(&key) else {
                return Ok(());
            };
            definition
                .fields
                .iter()
                .enumerate()
                .map(|(idx, field)| (idx, field.type_name.clone()))
                .collect()
        };
        let mut nested_classes: Vec<String> = Vec::new();
        for (idx, type_name) in field_specs {
            let (without_arr, arr_suffix) = match type_name.find('[') {
                Some(at) => (&type_name[..at], &type_name[at..]),
                None => (type_name.as_str(), ""),
            };
            let (base_raw, ptr_suffix) =
                if let Some(stripped) = without_arr.strip_suffix(".ptr")
                    .or_else(|| without_arr.strip_suffix(".Ptr"))
                    .or_else(|| without_arr.strip_suffix(".PTR"))
                {
                    (stripped, ".Ptr")
                } else {
                    (without_arr, "")
                };
            let base = base_raw.to_lowercase();
            let is_known_struct = base == "struct"
                || crate::structs::numeric(&base).is_some()
                || self.classes.get(&base).is_some_and(|c| c.is_struct)
                || self.pointed_class_of(&base).is_some();
            if is_known_struct {
                if ptr_suffix.is_empty()
                    && base != key
                    && self.classes.get(&base).is_some_and(|c| c.is_struct)
                {
                    nested_classes.push(base);
                }
                continue;
            }
            // A non-struct script class or built-in class cannot be used as a
            // struct field type (measured on v2.1-alpha.40: ValueError
            // "Parameter #3 invalid.").
            let is_builtin_non_struct = crate::classes::error::is_a_class(&base)
                || matches!(
                    base.as_str(),
                    "any"
                        | "object"
                        | "primitive"
                        | "number"
                        | "integer"
                        | "float"
                        | "string"
                        | "array"
                        | "map"
                        | "buffer"
                        | "func"
                        | "closure"
                        | "boundfunc"
                        | "enumerator"
                        | "class"
                        | "prototype"
                        | "varref"
                        | "file"
                        | "gui"
                        | "menu"
                        | "menubar"
                        | "regexmatchinfo"
                        | "comvalue"
                        | "comobject"
                        | "comobjarray"
                        | "clipboardall"
                        | "inputhook"
                );
            if self.classes.contains_key(&base) || is_builtin_non_struct {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Parameter #3 invalid.".to_string(),
                    line,
                }));
            }
            // Try resolving as a variable in scope holding a struct class or
            // struct array (e.g. `MyT := Int32; struct S { a : MyT }`).
            if let Some(val) = self.lookup(base_raw) {
                if let Some(cls) = self.class_name_of(&val) {
                    let cls_lower = cls.to_lowercase();
                    let cls_is_struct = cls_lower == "struct"
                        || crate::structs::numeric(&cls_lower).is_some()
                        || self.classes.get(&cls_lower).is_some_and(|c| c.is_struct)
                        || self.pointed_class_of(&cls_lower).is_some();
                    if !cls_is_struct {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: "Parameter #3 invalid.".to_string(),
                            line,
                        }));
                    }
                    let final_type_name = format!("{cls}{ptr_suffix}{arr_suffix}");
                    if let Some(definition) = self.classes.get_mut(&key)
                        && let Some(field) = definition.fields.get_mut(idx)
                    {
                        field.type_name = final_type_name;
                    }
                    if ptr_suffix.is_empty()
                        && cls_lower != key
                        && self.classes.get(&cls_lower).is_some_and(|c| c.is_struct)
                    {
                        nested_classes.push(cls_lower);
                    }
                    continue;
                }
                if let Value::Object(arr_obj) = &val {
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
                        drop(arr_borrowed);
                        let final_type_name = if !arr_suffix.is_empty() {
                            format!("{elem}[{count}]{arr_suffix}")
                        } else {
                            format!("{elem}[{count}]")
                        };
                        if let Some(definition) = self.classes.get_mut(&key)
                            && let Some(field) = definition.fields.get_mut(idx)
                        {
                            field.type_name = final_type_name;
                        }
                        continue;
                    }
                }
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Parameter #3 invalid.".to_string(),
                    line,
                }));
            }
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "This local variable has not been assigned a value.".to_string(),
                line,
            }));
        }
        for nested in nested_classes {
            self.resolve_struct_field_types_inner(&nested, line, visited)?;
        }
        Ok(())
    }

    /// If `class` is a pointer struct class (`Struct.Ptr`, `Point.Ptr`,
    /// `Int32.Ptr`, or a subclass extending one such as `class MyPtr extends
    /// Struct.Ptr`), return the pointed-to class name in lowercase.
    pub(crate) fn pointed_class_of(&self, class: &str) -> Option<String> {
        let lower = class.to_lowercase();
        if let Some(base) = lower.strip_suffix(".ptr") {
            let is_struct_base = base == "struct"
                || crate::structs::numeric(base).is_some()
                || self.classes.get(base).is_some_and(|d| d.is_struct);
            if is_struct_base {
                return Some(base.to_string());
            }
        }
        if let Some(definition) = self.classes.get(&lower)
            && let Some(base) = &definition.extends
                && let Some(pointed) = self.pointed_class_of(base) {
                    return Some(pointed);
                }
        for ancestor in self.class_chain(&lower) {
            if let Some(base) = ancestor.strip_suffix(".ptr") {
                return Some(base.to_string());
            }
        }
        None
    }

    /// The layout of a struct class: a script struct, a numeric type, or
    /// Struct the base. The fields are laid out with natural alignment, and
    /// a field whose type is another struct takes that struct's size.
    pub(crate) fn the_struct_layout(&self, class: &str) -> Option<crate::structs::Layout> {
        self.the_struct_layout_inner(class, 0)
    }

    pub(super) fn the_struct_layout_inner(
        &self,
        class: &str,
        depth: usize,
    ) -> Option<crate::structs::Layout> {
        if depth > 16 || !self.dialect.policy().parser.the_struct_keyword_is_known {
            return None;
        }
        let key = class.to_lowercase();
        if let Some(kind) = crate::structs::numeric(&key) {
            let size = kind.width();
            return Some(crate::structs::Layout {
                fields: Vec::new(),
                size,
                align: crate::structs::alignment_of(size),
            });
        }
        if key == "struct" {
            return Some(crate::structs::Layout { fields: Vec::new(), size: 0, align: 1 });
        }
        // Any pointer struct class (`Struct.Ptr`, `Point.Ptr`, or a subclass
        // `class MyPtr extends Struct.Ptr`) has the layout of `sPtrPrototype`
        // in upstream `source/script_object.cpp`: a single `Value : IntPtr`
        // field at offset 0.
        if self.pointed_class_of(&key).is_some() {
            let width = crate::dll::NativeType::Ptr.width();
            return Some(crate::structs::Layout {
                fields: vec![crate::structs::FieldLayout {
                    name: "value".to_string(),
                    offset: 0,
                    field_type: crate::structs::FieldType::Numeric(crate::dll::NativeType::Ptr),
                }],
                size: width,
                align: width,
            });
        }
        let definition = self.classes.get(&key)?;
        if !definition.is_struct {
            return None;
        }
        let (mut fields, mut offset, mut max_align) = match &definition.extends {
            Some(parent) => {
                if let Some(parent_layout) =
                    self.the_struct_layout_inner(&parent.to_lowercase(), depth + 1)
                {
                    (
                        parent_layout.fields,
                        parent_layout.size,
                        parent_layout.align.max(1),
                    )
                } else {
                    (Vec::new(), 0usize, 1usize)
                }
            }
            None => (Vec::new(), 0usize, 1usize),
        };
        // The `#StructPack` of the class caps the alignment of every field,
        // and the alignment of the whole struct with it. Nought is the
        // natural alignment of the fields.
        let pack = definition.pack as usize;
        // The size and the alignment of every field are known before the
        // members of a union are placed: they all start at the byte where
        // the block begins, and the block is as large as its largest member.
        let mut computed = Vec::new();
        for field in &definition.fields {
            let type_key = field.type_name.to_lowercase();
            // A type specifier `Type[Count]` is an array of instances of
            // the element class, laid out one after the other.
            let (element, mut count) = match type_key.split_once('[') {
                Some((element, written)) => (
                    element.to_string(),
                    written.trim_end_matches(']').parse::<usize>().ok(),
                ),
                None => (type_key.clone(), None),
            };
            // A count written as a name is read from the script when the
            // layout is made: `Int32[n]` takes as many instances as `n`
            // holds at that point of the run.
            if count.is_none() {
                if let Some(name) = &field.count_var {
                    count = self
                        .lookup(name)
                        .and_then(|value| value.to_number())
                        .map(|number| number.max(0.0) as usize);
                } else if let Some(expression) = &field.count_expr {
                    count = self.the_count_of(expression);
                }
            }
            let (field_type, size, align) = if let Some(count) = count {
                let element_layout = self.the_struct_layout_inner(&element, depth + 1)?;
                (
                    crate::structs::FieldType::Array(element, count),
                    element_layout.size * count,
                    element_layout.align,
                )
            } else if let Some(kind) = crate::structs::numeric(&type_key) {
                let size = kind.width();
                (crate::structs::FieldType::Numeric(kind), size, crate::structs::alignment_of(size))
            } else if let Some(pointed) = type_key.strip_suffix(".ptr") {
                let size = crate::dll::NativeType::Ptr.width();
                (
                    crate::structs::FieldType::Pointer(pointed.to_string()),
                    size,
                    crate::structs::alignment_of(size),
                )
            } else {
                let nested = self.the_struct_layout_inner(&type_key, depth + 1)?;
                (crate::structs::FieldType::Struct(type_key), nested.size, nested.align)
            };
            // The pack of the field wins over the pack of the class; a
            // field the script gave no pack follows the class.
            let cap = if field.pack != 0 { field.pack as usize } else { pack };
            let align = if cap == 0 { align } else { align.min(cap) };
            computed.push((field, field_type, size, align));
        }
        let mut at = 0usize;
        while at < computed.len() {
            if computed[at].0.union == 0 {
                let (field, field_type, size, align) = &computed[at];
                offset = crate::structs::align_up(offset, *align);
                fields.push(crate::structs::FieldLayout {
                    name: field.name.to_lowercase(),
                    offset,
                    field_type: field_type.clone(),
                });
                offset += *size;
                max_align = max_align.max(*align);
                at += 1;
                continue;
            }
            let group = computed[at].0.union;
            let first = at;
            while at < computed.len() && computed[at].0.union == group {
                at += 1;
            }
            let group_align = computed[first..at].iter().map(|item| item.3).max().unwrap_or(1);
            let group_size = computed[first..at].iter().map(|item| item.2).max().unwrap_or(0);
            let base = crate::structs::align_up(offset, group_align);
            for (field, field_type, _, _) in &computed[first..at] {
                fields.push(crate::structs::FieldLayout {
                    name: field.name.to_lowercase(),
                    offset: base,
                    field_type: field_type.clone(),
                });
            }
            offset = base + group_size;
            max_align = max_align.max(group_align);
        }
        let size = crate::structs::align_up(offset, max_align);
        Some(crate::structs::Layout { fields, size, align: max_align })
    }

    /// A view of a struct class over an address the machine already holds.
    ///
    /// `Struct.Ptr(Address)` is the boxed pointer of the v2.1: the answer is
    /// a struct whose bytes are the ones at that address.
    pub(crate) fn the_struct_at(
        &self,
        class: &str,
        address: i64,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let (owner, offset) = crate::classes::buffer::the_buffer_at(address, line).ok_or_else(|| {
            RuntimeFailure::Error(RuntimeError {
                message: format!("there is no struct at address {address}"),
                line,
            })
        })?;
        let view = self.the_object_of_a_class(class);
        if let Value::Object(object) = &view {
            let mut object = object.borrow_mut();
            put(&mut object.properties, "struct owner", owner);
            put(&mut object.properties, "struct offset", Value::Int(offset));
        }
        Ok(view)
    }

    /// The structured array of a class: a buffer of `count` instances laid
    /// out one after the other, and an item is a view into it.
    pub(super) fn the_struct_array(
        &mut self,
        class: &str,
        count: usize,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        self.resolve_struct_field_types(class, line)?;
        let Some(layout) = self.the_struct_layout(class) else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!("{class} is not a struct class"),
                line,
            }));
        };
        let canonical = self.the_canonical_class_name(class);
        let object = self.the_object_of_a_class("structarray");
        let total = layout.size.checked_mul(count).ok_or_else(|| {
            RuntimeFailure::Error(RuntimeError {
                message: "Out of memory.".to_string(),
                line,
            })
        })?;
        crate::classes::buffer::try_allocate(&object, total.max(1), line)?;
        if let Value::Object(cell) = &object {
            let mut cell = cell.borrow_mut();
            put(&mut cell.properties, "array class", Value::Text(canonical.into()));
            put(&mut cell.properties, "array count", Value::Int(count as i64));
            put(&mut cell.properties, "array stride", Value::Int(layout.size as i64));
            // Do not store `object.clone()` as `"struct owner"` here: that creates a
            // self-referential `Rc` cycle that overflows the stack on drop/traversal.
            // Every reader falls back to the object itself when `"struct owner"` is absent.
            put(&mut cell.properties, "struct offset", Value::Int(0));
        }
        Ok(object)
    }

    /// Return the `Class` representing a fixed-size structured array (`Int32[3]`,
    /// `PT[2]`, `Struct.Array(Int32, 3)`), which subclasses `Struct.Array` and
    /// can be called to construct an instance.
    pub(super) fn the_struct_array_class(
        &mut self,
        class: &str,
        count: usize,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        self.resolve_struct_field_types(class, line)?;
        if self.the_struct_layout(class).is_none() {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!("{class} is not a struct class"),
                line,
            }));
        }
        let canonical = self.the_canonical_class_name(class);
        let label = format!("{canonical}[{count}]");
        let key = label.to_lowercase();
        if let Some(existing) = self.class_values.borrow().get(&key) {
            return Ok(existing.clone());
        }
        let mut properties: BTreeMap<String, Property> = BTreeMap::new();
        put(&mut properties, CLASS_NAME, Value::Text(label.into()));
        put(&mut properties, "prototype", prototype_value(&key));
        put(&mut properties, "array class", Value::Text(canonical.into()));
        put(&mut properties, "array count", Value::Int(count as i64));
        if let Some(base_cls) = self.class_value_of("struct.array") {
            put(&mut properties, BASE, base_cls);
        }
        let val = Value::Object(SharedCell::new(Object {
            class: key.clone(),
            properties,
        }));
        self.class_values.borrow_mut().insert(key, val.clone());
        Ok(val)
    }

    /// A static call on the class value of a struct: `Struct.Ptr` and
    /// `Struct.Array` are the ones of the v2.1 (alpha.22).
    pub(super) fn the_static_call_of_a_struct(
        &mut self,
        class: &str,
        name: &str,
        arguments: &[Value],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        if !self.dialect.policy().parser.the_struct_keyword_is_known {
            return None;
        }
        let class = class.to_lowercase();
        let is_a_class = class == "struct" || crate::structs::numeric(&class).is_some()
            || self.classes.get(&class).is_some_and(|definition| definition.is_struct);
        if !is_a_class {
            return None;
        }
        match name.to_lowercase().as_str() {
            "at" => {
                let address = arguments
                    .first()
                    .map(|value| value.to_number().unwrap_or(0.0) as i64)
                    .unwrap_or(0);
                Some(self.the_struct_at(&class, address, line))
            }
            "ptr" => {
                let ptr_class = format!("{class}.ptr");
                Some(self.construct_with_values(&ptr_class, arguments, line))
            }
            "array" => {
                if arguments.is_empty() {
                    Some(Ok(self.the_object_of_a_class("struct.array")))
                } else if class == "struct" && arguments.len() == 2 {
                    let element = arguments
                        .first()
                        .and_then(|value| self.class_name_of(value).map(|name| name.to_string()))
                        .unwrap_or_default();
                    let count = arguments
                        .get(1)
                        .map(|value| value.to_number().unwrap_or(0.0) as usize)
                        .unwrap_or(0);
                    Some(self.the_struct_array_class(&element, count, line))
                } else {
                    Some(Err(RuntimeFailure::Error(RuntimeError {
                        message: "Invalid number of parameters.".to_string(),
                        line,
                    })))
                }
            }
            _ => None,
        }
    }

    /// Whether a value is an instance of a struct class (a script struct or
    /// a numeric type), and not a class value.
    pub(crate) fn is_struct_instance(&self, value: &Value) -> bool {
        if !self.dialect.policy().parser.the_struct_keyword_is_known {
            return false;
        }
        let Value::Object(object) = value else {
            return false;
        };
        if self.class_name_of(value).is_some() {
            return false;
        }
        let class = object.borrow().class.clone();
        if crate::structs::is_a_struct_class_name(&class) {
            return true;
        }
        self.classes.get(&class).map(|d| d.is_struct).unwrap_or(false)
    }

    /// If `target` is a struct instance (or nested struct view), return its
    /// backing buffer owner, byte offset, and layout byte size.
    pub(crate) fn struct_buffer_slice(&self, target: &Value) -> Option<(Value, i64, i64)> {
        if !self.is_struct_instance(target) {
            return None;
        }
        let Value::Object(object) = target else {
            return None;
        };
        let class = object.borrow().class.clone();
        let layout = self.the_struct_layout(&class)?;
        let (owner, offset) = self.struct_owner_and_offset(target);
        Some((owner, offset, layout.size as i64))
    }

    /// Whether `class` actually derives from `Struct` (either a `struct`
    /// declaration, a primitive struct type like `Int32`, a pointer struct
    /// class like `Point.Ptr`, or `Struct` itself), as opposed to a plain
    /// `class` that merely happens to declare typed fields.
    pub(crate) fn derives_from_struct(&self, class: &str) -> bool {
        let lower = class.to_lowercase();
        lower == "struct"
            || crate::structs::numeric(&lower).is_some()
            || self.pointed_class_of(&lower).is_some()
            || self
                .class_chain(&lower)
                .iter()
                .any(|ancestor| ancestor.eq_ignore_ascii_case("struct"))
    }

    /// If `value` is a v2.1 struct class value (such as `Point`, `Int32`, `BSTR`)
    /// or its pointer class (`Point.Ptr`, `Struct.Ptr`), return `(base_class, is_ptr)`.
    pub(crate) fn struct_class_of(
        &mut self,
        value: &Value,
        line: u32,
    ) -> Result<Option<(String, bool)>, RuntimeFailure> {
        if !self.dialect.policy().parser.the_struct_keyword_is_known {
            return Ok(None);
        }
        let Some(cls) = self.class_name_of(value) else {
            return Ok(None);
        };
        let lower = cls.to_lowercase();
        if let Some(base) = lower.strip_suffix(".ptr") {
            self.resolve_struct_field_types(base, line)?;
            if self.derives_from_struct(base)
                && (base == "struct" || self.the_struct_layout(base).is_some())
            {
                return Ok(Some((base.to_string(), true)));
            }
            return Ok(None);
        }
        self.resolve_struct_field_types(&lower, line)?;
        if self.derives_from_struct(&lower)
            && (lower == "struct" || self.the_struct_layout(&lower).is_some())
        {
            return Ok(Some((lower, false)));
        }
        Ok(None)
    }

    /// Whether `value` is an instance of struct class `class` (or a subclass of it).
    pub(crate) fn is_instance_of_struct(&self, value: &Value, class: &str) -> bool {
        if !self.is_struct_instance(value) {
            return false;
        }
        let Value::Object(object) = value else {
            return false;
        };
        let actual = object.borrow().class.clone();
        let target = class.to_lowercase();
        actual.eq_ignore_ascii_case(&target)
            || self
                .class_chain(&actual)
                .iter()
                .any(|ancestor| ancestor.eq_ignore_ascii_case(&target))
    }

    /// Construct a fresh zero-initialized instance of struct class `class`
    /// (running any field initializers).
    pub(crate) fn construct_struct_empty(
        &mut self,
        class: &str,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        self.construct_with_values(class, &[], line)
    }

    /// Read the raw bytes of a struct instance (or nested struct view).
    pub(crate) fn read_struct_bytes(
        &self,
        target: &Value,
        line: u32,
    ) -> Result<Vec<u8>, RuntimeFailure> {
        let Some((owner, offset, size)) = self.struct_buffer_slice(target) else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Expected a Struct instance.".to_string(),
                line,
            }));
        };
        let all = crate::classes::buffer::raw_bytes(&owner, line)?;
        let start = (offset.max(0) as usize).min(all.len());
        let len = size.max(0) as usize;
        let end = start.saturating_add(len).min(all.len());
        let mut out = all[start..end].to_vec();
        if out.len() < len {
            out.resize(len, 0);
        }
        Ok(out)
    }

    /// Write raw bytes into a struct instance (or nested struct view).
    pub(crate) fn write_struct_bytes(
        &self,
        target: &Value,
        bytes: &[u8],
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let Some((owner, offset, size)) = self.struct_buffer_slice(target) else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Expected a Struct instance.".to_string(),
                line,
            }));
        };
        let count = bytes.len().min(size.max(0) as usize);
        crate::classes::buffer::write_bytes_at(&owner, offset, &bytes[..count], line)?;
        Ok(())
    }

    /// Whether `target` (or any class in `struct_class`'s prototype chain)
    /// defines a `__value` getter (when `setter == false`) or setter (when
    /// `setter == true`), either via a class accessor or `DefineProp`.
    pub(crate) fn has_struct_value_accessor(
        &self,
        target: &Value,
        struct_class: &str,
        setter: bool,
    ) -> bool {
        if let Some(access) = self.the_accessor_of(target, "__value") {
            let found = if setter {
                access.setter.is_some()
            } else {
                access.getter.is_some()
            };
            if found {
                return true;
            }
        }
        let key = if setter { "set" } else { "get" };
        for ancestor in self.class_chain(struct_class) {
            if let Some(proto) = self.the_prototype_of_the_class(&ancestor)
                && let Some(desc) = proto.borrow().value_of("__value")
                    && let Some(members) = self.the_members_of_a_descriptor(&desc)
                        && members.contains_key(key) {
                            return true;
                        }
        }
        false
    }

    /// The owner of the memory of a struct instance and the offset into it.
    /// A nested view borrows the memory of the struct that holds it.
    pub(super) fn struct_owner_and_offset(&self, target: &Value) -> (Value, i64) {
        let Value::Object(object) = target else {
            return (target.clone(), 0);
        };
        let obj = object.borrow();
        let owner = obj.value_of("struct owner").unwrap_or_else(|| target.clone());
        let offset = obj
            .value_of("struct offset")
            .map(|v| v.to_number().unwrap_or(0.0) as i64)
            .unwrap_or(0);
        (owner, offset)
    }

    /// The memory address of a struct instance or structured array (`DataPtr()`).
    pub(crate) fn struct_data_ptr(&self, value: &Value, line: u32) -> Option<i64> {
        let Value::Object(object) = value else {
            return None;
        };
        let is_arr = object.borrow().class == "structarray";
        if !is_arr && !self.is_struct_instance(value) {
            return None;
        }
        let (owner, offset) = self.struct_owner_and_offset(value);
        crate::classes::buffer::ptr_of(&owner, line)
            .ok()
            .map(|p| p + offset)
    }

    /// Read a boxed pointer slot matching upstream `Object::GetBoxedPointer`
    /// (`source/script_object.cpp`):
    /// - Returns `unset` when the stored address is 0 (null).
    /// - Returns the cached pointed-to object if its `DataPtr()` still matches.
    /// - Otherwise constructs a struct view of `pointed_class` at `addr` and caches it.
    pub(super) fn get_boxed_pointer(
        &self,
        holder: &Value,
        owner: &Value,
        offset: i64,
        pointed_class: &str,
        cache_key: &str,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let addr = match crate::classes::buffer::read_number(
            owner,
            offset,
            crate::dll::NativeType::Ptr,
            line,
        )? {
            Value::Int(n) => n,
            other => other.to_number().unwrap_or(0.0) as i64,
        };
        let cached = if let Value::Object(h) = holder {
            h.borrow().value_of(cache_key)
        } else {
            None
        };
        if let Some(sp) = cached {
            if addr != 0 && self.struct_data_ptr(&sp, line) == Some(addr) {
                return Ok(sp);
            }
            if let Value::Object(h) = holder {
                h.borrow_mut().properties.remove(cache_key);
            }
        }
        if addr == 0 {
            return Ok(Value::Unset);
        }
        let view = self.the_struct_at(pointed_class, addr, line)?;
        if let (Value::Object(h), Value::Object(v)) = (holder, &view)
            && !SharedCell::ptr_eq(h, v) {
                put(&mut h.borrow_mut().properties, cache_key, view.clone());
            }
        Ok(view)
    }

    /// Write a boxed pointer slot matching upstream `Object::SetBoxedPointer`
    /// (`source/script_object.cpp`):
    /// - `unset` -> stores 0 and clears the cached object.
    /// - Instance of `pointed_class` (or any non-pointer struct when
    ///   `pointed_class == "struct"`) -> stores its `DataPtr()` and caches it.
    /// - Another pointer struct of compatible pointed class -> copies its stored
    ///   address (dereferenced `*(UINT_PTR*)DataPtr()`) and cached target.
    /// - `Struct.Array` (`structarray`) of `pointed_class` -> decays to pointer
    ///   to its first element and caches the array.
    /// - Any other value -> throws `TypeError`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_boxed_pointer(
        &self,
        holder: &Value,
        owner: &Value,
        offset: i64,
        pointed_class: &str,
        cache_key: &str,
        value: &Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let pointed_lower = pointed_class.to_lowercase();
        let (np, to_cache): (i64, Option<Value>) = if matches!(value, Value::Unset) {
            (0, None)
        } else if let Value::Object(v_obj) = value {
            let v_class = v_obj.borrow().class.clone();
            if v_class == "structarray" {
                let elem = v_obj
                    .borrow()
                    .value_of("array class")
                    .map(|v| v.to_text().to_lowercase())
                    .unwrap_or_default();
                let matches_elem = pointed_lower == "struct"
                    || elem == pointed_lower
                    || self
                        .class_chain(&elem)
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(&pointed_lower));
                if !matches_elem {
                    let expected = crate::classes::the_spelling_of(pointed_class);
                    let got = self.the_type_of(value);
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Expected a {expected} but got a {got}."),
                        line,
                    }));
                }
                let addr = self.struct_data_ptr(value, line).unwrap_or(0);
                (addr, if addr != 0 { Some(value.clone()) } else { None })
            } else if let Some(v_pointed) = self.pointed_class_of(&v_class) {
                let compat = pointed_lower == "struct"
                    || v_pointed == pointed_lower
                    || self
                        .class_chain(&v_pointed)
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(&pointed_lower));
                if !compat {
                    let expected = crate::classes::the_spelling_of(pointed_class);
                    let got = self.the_type_of(value);
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Expected a {expected} but got a {got}."),
                        line,
                    }));
                }
                let (v_owner, v_off) = self.struct_owner_and_offset(value);
                let addr = match crate::classes::buffer::read_number(
                    &v_owner,
                    v_off,
                    crate::dll::NativeType::Ptr,
                    line,
                )? {
                    Value::Int(n) => n,
                    other => other.to_number().unwrap_or(0.0) as i64,
                };
                let nested = v_obj.borrow().value_of("__ptr_cache").filter(|cached| {
                    addr != 0 && self.struct_data_ptr(cached, line) == Some(addr)
                });
                (addr, nested)
            } else if self.is_struct_instance(value)
                && (pointed_lower == "struct" || self.is_instance_of_struct(value, &pointed_lower))
            {
                let addr = self.struct_data_ptr(value, line).unwrap_or(0);
                (addr, if addr != 0 { Some(value.clone()) } else { None })
            } else {
                let expected = crate::classes::the_spelling_of(pointed_class);
                let got = self.the_type_of(value);
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: expected_the_class(&expected, &got),
                    line,
                }));
            }
        } else {
            let expected = crate::classes::the_spelling_of(pointed_class);
            let got = self.the_type_of(value);
            return Err(RuntimeFailure::Error(RuntimeError {
                message: expected_the_class(&expected, &got),
                line,
            }));
        };
        crate::classes::buffer::write_numbers(
            owner,
            offset,
            &[(crate::dll::NativeType::Ptr, Value::Int(np))],
            line,
        )?;
        if let Value::Object(h) = holder {
            match to_cache {
                Some(cached) => {
                    let is_self = matches!(&cached, Value::Object(c) if SharedCell::ptr_eq(h, c));
                    if !is_self {
                        put(&mut h.borrow_mut().properties, cache_key, cached);
                    } else {
                        h.borrow_mut().properties.remove(cache_key);
                    }
                }
                None => {
                    h.borrow_mut().properties.remove(cache_key);
                }
            }
        }
        Ok(())
    }

}

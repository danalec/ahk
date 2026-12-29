use super::*;

impl<'a> Runtime<'a> {
    /// A property of a value.
    /// Look up an own/inherited value property or parameterless accessor getter
    /// without invoking `__Get` meta-functions. Used when dispatching method calls
    /// to callable properties (`o.fn()`), so missing methods fall through directly
    /// to `__Call` without triggering `__Get`.
    pub(super) fn read_held_property_without_meta(
        &mut self,
        target: &Value,
        lower_name: &str,
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        let own = match target {
            Value::Object(object) => object.borrow().value_of(lower_name),
            _ => None,
        };
        if let Some(val) = own {
            let is_desc = matches!(&val, Value::Object(c) if c.borrow().class == DESCRIPTOR);
            if !is_desc {
                return Ok(Some(val));
            }
        }
        if let Some((defining, access)) = self.the_accessor_with_defining(target, lower_name)
            && access.parameters.is_empty()
            && let Some(getter) = &access.getter
        {
            return Ok(Some(self.call_the_body_of_an_accessor_in(
                &defining,
                target,
                &access,
                getter,
                line,
                &[],
                None,
            )?));
        }
        for base_obj in self.the_chain_of_the_bases(target) {
            if let Some(val) = base_obj.borrow().value_of(lower_name) {
                let is_desc = matches!(&val, Value::Object(c) if c.borrow().class == DESCRIPTOR);
                if !is_desc {
                    return Ok(Some(val));
                }
            }
        }
        if let Value::Object(object) = target {
            let class = object.borrow().class.clone();
            for c in self.class_chain(&class) {
                if let Some(Value::Object(proto)) = self.the_prototype_of(&c)
                    && let Some(val) = proto.borrow().value_of(lower_name)
                {
                    let is_desc =
                        matches!(&val, Value::Object(cell) if cell.borrow().class == DESCRIPTOR);
                    if !is_desc {
                        return Ok(Some(val));
                    }
                }
            }
        }
        Ok(None)
    }

    pub(crate) fn read_property(
        &mut self,
        target: &Value,
        name: &str,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        self.read_property_with(target, name, &[], line)
    }

    /// A property of a value, with the parameters of the access.
    ///
    /// The parameters are the ones between the brackets of the access:
    /// `x.y[z]` asks the `__Get` of `x.y` with the index `z`.
    pub(crate) fn read_property_with(
        &mut self,
        target: &Value,
        name: &str,
        params: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        self.read_property_fully(target, name, params, line)
            .map(|(value, _)| value)
    }

    /// A property of a value, with the parameters of the access.
    ///
    /// The answer says whether a meta-function answered it: the
    /// meta-function of a class handles the whole access, and the
    /// brackets of the access are its parameters.
    pub(super) fn read_property_fully(
        &mut self,
        target: &Value,
        name: &str,
        params: &[Value],
        line: u32,
    ) -> Result<(Value, bool), RuntimeFailure> {
        self.v1_set_return = None;
        // The proxy of the decision D6 answers before anything else: the
        // property syntax of `ThreadObj`, of `A_ParentThread` and of
        // `ObjShare` is the script of another thread.
        #[cfg(feature = "std")]
        if let Some(result) = crate::h::proxy::read(target, name, self, line) {
            return result.map(|value| (value, false));
        }
        // A critical object of the AHK_H answers the member of the object it
        // wraps, and the access is made in the critical section of its
        // record.
        #[cfg(feature = "std")]
        if let Some(result) = crate::h::critical::read(target, name, params, self, line) {
            return result.map(|value| (value, false));
        }
        // Measured on the test suite of KeySharp (the corpus scripts
        // `op-null-assign.ahk` and `class-ownprops.ahk`) and on the notes of
        // v2.1-alpha: in the dialect that carries the chain of the v2.1 the
        // member of the absent value is the absent value, and the read of it
        // does not fail. The chain `a?.b.c` short-circuits through every step
        // this way: each one answers the absent value, and the next one reads
        // the absent value of the one before it.
        if self.dialect.policy().parser.the_chain_may_be_skipped {
            match target {
                Value::Skipped => return Ok((Value::Skipped, false)),
                Value::Unset => return Err(self.the_failure_of_an_absent_value(line)),
                _ => {}
            }
        }
        // A virtual reference answers the value of the place it names. The
        // read goes through the same property path so an indexed reference
        // carries its arguments.
        if self.dialect.policy().parser.the_struct_keyword_is_known && name.eq_ignore_ascii_case("__value") {
            if let Some(value) = crate::classes::propref::read_value(target, self, line) {
                return value.map(|value| (value, false));
            }
            if let Value::Reference(reference) = target {
                if let Some(val) = self.read_reference_or_builtin(reference, line)?
                    && !matches!(val, Value::Unset)
                {
                    return Ok((val, false));
                }
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: "No value was returned.".to_string(),
                        line,
                    },
                    Detail {
                        what: "VarRef.Prototype.__Value.Get".to_string(),
                        extra: String::new(),
                    },
                ));
            }
        }
        if self.dialect.is_keysharp()
            && name.eq_ignore_ascii_case("name")
            && let Value::Reference(reference) = target
        {
            return Ok((Value::Text(reference.name.clone().into()), false));
        }
        // Fast path for `Buffer.Ptr` and `Buffer.Size` on live Buffer instances:
        // skips allocating property name strings and scanning class tables.
        if params.is_empty() {
            if let Some(number) = crate::classes::buffer::try_ptr_or_size(target, name) {
                return Ok((Value::Int(number), false));
            }
            if let Value::Object(object) = target {
                let key = the_borrowed_key(name);
                if &*key != "base" && &*key != "__class" {
                    let borrowed = object.borrow();
                    if borrowed.class != "prototype"
                        && !borrowed.properties.contains_key(CLASS_NAME)
                        && self.class_has_no_accessors(&borrowed.class)
                        && let Some(prop) = borrowed.properties.get(&*key)
                            && matches!(
                                prop.value,
                                Value::Int(_) | Value::Float(_) | Value::Text(_)
                            ) {
                                return Ok((prop.value.clone(), false));
                            }
                }
            }
        }
        // The name is written as the script wrote it, and the lookup is in
        // lower case: the tree does not know the case of a property.
        let written = name.to_string();
        let name = name.to_lowercase();
        // A struct instance answers its fields, its size and its address
        // before the members of its class are asked.
        if self.is_struct_instance(target)
            && let Some(result) = self.read_struct_property(target, &name, line) {
                return result.map(|value| (value, false));
            }
        // A structured array answers how many instances it holds.
        if name == "length"
            && let Value::Object(object) = target
                && object.borrow().class == "structarray" {
                    let count = object
                        .borrow()
                        .value_of("array count")
                        .map(|value| value.to_number().unwrap_or(0.0) as i64)
                        .unwrap_or(0);
                    return Ok((Value::Int(count), false));
                }
        // A struct class value answers its `.Ptr` pointer class in v2.1:
        // `Point.Ptr` returns a Class value representing a pointer to `Point`
        // for `DllCall`/`ComCall` by-reference and `VarRef` output parameters.
        if name == "ptr" && self.dialect.policy().parser.the_struct_keyword_is_known
            && let Some(class) = self.class_name_of(target) {
                let lower = class.to_lowercase();
                if !lower.ends_with(".ptr") {
                    self.resolve_struct_field_types(&lower, line)?;
                    let is_struct_cls = lower == "struct"
                        || crate::structs::numeric(&lower).is_some()
                        || self.classes.get(&lower).is_some_and(|d| d.is_struct);
                    if is_struct_cls {
                        let canonical = self.the_canonical_class_name(&lower);
                        let ptr_class = format!("{lower}.ptr");
                        let ptr_spelled = format!("{canonical}.Ptr");
                        let existing = self.class_values.borrow().get(&ptr_class).cloned();
                        let class_val = match existing {
                            Some(val) => val,
                            None => {
                                let mut properties: BTreeMap<String, Property> = BTreeMap::new();
                                put(&mut properties, CLASS_NAME, Value::Text(ptr_spelled.clone().into()));
                                put(&mut properties, "prototype", prototype_value(&ptr_spelled));
                                let val = Value::Object(SharedCell::new(Object {
                                    class: ptr_class.clone(),
                                    properties,
                                }));
                                self.class_values.borrow_mut().insert(ptr_class, val.clone());
                                val
                            }
                        };
                        return Ok((class_val, false));
                    }
                }
            }
        if name == "array"
            && self.dialect.policy().parser.the_struct_keyword_is_known
            && let Some(class) = self.class_name_of(target)
            && self.is_struct_class_key(&class.to_lowercase())
            && let Some(class_val) = self.class_value_of("struct.array")
        {
            return Ok((class_val, false));
        }
        // A struct class value answers its size: `Int32.Size` is 4.
        if name == "size" {
            if let Some(class) = self.class_name_of(target) {
                self.resolve_struct_field_types(&class, line)?;
                if let Some(layout) = self.the_struct_layout(&class) {
                    return Ok((Value::Int(layout.size as i64), false));
                }
            }
            // A structured array answers the size of the whole of it.
            if let Value::Object(object) = target
                && object.borrow().class == "structarray" {
                    let borrowed = object.borrow();
                    let stride = borrowed
                        .value_of("array stride")
                        .map(|value| value.to_number().unwrap_or(0.0) as i64)
                        .unwrap_or(0);
                    let count = borrowed
                        .value_of("array count")
                        .map(|value| value.to_number().unwrap_or(0.0) as i64)
                        .unwrap_or(0);
                    return Ok((Value::Int(stride.saturating_mul(count)), false));
                }
        }
        // The alpha.34 decay: a structured array gives the address of its
        // first item where a `Struct.Ptr` is expected, so `DllCall(..., a)`
        // passes the buffer of the array.
        if self.dialect.policy().parser.the_struct_keyword_is_known && name == "ptr"
            && let Value::Object(object) = target
                && object.borrow().class == "structarray" {
                    let (owner, offset) = self.struct_owner_and_offset(target);
                    if let Ok(place) = crate::classes::buffer::ptr_of(&owner, line) {
                        return Ok((Value::Int(place + offset), false));
                    }
                }
        let Value::Object(object) = target else {
            // Every value carries its class, and the class of a value
            // that is not an object is the kind of it.
            if name == "__class" {
                return Ok((Value::Text(self.the_class_of_the_value(target).into()), false));
            }
            if name == "base" && self.dialect.every_value_carries_its_class() {
                let prim_class = match target {
                    Value::Int(_) => Some("integer"),
                    Value::Float(_) => Some("float"),
                    Value::Text(_) => Some("string"),
                    Value::Reference(_) => Some("varref"),
                    _ => None,
                };
                if let Some(cls) = prim_class
                    && let Some(proto) = self.the_prototype_of(cls)
                {
                    return Ok((proto, false));
                }
            }
            // Walk prototype chain for properties defined onto primitive prototypes
            // (e.g. `DefineProp(String.Prototype, "Length", ...)`).
            for base_object in self.the_chain_of_the_bases(target) {
                let found = base_object.borrow().value_of(&name);
                if let Some(value) = found {
                    if let Some(answer) =
                        self.the_value_of_the_descriptor(&value, target, &written, line)?
                    {
                        return Ok((answer, false));
                    }
                    if self.dialect.policy().parser.the_chain_may_be_skipped && matches!(value, Value::Unset) {
                        return Err(self.the_failure_of_an_absent_value(line));
                    }
                    return Ok((value, false));
                }
            }
            // Measured on the binary of v1.1.37.02: the v1 does
            // not refuse the property of a value that is not an object, and
            // the answer is a blank text.
            if self.dialect.a_member_that_is_not_there_is_answered() {
                return Ok((Value::Text("".into()), false));
            }
            return Err(self.no_property(target, &written, line));
        };
        let class = object.borrow().class.clone();
        // The DynaCall of the AHK_H: a property that is read is the call of
        // the object with the name of the property for the first argument --
        // `Msg.NewText` is `Msg("NewText")`. The page says that the `base` and
        // the `__Class` are the properties of every object, and that a call
        // which wants them for an argument writes them in brackets.
        //
        // Measured on the binary of the v1-H: the point reads them the way
        // the brackets do -- `f.base`, `f.__Class`, `f.Base` and `f.__CLASS`
        // answer `-1` with `f := DynaCall("kernel32\MulDiv", "iii")`, the
        // same answer as `f["base"]` -- so under the h1 no name is left out.
        // Under the h2 the v2-H does not call: `Mul.base` is refused there
        // with 'This value of type "Prototype" has no property named "Ptr".'
        let the_h1_reads_every_name = self.dialect.policy().runtime.carries_the_native_calls
            && self.dialect.is_the_v1();
        if class == crate::h::dynacall::THE_CLASS
            && (the_h1_reads_every_name || (name != "base" && name != "__class"))
            && let Some(result) =
                crate::h::dynacall::called_with_the_name(target, &written, self, line)
        {
            return result.map(|value| (value, false));
        }
        // The prototype of a class holds the members of the class, and the
        // class that it is the prototype of is the one that answers for
        // them.
        //
        // Measured on the binary of v2.0.19: `Map.Prototype.Get`
        // is the method of the `Map`, and `Map.Prototype.Count` is refused.
        let owner = self.the_class_of_the_prototype(target);
        let members = owner.clone().unwrap_or_else(|| class.clone());
        // A property of the class cannot be read on the prototype of it: the
        // value is not an instance of the class.
        //
        // Measured on the binary of v2.0.19:
        // `Map.Prototype.Count` is refused with "Expected a Map but got a
        // Prototype.".
        if let Some(class) = &owner {
            let property = crate::classes::the_property_of_the_prototype(class, &name)
                .map(|spelled| spelled.to_string());
            if let Some(spelled) = property {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: expected_the_class(
                            &self.the_spelling_of_the_class(class),
                            "Prototype",
                        ),
                        line,
                    },
                    Detail {
                        what: self.the_name_of_a_member(class, &format!("{spelled}.Get")),
                        extra: String::new(),
                    },
                ));
            }
        }
        // A class type of the runtime has properties of its own, and it
        // owns the whole of them. A class value is not an instance of its
        // class, and the properties of the class do not answer it.
        //
        // Measured on the binary of v2.0.19: `Map.Count` is
        // refused with 'This value of type "Class" has no property named
        // "Count".'
        // The classes of the `ks` dialect answer their own properties on the
        // class value as well: `Int32.Size` is the size of the field of the
        // class, the way KeySharp answers it.
        let ks_class = self.dialect.carries_the_class_of_the_extension(&class);
        if self.class_name_of(target).is_none()
            || ks_class
            || self.dialect.the_class_value_hands_over_its_methods()
        {
            // A member that is read with the parameters of the access --
            // `m.Len[2]` -- is answered by the class itself: the brackets
            // are the parameters of the getter, and not an index of the
            // value of the property.
            if !params.is_empty()
                && let Some(result) =
                    crate::classes::property_with_params(&class, &name, params, target, self, line)
                {
                    return result.map(|value| (value, true));
                }
            if let Some(result) = crate::classes::property(&class, &name, target, self, line) {
                return result.map(|value| (value, false));
            }
            if let Some(base) = self.the_builtin_base_of(&class)
                && let Some(result) = crate::classes::property(&base, &name, target, self, line)
            {
                return result.map(|value| (value, false));
            }
        }
        // Own properties and `DefineProp` descriptors on an instance shadow
        // prototype accessors declared by the class (measured on v2.0.33:
        // `inst.DefineProp("X", {Get: ...})` or `{Value: ...}` overrides
        // `class C { X => 1 }`).
        if owner.is_none()
            && let Some(value) = object.borrow().value_of(&name)
        {
            if let Some(answer) =
                self.the_value_of_the_descriptor(&value, target, &written, line)?
            {
                return Ok((answer, false));
            }
            if self.dialect.policy().parser.the_chain_may_be_skipped
                && matches!(value, Value::Unset)
            {
                return Err(self.the_failure_of_an_absent_value(line));
            }
            return Ok((value, false));
        }
        // A property of the class that has a getter: the read of it is the
        // value of the getter.
        //
        // Measured on the binary of v2.0.19: `obj.value` is
        // the value of the getter of the property, and a property that has
        // no getter is not read.
        // Measured on the test suite of KeySharp (the corpus script
        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the parameters
        // of the access belong to the getter of a property that declares them,
        // and they are the index of the value of the property that declares
        // none -- `o.Items[1]` asks the getter of `Items` with one, and
        // `o.p[1]` is the item one of the value of `p`.
        let the_parameters_are_the_getters = self
            .the_accessor_of(target, &written)
            .map(|access| !access.parameters.is_empty())
            .unwrap_or(false);
        let given = if the_parameters_are_the_getters {
            params
        } else {
            &[][..]
        };
        if let Some(value) = self.the_value_of_an_accessor(target, &written, given, line)? {
            // Measured on the test suite of KeySharp (the corpus script
            // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the read of a
            // property that has no value is a failure -- `holder?.Prop` as a
            // statement is an `UnsetError` -- and the mark of the chain is the
            // one that tolerates it. The property that takes the parameters of
            // the access is the item of a value, and its answer is a value.
            if self.dialect.policy().parser.the_chain_may_be_skipped
                && !the_parameters_are_the_getters
                && matches!(value, Value::Unset)
            {
                return Err(self.the_failure_of_an_absent_value(line));
            }
            return Ok((value, the_parameters_are_the_getters));
        }
        if owner.is_some()
            && let Some(value) = object.borrow().value_of(&name)
        {
            // A property may be a descriptor: the getter of it is asked
            // for the value of the property.
            if let Some(answer) =
                self.the_value_of_the_descriptor(&value, target, &written, line)?
            {
                return Ok((answer, false));
            }
            // The same rule for a property that holds the absent value: the read
            // of it is a failure in the dialect that carries the chain, and the
            // mark is what tolerates it.
            if self.dialect.policy().parser.the_chain_may_be_skipped && matches!(value, Value::Unset) {
                return Err(self.the_failure_of_an_absent_value(line));
            }
            return Ok((value, false));
        }
        // In v1, plain objects with a `base` chain and subclasses whose base
        // class defines `__Get` invoke `__Get` meta-handlers stored on each
        // `base` BEFORE falling back to inherited base properties or `base`.
        // Measured on AutoHotkey v1.1.37.02 and h-v1 1.1.37.02-H: `Sub.s`
        // triggers `Base.__Get(Sub, "s")`, `Base.s` reads own key `s` (10),
        // and `s.base` triggers `Base.__Get(s, "base")`.
        if self.dialect.is_the_v1() && name != "__class" {
            let has_own = object.borrow().value_of(&name).is_some();
            if !has_own && object.borrow().value_of(BASE).is_some() {
                let mut flat = Vec::with_capacity(1 + params.len());
                flat.push(Value::Text(written.clone().into()));
                flat.extend(params.iter().cloned());
                for base_obj in self.the_chain_of_the_bases(target) {
                    let handler = base_obj.borrow().value_of("__get");
                    if let Some(handler) = handler
                        && self.is_a_function(&handler)
                    {
                        let ans = self.call_the_function(&handler, target, &flat, line)?;
                        if self.last_call_returned_value {
                            return Ok((ans, true));
                        }
                    }
                }
            } else if !has_own && let Some(class_name) = self.class_name_of(target) {
                let mut flat = Vec::with_capacity(1 + params.len());
                flat.push(Value::Text(written.clone().into()));
                flat.extend(params.iter().cloned());
                for ancestor in self.class_chain(&class_name).into_iter().skip(1) {
                    if let Some(def) = self.classes.get(&ancestor)
                        && let Some(method) = def.methods.get("__get").cloned()
                    {
                        let ans = self.call_method_with(
                            &Text::from_str_slice(&ancestor),
                            &method,
                            target,
                            &flat,
                            line,
                        )?;
                        if self.last_call_returned_value {
                            return Ok((ans, true));
                        }
                    }
                }
            } else if name == "base"
                && !has_own
                && owner.is_none()
                && self.class_name_of(target).is_none()
            {
                let mut flat = Vec::with_capacity(1 + params.len());
                flat.push(Value::Text(written.clone().into()));
                flat.extend(params.iter().cloned());
                for (defining, method) in self.find_all_methods_in(&class, "__get", false) {
                    let ans = self.call_method_with(&defining, &method, target, &flat, line)?;
                    if self.last_call_returned_value {
                        return Ok((ans, true));
                    }
                }
            }
        }
        // The base chain: a property that the prototype -- or a base of it --
        // owns is a property of the object too. v2 reads the own properties
        // of every base in the chain, and this is how a member grafted onto
        // `Class.Prototype` reaches the instances of the class.
        //
        // Measured on the binary of v2.0.33: `Base.Prototype.X
        // := 5` and then `Base().X` is 5.
        {
            let mut base = self.the_base_of_the_value(target);
            let mut depth = 0;
            while let Some(current) = base {
                if depth >= 64 {
                    break;
                }
                depth += 1;
                if let Value::Object(base_object) = &current
                    && let Some(value) = base_object.borrow().value_of(&name) {
                        if let Some(answer) =
                            self.the_value_of_the_descriptor(&value, target, &written, line)?
                        {
                            return Ok((answer, false));
                        }
                        if self.dialect.policy().parser.the_chain_may_be_skipped
                            && matches!(value, Value::Unset)
                        {
                            return Err(self.the_failure_of_an_absent_value(line));
                        }
                        return Ok((value, false));
                    }
                base = self.the_base_of_the_value(&current);
            }
        }
        // The static of a class of the v1 is a member of the instance of it:
        // the `This.MaxOptions` of a method reads the static of the class.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // the `Static MaxOptions := 10` of a class is read by the
        // `This.MaxOptions` of a method of it, and the instance of the class
        // sees it.
        if self
            .dialect
            .the_static_of_a_class_is_a_member_of_the_instance()
            && let Some(value) = self.the_static_of_the_class_of_the_value(target, &name) {
                return Ok((value, false));
            }
        // The static methods of a class are its own properties, and v2
        // hands them over as values.
        //
        // Measured on the binary of v2.0.19: `Map.Call` is a
        // function whose name is "Map.Call".
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // class that a class holds is a member of the instance of it too:
        // the `o.D` is the class that C holds.
        if self.dialect.the_nested_class_is_a_member_of_the_instance()
            && let Some(value) = self.the_class_that_the_v1_holds(target, &name) {
                return Ok((value, false));
            }
        if self.class_name_of(target).is_some() {
            if let Some(value) = self.the_static_method_of_a_class_value(target, &name, line)? {
                return Ok((value, false));
            }
            // Every class has an initialiser, and it is a member of the
            // class value.
            //
            // Measured on the binary of v2.0.19: `Map.__Init`
            // is a function whose name is empty, and `C.__Init` is one
            // whose name is "C.__Init".
            if name == "__init" {
                return Ok((self.the_init_of_a_class_value(target), false));
            }
            // The classes that a class holds are its own properties.
            //
            // Measured on the binary of v2.0.19: `Outer.Inner`
            // is the class value of the class inside `Outer`.
            if let Some(value) = self.the_class_that_a_class_holds(target, &name) {
                return Ok((value, false));
            }
        }
        // The base of an object is a property of every object, and the
        // base of a class is a property of every class.
        //
        // Measured on the binary of v2.0.19: the base of
        // an object is the prototype of its class, the base of a class
        // is the class that it extends, and the base of a prototype is
        // the prototype of the class that it extends.
        if name == "base" {
            if let Some(stored) = self.stored_base_of(target) {
                return Ok((
                    match stored {
                        Value::Object(_) => stored,
                        _ => Value::Text("".into()),
                    },
                    false,
                ));
            }
            // The base of an object of the v1 is the class of it: the
            // statics of the class are read through it.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02: the
            // `o.Base` of a script whose `o` is an instance of a class is
            // the class of it, and the `o.Base.MaxOptions` is the
            // `Static MaxOptions` of it.
            if self.dialect.the_base_of_an_object_is_the_class_of_it()
                && let Some(class_value) = self.the_class_of_an_instance(target) {
                    return Ok((class_value, false));
                }
            if let Some(base) = self.the_base_of_the_value(target) {
                return Ok((base, false));
            }
        }
        // Every value carries its class.
        if name == "__class" {
            return Ok((Value::Text(self.the_class_of_the_value(target).into()), false));
        }
        // A method of the class is a value: v2 hands it over as a
        // function whose first parameter is `this`. A class is not an
        // instance, and its methods are not handed over.
        if self.class_name_of(target).is_none()
            || self.dialect.the_class_value_hands_over_its_methods()
        {
            // A static method is not a member of an instance, and it is not
            // a member of the prototype of the class either.
            //
            // Measured on the binary of v2.0.19: `obj.Say` is
            // refused with 'This value of type "C" has no property named
            // "Say".', and the prototype of the class refuses it the same
            // way.
            if let Some((defining, method)) = self.find_the_instance_method_in(&members, &name) {
                return Ok((self.method_reference(&defining, &method), false));
            }

            // A method of a class type of the runtime is a value too: v2
            // hands it over as a function whose first parameter is
            // `this`.
            let v2_1 = self.dialect.policy().parser.the_struct_keyword_is_known;
            if let Some((spelled, min, max, is_variadic)) =
                crate::classes::the_method_of_in_dialect(&members, &name, v2_1).or_else(|| {
                    self.the_extension_method(&members, &name)
                        .map(|(s, mn, mx)| (s, mn, mx, false))
                })
            {
                let reference = self.method_reference_of_a_class_type_with(
                    &members,
                    spelled,
                    min,
                    max,
                    is_variadic,
                );
                return Ok((reference, false));
            }
            // A method of the base object is a value too, and every object
            // has it.
            //
            // Measured on the binary of v2.0.19:
            // `o.Clone` is a function whose name is "Object.Prototype.Clone",
            // and `o.HasProp` is one whose name is "HasProp".
            if crate::classes::the_base_object_has_the_method(&name) {
                let spelled = crate::classes::the_name_of_a_method_of_the_base_object(&name);
                let (min, max) = crate::classes::the_arity_of("object", &name).unwrap_or((0, 0));
                let reference =
                    self.method_reference_of_the_base_object(&spelled, &name, min + 1, max + 1);
                return Ok((reference, false));
            }
        }
        // `__Get` is asked when the property is not there. v2 passes
        // `(Name, ParamsArray)`; v1 passes the key(s) flat (`__Get(Key1, ...)`),
        // walking parent `__Get` handlers until one executes an explicit `return <expr>`.
        let get_meta_class = self
            .the_class_of_the_prototype(target)
            .unwrap_or_else(|| class.clone());
        if self.dialect.is_the_v1() {
            let mut flat = Vec::with_capacity(1 + params.len());
            flat.push(Value::Text(written.clone().into()));
            flat.extend(params.iter().cloned());
            for (defining, method) in self.find_all_methods_in(&get_meta_class, "__get", false) {
                let value = self.call_method_with(&defining, &method, target, &flat, line)?;
                if self.last_call_returned_value {
                    return Ok((value, true));
                }
            }
        } else if let Some((defining, method)) = self.find_the_instance_method_in(&get_meta_class, "__get") {
            let params = self.the_params(params, line)?;
            let args = vec![Value::Text(written.into()), params];
            let value = self.call_method_with(&defining, &method, target, &args, line)?;
            return Ok((value, true));
        }
        // The default value of the AHK_H: the `#DefineDefaultObjectValue`
        // of the script, for an object that has none of its own.
        if let Some(value) = self.the_default_value_of_an_object(target) {
            return Ok((value, false));
        }
        // Measured on the binary of v1.1.37.02: the v1 does
        // not refuse the property that an object does not have, and the
        // answer is a blank text.
        if self.dialect.a_member_that_is_not_there_is_answered() {
            return Ok((Value::Text("".into()), false));
        }
        Err(self.no_property(target, &written, line))
    }

    /// The value that answers for a property or an item that an object does
    /// not have: the `DefineDefault` of the object, or the
    /// `#DefineDefaultObjectValue` of the script.
    ///
    /// `None` is the plain behaviour: the refusal. Only the dialects that
    /// carry the mechanism ask, and only for the three classes the page
    /// names -- an object, a map and an array: for any other value the
    /// refusal stays the refusal.
    ///
    /// **Not measured against the fork** (the release binary of the v2-H
    /// does not start on the host of this round): the order of the value
    /// beside the `Default` property of the v2 -- the property the script
    /// wrote wins, in `classes::map` and `classes::array` -- and the place
    /// of an array that is there and has no value of its own, which the
    /// value answers the way the property does.
    pub(crate) fn the_default_value_of_an_object(&self, target: &Value) -> Option<Value> {
        if !self.dialect.policy().runtime.carries_the_default_of_an_object {
            return None;
        }
        let Value::Object(object) = target else {
            return None;
        };
        let class = object.borrow().class.clone();
        if !matches!(class.as_str(), "object" | "map" | "array") {
            return None;
        }
        let own = object.borrow().value_of(THE_DEFAULT_OF_AN_OBJECT);
        match own {
            Some(Value::Unset) => None,
            Some(value) => Some(value),
            // The page names one directive for each of the three classes
            // (`#DefineDefaultObjectValue`, `…ArrayValue`, `…MapValue`), and
            // each one answers for its own class.
            None => match class.as_str() {
                "object" => self.default_of_an_object.clone(),
                "array" => self.default_of_an_array.clone(),
                "map" => self.default_of_a_map.clone(),
                _ => None,
            },
        }
    }

    /// The way the keys of the maps that follow are compared: the
    /// `#MapCaseSense` of the AHK_H. `None` is the plain behaviour, which is
    /// the case that matters.
    pub(crate) fn the_case_sense_of_the_maps(&self) -> Option<crate::classes::map::CaseSense> {
        self.case_sense_of_the_maps
    }

    /// The pairs of the own properties of a plain object, the way `OwnProps`
    /// gives them: the keys the tree keeps for itself are not there.
    ///
    /// `None` is the answer for a value that is not an object of the class
    /// `object`.
    pub(crate) fn the_own_pairs_of_an_object(&self, target: &Value) -> Option<Vec<(Value, Value)>> {
        let Value::Object(object) = target else {
            return None;
        };
        let borrowed = object.borrow();
        if borrowed.class != "object" {
            return None;
        }
        let mut pairs: Vec<(Value, Value)> = Vec::new();
        for (key, property) in borrowed.properties.iter() {
            if key.as_str() == BASE
                || key.as_str() == CLASS_NAME
                || key.as_str() == "prototype"
                || key.starts_with('\u{1}')
                || !property.enumerable
            {
                continue;
            }
            pairs.push((
                Value::Text(property.name.clone().into()),
                property.value.clone(),
            ));
        }
        Some(pairs)
    }

    /// A property of a value that is written.
    pub(crate) fn write_property(
        &mut self,
        target: &Value,
        name: &str,
        value: Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        self.write_property_with(target, name, &[], value, line)
    }

    /// A property of a value that is written, with the parameters of the
    /// access.
    ///
    /// The parameters are the ones between the brackets of the access.
    pub(crate) fn write_property_with(
        &mut self,
        target: &Value,
        name: &str,
        params: &[Value],
        value: Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        self.v1_set_return = None;
        // The proxy of the decision D6 answers before anything else: the
        // write of a property of `ThreadObj`, of `A_ParentThread` or of the
        // proxy of `ObjShare` is a write of the script of another thread.
        #[cfg(feature = "std")]
        if let Some(result) = crate::h::proxy::write(target, name, &value, self, line) {
            return result;
        }
        // A critical object of the AHK_H writes the member of the object it
        // wraps, and the access is made in the critical section of its
        // record.
        #[cfg(feature = "std")]
        if let Some(result) =
            crate::h::critical::write(target, name, params, &value, self, line)
        {
            return result;
        }
        // Measured on the test suite of KeySharp (the corpus script
        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the write of a
        // member of the absent value is not written at all in the dialect that
        // carries the chain of the v2.1 -- `o?.w := 7` writes nothing when `o`
        // has no value, and it does not fail.
        if self.dialect.policy().parser.the_chain_may_be_skipped {
            match target {
                Value::Skipped => return Ok(()),
                Value::Unset => return Err(self.the_failure_of_an_absent_value(line)),
                _ => {}
            }
        }
        // A write through `__Value` of a virtual reference goes to the place
        // the reference names, and not to a property of the reference.
        if self.dialect.policy().parser.the_struct_keyword_is_known && name.eq_ignore_ascii_case("__value") {
            if let Some(result) =
                crate::classes::propref::write_value(target, value.clone(), self, line)
            {
                return result.map(|_| ());
            }
            if matches!(target, Value::Reference(_)) {
                self.write_reference_checked(target, value, line)?;
                return Ok(());
            }
        }
        if self.dialect.is_keysharp()
            && name.eq_ignore_ascii_case("name")
            && matches!(target, Value::Reference(_))
        {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Property is read-only.".to_string(),
                line,
            }));
        }
        // Fast path for overwriting an existing plain scalar property on a
        // plain `Object` or accessor-free user class instance with zero
        // string allocations.
        if params.is_empty() && !matches!(value, Value::Unset)
            && let Value::Object(object) = target {
                let key = the_borrowed_key(name);
                if &*key != "base" && &*key != "__class" {
                    let mut borrowed = object.borrow_mut();
                    if borrowed.class != "prototype"
                        && !borrowed.properties.contains_key(CLASS_NAME)
                        && self.class_has_no_accessors(&borrowed.class)
                        && let Some(prop) = borrowed.properties.get_mut(&*key)
                            && matches!(
                                prop.value,
                                Value::Int(_) | Value::Float(_) | Value::Text(_)
                            ) {
                                prop.value = value;
                                return Ok(());
                            }
                }
            }
        let written = name.to_string();
        let name = name.to_lowercase();
        // A field of a struct instance is written into its memory.
        if self.is_struct_instance(target) && self.write_struct_field(target, &name, &value, line)? {
            return Ok(());
        }
        let Value::Object(object) = target else {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 does not refuse the write of a property of a value that
            // is not an object: the `a.b := 5` is accepted when the `a` is
            // not an object, and the write is dropped.
            if self
                .dialect
                .the_write_of_a_property_of_a_value_that_is_not_an_object_is_dropped()
            {
                return Ok(());
            }
            // The class of a value that is not an object cannot be
            // written: v2 says that the property is read-only.
            if name == "__class" {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: "Property is read-only.".to_string(),
                        line,
                    },
                    Detail {
                        what: String::new(),
                        extra: written,
                    },
                ));
            }
            return Err(self.no_property(target, &written, line));
        };
        let class = object.borrow().class.clone();
        // A class value is not an instance of its class: the properties of
        // the class do not answer it, and a property of the class value is
        // a property of the class value itself.
        //
        // Measured on the binary of v2.0.19: `Map.Count` may
        // be written, and `Map.HasProp` may not.
        if self.class_name_of(target).is_some() {
            return self.write_the_property_of_a_class_value(
                target, &class, &name, &written, params, value, line,
            );
        }
        // The base of an object is written the way the `ObjSetBase` built-in
        // writes it: the value has to be an object, and the base of an
        // object of a class type of the runtime cannot be written.
        //
        // Measured on the binary of v2.0.19: `m.Base := 1` is
        // refused with "Expected an Object but got an Integer." and the
        // `What` "ObjSetBase".
        if name == "base" {
            if self.dialect.is_the_v1() {
                if !matches!(value, Value::Object(_)) {
                    self.v1_clear_base_of(target);
                    return Ok(());
                }
            } else if !matches!(value, Value::Object(_)) {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: expects_a_kind(TypeName::Object, &value),
                        line,
                    },
                    Detail {
                        what: "ObjSetBase".to_string(),
                        extra: value.to_text(),
                    },
                ));
            }
            let base = value.clone();
            return self.set_base_of(target, base, line).map_err(|error| {
                RuntimeFailure::Detailed(
                    error,
                    Detail {
                        what: "ObjSetBase".to_string(),
                        extra: String::new(),
                    },
                )
            });
        }
        // The members of the prototype of a class are read-only: the class
        // holds them, and the prototype is not the one that has them.
        //
        // Measured on the binary of v2.0.19: `Map.Prototype.Count := 5`
        // is refused with "Property is read-only." and the name of the member
        // in the `Extra`. A name that the prototype does not own is written,
        // and it becomes an own property of the prototype.
        if let Some(class) = self.the_class_of_the_prototype(target)
            && self.the_prototype_has_the_member(&class, &name) {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: "Property is read-only.".to_string(),
                        line,
                    },
                    Detail {
                        what: String::new(),
                        extra: written.clone(),
                    },
                ));
            }
        // Measured on the binary of v2.1-alpha.39: the prototype of a struct
        // takes a property the script adds to it, the way the prototype of
        // any other class does; the members the prototype owns stay
        // read-only.
        // A class type of the runtime owns the whole of its properties.
        //
        // Measured on the binary of v2.0.19: the property that
        // the class owns and that may not be written is refused with
        // "Property is read-only.", the name of the property is in the
        // `Extra`, and the `What` is empty.
        if crate::classes::the_property_is_read_only(&class, &name) {
            return Err(RuntimeFailure::Detailed(
                RuntimeError {
                    message: "Property is read-only.".to_string(),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: written,
                },
            ));
        }
        if let Some(result) = crate::classes::set_property_with_params(
            &class,
            &name,
            params,
            target,
            value.clone(),
            self,
            line,
        ) {
            return result;
        }
        if let Some(result) =
            crate::classes::set_property(&class, &name, target, value.clone(), self, line)
        {
            return result;
        }
        if let Some(base) = self.the_builtin_base_of(&class)
            && let Some(result) =
                crate::classes::set_property(&base, &name, target, value.clone(), self, line)
        {
            return result;
        }
        // Own `DefineProp` descriptors and own value properties on an instance
        // shadow prototype accessors declared by the class (measured on v2.0.33:
        // `inst.DefineProp("X", {Get, Set})` overrides a read-only class getter).
        let current = object.borrow().value_of(&name);
        let has_own_prop = current.is_some();
        if let Some(current) = current
            && self.is_a_descriptor(&current) {
                return self.the_write_of_the_descriptor(&current, target, value, &written, line);
            }
        // A property of the class that has a setter: the write of it calls
        // the setter.
        //
        // Measured on the binary of v2.0.19: a property that
        // has no setter is not written, and the write of it is refused with
        // "Property is read-only.".
        if !has_own_prop
            && self.the_write_of_an_accessor(target, &written, params, value.clone(), line)?
        {
            return Ok(());
        }
        // Walk the base chain for dynamic property descriptors defined on a
        // prototype via `DefineProp(C.Prototype, name, {get, set, call})`.
        // An existing own value property (e.g. from `{Clone: 1}` or
        // `DefineProp(obj, name, {Value: 2})`) shadows base methods and
        // read-only descriptors, so only consult the base chain when `target`
        // does not already own `name`.
        if !has_own_prop {
            let mut base = self.the_base_of_the_value(target);
            let mut depth = 0;
            while let Some(current_base) = base {
                if depth >= 64 {
                    break;
                }
                depth += 1;
                if let Value::Object(base_object) = &current_base
                    && let Some(desc) = base_object.borrow().value_of(&name) {
                        if let Some(members) = self.the_members_of_a_descriptor(&desc)
                            && (members.contains_key("set")
                                || (!members.contains_key("value")
                                    && (members.contains_key("get")
                                        || (!self.dialect.is_the_v1()
                                            && members.contains_key("call")))))
                            {
                                return self.the_write_of_the_descriptor(
                                    &desc, target, value, &written, line,
                                );
                            }
                        break;
                    }
                base = self.the_base_of_the_value(&current_base);
            }
            // Measured on the binaries of v2.0.33 and v2.1-alpha.40: methods
            // on a class prototype (script methods, built-in class methods,
            // and Object/Any base methods) are read-only properties when
            // assigned on an instance (`inst.Foo := 2` / `a.Push := 2` /
            // `o.Clone := 1` -> "Property is read-only."). In v1.1.37.02,
            // assigning over a method name creates an own property instead.
            if !self.dialect.is_the_v1()
                && self.class_name_of(target).is_none()
                && self.the_class_of_the_prototype(target).is_none()
            {
                let is_readonly_method = self.find_the_instance_method_in(&class, &name).is_some()
                    || crate::classes::the_method_of(&class, &name)
                        .or_else(|| self.the_extension_method(&class, &name))
                        .is_some()
                    || self
                        .the_builtin_base_of(&class)
                        .is_some_and(|base| crate::classes::the_method_of(&base, &name).is_some())
                    || (crate::classes::the_base_object_has_the_method(&name)
                        && !(self.is_non_object_struct(target)
                            && super::methods::is_object_only_base_method(&name)));
                if is_readonly_method {
                    return Err(RuntimeFailure::Detailed(
                        RuntimeError {
                            message: "Property is read-only.".to_string(),
                            line,
                        },
                        Detail {
                            what: String::new(),
                            extra: written,
                        },
                    ));
                }
            }
        }
        // A property the class declares is written straight away. The
        // others are the ones `__Set` is asked about, and it is the one
        // that keeps the value: a class that writes a property of its
        // own inside `__Set` would otherwise call itself for ever.
        // In v1, `__Set` is only invoked for unknown keys (not existing own
        // keys) and receives `(Key1, ..., Value)` flat without a Params array.
        // Both v1 and v2 invoke `__Set` when writing a property that does not
        // yet exist as an own property on the instance (including during
        // `__Init` for class field initializers). Existing own value properties
        // are overwritten directly without re-entering `__Set`.
        let has_own = object.borrow().properties.contains_key(&name);
        if !has_own
            && self.dialect.is_the_v1()
            && object.borrow().value_of(BASE).is_some()
        {
            let mut flat = Vec::with_capacity(2 + params.len());
            flat.push(Value::Text(written.clone().into()));
            flat.extend(params.iter().cloned());
            flat.push(value.clone());
            for base_obj in self.the_chain_of_the_bases(target) {
                let handler = base_obj.borrow().value_of("__set");
                if let Some(handler) = handler
                    && self.is_a_function(&handler)
                {
                    let ret = self.call_the_function(&handler, target, &flat, line)?;
                    if self.last_call_returned_value {
                        self.v1_set_return = Some(ret);
                        return Ok(());
                    }
                }
            }
        }
        let set_meta_class = self
            .the_class_of_the_prototype(target)
            .unwrap_or_else(|| class.clone());
        if !has_own {
            if self.dialect.is_the_v1() {
                let mut flat = Vec::with_capacity(2 + params.len());
                flat.push(Value::Text(written.clone().into()));
                flat.extend(params.iter().cloned());
                flat.push(value.clone());
                for (defining, method) in self.find_all_methods_in(&set_meta_class, "__set", false)
                {
                    let ret = self.call_method_with(&defining, &method, target, &flat, line)?;
                    if self.last_call_returned_value {
                        self.v1_set_return = Some(ret);
                        return Ok(());
                    }
                }
            } else if let Some((defining, method)) = self.find_method_in(&set_meta_class, "__set") {
                // `__Set` takes the name of the property, the parameters
                // of the access, and the value that is written.
                let params = self.the_params(params, line)?;
                let args = vec![Value::Text(written.into()), params, value];
                self.call_method_with(&defining, &method, target, &args, line)?;
                return Ok(());
            }
        }
        // The name of the property is the one that the script wrote.
        // Measured on 2026-11-28 on AutoHotkey v2.0.33: assigning `unset` to a
        // value property (`o.a := unset`) deletes the own property from the
        // object (and is a no-op if it was absent).
        if name == "__delete" {
            self.has_destructors = true;
        }
        let replaced_old = if matches!(value, Value::Unset) {
            object.borrow_mut().properties.remove(&name).map(|p| p.value)
        } else {
            let note = {
                let borrowed = object.borrow();
                self.dialect.is_the_v1()
                    && borrowed.class.is_empty()
                    && !borrowed.properties.contains_key(&name)
            };
            if note {
                let count = the_count_of_the_v1_fields(&object.borrow());
                note_the_insert_of_a_v1_field(object, count);
            }
            let old = object.borrow().properties.get(&name).map(|p| p.value.clone());
            put(&mut object.borrow_mut().properties, &written, value);
            old
        };
        if let Some(old) = replaced_old {
            self.maybe_destroy_value(old);
        }
        Ok(())
    }

    /// A property of a class value, written.
    ///
    /// Measured on the binary of v2.0.19: the static methods
    /// of a class are read-only, the base of a class is written the way
    /// the `ObjSetBase` built-in writes it, and every other name is a
    /// property of the class value itself.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn write_the_property_of_a_class_value(
        &mut self,
        target: &Value,
        class: &str,
        name: &str,
        written: &str,
        params: &[Value],
        value: Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        // The static methods of a class are read-only: `Map.HasProp` is a
        // method of the class and not of an instance of it.
        //
        // Measured on the binary of v2.0.19: the write of a
        // static method of a class of the script is refused as well.
        if self
            .the_static_methods_of_a_class_value(target)
            .contains(&name.to_string())
        {
            return Err(RuntimeFailure::Detailed(
                RuntimeError {
                    message: "Property is read-only.".to_string(),
                    line,
                },
                Detail {
                    what: String::new(),
                    extra: written.to_string(),
                },
            ));
        }
        // The base of a class is written the way the `ObjSetBase` built-in
        // writes it: the value has to be an object.
        //
        // Measured on the binary of v2.0.19: `c.Base := 1` is
        // refused with "Expected an Object but got an Integer." and the
        // `What` "ObjSetBase".
        if name == "base" {
            if self.dialect.is_the_v1() {
                if !matches!(value, Value::Object(_)) {
                    self.v1_clear_base_of(target);
                    return Ok(());
                }
            } else if !matches!(value, Value::Object(_)) {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: expects_a_kind(TypeName::Object, &value),
                        line,
                    },
                    Detail {
                        what: "ObjSetBase".to_string(),
                        extra: value.to_text(),
                    },
                ));
            }
            let base = value.clone();
            return self.set_base_of(target, base, line).map_err(|error| {
                RuntimeFailure::Detailed(
                    error,
                    Detail {
                        what: "ObjSetBase".to_string(),
                        extra: String::new(),
                    },
                )
            });
        }
        let Value::Object(object) = target else {
            return Err(self.no_property(target, written, line));
        };
        // An own descriptor added via `DefineProp` on the class value shadows
        // any static accessor defined on the class or its base. Release the
        // borrow before invoking a user setter that may mutate `this`.
        let own_current = object.borrow().value_of(name);
        if let Some(current) = own_current
            && self.is_a_descriptor(&current) {
                return self.the_write_of_the_descriptor(&current, target, value, written, line);
            }
        // A property of the class that has a setter: the write of it calls
        // the setter.
        //
        // Measured on the binary of v2.0.19: the static
        // property of a class that has a setter is written through it.
        if self.the_write_of_an_accessor(target, written, params, value.clone(), line)? {
            return Ok(());
        }
        // A property the class declares is written straight away. The
        // others are the ones `__Set` is asked about.
        let v1_has_own =
            self.dialect.is_the_v1() && object.borrow().properties.contains_key(name);
        if !v1_has_own && !self.declares_property(class, name) {
            if self.dialect.is_the_v1() {
                let args = vec![Value::Text(written.to_string().into()), value.clone()];
                for (defining, method) in self.find_all_methods_in(class, "__set", false) {
                    self.call_method_with(&defining, &method, target, &args, line)?;
                    if self.last_call_returned_value {
                        return Ok(());
                    }
                }
            } else if let Some((defining, method)) = self.find_method_in(class, "__set") {
                let params = self.the_params(params, line)?;
                let args = vec![Value::Text(written.to_string().into()), params, value];
                self.call_method_with(&defining, &method, target, &args, line)?;
                return Ok(());
            }
        }
        // The name of the property is the one that the script wrote.
        if matches!(value, Value::Unset) {
            object.borrow_mut().properties.remove(name);
        } else {
            put(&mut object.borrow_mut().properties, written, value);
        }
        Ok(())
    }

    /// The parameters of an access, as an array.
    ///
    /// v2 hands them to the meta-functions as an array, and it is empty
    /// when the access has no parameters.
    pub(super) fn the_params(&mut self, params: &[Value], line: u32) -> Result<Value, RuntimeFailure> {
        match crate::classes::construct("array", params, self, line) {
            Some(result) => result,
            None => Ok(Value::List(params.to_vec())),
        }
    }

    /// Whether a class declares a property.
    pub(super) fn declares_property(&self, class: &str, name: &str) -> bool {
        let name = name.to_lowercase();
        self.class_chain(class).iter().any(|class| {
            self.classes
                .get(class)
                .map(|definition| {
                    definition
                        .properties
                        .iter()
                        .any(|property| property.name.to_lowercase() == name)
                })
                .unwrap_or(false)
        })
    }

    /// The property of the class that has a getter or a setter.
    ///
    /// Measured on the binary of v2.0.19: a class may
    /// declare a property with a getter and a setter, and the properties
    /// of the base are the ones of the instances too. A class value has the
    /// static properties of the class, and the properties of the instances
    /// are not its own.
    pub(super) fn find_accessor_in(&self, class: &str, name: &str, is_static: bool) -> Option<(String, AccessDef)> {
        let lower = name.to_lowercase();
        for c in self.class_chain(class) {
            let Some(definition) = self.classes.get(&c) else {
                continue;
            };
            let Some(access) = definition.accessors.get(&lower) else {
                continue;
            };
            if access.is_static == is_static {
                return Some((c, access.clone()));
            }
        }
        None
    }

    pub(super) fn the_accessor_with_defining(&self, target: &Value, name: &str) -> Option<(String, AccessDef)> {
        let lower = name.to_lowercase();
        let (class, is_static) = match self.class_name_of(target) {
            Some(class) => (class, true),
            None => {
                let class = match self.the_class_of_the_prototype(target) {
                    Some(class) => class,
                    None => match target {
                        Value::Object(object) => object.borrow().class.clone(),
                        _ => return None,
                    },
                };
                (class, false)
            }
        };
        if let Some(found) = self.find_accessor_in(&class, &lower, is_static) {
            return Some(found);
        }
        if !is_static
            && let Value::Object(_) = target
        {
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
                let base_info = {
                    let borrowed = base_obj.borrow();
                    if borrowed.class == "prototype" {
                        borrowed
                            .value_ref(CLASS_NAME)
                            .map(|n| (n.to_text().to_lowercase(), false))
                    } else if borrowed.properties.contains_key(CLASS_NAME) {
                        borrowed
                            .value_ref(CLASS_NAME)
                            .map(|n| (n.to_text().to_lowercase(), true))
                    } else {
                        Some((borrowed.class.clone(), false))
                    }
                };
                if let Some((bc, base_is_class)) = base_info
                    && let Some(found) = self.find_accessor_in(&bc, &lower, base_is_class)
                {
                    return Some(found);
                }
                cur_base = self.the_base_of_the_value(&cur_val);
            }
        }
        None
    }

    pub(super) fn the_accessor_of(&self, target: &Value, name: &str) -> Option<AccessDef> {
        self.the_accessor_with_defining(target, name).map(|(_, a)| a)
    }

    /// The value of a property that has a getter.
    ///
    /// Measured on the binary of v2.0.19: the read of the
    /// property is the value of the getter, and a property that has no
    /// getter is not read.
    pub(super) fn the_value_of_an_accessor(
        &mut self,
        target: &Value,
        name: &str,
        params: &[Value],
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        let Some((defining, access)) = self.the_accessor_with_defining(target, name) else {
            return Ok(None);
        };
        let Some(getter) = &access.getter else {
            return Err(self.no_property(target, name, line));
        };
        // Measured on the test suite of KeySharp (the corpus script
        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the property
        // that takes parameters -- `Items[Index] => unset` -- is read with the
        // parameters of the access, and they are the parameters of the getter.
        let value = self.call_the_body_of_an_accessor_in(
            &defining, target, &access, getter, line, params, None,
        )?;
        Ok(Some(value))
    }

    /// The write of a property that has a setter.
    ///
    /// Measured on the binary of v2.0.19: the write of the
    /// property calls the setter, and a property that has no setter is not
    /// written: the write is refused with "Property is read-only." and the
    /// name of the property is the `Extra`.
    pub(super) fn the_write_of_an_accessor(
        &mut self,
        target: &Value,
        name: &str,
        params: &[Value],
        value: Value,
        line: u32,
    ) -> Result<bool, RuntimeFailure> {
        let Some((defining, access)) = self.the_accessor_with_defining(target, name) else {
            return Ok(false);
        };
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
            target,
            &access,
            setter,
            line,
            params,
            Some(&value),
        )?;
        Ok(true)
    }

    pub(super) fn call_the_body_of_an_accessor(
        &mut self,
        target: &Value,
        access: &AccessDef,
        body: &AccessBody,
        line: u32,
        given: &[Value],
        written: Option<&Value>,
    ) -> Result<Value, RuntimeFailure> {
        let class = self
            .the_accessor_with_defining(target, &access.name)
            .map(|(defining, _)| defining)
            .unwrap_or_else(|| match self.class_name_of(target) {
                Some(class) => class,
                None => match self.the_class_of_the_prototype(target) {
                    Some(class) => class,
                    None => match target {
                        Value::Object(object) => object.borrow().class.clone(),
                        _ => String::new(),
                    },
                },
            });
        self.call_the_body_of_an_accessor_in(&class, target, access, body, line, given, written)
    }

    /// The body of a getter or of a setter, run on a value with its defining class.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn call_the_body_of_an_accessor_in(
        &mut self,
        defining: &str,
        target: &Value,
        access: &AccessDef,
        body: &AccessBody,
        line: u32,
        given: &[Value],
        written: Option<&Value>,
    ) -> Result<Value, RuntimeFailure> {
        let mut parameters = access.parameters.clone();
        let mut values: Vec<Value> = given.to_vec();
        let mut missing: Vec<bool> = given.iter().map(|v| matches!(v, Value::Unset)).collect();
        if let Some(written) = written {
            // In AHK v2, a property setter receives `(this, value, params*)`:
            // `value` comes BEFORE any index parameters (`params*`) so that a
            // variadic index parameter such as `__Item[indices*] { set => ... }`
            // does not swallow the assigned value.
            parameters.insert(
                0,
                Parameter {
                    name: "value".to_string(),
                    default: None,
                    variadic: false,
                    by_ref: false,
                    optional: matches!(written, Value::Unset)
                        && self.dialect.policy().runtime.the_v2_1_mode_is_carried,
                },
            );
            values.insert(0, written.clone());
            missing.insert(0, false);
        }
        let method = MethodDef {
            name: access.name.clone(),
            parameters,
            body: body.body.clone(),
            declarations: body.declarations.clone(),
            is_static: access.is_static,
            line: access.line,
            body_line: body.line,
        };
        let compiled = CompiledMethod::new(method);
        self.call_method_with_missing(defining, &compiled, target, &values, line, &missing)
    }

    /// The name of a class, as the class that holds it writes it.
    ///
    /// The class inside `Outer` is "Outer.Inner", and the name of it as a
    /// property of `Outer` is "Inner".
    pub(super) fn the_name_of_a_class(&self, class: &str) -> String {
        let name = self
            .classes
            .get(class)
            .map(|definition| definition.name.clone())
            .unwrap_or_else(|| class.to_string());
        name.rsplit('.').next().unwrap_or(&name).to_string()
    }

    /// The class that a value holds, as a value, the way the v1 reads it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `new` of the v1 reads the class that the value holds: the `new o.D`
    /// is an instance of the class that the instance of C holds, and the
    /// `new C.D` is an instance of the class that the class holds.
    pub(super) fn the_class_that_the_v1_holds(&self, target: &Value, name: &str) -> Option<Value> {
        // The class of the value: a class carries its own name, and an
        // instance carries the class of it.
        let class = match self.class_name_of(target) {
            Some(class) => class,
            None => match target {
                Value::Object(object) => object.borrow().class.clone(),
                _ => return None,
            },
        };
        let lower = name.to_lowercase();
        for ancestor in self.class_chain(&class) {
            let Some(definition) = self.classes.get(&ancestor) else {
                continue;
            };
            for nested in &definition.nested {
                if self.the_name_of_a_class(nested).to_lowercase() == lower {
                    return self.class_value_of(nested);
                }
            }
        }
        None
    }

    /// The class that a class holds, as a value.
    ///
    /// Measured on the binary of v2.0.19: the class inside
    /// `Outer` is an own property of the class value of `Outer`, and it is
    /// not a member of an instance of it. Subclasses inherit nested classes
    /// from their base class chain (`SubOuter.Inner`).
    ///
    /// Measured on the binary of v2.0.33: the classes of the
    /// controls of a window are nested classes of the class `Gui`, and the
    /// class value of the `Gui` holds them: `Gui.Control` is a class of
    /// its own, and `Type(Gui.Control)` answers "Class".
    pub(super) fn the_class_that_a_class_holds(&self, target: &Value, name: &str) -> Option<Value> {
        let class = self.class_name_of(target)?;
        let lower = name.to_lowercase();
        for ancestor in self.class_chain(&class) {
            if ancestor == "gui"
                && let Some(nested) = crate::classes::gui::the_nested_of_the_window(&lower)
            {
                return self.class_value_of(nested);
            }
            let Some(definition) = self.classes.get(&ancestor) else {
                continue;
            };
            for nested in &definition.nested {
                if self.the_name_of_a_class(nested).to_lowercase() == lower {
                    return self.class_value_of(nested);
                }
            }
        }
        None
    }

    /// The argument of a loop, which has to be there.
    pub(super) fn loop_argument(
        &mut self,
        arguments: &[Node],
        index: usize,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let node = arguments.get(index).ok_or_else(|| {
            RuntimeFailure::Error(RuntimeError {
                message: format!("the loop needs an argument {}.", index + 1),
                line,
            })
        })?;
        self.evaluate(node)
    }

    /// What a directive asks for, and whether this runtime can do it.
    ///
    /// A directive that names a thing this runtime does not have fails
    /// the script with the reason: a script that asks for a hotkey and
    /// is given none has been told a lie. A directive that asks for what
    /// is already the case is accepted.
    pub(super) fn directive(
        &mut self,
        name: &str,
        argument: &str,
        line: u32,
    ) -> Result<String, RuntimeFailure> {
        match name {
            // There is no tray icon to hide, and the runner is one
            // process: both are already what the directive asks for.
            "notrayicon" => Ok("there is no tray icon to hide".into()),
            // The options of the hotstrings that follow are read while the
            // script is read: the lexer keeps them, and the run has nothing
            // left to do with them.
            //
            // Measured on the binary of v2.0.19: `#Hotstring`,
            // `#Hotstring X`, `#Hotstring X0`, `#Hotstring *` and
            // `#Hotstring EndChars -` are all accepted at the load.
            "hotstring" => {
                let trimmed = argument.trim();
                let lower = trimmed.to_ascii_lowercase();
                if lower == "nomouse" {
                    self.hotstring_mouse_reset = false;
                } else if let Some(rest) = lower.strip_prefix("endchars")
                    && rest.starts_with([' ', '\t'])
                {
                    let raw = trimmed["endchars".len()..].trim_start();
                    let unescaped = raw
                        .replace("`n", "\n")
                        .replace("`r", "\r")
                        .replace("`t", "\t")
                        .replace("`s", " ");
                    self.hotstring_end_chars = unescaped;
                }
                Ok("the options of the hotstrings are read when the script is read".into())
            }
            // Measured on the binary of v2.0.19: `#HotIf` takes
            // an expression, and the hotkeys that follow it carry it. The
            // forms this runtime carries are the four window questions with a
            // literal title, and the empty directive that clears it; anything
            // else is refused rather than registered without its condition.
            "hotif" => match the_condition_of_a_hotif(argument, self.dialect) {
                Ok(condition) => {
                    if let Some(ref c) = condition {
                        crate::hotkeys::record_known_hotif(self, c);
                    }
                    self.hotif_condition = condition;
                    Ok("the condition of the hotkeys that follow is set".into())
                }
                Err(()) => Err(RuntimeFailure::Error(RuntimeError {
                    message: "The condition of #HotIf is not one valid expression.".to_string(),
                    line,
                })),
            },
            // The `#If` and the `#IfWinActive` of the v1: the condition of
            // the hotkeys that follow. The hotkeys were registered with it
            // when the script loaded; here the condition is kept as well.
            "if" | "ifwinactive" => match the_condition_of_a_v1_if(name, argument, self.dialect) {
                Ok(condition) => {
                    if let Some(ref c) = condition {
                        crate::hotkeys::record_known_hotif(self, c);
                    }
                    self.hotif_condition = condition;
                    Ok("the condition of the hotkeys that follow is set".into())
                }
                Err(()) => Err(RuntimeFailure::Error(RuntimeError {
                    message: "The condition of the #If is not one valid expression.".to_string(),
                    line,
                })),
            },
            // Measured on the binary of v2.0.19: the directive
            // takes the milliseconds of the question about a window, and the
            // question of this runtime answers at once: the timeout changes
            // nothing here, and the directive says so.
            "hotiftimeout" => Ok("the question of a window answers at once, so the timeout changes nothing".into()),
            // `#SuspendExempt` is read by the load, which marks the hotkeys
            // that follow it, and by the run, which keeps the flag for the
            // script: measured on the binary of v2.0.19, the
            // directive with no argument, with `True`, with `False` and with
            // `0` are all accepted.
            "suspendexempt" => match the_boolean_of_a_directive(argument) {
                Some(exempt) => {
                    self.suspend_exempt = exempt;
                    Ok(if exempt {
                        "the hotkeys that follow are exempt from Suspend".into()
                    } else {
                        "the hotkeys that follow are not exempt from Suspend".into()
                    })
                }
                // Measured on the binary of v2.0.19: a value
                // that is not a boolean is "Parameter #1 invalid.".
                None => Err(RuntimeFailure::Error(RuntimeError {
                    message: "Parameter #1 invalid.".into(),
                    line,
                })),
            },
            // Measured on the binary of v1.1.37.02: the
            // directive `#NoEnv` turns the lookup of the environment off,
            // and the substitution of a parameter of the v1 is the variable
            // of the script alone.
            "noenv" => {
                self.no_env = true;
                Ok("the environment is not looked up".into())
            }
            // Read in the CHM of the v1.1.37.02 (`_Persistent.htm`) and
            // measured on the binary of v1.1.37.02: the
            // `#Persistent` keeps the script running after the section
            // that runs is over, and the timers of it fire. The script of
            // a script of the v1 says it, and it must never auto-exit.
            "persistent" => {
                self.persistent = true;
                Ok("the script stays alive after its statements".into())
            }
            "singleinstance" => Ok("the runner is one process".into()),
            // The errors are always in the report, and the report is
            // always on the standard output.
            "errorstdout" => Ok("the errors are in the report".into()),
            // Measured on the binary of AutoHotkey v2.0.19: the
            // `#Warn` of the v2 takes the type of the warning and the mode of
            // it, and the warnings go to the report: the tree has no dialog.
            "warn" => Ok("the warnings are in the report".into()),
            // The three directives of the page `Object features` of the
            // AHK_H: the value that answers for a property or an item that
            // an object, an array or a map does not have. The page says
            // that the directive without a value answers the empty text.
            "definedefaultobjectvalue" => {
                self.default_of_an_object = Some(Value::Text(argument.into()));
                Ok("the default value of the objects is set".into())
            }
            "definedefaultarrayvalue" => {
                self.default_of_an_array = Some(Value::Text(argument.into()));
                Ok("the default value of the arrays is set".into())
            }
            "definedefaultmapvalue" => {
                self.default_of_a_map = Some(Value::Text(argument.into()));
                Ok("the default value of the maps is set".into())
            }
            // The `#MapCaseSense` of the same page: the way the keys of the
            // maps that follow are compared. **A value that is not one of
            // the three is not measured against the fork**: the tree refuses
            // it the way the `CaseSense` property refuses a value it does
            // not know.
            "mapcasesense" => {
                match crate::classes::map::case_sense_of(&Value::Text(argument.trim().into())) {
                    Some(sense) => {
                        self.case_sense_of_the_maps = Some(sense);
                        Ok("the case of the maps that follow is set".into())
                    }
                    None => Err(RuntimeFailure::Error(RuntimeError {
                        message: "Parameter #1 invalid.".into(),
                        line,
                    })),
                }
            }
            // The `#TargetWindowError` and the `#TargetControlError` of the
            // AHK_H: whether a command that finds no window or no control
            // throws. Measured on the binary of the v2-H: both are on until
            // a directive turns one off; `On` and `1` turn it on -- the case
            // of the word does not matter -- and any other word, a second
            // word and no word at all turn it off. A command that finds no
            // target then answers the empty text and leaves the variables of
            // its parameters alone.
            //
            // The directive that runs writes nothing: the fork reads every
            // directive of the file when it loads the script, and the flag
            // that governs the whole script is the one of the last directive
            // of its kind. `the_directives_of_the_targets_are_read` does that
            // reading before the first statement runs.
            "targetwindowerror" | "targetcontrolerror" => {
                let on = the_word_of_a_directive_of_the_targets(argument);
                if name.eq_ignore_ascii_case("targetwindowerror") {
                    Ok(if on {
                        "a command that finds no window throws".into()
                    } else {
                        "a command that finds no window does not throw".into()
                    })
                } else {
                    Ok(if on {
                        "a command that finds no control throws".into()
                    } else {
                        "a command that finds no control does not throw".into()
                    })
                }
            }
            // The `#UseStdLib` of the AHK_H: whether the runtime auto-loads
            // `LIB\<NAME>.AHK` resources from the executable when a function
            // name is not defined in the script.
            "usestdlib" => {
                let word = argument.split_whitespace().next().unwrap_or("");
                let extra = argument.split_whitespace().nth(1);
                let on = extra.is_none()
                    && (word.is_empty() || word.eq_ignore_ascii_case("on") || word == "1");
                self.use_std_lib = on;
                Ok(if on {
                    "resource LIB auto-include enabled".into()
                } else {
                    "resource LIB auto-include disabled".into()
                })
            }
            // The `#CriticalObjectSleepTime` of the AHK_H: the time a thread
            // that waits for a critical object sleeps. **Measured on the
            // release of the v2-H**: the release loads a script that carries
            // the directive bare, with the parameter of its page (`1`) and
            // with a value that is no number, and the script goes on. The tree
            // carries no critical object with a sleep of its own, so the
            // directive is read and changes nothing.
            "criticalobjectsleeptime" => {
                Ok("this runtime has no critical object that sleeps".into())
            }
            // The `#CriticalObjectTimeOut` of the AHK_H: the time a critical
            // object waits. **Measured on the release of the v2-H**: the
            // release loads a script that carries the directive bare, with the
            // parameter of its page (`1`) and with a value that is no number,
            // and the script goes on. The tree carries no critical object
            // that waits, so the directive is read and changes nothing.
            "criticalobjecttimeout" => {
                Ok("this runtime has no critical object that waits".into())
            }
            // The `#WindowClassMain` and the `#WindowClassGui` of the AHK_H:
            // the class of the window of the script and of the windows of
            // its GUIs. The desktop that makes the windows takes the name;
            // one that does not refuses with the reason. An omitted name
            // leaves the class of the desktop as it is.
            "windowclassmain" | "windowclassgui" => {
                let wanted = argument.trim();
                let wanted = if wanted.is_empty() {
                    None
                } else {
                    Some(wanted)
                };
                let (main, gui) = if name.eq_ignore_ascii_case("windowclassmain") {
                    (wanted, None)
                } else {
                    (None, wanted)
                };
                self.desktop()
                    .set_the_class_of_the_windows(main, gui)
                    .map_err(|reason| {
                        RuntimeFailure::Error(RuntimeError {
                            message: reason,
                            line,
                        })
                    })?;
                Ok("the class of the windows of the script is named".into())
            }
            // message of an access violation for a continuable exception
            // unless the directive turns it off. This runtime shows no such
            // message at all, so the directive is accepted and changes
            // nothing; the word is read the way the other switches of the
            // directives are read, and a word that is not one is refused.
            "warncontinuableexception" => {
                let trimmed = argument.trim();
                let arg = trimmed.strip_prefix(',').unwrap_or(trimmed).trim();
                match the_boolean_of_a_directive(arg) {
                    Some(_) => Ok("this runtime shows no warning of an access violation".into()),
                    None => Err(RuntimeFailure::Error(RuntimeError {
                        message: "Parameter #1 invalid.".to_string(),
                        line,
                    })),
                }
            }
            "requires" => self.the_requires(argument, line),
            // The directives that the v2 accepts and that change
            // something that the tree does not have: the level of the
            // keyboard, the time of the area of the transfer, the window
            // that the activation takes by force, and the limits of the
            // threads and of the buffer.
            //
            // Measured on the binary of the v2.0.33: the
            // `#InputLevel 100` and the `#ClipboardTimeout 1000` and
            // the `#WinActivateForce` and the `#UseHook` and the
            // `#MaxThreads 20` and the `#MaxThreadsPerHotkey 20` are
            // accepted, and the script goes on.
            //
            // The `#MaxThreadsBuffer` is a switch, and its value is zero
            // or one: the `#MaxThreadsBuffer 5` is refused with
            // "Parameter #1 invalid.".
            "inputlevel" => {
                if self.dialect.is_the_v1() {
                    let trimmed = argument.trim();
                    let arg = trimmed.strip_prefix(',').unwrap_or(trimmed).trim();
                    let level = if arg.is_empty() {
                        0
                    } else {
                        the_leading_number_of(arg).unwrap_or(0)
                    };
                    if !(0..=100).contains(&level) {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!(
                                "Parameter #1 invalid.\n     Specifically: #InputLevel {arg}"
                            ),
                            line,
                        }));
                    }
                } else {
                    the_number_of_a_directive(argument, "#InputLevel", line)?;
                }
                Ok("the level of the keyboard is the one of the box".into())
            }
            "clipboardtimeout" => {
                if !self.dialect.is_the_v1() {
                    the_number_of_a_directive(argument, "#ClipboardTimeout", line)?;
                }
                Ok("the timeout of the clipboard is the one of the box".into())
            }
            "winactivateforce" => {
                Ok("the window of the box is activated the way it wants".into())
            }
            // The `#MaxMem` of the v1 is the limit of memory per
            // variable: measured on the binary of the v1.1.37.02, the
            // directive is accepted on the load with any argument --
            // the `#MaxMem` without an argument and the `#MaxMem zzz`
            // too. The runtime has its own budget, and it does not
            // impose the limit per variable.
            //
            // The v2 refuses the directive on the load, and the parser
            // of the v2 refuses it before the run: this branch is of the
            // v1 only.
            "maxmem" => Ok("the memory of a variable is not limited by this runtime".into()),
            // The `#CommentFlag` of the v1 changes the character that
            // begins a comment, and the lexer reads it already: measured
            // on the binary of the v1.1.37.02, the `#CommentFlag //`
            // makes the `//` begin a comment and the `;` stop
            // beginning one. The run accepts the directive because the
            // work is of the lexer.
            "commentflag" => Ok("the comment flag is read when the script is read".into()),
            // The `#EscapeChar` of the v1 changes the character that
            // escapes, and the lexer reads it already in the strings:
            // the run accepts the directive because the work is of the
            // lexer.
            "escapechar" => Ok("the escape character is read when the script is read".into()),
            // The `#Delimiter` of the v1 changes the character that separates
            // the parameters of a command, and the parser reads it already:
            // measured on the binary of v1.1.37.02, the `#Delimiter -` and
            // the `Sleep- 1` that comes after it are the `Sleep` of one
            // millisecond. The run accepts the directive because the work is
            // of the parser.
            "delimiter" => Ok("the delimiter of the commands is read when the script is read".into()),
            // The hotkey directives of the v1 that are adjustments:
            // the tree already watches the keyboard and the mouse with
            // the hook, and it does not limit the rate of the hotkeys.
            // They are accepted as the adjustment that they are.
            "installkeybdhook" => {
                let _ = self.desktop().install_keybd_hook(true, false);
                Ok("the keyboard is watched with the hook of the tree".into())
            }
            "installmousehook" => {
                let _ = self.desktop().install_mouse_hook(true, false);
                Ok("the mouse is watched with the hook of the tree".into())
            }
            "menumaskkey" => {
                let trimmed = argument.trim();
                let arg = trimmed.strip_prefix(',').unwrap_or(trimmed).trim();
                if !arg.is_empty()
                    && !arg.eq_ignore_ascii_case("undetermined")
                    && let Some(Err(_)) =
                        crate::settings::write_of("menumaskkey", &Value::Text(arg.into()))
                {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!(
                            "Parameter #1 invalid.\n     Specifically: #MenuMaskKey {arg}"
                        ),
                        line,
                    }));
                }
                Ok("the mask key is the one of the tree".into())
            }
            "keyhistory" => Ok("the history of the keys is not kept by this runtime".into()),
            "maxhotkeysperinterval" | "hotkeyinterval" | "hotkeymodifiertimeout" => {
                Ok("the hotkeys are not rate-limited by this runtime".into())
            }
            "iftimeout" => Ok("the condition of a hotkey answers at once".into()),
            "usehook" => Ok("the hook of the keyboard is the one of the box".into()),
            "maxthreads" => {
                if !self.dialect.is_the_v1() {
                    the_number_of_a_directive(argument, "#MaxThreads", line)?;
                }
                Ok("the runtime is one thread".into())
            }
            "maxthreadsperhotkey" => {
                if !self.dialect.is_the_v1() {
                    the_number_of_a_directive(argument, "#MaxThreadsPerHotkey", line)?;
                }
                Ok("the runtime is one thread".into())
            }
            "maxthreadsbuffer" => {
                let arg = argument.trim();
                let arg = arg.strip_prefix(',').unwrap_or(arg).trim();
                let value = match arg.to_ascii_lowercase().as_str() {
                    "" | "0" | "off" => 0.0,
                    "1" | "on" => 1.0,
                    _ if self.dialect.is_the_v1() => 0.0,
                    _ => {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: "Parameter #1 of #MaxThreadsBuffer is invalid.".into(),
                            line,
                        }));
                    }
                };
                let _ = value;
                Ok("the buffer of the threads is the one of the box".into())
            }
            // The rest is what the table of the directives says: the reason
            // is the one of the category of the directive, and the table and
            // the run are the same truth.
            "dllload" => {
                // `#DllLoad` preloads the library; a DllCall that names only
                // the function finds it among the loaded libraries.
                //
                // The name of the library is the text of the line, with or
                // without the quotes: measured on the binary of v2.0.33, the
                // `#DllLoad "advapi32.dll"` and the `#DllLoad advapi32.dll`
                // both load the library, and the tree refused the first one
                // with "Failed to load DLL." -- the name of the library went
                // to the machine with the quotes around it.
                let trimmed = argument.trim();
                let raw_name = trimmed
                    .strip_prefix('"')
                    .and_then(|rest| rest.strip_suffix('"'))
                    .unwrap_or(trimmed)
                    .trim();
                let expanded = self.interpolate(raw_name, line).map_err(RuntimeFailure::Error)?;
                #[cfg_attr(not(feature = "std"), allow(unused_mut))]
                let mut result = self.desktop().load_library(&expanded);
                #[cfg(feature = "std")]
                if result.is_err() {
                    let rel = std::path::Path::new(&expanded);
                    if !rel.is_absolute()
                        && let Some(script_file) = self.script_path()
                        && let Some(dir) = std::path::Path::new(script_file).parent()
                    {
                        for cand in [dir.join(rel), dir.join("Lib").join(rel)] {
                            if cand.is_file() {
                                result = self.desktop().load_library(&cand.to_string_lossy());
                                break;
                            }
                        }
                    }
                }
                result.map_err(|why| RuntimeFailure::Error(RuntimeError { message: why, line }))?;
                Ok(format!("the library {expanded} is loaded"))
            }
            "import" => {
                // The runner found the file and gave its source to the
                // runtime. The import binds the module's namespace to a
                // variable of the name of the module, or of the `as` alias,
                // and a list in braces imports its names into the script.
                let text = argument.trim();
                let words: Vec<&str> = text.split_whitespace().collect();
                // The `Export` of alpha.17 asks the module that performs the
                // import to pass the names on to the modules that import it.
                let export = self.dialect.policy().runtime.a_module_may_reexport_names
                    && words
                        .first()
                        .is_some_and(|word| word.eq_ignore_ascii_case("export"));
                let first = if export { 1 } else { 0 };
                let spec = words
                    .get(first)
                    .copied()
                    .unwrap_or_default()
                    .trim_matches(['"', '\'']);
                // The name that the module is bound under: the name after the
                // colon of a `"file:mod"`, and the name of the file when
                // there is no colon. It is the same name that the runner
                // binds the module under, and the two have to agree.
                let wanted = crate::modules::the_name_of_a_module(spec).to_lowercase();
                if !self.is_builtin_module(&wanted)
                    && self.the_functions_of_the_module(&wanted).is_empty()
                    && !self
                        .module_nodes
                        .keys()
                        .any(|name| name.eq_ignore_ascii_case(&wanted))
                {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Module not found: {wanted}"),
                        line,
                    }));
                }
                // The name the namespace is bound to: `as Alias` when it is
                // there, and the name of the module otherwise.
                let mut binding = wanted.clone();
                if let Some(at) = words.iter().position(|word| word.eq_ignore_ascii_case("as"))
                    && let Some(alias) = words.get(at + 1) {
                        binding = alias.to_lowercase();
                    }
                self.execute_the_module(&wanted);
                self.module_aliases
                    .insert(binding.clone(), wanted.clone());
                let module = self.the_module_object(&wanted);
                // The alpha.21/33 form: an import written inside a function
                // binds the module in the scope of the function.
                if self.dialect.policy().parser.the_struct_keyword_is_known && !self.scopes.is_empty() {
                    self.assign_in_the_scope(&binding, module);
                } else {
                    self.write_the_global(&binding, module);
                }
                // The names of the module, for a wildcard or a named import.
                let prefix = format!("{wanted}.");
                let mut names: Vec<String> = self
                    .functions
                    .keys()
                    .chain(self.module_variables.keys())
                    .filter_map(|key| key.strip_prefix(&prefix))
                    .map(|name| name.split_once('.').map(|(name, _)| name).unwrap_or(name).to_string())
                    .collect();
                names.sort();
                names.dedup();
                // With no list, and with `{ * }`, every name of the module
                // is passed on; a list passes on just the names it names.
                let mut reexport: Option<Vec<String>> = None;
                if let Some(open) = text.find('{') {
                    let list = text[open + 1..].trim_end_matches('}').trim();
                    for item in list.split(',') {
                        let item = item.trim();
                        if item.is_empty() {
                            continue;
                        }
                        if item == "*" {
                            reexport = None;
                            for name in &names {
                                if let Some(value) = self.the_module_member(&wanted, name) {
                                    self.write_the_global(name, value);
                                }
                            }
                            continue;
                        }
                        let parts: Vec<&str> = item.split_whitespace().collect();
                        let name = parts.first().copied().unwrap_or_default().to_lowercase();
                        let alias = if let Some(at) = parts.iter().position(|word| word.eq_ignore_ascii_case("as")) {
                            parts.get(at + 1).copied().unwrap_or(&name).to_lowercase()
                        } else {
                            name.clone()
                        };
                        if export {
                            reexport.get_or_insert_with(Vec::new).push(name.clone());
                        }
                        if !(self.is_builtin_module(&wanted) && alias == name)
                            && let Some(value) = self.the_module_member(&wanted, &name)
                        {
                            self.write_the_global(&alias, value);
                        }
                    }
                }
                if export
                    && let Some(into) = self.the_module_being_executed.clone()
                        && !into.eq_ignore_ascii_case(&wanted) {
                            self.reexport_the_names_of(&into, &wanted, reexport.as_deref());
                        }
                Ok(format!("the functions of {wanted} are imported"))
            }
            "module" => {
                // Measured on the binary of v2.1-alpha.39: the `#Module` of the
                // script that runs is read and the script goes on -- a script
                // with `#Module MyMod` answers what it answers without it. The
                // name of the module of a file is the one the runner reads
                // before the script runs, and this directive of the script
                // that runs does not name a file behind it.
                if self.dialect.policy().parser.the_struct_keyword_is_known {
                    Ok("the module of the script is named".to_string())
                } else {
                    Err(RuntimeFailure::Error(RuntimeError {
                        message:
                            "#Module names the module of a file, and this script has no module file."
                                .into(),
                        line,
                    }))
                }
            }
            "structpack" => {
                let text = argument.trim();
                let valid = text.is_empty()
                    || matches!(text.parse::<u8>(), Ok(0 | 1 | 2 | 4 | 8));
                if valid {
                    Ok(format!("struct packing set to {}", if text.is_empty() { "default" } else { text }))
                } else {
                    Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Invalid #StructPack value: {text}"),
                        line,
                    }))
                }
            }
            other => match refusal_of_directive(other) {
                Some(why) => Err(RuntimeFailure::Error(RuntimeError {
                    message: why.into(),
                    line,
                })),
                None => Err(RuntimeFailure::Error(RuntimeError {
                    message: format!("{other} is not a directive this runtime knows."),
                    line,
                })),
            },
        }
    }

    /// The `#Requires` directive: what the script says it needs to run.
    ///
    /// Measured on the binaries of both dialects: the argument names the
    /// interpreter and, when the script wants to be exact, the dialect it
    /// needs -- `v2` or `v1`. The name of the interpreter is compared without
    /// the case, and the dialect has to be the one this run speaks.
    ///
    /// An empty argument is refused with "Parameter #1 required", which is
    /// the wording of the binary, and a dialect the run does not speak is
    /// refused with the whole argument in the message and the interpreter that
    /// refuses it: "This script requires v1.\n\nCurrent interpreter: AutoHotkey
    /// v2.0.33 64-bit".
    ///
    /// The refusal comes when the script loads -- the parser asks the
    /// requirement first -- and this is the same refusal in the same words,
    /// for the paths that do not go through the parser.
    ///
    /// # The line names the dialect and not the implementation
    ///
    /// The line is `#Requires v2`. It names the dialect, which is the fact a
    /// script actually depends on, and it needs no invented name for this
    /// tree: the project is called `ahk`, and a name made up for the directive
    /// would be a second name to keep in step with the first.
    ///
    /// The line still tells the two implementations apart, because mainline
    /// AutoHotkey reads the first word as the name of the interpreter:
    /// measured on the binary of v2.0.33, `#Requires v2` is refused with
    /// "This script requires v2. Current interpreter: AutoHotkey v2.0.33
    /// 64-bit.". A script that carries the line therefore runs here and not
    /// there.
    ///
    /// `#Requires AutoHotkey v2` is accepted as well, for a script that is
    /// meant to run in both: the mainline binary accepts that line too.
    pub(super) fn the_requires(&self, argument: &str, line: u32) -> Result<String, RuntimeFailure> {
        let argument = argument.trim();
        if argument.is_empty() {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Parameter #1 required".into(),
                line,
            }));
        }
        // Two forms: the dialect alone, and the name of the interpreter with
        // the version of it. The name is the mainline one and nothing else --
        // there is no second name of this tree to write here.
        //
        // The version form is the one of mainline AutoHotkey, and the
        // comparison against it was measured on the binary of v2.0.19. The forms that are met are `AutoHotkey`, `AutoHotkey
        // v2`, `v2.0`, `v2.0.19`, `v2.0.19+`, `>=2.0`, `>2.0`, `<2.1`,
        // `=2.0.19` and `2.0.19`; the forms that are not are `v2.1` (a later
        // version), `v1.1` (another major version), `=2.0` (not equal),
        // `<>2.0.19`, `xyz` and a third word.
        // The comma after the name is a part of the name for the v2 family,
        // which refuses the line as no action at all (measured on v2.0.33 and
        // v2.1-alpha.40; the v1 family runs the line).
        if crate::dialect::the_requirement::the_comma_holds_no_action(self.dialect, argument) {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "This line does not contain a recognized action.\n     Specifically: #Requires{argument}"
                ),
                line,
            }));
        }
        if crate::dialect::the_requirement::met(self.dialect, argument) {
            return Ok(format!(
                "this runtime is the {} dialect, and it meets {argument}",
                self.dialect.name()
            ));
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: format!(
                "This script requires {argument}.\n\nCurrent interpreter: {}",
                self.dialect.the_current_interpreter()
            ),
            line,
        }))
    }

    /// The result of an assignment: the value that is stored.
    ///
    /// The compound operators read what is there before they write, so a
    /// variable that has no value yet is an error and not a zero. The
    /// concat is the one that is not: it reads a variable that has no
    /// value as an empty text.
    pub(super) fn apply_assign(
        &self,
        op: AssignOp,
        name: &str,
        current: Option<Value>,
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the binary of v1.1.37.02: the
        // operators that write a variable of the v1 read the value that is
        // there as a number when it can be one -- the "5" is 5, and the
        // "0x10" is 16 -- and the text that is not a number is the number
        // zero: the `x += 1` of the "abc" is 1.
        if self.dialect.a_value_that_is_not_a_number_is_blank()
            && !matches!(op, AssignOp::Set | AssignOp::Concat | AssignOp::CoalesceSet)
        {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the compound write of a variable that has no value makes the
            // variable: the `zz += 2` is the two, and the `zz -= 2` is the
            // minus two. The value that is not there is the empty text, and
            // the empty text is the number zero.
            let current = match current {
                Some(value) => value,
                None => Value::Text("".into()),
            };
            return self.the_value_of_the_write_of_the_v1(op, &current, &value, line);
        }
        Ok(match op {
            AssignOp::Set => value,
            // Measured on the test suite of KeySharp (the corpus script
            // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the null
            // assignment writes the value only when the variable has none.
            AssignOp::CoalesceSet => match current {
                Some(Value::Unset) | None => value,
                Some(current) => current,
            },
            AssignOp::Add => {
                let written = self.number(&value, line)?;
                let current = self.assigned(name, current, line)?;
                let a = self.number(&current, line)?;
                match (&current, &value) {
                    (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_add(*b)),
                    _ => Value::Float(a + written),
                }
            }
            AssignOp::Subtract => {
                let written = self.number(&value, line)?;
                let current = self.assigned(name, current, line)?;
                let a = self.number(&current, line)?;
                match (&current, &value) {
                    (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_sub(*b)),
                    _ => Value::Float(a - written),
                }
            }
            AssignOp::Multiply => {
                let written = self.number(&value, line)?;
                let current = self.assigned(name, current, line)?;
                let a = self.number(&current, line)?;
                match (&current, &value) {
                    (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_mul(*b)),
                    _ => Value::Float(a * written),
                }
            }
            AssignOp::Divide | AssignOp::EnvDivide => {
                let written = self.number(&value, line)?;
                let current = self.assigned(name, current, line)?;
                let a = self.number(&current, line)?;
                if written == 0.0 {
                    if self.dialect.policy().runtime.division_by_zero_is_blank {
                        return Ok(Value::Text("".into()));
                    }
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Divide by zero.".into(),
                        line,
                    }));
                }
                Value::Float(a / written)
            }
            AssignOp::IntegerDivide => {
                let written = self.integer(&value, line)?;
                let current = self.assigned(name, current, line)?;
                let a = self.integer(&current, line)?;
                if written == 0 {
                    if self.dialect.policy().runtime.division_by_zero_is_blank {
                        return Ok(Value::Text("".into()));
                    }
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Divide by zero.".into(),
                        line,
                    }));
                }
                Value::Int(a.wrapping_div(written))
            }
            AssignOp::Concat => {
                // Measured on the binary of v2.0.19: the
                // concat of a variable that has no value is the concat of
                // an empty text, and the write makes the variable. The
                // other operators want a value that is there, and a
                // variable that has no value is an error for them.
                let rhs = match value {
                    Value::Text(t) => t,
                    other => Text::from(self.the_text_of_the_concat(&other, line)?),
                };
                match current {
                    Some(Value::Text(mut lhs)) => {
                        lhs.push_str(rhs.as_str());
                        Value::Text(lhs)
                    }
                    Some(other) => {
                        let mut lhs = Text::from(self.the_text_of_the_concat(&other, line)?);
                        lhs.push_str(rhs.as_str());
                        Value::Text(lhs)
                    }
                    None => Value::Text(rhs),
                }
            }
            AssignOp::BitwiseAnd => {
                let written = self.integer(&value, line)?;
                let current = self.assigned(name, current, line)?;
                Value::Int(self.integer(&current, line)? & written)
            }
            AssignOp::BitwiseOr => {
                let written = self.integer(&value, line)?;
                let current = self.assigned(name, current, line)?;
                Value::Int(self.integer(&current, line)? | written)
            }
            AssignOp::BitwiseXor => {
                let written = self.integer(&value, line)?;
                let current = self.assigned(name, current, line)?;
                Value::Int(self.integer(&current, line)? ^ written)
            }
            AssignOp::ShiftLeft => {
                let written = self.shift(&value, line)?;
                let current = self.assigned(name, current, line)?;
                Value::Int(self.integer(&current, line)? << written)
            }
            AssignOp::ShiftRight => {
                let written = self.shift(&value, line)?;
                let current = self.assigned(name, current, line)?;
                Value::Int(self.integer(&current, line)? >> written)
            }
            AssignOp::ShiftRightUnsigned => {
                let written = self.shift(&value, line)?;
                let current = self.assigned(name, current, line)?;
                let left = self.integer(&current, line)? as u64;
                Value::Int((left >> written) as i64)
            }
        })
    }

    /// The value that an operator that writes a variable writes, the way
    /// the v1 does it.
    ///
    /// Measured on the binary of v1.1.37.02: the values are
    /// numbers when they can be one -- the "5" is 5, and the "0x10" is 16
    /// -- and the text that is not a number is the number zero: the
    /// `x += 1` of the "abc" is 1. The whole numbers stay whole numbers,
    /// and the division of two whole numbers is a whole number: the
    /// `x /= 2` of the 5 is 2.
    pub(super) fn the_value_of_the_write_of_the_v1(
        &self,
        op: AssignOp,
        current: &Value,
        value: &Value,
        _line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let both_are_pure_numbers = self.the_value_is_a_number_of_the_v1(current)
            && self.the_value_is_a_number_of_the_v1(value);
        let a = match op {
            AssignOp::Add
            | AssignOp::Subtract
            | AssignOp::Multiply
            | AssignOp::Divide
            | AssignOp::EnvDivide => self.the_impure_number_of_a_value_of_the_v1(current),
            _ => self.the_number_of_a_value_of_the_v1(current),
        };
        let b = match op {
            AssignOp::Add
            | AssignOp::Subtract
            | AssignOp::Multiply
            | AssignOp::Divide
            | AssignOp::EnvDivide => self.the_impure_number_of_a_value_of_the_v1(value),
            _ => self.the_number_of_a_value_of_the_v1(value),
        };
        let one = a.to_number().unwrap_or(0.0);
        let other = b.to_number().unwrap_or(0.0);
        let whole = |one: &Value, other: &Value| match (one, other) {
            (Value::Int(one), Value::Int(other)) => Some((*one, *other)),
            _ => None,
        };
        Ok(match op {
            // The lexer of the v1 does not know the null assignment, so the
            // arm is never taken there; the value that is written is the one
            // of the write.
            AssignOp::CoalesceSet => b.clone(),
            AssignOp::Add => match whole(&a, &b) {
                Some((one, other)) => Value::Int(one.wrapping_add(other)),
                None => Value::Float(one + other),
            },
            AssignOp::Subtract => match whole(&a, &b) {
                Some((one, other)) => Value::Int(one.wrapping_sub(other)),
                None => Value::Float(one - other),
            },
            AssignOp::Multiply => match whole(&a, &b) {
                Some((one, other)) => Value::Int(one.wrapping_mul(other)),
                None => Value::Float(one * other),
            },
            AssignOp::Divide if !both_are_pure_numbers => {
                // Measured on v1.1.37.02: expression `/=` on a non-numeric
                // string like `"5abc"` evaluates to blank (`""`).
                Value::Text("".into())
            }
            AssignOp::Divide => {
                if other == 0.0 {
                    // The division by zero of the v1 is a blank result and
                    // not a failure.
                    return Ok(Value::Text("".into()));
                }
                // Measured on v1.1.37.02: expression `/=` (`a := 24, a /= 4`,
                // `e := (e /= 2)`, `o.x /= 2`) is floating-point division.
                Value::Float(one / other)
            }
            AssignOp::EnvDivide => {
                // Measured on AutoHotkey v1.1.37.02 (`script.cpp` ACT_DIV):
                // standalone `x /= y` uses `EnvDiv` math (integer division on
                // whole operands, float if either operand is a float, blank on
                // runtime zero divisor) while keeping `e.What == "/="`.
                if other == 0.0 {
                    return Ok(Value::Text("".into()));
                }
                match whole(&a, &b) {
                    Some((one, other)) => Value::Int(one.wrapping_div(other)),
                    None => Value::Float(one / other),
                }
            }
            AssignOp::IntegerDivide
            | AssignOp::BitwiseAnd
            | AssignOp::BitwiseOr
            | AssignOp::BitwiseXor
            | AssignOp::ShiftLeft
            | AssignOp::ShiftRight
            | AssignOp::ShiftRightUnsigned
                if !both_are_pure_numbers =>
            {
                // These operators are expressions of the v1: a text that is
                // not a pure number makes the expression the empty text
                // (`x //= 2` and `x &= 3` of "5abc" are empty).
                Value::Text("".into())
            }
            AssignOp::IntegerDivide => {
                // Measured on v1.1.37.02: `6.0 //= 2` preserves float type (`3.000000`),
                // matching `BinaryOp::IntegerDivide`.
                if matches!(&a, Value::Float(_)) || matches!(&b, Value::Float(_)) {
                    if other == 0.0 {
                        return Ok(Value::Text("".into()));
                    }
                    return Ok(Value::Float(crate::runtime::floor(one / other)));
                }
                let divisor = self.the_whole_number_of_a_value_of_the_v1(&b);
                if divisor == 0 {
                    // Integer division by zero in v1 produces blank rather than throwing.
                    return Ok(Value::Text("".into()));
                }
                Value::Int(
                    self.the_whole_number_of_a_value_of_the_v1(&a)
                        .wrapping_div(divisor),
                )
            }
            AssignOp::BitwiseAnd => Value::Int(
                self.the_whole_number_of_a_value_of_the_v1(&a)
                    & self.the_whole_number_of_a_value_of_the_v1(&b),
            ),
            AssignOp::BitwiseOr => Value::Int(
                self.the_whole_number_of_a_value_of_the_v1(&a)
                    | self.the_whole_number_of_a_value_of_the_v1(&b),
            ),
            AssignOp::BitwiseXor => Value::Int(
                self.the_whole_number_of_a_value_of_the_v1(&a)
                    ^ self.the_whole_number_of_a_value_of_the_v1(&b),
            ),
            AssignOp::ShiftLeft => Value::Int(
                self.the_whole_number_of_a_value_of_the_v1(&a)
                    .wrapping_shl(self.the_whole_number_of_a_value_of_the_v1(&b) as u32),
            ),
            AssignOp::ShiftRight => Value::Int(
                self.the_whole_number_of_a_value_of_the_v1(&a)
                    .wrapping_shr(self.the_whole_number_of_a_value_of_the_v1(&b) as u32),
            ),
            AssignOp::ShiftRightUnsigned => Value::Int(
                (self.the_whole_number_of_a_value_of_the_v1(&a) as u64
                    >> (self.the_whole_number_of_a_value_of_the_v1(&b) as u32 & 63))
                    as i64,
            ),
            AssignOp::Set | AssignOp::Concat => Value::Text("".into()),
        })
    }

    /// The number of a value in the v1, for the operators that write.
    ///
    /// Measured on the binary of v1.1.37.02: the value of the
    /// v1 is a number when it can be one -- the "5" is 5, and the "0x10" is
    /// 16 -- and the text that is not a number is the number zero.
    pub(super) fn the_number_of_a_value_of_the_v1(&self, value: &Value) -> Value {
        match value {
            Value::Int(number) => Value::Int(*number),
            Value::Float(number) => Value::Float(*number),
            other => match crate::v1::the_number_of_a_text(&other.to_text()) {
                Some(number) => number,
                None => Value::Int(0),
            },
        }
    }

    /// The number of a value of the v1 for the legacy `+= -= *= /=`: the
    /// number at the start of the text, with the type of the prefix of the
    /// `IsPureNumeric(..., aAllowImpure=true)` of the source (`util.cpp`).
    ///
    /// Measured on the binary of v1.1.37.02: the "5abc" is the whole number
    /// five, the "5.5abc" is the float 5.5, the "1e2abc" is the whole
    /// number one (the exponent without a point is not read), and the text
    /// that does not start with a number is zero.
    pub(super) fn the_impure_number_of_a_value_of_the_v1(&self, value: &Value) -> Value {
        match value {
            Value::Int(number) => Value::Int(*number),
            Value::Float(number) => Value::Float(*number),
            other => {
                let text = other.to_text();
                let trimmed = text.trim_start_matches([' ', '\t']);
                let body = trimmed
                    .strip_prefix('-')
                    .or_else(|| trimmed.strip_prefix('+'))
                    .unwrap_or(trimmed);
                if body
                    .strip_prefix("0x")
                    .or_else(|| body.strip_prefix("0X"))
                    .is_some_and(|rest| {
                        rest.chars()
                            .next()
                            .is_some_and(|character| character.is_ascii_hexdigit())
                    })
                {
                    return Value::Int(
                        crate::v1::the_whole_number_at_the_start_of_a_text(&text)
                            .unwrap_or(0),
                    );
                }
                let mut has_digit = false;
                let mut has_point = false;
                for character in body.chars() {
                    match character {
                        '0'..='9' => has_digit = true,
                        '.' if !has_point => has_point = true,
                        ' ' | '\t' => break,
                        _ => break,
                    }
                }
                if !has_digit {
                    Value::Int(0)
                } else if has_point {
                    match crate::v1::the_number_at_the_start_of_a_text(trimmed) {
                        Some(Value::Float(number)) => Value::Float(number),
                        Some(Value::Int(number)) => Value::Float(number as f64),
                        _ => Value::Float(0.0),
                    }
                } else {
                    Value::Int(
                        crate::v1::the_whole_number_at_the_start_of_a_text(&text)
                            .unwrap_or(0),
                    )
                }
            }
        }
    }

    /// Whether the value is a number in the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// value of the v1 is a number when it can be one -- the "5" is 5 -- and
    /// the text that is not a number ("abc", "5abc" and the empty text) is
    /// not one at all.
    pub(super) fn the_value_is_a_number_of_the_v1(&self, value: &Value) -> bool {
        match value {
            Value::Int(_) | Value::Float(_) => true,
            other => crate::v1::the_number_of_a_text(&other.to_text()).is_some(),
        }
    }

    /// The whole number of a value in the v1, for the operators that write.
    ///
    /// Measured on the binary of v1.1.37.02: the value of the
    /// v1 is a number when it can be one -- the "5" is 5, and the "0x10" is
    /// 16 -- and the text that is not a number is the number zero.
    pub(super) fn the_whole_number_of_a_value_of_the_v1(&self, value: &Value) -> i64 {
        match value {
            Value::Int(number) => *number,
            Value::Float(number) => *number as i64,
            other => {
                crate::v1::the_whole_number_at_the_start_of_a_text(&other.to_text()).unwrap_or(0)
            }
        }
    }

    /// Run a piece of a turn of a loop of the files.
    ///
    /// Measured on the binaries of v1.1.37.02, v2.0.33 and v2.1-alpha.39: in a
    /// turn of a loop of the files the two short names of the files are the
    /// short name and the short path of the file, and outside a turn they are
    /// the empty text -- before the first loop has run and after the last one.
    /// A turn of a loop of the files runs with the two short names of the
    /// file of it: the names are set for the turn when the desktop can say
    /// them, and the read of them is refused with the reason while the turn
    /// runs when it cannot.
    pub(super) fn in_a_turn_of_a_loop_of_the_files<T>(
        &mut self,
        the_names_are_refused: bool,
        piece: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let refused_before = self.the_short_names_of_the_files_are_refused;
        self.the_short_names_of_the_files_are_refused = the_names_are_refused;
        let answer = piece(self);
        self.the_short_names_of_the_files_are_refused = refused_before;
        answer
    }

    /// The two short names of the file of a turn of a loop of the files, and
    /// whether the turn is refused.
    ///
    /// Measured on the binaries of v1.1.37.02, v2.0.33 and v2.1-alpha.39: the
    /// `A_LoopFileShortName` of a turn is the short form of the name of the
    /// file and the `A_LoopFileShortPath` of it is the short form of the path
    /// the loop gives -- the whole path of the file when the pattern of the
    /// loop is absolute, and the path that is relative to the folder the
    /// script runs in when it is not. Every component of that path is the
    /// short one, and a "." or a ".." of it stays as it is.
    ///
    /// The answer is `true` when the two names are set for the turn, and
    /// `false` when the desktop cannot say the short path of a path: the two
    /// names are not set then, and the read of them in the turn is refused
    /// with the reason.
    pub(super) fn set_the_short_names_of_the_turn(
        &mut self,
        file: &str,
        folder: &str,
        pattern: &str,
    ) -> bool {
        let path = Self::the_path_of_the_turn(file, folder, pattern);
        let Some((short_name, short_path)) = self.the_short_name_and_path_of(&path, folder) else {
            return false;
        };
        self.set_global("A_LoopFileShortName", Value::Text(short_name.into()));
        self.set_global("A_LoopFileShortPath", Value::Text(short_path.into()));
        true
    }

    /// The short name and the short path of the path of a turn, when the
    /// desktop can say them.
    ///
    /// The machine is asked for the short path of every component of the path,
    /// in the order of the walk: the answer is the short form of the whole of
    /// the path that was asked, and the last component of that answer is the
    /// short name of the component. A separator, a "." and a ".." are not the
    /// names of files, and the drive of a path has no short name of its own:
    /// the machine is not asked about them, and they stay as they are.
    pub(super) fn the_short_name_and_path_of(&mut self, path: &str, folder: &str) -> Option<(String, String)> {
        let mut answer = String::new();
        // The part of the path that is walked so far, with the separators of
        // the path itself.
        let mut walked = String::new();
        let mut short_name = String::new();
        let mut at = 0;
        while at < path.len() {
            let end = path[at..]
                .find(['/', '\\'])
                .map(|found| at + found)
                .unwrap_or(path.len());
            let component = &path[at..end];
            let separator = &path[end..path.len().min(end + 1)];
            at = end + separator.len();
            walked.push_str(component);
            walked.push_str(separator);
            if component.is_empty()
                || component == "."
                || component == ".."
                || component.ends_with(':')
            {
                answer.push_str(component);
                answer.push_str(separator);
                continue;
            }
            let walked_now = walked.trim_end_matches(['/', '\\']);
            let lookup = if the_path_is_absolute(walked_now) {
                walked_now.to_string()
            } else {
                format!(
                    "{folder}{}{walked_now}",
                    the_separator_of(walked_now, folder)
                )
            };
            let short = self.desktop().short_path_of(&lookup).ok()?;
            short_name = the_name_of(&short).to_string();
            answer.push_str(&short_name);
            answer.push_str(separator);
        }
        Some((short_name, answer))
    }

    /// The values that the variables of a loop have when the loop begins.
    ///
    /// Measured on the binaries of v1.1.37.02, v2.0.33 and v2.1-alpha.39: a
    /// loop gives the variables of its own family back the way they were when
    /// it began -- a loop that is inside another one of the same kind leaves
    /// the value of the turn of the outer one alone, and a loop that is not
    /// inside another one leaves the empty text that was there before it.
    pub(super) fn the_variables_of_a_loop_are_saved(&self, names: &[&str]) -> Vec<Option<Value>> {
        names.iter().map(|name| self.lookup(name)).collect()
    }

    /// The values that the variables of a loop had when it began, given back.
    ///
    /// A name that had no value of its own is the empty text: the read of a
    /// variable of a loop that is not in a turn of one is the empty text.
    pub(super) fn the_variables_of_a_loop_are_given_back(&mut self, names: &[&str], saved: &[Option<Value>]) {
        for (name, value) in names.iter().zip(saved.iter()) {
            self.set_global(
                name,
                value.clone().unwrap_or_else(|| Value::Text("".into())),
            );
        }
    }

    /// The size, the attributes and the times of the file of a turn of a loop
    /// of the files.
    ///
    /// Measured on the binaries of v1.1.37.02, v2.0.33 and v2.1-alpha.39: the
    /// size is the number of the bytes of the file, the kilobytes and the
    /// megabytes are the parts of it, the attributes are the letters of the
    /// machine, and the times are the fourteen digits of the local time of
    /// the machine.
    ///
    /// The variable that the machine cannot answer is left out, and the
    /// script that reads it is told that it has no value.
    pub(super) fn set_the_size_the_attributes_and_the_times_of_the_turn(&mut self, file: &str) {
        if let Ok(size) = self.desktop().the_size_of_a_file(file) {
            self.set_global("A_LoopFileSize", Value::Int(size));
            self.set_global("A_LoopFileSizeKB", Value::Int(size / 1024));
            self.set_global("A_LoopFileSizeMB", Value::Int(size / 1024 / 1024));
        }
        if let Ok(letters) = self.desktop().file_attributes(file) {
            self.set_global("A_LoopFileAttrib", Value::Text(letters.concat().into()));
        }
        if let Ok(times) = self.desktop().file_times(file) {
            let offset = crate::files::local_offset(self);
            self.set_global(
                "A_LoopFileTimeCreated",
                Value::Text((crate::files::stamp_of(times.0, offset)).into()),
            );
            self.set_global(
                "A_LoopFileTimeModified",
                Value::Text((crate::files::stamp_of(times.1, offset)).into()),
            );
            self.set_global(
                "A_LoopFileTimeAccessed",
                Value::Text((crate::files::stamp_of(times.2, offset)).into()),
            );
        }
    }

    /// The path of the file of a turn of a loop of the files, the way the
    /// loop gives it.
    ///
    /// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the path of a
    /// turn is relative to the folder the script runs in when the pattern of
    /// the loop is relative, and is the whole path of the file when the
    /// pattern is absolute.
    pub(super) fn the_path_of_the_turn(file: &str, folder: &str, pattern: &str) -> String {
        if the_path_is_absolute(pattern) {
            file.to_string()
        } else {
            the_path_that_is_relative_to(file, folder)
        }
    }

    /// The reason the short names of the files are not answered.
    ///
    /// The two names of a turn of a loop of the files are the short name and
    /// the short path of the file -- the "LONGNA~1.TXT" of a file that is
    /// called "long name.txt" on a volume that makes an 8.3 name, and the long
    /// name on a volume that makes none -- and the tree asks the desktop for
    /// the short path of a path. A desktop that cannot tell it refuses the
    /// read of the two names in a turn of a loop of the files. The reason is
    /// there while such a turn runs: outside a turn the two names are the
    /// empty text.
    pub(super) fn the_reason_of_the_short_names_of_the_files(&self, name: &str) -> Option<&'static str> {
        if !self.the_short_names_of_the_files_are_refused {
            return None;
        }
        if name.eq_ignore_ascii_case("A_LoopFileShortName")
            || name.eq_ignore_ascii_case("A_LoopFileShortPath")
        {
            return Some(crate::variables::NO_SHORT_NAMES_OF_THE_FILES);
        }
        None
    }

    /// The value of a variable of the runtime, when it has none yet.
    ///
    /// Measured on the binary of v2.0.19: the variables of
    /// the loops are there before the first loop runs: the index is zero
    /// and the others are empty.
    pub(super) fn the_value_of_a_variable_of_the_runtime(&self, name: &str) -> Option<Value> {
        let rest = crate::variables::spelled(name)?;
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // name of the function that runs is the name of it, and it is an
        // empty text when there is no function that runs.
        if rest == "thisfunc" {
            let name = self
                .frames
                .iter()
                .rev()
                .find(|frame| !frame.binding_parameters)
                .map(|frame| frame.name.clone())
                .unwrap_or_default();
            return Some(Value::Text(name));
        }
        if rest == "index" {
            return Some(self.current_a_index.clone().unwrap_or(Value::Int(0)));
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // line of the statement that runs is the line of it, and the name has
        // no value before the first statement runs.
        if rest == "linenumber" {
            return Some(match self.current_line {
                Some(line) => Value::Int(line as i64),
                None => Value::Text("".into()),
            });
        }
        if !THE_LOOP_VARIABLES.contains(&rest.as_str()) {
            return None;
        }
        if rest == "index" {
            Some(Value::Int(0))
        } else {
            Some(Value::Text("".into()))
        }
    }

    /// The value of the index of the turn, and the way to give it back.
    ///
    /// Measured on the binary of v2.0.19: every loop saves the
    /// value of `A_Index` when it starts and gives it back when it ends, and
    /// a loop that is inside another one does not disturb the index of the
    /// outer one. A name that had no value before the loop has no value
    /// after it either.
    #[inline]
    pub(super) fn the_index_is_saved(&self) -> Option<Value> {
        self.current_a_index.clone()
    }

    /// The index of the turn, given back the way it was.
    #[inline]
    pub(super) fn the_index_is_given_back(&mut self, saved: Option<Value>) {
        self.current_a_index = saved;
    }

    /// The value of the index of the turn, as a number.
    ///
    /// Measured on the binary of v2.0.19: the index of a
    /// counted loop is the value of `A_Index`, and the body may write it:
    /// the loop goes on from the value that was written.
    #[inline]
    pub(super) fn set_a_index(&mut self, turn: i64) {
        self.current_a_index = Some(Value::Int(turn));
    }

    #[inline]
    pub(super) fn the_index_of_the_turn(&self) -> i64 {
        match &self.current_a_index {
            Some(Value::Int(number)) => *number,
            Some(other) => other.to_number().unwrap_or(0.0) as i64,
            None => 0,
        }
    }

    /// The message v2 gives for a variable that has no value.
    ///
    /// v2 names the kind of the variable and not the name of it: a
    /// variable of the script and a variable of a function are told
    /// apart.
    pub(crate) fn the_unassigned(&self, name: &str) -> String {
        let key = the_key_of(name);
        // A name that lives in the scope of the script is a global one,
        // and a name that lives in the scope of the function is a local
        // one.
        let local = self.declarations.last().is_some() && !self.lives_in_the_script(&key);
        if local {
            if !self.dialect.is_the_v1()
                && !self.is_declared_local(&key)
                && self.declarations.last().is_some_and(|frame| {
                    !frame.assume_global
                        && !frame.implicit_locals.is_empty()
                        && frame.implicit_locals.contains(&key)
                })
                && self.has_global_binding_with_name(&key)
            {
                "This local variable has not been assigned a value. A global declaration inside the function may be required."
                    .to_string()
            } else {
                "This local variable has not been assigned a value.".to_string()
            }
        } else {
            "This global variable has not been assigned a value.".to_string()
        }
    }

    /// The value of a literal that goes into a container of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// number of the v1 keeps the text that was written -- the `x := 0x10`
    /// has the text "0x10" -- but a number that is in an object or in an
    /// array does not keep it: the `{BLACK: 0x000000}` of the class of the
    /// button of image of a script of the v1 has the number zero, and
    /// not the text "0x000000". The text that is between quotes stays a
    /// text: the `{a: "0x10"}` has the text "0x10".
    pub(super) fn the_value_of_a_literal_in_a_container(&self, node: &Node, value: Value) -> Value {
        let Node::Literal {
            value: LiteralValue::Number(text),
            ..
        } = node
        else {
            return value;
        };
        let text = crate::v1::the_text_of_the_number_that_fits(text);
        // The v1 has no types: the value of the container is the text of
        // the number, and not the number itself.
        match crate::v1::the_number_of_a_text(&text) {
            Some(Value::Int(number)) => Value::Text(self.integer_format.the_text_of(number).into()),
            // Measured on v1.1.37.02 and h-v1 1.1.37.02-H: decimal float literals
            // in object/array literals preserve their written text (e.g. `{f: 1.5}`,
            // `[1.5]`, `1.50`, `.5`) regardless of `SetFormat, Float, ...`.
            Some(Value::Float(_)) => Value::Text(text.into()),
            _ => value,
        }
    }

}

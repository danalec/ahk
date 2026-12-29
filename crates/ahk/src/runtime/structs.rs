use super::*;

impl<'a> Runtime<'a> {
    /// A struct instance: the bytes of its layout. A numeric type takes its
    /// value as the first argument; a script struct takes its fields in
    /// order, then evaluates the field initializers with `this` the instance.
    ///
    /// The `__New` of `Struct.Prototype` accepts one value for every field.
    /// No values leave the fields at their initial bytes; any other count
    /// is refused (`source/script_object.cpp`, `Object::StructNew`).
    pub(super) fn construct_struct(
        &mut self,
        class: &str,
        layout: &crate::structs::Layout,
        values: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let object = self.the_object_of_a_class(class);
        crate::classes::buffer::allocate(&object, layout.size);
        if let Some(kind) = crate::structs::numeric(class) {
            if let Some(value) = values.first() {
                crate::classes::buffer::write_numbers(&object, 0, &[(kind, value.clone())], line)?;
            }
            return Ok(object);
        }
        // Any pointer struct class (`Struct.Ptr`, `Point.Ptr`, or subclass
        // `class MyPtr extends Struct.Ptr`) has a single `Value : IntPtr` field
        // at offset 0. Accepting an integer stores the raw address; accepting a
        // compatible struct/pointer/array/unset delegates to `SetBoxedPointer`.
        if let Some(pointed) = self.pointed_class_of(class) {
            if values.len() > 1 {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Invalid number of parameters.".into(),
                    line,
                }));
            }
            if let Some(value) = values.first() {
                match value {
                    Value::Int(_) | Value::Float(_) => {
                        let address = value.to_number().unwrap_or(0.0) as i64;
                        crate::classes::buffer::write_numbers(
                            &object,
                            0,
                            &[(crate::dll::NativeType::Ptr, Value::Int(address))],
                            line,
                        )?;
                    }
                    other => {
                        self.set_boxed_pointer(
                            &object,
                            &object,
                            0,
                            &pointed,
                            "__ptr_cache",
                            other,
                            line,
                        )?;
                    }
                }
            }
            return Ok(object);
        }
        if !values.is_empty() && values.len() != layout.fields.len() {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Invalid number of parameters.".into(),
                line,
            }));
        }
        for (index, field) in layout.fields.iter().enumerate() {
            let Some(value) = values.get(index) else {
                continue;
            };
            match &field.field_type {
                crate::structs::FieldType::Numeric(kind) => {
                    crate::classes::buffer::write_numbers(
                        &object,
                        field.offset as i64,
                        &[(*kind, value.clone())],
                        line,
                    )?;
                }
                crate::structs::FieldType::Struct(_) => {
                    // Measured on the binary of v2.1-alpha.39: a field whose
                    // type is a struct is not assigned.
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Assignment to struct is not supported.".into(),
                        line,
                    }));
                }
                crate::structs::FieldType::Array(_, _) => {
                    crate::classes::buffer::copy_bytes_from(
                        value,
                        &object,
                        field.offset as i64,
                        line,
                    )?;
                }
                crate::structs::FieldType::Pointer(pointed) => {
                    let cache_key = format!("__ptr_field_{}", field.name);
                    self.set_boxed_pointer(
                        &object,
                        &object,
                        field.offset as i64,
                        pointed,
                        &cache_key,
                        value,
                        line,
                    )?;
                }
            }
        }
        // The field initializers run with `this` the new instance.
        let definition = self.classes.get(&class.to_lowercase()).cloned();
        if let Some(definition) = definition {
            for field_def in &definition.fields {
                let Some(initializer) = &field_def.initializer else {
                    continue;
                };
                let Some(field) = layout
                    .fields
                    .iter()
                    .find(|f| f.name == field_def.name.to_lowercase())
                else {
                    continue;
                };
                let scope = self.take_scope();
                scope.borrow_mut().push_unique(THIS_TEXT, object.clone());
                self.scopes.push(scope);
                let value = self.evaluate(initializer);
                self.pop_and_recycle_scope();
                let value = value?;
                match &field.field_type {
                    crate::structs::FieldType::Numeric(kind) => {
                        crate::classes::buffer::write_numbers(
                            &object,
                            field.offset as i64,
                            &[(*kind, value)],
                            line,
                        )?;
                    }
                    crate::structs::FieldType::Pointer(pointed) => {
                        let cache_key = format!("__ptr_field_{}", field.name);
                        self.set_boxed_pointer(
                            &object,
                            &object,
                            field.offset as i64,
                            pointed,
                            &cache_key,
                            &value,
                            line,
                        )?;
                    }
                    _ => {}
                }
            }
        }
        Ok(object)
    }

    /// A field of a struct instance, its size, its address, or the value of
    /// a numeric type. A field that is another struct answers a view that
    /// borrows the memory of the instance at the field's offset.
    pub(super) fn read_struct_property(
        &mut self,
        target: &Value,
        name: &str,
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        let Value::Object(object) = target else {
            return None;
        };
        let class = object.borrow().class.clone();
        if let Err(err) = self.resolve_struct_field_types(&class, line) {
            return Some(Err(err));
        }
        let layout = self.the_struct_layout(&class)?;
        let (owner, offset) = self.struct_owner_and_offset(target);
        match name {
            "size" => Some(Ok(Value::Int(layout.size as i64))),
            "ptr" => Some(
                crate::classes::buffer::ptr_of(&owner, line).map(|p| Value::Int(p + offset)),
            ),
            "__value" => {
                if let Some(kind) = crate::structs::numeric(&class) {
                    Some(crate::classes::buffer::read_number(&owner, offset, kind, line))
                } else {
                    // Upstream `Object::StructPtrInvoke` -> `GetBoxedPointer`:
                    // returns `unset` if null, or a boxed struct view over the
                    // pointed-to address.
                    self.pointed_class_of(&class).map(|pointed| {
                        self.get_boxed_pointer(
                            target,
                            &owner,
                            offset,
                            &pointed,
                            "__ptr_cache",
                            line,
                        )
                    })
                }
            }
            _ => {
                let field = layout.fields.iter().find(|f| f.name == name)?;
                match &field.field_type {
                    crate::structs::FieldType::Numeric(kind) => Some(
                        crate::classes::buffer::read_number(
                            &owner,
                            offset + field.offset as i64,
                            *kind,
                            line,
                        ),
                    ),
                    crate::structs::FieldType::Struct(struct_class) => {
                        let view = self.the_object_of_a_class(struct_class);
                        if let Value::Object(view_object) = &view {
                            put(&mut view_object.borrow_mut().properties, "struct owner", owner.clone());
                            put(
                                &mut view_object.borrow_mut().properties,
                                "struct offset",
                                Value::Int(offset + field.offset as i64),
                            );
                        }
                        if self.has_struct_value_accessor(&view, struct_class, false) {
                            return Some(self.read_property(&view, "__value", line));
                        }
                        Some(Ok(view))
                    }
                    crate::structs::FieldType::Array(element, count) => {
                        // The array field borrows the memory of the struct
                        // at the place of the field, as a struct that is
                        // itself an array of the element class.
                        let view = self.the_object_of_a_class("structarray");
                        if let Some(element_layout) = self.the_struct_layout(element)
                            && let Value::Object(cell) = &view {
                                let mut cell = cell.borrow_mut();
                                put(&mut cell.properties, "array class", Value::Text(element.clone().into()));
                                put(&mut cell.properties, "array count", Value::Int(*count as i64));
                                put(&mut cell.properties, "array stride", Value::Int(element_layout.size as i64));
                                put(&mut cell.properties, "struct owner", owner.clone());
                                put(&mut cell.properties, "struct offset", Value::Int(offset + field.offset as i64));
                            }
                        Some(Ok(view))
                    }
                    crate::structs::FieldType::Pointer(pointed) => {
                        let cache_key = format!("__ptr_field_{}", field.name);
                        Some(self.get_boxed_pointer(
                            target,
                            &owner,
                            offset + field.offset as i64,
                            pointed,
                            &cache_key,
                            line,
                        ))
                    }
                }
            }
        }
    }

    /// Write a field of a struct instance into its memory. The answer says
    /// whether the name was a field of the struct.
    pub(super) fn write_struct_field(
        &mut self,
        target: &Value,
        name: &str,
        value: &Value,
        line: u32,
    ) -> Result<bool, RuntimeFailure> {
        let Value::Object(object) = target else {
            return Ok(false);
        };
        let class = object.borrow().class.clone();
        self.resolve_struct_field_types(&class, line)?;
        let Some(layout) = self.the_struct_layout(&class) else {
            return Ok(false);
        };
        let (owner, offset) = self.struct_owner_and_offset(target);
        if name == "__value" {
            if let Some(kind) = crate::structs::numeric(&class) {
                crate::classes::buffer::write_numbers(&owner, offset, &[(kind, value.clone())], line)?;
                return Ok(true);
            }
            if let Some(pointed) = self.pointed_class_of(&class) {
                // Upstream `Object::StructPtrInvoke` -> `SetBoxedPointer`.
                self.set_boxed_pointer(
                    target,
                    &owner,
                    offset,
                    &pointed,
                    "__ptr_cache",
                    value,
                    line,
                )?;
                return Ok(true);
            }
        }
        if let Some(field) = layout.fields.iter().find(|f| f.name == name) {
            match &field.field_type {
                crate::structs::FieldType::Numeric(kind) => {
                    crate::classes::buffer::write_numbers(
                        &owner,
                        offset + field.offset as i64,
                        &[(*kind, value.clone())],
                        line,
                    )?;
                    return Ok(true);
                }
                crate::structs::FieldType::Struct(struct_class) => {
                    // Measured on the binary of v2.1-alpha.39: a field whose
                    // type is a struct is not assigned, unless the type of the
                    // field defines a `__value` accessor -- the write then
                    // goes through that accessor of a view of the field (a
                    // setter runs, and a getter alone answers that the
                    // property is read-only).
                    let view = self.the_object_of_a_class(struct_class);
                    if let Value::Object(view_object) = &view {
                        put(&mut view_object.borrow_mut().properties, "struct owner", owner.clone());
                        put(
                            &mut view_object.borrow_mut().properties,
                            "struct offset",
                            Value::Int(offset + field.offset as i64),
                        );
                    }
                    if self.has_struct_value_accessor(&view, struct_class, true)
                        || self.has_struct_value_accessor(&view, struct_class, false)
                    {
                        self.write_property_with(&view, "__value", &[], value.clone(), line)?;
                        return Ok(true);
                    }
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Assignment to struct is not supported.".into(),
                        line,
                    }));
                }
                crate::structs::FieldType::Array(_, _) => {}
                crate::structs::FieldType::Pointer(pointed) => {
                    let cache_key = format!("__ptr_field_{}", field.name);
                    self.set_boxed_pointer(
                        target,
                        &owner,
                        offset + field.offset as i64,
                        pointed,
                        &cache_key,
                        value,
                        line,
                    )?;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub(super) fn construct(
        &mut self,
        class: &str,
        arguments: &[Node],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && let Some((elem, count)) = Self::parse_struct_array_spec(class)
        {
            if !arguments.is_empty() {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Invalid number of parameters.".to_string(),
                    line,
                }));
            }
            let elem = elem.to_string();
            return self.the_struct_array(&elem, count, line);
        }
        // A struct class of the v2.1 -- a script struct, a numeric type, or a
        // pointer class (`Struct.Ptr`, `Point.Ptr`) -- is laid out in memory.
        // A `__New` the script wrote on the class takes the place of the
        // default one that assigns the fields in order.
        self.resolve_struct_field_types(class, line)?;
        if let Some(layout) = self.the_struct_layout(class) {
            if self.dialect.policy().parser.the_struct_keyword_is_known
                && let Some((defining, method)) = self.find_the_instance_method_in(class, "__new") {
                    let object = self.the_object_of_a_class(class);
                    crate::classes::buffer::allocate(&object, layout.size.max(1));
                    self.call_the_init(class, &object, line)?;
                    let result = self.call_method(&defining, &method, &object, arguments, line)?;
                    return Ok(if self.dialect.is_the_v1() && matches!(result, Value::Object(_)) {
                        result
                    } else {
                        object
                    });
                }
            let values = self.evaluate_all(arguments)?;
            return self.construct_struct(class, &layout, &values, line);
        }
        // A class type of the runtime makes its own object: the script
        // has no class of that name, and cannot extend one.
        if !self.classes.contains_key(&class.to_lowercase()) {
            let (mut values, holes) = self.evaluate_the_arguments(arguments)?;
            // The `What` of an error that the call leaves out is the name of
            // the place the object is made in, and a hole between two commas
            // is a parameter that the call leaves out: the constructor of an
            // error tells it from an argument that is the empty text by the
            // value that is not there. Measured on the binaries of v2.0.33
            // and of v2.1-alpha.39 and on the binary of the v2-H.
            if crate::classes::error::is_a_class(class)
                || (!self.dialect.is_the_v1()
                    && matches!(
                        class.to_ascii_lowercase().as_str(),
                        "array" | "uarray" | "map" | "umap"
                    ))
            {
                for (value, &hole) in values.iter_mut().zip(holes.iter()) {
                    if hole {
                        *value = Value::Unset;
                    }
                }
            }
            return self.construct_with_values(class, &values, line);
        }
        let object = self.the_object_of_a_class(class);
        let builtin_base = self.the_builtin_base_of(class);
        if let Some(ref base) = builtin_base {
            self.init_builtin_base_state(&object, base);
        }
        // The `__Init` of v2 runs before the `__New`, and the variables of
        // the class are assigned in it.
        self.call_the_init(class, &object, line)?;
        // `__New` runs with the new object as `this`, and may answer an
        // object of its own.
        if let Some((defining, method)) = self.find_the_instance_method_in(class, "__new") {
            let result = self.call_method(&defining, &method, &object, arguments, line)?;
            if self.dialect.is_the_v1() && matches!(result, Value::Object(_)) {
                return Ok(result);
            }
        } else if let Some(ref base) = builtin_base
            && (matches!(base.as_str(), "array" | "uarray" | "map" | "buffer")
                || crate::classes::error::the_spelling_of(base).is_some()
                || crate::classes::error::the_message_of_the_extension(base).is_some())
        {
            let values = self.evaluate_all(arguments)?;
            let call_class = match base.as_str() {
                "uarray" => "array",
                "umap" => "map",
                other => other,
            };
            if let Some(result) =
                crate::classes::call(call_class, "__new", &object, &values, self, line)
            {
                result?;
            }
        }
        Ok(object)
    }

    /// The instance that the `new` of the v1 makes.
    ///
    /// Measured on the binary of v1.1.37.02: the `new` makes
    /// an instance of a class of the script, the `__Init` of the class runs
    /// before the `__New`, and the arguments of the `new` are the ones of the
    /// `__New`. The new of a class that is not there is the empty text, and
    /// the v1 does not fail.
    pub(super) fn new_instance(
        &mut self,
        path: &[String],
        arguments: &[Node],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // class of the v1 is a variable of the script, and the `new` reads
        // it.
        if self.dialect.the_class_is_a_variable() {
            return self.new_instance_of_the_v1(path, arguments, line);
        }
        let Some(class) = path.first() else {
            return Ok(Value::Text("".into()));
        };
        if !self.classes.contains_key(&class.to_lowercase()) {
            return Ok(Value::Text("".into()));
        }
        self.construct(class, arguments, line)
    }

    /// The instance that the `new` of the v1 makes.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `new` reads the variable of the name, and the class is the value of
    /// it: `new v` makes an instance of the class that `v` holds, and the
    /// `new` of an instance makes another one of the same class. A name that
    /// holds another value makes nothing, and the v1 does not fail.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name may be followed by the names of the classes that the class of
    /// the value holds: the `new C.D` is an instance of D, and the
    /// `new this.D` is an instance of the class that the instance of the
    /// method holds.
    pub(super) fn new_instance_of_the_v1(
        &mut self,
        path: &[String],
        arguments: &[Node],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let Some(first) = path.first() else {
            return Ok(Value::Text("".into()));
        };
        // The first name of the path: the variable that holds the class, or
        // the class of the script, or the instance of the method that runs.
        let mut value = if first == "this" {
            self.the_this()
        } else {
            match self
                .lookup_variable(first)
                .or_else(|| self.class_value_of(first))
            {
                Some(value) => value,
                None => return Ok(Value::Text("".into())),
            }
        };
        // Each name that follows is a class that the class of the value
        // holds.
        for name in &path[1..] {
            let Some(class) = self.the_class_that_the_v1_holds(&value, name) else {
                return Ok(Value::Text("".into()));
            };
            value = class;
        }
        let Value::Object(object) = &value else {
            return Ok(Value::Text("".into()));
        };
        // The class of the value: a class carries its own name, and an
        // instance carries the class of it.
        let class = match self.class_name_of(&value) {
            Some(class) => class,
            None => object.borrow().class.clone(),
        };
        self.construct(&class, arguments, line)
    }

    /// Construct a dynamic class at runtime for v2.1 `Class.Call`:
    /// `Class()`, `Class(BaseClass)`, `Class(BaseClass, Name)` or
    /// `Class(Name, BaseClass)`.
    pub(crate) fn construct_dynamic_class(
        &mut self,
        arguments: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let mut base_name = "Object".to_string();
        let mut explicit_name = String::new();
        match arguments.len() {
            0 => {}
            1 => {
                if let Some(cls) = self.class_name_of(&arguments[0]) {
                    base_name = cls;
                } else if matches!(arguments[0], Value::Text(_)) {
                    explicit_name = arguments[0].to_text();
                } else if !matches!(arguments[0], Value::Unset) {
                    let kind = self.the_type_of(&arguments[0]);
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!(
                            "Parameter #1 of Class.Call requires a Class, but received a {kind}."
                        ),
                        line,
                    }));
                }
            }
            2.. => {
                if let Some(cls) = self.class_name_of(&arguments[0]) {
                    base_name = cls;
                    if !matches!(arguments[1], Value::Unset) {
                        explicit_name = arguments[1].to_text();
                    }
                } else if matches!(arguments[0], Value::Text(_)) {
                    explicit_name = arguments[0].to_text();
                    if let Some(cls) = self.class_name_of(&arguments[1]) {
                        base_name = cls;
                    } else if !matches!(arguments[1], Value::Unset) {
                        let kind = self.the_type_of(&arguments[1]);
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!(
                                "Parameter #2 of Class.Call requires a Class, but received a {kind}."
                            ),
                            line,
                        }));
                    }
                } else {
                    let kind = self.the_type_of(&arguments[0]);
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!(
                            "Parameter #1 of Class.Call requires a Class, but received a {kind}."
                        ),
                        line,
                    }));
                }
            }
        }
        let base_lower = base_name.to_lowercase();
        let is_struct = base_lower == "struct"
            || base_lower == "struct.ptr"
            || crate::structs::numeric(&base_lower).is_some()
            || self
                .classes
                .get(&base_lower)
                .is_some_and(|definition| definition.is_struct)
            || self
                .class_chain(&base_lower)
                .iter()
                .any(|ancestor| ancestor == "struct" || ancestor == "struct.ptr");
        let mut n = self.classes.len() + 1;
        let key = loop {
            let candidate = format!("__dyn_class_{n}");
            if !self.classes.contains_key(&candidate) {
                break candidate;
            }
            n += 1;
        };
        let display_name = if explicit_name.is_empty() {
            String::new()
        } else {
            explicit_name
        };
        let definition = Class {
            name: display_name,
            extends: Some(crate::classes::the_spelling_of(&base_name)),
            methods: BTreeMap::new(),
            static_methods: BTreeMap::new(),
            properties: Vec::new(),
            accessors: BTreeMap::new(),
            nested: Vec::new(),
            is_struct,
            fields: Vec::new(),
            pack: 0,
        };
        self.classes.insert(key.clone(), definition);
        // The class value stores `key` in `CLASS_NAME` so `class_name_of`,
        // `DefineProp(C.Prototype, ...)` and `C()` resolve back to `self.classes[&key]`.
        let mut properties: BTreeMap<String, Property> = BTreeMap::new();
        put(&mut properties, CLASS_NAME, Value::Text(key.clone().into()));
        put(&mut properties, "prototype", prototype_value(&key));
        let class_val = Value::Object(SharedCell::new(Object {
            class: key.clone(),
            properties,
        }));
        self.class_values.borrow_mut().insert(key, class_val.clone());
        Ok(class_val)
    }

    /// The object a class makes, with the arguments already read.
    pub(super) fn construct_with_values(
        &mut self,
        class: &str,
        values: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        // Measured on the binary of v2.1-alpha.39: the `Module` of the v2.1 is
        // a class that cannot be called -- `Module("AHK")` is refused with
        // "This value of type "Class" has no method named "Call".".
        if self.dialect.carries_the_class_of_the_runtime("module")
            && class.eq_ignore_ascii_case("module")
        {
            return Err(crate::classes::the_failure_of_a_class_that_cannot_be_called(
                self, line,
            ));
        }
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && let Some((elem, count)) = Self::parse_struct_array_spec(class)
        {
            if !values.is_empty() {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Invalid number of parameters.".to_string(),
                    line,
                }));
            }
            let elem = elem.to_string();
            return self.the_struct_array(&elem, count, line);
        }
        self.resolve_struct_field_types(class, line)?;
        if let Some(layout) = self.the_struct_layout(class) {
            return self.construct_struct(class, &layout, values, line);
        }
        if !self.classes.contains_key(&class.to_lowercase())
            && let Some(result) = crate::classes::construct(class, values, self, line) {
                return result;
            }
        let object = self.the_object_of_a_class(class);
        let builtin_base = self.the_builtin_base_of(class);
        if let Some(ref base) = builtin_base {
            self.init_builtin_base_state(&object, base);
        }
        self.call_the_init(class, &object, line)?;
        if let Some((defining, method)) = self.find_the_instance_method_in(class, "__new") {
            let result = self.call_method_with(&defining, &method, &object, values, line)?;
            if self.dialect.is_the_v1() && matches!(result, Value::Object(_)) {
                return Ok(result);
            }
        } else if let Some(ref base) = builtin_base
            && (matches!(base.as_str(), "array" | "uarray" | "map" | "buffer")
                || crate::classes::error::the_spelling_of(base).is_some()
                || crate::classes::error::the_message_of_the_extension(base).is_some())
        {
            let call_class = match base.as_str() {
                "uarray" => "array",
                "umap" => "map",
                other => other,
            };
            if let Some(result) =
                crate::classes::call(call_class, "__new", &object, values, self, line)
            {
                result?;
            }
        }
        Ok(object)
    }

    /// Initialize internal storage when instantiating a subclass of a built-in container/buffer.
    pub(super) fn init_builtin_base_state(&self, object: &Value, base: &str) {
        match base {
            "array" => crate::classes::array::init_state(object),
            "uarray" => crate::classes::array::init_state_unsorted(object),
            "map" => crate::classes::map::init_state(object, self),
            "buffer" => crate::classes::buffer::allocate(object, 0),
            _ => {}
        }
    }

    /// The object of a class: an object of that class, with nothing in it.
    pub(super) fn the_object_of_a_class(&self, class: &str) -> Value {
        Value::Object(SharedCell::new(Object {
            class: class.to_lowercase(),
            properties: BTreeMap::new(),
        }))
    }

    /// The `__Init` of an instance, the way v2 calls it.
    ///
    /// The most derived `__Init` is the one that runs: the explicit one of
    /// the class, or the automatic one that carries the variables of the
    /// class. The automatic one calls the `__Init` of the base before it
    /// assigns the variables, and the explicit one calls nothing: the
    /// variables of the base are not assigned when the derived has an
    /// `__Init` of its own.
    pub(super) fn call_the_init(
        &mut self,
        class: &str,
        object: &Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let chain = self.class_chain(class);
        self.call_the_init_of(&chain, object, line)
    }

    /// The initialisation of a class of v2.
    ///
    /// A class is initialised when it is first used: the statement that
    /// defines it and the first reference to it. The variables that belong
    /// to the class are assigned then, and the `__New` that is static is
    /// the one that runs.
    pub(super) fn initialise_the_class(&mut self, class: &str, line: u32) -> Result<(), RuntimeFailure> {
        let key = class.to_lowercase();
        // A class of the runtime has no variables of its own.
        if !self.classes.contains_key(&key) {
            return Ok(());
        }
        if !self.initialised.borrow_mut().insert(key.clone()) {
            // The class is already initialised.
            return Ok(());
        }
        self.assign_the_static_variables(&key)?;
        // Measured on v2.0.33: nested classes initialise (static fields and
        // static `__New`) after the outer class's static fields and before the
        // outer class's static `__New` (`Oa,Ib,In,On`).
        if let Some(nested) = self.classes.get(&key).map(|def| def.nested.clone()) {
            for inner in nested {
                self.initialise_the_class(&inner, line)?;
            }
        }
        if let Some((defining, method)) = self.find_the_static_method_in(&key, "__new")
            && let Some(value) = self.class_value_of(&key) {
                self.call_method(&defining, &method, &value, &[], line)?;
            }
        Ok(())
    }

    /// The variables that belong to a class, assigned to the class.
    pub(super) fn assign_the_static_variables(&mut self, class: &str) -> Result<(), RuntimeFailure> {
        let Some(definition) = self.classes.get(class).cloned() else {
            return Ok(());
        };
        let Some(value) = self.class_value_of(class) else {
            return Ok(());
        };
        let Value::Object(object) = value else {
            return Ok(());
        };
        let scope = self.take_scope();
        scope
            .borrow_mut()
            .insert("this".to_string(), Value::Object(object.clone()));
        self.scopes.push(scope);
        let outcome = (|| -> Result<(), RuntimeFailure> {
            for property in &definition.properties {
                if !property.is_static {
                    continue;
                }
                let value = match &property.value {
                    Some(node) => self.evaluate(node)?,
                    None => Value::Text("".into()),
                };
                put(&mut object.borrow_mut().properties, &property.name, value);
            }
            Ok(())
        })();
        self.pop_and_recycle_scope();
        outcome
    }

    /// The method a name asks for, on a class, and that is static.
    ///
    /// A method that belongs to the class is not one of an instance: the
    /// `__New` that is static is the initialiser of the class, and it does
    /// not run when an instance is made.
    pub(super) fn find_the_static_method_in(
        &self,
        class: &str,
        name: &str,
    ) -> Option<(Text, Rc<CompiledMethod>)> {
        self.find_method_in_hierarchy(class, name, true)
    }

    /// The method a name asks for, on a class, and that is not static.
    pub(super) fn find_the_instance_method_in(
        &self,
        class: &str,
        name: &str,
    ) -> Option<(Text, Rc<CompiledMethod>)> {
        self.find_method_in_hierarchy(class, name, false)
    }

    /// The `__Init` of an instance, over the chain of the classes.
    ///
    /// The chain goes from the class itself to the base of it.
    pub(super) fn call_the_init_of(
        &mut self,
        chain: &[String],
        object: &Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        for (index, name) in chain.iter().enumerate() {
            let Some(definition) = self.classes.get(name).cloned() else {
                continue;
            };
            if let Some(method) = definition.methods.get("__init").cloned() {
                // The `__Init` of this class: it runs, and the ones of the
                // base do not.
                //
                // Measured on the binary of v2.0.19: the
                // properties of the class are assigned after the body of the
                // `__Init`, and not before it -- the body may write them,
                // and the assignment of the class is the one that is left.
                self.call_method(name, &method, object, &[], line)?;
                self.assign_the_variables(name, object)?;
                return Ok(());
            }
            if !definition.properties.is_empty() {
                // The automatic `__Init`: the base comes first, and then
                // the variables of this class.
                if index + 1 < chain.len() {
                    self.call_the_init_of(&chain[index + 1..], object, line)?;
                }
                self.assign_the_variables(name, object)?;
                return Ok(());
            }
        }
        Ok(())
    }

    /// The variables of a class, assigned to the object.
    pub(super) fn assign_the_variables(&mut self, class: &str, object: &Value) -> Result<(), RuntimeFailure> {
        let Some(definition) = self.classes.get(class).cloned() else {
            return Ok(());
        };
        let Value::Object(cell) = object else {
            return Ok(());
        };
        // Measured on the binary of v2.0.19: the initialiser of
        // a variable of an instance runs with `this` bound to the instance --
        // the `x := 123` and the `y := this.x` of one class answer 123 and
        // 123 -- and the variables that were assigned before the one that
        // runs are there for it to read.
        let scope = self.take_scope();
        scope.borrow_mut().push_unique(THIS_TEXT, object.clone());
        self.scopes.push(scope);
        let outcome = self.assign_the_variables_of_the_instance(&definition, object, cell);
        self.pop_and_recycle_scope();
        outcome
    }

    /// The variables of one class, assigned to the object of the instance.
    ///
    /// The scope of the `this` of the instance is the one of the caller, and
    /// the failure of an initialiser leaves it to be popped.
    pub(super) fn assign_the_variables_of_the_instance(
        &mut self,
        definition: &Class,
        object: &Value,
        cell: &SharedCell<Object>,
    ) -> Result<(), RuntimeFailure> {
        for property in &definition.properties {
            // A variable that belongs to the class is not one of the
            // instance: it is the class that has it.
            if property.is_static {
                continue;
            }
            let value = match &property.value {
                Some(node) => self.evaluate(node)?,
                None => Value::Text("".into()),
            };
            // A variable of the class that has a getter of its own is one
            // name and not two: the write of it goes through the property.
            //
            // Measured on the binary of v2.0.19: the
            // construction of the class is refused with "Property is
            // read-only." when the property has no setter.
            if self.the_accessor_of(object, &property.name).is_some() {
                self.the_write_of_an_accessor(object, &property.name, &[], value, 0)?;
                continue;
            }
            if !self.dialect.is_the_v1() {
                self.write_property(object, &property.name, value, 0)?;
            } else {
                put(&mut cell.borrow_mut().properties, &property.name, value);
            }
        }
        Ok(())
    }

    /// The values of a list of arguments.
    ///
    /// Measured on the binary of v2.0.19: the argument that
    /// carries the star is the items of the value it names, spread into the
    /// arguments in their place.
    pub(super) fn evaluate_all(
        &mut self,
        arguments: &[Node],
    ) -> Result<crate::bpath_prim::SmallBuf<Value, 4>, RuntimeFailure> {
        Ok(self.evaluate_the_arguments(arguments)?.0)
    }

    /// The values of a list of arguments, and which of them are missing.
    ///
    /// A missing value is a hole that the call was written with: it keeps
    /// its place, and the parameter it lands on has no value. The values of
    /// a spread are never missing: they are the items of a value.
    pub(super) fn evaluate_the_arguments(
        &mut self,
        arguments: &[Node],
    ) -> Result<
        (
            crate::bpath_prim::SmallBuf<Value, 4>,
            crate::bpath_prim::SmallBuf<bool, 4>,
        ),
        RuntimeFailure,
    > {
        let mut values = crate::bpath_prim::SmallBuf::with_capacity(arguments.len());
        let mut missing = crate::bpath_prim::SmallBuf::with_capacity(arguments.len());
        for argument in arguments {
            if let Node::Spread { value, line } = argument {
                let spread = self.evaluate(value)?;
                let items = self.the_items_of_a_spread(&spread, *line)?;
                for item in items {
                    if is_a_value_without_one(&item) || matches!(item, Value::Unset) {
                        values.push(Value::Unset);
                        missing.push(true);
                    } else {
                        values.push(item);
                        missing.push(false);
                    }
                }
                continue;
            }
            values.push(self.evaluate(argument)?);
            missing.push(matches!(argument, Node::Empty { .. }));
        }
        Ok((values, missing))
    }

    /// The values of the arguments of a call of the v1, the places that are
    /// holes, and what the arguments did to the line.
    ///
    /// Measured on the binary of v1.1.37.02: the argument that comes after
    /// an argument that poisons the line still runs -- the `K((), F())` runs
    /// `F()`, and so do the `f.Method((), F())` and the `g.Call((), F())` --
    /// and the call that holds them is not made. The argument that comes
    /// after the item of a list that is not there does not run when the call
    /// is one the script wrote: the `K((1,,2), F())` runs nothing, and the
    /// `f.Method((1,,2), F())` runs `F()`.
    ///
    /// The flag of the line is put back before every argument, so that a call
    /// among the arguments is made, and the poison of the arguments is given
    /// back at the end for the caller to refuse the call with.
    pub(super) fn the_arguments_of_a_call_of_the_v1(
        &mut self,
        arguments: &[Node],
        the_rest_runs: bool,
    ) -> Result<
        (
            crate::bpath_prim::SmallBuf<Value, 4>,
            crate::bpath_prim::SmallBuf<bool, 4>,
            TheBlankOfTheLine,
        ),
        RuntimeFailure,
    > {
        let before = self.the_blank_of_the_line;
        let mut poison = TheBlankOfTheLine::No;
        let mut values = crate::bpath_prim::SmallBuf::with_capacity(arguments.len());
        let mut missing = crate::bpath_prim::SmallBuf::with_capacity(arguments.len());
        for argument in arguments {
            if before == TheBlankOfTheLine::Stops
                || (!the_rest_runs && poison == TheBlankOfTheLine::Stops)
            {
                break;
            }
            self.the_blank_of_the_line = TheBlankOfTheLine::No;
            if let Node::Spread { value, line } = argument {
                let spread = self.evaluate(value)?;
                let items = self.the_items_of_a_spread(&spread, *line)?;
                for item in items {
                    if is_a_value_without_one(&item) || matches!(item, Value::Unset) {
                        values.push(Value::Text("".into()));
                        missing.push(true);
                    } else {
                        values.push(item);
                        missing.push(false);
                    }
                }
            } else {
                values.push(self.evaluate(argument)?);
                missing.push(matches!(argument, Node::Empty { .. }));
            }
            let after = self.the_blank_of_the_line;
            if after == TheBlankOfTheLine::Stops || poison == TheBlankOfTheLine::Stops {
                poison = TheBlankOfTheLine::Stops;
            } else if after == TheBlankOfTheLine::Poisons {
                poison = TheBlankOfTheLine::Poisons;
            }
        }
        self.the_blank_of_the_line = if before == TheBlankOfTheLine::Stops
            || poison == TheBlankOfTheLine::Stops
        {
            TheBlankOfTheLine::Stops
        } else if before == TheBlankOfTheLine::Poisons
            || poison == TheBlankOfTheLine::Poisons
        {
            TheBlankOfTheLine::Poisons
        } else {
            TheBlankOfTheLine::No
        };
        Ok((values, missing, poison))
    }

    /// The items of the value that a spread argument names.
    ///
    /// Measured on the binary of v2.0.19: a spread enumerates
    /// its value the way a `for` loop does -- an array gives its items, a
    /// map its keys -- and a value that cannot be enumerated is refused
    /// with "Value not enumerable.".
    /// The keys of a value and the value under each, the way a `for` with
    /// two variables walks it.
    ///
    /// The object of an initialization of the `Struct` of the AHK_H gives
    /// them: an object of the v1 has no class the modules of the classes
    /// know, and the enumerator is the one way to read every object alike.
    pub(crate) fn the_pairs_of_a_value(
        &mut self,
        value: &Value,
        line: u32,
    ) -> Result<Vec<(Value, Value)>, RuntimeFailure> {
        if self.dialect.the_for_is_the_one_of_the_v1() {
            // The `for` of the v1 walks the own properties of an object.
            return Ok(self.the_pairs_of_the_v1(value, line)?.unwrap_or_default());
        }
        let enumerator = self.the_enumerator(value, 2, line)?;
        self.check_the_enumerator(&enumerator, line)?;
        // The variables of the enumeration are not the script's: the name
        // cannot be written, because a name of a variable cannot carry the
        // null character.
        let variables = [SPREAD_VARIABLE.to_string(), format!("{SPREAD_VARIABLE}2")];
        let mut pairs = Vec::new();
        while let Some(item) = self.the_next_item(&enumerator, &variables, 2, line)? {
            if let Value::List(pair) = item
                && pair.len() == 2
            {
                pairs.push((pair[0].clone(), pair[1].clone()));
            }
        }
        Ok(pairs)
    }

    pub(super) fn the_items_of_a_spread(
        &mut self,
        value: &Value,
        line: u32,
    ) -> Result<Vec<Value>, RuntimeFailure> {
        let enumerator = self.the_enumerator(value, 1, line)?;
        self.check_the_enumerator(&enumerator, line)?;
        let variables = [SPREAD_VARIABLE.to_string()];
        let mut items = Vec::new();
        while let Some(item) = self.the_next_item(&enumerator, &variables, 1, line)? {
            items.push(item);
        }
        Ok(items)
    }

}

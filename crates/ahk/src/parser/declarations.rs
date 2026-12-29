use super::*;

impl Parser {
    /// A class: `class Name extends Base { }`.
    pub(super) fn parse_class(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        self.parse_the_class(token, None)
    }

    /// A class, and the class that holds it.
    ///
    /// The name of a class inside a class is the name of the class that
    /// holds it and the name of it.
    ///
    /// Measured on the binary of v2.0.19: the class inside
    /// `Outer` is "Outer.Inner", and the class inside `Outer.Middle` is
    /// "Outer.Middle.Inner".
    pub(super) fn parse_the_class(&mut self, token: Token, outer: Option<&str>) -> Result<Node, SyntaxError> {
        let name_token = self.next();
        self.parse_the_class_with_the_name(token, name_token, outer)
    }

    /// A class, with the name of it already read.
    pub(super) fn parse_the_class_with_the_name(
        &mut self,
        token: Token,
        name_token: Token,
        outer: Option<&str>,
    ) -> Result<Node, SyntaxError> {
        // The name of the class is the token that was read last: the place of
        // it is where the text of the refusal of the brace begins.
        let name_at = self.position - 1;
        // Measured on the binary of v2.0.19: a function may
        // not contain a class, and the line of the class is the one that is
        // named.
        if self.in_function {
            return Err(SyntaxError {
                message: format!(
                    "Functions cannot contain classes.\n     Specifically: {}",
                    the_source_of_the_line(self, token.line)
                ),
                line: token.line,
                column: token.column,
            });
        }
        // Measured on the binary of v2.0.19: the name of a
        // class may be the name of a function of the machine -- `class
        // ExitApp { }` is a class -- and the word that the language
        // reserves may not be the name of a class.
        let the_name_is_a_function = name_token.kind == TokenKind::Keyword
            && matches!(
                crate::lexer::the_refusal_of_a_word(&name_token.value),
                Some(TheRefusal::Func)
            );
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 takes the name of a class as it is written, and a word of the
        // language is a name of it: the `class if` is a class.
        let the_name_is_a_word = self
            .dialect
            .the_name_of_a_class_may_be_a_word_of_the_language()
            && name_token.kind == TokenKind::Keyword;
        let the_name_is_a_nested_class = outer.is_some()
            && name_token.kind == TokenKind::Keyword
            && matches!(
                crate::lexer::the_refusal_of_a_word(&name_token.value),
                Some(TheRefusal::Class)
            );
        if name_token.kind != TokenKind::Name
            && !the_name_is_a_function
            && !the_name_is_a_word
            && !the_name_is_a_nested_class
        {
            // Measured on the binary of v2.0.19: a name that
            // begins with a number is refused by the lexer, a reserved word
            // is a word that cannot be a name, and the brace is what is
            // unexpected when there is no name at all.
            let message = match name_token.kind {
                TokenKind::Number => format!(
                    "This class name starts with a number, which is not allowed:\n{:?}",
                    name_token.value
                ),
                TokenKind::Keyword => {
                    // Measured on the binary of v2.0.19: the
                    // `Class` is a class of the dialect, and a class of the
                    // script may not have its name.
                    if matches!(
                        crate::lexer::the_refusal_of_a_word(&name_token.value),
                        Some(TheRefusal::Class)
                    ) {
                        "This class declaration conflicts with an existing Class.\n     Specifically: Class".to_string()
                    } else {
                        format!(
                            "The following reserved word must not be used as a class name:\n{:?}",
                            name_token.value
                        )
                    }
                }
                _ => "Unexpected \"{\"".to_string(),
            };
            return Err(SyntaxError {
                message,
                line: name_token.line,
                column: name_token.column,
            });
        }
        if !self.dialect.is_the_v1() && name_token.value.eq_ignore_ascii_case("isset") {
            return Err(SyntaxError {
                message: format!(
                    "The following reserved word must not be used as a class name:\n{:?}",
                    name_token.value
                ),
                line: name_token.line,
                column: name_token.column,
            });
        }
        let mut extends = None;
        // Measured on the binary of v2.0.19: the `extends` is a
        // name in v2, and the base of a class is the name that comes after
        // it.
        if self.at_the_name("extends") {
            self.next();
            let base = self.next();
            let base_is_class_keyword =
                base.kind == TokenKind::Keyword && base.value.eq_ignore_ascii_case("class");
            if base.kind != TokenKind::Name && !base_is_class_keyword {
                // Measured on the binary of v2.0.19: the base
                // of a class is a class, and the one that is not there is
                // named.
                return Err(SyntaxError {
                    message: format!(
                        "Unknown class.\n     Specifically: {}",
                        the_source_of_a_token(self, &base)
                    ),
                    line: base.line,
                    column: base.column,
                });
            }
            // The base of a class may be a class that is inside another
            // class, and then the name of it has the class in front: the
            // point is in the middle of the name.
            //
            // Measured on the binary of v2.0.33: the class of
            // the controls of a window is a nested class of the class
            // `Gui`, and `class A extends Gui.Control {` is a class of the
            // script.
            let mut name = base.value.clone();
            while self.at_the_point_of_a_base() {
                self.next();
                let member = self.next();
                name.push('.');
                name.push_str(&member.value);
            }
            extends = Some(name);
        }
        let is_struct = token.value.eq_ignore_ascii_case("struct")
            || (self.dialect.policy().parser.the_struct_keyword_is_known
                && extends.as_deref().is_some_and(|base| {
                    base.eq_ignore_ascii_case("struct")
                        || base.eq_ignore_ascii_case("struct.ptr")
                        || base.eq_ignore_ascii_case("struct.array")
                }));
        if is_struct && extends.is_none() {
            extends = Some("Struct".to_string());
        }
        // The name of a class inside a class is the name of the class that
        // holds it and the name of it.
        let name = match outer {
            Some(outer) => format!("{outer}.{}", name_token.value),
            None => name_token.value.clone(),
        };
        // The base of the class is checked when the script is read: it may
        // be declared after the class that extends it.
        if let Some(base) = &extends {
            self.bases.push((
                name.clone(),
                base.clone(),
                name_token.line,
                name_token.column,
            ));
        }
        // The duplicates of the class are refused while its body is read,
        // the way v2 refuses them: the first duplicate of the body is the
        // one that is reported.
        let is_struct_decl = token.value.eq_ignore_ascii_case("struct");
        let members = self.parse_class_body(name_token.line, &name, name_at)?;
        self.the_name_is_declared_twice(&name, true, name_token.line, name_token.column)?;
        let class_key = name.to_lowercase();
        self.module_declarations
            .insert((self.current_module.clone(), true, class_key.clone()));
        if self.current_module == "__main" {
            self.classes.insert(class_key.clone(), name.clone());
        }
        self.defined.insert(class_key);
        let is_struct = is_struct || !members.fields.is_empty();
        // A `class` that names a type of a struct as its base is refused at
        // the load, so a plain `class` with typed fields is still a class
        // rather than a struct for inheritance checks (`class B extends A`).
        if is_struct_decl {
            self.structs.push(name.to_lowercase());
        }
        Ok(Node::ClassDef(Box::new(ClassDefNode {
            name,
            extends,
            methods: members.methods,
            properties: members.properties,
            accessors: members.accessors,
            nested: members.nested,
            is_struct,
            fields: members.fields,
            pack: members.pack,
            line: token.line,
        })))
    }

    /// The type specifier of a typed field of a struct of the v2.1. It is a
    /// class name (possibly dotted, such as `S2.Ptr`), optionally called as a
    /// factory expression (such as `CString(32, "UTF-8")`), and it may carry
    /// the number of instances of an array: `Int32[10]`.
    pub(super) fn the_type_specifier_of_a_field(&mut self) -> Result<TheTypeSpecifier, SyntaxError> {
        if !matches!(
            self.peek().kind,
            TokenKind::Name | TokenKind::Keyword | TokenKind::Number
        ) {
            return Err(self.error("Invalid class variable declaration.".to_string()));
        }
        let name = self.next();
        let line = name.line;
        let mut text = name.value.clone();
        let mut segments = vec![name.value.clone()];
        while self.at_op(&["."]) {
            self.next();
            let member = self.next();
            text.push('.');
            text.push_str(&member.value);
            segments.push(member.value);
        }
        let mut type_expr = None;
        if self.at_op(&["("]) {
            self.next();
            let arguments = self.parse_arguments()?;
            self.expect_op(")")?;
            let expr = if segments.len() == 1 {
                Node::Call {
                    name: segments[0].clone(),
                    arguments,
                    line,
                }
            } else {
                let mut target = Node::Var {
                    name: segments[0].clone(),
                    line,
                };
                for segment in &segments[1..segments.len() - 1] {
                    target = Node::Property {
                        target: Box::new(target),
                        name: MemberName::Text(segment.clone()),
                        line,
                    };
                }
                Node::MethodCall {
                    target: Box::new(target),
                    name: MemberName::Text(segments[segments.len() - 1].clone()),
                    arguments,
                    line,
                }
            };
            type_expr = Some(Box::new(expr));
        }
        let mut count_var = None;
        let mut count_expr = None;
        if self.at_op(&["["]) {
            self.next();
            if self.at_op(&["]"]) {
                self.next();
                text.push_str("[]");
            } else {
                let first = self.peek().clone();
                let plain = matches!(first.kind, TokenKind::Number | TokenKind::Name)
                    && self
                        .tokens
                        .get(self.position + 1)
                        .is_some_and(|next| next.kind == TokenKind::Op && next.value == "]");
                if plain {
                    let count = self.next();
                    if count.kind == TokenKind::Name {
                        count_var = Some(count.value.clone());
                    }
                    text.push('[');
                    text.push_str(&count.value);
                    text.push(']');
                    self.expect_op("]")?;
                } else {
                    // A whole expression, `Type[n+1]`: the layout reads its
                    // value when it is first needed.
                    let outer_bracket = self.expected_bracket;
                    self.expected_bracket = Some("]");
                    count_expr = Some(Box::new(self.the_expression_of_a_statement()?));
                    self.expected_bracket = outer_bracket;
                    text.push_str("[expr]");
                    self.expect_op("]")?;
                }
            }
        }
        Ok((text, count_var, count_expr, type_expr))
    }

    /// The members of a union block of a struct of the v2.1. They are typed
    /// fields written the way the fields of the struct are, and the members
    /// of one block all start at the same byte of the struct.
    pub(super) fn parse_a_union_block(
        &mut self,
        fields: &mut Vec<FieldDef>,
        group: u32,
    ) -> Result<(), SyntaxError> {
        self.expect_op("{")?;
        loop {
            self.skip_newlines();
            if self.at_op(&["}"]) {
                self.next();
                return Ok(());
            }
            if self.peek().kind == TokenKind::Eof {
                return Err(self.error("Missing \"}\"".to_string()));
            }
            let name = self.next();
            if name.kind != TokenKind::Name {
                return Err(self.error(format!("Unexpected {:?}", name.value)));
            }
            self.expect_op(":")?;
            let (kind, count_var, count_expr, type_expr) = self.the_type_specifier_of_a_field()?;
            let initializer = if self.at_op(&[":="]) {
                self.next();
                Some(Box::new(self.the_expression_of_a_statement()?))
            } else {
                None
            };
            fields.push(FieldDef {
                name: name.value,
                type_name: kind,
                initializer,
                line: name.line,
                union: group,
                pack: 0,
                count_var,
                count_expr,
                type_expr,
            });
            while self.at_op(&[","]) {
                self.next();
                self.skip_newlines();
                let more_name = self.next();
                self.expect_op(":")?;
                let (more_kind, more_count, more_expr, more_type_expr) =
                    self.the_type_specifier_of_a_field()?;
                let more_initializer = if self.at_op(&[":="]) {
                    self.next();
                    Some(Box::new(self.the_expression_of_a_statement()?))
                } else {
                    None
                };
                fields.push(FieldDef {
                    name: more_name.value,
                    type_name: more_kind,
                    initializer: more_initializer,
                    line: more_name.line,
                    union: group,
                    pack: 0,
                    count_var: more_count,
                    count_expr: more_expr,
                    type_expr: more_type_expr,
                });
            }
        }
    }

    /// A class with no name, inside a class.
    ///
    /// Measured on the binary of v2.0.19: v2 reads the class
    /// and drops it, and the class that holds it does not own it: the own
    /// properties of the class that holds it are the ones it had before.
    pub(super) fn parse_the_class_with_no_name(
        &mut self,
        token: Token,
        name: &str,
        class_at: usize,
    ) -> Result<(), SyntaxError> {
        // The brace of the class is the token that was read as its name, and
        // the name of the class is where the text of the refusal begins.
        self.parse_the_members_of_a_class(token.line, name, class_at, class_at)?;
        Ok(())
    }

    /// The members of a class: the methods and the properties.
    pub(super) fn parse_class_body(
        &mut self,
        line: u32,
        name: &str,
        name_at: usize,
    ) -> Result<TheMembersOfAClass, SyntaxError> {
        self.with_recursion_depth(|this| this.parse_class_body_inner(line, name, name_at))
    }

    fn parse_class_body_inner(
        &mut self,
        line: u32,
        name: &str,
        name_at: usize,
    ) -> Result<TheMembersOfAClass, SyntaxError> {
        // The brace may be on a line of its own.
        self.skip_newlines();
        if !self.at_op(&["{"]) {
            // Measured on the binary of v2.0.19: the class
            // needs the braces, and the line of the class is the one that is
            // named.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 names the text that comes after the word "class", and
            // the name of the class is where that text begins.
            let text = if self.dialect.the_missing_brace_of_a_class_names_the_class() {
                the_source_of_the_rest_of_the_line(self, name_at)
            } else {
                the_source_of_the_line(self, line)
            };
            return Err(SyntaxError {
                message: format!("Missing \"{{\"\n     Specifically: {text}"),
                line,
                column: self
                    .tokens
                    .iter()
                    .find(|token| token.line == line)
                    .map(|token| token.column)
                    .unwrap_or(1),
            });
        }
        let open = self.position;
        self.expect_op("{")?;
        self.parse_the_members_of_a_class(line, name, name_at, open)
    }

    /// The members of a class, after the brace that opens them.
    pub(super) fn parse_the_members_of_a_class(
        &mut self,
        line: u32,
        name: &str,
        class_at: usize,
        open: usize,
    ) -> Result<TheMembersOfAClass, SyntaxError> {
        if !self.the_body_begins_on_the_next_line()
            && !(self.dialect.is_the_v1() && self.tokens[open].line > line)
        {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 names the text that comes after the word "class", and
            // the name of the class is where that text begins.
            let message = if self.dialect.the_missing_brace_of_a_class_names_the_class() {
                format!(
                    "Missing \"{{\"\n     Specifically: {}",
                    the_source_of_the_rest_of_the_line(self, class_at)
                )
            } else {
                self.the_message_of_the_opening_brace("class", line)
            };
            return Err(self.error(message));
        }
        let mut methods = Vec::new();
        let mut properties = Vec::new();
        let mut accessors = Vec::new();
        let mut nested = Vec::new();
        let mut fields = Vec::new();
        // The packing of a struct defaults to the active top-level `#StructPack`
        // directive (0 = natural alignment), and may be overridden inside its body.
        let mut pack = self.struct_pack;
        // The union blocks of a struct, in order of definition.
        let mut unions = 0u32;
        // The names that are taken, and the table that each kind of member
        // has.
        //
        // Measured on the binary of v2.0.19: a name may be
        // declared only once in a table, and the tables of a class are six:
        // the methods of the instance, the methods of the class, the
        // properties of the instance and the properties of the class, and
        // the properties that have a getter or a setter. A method and a
        // property are two names and not one, and the case of the name does
        // not count.
        let mut instance_methods: Vec<String> = Vec::new();
        let mut class_methods: Vec<String> = Vec::new();
        let mut instance_properties: Vec<String> = Vec::new();
        let mut class_properties: Vec<String> = Vec::new();
        let mut instance_accessors: Vec<String> = Vec::new();
        let mut class_accessors: Vec<String> = Vec::new();
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // body of a class of the v1 has one set of names, and a member that
        // is written twice is refused whatever it is.
        let mut the_names: Vec<String> = Vec::new();
        let one_set = self.dialect.the_names_of_the_body_of_a_class_are_one_set();
        // The body of a class is inside a class, and the `super` of v2 is
        // only valid there.
        let was_in_a_class = self.in_class;
        self.in_class = true;
        // The statement that is being read is the one of the member, and
        // the class gives its place back when it is done.
        let statement_start = self.statement_start;
        loop {
            self.skip_newlines();
            let token = self.peek().clone();
            if token.kind == TokenKind::Eof {
                // Measured on the binary of v2.0.19: the
                // brace that is not closed is named, and the class that
                // was open is the one that is named with it.
                return Err(SyntaxError {
                    message: format!("Missing \"}}\"\n     Specifically: {name}"),
                    line: token.line,
                    column: token.column,
                });
            }
            if token.kind == TokenKind::Op && token.value == "}" {
                self.the_closing_brace_is_refused(open)?;
                self.position += 1;
                break;
            }
            // The `#StructPack` of the body sets the alignment of the
            // fields of the struct. The parameter is the text that follows
            // the name, carried by the next token, and the values the
            // binary accepts are nought, one, two, four and eight
            // (`Object::IsValidStructPack`, `source/script_object.cpp`).
            if token.kind == TokenKind::Directive
                && token.value.eq_ignore_ascii_case("structpack")
                && self.dialect.policy().parser.the_struct_keyword_is_known
            {
                self.next();
                let argument = if self.peek().kind == TokenKind::String {
                    self.next().value
                } else {
                    String::new()
                };
                let trimmed = argument.trim();
                let value = if trimmed.is_empty() {
                    Some(0u8)
                } else {
                    trimmed.parse::<u8>().ok()
                };
                if !matches!(value, Some(0 | 1 | 2 | 4 | 8)) {
                    return Err(SyntaxError {
                        message: format!("Parameter #1 invalid.\n     Specifically: {}", trimmed),
                        line: token.line,
                        column: token.column,
                    });
                }
                pack = value.expect("the pack was checked");
                self.end_of_statement()?;
                continue;
            }
            // Directives such as `#DllLoad`, `#Warn`, `#HotIf`, `#Requires`
            // are permitted inside class bodies in AHK v2 / v2.1 / v1.
            if token.kind == TokenKind::Directive {
                let _ = self.parse_directive()?;
                continue;
            }
            // A member may belong to the class and not to an instance.
            let mut is_static = false;
            let start = self.position;
            // The member is the statement that is being read, and a
            // token that cannot be there names it.
            self.statement_start = start;
            if self.at_keyword(&["static"])
                && !self.tokens.get(self.position + 1).is_some_and(|next| {
                    next.kind == TokenKind::Op
                        && matches!(next.value.as_str(), ":=" | "=" | "=>" | "(" | "{" | ",")
                })
            {
                self.next();
                is_static = true;
            }
            let name_token = self.next();
            // The union block of a struct of the v2.1: `union { name :
            // Type, ... }`. Its members are typed fields like the ones of
            // the struct, but they overlap in the memory of it.
            if self.dialect.policy().parser.the_struct_keyword_is_known
                && name_token.kind == TokenKind::Name
                && name_token.value.eq_ignore_ascii_case("union")
                && self.at_op(&["{"])
            {
                unions += 1;
                self.parse_a_union_block(&mut fields, unions)?;
                continue;
            }
            // The place of the token that was read: the brace of a class
            // with no name is the token that was read as its name.
            let name_at = self.position - 1;
            if name_token.kind == TokenKind::Keyword
                && name_token.value.eq_ignore_ascii_case("class")
                && !self.at_op(&[":=", "=", "=>", ",", "("])
                && !(self.dialect.is_the_v1() && self.at_end_of_statement())
            {
                // A class inside a class. Its name is a name of the class
                // that holds it: it is a property of it, and the duplicate
                // of it is refused the way the duplicate of a property is.
                //
                // Measured on the binary of v2.0.19: "Duplicate
                // declaration.\n     Specifically: Inner", and the name of
                // the class is not the name of the class that holds it.
                let nested_name = self.next();
                match nested_name.kind {
                    TokenKind::Name => {
                        if !self.dialect.is_the_v1()
                            && nested_name.value.eq_ignore_ascii_case("isset")
                        {
                            return Err(SyntaxError {
                                message: format!(
                                    "The following reserved word must not be used as a class name:\n{:?}",
                                    nested_name.value
                                ),
                                line: nested_name.line,
                                column: nested_name.column,
                            });
                        }
                    }
                    // Measured on the binary of v2.0.19: the
                    // name of a class may not begin with a number, and a
                    // reserved word is not the name of a class.
                    TokenKind::Number => {
                        return Err(SyntaxError {
                            message: format!(
                                "This class name starts with a number, which is not allowed:\n{:?}",
                                nested_name.value
                            ),
                            line: nested_name.line,
                            column: nested_name.column,
                        });
                    }
                    TokenKind::Keyword
                        if matches!(
                            crate::lexer::the_refusal_of_a_word(&nested_name.value),
                            Some(TheRefusal::Class | TheRefusal::Func)
                        ) || self
                            .dialect
                            .the_name_of_a_class_may_be_a_word_of_the_language() => {}
                    TokenKind::Keyword => {
                        return Err(SyntaxError {
                            message: format!(
                                "The following reserved word must not be used as a class name:\n{:?}",
                                nested_name.value
                            ),
                            line: nested_name.line,
                            column: nested_name.column,
                        });
                    }
                    // Measured on the binary of v2.0.19: a
                    // class with no name is read and dropped, and the class
                    // that holds it does not own it.
                    _ => {
                        self.parse_the_class_with_no_name(name_token, name, name_at)?;
                        continue;
                    }
                }
                let key = nested_name.value.to_lowercase();
                if class_properties.contains(&key) {
                    // Measured on the binary of AutoHotkey v1.1.37.02 the v1 refuses the class that is declared
                    // twice with "Duplicate class definition.\n     Specifically:
                    // D", and the name is the one that was written.
                    let message = if self
                        .dialect
                        .the_class_that_is_declared_twice_has_its_own_words()
                    {
                        format!(
                            "Duplicate class definition.\n     Specifically: {}",
                            nested_name.value
                        )
                    } else {
                        format!(
                            "Duplicate declaration.\n     Specifically: {}",
                            nested_name.value
                        )
                    };
                    return Err(SyntaxError {
                        message,
                        line: nested_name.line,
                        column: nested_name.column,
                    });
                }
                class_properties.push(key);
                let line = name_token.line;
                let column = name_token.column;
                let class =
                    self.parse_the_class_with_the_name(name_token, nested_name, Some(name))?;
                // A class may not be static: v2 names the whole of the
                // definition, and not the line of it.
                //
                // Measured on the binary of v2.0.19:
                // "Not a valid method, class or property definition.
                // Specifically: static class Inner { }".
                if is_static {
                    return Err(SyntaxError {
                        message: format!(
                            "Not a valid method, class or property definition.\n     Specifically: {}",
                            the_source_of_a_definition(self, start, self.position)
                        ),
                        line,
                        column,
                    });
                }
                nested.push(class);
                continue;
            }
            if name_token.kind == TokenKind::Number && the_number_is_a_float(&name_token) {
                // Measured on the binary of v2.0.19: the name
                // of a property may be a number, and the number that is a
                // float is not a name at all.
                if self.at_op(&[":=", "="]) {
                    // The assignment of a name that is not a name of the
                    // class is refused with the words of v2.
                    return Err(SyntaxError {
                        message: format!(
                            "Unknown class var.\n     Specifically: {}",
                            the_source_of_the_line(self, name_token.line)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                return Err(SyntaxError {
                    message: format!(
                        "Not a valid method, class or property definition.\n     Specifically: {}",
                        the_source_of_the_line(self, name_token.line)
                    ),
                    line: name_token.line,
                    column: name_token.column,
                });
            }
            if name_token.kind != TokenKind::Name
                && name_token.kind != TokenKind::Keyword
                && name_token.kind != TokenKind::Number
            {
                // Measured on the binary of v2.0.19: a brace
                // in a class is a token that cannot be there, and the line
                // of it is named.
                if name_token.kind == TokenKind::Op && name_token.value == "{" {
                    return Err(SyntaxError {
                        message: format!(
                            "Unexpected \"{{\"\n     Specifically: {}",
                            the_source_of_the_line(self, name_token.line)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                // Measured on the binary of v2.0.19: a member
                // of a class that is not a name is not a valid definition,
                // and the line that says it is named.
                return Err(SyntaxError {
                    message: format!(
                        "Not a valid method, class or property definition.\n     Specifically: {}",
                        the_source_of_the_line(self, name_token.line)
                    ),
                    line: name_token.line,
                    column: name_token.column,
                });
            }
            // Measured on v2 / v2.1: `static Prototype.Field := value` (or
            // `static Prototype.Method(...)`) declares the member directly on
            // the class prototype.
            let mut name_token = name_token;
            let mut line_is_static = is_static;
            if !self.dialect.is_the_v1()
                && is_static
                && name_token.value.eq_ignore_ascii_case("prototype")
                && self.at_op(&["."])
            {
                self.next();
                name_token = self.next();
                is_static = false;
            }
            let _ = &mut line_is_static;
            if self.at_op(&["("]) {
                // Measured on the binary of v1.1.37.02: the v1
                // has no static method, and it refuses it with the words of
                // the v1: "Invalid class variable declaration.\n     Specifically:
                // __Init() {". The text is the member, from the name to the
                // brace that opens the body.
                if is_static && self.dialect.the_static_method_is_refused() {
                    return Err(SyntaxError {
                        message: format!(
                            "Invalid class variable declaration.\n     Specifically: {}",
                            self.the_text_of_a_static_member(name_at)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                // The `__Init` of the class is one that every class has: a
                // static one of its own is a duplicate of it.
                //
                // Measured on the binary of v2.0.19: "Duplicate
                // declaration.\n     Specifically: C.__Init", at the line of
                // the declaration of it.
                if is_static && name_token.value.eq_ignore_ascii_case("__init") {
                    return Err(SyntaxError {
                        message: format!(
                            "Duplicate declaration.\n     Specifically: {name}.__Init"
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                // The `__Init` of an instance and the properties of the
                // class: v2 makes the `__Init` that carries the properties,
                // and the two cannot both be there.
                //
                // Measured on the binary of v2.0.19: the
                // properties that come *before* the `__Init` are the ones
                // that cannot both be there, and the ones that come after
                // it are taken.
                if !is_static
                    && name_token.value.eq_ignore_ascii_case("__init")
                    && !instance_properties.is_empty()
                {
                    // The name of the `__Init` of the v1 is the name that was
                    // written, and not the path of it.
                    let owner = if self
                        .dialect
                        .the_duplicate_names_the_member_that_was_written()
                    {
                        String::new()
                    } else {
                        format!("{name}.Prototype.")
                    };
                    return Err(SyntaxError {
                        message: format!(
                            "Duplicate declaration.\n     Specifically: {owner}{}",
                            name_token.value
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                // The name of a method that is taken: a method of the
                // instance and a method of the class are two names and not
                // one.
                //
                // Measured on the binary of v2.0.19: "Duplicate
                // declaration.\n     Specifically: C.Prototype.Foo" for a
                // method of an instance, and "C.Foo" for a method of the
                // class. The failure is at the line of the second one.
                let taken = if is_static {
                    &mut class_methods
                } else {
                    &mut instance_methods
                };
                let key = name_token.value.to_lowercase();
                if taken.contains(&key) {
                    let owner = if self
                        .dialect
                        .the_duplicate_names_the_member_that_was_written()
                    {
                        String::new()
                    } else if is_static {
                        format!("{name}.")
                    } else {
                        format!("{name}.Prototype.")
                    };
                    return Err(SyntaxError {
                        message: format!(
                            "Duplicate declaration.\n     Specifically: {owner}{}",
                            name_token.value
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                taken.push(key.clone());
                // The body of a class of the v1 has one set of names: the
                // member is a duplicate of any member that has its name.
                //
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // "Duplicate declaration.\n     Specifically: x", and the name
                // is the one that was written.
                if one_set {
                    if the_names.contains(&name_token.value.to_lowercase()) {
                        return Err(SyntaxError {
                            message: format!(
                                "Duplicate declaration.\n     Specifically: {}",
                                name_token.value
                            ),
                            line: name_token.line,
                            column: name_token.column,
                        });
                    }
                    the_names.push(name_token.value.to_lowercase());
                }
                self.next();
                let parameters = self.parse_parameters()?;
                self.expect_op(")")?;
                self.scope_of_the_functions.push(format!(
                    "\u{1}method:{}:{}:{}",
                    name.to_lowercase(),
                    name_token.value.to_lowercase(),
                    name_token.line
                ));
                self.record_scope_locals(
                    self.scope_of_the_functions.clone(),
                    &parameters,
                    &Declarations::default(),
                    &[],
                );
                self.parameters.push(
                    parameters
                        .iter()
                        .map(|parameter| parameter.name.clone())
                        .collect(),
                );
                self.assignments.push(Vec::new());
                self.nested_functions.push(BTreeMap::new());
                self.catch_classes.push(Vec::new());
                // A method may not contain a class either.
                let was_in_a_function = self.in_function;
                self.in_function = true;
                // Measured on the binary of v2.0.19: the body of
                // a method may be an expression too, and the fat arrow is
                // what says so.
                let names_the_class = self.dialect.the_class_that_is_not_closed_names_the_class();
                let (body, body_line) = if self.the_fat_arrow_comes_next() {
                    let body = self.the_body_of_a_fat_arrow(name_token.line, false)?;
                    (body, name_token.line)
                } else {
                    self.the_body_of_a_scope("method", name_token.line)
                        .map_err(|mut error| {
                            // Measured on the binary of AutoHotkey v1.1.37.02 the v1 names the class when the file
                            // ends inside a method of it.
                            if names_the_class && error.message.starts_with("Missing \"}\"") {
                                error.message =
                                    format!("Missing \"}}\"\n     Specifically: {name}");
                            }
                            error
                        })?
                };
                // Measured on the binary of v2.0.19: the name
                // of a method may not begin with a number, and the name is
                // named with it.
                if name_token.kind == TokenKind::Number {
                    return Err(SyntaxError {
                        message: format!(
                            "This method name starts with a number, which is not allowed:\n{:?}",
                            the_name_that_begins_with_a_number(&name_token)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                self.in_function = was_in_a_function;
                self.check_the_labels(&body)?;
                let assignments = core::mem::take(
                    self.assignments
                        .last_mut()
                        .expect("the list of the assignments"),
                );
                self.assignments.pop();
                let nested = self.nested_functions.pop().unwrap_or_default();
                let catch_refs = self.catch_classes.pop().unwrap_or_default();
                self.parameters.pop();
                let declarations = the_declarations_of_a_body(&body, self.dialect)?;
                self.record_scope_locals(
                    self.scope_of_the_functions.clone(),
                    &parameters,
                    &declarations,
                    &assignments,
                );
                self.scope_of_the_functions.pop();
                self.check_nested_function_assignments(&nested, &assignments)?;
                self.finish_catch_classes(
                    catch_refs,
                    &declarations,
                    &parameters,
                    &assignments,
                    &nested,
                )?;
                for assignment in assignments {
                    if declarations
                        .globals
                        .contains(&assignment.name.to_lowercase())
                    {
                        self.check_the_assignments(vec![assignment])?;
                    }
                }
                methods.push(MethodDef {
                    name: name_token.value,
                    parameters,
                    body,
                    declarations,
                    is_static,
                    line: name_token.line,
                    body_line,
                });
                continue;
            }
            // A property that has a getter or a setter: `value { get => 1 }`.
            //
            // Measured on the binary of v2.0.19: the property
            // has a name of its own, and the duplicate of it is refused the
            // way the duplicate of a property is.
            //
            // Measured on the binary of v1.1.37.02: the class
            // of the v1 has no property with a getter, and the refusal is the
            // one of the v1: the getter that is on the same line as the name
            // with "Not a valid method, class or property definition.\n
            // Specifically: x { get => 1 }", and the getter that is in a block
            // with "Not a valid property getter/setter.\n     Specifically:
            // get => 1".
            //
            // Measured on the binary of v2.0.19: the name of the
            // property may be a line of its own, and the brace that opens the
            // body may be the line after it -- `c` and then `{` on the next
            // line -- so the newline after the name is not the end of it.
            if self.at_op(&["[", "{"]) || self.the_brace_of_the_body_comes_on_a_line_of_its_own() {
                if !self.at_op(&["["]) {
                    self.skip_newlines();
                }
                // The body of the property begins on the line that comes after
                // the name of it.
                //
                // Measured on the binary of v2.0.19: the getter
                // that is on the same line as the name is refused with "Not a
                // valid method, class or property definition.\n     Specifically:
                // p { get => 1 }".
                //
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 refuses it the same way.
                if !self.the_body_of_the_accessor_begins_on_the_next_line(name_token.line) {
                    return Err(SyntaxError {
                        message: format!(
                            "Not a valid method, class or property definition.\n     Specifically: {}",
                            self.the_text_of_the_member_that_is_refused(name_at, name_token.line)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                // The v1 has no static member, and the property that has a
                // getter is one of them.
                //
                // Measured on the binary of AutoHotkey v1.1.37.02 "Invalid class variable declaration.\n
                // Specifically: p {". The text is the member, from the name to
                // the brace that opens the body.
                if is_static && self.dialect.the_static_method_is_refused() {
                    return Err(SyntaxError {
                        message: format!(
                            "Invalid class variable declaration.\n     Specifically: {}",
                            self.the_text_of_a_static_member(name_at)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                let key = name_token.value.to_lowercase();
                // The body of a class of the v1 has one set of names: the
                // property is a duplicate of any member that has its name.
                if one_set {
                    if the_names.contains(&key) {
                        return Err(SyntaxError {
                            message: format!(
                                "Duplicate declaration.\n     Specifically: {}",
                                name_token.value
                            ),
                            line: name_token.line,
                            column: name_token.column,
                        });
                    }
                    the_names.push(key.clone());
                }
                // Measured on the binary of v2.0.33: the duplicate is detected
                // at the accessor (the getter or the setter), and not at the
                // name: a getter and a setter of one name may both be there.
                // The refusal names the class, the prototype of the instance,
                // and the accessor.
                let prefix = if is_static {
                    format!("{name}.")
                } else {
                    format!("{name}.Prototype.")
                };
                let access = self.parse_the_accessor(name_token.clone(), is_static, &prefix)?;
                let taken = if is_static {
                    &mut class_accessors
                } else {
                    &mut instance_accessors
                };
                if access.getter.is_some() {
                    let getter_key = format!("{key}.get");
                    if taken.contains(&getter_key) {
                        return Err(SyntaxError {
                            message: format!(
                                "Duplicate declaration.\n     Specifically: {prefix}{}.get",
                                name_token.value
                            ),
                            line: name_token.line,
                            column: name_token.column,
                        });
                    }
                    taken.push(getter_key);
                }
                if access.setter.is_some() {
                    let setter_key = format!("{key}.set");
                    if taken.contains(&setter_key) {
                        return Err(SyntaxError {
                            message: format!(
                                "Duplicate declaration.\n     Specifically: {prefix}{}.set",
                                name_token.value
                            ),
                            line: name_token.line,
                            column: name_token.column,
                        });
                    }
                    taken.push(setter_key);
                }
                accessors.push(access);
                continue;
            }
            // A property whose getter is the expression after an arrow:
            // `value => 1` and `static Value => 42`.
            //
            // Measured on the binary of v2.0.19: the arrow of
            // the property is a getter of one statement, and the v1 has no
            // static member of that shape.
            if self.at_op(&["=>"]) {
                if is_static && self.dialect.the_static_method_is_refused() {
                    return Err(SyntaxError {
                        message: format!(
                            "Invalid class variable declaration.\n     Specifically: {}",
                            self.the_text_of_a_static_member(name_at)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                let key = name_token.value.to_lowercase();
                if one_set {
                    if the_names.contains(&key) {
                        return Err(SyntaxError {
                            message: format!(
                                "Duplicate declaration.\n     Specifically: {}",
                                name_token.value
                            ),
                            line: name_token.line,
                            column: name_token.column,
                        });
                    }
                    the_names.push(key.clone());
                }
                // The arrow is a getter; the v2 names it ".Get" and detects
                // the duplicate against the getter of the name.
                let taken = if is_static {
                    &mut class_accessors
                } else {
                    &mut instance_accessors
                };
                let prefix = if is_static {
                    format!("{name}.")
                } else {
                    format!("{name}.Prototype.")
                };
                let getter_key = format!("{key}.get");
                if taken.contains(&getter_key) {
                    return Err(SyntaxError {
                        message: format!(
                            "Duplicate declaration.\n     Specifically: {prefix}{}.Get",
                            name_token.value
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                taken.push(getter_key);
                let arrow = self.next();
                let value = self.the_expression_of_a_statement()?;
                accessors.push(AccessDef {
                    name: name_token.value,
                    parameters: Vec::new(),
                    getter: Some(AccessBody {
                        body: vec![Node::Return {
                            value: Some(Box::new(value)),
                            tail: Vec::new(),
                            line: arrow.line,
                            fat_arrow: true,
                        }],
                        declarations: Declarations::default(),
                        line: arrow.line,
                    }),
                    setter: None,
                    is_static,
                    line: name_token.line,
                });
                continue;
            }
            // A typed field of a struct of the v2.1: `name : Type`, with an
            // optional initializer `:= value`, and several on one line
            // separated by commas.
            if self.at_op(&[":"]) && self.dialect.policy().parser.the_struct_keyword_is_known {
                if is_static {
                    return Err(SyntaxError {
                        message: format!(
                            "Invalid class variable declaration.\n     Specifically: {}",
                            self.the_text_of_a_static_member(name_at)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                self.next();
                if !matches!(
                    self.peek().kind,
                    TokenKind::Name | TokenKind::Keyword | TokenKind::Number
                ) {
                    return Err(SyntaxError {
                        message: format!(
                            "Invalid class variable declaration.\n     Specifically: {}",
                            self.the_text_of_a_static_member(name_at)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                let (type_token, count_var, count_expr, type_expr) =
                    self.the_type_specifier_of_a_field()?;
                let initializer = if self.at_op(&[":="]) {
                    self.next();
                    Some(Box::new(self.the_expression_of_a_statement()?))
                } else {
                    None
                };
                fields.push(FieldDef {
                    name: name_token.value.clone(),
                    type_name: type_token,
                    initializer,
                    line: name_token.line,
                    union: 0,
                    pack: 0,
                    count_var,
                    count_expr,
                    type_expr,
                });
                while self.at_op(&[","]) {
                    self.next();
                    let field_name = self.next();
                    self.expect_op(":")?;
                    let (field_type, field_count, field_expr, field_type_expr) =
                        self.the_type_specifier_of_a_field()?;
                    let field_initializer = if self.at_op(&[":="]) {
                        self.next();
                        Some(Box::new(self.the_expression_of_a_statement()?))
                    } else {
                        None
                    };
                    fields.push(FieldDef {
                        name: field_name.value.clone(),
                        type_name: field_type,
                        initializer: field_initializer,
                        line: field_name.line,
                        union: 0,
                        pack: 0,
                        count_var: field_count,
                        count_expr: field_expr,
                        type_expr: field_type_expr,
                    });
                }
                continue;
            }
            // Skip newlines before a multiline `:=` / `=` initializer on a
            // class property (e.g. `setting\n := { ... }`).
            if self.peek().kind == TokenKind::Newline {
                let mut at = self.position;
                while self
                    .tokens
                    .get(at)
                    .is_some_and(|t| t.kind == TokenKind::Newline)
                {
                    at += 1;
                }
                if self
                    .tokens
                    .get(at)
                    .is_some_and(|t| t.kind == TokenKind::Op && matches!(t.value.as_str(), ":=" | "="))
                {
                    self.skip_newlines();
                }
            }
            // In v1, `static OnBegin, OnBreak, OnStream, OnEnd` declares
            // uninitialized class fields without `:=` initializers.
            if self.dialect.is_the_v1()
                && (self.at_comma_across_newlines()
                    || self.at_end_of_statement()
                    || self.at_op(&["}"]))
            {
                properties.push(PropertyDef {
                    name: name_token.value,
                    value: None,
                    is_static,
                    line: name_token.line,
                });
                while self.at_comma_across_newlines() {
                    self.skip_newlines();
                    self.next();
                    self.skip_newlines();
                    let next_name = self.next();
                    if next_name.kind != TokenKind::Name && next_name.kind != TokenKind::Keyword {
                        break;
                    }
                    let val = if self.at_op(&[":=", "="]) {
                        self.next();
                        Some(Box::new(match self.the_empty_value_of_an_assignment() {
                            Some(empty) => empty,
                            None => self.the_single_expression_of_a_statement()?,
                        }))
                    } else {
                        None
                    };
                    properties.push(PropertyDef {
                        name: next_name.value,
                        value: val,
                        is_static,
                        line: next_name.line,
                    });
                }
                continue;
            }
            if self.at_op(&["."]) {
                self.parse_dotted_class_property(&name_token, is_static, &mut properties)?;
            } else {
                // A property: `Name := value`.
                let operator = self.next();
                if operator.kind != TokenKind::Op || !matches!(operator.value.as_str(), "=" | ":=") {
                    // Measured on the binary of v2.0.19: a member
                    // that is a name and nothing else is a line with no action,
                    // and a member with something else is not a valid
                    // definition. The line is named in both.
                    let alone = operator.kind == TokenKind::Newline
                        || operator.kind == TokenKind::Eof
                        || (operator.kind == TokenKind::Op && operator.value == "}");
                    let message = if alone {
                        format!(
                            "This line does not contain a recognized action.\n     Specifically: {}",
                            name_token.value
                        )
                    } else {
                        format!(
                            "Not a valid method, class or property definition.\n     Specifically: {}",
                            the_source_of_the_line(self, name_token.line)
                        )
                    };
                    return Err(SyntaxError {
                        message,
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                // The name of a property that is taken: a property of the
                // instance and a property of the class are two names and not
                // one.
                //
                // Measured on the binary of v2.0.19: "Duplicate
                // declaration.\n     Specifically: value", at the line of the
                // second one.
                let taken = if is_static {
                    &mut class_properties
                } else {
                    &mut instance_properties
                };
                let key = name_token.value.to_lowercase();
                if taken.contains(&key) {
                    return Err(SyntaxError {
                        message: format!(
                            "Duplicate declaration.\n     Specifically: {}",
                            name_token.value
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                taken.push(key.clone());
                if one_set {
                    if the_names.contains(&key) {
                        return Err(SyntaxError {
                            message: format!(
                                "Duplicate declaration.\n     Specifically: {}",
                                name_token.value
                            ),
                            line: name_token.line,
                            column: name_token.column,
                        });
                    }
                    the_names.push(key);
                }
                let value = match self.the_empty_value_of_an_assignment() {
                    Some(empty) => empty,
                    None => self.the_single_expression_of_a_statement()?,
                };
                properties.push(PropertyDef {
                    name: name_token.value,
                    value: Some(Box::new(value)),
                    is_static,
                    line: name_token.line,
                });
            }
            // Measured on the binary of v2.0.19: one line of
            // the class may declare more than one property -- `a := 1, b := 2`
            // -- and every one of them is a property of the class.
            while self.at_comma_across_newlines() {
                self.skip_newlines();
                self.next();
                self.skip_newlines();
                let mut item_name = self.next();
                let mut item_static = is_static;
                // Handle `, Prototype.Field := value` in `static Prototype.A := 1, Prototype.B := 2`
                if !self.dialect.is_the_v1()
                    && item_name.value.eq_ignore_ascii_case("prototype")
                    && self.at_op(&["."])
                {
                    self.next();
                    item_name = self.next();
                    item_static = false;
                }
                if item_name.kind != TokenKind::Name && item_name.kind != TokenKind::Keyword {
                    return Err(SyntaxError {
                        message: format!(
                            "Not a valid method, class or property definition.\n     Specifically: {}",
                            the_source_of_the_line(self, item_name.line)
                        ),
                        line: item_name.line,
                        column: item_name.column,
                    });
                }
                // Handle `, field.subProp := value` (e.g. `syntaxes := Map(), syntaxes.CaseSense := false`):
                // parse as a dotted member assignment on `this.<field>`.
                if self.at_op(&["."]) {
                    self.parse_dotted_class_property(&item_name, item_static, &mut properties)?;
                    continue;
                }
                if self.dialect.is_the_v1() && !self.at_op(&[":=", "="]) {
                    properties.push(PropertyDef {
                        name: item_name.value,
                        value: None,
                        is_static: item_static,
                        line: item_name.line,
                    });
                    continue;
                }
                let operator = self.next();
                if operator.kind != TokenKind::Op || !matches!(operator.value.as_str(), "=" | ":=")
                {
                    return Err(SyntaxError {
                        message: format!(
                            "Not a valid method, class or property definition.\n     Specifically: {}",
                            the_source_of_the_line(self, item_name.line)
                        ),
                        line: item_name.line,
                        column: item_name.column,
                    });
                }
                let value = match self.the_empty_value_of_an_assignment() {
                    Some(empty) => empty,
                    None => self.the_single_expression_of_a_statement()?,
                };
                properties.push(PropertyDef {
                    name: item_name.value,
                    value: Some(Box::new(value)),
                    is_static: item_static,
                    line: item_name.line,
                });
            }
        }
        self.in_class = was_in_a_class;
        self.statement_start = statement_start;
        Ok(TheMembersOfAClass {
            methods,
            properties,
            accessors,
            nested,
            fields,
            pack,
        })
    }

    pub(super) fn at_comma_across_newlines(&self) -> bool {
        let mut at = self.position;
        while let Some(tok) = self.tokens.get(at) {
            if tok.kind == TokenKind::Newline {
                at += 1;
                continue;
            }
            return tok.kind == TokenKind::Op && tok.value == ",";
        }
        false
    }

    pub(super) fn parse_dotted_class_property(
        &mut self,
        name_token: &Token,
        is_static: bool,
        properties: &mut [PropertyDef],
    ) -> Result<(), SyntaxError> {
        let base = Node::Property {
            target: Box::new(Node::Var {
                name: "this".to_string(),
                line: name_token.line,
            }),
            name: MemberName::Text(name_token.value.clone()),
            line: name_token.line,
        };
        let target = self.parse_suffixes(base, false, false)?;
        let assign_op = self.next();
        if assign_op.kind != TokenKind::Op || !matches!(assign_op.value.as_str(), "=" | ":=") {
            return Err(SyntaxError {
                message: format!(
                    "Not a valid method, class or property definition.\n     Specifically: {}",
                    the_source_of_the_line(self, name_token.line)
                ),
                line: name_token.line,
                column: name_token.column,
            });
        }
        let rhs = match self.the_empty_value_of_an_assignment() {
            Some(empty) => empty,
            None => self.the_single_expression_of_a_statement()?,
        };
        let assign_node = match target {
            Node::Property { target, name, line } => Node::AssignProperty {
                target,
                name,
                op: AssignOp::Set,
                value: Box::new(rhs),
                line,
            },
            Node::Index {
                target,
                index,
                also,
                line,
            } => Node::AssignIndex {
                target,
                index,
                also,
                op: AssignOp::Set,
                value: Box::new(rhs),
                line,
            },
            other => other,
        };
        // Attach to the preceding matching property initializer via a comma group so it
        // runs right after the property is assigned during `__Init`.
        if let Some(prev) = properties
            .iter_mut()
            .rev()
            .find(|prop| prop.is_static == is_static && prop.value.is_some())
            && let Some(prev_val) = prev.value.take()
        {
            let p_line = prev.line;
            let assign_prev = Node::AssignProperty {
                target: Box::new(Node::Var {
                    name: "this".to_string(),
                    line: p_line,
                }),
                name: MemberName::Text(prev.name.clone()),
                op: AssignOp::Set,
                value: prev_val,
                line: p_line,
            };
            let read_prev = Node::Property {
                target: Box::new(Node::Var {
                    name: "this".to_string(),
                    line: p_line,
                }),
                name: MemberName::Text(prev.name.clone()),
                line: p_line,
            };
            prev.value = Some(Box::new(Node::Group {
                items: vec![assign_prev, assign_node, read_prev],
                line: p_line,
            }));
        }
        Ok(())
    }

    /// The text of a static member of a class that the dialect refuses.
    ///
    /// Measured on the binary of v1.1.37.02: the text is the
    /// member, from the name to the brace that opens the body: "__Init() {".
    pub(super) fn the_text_of_a_static_member(&self, name_at: usize) -> String {
        let mut end = name_at;
        while end < self.tokens.len() {
            let token = &self.tokens[end];
            if token.kind == TokenKind::Op && token.value == "{" {
                break;
            }
            if token.kind == TokenKind::Newline || token.kind == TokenKind::Eof {
                break;
            }
            end += 1;
        }
        let text = the_source_of_the_tokens(self, name_at, end);
        if self
            .tokens
            .get(end)
            .map(|token| token.value == "{")
            .unwrap_or(false)
        {
            format!("{text} {{")
        } else {
            text
        }
    }

    /// Whether the body of the property begins on the line that comes after
    /// the name of it.
    ///
    /// Measured on the binary of v2.0.19: the getter that is on
    /// the same line as the name is refused, and so is the body of the getter
    /// that is on the line of the member.
    pub(super) fn the_body_of_the_accessor_begins_on_the_next_line(&self, line: u32) -> bool {
        // The brace that opens the body, and the token that comes after it:
        // the newline that ends the line of the name is not a part of it.
        let Some(open) = self.the_brace_that_opens_the_body_of_the_accessor() else {
            return true;
        };
        let mut after = open + 1;
        while self
            .tokens
            .get(after)
            .map(|token| token.kind == TokenKind::Newline)
            .unwrap_or(false)
        {
            after += 1;
        }
        match self.tokens.get(after) {
            Some(token) => token.line != line,
            None => true,
        }
    }

    /// Whether the brace of the body of a property comes on a line of its own.
    ///
    /// Measured on the binary of v2.0.19: the name of the
    /// property may be the whole of its line, and the brace of the body may be
    /// the next one.
    pub(super) fn the_brace_of_the_body_comes_on_a_line_of_its_own(&self) -> bool {
        let mut at = self.position;
        let mut saw_a_newline = false;
        while let Some(token) = self.tokens.get(at) {
            if token.kind == TokenKind::Newline {
                saw_a_newline = true;
                at += 1;
                continue;
            }
            return saw_a_newline && token.kind == TokenKind::Op && token.value == "{";
        }
        false
    }

    /// The place of the brace that opens the body of the property.
    pub(super) fn the_brace_that_opens_the_body_of_the_accessor(&self) -> Option<usize> {
        let mut at = self.position;
        while let Some(token) = self.tokens.get(at) {
            if token.kind == TokenKind::Op && token.value == "{" {
                return Some(at);
            }
            if token.kind == TokenKind::Newline || token.kind == TokenKind::Eof {
                return None;
            }
            at += 1;
        }
        None
    }

    /// The text that is named when the member is refused.
    ///
    /// Measured on the binary of v2.0.19: the member is named
    /// whole, and the newlines of it are spaces: "p { get { return 1 } }".
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the line of the member: "p { get {".
    pub(super) fn the_text_of_the_member_that_is_refused(&self, name_at: usize, line: u32) -> String {
        if !self.dialect.the_member_that_is_refused_is_named_whole() {
            return the_source_of_the_line(self, line);
        }
        let Some(open) = self.the_brace_that_opens_the_body_of_the_accessor() else {
            return the_source_of_the_line(self, line);
        };
        let Some(close) = self.the_closing_brace_of_a_block_that_opens_a_line(open) else {
            return the_source_of_the_line(self, line);
        };
        the_source_of_a_definition(self, name_at, close + 1)
    }

    /// A property of the class that has a getter or a setter.
    ///
    /// Measured on the binary of v2.0.19: the property may
    /// take parameters, and the body of the getter and of the setter is an
    /// expression after the arrow of v2, and a block of statements between
    /// braces.
    pub(super) fn parse_the_accessor(
        &mut self,
        name_token: Token,
        is_static: bool,
        prefix: &str,
    ) -> Result<AccessDef, SyntaxError> {
        let mut parameters = Vec::new();
        if self.at_op(&["["]) {
            self.next();
            // Measured on the binary of v1.1.37.02: a v1 class property may
            // write empty brackets (`MyMethod1[] { Get { ... } }`), whereas
            // v2.0.33 refuses empty `[]`.
            if !(self.dialect.is_the_v1() && self.at_op(&["]"])) {
                parameters = self.parse_parameters()?;
            }
            self.expect_op("]")?;
        }
        // Measured on the test suite of KeySharp (the corpus script
        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the body of the
        // property that takes parameters may begin on the line after the
        // parameters -- `Writable[Index]` and then `{` -- so the newline after
        // the closing bracket is not the end of the member.
        self.skip_newlines();
        // Measured on the test suite of KeySharp (the corpus script
        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the property
        // that takes parameters may be written with the arrow of the v2.1
        // instead of the braces -- `Items[Index] => unset` is a getter of one
        // statement, and the parameters are the ones between the brackets.
        if self.at_op(&["=>"]) {
            let arrow = self.next();
            let value = self.the_expression_of_a_statement()?;
            return Ok(AccessDef {
                name: name_token.value,
                parameters,
                getter: Some(AccessBody {
                    body: vec![Node::Return {
                        value: Some(Box::new(value)),
                        tail: Vec::new(),
                        line: arrow.line,
                        fat_arrow: true,
                    }],
                    declarations: Declarations::default(),
                    line: arrow.line,
                }),
                setter: None,
                is_static,
                line: name_token.line,
            });
        }
        self.expect_op("{")?;
        let mut getter = None;
        let mut setter = None;
        loop {
            self.skip_newlines();
            if self.at_op(&["}"]) {
                self.position += 1;
                break;
            }
            let token = self.next();
            self.scope_of_the_functions.push(format!(
                "\u{1}accessor:{}:{}:{}",
                name_token.value.to_lowercase(),
                token.value.to_lowercase(),
                token.line
            ));
            let body = self.parse_the_body_of_an_accessor(&name_token.value, &token);
            self.scope_of_the_functions.pop();
            let body = body?;
            match token.value.to_lowercase().as_str() {
                "get" => {
                    if getter.is_some() {
                        return Err(SyntaxError {
                            message: format!(
                                "Duplicate declaration.\n     Specifically: {prefix}{}.get",
                                name_token.value
                            ),
                            line: token.line,
                            column: token.column,
                        });
                    }
                    getter = Some(body);
                }
                "set" => {
                    if setter.is_some() {
                        return Err(SyntaxError {
                            message: format!(
                                "Duplicate declaration.\n     Specifically: {prefix}{}.set",
                                name_token.value
                            ),
                            line: token.line,
                            column: token.column,
                        });
                    }
                    setter = Some(body);
                }
                // Measured on the binary of v2.0.19: the
                // getter and the setter are the only members of the property,
                // and the one that is not known is named.
                _ => {
                    return Err(self.error(format!(
                        "Not a valid property getter/setter.\n     Specifically: {}",
                        the_source_of_the_line(self, token.line)
                    )));
                }
            }
        }
        Ok(AccessDef {
            name: name_token.value,
            parameters,
            getter,
            setter,
            is_static,
            line: name_token.line,
        })
    }

    /// The body of a getter or of a setter.
    ///
    /// Measured on the binary of v2.0.19: the body is an
    /// expression after the arrow of v2, and the assignment of v2 is an
    /// expression, and a block of statements between braces.
    ///
    /// Measured on the binary of v2.0.19: the body that is a
    /// block is a scope of its own: the `return` of it is the value of the
    /// property, and the name that it writes is a local of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// has only the block, and the expression after the arrow is refused with
    /// "Not a valid property getter/setter.\n     Specifically: get => 1".
    pub(super) fn parse_the_body_of_an_accessor(
        &mut self,
        property: &str,
        member: &Token,
    ) -> Result<AccessBody, SyntaxError> {
        let line = member.line;
        // Measured on the binary of v2.0.19: the brace of the
        // body may be on the line after the getter or the setter -- `get` and
        // then `{` on the next line -- so the newlines after the member are not
        // the end of it.
        if self.the_brace_of_the_body_comes_on_a_line_of_its_own() {
            self.skip_newlines();
        }
        let v1_split_arrow = !self.dialect.the_accessor_takes_an_expression()
            && self.at_op(&["="])
            && self
                .tokens
                .get(self.position + 1)
                .is_some_and(|next| next.kind == TokenKind::Op && next.value == ">");
        let (body, declarations, body_line) = if self.at_op(&["=>"]) || v1_split_arrow {
            // The v1 does not have the expression after the arrow.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 refuses it with "Not a valid property
            // getter/setter.\n     Specifically: get => 1".
            if !self.dialect.the_accessor_takes_an_expression() {
                return Err(self.error(format!(
                    "Not a valid property getter/setter.\n     Specifically: {}",
                    the_source_of_the_line(self, line)
                )));
            }
            let token = self.next();
            let expression = self.parse_expression()?;
            if !self.dialect.is_the_v1()
                && !self.dialect.policy().parser.the_chain_may_be_skipped
                && (matches!(expression, Node::Unset { .. })
                    || the_node_is_the_unset_keyword(&expression))
            {
                return Err(SyntaxError {
                    message: "Syntax error.".to_string(),
                    line: token.line,
                    column: self.peek().column,
                });
            }
            let body = if self.at_an_assignment_operator() {
                vec![self.parse_the_assignment(expression, false)?]
            } else {
                vec![Node::Return {
                    value: Some(Box::new(expression)),
                    tail: Vec::new(),
                    line: token.line,
                    fat_arrow: true,
                }]
            };
            let declarations = the_declarations_of_a_body(&body, self.dialect)?;
            (body, declarations, line)
        } else if self.at_op(&["{"]) {
            // The body begins on the line that comes after the one of the
            // member.
            //
            // Measured on the binary of v2.0.19: the body of the
            // getter that is on the line of the member is refused with "Not a
            // valid property getter/setter.\n     Specifically: get { return 1
            // }".
            if !self.the_body_of_the_accessor_begins_on_the_next_line(line) {
                return Err(self.error(format!(
                    "Not a valid property getter/setter.\n     Specifically: {}",
                    the_source_of_the_line(self, line)
                )));
            }
            // The body of the getter is a scope of its own: its `return`
            // is the value of the property, and the name that it writes
            // is a local of it.
            //
            // Measured on the binary of v2.0.19: the `return` of the
            // body of the getter answers the value of the property.
            // Measured on the binary of v2.0.19: the brace of
            // the body may be on the line after the getter or the setter --
            // `get` and then `{` on the next line -- so the newline after the
            // member is not the end of it.
            self.skip_newlines();
            let was_in_a_function = self.in_function;
            self.in_function = true;
            self.parameters.push(Vec::new());
            self.assignments.push(Vec::new());
            self.nested_functions.push(BTreeMap::new());
            self.catch_classes.push(Vec::new());
            let outcome = self.the_body_of_a_scope("accessor", line);
            self.in_function = was_in_a_function;
            let assignments = core::mem::take(
                self.assignments
                    .last_mut()
                    .expect("the list of the assignments"),
            );
            self.assignments.pop();
            let nested = self.nested_functions.pop().unwrap_or_default();
            let catch_refs = self.catch_classes.pop().unwrap_or_default();
            self.parameters.pop();
            let (body, body_line) = outcome?;
            let declarations = the_declarations_of_a_body(&body, self.dialect)?;
            self.record_scope_locals(
                self.scope_of_the_functions.clone(),
                &[],
                &declarations,
                &assignments,
            );
            self.check_nested_function_assignments(&nested, &assignments)?;
            self.finish_catch_classes(catch_refs, &declarations, &[], &assignments, &nested)?;
            // The assignments of the body that live in the scope of the script
            // are the ones of the names that it declares global.
            for assignment in assignments {
                if declarations
                    .globals
                    .contains(&assignment.name.to_lowercase())
                {
                    self.check_the_assignments(vec![assignment])?;
                }
            }
            (body, declarations, body_line)
        } else {
            // The member that has no body.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 reads it as a method of the property, and it refuses it
            // with "Missing "{".\n     Specifically: p.get()".
            //
            // Measured on the binary of v2.0.19: the v2 refuses
            // it with "Not a valid property getter/setter.\n     Specifically:
            // get".
            if self
                .dialect
                .the_member_of_an_accessor_without_a_body_is_a_call()
            {
                return Err(SyntaxError {
                    message: format!(
                        "Missing \"{{\"\n     Specifically: {}.{}()",
                        property, member.value
                    ),
                    line,
                    column: member.column,
                });
            }
            return Err(self.error(format!(
                "Not a valid property getter/setter.\n     Specifically: {}",
                the_source_of_the_line(self, line)
            )));
        };
        Ok(AccessBody {
            body,
            declarations,
            line: body_line,
        })
    }

    /// A directive: the name, and the rest of the line.
    pub(super) fn parse_directive(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        // Measured on the binary of v1.1.37.02: the section that comes after a
        // directive is merged with the line of the directive, and the merged
        // line is read again. The name that the dialect does not carry is not
        // a directive at all: the line holds no action, and the text that is
        // named is the merged line. The lexer reads the merged line and leaves
        // the refusal here, so that the refusal of a line that comes before it
        // in the script is the one that is reported.
        //
        // Measured on the binary of v1.1.37.02: the text that is named is the
        // line as the script wrote it -- without the comment of it, and with
        // the lines that continue it: the `#NoSuchDirective` and the `, x` are
        // the "#NoSuchDirective, x", and the `#NoEnv` that a section of a
        // `body` merged with is the "#NoEnvbody". A hash with no name at all,
        // or with a name that begins with a number, is a line that holds no
        // action as well, and the lexer leaves it here for the v1 too.
        if !self.dialect.carries_directive(&token.value) {
            let text = self
                .the_text_of_the_line_and_of_the_lines_that_continue_it(token.line, token.column);
            return Err(SyntaxError {
                message: format!(
                    "This line does not contain a recognized action.\n     Specifically: {text}"
                ),
                line: token.line,
                column: token.column,
            });
        }
        // The argument is the text that follows the name, and the lexer
        // put it in the next token.
        let mut argument = if self.peek().kind == TokenKind::String
            || self.peek().kind == TokenKind::UnclosedText
        {
            self.next().value
        } else {
            String::new()
        };
        // Measured on the binary of v2.0.33: the condition of a `#HotIf`
        // may go on in the lines that follow, when they begin with an
        // operator: `WinActive("a")` and `or WinActive("b")` are one
        // condition. The text is handed to the expression parser whole.
        while (token.value.eq_ignore_ascii_case("hotif") || token.value.eq_ignore_ascii_case("if"))
            && (self.the_next_line_begins_with_a_binary_operator()
                || has_unclosed_delimiters(&argument))
        {
            while self.peek().kind == TokenKind::Newline {
                self.next();
            }
            if self.peek().kind == TokenKind::Eof {
                break;
            }
            let first = self.position;
            while self.peek().kind != TokenKind::Newline && self.peek().kind != TokenKind::Eof {
                self.next();
            }
            let extra = the_source_of_the_tokens(self, first, self.position);
            argument.push('\n');
            argument.push_str(extra.trim());
        }
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && token.value.eq_ignore_ascii_case("structpack")
        {
            let trimmed = argument.trim();
            let value = if trimmed.is_empty() {
                Some(0u8)
            } else {
                trimmed.parse::<u8>().ok()
            };
            if !matches!(value, Some(0 | 1 | 2 | 4 | 8)) {
                return Err(SyntaxError {
                    message: format!("Parameter #1 invalid.\n     Specifically: {}", trimmed),
                    line: token.line,
                    column: token.column,
                });
            }
            self.struct_pack = value.expect("the pack was checked");
        }
        // Measured on the binary of v1.1.37.02: the `#EscapeChar %` is refused
        // when the script loads with "Parameter #1 invalid." and the line of
        // the directive the way the script wrote it, without its comment. The
        // first character of the argument is the one that is looked at: the
        // `#EscapeChar x%` loads.
        if self.dialect.is_the_v1()
            && token.value.eq_ignore_ascii_case("escapechar")
            && argument.trim_start().starts_with('%')
        {
            return Err(SyntaxError {
                message: format!(
                    "Parameter #1 invalid.\n     Specifically: {}",
                    self.the_text_of_the_line_as_the_script_wrote_it(token.line, token.column)
                ),
                line: token.line,
                column: token.column,
            });
        }
        // Measured on the binary of the v2.0.33: the `#HotIf` is the
        // condition of the hotkeys that come after it, and the condition is
        // the text of it. The `#HotIf` with no expression takes the
        // condition away.
        if token.value == "hotif" && self.dialect.the_hotkey_carries_the_condition_of_the_hot_if()
        {
            self.the_condition_of_the_hot_if = argument.clone();
        } else if self.dialect.is_the_v1()
            && matches!(
                token.value.as_str(),
                "if" | "ifwinactive" | "ifwinnotactive" | "ifwinexist" | "ifwinnotexist"
            )
        {
            self.the_condition_of_the_hot_if = if argument.is_empty() {
                String::new()
            } else {
                format!("{} {}", token.value, argument)
            };
        }
        // The `#Requires` of a script is checked when the script loads: the
        // v2.0.33 refuses a script that asks for a version it does not
        // carry, and the refusal comes before the run of the script.
        //
        // Measured on the binary of v2.0.33: the message of the refusal is the
        // one of the upstream (`source/script.cpp:3931`): "This script requires
        // %s.\n\nCurrent interpreter: %s v%s %s\n%s", and the directive with no
        // parameter is refused with "Parameter #1 required"
        // (`ERR_PARAM1_REQUIRED`, `source/script.h:155`).
        if token.value.eq_ignore_ascii_case("requires") {
            let requirement = argument.trim();
            if requirement.is_empty() {
                return Err(SyntaxError {
                    message: "Parameter #1 required".into(),
                    line: token.line,
                    column: token.column,
                });
            }
            // Measured on the binaries of v2.0.33 and v2.1-alpha.40: the
            // comma right after the name is a part of the name of the
            // directive, so the line is no action at all -- and it is
            // refused before the requirement is read. The v1.1.37.02 runs
            // the line, so the v1 family keeps the comma.
            if crate::dialect::the_requirement::the_comma_holds_no_action(self.dialect, requirement)
            {
                return Err(SyntaxError {
                    message: format!(
                        "This line does not contain a recognized action.\n     Specifically: {}",
                        self.the_text_of_the_line_as_the_script_wrote_it(token.line, token.column)
                    ),
                    line: token.line,
                    column: token.column,
                });
            }
            if !crate::dialect::the_requirement::met(self.dialect, requirement) {
                return Err(SyntaxError {
                    message: format!(
                        "This script requires {requirement}.\n\nCurrent interpreter: {}",
                        self.dialect.the_current_interpreter()
                    ),
                    line: token.line,
                    column: token.column,
                });
            }
        }
        // The `#DllImport` of the AHK_H is not a statement of the run: it
        // is a function of the script, made here while the script is read,
        // so that the lines after it call it the way they call any
        // function -- by its name, and in the form of a command under the
        // v1.
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && token.value.eq_ignore_ascii_case("module")
        {
            let mod_name = argument.trim().trim_matches(['"', '\'']);
            if mod_name.is_empty() {
                return Err(SyntaxError {
                    message: "Parameter #1 required".to_string(),
                    line: token.line,
                    column: token.column,
                });
            }
            self.current_module = mod_name.to_lowercase();
        }
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && token.value.eq_ignore_ascii_case("import")
        {
            if argument.trim_start().starts_with('{') {
                return Err(SyntaxError {
                    message: format!(
                        "Invalid import\n     Specifically: {}",
                        the_source_of_the_line(self, token.line)
                    ),
                    line: token.line,
                    column: token.column,
                });
            }
            if let Some(open) = argument.find('{')
                && let Some(close) = argument[open + 1..].find('}')
            {
                for item in argument[open + 1..open + 1 + close].split(',') {
                    let trimmed = item.trim();
                    let alias = if let Some(pos) = trimmed.to_ascii_lowercase().find(" as ") {
                        trimmed[pos + 4..].trim()
                    } else {
                        trimmed
                    };
                    if !alias.is_empty() && alias != "*" && !alias.contains(char::is_whitespace) {
                        self.imported_names.insert(alias.to_lowercase());
                    }
                }
            }
        }
        if token.value == "dllimport" && self.dialect.policy().runtime.carries_the_native_calls {
            let node = self.the_import_of_the_dll(&argument, token.line, token.column)?;
            self.end_of_statement()?;
            return Ok(node);
        }
        self.end_of_statement()?;
        Ok(Node::Directive {
            name: token.value,
            argument,
            line: token.line,
        })
    }

    /// The function a `#DllImport` of the AHK_H makes.
    ///
    /// The name is a function of the script from here on, the way a
    /// definition makes it: the number of its arguments is the one of its
    /// parameters, and a name that is a function already is refused the
    /// way a second definition is.
    pub(super) fn the_import_of_the_dll(
        &mut self,
        argument: &str,
        line: u32,
        column: u32,
    ) -> Result<Node, SyntaxError> {
        let node = crate::h::native::the_import(argument, line, self.dialect.is_the_v1()).map_err(|message| SyntaxError {
            message: format!("#DllImport: {message}"),
            line,
            column,
        })?;
        let Node::FunctionDef(fd) = &node else {
            unreachable!("the directive makes a function");
        };
        let FunctionDefNode { name, parameters, .. } = fd.as_ref();
        self.the_name_is_declared_twice(name, false, line, column)?;
        self.functions.insert(name.to_lowercase(), name.clone());
        self.arities
            .insert(name.to_lowercase(), the_arity_of_the_parameters(parameters));
        self.defined.insert(name.to_lowercase());
        self.imports_of_the_dll.insert(name.to_lowercase());
        Ok(node)
    }

    /// The loop of v2, and the kinds of it.
    ///
    /// Measured on the binary of v2.0.19: the word that
    /// follows the `Loop` is a name of the kind when the line goes on
    /// after it, and it is the count of the loop when the line ends
    /// there. The kinds are `Files`, `Reg`, `Read` and `Parse`, and each
    /// of them takes its own number of parameters.
    pub(super) fn parse_loop(&mut self) -> Result<Node, SyntaxError> {
        // The place where the statement begins: the messages of v2 name
        // the text of it.
        let head = self.position;
        let token = self.next();
        let mut kind = self.the_kind_of_the_loop();
        let mut arguments = Vec::new();
        // Measured on the binary of v2.0.19: the v2 reads the
        // body of the construct before it reads the count of it, and the
        // refusal of a count that is empty comes after the one of the body.
        let mut empty = None;
        // The name of the kind, as the script spelled it.
        let mut name = String::new();
        // The end of the first parameter, for the message that names it.
        let mut first_end = None;
        match kind {
            Some(kind) => {
                name = self.next().value;
                // The parameters of the command: the first one may be
                // written without a comma, and the rest are separated by
                // commas.
                let mut comma = false;
                let loop_delim = self.the_delimiter_of(token.line).to_string();
                if self.at_op(&[","])
                    || (self.dialect.policy().parser.legacy_commands && self.at_op(&[&loop_delim]))
                    || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
                {
                    comma = true;
                    self.position += 1;
                    if self.at_end_of_statement() {
                        // The list of the parameters is empty.
                        return Err(self.error(format!(
                            "\"Loop {name}\" requires at least 1 parameter.\n     Specifically: {}",
                            the_source_of_the_line(self, token.line)
                        )));
                    }
                }
                if comma {
                    loop {
                        if self.at_op(&["{"]) {
                            // The body is where the parameter should be.
                            return Err(self.error(format!("Unexpected \"Loop {name}\"")));
                        }
                        // Measured on the binary of v2.0.19: the
                        // parameter that is not there keeps its place -- `Loop
                        // Parse "hello", , "l"` is the loop over the letters
                        // with the delimiters left out -- and the hole is the
                        // comma that follows a comma.
                        let loop_delim = self.the_delimiter_of(token.line).to_string();
                if self.at_op(&[","])
                    || (self.dialect.policy().parser.legacy_commands && self.at_op(&[&loop_delim]))
                    || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
                {
                            let line = self.peek().line;
                            self.position += 1;
                            arguments.push(Node::Empty { line });
                            continue;
                        }
                        self.the_expression_begins();
                        arguments.push(self.parse_expression()?);
                        if first_end.is_none() {
                            first_end = Some(self.position);
                        }
                        if self.peek().kind == TokenKind::Newline
                            && self.the_next_line_begins_with_a_comma()
                        {
                            self.skip_newlines();
                        }
                        if !self.at_op(&[","]) {
                            break;
                        }
                        self.position += 1;
                    }
                } else if !self.at_end_of_statement() && !self.at_op(&["::", "{"]) {
                    // The first parameter may be written without a comma.
                    self.the_expression_begins();
                    arguments.push(self.parse_expression()?);
                    first_end = Some(self.position);
                    loop {
                        if self.peek().kind == TokenKind::Newline
                            && self.the_next_line_begins_with_a_comma()
                        {
                            self.skip_newlines();
                        }
                        if !self.at_op(&[","]) {
                            break;
                        }
                        self.position += 1;
                        if self.at_op(&["{"]) {
                            // The body is where the parameter should be.
                            return Err(self.error(format!("Unexpected \"Loop {name}\"")));
                        }
                        // The parameter that is not there keeps its place:
                        // the comma of the hole is the separator of the next
                        // look, and it is not consumed here.
                        let loop_delim = self.the_delimiter_of(token.line).to_string();
                if self.at_op(&[","])
                    || (self.dialect.policy().parser.legacy_commands && self.at_op(&[&loop_delim]))
                    || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
                {
                            let line = self.peek().line;
                            arguments.push(Node::Empty { line });
                            continue;
                        }
                        self.the_expression_begins();
                        arguments.push(self.parse_expression()?);
                    }
                }
                // The command takes a number of parameters, and the one
                // that is written too many is named with the first of
                // them.
                let most = the_number_of_parameters_of_a_loop(kind);
                if arguments.len() > most {
                    return Err(self.error(format!(
                        "\"Loop {name}\" accepts at most {most} parameters.\n     Specifically: {}",
                        the_source_of_the_tokens(self, head, first_end.unwrap_or(self.position))
                    )));
                }
            }
            None => {
                // The count of the loop. It may be left out, and the loop
                // goes on until a break.
                let loop_delim = self.the_delimiter_of(token.line).to_string();
                if self.at_op(&[","])
                    || (self.dialect.policy().parser.legacy_commands && self.at_op(&[&loop_delim]))
                    || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
                {
                    // Measured on the binary of v1.1.37.02: the
                    // count of the loop of the v1 comes after a comma:
                    // `Loop, 3`.
                    if self.dialect.policy().parser.legacy_commands {
                        self.next();
                        // Measured on the binary of AutoHotkey v1.1.37.02 the brace that opens the body of the
                        // loop of the v1 is the one that is at the end of
                        // the line: the `Loop, {` is a loop that goes on
                        // until a break.
                        //
                        // Measured on the binary of AutoHotkey v1.1.37.02 the parameters that come after the
                        // first one are the mode of the loop of the files
                        // and the flag of the recursion, and the v1 reads
                        // them as texts.
                        let texts =
                            self.the_parameters_of_the_loop_of_the_v1(token.line, &mut arguments)?;
                        // The kind of the loop, and the checks of the
                        // parameters of it.
                        kind = self.the_kind_of_the_loop_of_the_v1(&texts, &mut arguments)?;
                    } else {
                        // The comma of a call is not there.
                        return Err(self.error(format!(
                            "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: {}",
                            the_source_of_the_line(self, token.line)
                        )));
                    }
                } else {
                    empty = self.the_parenthesis_of_a_condition_is_empty();
                    if empty.is_some() {
                        self.next();
                        self.next();
                    } else if !self.at_end_of_statement()
                        && !self.at_op(&["::"])
                        && !self.the_brace_opens_the_body_of_the_loop()
                    {
                        if self.dialect.policy().parser.legacy_commands {
                            // Measured on the binary of AutoHotkey v1.1.37.02 the parameters of the loop of the v1
                            // are the count of the turns or the pattern of the
                            // files, and the ones that come after it.
                            let texts = self
                                .the_parameters_of_the_loop_of_the_v1(token.line, &mut arguments)?;
                            kind = self.the_kind_of_the_loop_of_the_v1(&texts, &mut arguments)?;
                        } else {
                            self.the_expression_begins();
                            let was_header = self.in_block_header;
                            self.in_block_header = true;
                            let count = self.the_count_of_the_loop(token.line);
                            self.in_block_header = was_header;
                            arguments.push(count?);
                            let loop_delim = self.the_delimiter_of(token.line).to_string();
                if self.at_op(&[","])
                    || (self.dialect.policy().parser.legacy_commands && self.at_op(&[&loop_delim]))
                    || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
                {
                                // The count of the loop is not a name of a kind.
                                return Err(self.error(format!(
                                    "Invalid loop type.\n     Specifically: {}",
                                    the_source_of_the_line(self, token.line)
                                )));
                            }
                        }
                    }
                }
            }
        }
        self.the_expression_is_done(self.position, false)?;
        self.end_of_block()?;
        let body_start = self.position;
        let body = self.the_body_of_a_loop(&the_name_of_the_loop(&name), token.line)?;
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `until` of the v1 is the statement that comes right after the body
        // of the loop, and it is the condition that ends it.
        let until = self.the_until_of_the_loop()?;
        let otherwise = self.the_else_of_a_loop()?;
        if let Some(closing) = empty {
            return Err(self.the_refusal_of_an_empty_parenthesis(&closing));
        }
        // The command of v2 checks its parameters when the script loads,
        // and the parameter that is not there is named.
        if kind.is_some() && arguments.is_empty() {
            return Err(self.error(format!(
                "Parameter #1 required\n     Specifically: {}",
                the_source_of_the_head(self, head, body_start)
            )));
        }
        Ok(Node::Loop(Box::new(LoopNode {
            mode: kind.unwrap_or(LoopKind::Count),
            arguments,
            body,
            until,
            otherwise,
            line: token.line,
        })))
    }

    /// The `until` that is the condition of the loop.
    ///
    /// Measured on the binary of v2.0.19: the `until` of the
    /// v2 follows the body of the loop and is the condition that ends it.
    /// It may be written on the line of the closing brace or on the line
    /// that comes next -- with blank lines and comments between them -- and
    /// it is read after every turn of the body, a turn that used `continue`
    /// included. The `while` refuses it with "Unexpected \"Until\"", and
    /// the `for` takes it; the until of the loop of this tree is the field
    /// of the `Loop` node, so `for` is not carried here. The probes are in
    /// `egm-review/keysharp-audit/wp1/`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `until` of the v1 is the statement that comes right after the body of
    /// a loop, and it is the condition that ends it: the body runs, and the
    /// condition is read after every turn of it. The `until` that is the name
    /// of a variable is not the condition, and the one that is not right
    /// after a body is not one either: the v1 refuses it with "UNTIL with no
    /// matching LOOP" when the load is over.
    pub(super) fn the_until_of_the_loop(&mut self) -> Result<Option<Box<Node>>, SyntaxError> {
        // The v1 leaves an `until` that no loop takes to the statement of
        // its own, which records it and refuses it at the end of the load.
        let legacy = self
            .dialect
            .the_refusal_of_the_until_that_has_no_loop()
            .is_some();
        // The word that comes next, past the newlines.
        let mut at = self.position;
        while self
            .tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Newline)
            .unwrap_or(false)
        {
            at += 1;
        }
        let Some(token) = self.tokens.get(at) else {
            return Ok(None);
        };
        if token.kind != TokenKind::Keyword || !token.value.eq_ignore_ascii_case("until") {
            return Ok(None);
        }
        if legacy {
            // The word that is the name of a variable is not the condition:
            // the `until := 2` writes the variable "until". Measured on the
            // binary of v2.0.19: the v2 reserves the name, and
            // the word there is a refusal of its own.
            let is_a_name = self
                .tokens
                .get(at + 1)
                .map(|next| {
                    next.kind == TokenKind::Op && the_assignment_operator(&next.value).is_some()
                })
                .unwrap_or(false);
            if is_a_name {
                return Ok(None);
            }
        }
        self.position = at;
        let word = self.next();
        // The condition of the until of v2 is required. Measured on the
        // binary of v2.0.19: the `Until` that has no
        // condition after the body of the loop is refused with this
        // message, and the text that it names is the word as the script
        // wrote it -- the `until` is named "until".
        if !legacy && self.at_end_of_statement() {
            return Err(SyntaxError {
                message: format!(
                    "\"Until\" requires at least 1 parameter.\n     Specifically: {}",
                    word.value
                ),
                line: word.line,
                column: word.column,
            });
        }
        let condition = self.the_expression_of_a_statement()?;
        Ok(Some(Box::new(condition)))
    }

    /// Whether the brace at the place of the parser is the last thing of
    /// its line.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// brace that opens the body of the loop of the v1 is the one that is
    /// at the end of the line of it: the `loop {` opens the body, and the
    /// `loop { break }` does not.
    pub(super) fn the_brace_is_at_the_end_of_the_line(&self) -> bool {
        let line = self.peek().line;
        match self.tokens.get(self.position + 1) {
            Some(next) => {
                next.kind == TokenKind::Newline || next.kind == TokenKind::Eof || next.line != line
            }
            None => true,
        }
    }

    /// The place of the end of the line of the parser.
    ///
    /// The newline is the end of the line, and the end of the script is
    /// the end of the last line of it.
    pub(super) fn the_end_of_the_line(&self) -> usize {
        let mut at = self.position;
        while let Some(token) = self.tokens.get(at) {
            if token.kind == TokenKind::Newline || token.kind == TokenKind::Eof {
                break;
            }
            at += 1;
        }
        at
    }

    /// Whether the brace at the place of the parser opens the body of the
    /// loop.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// brace that opens the body of the loop of the v1 is the one that is
    /// at the end of the line of it. The text that follows it on the line
    /// is the text of the count: the `loop { break }` is a loop of files
    /// whose pattern is the text "{ break }", and it has no turn.
    ///
    /// The v2 reads the body of the loop on the line of it, and the brace
    /// that is not at the end of the line is refused.
    pub(super) fn the_brace_opens_the_body_of_the_loop(&self) -> bool {
        if !self.at_op(&["{"]) {
            return false;
        }
        if !self
            .dialect
            .the_brace_of_the_body_of_the_loop_is_at_the_end_of_the_line()
        {
            return true;
        }
        self.the_brace_is_at_the_end_of_the_line()
    }

    /// The count of the loop.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// count of the `Loop` of the v1 is a number and not an expression: the
    /// text of the count is what the script wrote, and the loop is skipped
    /// when the text is not a number. The `%` and the space force the
    /// expression: the `loop % Count + 1`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text of the count goes to the end of the line, and the brace that
    /// opens the body is the one that is at the end of it. The `loop {
    /// break }` is a loop of files whose pattern is the text "{ break }",
    /// and it has no turn.
    ///
    /// The v2 reads the count as an expression.
    pub(super) fn the_count_of_the_loop(&mut self, line: u32) -> Result<Node, SyntaxError> {
        if !self.dialect.the_count_of_the_loop_is_a_number() {
            self.the_expression_begins();
            return self.parse_expression();
        }
        // The `%` and the space force the expression.
        if self.at_op(&["%"])
            && self
                .tokens
                .get(self.position + 1)
                .map(|token| token.spaced)
                .unwrap_or(false)
        {
            self.next();
            self.the_expression_begins();
            return self.parse_expression();
        }
        let start = self.position;
        // The brace that is not at the end of the line is a part of the
        // text of the count.
        if self.at_op(&["{"]) && !self.the_brace_is_at_the_end_of_the_line() {
            let end = self.the_end_of_the_line();
            let text = self.the_verbatim_source(start, end);
            self.position = end;
            return Ok(Node::Literal {
                value: LiteralValue::Text(text.into()),
                line,
            });
        }
        // The expression is read to know where the count ends, and it is
        // thrown away: the v1 reads the text of it.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // text of the first parameter of the loop of the v1 is not an
        // expression: the `Loop, *.txt` is a loop of the files that match the
        // pattern, and the v1 does not refuse it.
        let saved = self.position;
        if self.parse_expression().is_err() {
            self.position = saved;
            let mut end = self.the_end_of_a_parameter(start);
            // Preserve a trailing OTB `{` at the end of the line (e.g.
            // `Loop, %Folder%\*.* {`) so `the_body_of_a_loop` opens the block.
            if end > start
                && self.tokens[end - 1].kind == TokenKind::Op
                && self.tokens[end - 1].value == "{"
                && self
                    .tokens
                    .get(end)
                    .is_none_or(|t| matches!(t.kind, TokenKind::Newline | TokenKind::Eof))
            {
                end -= 1;
            }
            let text = self.the_verbatim_source(start, end);
            self.position = end;
            return Ok(Node::Literal {
                value: LiteralValue::Text(text.into()),
                line,
            });
        }
        let param_limit = self.the_end_of_a_parameter(start);
        let mut end = self.position.min(param_limit);
        self.position = end;
        // Measured on the binary of v1.1.37.02: a file pattern such as
        // `Loop, C:\*.*` starts with an identifier (`C`) followed by `:\*.*`,
        // so `parse_expression()` stops early at `:`. When tokens remain
        // before `,`, end of statement, or an opening body `{`, read the whole
        // parameter verbatim up to the parameter boundary.
        let count_delim = self.the_delimiter_of(line).to_string();
        if !self.at_end_of_statement()
            && !self.at_op(&[&count_delim])
            && !self.the_brace_opens_the_body_of_the_loop()
        {
            end = param_limit;
            if end > start
                && self
                    .tokens
                    .get(end - 1)
                    .is_some_and(|t| t.kind == TokenKind::Op && t.value == "{")
            {
                let saved_pos = self.position;
                self.position = end - 1;
                if self.the_brace_is_at_the_end_of_the_line() {
                    end -= 1;
                }
                self.position = saved_pos;
            }
            self.position = end;
        }
        if self.at_op(&["{"]) && !self.the_brace_is_at_the_end_of_the_line() {
            end = self.the_end_of_the_line();
            self.position = end;
        }
        let text = self.the_verbatim_source(start, end);
        Ok(Node::Literal {
            value: LiteralValue::Text(text.into()),
            line,
        })
    }

    /// The kind of the loop, when the word that follows the `Loop` names
    /// one.
    ///
    /// Measured on the binary of v2.0.19: the word is a
    /// name of the kind when the line goes on after it, and it is the
    /// count of the loop when the line ends there.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// has no kind of the loop that is written this way: the `Loop Files` of
    /// the v1 is a loop of the files that match the pattern "Files", and the
    /// `Loop Read` is the loop that reads a file.
    pub(super) fn the_kind_of_the_loop(&self) -> Option<LoopKind> {
        if self.dialect.policy().parser.legacy_commands {
            return None;
        }
        let word = self.peek();
        if word.kind != TokenKind::Name {
            return None;
        }
        let kind = match word.value.to_lowercase().as_str() {
            "files" => LoopKind::Files,
            "reg" => LoopKind::Reg,
            "read" => LoopKind::Read,
            "parse" => LoopKind::Parse,
            _ => return None,
        };
        // The line goes on after the word: the token that follows it is
        // on the same line.
        let next = self.tokens.get(self.position + 1)?;
        if next.line != word.line || matches!(next.kind, TokenKind::Newline | TokenKind::Eof) {
            return None;
        }
        // `Loop files.Length {`, `Loop files[1] {`, `Loop files(x) {` are
        // count loops reading a variable named `files`/`parse`/`read`/`reg`,
        // not the `Loop Files/Parse/Read/Reg` sub-commands.
        if next.kind == TokenKind::Op
            && (matches!(next.value.as_str(), "." | "[")
                || (next.value == "(" && !next.spaced))
        {
            return None;
        }
        Some(kind)
    }

    /// The parameters of the loop of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// parameters of the `Loop` of the v1 are texts, and they are cut at the
    /// commas: the comma that is inside the quotes is a cut too, and the
    /// quotes are part of the text. The `Loop, *.txt, 1,x` is the proof of it
    /// -- the v1 refuses it with "Parameter #3 invalid." and the "x" after
    /// it, and not with the mode of "1,x".
    pub(super) fn the_parameters_of_the_loop_of_the_v1(
        &mut self,
        line: u32,
        arguments: &mut Vec<Node>,
    ) -> Result<Vec<String>, SyntaxError> {
        let mut texts: Vec<String> = Vec::new();
        if !self.the_brace_opens_the_body_of_the_loop() {
            let start = self.position;
            self.the_expression_begins();
            let node = self.the_count_of_the_loop(line)?;
            let end = self.position;
            match &node {
                Node::Literal {
                    value: LiteralValue::Text(_),
                    ..
                } => {
                    // The text of the first parameter: the count of the
                    // turns, the pattern of the files, or the name of the
                    // kind of the loop.
                    for piece in self.the_pieces_of_a_text_parameter(start, end) {
                        texts.push(piece.text.clone());
                        arguments.push(Node::Literal {
                            value: LiteralValue::Text(piece.text.into()),
                            line,
                        });
                    }
                }
                _ => {
                    // The count that is an expression is a parameter of its
                    // own, and the v1 does not cut it.
                    texts.push(String::new());
                    arguments.push(node);
                }
            }
        } else {
            texts.push(String::new());
        }
        let delimiter = self.the_delimiter_of(line).to_string();
        while self.at_op(&[&delimiter]) {
            self.next();
            let start = self.position;
            let end = self.the_end_of_a_parameter(start);
            let pieces = self.the_pieces_of_a_text_parameter(start, end);
            self.position = end;
            for piece in pieces {
                // Measured on the binary of AutoHotkey v1.1.37.02: parameters
                // #2+ of `Loop` commands (`Loop, Parse`, `Loop, Files`, `Loop, Read`,
                // `Loop, Reg`) accept `% expr` to force expression evaluation.
                let is_the_expression_of_a_parameter =
                    crate::v1::the_text_is_an_expression_of_the_v1(&piece.text);
                let node = if is_the_expression_of_a_parameter {
                    match self.the_expression_of_the_percent_and_the_space(&piece)? {
                        Some(node) => Node::LegacyExpression {
                            value: Box::new(node),
                            line,
                        },
                        None => Node::Literal {
                            value: LiteralValue::Text(piece.text.clone().into()),
                            line,
                        },
                    }
                } else {
                    Node::Literal {
                        value: LiteralValue::Text(piece.text.clone().into()),
                        line,
                    }
                };
                texts.push(piece.text.clone());
                arguments.push(node);
            }
        }
        Ok(texts)
    }

    /// The kind of the loop of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// first parameter of the `Loop` of the v1 names the kind of the loop
    /// when it is the "Read" or the "Parse" and when another parameter comes
    /// after it: the `Loop, Read` alone is a loop of the files that match the
    /// pattern "Read", and the `Loop Read, file` is the loop that reads the
    /// file.
    ///
    /// The first parameter that begins with a root of the registry is a loop
    /// of the registry, and the mode and the flag of the loop of the files
    /// are checked when the script loads.
    pub(super) fn the_kind_of_the_loop_of_the_v1(
        &mut self,
        texts: &[String],
        arguments: &mut Vec<Node>,
    ) -> Result<Option<LoopKind>, SyntaxError> {
        let first = texts
            .first()
            .map(|text| text.trim().to_lowercase())
            .unwrap_or_default();
        if texts.len() > 1 {
            match first.as_str() {
                "read" => return Ok(Some(LoopKind::Read)),
                "parse" => {
                    // The second parameter is the name of the variable whose
                    // text is separated, and the v1 checks the name when the
                    // script loads.
                    let name = texts.get(1).map(|text| text.trim()).unwrap_or_default();
                    if let Some(refusal) =
                        crate::v1::the_refusal_of_the_name_of_the_parse_loop(name)
                    {
                        return Err(self.error(refusal));
                    }
                    return Ok(Some(LoopKind::Parse));
                }
                "files" => {
                    // Measured on the binary of AutoHotkey v1.1.37.02 the word "Files" is the first parameter of
                    // the `Loop` of the v1, and the pattern of the files is
                    // the second parameter and the mode is the third one. The
                    // mode is a set of letters, and the letter that is not one
                    // of them is refused when the loop runs.
                    return Ok(Some(LoopKind::Files));
                }
                "reg" => {
                    // The `Loop, Reg, Key, Mode` of the v1: the mode is the
                    // letters K, V and R, and the word "Reg" is not a
                    // parameter of the loop.
                    if let Some(mode) = texts.get(2)
                        && let Some(refusal) = crate::v1::the_refusal_of_the_reg_mode(mode, 3) {
                            return Err(self.error(refusal));
                        }
                    if !arguments.is_empty() {
                        arguments.remove(0);
                    }
                    return Ok(Some(LoopKind::Reg));
                }
                _ => {}
            }
        }
        // The loop of the registry whose first parameter is a root of it:
        // the `Loop, HKCU\Software, KVR`.
        //
        // Measured on the binary of v1.1.37.02: the second parameter is the
        // key under the root, and the third one is the mode of the loop: the
        // `Loop, HKCU, Software, 0` loads, and the mode that is not one of
        // the three is refused with "Parameter #3 invalid.".
        if crate::v1::the_text_begins_with_a_root_of_the_registry(&first) {
            if let Some(mode) = texts.get(2)
                && let Some(refusal) = crate::v1::the_refusal_of_the_mode_at(mode, 3) {
                    return Err(self.error(refusal));
                }
            return Ok(Some(LoopKind::Reg));
        }
        // The v1 checks the mode and the flag of the loop of the files when
        // the script loads, and the complaint of the v1 names the parameter
        // that it does not want.
        if let Some(refusal) = crate::v1::the_refusal_of_the_parameters_of_the_loop(texts) {
            return Err(self.error(refusal));
        }
        Ok(None)
    }

    /// The loop over what an object enumerates: `for x in y { }`.
    ///
    /// The names are the ones the enumerator gives, and a name may be
    /// left out: `for , value in map` asks for the value alone. The whole
    /// list may also be written between parentheses, the way v2 writes
    /// it when the expression is long.
    pub(super) fn parse_for(&mut self) -> Result<Node, SyntaxError> {
        // The place where the statement begins: the message of the v2 names
        // the text of it.
        let head = self.position;
        let token = self.next();
        if self.at_op(&[","]) {
            if self.dialect.the_for_is_the_one_of_the_v1() {
                self.next();
            } else if !self.peek().spaced {
                return Err(self.error(format!(
                    "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: {}",
                    the_source_of_the_line(self, token.line)
                )));
            }
        }
        let mut variables = Vec::new();
        // The list may be written between parentheses: `for (x in y)`.
        let parenthesised = self.at_op(&["("]);
        if parenthesised {
            self.next();
        }
        if self.at_end_of_statement() {
            // Measured on the binary of v2.0.19: the `for`
            // needs the names, and it says so in its own words.
            return Err(self.error(format!(
                "Syntax error.\n     Specifically: {}",
                the_source_of_the_line(self, token.line)
            )));
        }
        self.parse_for_variables(&mut variables, head, parenthesised)?;
        if !self.at_the_word("in") {
            // Measured on the binary of v2.0.19: the `for` needs
            // the `in`, and the dialect names the statement as it was written.
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 names the word that is missing.
            let message = if self.dialect.the_for_is_the_one_of_the_v1() {
                "This \"For\" is missing its \"in\"."
            } else {
                "Syntax error."
            };
            return Err(self.error(format!(
                "{message}\n     Specifically: {}",
                the_source_of_the_line(self, token.line)
            )));
        }
        self.next();
        if self.dialect.is_the_v1()
            && self.at_op(&["%"])
            && self
                .tokens
                .get(self.position + 1)
                .is_some_and(|next| next.spaced && !matches!(next.kind, TokenKind::Newline | TokenKind::Eof))
        {
            self.next();
        }
        if self.at_end_of_statement() {
            // Measured on the binary of v2.0.19: the `for` needs
            // the collection, and it names its own word.
            return Err(self.error(self.the_message_of_the_body("For")));
        }
        self.the_expression_begins();
        let was_header = self.in_block_header;
        self.in_block_header = true;
        let source = if !self.dialect.the_for_is_the_one_of_the_v1() && !parenthesised {
            self.parse_expression().map(|first| {
                if self.at_op(&[","]) {
                    let mut items = vec![first];
                    while self.at_op(&[","]) {
                        self.next();
                        match self.parse_expression() {
                            Ok(next) => items.push(next),
                            Err(err) => return Err(err),
                        }
                    }
                    Ok(Node::Group {
                        items,
                        line: token.line,
                    })
                } else {
                    Ok(first)
                }
            })
        } else {
            self.parse_expression().map(Ok)
        };
        self.in_block_header = was_header;
        let source = source??;
        if parenthesised {
            self.expect_op(")")?;
        }
        self.the_expression_is_done(self.position, false)?;
        if self.dialect.the_for_is_the_one_of_the_v1() {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the rest of the line after the source of the `for` is dropped:
            // the `for i in 1,2,3` walks nothing and it does not fail.
            while !self.at_end_of_statement() && !self.at_op(&["{"]) {
                self.position += 1;
            }
        }
        self.end_of_block()?;
        let body = self.the_body_of_a_loop("For", token.line)?;
        // Measured on the binary of v2.0.19: the `for` of v2
        // takes the `Until` of the other loops, and its condition is read
        // after every turn.
        let until = self.the_until_of_the_loop()?;
        let otherwise = self.the_else_of_a_loop()?;
        Ok(Node::For(Box::new(ForNode {
            variables,
            source: Box::new(source),
            body,
            until,
            otherwise,
            line: token.line,
        })))
    }

    /// Whether the token that comes next is this word.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `in` of the v1 is the name of a variable and not a word of the
    /// language, and the `for` of the v1 asks for it all the same.
    pub(super) fn at_the_word(&self, word: &str) -> bool {
        let token = self.peek();
        (token.kind == TokenKind::Keyword || token.kind == TokenKind::Name)
            && token.value.eq_ignore_ascii_case(word)
    }
    /// The names the enumerator gives, before the `in`.
    ///
    /// A name may be left out, and the name that is left out is the
    /// empty string: `for , value in map` gives `["", "value"]`.
    pub(super) fn parse_for_variables(
        &mut self,
        variables: &mut Vec<String>,
        head: usize,
        parenthesised: bool,
    ) -> Result<(), SyntaxError> {
        // The first name. It is left out when the comma comes first.
        if self.at_op(&[","]) {
            variables.push(String::new());
        } else if self.peek().kind == TokenKind::Name
            || (self.dialect.is_the_v1()
                && (self.peek().kind == TokenKind::Number
                    || (self.peek().kind == TokenKind::Keyword && !self.at_the_word("in"))))
        {
            // Measured on the binary of v2.0.19: the variable
            // of a for is an output variable, and the name of a built-in
            // variable that the dialect does not let a script write is
            // refused.
            let token = self.next();
            if let Some(error) = self.the_output_variable_is_refused(&token, AssignOp::Set) {
                return Err(error);
            }
            self.the_assignment_is_recorded(
                &token.value,
                AssignOp::Set,
                token.line,
                token.column,
                true,
            );
            variables.push(token.value);
        } else if !self.at_the_word("in") {
            let token = self.peek().clone();
            // Measured on the binary of v2.0.19: the v2 names the
            // text that it read: the statement of the `for` up to the
            // parenthesis that closes the list, and the line of it when the
            // list is not written between parentheses.
            let text = if parenthesised {
                the_source_of_the_tokens(self, head, self.the_end_of_the_parenthesis(self.position))
            } else {
                the_source_of_the_line(self, token.line)
            };
            return Err(SyntaxError {
                message: format!("Syntax error.\n     Specifically: {text}"),
                line: token.line,
                column: token.column,
            });
        }
        // In v1/h1, `for` binds at most two variables (`key, value`);
        // in v2/h2/v2.1, `for` binds up to 19 variables (`a, b, c, d in enumerator`).
        let max_vars = if self.dialect.the_for_is_the_one_of_the_v1() {
            2
        } else {
            19
        };
        while self.at_op(&[","]) && variables.len() < max_vars {
            self.next();
            if (self.peek().kind == TokenKind::Name
                || (self.dialect.is_the_v1()
                    && (self.peek().kind == TokenKind::Number
                        || self.peek().kind == TokenKind::Keyword)))
                && (!self.at_the_word("in")
                    || self
                        .tokens
                        .get(self.position + 1)
                        .is_some_and(|t| t.value.eq_ignore_ascii_case("in")))
            {
                let token = self.next();
                if let Some(error) = self.the_output_variable_is_refused(&token, AssignOp::Set) {
                    return Err(error);
                }
                self.the_assignment_is_recorded(
                    &token.value,
                    AssignOp::Set,
                    token.line,
                    token.column,
                    true,
                );
                variables.push(token.value);
            } else {
                variables.push(String::new());
            }
        }
        Ok(())
    }

}

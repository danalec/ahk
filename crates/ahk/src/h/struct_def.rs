//! The definition string of the `Struct` of the AHK_H, and `sizeof`.
//!
//! The page `Struct.htm` of the fork gives a definition in a string:
//! `POINT:="Int x,y"`, `pt:=Struct(POINT)`, `sizeof(pt)` is 8. The page of
//! the v1-H and the page of the v2-H say the same. The definition is
//! similar to C: the type of a field and its names are written in the same
//! declaration, the names are separated by a comma or a semicolon, and a
//! declaration without a type takes the type of the one before it -- and
//! `UInt` when there is none. The types of the Windows table are in
//! `struct_types.rs`, re-derived from the headers of Windows.
//!
//! The layout is plain C: a field begins at the first offset that fits its
//! alignment, the alignment of an array is the one of an element, a pointer
//! aligns and occupies the width of the machine, and the size of the whole
//! is rounded up to the largest alignment it holds.
//!
//! A block written with `struct { ... }` is a struct inside the structure,
//! one written with `union { ... }` a union, and one written with the braces
//! alone overlays its members the way a union does: the page reads the bit
//! fields `{ Byte int; struct { Byte a:1,...,h:1; } }` so that the bits are
//! the bits of `int`. The marks of a continuation section of the v1 may stay
//! around a definition the page writes on one line: `Struct(" ( { ... } )")`.
//!
//! A pointer to a type the script defined names the type itself, the way a
//! field of it does: when `MyStruct:="UInt[3]"`, the target of `MyStruct *a`
//! is the array of three `UInt`, and what the pointer points at is read as
//! items of it. A name alone is a type: `POINT` is an array of one POINT.
//! A static variable of a function is named with the function:
//! `MyFunc(POINT)`.
//!
//! **The rules that the pages do not write are the ones of the source of
//! the fork** (`script_struct.cpp` and `script_object_bif.cpp` of the v1
//! 1.1.37.02): the name of a field is the rest of the text that follows
//! the type (`script_struct.cpp:300`), the unit of the bit fields is
//! restarted only when the bits it took fill it (`script_struct.cpp:330`),
//! and `sizeof(Definition, offset)` places the first field at the offset
//! and aligns every field on its own (`script_object_bif.cpp:189`, `405`,
//! `488`).
//!
//! **Measured on the binaries of the v1-H and of the v2-H:** a bit field is
//! refused when the declaration of the field itself carries a `*`
//! (`script_object_bif.cpp:328` reads the mark alone) -- the refusal is
//! `Invalid structure definition.` -- and taken on a type that is a pointer
//! by its name: `Ptr p:3`, `LPTSTR a:3` and `PSTR a:3` are structures of
//! eight bytes. The source of the fork refuses every bit field of a pointer,
//! and the binary does not.
//!
//! **Not measured on a binary of the fork:** the other numbers are the ones
//! the CHM pages write and the ones the source of the fork reads.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::struct_types::{self, Shape};
use crate::dll::NativeType;

// -- the types -----------------------------------------------------------------

/// What one value holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// A number of one of the types of a native call.
    Number(NativeType),
    /// A character of a text: `TCHAR`, `CHAR`, `UCHAR` and `WCHAR`. Two
    /// bytes when the text is UTF-16, one when it is CP0.
    Char {
        wide: bool,
        /// The encoding the name of the type carries: 1200 for UTF-16, 0
        /// for CP0, and -1 for a name that carries none.
        encoding: i64,
    },
    /// A text that ends at its terminator: what the text pointers of the
    /// table (`LPTSTR`, `LPSTR` and the rest) point at.
    Text { wide: bool },
    /// A pointer of the width of the machine.
    Pointer {
        /// What it points at. `None` when the definition names nothing: a
        /// `Ptr`, a `HANDLE`; `Some` for `*T` and for the pointers of the
        /// table that name their target.
        target: Option<Box<Type>>,
        /// Whether the value reads with a sign.
        signed: bool,
        encoding: i64,
    },
}

impl Kind {
    /// Whether the value of the kind is written with a sign, which is what
    /// a bit field of the kind answers.
    pub fn is_signed(&self) -> bool {
        match self {
            Kind::Number(number) => matches!(
                number,
                NativeType::Char | NativeType::Short | NativeType::Int | NativeType::Int64
            ),
            Kind::Pointer { signed, .. } => *signed,
            _ => false,
        }
    }
}

/// What a definition denotes.
#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    /// One value.
    One(Kind),
    /// A number of values of one type, one after the other.
    Array(Box<Type>, usize),
    /// A structure.
    Structure(Rc<Layout>),
}

impl Type {
    /// The size in bytes of the type on a machine whose pointer is
    /// `pointer_size` bytes wide.
    pub fn size(&self, pointer_size: usize) -> usize {
        match self {
            Type::One(Kind::Number(number)) => number.width(),
            Type::One(Kind::Char { wide, .. }) => usize::from(*wide) + 1,
            Type::One(Kind::Text { .. } | Kind::Pointer { .. }) => pointer_size,
            Type::Array(element, count) => element.size(pointer_size).saturating_mul(*count),
            Type::Structure(layout) => layout.size,
        }
    }

    /// The alignment of the type: the largest offset it may begin at.
    ///
    /// The page says that a structure is aligned to its largest item, and an
    /// array to its element. **A single item is aligned to its width alone:
    /// the fork caps the alignment by the `N:` of the definition and by
    /// nothing else** (`defines.h:1015`), so an `Int64` begins at a
    /// multiple of 8 on every machine, and of the pointer width on a
    /// machine of four bytes as well.
    pub fn alignment(&self, pointer_size: usize) -> usize {
        match self {
            Type::Array(element, _) => element.alignment(pointer_size),
            Type::Structure(layout) => layout.alignment,
            Type::One(_) => self.size(pointer_size).max(1),
        }
    }

    /// Whether a value of the type is a pointer: `IsPointer` answers it.
    pub fn is_a_pointer(&self) -> bool {
        match self {
            Type::One(Kind::Pointer { .. }) => true,
            // `Struct("UInt*")` is the same as `Struct("*UInt[1]")`, and the
            // page says `s.IsPointer()` answers true for it.
            Type::Array(element, 1) => element.is_a_pointer(),
            _ => false,
        }
    }

    /// The encoding of the type, the way `Encoding` answers it: 1200 for
    /// UTF-16, 0 for CP0, and -1 for a type that carries no encoding.
    ///
    /// The fork gives the encoding to the name of the type, and a pointer
    /// or an array carries none (`script_struct.cpp:375`): the name
    /// `TBYTE` is not one of the names that carry one either.
    ///
    /// **Measured on the binaries of the two forks:** a structure answers 0
    /// -- `Struct("LPTSTR s").Encoding()` is 0 in the v1-H and in the v2-H --
    /// while a bare type answers -1: `Struct("LPTSTR").Encoding()` is -1 in
    /// both, and so is an array.
    pub fn the_encoding(&self) -> i64 {
        match self {
            Type::One(Kind::Char { encoding, .. }) => *encoding,
            Type::One(Kind::Pointer { encoding, .. }) => *encoding,
            Type::Structure(_) => 0,
            _ => -1,
        }
    }

    /// The field of the structure that has the name, read without a case.
    pub fn the_field(&self, name: &str) -> Option<&Field> {
        match self {
            Type::Structure(layout) => layout.the_field(name),
            _ => None,
        }
    }
}

/// A field of a definition.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// The name the definition gave the field.
    pub name: String,
    /// The place of the field in the structure, in bytes.
    pub offset: usize,
    /// The first bit of a bit field inside its unit, and how many bits it
    /// takes. Both are 0 for a field that is not one.
    pub bit_offset: u8,
    pub bits: u8,
    /// What the field holds.
    pub type_: Type,
}

/// The layout of a definition: the fields, the padded size of the whole,
/// and the alignment of the whole.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The fields in the order of the definition.
    pub fields: Vec<Field>,
    /// The size of the structure, with the padding at the end.
    pub size: usize,
    /// The largest alignment a field of the structure holds, capped by the
    /// alignment the definition asked for.
    pub alignment: usize,
}

impl Layout {
    /// The field that has the name, read without a case.
    pub fn the_field(&self, name: &str) -> Option<&Field> {
        self.fields
            .iter()
            .find(|field| field.name.eq_ignore_ascii_case(name))
    }
}

/// What a name of the table stands for, as a kind on a machine.
///
/// The name carries the encoding of the type: the fork gives it to the
/// names of the list of `script_struct.cpp:375` and to no other one.
pub fn the_kind_of(name: &str, shape: Shape, pointer_size: usize) -> Kind {
    let encoding = struct_types::the_encoding_of(name);
    match shape {
        Shape::Number(number) => Kind::Number(number),
        Shape::Pointer { signed } => Kind::Pointer {
            target: None,
            signed,
            encoding: -1,
        },
        Shape::PointerToNumber(number) => Kind::Pointer {
            target: Some(Box::new(Type::One(Kind::Number(number)))),
            signed: false,
            encoding: -1,
        },
        Shape::Char { wide } => Kind::Char { wide, encoding },
        Shape::Text { wide } => Kind::Pointer {
            target: Some(Box::new(Type::One(Kind::Text { wide }))),
            signed: false,
            encoding,
        },
        // Half a pointer is a number of half the width of the machine.
        Shape::Half { signed } => {
            let number = match ((pointer_size / 2).max(1), signed) {
                (1, true) => NativeType::Char,
                (1, false) => NativeType::UChar,
                (2, true) => NativeType::Short,
                (2, false) => NativeType::UShort,
                (_, true) => NativeType::Int,
                (_, false) => NativeType::UInt,
            };
            Kind::Number(number)
        }
        // A number of the width of the machine: `VOID`.
        Shape::Machine { signed } => {
            let number = match (pointer_size, signed) {
                (0..=4, true) => NativeType::Int,
                (0..=4, false) => NativeType::UInt,
                (_, true) => NativeType::Int64,
                (_, false) => NativeType::UInt64,
            };
            Kind::Number(number)
        }
    }
}

/// The number a pointer of the machine is read and written as: the width
/// of the machine, without a sign.
pub fn the_number_of_a_pointer(pointer_size: usize) -> NativeType {
    if pointer_size >= 8 {
        NativeType::UInt64
    } else {
        NativeType::UInt
    }
}

/// The type a pointer to the type denotes.
///
/// The pointer of a field carries no encoding: the fork gives one only to
/// the names of the type itself (`script_struct.cpp:375`).
pub fn the_pointer_to(target: Type, signed: bool) -> Type {
    Type::One(Kind::Pointer {
        target: Some(Box::new(target)),
        signed,
        encoding: -1,
    })
}

// -- the reader of a definition ------------------------------------------------

/// One word or one mark of a definition.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// A name or a number.
    Word(String),
    Star,
    Open,
    Close,
    OpenBrace,
    CloseBrace,
    Colon,
    /// A comma or a semicolon.
    Separator,
    OpenParen,
    CloseParen,
}

/// The definition without the C comments of it.
fn without_comments(definition: &str) -> String {
    let mut out = String::with_capacity(definition.len());
    let mut letters = definition.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter != '/' {
            out.push(letter);
            continue;
        }
        match letters.peek() {
            Some('*') => {
                letters.next();
                loop {
                    match letters.next() {
                        Some('*') if letters.peek() == Some(&'/') => {
                            letters.next();
                            break;
                        }
                        Some(_) => {}
                        None => break,
                    }
                }
                out.push(' ');
            }
            Some('/') => loop {
                match letters.next() {
                    Some('\n') => {
                        out.push('\n');
                        break;
                    }
                    Some(_) => {}
                    None => break,
                }
            },
            _ => out.push(letter),
        }
    }
    out
}

/// The words and the marks of a definition.
fn the_tokens(definition: &str) -> Result<Vec<Token>, String> {
    let clean = without_comments(definition);
    let mut tokens = Vec::new();
    let mut word = String::new();
    for letter in clean.chars() {
        if letter.is_alphanumeric() || matches!(letter, '_' | '@' | '#' | '$') {
            word.push(letter);
            continue;
        }
        if !word.is_empty() {
            tokens.push(Token::Word(core::mem::take(&mut word)));
        }
        if letter.is_whitespace() {
            continue;
        }
        tokens.push(match letter {
            '*' => Token::Star,
            '[' => Token::Open,
            ']' => Token::Close,
            '{' => Token::OpenBrace,
            '}' => Token::CloseBrace,
            ':' => Token::Colon,
            ',' | ';' => Token::Separator,
            '(' => Token::OpenParen,
            ')' => Token::CloseParen,
            other => {
                return Err(format!(
                    "a Struct reads no character {other:?} in a definition"
                ))
            }
        });
    }
    if !word.is_empty() {
        tokens.push(Token::Word(word));
    }
    // The marks of a continuation section of the v1 may stay around a
    // definition the page writes on one line: `Struct(" ( { ... } )")`.
    if tokens.first() == Some(&Token::OpenParen) && tokens.last() == Some(&Token::CloseParen) {
        tokens.remove(0);
        tokens.pop();
    }
    Ok(tokens)
}

/// One member of a definition, before the layout places it.
struct Member {
    /// `None` for a struct or a union with no name: its fields belong to
    /// the structure around it.
    name: Option<String>,
    type_: Type,
    /// The width of the bit field, or 0.
    bits: u8,
    /// The member is a struct or a union written in this definition with no
    /// name: it belongs to the structure around it, and it is not a type
    /// the definition gives alone.
    from_a_block: bool,
}

/// The reader of a definition.
struct Reader<'a> {
    tokens: &'a [Token],
    /// The place the members begin at: after the alignment the definition
    /// asks for.
    start: usize,
    at: usize,
    pointer_size: usize,
    /// The alignment the definition asks for (`4:`), or the largest one.
    pack: usize,
    resolver: Resolver<'a>,
    depth: usize,
    /// The place the structure begins at: the offset that
    /// `sizeof(Definition, offset)` gives.
    place: usize,
}

/// The definition a name stands for: the function whose static variable
/// holds it (`MyFunc(POINT)`), or the empty text for a variable of the
/// script, and the name of the variable.
type Resolver<'a> = &'a mut dyn FnMut(&str, &str) -> Option<String>;

/// The deepest a definition may nest definitions of the script before the
/// reader refuses: a definition that names itself is refused by it.
const THE_DEEPEST: usize = 32;

/// Whether the word is a number the definition writes.
fn is_a_number(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|letter| letter.is_ascii_digit())
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn peek_at(&self, ahead: usize) -> Option<&Token> {
        self.tokens.get(self.at + ahead)
    }

    fn take(&mut self, token: &Token) -> bool {
        if self.peek() == Some(token) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn skip_the_separators(&mut self) {
        while self.peek() == Some(&Token::Separator) {
            self.at += 1;
        }
    }

    /// A number the definition writes.
    fn the_number(&mut self) -> Result<usize, String> {
        match self.peek() {
            Some(Token::Word(word)) if is_a_number(word) => {
                let number = word
                    .parse::<usize>()
                    .map_err(|_| format!("a Struct reads no number {word}"))?;
                self.at += 1;
                Ok(number)
            }
            _ => Err("a Struct needs a number there".to_string()),
        }
    }

    /// The type the definition denotes.
    fn the_type(&mut self) -> Result<Type, String> {
        self.at = 0;
        let mut pack = usize::MAX;
        if let (Some(Token::Word(word)), Some(Token::Colon)) = (self.peek(), self.peek_at(1))
            && is_a_number(word)
        {
            pack = word
                .parse::<usize>()
                .map_err(|_| format!("a Struct reads no alignment {word}"))?;
            self.at = 2;
        }
        if pack == 0 {
            return Err("a Struct asks for the alignment of 0 bytes".to_string());
        }
        self.start = self.at;
        self.pack = pack;
        let members = self.the_members(false)?;
        if members.is_empty() {
            return Err("a Struct needs a definition".to_string());
        }
        // Only a type was given: it is an array of one, the way the page
        // reads `UInt` and `POINT`, the same as `UInt[1]` and `POINT[1]`.
        let only = &members[0];
        if members.len() == 1 && only.name.is_none() && only.bits == 0 && !only.from_a_block {
            return Ok(match only.type_.clone() {
                array @ Type::Array(..) => array,
                type_ => Type::Array(Box::new(type_), 1),
            });
        }
        Ok(Type::Structure(Rc::new(the_layout_of(
            &members,
            false,
            pack,
            self.pointer_size,
            self.place,
        )?)))
    }

    /// The members of a structure, or of a block inside one.
    fn the_members(&mut self, in_block: bool) -> Result<Vec<Member>, String> {
        let mut members = Vec::new();
        let mut carried: Option<Type> = None;
        loop {
            self.skip_the_separators();
            match self.peek() {
                None => {
                    if in_block {
                        return Err("a struct or a union of a Struct is not closed".to_string());
                    }
                    break;
                }
                Some(Token::CloseBrace) => {
                    if !in_block {
                        return Err("a Struct closes a struct it does not open".to_string());
                    }
                    self.at += 1;
                    break;
                }
                _ => {}
            }
            members.push(self.the_member(&mut carried)?);
        }
        Ok(members)
    }

    /// One member: a type and the declarator of a field, or a field that
    /// takes the type of the member before it.
    fn the_member(&mut self, carried: &mut Option<Type>) -> Result<Member, String> {
        let member_start = self.at;
        // The stars before a type belong to the type: `*int` is a pointer
        // to an int, and `*key2` a pointer field that takes the type before.
        let mut leading = 0usize;
        while self.peek() == Some(&Token::Star) {
            self.at += 1;
            leading += 1;
        }

        // A struct or a union inside the structure. A block that is written
        // with the braces alone overlays its members the way a union does:
        // the page reads `{ Byte int; struct { Byte a:1,...,h:1; } }` so that
        // the bits are the bits of `int`.
        let block = match (self.peek(), self.peek_at(1)) {
            (Some(Token::OpenBrace), _) => Some(true),
            (Some(Token::Word(word)), Some(Token::OpenBrace))
                if word.eq_ignore_ascii_case("struct") =>
            {
                Some(false)
            }
            (Some(Token::Word(word)), Some(Token::OpenBrace))
                if word.eq_ignore_ascii_case("union") =>
            {
                Some(true)
            }
            _ => None,
        };
        if let Some(union) = block {
            if self.peek() != Some(&Token::OpenBrace) {
                self.at += 1;
            }
            self.at += 1;
            let members = self.the_members(true)?;
            let base = Type::Structure(Rc::new(the_layout_of(
                &members,
                union,
                self.pack,
                self.pointer_size,
                0,
            )?));
            *carried = Some(base.clone());
            let mut member = self.the_declarator(base, leading)?;
            member.from_a_block = true;
            return Ok(member);
        }

        let word = match self.peek() {
            Some(Token::Word(word)) => word.clone(),
            Some(other) => {
                return Err(format!(
                    "a Struct reads no mark {other:?} where a field begins"
                ))
            }
            None => return Err("a Struct needs a definition".to_string()),
        };

        // The word is a type when the table carries it, and when the
        // definition gives it a field of its own (`POINT p`, `POINT[2]`,
        // `MyFunc(POINT)`), or when the word is the whole definition: the
        // page reads `POINT` as an array of one POINT. Any other word is a
        // field, and it takes the type of the member before it.
        let names_a_type = struct_types::the_shape_of(&word).is_some()
            || matches!(
                self.peek_at(1),
                Some(Token::Word(..))
                    | Some(Token::OpenParen)
                    | Some(Token::Open)
                    | Some(Token::Star)
            )
            || self.the_only_member(member_start);
        if !names_a_type {
            // `UInt` when there is no type before it: the page reads
            // `POINT:="x,y"` as two `UInt`.
            let base = carried
                .clone()
                .unwrap_or(Type::One(Kind::Number(NativeType::UInt)));
            return self.the_declarator(base, leading);
        }

        let base = if let Some(shape) = struct_types::the_shape_of(&word) {
            self.at += 1;
            Type::One(the_kind_of(&word, shape, self.pointer_size))
        } else {
            let (of, name) = self.the_reference()?;
            let resolver = &mut *self.resolver;
            // Intentional safety divergence: measured on `h-v1 1.1.37.02-H`,
            // referencing a variable holding a `Struct` instance rather than a
            // definition string (e.g. `Struct("s3 p; Int z")`) crashes with
            // `0xC0000094` (integer divide-by-zero). Refuse cleanly instead.
            let definition = resolver(of.as_deref().unwrap_or(""), &name).ok_or_else(|| {
                format!(
                    "{name} is neither a type of the table nor a variable that holds a definition"
                )
            })?;
            if definition.trim().is_empty() {
                return Err(format!(
                    "the variable {name} that names a structure of a Struct is empty"
                ));
            }
            self.the_type_of_another(&definition)?
        };
        *carried = Some(base.clone());
        self.the_declarator(base, leading)
    }

    /// Whether the member is the whole definition: no separator and no
    /// block comes in the definition.
    fn the_only_member(&self, member_start: usize) -> bool {
        member_start == self.start
            && !self.tokens[..].iter().any(|token| {
                matches!(
                    token,
                    Token::Separator | Token::OpenBrace | Token::CloseBrace
                )
            })
    }

    /// The reference of a structure the script defined: `POINT`, or
    /// `MyFunc(POINT)` for a static variable of a function.
    fn the_reference(&mut self) -> Result<(Option<String>, String), String> {
        let Some(Token::Word(name)) = self.peek() else {
            return Err("a Struct needs the name of a structure".to_string());
        };
        let name = name.clone();
        self.at += 1;
        if self.peek() != Some(&Token::OpenParen) {
            return Ok((None, name));
        }
        self.at += 1;
        let Some(Token::Word(variable)) = self.peek() else {
            return Err(format!("a Struct needs the name of a variable after {name}("));
        };
        let variable = variable.clone();
        self.at += 1;
        if !self.take(&Token::CloseParen) {
            return Err(format!(
                "the reference {name}({variable}) of a Struct is not closed"
            ));
        }
        Ok((Some(name), variable))
    }

    /// The declarator of a field: the pointer marks of the name, the name,
    /// the counts of an array and the width of a bit field.
    fn the_declarator(&mut self, base: Type, leading: usize) -> Result<Member, String> {
        let mut type_ = base;
        let mut pointers = leading;
        // The pointer is given for every field: the page reads
        // `UInt *key1,key2` as a pointer and a `UInt`.
        while self.peek() == Some(&Token::Star) {
            self.at += 1;
            pointers += 1;
        }
        for _ in 0..pointers {
            type_ = the_pointer_to(type_, false);
        }
        // The name of a field is the rest of the text that follows the
        // type, up to the mark that ends it: the fork takes it as one name
        // (`script_struct.cpp:300`), so `Int x y` is one field named
        // `x y` and not two fields.
        let mut words: Vec<String> = Vec::new();
        while let Some(Token::Word(word)) = self.peek() {
            words.push(word.clone());
            self.at += 1;
        }
        while self.peek() == Some(&Token::Open) {
            self.at += 1;
            let count = self.the_number()?;
            if !self.take(&Token::Close) {
                return Err("the count of an array of a Struct is not closed".to_string());
            }
            type_ = Type::Array(Box::new(type_), count);
            // The name of a field of an array is the text that follows the
            // count as well: `Char name[10] other` names the field
            // `name other`.
            while let Some(Token::Word(word)) = self.peek() {
                words.push(word.clone());
                self.at += 1;
            }
        }
        let name = if words.is_empty() {
            None
        } else {
            Some(words.join(" "))
        };
        let mut bits = 0u8;
        if self.peek() == Some(&Token::Colon) {
            if name.is_none() {
                return Err("a bit field of a Struct needs a name".to_string());
            }
            // **Measured on the binaries of the v1-H and of the v2-H:** the
            // fork refuses a bit field when the declaration of the field
            // itself carries a `*` (`script_object_bif.cpp:328` reads the
            // mark alone), and takes one on a type that is a pointer by its
            // name -- `Ptr p:3`, `LPTSTR a:3` and `PSTR a:3` are structures
            // of eight bytes. A `*` in another field of the same definition
            // refuses nothing.
            if pointers > 0 {
                return Err("Invalid structure definition.".to_string());
            }
            self.at += 1;
            let width = self.the_number()?;
            let the_most = type_.size(self.pointer_size).saturating_mul(8).min(64);
            if width == 0 || width > the_most {
                return Err(format!(
                    "a bit field of a Struct takes 1 to {the_most} bits there, not {width}"
                ));
            }
            bits = width as u8;
        }
        // A star after the field is the pointer of the field before it:
        // `Int x *` is a field of a pointer.
        match self.peek() {
            None | Some(Token::Separator) | Some(Token::CloseBrace) => {}
            Some(Token::Star) if name.is_some() => {}
            Some(other) => {
                return Err(format!("a Struct reads no mark {other:?} after a field"))
            }
        }
        Ok(Member {
            name,
            type_,
            bits,
            from_a_block: false,
        })
    }

    /// The type of a definition that a name of the definition stands for.
    fn the_type_of_another(&mut self, definition: &str) -> Result<Type, String> {
        if self.depth >= THE_DEEPEST {
            return Err(format!(
                "a definition of a Struct nests more than {THE_DEEPEST} definitions"
            ));
        }
        let tokens = the_tokens(definition)?;
        let mut reader = Reader {
            tokens: &tokens,
            start: 0,
            at: 0,
            pointer_size: self.pointer_size,
            pack: usize::MAX,
            resolver: &mut *self.resolver,
            depth: self.depth + 1,
            place: 0,
        };
        reader.the_type()
    }
}

/// The layout of the members of a structure, or of a union: every member
/// of a union begins where the union begins.
///
/// The structure begins at `place`: every field of it is aligned on its
/// own from there, the way the fork does
/// (`script_object_bif.cpp:405`), and the size of it is the place where it
/// ends.
fn the_layout_of(
    members: &[Member],
    union: bool,
    pack: usize,
    pointer_size: usize,
    place: usize,
) -> Result<Layout, String> {
    let mut fields: Vec<Field> = Vec::new();
    let mut offset = place;
    let mut largest = 1usize;
    // The bits that the unit of the bit fields has taken: the fork keeps
    // the bit fields of a unit together and restarts the unit when it is
    // full (`script_struct.cpp:330`).
    let mut bits_open = 0u32;
    for member in members {
        let alignment = member.type_.alignment(pointer_size).min(pack).max(1);
        largest = largest.max(alignment);
        let size = member.type_.size(pointer_size);
        if member.bits > 0 {
            let Some(name) = &member.name else {
                return Err("a bit field of a Struct needs a name".to_string());
            };
            // The bit field takes the bits of the unit that the bit field
            // before it took. The unit is a new one when the field before
            // it was not a bit field of the same type, or when the unit is
            // full: the fork restarts the unit only when the bits it took
            // fill it (`script_struct.cpp:330`).
            let continues = match fields.last() {
                Some(last) if last.bits > 0 && last.type_ == member.type_ => {
                    (bits_open / 8) != size as u32
                }
                _ => false,
            };
            let (where_it_is, bit_offset) = if continues {
                (
                    fields.last().map(|last| last.offset).unwrap_or(offset),
                    bits_open as u8,
                )
            } else {
                (the_round_up(offset, alignment), 0)
            };
            bits_open += u32::from(member.bits);
            fields.push(Field {
                name: name.clone(),
                offset: where_it_is,
                bit_offset,
                bits: member.bits,
                type_: member.type_.clone(),
            });
            offset = offset.max(where_it_is.saturating_add(size));
            continue;
        }
        bits_open = 0;
        let start = if union {
            place
        } else {
            the_round_up(offset, alignment)
        };
        match (&member.name, &member.type_) {
            // The fields of a struct or a union with no name belong to the
            // structure around it: the page reads `mys.x` out of a union
            // that holds a struct with `x` in it.
            (None, Type::Structure(layout)) => {
                for field in &layout.fields {
                    fields.push(Field {
                        name: field.name.clone(),
                        offset: start + field.offset,
                        bit_offset: field.bit_offset,
                        bits: field.bits,
                        type_: field.type_.clone(),
                    });
                }
            }
            (None, _) => return Err("a field of a Struct needs a name".to_string()),
            (Some(name), type_) => fields.push(Field {
                name: name.clone(),
                offset: start,
                bit_offset: 0,
                bits: 0,
                type_: type_.clone(),
            }),
        }
        offset = if union {
            offset.max(start.saturating_add(size))
        } else {
            start.saturating_add(size)
        };
    }
    Ok(Layout {
        fields,
        size: the_round_up(offset, largest).saturating_sub(place),
        alignment: largest,
    })
}

/// Round an offset up to a multiple of the alignment.
///
/// The rule is the one the structs of the v2.1 are laid out with
/// (`structs::align_up`); an alignment of 0 is taken for 1 here.
fn the_round_up(value: usize, alignment: usize) -> usize {
    crate::structs::align_up(value, alignment.max(1))
}

/// The type a definition denotes.
///
/// A name the table does not carry is a structure the script defined, and
/// `resolver` answers the definition it stands for -- the function whose
/// static variable holds it, or the empty text, and the name of the
/// variable -- or `None` when there is none.
///
/// The structure begins at `place`: the fields of it are placed from there,
/// and every one of them is aligned on its own.
pub fn the_type_of_at(
    definition: &str,
    pointer_size: usize,
    place: usize,
    resolver: &mut dyn FnMut(&str, &str) -> Option<String>,
) -> Result<Type, String> {
    let tokens = the_tokens(definition)?;
    let mut reader = Reader {
        tokens: &tokens,
        start: 0,
        at: 0,
        pointer_size,
        pack: usize::MAX,
        resolver,
        depth: 0,
        place,
    };
    reader.the_type()
}

/// The type a definition denotes, at the beginning of the memory.
pub fn the_type_of(
    definition: &str,
    pointer_size: usize,
    resolver: &mut dyn FnMut(&str, &str) -> Option<String>,
) -> Result<Type, String> {
    the_type_of_at(definition, pointer_size, 0, resolver)
}

/// The layout of a definition string: the fields of a structure, or no
/// fields and the size of an array or of one value.
pub fn the_layout(definition: &str, pointer_size: usize) -> Result<Layout, String> {
    Ok(match the_type_of(definition, pointer_size, &mut |_, _| None)? {
        Type::Structure(layout) => (*layout).clone(),
        type_ => Layout {
            fields: Vec::new(),
            size: type_.size(pointer_size),
            alignment: type_.alignment(pointer_size),
        },
    })
}

/// The size in bytes of a definition placed at `offset`: the structure
/// begins at the offset, every field of it is aligned on its own, and the
/// answer is where it ends. `sizeof(Definition, offset)` of the page is
/// this one.
///
/// The fork places the first field at the offset and aligns every field on
/// its own (`script_object_bif.cpp:189`, `405`, `488`): the size of
/// `"Int a,Int64 b"` at the offset 4 is 16 and not 24.
pub fn the_size_at(
    definition: &str,
    pointer_size: usize,
    offset: usize,
    resolver: &mut dyn FnMut(&str, &str) -> Option<String>,
) -> Result<usize, String> {
    let type_ = the_type_of_at(definition, pointer_size, offset, resolver)?;
    Ok(match &type_ {
        // The structure is placed at the offset: the answer is the place
        // where it ends.
        Type::Structure(layout) => offset.saturating_add(layout.size),
        // A value and an array are placed at the first place their
        // alignment fits.
        type_ => {
            let start = the_round_up(offset, type_.alignment(pointer_size));
            start.saturating_add(type_.size(pointer_size))
        }
    })
}

/// The size in bytes of a definition string.
pub fn the_size(definition: &str, pointer_size: usize) -> Result<usize, String> {
    the_size_at(definition, pointer_size, 0, &mut |_, _| None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_type(definition: &str) -> Type {
        the_type_of(definition, 8, &mut |_, _| None).expect("the definition is read")
    }

    #[test]
    fn the_point_of_the_page_is_eight_bytes() {
        let layout = the_layout("Int x,y", 8).expect("the definition loads");
        assert_eq!(layout.size, 8);
        assert_eq!(layout.fields.len(), 2);
        assert_eq!((layout.fields[0].name.as_str(), layout.fields[0].offset), ("x", 0));
        assert_eq!((layout.fields[1].name.as_str(), layout.fields[1].offset), ("y", 4));
    }

    #[test]
    fn a_pointer_follows_the_width_of_the_machine() {
        assert_eq!(the_size("Ptr p", 8).expect("the definition loads"), 8);
        assert_eq!(the_size("Ptr p", 4).expect("the definition loads"), 4);
        assert_eq!(the_size("Int *p", 8).expect("the definition loads"), 8);
    }

    #[test]
    fn an_array_is_the_width_of_its_elements() {
        let layout = the_layout("Char name[10]", 8).expect("the definition loads");
        assert_eq!(layout.size, 10);
        assert_eq!(layout.fields[0].size(), 10);
    }

    impl Field {
        fn size(&self) -> usize {
            self.type_.size(8)
        }
    }

    #[test]
    fn alignment_and_padding_follow_the_c_rules() {
        // Char at 0, Int at 4, Char at 8, and a byte of padding at 9.
        let layout = the_layout("Char a;Int b;Char c", 8).expect("the definition loads");
        assert_eq!(layout.size, 12);
        assert_eq!(layout.fields[1].offset, 4);
        assert_eq!(layout.fields[2].offset, 8);
    }

    #[test]
    fn comments_and_another_separator_are_read() {
        assert_eq!(
            the_size("/* a point */ Int x;Int y // a comment", 8).expect("the definition loads"),
            8
        );
    }

    #[test]
    fn a_field_without_a_type_is_a_uint() {
        // "UInt is default type so it can be omitted too": the page reads
        // `POINT:="x,y"` as two `UInt`, and `a` in "a,Int x,y,Char c,d" as
        // one.
        assert_eq!(the_size("x,y", 8).expect("the definition loads"), 8);
        let layout = the_layout("a,Int x,y,Char c,d", 8).expect("the definition loads");
        let kinds: Vec<&Kind> = layout
            .fields
            .iter()
            .map(|field| match &field.type_ {
                Type::One(kind) => kind,
                other => panic!("{other:?} is not one value"),
            })
            .collect();
        assert_eq!(kinds[0], &Kind::Number(NativeType::UInt));
        assert_eq!(kinds[1], &Kind::Number(NativeType::Int));
        assert_eq!(kinds[2], &Kind::Number(NativeType::Int));
        // `CHAR` is one of the string types of the page of `Encoding`.
        assert_eq!(kinds[3], &Kind::Char {
            wide: false,
            encoding: 0
        });
        assert_eq!(kinds[4], &Kind::Char {
            wide: false,
            encoding: 0
        });
    }

    #[test]
    fn a_type_alone_is_an_array_of_one() {
        // "If only one type is given, e.g. "UInt" or "POINT", it is assumed
        // to be an array of one, same as "UInt[1]" or "POINT[1]"."
        assert_eq!(the_type("UInt"), the_type("UInt[1]"));
        assert_eq!(the_size("UInt", 8).expect("the definition loads"), 4);
        assert_eq!(the_size("*int", 8).expect("the definition loads"), 8);
        assert_eq!(the_size("**UInt", 8).expect("the definition loads"), 8);
        assert_eq!(the_size("HANDLE", 8).expect("the definition loads"), 8);
        assert_eq!(the_size("HRESULT", 8).expect("the definition loads"), 4);
        assert_eq!(the_size("LRESULT", 4).expect("the definition loads"), 4);
        assert_eq!(the_size("POINTER_64", 4).expect("the definition loads"), 8);
        assert_eq!(the_size("TCHAR", 8).expect("the definition loads"), 2);
    }

    #[test]
    fn the_pointer_is_given_for_every_field() {
        // "UInt *key1,key2" is equivalent to "UInt *key1,UInt key2".
        let layout = the_layout("UInt *key1,key2", 8).expect("the definition loads");
        assert!(layout.fields[0].type_.is_a_pointer());
        assert!(!layout.fields[1].type_.is_a_pointer());
    }

    #[test]
    fn the_alignment_of_the_definition_is_a_prefix() {
        // sizeof("Int a,Int64 b") == 16, where sizeof("4:Int a, Int64 b") == 12.
        assert_eq!(the_size("Int a,Int64 b", 8).expect("the definition loads"), 16);
        assert_eq!(the_size("4:Int a, Int64 b", 8).expect("the definition loads"), 12);
    }

    #[test]
    fn sizeof_at_an_offset_is_where_the_structure_ends() {
        let size = |offset: usize| {
            the_size_at("Int64 v", 8, offset, &mut |_, _| None).expect("the definition loads")
        };
        assert_eq!(size(0), 8);
        // The structure begins at the first place its alignment fits.
        assert_eq!(size(4), 16);
        assert_eq!(size(8), 16);
    }

    #[test]
    fn a_union_and_a_struct_with_no_name_belong_to_the_one_around() {
        let definition = "union { UInt int; struct { UShort x; UShort y; }; struct { Byte a; Byte b; Byte c; Byte d; }; };";
        let layout = the_layout(definition, 8).expect("the definition loads");
        assert_eq!(layout.size, 4);
        let the_offset = |name: &str| layout.the_field(name).expect("the field is there").offset;
        assert_eq!(the_offset("int"), 0);
        assert_eq!((the_offset("x"), the_offset("y")), (0, 2));
        assert_eq!(
            (the_offset("a"), the_offset("b"), the_offset("c"), the_offset("d")),
            (0, 1, 2, 3)
        );
    }

    #[test]
    fn bit_fields_share_the_unit_of_their_type() {
        // The "BIT FIELDS" of the page: the bits are the bits of `int`, so
        // the block they are written in overlays `int`.
        let definition = "{ Byte int; struct { Byte a:1,b:1,c:1,d:1,e:1,f:1,g:1,h:1; } }";
        let layout = the_layout(definition, 8).expect("the definition loads");
        assert_eq!(layout.size, 1);
        assert_eq!(layout.the_field("int").expect("the field is there").offset, 0);
        let a = layout.the_field("a").expect("the field is there");
        let h = layout.the_field("h").expect("the field is there");
        assert_eq!((a.offset, a.bit_offset, a.bits), (0, 0, 1));
        assert_eq!((h.offset, h.bit_offset, h.bits), (0, 7, 1));
        // The unit is not full: the bits of the second field take the bits
        // of the first one and go over the unit, and the unit is one byte
        // long (`script_struct.cpp:330`).
        let layout = the_layout("Byte a:5,b:5", 8).expect("the definition loads");
        assert_eq!(layout.size, 1);
        let b = layout.the_field("b").expect("the field is there");
        assert_eq!((b.offset, b.bit_offset, b.bits), (0, 5, 5));
        // The unit is full: the next field takes the next one.
        let layout = the_layout("Byte a:8,b:1", 8).expect("the definition loads");
        assert_eq!(layout.size, 2);
        let b = layout.the_field("b").expect("the field is there");
        assert_eq!((b.offset, b.bit_offset, b.bits), (1, 0, 1));
    }

    #[test]
    fn a_block_written_with_the_braces_alone_overlays_its_members() {
        let braces = the_layout("{ Byte a; UInt b; }", 8).expect("the definition loads");
        assert_eq!(braces.size, 4);
        assert_eq!(braces.the_field("a").expect("the field is there").offset, 0);
        assert_eq!(braces.the_field("b").expect("the field is there").offset, 0);
        // A struct is written after the one before it.
        let structure = the_layout("struct { Byte a; UInt b; }", 8).expect("the definition loads");
        assert_eq!(structure.size, 8);
        assert_eq!(structure.the_field("b").expect("the field is there").offset, 4);
    }

    #[test]
    fn the_marks_of_a_continuation_section_are_read_around_the_definition() {
        // The v1 page writes the bit fields on one line, with the marks of
        // a continuation section of the v1 around the definition.
        let inside = "{ Byte int; struct { Byte a:1,b:1; } }";
        assert_eq!(
            the_type(&format!(" ( {inside} )")),
            the_type(inside),
        );
        assert_eq!(
            the_type(&format!("(\n{inside}\n)")),
            the_type(inside),
        );
        // The marks of a function that names a static variable stay.
        let point = "Int x, Int y";
        let named = the_type_of("MyFunc(POINT) p", 8, &mut |_, name| {
            (name.eq_ignore_ascii_case("point")).then(|| point.to_string())
        })
        .expect("the definition loads");
        let Type::Structure(layout) = &named else {
            panic!("the definition is a structure");
        };
        assert_eq!(layout.size, 8);
    }

    #[test]
    fn a_named_type_alone_is_an_array_of_one() {
        let point = "Int x, Int y";
        let mut the_resolver = |_: &str, name: &str| {
            (name.eq_ignore_ascii_case("point")).then(|| point.to_string())
        };
        // "Type only structures ... Those will be created as array, so
        // "char" is equivalent to "char[1]"".
        let Type::Array(element, items) = the_type_of("POINT", 8, &mut the_resolver)
            .expect("the definition loads")
        else {
            panic!("the definition is an array");
        };
        assert_eq!(items, 1);
        assert_eq!(element.size(8), 8);
        // A pointer to a type the script defined points at items of the
        // type, the way a field of it is: `MyStruct:="UInt[3]"` makes
        // `MyStruct *a` point at items of `UInt[3]`.
        let array = "UInt[3]";
        let Type::Structure(layout) =
            the_type_of("MyStruct *a", 8, &mut |_, name| (name.eq_ignore_ascii_case("mystruct")).then(|| array.to_string()))
                .expect("the definition loads")
        else {
            panic!("the definition is a structure");
        };
        let Type::One(Kind::Pointer { target: Some(target), .. }) =
            &layout.the_field("a").expect("the field is there").type_
        else {
            panic!("the field is a pointer that names a type");
        };
        assert_eq!(target.size(8), 12);
    }

    #[test]
    fn a_definition_names_the_static_variable_of_a_function() {
        // "include the name of the function and enclose variable in
        // brackets": `MyFunc(POINT)`.
        let point = "Int x, Int y";
        let mut asked = Vec::new();
        let type_ = the_type_of("MyFunc(POINT) p", 8, &mut |of, name| {
            asked.push((of.to_string(), name.to_string()));
            Some(point.to_string())
        })
        .expect("the definition loads");
        assert_eq!(asked, vec![("MyFunc".to_string(), "POINT".to_string())]);
        assert_eq!(type_.size(8), 8);
        // The variable of the script is asked with no function.
        let mut asked = Vec::new();
        the_type_of("POINT p", 8, &mut |of, name| {
            asked.push((of.to_string(), name.to_string()));
            Some(point.to_string())
        })
        .expect("the definition loads");
        assert_eq!(asked, vec![(String::new(), "POINT".to_string())]);
    }

    #[test]
    fn a_structure_the_script_defined_is_a_field_of_its_own() {
        let point = "Int x, Int y";
        let type_ = the_type_of("POINT p, POINT *q", 8, &mut |_, name| {
            (name.eq_ignore_ascii_case("point")).then(|| point.to_string())
        })
        .expect("the definition loads");
        let Type::Structure(layout) = &type_ else {
            panic!("the definition is a structure");
        };
        assert_eq!(layout.size, 16);
        let p = layout.the_field("p").expect("the field is there");
        assert!(matches!(&p.type_, Type::Structure(_)));
        assert_eq!(p.offset, 0);
        let q = layout.the_field("q").expect("the field is there");
        assert!(q.type_.is_a_pointer());
        assert_eq!(q.offset, 8);
    }

    #[test]
    fn a_name_that_is_no_type_and_no_variable_is_refused() {
        let message = the_type_of("NOWHERE p", 8, &mut |_, _| None).unwrap_err();
        assert!(message.contains("NOWHERE"), "{message}");
        // A definition that names itself is refused, and not read forever.
        let message = the_type_of("A x", 8, &mut |_, name| {
            (name.eq_ignore_ascii_case("a")).then(|| "A y".to_string())
        })
        .unwrap_err();
        assert!(message.contains("nests"), "{message}");
    }

    #[test]
    fn a_definition_that_asks_for_nothing_is_refused() {
        assert!(the_size("", 8).is_err());
        assert!(the_size("Int", 8).is_ok());
        assert!(the_size("Int x ]", 8).is_err());
        assert!(the_size("4:Int a", 8).is_ok());
        assert!(the_size("0:Int a", 8).is_err());
    }

    #[test]
    fn the_name_of_a_field_is_the_text_that_follows_the_type() {
        // The fork takes the rest of the text after the type as one name
        // (`script_struct.cpp:300`): `Int x y` is one field named `x y`.
        let layout = the_layout("Int x y", 8).expect("the definition loads");
        assert_eq!(layout.fields.len(), 1);
        assert_eq!(layout.fields[0].name, "x y");
        assert_eq!(layout.size, 4);
    }

    #[test]
    fn a_bit_field_of_a_pointer_is_taken_unless_the_declaration_carries_a_star() {
        // Measured on the binaries of the v1-H and of the v2-H: a bit field is
        // taken on a type that is a pointer by its name, and refused with
        // `Invalid structure definition.` when the declaration of the field
        // itself carries a `*`.
        assert!(the_type_of("Ptr p:3", 8, &mut |_, _| None).is_ok());
        assert!(the_type_of("LPTSTR p:3", 8, &mut |_, _| None).is_ok());
        assert!(the_type_of("PSTR p:3", 8, &mut |_, _| None).is_ok());
        let message = the_type_of("*UInt p:3", 8, &mut |_, _| None).unwrap_err();
        assert_eq!(message, "Invalid structure definition.");
        let message = the_type_of("UInt *p:3", 8, &mut |_, _| None).unwrap_err();
        assert_eq!(message, "Invalid structure definition.");
        // A star in another field of the same definition refuses nothing.
        assert!(the_type_of("*UInt q, UInt p:3", 8, &mut |_, _| None).is_ok());
    }

    #[test]
    fn the_widths_of_the_table_are_the_slots_of_the_fork() {
        // `VOID` is in the slot of the machine (`util.cpp:3006`), `USAGE`
        // in the slot of two bytes (`util.cpp:2996`), and `bool` is one
        // byte before the table is asked (`script_object_bif.cpp:401`).
        assert_eq!(the_size("VOID", 8).expect("the definition loads"), 8);
        assert_eq!(the_size("VOID", 4).expect("the definition loads"), 4);
        assert_eq!(the_size("USAGE", 8).expect("the definition loads"), 2);
        assert_eq!(the_size("bool b", 8).expect("the definition loads"), 1);
        // `BOOL` is the four bytes of the table.
        assert_eq!(the_size("BOOL b", 8).expect("the definition loads"), 4);
    }

    #[test]
    fn the_encoding_is_the_one_of_the_name_of_the_type() {
        // The fork gives the encoding to the names of the list of
        // `script_struct.cpp:375` and to no other one.
        let encoding = |definition: &str| {
            the_layout(definition, 8)
                .expect("the definition loads")
                .fields[0]
                .type_
                .the_encoding()
        };
        assert_eq!(encoding("TCHAR c"), 1200);
        assert_eq!(encoding("LPTSTR s"), 1200);
        assert_eq!(encoding("CHAR c"), 0);
        assert_eq!(encoding("LPSTR s"), 0);
        assert_eq!(encoding("TBYTE c"), -1);
        assert_eq!(encoding("PSTR s"), -1);
        assert_eq!(encoding("UInt n"), -1);
        // A pointer and an array carry no encoding.
        assert_eq!(encoding("LPTSTR *s"), -1);
        assert_eq!(encoding("TCHAR c[10]"), -1);
    }

    #[test]
    fn the_size_at_an_offset_places_every_field_on_its_own() {
        // The fork places the first field at the offset and aligns every
        // field on its own (`script_object_bif.cpp:405`).
        let size = |definition: &str, offset: usize| {
            the_size_at(definition, 8, offset, &mut |_, _| None).expect("the definition loads")
        };
        assert_eq!(size("Int a,Int64 b", 4), 16);
        assert_eq!(size("Int a,Int64 b", 0), 16);
        assert_eq!(size("Char a", 3), 4);
        assert_eq!(size("Int a", 2), 8);
    }

    #[test]
    fn the_alignment_is_capped_by_the_pack_and_by_nothing_else() {
        // The fork caps the alignment by the `N:` of the definition and by
        // nothing else (`defines.h:1015`): an `Int64` is aligned to eight
        // bytes on a machine of four bytes as well.
        assert_eq!(the_size("Char a, Int64 b", 4).expect("the definition loads"), 16);
        assert_eq!(the_size("4:Char a, Int64 b", 4).expect("the definition loads"), 12);
    }
}

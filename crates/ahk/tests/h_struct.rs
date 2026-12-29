//! The instances of the `Struct` and the `sizeof` of the AHK_H: the page
//! `Struct.htm` of the two forks, example by example.
//!
//! The two gates see the two functions -- and the plain dialects do not.
//! Every script of the v1 is the one of the page, and the one of the v2 is
//! the same in the syntax of the v2. The numbers are the ones the page
//! writes; the fork's release binaries do not start on this host, so no
//! binary probe is made. A pointer is never compared with a number: the
//! scripts compare two answers with each other and print the result.
//!
//! The width of the pointer is the one of the machine the tests run on, and
//! the tests say so where it shows.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {
    fn append_file(&mut self, _path: &str, _bytes: &[u8], _mark: &[u8]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Hotkeys for Fake {}
impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for Fake {}
impl Native for Fake {}
impl Network for Fake {}
impl Pictures for Fake {}
impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for Fake {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
}
impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

fn run(source: &str, dialect: &'static dyn Dialect) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    let mut desktop = Fake;
    Some(
        Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

/// Run a script under the two gates and compare what it wrote with the
/// page: every `FileAppend` writes one line of the output. The two gates
/// write the same, except where a function of the v2 takes no address.
fn the_page_answers(v1: &str, v2: &str, of_the_v1: &[&str], of_the_v2: &[&str]) {
    for (source, dialect, expected, the) in [
        (
            v1,
            ahk::dialect::h1() as &'static dyn Dialect,
            of_the_v1,
            "v1",
        ),
        (
            v2,
            ahk::dialect::h2() as &'static dyn Dialect,
            of_the_v2,
            "v2",
        ),
    ] {
        let report =
            run(source, dialect).unwrap_or_else(|| panic!("the script of the {the} does not load"));
        assert!(report.ok, "the {the} stopped: {:?}", report.error);
        assert_eq!(report.output, expected, "the {the} wrote");
    }
}

/// Run a script under the two gates that the page says is refused: the run
/// fails, and what was written before the refusal is the expected output.
fn the_page_refuses(v1: &str, v2: &str, expected: &[&str]) {
    for (source, dialect, the) in [
        (v1, ahk::dialect::h1() as &'static dyn Dialect, "v1"),
        (v2, ahk::dialect::h2() as &'static dyn Dialect, "v2"),
    ] {
        let report =
            run(source, dialect).unwrap_or_else(|| panic!("the script of the {the} does not load"));
        assert!(
            !report.ok,
            "the {the} was not refused: it wrote {:?}",
            report.output
        );
        assert_eq!(
            report.output, expected,
            "the {the} wrote before the refusal"
        );
    }
}

#[test]
fn the_point_of_the_page_is_eight_bytes_under_both_gates() {
    the_page_answers(
        r#"
POINT := "Int x,y"
pt := Struct(POINT)
x := sizeof(POINT)
FileAppend, %x%, *
x := sizeof(pt)
FileAppend, %x%, *
x := pt.Size
FileAppend, %x%, *
"#,
        r#"
POINT := "Int x,y"
pt := Struct(POINT)
FileAppend(sizeof(POINT), "*")
FileAppend(sizeof(pt), "*")
FileAppend(pt.Size, "*")
"#,
        &["8", "8", "8"],
        &["8", "8", "8"],
    );
}

#[test]
fn the_class_of_an_instance_is_the_one_of_the_fork() {
    // Measured on the binaries of the two forks: the `__Class` of an instance
    // of a `Struct` is "Struct" in the v2-H and the empty text in the v1-H --
    // the v1 gives no class to an object.
    the_page_answers(
        r#"
s:=Struct("Int a")
FileAppend, % "[" s.__Class "]", *"#,
        r#"
s := Struct("Int a")
FileAppend("[" s.__Class "]", "*")"#,
        &["[]"],
        &["[Struct]"],
    );
}

#[test]
fn the_encoding_of_a_structure_is_the_one_of_the_fork() {
    // Measured on the binaries of the two forks: the `Encoding()` of an
    // instance whose definition names a field is 0, and the one of a bare
    // type is -1. The name of a field gives the encoding of that field, and
    // that form was measured on the v2-H alone.
    the_page_answers(
        r#"
s:=Struct("LPTSTR s, int a")
FileAppend, % s.Encoding(), *
t:=Struct("LPTSTR")
FileAppend, % t.Encoding(), *"#,
        r#"
s := Struct("LPTSTR s, int a")
FileAppend(s.Encoding(), "*")
t := Struct("LPTSTR")
FileAppend(t.Encoding(), "*")"#,
        &["0", "-1"],
        &["0", "-1"],
    );
    let source = concat!(
        "s := Struct(\"LPTSTR s, int a\")\n",
        "FileAppend(s.Encoding(\"s\") \" \" s.Encoding(\"a\"), \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1200 -1"]);
}

#[test]
fn a_field_without_a_type_is_an_uint() {
    // "key1,key2" is "UInt key1,UInt key2": the page reads `POINT:="x,y"` as two `UInt`
    the_page_answers(
        r#"
pt:=Struct("x,y")
pt.x:=10
pt.y := 20
FileAppend, % sizeof("x,y") " " NumGet(pt[],0,"UInt") " " NumGet(pt[],4,"UInt") " " (pt[] = pt.GetAddress()) " " (pt.GetAddress("y") = pt.y[""]), *"#,
        r#"
pt := Struct("x,y")
pt.x := 10
pt.y := 20
FileAppend(sizeof("x,y") " " NumGet(pt[], 0, "UInt") " " NumGet(pt[], 4, "UInt") " " (pt[] = pt.GetAddress()) " " (pt.GetAddress("y") = pt.y[""]), "*")"#,
        &["8 10 20 1 1"],
        &["8 10 20 1 1"],
    );
}

#[test]
fn the_layout_of_a_definition_drives_the_size() {
    // The alignment follows the largest item, and `4:` asks for another one; a field of the table has the width the headers give it.
    the_page_answers(
        r#"
FileAppend, % sizeof("Int a,Int64 b") " " sizeof("4:Int a, Int64 b") " " sizeof("Char a;Int b;Char c") " " sizeof("Char name[10]") " " sizeof("Ptr p"), *
FileAppend, % sizeof("HANDLE") " " sizeof("TCHAR") " " sizeof("HRESULT") " " sizeof("WORD") " " sizeof("LPTSTR") " " sizeof("__int64") " " sizeof("VOID") " " sizeof("LRESULT") " " sizeof("POINTER_32") " " sizeof("POINTER_64"), *
FileAppend, % sizeof("Char a", 3) " " sizeof("Int a", 2) " " sizeof("Int64 x", 4) " " sizeof("Int64 x", 0), *"#,
        r#"
FileAppend(sizeof("Int a,Int64 b") " " sizeof("4:Int a, Int64 b") " " sizeof("Char a;Int b;Char c") " " sizeof("Char name[10]") " " sizeof("Ptr p"), "*")
FileAppend(sizeof("HANDLE") " " sizeof("TCHAR") " " sizeof("HRESULT") " " sizeof("WORD") " " sizeof("LPTSTR") " " sizeof("__int64") " " sizeof("VOID") " " sizeof("LRESULT") " " sizeof("POINTER_32") " " sizeof("POINTER_64"), "*")
FileAppend(sizeof("Char a", 3) " " sizeof("Int a", 2) " " sizeof("Int64 x", 4) " " sizeof("Int64 x", 0), "*")"#,
        &["16 12 12 10 8", "8 2 4 2 8 8 8 8 4 8", "4 8 16 8"],
        &["16 12 12 10 8", "8 2 4 2 8 8 8 8 4 8", "4 8 16 8"],
    );
}

#[test]
fn the_widths_of_the_types_of_the_table_are_the_slots_of_the_fork() {
    // `VOID` is in the slot of the machine of the table of the fork
    // (`util.cpp:3006`), `USAGE` in the slot of two bytes (`util.cpp:2996`),
    // and `bool` is one byte before the table is asked
    // (`script_object_bif.cpp:401`): `BOOL` is the four bytes of the table.
    the_page_answers(
        r#"
FileAppend, % sizeof("VOID v") " " sizeof("bool b") " " sizeof("BOOL b") " " sizeof("USAGE u") " " sizeof("ACCESS_MASK a") " " sizeof("WPARAM w") " " sizeof("POINTER_64 p"), *"#,
        r#"
FileAppend(sizeof("VOID v") " " sizeof("bool b") " " sizeof("BOOL b") " " sizeof("USAGE u") " " sizeof("ACCESS_MASK a") " " sizeof("WPARAM w") " " sizeof("POINTER_64 p"), "*")"#,
        &["8 1 4 2 4 8 8"],
        &["8 1 4 2 4 8 8"],
    );
}

#[test]
fn the_size_at_an_offset_places_every_field_on_its_own() {
    // The fork places the first field at the offset and aligns every field
    // on its own (`script_object_bif.cpp:189`, `405`, `488`): the size of
    // `"Int a,Int64 b"` at the offset 4 is 16 and not 24. The size of an
    // instance is the size of it and the offset (`script_object_bif.cpp:185`).
    the_page_answers(
        r#"
FileAppend, % sizeof("Int a,Int64 b", 4) " " sizeof("Int a,Int64 b", 0) " " sizeof("Char a", 3), *
pt:=Struct("Int x,y")
FileAppend, % sizeof(pt) " " sizeof(pt, 4), *"#,
        r#"
FileAppend(sizeof("Int a,Int64 b", 4) " " sizeof("Int a,Int64 b", 0) " " sizeof("Char a", 3), "*")
pt := Struct("Int x,y")
FileAppend(sizeof(pt) " " sizeof(pt, 4), "*")"#,
        &["16 16 4", "8 12"],
        &["16 16 4", "8 12"],
    );
}

#[test]
fn the_encoding_of_a_pointer_and_of_an_array_is_none() {
    // The fork gives the encoding to the name of the type, and a pointer
    // or an array carries none (`script_struct.cpp:375`): `TBYTE` is not
    // one of the names that carry one either.
    the_page_answers(
        r#"
s:=Struct("TCHAR c, TCHAR d[10], LPTSTR *p, TBYTE t")
FileAppend, % s.Encoding("c") " " s.Encoding("d") " " s.Encoding("p") " " s.Encoding("t"), *"#,
        r#"
s := Struct("TCHAR c, TCHAR d[10], LPTSTR *p, TBYTE t")
FileAppend(s.Encoding("c") " " s.Encoding("d") " " s.Encoding("p") " " s.Encoding("t"), "*")"#,
        &["1200 -1 -1 -1"],
        &["1200 -1 -1 -1"],
    );
}

#[test]
fn the_signed_types_of_the_table_read_the_bit_of_the_sign() {
    // The list of the signed types of the fork has `ACCESS_MASK` and
    // `POINTER_64` in it (`script_struct.cpp:374`): the bit of the sign of
    // a bit field of one of them is read.
    the_page_answers(
        r#"
s:=Struct("ACCESS_MASK a:4, POINTER_64 p:4, UInt u:4")
s.a := 8, s.p := 8, s.u := 8
FileAppend, % s.a " " s.p " " s.u, *"#,
        r#"
s := Struct("ACCESS_MASK a:4, POINTER_64 p:4, UInt u:4")
s.a := 8
s.p := 8
s.u := 8
FileAppend(s.a " " s.p " " s.u, "*")"#,
        &["-8 -8 8"],
        &["-8 -8 8"],
    );
}

#[test]
fn the_name_of_a_field_is_the_text_that_follows_the_type() {
    // The fork takes the rest of the text after the type as one name
    // (`script_struct.cpp:300`): `Int x y` is one field named `x y`.
    the_page_answers(
        r#"
pt:=Struct("Int x y")
FileAppend, % sizeof(pt) " " pt.Offset("x y") " " pt.CountOf(), *"#,
        r#"
pt := Struct("Int x y")
FileAppend(sizeof(pt) " " pt.Offset("x y") " " pt.CountOf(), "*")"#,
        &["4 0 0"],
        &["4 0 0"],
    );
}

#[test]
fn a_bit_field_that_does_not_fill_the_unit_takes_the_bits_of_the_unit() {
    // The fork restarts the unit of the bit fields only when the bits it
    // took fill it (`script_struct.cpp:330`): `Byte a:5,b:5` is one byte
    // long, and `b` takes the bit 5 of it.
    the_page_answers(
        r#"
b:=Struct("Byte a:5,b:5")
FileAppend, % sizeof(b) " " b.Offset("b") " " b.Offset("a"), *
c:=Struct("Byte a:8,b:1")
FileAppend, % sizeof(c) " " c.Offset("b"), *"#,
        r#"
b := Struct("Byte a:5,b:5")
FileAppend(sizeof(b) " " b.Offset("b") " " b.Offset("a"), "*")
c := Struct("Byte a:8,b:1")
FileAppend(sizeof(c) " " c.Offset("b"), "*")"#,
        &["1 0 0", "2 1"],
        &["1 0 0", "2 1"],
    );
}

#[test]
fn the_reserved_properties_are_answered_by_the_brackets() {
    // "Base and __Class are properties and cannot be accessed using dot (.)
    // syntax, use MyStruct["base"] instead!": the tree answers them by the
    // brackets. The class is measured on the binaries of the two forks -- the
    // empty text in the v1-H, which gives no class to an object, and
    // "Struct" in the v2-H. The base is the empty text, and the pointer is
    // the address of the structure.
    the_page_answers(
        r#"
pt:=Struct("Int x,y")
FileAppend, % "[" pt["base"] "]" " " pt["__Class"] " " (pt["Ptr"] = pt[]), *"#,
        r#"
pt := Struct("Int x,y")
FileAppend("[" pt["base"] "]" " " pt["__Class"] " " (pt["Ptr"] = pt[]), "*")"#,
        &["[]  1"],
        &["[] Struct 1"],
    );
}

#[test]
fn a_type_alone_is_an_array_of_one() {
    // "char" is "char[1]", and `Struct("POINT")` is an array of one POINT -- the item is reached with `.1`, `[1]` or `["1"]` -- while `Struct(POINT)`, the variable, is the POINT itself.
    the_page_answers(
        r#"
POINT:="Int x,Int y"
u:=Struct("UInt")
u.1 := 10
c:=Struct("char")
c.1 := "A"
p2:=Struct("POINT")
p2.1.x := 7
pt:=Struct(POINT)
pt.x := 3
FileAppend, % pt.x " " u.1 " " u.CountOf() " " c.1 " " c.CountOf() " " p2.1.x " " p2[1].y " " p2["1"].x " " p2.CountOf() " " sizeof(p2), *"#,
        r#"
POINT := "Int x,Int y"
u := Struct("UInt")
u.1 := 10
c := Struct("char")
c.1 := "A"
p2 := Struct("POINT")
p2.1.x := 7
pt := Struct(POINT)
pt.x := 3
FileAppend(pt.x " " u.1 " " u.CountOf() " " c.1 " " c.CountOf() " " p2.1.x " " p2[1].y " " p2["1"].x " " p2.CountOf() " " sizeof(p2), "*")"#,
        &["3 10 1 A 1 7 0 7 1 8"],
        &["3 10 1 A 1 7 0 7 1 8"],
    );
}

#[test]
fn a_named_structure_is_a_field_and_takes_an_init_object() {
    // `Struct("POINT p",,{ p: { x:10, y:20 } } )` of the page: the object of the initialization is the third parameter, and the second one is left out.
    the_page_answers(
        r#"
POINT:="Int x,Int y"
pt:=Struct("POINT p",,{ p: { x:10, y:20 } } )
pt2:=Struct("x,y",,{x:100,y:200})
FileAppend, % pt.p.x " " pt.p.y " " pt2.x " " pt2.y " " sizeof(pt), *"#,
        r#"
POINT := "Int x,Int y"
pt := Struct("POINT p", , { p: { x:10, y:20 } } )
pt2 := Struct("x,y", , {x:100,y:200})
FileAppend(pt.p.x " " pt.p.y " " pt2.x " " pt2.y " " sizeof(pt), "*")"#,
        &["10 20 100 200 8"],
        &["10 20 100 200 8"],
    );
}

#[test]
fn arrays_are_reached_by_their_number() {
    // `Struct("MyArray[10]")` holds ten `a,b` structures, and the object of the initialization is written as the second parameter as well: `Struct("UInt[10]",[9,8,...])`.
    the_page_answers(
        r#"
arr:=Struct("Uint[10]")
arr.5 := 10
arr[6] := 60
MyArray:="a,b"
arr2:=Struct("MyArray[10]")
arr2.1.a:=1
arr2.2.b:=2
x:=Struct("UInt[10]",[9,8,7,6,5,4,3,2,1,0])
FileAppend, % arr.5 " " arr[6] " " arr2.1.a " " arr2.2.b " " x.1 " " x.10 " " x.CountOf() " " sizeof(arr2), *"#,
        r#"
arr := Struct("Uint[10]")
arr.5 := 10
arr[6] := 60
MyArray := "a,b"
arr2 := Struct("MyArray[10]")
arr2.1.a := 1
arr2.2.b := 2
x := Struct("UInt[10]", [9,8,7,6,5,4,3,2,1,0])
FileAppend(arr.5 " " arr[6] " " arr2.1.a " " arr2.2.b " " x.1 " " x.10 " " x.CountOf() " " sizeof(arr2), "*")"#,
        &["10 60 1 2 9 0 10 80"],
        &["10 60 1 2 9 0 10 80"],
    );
}

#[test]
fn the_memory_of_the_script_is_the_memory_of_the_struct() {
    // StructMemory: `VarSetCapacity(pointMem,8)` and `Struct("x,y",&pointMem)` of the page; the v2 gives a `Buffer`.
    the_page_answers(
        r#"
VarSetCapacity(pointMem,8)
pt:=Struct("x,y",&pointMem)
pt.x:=10
FileAppend, % (pt[] = &pointMem) " " pt.x " " NumGet(pointMem,"UInt"), *
NumPut(77, pointMem, 4, "UInt")
FileAppend, % pt.y " " pt.Offset("y"), *"#,
        r#"
pointMem := Buffer(8)
pt := Struct("x,y", pointMem)
pt.x := 10
FileAppend((pt[] = pointMem.Ptr) " " pt.x " " NumGet(pointMem, 0, "UInt"), "*")
NumPut("UInt", 77, pointMem, 4)
FileAppend(pt.y " " pt.Offset("y"), "*")"#,
        &["1 10 10", "77 4"],
        &["1 10 10", "77 4"],
    );
}

#[test]
fn clone_makes_another_structure_of_the_type() {
    // `pt1:=pt.Clone()` and `pt1[]:={x:10,y:20}` of the page: the clone is another memory.
    the_page_answers(
        r#"
pt:=Struct("x,y")
pt1:=pt.Clone()
pt1[]:={x:10,y:20}
FileAppend, % pt1.x "-" pt1.y " " pt.x " " (pt1[] != pt[]) " " pt1.CountOf() " " pt1.Size(), *"#,
        r#"
pt := Struct("x,y")
pt1 := pt.Clone()
pt1[] := {x:10,y:20}
FileAppend(pt1.x "-" pt1.y " " pt.x " " (pt1[] != pt[]) " " pt1.CountOf() " " pt1.Size(), "*")"#,
        &["10-20 0 1 0 8"],
        &["10-20 0 1 0 8"],
    );
}

#[test]
fn countof_answers_the_size_of_the_definition() {
    // `Struct("UInt[10]").CountOf()` is 10, `Struct("UInt x[2],UInt y[2]").CountOf("x")` is 2, and `pt.a.CountOf()` is still 2 after `pt.SetCapacity(16)`: "a structure object can be resized, so you can even create array of a structure by increasing allocated memory".
    the_page_answers(
        r#"
uint:=Struct("UInt[10]")
pt:=Struct("UInt x[2],UInt y[2]")
pt2:=Struct("Uint a[2]")
pt2.SetCapacity(16)
pt2.2.a[1] := 9
FileAppend, % uint.CountOf() " " pt.CountOf("x") " " pt2.a.CountOf() " " pt2.a.CountOf() " " pt2.Size() " " pt2.2.a[1] " " pt2[2].a[1] " " pt2[1].a[2] " " pt2.CountOf(), *"#,
        r#"
uint := Struct("UInt[10]")
pt := Struct("UInt x[2],UInt y[2]")
pt2 := Struct("Uint a[2]")
pt2.SetCapacity(16)
pt2.2.a[1] := 9
FileAppend(uint.CountOf() " " pt.CountOf("x") " " pt2.a.CountOf() " " pt2.a.CountOf() " " pt2.Size() " " pt2.2.a[1] " " pt2[2].a[1] " " pt2[1].a[2] " " pt2.CountOf(), "*")"#,
        &["10 2 2 2 8 9 9 0 0"],
        &["10 2 2 2 8 9 9 0 0"],
    );
}

#[test]
fn encoding_answers_the_encoding_of_a_field() {
    // `str1:=Struct("LPSTR name")` and `str2:=Struct("LPTSTR name")`: 0 for CP0 and 1200 for UTF-16, and -1 for a field that is not one of the string types. Measured on the binaries of the two forks, the `Encoding()` of the structure itself -- with no field named -- is 0.
    the_page_answers(
        r#"
str1:=Struct("LPSTR name")
str2:=Struct("LPTSTR name")
pt:=Struct("UInt x")
FileAppend, % str1.Encoding("name") " != " str2.Encoding("name") " " pt.Encoding("x") " " pt.Encoding() " " str2.name.Encoding(), *"#,
        r#"
str1 := Struct("LPSTR name")
str2 := Struct("LPTSTR name")
pt := Struct("UInt x")
FileAppend(str1.Encoding("name") " != " str2.Encoding("name") " " pt.Encoding("x") " " pt.Encoding() " " str2.name.Encoding(), "*")"#,
        &["0 != 1200 -1 0 1200"],
        &["0 != 1200 -1 0 1200"],
    );
}

#[test]
fn getaddress_answers_the_address_of_the_structure_and_of_a_field() {
    // `pt.GetAddress() " = " pt[]` and `pt.GetAddress("y") " = " pt.y[""]` of the page: the empty key is the address.
    the_page_answers(
        r#"
pt:=Struct("x,y")
FileAppend, % (pt.GetAddress() = pt[]) " " (pt.GetAddress("y") = pt.y[""]) " " (pt.y[""] - pt[] = pt.Offset("y")), *"#,
        r#"
pt := Struct("x,y")
FileAppend((pt.GetAddress() = pt[]) " " (pt.GetAddress("y") = pt.y[""]) " " (pt.y[""] - pt[] = pt.Offset("y")), "*")"#,
        &["1 1 1"],
        &["1 1 1"],
    );
}

#[test]
fn getcapacity_answers_the_room_of_a_pointer() {
    // The pointer does not change when the memory is only reduced, and the capacity is the size of the text and its terminator: "pointer did not change since memory was only reduced" and "allocated size changed".
    the_page_answers(
        r#"
str:=Struct("LPTSTR name")
str.SetCapacity("name",2000)
previous_pointer := str.GetPointer("name")
FileAppend, % str.GetCapacity("name"), *
str.name:="AutoHotkey"
FileAppend, % str.GetCapacity("name") " " (previous_pointer = str.GetPointer("name")) " " str.name " " str.name.GetCapacity(), *
str.SetCapacity("name",0)
FileAppend, % str.GetCapacity("name") " " str.name.GetCapacity(), *"#,
        r#"
str := Struct("LPTSTR name")
str.SetCapacity("name",2000)
previous_pointer := str.GetPointer("name")
FileAppend(str.GetCapacity("name"), "*")
str.name := "AutoHotkey"
FileAppend(str.GetCapacity("name") " " (previous_pointer = str.GetPointer("name")) " " str.name " " str.name.GetCapacity(), "*")
str.SetCapacity("name",0)
FileAppend(str.GetCapacity("name") " " str.name.GetCapacity(), "*")"#,
        &["2000", "22 1 AutoHotkey 22", "0 0"],
        &["2000", "22 1 AutoHotkey 22", "0 0"],
    );
}

#[test]
fn getpointer_answers_the_pointer_of_a_field() {
    // `StrGet(str.GetPointer("name"))` and `str.name["",""]`: the empty key twice reads the pointer.
    the_page_answers(
        r#"
str:=Struct("LPTSTR name",,{name:"AutoHotkey"})
FileAppend, % str.GetCapacity("name") " " StrGet(str.GetPointer("name")) " " (str.name["",""] = str.GetPointer("name")) " " StrGet(str.name["",""]), *"#,
        r#"
str := Struct("LPTSTR name", , {name:"AutoHotkey"})
FileAppend(str.GetCapacity("name") " " StrGet(str.GetPointer("name")) " " (str.name["",""] = str.GetPointer("name")) " " StrGet(str.name["",""]), "*")"#,
        &["22 AutoHotkey 1 AutoHotkey"],
        &["22 AutoHotkey 1 AutoHotkey"],
    );
}

#[test]
fn ispointer_answers_whether_a_field_is_a_pointer() {
    // `s:=Struct("UInt *a,UInt b")` and `s:=Struct("UInt*")` of the page.
    the_page_answers(
        r#"
s:=Struct("UInt *a,UInt b")
s2:=Struct("UInt*")
FileAppend, % s.IsPointer("a") " != " s.IsPointer("b") " " s2.IsPointer() " " s.IsPointer() " " s.b.IsPointer(), *"#,
        r#"
s := Struct("UInt *a,UInt b")
s2 := Struct("UInt*")
FileAppend(s.IsPointer("a") " != " s.IsPointer("b") " " s2.IsPointer() " " s.IsPointer() " " s.b.IsPointer(), "*")"#,
        &["1 != 0 1 0 0"],
        &["1 != 0 1 0 0"],
    );
}

#[test]
fn offset_and_size_answer_for_a_field_and_for_an_item() {
    // "because structure resolves pointers and arrays dynamically, offset for those will be relative to parent item": `pt.a.Offset(2)` is 8 and `pt.a.2.Offset("b")` is 4; `struct.Size("y")` is 8 on `Int64 x,y`, and `struct.Size(1)` on `Int64[2]`.
    the_page_answers(
        r#"
MyStruct:="Int a,b"
pt:=Struct("MyStruct a[2]")
FileAppend, % pt.a.Offset(2) " " pt.a.2.Offset("b") " " pt.a.Offset(1) " " pt.Offset("a"), *
st:=Struct("Int64 x,y")
st2:=Struct("Int64[2]")
FileAppend, % st.Size("y") " " st2.Size(1) " " pt.Size("a") " " pt.a.Size(2), *"#,
        r#"
MyStruct := "Int a,b"
pt := Struct("MyStruct a[2]")
FileAppend(pt.a.Offset(2) " " pt.a.2.Offset("b") " " pt.a.Offset(1) " " pt.Offset("a"), "*")
st := Struct("Int64 x,y")
st2 := Struct("Int64[2]")
FileAppend(st.Size("y") " " st2.Size(1) " " pt.Size("a") " " pt.a.Size(2), "*")"#,
        // Measured live on AHK_H v1.1.37.02-H (`h-v1`) and v2.0-beta.1 (`h-v2`):
        // `pt.Size("a")` returns the element size (8) for `MyStruct a[2]`.
        &["8 4 0 0", "8 8 8 8"],
        &["8 4 0 0", "8 8 8 8"],
    );
}

#[test]
fn a_text_pointer_holds_the_text_that_is_written_to_it() {
    // `s:=Struct("LPTSTR str")`, `s.str:="Hello World!"` and `StrGet(s.str["",""])` of the page; the memory is made for the text: "For strings memory will be initialized automatically before."
    the_page_answers(
        r#"
s:=Struct("LPTSTR str")
s.str:="Hello World!"
FileAppend, % StrGet(s.str["",""]) " " s.GetCapacity("str") " " s.str " " s.Size("str") " " sizeof(s), *
s.SetCapacity("str",260)
StrPut("new string",s.str["",""])
FileAppend, % s.str " " s.GetCapacity("str") " " s.str.GetCapacity(), *
s.str:="AutoHotkey"
FileAppend, % s.str " " s.GetCapacity("str"), *"#,
        r#"
s := Struct("LPTSTR str")
s.str := "Hello World!"
FileAppend(StrGet(s.str["",""]) " " s.GetCapacity("str") " " s.str " " s.Size("str") " " sizeof(s), "*")
s.SetCapacity("str",260)
s.str := "new string"
FileAppend(s.str " " s.GetCapacity("str") " " s.str.GetCapacity(), "*")
s.str := "AutoHotkey"
FileAppend(s.str " " s.GetCapacity("str"), "*")"#,
        &[
            "Hello World! 26 Hello World! 8 8",
            "new string 260 260",
            "AutoHotkey 22",
        ],
        &[
            "Hello World! 26 Hello World! 8 8",
            "new string 22 22",
            "AutoHotkey 22",
        ],
    );
}

#[test]
fn a_pointer_is_read_as_what_it_points_at() {
    // The three examples of the page: `*_POINT` -- `pt.SetCapacity(1,A_PtrSize),pt.SetCapacity(2,A_PtrSize)` makes room for two pointers --, `*UInt` and `**UInt`, and then `s[]:=[[[50,60],[70,80]]]`.
    the_page_answers(
        r#"
_POINT:="x,y"
pt:=Struct("*_POINT")
pt.SetCapacity(1,A_PtrSize),pt.SetCapacity(2,A_PtrSize)
pt.1.SetCapacity(1,8),pt.2.SetCapacity(1,8)
pt.1.1.x:=100, pt.2.1.x:=200
FileAppend, % pt.1.1.x " / " pt.2.1.x " " pt.CountOf() " " pt.IsPointer(1) " " pt.GetCapacity(1), *
int:=Struct("*UInt")
int.SetCapacity(1,4)
int.1.SetCapacity(1,4)
int.1.1:=100
FileAppend, % int.1.1 " " int.1.CountOf(), *
s:=Struct("**UInt")
s.SetCapacity(1,8)
s.1.SetCapacity(1,8),s.1.SetCapacity(2,8)
s.1.1.SetCapacity(1,8),s.1.2.SetCapacity(1,8)
s.1.1.1:=10, s.1.1.2:=20, s.1.2.1:=30, s.1.2.2:=40
FileAppend, % s.1.1.1 s.1.1.2 s.1.2.1 s.1.2.2, *
s[]:=[[[50,60],[70,80]]]
FileAppend, % s.1.1.1 s.1.1.2 s.1.2.1 s.1.2.2 " " s.1.CountOf() " " s[1].IsPointer() " " s.1.IsPointer() " " s.1.1.IsPointer() " " s[1][1].IsPointer(), *"#,
        r#"
_POINT := "x,y"
pt := Struct("*_POINT")
pt.SetCapacity(1,A_PtrSize)
pt.SetCapacity(2,A_PtrSize)
pt.1.SetCapacity(1,8)
pt.2.SetCapacity(1,8)
pt.1.1.x := 100
pt.2.1.x := 200
FileAppend(pt.1.1.x " / " pt.2.1.x " " pt.CountOf() " " pt.IsPointer(1) " " pt.GetCapacity(1), "*")
int := Struct("*UInt")
int.SetCapacity(1,4)
int.1.SetCapacity(1,4)
int.1.1 := 100
FileAppend(int.1.1 " " int.1.CountOf(), "*")
s := Struct("**UInt")
s.SetCapacity(1,8)
s.1.SetCapacity(1,8)
s.1.SetCapacity(2,8)
s.1.1.SetCapacity(1,8)
s.1.2.SetCapacity(1,8)
s.1.1.1 := 10
s.1.1.2 := 20
s.1.2.1 := 30
s.1.2.2 := 40
FileAppend(s.1.1.1 s.1.1.2 s.1.2.1 s.1.2.2, "*")
s[] := [[[50,60],[70,80]]]
FileAppend(s.1.1.1 s.1.1.2 s.1.2.1 s.1.2.2 " " s.1.CountOf() " " s[1].IsPointer() " " s.1.IsPointer() " " s.1.1.IsPointer() " " s[1][1].IsPointer(), "*")"#,
        &["100 / 200 1 1 8", "100 0", "10203040", "50607080 0 1 1 1 1"],
        &["100 / 200 1 1 8", "100 0", "10203040", "50607080 0 1 1 1 1"],
    );
}

#[test]
fn a_pointer_to_a_structure_gets_the_memory_of_the_structure() {
    // `pt:=Struct("POINT *p")` and `pt.SetCapacity("p",sizeof(pt.p))` of the page: `sizeof(pt.p)` answers before the pointer has memory.
    the_page_answers(
        r#"
POINT:="Int x, Int y"
pt:=Struct("POINT *p")
FileAppend, % sizeof(pt.p) " " pt.IsPointer("p") " " pt.p.CountOf() " " (pt.p.GetCapacity() = 0), *
pt.SetCapacity("p",sizeof(pt.p))
pt.p.x:=100, pt.p.y:=200
FileAppend, % pt.p.x " " pt.p.y " " pt.GetCapacity("p") " " pt.p.x " " pt.p.CountOf() " " pt.p.Offset("y") " " pt.Size("p") " " pt.p.Size() " " pt.p.GetCapacity() " " pt.p.IsPointer() " " sizeof(pt.p), *
FileAppend, % (pt.p["",""] = pt.GetPointer("p")) " " (pt.p[] = pt.p[""]), *"#,
        r#"
POINT := "Int x, Int y"
pt := Struct("POINT *p")
FileAppend(sizeof(pt.p) " " pt.IsPointer("p") " " pt.p.CountOf() " " (pt.p.GetCapacity() = 0), "*")
pt.SetCapacity("p", sizeof(pt.p))
pt.p.x := 100
pt.p.y := 200
FileAppend(pt.p.x " " pt.p.y " " pt.GetCapacity("p") " " pt.p.x " " pt.p.CountOf() " " pt.p.Offset("y") " " pt.Size("p") " " pt.p.Size() " " pt.p.GetCapacity() " " pt.p.IsPointer() " " sizeof(pt.p), "*")
FileAppend((pt.p["",""] = pt.GetPointer("p")) " " (pt.p[] = pt.p[""]), "*")"#,
        &["8 1 0 1", "100 200 8 100 0 4 8 8 8 1 8", "1 1"],
        &["8 1 0 1", "100 200 8 100 0 4 8 8 8 1 8", "1 1"],
    );
}

#[test]
fn a_pointer_to_a_named_array_points_at_items_of_it() {
    // `MyStruct:="UInt[3]"`, `pt:=Struct("MyStruct *a")`, `pt.a.SetCapacity(1,100)` and `pt.a.1:=[100,200,300]` of the page: the first item behind the pointer is no pointer, and names the memory the pointer holds.
    the_page_answers(
        r#"
MyStruct:="UInt[3]"
pt:=Struct("MyStruct *a")
pt.a.SetCapacity(1,100)
pt.a.1:=[100,200,300]
FileAppend, % pt.a.CountOf() " " pt.a.GetCapacity() " " pt.a.1.1 pt.a.1.2 pt.a.1.3 " " pt.a.1.CountOf() " " (pt.GetPointer("a") = pt.a.GetPointer()) " " sizeof(pt.a.1), *
bits := ""
for k,v in pt.a.1
bits .= k "=" v " "
FileAppend, % bits, *"#,
        r#"
MyStruct := "UInt[3]"
pt := Struct("MyStruct *a")
pt.a.SetCapacity(1,100)
pt.a.1 := [100,200,300]
FileAppend(pt.a.CountOf() " " pt.a.GetCapacity() " " pt.a.1.1 pt.a.1.2 pt.a.1.3 " " pt.a.1.CountOf() " " (pt.GetPointer("a") = pt.a.GetPointer()) " " sizeof(pt.a.1), "*")
bits := ""
for k,v in pt.a.1
    bits .= k "=" v " "
FileAppend(bits, "*")"#,
        &["0 100 100200300 3 1 12", "1=100 2=200 3=300 "],
        &["0 100 100200300 3 1 12", "1=100 2=200 3=300 "],
    );
}

#[test]
fn the_empty_key_reads_the_pointer_and_the_address() {
    // "To access a pointer in pointer you can specify empty key multiple times, e.g. MyStruct["",""] would get the pointer at address of MyStruct"; `[""]` is the address of a field, `["",""]` the pointer it holds.
    the_page_answers(
        r#"
s:=Struct("UInt *p, UInt q")
s.p := 1234
FileAppend, % s["",""] " " (s.p[""] = s[""]) " " s.p["",""] " " (s.q[""] - s.p[""]) " " s.p.GetPointer() " " s.GetPointer("p") " " (s[""] = s.GetAddress()), *
s.p := s.q[""]
FileAppend, % (s.p["",""] = s.q[""]) " " (s.p.GetPointer() = s.q[""]) " " (s["",""] = s.q[""]), *"#,
        r#"
s := Struct("UInt *p, UInt q")
s.p := 1234
FileAppend(s["",""] " " (s.p[""] = s[""]) " " s.p["",""] " " (s.q[""] - s.p[""]) " " s.p.GetPointer() " " s.GetPointer("p") " " (s[""] = s.GetAddress()), "*")
s.p := s.q[""]
FileAppend((s.p["",""] = s.q[""]) " " (s.p.GetPointer() = s.q[""]) " " (s["",""] = s.q[""]), "*")"#,
        &["1234 1 1234 8 1234 1234 1", "1 1 1"],
        &["1234 1 1234 8 1234 1234 1", "1 1 1"],
    );
}

#[test]
fn an_array_of_structures_is_written_field_by_field_and_by_an_object() {
    // The "String Examples" of the page: `users := Struct("user[2]")` with `user:="UInt Id, LPTSTR Name"`, and `users[]:=[{id:2,name:"Struct"},{id:2,name:"Object"}]`.
    the_page_answers(
        r#"
user:="UInt Id, LPTSTR Name"
users := Struct("user[2]")
users.1.Id := 1 ,users.2.Id := 2
users.1.Name := "Admin" ,users.2.Name := "User"
FileAppend, % users.1.Id "`t" users.1.Name "`n" users.2.Id "`t" users.2.Name "`n", *
users[]:=[{id:2,name:"Struct"},{id:2,name:"Object"}]
FileAppend, % users.1.Id "`t" users.1.Name "`n" users.2.Id "`t" users.2.Name "`n", *"#,
        r#"
user := "UInt Id, LPTSTR Name"
users := Struct("user[2]")
users.1.Id := 1
users.2.Id := 2
users.1.Name := "Admin"
users.2.Name := "User"
FileAppend(users.1.Id "`t" users.1.Name "`n" users.2.Id "`t" users.2.Name "`n", "*")
users[] := [{id:2,name:"Struct"},{id:2,name:"Object"}]
FileAppend(users.1.Id "`t" users.1.Name "`n" users.2.Id "`t" users.2.Name "`n", "*")"#,
        &["1\tAdmin\n2\tUser\n", "2\tStruct\n2\tObject\n"],
        &["1\tAdmin\n2\tUser\n", "2\tStruct\n2\tObject\n"],
    );
}

#[test]
fn an_array_of_characters_holds_a_text() {
    // The "Char array" example of the page: `String:=Struct("TCHAR char[26]")`, `string["char"][A_Index]:=Chr(A_Index+64)` and `StrGet(string[],26)`.
    the_page_answers(
        r#"
String:=Struct("TCHAR char[26]")
Loop 26
string["char"][A_Index]:=Chr(A_Index+64)
shown := ""
Loop 3
shown .= String["char"][A_Index*2] " "
FileAppend, % shown, *
FileAppend, % StrGet(string[],26) "`n" String.char "`n" String["char"][26] " " String.char.CountOf(), *"#,
        r#"
chars := Struct("TCHAR char[26]")
Loop 26
    chars["char"][A_Index] := Chr(A_Index+64)
shown := ""
Loop 3
    shown .= chars["char"][A_Index*2] " "
FileAppend(shown, "*")
FileAppend(StrGet(chars[],26) "`n" IsObject(chars.char) "`n" chars["char"][26] " " chars.char.CountOf(), "*")"#,
        &[
            "B D F ",
            // Measured on AHK_H v1.1.37.02-H (`h-v1`) and v2.0-beta.1 (`h-v2`):
            // `TCHAR char[26]` is a Struct object view, so `String.char`
            // stringifies as empty text in h1 and is an object in h2.
            "ABCDEFGHIJKLMNOPQRSTUVWXYZ\n\nZ 26",
        ],
        &[
            "B D F ",
            "ABCDEFGHIJKLMNOPQRSTUVWXYZ\n1\nZ 26",
        ],
    );
}

#[test]
fn a_structure_is_enumerated_in_the_order_of_the_definition() {
    // The three enumerations of the page: a simple structure, `Struct("MyStruct[3]",,[{a:1,b:2,c:3},...])` and `Struct("Short size,LPTSTR name,MyStruct ms",,{...})`.
    the_page_answers(
        r#"
MyStruct:="a,b,c"
s:=Struct(MyStruct,,{a:1,b:2,c:3})
line := ""
for k, v in s
line .= k ": " v " "
FileAppend, % line, *
s:=Struct("MyStruct[3]",,[{a:1,b:2,c:3},{a:4,b:5,c:6},{a:7,b:8,c:9}])
line := ""
for k, v in s
for key,value in v
line .= k "." key "=" value " "
FileAppend, % line, *
s:=Struct("Short size,LPTSTR name,MyStruct ms",,{size:sizeof(MyStruct),name:"MyStruct",ms:{a:1,b:2,c:3}})
line := ""
for k, v in s
if !IsObject(v)
line .= k ": " v " | "
else
for key,value in v
line .= k "." key ": " value " "
FileAppend, % line, *
FileAppend, % sizeof(s) " " s.ms.CountOf() " " s.Size("ms"), *
line := ""
for k, v in s.ms
line .= k "=" v " "
FileAppend, % line, *"#,
        r#"
MyStruct := "a,b,c"
s := Struct(MyStruct, , {a:1,b:2,c:3})
line := ""
for k, v in s
    line .= k ": " v " "
FileAppend(line, "*")
s := Struct("MyStruct[3]", , [{a:1,b:2,c:3},{a:4,b:5,c:6},{a:7,b:8,c:9}])
line := ""
for k, v in s
    for key,value in v
        line .= k "." key "=" value " "
FileAppend(line, "*")
s := Struct("Short size,LPTSTR name,MyStruct ms", , {size:sizeof(MyStruct),name:"MyStruct",ms:{a:1,b:2,c:3}})
line := ""
for k, v in s
    if !IsObject(v)
        line .= k ": " v " | "
    else
        for key,value in v
            line .= k "." key ": " value " "
FileAppend(line, "*")
FileAppend(sizeof(s) " " s.ms.CountOf() " " s.Size("ms"), "*")
line := ""
for k, v in s.ms
    line .= k "=" v " "
FileAppend(line, "*")"#,
        &[
            "a: 1 b: 2 c: 3 ",
            "1.a=1 1.b=2 1.c=3 2.a=4 2.b=5 2.c=6 3.a=7 3.b=8 3.c=9 ",
            "size: 12 | name: MyStruct | ms.a: 1 ms.b: 2 ms.c: 3 ",
            "32 0 12",
            "a=1 b=2 c=3 ",
        ],
        &[
            "a: 1 b: 2 c: 3 ",
            "1.a=1 1.b=2 1.c=3 2.a=4 2.b=5 2.c=6 3.a=7 3.b=8 3.c=9 ",
            "size: 12 | name: MyStruct | ms.a: 1 ms.b: 2 ms.c: 3 ",
            "32 0 12",
            "a=1 b=2 c=3 ",
        ],
    );
}

#[test]
fn a_union_overlays_its_members() {
    // The "UNION AND STRUCT" of the page: `mys.int:=0xFFFFFFFF` and the `UShort` and the `Byte` read the same four bytes.
    the_page_answers(
        r#"
UnionStruct:="union { UInt int; struct { UShort x; UShort y; }; struct { Byte a; Byte b; Byte c; Byte d; }; };"
mys:=Struct(UnionStruct)
mys.int:=0xFFFFFFFF
FileAppend, % mys.int " " mys.x " " mys.y " " mys.a " " mys.b " " mys.c " " mys.d " " mys.Size() " " sizeof(UnionStruct) " " mys.CountOf(), *
mys.a:=1, mys.b:=2, mys.c:=3, mys.d:=4
FileAppend, % mys.x " " mys.y " " mys.int " " mys.Offset("int") " " mys.Offset("d"), *
line := ""
for k,v in mys
line .= k "=" v " "
FileAppend, % line, *"#,
        r#"
UnionStruct := "union { UInt int; struct { UShort x; UShort y; }; struct { Byte a; Byte b; Byte c; Byte d; }; };"
mys := Struct(UnionStruct)
mys.int := 0xFFFFFFFF
FileAppend(mys.int " " mys.x " " mys.y " " mys.a " " mys.b " " mys.c " " mys.d " " mys.Size() " " sizeof(UnionStruct) " " mys.CountOf(), "*")
mys.a := 1
mys.b := 2
mys.c := 3
mys.d := 4
FileAppend(mys.x " " mys.y " " mys.int " " mys.Offset("int") " " mys.Offset("d"), "*")
line := ""
for k,v in mys
    line .= k "=" v " "
FileAppend(line, "*")"#,
        &[
            "4294967295 65535 65535 255 255 255 255 4 4 0",
            "513 1027 67305985 0 3",
            "int=67305985 x=513 y=1027 a=1 b=2 c=3 d=4 ",
        ],
        &[
            "4294967295 65535 65535 255 255 255 255 4 4 0",
            "513 1027 67305985 0 3",
            "int=67305985 x=513 y=1027 a=1 b=2 c=3 d=4 ",
        ],
    );
}

#[test]
fn a_bit_field_holds_the_bits_of_its_unit() {
    // The "BIT FIELDS" of the page: `{ Byte int; struct { Byte a:1,...,h:1; } }` -- a block written with the braces alone overlays its members, so the bits are the bits of `int`. The v1 page keeps the marks of a continuation section around the definition on one line.
    the_page_answers(
        r#"
Bits:=Struct(" ( { Byte int; struct { Byte a:1,b:1,c:1,d:1,e:1,f:1,g:1,h:1; } } )")
Bits.int:=255
bit := (Bits.int := 5) "`t"
For k, v in Bits
If A_Index>1
bit .= v " "
FileAppend, % bit " " Bits.b " " Bits.Size() " " sizeof(Bits) " " Bits.CountOf() " " Bits.Offset("int") " " Bits.Offset("h"), *
B:=Struct("
(
{
Byte int;
struct {
Byte a:1,b:1,c:1,d:1,e:1,f:1,g:1,h:1;
}
}
)")
B.int:=165
FileAppend, % B.a B.b B.c B.d B.e B.f B.g B.h " " B.Size() " " sizeof(B), *
B.a:=0
FileAppend, % B.a " " B.int, *
B.f:=0
FileAppend, % B.f " " B.int, *
B.b:=1
FileAppend, % B.b " " B.int, *"#,
        r#"
Bits := Struct("{ Byte int; struct { Byte a:1,b:1,c:1,d:1,e:1,f:1,g:1,h:1; } }")
Bits.int := 255
bit := (Bits.int := 5) "`t"
For k, v in Bits
    If A_Index>1
        bit .= v " "
FileAppend(bit " " Bits.b " " Bits.Size() " " sizeof(Bits) " " Bits.CountOf() " " Bits.Offset("int") " " Bits.Offset("h"), "*")
B := Bits
B.int := 165
FileAppend(B.a B.b B.c B.d B.e B.f B.g B.h " " B.Size() " " sizeof(B), "*")
B.a := 0
FileAppend(B.a " " B.int, "*")
B.f := 0
FileAppend(B.f " " B.int, "*")
B.b := 1
FileAppend(B.b " " B.int, "*")"#,
        &[
            "5\t1 0 1 0 0 0 0 0  0 1 1 0 0 0",
            "10100101 1 1",
            "0 164",
            "0 132",
            "1 134",
        ],
        &[
            "5\t1 0 1 0 0 0 0 0  0 1 1 0 0 0",
            "10100101 1 1",
            "0 164",
            "0 132",
            "1 134",
        ],
    );
}

#[test]
fn the_definitions_of_the_page_lay_out_the_windows_structures() {
    // `_WIN32_FIND_DATA` and `_SYSTEMTIME` of the "Findfirstfile example", and `_PROCESSENTRY32` of the "Process32first example": the fields a structure names, the characters, and the types of the table.
    the_page_answers(
        r#"
_FILETIME := "dwLowDateTime,dwHighDateTime"
_SYSTEMTIME := "WORD wYear,WORD wMonth,WORD wDayOfWeek,WORD wDay,WORD wHour,WORD wMinute,WORD wSecond,WORD Milliseconds"
_WIN32_FIND_DATA := "dwFileAttributes,_FILETIME ftCreationTime,_FILETIME ftLastAccessTime,_FILETIME ftLastWriteTime,UInt nFileSizeHigh,nFileSizeLow,dwReserved0,dwReserved1,TCHAR cFileName[260],TCHAR cAlternateFileName[14]"
file:=Struct("_WIN32_FIND_DATA[2]")
time:=Struct(_SYSTEMTIME)
FileAppend, % sizeof(_WIN32_FIND_DATA) " " sizeof(file) " " file.CountOf() " " sizeof(_SYSTEMTIME) " " time.Offset("Milliseconds") " " file.1.Offset("cFileName") " " file.1.cFileName.CountOf() " " file.1.cFileName.Encoding() " " sizeof("_FILETIME") " " file.2.Offset("cAlternateFileName"), *
file.1.cFileName := "AutoHotkey.dll"
file.2.nFileSizeLow := 4096
FileAppend, % file.1.cFileName " " file.1.cAlternateFileName " " file.2.nFileSizeLow " " file[2].nFileSizeLow " " file.1.ftCreationTime.dwHighDateTime " " file.1.ftLastWriteTime.Offset("dwHighDateTime"), *
MAX_PATH:=260
_PROCESSENTRY32:="DWORD dwSize;DWORD cntUsage;DWORD th32ProcessID;ULONG_PTR th32DefaultHeapID;DWORD th32ModuleID;DWORD cntThreads;DWORD th32ParentProcessID;LONG pcPriClassBase;DWORD dwFlags;TCHAR szExeFile[" MAX_PATH "];"
pEntry:= Struct(_PROCESSENTRY32)
pEntry.dwSize := sizeof(_PROCESSENTRY32)
FileAppend, % pEntry.dwSize " " sizeof(_PROCESSENTRY32) " " pEntry.Offset("szExeFile") " " pEntry.szExeFile.CountOf() " " pEntry.szExeFile.Encoding() " " pEntry.Offset("th32DefaultHeapID") " " pEntry.cntUsage.IsPointer(), *"#,
        r#"
_FILETIME := "dwLowDateTime,dwHighDateTime"
_SYSTEMTIME := "WORD wYear,WORD wMonth,WORD wDayOfWeek,WORD wDay,WORD wHour,WORD wMinute,WORD wSecond,WORD Milliseconds"
_WIN32_FIND_DATA := "dwFileAttributes,_FILETIME ftCreationTime,_FILETIME ftLastAccessTime,_FILETIME ftLastWriteTime,UInt nFileSizeHigh,nFileSizeLow,dwReserved0,dwReserved1,TCHAR cFileName[260],TCHAR cAlternateFileName[14]"
found := Struct("_WIN32_FIND_DATA[2]")
time := Struct(_SYSTEMTIME)
FileAppend(sizeof(_WIN32_FIND_DATA) " " sizeof(found) " " found.CountOf() " " sizeof(_SYSTEMTIME) " " time.Offset("Milliseconds") " " found.1.Offset("cFileName") " " found.1.cFileName.CountOf() " " found.1.cFileName.Encoding() " " sizeof("_FILETIME") " " found.2.Offset("cAlternateFileName"), "*")
found.1.cFileName := "AutoHotkey.dll"
found.2.nFileSizeLow := 4096
FileAppend(IsObject(found.1.cFileName) " " IsObject(found.1.cAlternateFileName) " " found.2.nFileSizeLow " " found[2].nFileSizeLow " " found.1.ftCreationTime.dwHighDateTime " " found.1.ftLastWriteTime.Offset("dwHighDateTime"), "*")
MAX_PATH := 260
_PROCESSENTRY32 := "DWORD dwSize;DWORD cntUsage;DWORD th32ProcessID;ULONG_PTR th32DefaultHeapID;DWORD th32ModuleID;DWORD cntThreads;DWORD th32ParentProcessID;LONG pcPriClassBase;DWORD dwFlags;TCHAR szExeFile[" MAX_PATH "];"
pEntry := Struct(_PROCESSENTRY32)
pEntry.dwSize := sizeof(_PROCESSENTRY32)
FileAppend(pEntry.dwSize " " sizeof(_PROCESSENTRY32) " " pEntry.Offset("szExeFile") " " pEntry.szExeFile.CountOf() " " pEntry.szExeFile.Encoding() " " pEntry.Offset("th32DefaultHeapID") " " pEntry.cntUsage.IsPointer(), "*")"#,
        &[
            "592 1184 2 16 14 44 260 -1 8 564",
            // Measured on AHK_H v1.1.37.02-H (`h-v1`) and v2.0-beta.1 (`h-v2`):
            // `TCHAR cFileName[260]` is a Struct object view (stringifies as empty in h1, object in h2).
            "  4096 4096 0 4",
            "568 568 44 260 -1 16 0",
        ],
        &[
            "592 1184 2 16 14 44 260 -1 8 564",
            "1 1 4096 4096 0 4",
            "568 568 44 260 -1 16 0",
        ],
    );
}

#[test]
fn the_pointer_marks_belong_to_every_field() {
    // "pointer needs to be specified for each element, so "UInt *key1,key2" is equivalent to "UInt *key1,UInt key2""; a type that is not written again is the one before: "LPTSTR key1,key2".
    the_page_answers(
        r#"
s:=Struct("UInt *key1,key2, LPTSTR name1,name2")
FileAppend, % s.IsPointer("key1") " " s.IsPointer("key2") " " s.Encoding("name1") " " s.Encoding("name2") " " sizeof(s), *"#,
        r#"
s := Struct("UInt *key1,key2, LPTSTR name1,name2")
FileAppend(s.IsPointer("key1") " " s.IsPointer("key2") " " s.Encoding("name1") " " s.Encoding("name2") " " sizeof(s), "*")"#,
        &["1 0 1200 1200 32"],
        &["1 0 1200 1200 32"],
    );
}

#[test]
fn a_pointer_that_is_0_is_refused_and_not_read() {
    // The page: "before the field can be accessed we have to allocate memory to it". A field or an item holds what its definition says: what lies past it is another field.
    the_page_refuses(
        r#"
POINT:="Int x,y"
pt:=Struct("POINT *p")
FileAppend, % pt.p.x, *"#,
        r#"
POINT := "Int x,y"
pt := Struct("POINT *p")
FileAppend(pt.p.x, "*")"#,
        &[],
    );
}

#[test]
fn a_bit_field_of_a_pointer_is_taken_unless_the_declaration_carries_a_star() {
    // Measured on the binaries of the v1-H and of the v2-H: a bit field is
    // taken on a type that is a pointer by its name -- `Ptr p:3`, `LPTSTR a:3`
    // and `PSTR a:3` are structures of eight bytes -- and refused with
    // "Invalid structure definition." when the declaration of the field
    // itself carries a `*`: `*int a:3` and `int *a:3`. A `*` in another field
    // of the same definition refuses nothing.
    //
    // The read of a text pointer that is 0 is not pinned here: the fork
    // answers the empty text for `s.a` of `LPTSTR a:3` and 0 for `PSTR a:3`,
    // and this runtime refuses the read through a pointer that is 0 -- for a
    // plain `LPTSTR a` and `PSTR a` as well.
    the_page_answers(
        r#"
s:=Struct("Ptr p:3")
FileAppend, % s.Size() " " s.p, *
t:=Struct("LPTSTR a:3")
FileAppend, % t.Size(), *
u:=Struct("PSTR a:3")
FileAppend, % u.Size(), *
v:=Struct("*int p, int a:3")
FileAppend, % v.Size() " " v.a, *"#,
        r#"
s := Struct("Ptr p:3")
FileAppend(s.Size() " " s.p, "*")
t := Struct("LPTSTR a:3")
FileAppend(t.Size(), "*")
u := Struct("PSTR a:3")
FileAppend(u.Size(), "*")
v := Struct("*int p, int a:3")
FileAppend(v.Size() " " v.a, "*")"#,
        &["8 0", "8", "8", "16 0"],
        &["8 0", "8", "8", "16 0"],
    );
    for (dialect, the) in [
        (ahk::dialect::h1() as &'static dyn Dialect, "the h1"),
        (ahk::dialect::h2() as &'static dyn Dialect, "the h2"),
    ] {
        for definition in ["*int a:3", "int *a:3"] {
            let source = format!("s := Struct(\"{definition}\")\n");
            let report = run(&source, dialect).expect("the script loads");
            assert!(!report.ok, "{the} took {definition}");
            assert_eq!(
                report.error.as_deref(),
                Some("Invalid structure definition."),
                "{the}: {definition}"
            );
        }
    }
}

#[test]
fn an_item_past_the_array_of_a_field_is_refused() {
    // `s.a[3]` on `Struct("UInt a[2], UInt b, UInt c")` is not `b`: the array of a field holds the two items of its definition.
    the_page_refuses(
        r#"
s:=Struct("UInt a[2], UInt b, UInt c")
s.a[1]:=11, s.a[2]:=12, s.b:=3
FileAppend, % s.a[1] " " s.a[2] " " s.b, *
FileAppend, % s.a[3], *"#,
        r#"
s := Struct("UInt a[2], UInt b, UInt c")
s.a[1] := 11
s.a[2] := 12
s.b := 3
FileAppend(s.a[1] " " s.a[2] " " s.b, "*")
FileAppend(s.a[3], "*")"#,
        &["11 12 3"],
    );
}

#[test]
fn a_static_variable_of_a_function_names_a_definition() {
    // "We can create a structure from a static function variables outside the function or even in another function. Therefore include the name of the function and enclose variable in brackets": `Struct("MyFunc(POINT)",,{x:100,y:200})` of the page, in the function, in another one, and outside.
    the_page_answers(
        r#"
MyFunc()
AnotherFunc()
pt:=Struct("MyFunc(POINT)",,{x:100,y:200})
FileAppend, % pt.x "-" pt.y, *
MyFunc(){
static POINT:="UInt x,UInt y"
, pt:=Struct("MyFunc(POINT)",,{x:10,y:20})
FileAppend, % pt.x "-" pt.y " " sizeof("MyFunc(POINT)"), *
}
AnotherFunc(){
static pt:=Struct("MyFunc(POINT)",,{x:10,y:20})
FileAppend, % pt.x "-" pt.y, *
}"#,
        r#"
MyFunc()
AnotherFunc()
pt := Struct("MyFunc(POINT)", , {x:100,y:200})
FileAppend(pt.x "-" pt.y, "*")
MyFunc(){
    static POINT := "UInt x,UInt y"
    static pt := Struct("MyFunc(POINT)", , {x:10,y:20})
FileAppend(pt.x "-" pt.y " " sizeof("MyFunc(POINT)"), "*")
}
AnotherFunc(){
    static pt := Struct("MyFunc(POINT)", , {x:10,y:20})
FileAppend(pt.x "-" pt.y, "*")
}"#,
        &["10-20 8", "10-20", "100-200"],
        &["10-20 8", "10-20", "100-200"],
    );
}

#[test]
fn the_plain_dialects_do_not_answer_the_two_names() {
    // The parser lets a call of an unknown name through: the refusal comes
    // from the runtime, and the surface of the plain dialect has no row for
    // either name.
    for (source, dialect) in [
        (
            "x := Struct(\"Int x,y\")",
            ahk::dialect::v1() as &'static dyn Dialect,
        ),
        (
            "x := sizeof(\"Int x,y\")",
            ahk::dialect::v1() as &'static dyn Dialect,
        ),
        (
            "x := Struct(\"Int x,y\")",
            ahk::dialect::v2() as &'static dyn Dialect,
        ),
        (
            "x := sizeof(\"Int x,y\")",
            ahk::dialect::v2() as &'static dyn Dialect,
        ),
    ] {
        match run(source, dialect) {
            None => {} // the load refuses the unknown name
            Some(report) => {
                assert!(!report.ok, "{source}: the plain dialect answered the name")
            }
        }
    }
}

#[test]
fn struct_setcapacity_zero_resets_field_pointer_and_clone_preserves_nested_offset() {
    let source = concat!(
        "POINT := \"UInt x, UInt y\"\n",
        "BOX := \"UInt pad, POINT p, UInt *ptr\"\n",
        "b := Struct(BOX)\n",
        "b.p.x := 11\n",
        "b.p.y := 22\n",
        "c := b.p.Clone()\n",
        "c.x := 99\n",
        "b.SetCapacity(\"ptr\", 4)\n",
        "had_ptr := (b.GetPointer(\"ptr\") != 0)\n",
        "b.SetCapacity(\"ptr\", 0)\n",
        "cleared_ptr := (b.GetPointer(\"ptr\") = 0)\n",
        "FileAppend(c.y \",\" b.p.x \",\" had_ptr \",\" cleared_ptr, \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("h2 struct script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["22,11,1,1"]);
}

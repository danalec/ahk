//! The class types of AutoHotkey v2.
//!
//! `Map`, `Array`, `Buffer`, `File`, `Func`, `Gui`, `Menu` and `Hotkey`
//! are the classes the runtime carries. Each of them lives in its own
//! module, and this one is the registry that knows which is which.
//!
//! A class type of the runtime is not a class of the script: the script
//! cannot extend it, and its methods are the ones the runtime answers
//! for. The state of the object lives in the property table of the
//! object, and only the class module touches it.
//!
//! The ones that are shaped for Windows -- `Gui` and its parts, and
//! `Hotkey` -- are carried and answer with the reason they cannot work
//! here. The others work anywhere.
//!
//! The eleven tables of the binary are Array, Buffer, File, Func, Gui,
//! Gui.Control, Gui.ListView, Gui.Menu, Gui.StatusBar, Hotkey and Map.
//! The methods of the menu are in the table of `Gui.Menu`, and the
//! script calls the class `Menu`, so the registry answers for both.
use alloc::collections::BTreeMap;

use alloc::format;


use alloc::string::String;

use alloc::string::ToString;

use alloc::vec::Vec;


use crate::runtime::{Detail, Object, Runtime, RuntimeError, RuntimeFailure, TypeName, Value, put};
use crate::runtime::SharedCell;

pub(crate) mod array;

pub(crate) mod buffer;

pub(crate) mod clipboard;

pub(crate) mod comvalue;

pub(crate) mod enumerator;

pub(crate) mod error;

pub(crate) mod file;

pub(crate) mod func;

pub(crate) mod gui;

pub(crate) mod hotkey;

pub(crate) mod inputhook;

pub(crate) mod map;

pub(crate) mod regexmatchinfo;

pub(crate) mod thread;

pub(crate) mod keyinfo;

pub(crate) mod realthread;

pub(crate) mod varref;

pub(crate) mod timer;

pub(crate) mod script;

pub(crate) mod task;

pub(crate) mod scriptprocess;

pub(crate) mod objbyref;

pub(crate) mod json;

pub(crate) mod propref;

pub(crate) mod module;

pub(crate) mod typed;

/// The methods of the class types, with the name v2 spells them and
/// the number of the arguments they take.
///
/// The names are the ones of the binary of v2.0.19 and the numbers were
/// measured on it. The first argument of every one of them
/// is the object itself: the reference is the method, and the object is
/// one of the arguments of the call.
const METHODS: [(&str, &str, &str, i64, i64); 70] = [
    ("comobjarray", "minindex", "MinIndex", 1, 2),
    ("comobjarray", "maxindex", "MaxIndex", 1, 2),
    ("comobjarray", "clone", "Clone", 1, 1),
    ("comobjarray", "__enum", "__Enum", 1, 2),
    ("map", "set", "Set", 1, 1),
    ("map", "get", "Get", 2, 3),
    ("map", "has", "Has", 2, 2),
    ("map", "delete", "Delete", 2, 2),
    ("map", "clear", "Clear", 1, 1),
    ("map", "clone", "Clone", 1, 1),
    ("map", "__new", "__New", 1, 1),
    ("map", "__enum", "__Enum", 1, 2),
    ("array", "push", "Push", 1, 1),
    ("array", "pop", "Pop", 1, 1),
    ("array", "insertat", "InsertAt", 2, 2),
    ("array", "removeat", "RemoveAt", 2, 3),
    ("array", "delete", "Delete", 2, 2),
    ("array", "get", "Get", 2, 3),
    ("array", "has", "Has", 2, 2),
    ("array", "clone", "Clone", 1, 1),
    ("array", "__new", "__New", 1, 1),
    ("array", "__enum", "__Enum", 1, 2),
    ("buffer", "__new", "__New", 1, 3),
    ("func", "call", "Call", 1, 1),
    ("func", "isoptional", "IsOptional", 1, 1),
    ("func", "isbyref", "IsByRef", 1, 1),
    ("func", "bind", "Bind", 1, 1),
    ("closure", "call", "Call", 1, 1),
    ("closure", "isoptional", "IsOptional", 1, 1),
    ("closure", "isbyref", "IsByRef", 1, 1),
    ("closure", "bind", "Bind", 1, 1),
    ("boundfunc", "call", "Call", 1, 1),
    ("boundfunc", "bind", "Bind", 1, 1),
    // The enumerator is a function of its own kind, and the `Call` of it

    // is the turn of the enumeration. Measured on the binary of v2.0.19 on

    // The call takes no arguments at all, and two when it

    // hands out a key and a value.
    ("enumerator", "call", "Call", 1, 1),
    ("enumerator", "isoptional", "IsOptional", 1, 1),
    ("enumerator", "isbyref", "IsByRef", 1, 1),
    ("enumerator", "bind", "Bind", 1, 1),
    ("error", "__new", "__New", 1, 4),
    ("file", "read", "Read", 1, 2),
    ("file", "readline", "ReadLine", 1, 1),
    ("file", "readchar", "ReadChar", 1, 1),
    ("file", "readuchar", "ReadUChar", 1, 1),
    ("file", "readshort", "ReadShort", 1, 1),
    ("file", "readushort", "ReadUShort", 1, 1),
    ("file", "readint", "ReadInt", 1, 1),
    ("file", "readuint", "ReadUInt", 1, 1),
    ("file", "readint64", "ReadInt64", 1, 1),
    ("file", "readfloat", "ReadFloat", 1, 1),
    ("file", "readdouble", "ReadDouble", 1, 1),
    ("file", "write", "Write", 2, 2),
    ("file", "writeline", "WriteLine", 1, 2),
    ("file", "writechar", "WriteChar", 2, 2),
    ("file", "writeuchar", "WriteUChar", 2, 2),
    ("file", "writeshort", "WriteShort", 2, 2),
    ("file", "writeushort", "WriteUShort", 2, 2),
    ("file", "writeint", "WriteInt", 2, 2),
    ("file", "writeuint", "WriteUInt", 2, 2),
    ("file", "writeint64", "WriteInt64", 2, 2),
    ("file", "writefloat", "WriteFloat", 2, 2),
    ("file", "writedouble", "WriteDouble", 2, 2),
    ("file", "rawread", "RawRead", 2, 3),
    ("file", "rawwrite", "RawWrite", 2, 3),
    ("file", "seek", "Seek", 2, 3),
    ("file", "close", "Close", 1, 1),
    // The members of a match are read with the object as the first

    // argument, and `Len`, `Pos` and `Name` take the place of a group as

    // well.
    ("regexmatchinfo", "__enum", "__Enum", 1, 2),
    ("regexmatchinfo", "__get", "__Get", 3, 3),
    ("regexmatchinfo", "len", "Len", 1, 2),
    ("regexmatchinfo", "name", "Name", 2, 2),
    ("regexmatchinfo", "pos", "Pos", 1, 2),
    ("oserror", "__new", "__New", 1, 4),
];

/// The number of the arguments of the calls of the members.
///
/// Measured on the binary of v2.0.19. The numbers are the
/// ones of the call the script writes: `m.Get("a")` takes one argument,
/// and `m.Get` as a value takes two, because the object is one of the
/// arguments of that one. A number of `-1` means that the call takes any
/// number of arguments.
///
/// The methods of the base object are the ones every object has, and the
/// class of them is `object`.
const CALLS: [(&str, &str, i64, i64); 70] = [
    ("comobjarray", "minindex", 0, 1),
    ("comobjarray", "maxindex", 0, 1),
    ("comobjarray", "clone", 0, 0),
    ("comobjarray", "__enum", 0, 1),
    ("object", "ownprops", 0, 0),
    ("object", "clone", 0, 0),
    ("object", "hasownprop", 1, 1),
    ("object", "defineprop", 2, 2),
    ("object", "deleteprop", 1, 1),
    ("object", "getownpropdesc", 1, 1),
    ("object", "hasprop", 1, 1),
    ("object", "hasmethod", 0, 2),
    ("object", "getmethod", 0, 2),
    ("object", "hasbase", 1, 1),
    ("map", "set", 0, -1),
    ("map", "get", 1, 2),
    ("map", "has", 1, 1),
    ("map", "delete", 1, 1),
    ("map", "clear", 0, 0),
    ("map", "clone", 0, 0),
    ("map", "__new", 0, -1),
    ("map", "__enum", 0, 1),
    ("array", "push", 0, -1),
    ("array", "pop", 0, 0),
    ("array", "insertat", 1, -1),
    ("array", "removeat", 1, 2),
    ("array", "delete", 1, 1),
    ("array", "get", 1, 2),
    ("array", "has", 1, 1),
    ("array", "clone", 0, 0),
    ("array", "__new", 0, -1),
    ("array", "__enum", 0, 1),
    ("buffer", "__new", 0, 2),
    ("func", "isoptional", 0, -1),
    ("func", "isbyref", 0, -1),
    ("func", "bind", 0, -1),
    // The call of an enumerator takes no arguments at all, and two when

    // it hands out a key and a value. Measured on the binary of v2.0.19

    //.
    ("enumerator", "call", 0, 2),
    ("error", "__new", 0, 3),
    ("file", "read", 0, 1),
    ("file", "readline", 0, 0),
    ("file", "readchar", 0, 0),
    ("file", "readuchar", 0, 0),
    ("file", "readshort", 0, 0),
    ("file", "readushort", 0, 0),
    ("file", "readint", 0, 0),
    ("file", "readuint", 0, 0),
    ("file", "readint64", 0, 0),
    ("file", "readfloat", 0, 0),
    ("file", "readdouble", 0, 0),
    ("file", "write", 1, 1),
    ("file", "writeline", 0, 1),
    ("file", "writechar", 1, 1),
    ("file", "writeuchar", 1, 1),
    ("file", "writeshort", 1, 1),
    ("file", "writeushort", 1, 1),
    ("file", "writeint", 1, 1),
    ("file", "writeuint", 1, 1),
    ("file", "writeint64", 1, 1),
    ("file", "writefloat", 1, 1),
    ("file", "writedouble", 1, 1),
    ("file", "rawread", 1, 2),
    ("file", "rawwrite", 1, 2),
    ("file", "seek", 1, 2),
    ("file", "close", 0, 0),
    // The members of a match: the call the script writes does not pass the

    // object, and `Name` needs the place of a group.
    ("regexmatchinfo", "__enum", 0, 1),
    ("regexmatchinfo", "__get", 2, 2),
    ("regexmatchinfo", "len", 0, 1),
    ("regexmatchinfo", "name", 1, 1),
    ("regexmatchinfo", "pos", 0, 1),
    ("oserror", "__new", 0, 3),
];

/// The class types that v2 makes with a call of their own.
///
/// The arity is the number of the arguments that the constructor takes,
/// and the two names are the ones that v2 puts in the `What` and in the
/// `Extra` of the failure when the call has the wrong number of
/// arguments.
///
/// Measured on the binary of v2.0.19. A number of `-1`
/// means that the constructor takes any number of arguments: the `Array`
/// is made out of the values it is given. The classes that go through the
/// base object -- the `Class`, the `Object` and the classes of the
/// failures -- carry the name of the base in the `What`, and the `Menu`
/// carries its own.
const CONSTRUCTORS: [(&str, i64, i64, &str, &str); 18] = [
    ("array", 0, -1, "Array.Call", "Array.Prototype.__New"),
    ("buffer", 0, 2, "Buffer.Call", "Buffer.Prototype.__New"),
    ("class", 0, 0, "Object.Call", ""),
    (
        "clipboardall",
        0,
        2,
        "ClipboardAll.Call",
        "ClipboardAll.Prototype.__New",
    ),
    ("comobjarray", 2, 9, "", "ComObjArray.Call"),
    ("comobject", 1, 2, "", "ComObject.Call"),
    ("comvalue", 2, 3, "", "ComValue.Call"),
    ("comvalueref", 2, 3, "", "ComValueRef.Call"),
    ("error", 0, 3, "Object.Call", "Error.Prototype.__New"),
    ("float", 1, 1, "", "Float.Call"),
    ("gui", 0, 3, "Gui.Call", "Gui.Prototype.__New"),
    (
        "inputhook",
        0,
        3,
        "InputHook.Call",
        "InputHook.Prototype.__New",
    ),
    ("integer", 1, 1, "", "Integer.Call"),
    ("menu", 0, 0, "Menu.Call", ""),
    ("menubar", 0, 0, "MenuBar.Call", ""),
    ("number", 1, 1, "", "Number.Call"),
    ("object", 0, 0, "Object.Call", ""),
    ("string", 1, 1, "", "String.Call"),
];

/// The class types that v2 does not make.
///
/// A function is written in the script or it is one of the built-ins,
/// and a file is made by the `FileOpen` built-in. Neither of the two is
/// a class that can be made, and v2 answers "Invalid base." to both. The
/// enumerator is made out of the `__Enum` of a value, and not by a call.
///
/// Measured on the binary of v2.0.19: the `BoundFunc`,
/// the `Closure` and the `RegExMatchInfo` are classes of the dialect that
/// the runtime makes, and not a script: the call of them is refused with
/// "Invalid base." as well.
///
/// Measured on the binary of v2.0.33: the classes of the
/// controls of a window are in the same place: `Gui.Control()` is refused
/// with "Invalid base.", and the class of a control is made by the window
/// that holds it, and not by a call.
const NOT_MADE: [&str; 31] = [
    "boundfunc",
    "closure",
    "file",
    "func",
    "enumerator",
    "regexmatchinfo",
    "gui.activex",
    "gui.button",
    "gui.checkbox",
    "gui.combobox",
    "gui.control",
    "gui.custom",
    "gui.datetime",
    "gui.ddl",
    "gui.edit",
    "gui.groupbox",
    "gui.hotkey",
    "gui.link",
    "gui.list",
    "gui.listbox",
    "gui.listview",
    "gui.monthcal",
    "gui.pic",
    "gui.progress",
    "gui.radio",
    "gui.slider",
    "gui.statusbar",
    "gui.tab",
    "gui.text",
    "gui.treeview",
    "gui.updown",
];

/// The name v2 gives to the call of the base object.
///
/// The classes of the runtime that v2 does not make are called through
/// the base object, and the base of them has no such thing.
const THE_CALL_OF_THE_BASE: &str = "Object.Call";

/// The names of the `ClipboardAll` class.
///
/// The class is the buffer of the clipboard, and the binary keeps the
/// names of it outside its tables of the methods.
const THE_CLIPBOARD_ALL: [&str; 2] = ["ptr", "size"];

/// The names of the `ComValue` class.
///
/// The COM objects are a thing of Windows, and this runtime does not
/// carry them: the names of the class are here, because they are the
/// surface of v2.
const THE_COM_VALUE: [&str; 1] = ["ptr"];

/// The names of the `ComObjArray` class (`ComObjArray extends ComValue`).
const THE_COM_OBJ_ARRAY: [&str; 6] = ["__enum", "__item", "clone", "maxindex", "minindex", "ptr"];

/// The names of the `ComValueRef` class (`ComValueRef extends ComValue`).
const THE_COM_VALUE_REF: [&str; 3] = ["__item", "__value", "ptr"];

/// The names of the base object.
///
/// Measured on the binary of v2.0.19: the table of the
/// base object is the one that follows the table of the `Map`, and it
/// holds six names. The `Base` is a property of every object, and the
/// binary does not keep it in the table of the methods.
const THE_BASE_OBJECT: [&str; 7] = [
    "base",
    "clone",
    "defineprop",
    "deleteprop",
    "getownpropdesc",
    "hasownprop",
    "ownprops",
];

/// The names of the base object that the binary keeps outside its table.
///
/// Measured on the binary of v2.0.19: every object has these
/// four methods, and the table of the base object does not hold them.
const THE_BASE_OBJECT_OUTSIDE: [&str; 4] = ["getmethod", "hasbase", "hasmethod", "hasprop"];

/// The members of a class value.
///
/// Measured on the binary of v2.0.19: the class of a class
/// value is "Class", and it has the base, the prototype, the call of the
/// class and the initialiser of it.
const THE_CLASS_VALUE: [&str; 4] = ["base", "call", "prototype", "__init"];

/// The names of the methods of the base object, the way v2 spells them.
///
/// The binary spells five of them with the class in front, and the four
/// that the script asks about every day plainly.
const BASE: [(&str, &str); 10] = [
    ("ownprops", "Object.Prototype.OwnProps"),
    ("hasownprop", "Object.Prototype.HasOwnProp"),
    ("defineprop", "Object.Prototype.DefineProp"),
    ("deleteprop", "Object.Prototype.DeleteProp"),
    ("getownpropdesc", "Object.Prototype.GetOwnPropDesc"),
    ("clone", "Object.Prototype.Clone"),
    ("hasprop", "HasProp"),
    ("hasmethod", "HasMethod"),
    ("getmethod", "GetMethod"),
    ("hasbase", "HasBase"),
];

/// The names of the properties of the class types, the way v2 spells
/// them.
const PROPERTIES: [(&str, &str, &str); 32] = [
    ("map", "count", "Count"),
    ("map", "capacity", "Capacity"),
    ("map", "casesense", "CaseSense"),
    ("array", "length", "Length"),
    ("array", "capacity", "Capacity"),
    ("buffer", "size", "Size"),
    ("buffer", "ptr", "Ptr"),
    ("comobjarray", "ptr", "Ptr"),
    ("comvalue", "ptr", "Ptr"),
    ("comvalueref", "ptr", "Ptr"),
    ("comvalueref", "__value", "__Value"),
    ("func", "name", "Name"),
    ("func", "minparams", "MinParams"),
    ("func", "maxparams", "MaxParams"),
    ("func", "isbuiltin", "IsBuiltin"),
    ("func", "isvariadic", "IsVariadic"),
    // The enumerator is a function of its own kind, and it carries the

    // values of a function.
    ("enumerator", "name", "Name"),
    ("enumerator", "minparams", "MinParams"),
    ("enumerator", "maxparams", "MaxParams"),
    ("enumerator", "isbuiltin", "IsBuiltin"),
    ("enumerator", "isvariadic", "IsVariadic"),
    ("file", "pos", "Pos"),
    ("file", "length", "Length"),
    ("file", "ateof", "AtEOF"),
    ("file", "encoding", "Encoding"),
    ("file", "handle", "Handle"),
    ("error", "message", "Message"),
    ("error", "what", "What"),
    ("error", "extra", "Extra"),
    ("error", "file", "File"),
    ("error", "line", "Line"),
    ("error", "stack", "Stack"),
];

/// The properties of the class types that may not be written.
///
/// Measured on the binary of v2.0.19: the write of one of them
/// is refused with "Property is read-only.", the name of the property goes in
/// the `Extra` of the error, and the `What` is empty. The other properties
/// are written the way the class says: the capacity and the case of a map,
/// the length and the capacity of an array, the size of a buffer, the
/// properties of an error, and the place, the length and the encoding of a
/// file.
const READ_ONLY: [(&str, &[&str]); 5] = [
    ("map", &["count"]),
    ("buffer", &["ptr"]),
    (
        "func",
        &["name", "minparams", "maxparams", "isbuiltin", "isvariadic"],
    ),
    (
        "enumerator",
        &["name", "minparams", "maxparams", "isbuiltin", "isvariadic"],
    ),
    ("file", &["ateof", "handle"]),
];

/// Whether the property of a class type may not be written.
///
/// Measured on the binary of v2.0.19: the write of it is
/// refused with "Property is read-only.".
pub(crate) fn the_property_is_read_only(class: &str, name: &str) -> bool {
    let class = class.to_lowercase();

    let name = name.to_lowercase();

    READ_ONLY
        .iter()
        .any(|(owner, names)| *owner == class && names.iter().any(|property| *property == name))
}

/// The members that the prototype of a class owns.
///
/// Measured on the binary of v2.0.19: the prototype of a class
/// owns the class of the value and the members that the class declares -- the
/// methods of it and the properties of it. The names are in the order of
/// v2, and the case of them does not count.
const PROTOTYPE_MEMBERS: [(&str, &[&str]); 21] = [
    (
        "any",
        &["__Init", "Base", "GetMethod", "HasBase", "HasMethod", "HasProp"],
    ),
    (
        "comobjarray",
        &["__Enum", "__Item", "Clone", "MaxIndex", "MinIndex"],
    ),
    ("comvalue", &["Ptr"]),
    ("comvalueref", &["__Item"]),
    ("oserror", &["__New"]),
    (
        "object",
        &[
            "Clone",
            "DefineProp",
            "DeleteProp",
            "GetOwnPropDesc",
            "HasOwnProp",
            "OwnProps",
        ],
    ),
    (
        "map",
        &[
            "__Enum",
            "__Item",
            "__New",
            "Capacity",
            "CaseSense",
            "Clear",
            "Clone",
            "Count",
            "Delete",
            "Get",
            "Has",
            "Set",
        ],
    ),
    (
        "array",
        &[
            "__Enum", "__Item", "__New", "Capacity", "Clone", "Delete", "Get", "Has", "InsertAt",
            "Length", "Pop", "Push", "RemoveAt",
        ],
    ),
    ("buffer", &["__New", "Ptr", "Size"]),
    ("error", &["__New"]),
    (
        "file",
        &[
            "AtEOF",
            "Close",
            "Encoding",
            "Handle",
            "Length",
            "Pos",
            "RawRead",
            "RawWrite",
            "Read",
            "ReadChar",
            "ReadDouble",
            "ReadFloat",
            "ReadInt",
            "ReadInt64",
            "ReadLine",
            "ReadShort",
            "ReadUChar",
            "ReadUInt",
            "ReadUShort",
            "Seek",
            "Write",
            "WriteChar",
            "WriteDouble",
            "WriteFloat",
            "WriteInt",
            "WriteInt64",
            "WriteLine",
            "WriteShort",
            "WriteUChar",
            "WriteUInt",
            "WriteUShort",
        ],
    ),
    (
        "func",
        &[
            "Bind",
            "Call",
            "IsBuiltIn",
            "IsByRef",
            "IsOptional",
            "IsVariadic",
            "MaxParams",
            "MinParams",
            "Name",
        ],
    ),
    ("enumerator", &[]),
    (
        "menu",
        &[
            "Add",
            "AddStandard",
            "Check",
            "ClickCount",
            "Default",
            "Delete",
            "Disable",
            "Enable",
            "Handle",
            "Insert",
            "Rename",
            "SetColor",
            "SetIcon",
            "Show",
            "ToggleCheck",
            "ToggleEnable",
            "Uncheck",
        ],
    ),
    (
        "gui",
        &[
            "__Enum",
            "__Item",
            "__New",
            "Add",
            "AddActiveX",
            "AddButton",
            "AddCheckBox",
            "AddComboBox",
            "AddCustom",
            "AddDateTime",
            "AddDDL",
            "AddDropDownList",
            "AddEdit",
            "AddGroupBox",
            "AddHotkey",
            "AddLink",
            "AddListBox",
            "AddListView",
            "AddMonthCal",
            "AddPic",
            "AddPicture",
            "AddProgress",
            "AddRadio",
            "AddSlider",
            "AddStatusBar",
            "AddTab",
            "AddTab2",
            "AddTab3",
            "AddText",
            "AddTreeView",
            "AddUpDown",
            "BackColor",
            "Destroy",
            "Flash",
            "FocusedCtrl",
            "GetClientPos",
            "GetPos",
            "Hide",
            "Hwnd",
            "MarginX",
            "MarginY",
            "Maximize",
            "MenuBar",
            "Minimize",
            "Move",
            "Name",
            "OnEvent",
            "Opt",
            "Restore",
            "SetFont",
            "Show",
            "Submit",
            "Title",
        ],
    ),
    ("clipboardall", &["__New"]),
    (
        "inputhook",
        &[
            "__New",
            "BackspaceIsUndo",
            "CaseSensitive",
            "EndKey",
            "EndMods",
            "EndReason",
            "FindAnywhere",
            "InProgress",
            "Input",
            "KeyOpt",
            "Match",
            "MinSendLevel",
            "NotifyNonText",
            "OnChar",
            "OnEnd",
            "OnKeyDown",
            "OnKeyUp",
            "Start",
            "Stop",
            "Timeout",
            "VisibleNonText",
            "VisibleText",
            "Wait",
        ],
    ),
    (
        "regexmatchinfo",
        &[
            "__Enum", "__Get", "__Item", "Count", "Len", "Mark", "Name", "Pos",
        ],
    ),
    ("boundfunc", &[]),
    ("closure", &[]),
    ("class", &[]),
];

/// The members of the prototype of a class that are methods.
///
/// Measured on the binary of v2.0.19: the prototype of a class
/// answers `HasMethod` with the names of the methods of it. The `__Item` of a
/// class is not one of them, and the `__Class` of the value is not one
/// either.
const PROTOTYPE_METHODS: [(&str, &[&str]); 18] = [
    ("comobjarray", &["__Enum", "Clone", "MaxIndex", "MinIndex"]),
    (
        "object",
        &[
            "Clone",
            "DefineProp",
            "DeleteProp",
            "GetOwnPropDesc",
            "HasOwnProp",
            "OwnProps",
        ],
    ),
    (
        "map",
        &[
            "__Enum", "__New", "Clear", "Clone", "Delete", "Get", "Has", "Set",
        ],
    ),
    (
        "array",
        &[
            "__Enum", "__New", "Clone", "Delete", "Get", "Has", "InsertAt", "Pop", "Push",
            "RemoveAt",
        ],
    ),
    ("buffer", &["__New"]),
    ("error", &["__New"]),
    ("oserror", &["__New"]),
    (
        "file",
        &[
            "Close",
            "RawRead",
            "RawWrite",
            "Read",
            "ReadChar",
            "ReadDouble",
            "ReadFloat",
            "ReadInt",
            "ReadInt64",
            "ReadLine",
            "ReadShort",
            "ReadUChar",
            "ReadUInt",
            "ReadUShort",
            "Seek",
            "Write",
            "WriteChar",
            "WriteDouble",
            "WriteFloat",
            "WriteInt",
            "WriteInt64",
            "WriteLine",
            "WriteShort",
            "WriteUChar",
            "WriteUInt",
            "WriteUShort",
        ],
    ),
    ("func", &["Bind", "Call", "IsByRef", "IsOptional"]),
    ("enumerator", &[]),
    (
        "menu",
        &[
            "Add",
            "AddStandard",
            "Check",
            "Delete",
            "Disable",
            "Enable",
            "Insert",
            "Rename",
            "SetColor",
            "SetIcon",
            "Show",
            "ToggleCheck",
            "ToggleEnable",
            "Uncheck",
        ],
    ),
    (
        "gui",
        &[
            "__Enum",
            "__New",
            "Add",
            "AddActiveX",
            "AddButton",
            "AddCheckBox",
            "AddComboBox",
            "AddCustom",
            "AddDateTime",
            "AddDDL",
            "AddDropDownList",
            "AddEdit",
            "AddGroupBox",
            "AddHotkey",
            "AddLink",
            "AddListBox",
            "AddListView",
            "AddMonthCal",
            "AddPic",
            "AddPicture",
            "AddProgress",
            "AddRadio",
            "AddSlider",
            "AddStatusBar",
            "AddTab",
            "AddTab2",
            "AddTab3",
            "AddText",
            "AddTreeView",
            "AddUpDown",
            "Destroy",
            "Flash",
            "GetClientPos",
            "GetPos",
            "Hide",
            "Maximize",
            "Minimize",
            "Move",
            "OnEvent",
            "Opt",
            "Restore",
            "SetFont",
            "Show",
            "Submit",
        ],
    ),
    ("clipboardall", &["__New"]),
    ("inputhook", &["__New", "KeyOpt", "Start", "Stop", "Wait"]),
    ("regexmatchinfo", &["__Enum", "__Get", "Len", "Name", "Pos"]),
    ("boundfunc", &[]),
    ("closure", &[]),
    ("class", &[]),
];

/// The classes whose prototype is not a prototype.
///
/// Measured on the binary of v2.0.19: the prototype of an
/// `Any`, of a `ComObject` and of a `ComValue` is not one: it has no method
/// at all, and the refusal says 'This value of type "Prototype" has no method
/// named "OwnProps".'.
const NOT_A_PROTOTYPE: [&str; 6] = [
    "any",
    "comobject",
    "comvalue",
    "comvalueref",
    "varref",
    "propref",
];

/// The name of a method of the base object, the way v2 spells it.
///
/// The binary spells five of them with the class in front, and the four
/// that the script asks about every day plainly.
pub(crate) fn the_name_of_a_method_of_the_base_object(method: &str) -> String {
    let lower = method.to_lowercase();

    BASE.iter()
        .find(|(name, _)| *name == lower)
        .map(|(_, spelled)| spelled.to_string())
        .unwrap_or_else(|| method.to_string())
}

/// Whether the name is the name of a method of the base object.
///
/// Measured on the binary of v2.0.19: the methods of the
/// base object are the methods of every object, and they are inherited.
pub(crate) fn the_base_object_has_the_method(name: &str) -> bool {
    let name = name.to_lowercase();

    CALLS
        .iter()
        .any(|(owner, member, _, _)| *owner == "object" && *member == name)
}

/// Extra method metadata (name, min, max, is_variadic) for built-in classes not in `METHODS`
/// (`Gui`, nested `Gui.*` controls, `InputHook`, and v2.1 additions).
const EXTRA_METHODS: [(&str, &str, &str, i64, i64, bool); 68] = [
    ("gui", "add", "Add", 2, 4, false),
    ("gui", "addactivex", "AddActiveX", 1, 3, false),
    ("gui", "addbutton", "AddButton", 1, 3, false),
    ("gui", "addcheckbox", "AddCheckBox", 1, 3, false),
    ("gui", "addcombobox", "AddComboBox", 1, 3, false),
    ("gui", "addcustom", "AddCustom", 1, 3, false),
    ("gui", "adddatetime", "AddDateTime", 1, 3, false),
    ("gui", "addddl", "AddDDL", 1, 3, false),
    ("gui", "adddropdownlist", "AddDropDownList", 1, 3, false),
    ("gui", "addedit", "AddEdit", 1, 3, false),
    ("gui", "addgroupbox", "AddGroupBox", 1, 3, false),
    ("gui", "addhotkey", "AddHotkey", 1, 3, false),
    ("gui", "addlink", "AddLink", 1, 3, false),
    ("gui", "addlistbox", "AddListBox", 1, 3, false),
    ("gui", "addlistview", "AddListView", 1, 3, false),
    ("gui", "addmonthcal", "AddMonthCal", 1, 3, false),
    ("gui", "addpic", "AddPic", 1, 3, false),
    ("gui", "addpicture", "AddPicture", 1, 3, false),
    ("gui", "addprogress", "AddProgress", 1, 3, false),
    ("gui", "addradio", "AddRadio", 1, 3, false),
    ("gui", "addslider", "AddSlider", 1, 3, false),
    ("gui", "addstatusbar", "AddStatusBar", 1, 3, false),
    ("gui", "addtab", "AddTab", 1, 3, false),
    ("gui", "addtab2", "AddTab2", 1, 3, false),
    ("gui", "addtab3", "AddTab3", 1, 3, false),
    ("gui", "addtext", "AddText", 1, 3, false),
    ("gui", "addtreeview", "AddTreeView", 1, 3, false),
    ("gui", "addupdown", "AddUpDown", 1, 3, false),
    ("gui", "destroy", "Destroy", 1, 1, false),
    ("gui", "flash", "Flash", 1, 2, false),
    ("gui", "getclientpos", "GetClientPos", 1, 5, false),
    ("gui", "getpos", "GetPos", 1, 5, false),
    ("gui", "hide", "Hide", 1, 1, false),
    ("gui", "maximize", "Maximize", 1, 1, false),
    ("gui", "minimize", "Minimize", 1, 1, false),
    ("gui", "move", "Move", 1, 5, false),
    ("gui", "onevent", "OnEvent", 3, 4, false),
    ("gui", "opt", "Opt", 2, 2, false),
    ("gui", "restore", "Restore", 1, 1, false),
    ("gui", "setfont", "SetFont", 1, 3, false),
    ("gui", "show", "Show", 1, 2, false),
    ("gui", "submit", "Submit", 1, 2, false),
    ("gui", "__enum", "__Enum", 1, 2, false),
    ("gui", "__new", "__New", 1, 4, false),
    ("gui.control", "focus", "Focus", 1, 1, false),
    ("gui.control", "getpos", "GetPos", 1, 5, false),
    ("gui.control", "move", "Move", 1, 5, false),
    ("gui.control", "oncommand", "OnCommand", 3, 4, false),
    ("gui.control", "onevent", "OnEvent", 3, 4, false),
    ("gui.control", "onnotify", "OnNotify", 3, 4, false),
    ("gui.control", "opt", "Opt", 2, 2, false),
    ("gui.control", "redraw", "Redraw", 1, 1, false),
    ("gui.control", "setfont", "SetFont", 1, 3, false),
    ("gui.list", "add", "Add", 2, 2, false),
    ("gui.list", "choose", "Choose", 2, 2, false),
    ("gui.list", "delete", "Delete", 1, 2, false),
    ("gui.listview", "add", "Add", 1, 2, true),
    ("gui.listview", "delete", "Delete", 1, 2, false),
    ("gui.listview", "deletecol", "DeleteCol", 2, 2, false),
    ("gui.listview", "getcount", "GetCount", 1, 2, false),
    ("gui.listview", "getnext", "GetNext", 1, 3, false),
    ("gui.listview", "gettext", "GetText", 2, 3, false),
    ("gui.listview", "insert", "Insert", 2, 3, true),
    ("gui.listview", "insertcol", "InsertCol", 1, 4, false),
    ("gui.listview", "modify", "Modify", 2, 3, true),
    ("gui.listview", "modifycol", "ModifyCol", 1, 4, false),
    ("gui.listview", "setimagelist", "SetImageList", 2, 3, false),
    ("gui.treeview", "add", "Add", 2, 4, false),
];

const EXTRA_METHODS_2: [(&str, &str, &str, i64, i64, bool); 22] = [
    ("gui.treeview", "delete", "Delete", 1, 2, false),
    ("gui.treeview", "get", "Get", 3, 3, false),
    ("gui.treeview", "getchild", "GetChild", 2, 2, false),
    ("gui.treeview", "getcount", "GetCount", 1, 1, false),
    ("gui.treeview", "getnext", "GetNext", 1, 3, false),
    ("gui.treeview", "getparent", "GetParent", 2, 2, false),
    ("gui.treeview", "getprev", "GetPrev", 2, 2, false),
    ("gui.treeview", "getselection", "GetSelection", 1, 1, false),
    ("gui.treeview", "gettext", "GetText", 2, 2, false),
    ("gui.treeview", "modify", "Modify", 2, 4, false),
    ("gui.treeview", "setimagelist", "SetImageList", 2, 3, false),
    ("gui.statusbar", "seticon", "SetIcon", 2, 4, false),
    ("gui.statusbar", "setparts", "SetParts", 1, 1, true),
    ("gui.statusbar", "settext", "SetText", 2, 4, false),
    ("gui.datetime", "setformat", "SetFormat", 1, 2, false),
    ("gui.tab", "usetab", "UseTab", 1, 3, false),
    ("inputhook", "__new", "__New", 1, 4, false),
    ("inputhook", "keyopt", "KeyOpt", 3, 3, false),
    ("inputhook", "start", "Start", 1, 1, false),
    ("inputhook", "stop", "Stop", 1, 1, false),
    ("inputhook", "wait", "Wait", 1, 2, false),
    ("menu", "show", "Show", 1, 3, false),
];

/// Look up a single class entry in `METHODS`/`EXTRA_METHODS` (no base walk).
fn own_method_meta(
    class: &str,
    method: &str,
    v2_1: bool,
) -> Option<(&'static str, i64, i64, bool)> {
    if v2_1 {
        match (class, method) {
            ("error", "show") => return Some(("Show", 1, 3, false)),
            ("gui", "onmessage") | ("gui.control", "onmessage") => {
                return Some(("OnMessage", 3, 4, false));
            }
            ("gui.edit", "setcue") => return Some(("SetCue", 2, 3, false)),
            ("gui.combobox", "setcue") => return Some(("SetCue", 2, 2, false)),
            ("object", "__ref") | ("module", "__ref") | ("struct", "__ref") => {
                return Some(("__Ref", 2, 2, false));
            }
            ("object", "props") => return Some(("Props", 1, 1, false)),
            ("struct", "__new") => return Some(("__New", 1, 1, true)),
            _ => {}
        }
    }
    if let Some((_, _, spelled, min, max)) = METHODS
        .iter()
        .find(|(owner, name, _, _, _)| *owner == class && *name == method)
    {
        let is_variadic = CALLS
            .iter()
            .any(|(owner, name, _, max_c)| *owner == class && *name == method && *max_c < 0)
            || (matches!(class, "func" | "closure" | "boundfunc" | "enumerator")
                && matches!(method, "call" | "bind" | "isoptional" | "isbyref"));
        return Some((*spelled, *min, *max, is_variadic));
    }
    EXTRA_METHODS
        .iter()
        .chain(EXTRA_METHODS_2.iter())
        .find(|(owner, name, _, _, _, _)| *owner == class && *name == method)
        .map(|(_, _, spelled, min, max, var)| (*spelled, *min, *max, *var))
}

/// The name, parameter bounds, and variadic flag of a built-in prototype method,
/// walking runtime base classes (`Enumerator` -> `Func`, `Gui.ListBox` -> `Gui.List`, etc.).
pub(crate) fn the_method_of_in_dialect(
    class: &str,
    method: &str,
    v2_1: bool,
) -> Option<(&'static str, i64, i64, bool)> {
    let mut current = Some(class.to_lowercase());
    let method = method.to_lowercase();
    let mut depth = 0;
    while let Some(c) = current {
        if depth >= 16 {
            break;
        }
        depth += 1;
        if let Some(found) = own_method_meta(&c, &method, v2_1) {
            return Some(found);
        }
        current = if matches!(c.as_str(), "object" | "any") {
            None
        } else {
            the_base_class_of_a_class(&c).map(str::to_string)
        };
    }
    None
}

/// The name and the number of the arguments of a method of a class.
///
/// `None` means that the class type has no method of that name.
pub(crate) fn the_method_of(class: &str, method: &str) -> Option<(&'static str, i64, i64)> {
    the_method_of_in_dialect(class, method, false).map(|(s, min, max, _)| (s, min, max))
}

/// The number of the arguments of the call the script writes.
///
/// `None` means that the runtime does not know the number of the
/// arguments of that member.
pub(crate) fn the_arity_of(class: &str, method: &str) -> Option<(i64, i64)> {
    let class = class.to_lowercase();

    let method = method.to_lowercase();

    let own = CALLS
        .iter()
        .find(|(owner, name, _, _)| *owner == class && *name == method);

    let found = match own {
        Some(found) => Some(found),

        // Every object has the methods of the base object.
        None => CALLS
            .iter()
            .find(|(owner, name, _, _)| *owner == "object" && *name == method),
    };

    found.map(|(_, _, min, max)| (*min, *max))
}

/// The methods that every class has as static ones.
///
/// Measured on the binary of v2.0.19: the methods of the
/// base object are the static methods of every class -- `HasProp`,
/// `HasMethod`, `GetMethod`, `HasBase`, `OwnProps`, `HasOwnProp`,
/// `DefineProp`, `DeleteProp`, `GetOwnPropDesc` and `Clone` -- and the
/// call of the class is one of them.
pub(crate) fn the_static_methods_of_a_class() -> [&'static str; 11] {
    [
        "call",
        "clone",
        "defineprop",
        "deleteprop",
        "getmethod",
        "getownpropdesc",
        "hasbase",
        "hasmethod",
        "hasownprop",
        "hasprop",
        "ownprops",
    ]
}

/// The name of a member of a class, the way v2 names it in a failure.
///
/// A method of a class type is "Map.Prototype.Get", and a method of the
/// base object keeps the name it has: "Object.Prototype.OwnProps", or
/// "HasProp" for the four that the script asks about every day.
pub(crate) fn the_name_of(class: &str, member: &str) -> String {
    format!("{}.Prototype.{}", the_spelling_of(class), member)
}

/// The name of the method of a class, the way v2 spells it.
///
/// The methods of the base object have a name of their own, and the
/// methods of the class types are in the table of the methods.
fn the_spelling_of_the_method(class: &str, method: &str) -> String {
    let lower = method.to_lowercase();

    if let Some((_, spelled)) = BASE.iter().find(|(name, _)| *name == lower) {
        return spelled.to_string();
    }

    the_method_of(class, method)
        .map(|(spelled, _, _)| spelled.to_string())
        .unwrap_or_else(|| method.to_string())
}

/// The name of the property of a class, the way v2 spells it.
fn the_spelling_of_the_property(class: &str, property: &str) -> String {
    let lower = property.to_lowercase();

    PROPERTIES
        .iter()
        .find(|(owner, name, _)| *owner == class && *name == lower)
        .map(|(_, _, spelled)| spelled.to_string())
        .unwrap_or_else(|| property.to_string())
}

/// The members that the prototype of a class owns.
///
/// The list is empty for a class that declares no member of its own: the
/// classes of the errors other than the `Error`, and the `BoundFunc`, the
/// `Closure` and the `Class`.
///
/// The classes of the controls of a window are nested classes of the
/// class `Gui`, and the members of them are in the table of the module
/// of the windows.
pub(crate) fn the_members_of_the_prototype(class: &str) -> Vec<&'static str> {
    let lower = class.to_lowercase();

    if let Some(entry) = gui::the_nested(&lower) {
        return entry
            .methods
            .iter()
            .chain(entry.properties.iter())
            .map(|(name, _)| *name)
            .collect();
    }

    PROTOTYPE_MEMBERS
        .iter()
        .find(|(owner, _)| *owner == lower)
        .map(|(_, members)| members.to_vec())
        .unwrap_or_default()
}

/// The members that the prototype of a class owns, and the ones that it
/// inherits from its base.
///
/// Measured on the binary of v2.0.33: the classes of the
/// controls of a window are a tree, and the prototype of a class owns the
/// members of it and the ones of the classes it derives from.
pub(crate) fn the_members_of_the_prototype_and_its_base(class: &str) -> Vec<&'static str> {
    let lower = class.to_lowercase();

    if gui::the_nested(&lower).is_some() {
        return gui::the_members_with_the_base(&lower);
    }

    the_members_of_the_prototype(class)
}

/// The methods that the prototype of a class owns.
pub(crate) fn the_methods_of_the_prototype(class: &str) -> Vec<&'static str> {
    let lower = class.to_lowercase();

    if let Some(entry) = gui::the_nested(&lower) {
        return entry.methods.iter().map(|(name, _)| *name).collect();
    }

    PROTOTYPE_METHODS
        .iter()
        .find(|(owner, _)| *owner == lower)
        .map(|(_, methods)| methods.to_vec())
        .unwrap_or_default()
}

/// The methods that the prototype of a class owns, and the ones that it
/// inherits from its base.
///
/// The properties of a class are not methods of it, and the members of
/// the base object are not among them: the runtime answers for those.
pub(crate) fn the_methods_of_the_prototype_and_its_base(class: &str) -> Vec<&'static str> {
    let lower = class.to_lowercase();

    if gui::the_nested(&lower).is_some() {
        return gui::the_methods_with_the_base(&lower);
    }

    the_methods_of_the_prototype(class)
}

/// The property that the prototype of a class owns, if it owns one.
///
/// The members that are not methods are the properties of the class, and the
/// `__Item` of a class is one of them.
pub(crate) fn the_property_of_the_prototype(class: &str, property: &str) -> Option<&'static str> {
    let lower = property.to_lowercase();

    let methods = the_methods_of_the_prototype(class);

    the_members_of_the_prototype(class)
        .iter()
        .find(|member| member.to_lowercase() == lower)
        .filter(|_| !methods.iter().any(|method| method.to_lowercase() == lower))
        .copied()
}

/// Whether the prototype of a class is a prototype at all.
///
/// The `Any`, the `ComObject` and the `ComValue` have no prototype: the value
/// that stands for it has no method, and the refusal says so.
pub(crate) fn the_prototype_is_not_one(class: &str) -> bool {
    NOT_A_PROTOTYPE.contains(&class.to_lowercase().as_str())
}

/// Whether the prototype of a class derives directly from `Any` rather than
/// `Object` (so it does not inherit `Object.Prototype` methods such as
/// `DefineProp`, `HasOwnProp`, `OwnProps`, or `Clone`).
pub(crate) fn the_prototype_is_not_an_object(class: &str) -> bool {
    let lower = class.to_lowercase();
    NOT_A_PROTOTYPE.contains(&lower.as_str())
        || matches!(
            lower.as_str(),
            "primitive" | "string" | "number" | "integer" | "float"
        )
}

/// The name of a method of a class, the way v2 names it in a failure.
///
/// The methods of the base object keep the name they have, and the
/// methods of the class types carry the class in front.
fn the_full_name_of(class: &str, method: &str) -> String {
    let lower = method.to_lowercase();

    if BASE.iter().any(|(name, _)| *name == lower) {
        return the_spelling_of_the_method(class, method);
    }

    the_name_of(class, &the_spelling_of_the_method(class, method))
}

/// The failure of a member of a class, with the name of the member in
/// it.
///
/// v2 carries the name of the member in the `What` of the error. A
/// failure that carries a name of its own keeps it.
pub(crate) fn named(failure: RuntimeFailure, what: &str) -> RuntimeFailure {
    match failure {
        RuntimeFailure::Error(error) => RuntimeFailure::Detailed(
            error,
            Detail {
                what: what.to_string(),

                extra: String::new(),
            },
        ),

        RuntimeFailure::Detailed(error, mut detail) => {
            if detail.what.is_empty() {
                detail.what = what.to_string();
            }

            RuntimeFailure::Detailed(error, detail)
        }

        other => other,
    }
}

/// The failure of a member of a class, with the value that failed.
///
/// v2 carries the value the member complained about in the `Extra` of
/// the error: the key of a map, the place of an array.
pub(crate) fn the_failure_with(message: &str, extra: &str, line: u32) -> RuntimeFailure {
    RuntimeFailure::Detailed(
        RuntimeError {
            message: message.to_string(),

            line,
        },
        Detail {
            what: String::new(),

            extra: extra.to_string(),
        },
    )
}

/// The failure of a call that does not have the number of the arguments
/// the member wants.
///
/// v2 checks the number of the arguments when the script writes the
/// call, and the name of the member goes in the `Extra` of the error,
/// and nothing goes in the `What`.
pub(crate) fn the_arity_failure(
    class: &str,

    method: &str,

    message: &str,

    line: u32,
) -> RuntimeFailure {
    RuntimeFailure::Detailed(
        RuntimeError {
            message: message.to_string(),

            line,
        },
        Detail {
            what: String::new(),

            extra: the_full_name_of(class, method),
        },
    )
}

/// The failure of a call that goes through a value of a method of a
/// class type.
///
/// v2 names the method that made the call in the `What` of the error,
/// and the method that was called in the `Extra`.
pub(crate) fn the_arity_failure_of_a_method(
    class: &str,

    method: &str,

    message: &str,

    line: u32,
) -> RuntimeFailure {
    RuntimeFailure::Detailed(
        RuntimeError {
            message: message.to_string(),

            line,
        },
        Detail {
            what: the_name_of("func", "Call"),

            extra: the_full_name_of(class, method),
        },
    )
}

/// The number of the arguments that the constructor of a class type
/// takes, and the names that v2 puts in a failure of it.
///
/// `None` means that the class type is made with any number of
/// arguments, or that the runtime does not know the number.
fn the_constructor_of(class: &str) -> Option<(i64, i64, &'static str, &'static str)> {
    let class = class.to_lowercase();

    // The classes of the errors are made the way the root of them is.

    let owner = if error::is_a_class(&class) {
        "error"
    } else {
        class.as_str()
    };

    CONSTRUCTORS
        .iter()
        .find(|(name, _, _, _, _)| *name == owner)
        .map(|(_, min, max, what, extra)| (*min, *max, *what, *extra))
}

/// The failure of a class type that v2 does not make.
///
/// The call goes through the base object, and the base of the class has
/// no such thing: "Invalid base.".
fn the_failure_of_a_class_that_is_not_made(line: u32) -> RuntimeFailure {
    RuntimeFailure::Detailed(
        RuntimeError {
            message: "Invalid base.".to_string(),

            line,
        },
        Detail {
            what: THE_CALL_OF_THE_BASE.to_string(),

            extra: String::new(),
        },
    )
}

/// The failure of a constructor that has too many arguments.
///
/// v2 names the call in the `What` of the error, and the constructor in
/// the `Extra`.
fn the_arity_failure_of_a_constructor(
    what: &str,

    extra: &str,

    message: &str,

    line: u32,
) -> RuntimeFailure {
    RuntimeFailure::Detailed(
        RuntimeError {
            message: message.to_string(),

            line,
        },
        Detail {
            what: what.to_string(),

            extra: extra.to_string(),
        },
    )
}

/// The class types the runtime carries.
///
/// `Object` is the root of every class: v2 has it, and every object of
/// the tree is one.
///
/// Measured on the binary of v2.0.19: the classes of the
/// dialect are the ones that a script can read as a class, and these are
/// they. The hotkey is the one that is not a name of its own: the name
/// `Hotkey` is a function of the dialect, and the class of a hotkey is
/// the class of the object that the function makes.
pub(crate) const TYPES: [&str; 29] = [
    // The reference of a variable is a class of v2 too: measured on the

    // binary of v2.0.19, Type(VarRef) is Class and

    // IsSet(&x) then `x` is VarRef is one.
    "any",
    "array",
    "boundfunc",
    "buffer",
    "class",
    "clipboardall",
    "closure",
    "comobjarray",
    "comobject",
    "comvalue",
    "comvalueref",
    "enumerator",
    "error",
    "file",
    "float",
    "func",
    "gui",
    "hotkey",
    "inputhook",
    "integer",
    "map",
    "menu",
    "menubar",
    "number",
    "object",
    "primitive",
    "regexmatchinfo",
    "string",
    "varref",
];

/// Whether the name is a class type of the runtime.
pub(crate) fn is_type(name: &str) -> bool {
    // The name is read without a copy of it: the question is asked for every
    // call of a built-in, and the copy of the name of it is a block of the
    // heap in every one of those calls.
    is_type_of_the_key(&crate::runtime::the_borrowed_key(name))
}

/// Whether the name is a class type of the runtime, with the name in lower
/// case.
///
/// The names of the classes are looked up with a hash that is fast for the
/// short names they carry: the question is asked in every call of a built-in,
/// and a walk of the tables of the classes is a walk of forty names in every
/// one of those calls.
#[cfg(feature = "std")]
pub(crate) fn is_type_of_the_key(key: &str) -> bool {
    the_names_of_the_types().contains(key)
}

/// Whether the name is a class type of the runtime, with the name in lower
/// case.
///
/// The tree without the standard library walks the tables of the classes: the
/// hash of the names needs the standard library.
#[cfg(not(feature = "std"))]
pub(crate) fn is_type_of_the_key(key: &str) -> bool {
    TYPES.iter().any(|kind| kind.eq_ignore_ascii_case(key))
        || error::is_a_class(key)
        || gui::the_nested(key).is_some()
}

/// The names of the classes of the runtime, in lower case.
///
/// The table is built once, and it is looked up in every call of a built-in:
/// the hash of it is the fast one of the tree, the one of `fast_hash.rs`.
#[cfg(feature = "std")]
fn the_names_of_the_types(
) -> &'static std::collections::HashSet<&'static str, crate::fast_hash::FastHasherBuilder> {
    static TABLE: std::sync::OnceLock<
        std::collections::HashSet<&'static str, crate::fast_hash::FastHasherBuilder>,
    > = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut names: std::collections::HashSet<&'static str, crate::fast_hash::FastHasherBuilder> =
            std::collections::HashSet::with_hasher(crate::fast_hash::FastHasherBuilder::default());
        for name in TYPES {
            names.insert(name);
        }
        for (name, _, _) in error::CLASSES {
            names.insert(name);
        }
        for name in gui::the_names_of_the_nested() {
            names.insert(name);
        }
        names
    })
}

/// Whether the name is a class that a script can read.
///
/// Measured on the binary of v2.0.19: `x := Hotkey` is a
/// function of the dialect, and not the class of a hotkey. Every other
/// class of the runtime is a name of its own, and a script reads it as
/// the class.
///
/// Measured on the binary of v2.0.33: the classes of the
/// controls of a window are nested classes of the class `Gui`, and a
/// script reads them as classes: `Type(Gui.Control)` answers "Class".
pub fn is_a_name_of_a_class(name: &str) -> bool {
    // The name is read without a copy of it.
    (TYPES.iter().any(|kind| kind.eq_ignore_ascii_case(name))
        && !name.eq_ignore_ascii_case("hotkey"))
        || error::is_a_class(name)
        || gui::the_nested(name).is_some()
}

/// The class types the runtime carries, the way v2 spells them.
pub fn the_class_types() -> Vec<String> {
    let mut names: Vec<String> = TYPES
        .iter()
        .filter(|name| **name != "hotkey")
        .map(|name| the_spelling_of(name))
        .collect();

    for (name, spelled, _) in error::CLASSES.iter() {
        if *name != "error" {
            names.push(spelled.to_string());
        }
    }

    // The classes of the controls of a window are nested classes of the
    // class `Gui`, and the script spells them with the class in front.
    for name in gui::the_nested_names() {
        names.push(name.to_string());
    }

    names
}

/// The classes whose class value owns the call of it.
///
/// Measured on the binary of v2.0.19: the class value of
/// the `Map` owns the call and the prototype, and the class value of the
/// `Error` owns the prototype alone. The classes that a script calls are
/// the ones that own the call.
const THE_CLASSES_THAT_OWN_THE_CALL: [&str; 17] = [
    "object",
    "map",
    "array",
    "buffer",
    "menu",
    "menubar",
    "inputhook",
    "clipboardall",
    "gui",
    "number",
    "integer",
    "float",
    "string",
    "comobjarray",
    "comobject",
    "comvalue",
    "sevenzip",
];

/// Whether the class value of the class owns the call of it.
///
/// The classes of the errors are not among them, and neither are the
/// functions: a `Func` and a `BoundFunc` are made by a definition, and not
/// by a call.
pub(crate) fn the_class_owns_the_call(class: &str) -> bool {
    THE_CLASSES_THAT_OWN_THE_CALL.contains(&class.to_lowercase().as_str())
}

/// The kind of an argument of the `ComValue`.
///
/// Measured on the binary of v2.0.19: the first argument
/// is the type of the value and the third one is the flags of the
/// wrapper, and the two are numbers. The value in the middle is
/// anything.
///
/// The check of the kind comes before the reason of the machine: the
/// dialect refuses the call before it tries to make the COM object.
fn the_kind_of_a_com_value_argument(
    index: usize,

    value: Option<&Value>,

    line: u32,
) -> Option<RuntimeFailure> {
    let value = value?;

    match value {
        Value::Int(_) | Value::Float(_) => None,

        other => Some(RuntimeFailure::Detailed(
            RuntimeError {
                message: crate::runtime::requires(index, "ComValue.Call", TypeName::Number, other),

                line,
            },
            Detail {
                what: "ComValue.Call".to_string(),

                extra: other.to_text(),
            },
        )),
    }
}

/// The failure of a class that a script cannot call.
///
/// The `Any` is the type of any value, and it is not a class that can be
/// made: the call of it goes through the `Call` method of the class, and
/// a class has none. Measured on the binary of v2.0.19:
/// "This value of type "Class" has no method named "Call".". The failure
/// is of the class `MethodError`.
pub(crate) fn the_failure_of_a_class_that_cannot_be_called(rt: &Runtime, line: u32) -> RuntimeFailure {
    // The class value of the runtime, so that the refusal names the kind

    // of it: a class is a "Class".

    let value = rt
        .class_value_of("any")
        .unwrap_or_else(|| class_value("any"));

    rt.no_method(&value, "Call", line)
}

/// The class that a class of the dialect extends.
///
/// Measured on the binary of v2.0.19: the base of the
/// `Object` is the `Any`, and the base of every other class is the
/// `Object`. The `Any` is the root of the tree of the classes, and it
/// has no base.
///
/// The errors of v2 are a tree of their own, and the enumerator is a
/// function of its own kind: the two have a base of their own.
pub(crate) fn the_base_class_of_a_class(class: &str) -> Option<&'static str> {
    let class = class.to_lowercase();

    if class == "any" {
        return None;
    }

    // The classes of the controls of a window are a tree of their own:
    // the `Gui.ListBox`, the `Gui.ComboBox`, the `Gui.DDL` and the
    // `Gui.Tab` derive from the `Gui.List`, and the `Gui.List` and the
    // rest derive from the `Gui.Control`.
    //
    // Measured on the binary of v2.0.33.
    if let Some(entry) = gui::the_nested(&class) {
        return Some(entry.base);
    }

    if class == "object" || class == "primitive" {
        return Some("any");
    }

    // The primitive types of v2 are a tree of their own: the `Number` and the

    // `String` are `Primitive`, and the `Integer` and the `Float` are

    // `Number`. Measured on the binary of v2.0.19: `3 is Number` and `3 is

    // Primitive` are one, and `1.5 is Integer` is zero.

    if let Some(base) = the_base_of_the_primitive(&class) {
        return Some(base);
    }

    // The errors of v2 are a tree of their own, and the enumerator is a

    // function of its own kind: the two have a base of their own.

    if let Some(base) = the_base_of(&class) {
        return Some(base);
    }

    Some("object")
}

/// The base of a primitive type of v2.
///
/// Measured on the binary of the v2.0.19: the `Primitive` is under the
/// `Any`, the `Number` and the `String` are under the `Primitive`, and the
/// `Integer` and the `Float` are under the `Number`.
fn the_base_of_the_primitive(class: &str) -> Option<&'static str> {
    match class {
        "number" | "string" => Some("primitive"),

        "integer" | "float" => Some("number"),

        "primitive" => Some("any"),

        _ => None,
    }
}

/// The base of a primitive type of v2, for the chain of the `is`.
///
/// It is the function the runtime walks the chain with when it meets a name
/// that is not a class of the script and not a class type of the tree: the
/// `Integer` and the `Float` are under the `Number`, the `Number` and the
/// `String` under the `Primitive`, and the `Primitive` under the `Any`.
pub(crate) fn the_base_of_the_primitive_of_the_class(class: &str) -> Option<&'static str> {
    the_base_of_the_primitive(&class.to_lowercase())
}

/// The class a class type of the runtime derives from.
///
/// The errors of v2 are a tree of their own: a `PropertyError` is a
/// `MemberError` and an `UnsetError` as well, and every one of them is
/// an `Error`. The other classes of the runtime are the root of it.
pub(crate) fn the_base_of(class: &str) -> Option<&'static str> {
    // The enumerator is a function of its own kind: it derives from

    // `Func`, and the docs of v2 say so.

    if class.eq_ignore_ascii_case("enumerator") {
        return Some("func");
    }

    // Measured on the binary of v2.0.19: a `Closure` is a

    // `Func` as well -- `f() is Closure` and `f() is Func` are both one when

    // the function of `f` reads a local of the function that has it.

    if class.eq_ignore_ascii_case("closure") {
        return Some("func");
    }

    if class.eq_ignore_ascii_case("clipboardall") {
        return Some("buffer");
    }

    if class.eq_ignore_ascii_case("boundfunc") {
        return Some("func");
    }

    if class.eq_ignore_ascii_case("menubar") {
        return Some("menu");
    }

    if let Some(nested) = gui::the_nested(class)
        && nested.base != "object"
    {
        return Some(nested.base);
    }

    if class.eq_ignore_ascii_case("comobject")
        || class.eq_ignore_ascii_case("comobjarray")
        || class.eq_ignore_ascii_case("comvalueref")
    {
        return Some("comvalue");
    }

    if class.eq_ignore_ascii_case("comvalue")
        || class.eq_ignore_ascii_case("varref")
        || class.eq_ignore_ascii_case("propref")
    {
        return Some("any");
    }

    error::the_base_of(class).or_else(|| error::the_ks_base_of(class))
}

/// The value of a class type: the class itself.
///
/// The class carries its prototype, the way a class of the script does:
/// the base of an object of this type is the prototype of it.
pub(crate) fn class_value(name: &str) -> Value {
    let mut table = BTreeMap::new();

    // The name of the class is the one v2 spells: the name of the

    // runtime carries it in lower case. v2 does not show it, and the

    // tree keeps it under a key of its own.

    put(
        &mut table,
        crate::runtime::CLASS_NAME,
        Value::Text(the_spelling_of(name).into()),
    );

    put(
        &mut table,
        "prototype",
        crate::runtime::prototype_value(name),
    );

    Value::Object(SharedCell::new(Object {
        class: name.to_lowercase(),

        properties: table,
    }))
}

/// The object of a class type, with nothing in it yet.
pub(crate) fn object(class: &str) -> Value {
    Value::Object(SharedCell::new(Object {
        class: class.to_lowercase(),

        properties: BTreeMap::new(),
    }))
}

/// The object of a class type, with a property in it.
pub(crate) fn object_with(class: &str, properties: Vec<(&str, Value)>) -> Value {
    let mut table = BTreeMap::new();

    for (name, value) in properties {
        put(&mut table, name, value);
    }

    Value::Object(SharedCell::new(Object {
        class: class.to_lowercase(),

        properties: table,
    }))
}

/// The class types the runtime carries, and the name that v2 spells them
/// with.
///
/// The dialect spells some of them with more than one capital, and the
/// name of the class is the name that the dialect uses.
const THE_SPELLINGS: &[(&str, &str)] = &[
    ("boundfunc", "BoundFunc"),
    ("clipboardall", "ClipboardAll"),
    ("closure", "Closure"),
    ("comobjarray", "ComObjArray"),
    ("comobject", "ComObject"),
    ("comvalue", "ComValue"),
    ("comvalueref", "ComValueRef"),
    ("inputhook", "InputHook"),
    ("json", "JSON"),
    ("menubar", "MenuBar"),
    ("regexmatchinfo", "RegExMatchInfo"),
    ("sevenzip", "SevenZip"),
    ("varref", "VarRef"),
    // The object of the `DynaCall` of the AHK_H. The class carries the
    // mark of the hidden names: a class named `DynaCall` would turn the
    // call of the built-in into a construction.
    ("\u{1}dynacall", "DynaCall"),
];

/// The name of a class of the runtime, the way v2 spells it.
///
/// The classes of the errors have a spelling of their own: `TypeError`,
/// and not `Typeerror`.
///
/// The classes of the controls of a window are spelled with the class in
/// front: `Gui.Control`, and not `Gui.control`.
pub(crate) fn the_spelling_of(name: &str) -> String {
    if let Some(spelled) = error::the_spelling_of(name) {
        return spelled;
    }

    let lower = name.to_lowercase();

    if let Some(spelled) = gui::the_spelling_of(&lower) {
        return spelled.to_string();
    }

    if let Some((_, spelled)) = THE_SPELLINGS.iter().find(|(key, _)| *key == lower) {
        return spelled.to_string();
    }

    // The classes of the `ks` dialect are spelled the way KeySharp spells

    // them: `PropRef` and not `Propref`.

    if let Some((_, spelled)) = THE_KS_SPELLINGS.iter().find(|(key, _)| *key == lower) {
        return spelled.to_string();
    }

    let mut spelled = name.to_string();

    if let Some(first) = spelled.get_mut(0..1) {
        first.make_ascii_uppercase();
    }

    spelled
}

/// The spelling of the classes that the `ks` dialect adds.
///
/// The v2.0.19 has none of them, and a script of the v2 cannot make one,
/// so the table is only read for the objects of the `ks` dialect.
const THE_KS_SPELLINGS: &[(&str, &str)] = &[
    ("int8", "Int8"),
    ("uint8", "UInt8"),
    ("int16", "Int16"),
    ("uint16", "UInt16"),
    ("int32", "Int32"),
    ("uint32", "UInt32"),
    ("int64", "Int64"),
    ("intptr", "IntPtr"),
    ("float32", "Float32"),
    ("float64", "Float64"),
    ("struct", "Struct"),
    ("thread", "Thread"),
    ("propref", "PropRef"),
    ("timer", "Timer"),
    ("keyinfo", "KeyInfo"),
    ("realthread", "RealThread"),
    ("scriptprocess", "ScriptProcess"),
    ("argumenterror", "ArgumentError"),
    ("unsupportederror", "UnsupportedError"),
];

/// The object a class type makes.
///
/// `None` means the name is not a class type of the runtime.
pub(crate) fn construct(
    class: &str,

    arguments: &[Value],

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    // A class type that v2 does not make: the call goes through the

    // base object, and the base of the class has no such thing.

    if NOT_MADE.contains(&class.to_lowercase().as_str()) {
        return Some(Err(the_failure_of_a_class_that_is_not_made(line)));
    }

    // In v2.1 (alpha.3), `Class(BaseClass?, Name?)` constructs a new dynamic
    // class at runtime, e.g. `POINT := Class(Struct)` or `C := Class(Map)`.
    if class.eq_ignore_ascii_case("class") && rt.dialect().the_struct_keyword_is_known() {
        return Some(rt.construct_dynamic_class(arguments, line));
    }

    // The number of the arguments of the constructor is checked before

    // the object is made, and before the reason of the machine: the

    // dialect checks the number of the arguments first.

    if let Some((min, max, what, extra)) = the_constructor_of(class) {
        let count = arguments.len() as i64;

        if count < min || (max >= 0 && count > max) {
            let message = if count < min {
                "Too few parameters passed to function."
            } else {
                "Too many parameters passed to function."
            };

            return Some(Err(the_arity_failure_of_a_constructor(
                what, extra, message, line,
            )));
        }
    }

    // The `Any` is the type of any value, and it is not a class that can

    // be made.

    if class.eq_ignore_ascii_case("any") {
        return Some(Err(the_failure_of_a_class_that_cannot_be_called(rt, line)));
    }

    // The COM objects are a thing of Windows: the desktop is the one that

    // makes them, and a desktop that has no COM says what it does not

    // have. The kinds of the arguments are the dialect's, and they come

    // first.

    if class.eq_ignore_ascii_case("comvalue") {
        if let Some(failure) = the_kind_of_a_com_value_argument(1, arguments.first(), line) {
            return Some(Err(failure));
        }

        if let Some(failure) = the_kind_of_a_com_value_argument(3, arguments.get(2), line) {
            return Some(Err(failure));
        }
    }

    // The `ks` dialect makes the object of the `InputHook` even though

    // this runtime has no hook: the object carries the settings of it,

    // and the hook itself is not installed.

    // Measured on the binary of v1.1.37.02: the v1 has the
    // InputHook of its own -- the `InputHook("V L0")` of a script of the v1
    // Viewer -- and the tree answers it with the settings of the hook and
    // not with a hook of the machine.
    if class.eq_ignore_ascii_case("inputhook")
        && (rt.desktop().supports_input_hook()
            || rt
                .dialect()
                .policy()
                .runtime
                .input_hook_constructed_without_desktop)
    {
        return Some(inputhook::construct(arguments, rt, line));
    }
    if class.eq_ignore_ascii_case("inputhook") && rt.dialect().the_struct_keyword_is_known()
        && let Some(Value::Text(options)) = arguments.first()
            && let Err(message) = inputhook::parse_v2_1_options(options) {
                return Some(Err(RuntimeFailure::Error(RuntimeError { message, line })));
            }

    // The class of the value of the COM: its kind, its value and its

    // flags.

    if class.eq_ignore_ascii_case("comvalue") {
        return Some(comvalue::construct(arguments, rt, line));
    }

    if class.eq_ignore_ascii_case("comvalueref") {
        return Some(comvalue::construct_ref(arguments, rt, line));
    }

    // The class of the object of the COM: the class of the machine and

    // the interface of it.

    if class.eq_ignore_ascii_case("comobject") {
        return Some(comvalue::construct_the_object(arguments, rt, line));
    }

    if class.eq_ignore_ascii_case("comobjarray") {
        return Some(comvalue::construct_array(arguments, rt, line));
    }

    // The errors of the `ks` dialect: the `ArgumentError` and the

    // `UnsupportedError` are made the way the errors of v2 are.

    if rt.dialect().carries_the_class_of_the_extension(class) {
        if let Some(result) = error::construct_the_extension(class, arguments, rt, line) {
            return Some(result);
        }

        if class.eq_ignore_ascii_case("scriptprocess") {
            return scriptprocess::construct(class, arguments, rt, line);
        }

        if class.eq_ignore_ascii_case("script")
            && rt.dialect().carries_the_class_of_the_extension("script")
        {
            return script::construct(class, arguments, rt, line);
        }

        if class.eq_ignore_ascii_case("propref") {
            return propref::construct(class, arguments, rt, line);
        }

        if class.eq_ignore_ascii_case("sevenzip") {
            return Some(crate::h::sevenzip::construct(arguments, rt, line));
        }
    }

    // The errors of v2 are a tree of classes, and every one of them is

    // made the way the root of it is.

    if error::is_a_class(class) {
        return Some(
            error::construct(class, arguments, rt, line)
                .map_err(|failure| named(failure, &the_name_of(class, "__New"))),
        );
    }

    // The classes of the numbers and of the text are the conversions of the

    // dialect: the call of one converts its argument, and what the class

    // itself is does not change.

    if let Some(converted) = the_conversion(class, arguments, rt, line) {
        return Some(converted);
    }

    // The typed numbers of the `ks` dialect: a struct of one field, of

    // the width the class names. The v2.0.19 has none of them, and the

    // dialect is what says so.

    if rt.dialect().is_keysharp()
        && rt.dialect().carries_the_class_of_the_extension(class)
        && let Some(result) = typed::construct(class, arguments, rt, line)
    {
        return Some(result);
    }

    let made = match class.to_lowercase().as_str() {
        "array" => Some(array::construct(arguments, rt, line)),

        "buffer" => Some(buffer::construct(arguments, rt, line)),

        "clipboardall" => Some(clipboard::construct(arguments, rt, line)),

        "hotkey" => Some(hotkey::construct(arguments, rt, line)),

        "map" => Some(map::construct(arguments, rt, line)),
        "thread" if rt.dialect().carries_the_class_of_the_extension("thread") => {
            Some(thread::construct(arguments, rt, line))
        }

        "gui" | "menu" | "menubar" | "gui.menu" => Some(gui::construct(class, arguments, rt, line)),

        // The classes of the controls of a window are nested classes of
        // the class `Gui`, and the binary does not make them with a call:
        // the call of one of them is refused with "Invalid base.".
        _ if gui::the_nested(class).is_some() => {
            Some(gui::construct(class, arguments, rt, line))
        }

        _ => None,
    };

    made.map(|result| result.map_err(|failure| named(failure, &the_name_of(class, "__New"))))
}

/// The object a class of a number or of the text makes: a conversion.
///
/// Measured on the binary of v2.0.19: `Integer("0x1F")` is 31,
/// `Integer(3.9)` is 3, `Float("1.5")` is 1.5, `Number("0x10")` is 16,
/// `Number("1.5")` is 1.5 and `String(42)` is "42". The classes themselves
/// stay what they are -- `Type(Integer)` is "Class" and `Integer is Class` is
/// 1 -- and only the call of one is the conversion.
///
/// A value of the wrong kind is refused with the name of the call in the
/// `What` and the value in the `Extra`, and `String` of an object asks its
/// `ToString` method.
fn the_conversion(
    class: &str,

    arguments: &[Value],

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let what = match class.to_lowercase().as_str() {
        "integer" => "Integer.Call",

        "float" => "Float.Call",

        "number" => "Number.Call",

        "string" => "String.Call",

        _ => return None,
    };

    let value = arguments
        .first()
        .cloned()
        .unwrap_or_else(|| Value::Text("".into()));

    // The value that is not a number is refused with the kind it got, and

    // the value itself goes in the `Extra` of the failure.

    let wants_a_number = || -> Option<RuntimeFailure> {
        if crate::builtins::is_numeric_value(&value) {
            return None;
        }

        Some(RuntimeFailure::Detailed(
            RuntimeError {
                message: crate::runtime::requires(1, what, TypeName::Number, &value),

                line,
            },
            Detail {
                what: what.to_string(),

                extra: value.to_text(),
            },
        ))
    };

    match class.to_lowercase().as_str() {
        "integer" => match wants_a_number() {
            Some(failure) => Some(Err(failure)),

            None => Some(Ok(Value::Int(crate::builtins::token_to_int64(&value)))),
        },

        "float" => match wants_a_number() {
            Some(failure) => Some(Err(failure)),

            None => Some(Ok(Value::Float(crate::builtins::token_to_double(&value)))),
        },

        "number" => match wants_a_number() {
            Some(failure) => Some(Err(failure)),

            None => Some(Ok(match &value {
                Value::Int(number) => Value::Int(*number),

                Value::Float(number) => Value::Float(*number),

                // The number a text holds keeps the shape it was written

                // with: `"0x10"` is the integer 16 and `"1.5"` the float.
                Value::Text(text) if crate::builtins::text_holds_an_integer(text) => {
                    Value::Int(crate::builtins::text_to_int64(text))
                }

                Value::Text(text) => Value::Float(crate::builtins::text_to_double(text)),

                other => other.clone(),
            })),
        },

        _ => Some(the_string_conversion(&value, rt, line, what)),
    }
}

/// `String(Value)`: the text of a value.
///
/// Measured on the binary of v2.0.19: an object is asked for
/// its `ToString` method, and one that has none answers "This value of type
/// `Map` has no method named `ToString`.".
fn the_string_conversion(
    value: &Value,

    rt: &mut Runtime,

    line: u32,

    what: &str,
) -> Result<Value, RuntimeFailure> {
    match value {
        Value::Int(number) => Ok(Value::Text(number.to_string().into())),

        Value::Float(number) => Ok(Value::Text((crate::float_text::the_text_of(*number)).into())),

        Value::Text(text) => Ok(Value::Text(text.clone())),

        Value::Object(_) => {
            let arguments = Vec::new();

            match rt.call_a_method_of_an_object(value, "ToString", &arguments, line) {
                Ok(answer) => Ok(Value::Text(answer.to_text().into())),

                Err(failure) => Err(named(failure, what)),
            }
        }

        other => Err(named(
            RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "This value of type \"{}\" has no method named \"ToString\".",
                    other.the_kind()
                ),

                line,
            }),
            what,
        )),
    }
}

/// A method of a class type.
///
/// `None` means the method is not one of this class's: the runtime then
/// says the value has no such method.
pub(crate) fn call(
    class: &str,

    method: &str,

    this: &Value,

    arguments: &[Value],

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    // `__Item` is the method behind the index syntax, and a script may

    // call it by its name. The classes that have one answer it here.

    if method.eq_ignore_ascii_case("__item") {
        let key = arguments
            .first()
            .cloned()
            .unwrap_or(Value::Text("".into()));

        if let Some(result) = item(class, &key, this, rt, line) {
            return Some(result);
        }
    }

    // The `DefineDefault` of the AHK_H: the value that answers for a
    // property or an item that an object, a map or an array does not have.
    // The page says that it answers the object, and that the call with no
    // argument restores the refusal. The page names one directive for each
    // of the three classes beside it (`…ObjectValue`, `…ArrayValue`,
    // `…MapValue`); the contract carries the one of the objects, and the
    // runtime answers that one for an object alone.
    if method.eq_ignore_ascii_case("definedefault")
        && rt.dialect().carries_the_member_of_the_extension(class, method)
        && let Value::Object(object) = this
    {
        let value = arguments.first().cloned().unwrap_or(Value::Unset);
        object
            .borrow_mut()
            .put(crate::runtime::THE_DEFAULT_OF_AN_OBJECT, value);
        return Some(Ok(this.clone()));
    }

    let answer = call_once(class, method, this, arguments, rt, line);

    // The name of a method is spelled the way the script spells it, and

    // the module matches the names of the table of the binary. The

    // second try is the name in lower case.

    match answer {
        Some(result) => Some(the_failure_of_the_call(result, rt, class, method, line)),

        None => {
            let lower = crate::runtime::the_borrowed_key(method);

            if &*lower == method {
                return None;
            }

            call_once(class, &lower, this, arguments, rt, line)
                .map(|result| the_failure_of_the_call(result, rt, class, method, line))
        }
    }
}

/// The failure of a call of a member of a class.
///
/// A member that threw a value -- `rt.throw_the_value` -- answers with the
/// value that was thrown, and the `What` that the member gave to its error
/// is kept. The other failures carry the name of the member in the `What`.
fn the_failure_of_the_call(
    result: Result<Value, RuntimeFailure>,
    rt: &mut Runtime,
    class: &str,
    method: &str,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    match result {
        Ok(value) => Ok(value),
        Err(failure) => {
            if let Some(value) = rt.take_the_thrown_value() {
                let at = match &failure {
                    RuntimeFailure::Error(error)
                    | RuntimeFailure::Detailed(error, _)
                    | RuntimeFailure::Fatal(error) => error.line,
                    _ => line,
                };
                return Err(RuntimeFailure::Thrown(value, at));
            }
            Err(named(failure, &the_full_name_of(class, method)))
        }
    }
}

/// A method of a class type, with the name as it is.
/// A member of a text, the way the `ks` dialect adds them.
///
/// The `ks` dialect gives the class of the `String` two members that the
/// v2.0.19 does not have: `StartsWith` and `EndsWith`.
///
/// Measured on Keysharp.exe 0.0.0.19: the optional second `CaseSense`
/// parameter defaults to case-insensitive (`0` / `false` / `"Off"`), and
/// accepts `1` / `true` / `"On"` for case-sensitive matching.
fn the_member_of_a_text(
    method: &str,

    this: &Value,

    arguments: &[Value],

    _rt: &mut Runtime,

    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let Value::Text(text) = this else {
        return None;
    };

    let other = match arguments.first() {
        Some(value) => value.to_text(),

        None => {
            return Some(Err(RuntimeFailure::Error(RuntimeError {
                message: "Too few parameters passed to function.".to_string(),

                line,
            })));
        }
    };

    let case_sensitive = match arguments.get(1) {
        None | Some(Value::Unset | Value::Skipped) => false,
        Some(Value::Int(n)) => *n != 0,
        Some(Value::Float(f)) => *f != 0.0,
        Some(val) => {
            let s = val.to_text();
            if s.eq_ignore_ascii_case("on") || s == "1" || s.eq_ignore_ascii_case("true") {
                true
            } else if s.eq_ignore_ascii_case("off")
                || s == "0"
                || s.eq_ignore_ascii_case("false")
                || s.eq_ignore_ascii_case("locale")
                || s.is_empty()
            {
                false
            } else {
                return Some(Err(RuntimeFailure::Error(RuntimeError {
                    message: "Parameter #2 invalid.".to_string(),
                    line,
                })));
            }
        }
    };

    let answer = match method.to_lowercase().as_str() {
        "startswith" => {
            if case_sensitive {
                text.starts_with(&other)
            } else {
                text.to_lowercase().starts_with(&other.to_lowercase())
            }
        }

        "endswith" => {
            if case_sensitive {
                text.ends_with(&other)
            } else {
                text.to_lowercase().ends_with(&other.to_lowercase())
            }
        }

        _ => return None,
    };

    Some(Ok(Value::Int(if answer { 1 } else { 0 })))
}

fn call_once(
    class: &str,

    method: &str,

    this: &Value,

    arguments: &[Value],

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let class_lower = crate::runtime::the_borrowed_key(class);
    match &*class_lower {
        "array" => array::call(method, this, arguments, rt, line),

        "buffer" => buffer::call(method, this, arguments, rt, line),

        "comobjarray" => comvalue::call_array(method, this, arguments, rt, line),

        "comvalue" | "comvalueref" => comvalue::call(method, this, arguments, rt, line),

        "enumerator" => enumerator::call(method, this, arguments, rt, line),

        "error" | "memoryerror" | "oserror" | "targeterror" | "timeouterror" | "typeerror"
        | "unseterror" | "membererror" | "propertyerror" | "methoderror" | "unsetitemerror"
        | "valueerror" | "indexerror" | "zerodivisionerror" | "argumenterror"
        | "unsupportederror" => error::call(method, this, arguments, rt, line),

        "file" => file::call(method, this, arguments, rt, line),

        "func" | "closure" | "boundfunc" => func::call(method, this, arguments, rt, line),

        "hotkey" => hotkey::call(method, this, arguments, rt, line),

        "inputhook" if rt.desktop().supports_input_hook() => {
            inputhook::call(method, this, arguments, rt, line)
        }

        "map" => map::call(method, this, arguments, rt, line),

        "regexmatchinfo" => regexmatchinfo::call(method, this, arguments, rt, line),

        "thread" if rt.dialect().carries_the_class_of_the_extension("thread") => {
            thread::call(method, this, arguments, rt, line)
        }

        "scriptprocess"
            if rt
                .dialect()
                .carries_the_class_of_the_extension("scriptprocess") =>
        {
            scriptprocess::call(class, method, this, arguments, rt, line)
        }

        // The `Import` and the enumeration of a module object are the
        // extensions of KeySharp v0.0.0.19; the module answers them behind
        // the gate of the dialect, in its own module.
        "module" => module::call(class, method, this, arguments, rt, line),

        // The messaging of the scripts and the tasks of it, the
        // extensions of KeySharp v0.0.0.19.
        "script" if rt.dialect().carries_the_class_of_the_extension("script") => {
            script::call(class, method, this, arguments, rt, line)
        }

        "task" if rt.dialect().carries_the_class_of_the_extension("task") => {
            task::call(class, method, this, arguments, rt, line)
        }

        "realthread"
            if rt
                .dialect()
                .carries_the_class_of_the_extension("realthread") =>
        {
            realthread::call(class, method, this, arguments, rt, line)
        }

        // The class `JSON` of the AHK_H, behind the `--dialect=h2`: the
        // two static methods of the page are the methods of the object
        // that the name reads as.
        "json" if rt.dialect().carries_the_class_of_the_extension("json") => {
            json::call(class, method, this, arguments, rt, line)
        }

        "sevenzip" if rt.dialect().is_the_h() => {
            crate::h::sevenzip::call(method, this, arguments, rt, line)
        }

        // The methods of an instance of the `Struct` of the AHK_H: the
        // fields are read and written through the memory block of it.
        "struct" if rt.dialect().carries_the_struct_instance() => {
            crate::h::struct_object::call(method, this, arguments, rt, line)
        }

        // A method of the `DynaCall` object of the AHK_H that comes through
        // this table: the name of the method is the type of the answer of
        // the call, the way the fork reads the first parameter of a call.
        // The two paths that reach the object first -- `call_method_on` and
        // `call_a_method_of_an_object` of the runtime -- read the name
        // themselves; this is the one of a `tostring` of the object and of a
        // method reference of it.
        crate::h::dynacall::THE_CLASS if rt.dialect().carries_the_native_calls() => {
            crate::h::dynacall::call(method, this, arguments, rt, line)
        }

        // The static method of a typed class: `Struct.At` and the

        // ones beside it. The guard is the dialect's, so the v2

        // keeps refusing the name it does not have.
        _ if rt.dialect().is_keysharp()
            && rt.dialect().carries_the_class_of_the_extension(class)
            && typed::is_a_class(class) =>
        {
            typed::the_static_call(class, method, arguments, line)
        }

        // `Props` of the prototype of `Any`: every object of the v2.1
        // answers it, and the answer is the enumeration of the properties
        // the object owns and the ones its class declares.
        "object"
            if method.eq_ignore_ascii_case("props")
                && (rt.the_v2_1_mode_is_carried()
                    || rt
                        .dialect()
                        .carries_the_member_of_the_extension("object", "props")) =>
        {
            let pairs = rt.the_properties_of_a_value(this, line)?;
            Some(Ok(crate::classes::enumerator::make(
                pairs,
                crate::classes::enumerator::Alone::TheKey,
            )))
        }

        "string"
            if rt
                .dialect()
                .carries_the_member_of_the_extension("string", method) =>
        {
            the_member_of_a_text(method, this, arguments, rt, line)
        }

        // The methods of the base object are the methods of every object,

        // and they are answered by the runtime.
        "object" => rt.base_method(this, method, arguments, line),

        "gui" | "menu" | "menubar" | "gui.menu" => gui::call(class, method, this, arguments, rt, line),

        // The classes of the controls of a window are nested classes of
        // the class `Gui`, and their methods are the ones of the table of
        // the module of the windows.
        _ if gui::the_nested(class).is_some() => {
            gui::call(class, method, this, arguments, rt, line)
        }

        _ => None,
    }
}

/// The call of a value.
///
/// The value is called, and not the `Call` method of it: v2 tells the two
/// apart in the failure of the number of the arguments.
pub(crate) fn call_the_value(
    class: &str,

    this: &Value,

    arguments: &[Value],

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let class_lower = crate::runtime::the_borrowed_key(class);
    match &*class_lower {
        "func" | "closure" | "boundfunc" => func::call_the_value(this, arguments, rt, line),

        // The enumerator is a function of its own kind, and the call of

        // its value is the turn of the enumeration.
        "enumerator" => enumerator::call_the_value(this, arguments, rt, line),

        // The `DynaCall` object of the AHK_H is the call of a native
        // function with the arguments of the call. The runtime reads the
        // arguments of that call itself, so that a bare variable in the
        // place of an output is the reference of it; this is the path of
        // a value that was read already.
        crate::h::dynacall::THE_CLASS => crate::h::dynacall::called_with(this, arguments, rt, line),

        _ => call(class, "call", this, arguments, rt, line),
    }
}

pub(crate) fn property(
    class: &str,

    name: &str,

    this: &Value,

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let class_lower = crate::runtime::the_borrowed_key(class);
    match &*class_lower {
        "array" => array::property(name, this, rt, line),

        "buffer" => buffer::property(name, this, rt, line),

        "clipboardall" => clipboard::property(name, this, rt, line),

        "comobjarray" => comvalue::property_array(name, this, rt, line),

        "comvalue" => comvalue::property(name, this, rt, line),

        "comvalueref" => comvalue::property_ref(name, this, rt, line),

        "enumerator" => enumerator::property(name, this, rt, line),

        "error" => error::property(name, this, rt, line),

        "file" => file::property(name, this, rt, line),

        "func" | "closure" => func::property(name, this, rt, line),

        "hotkey" => hotkey::property(name, this, rt, line),

        "map" => map::property(name, this, rt, line),

        "regexmatchinfo" => regexmatchinfo::property(name, this, rt, line),

        "struct" if rt.dialect().carries_the_struct_instance() => {
            crate::h::struct_object::property(name, this, rt, line)
        }

        "sevenzip" if rt.dialect().is_the_h() => {
            crate::h::sevenzip::property(name, this, rt, line)
        }

        "thread" if rt.dialect().carries_the_class_of_the_extension("thread") => {
            thread::property(name, this, rt, line)
        }

        "inputhook" => inputhook::property(name, this, rt, line),

        "byrefobject" => objbyref::property(class, name, this, rt, line),

        "module" if rt.dialect().the_struct_keyword_is_known() => {
            module::property(class, name, this, rt, line)
        }

        "module" => module::property(class, name, this, rt, line),

        _ if rt.dialect().carries_the_class_of_the_extension(class) => {
            propref::property(class, name, this, line)
                .or_else(|| scriptprocess::property(class, name, this, rt, line))
                .or_else(|| script::property(class, name, this, rt, line))
                .or_else(|| task::property(class, name, this, rt, line))
                .or_else(|| timer::property(class, name, this, rt, line))
                .or_else(|| keyinfo::property(class, name, this, rt, line))
                .or_else(|| realthread::property(class, name, this, rt, line))
                .or_else(|| varref::property(class, name, this, rt, line))
                .or_else(|| module::property(class, name, this, rt, line))
                .or_else(|| typed::property(class, name, this, line))
        }

        "gui" | "menu" | "menubar" | "gui.menu" => gui::property(class, name, this, rt, line),

        // The classes of the controls of a window are nested classes of
        // the class `Gui`, and their members are the ones of the table of
        // the module of the windows.
        _ if gui::the_nested(class).is_some() => {
            gui::property(class, name, this, rt, line)
        }

        _ => None,
    }
}

/// A property of a class type that is read with the parameters of the
/// access: `m.Len[2]`.
///
/// `None` means the class does not own the name with parameters: the
/// runtime then reads the value of the property and indexes it, which is
/// what the members of the other classes do. `Some` means the member
/// answered the whole access, brackets and all.
pub(crate) fn property_with_params(
    class: &str,

    name: &str,

    params: &[Value],

    this: &Value,

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let class_lower = crate::runtime::the_borrowed_key(class);
    match &*class_lower {
        "comvalue" => comvalue::property_with_params(name, params, this, rt, line),

        "regexmatchinfo" => regexmatchinfo::property_with_params(name, params, this, rt, line),

        // A field of an instance of the `Struct` of the AHK_H is read with
        // the keys in the brackets after it: `pt.y[""]`, `s.str["",""]`.
        "struct" if rt.dialect().carries_the_struct_instance() => {
            crate::h::struct_object::property_with_params(name, params, this, rt, line)
        }

        _ => None,
    }
}

/// A property of a class type that is written.
///
/// `None` means the class does not own the name: the runtime then
/// writes it in the property table of the object.
pub(crate) fn set_property(
    class: &str,

    name: &str,

    this: &Value,

    value: Value,

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let class_lower = crate::runtime::the_borrowed_key(class);
    let written = match &*class_lower {
        "array" => array::set_property(name, this, value, rt, line),

        "buffer" => buffer::set_property(name, this, value, rt, line),

        "comobjarray" => comvalue::set_property_array(name, this, value, rt, line),

        "comvalue" => comvalue::set_property(name, this, value, rt, line),

        "comvalueref" => comvalue::set_property_ref(name, this, value, rt, line),

        "error" => error::set_property(name, this, value, rt, line),

        "file" => file::set_property(name, this, value, rt, line),

        "func" | "closure" => func::set_property(name, this, value, rt, line),

        "hotkey" => hotkey::set_property(name, this, value, rt, line),

        "map" => map::set_property(name, this, value, rt, line),

        "struct" if rt.dialect().carries_the_struct_instance() => {
            crate::h::struct_object::set_property(name, this, value, rt, line)
        }

        "sevenzip" if rt.dialect().is_the_h() => {
            crate::h::sevenzip::set_property(name, this, value, rt, line)
        }

        "inputhook" => inputhook::set_property(name, this, value, rt, line),

        "gui" | "menu" | "menubar" | "gui.menu" => {
            gui::set_property(class, name, this, value, rt, line)
        }

        // The classes of the controls of a window are nested classes of
        // the class `Gui`, and their members are the ones of the table of
        // the module of the windows.
        _ if gui::the_nested(class).is_some() => {
            gui::set_property(class, name, this, value, rt, line)
        }

        // The object of the `ObjByRef` of the AHK_H writes the variable
        // that its property holds.
        "byrefobject" => objbyref::set_property(class, name, this, value, rt, line),

        _ => None,
    };

    written.map(|result| {
        result.map_err(|failure| {
            let what = the_name_of(
                class,
                &format!("{}.Set", the_spelling_of_the_property(class, name)),
            );
            named(failure, &what)
        })
    })
}

/// A property of a class type that is written with the keys in the brackets
/// after it: `string["char"][2] := "A"`.
///
/// `None` means the class has no way to write a member with keys of its
/// own: the runtime then writes the property without them.
pub(crate) fn set_property_with_params(
    class: &str,
    name: &str,
    params: &[Value],
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let class_lower = crate::runtime::the_borrowed_key(class);
    let written = match &*class_lower {
        "comvalue" => comvalue::set_property_with_params(name, params, this, value, rt, line),

        "struct" if rt.dialect().carries_the_struct_instance() => {
            crate::h::struct_object::set_property_with_params(name, params, this, value, rt, line)
        }

        _ => None,
    };

    written.map(|result| {
        result.map_err(|failure| {
            let what = the_name_of(
                class,
                &format!("{}.Set", the_spelling_of_the_property(class, name)),
            );
            named(failure, &what)
        })
    })
}

/// The item of an object: the `__Item` of the class.
///
/// `None` means the class has no `__Item` of its own.
pub(crate) fn item(
    class: &str,

    key: &Value,

    this: &Value,

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let class_lower = crate::runtime::the_borrowed_key(class);
    let read = match &*class_lower {
        "array" => array::item(key, this, rt, line),

        "comobjarray" => comvalue::array_item(core::slice::from_ref(key), this, rt, line),

        "comvalue" => comvalue::item(key, this, rt, line),

        "comvalueref" => comvalue::ref_item(key, this, rt, line),

        "file" => file::item(key, this, rt, line),

        "gui" => gui::item(key, this, rt, line),

        "map" => map::item(key, this, rt, line),

        "regexmatchinfo" => regexmatchinfo::item(key, this, rt, line),

        // An element of an array of the definition of a `Struct` of the
        // AHK_H, or its address by the empty key.
        "struct" if rt.dialect().carries_the_struct_instance() => {
            crate::h::struct_object::item(class, key, this, rt, line)
        }

        _ => None,
    };

    read.map(|result| {
        result.map_err(|failure| {
            let what = the_name_of(class, "__Item.Get");
            named(failure, &what)
        })
    })
}

/// Write an item of an object of a class type.
///
/// `None` means the class has no way to write an item of its own.
pub(crate) fn set_item(
    class: &str,

    key: &Value,

    this: &Value,

    value: Value,

    rt: &mut Runtime,

    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let class_lower = crate::runtime::the_borrowed_key(class);
    let written = match &*class_lower {
        "array" => array::set_item(key, this, value, rt, line),

        "comobjarray" => comvalue::set_array_item(core::slice::from_ref(key), this, value, rt, line),

        "comvalue" => comvalue::set_item(key, this, value, rt, line),

        "comvalueref" => comvalue::set_ref_item(key, this, value, rt, line),

        "map" => map::set_item(key, this, value, rt, line),

        // An element of an array of the definition of a `Struct` of the
        // AHK_H, or the whole of it by the empty key.
        "struct" if rt.dialect().carries_the_struct_instance() => {
            crate::h::struct_object::set_item(class, key, this, value, rt, line)
        }

        _ => None,
    };

    written.map(|result| {
        result.map_err(|failure| {
            let what = the_name_of(class, "__Item.Set");
            named(failure, &what)
        })
    })
}

/// The names of v2 that a class type answers.
///
/// A name is a method of the class or a property of it, and the two are
/// told apart by the module that owns the class. The names are in lower
/// case, the way the script spells them.
pub fn names(class: &str) -> Vec<&'static str> {
    if error::is_a_class(class) {
        return error::names();
    }

    match class.to_lowercase().as_str() {
        "array" => array::names(),

        "buffer" => buffer::names(),

        "clipboardall" => THE_CLIPBOARD_ALL.to_vec(),

        "comobjarray" => THE_COM_OBJ_ARRAY.to_vec(),

        "comvalue" => THE_COM_VALUE.to_vec(),

        "comvalueref" => THE_COM_VALUE_REF.to_vec(),

        "enumerator" => enumerator::names(),

        "error" => error::names(),

        "file" => file::names(),

        "func" | "closure" => func::names(),

        "hotkey" => hotkey::names(),

        "map" => map::names(),

        "gui" => gui::names("gui"),

        "menu" | "menubar" | "gui.menu" => gui::names("gui.menu"),

        "inputhook" => inputhook::NAMES.to_vec(),

        "regexmatchinfo" => regexmatchinfo::names(),

        "thread" => thread::names(),

        // The classes of the `ks` dialect: they carry the members the

        // extensions add, and the table of the names is where the probe

        // of the surface looks for them.
        "keyinfo" => keyinfo::names(),

        "realthread" => realthread::names(),

        "scriptprocess" => scriptprocess::names(),

        "sevenzip" => crate::h::sevenzip::names(),

        "timer" => timer::names(),

        "script" => script::names(),

        "task" => task::names(),

        "module" => module::names(),

        _ if typed::is_a_class(class) => typed::names(),

        "propref" => propref::names(),

        "class" => THE_CLASS_VALUE.to_vec(),

        // The classes of the controls of a window are nested classes of
        // the class `Gui`, and the module of the windows holds the table
        // of each one of them.
        _ if gui::the_nested(class).is_some() => gui::names(class),

        "object" => THE_BASE_OBJECT
            .iter()
            .chain(THE_BASE_OBJECT_OUTSIDE.iter())
            .copied()
            .collect(),

        _ => Vec::new(),
    }
}

/// Whether a class type answers the name.
///
/// The case of the name does not matter: the script spells a name the
/// way it likes.
pub fn carries(class: &str, name: &str) -> bool {
    let name = name.to_lowercase();

    names(class)
        .iter()
        .any(|carried| carried.to_lowercase() == name)
}

/// The class types that this runtime does not carry.
///
/// The name of the class is a name of the dialect, and a script reads it
/// as the class. The members of it are not carried: the tree says so when
/// a script asks for one, and it does not say that the name is not there
/// -- the name is there, the tree does not carry it.
///
/// The base object is not one of them: the plain object of a script is
/// one, and the refusal of a member that is not there keeps the words of
/// the dialect.
const THE_CLASSES_THAT_ARE_NOT_CARRIED: [&str; 3] = [
    "any",
    "class",
    "inputhook",
];

/// The reason of a name of a class that this runtime does not carry.
pub(crate) fn the_reason_of_a_class_that_is_not_carried(class: &str) -> Option<&'static str> {
    let class = class.to_lowercase();

    if THE_CLASSES_THAT_ARE_NOT_CARRIED.contains(&class.as_str()) {
        return Some("this runtime does not carry that class yet.");
    }

    None
}

pub(crate) mod menu;

/// The number that names a control of a window of the script.
///
/// It is the number `gui_add` answered. The control object keeps it apart
/// from the `Hwnd` when the control has a handle of the machine -- measured
/// on the binary of v2.0.33, the `Hwnd` of a control is the handle of the
/// window of the control -- and it is the `Hwnd` itself when the desktop
/// gives a control no handle. A value that is not such an object has none.
pub(crate) fn the_number_of_a_control(this: &Value) -> Option<u64> {
    if let Value::Object(object) = this {
        let object = object.borrow();
        for slot in ["__number", "hwnd"] {
            if let Some(property) = object.properties.get(slot)
                && let Value::Int(number) = property.value {
                    return Some(number as u64);
                }
        }
    }
    None
}

/// A property of a control, read from the table of its object.
///
/// The name of a control is the name of the script: it lives in the
/// table of the object, and not in the machine, which knows the control
/// by the class of it and by its number.
pub(crate) fn the_property_of_a_control(this: &Value, name: &str) -> Option<String> {
    let Value::Object(object) = this else {
        return None;
    };
    let borrowed = object.borrow();
    let property = borrowed.properties.get(name)?;
    Some(property.value.to_text())
}

/// The name of a control is set, and the control keeps it in the table of
/// its object.
pub(crate) fn the_name_of_a_control_is_set(this: &Value, name: &str) {
    object_set_slot(this, "name", Value::Text(name.to_string().into()));
}

/// Read a stored slot value from an object's property table.
pub(crate) fn object_get_slot(this: &Value, name: &str) -> Option<Value> {
    let Value::Object(object) = this else {
        return None;
    };
    let borrowed = object.borrow();
    borrowed.properties.get(name).map(|prop| prop.value.clone())
}

/// Store a slot value in an object's property table.
pub(crate) fn object_set_slot(this: &Value, name: &str, value: Value) {
    let Value::Object(object) = this else {
        return;
    };
    let mut borrowed = object.borrow_mut();
    put(&mut borrowed.properties, name, value);
}

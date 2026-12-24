use super::*;

/// The built-ins the language carries.
///
/// The arities are AutoHotkey v2's, read out of the table in the binary:
/// the function entries state them, and the command entries keep theirs
/// in a packing that was not decoded, so the command rows carry the
/// arity the documentation gives.
pub const BUILTINS: &[Builtin] = &[
    // -- the numbers -------------------------------------------------------------
    Builtin {
        name: "Abs",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: abs,
    },
    Builtin {
        name: "ACos",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: inverse_trigonometry,
    },
    Builtin {
        name: "ASin",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: inverse_trigonometry,
    },
    Builtin {
        name: "ATan",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: inverse_trigonometry,
    },
    Builtin {
        name: "Ceil",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: round_to,
    },
    Builtin {
        name: "Cos",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: trigonometry,
    },
    Builtin {
        name: "Exp",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: exponential,
    },
    Builtin {
        name: "Floor",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: round_to,
    },
    Builtin {
        name: "Ln",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: logarithm,
    },
    Builtin {
        name: "Log",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: logarithm,
    },
    Builtin {
        name: "Max",
        kind: BuiltinKind::Function,
        min: 1,
        max: 255,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: extreme,
    },
    Builtin {
        name: "Min",
        kind: BuiltinKind::Function,
        min: 1,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: extreme,
    },
    Builtin {
        name: "Mod",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: modulo,
    },
    Builtin {
        name: "NumGet",
        kind: BuiltinKind::Function,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: num_get,
    },
    Builtin {
        name: "NumPut",
        kind: BuiltinKind::Function,
        min: 3,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: num_put,
    },
    Builtin {
        name: "Random",
        kind: BuiltinKind::Function,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: random,
    },
    Builtin {
        name: "Round",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: round_to_digits,
    },
    Builtin {
        name: "Sin",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: trigonometry,
    },
    Builtin {
        name: "Sqrt",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: square_root,
    },
    Builtin {
        name: "Tan",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: trigonometry,
    },
    // -- the text ----------------------------------------------------------------
    Builtin {
        name: "Chr",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: chr,
    },
    Builtin {
        name: "Format",
        kind: BuiltinKind::Function,
        min: 1,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: format,
    },
    Builtin {
        name: "InStr",
        kind: BuiltinKind::Function,
        min: 2,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: in_str,
    },
    Builtin {
        name: "LTrim",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: trim,
    },
    Builtin {
        name: "Ord",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: ord,
    },
    Builtin {
        name: "RTrim",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: trim,
    },
    Builtin {
        name: "Sort",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sort,
    },
    Builtin {
        name: "StrCompare",
        kind: BuiltinKind::Function,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: str_compare,
    },
    Builtin {
        name: "StrLen",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: str_len,
    },
    Builtin {
        name: "StrLower",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: change_case,
    },
    Builtin {
        name: "StrReplace",
        kind: BuiltinKind::Function,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Reference,
            Parameter::Value,
        ],
        handler: str_replace,
    },
    Builtin {
        name: "StrUpper",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: change_case,
    },
    Builtin {
        name: "SubStr",
        kind: BuiltinKind::Function,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sub_str,
    },
    Builtin {
        name: "Trim",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: trim,
    },
    // -- the predicates --------------------------------------------------------------
    Builtin {
        name: "IsAlnum",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 7,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsAlpha",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 8,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsDigit",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsFloat",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 3,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsInteger",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsLower",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 10,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsNumber",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsObject",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: is_object,
    },
    Builtin {
        name: "IsSpace",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 11,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsTime",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsUpper",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 9,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "IsXDigit",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 6,
        parameters: &[Parameter::Value],
        handler: is_value,
    },
    Builtin {
        name: "Type",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: type_of,
    },
    // -- the patterns ----------------------------------------------------------------
    Builtin {
        name: "RegExMatch",
        kind: BuiltinKind::Function,
        min: 2,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Reference,
            Parameter::Value,
        ],
        handler: regex_match,
    },
    Builtin {
        name: "RegExReplace",
        kind: BuiltinKind::Function,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Reference,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: regex_replace,
    },
    // -- the screen --------------------------------------------------------------
    Builtin {
        name: "Click",
        kind: BuiltinKind::Function,
        min: 0,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: click,
    },
    Builtin {
        name: "MouseGetPos",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Value,
        ],
        handler: mouse_get_pos,
    },
    Builtin {
        name: "MouseMove",
        kind: BuiltinKind::Command,
        min: 2,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: mouse_move,
    },
    Builtin {
        name: "PixelGetColor",
        kind: BuiltinKind::Command,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: pixel_get_color,
    },
    Builtin {
        name: "PixelSearch",
        kind: BuiltinKind::Command,
        min: 7,
        max: 8,
        variant: 0,
        parameters: &[
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: pixel_search,
    },
    Builtin {
        name: "Screenshot",
        kind: BuiltinKind::Command,
        min: 5,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: screenshot,
    },
    // -- the windows -------------------------------------------------------------
    Builtin {
        name: "WinActive",
        kind: BuiltinKind::Function,
        min: 0,
        max: 4,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: window_active,
    },
    Builtin {
        name: "WinExist",
        kind: BuiltinKind::Function,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: window_exist,
    },
    Builtin {
        name: "WinGetTitle",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_title,
    },
    // -- the rest ----------------------------------------------------------------
    Builtin {
        name: "MsgBox",
        kind: BuiltinKind::Command,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: msg_box,
    },
    Builtin {
        name: "Run",
        kind: BuiltinKind::Command,
        min: 1,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: run,
    },
    Builtin {
        name: "Send",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: send,
    },
    Builtin {
        name: "Sleep",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sleep,
    },
    // -- the names this runtime answers -------------------------------------------
    Builtin {
        name: "ClipWait",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: clip_wait,
    },
    Builtin {
        name: "DirCreate",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: dir_create,
    },
    Builtin {
        name: "DirDelete",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: dir_delete,
    },
    Builtin {
        name: "DirExist",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: dir_exist,
    },
    Builtin {
        name: "EnvGet",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: env_get,
    },
    Builtin {
        name: "EnvSet",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: env_set,
    },
    Builtin {
        name: "Exit",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: exit_script,
    },
    Builtin {
        name: "ExitApp",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: exit_script,
    },
    Builtin {
        name: "FileAppend",
        kind: BuiltinKind::Command,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_append,
    },
    Builtin {
        name: "FileDelete",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_delete,
    },
    Builtin {
        name: "FileExist",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_exist,
    },
    Builtin {
        name: "FileRead",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_read,
    },
    Builtin {
        name: "GetMethod",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: get_method,
    },
    Builtin {
        name: "HasBase",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: has_base,
    },
    Builtin {
        name: "HasMethod",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: has_method,
    },
    Builtin {
        name: "HasProp",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: has_prop,
    },
    Builtin {
        name: "IsSet",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Reference],
        handler: is_set,
    },
    Builtin {
        name: "IsSetRef",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Reference],
        handler: is_set_ref,
    },
    Builtin {
        name: "KeyWait",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: key_wait,
    },
    Builtin {
        name: "RunWait",
        kind: BuiltinKind::Function,
        min: 1,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Reference,
        ],
        handler: run_wait,
    },
    Builtin {
        name: "SendMode",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: send_mode,
    },
    Builtin {
        name: "SetKeyDelay",
        kind: BuiltinKind::Command,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_key_delay,
    },
    Builtin {
        name: "SetTimer",
        kind: BuiltinKind::Command,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_timer,
    },
    Builtin {
        name: "SplitPath",
        kind: BuiltinKind::Function,
        min: 1,
        max: 6,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Reference,
        ],
        handler: split_path,
    },
    Builtin {
        name: "StrSplit",
        kind: BuiltinKind::Command,
        min: 1,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: str_split,
    },
    Builtin {
        name: "VarSetStrCapacity",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Reference, Parameter::Value],
        handler: var_set_str_capacity,
    },
    // -- the names of Windows ------------------------------------------------
    Builtin {
        name: "BlockInput",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: block_input,
    },
    Builtin {
        name: "CallbackCreate",
        kind: BuiltinKind::Command,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: callback_create,
    },
    Builtin {
        name: "CallbackFree",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: callback_free,
    },
    Builtin {
        name: "CaretGetPos",
        kind: BuiltinKind::Function,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Reference, Parameter::Reference],
        handler: caret_get_pos,
    },
    Builtin {
        name: "ComCall",
        kind: BuiltinKind::Function,
        min: 2,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: com_call,
    },
    Builtin {
        name: "ComObjActive",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: com_obj_active,
    },
    Builtin {
        name: "ComObjConnect",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: com_obj_connect,
    },
    Builtin {
        name: "ComObjFlags",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: com_obj_flags,
    },
    Builtin {
        name: "ComObjFromPtr",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: com_obj_from_ptr,
    },
    Builtin {
        name: "ComObjGet",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: com_obj_get,
    },
    Builtin {
        name: "ComObjQuery",
        kind: BuiltinKind::Function,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: com_obj_query,
    },
    Builtin {
        name: "ComObjType",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: com_obj_type,
    },
    Builtin {
        name: "ComObjValue",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: com_obj_value,
    },
    Builtin {
        name: "ControlAddItem",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_add_item,
    },
    Builtin {
        name: "ControlChooseIndex",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_choose_index,
    },
    Builtin {
        name: "ControlChooseString",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_choose_string,
    },
    Builtin {
        name: "ControlClick",
        kind: BuiltinKind::Command,
        min: 0,
        max: 8,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_act,
    },
    Builtin {
        name: "ControlDeleteItem",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_delete_item,
    },
    Builtin {
        name: "ControlFindItem",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_find_item,
    },
    Builtin {
        name: "ControlFocus",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: control_act,
    },
    Builtin {
        name: "ControlGetChecked",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_get_checked,
    },
    Builtin {
        name: "ControlGetChoice",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_get_choice,
    },
    Builtin {
        name: "ControlGetClassNN",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_get_classnn,
    },
    Builtin {
        name: "ControlGetEnabled",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: control_flag,
    },
    Builtin {
        name: "ControlGetExStyle",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: control_style,
    },
    Builtin {
        name: "ControlGetFocus",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_get_focus,
    },
    Builtin {
        name: "ControlGetHwnd",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_get_hwnd,
    },
    Builtin {
        name: "ControlGetIndex",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_get_index,
    },
    Builtin {
        name: "ControlGetItems",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_get_items,
    },
    Builtin {
        name: "ControlGetPos",
        kind: BuiltinKind::Command,
        min: 0,
        max: 9,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_get_pos,
    },
    Builtin {
        name: "ControlGetStyle",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_style,
    },
    Builtin {
        name: "ControlGetText",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_get_text,
    },
    Builtin {
        name: "ControlGetVisible",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_flag,
    },
    Builtin {
        name: "ControlHide",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_visibility,
    },
    Builtin {
        name: "ControlHideDropDown",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_hide_drop_down,
    },
    Builtin {
        name: "ControlMove",
        kind: BuiltinKind::Command,
        min: 0,
        max: 9,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_move,
    },
    Builtin {
        name: "ControlSend",
        kind: BuiltinKind::Command,
        min: 1,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_send,
    },
    Builtin {
        name: "ControlSendText",
        kind: BuiltinKind::Command,
        min: 1,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_send_text,
    },
    Builtin {
        name: "ControlSetChecked",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_set_checked,
    },
    Builtin {
        name: "ControlSetEnabled",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_set_enabled,
    },
    Builtin {
        name: "ControlSetExStyle",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: control_set_style,
    },
    Builtin {
        name: "ControlSetStyle",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_set_style,
    },
    Builtin {
        name: "ControlSetText",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_set_text,
    },
    Builtin {
        name: "ControlShow",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_show,
    },
    Builtin {
        name: "ControlShowDropDown",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: control_show_drop_down,
    },
    Builtin {
        name: "DetectHiddenText",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_detect_hidden_text,
    },
    Builtin {
        name: "DetectHiddenWindows",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_detect_hidden_windows,
    },
    Builtin {
        name: "DllCall",
        kind: BuiltinKind::Function,
        min: 1,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: dll_call,
    },
    Builtin {
        name: "DriveEject",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_eject,
    },
    Builtin {
        name: "DriveGetCapacity",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_get_capacity,
    },
    Builtin {
        name: "DriveGetFilesystem",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_get_filesystem,
    },
    Builtin {
        name: "DriveGetLabel",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_get_label,
    },
    Builtin {
        name: "DriveGetList",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_get_list,
    },
    Builtin {
        name: "DriveGetSerial",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_get_serial,
    },
    Builtin {
        name: "DriveGetSpaceFree",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_get_space_free,
    },
    Builtin {
        name: "DriveGetStatus",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_get_status,
    },
    Builtin {
        name: "DriveGetStatusCD",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_get_status_cd,
    },
    Builtin {
        name: "DriveGetType",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_get_type,
    },
    Builtin {
        name: "DriveLock",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_lock,
    },
    Builtin {
        name: "DriveRetract",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_retract,
    },
    Builtin {
        name: "DriveSetLabel",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_set_label,
    },
    Builtin {
        name: "DriveUnlock",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: drive_unlock,
    },
    Builtin {
        name: "Edit",
        kind: BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: edit,
    },
    Builtin {
        name: "EditGetCurrentCol",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: edit_get_current_col,
    },
    Builtin {
        name: "EditGetCurrentLine",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: edit_get_current_line,
    },
    Builtin {
        name: "EditGetLine",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: edit_get_line,
    },
    Builtin {
        name: "EditGetLineCount",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: edit_get_line_count,
    },
    Builtin {
        name: "EditGetSelectedText",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: edit_get_selected_text,
    },
    Builtin {
        name: "EditPaste",
        kind: BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: edit_paste,
    },
    Builtin {
        name: "FileCreateShortcut",
        kind: BuiltinKind::Command,
        min: 2,
        max: 9,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_create_shortcut,
    },
    Builtin {
        name: "FileGetShortcut",
        kind: BuiltinKind::Command,
        min: 1,
        max: 8,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_get_shortcut,
    },
    Builtin {
        name: "FileGetVersion",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_get_version,
    },
    Builtin {
        name: "FileRecycle",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_recycle,
    },
    Builtin {
        name: "FileRecycleEmpty",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_recycle_empty,
    },
    Builtin {
        name: "GroupActivate",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: group_activate,
    },
    Builtin {
        name: "GroupAdd",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: group_add,
    },
    Builtin {
        name: "GroupClose",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: group_close,
    },
    Builtin {
        name: "GroupDeactivate",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: group_deactivate,
    },
    Builtin {
        name: "GuiCtrlFromHwnd",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: gui_ctrl_from_hwnd,
    },
    Builtin {
        name: "GuiFromHwnd",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: gui_from_hwnd,
    },
    Builtin {
        name: "IL_Add",
        kind: BuiltinKind::Command,
        min: 2,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: il_add,
    },
    Builtin {
        name: "IL_Create",
        kind: BuiltinKind::Command,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: il_create,
    },
    Builtin {
        name: "IL_Destroy",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: il_destroy,
    },
    Builtin {
        name: "ListViewGetContent",
        kind: BuiltinKind::Command,
        min: 0,
        max: 6,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: list_view_get_content,
    },
    Builtin {
        name: "MenuFromHandle",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: menu_from_handle,
    },
    Builtin {
        name: "MenuSelect",
        kind: BuiltinKind::Command,
        min: 0,
        max: 11,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: menu_select,
    },
    Builtin {
        name: "MonitorGet",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: monitor_get,
    },
    Builtin {
        name: "MonitorGetCount",
        kind: BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: monitor_get_count,
    },
    Builtin {
        name: "MonitorGetName",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: monitor_get_name,
    },
    Builtin {
        name: "MonitorGetPrimary",
        kind: BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: monitor_get_primary,
    },
    Builtin {
        name: "MonitorGetWorkArea",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: monitor_get_work_area,
    },
    Builtin {
        name: "ObjAddRef",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_add_ref,
    },
    Builtin {
        name: "ObjBindMethod",
        kind: BuiltinKind::Function,
        min: 1,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_bind_method,
    },
    // -- the object model ---------------------------------------------------------
    Builtin {
        name: "ObjFromPtr",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_from_ptr,
    },
    Builtin {
        name: "ObjFromPtrAddRef",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_from_ptr_add_ref,
    },
    Builtin {
        name: "ObjGetBase",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_get_base,
    },
    Builtin {
        name: "ObjGetCapacity",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_get_capacity,
    },
    Builtin {
        name: "ObjHasOwnProp",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_has_own_prop,
    },
    Builtin {
        name: "ObjOwnPropCount",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_own_prop_count,
    },
    Builtin {
        name: "ObjOwnProps",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_own_props,
    },
    Builtin {
        name: "ObjPtr",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_ptr,
    },
    Builtin {
        name: "ObjPtrAddRef",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_ptr_add_ref,
    },
    Builtin {
        name: "ObjRelease",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: obj_add_ref,
    },
    Builtin {
        name: "ObjSetBase",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_set_base,
    },
    Builtin {
        name: "ObjSetCapacity",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_set_capacity,
    },
    Builtin {
        name: "OnClipboardChange",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: on_clipboard_change,
    },
    Builtin {
        name: "OnMessage",
        kind: BuiltinKind::Command,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: on_message,
    },
    Builtin {
        name: "OutputDebug",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: output_debug,
    },
    Builtin {
        name: "PostMessage",
        kind: BuiltinKind::Command,
        min: 1,
        max: 8,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: post_message,
    },
    Builtin {
        name: "ProcessClose",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: process_close,
    },
    Builtin {
        name: "ProcessExist",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: process_exist,
    },
    Builtin {
        name: "ProcessGetName",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: process_get_name,
    },
    Builtin {
        name: "ProcessGetParent",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: process_get_parent,
    },
    Builtin {
        name: "ProcessGetPath",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: process_get_path,
    },
    Builtin {
        name: "ProcessSetPriority",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: process_set_priority,
    },
    Builtin {
        name: "ProcessWait",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: process_wait,
    },
    Builtin {
        name: "ProcessWaitClose",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: process_wait_close,
    },
    Builtin {
        name: "RegCreateKey",
        kind: BuiltinKind::Function,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: reg_create_key,
    },
    Builtin {
        name: "RegDelete",
        kind: BuiltinKind::Function,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: reg_delete,
    },
    Builtin {
        name: "RegDeleteKey",
        kind: BuiltinKind::Function,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: reg_delete_key,
    },
    Builtin {
        name: "RegRead",
        kind: BuiltinKind::Function,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: reg_read,
    },
    Builtin {
        name: "RegWrite",
        kind: BuiltinKind::Function,
        // Measured on the binary of v2.0.33: the first
        // parameter is mandatory. The release (2.0.20) made it
        // so: "Fixed RegWrite parameter 1 to be mandatory."
        min: 1,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: reg_write,
    },
    Builtin {
        name: "RunAs",
        kind: BuiltinKind::Command,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: run_as,
    },
    Builtin {
        name: "SendMessage",
        kind: BuiltinKind::Command,
        min: 1,
        max: 9,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: send_message,
    },
    Builtin {
        name: "SetCapsLockState",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_caps_lock_state,
    },
    Builtin {
        name: "SetControlDelay",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_control_delay,
    },
    Builtin {
        name: "SetNumLockState",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_num_lock_state,
    },
    Builtin {
        name: "SetRegView",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_reg_view,
    },
    Builtin {
        name: "SetScrollLockState",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_scroll_lock_state,
    },
    Builtin {
        name: "SetTitleMatchMode",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_title_match_mode,
    },
    Builtin {
        name: "SetWinDelay",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_win_delay,
    },
    Builtin {
        name: "Shutdown",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: shutdown,
    },
    Builtin {
        name: "SoundBeep",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sound_beep,
    },
    Builtin {
        name: "SoundGetInterface",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sound_get_interface,
    },
    Builtin {
        name: "SoundGetMute",
        kind: BuiltinKind::Function,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sound_get_mute,
    },
    Builtin {
        name: "SoundGetName",
        kind: BuiltinKind::Function,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sound_get_name,
    },
    Builtin {
        name: "SoundGetVolume",
        kind: BuiltinKind::Function,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sound_get_volume,
    },
    Builtin {
        name: "SoundPlay",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sound_play,
    },
    Builtin {
        name: "SoundSetMute",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sound_set_mute,
    },
    Builtin {
        name: "SoundSetVolume",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sound_set_volume,
    },
    Builtin {
        name: "StatusBarGetText",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: status_bar_get_text,
    },
    Builtin {
        name: "StatusBarWait",
        kind: BuiltinKind::Command,
        min: 0,
        max: 8,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: status_bar_wait,
    },
    Builtin {
        name: "StrGet",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: str_get,
    },
    Builtin {
        name: "StrPtr",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: str_ptr,
    },
    Builtin {
        name: "StrPut",
        kind: BuiltinKind::Function,
        min: 1,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: str_put,
    },
    Builtin {
        name: "SysGet",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sys_get,
    },
    Builtin {
        name: "SysGetIPAddresses",
        kind: BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sys_get_ip_addresses,
    },
    Builtin {
        name: "ToolTip",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: tooltip,
    },
    Builtin {
        name: "TraySetIcon",
        kind: BuiltinKind::Command,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: tray_set_icon,
    },
    Builtin {
        name: "TrayTip",
        kind: BuiltinKind::Command,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: tray_tip,
    },
    Builtin {
        name: "WinActivate",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_activate,
    },
    Builtin {
        name: "WinActivateBottom",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_activate_bottom,
    },
    Builtin {
        name: "WinClose",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_close,
    },
    Builtin {
        name: "WinGetClass",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_class,
    },
    Builtin {
        name: "WinGetControls",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_controls,
    },
    Builtin {
        name: "WinGetControlsHwnd",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_controls_hwnd,
    },
    Builtin {
        name: "WinGetCount",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_count,
    },
    Builtin {
        name: "WinGetExStyle",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: win_style,
    },
    Builtin {
        name: "WinGetID",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_id,
    },
    Builtin {
        name: "WinGetIDLast",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_id_last,
    },
    Builtin {
        name: "WinGetList",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_list,
    },
    Builtin {
        name: "WinGetMinMax",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_min_max,
    },
    Builtin {
        name: "WinGetPID",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_pid,
    },
    Builtin {
        name: "WinGetPos",
        kind: BuiltinKind::Command,
        min: 0,
        max: 8,
        variant: 0,
        parameters: &[
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: win_get_pos,
    },
    Builtin {
        name: "WinGetClientPos",
        kind: BuiltinKind::Command,
        min: 0,
        max: 8,
        variant: 0,
        parameters: &[
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: win_get_client_pos,
    },
    Builtin {
        name: "WinGetProcessName",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_process,
    },
    Builtin {
        name: "WinGetProcessPath",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: win_get_process,
    },
    Builtin {
        name: "WinGetStyle",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_style,
    },
    Builtin {
        name: "WinGetText",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_text,
    },
    Builtin {
        name: "WinGetTransColor",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_trans_color,
    },
    Builtin {
        name: "WinGetTransparent",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_get_transparent,
    },
    Builtin {
        name: "WinHide",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_hide,
    },
    Builtin {
        name: "WinKill",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_kill,
    },
    Builtin {
        name: "WinMaximize",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_maximize,
    },
    Builtin {
        name: "WinMinimize",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_minimize,
    },
    Builtin {
        name: "WinMinimizeAll",
        kind: BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_minimize_all,
    },
    Builtin {
        name: "WinMinimizeAllUndo",
        kind: BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_minimize_all_undo,
    },
    Builtin {
        name: "WinMove",
        kind: BuiltinKind::Command,
        min: 0,
        max: 8,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_move,
    },
    Builtin {
        name: "WinMoveBottom",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_move_bottom,
    },
    Builtin {
        name: "WinMoveTop",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_move_top,
    },
    Builtin {
        name: "WinRedraw",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_redraw,
    },
    Builtin {
        name: "WinRestore",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_restore,
    },
    Builtin {
        name: "WinSetAlwaysOnTop",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_set_always_on_top,
    },
    Builtin {
        name: "WinSetEnabled",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_set_enabled,
    },
    Builtin {
        name: "WinSetExStyle",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: win_set_style,
    },
    Builtin {
        name: "WinSetRegion",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_set_region,
    },
    Builtin {
        name: "WinSetStyle",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_set_style,
    },
    Builtin {
        name: "WinSetTitle",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_set_title,
    },
    Builtin {
        name: "WinSetTransColor",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_set_trans_color,
    },
    Builtin {
        name: "WinSetTransparent",
        kind: BuiltinKind::Command,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_set_transparent,
    },
    Builtin {
        name: "WinShow",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_show,
    },
    Builtin {
        name: "WinWait",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_wait,
    },
    Builtin {
        name: "WinWaitActive",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_wait_active,
    },
    Builtin {
        name: "WinWaitClose",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_wait_close,
    },
    Builtin {
        name: "WinWaitNotActive",
        kind: BuiltinKind::Command,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: win_wait_not_active,
    },
    // -- the hotkeys --------------------------------------------------------
    Builtin {
        name: "GetKeyState",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: get_key_state,
    },
    Builtin {
        name: "HotIf",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: hotif,
    },
    Builtin {
        name: "HotIfWinActive",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: hotif_window,
    },
    Builtin {
        name: "HotIfWinExist",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: hotif_window,
    },
    Builtin {
        name: "HotIfWinNotActive",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: hotif_window,
    },
    Builtin {
        name: "HotIfWinNotExist",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 3,
        parameters: &[Parameter::Value],
        handler: hotif_window,
    },
    Builtin {
        name: "Hotkey",
        kind: BuiltinKind::Command,
        min: 1,
        max: 3,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: hotkey,
    },
    Builtin {
        name: "Hotstring",
        kind: BuiltinKind::Command,
        min: 1,
        max: 3,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: hotstring,
    },
    Builtin {
        name: "InstallKeybdHook",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: install_hook,
    },
    Builtin {
        name: "InstallMouseHook",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: install_hook,
    },
    Builtin {
        name: "KeyHistory",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: key_history,
    },
    Builtin {
        name: "ListHotkeys",
        kind: BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: list_hotkeys,
    },
    // -- the names of the script that this runtime cannot answer -----------------
    Builtin {
        name: "CoordMode",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: coord_mode,
    },
    Builtin {
        name: "Critical",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: critical,
    },
    Builtin {
        name: "DateAdd",
        kind: BuiltinKind::Command,
        min: 3,
        max: 3,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: date_add,
    },
    Builtin {
        name: "DateDiff",
        kind: BuiltinKind::Command,
        min: 3,
        max: 3,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: date_diff,
    },
    Builtin {
        name: "DirCopy",
        kind: BuiltinKind::Command,
        min: 2,
        max: 3,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: dir_copy,
    },
    Builtin {
        name: "DirMove",
        kind: BuiltinKind::Command,
        min: 2,
        max: 3,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: dir_move,
    },
    Builtin {
        name: "DirSelect",
        kind: BuiltinKind::Command,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: dir_select,
    },
    Builtin {
        name: "Download",
        kind: BuiltinKind::Command,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: download,
    },
    Builtin {
        name: "FileCopy",
        kind: BuiltinKind::Command,
        min: 2,
        max: 3,
        variant: 6,
        parameters: &[Parameter::Value],
        handler: file_copy,
    },
    Builtin {
        name: "FileEncoding",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: file_encoding,
    },
    Builtin {
        name: "FileGetAttrib",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: file_get_attrib,
    },
    Builtin {
        name: "FileGetSize",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: file_get_size,
    },
    Builtin {
        name: "FileGetTime",
        kind: BuiltinKind::Command,
        min: 0,
        max: 2,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: file_get_time,
    },
    Builtin {
        name: "FileInstall",
        kind: BuiltinKind::Command,
        min: 2,
        max: 3,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: file_install,
    },
    Builtin {
        name: "FileMove",
        kind: BuiltinKind::Command,
        min: 2,
        max: 3,
        variant: 6,
        parameters: &[Parameter::Value],
        handler: file_move,
    },
    Builtin {
        name: "FileOpen",
        kind: BuiltinKind::Function,
        min: 2,
        max: 3,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: file_open,
    },
    Builtin {
        name: "FileSelect",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: file_select,
    },
    Builtin {
        name: "FileSetAttrib",
        kind: BuiltinKind::Command,
        min: 1,
        max: 3,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: file_set_attrib,
    },
    Builtin {
        name: "FileSetTime",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: file_set_time,
    },
    Builtin {
        name: "FormatTime",
        kind: BuiltinKind::Function,
        min: 0,
        max: 2,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: format_time,
    },
    Builtin {
        name: "GetKeyName",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: get_key_name,
    },
    Builtin {
        name: "GetKeySC",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: get_key_sc,
    },
    Builtin {
        name: "GetKeyVK",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: get_key_vk,
    },
    Builtin {
        name: "ImageSearch",
        kind: BuiltinKind::Command,
        min: 7,
        max: 7,
        variant: 0,
        parameters: &[
            Parameter::Reference,
            Parameter::Reference,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: image_search,
    },
    Builtin {
        name: "IniDelete",
        kind: BuiltinKind::Command,
        min: 2,
        max: 3,
        variant: 6,
        parameters: &[Parameter::Value],
        handler: ini_delete,
    },
    Builtin {
        name: "IniRead",
        kind: BuiltinKind::Command,
        min: 1,
        max: 4,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: ini_read,
    },
    Builtin {
        name: "IniWrite",
        kind: BuiltinKind::Command,
        min: 3,
        max: 4,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: ini_write,
    },
    Builtin {
        name: "InputBox",
        kind: BuiltinKind::Command,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: input_box,
    },
    Builtin {
        name: "IsLabel",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: is_label,
    },
    Builtin {
        name: "ListLines",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: list_lines,
    },
    Builtin {
        name: "ListVars",
        kind: BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: list_vars,
    },
    Builtin {
        name: "LoadPicture",
        kind: BuiltinKind::Command,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Reference],
        handler: load_picture,
    },
    Builtin {
        name: "MouseClick",
        kind: BuiltinKind::Command,
        min: 0,
        max: 7,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: mouse_click,
    },
    Builtin {
        name: "MouseClickDrag",
        kind: BuiltinKind::Command,
        min: 0,
        max: 7,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: mouse_click_drag,
    },
    Builtin {
        name: "OnError",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: on_error,
    },
    Builtin {
        name: "OnExit",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: on_exit,
    },
    Builtin {
        name: "Pause",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: pause,
    },
    Builtin {
        name: "Persistent",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: persistent,
    },
    Builtin {
        name: "Reload",
        kind: BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: reload,
    },
    Builtin {
        name: "SendEvent",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: send_event,
    },
    Builtin {
        name: "SendInput",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: send_input,
    },
    Builtin {
        name: "SendLevel",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: send_level,
    },
    Builtin {
        name: "SendPlay",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: send_play,
    },
    Builtin {
        name: "SendText",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: send_text,
    },
    Builtin {
        name: "SetDefaultMouseSpeed",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: set_default_mouse_speed,
    },
    Builtin {
        name: "SetMouseDelay",
        kind: BuiltinKind::Command,
        min: 1,
        max: 2,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: set_mouse_delay,
    },
    Builtin {
        name: "SetStoreCapsLockMode",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: set_store_caps_lock_mode,
    },
    Builtin {
        name: "SetWorkingDir",
        kind: BuiltinKind::Command,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: set_working_dir,
    },
    Builtin {
        name: "StrTitle",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: str_title,
    },
    Builtin {
        name: "Suspend",
        kind: BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: suspend,
    },
    Builtin {
        name: "Thread",
        kind: BuiltinKind::Command,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: thread_command,
    },
    Builtin {
        name: "VerCompare",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: ver_compare,
    },
];

/// `ComObjFlags(ComValue [, Flags])`: the flags of a value of the COM.
///
/// Measured on the binary of v2.0.19: a value that is not a
/// COM object throws "Parameter #1 of ComObjFlags requires a ComValue, but
/// received an Integer.".
///
/// The v2.0.33 writes the flags that are given and answers the flags of the
/// value -- read in its source (`source/script_com.cpp` of the reference
/// tree).
///
/// Measured on the binary of v1.1.37.02: the `ComObjFlags` of a value that
/// is not a value of the COM answers the empty text, and it does not throw.
pub(crate) fn com_obj_flags(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values.first().cloned().unwrap_or(Value::Int(0));
    if crate::classes::comvalue::the_flags_of_the_value(&first).is_none() {
        if rt.dialect().policy().runtime.com_legacy_v1_dispatch {
            return Ok(Value::Text("".into()));
        }
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ComObjFlags", TypeName::ComValue, &first),
            line,
        });
    }
    if let Some(flags_val) = values.get(1)
        && !matches!(flags_val, Value::Unset)
    {
        // Official AHK v1/v2 `ComObjFlags(ComObj [, NewFlags, Mask])`:
        // - 2 args (Mask omitted): positive adds flags (`|`), negative removes (`& !(-n)`), 0 unchanged.
        // - 3 args (Mask given): `(current & !mask) | (new_flags & mask)`.
        let current = crate::classes::comvalue::the_flags_of_the_value(&first).unwrap_or(0);
        let new_flags = flags_val.to_number().unwrap_or(0.0) as i64;
        let updated = match values.get(2) {
            Some(mask_val) if !matches!(mask_val, Value::Unset) => {
                let mask = mask_val.to_number().unwrap_or(0.0) as i64;
                (current & !mask) | (new_flags & mask)
            }
            _ => {
                if new_flags < 0 {
                    current & !new_flags.wrapping_neg()
                } else {
                    current | new_flags
                }
            }
        };
        crate::classes::comvalue::the_flags_are_written(&first, updated);
    }
    Ok(Value::Int(
        crate::classes::comvalue::the_flags_of_the_value(&first).unwrap_or(0),
    ))
}

/// `ComObjValue(ComValue)`: the number of a value of the COM.
///
/// Measured on the binary of v2.0.19: a value that is not a
/// COM object throws "Parameter #1 of ComObjValue requires a ComValue, but
/// received an Integer.".
///
/// The number is the address of the object, or the value of the `VARIANT`.
///
/// Measured on the binary of v1.1.37.02: the `ComObjValue` of a value
/// that is not a value of the COM answers the empty text, and it does not
/// throw.
pub(crate) fn com_obj_value(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values.first().cloned().unwrap_or(Value::Int(0));
    match crate::classes::comvalue::the_number_of(&first) {
        Some(number) => {
            // Measured live: v1.1.37.02 sign-extends VT_BOOL (0xB) as VARIANT_BOOL
            // (`-1:1:0`), while v2.0.33 exposes the raw unsigned 16-bit value (`65535:0`).
            let out = if rt.dialect().policy().runtime.com_legacy_v1_dispatch
                && crate::classes::comvalue::the_kind_of_the_value(&first) == Some(11)
            {
                (number as u16) as i16 as i64
            } else {
                number
            };
            Ok(Value::Int(out))
        }
        None if rt.dialect().policy().runtime.com_legacy_v1_dispatch => Ok(Value::Text("".into())),
        None => Err(RuntimeError {
            message: crate::runtime::requires(1, "ComObjValue", TypeName::ComValue, &first),
            line,
        }),
    }
}

/// `ComObjConnect(ComValue [, Event])`: a connection with the events of an
/// object.
///
/// The connection with the events of an object of the COM is an event sink:
/// the machine calls the script at every event, and the script receives it
/// in the function whose name is the prefix and the name of the member.
///
/// The second parameter is the prefix of the names of the events. When
/// the script does not say one, the prefix is empty, and the name of the
/// event is the name of the member.
pub(crate) fn com_obj_connect(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values.first().cloned().unwrap_or(Value::Int(0));
    let Some(pointer) = crate::classes::comvalue::the_number_of(&first) else {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ComObjConnect", TypeName::ComValue, &first),
            line,
        });
    };
    let kind = crate::classes::comvalue::the_kind_of_the_value(&first).unwrap_or(0);
    if pointer == 0 || !matches!(kind, 9 | 13) {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "ComObjConnect"),
            line,
        });
    }
    // The prefix of the names of the events.
    let prefix = values
        .get(1)
        .map(|prefix| prefix.to_text_in(rt))
        .unwrap_or_default();
    if prefix.is_empty() && values.len() > 1 {
        return Err(RuntimeError {
            message: "Parameter #2 of ComObjConnect is invalid.".to_string(),
            line,
        });
    }
    let object = crate::desktop::ComObject {
        pointer: pointer as u64,
        kind,
    };
    rt.desktop()
        .com_object_is_connected(&object, &prefix)
        .map_err(|reason| desktop_failure(reason, line))?;
    rt.mark_com_events_connected();
    Ok(Value::Int(1))
}

/// The parameters of a command that may not be left out.
///
/// The table of the binary says how many parameters a command declares,
/// and the documentation says which of them may be left out. There are
/// commands that declare fewer than they need: the `FileGetAttrib` takes
/// the name of the file, and it takes it whether the table says so or
/// not. Measured on the binary of v2.0.19: the refusal of
/// such a command is not the one of the count -- "Too few parameters
/// passed to function." -- but the one of the parameter that is missing:
/// "Parameter #1 of FileGetAttrib must not be omitted in this case."
///
/// The numbers are the places of the parameters, counted from one.
pub(super) const THE_REQUIRED: &[(&str, &[u8])] = &[
    ("ControlGetPos", &[5]),
    ("FileGetAttrib", &[1]),
    ("FileGetSize", &[1]),
    ("FileGetTime", &[1]),
    ("FileGetVersion", &[1]),
    ("FileSetTime", &[2]),
    ("ListViewGetContent", &[2]),
    ("MenuSelect", &[3]),
    ("MouseClickDrag", &[4, 5]),
];

pub fn required_parameters(name: &str) -> &'static [u8] {
    THE_REQUIRED
        .iter()
        .find(|(command, _)| *command == name)
        .map(|(_, numbers)| *numbers)
        .unwrap_or(&[])
}

/// The parameters of a built-in that take a reference.
///
/// The flag of the table of v2 is the place of the first parameter that
/// is written back, and the parameters after it are the ones that follow
/// it. A reference in any other place is a value where a variable is
/// wanted, and the built-in says so.
pub fn reference_parameters(name: &str) -> Vec<usize> {
    find(name)
        .map(|builtin| {
            builtin
                .parameters
                .iter()
                .enumerate()
                .filter(|(_, shape)| **shape == Parameter::Reference)
                .map(|(index, _)| index)
                .collect()
        })
        .unwrap_or_default()
}

/// The shape of the parameters of a built-in.
///
/// The shape is the column of the table: the value of an expression, the
/// reference that the caller passes, the name of a variable of the script,
/// or the name of the variable that the built-in writes into.
pub fn parameters_of(name: &str) -> &'static [Parameter] {
    find(name).map(|builtin| builtin.parameters).unwrap_or(&[])
}

/// Whether the built-in says itself which parameters take a reference.
///
/// The `DllCall` is the one that does: the place of the reference is
/// said by the type of the argument, and the type is a parameter of the
/// call. The table of v2 cannot hold that, because the table is fixed
/// and the call is not.
pub fn decides_references(name: &str) -> bool {
    matches!(name, "DllCall")
}

/// The built-in with this name, if the language has one.
///
/// The name is matched the way AutoHotkey matches it: without regard to
/// the case.
pub fn find(name: &str) -> Option<&'static Builtin> {
    BUILTINS
        .iter()
        .find(|builtin| builtin.name.eq_ignore_ascii_case(name))
}

/// The value that a built-in complains about, when its message does
/// not name the parameter it is about.
///
/// v2 carries the value in the `Extra` of the failure, and most of the
/// messages name the parameter it is about. The message of the options
/// of an input box that v2 does not know does not: the value there is
/// the option itself, and the built-in says which one it is.
pub fn the_extra_of(name: &str, message: &str, values: &[Value]) -> Option<String> {
    // The value that a native call refused is in the `Extra` of the
    // failure.
    //
    // Measured on the binary of AutoHotkey v2.0.33: the
    // `DllCall("kernel32\lstrlenW", "Str", 1149)` is refused with "Expected
    // a String but got an Integer." and the value that was refused is in
    // the `Extra`.
    if name == "DllCall" && message.starts_with("Expected ") {
        return the_extra_of_a_native_call(values);
    }
    // The failure of a mode of the window titles carries the value that was
    // not a mode in the `Extra`: measured on the binary of v2.0.19 `SetTitleMatchMode("Bogus")` carries "Bogus",
    // `SetTitleMatchMode(4)` carries "4" and `SetTitleMatchMode(0)` carries
    // "0".
    if name == "SetTitleMatchMode" && message == "Parameter #1 of SetTitleMatchMode is invalid." {
        return values.first().map(|value| value.to_text());
    }
    // The failure of a window query carries the window it was asked about in
    // the `Extra`, and a window that was named by its id leaves it empty.
    //
    // Measured on the binary of v2.0.19: `WinGetID("zzz")` is
    // "Target window not found." with "zzz" in the `Extra`, and `WinGetID(0)`
    // carries nothing.
    if matches!(
        name,
        "WinGetID" | "WinGetIDLast" | "WinGetClass" | "WinGetTitle"
    ) && message == "Target window not found."
    {
        return match values.first() {
            Some(Value::Int(_)) | None => None,
            Some(value) => Some(value.to_text()),
        };
    }
    // The family of the style asks for the window the same way, and the
    // place of the target is not the same in all of them: the style itself
    // comes first in a write, and the control comes before the window in the
    // family of the control.
    //
    // Measured on the binary of v2.0.33: `WinGetStyle("ZZZ")`
    // is "Target window not found." with "ZZZ" in the `Extra`.
    if message == "Target window not found." {
        let index = match name {
            "WinGetStyle" | "WinGetExStyle" | "WinGetTransColor" => 0,
            "WinSetStyle" | "WinSetExStyle" | "WinSetTransColor" => 1,
            "ControlGetStyle" | "ControlGetExStyle" => 1,
            "ControlSetStyle" | "ControlSetExStyle" => 2,
            _ => return None,
        };
        return match values.get(index) {
            Some(Value::Int(_)) | None => None,
            Some(value) => Some(value.to_text()),
        };
    }
    // The base of an object is written with the `ObjSetBase`, and the value
    // that is not an object goes in the `Extra` of the refusal.
    //
    // Measured on the binary of v2.0.19.
    if name == "ObjSetBase" && message.starts_with("Expected an Object but got") {
        return values.get(1).map(crate::runtime::the_extra_of_the_value);
    }
    // The button of a `MouseClick` is the first parameter, and the value
    // that the refusal carries has the space at the end of it cut.
    //
    // Measured on the binary of v2.0.19: "Left " is refused
    // with the "Left" in the `Extra`, and "  nonsense  " with the
    // " nonsense" in it.
    if name == "MouseClick" && message == "Parameter #1 of MouseClick is invalid." {
        return values
            .first()
            .map(|value| value.to_text().trim_end().to_string());
    }
    // The failure of a copy or of a move of a file carries the number of
    // the files that failed.
    //
    // Measured on the binary of v2.0.19: the copy of a file
    // that is not there fails with "Failed", and the `Extra` of the failure
    // is 1.
    if matches!(name, "FileCopy" | "FileMove") && message == "Failed" {
        return Some("1".to_string());
    }
    // The target of a `StrPut` is a buffer, and a buffer that cannot hold
    // the text is refused with the kind of the value in the `Extra`: the
    // name of the class, and not the text of the object.
    //
    // Measured on the binary of v2.0.19.
    if name == "StrPut"
        && message == "Parameter #2 of StrPut is invalid."
        && matches!(values.get(1), Some(Value::Object(_)))
    {
        return Some("Buffer".to_string());
    }
    if message != "Invalid option." {
        return None;
    }
    match name {
        "InputBox" => {
            let options = values
                .get(2)
                .map(|value| value.to_text())
                .unwrap_or_default();
            crate::dialogs::the_option_that_failed(&options)
        }
        // The options of a file are in the second parameter of the read and
        // in the third one of the write.
        "FileRead" => {
            let options = values
                .get(1)
                .map(|value| value.to_text())
                .unwrap_or_default();
            crate::files::the_option_that_failed(&options, true)
        }
        "FileAppend" => {
            let options = values
                .get(2)
                .map(|value| value.to_text())
                .unwrap_or_default();
            crate::files::the_option_that_failed(&options, false)
        }
        _ => None,
    }
}

/// The value that a native call refused.
///
/// The arguments of a native call are the target, and then the pairs of a
/// type and of a value. The value that does not have the kind of its type
/// is the one that the call refused.
pub(super) fn the_extra_of_a_native_call(values: &[Value]) -> Option<String> {
    let mut index = 1;
    while index + 1 < values.len() {
        let Value::Text(kind) = &values[index] else {
            return None;
        };
        let value = &values[index + 1];
        let (kind, _) = crate::dll::parse_type(kind)?;
        let refused = if kind.is_text() {
            // A variable is the buffer of the text, and a text is a text.
            !matches!(value, Value::Text(_) | Value::Reference(_))
        } else if kind.is_float() {
            !matches!(value, Value::Float(_))
        } else if matches!(kind, NativeType::Ptr | NativeType::UPtr) {
            !matches!(value, Value::Int(_) | Value::Float(_) | Value::Object(_))
        } else {
            !matches!(value, Value::Int(_) | Value::Float(_))
        };
        if refused {
            return Some(value.to_text());
        }
        index += 2;
    }
    None
}

/// The built-in with this name, if the language has one, as a command.
///
/// A command may be written as a statement; a function may not.
pub fn find_command(name: &str) -> Option<&'static Builtin> {
    find(name).filter(|builtin| builtin.kind == BuiltinKind::Command)
}

/// The names of the built-ins, as the language spells them.
pub fn names() -> impl Iterator<Item = &'static str> {
    BUILTINS.iter().map(|builtin| builtin.name)
}


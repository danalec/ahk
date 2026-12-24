//! The AHK_H dialects: the contract of the names that the two forks add,
//! and the ones this round carries.
//!
//! The two releases of HotKeyIt -- `ahkdll-v1-release` (the v1.1.37.02
//! with the additions) and `ahkdll-v2-release` (the AHK_H 2.0-beta with
//! them) -- add names of their own to the plain dialects, and the plan to
//! carry them is [`docs/dialects/ahk-h-dialect.md`](../../../docs/dialects/ahk-h-dialect.md).
//! The gates are `--dialect=h1` and `--dialect=h2`, and the table below is
//! the part of the contract that the phase H1 carries.
//!
//! The table is generated from the releases by `scripts/measure-ahk-h.py`:
//! the pages of the CHM of each fork that the table of its base does not
//! carry, and the names of the export tables of the `x64w` binaries. A row
//! is `kind`, `class`, `name` and `dialect`, and the dialect is `h1`, `h2`
//! or `both`.
//!
//! **The semantics of the names below are the ones the CHM pages of the
//! fork write**, and the binaries of the two releases answer them behind
//! `scripts/h5-threads-probes/launcher.py`: the names of the phase H1 and
//! H2 that were probed are measured there (`scripts/h-chm-tail-probes/` and
//! `scripts/contract-close-probes/`), and the headless builds carry no
//! library, so a name that lives in one cannot be measured on them. The
//! places where the page leaves the answer open are written in the comment
//! of each handler, and the numbers of the pages are the Windows macros of
//! the API.
//!
//! **The function form is the one carried.** The pages of the fork give a
//! command form with an output variable as well (`ToInt var`), and the
//! function form (`int := ToInt(value)`) is the one that the table of this
//! module answers; the command form is left to the phase that carries the
//! commands of the fork.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::builtins::{Builtin, BuiltinKind, Parameter};
use crate::desktop::{TheNameOfAResource, TheResourceOfAFile};
use crate::runtime::{Reference, Runtime, RuntimeError, TypeName, Value};

pub mod sevenz_format;
pub mod sevenzip;
pub mod archive;

pub mod control;

pub mod createscript;

pub mod critical;

pub mod dynacall;

pub mod handles;

pub mod memory;

pub mod native;

pub mod objdump;

pub mod pe_write;

pub mod proxy;

pub mod run;

pub mod splash;

pub mod struct_def;

pub mod struct_object;

pub mod struct_types;

pub mod threads;

pub mod winapi;

pub mod zip;

/// The contract of the two forks: `kind`, `class`, `name`, `dialect`.
pub const SURFACE: &str = include_str!("../reference/ahk-h.surface.tsv");

/// The names of the contract that the phase H1 answers.
pub static BUILTINS: &[Builtin] = &[
    Builtin {
        name: "ToChar",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: to_integer,
    },
    Builtin {
        name: "ToUChar",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: to_integer,
    },
    Builtin {
        name: "ToShort",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: to_integer,
    },
    Builtin {
        name: "ToUShort",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 3,
        parameters: &[Parameter::Value],
        handler: to_integer,
    },
    Builtin {
        name: "ToInt",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 4,
        parameters: &[Parameter::Value],
        handler: to_integer,
    },
    Builtin {
        name: "ToUInt",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 5,
        parameters: &[Parameter::Value],
        handler: to_integer,
    },
    Builtin {
        name: "HIBYTE",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: the_part_of_a_number,
    },
    Builtin {
        name: "LOBYTE",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 1,
        parameters: &[Parameter::Value],
        handler: the_part_of_a_number,
    },
    Builtin {
        name: "HIWORD",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 2,
        parameters: &[Parameter::Value],
        handler: the_part_of_a_number,
    },
    Builtin {
        name: "LOWORD",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 3,
        parameters: &[Parameter::Value],
        handler: the_part_of_a_number,
    },
    Builtin {
        name: "MAKEWORD",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: make_a_number,
    },
    Builtin {
        name: "MAKELONG",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: make_a_number,
    },
    Builtin {
        name: "MAKEWPARAM",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: make_a_number,
    },
    Builtin {
        name: "MAKELPARAM",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: make_a_number,
    },
    Builtin {
        name: "MAKELRESULT",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: make_a_number,
    },
    Builtin {
        name: "MAKELANGID",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: make_an_id,
    },
    Builtin {
        name: "MAKELCID",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 1,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: make_an_id,
    },
    Builtin {
        name: "Between",
        kind: BuiltinKind::Function,
        min: 3,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: between,
    },
    Builtin {
        name: "Cast",
        kind: BuiltinKind::Function,
        min: 3,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: cast,
    },
    Builtin {
        name: "BinToHex",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: bin_to_hex,
    },
    Builtin {
        name: "HexToBin",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Reference, Parameter::Value],
        handler: hex_to_bin,
    },
    Builtin {
        name: "IsBOM",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: is_bom,
    },
    Builtin {
        name: "DirGetParent",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: dir_get_parent,
    },
    Builtin {
        name: "GetEnv",
        kind: BuiltinKind::Function,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[],
        handler: get_env,
    },
    Builtin {
        name: "ErrorMessage",
        kind: BuiltinKind::Function,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: error_message,
    },
    Builtin {
        name: "StrBuf",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: str_buf,
    },
    Builtin {
        name: "FileReplace",
        kind: BuiltinKind::Function,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: file_replace,
    },
    Builtin {
        name: "StrPutVar",
        kind: BuiltinKind::Function,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Output, Parameter::Value],
        handler: str_put_var,
    },
    Builtin {
        name: "ObjByRef",
        kind: BuiltinKind::Function,
        min: 1,
        max: 8,
        variant: 0,
        parameters: &[
            Parameter::Output,
            Parameter::Output,
            Parameter::Output,
            Parameter::Output,
            Parameter::Output,
            Parameter::Output,
            Parameter::Output,
            Parameter::Output,
        ],
        handler: obj_by_ref,
    },
    Builtin {
        name: "Swap",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Output, Parameter::Output],
        handler: swap,
    },
    Builtin {
        name: "GetProcessParameter",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: get_process_parameter,
    },
    Builtin {
        name: "WinGetPIDList",
        kind: BuiltinKind::Function,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: win_get_pid_list,
    },
    // The commands of the v1 that the v2-H carries: the handlers are the
    // ones of the v1 dialect, and the rows are the v2-H's alone.
    // `SplashTextOff` has no page of its own in the CHM of the release -- the
    // generator makes no row for it -- so it is not here: the lookup answers
    // only the names of the contract. The command of the v1-H that has no row
    // under the h1 is in `THE_H1`.
    // `SplashImage` is a function under the h2: **measured on the release of
    // the v2-H**, the name is a function of the library of the resources
    // there (`*LIB\SPLASHIMAGE.AHK`, and the name reads as a `Func`), so the
    // row of the h2 is the function below and the h1 keeps its own command.
    Builtin {
        name: "SplashImage",
        kind: BuiltinKind::Function,
        // The arity is answered by the handler: the messages of the arity of
        // the release are the ones of a function of a script -- "Missing a
        // required parameter." and "Too many parameters passed to function."
        // -- and not the ones of a built-in.
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: splash::splash_image_of_the_h2,
    },
    Builtin {
        name: "EnvUpdate",
        kind: BuiltinKind::Command,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: crate::v1::env_update,
    },
    Builtin {
        name: "Progress",
        kind: BuiltinKind::Command,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: crate::v1::families::progress,
    },
    Builtin {
        name: "SplashTextOn",
        kind: BuiltinKind::Command,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: crate::v1::families::splash_text_on,
    },
    // The three names of the page `Object features` that make a collection
    // that keeps the order of the writes. The page documents them inside
    // another page, which the generator does not read: `THE_NAMES_OF_A_PAGE`
    // of `scripts/measure-ahk-h.py` carries the three rows in a table of its
    // own, the way `THE_CLASSES` carries `JSON`.
    Builtin {
        name: "UMap",
        kind: BuiltinKind::Function,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: u_map,
    },
    Builtin {
        name: "UArray",
        kind: BuiltinKind::Function,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: u_array,
    },
    Builtin {
        name: "UObject",
        kind: BuiltinKind::Function,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[],
        handler: u_object,
    },
    Builtin {
        name: "Struct",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: a_struct,
    },
    Builtin {
        name: "sizeof",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: sizeof_the_struct,
    },
    // The handles of the phase H3. The pages write the variable itself in
    // the two gates -- `GetVar(var)` and `Alias(refvar, var)`, without the
    // `&` of the v2 -- so the parameter is the output shape of the v1: the
    // runtime hands the handler the reference of the variable, and a text
    // in its place arrives as the name of one.
    Builtin {
        name: "GetVar",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Output, Parameter::Value],
        handler: get_var,
    },
    Builtin {
        name: "FindFunc",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: find_func,
    },
    Builtin {
        name: "FindLabel",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: find_label,
    },
    Builtin {
        name: "Alias",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Output, Parameter::Output],
        handler: alias,
    },
    // The native-call family of the phase H4. The three take any number
    // of arguments: the defaults of the parameters follow the definition
    // in `DynaCall` and in `MCodeH`, and the arguments of the function
    // follow its name in `WinApi`.
    Builtin {
        name: "DynaCall",
        kind: BuiltinKind::Function,
        min: 1,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: dyna_call,
    },
    Builtin {
        name: "MCodeH",
        kind: BuiltinKind::Function,
        // The definition is a parameter that must be there: the built-in
        // `MCodeH` of both forks has the signature of the library
        // `MCodeH(h, def, p*)` that the binaries carry (the h2 even titles
        // its errors `*LIB\MCODEH.AHK`). Measured 2026-12-16: the call with
        // the definition that is missing is refused by the load under the
        // h1 -- the fork resolves the name from its library, and the check
        // of the load covers a function of a library -- and thrown at the
        // creation under the h2. The tree refuses the call at the load with
        // the same check, and the run of the h2 lands here with the throw.
        min: 2,
        max: 255,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: m_code,
    },
    // The object of a class that a dll serves without an entry in the
    // registry: the handle of the module, the class, and the interface
    // that may be left out.
    Builtin {
        name: "ComObjDll",
        kind: BuiltinKind::Function,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: com_obj_dll,
    },
    // The archives, the cipher and the dump of the phase H6, in the shape
    // the pages give them under the h2: the bytes of an answer are a
    // `Buffer`. The names whose page of the h1 writes a variable have their
    // shape of the h1 in `THE_H1`, and the handler is the same.
    Builtin {
        name: "ZipCreateFile",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: archive::zip_create_file,
    },
    Builtin {
        name: "ZipAddFile",
        kind: BuiltinKind::Function,
        min: 2,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: archive::zip_add_file,
    },
    Builtin {
        name: "ZipAddFolder",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: archive::zip_add_folder,
    },
    Builtin {
        name: "ZipCloseFile",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: archive::zip_close_file,
    },
    Builtin {
        name: "ZipCreateBuffer",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: archive::zip_create_buffer,
    },
    Builtin {
        name: "ZipAddBuffer",
        kind: BuiltinKind::Function,
        min: 2,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value, Parameter::Value],
        handler: archive::zip_add_buffer,
    },
    Builtin {
        name: "ZipCloseBuffer",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: archive::zip_close_buffer,
    },
    Builtin {
        name: "ZipOptions",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: archive::zip_options,
    },
    // The row of `ZipCompressionLevel` is the one of the h1: under the h2
    // the level is the variable `A_ZipCompressionLevel`.
    Builtin {
        name: "ZipCompressionLevel",
        kind: BuiltinKind::Function,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: archive::zip_compression_level,
    },
    Builtin {
        name: "ZipInfo",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: archive::zip_info,
    },
    Builtin {
        name: "ZipRawMemory",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: archive::zip_raw_memory,
    },
    Builtin {
        name: "UnZipRawMemory",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: archive::un_zip_raw_memory,
    },
    Builtin {
        name: "UnZip",
        kind: BuiltinKind::Function,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: archive::un_zip,
    },
    Builtin {
        name: "UnZipBuffer",
        kind: BuiltinKind::Function,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: archive::un_zip_buffer,
    },
    // `CryptAES(Buffer, Password [, EncryptOrDecrypt, Algorithm])`, or
    // `CryptAES(AddressOrText, Size, Password [, EncryptOrDecrypt, Algorithm])`:
    // the answer is a `Buffer`, and the empty text when the key cannot be
    // derived (`BIF1(CryptAES, 2, 5)` of `source/script.cpp`).
    Builtin {
        name: "CryptAES",
        kind: BuiltinKind::Function,
        min: 2,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: archive::crypt_aes,
    },
    Builtin {
        name: "ObjDump",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: archive::obj_dump,
    },
    Builtin {
        name: "ObjLoad",
        kind: BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: archive::obj_load,
    },
    Builtin {
        name: "SevenZip",
        kind: BuiltinKind::Function,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: sevenzip::builtin_call,
    },
    // The resources of the phase H7. The five are the functions of the
    // resource library of the fork, read out of the `LIB\*.AHK` resources
    // of the two release binaries; the h2 has no place that writes a
    // variable in them, and `ResPut` takes the reference of the v2 for the
    // `&data` of its library.
    Builtin {
        name: "ResExist",
        kind: BuiltinKind::Function,
        min: 2,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: res_exist,
    },
    Builtin {
        name: "ResGet",
        kind: BuiltinKind::Function,
        min: 2,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: res_get,
    },
    Builtin {
        name: "ResPut",
        kind: BuiltinKind::Function,
        min: 4,
        max: 6,
        variant: 0,
        parameters: &[
            Parameter::Reference,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: res_put,
    },
    Builtin {
        name: "ResPutFile",
        kind: BuiltinKind::Function,
        min: 3,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: res_put_file,
    },
    Builtin {
        name: "ResDelete",
        kind: BuiltinKind::Function,
        min: 2,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: res_delete,
    },
    // The memory module of the fork. The seven are under both gates, and
    // `ResourceLoadLibrary` under the h1 alone: the row of the contract
    // says so, and the table of the built-ins is read with the gate.
    //
    // The arities are the ones measured on the binaries of the fork: the
    // v1-H takes six parameters for the `MemoryLoadLibrary` and the v2-H
    // takes six as well (the two forks share the code of it), five for the
    // `MemoryLoadString` and four for the `MemoryFindResource`.
    Builtin {
        name: "MemoryLoadLibrary",
        kind: BuiltinKind::Function,
        min: 1,
        max: 6,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: memory::memory_load_library,
    },
    Builtin {
        name: "MemoryGetProcAddress",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: memory::memory_get_proc_address,
    },
    Builtin {
        name: "MemoryFreeLibrary",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: memory::memory_free_library,
    },
    Builtin {
        name: "MemoryFindResource",
        kind: BuiltinKind::Function,
        min: 3,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: memory::memory_find_resource,
    },
    Builtin {
        name: "MemorySizeofResource",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: memory::memory_size_of_resource,
    },
    Builtin {
        name: "MemoryLoadResource",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: memory::memory_load_resource,
    },
    Builtin {
        name: "MemoryLoadString",
        kind: BuiltinKind::Function,
        min: 2,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: memory::memory_load_string,
    },
    Builtin {
        name: "ResourceLoadLibrary",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: memory::resource_load_library,
    },
    // `NewThread(script, params, title, wait, library)` of the v2-H: the
    // row of the contract is the one of the h2 alone. **Measured**: the
    // five parameters of the page load (`probe-h2-arity5` answered a thread
    // with the id 40672), and a call with six arguments is refused at the
    // load (`probe-h2-arity6` wrote no line at all).
    Builtin {
        name: "NewThread",
        kind: BuiltinKind::Function,
        min: 0,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: new_thread,
    },
    // `ThreadObj(script, cmdLine, title)` of the v2-H: the same thread with
    // the property syntax of the fork. **Measured**: the three parameters of
    // the library load, and a call with four arguments is refused at the
    // load (`d6-threadobj-arity4`); the release of the v1-H refuses the name
    // at the load with "Call to nonexistent function." (`d6-h1-threadobj`).
    // The row of the contract gives the name to the h2 alone.
    Builtin {
        name: "ThreadObj",
        kind: BuiltinKind::Function,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: thread_obj,
    },
    // `ObjShare(obj)` of the two releases: the number of a marshalled
    // object for an object, and the proxy of that object for the number.
    // **Measured** on the v2-H (`d6-names`) and on the v1-H
    // (`d6-h1-objshare`): the call of the name works in both releases
    // without the library included by hand.
    Builtin {
        name: "ObjShare",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: obj_share,
    },
    // `CriticalSection(cs := 0)` of the two releases: the address of a
    // critical section of the machine, in `crate::h::critical`. **Measured**
    // on both releases: the name is a function of a script without
    // `#Include`, and it is not in the table of the functions of the script
    // (`IsFunc` is 0 on the v1-H and the read of the v2-H answers "Variable
    // not found.").
    Builtin {
        name: "CriticalSection",
        kind: BuiltinKind::Function,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: critical::critical_section,
    },
    // `CriticalObject(obj := "", mode := 0)` of the two releases: the object
    // that takes a critical section of the machine around every access of
    // the members of the object it wraps, in `crate::h::critical`. **Measured**
    // on both releases: the name is a function of a script, the two modes
    // answer the two numbers of the object and of the section, the mode 3 and
    // the two numbers answer an object, no argument answers a new object, and
    // a first parameter that is no object hangs the v1-H and is refused by the
    // v2-H with "Parameter #1 invalid.".
    Builtin {
        name: "CriticalObject",
        kind: BuiltinKind::Function,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value],
        handler: critical::critical_object,
    },
    // `CreateScript(Script, ScriptPath, Password)` of the two releases: the
    // text of a script, the span of two labels of the file of the script and
    // the text of a function of the script or of a file it includes, in
    // `crate::h::createscript`. **Measured** on both releases: the name is a
    // function of a script, the v1-H takes two parameters and the v2-H takes
    // three, the path and the password do not change the answer, and the
    // numbers of the parameters are refused by both.
    Builtin {
        name: "CreateScript",
        kind: BuiltinKind::Function,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value],
        handler: createscript::create_script,
    },
    // The final three names of H7 (`docs/design/ahk2exe-design.md`, phase E0):
    // resource-only PE32+ DLL creation, in-memory binary execution, and dynamic
    // child-runner launch via stdin. Gated strictly to `h1` and `h2`.
    Builtin {
        name: "ResDllCreate",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: run::res_dll_create,
    },
    Builtin {
        name: "BinRun",
        kind: BuiltinKind::Function,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: run::bin_run,
    },
    Builtin {
        name: "DynaRun",
        kind: BuiltinKind::Function,
        min: 1,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: run::dyna_run,
    },
];

/// The names whose shape is carried in one gate of the two the contract
/// gives them, and the gate.
///
/// No name of the built-ins is left in this table: the write-back of the
/// v1 is the `Parameter::Output` of `THE_H1`, and the handler is the one
/// of the h2.
const THE_SHAPE_OF_ONE_GATE: &[(&str, &str)] = &[];

/// The entries of the names that write a variable, in the shape of the h1.
///
/// The v1 writes the variable of a call through `Parameter::Output`: the
/// runtime turns the name into the same `Value::Reference` that the v2
/// spells `&var`, so the handler is the one of the h2 and only the table
/// of the parameters is another one.
///
/// The last entry is the one command of the v1-H that the contract has no
/// row for under the h1 (`SplashImage`): the h1 answers it and the h2 does
/// not see it, which is what the two binaries answer.
///
/// A place that is an output in this table is the variable of the script
/// when the script writes a name bare, and any other argument in it is
/// evaluated: `&var` arrives as the address, the way `NumGet` takes a
/// variable or an address. A place that is an output because the page
/// writes "variable or address" may be one that wants a value after all --
/// the place of the item of `UnZipBuffer` when the archive is an address,
/// where a variable is read as its text -- and the handler of the archives
/// reads a reference as the value of the variable unless the place is one
/// the bytes go into.
pub static THE_H1: &[Builtin] = &[
    Builtin {
        name: "HexToBin",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Output, Parameter::Value],
        handler: hex_to_bin,
    },
    Builtin {
        name: "FindFunc",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: find_func,
    },
    Builtin {
        name: "FindLabel",
        kind: BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[Parameter::Value],
        handler: find_label,
    },
    // `ZipAddBuffer(ZipHandle, Address, Size, FileName)`: an exception is
    // thrown when the handle is zero or the data was not added.
    Builtin {
        name: "ZipAddBuffer",
        kind: BuiltinKind::Function,
        min: 4,
        max: 4,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Value, Parameter::Value, Parameter::Value],
        handler: archive::zip_add_buffer,
    },
    // `ZipCloseBuffer(ZipHandle, OutputVar)`: the archive goes into the
    // variable, and the size is answered.
    Builtin {
        name: "ZipCloseBuffer",
        kind: BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[Parameter::Value, Parameter::Output],
        handler: archive::zip_close_buffer,
    },
    // `ZipRawMemory(Address, Size [, VariableOrAddress, Password])`: the
    // page shows a variable written bare in the place of the address.
    Builtin {
        name: "ZipRawMemory",
        kind: BuiltinKind::Function,
        min: 2,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Output,
            Parameter::Value,
            Parameter::Output,
            Parameter::Value,
        ],
        handler: archive::zip_raw_memory,
    },
    // `UnZipRawMemory(Address, Size [, OutputVar, Password])`: the output
    // is "a variable ... or an address (a number greater than 1024)".
    Builtin {
        name: "UnZipRawMemory",
        kind: BuiltinKind::Function,
        min: 2,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Output,
            Parameter::Value,
            Parameter::Output,
            Parameter::Value,
        ],
        handler: archive::un_zip_raw_memory,
    },
    // `UnZipBuffer(ZipFileName [, Item, OutputVar, Password])`, or the same
    // with an address and its size first: the item moves one place, and
    // the two places after it are outputs so that the variable of the
    // output is the reference of it in either form.
    Builtin {
        name: "UnZipBuffer",
        kind: BuiltinKind::Function,
        min: 1,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Output,
            Parameter::Output,
            Parameter::Value,
        ],
        handler: archive::un_zip_buffer,
    },
    // `CryptAES(AddressOrVar, Size, password [, EncryptOrDecrypt, Algorithm])`:
    // "Variable or memory address of data". The answer is the size, or the
    // empty text when the key cannot be derived.
    Builtin {
        name: "CryptAES",
        kind: BuiltinKind::Function,
        min: 3,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Output,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: archive::crypt_aes,
    },
    // `ObjDump(Object, OutputVar [, Mode, Password])`, or
    // `ObjDump(FilePath, Object [, Mode, Password])`.
    // Measured on AHK_H v1.1.37.02-H (`ahk-mcp` `h-v1`): `IsFunc("ObjDump") == 2` (`min == 1`).
    Builtin {
        name: "ObjDump",
        kind: BuiltinKind::Function,
        min: 1,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Output,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: archive::obj_dump,
    },
    // The two resources of the phase H7 that write a variable of the v1:
    // `ResGet(ByRef data, Executable, Name [, Type, Language])` and
    // `ResPut(ByRef data, Size, Executable, Name [, Type, Language])`.
    Builtin {
        name: "ResGet",
        kind: BuiltinKind::Function,
        min: 3,
        max: 5,
        variant: 0,
        parameters: &[
            Parameter::Output,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: res_get,
    },
    Builtin {
        name: "ResPut",
        kind: BuiltinKind::Function,
        min: 4,
        max: 6,
        variant: 0,
        parameters: &[
            Parameter::Output,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: res_put,
    },
    // The control object of the phase H5. `AhkExported()` is the library
    // script of the fork that hands over the object whose members are the
    // exports of the executable: the two binaries refuse the name as a
    // function of a script, and the tree answers it the way the library of
    // the fork does. `AhkThread` is the other name the release of the v1-H
    // answers as a function of a script -- the library is in the resources
    // of the executable -- and `NewThread` is the name the release of the
    // v2-H reads as a variable that has no value and that the tree answers
    // itself.
    Builtin {
        name: "AhkExported",
        kind: BuiltinKind::Function,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[],
        handler: ahk_exported,
    },
    // `AhkThread(s, p, IsFile, dll)`: the library of the release of the
    // v1-H declares four parameters, and the v1 refuses at the load a call
    // with more arguments than the function declares -- the five of the
    // page (`ScriptOrFile, Params, Title, ScriptIsFile, DllToUse`) are
    // refused. The third place is `IsFile`: a title there takes the branch
    // of the file and the module fails to load.
    Builtin {
        name: "AhkThread",
        kind: BuiltinKind::Function,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: ahk_thread,
    },
    // The command of the v1-H that the contract has no row for under the
    // h1: `SplashImage`. Its shape is the one of the `Progress` of the v1
    // (`Off|ImageFile, |Options, SubText, MainText, Title, Font,
    // FutureUse`), the handler is in `splash`, and the h2 does not see it.
    Builtin {
        name: "SplashImage",
        kind: BuiltinKind::Command,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
            Parameter::Value,
        ],
        handler: splash::splash_image,
    },
];

/// `AhkExported()`: the control object of the thread the script runs on.
///
/// Measured on the binary of the v1-H through the library of the fork: the
/// object carries `addScript`, `addFile` and `ahkExec`, and it has no
/// `ahkReady`. The members it answers, and the reason of the ones that were
/// not measured, are in `crate::h::control`.
fn ahk_exported(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(crate::h::threads::the_control_object(
        0,
        crate::h::threads::THE_EXPORTED,
    ))
}

/// The name of a path: what comes after the last separator.
#[cfg(feature = "std")]
fn the_name_of_a_path(path: &str) -> String {
    match path.rsplit(['\\', '/']).next() {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => path.to_string(),
    }
}

/// The text of the argument at the place; the empty text when it is not
/// there.
#[cfg(feature = "std")]
fn the_text_of_the_argument(values: &[Value], index: usize) -> String {
    match values.get(index) {
        None | Some(Value::Unset | Value::Skipped) => String::new(),
        Some(value) => value.to_text(),
    }
}

/// Whether the first parameter of `AhkThread` is a number: the library of
/// the v1-H starts no thread then, and answers the exports of a module that
/// runs nothing.
///
/// **Measured** (`probe-h1-numeric`): `AhkThread(0)` and `AhkThread("5")`
/// answer an object with no `hThread`, `ahkReady` 0 and an empty
/// `ahkgetvar`; `AhkThread()` and `AhkThread("#Persistent`n#NoTrayIcon",
/// "", 0)` start a thread; `AhkThread("")` starts one as well
/// (`probe-h1-extra`).
#[cfg(feature = "std")]
fn the_first_parameter_is_a_number(values: &[Value]) -> bool {
    match values.first() {
        None | Some(Value::Unset | Value::Skipped) => false,
        Some(value) => {
            let text = value.to_text();
            !text.is_empty() && value.to_number().is_some()
        }
    }
}

/// Whether the third parameter of `AhkThread` asks for the branch of the
/// file: a number that is not zero, or any other value that is not empty.
///
/// **Measured**: with a title in the place of `IsFile` the library takes
/// the branch of the file and the module fails to load, and `hThread` and
/// `ahkReady` answer the empty text.
#[cfg(feature = "std")]
fn the_third_parameter_is_a_file(values: &[Value]) -> bool {
    match values.get(2) {
        None | Some(Value::Unset | Value::Skipped) => false,
        Some(value) => match value.to_number() {
            Some(number) => number != 0.0,
            None => !value.to_text().is_empty(),
        },
    }
}

/// `AhkThread(s, p, IsFile, dll)`: a thread of the script, in the process
/// of the tree.
///
/// The thread runs the script `s` -- a text, or the path of a file when
/// `IsFile` is not zero -- with the words of `p` as its parameters (`%1%`
/// .. `%n%` and `%0%` under the v1-H, `A_Args` under the v2-H). The tree
/// runs the thread in the process of the script, the way the fork does when
/// no library is asked for; the fourth parameter, the DLL to use, is
/// refused with the reason.
#[cfg(feature = "std")]
fn ahk_thread(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    use crate::h::threads::live::{TheScript, TheThread, start_a_thread};
    let dll = the_text_of_the_argument(values, 3);
    if !dll.is_empty() {
        return Err(RuntimeError {
            message: crate::h::threads::the_reason_of_a_library().to_string(),
            line,
        });
    }
    if the_first_parameter_is_a_number(values) {
        let main = rt.the_h_thread();
        let record = TheThread::a_record_of_no_thread(&main);
        return Ok(crate::h::control::the_object_of_a_thread(&record, true));
    }
    let asked = the_text_of_the_argument(values, 0);
    let text = if asked.is_empty() {
        crate::h::threads::AN_EMPTY_SCRIPT.to_string()
    } else {
        asked
    };
    let is_file = the_third_parameter_is_a_file(values);
    // Measured: a thread of the v1-H has the title of the script that hosts
    // it, and a thread of a file reports the name of that file.
    let title = if is_file {
        the_name_of_a_path(&text)
    } else {
        match rt.script_path() {
            Some(path) => the_name_of_a_path(path),
            None => crate::h::threads::A_DEFAULT_TITLE.to_string(),
        }
    };
    let script = TheScript {
        text,
        is_file,
        args: crate::h::threads::the_parameters_of_a_command_line(&the_text_of_the_argument(values, 1)),
        title,
    };
    let record = start_a_thread(rt, script, true);
    Ok(crate::h::control::the_object_of_a_thread(&record, true))
}

/// `AhkThread` without the std of the tree: there is no thread to start.
#[cfg(not(feature = "std"))]
fn ahk_thread(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Err(crate::h::threads::the_threads_need_the_std())
}

/// `NewThread(script, params, title, wait, library)`: a thread of the
/// script, in the process of the tree.
///
/// The title is the third parameter and `AutoHotkey` when none is given;
/// the `Wait` makes the call wait for the thread to begin -- the tree waits
/// for a bounded time, where the library of the fork waits without an end
/// and puts a line before the script of the thread. The empty script runs
/// the text `Persistent`, which is what the export of the v2-H takes when
/// it is given no script. The fifth parameter, the library, is refused with
/// the reason.
#[cfg(feature = "std")]
fn new_thread(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    use crate::h::threads::live::{TheScript, start_a_thread};
    let library = the_text_of_the_argument(values, 4);
    if !library.is_empty() {
        return Err(RuntimeError {
            message: crate::h::threads::the_reason_of_a_library().to_string(),
            line,
        });
    }
    let asked = the_text_of_the_argument(values, 0);
    let text = if asked.is_empty() {
        "Persistent".to_string()
    } else {
        asked
    };
    let given = the_text_of_the_argument(values, 2);
    let title = if given.is_empty() {
        crate::h::threads::A_DEFAULT_TITLE.to_string()
    } else {
        given
    };
    let wait = match values.get(3) {
        None | Some(Value::Unset | Value::Skipped) => 1,
        Some(value) => value.to_number().unwrap_or(1.0) as i64,
    };
    let script = TheScript {
        text,
        is_file: false,
        args: crate::h::threads::the_parameters_of_a_command_line(&the_text_of_the_argument(values, 1)),
        title,
    };
    let record = start_a_thread(rt, script, wait != 0);
    Ok(crate::h::control::the_object_of_a_thread(&record, false))
}

/// The text of the argument at the place; the empty text when it is not
/// there. The calls of the threads and of the proxy of the decision D6 read
/// their arguments with it.
#[cfg(feature = "std")]
pub(crate) fn the_text_of_the_argument_of_a_thread(values: &[Value], index: usize) -> String {
    match values.get(index) {
        None | Some(Value::Unset | Value::Skipped) => String::new(),
        Some(value) => value.to_text(),
    }
}

/// `ThreadObj(script, cmdLine, title)`: the proxy of the thread, in
/// `crate::h::proxy`.
fn thread_obj(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    crate::h::proxy::thread_obj(rt, values, line)
}

/// `ObjShare(obj)`: the number of a marshalled object, and the proxy of
/// that object for the number, in `crate::h::proxy`.
fn obj_share(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    crate::h::proxy::obj_share(rt, values, line)
}

/// `NewThread` without the std of the tree: there is no thread to start.
#[cfg(not(feature = "std"))]
fn new_thread(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Err(crate::h::threads::the_threads_need_the_std())
}

/// The names of the contract whose code is in the tree and whose answer is
/// not the one of the fork yet: the surface must not print a value for them,
/// and a script that calls one is refused the way a name the tree does not
/// carry is refused.
///
/// * `WinApi` is no name of the fork: **measured on the two releases**, the
///   v1-H refuses the call at the load with "Call to nonexistent function."
///   and the v2-H reads it as a variable that was never assigned, and the
///   page documents only `OutputVar := Function(Arg1, Arg2, ...)` -- the
///   names of the table are called directly, which the tree does
///   (`source/script.cpp:9618-9815`). The tree answered
///   `WinApi("Function", arguments...)` beside them, and that form is not
///   carried.
///
/// `A_ScriptStruct` and `A_GlobalStruct` are carried: they answer the handle
/// of the script and of its globals that the decision D2 of the plan asks
/// for, which is an object of the class `Handle` and not the address of
/// `g_script` and of `g` that the fork answers (`source/lib/vars.cpp` of the
/// v2). A `Struct` over one of them is told the reason.
const THE_NAMES_THAT_ARE_NOT_CARRIED: &[&str] = &["winapi"];

/// The names of the h1 that the contract has no row for.
///
/// `SplashImage` is a command of the binary of the v1-H, and the CHM of that
/// release has no page for it, so `scripts/measure-ahk-h.py` writes no row
/// of the h1: the only row of the contract is the one of the v2-H. The
/// binary is the authority, so the h1 answers the command out of `THE_H1`.
/// **Measured on the release of the v2-H**, the name is a function of the
/// library of the resources there (`*LIB\SPLASHIMAGE.AHK`, and the name
/// reads as a `Func`), which the h2 carries in `BUILTINS`.
const THE_NAMES_OF_THE_H1_WITHOUT_A_ROW: &[&str] = &["splashimage"];

/// The rows of the contract that are no names of the fork: the name in the
/// lower case, the gate, and the measured reason the surface answers with.
///
/// **Measured on the two releases and on the tree** -- the probes are in
/// `scripts/contract-close-probes`, and the answers of the releases and of
/// the tree are the files beside them. A row is here when the fork has no
/// function, no command and no directive of the name, and the tree answers
/// the refusals the fork answers: there is nothing to carry.
const THE_NAMES_THAT_ARE_NO_NAMES_OF_THE_FORK: &[(&str, &str, &str)] = &[
    (
        "winapi",
        "h1",
        "measured on the two releases: the v1-H has no function and no command of this name -- it refuses the call at the load with \"Call to nonexistent function.\" and the command with \"This line does not contain a recognized action.\" -- and the tree answers the same two refusals. The page of the fork documents only `OutputVar := Function(Arg1, Arg2, ...)`, a name of its table called directly, which the release and the tree both answer (`IsWindowVisible(0)` is 0 in the two of them)",
    ),
    (
        "winapi",
        "h2",
        "measured on the two releases: the v2-H reads the name as a variable that was never assigned -- \"This variable has not been assigned a value. Specifically: global WinApi\", with the warning of the load beside it -- and refuses the command with \"Function calls require a space or \"(\".\", and the tree answers the same two refusals (the text of its read is the one of the v2.0.33, \"This global variable has not been assigned a value.\", where the fork writes no \"global\"). The page of the fork documents only `OutputVar := Function(Arg1, Arg2, ...)`, a name of its table called directly, which the release and the tree both answer (`IsWindowVisible(0)` is 0 in the two of them)",
    ),
    (
        "setnumscrollcapslockstate",
        "h1",
        "measured on the two releases: the v1-H has no function and no command of this name -- it refuses the call at the load with \"Call to nonexistent function.\" and the command with \"This line does not contain a recognized action.\" -- and the tree answers the same two refusals. Its page is the page of `SetCapsLockState`, `SetNumLockState` and `SetScrollLockState`",
    ),
    (
        "#allowsamelinecomments",
        "h1",
        "measured on the two releases: the v1-H refuses this directive at the load with \"This line does not contain a recognized action.\" (its page says that the directive was removed in v1.1.09), and the tree refuses it with the same text",
    ),
];

/// The rows of the contract that are to do because the tree and the releases
/// diverge: the name in the lower case, the gate, and the measured reason
/// the surface answers with.
///
/// Empty since phase E0 of `docs/design/ahk2exe-design.md` carried `BinRun` and
/// `ResDllCreate` (alongside `DynaRun`) under both `h1` and `h2` gates over
/// [`pe_write`] and [`run`].
const THE_NAMES_THAT_ARE_TO_DO: &[(&str, &str, &str)] = &[];

/// The reason of a row that is no name of the fork, when the row is one.
pub(crate) fn the_reason_of_a_name_that_is_no_name(
    name: &str,
    gate: &str,
) -> Option<&'static str> {
    the_reason_of_the_table(THE_NAMES_THAT_ARE_NO_NAMES_OF_THE_FORK, name, gate)
}

/// The measured reason of a row that is to do, when the row is one.
pub(crate) fn the_reason_of_a_row_that_is_to_do(name: &str, gate: &str) -> Option<&'static str> {
    the_reason_of_the_table(THE_NAMES_THAT_ARE_TO_DO, name, gate)
}

/// The reason of a row of a table: the name is compared in the lower case,
/// with or without the hash of a directive.
fn the_reason_of_the_table(
    table: &'static [(&'static str, &'static str, &'static str)],
    name: &str,
    gate: &str,
) -> Option<&'static str> {
    let wanted = name.to_lowercase();
    let bare = wanted.strip_prefix('#').unwrap_or(&wanted);
    table
        .iter()
        .find(|(row, of, _)| {
            *of == gate && (row.strip_prefix('#').unwrap_or(row) == bare)
        })
        .map(|(_, _, reason)| *reason)
}

/// The built-in of this name, when the phase H1 carries it and the row of
/// the contract is one of the gate.
///
/// The two gates share the table of the code, and the contract is what
/// says which name belongs to which gate: a name of `h2` is not a name of
/// the `h1`, and the parser and the runtime have to see the same thing the
/// surface prints. The one name the binary of a gate answers without a row
/// of the contract is in `THE_NAMES_OF_THE_H1_WITHOUT_A_ROW`.
pub fn the_builtin(name: &str, gate: &str) -> Option<&'static Builtin> {
    let wanted = name.to_lowercase();
    if THE_NAMES_THAT_ARE_NOT_CARRIED.contains(&wanted.as_str()) {
        return None;
    }
    // The h1 declares the names that write a variable with the output shape
    // of the v1 in `THE_H1`; the table of the rest is the one of the h2.
    if gate == "h1"
        && let Some(builtin) = THE_H1.iter().find(|builtin| {
            builtin.name.to_lowercase() == wanted
                && (the_row_is_of(builtin.name, gate)
                    || THE_NAMES_OF_THE_H1_WITHOUT_A_ROW.contains(&wanted.as_str()))
        })
    {
        return Some(builtin);
    }
    BUILTINS.iter().find(|builtin| {
        builtin.name.to_lowercase() == wanted
            && the_row_is_of(builtin.name, gate)
            && THE_SHAPE_OF_ONE_GATE.iter().all(|(only_name, only_gate)| {
                !builtin.name.eq_ignore_ascii_case(only_name) || *only_gate == gate
            })
    })
}

/// Whether the contract gives the name to the gate.
///
/// Every kind of row is read: a name of the fork may be a function, a
/// variable, a directive or a class.
fn the_row_is_of(name: &str, gate: &str) -> bool {
    for line in SURFACE.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') || line.starts_with("kind\t") {
            continue;
        }
        let mut fields = line.split('\t');
        let _kind = fields.next();
        let _class = fields.next();
        let Some(row_name) = fields.next() else {
            continue;
        };
        if !row_name.eq_ignore_ascii_case(name) {
            continue;
        }
        let only = fields.next().unwrap_or("both");
        return only == "both" || only == gate;
    }
    false
}

/// The number of an argument, and the message of the one that is not.
fn the_number(values: &[Value], index: usize, line: u32, name: &str) -> Result<f64, RuntimeError> {
    let value = values.get(index).cloned().unwrap_or(Value::Int(0));
    value.to_number_strict().map_err(|_| RuntimeError {
        message: crate::runtime::requires(index + 1, name, TypeName::Number, &value),
        line,
    })
}

/// The text of an argument, and the message of the one that is not.
fn the_text(values: &[Value], index: usize, line: u32) -> Result<String, RuntimeError> {
    let value = values.get(index).cloned().unwrap_or(Value::Unset);
    match value {
        Value::Text(text) => Ok(text.to_string()),
        other => Err(RuntimeError {
            message: crate::runtime::expected_type(TypeName::String, other.type_name()),
            line,
        }),
    }
}

/// The integer of a number, cut to the width of the type.
///
/// The page of the fork says "convert an integer to signed char type" and
/// names the Windows type: the number is cut to the width and read back
/// with the sign of the type.
fn cut(number: f64, bits: u32, signed: bool) -> i64 {
    // A shift by the width of the type is not one the machine has: the
    // 64-bit type is the whole of the number, and its mask is every bit.
    let mask = if bits == 64 {
        u64::MAX
    } else {
        (1u64 << bits) - 1
    };
    let raw = number as i64 as u64 & mask;
    if signed && bits < 64 {
        let sign = 1u64 << (bits - 1);
        if raw & sign != 0 {
            (raw | !mask) as i64
        } else {
            raw as i64
        }
    } else {
        raw as i64
    }
}

/// `ToChar`, `ToUChar`, `ToShort`, `ToUShort`, `ToInt` and `ToUInt`.
///
/// The variant is the width and the sign: 0 char, 1 uchar, 2 short,
/// 3 ushort, 4 int and 5 uint.
fn to_integer(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = match variant {
        0 => "ToChar",
        1 => "ToUChar",
        2 => "ToShort",
        3 => "ToUShort",
        4 => "ToInt",
        _ => "ToUInt",
    };
    let number = the_number(values, 0, line, name)?;
    let (bits, signed) = match variant {
        0 => (8, true),
        1 => (8, false),
        2 => (16, true),
        3 => (16, false),
        4 => (32, true),
        _ => (32, false),
    };
    Ok(Value::Int(cut(number, bits, signed)))
}

/// `HIBYTE`, `LOBYTE`, `HIWORD` and `LOWORD`.
///
/// The four are the macros of the Windows API over the number as a
/// 32-bit value: the high or the low half of it, of the width of a byte
/// or of a word.
fn the_part_of_a_number(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = match variant {
        0 => "HIBYTE",
        1 => "LOBYTE",
        2 => "HIWORD",
        _ => "LOWORD",
    };
    let number = the_number(values, 0, line, name)? as i64 as u32;
    let answer = match variant {
        0 => (number >> 8) & 0xFF,
        1 => number & 0xFF,
        2 => (number >> 16) & 0xFFFF,
        _ => number & 0xFFFF,
    };
    Ok(Value::Int(answer as i64))
}

/// `MAKEWORD`, and the four `MAKELONG`-shaped names.
///
/// The page of the fork says "creates a value ... by concatenating the
/// specified values", and the numbers of the API are the ones of the
/// macros: the low value in the low half and the high value in the high
/// half. **The sign of `MAKELONG` is not measured**: the tree answers the
/// value of the 32 bits, which is the one the API gives back in a `LONG`.
fn make_a_number(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = if variant == 0 { "MAKEWORD" } else { "MAKELONG" };
    let low = the_number(values, 0, line, name)? as i64;
    let high = the_number(values, 1, line, name)? as i64;
    let answer = if variant == 0 {
        ((low & 0xFF) | ((high & 0xFF) << 8)) & 0xFFFF
    } else {
        ((low & 0xFFFF) | ((high & 0xFFFF) << 16)) & 0xFFFF_FFFF
    };
    Ok(Value::Int(answer))
}

/// `MAKELANGID` and `MAKELCID`: the two identifiers of the API.
///
/// `MAKELANGID` is the primary language in the low 10 bits and the
/// sublanguage above it; `MAKELCID` is the language in the low 16 bits and
/// the sort order above it. Both are the macros of the API.
fn make_an_id(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = if variant == 0 { "MAKELANGID" } else { "MAKELCID" };
    let low = the_number(values, 0, line, name)? as i64;
    let high = the_number(values, 1, line, name)? as i64;
    let answer = if variant == 0 {
        ((low & 0xFFFF) | ((high & 0xFFFF) << 10)) & 0xFFFF
    } else {
        ((low & 0xFFFF) | ((high & 0xFFFF) << 16)) & 0xFFFF_FFFF
    };
    Ok(Value::Int(answer))
}

/// `Between(Value, Lower, Upper)`: whether the value is in the range, the
/// two ends included.
///
/// The page of the fork says "numerically or alphabetically": the two
/// bounds that are both numbers ask the numeric question, and any other
/// pair asks the textual one. **The case of the text is not measured**:
/// the tree compares the two texts the way the `StringCaseSense` of the
/// script is off, which is the default of the dialect.
fn between(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = values.first().cloned().unwrap_or(Value::Unset);
    let low = values.get(1).cloned().unwrap_or(Value::Unset);
    let high = values.get(2).cloned().unwrap_or(Value::Unset);
    let (low_number, high_number) = (low.to_number_strict(), high.to_number_strict());
    let answer = if let (Ok(low), Ok(high)) = (low_number, high_number) {
        match value.to_number_strict() {
            Ok(value) => value >= low && value <= high,
            Err(_) => false,
        }
    } else {
        let text = value.to_text().to_lowercase();
        text >= low.to_text().to_lowercase() && text <= high.to_text().to_lowercase()
    };
    let _ = line;
    Ok(Value::Int(if answer { 1 } else { 0 }))
}

/// The width, the sign and whether the type is a float, of a name of a type
/// of `Cast`.
///
/// **Measured on the binary of the v2-H**: the names are the ones of the
/// table of the `DllCall` of the fork, and the four names of one and two
/// bytes that the table does not have are read as the types of four and of
/// eight bytes -- `int8` and `uint8` are the `Int` and the `UInt`, `int16`
/// and `uint16` are the `Int64` and the `UInt64` --, `Str` is the `Short` of
/// two bytes, and a name that is not one of them is the `Int64`. The case of
/// the name does not matter, and nothing is refused.
fn the_type(name: &str) -> (u32, bool, bool) {
    match name.to_lowercase().as_str() {
        "char" => (8, true, false),
        "uchar" => (8, false, false),
        "short" | "str" => (16, true, false),
        "ushort" => (16, false, false),
        "int" | "int8" => (32, true, false),
        "uint" | "uint8" => (32, false, false),
        "float" => (32, false, true),
        "double" => (64, false, true),
        "uint64" | "uptr" | "uint16" => (64, false, false),
        // `int64`, `ptr`, `int16` and a name that the table does not have
        _ => (64, true, false),
    }
}

/// The integer a double holds, the way the machine converts it: the fraction
/// is cut toward zero, and a double that is out of the range of the width
/// answers the indefinite value of the machine -- `-2147483648` for the four
/// bytes and `-9223372036854775808` for the eight.
fn the_integer_of(number: f64, bits: u32) -> i64 {
    if bits == 64 {
        if !number.is_finite()
            || number < -9.223_372_036_854_776e18
            || number >= 9.223_372_036_854_776e18
        {
            i64::MIN
        } else {
            number as i64
        }
    } else if !number.is_finite() || number < -2_147_483_648.0 || number >= 2_147_483_648.0 {
        i32::MIN as i64
    } else {
        number as i32 as i64
    }
}

/// `Cast(DataType, Value, NewType)`: the value read as one type and
/// written as the other.
///
/// **Measured on the binary of the v2-H** (`cast-v2.ahk` to `cast4-v2.ahk`,
/// 137 answers): the value is written in the width of the type it is read in
/// and read back as the whole of the eight bytes, so a type of fewer than
/// eight bytes is read without a sign -- `Cast("int", -1, "uint")` is
/// 4294967295. The value then goes through a double, and the type it is
/// written in cuts the fraction toward zero and answers the indefinite value
/// of the machine when the double is out of its range: the types of one and
/// two bytes and the signed type of four bytes are converted in four bytes,
/// and the unsigned type of four bytes and the types of eight bytes in eight.
/// A value that is not a number is the number a text carries at its front,
/// and zero for anything else; no type and no value is refused.
fn cast(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let from = the_text(values, 0, line)?;
    let to = the_text(values, 2, line)?;
    let (from_bits, _, from_float) = the_type(&from);
    let (to_bits, to_signed, to_float) = the_type(&to);
    // The value as the machine holds it: an integer keeps its sixty-four
    // bits, and a float and a text are a double.
    let (whole, number) = match values.get(1) {
        Some(Value::Int(number)) => (Some(*number), *number as f64),
        Some(Value::Float(number)) => (None, *number),
        Some(Value::Text(text)) => match crate::runtime::the_hexadecimal_of_a_text(text) {
            Some(number) => (Some(number), number as f64),
            None => (None, crate::runtime::the_number_of_the_text(text)),
        },
        _ => (Some(0), 0.0),
    };
    // The value is read in the type it is given in: the bytes that the type
    // does not write are zero.
    let read = if from_float {
        if from_bits == 32 {
            number as f32 as f64
        } else {
            number
        }
    } else {
        let whole = whole.unwrap_or_else(|| the_integer_of(number, 64));
        match from_bits {
            8 => (whole as u8) as f64,
            16 => (whole as u16) as f64,
            32 => (whole as u32) as f64,
            _ => whole as f64,
        }
    };
    if to_float {
        return Ok(Value::Float(if to_bits == 32 {
            read as f32 as f64
        } else {
            read
        }));
    }
    let answer = match (to_bits, to_signed) {
        (8, true) => (the_integer_of(read, 32) as i32 as i8) as i64,
        (8, false) => (the_integer_of(read, 32) as i32 as u8) as i64,
        (16, true) => (the_integer_of(read, 32) as i32 as i16) as i64,
        (16, false) => (the_integer_of(read, 32) as i32 as u16) as i64,
        (32, true) => the_integer_of(read, 32),
        (32, false) => (the_integer_of(read, 64) as u32) as i64,
        // The eight bytes of a type of eight, with or without a sign: the
        // answer is the same sixty-four bits.
        _ => the_integer_of(read, 64),
    };
    Ok(Value::Int(answer))
}

/// The bytes of an argument: the bytes of a buffer, or the memory of the
/// machine at an address.
///
/// The page of `BinToHex` gives the length, and the page of `IsBOM` does
/// not: the four bytes of a byte order mark are what the check reads.
fn the_bytes(
    rt: &mut Runtime<'_>,
    values: &[Value],
    index: usize,
    length: Option<usize>,
    line: u32,
) -> Result<Vec<u8>, RuntimeError> {
    let value = values.get(index).cloned().unwrap_or(Value::Unset);
    if let Value::Object(_) = value {
        let mut bytes =
            crate::classes::buffer::raw_bytes(&value, line).map_err(|failure| RuntimeError {
                message: crate::runtime::the_message_of(&failure),
                line,
            })?;
        if let Some(length) = length {
            bytes.truncate(length);
        }
        return Ok(bytes);
    }
    let address = value.to_number_strict().map_err(|_| RuntimeError {
        message: crate::runtime::requires(index + 1, "the memory", TypeName::Number, &value),
        line,
    })? as i64;
    let length = length.unwrap_or(4);
    rt.desktop()
        .read_memory(address, length as i64)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })
}

/// `BinToHex(AddressOrBuffer, Length)`: the bytes as the hexadecimal text.
///
/// The length is the one the page gives, and it is required when the first
/// argument is an address: a buffer knows its own length. **The case of
/// the text is not measured** (the page shows the call and not the
/// answer): the tree writes the capitals of the two digits.
fn bin_to_hex(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let length = match values.get(1) {
        Some(value) if !matches!(value, Value::Unset) => {
            Some(value.to_number_strict().map_err(|_| RuntimeError {
                message: crate::runtime::requires(2, "BinToHex", TypeName::Number, value),
                line,
            })? as usize)
        }
        _ => None,
    };
    if length.is_none() && !matches!(values.first(), Some(Value::Object(_))) {
        return Err(RuntimeError {
            message: "BinToHex: the length of the memory is required when the address is given."
                .into(),
            line,
        });
    }
    let bytes = the_bytes(rt, values, 0, length, line)?;
    let mut text = String::new();
    for byte in bytes {
        text.push_str(&alloc::format!("{byte:02X}"));
    }
    Ok(Value::Text(text.into()))
}

/// One digit of a hexadecimal text, and the reason of the one that is not.
fn the_digit(digit: u8, line: u32) -> Result<u8, RuntimeError> {
    match digit {
        b'0'..=b'9' => Ok(digit - b'0'),
        b'a'..=b'f' => Ok(digit - b'a' + 10),
        b'A'..=b'F' => Ok(digit - b'A' + 10),
        other => Err(RuntimeError {
            message: alloc::format!(
                "HexToBin: {} is not a digit of the hexadecimal.",
                other as char
            ),
            line,
        }),
    }
}

/// `HexToBin(Bin, Hex)`: the hexadecimal text as the bytes of a buffer.
///
/// The page gives the first parameter as the variable that receives the
/// binary data, and the answer is the address of it. The variable takes a
/// `Buffer` of this tree, which is what the script reads and writes.
fn hex_to_bin(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let single_arg = values.len() == 1;
    let text = the_text(values, if single_arg { 0 } else { 1 }, line)?;
    let digits: Vec<u8> = text
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    if !digits.len().is_multiple_of(2) {
        return Err(RuntimeError {
            message: "HexToBin: the text has an odd number of digits.".into(),
            line,
        });
    }
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    for pair in digits.chunks(2) {
        let high = the_digit(pair[0], line)?;
        let low = the_digit(pair[1], line)?;
        bytes.push((high << 4) | low);
    }
    let buffer = crate::classes::buffer::of_bytes(bytes);
    if single_arg {
        return Ok(buffer);
    }
    let address =
        crate::classes::buffer::ptr_of(&buffer, line).map_err(|failure| RuntimeError {
            message: crate::runtime::the_message_of(&failure),
            line,
        })?;
    if let Some(value @ Value::Reference(_)) = values.first() {
        rt.write_reference(value, buffer);
    }
    Ok(Value::Int(address))
}

/// The byte order marks the page of `IsBOM` names, the longest first.
const THE_BOMS: &[(&str, &[u8])] = &[
    ("UTF-32BE", &[0x00, 0x00, 0xFE, 0xFF]),
    ("UTF-32", &[0xFF, 0xFE, 0x00, 0x00]),
    ("UTF-8", &[0xEF, 0xBB, 0xBF]),
    ("UTF-16BE", &[0xFE, 0xFF]),
    ("UTF-16", &[0xFF, 0xFE]),
];

/// `IsBOM(AddressOrBuffer, BOM)`: the byte order mark of the memory.
///
/// With a name of a mark, the answer is 1 or 0 whether the bytes are that
/// mark; without one, the answer is the name of the mark that is there,
/// and `CP0` when there is none -- which is what the page says.
fn is_bom(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let bytes = the_bytes(rt, values, 0, Some(4), line)?;
    match values.get(1) {
        Some(value) if !matches!(value, Value::Unset) => {
            let wanted = value.to_text().to_uppercase();
            match THE_BOMS.iter().find(|(name, _)| *name == wanted) {
                Some((_, mark)) => Ok(Value::Int(if bytes.starts_with(mark) { 1 } else { 0 })),
                None => Ok(Value::Text("".into())),
            }
        }
        _ => {
            for (name, mark) in THE_BOMS {
                if bytes.starts_with(mark) {
                    return Ok(Value::Text((*name).into()));
                }
            }
            Ok(Value::Text("CP0".into()))
        }
    }
}

/// The names of the fork that the script reads as a value, and that this
/// round answers.
///
/// The page of the v1 lists the variables in the table of its `AutoHotkey_H`
/// section; the v2 lists them in the table of its variables. The gates answer
/// the same five. `JSON` is the sixth: the page of the v2-H calls it a class,
/// and the name is read as the object of the class `json`, whose methods
/// are `Parse` and `Stringify`. Its row is the v2-H's alone, so the h1
/// does not see it. `A_ScriptStruct` and `A_GlobalStruct` are the handles
/// of the phase H3, and their rows are the v2-H's alone too.
/// `A_ZipCompressionLevel` is the level of the compression of the archives
/// of the phase H6, and its row is the v2-H's alone: the script may write
/// it, and the archives read the value when a file is added.
/// `A_ThreadID` and `A_ArgsMap` are the first two names of the phase H5: the
/// identity of the thread the script runs on and the map of its arguments.
/// Their rows are the v2-H's alone. `A_MainThreadID` is the third: the
/// identity of the thread that loaded the script, which the row gives to the
/// v2-H alone too.
/// `A_ModuleHandle`, `A_IsMini` and `A_MemoryModule` are the variables of
/// the phase H7: the handle of the module the script runs in under both
/// gates, and the two of the v1-H alone.
const THE_VARIABLES: &[&str] = &[
    "null", "ahkdir", "dllpath", "dlldir", "isdll", "json", "scriptstruct", "globalstruct",
    "zipcompressionlevel", "threadid", "mainthreadid", "argsmap", "modulehandle", "ismini",
    "memorymodule",
];

/// Whether the name is a variable of the fork.
///
/// The name arrives the way the script wrote it: with the `A_` prefix or
/// without it, the two spellings are the same variable.
pub fn carries_the_variable(name: &str, gate: &str) -> bool {
    let lowered = name.to_lowercase();
    let bare = lowered.strip_prefix("a_").unwrap_or(lowered.as_str());
    // The name arrives with the `A_` prefix or without it, and the two
    // spellings are the same variable: both are looked up in the list.
    THE_VARIABLES.contains(&bare)
        && the_row_is_of(name, gate)
        && !THE_NAMES_THAT_ARE_NOT_CARRIED.contains(&lowered.as_str())
        && !THE_NAMES_THAT_ARE_NOT_CARRIED.contains(&alloc::format!("a_{bare}").as_str())
}

/// The value of a variable of the fork.
///
/// `Null` is 0, the way the page writes it. `A_AhkDir` is the directory of
/// the executable of the runner, the way `A_AhkPath` is the file of it.
/// `A_DllPath` and `A_DllDir` are the path of the module the script runs in
/// and the directory of it, and `A_IsDll` is 0: this tree is not a dll, and
/// the plan's phase H8 is the one that would make one.
/// `A_ScriptStruct` and `A_GlobalStruct` answer a handle of this tree that
/// names the script and its globals, and no address: the fork answers the
/// address of its `g_script` structure, which this tree does not have (the
/// decision D2 of the plan, and the module `handles`).
pub fn the_variable(
    name: &str,
    gate: &str,
    rt: &mut Runtime<'_>,
) -> Option<Result<Value, RuntimeError>> {
    if !carries_the_variable(name, gate) {
        return None;
    }
    let lowered = name.to_lowercase();
    let bare = lowered.strip_prefix("a_").unwrap_or(lowered.as_str());
    Some(match bare {
        "null" => Ok(Value::Int(0)),
        "ahkdir" => match rt.desktop().executable() {
            Ok(path) => Ok(Value::Text(the_parent_of(&path).into())),
            Err(reason) => Err(RuntimeError { message: reason, line: 0 }),
        },
        // Measured on the binaries of the v1-H and of the v2-H: the module
        // the script runs in is the executable when it does not run in a
        // dll, and its path is the one of `A_AhkPath`.
        "dllpath" => match rt.desktop().executable() {
            Ok(path) => Ok(Value::Text(path.into())),
            Err(reason) => Err(RuntimeError { message: reason, line: 0 }),
        },
        "dlldir" => match rt.desktop().executable() {
            Ok(path) => Ok(Value::Text(the_parent_of(&path).into())),
            Err(reason) => Err(RuntimeError { message: reason, line: 0 }),
        },
        // The class of the fork: the name is read as the object of the
        // class `json`, and the methods of it are `Parse` and `Stringify`.
        "json" => Ok(crate::classes::object("json")),
        "scriptstruct" => Ok(handles::of_the_script()),
        "globalstruct" => Ok(handles::of_the_globals()),
        // The level the archives of the phase H6 compress with, from 0 to
        // 9, until the script writes the variable.
        "zipcompressionlevel" => Ok(Value::Int(rt.h_zips.borrow().level as i64)),
        // Measured on the binary of the v2-H: `A_ThreadID` is the identity of
        // the thread the script runs on -- the machine's, and a machine that
        // cannot say is refused with the reason.
        "threadid" => match rt.desktop().the_current_thread_id() {
            Ok(id) => Ok(Value::Int(id)),
            Err(reason) => Err(RuntimeError { message: reason, line: 0 }),
        },
        // Measured on the binary of the v2-H: `A_MainThreadID` is the
        // identity of the thread that loaded the script, and it is the same
        // number in every thread of the run -- the machine's, and a machine
        // that cannot say is refused with the reason.
        "mainthreadid" => match rt.desktop().the_main_thread_id() {
            Ok(id) => Ok(Value::Int(id)),
            Err(reason) => Err(RuntimeError { message: reason, line: 0 }),
        },
        // Measured on the binary of the v2-H: `A_ArgsMap` is a `Map`, and the
        // run of the main thread takes no argument, so it has no pair in it.
        "argsmap" => crate::classes::map::construct(&[], rt, 0).map_err(|failure| RuntimeError {
            message: crate::runtime::the_message_of(&failure),
            line: 0,
        }),
        // Measured on the binaries of the v1-H and of the v2-H: the handle
        // of the module the script runs in (`g_hInstance`), an Integer that
        // is the base of the image of the process. A machine that cannot say
        // is refused with the reason.
        "modulehandle" => match rt.desktop().the_handle_of_the_module() {
            Ok(handle) => Ok(Value::Int(handle)),
            Err(reason) => Err(RuntimeError { message: reason, line: 0 }),
        },
        // Measured on the binary of the v1-H: 1 when the script runs in
        // AutoHotkeyMini.dll, and this tree has no such build.
        "ismini" => Ok(Value::Int(if cfg!(feature = "mini") { 1 } else { 0 })),
        // The handle of the module that was loaded into the memory of the
        // machine, and zero when there is none.
        //
        // The `A_MemoryModule` of the fork is `g_hMemoryModule`, which its
        // `DllMain` sets when the fork itself runs inside a dll that a host
        // loaded from memory (`source/dllmain.cpp:74`): a `MemoryLoadLibrary`
        // of the script does not change it, and it is zero in every other
        // run -- measured on the binaries of the v1-H and of the v2-H. This
        // tree is never such a dll, and the answer is zero.
        "memorymodule" => Ok(Value::Int(0)),
        _ => Ok(Value::Int(0)),
    })
}

/// The parent of a path, the way the page of `DirGetParent` writes it.
///
/// The separator of the path is kept where it is the root of the drive or
/// of the file system, and the parent of a root is the empty text. The
/// page says that the path must exist; **the tree does not ask the file
/// system** (the check is not measured), it answers about the text.
fn the_parent_of(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() || (trimmed.len() == 2 && trimmed.ends_with(':')) {
        return String::new();
    }
    match trimmed.rfind(['/', '\\']) {
        None => String::new(),
        Some(0) => path[..1].to_string(),
        Some(at) => {
            let head = &trimmed[..at];
            if head.ends_with(':') {
                alloc::format!("{head}{}", &trimmed[at..at + 1])
            } else {
                head.to_string()
            }
        }
    }
}

/// `DirGetParent(Path, ParentCount)`: the parent of the directory or the
/// file of the path.
fn dir_get_parent(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let count = match values.get(1) {
        Some(value) if !matches!(value, Value::Unset) => {
            value.to_number_strict().map_err(|_| RuntimeError {
                message: crate::runtime::requires(2, "DirGetParent", TypeName::Number, value),
                line,
            })? as i64
        }
        _ => 1,
    };
    let mut answer = path;
    for _ in 0..count.max(0) {
        answer = the_parent_of(&answer);
    }
    Ok(Value::Text(answer.into()))
}

/// `GetEnv()`: every variable of the environment, as an object.
///
/// The page answers the object of them, which a `for` walks; the tree
/// makes the plain object of the dialect with a property per variable.
fn get_env(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let variables = rt
        .desktop()
        .env_all()
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    let Value::Object(object) = crate::classes::object("object") else {
        return Err(RuntimeError {
            message: "GetEnv: the object of the environment is not made.".into(),
            line,
        });
    };
    for (name, value) in variables {
        object.borrow_mut().put(&name, Value::Text(value.into()));
    }
    Ok(Value::Object(object))
}

/// `ErrorMessage(MessageId)`: the text of a message of the system.
///
/// The page gives the identifier as optional, and the number of
/// `A_LastError` when it is left out. The table is the machine's: the
/// desktop that has none says why, and the tree does not invent a text.
fn error_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let code = match values.first() {
        Some(value) if !matches!(value, Value::Unset) => {
            value.to_number_strict().map_err(|_| RuntimeError {
                message: crate::runtime::requires(1, "ErrorMessage", TypeName::Number, value),
                line,
            })? as u32
        }
        _ => rt.the_last_error() as u32,
    };
    let text = rt
        .desktop()
        .the_message_of_the_system(code)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(Value::Text(text.into()))
}

/// `StrBuf(String, Encoding)`: the string in a buffer.
///
/// The page writes the encoding as optional, UTF-8 by default, and the
/// answer is the buffer of the bytes. `CP0` answers the bytes of the text
/// as they are: the code page of the machine is not converted, and that is
/// not measured -- the tree keeps the reading of `StrPut` for the same
/// name.
fn str_buf(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let encoding = match values.get(1) {
        Some(value) if !matches!(value, Value::Unset) => value.to_text(),
        _ => "UTF-8".to_string(),
    };
    let (bytes, _terminator) = the_bytes_in(&text, &encoding, line)?;
    Ok(crate::classes::buffer::of_bytes(bytes))
}

/// The bytes of a text in an encoding, and the width of its terminator.
///
/// The names are the ones of the pages of `StrBuf` and `StrPutVar`; the
/// terminator is one byte for the UTF-8 and the code page, and two for the
/// UTF-16, which is what the size of `StrPutVar` counts -- **the width of
/// the terminator is not measured**, it is the unit of each encoding.
/// `CP0` answers the bytes of the text as they are (the code page of the
/// machine is not converted, and that is not measured either).
fn the_bytes_in(text: &str, encoding: &str, line: u32) -> Result<(Vec<u8>, usize), RuntimeError> {
    match encoding.to_lowercase().as_str() {
        "utf-8" | "cp0" => Ok((text.as_bytes().to_vec(), 1)),
        "utf-16" => {
            let mut bytes = Vec::with_capacity(text.len() * 2);
            for unit in text.encode_utf16() {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            Ok((bytes, 2))
        }
        _ => Err(RuntimeError {
            message: "Invalid Encoding.".into(),
            line,
        }),
    }
}

/// `StrPutVar(String, Variable, Encoding)`: the string in a variable.
///
/// The page answers the size of the new string in bytes, the terminator
/// counted, and the variable takes a `Buffer` of this tree, the way the
/// `StrBuf` of the h2 answers it. The variable is the `ByRef` of the page,
/// which the v1 writes with the output shape of the call.
fn str_put_var(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let encoding = match values.get(2) {
        Some(value) if !matches!(value, Value::Unset) => value.to_text(),
        _ => "UTF-8".to_string(),
    };
    let (bytes, terminator) = the_bytes_in(&text, &encoding, line)?;
    let size = bytes.len() + terminator;
    let buffer = crate::classes::buffer::of_bytes(bytes);
    if let Some(value @ Value::Reference(_)) = values.get(1) {
        rt.write_reference(value, buffer);
    }
    Ok(Value::Int(size as i64))
}

/// `FileReplace(Text, Filename, Options)`: the text is the whole file.
///
/// The page says that the file is deleted and made again with the text in
/// it. The tree takes the file away and writes the text with the options
/// of `FileAppend` -- the encoding, `RAW` and the linefeed -- and answers
/// 1, which is the true of the page. A file that is not there is what the
/// first call is for, and its refusal is not the failure of the write.
/// **The page gives 0 for a write that fails**, and the tree answers the
/// failure with its reason instead: that difference is not measured, and
/// it is written in `docs/pending.md`.
fn file_replace(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = the_text(values, 1, line)?;
    let _ = rt.desktop().delete_file(&path);
    crate::files::file_append(rt, values, line, 0)?;
    Ok(Value::Int(1))
}

/// `Swap(Var1, Var2)`: the two variables take each other's value.
///
/// **Measured on the binary of the v2-H** (the headless build, through
/// `scripts/h5-threads-probes/launcher.py`): the two variables are written
/// without an `&`, they take each other's value and the answer is 1. Every
/// argument that is not a variable of the script is refused with
/// `Invalid arg type.`: a reference of its own (`Swap(&a, &b)`), a number, a
/// text and a built-in variable, in either place. A variable that has no
/// value is refused with the reason of the read of it -- the fork of the
/// measurement is a beta of the v2 and writes the text of its own dialect,
/// where the tree writes the one of the v2.0.33.
///
/// **An alias is not told from a normal variable, and that is not carried:**
/// measured, the `Swap(x, y)` of two parameters written `&x` and `&y`
/// answers 1 and swaps the two parameters, and the variables of the caller
/// keep their values. This runtime hands the handler the variable of the
/// caller through the alias, so it swaps the variables of the caller.
fn swap(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (Some(first), Some(second)) = (values.first(), values.get(1)) else {
        return Err(RuntimeError {
            message: "Too few parameters passed to function.".into(),
            line,
        });
    };
    // The fork takes the two tokens of the variables and nothing else.
    let invalid = || RuntimeError {
        message: "Invalid arg type.".into(),
        line,
    };
    let (Value::Reference(one), Value::Reference(two)) = (first, second) else {
        return Err(invalid());
    };
    // A reference of its own -- `&x` -- is a value and not a variable.
    if !one.alias || !two.alias {
        return Err(invalid());
    }
    // A built-in variable is not a variable of the script either.
    if crate::variables::carries(&one.name) || crate::variables::carries(&two.name) {
        return Err(invalid());
    }
    let Some(left) = rt.read_reference(one) else {
        return Err(RuntimeError {
            message: rt.the_unassigned(&one.name),
            line,
        });
    };
    let Some(right) = rt.read_reference(two) else {
        return Err(RuntimeError {
            message: rt.the_unassigned(&two.name),
            line,
        });
    };
    rt.write_reference(first, right);
    rt.write_reference(second, left);
    Ok(Value::Int(1))
}

/// `GetProcessParameter(ProcessID, CmdOrWorkingDirectory)`: the command
/// line of a process (0, the default) or its working directory (1).
///
/// The page does not say what a process that is not there answers; the tree
/// refuses it with the reason of the machine, the way it refuses the state
/// of a process it cannot read. The two answers come from the desktop: on
/// Windows the command line is `NtQueryInformationProcess` of the kernel
/// and the working directory is not read (the kernel has no class for it,
/// and the name says why); on the box they are `/proc/<pid>/cmdline` and
/// `/proc/<pid>/cwd`.
fn get_process_parameter(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let pid = the_number(values, 0, line, "GetProcessParameter")? as u32;
    let which = match values.get(1) {
        Some(value) if !matches!(value, Value::Unset) => {
            value.to_number_strict().map_err(|_| RuntimeError {
                message: crate::runtime::requires(2, "GetProcessParameter", TypeName::Number, value),
                line,
            })? as i64
        }
        _ => 0,
    };
    let answer = match which {
        0 => rt.desktop().process_command_line(pid),
        1 => rt.desktop().process_working_dir(pid),
        other => {
            return Err(RuntimeError {
                message: alloc::format!(
                    "GetProcessParameter: {other} is neither the command line (0) nor the working directory (1)."
                ),
                line,
            });
        }
    };
    match answer {
        Ok(Some(text)) => Ok(Value::Text(text.into())),
        Ok(None) => Err(RuntimeError {
            message: alloc::format!("there is no process with the number {pid}."),
            line,
        }),
        Err(reason) => Err(RuntimeError {
            message: reason,
            line,
        }),
    }
}

/// `WinGetPIDList(WinTitle, WinText, ExcludeTitle, ExcludeText)`: the array
/// of the pids of the windows that answer the criteria, and an empty array
/// when nothing was found.
///
/// The page says that the first parameter may be an array whose first item
/// is the criteria and whose second says whether the invisible windows are
/// considered: `WinGetPIDList(["ahk_class AutoHotkey", true])`. The tree
/// asks the desktop for the listing with that flag; a desktop that cannot
/// list the windows the script does not see refuses with the reason.
///
/// The filter is the one of `WinGetList` (`the_windows_of_the_listing`), so
/// the criteria mean what they mean there.
fn win_get_pid_list(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (arguments, hidden) = match values.first() {
        Some(value @ Value::Object(object))
            if object.borrow().class.eq_ignore_ascii_case("array") =>
        {
            let items = crate::classes::array::the_items(value);
            let hidden = items
                .get(1)
                .map(|item| item.to_number() == Some(1.0))
                .unwrap_or(false);
            // The criteria of the array take the place of the first
            // parameter, and the parameters the call gave follow it.
            let mut arguments = Vec::with_capacity(values.len());
            arguments.push(items.first().cloned().unwrap_or(Value::Text("".into())));
            arguments.extend_from_slice(&values[1..]);
            (arguments, hidden)
        }
        _ => (values.to_vec(), false),
    };
    let wanted = crate::desktop::TheWindowWanted::of(&arguments, 0);
    let windows = rt
        .desktop()
        .windows_including_hidden(hidden)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    let matched = crate::builtins::the_windows_of_the_listing(rt, &windows, &wanted);
    let ids: Vec<Value> = matched
        .iter()
        .map(|window| Value::Int(window.pid))
        .collect();
    match crate::classes::construct("array", &ids, rt, line) {
        Some(result) => result.map_err(|failure| crate::runtime::as_error(failure, line)),
        None => Ok(Value::List(ids)),
    }
}

/// `ObjByRef(Var1, ...)`: the object whose properties are the variables.
///
/// The page writes the variables without an `&`, which is the output shape
/// of a call in both gates: the runtime hands the handler a
/// `Value::Reference` per name, and the object of the class `byrefobject`
/// keeps it under the name of the variable. `obj.var` reads the variable
/// and `obj.var := value` writes it -- the class is what makes that true,
/// because a plain object holds the reference as a value (measured).
///
/// The class is not named `ObjByRef`: a name that the dialect carries as a
/// class is taken as a construction before the built-in is looked up.
///
/// The table of a built-in declares its parameters in a fixed slice, so
/// this one takes **up to eight** variables where the page says any
/// number. The page's remark that the object also accepts a new variable
/// is not carried: a write to a name the object does not hold writes a
/// property of the object, and that is not measured against the fork.
fn obj_by_ref(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Value::Object(object) = crate::classes::object("byrefobject") else {
        return Err(RuntimeError {
            message: "ObjByRef: the object is not made.".into(),
            line,
        });
    };
    for value in values {
        if let Value::Reference(reference) = value {
            let name = reference.name.clone();
            object.borrow_mut().put(&name, value.clone());
        }
    }
    Ok(Value::Object(object))
}

/// `UMap(Pairs...)`: a map that keeps its entries and its properties in the
/// order they were put in.
///
/// The page `Object features` of the fork says that the items and the
/// properties of an unsorted collection "will be saved and enumerated in the
/// same order they were added". The pairs go in the way `Map` puts them in.
/// **Not measured against the fork:** the order of a property is the place
/// of the write that made it, and a write over a property that is there is
/// not an addition, so it keeps its place.
fn u_map(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    crate::classes::map::construct_unsorted(values, rt, line)
        .map_err(|failure| crate::runtime::as_error(failure, line))
}

/// `UArray(Values...)`: an array whose properties keep the order they were
/// written in.
///
/// The items of an array are in the order of their places already; the page
/// says that the unsorted order applies to the properties of an array and of
/// an object.
fn u_array(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    crate::classes::array::construct_unsorted(values, rt, line)
        .map_err(|failure| crate::runtime::as_error(failure, line))
}

/// `UObject()`: an object whose properties keep the order they were written
/// in.
///
/// **The page shows no argument**, and the tree takes none: a call with an
/// argument is refused by the arity of the built-in. Not measured against
/// the fork.
fn u_object(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let object = crate::classes::object("object");
    if let Value::Object(cell) = &object {
        let mut obj = cell.borrow_mut();
        crate::runtime::put(
            &mut obj.properties,
            crate::runtime::THE_UNSORTED_OF_AN_OBJECT,
            Value::Int(1),
        );
        for pair in values.as_chunks::<2>().0 {
            crate::runtime::put(&mut obj.properties, &pair[0].to_text(), pair[1].clone());
        }
    }
    Ok(object)
}

/// `Struct(Definition, StructMemory, InitObject)`: an instance of the
/// `Struct` of the fork, over a memory of its own or over the memory the
/// script gives.
///
/// The page `Struct.htm` gives `POINT:="Int x,y"` and `pt:=Struct(POINT)`.
/// The instance is a view over a `Buffer` of the runtime: the fields read
/// and write its bytes, and the methods of the page are in
/// `struct_object.rs`. **Not measured on the fork:** the binaries do not
/// start here.
fn a_struct(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    struct_object::make(rt, values, line)
        .map_err(|failure| crate::runtime::as_error(failure, line))
}

/// `sizeof(Definition, offset)` or `sizeof(Struct)`: the padded size of the
/// layout, placed at the offset when one is given.
fn sizeof_the_struct(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    struct_object::the_size_of(rt, values, line)
        .map_err(|failure| crate::runtime::as_error(failure, line))
}

/// The variable an argument of a call names: the variable itself, which the
/// output shape of the call hands over as a reference, or its name.
///
/// `GetVar(var)` and `Alias(refvar, var)` write the variable without an
/// `&` under the two gates, the way the pages write them; a text in the
/// place of the variable is the name of one.
fn the_variable_of_the_call(
    rt: &Runtime<'_>,
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<Reference, RuntimeError> {
    match values.get(index) {
        Some(Value::Reference(reference)) => Ok((**reference).clone()),
        Some(Value::Text(text)) => Ok(rt.the_reference_of_a_variable(text.as_str())),
        Some(other) => Err(RuntimeError {
            message: alloc::format!(
                "{name}: the parameter {} is a variable or the name of one, not {}",
                index + 1,
                other.type_name().phrase()
            ),
            line,
        }),
        None => Err(RuntimeError {
            message: "Too few parameters passed to function.".into(),
            line,
        }),
    }
}

/// `GetVar(VarName, ResolveAlias)`: the handle of a variable of the script.
///
/// The page says "Retrieves a pointer to a variable", and the decision D2 of
/// the plan says what the tree answers instead: a handle that names the
/// variable and is not an address (the module `handles`). The variable is
/// the one the script gives or the one it names -- the page writes
/// `GetVar(var)` and `GetVar("ClipboardAll")`. `ResolveAlias` is the 1 of
/// the page: the handle is of the primary variable behind an alias then,
/// and of the variable itself when the parameter is 0.
/// **The page does not say what the parameter is when it is left out; the
/// tree takes 0.** Not measured on the fork.
fn get_var(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The fork answers 0 for an argument that is not a variable
    // (`source/lowlevelbif.cpp:50-51`, the `default:` branch), and the tree
    // follows it.
    let reference = match values.first() {
        Some(Value::Reference(reference)) => (**reference).clone(),
        Some(Value::Text(text)) => rt.the_reference_of_a_variable(text.as_str()),
        Some(_) => return Ok(Value::Int(0)),
        None => {
            return Err(RuntimeError {
                message: "Too few parameters passed to function.".into(),
                line,
            });
        }
    };
    let resolve = match values.get(1) {
        None | Some(Value::Unset | Value::Skipped) => false,
        Some(value) => value.truthy(),
    };
    let reference = if resolve {
        rt.the_variable_of_the_reference(&reference)
    } else {
        reference
    };
    // The handle is kept after the call: it names the variable by the
    // lowest place of its scope, and not by the place a closure pushed.
    let Some(scope) = rt.the_kept_scope_of(&reference) else {
        return Err(the_scope_of_a_closure_that_returned(
            "GetVar",
            &reference.name,
            line,
        ));
    };
    // A static belongs to the function that declares it: the handle names
    // the owner, so that the handle reads it from any function.
    let owner = reference
        .owner
        .clone()
        .or_else(|| rt.the_owner_of_the_static(&reference.name));
    let scope_cell = if owner.is_some() {
        None
    } else {
        reference.scope_cell.or_else(|| rt.scope_cell_of(scope))
    };
    Ok(handles::of_a_variable(Reference {
        scope,
        owner,
        scope_cell,
        ..reference
    }))
}

/// The reason a variable of a closure whose function returned is not kept:
/// its scope is on the stack only while the closure runs, and at a place
/// that changes with every call.
fn the_scope_of_a_closure_that_returned(name: &str, variable: &str, line: u32) -> RuntimeError {
    RuntimeError {
        message: alloc::format!(
            "{name}: {variable} belongs to a closure whose function has returned, and the place of its scope changes with every call of the closure"
        ),
        line,
    }
}

/// `FindFunc(FuncName)`: the handle of a function, and 0 when there is none.
///
/// The page says that the function is looked up "in currently executed
/// script" and that the answer is 0 when it is not found. The tree finds a
/// function of the script, and a built-in that is a function, by the name
/// without regard to the case. **A built-in being found is the reading of
/// the tree** -- the fork keeps its built-in functions in the table of its
/// functions -- and it is not measured. A command of the v1 is not found.
fn find_func(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = the_text(values, 0, line)?;
    let key = name.to_lowercase();
    let found = rt.the_function_of_the_script(&key).is_some()
        || rt.builtin(&key).is_some_and(|builtin| {
            matches!(builtin.kind, BuiltinKind::Function)
        });
    Ok(if found {
        handles::of_a_function(&name)
    } else {
        Value::Int(0)
    })
}

/// `FindLabel(LabelName)`: the handle of a label, and 0 when there is none.
///
/// The page says that the answer is "the label pointer in or 0 if the label
/// was not found"; a label the script does not have is 0 in the tree too.
fn find_label(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = the_text(values, 0, line)?;
    Ok(if rt.has_label(&name) {
        handles::of_a_label(&name)
    } else {
        Value::Int(0)
    })
}

/// `Alias(VariableOrName, VariableOrPointer)`: a variable becomes an alias
/// of another variable.
///
/// The page: "Convert a local variable to an alias to represent a different
/// variable for example in another thread." After the call a read of the
/// first variable reads the second, and a write of the first writes the
/// second -- the example of the page shows the two directions. The first
/// parameter is the variable or its name (the page of the v2-H writes
/// `Alias "MyVar", VariableOrPointer`); the second is a variable, the
/// handle `GetVar` answered -- or a variable that holds one -- or a name.
///
/// **The readings of the tree, and none of them is measured on the fork:**
/// a built-in variable is neither made an alias nor aliased (the page of
/// `Swap` refuses them, and this runtime cannot write one); a handle of a
/// function, of a label, of the script or of its globals is refused with
/// the reason; a number is refused, since no number is a variable of this
/// tree; a variable is not made an alias of itself, nor of a variable that
/// is an alias of it, because the two would read each other for ever; an
/// alias may not live longer than the variable it names (a global and a
/// static are not made aliases of a local, nor a local of an outer function
/// of one of an inner); no alias is made of a variable that belongs to a
/// closure whose function returned, because the place of its scope changes
/// with every call; and the answer is 1, the page showing no return value.
fn alias(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let the_alias = the_variable_of_the_call(rt, values, 0, "Alias", line)?;
    if the_alias.name.is_empty() {
        return Err(RuntimeError {
            message: "Alias: the first parameter names no variable".into(),
            line,
        });
    }
    if crate::variables::carries(&the_alias.name) {
        return Err(RuntimeError {
            message: alloc::format!(
                "Alias: {} is a built-in variable, and it is not made an alias",
                the_alias.name
            ),
            line,
        });
    }
    if values.len() == 1 || matches!(values.get(1), Some(Value::Unset)) {
        rt.the_alias_of_a_variable_is_removed(&the_alias.name);
        return Ok(Value::Text("".into()));
    }
    let target = match values.get(1) {
        // A variable is the variable. The one exception: a variable that
        // holds a handle of a variable is read as the handle -- the "pointer
        // to the variable" of the page is the handle in this tree, and a
        // script that kept one in a variable means to use it.
        Some(Value::Reference(reference)) => match rt.read_reference(reference) {
            Some(value) => match handles::the_named_of(&value) {
                Some(handles::TheNamed::Variable(of)) => of,
                _ => (**reference).clone(),
            },
            _ => (**reference).clone(),
        },
        Some(value) => match handles::the_named_of(value) {
            Some(handles::TheNamed::Variable(reference)) => reference,
            Some(named) => {
                return Err(RuntimeError {
                    message: alloc::format!(
                        "Alias: {}, and no variable is made an alias of it",
                        handles::the_sentence_of(&named)
                    ),
                    line,
                });
            }
            None => the_variable_of_the_call(rt, values, 1, "Alias", line)?,
        },
        None => {
            return Err(RuntimeError {
                message: "Too few parameters passed to function.".into(),
                line,
            });
        }
    };
    if target.name.is_empty() {
        return Err(RuntimeError {
            message: "Alias: the second parameter names no variable".into(),
            line,
        });
    }
    if crate::variables::carries(&target.name) {
        return Err(RuntimeError {
            message: alloc::format!(
                "Alias: no alias is made of the built-in variable {}",
                target.name
            ),
            line,
        });
    }
    // The alias is kept after the call: it and the variable it names are
    // named by the lowest place of their scope, and not by the place a
    // closure pushes; and no alias is made of a variable that belongs to a
    // closure whose function returned.
    let of = rt.the_kept_scope_of(&the_alias);
    let named = rt.the_kept_scope_of(&target);
    let (Some(of), Some(named)) = (of, named) else {
        let variable = if of.is_none() {
            &the_alias.name
        } else {
            &target.name
        };
        return Err(the_scope_of_a_closure_that_returned(
            "Alias", variable, line,
        ));
    };
    let the_alias = Reference {
        scope: of,
        scope_cell: rt.scope_cell_of(of),
        ..the_alias
    };
    let owner = target
        .owner
        .clone()
        .or_else(|| rt.the_owner_of_the_static(&target.name));
    let scope_cell = if owner.is_some() {
        None
    } else {
        target.scope_cell.or_else(|| rt.scope_cell_of(named))
    };
    let target = Reference {
        scope: named,
        // A static belongs to the function that declares it: the alias
        // names the owner, so that it reads the static from any function.
        owner,
        scope_cell,
        ..target
    };
    // An alias may not outlive the variable it names: the alias names it
    // by its place in the stack of the scopes.
    if rt.the_alias_outlives_the_variable(&the_alias, &target) {
        return Err(RuntimeError {
            message: alloc::format!(
                "Alias: {} lives longer than the local {}, and an alias may not outlive the variable it names",
                the_alias.name,
                target.name
            ),
            line,
        });
    }
    let the_same = target.name.eq_ignore_ascii_case(&the_alias.name) && target.scope == the_alias.scope;
    if the_same {
        return Err(RuntimeError {
            message: alloc::format!(
                "Alias: {} is not made an alias of itself",
                the_alias.name
            ),
            line,
        });
    }
    if rt.the_alias_would_be_a_ring(&the_alias, &target) {
        return Err(RuntimeError {
            message: alloc::format!(
                "Alias: {} is an alias of {} already, and the two would read each other for ever",
                target.name,
                the_alias.name
            ),
            line,
        });
    }
    rt.the_variable_is_made_an_alias(&the_alias.name, target);
    // The fork answers the empty text (`source/lowlevelbif.cpp:59-60`).
    Ok(Value::Text("".into()))
}

// -- H4: the native-call family --------------------------------------------------

/// The kind of a refusal of the definition, before the name of the function
/// is put in front of its message.
#[derive(Clone, Copy)]
enum TheKindOfARefusal {
    /// A definition that is a number: the fork writes `-2` in `ErrorLevel`
    /// and answers the empty text, and it does **not** throw in a `try`
    /// (`source/script2.cpp:13559-13563`).
    TheNumber,
    /// The stage 2 of the fork: it answers the empty text and writes `-2`
    /// in `ErrorLevel` outside a `try`, and throws inside one.
    TheStage2,
    /// An array that has no item: the fork asks the array for its first
    /// item and there is none. Measured on the binaries: under the v1-H it
    /// is the stage 2 (`-2`, with `DynaCall` for the `What` and an empty
    /// `Extra`), and under the v2-H it is `Invalid index.` with
    /// `Array.Prototype.__Item.Get` for the `What` and `1` for the `Extra`.
    TheEmptyArray,
    /// A `Map` passed as the definition under the h2: asking for key `1`
    /// fails with `Key not found.` (`Map.Prototype.__Item.Get`, Extra `1`).
    TheMissingMapKey,
    /// A refusal the fork does not make: it reads what it is given without
    /// a check, and the tree refuses instead of reading outside its own
    /// arrays.
    TheOther,
}

/// The definition a call of `DynaCall` or of `MCodeH` gives: the text of
/// it, and the places of the parameters when the script changes the order
/// with an array -- `[definition, FirstParam, SecondParam, ...]`.
///
/// The fork asks the array for its first item and for its `MaxIndex`
/// (`source/script2.cpp:13564-13578` and `13810-13817`): an item that is a
/// number or an object is the stage 2, and an array that holds the
/// definition alone changes no order.
fn the_definition_of_the_call(
    value: &Value,
) -> Result<(String, Vec<i64>), (TheKindOfARefusal, String)> {
    match value {
        Value::Text(text) => Ok((text.to_string(), Vec::new())),
        Value::List(items) => the_reorder_of_the_definition(items),
        Value::Object(object) => {
            if object.borrow().class == "map" {
                return Err((
                    TheKindOfARefusal::TheMissingMapKey,
                    "Key not found.".to_string(),
                ));
            }
            the_reorder_of_the_definition(&crate::classes::array::the_items(value))
        }
        Value::Int(_) | Value::Float(_) => Err((
            TheKindOfARefusal::TheNumber,
            alloc::format!(
                "the definition is a text or an array, and not {}",
                value.type_name().phrase()
            ),
        )),
        other => Err((
            TheKindOfARefusal::TheOther,
            alloc::format!(
                "the definition is a text or an array, and not {}",
                other.type_name().phrase()
            ),
        )),
    }
}

/// The array that changes the order of the parameters: the definition
/// comes first, and the places of the parameters of the function follow.
///
/// The fork reads the first item as the definition and the items from the
/// second on as the places (`source/script2.cpp:13828-13841`): a first item
/// that is a number or an object is the stage 2, and a first place that is
/// not a number is the stage 2 as well. The places after the first are not
/// checked there, and a place that is out of the range of the parameters is
/// read outside the array of the fork (`13949`); the tree refuses those.
fn the_reorder_of_the_definition(
    items: &[Value],
) -> Result<(String, Vec<i64>), (TheKindOfARefusal, String)> {
    let Some(first) = items.first() else {
        return Err((
            TheKindOfARefusal::TheEmptyArray,
            "the array of the definition has no item".to_string(),
        ));
    };
    let Value::Text(text) = first else {
        let message = alloc::format!(
            "the array of the definition begins with the text of it, and not {}",
            first.type_name().phrase()
        );
        return Err(match first {
            Value::Int(_) | Value::Float(_) | Value::Object(_) => {
                (TheKindOfARefusal::TheStage2, message)
            }
            _ => (TheKindOfARefusal::TheOther, message),
        });
    };
    let mut places = Vec::with_capacity(items.len() - 1);
    for (at, item) in items[1..].iter().enumerate() {
        let Some(number) = item.to_number_strict().ok() else {
            let message = alloc::format!(
                "the place of a parameter is a number, and not {}",
                item.type_name().phrase()
            );
            // The fork checks the first place alone
            // (`source/script2.cpp:13830-13834`).
            return Err(if at == 0 {
                (TheKindOfARefusal::TheStage2, message)
            } else {
                (TheKindOfARefusal::TheOther, message)
            });
        };
        places.push(number as i64);
    }
    Ok((text.to_string(), places))
}

/// Which refusal of a call of `DynaCall` or of `MCodeH` it is.
enum TheRefusalOfACall {
    /// A definition that is a number: the empty text and `-2` in
    /// `ErrorLevel`, and no throw in a `try`
    /// (`source/script2.cpp:13559-13563`). The fork says nothing of it, so
    /// the tree keeps no message.
    TheNumber,
    /// The stage 2 of the fork: the letters of the definition
    /// (`13596-13599`), an array whose first item is a number or an object
    /// (`13572-13576`) and a first place that is not a number
    /// (`13830-13834`). The words of the refusal are the ones of the fork
    /// under either gate, and the tree keeps no message of its own.
    TheStage2,
    /// An array that has no item: the fork asks the array for its first
    /// item and there is none. Measured on the binaries: under the v1-H it
    /// is the stage 2, and under the v2-H it is `Invalid index.` with
    /// `Array.Prototype.__Item.Get` for the `What` and `1` for the `Extra`.
    TheEmptyArray,
    /// A `Map` passed as the definition under `h2` (`Key not found.`).
    TheMissingMapKey,
    /// The refusals the fork does not make: a place out of the range of the
    /// parameters, a place named twice, a place after the first that is not
    /// a number, and an array whose first item is not a text. The fork
    /// reads `mdyna_param[paramshift[i]]` without a check
    /// (`13836-13841` and `13949`), and the tree refuses instead of reading
    /// outside its own array. The count of the defaults is not one of them
    /// any more: the fork reads the default of every parameter and nothing
    /// more (`13700-13703`), and the tree does the same.
    TheOther(RuntimeError),
}

/// The native function a call of `DynaCall` or of `MCodeH` makes: the
/// target, the definition and the defaults. The name of the function that
/// was called is in front of every refusal.
fn the_native_of_the_call(
    name: &str,
    target: Value,
    definition: &Value,
    defaults: &[Value],
    line: u32,
) -> Result<crate::h::native::TheNative, TheRefusalOfACall> {
    let refusal = |message: String| RuntimeError {
        message: alloc::format!("{name}: {message}"),
        line,
    };
    let of_the_kind = |(kind, message): (TheKindOfARefusal, String)| match kind {
        TheKindOfARefusal::TheNumber => TheRefusalOfACall::TheNumber,
        TheKindOfARefusal::TheStage2 => TheRefusalOfACall::TheStage2,
        TheKindOfARefusal::TheEmptyArray => TheRefusalOfACall::TheEmptyArray,
        TheKindOfARefusal::TheMissingMapKey => TheRefusalOfACall::TheMissingMapKey,
        TheKindOfARefusal::TheOther => TheRefusalOfACall::TheOther(refusal(message)),
    };
    let (text, places) = the_definition_of_the_call(definition).map_err(of_the_kind)?;
    let definition = crate::h::native::TheDefinition::of_the_text(&text)
        .map_err(|_| TheRefusalOfACall::TheStage2)?
        .with_the_order(&places)
        .map_err(|message| TheRefusalOfACall::TheOther(refusal(message)))?;
    crate::h::native::TheNative::of_the_call(target, definition, defaults)
        .map_err(|message| TheRefusalOfACall::TheOther(refusal(message)))
}

/// The exception of a refusal of a definition: the value that is thrown is
/// an error whose `What` is the one of the refusal and whose `Extra` is what
/// the fork writes there.
///
/// Measured on both binaries: under the v1-H the
/// exception that a refusal of a definition throws inside a `try` has `-2`
/// for its `Message`, `DynaCall` for its `What` and an empty `Extra` -- for
/// `MCodeH` as well. Under the v2-H the refusal is thrown at the creation,
/// inside a `try` and outside one (where it is a dialog, which a harness
/// that waits for the exit reads as a hang), with `Invalid return type.`
/// when the type of the answer is the one that is wrong and `Invalid arg
/// type.` otherwise, and `DynaCall` for both the `What` and the `Extra`.
/// The array that has no item is the one refusal whose `What` is not
/// `DynaCall` under the v2-H: it is `Array.Prototype.__Item.Get`, with `1`
/// for its `Extra`.
fn the_exception_of_a_refusal(
    rt: &mut Runtime,
    message: &str,
    what: &str,
    extra: &str,
    line: u32,
) -> RuntimeError {
    if let Ok(object) =
        crate::classes::error::construct("error", &[Value::Text(message.into())], rt, line)
    {
        if let Value::Object(cell) = &object {
            let mut cell = cell.borrow_mut();
            cell.put("what", Value::Text(what.into()));
            cell.put("extra", Value::Text(extra.into()));
        }
        rt.throw_the_value(object);
    }
    RuntimeError {
        message: message.to_string(),
        line,
    }
}

/// The answer of a call of `DynaCall` or of `MCodeH` whose definition is
/// refused.
///
/// **Under the h1** the fork answers the empty text and writes `-2` in
/// `ErrorLevel` when the script is not in a `try`, and throws `-2` when it
/// is (`source/script2.cpp:13596-13599` with
/// `Script::SetErrorLevelOrThrowStr` at `source/script.cpp:18761-18767`; a
/// `catch` is not a `try` there, `source/script.cpp:14585-14624`, and it is
/// not one here either). The code of the fork does not throw for a
/// definition that is a number (`13559-13563`), and the binary does.
///
/// **Under the h2** the refusal is thrown at the creation, and the message
/// tells the type of the answer from the parameters. An array that has no
/// item is the refusal of the array itself, and not of the definition: it
/// is `Invalid index.`, with `Array.Prototype.__Item.Get` for its `What`
/// and `1` for its `Extra` (measured on the binary of the v2-H).
fn the_answer_of_a_refused_definition(
    rt: &mut Runtime,
    refusal: TheRefusalOfACall,
    definition: &Value,
    line: u32,
) -> Result<Value, RuntimeError> {
    if !rt.dialect().is_the_v1() {
        if matches!(refusal, TheRefusalOfACall::TheEmptyArray) {
            return Err(the_exception_of_a_refusal(
                rt,
                "Invalid index.",
                "Array.Prototype.__Item.Get",
                "1",
                line,
            ));
        }
        if matches!(refusal, TheRefusalOfACall::TheMissingMapKey) {
            return Err(the_exception_of_a_refusal(
                rt,
                "Key not found.",
                "Map.Prototype.__Item.Get",
                "1",
                line,
            ));
        }
        let the_answer_is_the_refusal = match &refusal {
            TheRefusalOfACall::TheStage2 => {
                let text = the_definition_of_the_call(definition)
                    .map(|(text, _)| text)
                    .unwrap_or_default();
                crate::h::native::the_refusal_is_the_type_of_the_answer(&text)
            }
            _ => false,
        };
        let message = if the_answer_is_the_refusal {
            "Invalid return type."
        } else {
            "Invalid arg type."
        };
        return Err(the_exception_of_a_refusal(rt, message, "DynaCall", "DynaCall", line));
    }
    match refusal {
        TheRefusalOfACall::TheNumber
        | TheRefusalOfACall::TheStage2
        | TheRefusalOfACall::TheEmptyArray
        | TheRefusalOfACall::TheMissingMapKey => {
            if rt.in_a_try_block() {
                return Err(the_exception_of_a_refusal(rt, "-2", "DynaCall", "", line));
            }
            rt.set_the_error_level(Value::Int(-2));
            Ok(Value::Text("".into()))
        }
        // The refusals the fork does not make stay refusals: it reads
        // `mdyna_param[paramshift[i]]` without a check (`13836-13841` and
        // `13949`), and the tree refuses instead of reading outside its own
        // array.
        TheRefusalOfACall::TheOther(error) => Err(error),
    }
}

/// The answer of a call of `DynaCall` whose target the fork does not find.
///
/// Measured on both binaries: the fork binds the function when the object
/// is made, so the refusal comes at the creation and not at the first call.
/// **Under the h1** the call answers the empty text and writes `-4` in
/// `ErrorLevel` when the script is not in a `try`, and throws `-4` when it
/// is -- with `DynaCall` for the `What` and an empty `Extra`.
/// **Under the h2** the refusal is thrown at the creation, inside a `try`
/// and outside one, with `Call to nonexistent function.` for its `Message`,
/// `DynaCall` for its `What` and an empty `Extra`.
fn the_answer_of_a_target_that_is_not_found(
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeError> {
    if !rt.dialect().is_the_v1() {
        return Err(the_exception_of_a_refusal(
            rt,
            "Call to nonexistent function.",
            "DynaCall",
            "",
            line,
        ));
    }
    if rt.in_a_try_block() {
        return Err(the_exception_of_a_refusal(rt, "-4", "DynaCall", "", line));
    }
    rt.set_the_error_level(Value::Int(-4));
    Ok(Value::Text("".into()))
}

fn dyna_call(rt: &mut Runtime, values: &[Value], line: u32, _variant: u8) -> Result<Value, RuntimeError> {
    // The fork binds the function when the object is made, and it refuses
    // the object when the target is not found; a target the tree cannot
    // look up keeps the failure of `DllCall` at the first call.
    if crate::h::native::the_target_is_not_found(&values[0], rt.dialect().is_the_v1()) {
        return the_answer_of_a_target_that_is_not_found(rt, line);
    }
    let target = crate::h::native::the_target_of_the_call(&values[0]).map_err(|message| RuntimeError {
        message: alloc::format!("DynaCall: {message}"),
        line,
    })?;
    // A target that names a library is looked up in the machine when the
    // object is made: the fork refuses the object when the library is not in
    // the process, or when it does not carry the function. A desktop that
    // cannot ask its machine keeps the failure of the first call.
    if let Value::Text(text) = &target {
        let (library, function) = crate::dll::split_target(text);
        if !library.is_empty()
            && matches!(
                rt.desktop()
                    .the_function_of_a_library_is_found(&library, &function),
                Ok(false)
            )
        {
            return the_answer_of_a_target_that_is_not_found(rt, line);
        }
    }
    let empty_def = Value::Text("".into());
    let def = values.get(1).unwrap_or(&empty_def);
    let defaults = values.get(2..).unwrap_or(&[]);
    let native = match the_native_of_the_call("DynaCall", target, def, defaults, line) {
        Ok(native) => native,
        Err(refusal) => return the_answer_of_a_refused_definition(rt, refusal, def, line),
    };
    Ok(crate::h::dynacall::make(&native))
}

fn m_code(rt: &mut Runtime, values: &[Value], line: u32, _variant: u8) -> Result<Value, RuntimeError> {
    // The definition is a parameter that must be there. Measured on the
    // binaries (2026-12-16): under the h1 the call with one argument never
    // runs -- the load refuses it ("Too few parameters passed to
    // function.", the check of the arity of the library function) -- and a
    // call that reaches this function with one argument is one the script
    // built at the run. Under the h2 the creation throws the shape of the
    // missing parameter of the library function.
    if values.len() < 2
        || matches!(values.first(), Some(Value::Unset))
        || matches!(values.get(1), Some(Value::Unset))
    {
        return if rt.dialect().is_the_v1() {
            Err(RuntimeError {
                message: "Too few parameters passed to function.".into(),
                line,
            })
        } else {
            Err(the_exception_of_a_refusal(
                rt,
                "Missing a required parameter.",
                "",
                "def",
                line,
            ))
        };
    }
    let is_the_v1 = rt.dialect().is_the_v1();
    // The code as the fork receives it. Under the v1 the parser makes the
    // arguments of the native-call family references, and the fork reads
    // the variable the way `DynaCall` reads its target; a variable with no
    // value reads as the empty text.
    let first = match values.first() {
        Some(Value::Reference(reference)) => rt
            .read_reference(reference)
            .unwrap_or_else(|| Value::Text("".into())),
        other => other
            .cloned()
            .unwrap_or_else(|| Value::Text("".into())),
    };
    // The fork of the h1 does not read every code as a body of bytes: a
    // code that is a number of the v1 -- `123`, `0x8AE18AC5C3`, `5.5` --
    // is an address, the convention of the old `MCode`, and the empty text
    // is the address of no byte. The address goes to the stage of the
    // target of `DynaCall`. Measured on the binary (2026-12-16): the number
    // answers the refusal of the target that is not found (`-4` with
    // `DynaCall` for its `What`) in every form the script can write it --
    // the literal, the variable that holds it, and the text of its digits
    // -- because the address of the script is never one the run holds.
    // Under the h2 the library reads every code as a body: the number
    // `123` is the text `StrLen` reads, and the empty text is a `Buffer`
    // of no byte over which an object is made.
    if is_the_v1 {
        let is_an_address = match &first {
            Value::Text(text) => {
                text.is_empty()
                    || crate::v1::the_text_is_a_pure_number_of_the_v1(text)
            }
            _ => true,
        };
        if is_an_address {
            return the_answer_of_a_target_that_is_not_found(rt, line);
        }
    }
    let Some(code) = (match &first {
        Value::Text(text) => Some(text.to_string()),
        value if !is_the_v1 => Some(value.to_text_in(rt)),
        _ => None,
    }) else {
        return the_answer_of_a_target_that_is_not_found(rt, line);
    };
    // The bytes the fork places (see `the_bytes_of_the_mcode`): the h1
    // writes a zero byte for a pair that is not two digits, the h2 refuses
    // with the error of the `NumPut` of its library.
    let bytes = the_bytes_of_the_mcode(rt, &code, line)?;
    // The fork keeps one object for one code: a call with a code it has
    // already placed answers the object that was made first, whatever the
    // definition and the defaults of the call, and it does not place the
    // code again. The key of the cache is the shape the fork keeps it in:
    // under the h1 the keys of a v1 object are case-insensitive (measured,
    // `8AE18AC5C3` and `8ae18ac5c3` share the object), under the h2 the key
    // of a `Map` is the text as written (measured, they make two objects).
    let cache_key = if is_the_v1 {
        code.to_ascii_lowercase()
    } else {
        code.clone()
    };
    if let Some(object) = rt.the_object_of_the_mcode(&cache_key) {
        return Ok(object);
    }
    // The code is placed now, when the object is made: a machine that
    // does not hold the code of a script refuses here, and not at the
    // first call.
    let address = rt.desktop().the_code_is_placed(&bytes).map_err(|reason| RuntimeError {
        message: alloc::format!("this machine does not hold the code of a script: {reason}"),
        line,
    })?;
    let native = match the_native_of_the_call("MCodeH", Value::Int(address as i64), &values[1], &values[2..], line) {
        Ok(native) => native,
        Err(refusal) => return the_answer_of_a_refused_definition(rt, refusal, &values[1], line),
    };
    let object = crate::h::dynacall::make(&native);
    rt.keep_the_object_of_the_mcode(&cache_key, object.clone());
    Ok(object)
}

/// The bytes the fork places for the body of a code of `MCodeH`.
///
/// Measured on the binaries (2026-12-16, the h2 built-in is the shipped
/// library -- its dialogs title `*LIB\MCODEH.AHK`): the body is the pairs
/// of the text, from the first character, and there are
/// `StrLen(h)//2` of them -- the odd tail never reaches a pair, so
/// `8AE18AC5C3X` places the five pairs of its first ten characters and
/// makes an object on both dialects.
///
/// **Under the h1** a pair that is not two digits writes a zero byte
/// (`MCodeH("ZZZZ", "h==h")` answers an object; the text is read the way
/// `NumPut` reads `"0x" + pair`, and a pair it cannot read writes nothing
/// the run can tell apart). **Under the h2** the library calls `NumPut`
/// with `"0x" + pair`, and the pair that is not two digits is the error of
/// that call -- `Invalid parameter(s).` with `NumPut` for its `What` --
/// thrown at the creation (`MCodeH("ZZZZ", …)`, `MCodeH("0x…", …)`).
fn the_bytes_of_the_mcode(
    rt: &mut Runtime,
    code: &str,
    line: u32,
) -> Result<Vec<u8>, RuntimeError> {
    let strict = !rt.dialect().is_the_v1();
    let characters: Vec<char> = code.chars().collect();
    let mut bytes = Vec::with_capacity(characters.len() / 2);
    for pair in characters.chunks(2) {
        if pair.len() < 2 {
            break;
        }
        match (the_digit_of_the_code(pair[0]), the_digit_of_the_code(pair[1])) {
            (Some(high), Some(low)) => bytes.push(high << 4 | low),
            _ if strict => {
                return Err(the_exception_of_a_refusal(
                    rt,
                    "Invalid parameter(s).",
                    "NumPut",
                    "",
                    line,
                ));
            }
            _ => bytes.push(0),
        }
    }
    Ok(bytes)
}

fn the_digit_of_the_code(character: char) -> Option<u8> {
    character.to_digit(16).map(|digit| digit as u8)
}

/// `ComObjDll(hModule, CLSID, IID)`: the object of a class that a dll of
/// the machine serves, and the module is the one the handle holds -- the
/// answer of the `LoadLibrary` of the script, or of the
/// `MemoryLoadLibrary`. Without the `IID` the answer is the wrapper of
/// the `IDispatch`; with it, the pointer of the interface.
///
/// The page says that an error answers the empty text, and the tree
/// follows the page: the reason of the desktop is not thrown and not
/// shown. The text of the `IID` goes to the machine as it is written; an
/// empty text is not the shape of an interface, and the answer is the
/// empty text (the tree's reading: the page shows the parameter left
/// out, not written empty).
fn com_obj_dll(
    rt: &mut Runtime,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The number the way the dialect reads it: the hex of the v1 is a
    // number, and the handle that the `LoadLibrary` of the script holds is
    // an integer of the machine.
    let module = values[0].to_number_strict().unwrap_or(0.0) as u64;
    let class = values[1].to_text();
    // An empty text is not the shape of an interface: the fork takes it for
    // the parameter left out (`source/script_com.cpp:105`).
    let interface = values
        .get(2)
        .map(|value| value.to_text())
        .filter(|text| !text.is_empty());
    Ok(match rt
        .desktop()
        .com_object_of_the_dll(module, &class, interface.as_deref())
    {
        // The page says that the pointer of the interface is the answer when
        // the `IID` is given (`source/script_com.cpp:116-122`).
        Ok(object) if interface.is_some() => Value::Int(object.pointer as i64),
        Ok(object) => crate::classes::comvalue::the_value(object.pointer, object.kind, 0),
        Err(_) => Value::Text("".into()),
    })
}

// -- the resources of the phase H7 ------------------------------------------------

/// The number the `+0` of the v1 reads in a text, when it reads one.
///
/// The resource library of the fork asks `name+0=""` to tell a name that is
/// the identifier of a resource from a name that is a text, and the `+0` of
/// the v1 wants the whole of the text to be the number. Measured on the
/// binary of v1.1.37.02 and on the v1-H: `"10"`, `"0x1F"`, `" 12 "`,
/// `"12."`, `".5"`, `"+5"` and `"-0x10"` are numbers (`16` for `"0x1F"` and
/// `-16` for `"-0x10"`), and `"12abc"`, `"1e3"`, `"1 2"`, `"."`, `"0x"`,
/// `"0xZZ"`, `"++5"`, `"5-"`, `"0b101"`, `""` and `"  "` are the empty text.
fn the_number_of_the_plus_zero(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    let (sign, rest) = match trimmed.as_bytes().first() {
        Some(b'-') => (-1.0, &trimmed[1..]),
        Some(b'+') => (1.0, &trimmed[1..]),
        _ => (1.0, trimmed),
    };
    if rest.is_empty() {
        return None;
    }
    if let Some(digits) = rest
        .strip_prefix("0x")
        .or_else(|| rest.strip_prefix("0X"))
    {
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        // A hexadecimal number that is too long for the machine is a number
        // all the same, and one that no identifier of a resource can be.
        let value = u128::from_str_radix(digits, 16)
            .map(|value| value as f64)
            .unwrap_or(f64::MAX);
        return Some(sign * value);
    }
    let mut digits = 0;
    let mut points = 0;
    for byte in rest.bytes() {
        match byte {
            b'0'..=b'9' => digits += 1,
            b'.' => points += 1,
            _ => return None,
        }
    }
    if digits == 0 || points > 1 {
        return None;
    }
    rest.parse::<f64>().ok().map(|value| sign * value)
}

/// The name of a resource, or the kind of one, the way the library of the
/// fork passes it to the machine: a number is the identifier of the
/// resource, and a text is the name of it.
///
/// A number that is no identifier of a resource -- below zero or above
/// 65535 -- is what the fork hands the machine as a pointer to a text, and
/// the machine reads a memory that is not there; the tree refuses it.
fn the_name_of_a_resource(
    value: Option<&Value>,
    line: u32,
) -> Result<TheNameOfAResource, RuntimeError> {
    let value = value.cloned().unwrap_or(Value::Unset);
    let number = match &value {
        Value::Int(number) => Some(*number as f64),
        Value::Float(number) => Some(*number),
        Value::Text(text) => the_number_of_the_plus_zero(text),
        other => the_number_of_the_plus_zero(&other.to_text()),
    };
    match number {
        None => Ok(TheNameOfAResource::Text(value.to_text())),
        Some(number) => {
            let id = number as i64;
            if !(0..=65535).contains(&id) {
                return Err(RuntimeError {
                    message: alloc::format!(
                        "the identifier of a resource is a number from 0 to 65535, and not {number}"
                    ),
                    line,
                });
            }
            Ok(TheNameOfAResource::Id(id as u16))
        }
    }
}

/// The kind of a resource: the `10` of the library of the fork when the
/// script names none, and what the script named otherwise.
fn the_kind_of_a_resource(
    value: Option<&Value>,
    line: u32,
) -> Result<TheNameOfAResource, RuntimeError> {
    match value {
        None | Some(Value::Unset) => Ok(TheNameOfAResource::Id(10)),
        other => the_name_of_a_resource(other, line),
    }
}

/// The language of a resource the script asks for: none when the script
/// names none -- the `lang:=""` of the library, which is the `FindResource`
/// of the machine -- and the number cut to sixteen bits otherwise.
fn the_language_of_a_resource(value: Option<&Value>) -> Option<u16> {
    match value {
        None | Some(Value::Unset) => None,
        Some(Value::Text(text)) if text.is_empty() => None,
        Some(value) => Some(value.to_number_lenient() as i64 as u16),
    }
}

/// The language of a resource the script writes: the default of the library
/// when the script names none, and the number cut to sixteen bits otherwise.
/// The `UShort` of the call takes the number at the front of a text, and
/// zero when there is none: that is not measured against the fork.
fn the_language_of_a_write(value: Option<&Value>, default: u16) -> u16 {
    match value {
        None | Some(Value::Unset) => default,
        Some(value) => value.to_number_lenient() as i64 as u16,
    }
}

/// The bytes a `ResPut` writes: the `size` bytes at the place the script
/// named -- a buffer, a variable, an address -- or the bytes of a text,
/// which the fork passes as the address of the text.
fn the_bytes_of_the_data(
    rt: &mut Runtime<'_>,
    value: Option<&Value>,
    size: i64,
    name: &str,
    line: u32,
) -> Result<Vec<u8>, RuntimeError> {
    let value = value.cloned().unwrap_or(Value::Unset);
    if let Value::Text(text) = &value {
        // The fork passes the address of the text when the caller gave it
        // no variable: the units of two bytes of it, and the zero that ends
        // it.
        let mut bytes = archive::the_bytes_of_a_text(text);
        bytes.extend_from_slice(&[0, 0]);
        if size < 0 || size as usize > bytes.len() {
            return Err(RuntimeError {
                message: alloc::format!(
                    "{name}: the text holds {} bytes and the size says {size}.",
                    bytes.len()
                ),
                line,
            });
        }
        bytes.truncate(size as usize);
        return Ok(bytes);
    }
    // A variable that holds a buffer and has no capacity of its own is the
    // memory of the buffer: the fork writes the bytes of it. The address of
    // such a variable in this tree is not the memory of the buffer, and the
    // bytes are read from the buffer itself.
    if let Value::Reference(reference) = &value
        && rt.the_room_of_the_buffer_of_a_variable(reference) == 0
        && let Some(inner) = rt.read_reference(reference)
        && matches!(inner, Value::Object(_))
    {
        let (_memory, bytes) =
            archive::the_memory(rt, core::slice::from_ref(&inner), 0, Some(size), name, line)?;
        return Ok(bytes);
    }
    let (_memory, bytes) =
        archive::the_memory(rt, core::slice::from_ref(&value), 0, Some(size), name, line)?;
    Ok(bytes)
}

/// `ResExist(Executable, Name [, Type, Language])`: whether the module has
/// the resource.
///
/// The library of the fork looks for a module of the process whose path is
/// the full path of the `Executable` and loads it when there is none; a
/// file that cannot be loaded as a module answers 0, and so does a module
/// without that resource.
fn res_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = values.first().map(|value| value.to_text()).unwrap_or_default();
    let name = the_name_of_a_resource(values.get(1), line)?;
    let kind = the_kind_of_a_resource(values.get(2), line)?;
    let language = the_language_of_a_resource(values.get(3));
    match rt
        .desktop()
        .resource_exists(&path, &name, &kind, language)
    {
        Ok(found) => Ok(Value::Int(found as i64)),
        Err(reason) => Err(RuntimeError {
            message: reason,
            line,
        }),
    }
}

/// `ResGet`: the bytes of a resource of a module.
///
/// Under the h1 the first parameter is the variable that takes the bytes
/// (`ResGet(OutputVar, Executable, Name [, Type, Language])`), and the
/// answer is the size of the resource; under the h2 the answer is the
/// `Buffer` of the bytes (`ResGet(Executable, Name [, Type, Language])`).
/// A module the machine cannot load answers 0 under both gates. A module
/// without that resource answers the empty text under the h1 and leaves
/// the variable alone; under the h2 the library of the fork reads the
/// variable `data`, which has no value, and that is the failure "This
/// variable has not been assigned a value." -- measured on the binary of the
/// v2-H, where the `What` of the failure is empty and the `Extra` is
/// `local data`, which the failure of a built-in of the tree does not carry.
fn res_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let v1 = rt.dialect().is_the_v1();
    let first = usize::from(v1);
    let path = values
        .get(first)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let name = the_name_of_a_resource(values.get(first + 1), line)?;
    let kind = the_kind_of_a_resource(values.get(first + 2), line)?;
    let language = the_language_of_a_resource(values.get(first + 3));
    match rt.desktop().resource_read(&path, &name, &kind, language) {
        Err(reason) => Err(RuntimeError {
            message: reason,
            line,
        }),
        Ok(TheResourceOfAFile::NoFile) => Ok(Value::Int(0)),
        Ok(TheResourceOfAFile::NoResource) if v1 => Ok(Value::Text("".into())),
        Ok(TheResourceOfAFile::NoResource) => Err(RuntimeError {
            message: "This variable has not been assigned a value.".into(),
            line,
        }),
        Ok(TheResourceOfAFile::Bytes(bytes)) => {
            if !v1 {
                return Ok(crate::classes::buffer::of_bytes(bytes));
            }
            // The variable takes the bytes with a capacity of two bytes
            // more, which are zero, and the answer is the size of the
            // resource. A place that is no variable is one the library
            // fills for itself, and the script sees the size alone.
            if let Some(target @ Value::Reference(_)) = values.first() {
                archive::the_bytes_go(rt, target, &bytes, "ResGet", line)?;
            }
            Ok(Value::Int(bytes.len() as i64))
        }
    }
}

/// `ResPut(Data, Size, Executable, Name [, Type, Language])`: the resource
/// of a module takes the bytes.
///
/// The answer is the one of the fork: the call that ends the update, which
/// throws the changes away when the resource could not be written. A file
/// that cannot be opened for the update answers 0.
fn res_put(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let size = the_number(values, 1, line, "ResPut")? as i64;
    let path = values.get(2).map(|value| value.to_text()).unwrap_or_default();
    let name = the_name_of_a_resource(values.get(3), line)?;
    let kind = the_kind_of_a_resource(values.get(4), line)?;
    let language = the_language_of_a_write(values.get(5), 1033);
    let bytes = the_bytes_of_the_data(rt, values.first(), size, "ResPut", line)?;
    match rt
        .desktop()
        .resource_write(&path, &name, &kind, language, Some(&bytes))
    {
        Ok(written) => Ok(Value::Int(written as i64)),
        Err(reason) => Err(RuntimeError {
            message: reason,
            line,
        }),
    }
}

/// `ResPutFile(FilePath, Executable, Name [, Type, Language])`: the
/// resource of a module takes the bytes of a file.
///
/// The library of the fork asks for the size of the file with `FileGetSize`
/// and reads the file when the size is not zero; a file that is not there is
/// the failure of the `FileGetSize` of the dialect. With nothing to write
/// the library ends the update with the changes thrown away: under the h1
/// that answers what the call says, and under the h2 it reads the variable
/// `result`, which has no value.
///
/// Under the h2 the library hands the machine the name of the script as the
/// type of the resource and the type as its name
/// (`UpdateResource(hUpdate,name,type,language,Bin.Ptr,nSize)` in the
/// `LIB\RESPUTFILE.AHK` of the v2 release): the tree writes what the binary
/// writes, and under the h1 the two are not swapped.
fn res_put_file(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let file = values.first().map(|value| value.to_text()).unwrap_or_default();
    let path = values.get(1).map(|value| value.to_text()).unwrap_or_default();
    let name = the_name_of_a_resource(values.get(2), line)?;
    let kind = the_kind_of_a_resource(values.get(3), line)?;
    let language = the_language_of_a_write(values.get(4), 0);
    let v1 = rt.dialect().is_the_v1();
    let size = match crate::files::file_get_size(rt, &[Value::Text(file.clone().into())], line, 0)?
    {
        Value::Int(size) => size,
        _ => 0,
    };
    if size == 0 {
        return if v1 {
            match rt.desktop().resource_discard(&path) {
                Ok(ended) => Ok(Value::Int(ended as i64)),
                Err(reason) => Err(RuntimeError {
                    message: reason,
                    line,
                }),
            }
        } else {
            Err(RuntimeError {
                message: "This variable has not been assigned a value.".into(),
                line,
            })
        };
    }
    let bytes = rt
        .desktop()
        .read_the_bytes_of_a_file(&file)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    let bytes = &bytes[..bytes.len().min(size as usize)];
    let (name, kind) = if v1 { (name, kind) } else { (kind, name) };
    match rt
        .desktop()
        .resource_write(&path, &name, &kind, language, Some(bytes))
    {
        Ok(written) => Ok(Value::Int(written as i64)),
        Err(reason) => Err(RuntimeError {
            message: reason,
            line,
        }),
    }
}

/// `ResDelete(Executable, Name [, Type, Language])`: the resource of a
/// module is taken away.
///
/// The page says that the answer is 1 when the resource was deleted or is
/// not there, and the library of the fork answers what the call that ends
/// the update says.
fn res_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = values.first().map(|value| value.to_text()).unwrap_or_default();
    let name = the_name_of_a_resource(values.get(1), line)?;
    let kind = the_kind_of_a_resource(values.get(2), line)?;
    let language = the_language_of_a_write(values.get(3), 1033);
    match rt
        .desktop()
        .resource_write(&path, &name, &kind, language, None)
    {
        Ok(ended) => Ok(Value::Int(ended as i64)),
        Err(reason) => Err(RuntimeError {
            message: reason,
            line,
        }),
    }
}

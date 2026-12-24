//! Dialect-neutral filesystem, INI, shortcut, drive, dialog, and registry primitives.

use alloc::string::String;

use crate::desktop::InputOptions;
use crate::runtime::{Runtime, RuntimeError, Value};

pub fn env_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::env_get(rt, values, line, variant)
}

pub fn set_working_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::set_working_dir(rt, values, line, variant)
}

pub fn file_open(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::file_open(rt, values, line, variant)
}

pub fn file_read(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::file_read(rt, values, line, variant)
}

pub fn file_get_attrib(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::file_get_attrib(rt, values, line, variant)
}

pub fn file_set_attrib(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::file_set_attrib(rt, values, line, variant)
}

pub fn file_get_size(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::file_get_size(rt, values, line, variant)
}

pub fn file_get_time(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::file_get_time(rt, values, line, variant)
}

pub fn file_set_time(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::file_set_time(rt, values, line, variant)
}

pub fn file_get_version(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::file_get_version(rt, values, line, variant)
}

pub fn file_install(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::file_install(rt, values, line, variant)
}

pub fn file_append_with_translation(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
    translation: bool,
) -> Result<Value, RuntimeError> {
    crate::files::file_append_with_the_translation(rt, values, line, variant, translation)
}

pub fn file_create_shortcut(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::file_create_shortcut(rt, values, line, variant)
}

pub fn file_get_shortcut(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::file_get_shortcut(rt, values, line, variant)
}

pub fn file_recycle(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::file_recycle(rt, values, line, variant)
}

pub fn file_recycle_empty(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::file_recycle_empty(rt, values, line, variant)
}

pub fn download(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::download(rt, values, line, variant)
}

pub fn dir_create(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::dir_create(rt, values, line, variant)
}

pub fn dir_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::dir_delete(rt, values, line, variant)
}

pub fn dir_copy(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::dir_copy(rt, values, line, variant)
}

pub fn dir_move(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::dir_move(rt, values, line, variant)
}

pub fn ini_read(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::ini_read(rt, values, line, variant)
}

pub fn ini_write_in(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
    encoding: &str,
    ending: &str,
) -> Result<Value, RuntimeError> {
    crate::files::ini_write_in(rt, values, line, variant, encoding, ending)
}

pub fn ini_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::files::ini_delete(rt, values, line, variant)
}

pub fn drive_set_label(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_set_label(rt, values, line, variant)
}

pub fn drive_lock(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_lock(rt, values, line, variant)
}

pub fn drive_unlock(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_unlock(rt, values, line, variant)
}

pub fn drive_retract(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_retract(rt, values, line, variant)
}

pub fn drive_eject(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_eject(rt, values, line, variant)
}

pub fn drive_get_label(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_get_label(rt, values, line, variant)
}

pub fn drive_get_serial(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_get_serial(rt, values, line, variant)
}

pub fn drive_get_type(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_get_type(rt, values, line, variant)
}

pub fn drive_get_capacity(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_get_capacity(rt, values, line, variant)
}

pub fn drive_get_filesystem(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_get_filesystem(rt, values, line, variant)
}

pub fn drive_get_status_cd(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_get_status_cd(rt, values, line, variant)
}

pub fn drive_get_list(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_get_list(rt, values, line, variant)
}

pub fn drive_get_space_free(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::drive_get_space_free(rt, values, line, variant)
}

pub fn reg_read(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::reg_read(rt, values, line, variant)
}

pub fn reg_write(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::reg_write(rt, values, line, variant)
}

pub fn reg_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::reg_delete(rt, values, line, variant)
}

pub fn reg_key_of(
    rt: &Runtime<'_>,
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<String, RuntimeError> {
    crate::builtins::the_key_of(rt, values, index, name, line)
}

pub fn dir_select(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::dialogs::dir_select(rt, values, line, variant)
}

pub fn file_select_dialog(
    rt: &mut Runtime<'_>,
    options: &str,
    root: &str,
    title: &str,
    filter: &str,
    line: u32,
) -> Result<(String, bool), RuntimeError> {
    crate::dialogs::file_select_for_v1(rt, options, root, title, filter, line)
}

pub fn input_box(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::dialogs::input_box(rt, values, line, variant)
}

pub fn input_box_options(options: &str, line: u32) -> Result<InputOptions, RuntimeError> {
    crate::dialogs::the_options_of_the_input_box(options, line)
}

pub fn dialogs_auto_answer() -> bool {
    crate::dialogs::the_dialogs_answer_themselves()
}

pub fn msg_box_with_timeout(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
    timeout: Option<f64>,
) -> Result<Value, RuntimeError> {
    crate::builtins::msg_box_with_the_timeout(rt, values, line, variant, timeout)
}

pub fn clip_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::clip_wait(rt, values, line, variant)
}

//! Dialect-neutral window, control, group, monitor, machine, input, and FFI primitives.

use alloc::string::String;
use alloc::vec::Vec;

use crate::desktop::{TheWindowWanted, WindowInfo};
use crate::dll::NativeFailureKind;
use crate::runtime::{Runtime, RuntimeError, Value};

pub const TARGET_WINDOW: &str = crate::builtins::TARGET_WINDOW;
pub const TARGET_CONTROL: &str = crate::builtins::TARGET_CONTROL;

pub(crate) use crate::builtins::TheWalk;

pub fn the_windows_a_title_names(
    rt: &mut Runtime<'_>,
    title: &str,
) -> Result<Vec<WindowInfo>, String> {
    crate::builtins::the_windows_a_title_names(rt, title)
}

pub fn the_windows_of_the_listing(
    rt: &mut Runtime<'_>,
    windows: &[WindowInfo],
    wanted: &TheWindowWanted,
) -> Vec<WindowInfo> {
    crate::builtins::the_windows_of_the_listing(rt, windows, wanted)
}

pub fn the_command_acts_on_every_window_of_the_group(rt: &Runtime<'_>, target: &str) -> bool {
    crate::builtins::the_command_acts_on_every_window_of_the_group(rt, target)
}

pub fn the_handle_of_the_machine(rt: &Runtime<'_>, handle: i64) -> Value {
    crate::builtins::the_handle_of_the_machine(rt, handle)
}

pub fn win_get_title(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_get_title(rt, values, line, variant)
}

pub fn win_get_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_get_text(rt, values, line, variant)
}

pub fn win_get_class(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_get_class(rt, values, line, variant)
}

pub fn win_get_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_get_pos(rt, values, line, variant)
}

pub fn win_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_wait(rt, values, line, variant)
}

pub fn win_wait_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_wait_active(rt, values, line, variant)
}

pub fn win_wait_close(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_wait_close(rt, values, line, variant)
}

pub fn win_wait_not_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_wait_not_active(rt, values, line, variant)
}

pub fn win_hide(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_hide(rt, values, line, variant)
}

pub fn win_show(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_show(rt, values, line, variant)
}

pub fn win_minimize(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_minimize(rt, values, line, variant)
}

pub fn win_maximize(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_maximize(rt, values, line, variant)
}

pub fn win_restore(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_restore(rt, values, line, variant)
}

pub fn win_close(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_close(rt, values, line, variant)
}

pub fn win_kill(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::win_kill(rt, values, line, variant)
}

pub(crate) fn the_group_is_activated(
    rt: &mut Runtime<'_>,
    name: &str,
    newest_first: bool,
    line: u32,
) -> Result<TheWalk, RuntimeError> {
    crate::builtins::the_group_is_activated(rt, name, newest_first, line)
}

pub fn group_close(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::group_close(rt, values, line, variant)
}

pub fn group_deactivate(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::group_deactivate(rt, values, line, variant)
}

pub fn control_act(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_act(rt, values, line, variant)
}

pub fn control_move(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_move(rt, values, line, variant)
}

pub fn control_set_enabled(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_set_enabled(rt, values, line, variant)
}

pub fn control_set_checked(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_set_checked(rt, values, line, variant)
}

pub fn control_visibility(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_visibility(rt, values, line, variant)
}

pub fn control_show(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_show(rt, values, line, variant)
}

pub fn control_send(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_send(rt, values, line, variant)
}

pub fn control_send_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_send_text(rt, values, line, variant)
}

pub fn control_set_style(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_set_style(rt, values, line, variant)
}

pub fn control_show_drop_down(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_show_drop_down(rt, values, line, variant)
}

pub fn control_hide_drop_down(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_hide_drop_down(rt, values, line, variant)
}

pub fn control_get_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_get_text(rt, values, line, variant)
}

pub fn control_get_focus(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_get_focus(rt, values, line, variant)
}

pub fn control_get_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_get_pos(rt, values, line, variant)
}

pub fn control_set_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_set_text(rt, values, line, variant)
}

pub fn control_get_index(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_get_index(rt, values, line, variant)
}

pub fn control_get_choice(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_get_choice(rt, values, line, variant)
}

pub fn control_find_item(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::control_find_item(rt, values, line, variant)
}

pub fn edit_get_line_count(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::edit_get_line_count(rt, values, line, variant)
}

pub fn edit_get_current_line(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::edit_get_current_line(rt, values, line, variant)
}

pub fn edit_get_current_col(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::edit_get_current_col(rt, values, line, variant)
}

pub fn edit_get_selected_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::edit_get_selected_text(rt, values, line, variant)
}

pub fn edit_get_line(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::edit_get_line(rt, values, line, variant)
}

pub fn sys_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::sys_get(rt, values, line, variant)
}

pub fn monitor_get_count(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::monitor_get_count(rt, values, line, variant)
}

pub fn monitor_get_primary(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::monitor_get_primary(rt, values, line, variant)
}

pub fn monitor_get_name(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::monitor_get_name(rt, values, line, variant)
}

pub fn image_search(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::pictures::image_search(rt, values, line, variant)
}

pub fn block_input(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::block_input(rt, values, line, variant)
}

pub fn key_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::key_wait(rt, values, line, variant)
}

pub fn list_vars(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::list_vars(rt, values, line, variant)
}

pub fn on_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::on_message(rt, values, line, variant)
}

pub fn output_debug(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::output_debug(rt, values, line, variant)
}

pub fn pause(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::pause(rt, values, line, variant)
}

pub fn post_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::post_message(rt, values, line, variant)
}

pub fn send_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::send_message(rt, values, line, variant)
}

pub fn reload(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::reload(rt, values, line, variant)
}

pub fn run_as(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::run_as(rt, values, line, variant)
}

pub fn shutdown(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::shutdown(rt, values, line, variant)
}

pub fn suspend(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::suspend(rt, values, line, variant)
}

pub fn thread_command(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::thread_command(rt, values, line, variant)
}

pub fn critical(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::critical(rt, values, line, variant)
}

pub fn hotstring(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::hotkeys::hotstring(rt, values, line, variant)
}

pub fn is_hotstring_kind(kind: crate::hotkeys::Kind) -> bool {
    kind == crate::hotkeys::Kind::Hotstring
}

pub fn dll_call_with_the_kind(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Value, (NativeFailureKind, RuntimeError)> {
    crate::builtins::dll_call_with_the_kind(rt, values, line)
}

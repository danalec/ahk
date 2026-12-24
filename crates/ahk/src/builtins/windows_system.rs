use super::*;

use crate::desktop::PixelRead;

// -- the screen -----------------------------------------------------------------

/// `Click`: a click at a place on the screen.
/// `Click`: the components of a click.
///
/// The v2 documentation says that the components may be spread across
/// the parameters, and that they are the place, the button, the number
/// of clicks, the pressing or the releasing of the button, and the way
/// the place is read. The tree carries the first three, and it says so
/// when a call asks for one of the others.
///
/// The place is two numbers, so a number that is not followed by another
/// one is the number of clicks: `Click 2` is a double click where the
/// pointer is, and not a click at (2, 0).
pub(crate) fn click(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let words = words_of(rt, values);
    let detail = crate::core_ops::input::click_words(rt, &words, line)?;
    Ok(Value::Text(detail.into()))
}

/// `MouseClick`: the button goes first, and the parameters are the ones of
/// the function of v2.
///
/// Measured on the binary of v2.0.19: the button of a
/// `MouseClick` is the first parameter, and it is a text that is not
/// spread -- `MouseClick "R D"` is refused, and so is `MouseClick 10, 20`,
/// with the "10" in the `Extra`. A button that is not one of the words of
/// v2 is refused with "Parameter #1 of MouseClick is invalid." and the
/// value in the `Extra`, with the space at the end of it cut. A button
/// that is not there is the left one, and the space alone is not a button
/// either.
///
/// The wheel and the fourth and the fifth button are the ones that the
/// desktop of the tree does not carry, and the refusal says so.
pub(crate) fn mouse_click(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let spelled = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let x = values
        .get(1)
        .and_then(|value| value.to_number())
        .map(|number| number as i64);
    let y = values
        .get(2)
        .and_then(|value| value.to_number())
        .map(|number| number as i64);
    let raw_count = values
        .get(3)
        .and_then(|value| value.to_number())
        .unwrap_or(1.0);
    let options = values
        .get(5)
        .map(|value| value.to_text_in(rt).trim().to_lowercase())
        .unwrap_or_default();
    let detail = crate::core_ops::input::mouse_click_raw(
        rt,
        &spelled,
        x,
        y,
        raw_count,
        &options,
        false,
        false,
        line,
    )?;
    Ok(Value::Text(detail.into()))
}

/// `MouseClickDrag`: a click that drags.
///
/// The button goes down at the first place, the pointer moves to the
/// second one, and the button comes up there.
pub(crate) fn mouse_click_drag(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let words = words_of(rt, values);
    crate::core_ops::input::mouse_click_drag_words(rt, &words, false, line)?;
    Ok(Value::Int(1))
}

/// `SetWorkingDir`: the working directory of the script.
///
/// The name of the directory is a subfolder of the working directory when
/// it is not an absolute path, the way v2 says it.
pub(crate) fn set_working_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let directory = text_of(rt, values, 0);
    if directory.is_empty() {
        return Err(RuntimeError {
            message: "(123) The filename, directory name, or volume label syntax is incorrect."
                .into(),
            line,
        });
    }
    rt.desktop()
        .set_working_directory(&directory)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(1))
}

/// `StrTitle`: a string in title case.
///
/// The rule is the one of the title case: the first letter of each word
/// is uppercased and the rest of the word is lowercased. A word is a run
/// of letters and of digits, so `GONE with the WIND` becomes `Gone With
/// The Wind`.
pub(crate) fn str_title(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Text(title_case(&text_of(_rt, values, 0)).into()))
}

/// `VerCompare`: two version strings, compared.
///
/// The rule is the one of `#Requires`: the numbers of the two versions
/// are compared one by one, and the component that is missing is a zero.
/// A version with a pre-release suffix is older than the same version
/// without it.
///
/// The second version may carry an operator -- `<`, `<=`, `>`, `>=` or
/// `=` -- and then the answer is whether the relation holds.
pub(crate) fn ver_compare(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = text_of(_rt, values, 0);
    let second = text_of(_rt, values, 1);
    Ok(Value::Int(crate::core_ops::version::ver_compare(&first, &second)))
}

/// `IsLabel`: whether a label of the script is there.
///
/// Measured on the binary of v2.0.19: the label is asked in
/// the scope that runs: the scope of the script, or the scope of the
/// function or of the method. The answer is one when the label is there
/// and zero when it is not, and the name of a label does not know its
/// case. A name that is empty is a name that is not there.
pub(crate) fn is_label(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = text_of(rt, values, 0);
    Ok(Value::Int(
        if crate::core_ops::runtime_ops::is_label_defined(rt, &name) {
            1
        } else {
            0
        },
    ))
}

/// The words of the arguments, one by one.
///
/// v2 writes the parts of a command in the parameters and the parameters
/// may hold more than one of them.
pub(super) fn words_of(rt: &Runtime<'_>, values: &[Value]) -> Vec<String> {
    let mut words = Vec::new();
    for value in values {
        for word in rt
            .the_text_of(value)
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| !w.is_empty())
        {
            words.push(word.to_string());
        }
    }
    words
}

/// `MouseGetPos`: where the pointer is.
///
/// v2 writes the place of the pointer into the variables of the caller,
/// and it answers with nothing. The v1 asks for more: the window that is
/// under the pointer, and the control that is under it.
///
/// Measured on the binary of v1.1.37.02: the third output is the window
/// of the top level that is under the pointer, and the fourth is the
/// control under it -- the name of it (`Button1`), or its handle when
/// the mode of the command asks for it (the bit 2). The bit 1 of the
/// mode asks for the window of the machine alone, without the search of
/// the control. The v1 has no such outputs, and the tree answered them
/// with the empty text: a script of the v1 compares the window with the
/// windows of it, and the empty text made it leave before it opened its
/// menu.
pub(crate) fn mouse_get_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let mode = values
        .get(4)
        .map(|value| value.to_text_in(rt).trim().parse::<i64>().unwrap_or(0))
        .unwrap_or(0);
    let throw_on_cursor_err = rt.dialect().the_struct_keyword_is_known();
    let info = crate::core_ops::input::mouse_get_pos_raw(
        rt,
        values.len() > 2,
        mode,
        throw_on_cursor_err,
        line,
    )?;
    let control_place = match info.control {
        crate::core_ops::input::MouseControlInfo::Empty => Value::Text("".into()),
        crate::core_ops::input::MouseControlInfo::Handle(h) => the_handle_of_the_machine(rt, h),
        crate::core_ops::input::MouseControlInfo::ClassNn(name) => Value::Text(name.into()),
    };
    let places = [
        Value::Int(info.x),
        Value::Int(info.y),
        if info.window != 0 {
            the_handle_of_the_machine(rt, info.window)
        } else {
            Value::Text("".into())
        },
        control_place,
    ];
    for (index, place) in places.into_iter().enumerate() {
        let Some(value) = values.get(index) else {
            continue;
        };
        // The place is written into the variables of the caller, and
        // those are given by reference.
        if !is_writable_reference(rt, value) {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(
                    index + 1,
                    "MouseGetPos",
                    "a VarRef",
                    value,
                ),
                line,
            });
        }
        rt.write_reference(value, place);
    }
    Ok(Value::Text("".into()))
}

/// `MouseMove`: the pointer to a place on the screen.
pub(crate) fn mouse_move(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let _ = values.get(2);
    let relative = match values.get(3) {
        None => false,
        Some(value) => {
            let text = value.to_text_in(rt);
            let text = text.trim();
            if text.is_empty() {
                false
            } else if text.eq_ignore_ascii_case("R") {
                true
            } else {
                return Err(RuntimeError {
                    message: "Parameter #4 of MouseMove is invalid.".into(),
                    line,
                });
            }
        }
    };
    let x = number_of(values, 0) as i64;
    let y = number_of(values, 1) as i64;
    let detail = crate::core_ops::input::mouse_move_raw(rt, x, y, relative, line)?;
    Ok(Value::Text(detail.into()))
}

/// `PixelGetColor`: the colour of one pixel.
///
/// Measured on the isolated desktop of `ahk-mcp` against the v2.0.33 and
/// the v2.1-alpha.40, where the `GetPixel` of the desktop answers
/// `CLR_INVALID` (`0xFFFFFFFF`): the official formats the value with
/// `_stprintf(buf, _T("0x%06X"), bgr_to_rgb(color))`
/// (`script_autoit.cpp:174-206` of the v2.0.34), so the sentinel is the
/// string `0xFFFFFF`, the low three bytes of it, and the `Slow` mode
/// throws the failure of the copy of the pixel, "(6) The handle is
/// invalid.". The official does not make a variable named `pixel`.
pub(crate) fn pixel_get_color(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (x, y) = if values.len() >= 2 {
        (number_of(values, 0) as i64, number_of(values, 1) as i64)
    } else {
        let (pointer_x, pointer_y) = rt
            .desktop()
            .mouse_position()
            .map_err(|e| desktop_failure(e, line))?;
        (pointer_x, pointer_y)
    };
    let mode = values
        .get(2)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default()
        .to_ascii_lowercase();
    let read = if mode.contains("slow") {
        rt.desktop()
            .the_pixel_of_a_capture(x, y)
            .and_then(|colour| {
                PixelRead::of_the_colour(&colour)
                    .ok_or_else(|| format!("the machine gave no colour: {colour}"))
            })
    } else {
        rt.desktop().the_pixel_read(x, y)
    };
    let colour = match read {
        Ok(PixelRead::Colour(red, green, blue)) => format!("0x{red:02X}{green:02X}{blue:02X}"),
        Ok(PixelRead::Sentinel) => "0xFFFFFF".to_string(),
        Err(error) => return Err(desktop_failure(error, line)),
    };
    Ok(Value::Text(colour.into()))
}

/// `PixelSearch`: where a colour is on the screen.
///
/// The place is written in the two variables of the caller and the answer
/// is one when the colour is there and zero when it is not, the way v2
/// does it.
///
/// Measured on the binary of v2.0.19: the command takes
/// seven parameters and the first two are references -- `PixelSearch
/// &OutputVarX, &OutputVarY, X1, Y1, X2, Y2, ColorID` -- and the
/// documentation of the v2.0.19 says the two variables are made blank
/// when the colour is not there.
pub(crate) fn pixel_search(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The place of the colour is written in the first two parameters, and
    // they are given by reference.
    for index in 0..2 {
        let Some(value) = values.get(index) else {
            continue;
        };
        if !is_writable_reference(rt, value) {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(
                    index + 1,
                    "PixelSearch",
                    "a VarRef",
                    value,
                ),
                line,
            });
        }
    }
    let x1 = number_of(values, 2) as i64;
    let y1 = number_of(values, 3) as i64;
    let x2 = number_of(values, 4) as i64;
    let y2 = number_of(values, 5) as i64;
    let colour = text_of(rt, values, 6);
    let found = rt
        .desktop()
        .pixel_search(x1, y1, x2, y2, &colour)
        .map_err(|e| desktop_failure(e, line))?;
    match found {
        Some((x, y)) => {
            rt.write_reference(&values[0], Value::Int(x));
            rt.write_reference(&values[1], Value::Int(y));
            Ok(Value::Int(1))
        }
        None => {
            // The place of v2 is blank when the colour is not there.
            rt.write_reference(&values[0], Value::Text("".into()));
            rt.write_reference(&values[1], Value::Text("".into()));
            Ok(Value::Int(0))
        }
    }
}

/// `Screenshot`: a picture of a part of the screen.
///
/// AutoHotkey v2 has no such built-in; this one is ours, and it is the
/// only name in the language that v2 would not have.
pub(crate) fn screenshot(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let x = number_of(values, 0) as i64;
    let y = number_of(values, 1) as i64;
    let width = number_of(values, 2) as i64;
    let height = number_of(values, 3) as i64;
    let name = text_of(rt, values, 4);
    let path = rt
        .desktop()
        .capture(x, y, width, height, &name)
        .map_err(|e| desktop_failure(e, line))?;
    rt.set_global("screenshot", Value::Text(path.clone().into()));
    Ok(Value::Text(path.into()))
}

// -- the windows ----------------------------------------------------------------

/// Whether the window answers the text that names it.
///
/// The text is not only a title: it may name the class of the window
/// (`ahk_class`), the executable of it (`ahk_exe`), the identifier of it
/// (`ahk_id`) or the process of it (`ahk_pid`). Measured on the binaries
/// of v1.1.37.02 and of v2.0.33: the four names are
/// read in both dialects, and the class is compared with the box that
/// it has.
pub(super) fn a_window_answers(
    mode: crate::desktop::TitleMatch,
    dialect: &dyn crate::dialect::Dialect,
    window: &crate::desktop::WindowInfo,
    wanted: &str,
    carried: bool,
    parent: Option<i64>,
) -> bool {
    let criteria = crate::desktop::criteria::WindowCriteria::parse_in(wanted, dialect);
    a_window_answers_the_criteria(
        mode, dialect, window, &criteria, &window.exe, carried, parent,
    )
}

/// Whether the window answers the criteria.
///
/// The criterion `ahk_exe` is the only one that needs the executable,
/// and it is read only when the criterion asks for it. The `parent` is
/// what the desktop says the parent of the candidate is: the criterion
/// `ahk_parent` is the one that asks for it.
pub(super) fn a_window_answers_the_criteria(
    mode: crate::desktop::TitleMatch,
    dialect: &dyn crate::dialect::Dialect,
    window: &crate::desktop::WindowInfo,
    criteria: &crate::desktop::criteria::WindowCriteria,
    exe: &str,
    carried: bool,
    parent: Option<i64>,
) -> bool {
    let mode = criteria.the_title_match_mode(mode, dialect);
    // Two `ahk_id` criteria name no window in the v2.1 (alpha.10), even
    // when the last one names a window that is there. The v1 and the v2
    // let the last one count.
    if carried && criteria.the_id_is_written_twice {
        return false;
    }
    // The membership in a group is asked by `a_window_answers_the_target`,
    // which has the groups: the criteria are asked of the window without it.
    let mut without_the_group = criteria.clone();
    without_the_group.group = None;
    without_the_group
        .matches_with_the_parent(
            &window.title,
            &window.class,
            exe,
            window.id,
            window.pid,
            window.active,
            mode,
            parent,
        )
        .unwrap_or(false)
}

/// The windows that a title names, asked of the listing of the desktop with
/// the filter of the runtime.
///
/// The callers that used to ask the desktop by the title -- the legacy `if`
/// of a window of the v1, the conditions of the hotkeys, the waits and the
/// move of a window -- come through here, so that a title with the criterion
/// `ahk_group` is asked the way every window command asks it. `Err` is the
/// reason the desktop gave for not listing its windows, and the caller
/// falls back to the question of the desktop.
pub(crate) fn the_windows_a_title_names(
    rt: &mut Runtime<'_>,
    title: &str,
) -> Result<Vec<crate::desktop::WindowInfo>, String> {
    let windows = rt.desktop().windows()?;
    let wanted = crate::desktop::TheWindowWanted {
        // The title that is not written is every window -- the way the
        // desktop reads it -- and the title that is written and empty is no
        // window at all.
        asked: !title.is_empty(),
        title: title.to_string(),
        ..Default::default()
    };
    Ok(the_windows_of_the_listing(rt, &windows, &wanted))
}

/// Whether the window that the title names is the one that has the focus:
/// the question of the desktop's `window_active`, asked of the listing
/// first.
pub(crate) fn the_title_names_the_active_window(
    rt: &mut Runtime<'_>,
    title: &str,
    mode: crate::desktop::TitleMatch,
) -> Result<WindowAnswer, String> {
    match the_windows_a_title_names(rt, title) {
        Ok(windows) => Ok(if windows.iter().any(|window| window.active) {
            WindowAnswer::Active
        } else if windows.is_empty() {
            WindowAnswer::Absent
        } else {
            WindowAnswer::NotActive
        }),
        // The listing is not there: the desktop answers by the title.
        Err(_) => rt.desktop().window_active(title, mode),
    }
}

/// Whether a window that the title names is there: the question of the
/// desktop's `window_exists`, asked of the listing first.
pub(crate) fn the_title_names_a_window(
    rt: &mut Runtime<'_>,
    title: &str,
    mode: crate::desktop::TitleMatch,
) -> Result<WindowAnswer, String> {
    match the_windows_a_title_names(rt, title) {
        Ok(windows) => Ok(if windows.is_empty() {
            WindowAnswer::Absent
        } else if windows.iter().any(|window| window.active) {
            WindowAnswer::Active
        } else {
            WindowAnswer::NotActive
        }),
        // The listing is not there: the desktop answers by the title.
        Err(_) => rt.desktop().window_exists(title, mode),
    }
}

/// The criteria of a target, with the rule of the title `A`.
///
/// The title `A` alone is the window that has the focus, and the rule
/// needs nothing else: a text or an exclusion makes the `A` a plain
/// title. It is the macro of the v1 (source `window.h:30-31` of
/// v1.1.37.02).
pub(super) fn the_criteria_of_a_target(
    wanted: &crate::desktop::TheWindowWanted,
    dialect: &dyn crate::dialect::Dialect,
) -> crate::desktop::criteria::WindowCriteria {
    let mut criteria = crate::desktop::criteria::WindowCriteria::parse_in(&wanted.title, dialect);
    if !wanted.text.is_empty()
        || !wanted.exclude_titles.is_empty()
        || !wanted.exclude_texts.is_empty()
    {
        criteria.the_active_window = false;
    }
    criteria
}

/// Whether the window answers the whole target: the title, the text of
/// one text element and the two exclusions.
///
/// Measured on the binaries of v1.1.37.02 and of v2.0.33:
/// the `WinText` matches one text element of the window, and the exclusion
/// by the title is a title and not a set of criteria -- and it
/// matches with the mode of the title, as the title does.
///
/// **The criterion `ahk_group` is asked here too.** The window has to
/// answer one specification of the group beside the rest of the target --
/// the source of the v1.1.37.02 puts the group among the criteria
/// (`window.cpp` of it, `WindowSearch::SetCriteria`) and asks every
/// criterion. Measured on that binary (`scripts/v1-probes/probe-wingroup.ahk`):
/// `ahk_group Both ahk_class AutoHotkeyGUI` finds the members of the group
/// whose class it is, `ahk_group NoSuchGroup` and `ahk_group` alone find
/// nothing, and a title written before the criterion is asked with the
/// membership.
///
/// `groups.member_of` is a group the window has to be a member of beside
/// the target: it is how the commands of the groups ask the membership
/// without writing the name of the group into a title.
#[allow(clippy::too_many_arguments)]
pub(crate) fn a_window_answers_the_target(
    mode: crate::desktop::TitleMatch,
    dialect: &dyn crate::dialect::Dialect,
    window: &crate::desktop::WindowInfo,
    wanted: &crate::desktop::TheWindowWanted,
    exe: &str,
    carried: bool,
    groups: TheGroups<'_>,
    parent: Option<i64>,
) -> bool {
    // The title that the script wrote and the empty text find no window
    // at all: measured on the binary of v2.0.33, the
    // `WinGetTitle("")` is refused with "Target window not found.".
    if wanted.asked && wanted.title.is_empty() {
        return false;
    }
    let criteria = the_criteria_of_a_target(wanted, dialect);
    let mode = criteria.the_title_match_mode(mode, dialect);
    if !a_window_answers_the_criteria(mode, dialect, window, &criteria, exe, carried, parent) {
        return false;
    }
    // The criterion `ahk_group` names the group; the group that the script
    // did not add names no window.
    let named = match &criteria.group {
        Some(name) => match the_group_named(groups.all, name) {
            Some(group) => Some(group),
            None => return false,
        },
        None => None,
    };
    // The command of a group asks the membership beside an empty target.
    let beside = if criteria.group.is_some() {
        None
    } else {
        groups.member_of
    };
    for group in named.into_iter().chain(beside) {
        if !a_window_is_a_member(
            mode,
            dialect,
            window,
            group,
            exe,
            carried,
            groups.one_deeper(),
            parent,
        ) {
            return false;
        }
    }
    if !window.has_the_text(&wanted.text) {
        return false;
    }
    for excluded in &wanted.exclude_titles {
        if mode.matches(&window.title, excluded).unwrap_or(false) {
            return false;
        }
    }
    for excluded in &wanted.exclude_texts {
        if window.has_the_text(excluded) {
            return false;
        }
    }
    true
}

/// The groups of the script, as a question about a window is asked.
#[derive(Clone, Copy)]
pub(crate) struct TheGroups<'a> {
    /// Every group of the script.
    pub all: &'a [crate::desktop::WindowGroup],
    /// The group the window has to be a member of beside the target, when
    /// the question comes from a command of the groups.
    pub member_of: Option<&'a crate::desktop::WindowGroup>,
    /// How many groups deep the question is.
    pub depth: usize,
}

/// The depth at which a group that names itself is answered "not a member".
///
/// The official has no such limit -- a group that names itself walks its
/// own criteria until the stack of the machine is over -- and the tree
/// answers instead of never answering.
pub(super) const THE_DEPTH_OF_THE_GROUPS: usize = 8;

impl TheGroups<'_> {
    /// The same groups, one group deeper.
    fn one_deeper(self) -> Self {
        TheGroups {
            depth: self.depth + 1,
            ..self
        }
    }
}

/// The group of this name, read without a case.
pub(super) fn the_group_named<'a>(
    groups: &'a [crate::desktop::WindowGroup],
    name: &str,
) -> Option<&'a crate::desktop::WindowGroup> {
    groups
        .iter()
        .find(|group| group.name.eq_ignore_ascii_case(name))
}

/// Whether the window answers one specification of the group.
///
/// Every specification is asked the way a target is asked -- the title with
/// its criteria, the text, the two exclusions -- and with the settings of
/// the moment of the use. Measured on the binary of v1.1.37.02: a
/// specification added in the mode 2 finds nothing when the group is used
/// in the mode 1, and finds its window when it is used in the mode 2.
#[allow(clippy::too_many_arguments)]
pub(super) fn a_window_is_a_member(
    mode: crate::desktop::TitleMatch,
    dialect: &dyn crate::dialect::Dialect,
    window: &crate::desktop::WindowInfo,
    group: &crate::desktop::WindowGroup,
    exe: &str,
    carried: bool,
    groups: TheGroups<'_>,
    parent: Option<i64>,
) -> bool {
    if groups.depth > THE_DEPTH_OF_THE_GROUPS {
        return false;
    }
    group.specs.iter().any(|spec| {
        let inner = TheGroups {
            member_of: None,
            ..groups
        };
        a_window_answers_the_target(
            mode,
            dialect,
            window,
            &spec.the_target(),
            exe,
            carried,
            inner,
            parent,
        )
    })
}

/// Whether a specification of the group asks for the executable of the
/// window -- directly, or through a group that it names.
pub(super) fn the_group_asks_for_the_exe(
    group: &crate::desktop::WindowGroup,
    groups: &[crate::desktop::WindowGroup],
    depth: usize,
) -> bool {
    depth <= THE_DEPTH_OF_THE_GROUPS
        && group.specs.iter().any(|spec| {
            let criteria = crate::desktop::criteria::WindowCriteria::parse(&spec.title);
            criteria.exe.is_some()
                || criteria
                    .group
                    .as_deref()
                    .and_then(|name| the_group_named(groups, name))
                    .is_some_and(|inner| the_group_asks_for_the_exe(inner, groups, depth + 1))
        })
}

/// The windows of the listing that answer the target, in the order of the
/// listing.
///
/// The listing is the one of the desktop, and the criterion is the one of
/// the runtime: it is the same for the two dialects.
pub(crate) fn the_windows_of_the_listing(
    rt: &mut Runtime<'_>,
    windows: &[crate::desktop::WindowInfo],
    wanted: &crate::desktop::TheWindowWanted,
) -> Vec<crate::desktop::WindowInfo> {
    the_windows_that_answer_in(rt, windows, wanted, None)
}

/// The windows that answer the target, in the order of the listing.
///
/// The listing is the one of the desktop, and the criterion is the one of
/// the runtime: it is the same for the two dialects.
pub(super) fn the_windows_that_answer(
    rt: &mut Runtime<'_>,
    wanted: &crate::desktop::TheWindowWanted,
    line: u32,
) -> Result<Vec<crate::desktop::WindowInfo>, RuntimeError> {
    let windows = rt
        .desktop()
        .windows()
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(the_windows_of_the_listing(rt, &windows, wanted))
}

/// The windows of the listing that are members of the group, the top one
/// first.
///
/// It is the same filter as the one of a target, and the membership is
/// asked beside an empty target: the commands of the groups and the
/// criterion `ahk_group` always agree on who is a member.
pub(crate) fn the_members_of_the_group(
    rt: &mut Runtime<'_>,
    windows: &[crate::desktop::WindowInfo],
    group: &crate::desktop::WindowGroup,
) -> Vec<crate::desktop::WindowInfo> {
    the_windows_that_answer_in(
        rt,
        windows,
        &crate::desktop::TheWindowWanted::default(),
        Some(group),
    )
}

/// The windows of the listing that answer the target, and that are members
/// of the group when one is given.
pub(super) fn the_windows_that_answer_in(
    rt: &mut Runtime<'_>,
    windows: &[crate::desktop::WindowInfo],
    wanted: &crate::desktop::TheWindowWanted,
    member_of: Option<&crate::desktop::WindowGroup>,
) -> Vec<crate::desktop::WindowInfo> {
    let mode = crate::settings::title_match_mode();
    let dialect = rt.dialect();
    let criteria = the_criteria_of_a_target(wanted, dialect);
    let carried = dialect.the_struct_keyword_is_known();
    // The executable is read only when a criterion asks for it: the one of
    // the target, or the one of a specification of the group that is asked.
    // It is a call that opens the process of each window.
    let wants_the_exe = criteria.exe.is_some() || {
        let named = criteria
            .group
            .as_deref()
            .and_then(|name| the_group_named(rt.the_window_groups(), name));
        named
            .into_iter()
            .chain(member_of)
            .any(|group| the_group_asks_for_the_exe(group, rt.the_window_groups(), 0))
    };
    // The criterion `ahk_id` names the window by the handle of it, and the
    // handle may be of a window that is a child of another one: the v1
    // (source `window.cpp:586-606` of v1.1.37.02) takes the handle as it
    // is, and a child is taken too (`window.cpp:626`, "Child windows (via
    // ahk_id) are always detectible"). The listing has only the windows of
    // the top, so the window of the handle is asked for by the desktop.
    //
    // Measured on the binary of v1.1.37.02: the
    // `WinGetClass, ahk_id %hButton%` of a button of a GUI of the script
    // answers "Button", and the `ControlGetText, , ahk_id %hButton%` of the
    // same button answers the text of it.
    if let Some(hwnd) = wanted.direct_hwnd {
        let Some(window) = rt
            .desktop()
            .window_by_id(hwnd)
            .or_else(|| windows.iter().find(|window| window.id == hwnd).cloned())
        else {
            return Vec::new();
        };
        let exe = if wants_the_exe {
            rt.desktop().window_exe(window.id)
        } else {
            String::new()
        };
        let parent = rt.desktop().window_parent(window.id).ok().flatten();
        let groups = TheGroups {
            all: rt.the_window_groups(),
            member_of,
            depth: 0,
        };
        if a_window_answers_the_target(
            mode, dialect, &window, wanted, &exe, carried, groups, parent,
        ) {
            let mut matched_window = window;
            if matched_window.exe.is_empty() && !exe.is_empty() {
                matched_window.exe = exe;
            }
            return vec![matched_window];
        }
        return Vec::new();
    }
    if let Some(wanted_id) = &criteria.id {
        let Some(number) = crate::desktop::criteria::the_number_of(wanted_id) else {
            // A criterion whose value is not a number names no window.
            return Vec::new();
        };
        let in_listing = windows.iter().any(|window| window.id == number);
        let Some(window) = rt
            .desktop()
            .window_by_id(number)
            .or_else(|| windows.iter().find(|window| window.id == number).cloned())
        else {
            return Vec::new();
        };
        let exe = if wants_the_exe {
            rt.desktop().window_exe(window.id)
        } else {
            String::new()
        };
        let parent = rt.desktop().window_parent(window.id).ok().flatten();
        let is_child = matches!(parent, Some(p) if p != 0);
        if !crate::settings::detect_hidden_windows() && !is_child && !in_listing {
            return Vec::new();
        }
        let groups = TheGroups {
            all: rt.the_window_groups(),
            member_of,
            depth: 0,
        };
        if a_window_answers_the_target(
            mode, dialect, &window, wanted, &exe, carried, groups, parent,
        ) {
            let mut matched_window = window;
            if matched_window.exe.is_empty() && !exe.is_empty() {
                matched_window.exe = exe;
            }
            return vec![matched_window];
        }
        return Vec::new();
    }
    let mut answer = Vec::new();
    for window in windows {
        let exe = if wants_the_exe {
            rt.desktop().window_exe(window.id)
        } else {
            String::new()
        };
        let parent = rt.desktop().window_parent(window.id).ok().flatten();
        let groups = TheGroups {
            all: rt.the_window_groups(),
            member_of,
            depth: 0,
        };
        if a_window_answers_the_target(
            mode, dialect, window, wanted, &exe, carried, groups, parent,
        ) {
            let mut matched_window = window.clone();
            if matched_window.exe.is_empty() && !exe.is_empty() {
                matched_window.exe = exe;
            }
            answer.push(matched_window);
        }
    }
    answer
}

/// The window that the script found last, inside a listing of the windows.
///
/// **The call that names no window asks about this one.** Measured on the
/// binary of the v2.0.33 (source `window.cpp:490-494` of it): "User passed
/// no params, so use the window most recently found by WinExist()." The
/// `WinExist` that finds a window is the one that puts it there -- the
/// `WinGetTitle` and the `WinGetClass` do not, and the tree does not either
/// (measured on the same binary).
///
/// The v1 asks about it the same way (source `script2.cpp:10911-10923` of
/// v1.1.37.02: "Use the \"last found\" window."), and it keeps it in a place
/// of its own -- the `WinLastFound` of the v1 -- and the v2 in another.
///
/// A script that found no window has no window to ask about, and the answer
/// is nothing: the window that is not there any more is not a window to ask
/// about (source `window.cpp:533-550` of the v2.0.33,
/// `GetValidLastUsedWindow`).
pub(super) fn the_window_the_script_found_last(
    rt: &Runtime<'_>,
    windows: &[crate::desktop::WindowInfo],
) -> Option<crate::desktop::WindowInfo> {
    let id = rt.active_last_window().map(|id| id.to_string())?;
    let parsed = crate::desktop::criteria::the_number_of(&id);
    windows
        .iter()
        .find(|window| window.id.to_string() == id || parsed == Some(window.id))
        .cloned()
}

/// The title of the window that the script found last.
///
/// The desktop is asked by the title of a window, and the title of the one
/// that the script found last is the title of it.
pub(super) fn the_title_of_the_window_the_script_found_last(
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<String, RuntimeError> {
    let windows = rt
        .desktop()
        .windows()
        .map_err(|reason| desktop_failure(reason, line))?;
    match the_window_the_script_found_last(rt, &windows) {
        Some(window) => Ok(window.title),
        None => Err(no_window(line)),
    }
}

/// The identifier of the window that a call names.
///
/// The call names no window: the window that the script found last. A
/// number is the identifier of a window of the machine, and a title is the
/// title of one.
pub(super) fn the_identifier_of_the_window_the_call_names(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<String, RuntimeError> {
    if let Some(id) = crate::desktop::direct_hwnd_of(values.first()) {
        return Ok(id.to_string());
    }
    match values.first() {
        Some(Value::Int(id)) => Ok(id.to_string()),
        Some(value) if !value.to_text_in(rt).is_empty() => {
            let wanted = crate::desktop::TheWindowWanted::of(values, 0);
            let windows = rt
                .desktop()
                .windows()
                .map_err(|reason| desktop_failure(reason, line))?;
            match the_windows_of_the_listing(rt, &windows, &wanted)
                .into_iter()
                .next()
            {
                Some(window) => Ok(window.id.to_string()),
                None => Err(no_window(line)),
            }
        }
        _ => {
            let windows = rt
                .desktop()
                .windows()
                .map_err(|reason| desktop_failure(reason, line))?;
            match the_window_the_script_found_last(rt, &windows) {
                Some(window) => Ok(window.id.to_string()),
                None => Err(no_window(line)),
            }
        }
    }
}

/// Whether the window of the script is the one that the call names.
///
/// The window of the script is the one that the tree made, and the controls
/// of it are the ones of the tree. A window of another program is a window
/// of the machine, and the desktop enumerates the controls of it.
pub(super) fn the_script_owns_the_window(
    rt: &mut Runtime<'_>,
    target: &str,
    line: u32,
) -> Result<bool, RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Ok(false);
    }
    let current = rt
        .desktop()
        .gui_title(0, None)
        .map_err(|reason| desktop_failure(reason, line))?;
    if !target.is_empty() && current.contains(target) {
        return Ok(true);
    }
    let criteria = crate::desktop::criteria::WindowCriteria::parse_in(target, rt.dialect());
    if criteria.id.is_some()
        && let Ok(windows) = rt.desktop().windows()
    {
        let wanted = crate::desktop::TheWindowWanted {
            title: target.to_string(),
            text: String::new(),
            exclude_titles: Vec::new(),
            exclude_texts: Vec::new(),
            asked: true,
            direct_hwnd: None,
        };
        if let Some(matched) = the_windows_of_the_listing(rt, &windows, &wanted).first() {
            return Ok(matched.title == current);
        }
    }
    Ok(false)
}

/// The window a call of the family names, inside a listing of the windows.
///
/// Measured on the binary of v2.0.19: a number is the id of a
/// window of this runtime, and a text is a title matched the way the script
/// matches it -- the mode of the settings.
///
/// **The call that names no window asks about the window that the script
/// found last**, and not about the window that is in the foreground of the
/// machine: measured on the binary of the v2.0.33, the `WinGetTitle()` of a
/// script that found the "Magnifier" answers "Magnifier", and the
/// `WinGetTitle()` of a script that found no window at all is refused with
/// "Target window not found.".
pub(super) fn the_window_in(
    rt: &mut Runtime<'_>,
    windows: &[crate::desktop::WindowInfo],
    value: Option<&Value>,
) -> Result<Option<crate::desktop::WindowInfo>, RuntimeError> {
    if let Some(id) = crate::desktop::direct_hwnd_of(value) {
        return Ok(windows.iter().find(|window| window.id == id).cloned());
    }
    match value {
        Some(Value::Int(id)) => Ok(windows.iter().find(|window| window.id == *id).cloned()),
        Some(value) if !value.to_text_in(rt).is_empty() => {
            let wanted = value.to_text_in(rt);
            // The "A" is the active window: the v1 and the v2 answer
            // the number of it, and not the number of a window that has
            // the title "A".
            //
            // Measured on the binary of v1.1.37.02: the
            // `WinActive("A")` of the v1 answers the handle of the
            // window that has the focus, and the tree answered zero: the
            // a script of the v1 compares the active window with the
            // windows of it, and the zero made it leave before it painted
            // the background.
            if wanted.eq_ignore_ascii_case("A") {
                return Ok(windows.iter().find(|window| window.active).cloned());
            }
            let mode = crate::settings::title_match_mode();
            let dialect = rt.dialect();
            let carried = dialect.the_struct_keyword_is_known();
            let criteria = crate::desktop::criteria::WindowCriteria::parse_in(&wanted, dialect);
            let wants_exe = criteria.exe.is_some();
            for window in windows {
                let exe = if wants_exe && window.exe.is_empty() {
                    rt.desktop().window_exe(window.id)
                } else {
                    window.exe.clone()
                };
                let parent = rt.desktop().window_parent(window.id).ok().flatten();
                if a_window_answers_the_criteria(
                    mode,
                    rt.dialect(),
                    window,
                    &criteria,
                    &exe,
                    carried,
                    parent,
                ) {
                    return Ok(Some(window.clone()));
                }
            }
            Ok(None)
        }
        _ => Ok(the_window_the_script_found_last(rt, windows)),
    }
}

/// The failure of a window query that found nothing.
///
/// Measured on the binary of v2.0.19: `WinGetID`, `WinGetIDLast`
/// and `WinGetClass` of a window that is not there answer "Target window not
/// found.", and the `Extra` of the failure is the title that was asked about.
pub(super) fn no_window(line: u32) -> RuntimeError {
    RuntimeError {
        message: "Target window not found.".to_string(),
        line,
    }
}

pub(crate) fn window_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The listing names the window the way v2 answers it: measured on the
    // binary of v2.0.19, `WinActive("A")` is the id of the
    // active window, and not one.
    //
    // The text of the window and the two exclusions are part of it
    // too: measured on the binary of v2.0.33, the
    // `WinActive` of a window by the text of one text element of it
    // finds the window.
    // The "A" is the active window: the v1 and the v2 answer the number
    // of it, and the listing of the windows is not filtered by a title
    // that no window has.
    //
    // Measured on the binary of v1.1.37.02: the
    // `WinActive("A")` of the v1 answers the handle of the window that
    // has the focus, and the tree answered zero: a script of the v1
    // compares the active window with the windows of it, and the zero
    // made it leave before it painted the background.
    if values
        .first()
        .map(|value| value.to_text_in(rt).eq_ignore_ascii_case("A"))
        .unwrap_or(false)
    {
        let Ok(window) = rt.desktop().active_window(false) else {
            return Ok(Value::Int(0));
        };
        if let Some(window) = &window {
            the_last_window_is_remembered(rt, window);
        }
        return Ok(Value::Int(window.map(|window| window.id).unwrap_or(0)));
    }
    let wanted = window_target(values)?;
    let include_text = !wanted.text.is_empty()
        || !wanted.exclude_texts.is_empty()
        || wanted.title.to_ascii_lowercase().contains("ahk_group");
    match rt.desktop().active_window(include_text) {
        Ok(Some(active)) => {
            let single = [active];
            let windows = the_windows_of_the_listing(rt, &single, &wanted);
            let window = the_window_in(rt, &windows, values.first())?;
            // Measured on the binary of v2.0.33:
            // the `WinMinimize` that follows a `WinActive` that found its
            // window acts on that window: the window is the last one found.
            if let Some(window) = &window {
                the_last_window_is_remembered(rt, window);
            }
            return Ok(Value::Int(match window {
                Some(window) if window.active => window.id,
                _ => 0,
            }));
        }
        Ok(None) => return Ok(Value::Int(0)),
        Err(reason) => {
            // A window of the listing that is not there is the answer of the
            // desktop itself, and a window that is named by its id cannot be
            // looked up without the listing.
            if matches!(values.first(), Some(Value::Int(_))) {
                return Err(RuntimeError {
                    message: format!("WinActive cannot look a window up by its id: {reason}"),
                    line,
                });
            }
        }
    }
    let title = text_of(rt, values, 0);
    let mode = crate::settings::title_match_mode();
    match rt
        .desktop()
        .window_active(&title, mode)
        .map_err(|e| desktop_failure(e, line))?
    {
        WindowAnswer::Active => Ok(Value::Int(1)),
        // A window that is not there is not the active one, and a window
        // that is there but is not in front is not the active one either.
        WindowAnswer::NotActive | WindowAnswer::Absent => Ok(Value::Int(0)),
        WindowAnswer::Unknown(reason) => Err(RuntimeError {
            message: format!("WinActive cannot answer: {reason}"),
            line,
        }),
    }
}

/// `WinExist`: whether a window with this title exists.
///
/// It shares its handler with `WinActive`, and the variant says which of
/// the two it is: a window that exists is the answer, whether it is the
/// active one or not.
pub(crate) fn window_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The answer of v2 is the id of the window that is there, and not one:
    // measured on the binary of v2.0.19, `WinExist("A")` is the
    // id of the active window.
    //
    // The text of the window and the two exclusions are part of it
    // too.
    let wanted = window_target(values)?;
    match rt.desktop().windows() {
        Ok(windows) => {
            let windows = the_windows_of_the_listing(rt, &windows, &wanted);
            let window = the_window_in(rt, &windows, values.first())?;
            // The window that was found is the last one: a `Win*` call
            // that names no window after this one asks about it, the way
            // the reference carries the last found window.
            if let Some(window) = &window {
                rt.remember_the_last_window(&window.id.to_string());
            }
            return Ok(Value::Int(window.map(|window| window.id).unwrap_or(0)));
        }
        Err(reason) => {
            if matches!(values.first(), Some(Value::Int(_))) {
                return Err(RuntimeError {
                    message: format!("WinExist cannot look a window up by its id: {reason}"),
                    line,
                });
            }
        }
    }
    let title = text_of(rt, values, 0);
    let mode = crate::settings::title_match_mode();
    match rt
        .desktop()
        .window_exists(&title, mode)
        .map_err(|e| desktop_failure(e, line))?
    {
        WindowAnswer::Active | WindowAnswer::NotActive => Ok(Value::Int(1)),
        // A window that is not there is not there: the answer is false,
        // and not a failure.
        WindowAnswer::Absent => Ok(Value::Int(0)),
        WindowAnswer::Unknown(reason) => Err(RuntimeError {
            message: format!("WinExist cannot answer: {reason}"),
            line,
        }),
    }
}

/// `WinGetTitle`: the title of the window that the call names.
///
/// The call that names no window asks about the window that the script found
/// last, and a script that found none has no window to ask about: measured
/// on the binary of the v2.0.33, the `WinGetTitle()` of such a script is
/// refused with "Target window not found.". The tree answered with the
/// window that is in the foreground of the machine.
pub(crate) fn win_get_title(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // Measured on the binary of v2.0.19: the title of a window
    // that is not there is "Target window not found.", while the empty text
    // and the omitted one ask about the active window, which the tree has
    // always answered with the empty text when there is none.
    //
    // The text of the window and the two exclusions are part of it too:
    // measured on the binary of v2.0.33, the `WinGetTitle`
    // of a window by the text of one text element of it finds the
    // window, and the `WinGetTitle` with the exclusion of its title
    // finds no window at all and answers "Target window not found.".
    let wanted = window_target(values)?;
    // The title that the script wrote and the empty text find no window
    // at all: measured on the binary of v2.0.33, the
    // `WinGetTitle("")` is refused with "Target window not found.".
    //
    // The number is the identifier of the window, and not its title.
    let asked = !values.is_empty();
    if wanted.asked && wanted.title.is_empty() {
        return Err(no_window(line));
    }
    if let Ok(windows) = rt.desktop().windows() {
        let windows = the_windows_of_the_listing(rt, &windows, &wanted);
        let window = the_window_in(rt, &windows, values.first())?;
        let title = match window {
            Some(window) => window.title,
            // The call that names no window asks about the window that the
            // script found last, and a script that found none has no window
            // to ask about: measured on the binary of the v2.0.33, the
            // `WinGetTitle()` of such a script is refused with "Target
            // window not found.".
            //
            // The v1 writes the empty text instead of refusing: measured on
            // the binary of v1.1.37.02 (source `script2.cpp:3841-3870` of
            // it: "Even if target_window is NULL, we want to continue on so
            // that the output param is set to be the empty string").
            None if rt.dialect().policy().runtime.win_get_title_missing_is_blank => String::new(),
            None => return Err(no_window(line)),
        };
        // The pause of v2 follows a windowing function, and a delay of -1 is
        // no pause at all.
        let delay = crate::settings::the_win_delay();
        if delay > 0 {
            rt.sleep_ms(delay as u64);
        }
        return Ok(Value::Text(title.into()));
    }
    if asked && matches!(values.first(), Some(Value::Int(_))) {
        let reason = rt.desktop().windows().err().unwrap_or_default();
        return Err(RuntimeError {
            message: format!("WinGetTitle cannot look a window up by its id: {reason}"),
            line,
        });
    }
    let title = rt
        .desktop()
        .active_window_title()
        .map_err(|e| desktop_failure(e, line))?;
    // The pause of v2 follows a windowing function, and a delay of -1 is no
    // pause at all.
    let delay = crate::settings::the_win_delay();
    if delay > 0 {
        rt.sleep_ms(delay as u64);
    }
    Ok(Value::Text(title.unwrap_or_default().into()))
}

// -- the processes ----------------------------------------------------------------

/// The process a call names: the text of it, and nothing when the call names
/// nothing.
///
/// The text is the pid or the name of a process, and the desktop reads it the
/// way the binary reads it: a text that is a number is a pid, and the rest is
/// a name. Nothing means the process of the script itself.
pub(super) fn the_process_of(rt: &Runtime<'_>, values: &[Value], index: usize) -> Option<String> {
    values.get(index).map(|value| rt.the_text_of(value))
}

/// The timeout of a wait, in seconds, and nothing when the call gives none.
///
/// The timeout of the binary is a number of seconds and it may be a text that
/// holds one; a call that gives none waits forever.
pub(super) fn the_timeout_of(
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<Option<f64>, RuntimeError> {
    if values.get(index).is_none() {
        return Ok(None);
    }
    Ok(Some(number_argument(values, index, line, name)?))
}

/// The failure of a process that is not there.
///
/// Measured on the binary of v2.0.19: `ProcessGetName` and
/// `ProcessGetPath` of a pid that is not there answer "Target process not
/// found.", of the class `TargetError`, and the name of the built-in is in
/// the `What`.
pub(super) fn no_process(line: u32) -> RuntimeError {
    RuntimeError {
        message: "Target process not found.".to_string(),
        line,
    }
}

/// `ProcessExist`: whether a process is there, and the pid of it.
///
/// Measured on the binary of v2.0.19: the answer is the pid of
/// the process, and zero when there is none; a call with no parameter asks
/// about the process of the script itself, and a pid that is not there is
/// zero and not a failure.
pub(crate) fn process_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let which = the_process_of(rt, values, 0);
    let pid = rt
        .desktop()
        .process_exist(which.as_deref())
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(pid as i64))
}

/// `ProcessGetName`: the name of the executable of a process.
///
/// Measured on the binary of v2.0.19: the name is the file name
/// of the executable -- "AutoHotkey64.exe", and not the path -- and a process
/// that is not there is the failure "Target process not found.".
pub(crate) fn process_get_name(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let which = the_process_of(rt, values, 0);
    let answer = rt
        .desktop()
        .process_name(which.as_deref())
        .map_err(|e| desktop_failure(e, line))?;
    match answer {
        Some(name) => Ok(Value::Text(name.into())),
        None => Err(no_process(line)),
    }
}

/// `ProcessGetPath`: the full path of the executable of a process.
///
/// Measured on the binary of v2.0.19: the path is the whole
/// path of the executable, and a process that is not there is the failure
/// "Target process not found.".
pub(crate) fn process_get_path(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let which = the_process_of(rt, values, 0);
    let answer = rt
        .desktop()
        .process_path(which.as_deref())
        .map_err(|e| desktop_failure(e, line))?;
    match answer {
        Some(path) => Ok(Value::Text(path.into())),
        None => Err(no_process(line)),
    }
}

/// `ProcessGetParent`: the pid of the parent of a process.
///
/// Measured on the binary of v2.0.19: the answer is the pid of
/// the parent, and zero for a process that is not there -- the parent of a
/// process that is not there is not a failure.
pub(crate) fn process_get_parent(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let which = the_process_of(rt, values, 0);
    let pid = rt
        .desktop()
        .process_parent(which.as_deref())
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(pid as i64))
}

/// `ProcessClose`: close a process, and answer the pid of it.
///
/// Measured on the binary of v2.0.19: the answer is the pid
/// that was closed, and zero when the process was not there or could not be
/// closed -- the binary answers zero for a process it could not open, too.
pub(crate) fn process_close(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(which) = the_process_of(rt, values, 0) else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "ProcessClose"),
            line,
        });
    };
    let pid = rt
        .desktop()
        .process_close(&which)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(pid as i64))
}

/// `ProcessWait`: wait for a process to be there.
///
/// Measured on the binary of v2.0.19: the answer is the pid of
/// the process when it appears, and zero at the timeout; a call with no
/// timeout waits forever.
pub(crate) fn process_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(which) = the_process_of(rt, values, 0) else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "ProcessWait"),
            line,
        });
    };
    let timeout = the_timeout_of(values, 1, "ProcessWait", line)?;
    let pid = rt
        .desktop()
        .process_wait(&which, timeout)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(pid as i64))
}

/// `ProcessWaitClose`: wait for a process that is there to close.
///
/// Measured on the binary of v2.0.19: the answer is zero when
/// the process is gone -- a process that never existed is gone -- and the pid
/// of the process that is still there at the timeout.
pub(crate) fn process_wait_close(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(which) = the_process_of(rt, values, 0) else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "ProcessWaitClose"),
            line,
        });
    };
    let timeout = the_timeout_of(values, 1, "ProcessWaitClose", line)?;
    let pid = rt
        .desktop()
        .process_wait_close(&which, timeout)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(pid as i64))
}

/// `ProcessSetPriority`: the priority of a process, and the pid of it.
///
/// Measured on the binary of v2.0.19: the binary reads only the
/// first letter of the priority word -- "Bogus" is the below-normal class,
/// and a number is an invalid parameter -- the call answers the pid of the
/// process, and a process that is not there is the failure "Target process
/// not found.". A call with no process named is the process of the script
/// itself, and an empty text there is the script itself too.
pub(crate) fn process_set_priority(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let priority = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let letter = priority
        .chars()
        .next()
        .map(|letter| letter.to_ascii_uppercase());
    if !matches!(letter, Some('L' | 'B' | 'N' | 'A' | 'H' | 'R')) {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "ProcessSetPriority"),
            line,
        });
    }
    let which = the_process_of(rt, values, 1);
    let answer = rt
        .desktop()
        .process_set_priority(&priority, which.as_deref())
        .map_err(|e| desktop_failure(e, line))?;
    match answer {
        Some(pid) => Ok(Value::Int(pid as i64)),
        None => Err(no_process(line)),
    }
}

// -- the screen and the machine --------------------------------------------------

/// The monitor a call of the monitor family names, and the monitors of the
/// desktop.
///
/// Measured on the binary of v2.0.19: an omitted number and the
/// number zero ask about the primary monitor; a number that is not a monitor
/// of the desktop is "Parameter #1 of <name> is invalid." with the number in
/// the `Extra`; a text that holds a number is a number, and the part of it
/// after the point is cut.
pub(super) fn the_monitor_of(
    rt: &mut Runtime<'_>,
    values: &[Value],
    name: &str,
    line: u32,
) -> Result<(usize, Vec<crate::desktop::Monitor>), RuntimeError> {
    let wanted = match values.first() {
        None => 0,
        Some(value) => token_to_int64(value) as i32 as i64,
    };
    let monitors = rt
        .desktop()
        .monitors()
        .map_err(|e| desktop_failure(e, line))?;
    if wanted == 0 {
        let primary = rt
            .desktop()
            .primary_monitor()
            .map_err(|e| desktop_failure(e, line))?;
        if primary == 0 || primary > monitors.len() {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(1, name),
                line,
            });
        }
        return Ok((primary, monitors));
    }
    if wanted < 0 || wanted as usize > monitors.len() {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, name),
            line,
        });
    }
    Ok((wanted as usize, monitors))
}

/// The monitor at a place, counted from one, when it is there.
pub(super) fn the_monitor_at(
    monitors: &[crate::desktop::Monitor],
    index: usize,
) -> Option<crate::desktop::Monitor> {
    monitors.get(index.checked_sub(1)?).cloned()
}

/// `MonitorGet`: the bounds of a monitor.
pub(crate) fn monitor_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_monitor_bounds_into(rt, values, line, "MonitorGet")
}

/// `MonitorGetCount`: how many monitors the desktop has.
///
/// Measured on the binary of v2.0.19: the answer is the number
/// of the monitors, and a desktop with one screen answers one.
pub(crate) fn monitor_get_count(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let monitors = rt
        .desktop()
        .monitors()
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(monitors.len() as i64))
}

/// `MonitorGetName`: the name of a monitor.
///
/// Measured on the binary of v2.0.19: the name of the monitor
/// of the binary is "\\.\DISPLAY1", the name the system gives it; the name of
/// an output of a Wayland compositor is the name of the output. A desktop
/// that does not say the name of its monitors is refused with the reason.
pub(crate) fn monitor_get_name(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (index, monitors) = the_monitor_of(rt, values, "MonitorGetName", line)?;
    let Some(monitor) = the_monitor_at(&monitors, index) else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "MonitorGetName"),
            line,
        });
    };
    if monitor.name.is_empty() {
        return Err(RuntimeError {
            message: "this desktop does not say the name of its monitors.".to_string(),
            line,
        });
    }
    Ok(Value::Text(monitor.name.into()))
}

/// `MonitorGetPrimary`: the number of the primary monitor.
///
/// Measured on the binary of v2.0.19: the answer counts from
/// one, and it is the number that a call of `MonitorGet` with no monitor
/// answers.
pub(crate) fn monitor_get_primary(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let index = rt
        .desktop()
        .primary_monitor()
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(index as i64))
}

/// `MonitorGetWorkArea`: the part of a monitor that the panels leave.
///
/// Measured on the binary of v2.0.19: the shape is the one of
/// `MonitorGet`, and the work area of the monitor of the binary was the
/// screen less the bar of the taskbar -- 0, 0, 3840, 2112 for a screen of
/// 3840 by 2160. A desktop that does not say the work area of its monitors
/// is refused with the reason.
pub(crate) fn monitor_get_work_area(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (index, monitors) = the_monitor_of(rt, values, "MonitorGetWorkArea", line)?;
    if the_monitor_at(&monitors, index).is_none() {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "MonitorGetWorkArea"),
            line,
        });
    }
    let Some((left, top, right, bottom)) = rt
        .desktop()
        .monitor_work_area(index)
        .map_err(|e| desktop_failure(e, line))?
    else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "MonitorGetWorkArea"),
            line,
        });
    };
    for (place, number) in [(1, left), (2, top), (3, right), (4, bottom)] {
        if let Some(value) = values.get(place) {
            rt.write_reference(value, Value::Int(number));
        }
    }
    Ok(Value::Int(1))
}

/// `SysGet`: a metric of the system.
///
/// Measured on the binary of v2.0.19, with the source of it
/// read beside the measurements: the number of `SysGet` is the number of a
/// metric of `GetSystemMetrics`, and the binary answers it as it is. The
/// numbers that are about the screen are the ones this desktop can answer --
/// 0 and 1 are the width and the height of the primary monitor, 16 the width
/// of a full screen, 76 to 79 the virtual screen, 80 the number of monitors
/// and 81 the one metric of the format of the displays. The other metrics are
/// the ones of the window manager of Windows, and the number of one of them
/// is refused with the reason; a number that is not a metric at all is zero,
/// which is what the binary answers for one.
pub(crate) fn sys_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(value) = values.first() else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "SysGet"),
            line,
        });
    };
    // The number is the one of `GetSystemMetrics`, read the way the binary
    // reads it: the part of a float after the point is cut.
    let metric = token_to_int64(value) as i32 as i64;
    let monitors = rt
        .desktop()
        .monitors()
        .map_err(|e| desktop_failure(e, line))?;
    if monitors.is_empty() && (0..=102).contains(&metric) && metric != 81 {
        return Err(RuntimeError {
            message: format!(
                "the compositor published no monitor, so the metric {metric} of SysGet is not \
                 known."
            ),
            line,
        });
    }
    let answer = match metric {
        0 | 16 => {
            let index = rt
                .desktop()
                .primary_monitor()
                .map_err(|e| desktop_failure(e, line))?;
            match the_monitor_at(&monitors, index) {
                Some(monitor) => monitor.width(),
                None => 0,
            }
        }
        1 => {
            let index = rt
                .desktop()
                .primary_monitor()
                .map_err(|e| desktop_failure(e, line))?;
            match the_monitor_at(&monitors, index) {
                Some(monitor) => monitor.height(),
                None => 0,
            }
        }
        // The virtual screen: the box around all of the monitors.
        76 => monitors
            .iter()
            .map(|monitor| monitor.left)
            .min()
            .unwrap_or(0),
        77 => monitors
            .iter()
            .map(|monitor| monitor.top)
            .min()
            .unwrap_or(0),
        78 => {
            let left = monitors.iter().map(|m| m.left).min().unwrap_or(0);
            let right = monitors.iter().map(|m| m.right).max().unwrap_or(0);
            right - left
        }
        79 => {
            let top = monitors.iter().map(|m| m.top).min().unwrap_or(0);
            let bottom = monitors.iter().map(|m| m.bottom).max().unwrap_or(0);
            bottom - top
        }
        80 => monitors.len() as i64,
        // The one metric of the format: every output of a compositor is the
        // same format as far as a script can see, and the binary answers 1
        // for the one screen of its machine.
        81 => 1,
        other if (0..=102).contains(&other) => {
            match rt.desktop().system_metric(other as i32) {
                Some(value) => value,
                None => {
                    return Err(RuntimeError {
                        message: format!(
                            "SysGet({other}) is a metric of the window manager of Windows, and this \
                             desktop does not have one."
                        ),
                        line,
                    });
                }
            }
        }
        // A number that is not a metric of the system is zero, which is what
        // the binary answers for one: measured on it,
        // `SysGet(-1)` and `SysGet(1000)` are zero.
        _ => 0,
    };
    Ok(Value::Int(answer))
}

/// `SysGetIPAddresses`: the addresses of the machine.
///
/// Measured on the binary of v2.0.19: the answer is an array of
/// texts, one for each address of the machine, and the address of the
/// loopback is not one of them.
pub(crate) fn sys_get_ip_addresses(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let addresses = rt
        .desktop()
        .ip_addresses()
        .map_err(|e| desktop_failure(e, line))?;
    // The answer of v2 is an `Array`, and not a list of the runtime: a script
    // asks it for its `Length` and its items the way it asks an array.
    let items: Vec<Value> = addresses.into_iter().map(Value::text).collect();
    crate::classes::array::construct(&items, rt, line).map_err(|failure| RuntimeError {
        message: the_message_of(failure),
        line,
    })
}

// -- the keyboard, the debugger, the trash and the drives -------------------------

/// `SetCapsLockState`, `SetNumLockState` and `SetScrollLockState`: the state
/// of a lock light of the keyboard.
///
/// Measured on the binary of v2.0.19: "On" turns the light on
/// and "Off" turns it out -- and `GetKeyState(<lock>, "T")` reads the state
/// back, one for the light that is on. Every other word, "Toggle" included,
/// leaves the state as it was, and no word is a failure.
///
/// The "Toggle" of the documentation presses the key of the lock, which
/// turns the lamp of the physical keyboard; the state that `GetKeyState`
/// reads is the one the program set, and it does not move.
pub(super) fn set_lock_state(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    lock: &str,
) -> Result<Value, RuntimeError> {
    let word = text_of(rt, values, 0).trim().to_lowercase();
    match word.as_str() {
        "alwaysoff" => {
            rt.desktop()
                .set_lock_always(lock, Some(false))
                .map_err(|reason| desktop_failure(reason, line))?;
            rt.desktop()
                .set_lock_light(lock, false)
                .map_err(|reason| desktop_failure(reason, line))?;
        }
        "alwayson" => {
            rt.desktop()
                .set_lock_always(lock, Some(true))
                .map_err(|reason| desktop_failure(reason, line))?;
            rt.desktop()
                .set_lock_light(lock, true)
                .map_err(|reason| desktop_failure(reason, line))?;
        }
        "on" => {
            rt.desktop()
                .set_lock_always(lock, None)
                .map_err(|reason| desktop_failure(reason, line))?;
            rt.desktop()
                .set_lock_light(lock, true)
                .map_err(|reason| desktop_failure(reason, line))?;
        }
        "off" => {
            rt.desktop()
                .set_lock_always(lock, None)
                .map_err(|reason| desktop_failure(reason, line))?;
            rt.desktop()
                .set_lock_light(lock, false)
                .map_err(|reason| desktop_failure(reason, line))?;
        }
        "" => {
            rt.desktop()
                .set_lock_always(lock, None)
                .map_err(|reason| desktop_failure(reason, line))?;
        }
        _ => {}
    }
    Ok(Value::Text("".into()))
}

/// `OutputDebug`: a text for the debugger of the machine.
///
/// Measured on the binary of v2.0.19: the parameter is a text,
/// and the answer is the empty text. A machine whose debugger is the standard
/// error of the process writes the text there, and the report of the runner on
/// the standard output is not touched.
pub(crate) fn output_debug(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    rt.desktop()
        .output_debug(&text)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `FileRecycle`: a file, a folder, or the files that a pattern matches.
///
/// Measured on the binary of v2.0.19: the answer is the empty
/// text, a plain path that is not there is the failure "Failed", a pattern
/// that matches nothing is not a failure, and an empty path is "Parameter #1
/// of FileRecycle is invalid." with the empty text in the `Extra`.
pub(crate) fn file_recycle(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(value) = values.first() else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "FileRecycle"),
            line,
        });
    };
    let pattern = value.to_text_in(rt);
    if pattern.is_empty() {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "FileRecycle"),
            line,
        });
    }
    rt.desktop()
        .recycle(&pattern)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `FileRecycleEmpty`: empty the trash of the machine.
///
/// Measured on the binary of v2.0.19: the answer is the empty
/// text, and the drive that is named is the trash that is emptied.
pub(crate) fn file_recycle_empty(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let drive = values
        .first()
        .map(|value| value.to_text_in(rt))
        .filter(|text| !text.is_empty());
    rt.desktop()
        .empty_trash(drive.as_deref())
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

// -- the rest -------------------------------------------------------------------

/// Whether the style of a message box is one the machine does not take.
///
/// Measured on the binary of v1.1.37.02 with the controlled dialog of the
/// headless build (`target/tmp/h7/msgbox-measured.md`): the options of the v1
/// are the `uType` of the message box of the machine -- the set of the buttons
/// in the four lowest bits, the icon in the four after them and the default
/// button in the two after those -- and a set above 6, an icon above 4 or a
/// default button above 2 answers "Parameter #1 invalid." and ends the line
/// (the probes of 7, 8, 15, 112 and 768). A default button the set does not
/// have (4+512 and 1+512) is taken by the machine.
pub(super) fn parse_v2_msgbox_options(raw: &str, line: u32) -> Result<(i64, Option<f64>), RuntimeError> {
    let mut flags: i64 = 0;
    let mut timeout: Option<f64> = None;
    for token in raw.split([' ', '\t']).filter(|t| !t.is_empty()) {
        let lower = token.to_ascii_lowercase();
        if let Some(hex) = lower.strip_prefix("0x") {
            let Ok(v) = i64::from_str_radix(hex, 16) else {
                return Err(RuntimeError {
                    message: "Invalid option.".to_string(),
                    line,
                });
            };
            flags |= v;
            continue;
        }
        if let Ok(v) = lower.parse::<i64>() {
            flags |= v;
            continue;
        }
        match lower.as_str() {
            "ok" | "o" => {}
            "okcancel" | "o/c" => flags |= 1,
            "abortretryignore" | "a/r/i" => flags |= 2,
            "yesnocancel" | "y/n/c" => flags |= 3,
            "yesno" | "y/n" => flags |= 4,
            "retrycancel" | "r/c" => flags |= 5,
            "canceltrycontinue" | "c/t/c" => flags |= 6,
            "iconx" => flags |= 0x10,
            "icon?" => flags |= 0x20,
            "icon!" => flags |= 0x30,
            "iconi" => flags |= 0x40,
            _ if lower.starts_with("default") => {
                let rest = &lower[7..];
                let Ok(n) = rest.parse::<u32>() else {
                    return Err(RuntimeError {
                        message: "Invalid option.".to_string(),
                        line,
                    });
                };
                match n {
                    1 => {}
                    2 => flags |= 0x100,
                    3 => flags |= 0x200,
                    4 => flags |= 0x300,
                    _ => {}
                }
            }
            _ if lower.starts_with('t') => {
                let rest = &lower[1..];
                let Ok(secs) = rest.parse::<f64>() else {
                    return Err(RuntimeError {
                        message: "Invalid option.".to_string(),
                        line,
                    });
                };
                if !secs.is_finite() || secs < 0.0 {
                    return Err(RuntimeError {
                        message: "Invalid option.".to_string(),
                        line,
                    });
                }
                timeout = Some(secs);
            }
            _ if lower.starts_with("owner") => {
                let rest = &lower[5..];
                if !rest.is_empty() {
                    let valid = if let Some(hex) = rest.strip_prefix("0x") {
                        i64::from_str_radix(hex, 16).is_ok()
                    } else {
                        rest.parse::<i64>().is_ok()
                    };
                    if !valid {
                        return Err(RuntimeError {
                            message: "Invalid option.".to_string(),
                            line,
                        });
                    }
                }
            }
            _ => {
                return Err(RuntimeError {
                    message: "Invalid option.".to_string(),
                    line,
                });
            }
        }
    }
    Ok((flags, timeout))
}

pub(super) fn the_style_of_the_box_is_invalid(options: i64) -> bool {
    (options & 0x0F) > 6 || ((options & 0xF0) >> 4) > 4 || ((options & 0x300) >> 8) > 2
}

/// The names of the buttons of the set of the options.
///
/// The sets are the ones the machine takes: 0 is OK alone, 1 is OK and
/// Cancel, 2 is Abort, Retry and Ignore, 3 is Yes, No and Cancel, 4 is Yes
/// and No, 5 is Retry and Cancel, and 6 is Cancel, Try Again and Continue.
pub(super) fn the_buttons_of_the_box(options: i64) -> &'static [&'static str] {
    match options & 0x0F {
        1 => &["OK", "Cancel"],
        2 => &["Abort", "Retry", "Ignore"],
        3 => &["Yes", "No", "Cancel"],
        4 => &["Yes", "No"],
        5 => &["Retry", "Cancel"],
        6 => &["Cancel", "TryAgain", "Continue"],
        _ => &["OK"],
    }
}

/// The button that a box that answers itself presses.
///
/// The variable of the environment `AHK_MSGBOX_ANSWER` names the button of
/// a person who clicked, and it wins over everything else: the names are the
/// ones of the tree (`OK`, `Cancel`, `Yes`, `TryAgain`, `Continue`,
/// `Timeout`) and the `ID` names of the builds of the hub (`IDOK`,
/// `IDCANCEL`, ...), and the case of the letters does not matter. A name
/// that is neither a button of the set nor `Timeout` is not a click.
///
/// Nobody clicking a box that has a time is the `Timeout` -- that is what
/// the machine does when the time runs out -- and a box that has no time
/// answers the button it would have focused, which is the default button of
/// the options. A default button the set does not have leaves the first one
/// focused.
pub(super) fn the_button_the_box_answers_with(
    buttons: &[&'static str],
    options: i64,
    timeout: Option<f64>,
) -> &'static str {
    if let Some(named) = the_button_that_the_environment_names(buttons) {
        return named;
    }
    if timeout.is_some() {
        return "Timeout";
    }
    let index = ((options & 0x300) >> 8) as usize;
    buttons.get(index).copied().unwrap_or(buttons[0])
}

/// The button of the set that `AHK_MSGBOX_ANSWER` names, when it names one.
///
/// The variable is read at the moment of the box, and not once for the
/// process: a script that wants a click of its own sets it before the box
/// (`EnvSet, AHK_MSGBOX_ANSWER, Yes`), the way it does in the builds of the
/// hub.
pub(super) fn the_button_that_the_environment_names(buttons: &[&'static str]) -> Option<&'static str> {
    #[cfg(feature = "std")]
    {
        let named = std::env::var("AHK_MSGBOX_ANSWER").ok()?;
        let upper = named.trim().to_ascii_uppercase();
        let wanted: &str = match upper.as_str() {
            "IDOK" => "OK",
            "IDCANCEL" => "Cancel",
            "IDABORT" => "Abort",
            "IDRETRY" => "Retry",
            "IDIGNORE" => "Ignore",
            "IDYES" => "Yes",
            "IDNO" => "No",
            "IDTRYAGAIN" => "TryAgain",
            "IDCONTINUE" => "Continue",
            "TIMEOUT" => "Timeout",
            other => other,
        };
        if wanted == "Timeout" {
            return Some("Timeout");
        }
        buttons
            .iter()
            .copied()
            .find(|button| button.eq_ignore_ascii_case(wanted))
    }
    #[cfg(not(feature = "std"))]
    {
        let _ = buttons;
        None
    }
}

/// `MsgBox`: a message for the person watching.
///
/// The box has no window to show it in, so the message goes into the
/// report instead. That is the box's answer, not a quiet `false`.
pub(crate) fn msg_box(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    msg_box_with_the_timeout(rt, values, line, variant, None)
}

/// `MsgBox` with the time the box waits for the person: the fourth
/// parameter of the command of the v1.
///
/// Measured on the binary of v1.1.37.02: the box closes by itself when the
/// time runs out, and the answer is then `"Timeout"` -- the name the
/// `IfMsgBox` of the v1 reads. A time of `None` waits for the person.
pub(crate) fn msg_box_with_the_timeout(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
    timeout: Option<f64>,
) -> Result<Value, RuntimeError> {
    // The message box of the machine shows the text and answers the name of
    // the button that was pressed. The text goes to the report as well, so
    // a headless run (a desktop with no window) still records what was said.
    let text = rt.interpolate(&text_of(rt, values, 0), line)?;
    let title = if values.len() > 1 {
        rt.interpolate(&text_of(rt, values, 1), line)?
    } else {
        String::new()
    };
    let (options, timeout) = match values.get(2) {
        Some(Value::Int(n)) => (*n, timeout),
        Some(Value::Float(f)) => (*f as i64, timeout),
        // The v1 hands the parameters of its commands as texts, and the
        // number is read the way `ArgToInt` reads one: a text that is no
        // number is a zero.
        Some(value) if rt.dialect().policy().runtime.msg_box_legacy_numeric_options => {
            (text_to_double(&value.to_text_in(rt)) as i64, timeout)
        }
        Some(Value::Text(raw)) => {
            let (parsed_opts, parsed_timeout) = parse_v2_msgbox_options(raw, line)?;
            (parsed_opts, parsed_timeout.or(timeout))
        }
        _ => (0, timeout),
    };
    // The style of the box is the `uType` of the message box of the machine,
    // and the v1 refuses a style the machine does not take with the message
    // of its own and ends the line. The v2 is not measured here: its box was
    // not instrumented, and its message names another parameter.
    if rt.dialect().policy().runtime.msg_box_legacy_numeric_options
        && the_style_of_the_box_is_invalid(options)
    {
        return Err(RuntimeError {
            message: "Parameter #1 invalid.".to_string(),
            line,
        });
    }
    // The host that runs a script with nobody in front of the machine asks
    // for the dialogs to answer themselves: the box answers the button it
    // would have focused, the text of it goes to the report, and no window
    // waits for a click. The time of the box is not waited for either: the
    // box answered before it began.
    //
    // WHY the check is here and not in the backend of the machine: the
    // desktop is the machine's, and there is one desktop per host -- the
    // box of a Windows, the box of a Mac, the box of the lab. The runtime
    // is the one every one of them is under, so one flag reaches all of
    // them. The v1 command (`MsgBox, hello`) and the v2 call (`MsgBox
    // "hello"`) are the same builtin, so both are covered.
    if crate::dialogs::the_dialogs_answer_themselves() {
        let buttons = the_buttons_of_the_box(options);
        let answer = the_button_the_box_answers_with(buttons, options, timeout);
        // The report carries what the box would have shown, so that a
        // client measures the box without a window and without a mouse.
        rt.the_boxes_that_answered_themselves
            .push(crate::runtime::TheBox {
                line,
                options,
                buttons: buttons.iter().map(|name| name.to_string()).collect(),
                icon: (options & 0xF0) >> 4,
                default: (options & 0x300) >> 8,
                timeout,
                answer: answer.to_string(),
                title: title.clone(),
                text: text.clone(),
            });
        rt.push_output(text);
        return Ok(Value::Text(answer.into()));
    }
    // The modal box pumps the messages of the thread while it waits: the
    // runtime is kept for the thread, so the callbacks of the machine and
    // the handlers of `OnMessage` run while the box is up -- a script
    // themes the box dark by subclassing it inside the wait.
    #[cfg(feature = "std")]
    let button = {
        if let Some(runner) = rt
            .desktop()
            .prepare_msg_box_with_the_timeout(&text, &title, options, timeout)
        {
            let answer = {
                let _guard = crate::callback::guard_current(rt);
                runner()
            };
            answer.map_err(|e| desktop_failure(e, line))?
        } else {
            let desktop_ptr: *mut (dyn crate::desktop::Desktop + '_) = rt.desktop();
            let answer = {
                let _guard = crate::callback::guard_current(rt);
                unsafe { (*desktop_ptr).msg_box_with_the_timeout(&text, &title, options, timeout) }
            };
            answer.map_err(|e| desktop_failure(e, line))?
        }
    };
    #[cfg(not(feature = "std"))]
    let button = rt
        .desktop()
        .msg_box_with_the_timeout(&text, &title, options, timeout)
        .map_err(|e| desktop_failure(e, line))?;
    rt.push_output(text);
    Ok(Value::Text(button.into()))
}

/// `Run`: a program is started, and the script goes on.
///
/// Measured on the binary of v2.0.33:
/// the call answers an empty text after zero milliseconds -- the program
/// may still be starting -- and the variable of the fourth parameter takes
/// the pid of the process. The waiting for the program is the `RunWait`.
///
/// The third parameter is the options of the window: `Min`, `Max` and
/// `Hide` are the way the window of the program is shown.
pub(crate) fn run(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let command = text_of(rt, values, 0);
    let working_dir = text_of(rt, values, 1);
    let options = text_of(rt, values, 2);
    let pid = match rt.desktop().launch_shown(&command, &working_dir, &options) {
        Ok(pid) => pid,
        Err(reason) => {
            the_pid_variable_goes_without_a_value(rt, values);
            return Err(the_failure_of_a_run_of_the_v2(
                rt, "Run", &command, &reason, line,
            ));
        }
    };
    if let Some(variable @ Value::Reference(_)) = values.get(3) {
        rt.write_reference(variable, Value::Int(pid as i64));
    }
    Ok(Value::Text("".into()))
}

/// `RunWait`: a program is started, and the script waits for it.
///
/// Measured on the binary of v2.0.33:
/// the variable of the fourth parameter takes the pid of the process, and
/// the call answers the code of the exit of it. A `RunWait` that failed
/// leaves that variable the way the dialect leaves it -- see
/// `the_pid_variable_of_a_failed_runwait`.
pub(crate) fn run_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let command = text_of(rt, values, 0);
    let working_dir = text_of(rt, values, 1);
    let options = text_of(rt, values, 2);
    let (pid, code, stdout, stderr) =
        match rt
            .desktop()
            .run_and_wait_shown(&command, &working_dir, &options)
        {
            Ok(answer) => answer,
            Err(reason) => {
                the_pid_variable_of_a_failed_runwait(rt, values);
                return Err(the_failure_of_a_run_of_the_v2(
                    rt, "RunWait", &command, &reason, line,
                ));
            }
        };
    if let Some(variable @ Value::Reference(_)) = values.get(3) {
        rt.write_reference(variable, Value::Int(pid as i64));
    }
    if !stdout.trim().is_empty() {
        rt.write_to_the_console(stdout.trim_end().to_string());
    }
    if !stderr.trim().is_empty() {
        rt.write_to_the_console(stderr.trim_end().to_string());
    }
    Ok(Value::Int(code as i64))
}

/// The action and the params of the target of a `Run` or of a `RunWait` of
/// the v2.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the target that
/// begins with a quote is the action up to the quote that closes it, and the
/// text after it is the params -- the `"C:\no such dir\app.exe" arg1` is the
/// action `C:\no such dir\app.exe` and the params `arg1`. The target that does
/// not begin with a quote is the action up to the end of the first word that
/// holds a point: the `Z:\no-such-program.exe arg1 arg2` is the action
/// `Z:\no-such-program.exe` and the params `arg1 arg2`, and the
/// `C:\no such dir\app.exe arg1` is the action `C:\no such dir\app.exe` and
/// the params `arg1`. The target that holds no such word -- the
/// `nothere arg1` -- is the action, and it has no params.
pub(super) fn the_action_and_the_params_of_a_run_of_the_v2(target: &str) -> (String, String) {
    let trimmed = target.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        return match rest.find('"') {
            Some(end) => (rest[..end].to_string(), rest[end + 1..].trim().to_string()),
            None => (rest.to_string(), String::new()),
        };
    }
    let mut end = trimmed.len();
    let mut at = 0usize;
    for word in trimmed.split(' ') {
        if word.contains('.') {
            end = at + word.len();
            break;
        }
        at += word.len() + 1;
    }
    (
        trimmed[..end].to_string(),
        trimmed[end..].trim().to_string(),
    )
}

/// The failure of a `Run` or of a `RunWait` of the v2.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: inside a `try`
/// the failure is an error object -- the `What` is the name of the call, the
/// `Message` is "Failed attempt to launch program or document:" with the
/// action and the params between angle brackets on the lines under it, and
/// the `Extra` is the reason that the machine gave -- and outside a `try` it
/// is an error that stops the script, with the reason after "Specifically:".
/// The v2 writes no `ErrorLevel`: the read of a variable of that name is the
/// warning of a variable that was never assigned.
pub(super) fn the_failure_of_a_run_of_the_v2(
    rt: &mut Runtime<'_>,
    what: &str,
    target: &str,
    reason: &str,
    line: u32,
) -> RuntimeError {
    let (action, params) = the_action_and_the_params_of_a_run_of_the_v2(target);
    let message = format!(
        "Failed attempt to launch program or document:\nAction: <{action}>\nParams: <{params}>"
    );
    // The reason that the machine gave carries the number of the failure: the
    // `A_LastError` is that number, and the error shows the text alone.
    let reason = match the_code_and_the_text_of_the_reason(reason) {
        Some((code, text)) => {
            rt.remember_the_last_error(code);
            text
        }
        None => reason.to_string(),
    };
    if rt.in_a_try_block() {
        return the_exception_of_a_run_of_the_v2(rt, what, &message, &reason, line);
    }
    RuntimeError {
        message: format!("{message}\n     Specifically: {reason}"),
        line,
    }
}

/// The number and the text of the reason the machine gave for a launch that
/// did not happen.
///
/// The box answers the number of the failure of the machine with the text of
/// it in the table of the system, as `(2) The system cannot find the file
/// specified.`, and the text of that table ends with a line break that the box
/// leaves out.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the `A_LastError` of
/// a `Run` that failed is the number, and the `Extra` of the error is the text
/// alone, with the line break at its end and no number before it. A reason
/// that carries no number is left as it is.
pub(super) fn the_code_and_the_text_of_the_reason(reason: &str) -> Option<(i64, String)> {
    let rest = reason.strip_prefix('(')?;
    let (code, text) = rest.split_once(')')?;
    let code = code.parse::<i64>().ok()?;
    let text = text.strip_prefix(' ').unwrap_or(text);
    Some((code, format!("{text}\r\n")))
}

/// The variable of the fourth parameter of a `Run` that failed goes without a
/// value.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the `Run` that
/// failed leaves the variable of the pid without a value -- it goes without
/// the value it had before the call too -- so that `IsSet` of it is zero and
/// the read of it fails with "This global variable has not been assigned a
/// value.". The `RunWait` that failed is not this one: see
/// `the_pid_variable_of_a_failed_runwait`.
pub(super) fn the_pid_variable_goes_without_a_value(rt: &mut Runtime<'_>, values: &[Value]) {
    if let Some(Value::Reference(reference)) = values.get(3) {
        let target = rt.the_variable_of_the_reference(reference);
        rt.unset_reference(&Value::Reference(Box::new(target)));
    }
}

/// The variable of the fourth parameter of a `RunWait` that failed.
///
/// Measured on the binary of v2.0.33: the `RunWait` that failed writes the
/// empty text into the variable of the pid -- it goes without the value it
/// had before the call too -- so that `IsSet` of it is one and the read of it
/// is the empty text. Measured on the binary of v2.1-alpha.39: the `RunWait`
/// that failed leaves the variable as it was -- a variable that had no value
/// has none after the call, and a variable that had one keeps it.
///
/// The `Run` that failed is not this one: both binaries take the value of
/// the variable of the pid away.
pub(super) fn the_pid_variable_of_a_failed_runwait(rt: &mut Runtime<'_>, values: &[Value]) {
    if rt.dialect().the_v2_1_mode_is_carried() {
        return;
    }
    if let Some(variable @ Value::Reference(_)) = values.get(3) {
        rt.write_reference(variable, Value::Text("".into()));
    }
}

/// The error that a `Run` or a `RunWait` of the v2 throws inside a `try`: the
/// `Extra` is the reason that the machine gave.
pub(super) fn the_exception_of_a_run_of_the_v2(
    rt: &mut Runtime<'_>,
    what: &str,
    message: &str,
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

/// `Send`: text and keys, the way AutoHotkey writes them.
pub(crate) fn send(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = rt.interpolate(&text_of(rt, values, 0), line)?;
    let sleep_braces = rt.dialect().carries_the_sleep_of_a_send();
    let said = if crate::core_ops::runtime_ops::send_mode_is_play() {
        let (delay_ms, duration_ms) = crate::core_ops::runtime_ops::play_delays();
        crate::core_ops::input::send_play_parts(rt, &text, sleep_braces, delay_ms, duration_ms, line)?
    } else {
        crate::core_ops::input::send_keys_parts(rt, &text, sleep_braces, line)?
    };
    Ok(Value::Text(said.into()))
}

/// `Sleep`: the pause, in milliseconds.
pub(crate) fn sleep(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let millis = number_of(values, 0).clamp(0.0, 60_000.0) as u64;
    crate::core_ops::runtime_ops::sleep_ms(rt, millis, line)?;
    Ok(Value::Int(millis as i64))
}

// -- the clipboard ----------------------------------------------------------------

/// The gap between the reads of the clipboard while a wait goes on.
///
/// The read is a process of its own on the box, and a wait is not a
/// quarter of a second long.
pub(super) const CLIP_POLL_MS: u64 = 50;

/// `ClipWait`: wait until the clipboard has data.
///
/// The timeout is in seconds and may be a fraction of one. A wait with no
/// timeout is for the time the script has left: the timeout of the run is
/// checked between the statements, and this wait is inside one.
pub(crate) fn clip_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The second parameter waits for the data of any kind, and the
    // clipboard of this runtime carries text only.
    if number_of(values, 1) != 0.0 {
        return Err(RuntimeError {
            message: "the clipboard of this runtime carries text only, and it cannot wait for data of any kind.".to_string(),
            line,
        });
    }
    let limit = if values.is_empty() {
        None
    } else {
        Some(number_of(values, 0) * 1000.0)
    };
    let started = rt.now_ms();
    loop {
        let text = rt
            .desktop()
            .clipboard_read()
            .map_err(|message| desktop_failure(message, line))?;
        if !text.is_empty() {
            return Ok(Value::Int(1));
        }
        let waited = rt.now_ms().saturating_sub(started) as f64;
        let left = match limit {
            Some(limit) => {
                if waited >= limit {
                    return Ok(Value::Int(0));
                }
                limit - waited
            }
            None => {
                let left = rt.remaining_ms();
                if left == 0 {
                    return Ok(Value::Int(0));
                }
                left as f64
            }
        };
        rt.sleep_ms((left as u64).clamp(1, CLIP_POLL_MS));
    }
}



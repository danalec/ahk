//! The sub-commands of the commands of the v1 that the v1 checks when the
//! script loads.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the
//! command whose parameter names a sub-command refuses the sub-command that
//! the v1 does not know when the script loads: "Parameter #N invalid." with
//! the text of the parameter after it, on a line of its own. The
//! sub-command that the v1 knows has rules of its own, and the complaint of
//! the v1 is one of three:
//!
//! - "Parameter #N must be blank in this case." -- the parameter that the
//!   sub-command does not take.
//! - "Parameter #N must not be blank in this case." -- the parameter that
//!   the sub-command needs.
//! - "Parameter #N and beyond should be omitted in this case." -- the
//!   parameter that the sub-command does not take, and the ones after it.
//!
//! The complaint names the text of the parameter when it is not empty, and
//! the `WinSet` does not name it at all. The complaint of the parameter that
//! may not be blank never names it.
//!
//! The sub-command may carry the name of the window before it -- the
//! "MyGui:Show" of the `Gui` -- and it may be a list of options that begins
//! with a sign -- the "+Resize" of the `Gui`. The name of the window is not
//! a sub-command, and the list of options is not one either.

use alloc::format;
use alloc::string::{String, ToString};

/// The refusal of a sub-command of a command of the v1.
///
/// The name is the name of the command as the script wrote it, and the
/// parameters are the texts that the script wrote. `None` means that the
/// command is not one that the v1 checks, or that the sub-command is one
/// that the v1 wants.
pub(crate) fn the_refusal_of_a_sub_command(name: &str, parameters: &[String]) -> Option<String> {
    // The command whose rule is its own comes first.
    if let Some(rule) = THE_OWN
        .iter()
        .find(|rule| rule.name.eq_ignore_ascii_case(name))
    {
        return (rule.check)(parameters);
    }
    // The commands of the tray are refused in a menu that has a name, and
    // the refusal comes before the complaint of the parameters that follow the
    // sub-command.
    if name.eq_ignore_ascii_case("Menu")
        && let Some(refusal) = the_refusal_of_a_command_of_the_tray(parameters) {
            return Some(refusal);
        }
    // The `Gui, Add` of a TreeView does not take a text.
    if name.eq_ignore_ascii_case("Gui")
        && let Some(refusal) = the_refusal_of_a_tree_view_with_a_text(parameters)
    {
        return Some(refusal);
    }
    let rule = SUB_COMMANDS
        .iter()
        .find(|rule| rule.name.eq_ignore_ascii_case(name))?;
    the_refusal_of_the_sub_command(rule, parameters)
}

/// The sub-commands of the `Menu` that only the menu of the tray takes.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on
/// the AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, Tip`, the `Menu, MyMenu, Click`, the `Menu, MyMenu,
/// MainWindow` and the `Menu, MyMenu, NoMainWindow` are refused with
/// "Supported only for the tray menu" and the name of the menu after it.
const THE_COMMANDS_ONLY_OF_TRAY: &[&str] = &["Tip", "Click", "MainWindow", "NoMainWindow"];

/// The refusal of a command of the `Menu` that only the menu of the tray
/// takes.
///
/// The name of the menu is the first parameter of the `Menu`, and the
/// sub-command is the second. The refusal is at the load when the name of the
/// menu is written out: the name of a menu that is a variable is not known
/// until the run, and the refusal waits for it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on the
/// AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, Tip, the text` is refused with "Supported only for the tray
/// menu" and the name of the menu after it, and `Menu, Tray, Tip, the
/// text` is accepted.
fn the_refusal_of_a_command_of_the_tray(parameters: &[String]) -> Option<String> {
    let name = the_text_at(parameters, 0).trim();
    if name.eq_ignore_ascii_case("tray") {
        return None;
    }
    let sub_command = the_text_at(parameters, 1).trim();
    if !THE_COMMANDS_ONLY_OF_TRAY
        .iter()
        .any(|only| only.eq_ignore_ascii_case(sub_command))
    {
        return None;
    }
    Some(format!(
        "Supported only for the tray menu\n     Specifically: {name}"
    ))
}

/// The refusal of a `Gui, Add` that makes a TreeView with a text.
///
/// Measured on the binary of v1.1.37.02 (`#ErrorStdOut`): the
/// `Gui, Add, TreeView, vMyTree, a tree` is refused when the script loads
/// with "Parameter #4 must be blank in this case." and the text beside it,
/// and the lines before it do not run. A TreeView with no text is made; the
/// other kinds accept a text.
fn the_refusal_of_a_tree_view_with_a_text(parameters: &[String]) -> Option<String> {
    // The name of the window may come before the sub-command.
    let sub_command = the_text_at(parameters, 0).trim();
    let sub_command = match sub_command.split_once(':') {
        Some((_, rest)) => rest.trim(),
        None => sub_command,
    };
    if !sub_command.eq_ignore_ascii_case("add") {
        return None;
    }
    let kind = the_text_at(parameters, 1).trim();
    if !kind.eq_ignore_ascii_case("treeview") {
        return None;
    }
    let text = the_text_at(parameters, 3).trim();
    if text.is_empty() {
        return None;
    }
    Some(format!(
        "Parameter #4 must be blank in this case.\n     Specifically: {text}"
    ))
}

/// A command of the v1 whose rule is not the rule of a sub-command.
struct TheOwn {
    /// The name of the command, as the table of the v1 spells it.
    name: &'static str,
    /// The check of the parameters.
    check: fn(&[String]) -> Option<String>,
}

/// The commands of the v1 whose rule is not the rule of a sub-command.
const THE_OWN: &[TheOwn] = &[
    TheOwn {
        name: "Process",
        check: the_process,
    },
    TheOwn {
        name: "SoundGet",
        check: the_sound,
    },
    TheOwn {
        name: "SoundSet",
        check: the_sound,
    },
    TheOwn {
        name: "RegRead",
        check: the_reg_read,
    },
    TheOwn {
        name: "RegWrite",
        check: the_reg_write,
    },
    TheOwn {
        name: "RegDelete",
        check: the_reg_delete,
    },
    TheOwn {
        name: "GroupAdd",
        check: the_name_of_a_group,
    },
];

/// The name of a window group of the v1.
///
/// Measured on the binary of v1.1.37.02: the name is a name of a variable
/// of the v1 -- the letters (the accented ones too), the digits, the `_`,
/// the `#`, the `$` and the `@` -- and the `GroupAdd, Space In Name, title`
/// is refused when the script loads with "Illegal group name." and the
/// name after it. A name that is blank has the complaint of the parameter
/// that may not be blank, and a name that comes from a variable is not
/// known when the script loads: the two are not refused here.
fn the_name_of_a_group(parameters: &[String]) -> Option<String> {
    let name = the_text_at(parameters, 0).trim();
    if name.is_empty() || name.contains('%') {
        return None;
    }
    if name
        .chars()
        .all(|letter| letter.is_alphanumeric() || matches!(letter, '_' | '#' | '$' | '@'))
    {
        return None;
    }
    Some(format!("Illegal group name.\n     Specifically: {name}"))
}

/// The rule of a command of the v1 whose parameter names a sub-command.
struct Rule {
    /// The name of the command, as the table of the v1 spells it.
    name: &'static str,
    /// The place of the sub-command.
    place: usize,
    /// Whether the sub-command may carry the name of a window before it,
    /// separated by a colon.
    carries_a_name: bool,
    /// Whether the sub-command may be blank.
    allows_a_blank: bool,
    /// What the v1 wants when the sub-command is a list of options that
    /// begins with a sign.
    options: &'static [TheWant],
    /// The sub-commands that the v1 knows.
    sub_commands: &'static [SubCommand],
    /// Whether a number is a sub-command of this command.
    ///
    /// The `SysGet` of the v1 takes the number of a metric of the screen
    /// where the sub-command is: measured on the binary of v1.1.37.02 the `SysGet, out, 0` answers the width of the screen
    /// and the `SysGet, out, a` is refused with "Parameter #2 invalid."
    numbers_are_sub_commands: bool,
}

/// A sub-command of a command of the v1.
struct SubCommand {
    /// The name of the sub-command, as the v1 spells it.
    name: &'static str,
    /// What the sub-command wants of the parameters that follow it.
    wants: &'static [TheWant],
}

/// What a sub-command wants of the parameters that follow it.
struct TheWant {
    /// The place of the parameter.
    place: usize,
    /// The complaint of the v1 when the parameter is not the one that the
    /// sub-command wants.
    complaint: TheComplaint,
}

/// The complaint of the v1 about a parameter that the sub-command does not
/// want.
#[derive(Clone, Copy)]
enum TheComplaint {
    /// "Parameter #N must be blank in this case." with the text of the
    /// parameter after it.
    Blank,
    /// "Parameter #N must be blank in this case." without the text of the
    /// parameter.
    BlankWithoutTheText,
    /// "Parameter #N must not be blank in this case."
    NotBlank,
    /// "Parameter #N and beyond should be omitted in this case." with the
    /// text of the parameter after it.
    Omitted,
}

/// The commands of the v1 whose parameter names a sub-command.
const SUB_COMMANDS: &[Rule] = &[
    Rule {
        name: "Control",
        place: 0,
        carries_a_name: false,
        allows_a_blank: false,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "Add",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Delete",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Style",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "ExStyle",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "ShowDropDown",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "HideDropDown",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "TabLeft",
                wants: &[],
            },
            SubCommand {
                name: "TabRight",
                wants: &[],
            },
            SubCommand {
                name: "Choose",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "ChooseString",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "EditPaste",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Enable",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Disable",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Show",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Hide",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Check",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Uncheck",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::Blank,
                }],
            },
        ],
        numbers_are_sub_commands: false,
    },
    Rule {
        name: "ControlGet",
        place: 1,
        carries_a_name: false,
        allows_a_blank: false,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "Checked",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Enabled",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Visible",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Tab",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Choice",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "LineCount",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "CurrentLine",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "CurrentCol",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Selected",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Style",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "ExStyle",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "Hwnd",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Blank,
                }],
            },
            SubCommand {
                name: "FindString",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Line",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "List",
                wants: &[],
            },
        ],
        numbers_are_sub_commands: false,
    },
    Rule {
        name: "Drive",
        place: 0,
        carries_a_name: false,
        allows_a_blank: false,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "Lock",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Unlock",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Label",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Eject",
                wants: &[],
            },
        ],
        numbers_are_sub_commands: false,
    },
    Rule {
        name: "DriveGet",
        place: 1,
        carries_a_name: false,
        allows_a_blank: false,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "List",
                wants: &[],
            },
            SubCommand {
                name: "StatusCD",
                wants: &[],
            },
            SubCommand {
                name: "Capacity",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "FileSystem",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "FS",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Label",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Serial",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Type",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Status",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
        ],
        numbers_are_sub_commands: false,
    },
    Rule {
        name: "Gui",
        place: 0,
        carries_a_name: true,
        allows_a_blank: false,
        // The list of options of the `Gui` takes no parameter after it.
        options: &[TheWant {
            place: 1,
            complaint: TheComplaint::Omitted,
        }],
        sub_commands: &[
            SubCommand {
                name: "New",
                wants: &[],
            },
            SubCommand {
                name: "Add",
                wants: &[],
            },
            SubCommand {
                name: "Show",
                wants: &[],
            },
            SubCommand {
                name: "Submit",
                wants: &[],
            },
            SubCommand {
                name: "Cancel",
                wants: &[],
            },
            SubCommand {
                name: "Hide",
                wants: &[],
            },
            SubCommand {
                name: "Destroy",
                wants: &[],
            },
            SubCommand {
                name: "Font",
                wants: &[],
            },
            SubCommand {
                name: "Color",
                wants: &[],
            },
            SubCommand {
                name: "Margin",
                wants: &[],
            },
            SubCommand {
                name: "Menu",
                wants: &[],
            },
            SubCommand {
                name: "Minimize",
                wants: &[],
            },
            SubCommand {
                name: "Maximize",
                wants: &[],
            },
            SubCommand {
                name: "Restore",
                wants: &[],
            },
            SubCommand {
                name: "Flash",
                wants: &[],
            },
            SubCommand {
                name: "Default",
                wants: &[],
            },
            SubCommand {
                name: "ListView",
                wants: &[],
            },
            SubCommand {
                name: "TreeView",
                wants: &[],
            },
            SubCommand {
                name: "Tab",
                wants: &[],
            },
        ],
        numbers_are_sub_commands: false,
    },
    Rule {
        name: "GuiControl",
        place: 0,
        carries_a_name: true,
        allows_a_blank: true,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "Text",
                wants: &[],
            },
            SubCommand {
                name: "Move",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "MoveDraw",
                wants: &[],
            },
            SubCommand {
                name: "Focus",
                wants: &[],
            },
            SubCommand {
                name: "Disable",
                wants: &[],
            },
            SubCommand {
                name: "Enable",
                wants: &[],
            },
            SubCommand {
                name: "Hide",
                wants: &[],
            },
            SubCommand {
                name: "Show",
                wants: &[],
            },
            SubCommand {
                name: "Choose",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "ChooseString",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Font",
                wants: &[],
            },
        ],
        numbers_are_sub_commands: false,
    },
    Rule {
        name: "GuiControlGet",
        place: 1,
        carries_a_name: true,
        allows_a_blank: true,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "Pos",
                wants: &[],
            },
            SubCommand {
                name: "Focus",
                wants: &[
                    TheWant {
                        place: 2,
                        complaint: TheComplaint::Blank,
                    },
                    TheWant {
                        place: 3,
                        complaint: TheComplaint::Blank,
                    },
                ],
            },
            SubCommand {
                name: "FocusV",
                wants: &[
                    TheWant {
                        place: 2,
                        complaint: TheComplaint::Blank,
                    },
                    TheWant {
                        place: 3,
                        complaint: TheComplaint::Blank,
                    },
                ],
            },
            SubCommand {
                name: "Enabled",
                wants: &[],
            },
            SubCommand {
                name: "Visible",
                wants: &[],
            },
            SubCommand {
                name: "Hwnd",
                wants: &[],
            },
            SubCommand {
                name: "Name",
                wants: &[],
            },
        ],
        numbers_are_sub_commands: false,
    },
    Rule {
        name: "Menu",
        place: 1,
        carries_a_name: false,
        allows_a_blank: false,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "Add",
                wants: &[],
            },
            SubCommand {
                name: "Insert",
                wants: &[],
            },
            SubCommand {
                name: "Delete",
                wants: &[],
            },
            SubCommand {
                name: "DeleteAll",
                wants: &[],
            },
            SubCommand {
                name: "Rename",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Check",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Uncheck",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "ToggleCheck",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Enable",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Disable",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "ToggleEnable",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "Default",
                wants: &[],
            },
            SubCommand {
                name: "NoDefault",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Omitted,
                }],
            },
            SubCommand {
                name: "Standard",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Omitted,
                }],
            },
            SubCommand {
                name: "NoStandard",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Omitted,
                }],
            },
            SubCommand {
                name: "Icon",
                wants: &[],
            },
            SubCommand {
                name: "NoIcon",
                wants: &[],
            },
            SubCommand {
                name: "Tip",
                wants: &[],
            },
            SubCommand {
                name: "Show",
                wants: &[],
            },
            SubCommand {
                name: "Color",
                wants: &[],
            },
            SubCommand {
                name: "Click",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::NotBlank,
                }],
            },
            SubCommand {
                name: "MainWindow",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Omitted,
                }],
            },
            SubCommand {
                name: "NoMainWindow",
                wants: &[TheWant {
                    place: 2,
                    complaint: TheComplaint::Omitted,
                }],
            },
            SubCommand {
                name: "UseErrorLevel",
                wants: &[],
            },
        ],
        numbers_are_sub_commands: false,
    },
    Rule {
        name: "SysGet",
        place: 1,
        carries_a_name: false,
        allows_a_blank: false,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "MonitorCount",
                wants: &[],
            },
            SubCommand {
                name: "MonitorPrimary",
                wants: &[],
            },
            SubCommand {
                name: "Monitor",
                wants: &[],
            },
            SubCommand {
                name: "MonitorWorkArea",
                wants: &[],
            },
            SubCommand {
                name: "MonitorName",
                wants: &[],
            },
        ],
        numbers_are_sub_commands: true,
    },
    Rule {
        name: "WinGet",
        place: 1,
        carries_a_name: false,
        allows_a_blank: true,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "ID",
                wants: &[],
            },
            SubCommand {
                name: "IDLast",
                wants: &[],
            },
            SubCommand {
                name: "PID",
                wants: &[],
            },
            SubCommand {
                name: "ProcessName",
                wants: &[],
            },
            SubCommand {
                name: "ProcessPath",
                wants: &[],
            },
            SubCommand {
                name: "Count",
                wants: &[],
            },
            SubCommand {
                name: "List",
                wants: &[],
            },
            SubCommand {
                name: "MinMax",
                wants: &[],
            },
            SubCommand {
                name: "ControlList",
                wants: &[],
            },
            SubCommand {
                name: "ControlListHwnd",
                wants: &[],
            },
            SubCommand {
                name: "Transparent",
                wants: &[],
            },
            SubCommand {
                name: "TransColor",
                wants: &[],
            },
            SubCommand {
                name: "Style",
                wants: &[],
            },
            SubCommand {
                name: "ExStyle",
                wants: &[],
            },
        ],
        numbers_are_sub_commands: false,
    },
    Rule {
        name: "WinSet",
        place: 0,
        carries_a_name: false,
        allows_a_blank: false,
        options: &[],
        sub_commands: &[
            SubCommand {
                name: "AlwaysOnTop",
                wants: &[],
            },
            SubCommand {
                // Measured on the binary of v1.1.37.02: the "Topmost" is
                // another name of the "AlwaysOnTop".
                name: "Topmost",
                wants: &[],
            },
            SubCommand {
                // Measured on the binary of v1.1.37.02: the "Trans" is
                // another name of the "Transparent".
                name: "Trans",
                wants: &[],
            },
            SubCommand {
                name: "Bottom",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::BlankWithoutTheText,
                }],
            },
            SubCommand {
                name: "Top",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::BlankWithoutTheText,
                }],
            },
            SubCommand {
                name: "Disable",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::BlankWithoutTheText,
                }],
            },
            SubCommand {
                name: "Enable",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::BlankWithoutTheText,
                }],
            },
            SubCommand {
                name: "Redraw",
                wants: &[TheWant {
                    place: 1,
                    complaint: TheComplaint::BlankWithoutTheText,
                }],
            },
            SubCommand {
                name: "Style",
                wants: &[],
            },
            SubCommand {
                name: "ExStyle",
                wants: &[],
            },
            SubCommand {
                name: "Region",
                wants: &[],
            },
            SubCommand {
                name: "Transparent",
                wants: &[],
            },
            SubCommand {
                name: "TransColor",
                wants: &[],
            },
        ],
        numbers_are_sub_commands: false,
    },
];

/// The refusal of the sub-command of a command of the v1.
fn the_refusal_of_the_sub_command(rule: &Rule, parameters: &[String]) -> Option<String> {
    let text = the_text_at(parameters, rule.place);
    let trimmed = text.trim();
    // The name of the window may come before the sub-command.
    let name = if rule.carries_a_name {
        match trimmed.split_once(':') {
            Some((_, rest)) => rest.trim(),
            None => trimmed,
        }
    } else {
        trimmed
    };
    // The list of options is not a sub-command.
    if name.starts_with('+') || name.starts_with('-') {
        return the_refusal_of_the_wants(rule.options, parameters);
    }
    if name.is_empty() && rule.allows_a_blank {
        return None;
    }
    // The number of a metric is a sub-command of the `SysGet`.
    if rule.numbers_are_sub_commands && trimmed.parse::<i64>().is_ok() {
        return None;
    }
    let Some(sub) = rule
        .sub_commands
        .iter()
        .find(|sub| sub.name.eq_ignore_ascii_case(name))
    else {
        // Measured on the binary of AutoHotkey v1.1.37.02 and on the AHK-H
        // (the runtime that the QPV asks for), which say the same: the
        // complaint of the `Menu` names the sub-command as it is, and the
        // menu of the tray is not different from a menu with a name -- the
        // `Menu, MyMenu, NoSuchThing` and the `Menu, Tray, NoSuchThing` are
        // both refused with "Parameter #2 invalid." and the "NoSuchThing".
        return Some(the_refusal_of_an_invalid_parameter(rule.place, trimmed));
    };
    the_refusal_of_the_wants(sub.wants, parameters)
}

/// The refusal of the parameters that a sub-command wants.
fn the_refusal_of_the_wants(wants: &[TheWant], parameters: &[String]) -> Option<String> {
    for want in wants {
        match want.complaint {
            TheComplaint::Blank => {
                let text = the_text_at(parameters, want.place).trim();
                if text.is_empty() {
                    continue;
                }
                return Some(format!(
                    "Parameter #{} must be blank in this case.\n     Specifically: {text}",
                    want.place + 1
                ));
            }
            TheComplaint::BlankWithoutTheText => {
                if the_text_at(parameters, want.place).trim().is_empty() {
                    continue;
                }
                return Some(format!(
                    "Parameter #{} must be blank in this case.",
                    want.place + 1
                ));
            }
            TheComplaint::NotBlank => {
                if the_text_at(parameters, want.place).trim().is_empty() {
                    return Some(format!(
                        "Parameter #{} must not be blank in this case.",
                        want.place + 1
                    ));
                }
            }
            TheComplaint::Omitted => {
                // The parameter and the ones after it have to be left out.
                let mut omitted = false;
                for place in want.place..parameters.len() {
                    if !the_text_at(parameters, place).trim().is_empty() {
                        omitted = true;
                    }
                }
                if !omitted {
                    continue;
                }
                let text = the_text_at(parameters, want.place).trim();
                if text.is_empty() {
                    return Some(format!(
                        "Parameter #{} and beyond should be omitted in this case.",
                        want.place + 1
                    ));
                }
                return Some(format!(
                    "Parameter #{} and beyond should be omitted in this case.\n     Specifically: {text}",
                    want.place + 1
                ));
            }
        }
    }
    None
}

/// The refusal of a parameter that the v1 does not want.
///
/// The text is named after it when it is not empty.
fn the_refusal_of_an_invalid_parameter(place: usize, text: &str) -> String {
    if text.is_empty() {
        return format!("Parameter #{} invalid.", place + 1);
    }
    format!(
        "Parameter #{} invalid.\n     Specifically: {text}",
        place + 1
    )
}

/// Whether the parameter of this place of this command has to be there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// sub-command of a command of the v1 has to be there, and the complaint of
/// the v1 is the one of the parameter that may not be blank: "\"X\"
/// requires that parameter #N be non-blank.". The commands whose
/// sub-command may be left out are the `GuiControl`, the `GuiControlGet`,
/// the `WinGet`, the `RegRead` and the `SoundGet`.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// amount of the `EnvAdd` of the v1 may not be blank either, and the
/// complaint of the v1 is the same one. The date of the `EnvSub` may be
/// blank, and the answer of the command is then zero.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the place
/// of the `MouseMove` of the v1 may not be blank, and the complaint of the
/// v1 is the same one. The place of the `MouseMove` is checked before the
/// parameters of it: the `MouseMove, , 20, -1` complains about the place and
/// not about the speed.
pub(crate) fn the_parameter_may_not_be_blank(name: &str, place: usize) -> bool {
    let wanted = if name.eq_ignore_ascii_case("Control")
        || name.eq_ignore_ascii_case("Drive")
        || name.eq_ignore_ascii_case("Gui")
        || name.eq_ignore_ascii_case("Process")
        || name.eq_ignore_ascii_case("WinSet")
    {
        1
    } else if name.eq_ignore_ascii_case("GroupAdd") {
        // Measured on the binary of v1.1.37.02: the `GroupAdd, , title` is
        // refused when the script loads with "\"GroupAdd\" requires that
        // parameter #1 be non-blank.", and the script does not run.
        1
    } else if name.eq_ignore_ascii_case("ControlGet")
        || name.eq_ignore_ascii_case("Menu")
        || name.eq_ignore_ascii_case("SysGet")
        || name.eq_ignore_ascii_case("EnvAdd")
    {
        2
    } else if name.eq_ignore_ascii_case("MouseMove") {
        1
    } else {
        return false;
    };
    place == wanted
}

/// The text of the parameter at this place, or the empty text.
fn the_text_at(texts: &[String], place: usize) -> &str {
    texts.get(place).map(String::as_str).unwrap_or("")
}

/// The `Process` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// sub-command is the "Exist", the "Close", the "Priority", the "Wait" or
/// the "WaitClose". The "Exist" wants nothing, the "Close", the "Wait" and
/// the "WaitClose" want the name of the process, and the "Priority" wants
/// the level of it in the third parameter. The sub-command that the v1 does
/// not know wants the name of the process too, and the complaint of the v1
/// names it when it is there.
fn the_process(parameters: &[String]) -> Option<String> {
    let sub = the_text_at(parameters, 0).trim();
    match sub.to_lowercase().as_str() {
        "exist" => None,
        "close" | "wait" | "waitclose" => {
            if the_text_at(parameters, 1).trim().is_empty() {
                return Some("Parameter #2 must not be blank in this case.".to_string());
            }
            None
        }
        "priority" => {
            let level = the_text_at(parameters, 2).trim();
            if level.is_empty() {
                return Some("Parameter #3 invalid.".to_string());
            }
            if !level.contains('%') && !is_a_level_of_the_priority(level) {
                return Some(the_refusal_of_an_invalid_parameter(2, level));
            }
            None
        }
        _ => {
            // The v1 checks the number of the parameters before it names the
            // sub-command that it does not know.
            if parameters.len() < 2 {
                return Some("Parameter #2 must not be blank in this case.".to_string());
            }
            Some(the_refusal_of_an_invalid_parameter(0, sub))
        }
    }
}

/// Whether the text is a level of the priority of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 (`v1.1.37.02:source/script.h`
/// `PROCESS_PRIORITY_LETTERS = "LBNAHR"` and `source/script.cpp` `ACT_PROCESS`):
/// the v1 accepts any text whose first character (case-insensitive) is one of
/// `L`, `B`, `N`, `A`, `H`, or `R` (`Low`, `BelowNormal`, `Normal`,
/// `AboveNormal`, `High`, `Realtime`, or their single-letter abbreviations).
/// `"Idle"` is not accepted.
fn is_a_level_of_the_priority(text: &str) -> bool {
    text.trim()
        .chars()
        .next()
        .map(|c| matches!(c.to_ascii_uppercase(), 'L' | 'B' | 'N' | 'A' | 'H' | 'R'))
        .unwrap_or(false)
}

/// The sound of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// second parameter is the component of the sound -- the "Master" or the
/// "Microphone" -- and the third is the control of it -- the "Volume", the
/// "Mute", the "Bass", the "Treble" or the "Pan". The case of the word does
/// not matter. The control that is not there is the one of the v1, and the
/// text that carries a percent sign is a variable, and the v1 does not know
/// its value when the script loads.
fn the_sound(parameters: &[String]) -> Option<String> {
    let component = the_text_at(parameters, 1).trim();
    if component.is_empty() || component.contains('%') {
        return None;
    }
    if !is_a_component_of_the_sound(component) {
        return Some(the_refusal_of_an_invalid_parameter(1, component));
    }
    let control = the_text_at(parameters, 2).trim();
    if control.is_empty() || control.contains('%') {
        return None;
    }
    if !is_a_control_of_the_sound(control) {
        return Some(the_refusal_of_an_invalid_parameter(2, control));
    }
    None
}

/// Whether the text is a component of the sound of the v1.
///
/// Measured on the binary of v1.1.37.02: the v1 knows
/// thirteen names of a component, and it refuses the others with
/// "Parameter #2 invalid." when the script is loaded.
fn is_a_component_of_the_sound(text: &str) -> bool {
    matches!(
        text.trim().to_lowercase().as_str(),
        "master"
            | "speakers"
            | "digital"
            | "line"
            | "microphone"
            | "synth"
            | "cd"
            | "telephone"
            | "pcspeaker"
            | "wave"
            | "aux"
            | "analog"
            | "headphones"
            | "n/a"
    )
}

/// Whether the text is a control of the sound of the v1.
///
/// Measured on the binary of v1.1.37.02: the v1 knows
/// thirteen names of a control, and it refuses the others with
/// "Parameter #3 invalid." when the script is loaded.
fn is_a_control_of_the_sound(text: &str) -> bool {
    matches!(
        text.trim().to_lowercase().as_str(),
        "volume"
            | "vol"
            | "onoff"
            | "mute"
            | "mono"
            | "loudness"
            | "stereoenh"
            | "bassboost"
            | "pan"
            | "qsoundpan"
            | "bass"
            | "treble"
            | "equalizer"
    )
}

/// The `RegRead` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// second parameter is the key of the registry, and it has to begin with
/// one of the roots of the registry.
fn the_reg_read(parameters: &[String]) -> Option<String> {
    the_refusal_of_a_key(parameters, 1)
}

/// The `RegWrite` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the first
/// parameter is the kind of the value -- the "REG_SZ", the "REG_EXPAND_SZ",
/// the "REG_MULTI_SZ", the "REG_DWORD" or the "REG_BINARY" -- and the second
/// is the key of the registry.
fn the_reg_write(parameters: &[String]) -> Option<String> {
    let kind = the_text_at(parameters, 0).trim();
    if !kind.is_empty() && !kind.contains('%') && !is_a_kind_of_a_value_of_the_registry(kind) {
        return Some(the_refusal_of_an_invalid_parameter(0, kind));
    }
    the_refusal_of_a_key(parameters, 1)
}

/// The `RegDelete` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the first
/// parameter is the key of the registry.
fn the_reg_delete(parameters: &[String]) -> Option<String> {
    the_refusal_of_a_key(parameters, 0)
}

/// Whether the text is a kind of a value of the registry of the v1.
fn is_a_kind_of_a_value_of_the_registry(text: &str) -> bool {
    matches!(
        text.trim().to_lowercase().as_str(),
        "reg_sz" | "reg_expand_sz" | "reg_multi_sz" | "reg_dword" | "reg_binary"
    )
}

/// The refusal of a key of the registry of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the key
/// has to begin with one of the roots of the registry -- the "HKCU", the
/// "HKLM", the "HKCR", the "HKU", the "HKCC", the "HKEY_CURRENT_USER",
/// the "HKEY_LOCAL_MACHINE", the "HKEY_CLASSES_ROOT", the "HKEY_USERS" or
/// the "HKEY_CURRENT_CONFIG" -- and the case of the letters does not
/// matter. The key that carries a percent sign is a variable, and the v1
/// does not know its value when the script loads.
fn the_refusal_of_a_key(parameters: &[String], place: usize) -> Option<String> {
    let key = the_text_at(parameters, place).trim();
    if key.is_empty() || key.contains('%') {
        return None;
    }
    let root = key.split('\\').next().unwrap_or(key);
    if is_a_root_of_the_registry(root) {
        return None;
    }
    Some(the_refusal_of_an_invalid_parameter(place, key))
}

/// Whether the text is a root of the registry of the v1.
fn is_a_root_of_the_registry(text: &str) -> bool {
    matches!(
        text.trim().to_lowercase().as_str(),
        "hkcu"
            | "hklm"
            | "hkcr"
            | "hku"
            | "hkcc"
            | "hkey_current_user"
            | "hkey_local_machine"
            | "hkey_classes_root"
            | "hkey_users"
            | "hkey_current_config"
    )
}

/// Whether the text begins with a root of the registry of the v1.
///
/// The key of the registry is the root of it and the name of a key under it:
/// the "HKLM\Software" is a key of the registry, and the case of the letters
/// does not matter.
pub(crate) fn the_text_begins_with_a_root_of_the_registry(text: &str) -> bool {
    let text = text.trim();
    if text.contains('%') {
        return false;
    }
    let root = text.split('\\').next().unwrap_or(text);
    is_a_root_of_the_registry(root)
}

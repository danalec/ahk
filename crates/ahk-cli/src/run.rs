// SPDX-License-Identifier: AGPL-3.0-only
//! The run of a script: the thread it runs on, the stack it gets and the
//! desktop it drives.
//!
//! WHY it is here: the runner and the MCP server both run scripts, and
//! the two answers have to be the same answer. The frames of the tree are
//! heavier than the ones of v2, and a script that recurses needs a stack
//! that the recursion rail fits in: the run of the MCP server goes on a
//! thread of its own for the same reason the run of the runner does -- a
//! script that overflows the stack of the server would take the server
//! with it.

/// How much stack the run of a script gets.
///
/// The frames of the tree are heavier than the ones of v2, and a script
/// that recurses needs a stack that the recursion rail fits in.
pub const STACK_BYTES: usize = 128 * 1024 * 1024;

/// How much of that stack the run may use.
pub const STACK_BUDGET: usize = 64 * 1024 * 1024;

/// The run of a script, on a thread with a stack of its own.
///
/// The work is given the desktop of the machine, and the answer comes
/// back from the thread. A thread that does not start, or a run that dies
/// on it, is an error and not a report: the caller says so.
pub fn the_run<T, F>(work: F) -> Result<T, String>
where
    F: FnOnce(&mut TheDesktop) -> T + Send + 'static,
    T: Send + 'static,
{
    let handle = std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(move || {
            let mut desktop = TheDesktop::new();
            work(&mut desktop)
        })
        .map_err(|error| format!("the thread of the run does not start: {error}"))?;
    handle
        .join()
        .map_err(|_| "the run of the script died".to_string())
}

/// The desktop of the machine, and the notes of it.
///
/// WHY it is a name and not a trait object: the notes of the box are an
/// inherent method of the lab desktop, and the runner prints them beside
/// the report of the run.
///
/// WHY the size of the variants is not evened out: the desktop is made
/// once for a run, and a `Box` around one of them would be an indirection
/// in every call of the desktop of the machine, to save a move of one value
/// that is made once.
#[allow(clippy::large_enum_variant)]
pub enum TheDesktop {
    /// The desktop of the box: the keyboard of `/dev/uinput`, the pointer
    /// of it, the screen of the compositor.
    #[cfg(not(windows))]
    Lab(ahk_box::LabDesktop),
    /// The desktop of Windows: `user32` and `advapi32`.
    #[cfg(windows)]
    Windows(ahk_box::windows::WindowsDesktop),
    /// The desktop of the X11 backend of the box.
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    X11(ahk_box::x11::X11Desktop),
}

impl TheDesktop {
    /// The desktop of this machine.
    ///
    /// `AHK_DESKTOP=x11` selects the X11 backend (XTEST + XGetImage)
    /// instead of the uinput one: a FreeBSD box has no /dev/uinput, and a
    /// Wayland box has no X11 focus for uinput to reach. Both are the same
    /// AHK language, with a different desktop.
    pub fn new() -> TheDesktop {
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        {
            // The environment of the session of the box is set either way:
            // it is of the process and not of the desktop, and the X11 path
            // needs it as well as the uinput one.
            let mut lab = ahk_box::LabDesktop::new();
            lab.ensure_session_env();
            let x11 =
                ahk_box::desktop_kind().eq_ignore_ascii_case("x11") && ahk_box::x11_available();
            if x11 {
                TheDesktop::X11(ahk_box::x11::X11Desktop::new())
            } else {
                TheDesktop::Lab(lab)
            }
        }
        #[cfg(windows)]
        {
            TheDesktop::Windows(ahk_box::windows::WindowsDesktop::new())
        }
        #[cfg(not(any(target_os = "linux", target_os = "freebsd", windows)))]
        {
            let mut lab = ahk_box::LabDesktop::new();
            lab.ensure_session_env();
            TheDesktop::Lab(lab)
        }
    }

    /// The desktop as the runtime asks for it.
    pub fn as_desktop(&mut self) -> &mut dyn ahk::desktop::Desktop {
        match self {
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            TheDesktop::X11(desktop) => desktop,
            #[cfg(windows)]
            TheDesktop::Windows(desktop) => desktop,
            #[cfg(not(windows))]
            TheDesktop::Lab(desktop) => desktop,
        }
    }

    /// The notes of the desktop: the places where the box was not what the
    /// script assumed.
    ///
    /// WHY the arms are one for each platform and not a wildcard: the
    /// wildcard would be unreachable on the platforms that have one
    /// variant, and the clippy of the tree is `-D warnings` on every
    /// target.
    pub fn notes(&self) -> Vec<String> {
        match self {
            #[cfg(not(windows))]
            TheDesktop::Lab(desktop) => desktop.notes().to_vec(),
            #[cfg(windows)]
            TheDesktop::Windows(_) => Vec::new(),
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            TheDesktop::X11(_) => Vec::new(),
        }
    }
}

/// The desktop of the machine is the desktop the machine has.
impl Default for TheDesktop {
    fn default() -> TheDesktop {
        TheDesktop::new()
    }
}

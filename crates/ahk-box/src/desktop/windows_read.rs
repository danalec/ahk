//! `Windows` and `WindowsRead` implementations for `LabDesktop`.

use super::*;

impl ahk::desktop::Windows for LabDesktop {}
impl ahk::desktop::WindowsRead for LabDesktop {
    fn carries_the_gui(&mut self) -> bool {
        // The helper of the window draws the GUI of the script; when the
        // tools of the box are near, the surface of the GUI is carried.
        box_tools_are_near().is_ok()
    }
    fn window_capabilities(&mut self) -> Vec<String> {
        // The names are the ones of `WinGetCapability`, and the list is the
        // part of them that this desktop carries.
        //
        // WHY the list is not the same on every host: the Accessibility of
        // the session is the way a Linux reads the state of a control and
        // brings a window to the front, and the Accessibility of a Mac
        // brings a window to the front and presses the button that closes
        // it and the button that zooms it. The list of the X11 backend is
        // its own, and it is the list of the windows of a server.
        #[cfg(target_os = "linux")]
        let names = vec![
            "WindowList".to_string(),
            "AlwaysOnTopSet".to_string(),
            "ControlEnabledGet".to_string(),
            "WindowActivate".to_string(),
            "WindowMinimize".to_string(),
            "WindowClose".to_string(),
        ];
        #[cfg(target_os = "macos")]
        let names = vec![
            "WindowList".to_string(),
            "WindowActivate".to_string(),
            "WindowMinimize".to_string(),
            "WindowClose".to_string(),
        ];
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        let names = vec!["WindowList".to_string()];
        names
    }
    fn window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<Option<bool>, String> {
        if self.is_own_gui_window(window) {
            return Ok(Some(self.gui_enabled));
        }
        Ok(None)
    }
    fn menu_handle(&mut self, menu: u64) -> Result<i64, String> {
        let _ = self.the_menu_mut(menu)?;
        Ok(menu as i64)
    }
    fn menu_count(&mut self, menu: u64) -> Result<i64, String> {
        Ok(self.the_menu_mut(menu)?.items.len() as i64)
    }
    fn menu_is_enabled(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        let m = self.the_menu_mut(menu)?;
        let pos = find_lab_menu_item(&m.items, name)
            .ok_or_else(|| format!("the menu item {name:?} is not there"))?;
        Ok(m.items[pos].enabled)
    }
    fn menu_is_checked(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        let m = self.the_menu_mut(menu)?;
        let pos = find_lab_menu_item(&m.items, name)
            .ok_or_else(|| format!("the menu item {name:?} is not there"))?;
        Ok(m.items[pos].checked)
    }
    fn the_origin_of_the_menu(
        &mut self,
        _origin: TheOriginOfTheMenu,
    ) -> Result<(i32, i32), String> {
        // The lab has no window in front of it: the origin of the
        // coordinates of the menu is the place zero, and the place of the
        // menu is the place of the screen.
        Ok((0, 0))
    }
    fn gui_font_handle(&mut self, handle: u64) -> Result<i64, String> {
        if handle == 0 {
            return Ok(0);
        }
        if self.gui.is_some() {
            if let Ok(answer) = self.the_gui_says("{\"op\": \"font-handle\"}")
                && let Some(found) = the_number_in(&answer, "\"handle\": ") {
                    return Ok(found);
                }
            return Ok(handle as i64);
        }
        Ok(0)
    }
    // ---- matching_windows
    fn matching_windows(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Vec<ahk::desktop::WindowRef>, String> {
        #[cfg(target_os = "macos")]
        {
            let all = crate::macos::windows::the_windows()?;
            let mut matched = Vec::new();
            for window in all {
                if crate::macos::windows::window_matches(&window, title, mode, &[])? {
                    matched.push(ahk::desktop::WindowRef {
                        id: window.id.to_string(),
                        class: window.class.clone(),
                    });
                }
            }
            Ok(matched)
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The compositor of a Wayland session is the one that knows the
        // windows, and the listing of them is the protocol it publishes. The
        // X server beside it is the rootless Xwayland of gamescope, and it
        // reports an empty client list, so there is nothing to read there.
        if wayland_session() {
            return self.wayland_matching(title, mode);
        }
        // The client list of the X server answers the matching too, since
        // the list is parsed: a group that activates on an X11 session looks
        // its titles up in the same list the listing family reads. Measured
        // on the VM of the matrix, where `GroupActivate` of a
        // group with the title of an xterm answers the id of the xterm.
        let windows = self.x11_windows()?;
        let mut matched = Vec::new();
        for window in &windows {
            if title.is_empty() || title_matches(&window.title, title, mode, window.active)? {
                matched.push(ahk::desktop::WindowRef {
                    id: window.id.to_string(),
                    class: window.class.clone(),
                });
            }
        }
        Ok(matched)
            }
    }
    // ---- window_geometry
    fn window_geometry(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        #[cfg(target_os = "macos")]
        {
            let all = crate::macos::windows::the_windows()?;
            let Some(window) = all.into_iter().find(|window| {
                crate::macos::windows::title_matches(&window.title, title, mode)
                    .unwrap_or(false)
            }) else {
                return Ok(None);
            };
            crate::macos::windows::the_window_geometry(window.id)
        }
        #[cfg(not(target_os = "macos"))]
        {
        if wayland_session() {
            return self.wayland_geometry(title, mode);
        }
        // The place of a window of an X11 session is what `xwininfo` says of
        // it. Measured on the VM of the matrix: the absolute
        // upper-left corner and the size are the four numbers v2 answers,
        // and the window is the one of the client list -- the active one
        // when the question names nothing.
        let windows = self.x11_windows()?;
        let Some(id) = the_x_window_named(&windows, title, mode)? else {
            return Ok(None);
        };
        let Some(display) = x_display() else {
            return Err(no_window_list_reason());
        };
        let output = self.run(
            &format!("DISPLAY={display} xwininfo -id {id} 2>/dev/null || true"),
            "",
        )?;
        let mut x = None;
        let mut y = None;
        let mut width = None;
        let mut height = None;
        for line in output.1.lines() {
            let line = line.trim();
            let number = |prefix: &str| {
                line.strip_prefix(prefix)
                    .and_then(|rest| rest.trim().parse::<i64>().ok())
            };
            if let Some(value) = number("Absolute upper-left X:") {
                x = Some(value);
            }
            if let Some(value) = number("Absolute upper-left Y:") {
                y = Some(value);
            }
            if let Some(value) = number("Width:") {
                width = Some(value);
            }
            if let Some(value) = number("Height:") {
                height = Some(value);
            }
        }
        match (x, y, width, height) {
            (Some(x), Some(y), Some(width), Some(height)) => {
                Ok(Some(ahk::desktop::WindowGeometry {
                    x,
                    y,
                    width,
                    height,
                }))
            }
            // A window `xwininfo` does not know is a window whose place is
            // not known: the same answer a compositor gives when it does
            // not say the geometry.
            _ => Ok(None),
        }
            }
    }
    // ---- window_min_max
    fn window_min_max(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<i64>, String> {
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of a Mac publishes the state of the
            // minimize of a window (`AXMinimized`), and not the state of its
            // zoom: the green button of the title bar is a button, and the
            // tree does not know whether it was pressed. A window that is
            // not minimized is answered as neither.
            let all = crate::macos::windows::the_windows()?;
            let Some(window) = all.into_iter().find(|window| {
                crate::macos::windows::title_matches(&window.title, title, mode).unwrap_or(false)
            }) else {
                return Ok(None);
            };
            let minimized =
                crate::macos::accessibility::the_window_is_minimized(window.pid, &window.title)?;
            Ok(Some(if minimized { -1 } else { 0 }))
        }
        #[cfg(not(target_os = "macos"))]
        {
        if wayland_session() {
            return self.wayland_min_max(title, mode);
        }
        // The state of a window of an X11 session is what the properties of
        // the server say: `WM_STATE` says the iconic state, which is the
        // minimized one, and `_NET_WM_STATE` carries the two atoms of the
        // maximized state. Measured on the VM of the matrix.
        let windows = self.x11_windows()?;
        let Some(id) = the_x_window_named(&windows, title, mode)? else {
            return Ok(None);
        };
        let Some(display) = x_display() else {
            return Err(no_window_list_reason());
        };
        let output = self.run(
            &format!("DISPLAY={display} xprop -id {id} WM_STATE _NET_WM_STATE 2>/dev/null || true"),
            "",
        )?;
        let mut minimized = false;
        let mut maximized_vert = false;
        let mut maximized_horz = false;
        for line in output.1.lines() {
            let line = line.trim();
            if line == "Iconic State" {
                minimized = true;
            }
            if line.starts_with("_NET_WM_STATE(ATOM)") {
                maximized_vert = line.contains("_NET_WM_STATE_MAXIMIZED_VERT");
                maximized_horz = line.contains("_NET_WM_STATE_MAXIMIZED_HORZ");
            }
        }
        // A window that is both is answered as maximized, the way the
        // Wayland path answers it: the maximized window is the one the user
        // sees.
        if maximized_vert && maximized_horz {
            return Ok(Some(1));
        }
        if minimized {
            return Ok(Some(-1));
        }
        Ok(Some(0))
            }
    }
    // ---- window_wait
    fn window_wait(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
        what: ahk::desktop::WaitFor,
        timeout_ms: u64,
        _excludes: &[String],
    ) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            // The listing of CoreGraphics is the truth about the windows of
            // a Mac, and the wait is the listing read again and again.
            let deadline = std::time::Instant::now()
                + std::time::Duration::from_millis(timeout_ms);
            loop {
                let windows = crate::macos::windows::the_windows()?;
                if let Some(window) = windows.iter().find(|window| {
                    crate::macos::windows::title_matches(&window.title, title, mode).unwrap_or(false)
                }) {
                    let answer = match what {
                        ahk::desktop::WaitFor::Active => window.active.then(|| window.title.clone()),
                        ahk::desktop::WaitFor::NotActive => {
                            (!window.active).then(|| window.title.clone())
                        }
                        ahk::desktop::WaitFor::Present => Some(window.title.clone()),
                        ahk::desktop::WaitFor::Close => {
                            if windows.iter().any(|other| {
                                crate::macos::windows::title_matches(&other.title, title, mode)
                                    .unwrap_or(false)
                            }) {
                                None
                            } else {
                                Some(String::new())
                            }
                        }
                    };
                    if answer.is_some() {
                        return Ok(answer);
                    }
                }
                if std::time::Instant::now() >= deadline {
                    return Ok(None);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
        if wayland_session() {
            return self.wayland_wait(title, mode, what, timeout_ms);
        }
        Err(
            "this desktop waits for the windows of a Wayland session, and this session is not \
             Wayland"
                .to_string(),
        )
            }
    }
    // ---- control_text
    fn control_text(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlAnswer, String> {
        // The window the script made is known to the helper by the class and
        // number of each control. A foreign window needs the accessibility bus;
        // the script's own window does not, and asking the bus about it would
        // invent a second route to something already in hand (round 216).
        if self.gui_is_open() && self.gui_title_is(title) {
            return self.own_control_text(control);
        }
        #[cfg(target_os = "macos")]
        {
            // The control of a window of another program is a child of the
            // window in the tree of the Accessibility of the machine, and the
            // name of it is the class and the number of it.
            let windows = crate::macos::windows::the_windows()?;
            let Some(window) = windows.iter().find(|window| window.title.contains(title)) else {
                return Ok(ahk::desktop::ControlAnswer::NoSuchWindow);
            };
            let found = crate::macos::accessibility::the_text_of_the_control(
                window.pid,
                &window.title,
                control,
            )?;
            match found {
                Some(text) => Ok(ahk::desktop::ControlAnswer::Found(text)),
                None => Ok(ahk::desktop::ControlAnswer::NoSuchControl),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
        // `busctl` is the tool of the accessibility bus, and the bus is a thing
        // of a Linux session.
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        let answer = crate::atspi::control_text(&address, title, control)?;
        if matches!(&answer, ahk::desktop::ControlAnswer::Found(text) if text.is_empty())
            && let Ok(Some(rich)) = crate::atspi::control_get_text(&address, title, control)
                && !rich.is_empty() {
                    return Ok(ahk::desktop::ControlAnswer::Found(rich));
                }
        Ok(answer)
        }
    }
    // ---- control_visible
    fn control_visible(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlFlag, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        // Measured on the box from the header of the machine: the enum of the
        // states starts at zero, so `ATSPI_STATE_VISIBLE` is the bit 30.
        crate::atspi::control_flag(&address, title, control, 30)
    }
    // ---- control_enabled
    fn control_enabled(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlFlag, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        // `ATSPI_STATE_ENABLED` is the bit 8.
        crate::atspi::control_flag(&address, title, control, 8)
    }
    fn control_get_items(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<Option<Vec<String>>, String> {
        let Ok(address) = crate::atspi::address() else {
            return Ok(None);
        };
        crate::atspi::control_get_items(&address, title, control)
    }
    fn control_get_choice(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<Option<String>, String> {
        let Ok(address) = crate::atspi::address() else {
            return Ok(None);
        };
        crate::atspi::control_get_choice(&address, title, control)
    }
    // ---- window_pid
    fn window_pid(&mut self, title: &str) -> Result<Option<i64>, String> {
        #[cfg(target_os = "macos")]
        {
            // The process of a window is in the listing of the machine, and
            // the listing is the one place of the session that knows it.
            let windows = crate::macos::windows::the_windows()?;
            for window in &windows {
                if window.title.contains(title) {
                    return Ok(Some(window.pid));
                }
            }
            Ok(None)
        }
        #[cfg(not(target_os = "macos"))]
        {
            box_tools_are_near()?;
            let address = crate::atspi::address()?;
            crate::atspi::app_pid(&address, title)
        }
    }
    // ---- window_text
    /// The texts of the controls of a window of another program: the text
    /// of each child of the window in the tree of the accessibility.
    ///
    /// The question names the window by its identifier, and the tree of
    /// the accessibility knows a window by its title: the listing of the
    /// session gives the title of each window.
    fn window_text(&mut self, id: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            // The controls of a window of another program are the children
            // of the window in the tree of the Accessibility of the machine.
            let Some(window) = self.the_window_of_the_id(id)? else {
                return Ok(None);
            };
            let controls = crate::macos::accessibility::the_controls_of_the_window(
                window.pid,
                &window.title,
            )?;
            let texts: Vec<String> = controls
                .iter()
                .map(crate::macos::accessibility::the_text_of)
                .filter(|text| !text.is_empty())
                .collect();
            Ok(Some(texts.join("\n")))
        }
        #[cfg(not(target_os = "macos"))]
        {
        let Some(title) = self.the_title_of_the_window(id)? else {
            return Ok(None);
        };
        let address = crate::atspi::address()?;
        let Some(node) = crate::atspi::window(&address, &title) else {
            return Ok(None);
        };
        let nodes = crate::atspi::the_nodes_under(&address, &node);
        let mut texts: Vec<String> = Vec::new();
        for child in nodes {
            // A control that has no interface of a text is named with its
            // text: measured on the box, the label of a `zenity` dialog
            // answers an empty `Name` and the text of it through `Text`.
            let named = crate::atspi::name(&address, &child);
            let text = crate::atspi::text(&address, &child).unwrap_or(named);
            if !text.is_empty() {
                texts.push(text);
            }
        }
        Ok(Some(texts.join("\n")))
        }
    }
    // ---- window_controls
    /// The controls of a window of another program: the children of the
    /// window in the tree of the accessibility.
    ///
    /// The class of a control on a machine of Linux is its role -- "push
    /// button", "entry" -- and the tree does not invent the classes of
    /// Windows. The number of each class is the number of the control of
    /// it, the way the v1 numbers them.
    ///
    /// The handles are the numbers of the runtime, in the hexadecimal that
    /// the v2 writes them with, and they are the handles of the controls:
    /// the handle of a control is what `control_classnn_of` names, and that
    /// one answers the class of Windows of the control.
    fn window_controls(&mut self, id: &str, handles: bool) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            // The controls of a window of another program are the children
            // of the window in the tree of the Accessibility of the machine,
            // and the class of each of them is the role of it.
            let Some(window) = self.the_window_of_the_id(id)? else {
                return Ok(None);
            };
            let controls = crate::macos::accessibility::the_controls_of_the_window(
                window.pid,
                &window.title,
            )?;
            let names = crate::macos::accessibility::the_classnn_of(&controls);
            if handles {
                // The Accessibility has no handle of its own: the handle of
                // a control is a number of the runtime, and the runtime
                // keeps the window and the place of the control in it.
                let mut list = Vec::new();
                for index in 0..controls.len() {
                    let handle = self.the_handle_of_the_mac_control(&window, index);
                    list.push(format!("0x{handle:x}"));
                }
                return Ok(Some(list.join("\n")));
            }
            Ok(Some(names.join("\n")))
        }
        #[cfg(not(target_os = "macos"))]
        {
        let Some(title) = self.the_title_of_the_window(id)? else {
            return Ok(None);
        };
        let address = crate::atspi::address()?;
        let Some(node) = crate::atspi::window(&address, &title) else {
            return Ok(None);
        };
        let controls = crate::atspi::the_controls_under(&address, &node);
        let mut list: Vec<String> = Vec::new();
        for (parent, child) in controls {
            if handles {
                list.push(format!("0x{:x}", self.the_handle_of_the_control(parent, child)));
                continue;
            }
            let role = crate::atspi::role_name(&address, &child);
            let number = list.iter().filter(|name| name.starts_with(&role)).count() + 1;
            list.push(format!("{role}{number}"));
        }
        Ok(Some(list.join("\n")))
        }
    }
    // ---- control_hwnds_of
    /// The handles of the controls of a window of another program: the
    /// nodes of the tree of the accessibility.
    ///
    /// The bus of the accessibility has no handle of its own, so the
    /// handle of a control is a number of the runtime, and the runtime
    /// keeps the node of every handle it gives: that is what
    /// `control_classnn_of` names.
    fn control_hwnds_of(&mut self, window: i64) -> Result<Vec<i64>, String> {
        let Some(title) = self.the_title_of_the_window(&window.to_string())? else {
            return Err(format!("no window of this session has the id {window}"));
        };
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        let Some(node) = crate::atspi::window(&address, &title) else {
            return Err(format!(
                "the session of this box has no window named {title:?}, so it has no controls to \
                 name"
            ));
        };
        let mut handles = Vec::new();
        for (parent, child) in crate::atspi::the_controls_under(&address, &node) {
            handles.push(self.the_handle_of_the_control(parent, child));
        }
        Ok(handles)
    }
    // ---- control_classnn_of
    /// The class and the number that name a control given its handle.
    ///
    /// The class of a control on a machine of Windows is the class name of
    /// it, and the role of the accessibility is what says which one it is:
    /// a "push button" is a `Button` and an "entry" is an `Edit`. The
    /// number is the number of the control among the controls of the same
    /// class of its parent, the way the v1 numbers them: the first button
    /// is `Button1`.
    fn control_classnn_of(&mut self, control: i64) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            // The handle of a control names the window and the place of the
            // control in it, and the class of the control is the role of it.
            let Some(found) = self
                .mac_controls
                .iter()
                .find(|known| known.handle == control)
                .cloned()
            else {
                return Err(format!("no control of this session has the handle {control}"));
            };
            let controls = crate::macos::accessibility::the_controls_of_the_window(
                found.pid,
                &found.title,
            )?;
            let names = crate::macos::accessibility::the_classnn_of(&controls);
            names.get(found.index).cloned().ok_or_else(|| {
                format!(
                    "the control with the handle {control} is not in the window of the program \
                     any more."
                )
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
        let Some(found) = self
            .atspi_controls
            .iter()
            .find(|known| known.handle == control)
            .cloned()
        else {
            return Err(format!("no control of this session has the handle {control}"));
        };
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        let class = crate::atspi::class_of(&address, &found.node);
        let number =
            crate::atspi::the_number_of_the_class(&address, &found.parent, &found.node, &class);
        Ok(format!("{class}{number}"))
        }
    }
    // ---- the_window_at
    /// The window at a point of the screen.
    ///
    /// The compositor of a Wayland session does not publish what is under
    /// the pointer, and the bus of the accessibility publishes the box of
    /// every window of the session: the window at the point is the one
    /// whose box holds it, and the box that holds the point and is the
    /// smallest of them is the one of the window that is under the
    /// pointer.
    ///
    /// The id of the answer is the id of the window in the listing of the
    /// session, and the listing names the windows by their titles.
    ///
    /// The answer is `None` when no window of the session has the point:
    /// that is an answer, and not a failure.
    fn the_window_at(&mut self, x: i64, y: i64) -> Result<Option<i64>, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        let Some((title, _node)) = crate::atspi::the_window_at(&address, x, y)? else {
            return Ok(None);
        };
        let windows = ahk::desktop::WindowsRead::windows(self)?;
        match windows.into_iter().find(|window| window.title == title) {
            Some(window) => Ok(Some(window.id)),
            None => Err(format!(
                "the window at that point is {title:?}, and the listing of this session has no \
                 window with that title"
            )),
        }
    }
    fn window_active(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        if wayland_session() {
            return self.wayland_active(title, mode);
        }

        let Some(active) = self.active_window_title()? else {
            return Ok(WindowAnswer::Unknown(
                "no X11 window is active, and a native Wayland window that holds the focus is \
                 invisible to X11. Use PixelSearch or MouseGetPos with PixelGet to check the \
                 focus."
                    .to_string(),
            ));
        };
        if title_matches(&active, title, mode, true)? {
            return Ok(WindowAnswer::Active);
        }
        Ok(WindowAnswer::NotActive)
    }
    fn window_exists(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        // The session of the box is Wayland, and the compositor is the one
        // that knows the windows.
        if wayland_session() {
            return self.wayland_exists(title, mode);
        }

        #[cfg(target_os = "macos")]
        {
            // The listing of the machine is the answer: a window that is in
            // it is there, and a window that is not in it is absent.
            if title.is_empty() {
                return Ok(empty_title());
            }
            let windows = crate::macos::windows::the_windows()?;
            for window in &windows {
                if crate::macos::windows::title_matches(&window.title, title, mode)? {
                    return Ok(if window.active {
                        WindowAnswer::Active
                    } else {
                        WindowAnswer::NotActive
                    });
                }
            }
            Ok(WindowAnswer::Absent)
        }

        #[cfg(not(target_os = "macos"))]
        {
        // A host that is not Linux has neither the compositor nor an X
        // server to ask, and it says that instead of running the X tools the
        // box has.
        if !cfg!(target_os = "linux") && x_display().is_none() {
            return Ok(WindowAnswer::Unknown(no_window_list_reason()));
        }

        // The client list of the X server is the listing of an X11 session.
        // Measured on the VM of the matrix: i3 answers the ids
        // of the windows of the session in `_NET_CLIENT_LIST`, and
        // `_NET_ACTIVE_WINDOW` says which one has the focus -- so a window
        // that is there is an answer, and a window that is not there is
        // absent, the same two answers the compositor gives.
        let windows = self.x11_windows()?;
        if title.is_empty() {
            return Ok(empty_title());
        }
        for window in &windows {
            if title_matches(&window.title, title, mode, window.active)? {
                return Ok(if window.active {
                    WindowAnswer::Active
                } else {
                    WindowAnswer::NotActive
                });
            }
        }
        Ok(WindowAnswer::Absent)
        }
    }
    /// The windows of the box, the hidden ones included when `hidden` is
    /// asked for: the listing of the compositor does not say which window
    /// the script does not see, so the flag is refused with the reason.
    fn windows_including_hidden(
        &mut self,
        hidden: bool,
    ) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        if hidden {
            return Err("this desktop cannot list the windows that are not seen".to_string());
        }
        // The inherent method of the same name takes a native call: the one
        // of the trait is asked for by its path.
        <Self as ahk::desktop::WindowsRead>::windows(self)
    }
    fn windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        #[cfg(target_os = "macos")]
        { crate::macos::windows::the_windows() }
        #[cfg(not(target_os = "macos"))]
        {
        // The windows of the box are the ones of the compositor: the session
        // is Wayland, and the X server beside it is the rootless Xwayland of
        // gamescope, which reports an empty client list.
        if wayland_session() {
            return self.wayland_windows();
        }
        // An X11 session lists its windows through the client list of the X
        // server, and the list is parsed: before that the
        // tree read the list and answered that it does not parse it, which
        // the VM of the matrix showed to be a gap and not a design.
        self.x11_windows()
            }
    }
    fn active_window(
        &mut self,
        _include_text: bool,
    ) -> Result<Option<ahk::desktop::WindowInfo>, String> {
        #[cfg(target_os = "linux")]
        if wayland_session()
            && let Some(Ok(windows)) = crate::wayland::compositor::list_windows()
            && let Some(win) = windows.into_iter().find(|w| w.active)
        {
            return Ok(Some(win));
        }
        Ok(ahk::desktop::WindowsRead::windows(self)?
            .into_iter()
            .find(|window| window.active))
    }
    fn active_window_title(&mut self) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        { crate::macos::windows::the_active_window_title() }
        #[cfg(not(target_os = "macos"))]
        {
        // The session of the box is Wayland, and the compositor is the one
        // that knows which window has the focus.
        if wayland_session() {
            return self.wayland_active_title();
        }

        let display = x_display();
        let Some(display) = display else {
            return Err(no_window_list_reason());
        };
        let command =
            format!("DISPLAY={display} xprop -root _NET_ACTIVE_WINDOW 2>/dev/null || true");
        let output = self.run(&command, "")?;
        let text = output.1.trim().to_string();
        if text.is_empty() {
            return Ok(None);
        }
        let Some(id) = text
            .rsplit('#')
            .next()
            .map(str::trim)
            .filter(|id| !id.is_empty())
        else {
            return Ok(None);
        };
        if id == "0x0" {
            return Ok(None);
        }
        let command =
            format!("DISPLAY={display} xprop -id {id} _NET_WM_NAME WM_NAME 2>/dev/null || true");
        let output = self.run(&command, "")?;
        for line in output.1.lines() {
            if let Some((_, value)) = line.split_once(" = ") {
                let value = value.trim().trim_matches('"');
                if !value.is_empty() {
                    return Ok(Some(value.to_string()));
                }
            }
        }
        Ok(None)
            }
    }
    // ---- gui_is_open
    fn gui_is_open(&mut self) -> bool {
        self.gui.is_some()
    }
    // ---- gui_combo_items
    fn gui_combo_items(&mut self, number: u64) -> Result<String, String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"combo-items\", \"id\": {}}}", number))?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_combo_choice
    fn gui_combo_choice(&mut self, number: u64) -> Result<(i64, String), String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"combo-choice\", \"id\": {}}}", number))?;
        let index = the_number_in(&said, "\"index\": ").unwrap_or(0);
        let text = the_text_in(&said, "\"text\": ").unwrap_or_default();
        Ok((index, text))
    }
    // ---- gui_control_items
    fn gui_control_items(&mut self, number: u64) -> Result<Vec<String>, String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"control-items\", \"id\": {}}}", number))?;
        Ok(the_items_of_the_answer(&said))
    }
    // ---- gui_control_choice
    fn gui_control_choice(&mut self, number: u64) -> Result<i64, String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"control-choice\", \"id\": {}}}", number))?;
        Ok(the_number_in(&said, "\"index\": ").unwrap_or(0))
    }
    // ---- gui_control_choices
    fn gui_control_choices(&mut self, number: u64) -> Result<Vec<i64>, String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"control-choices\", \"id\": {}}}", number))?;
        let Ok(parsed) = ahk::json::read(&said) else {
            return Ok(Vec::new());
        };
        let Some(arr) = parsed.get("indices").map(ahk::json::Read::array) else {
            return Ok(Vec::new());
        };
        Ok(arr.iter().filter_map(ahk::json::Read::as_i64).collect())
    }
    // ---- gui_window_geometry
    fn gui_window_geometry(
        &mut self,
        handle: u64,
        _client: bool,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        if handle == 1 && self.gui.is_some() {
            let said = self.the_gui_says("{\"op\": \"geometry\"}")?;
            let Ok(parsed) = ahk::json::read(&said) else {
                return Ok(None);
            };
            let Some(arr) = parsed.get("value").map(ahk::json::Read::array) else {
                return Ok(None);
            };
            if arr.len() >= 4 {
                return Ok(Some(ahk::desktop::WindowGeometry {
                    x: arr[0].as_i64().unwrap_or(0),
                    y: arr[1].as_i64().unwrap_or(0),
                    width: arr[2].as_i64().unwrap_or(0),
                    height: arr[3].as_i64().unwrap_or(0),
                }));
            }
        }
        self.window_geometry(&format!("ahk_id {handle}"), ahk::desktop::TitleMatch::Starts)
    }
    // ---- gui_margin
    fn gui_margin(
        &mut self,
        _handle: u64,
        x: Option<i64>,
        y: Option<i64>,
    ) -> Result<(), String> {
        let opt = |v: Option<i64>| match v {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        };
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"margin\", \"x\": {}, \"y\": {}}}",
            opt(x),
            opt(y)
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the margin of the window was not set: {said}"))
        }
    }
    // ---- gui_combo_find
    fn gui_combo_find(&mut self, number: u64, text: &str) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-find\", \"id\": {}, \"text\": {}}}",
            number,
            quoted(text)
        ))?;
        the_number_in(&said, "\"value\": ").ok_or_else(|| format!("the item was not found: {said}"))
    }
    // ---- gui_status_text
    fn gui_status_text(&mut self) -> Result<String, String> {
        let said = self.the_gui_says("{\"op\": \"status-text\"}")?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_list_count
    fn gui_list_count(&mut self, number: u64) -> Result<i64, String> {
        let said = self.the_gui_says(&format!("{{\"op\": \"list-count\", \"id\": {}}}", number))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the rows were not counted: {said}"))
    }
    fn gui_list_column_count(&mut self, number: u64) -> Option<i64> {
        let said = self
            .the_gui_says(&format!("{{\"op\": \"list-col-count\", \"id\": {}}}", number))
            .ok()?;
        the_number_in(&said, "\"value\": ")
    }
    fn gui_list_insert_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<i64> {
        let title_json = match title {
            Some(t) => quoted(t),
            None => "null".to_string(),
        };
        let said = self
            .the_gui_says(&format!(
                "{{\"op\": \"list-insert-col\", \"id\": {}, \"col\": {}, \"options\": {}, \"title\": {}}}",
                number,
                col,
                quoted(options),
                title_json
            ))
            .ok()?;
        the_number_in(&said, "\"value\": ")
    }
    fn gui_list_modify_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<bool> {
        let title_json = match title {
            Some(t) => quoted(t),
            None => "null".to_string(),
        };
        let said = self
            .the_gui_says(&format!(
                "{{\"op\": \"list-modify-col\", \"id\": {}, \"col\": {}, \"options\": {}, \"title\": {}}}",
                number,
                col,
                quoted(options),
                title_json
            ))
            .ok()?;
        Some(the_number_in(&said, "\"value\": ").unwrap_or(0) != 0)
    }
    fn gui_list_delete_col(&mut self, number: u64, col: i64) -> Option<bool> {
        let said = self
            .the_gui_says(&format!(
                "{{\"op\": \"list-delete-col\", \"id\": {}, \"col\": {}}}",
                number, col
            ))
            .ok()?;
        Some(the_number_in(&said, "\"value\": ").unwrap_or(0) != 0)
    }
    fn gui_list_delete(&mut self, number: u64, row: i64) -> Option<bool> {
        let said = self
            .the_gui_says(&format!(
                "{{\"op\": \"list-delete\", \"id\": {}, \"row\": {}}}",
                number, row
            ))
            .ok()?;
        Some(the_number_in(&said, "\"value\": ").unwrap_or(0) != 0)
    }
    // ---- gui_list_text
    fn gui_list_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-text\", \"id\": {}, \"row\": {}, \"col\": {}}}",
            number, row, col
        ))?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_list_content
    fn gui_list_content(&mut self, number: u64, selected: bool) -> Result<String, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-content\", \"id\": {}, \"selected\": {}}}",
            number, selected
        ))?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_list_next
    fn gui_list_next(&mut self, number: u64, start: i64) -> Result<i64, String> {
        self.gui_list_next_with_mode(number, start, "")
    }
    fn gui_list_next_with_mode(
        &mut self,
        number: u64,
        start: i64,
        mode: &str,
    ) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-next\", \"id\": {}, \"start\": {}, \"mode\": {}}}",
            number,
            start,
            quoted(mode)
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the next row was not read: {said}"))
    }
    fn gui_tree_get(&mut self, number: u64, item: i64, attribute: &str) -> Result<bool, String> {
        if item <= 0 {
            return Ok(false);
        }
        let Ok(said) = self.the_gui_says(&format!(
            "{{\"op\": \"tree-get\", \"id\": {}, \"item\": {}, \"attr\": {}}}",
            number,
            item,
            quoted(attribute)
        )) else {
            return Ok(false);
        };
        Ok(the_number_in(&said, "\"value\": ").unwrap_or(0) != 0)
    }
    // ---- gui_tree_count
    fn gui_tree_count(&mut self, number: u64) -> Result<i64, String> {
        let said = self.the_gui_says(&format!("{{\"op\": \"tree-count\", \"id\": {}}}", number))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the items were not counted: {said}"))
    }
    // ---- gui_tree_text
    fn gui_tree_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-text\", \"id\": {}, \"item\": {}}}",
            number, item
        ))?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_tree_relation
    fn gui_tree_relation(&mut self, number: u64, item: i64, relation: &str) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-relation\", \"id\": {}, \"item\": {}, \"relation\": {}}}",
            number,
            item,
            quoted(relation)
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the tree was not walked: {said}"))
    }
    // ---- gui_tree_selection
    fn gui_tree_selection(&mut self, number: u64) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-selection\", \"id\": {}}}",
            number
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the selection was not read: {said}"))
    }
    // ---- gui_control_pos
    fn gui_control_pos(&mut self, number: u64) -> Result<(i64, i64, i64, i64), String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"control-pos\", \"id\": {}}}", number))?;
        let get = |name: &str| {
            the_number_in(&said, name)
                .ok_or_else(|| format!("the place of the control was not read: {said}"))
        };
        Ok((
            get("\"x\": ")?,
            get("\"y\": ")?,
            get("\"w\": ")?,
            get("\"h\": ")?,
        ))
    }
    // ---- gui_caret
    fn gui_caret(&mut self) -> Result<Option<(i64, i64)>, String> {
        let said = self.the_gui_says("{\"op\": \"caret\"}")?;
        // "value": null is no caret; "value": [x, y] is the place of it.
        if said.contains("\"value\": null") {
            return Ok(None);
        }
        let get = |name: &str| {
            the_number_in(&said, name)
                .ok_or_else(|| format!("the place of the caret was not read: {said}"))
        };
        Ok(Some((get("\"x\": ")?, get("\"y\": ")?)))
    }
    // ---- gui_number_named
    fn gui_number_named(&mut self, classnn: &str) -> Result<i64, String> {
        let command = format!("{{\"op\": \"resolve\", \"classnn\": {}}}", quoted(classnn));
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the window of the script has no control named {classnn}"))
    }
    // ---- gui_classnn
    fn gui_classnn(&mut self, number: u64) -> Result<String, String> {
        let command = format!("{{\"op\": \"classnn\", \"id\": {number}}}");
        let answer = self.the_gui_says(&command)?;
        the_text_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the window of the script has no control with the number {number}"))
    }
    // ---- gui_handle
    fn gui_handle(&mut self, _number: u64) -> Result<i64, String> {
        // The window of the script is drawn by the toolkit of the session,
        // and it has no handle of the machine: the number that names a
        // control of it is the number of this helper.
        Err("the window of the script is drawn by the toolkit, and it has no handle of the machine.".to_string())
    }
    // ---- gui_focused
    fn gui_focused(&mut self) -> Result<String, String> {
        let answer = self.the_gui_says("{\"op\": \"focused\"}")?;
        Ok(the_text_in(&answer, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_selection
    fn gui_selection(&mut self, number: u64) -> Result<String, String> {
        let command = format!("{{\"op\": \"selection\", \"id\": {}}}", number);
        let answer = self.the_gui_says(&command)?;
        the_text_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no selection: {answer}"))
    }
    // ---- gui_cursor
    fn gui_cursor(&mut self, number: u64) -> Result<i64, String> {
        let command = format!("{{\"op\": \"cursor\", \"id\": {}}}", number);
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no cursor: {answer}"))
    }
    // ---- gui_line_count
    fn gui_line_count(&mut self, number: u64) -> Result<i64, String> {
        let command = format!("{{\"op\": \"lines\", \"id\": {}}}", number);
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no line count: {answer}"))
    }
    // ---- gui_events
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        // The file the helper was told to write to. Its name is derived from the
        // process, so that two runners on one machine do not read each other's
        // events, and nothing has to be kept: both ends compute it.
        let path = the_events_of_the_window();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            // No file is no events, and that is the common case.
            Err(_) => return Ok(Vec::new()),
        };
        // Taken and cleared: what was read is not read again.
        let _ = std::fs::write(&path, "");
        let events: Vec<String> = text
            .lines()
            .map(str::to_string)
            .filter(|line| !line.is_empty())
            .collect();
        if events.iter().any(|ev| ev == "tray-exit") {
            self.tray_exit_asked = true;
        }
        Ok(events)
    }
    fn window_exe(&mut self, id: i64) -> String {
        let Some(window) = ahk::desktop::WindowsRead::window_by_id(self, id) else {
            return String::new();
        };
        if !window.exe.is_empty() {
            return window.exe;
        }
        #[cfg(target_os = "linux")]
        if window.pid > 0
            && let Ok(path) = std::fs::read_link(format!("/proc/{}/exe", window.pid))
            && let Some(name) = path.file_name()
        {
            return name.to_string_lossy().into_owned();
        }
        String::new()
    }
    fn the_window_under_the_pointer(&mut self, _mode: i64) -> Result<(i64, i64), String> {
        #[cfg(target_os = "linux")]
        if wayland_session()
            && let Ok((x, y)) = ahk::desktop::Pointer::mouse_position(self)
            && let Some(win) = crate::wayland::compositor::window_at_point(x, y)
        {
            return Ok((win.id, 0));
        }
        Ok((0, 0))
    }
    fn window_focused_control(&mut self, window_hwnd: u64) -> Result<Option<String>, String> {
        if window_hwnd == 1 && self.gui.is_some() {
            let focused = ahk::desktop::WindowsRead::gui_focused(self)?;
            if !focused.is_empty() {
                return Ok(Some(focused));
            }
        }
        Ok(None)
    }
    fn window_by_id(&mut self, id: i64) -> Option<ahk::desktop::WindowInfo> {
        ahk::desktop::WindowsRead::windows(self)
            .ok()?
            .into_iter()
            .find(|window| window.id == id)
    }
    fn window_parent(&mut self, _id: i64) -> Result<Option<i64>, String> {
        // The machine does not say: the session of the box is Wayland, and
        // the protocol of the compositor has no question about the parent of
        // a surface; the X11 path of this backend reads the client list of
        // the server and not the tree of the windows. The answer is the
        // empty one of the trait, and a criterion `ahk_parent` names no
        // window on the box.
        Ok(None)
    }
    // -- the windows, list views, tree views, image lists and status bars of the v1 --
    fn v1_gui_windows(&mut self) -> Result<Vec<String>, String> {
        Ok(self.v1_gui.windows_list())
    }
    fn v1_gui_is_open(&mut self, name: &str) -> Result<bool, String> {
        Ok(self.v1_gui.is_open(name))
    }
    fn v1_gui_number_of(&mut self, name: &str) -> Result<i64, String> {
        self.v1_gui.number_of(name)
    }
    fn v1_gui_caption(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.v1_gui.caption(window, number)
    }
    fn v1_gui_number_named(&mut self, window: &str, name: &str) -> Result<i64, String> {
        self.v1_gui.number_named(window, name)
    }
    fn v1_gui_handle(&mut self, window: &str, number: u64) -> Result<i64, String> {
        self.v1_gui.control_handle(window, number)
    }
    fn v1_gui_window_handle(&mut self, window: &str) -> Result<i64, String> {
        self.v1_gui.window_handle(window)
    }
    fn v1_gui_focused(&mut self, window: &str) -> Result<String, String> {
        self.v1_gui.focused(window)
    }
    fn v1_gui_control_pos(
        &mut self,
        window: &str,
        number: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        self.v1_gui.control_pos(window, number)
    }
    fn v1_gui_classnn(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.v1_gui.classnn(window, number)
    }
    fn v1_gui_control_name(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.v1_gui.control_name(window, number)
    }
    fn v1_gui_name_of_handle(&mut self, handle: i64) -> Result<String, String> {
        self.v1_gui.name_of_handle(handle)
    }
    fn v1_gui_submit(&mut self, window: &str) -> Result<Vec<(String, String)>, String> {
        self.v1_gui.submit(window)
    }
    fn v1_lv_count(&mut self, number: u64, mode: &str) -> Result<i64, String> {
        self.v1_gui.lv_count(number, mode)
    }
    fn v1_lv_next(&mut self, number: u64, start: i64, mode: &str) -> Result<i64, String> {
        self.v1_gui.lv_next(number, start, mode)
    }
    fn v1_lv_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        self.v1_gui.lv_text(number, row, col)
    }
    fn v1_lv_firstvisible(&mut self, number: u64) -> Result<i64, String> {
        self.v1_gui.lv_firstvisible(number)
    }
    fn v1_tv_count(&mut self, number: u64) -> Result<i64, String> {
        self.v1_gui.tv_count(number)
    }
    fn v1_tv_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        self.v1_gui.tv_text(number, item)
    }
    fn v1_tv_get(&mut self, number: u64, item: i64, attribute: &str) -> Result<bool, String> {
        self.v1_gui.tv_get(number, item, attribute)
    }
    fn v1_tv_child(&mut self, number: u64, parent: i64) -> Result<i64, String> {
        self.v1_gui.tv_child(number, parent)
    }
    fn v1_tv_parent(&mut self, number: u64, item: i64) -> Result<i64, String> {
        self.v1_gui.tv_parent(number, item)
    }
    fn v1_tv_next(&mut self, number: u64, item: i64, mode: &str) -> Result<i64, String> {
        self.v1_gui.tv_next(number, item, mode)
    }
    fn v1_tv_prev(&mut self, number: u64, item: i64) -> Result<i64, String> {
        self.v1_gui.tv_prev(number, item)
    }
    fn v1_tv_selection(&mut self, number: u64) -> Result<i64, String> {
        self.v1_gui.tv_selection(number)
    }
    // ---- the styles of the windows and of the controls
    //
    // WHY the refusals: the style of a window is the number of the bits of
    // a window of Windows, and the machine that keeps them is the X11
    // server: the compositor of a Wayland session draws the windows of the
    // other programs itself, and the bus of the accessibility carries the
    // role of a node and not the style of it. The X11 backend reads the
    // bits from the server and writes them back.
    fn control_style(
        &mut self,
        control: &str,
        title: &str,
        extended: bool,
    ) -> Result<i64, String> {
        if self.title_names_own_gui(title) {
            let number = self.own_control_number(control)?;
            return self.control_style_of_hwnd(number, extended);
        }
        Err("the style of a control is the number of the bits of a window of Windows: the X11 \
             server keeps them, and the bus of the accessibility of this session carries the role \
             of a node and not the style of it."
            .to_string())
    }
    fn control_style_of_hwnd(&mut self, control: i64, extended: bool) -> Result<i64, String> {
        if self.gui.is_some() && control > 0 {
            if extended {
                return Ok(0);
            }
            let visible = ahk::desktop::WindowsChange::gui_flag(self, control as u64, "visible", None)?;
            let enabled = ahk::desktop::WindowsChange::gui_flag(self, control as u64, "enabled", None)?;
            let mut bits: i64 = 0x4000_0000; // WS_CHILD
            if visible != 0 {
                bits |= 0x1000_0000; // WS_VISIBLE
            }
            if enabled == 0 {
                bits |= 0x0800_0000; // WS_DISABLED
            }
            return Ok(bits);
        }
        Err("the style of a control is the number of the bits of a window of Windows: the X11 \
             server keeps them, and the bus of the accessibility of this session carries the role \
             of a node and not the style of it."
            .to_string())
    }
    fn window_style(&mut self, title: &str, extended: bool) -> Result<i64, String> {
        if self.title_names_own_gui(title) {
            if extended {
                let mut ex: i64 = 0;
                if self.gui_always_on_top {
                    ex |= 0x0000_0008; // WS_EX_TOPMOST
                }
                if !self.gui_trans_color.is_empty()
                    || ahk::desktop::Screen::gui_opacity(self, None)
                        .ok()
                        .flatten()
                        .is_some()
                {
                    ex |= 0x0008_0000; // WS_EX_LAYERED
                }
                return Ok(ex);
            }
            let mut bits: i64 = 0x1000_0000; // WS_VISIBLE
            if !self.gui_enabled {
                bits |= 0x0800_0000; // WS_DISABLED
            }
            if self.gui_caption {
                bits |= 0x00C0_0000; // WS_CAPTION
            }
            if self.gui_resize {
                bits |= 0x0004_0000; // WS_THICKFRAME
            }
            return Ok(bits);
        }
        Err("the style of a window is the number of the bits of a window of Windows: the X11 \
             server keeps them, and the protocols of this session carry the title, the identifier \
             and the state of a window and not the style of it."
            .to_string())
    }
    // ---- the transparency of a window
    fn window_transparent(&mut self, id: &str) -> Result<Option<i64>, String> {
        if self.gui.is_some() && id == "1"
            && let Ok(Some(alpha)) = ahk::desktop::Screen::gui_opacity(self, None) {
                return Ok(Some(alpha));
            }
        self.notes.push(
            "the compositor of this session does not publish the alpha of a window of another \
             program: the transparency of it is not known."
                .to_string(),
        );
        Ok(None)
    }
    fn window_trans_color(&mut self, title: &str) -> Result<String, String> {
        if self.title_names_own_gui(title) {
            return Ok(self.gui_trans_color.clone());
        }
        Err("the colour that a window lets through is a thing of Windows: here the transparency \
             of a window is its alpha, and the compositor of this session does not publish the \
             alpha of a window of another program."
            .to_string())
    }
    // ---- the window of the script
    fn script_window(&mut self) -> Result<i64, String> {
        Ok(1)
    }
    // ---- the state of a window
    fn window_set_transparent(&mut self, id: &str, alpha: i64) -> Result<(), String> {
        if self.gui.is_some() && id == "1" {
            ahk::desktop::Screen::gui_opacity(self, Some(alpha))?;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            Err("the Accessibility of the machine has no attribute for the alpha of a \
                 window of another program, and no way to write it."
                .to_string())
        }
        #[cfg(not(target_os = "macos"))]
        Err("the compositor of this session does not publish the alpha of a window of another \
             program, and a client cannot change it: the X11 writes the `_NET_WM_WINDOW_OPACITY` \
             of the window."
            .to_string())
    }
    fn window_control_pos(
        &mut self,
        window_hwnd: u64,
        control_hwnd: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        if self.gui.is_some() && window_hwnd == 1 && control_hwnd > 0 {
            return ahk::desktop::WindowsRead::gui_control_pos(self, control_hwnd);
        }
        Err(
            "the bus of the accessibility names external controls by ClassNN or text, not by a \
             Win32 control handle: use X11 or the script's own Gui window."
                .to_string(),
        )
    }
    fn control_checked_hwnd(&mut self, control_hwnd: u64) -> Result<i64, String> {
        if self.gui.is_some() && control_hwnd > 0 {
            return ahk::desktop::Screen::gui_checked(self, control_hwnd, None);
        }
        Err(
            "the bus of the accessibility does not expose a Win32 HWND check state on this \
             session."
                .to_string(),
        )
    }
    fn control_choice_hwnd(&mut self, control_hwnd: u64) -> Result<(i64, String), String> {
        if self.gui.is_some() && control_hwnd > 0 {
            let idx = ahk::desktop::WindowsRead::gui_control_choice(self, control_hwnd)?;
            let text = ahk::desktop::WindowsRead::gui_control_items(self, control_hwnd)
                .ok()
                .and_then(|items| {
                    idx.checked_sub(1)
                        .and_then(|pos| usize::try_from(pos).ok())
                        .and_then(|pos| items.get(pos).cloned())
                })
                .unwrap_or_default();
            return Ok((idx, text));
        }
        Err(
            "the bus of the accessibility does not expose a Win32 HWND selection on this session."
                .to_string(),
        )
    }
    fn control_find_string_hwnd(
        &mut self,
        control_hwnd: u64,
        needle: &str,
    ) -> Result<i64, String> {
        if self.gui.is_some() && control_hwnd > 0 {
            return ahk::desktop::WindowsRead::gui_combo_find(self, control_hwnd, needle);
        }
        Err(
            "the bus of the accessibility does not search external control items by Win32 HWND \
             on this session."
                .to_string(),
        )
    }
    fn always_on_top(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<Option<bool>, String> {
        if self.is_own_gui_window(window) {
            return Ok(Some(self.gui_always_on_top));
        }
        self.notes.push(
            "the compositor of this session does not publish the state of a window above the \
             others: it is not known."
                .to_string(),
        );
        Ok(None)
    }
}


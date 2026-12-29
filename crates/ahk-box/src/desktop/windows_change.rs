//! `WindowsChange` implementation for `LabDesktop`.

use super::*;

impl ahk::desktop::WindowsChange for LabDesktop {
    /// The `#WindowClassMain` and the `#WindowClassGui` of the AHK_H: the
    /// windows of the box are made by the helper of the session, and the
    /// tree does not name their class.
    fn set_the_class_of_the_windows(
        &mut self,
        _main: Option<&str>,
        _gui: Option<&str>,
    ) -> Result<(), String> {
        Err("this desktop does not name the class of the windows of the script".to_string())
    }

    fn menu_create(&mut self) -> Result<u64, String> {
        let id = self.next_menu;
        self.next_menu += 1;
        self.menus.push(LabMenu {
            id,
            items: Vec::new(),
            default: String::new(),
            color: String::new(),
            color_single: false,
        });
        Ok(id)
    }
    fn menu_add(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        self.the_menu_mut(menu)?.items.push(LabMenuItem {
            name: name.to_string(),
            callback: callback.to_string(),
            enabled: true,
            checked: false,
            submenu: None,
            icon: None,
        });
        Ok(())
    }
    fn menu_update(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        if !name.is_empty()
            && let Some(pos) = find_lab_menu_item(&m.items, name)
        {
            m.items[pos].callback = callback.to_string();
            m.items[pos].submenu = None;
            return Ok(());
        }
        m.items.push(LabMenuItem {
            name: name.to_string(),
            callback: callback.to_string(),
            enabled: true,
            checked: false,
            submenu: None,
            icon: None,
        });
        Ok(())
    }
    fn menu_delete(&mut self, menu: u64, name: &str) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        let Some(pos) = find_lab_menu_item(&m.items, name) else {
            return Err("Nonexistent menu item.".to_string());
        };
        m.items.remove(pos);
        Ok(())
    }
    fn menu_delete_the_menu(&mut self, menu: u64) -> Result<(), String> {
        let Some(pos) = self.menus.iter().position(|m| m.id == menu) else {
            return Err(format!("the menu {menu} is not there"));
        };
        self.menus.remove(pos);
        // Remove any menu items in other menus that used this menu as a submenu.
        for other in &mut self.menus {
            other.items.retain(|item| item.submenu != Some(menu));
        }
        if self.tray_menu == Some(menu) {
            self.tray_menu = None;
        }
        Ok(())
    }
    fn menu_release(&mut self, menu: u64) -> Result<(), String> {
        let _ = self.menu_delete_the_menu(menu);
        Ok(())
    }
    fn menu_delete_all(&mut self, menu: u64) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        m.items.clear();
        m.default.clear();
        Ok(())
    }
    fn menu_insert(
        &mut self,
        menu: u64,
        name: &str,
        callback: &str,
        above: &str,
    ) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        let item = LabMenuItem {
            name: name.to_string(),
            callback: callback.to_string(),
            enabled: true,
            checked: false,
            submenu: None,
            icon: None,
        };
        if above.is_empty() {
            m.items.push(item);
            return Ok(());
        }
        let Some(pos) = find_lab_menu_item(&m.items, above) else {
            return Err("Nonexistent menu item.".to_string());
        };
        m.items.insert(pos, item);
        Ok(())
    }
    fn menu_set_submenu(
        &mut self,
        menu: u64,
        item: &str,
        submenu: u64,
    ) -> Result<(), String> {
        if !self.menus.iter().any(|m| m.id == submenu) {
            return Err(format!("the menu {submenu} is not there"));
        }
        let m = self.the_menu_mut(menu)?;
        let Some(pos) = find_lab_menu_item(&m.items, item) else {
            return Err(format!("the menu item {item:?} is not there"));
        };
        m.items[pos].submenu = Some(submenu);
        Ok(())
    }
    fn menu_set_icon(
        &mut self,
        menu: u64,
        item: &str,
        icon: &str,
        number: i64,
    ) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        let Some(pos) = find_lab_menu_item(&m.items, item) else {
            return Err(format!("the menu item {item:?} is not there"));
        };
        if icon.trim().is_empty() {
            m.items[pos].icon = None;
        } else {
            m.items[pos].icon = Some((icon.to_string(), number));
        }
        Ok(())
    }
    fn the_menu_of_the_tray_of_the_script(&mut self, menu: u64) -> Result<(), String> {
        let _ = self.the_menu_mut(menu)?;
        self.tray_menu = Some(menu);
        Ok(())
    }
    fn menu_show_at(&mut self, menu: u64, _x: i32, _y: i32) -> Result<Option<String>, String> {
        let _ = self.the_menu_mut(menu)?;
        if self.gui.is_some() {
            self.menu_attach(menu)?;
            if let Ok(events) = ahk::desktop::WindowsRead::gui_events(self) {
                for event in events {
                    if let Some(cb) = event.strip_prefix("menu:")
                        && !cb.is_empty() {
                            return Ok(Some(cb.to_string()));
                        }
                }
            }
        }
        Ok(None)
    }
    fn menu_rename(&mut self, menu: u64, name: &str, new: &str) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        if let Some(pos) = find_lab_menu_item(&m.items, name) {
            m.items[pos].name = new.to_string();
        }
        Ok(())
    }
    fn menu_enable(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        if let Some(pos) = find_lab_menu_item(&m.items, name) {
            m.items[pos].enabled = on;
        }
        Ok(())
    }
    fn menu_check(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        if let Some(pos) = find_lab_menu_item(&m.items, name) {
            m.items[pos].checked = on;
        }
        Ok(())
    }
    fn menu_set_default(&mut self, menu: u64, name: &str) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        m.default = name.to_string();
        Ok(())
    }
    fn menu_set_color(&mut self, menu: u64, color: &str, single: bool) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        m.color = color.to_string();
        m.color_single = single;
        Ok(())
    }
    fn menu_show(&mut self, menu: u64) -> Result<Option<String>, String> {
        self.menu_attach(menu)?;
        if let Ok(events) = ahk::desktop::WindowsRead::gui_events(self) {
            for event in events {
                if let Some(cb) = event.strip_prefix("menu:")
                    && !cb.is_empty() {
                        return Ok(Some(cb.to_string()));
                    }
            }
        }
        Ok(None)
    }
    fn menu_show_wait(&mut self, menu: u64, wait: bool) -> Result<Option<String>, String> {
        if wait {
            return self.menu_show(menu);
        }
        // v2.1 modeless menu: popup without blocking the script thread.
        let items = self
            .the_menu_mut(menu)?
            .items
            .iter()
            .map(|item| {
                format!(
                    "[{},{},{},{}]",
                    quoted(&item.name),
                    item.checked,
                    item.enabled,
                    quoted(&item.callback)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        if self.gui.is_some() {
            let command = format!("{{\"op\": \"menu-popup\", \"items\": [{items}], \"wait\": false}}");
            let _ = self.the_gui_says(&command);
        }
        Ok(None)
    }
    fn gui_set_cue(&mut self, _handle: u64, control: &str, cue: &str) -> Result<(), String> {
        let key = control.to_lowercase();
        if let Some(entry) = self.gui_cues.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = cue.to_string();
        } else {
            self.gui_cues.push((key, cue.to_string()));
        }
        if self.gui.is_some() {
            let command = format!(
                "{{\"op\": \"set-cue\", \"control\": {}, \"text\": {}}}",
                quoted(control),
                quoted(cue)
            );
            let _ = self.the_gui_says(&command);
        }
        Ok(())
    }
    fn gui_on_message(
        &mut self,
        handle: u64,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        let target = format!("gui:{handle}");
        self.gui_message_handlers
            .retain(|(t, m, _)| !(t == &target && *m == message));
        if on && !callback.is_empty() {
            self.gui_message_handlers
                .push((target.clone(), message, callback.to_string()));
        }
        if self.gui.is_some() {
            let command = format!(
                "{{\"op\": \"on-message\", \"target\": {}, \"message\": {}, \"callback\": {}, \"on\": {}}}",
                quoted(&target),
                message,
                quoted(callback),
                if on { "true" } else { "false" }
            );
            let _ = self.the_gui_says(&command);
        }
        Ok(())
    }
    fn gui_control_on_message(
        &mut self,
        control: &str,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        let target = control.to_lowercase();
        self.gui_message_handlers
            .retain(|(t, m, _)| !(t == &target && *m == message));
        if on && !callback.is_empty() {
            self.gui_message_handlers
                .push((target.clone(), message, callback.to_string()));
        }
        if self.gui.is_some() {
            let command = format!(
                "{{\"op\": \"on-message\", \"target\": {}, \"message\": {}, \"callback\": {}, \"on\": {}}}",
                quoted(&target),
                message,
                quoted(callback),
                if on { "true" } else { "false" }
            );
            let _ = self.the_gui_says(&command);
        }
        Ok(())
    }
    fn menu_attach(&mut self, menu: u64) -> Result<(), String> {
        let items = self
            .the_menu_mut(menu)?
            .items
            .iter()
            .map(|item| {
                format!(
                    "[{},{},{},{}]",
                    quoted(&item.name),
                    item.checked,
                    item.enabled,
                    quoted(&item.callback)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        self.gui_menu_bar(&format!("[{items}]"))
    }
    // ---- control_set_text
    fn control_set_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        crate::atspi::control_set_text(&address, title, control, text)
    }
    // ---- control_click
    fn control_click(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        crate::atspi::control_click(&address, title, control)
    }
    // ---- control_focus
    fn control_focus(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        crate::atspi::control_focus(&address, title, control)
    }
    fn control_choose_index(
        &mut self,
        control: &str,
        title: &str,
        index: i64,
    ) -> Result<bool, String> {
        if index <= 0 {
            return Ok(false);
        }
        let Ok(address) = crate::atspi::address() else {
            return Ok(false);
        };
        match crate::atspi::control_select_child(&address, title, control, (index - 1) as i32)? {
            ahk::desktop::ControlEdit::Done => Ok(true),
            _ => Ok(false),
        }
    }
    // ---- control_send_text
    fn control_send_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        if self.gui_is_open() && self.gui_title_is(title) {
            return self.own_control_send_text(control, text);
        }
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        // The focus first, through the accessibility layer, and then the keys
        // through the keyboard of our own: the two capabilities together.
        match crate::atspi::control_focus(&address, title, control)? {
            ahk::desktop::ControlEdit::Done => {}
            other => return Ok(other),
        }
        ahk::desktop::Keyboard::type_text(self, text)?;
        Ok(ahk::desktop::ControlEdit::Done)
    }
    // ---- activate_window
    /// Bring a window of the session to the front: first try Wayland
    /// compositor IPC (Hyprland, Sway, KDE KWin), then fall back to AT-SPI2.
    fn activate_window(&mut self, window: &ahk::desktop::WindowInfo) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        if let Some(outcome) = crate::wayland::compositor::activate_window(window) {
            return outcome;
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine brings a window to the front
            // with the action of raising it.
            crate::macos::accessibility::the_window_is_raised(window.pid, &window.title)
        }
        #[cfg(not(target_os = "macos"))]
        {
            box_tools_are_near()?;
            let address = crate::atspi::address()?;
            crate::atspi::activate(&address, &window.title)
        }
    }
    // ---- gui_open
    fn gui_open(&mut self, title: &str) -> Result<u64, String> {
        if !ahk::dialogs::the_gui_is_headless() {
            box_tools_are_near()?;
        }
        // One window at a time. The helper replaces the window it holds when it
        // is told to make another, so a second one would silently take the place
        // of the first -- and a script that made two `Gui`s would find one
        // window with no word about it. It fails with the reason instead, which
        // is the rule of this tree; a window that was taken away frees the place
        // again, so `Destroy` and then a new `Gui` works.
        if self.gui.is_some() {
            return Err(
                "this desktop makes one window at a time, and a window of the script is \
                 already there."
                    .to_string(),
            );
        }
        if ahk::dialogs::the_gui_is_headless() {
            self.gui = Some(crate::gui::TheWindow::open_headless());
        } else {
            let helper = the_helper_of_the_window()?;
            self.gui = Some(crate::gui::TheWindow::open(&helper)?);
        }
        let window = self
            .gui
            .as_mut()
            .ok_or("the helper of the window did not start")?;
        let answer = window.send(&format!(
            "{{\"op\": \"window\", \"title\": {}}}",
            quoted(title)
        ))?;
        if !answer.contains("\"ok\": true") {
            return Err(format!("the window of the script was not made: {answer}"));
        }
        // The events of that window go where `gui_events` will look for them.
        let watch = format!(
            "{{\"op\": \"watch\", \"path\": {}}}",
            quoted(&the_events_of_the_window().to_string_lossy())
        );
        let window = self
            .gui
            .as_mut()
            .ok_or("the helper of the window did not start")?;
        let _ = window.send(&watch);
        Ok(1)
    }
    // ---- gui_use
    fn gui_use(&mut self, handle: u64) -> Result<(), String> {
        if handle == 1 && self.gui.is_some() {
            Ok(())
        } else {
            Err("there is no window of the script".to_string())
        }
    }
    // ---- gui_add
    fn gui_add(&mut self, _handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        let window = self
            .gui
            .as_mut()
            .ok_or("there is no window of the script")?;
        let answer = window.send(&format!(
            "{{\"op\": \"add\", \"kind\": {}, \"text\": {}}}",
            quoted(kind),
            quoted(text)
        ))?;
        let id = the_number_in(&answer, "\"id\": ")
            .ok_or_else(|| format!("the control was not added: {answer}"))?;
        let classnn = the_text_in(&answer, "\"classnn\": ")
            .ok_or_else(|| format!("the control was not added: {answer}"))?;
        Ok((id as u64, classnn))
    }
    // ---- gui_add_with_options
    fn gui_add_with_options(
        &mut self,
        handle: u64,
        kind: &str,
        name: &str,
        text: &str,
        style: ahk::desktop::TheStyleOfTheV1,
        place: ahk::desktop::ThePlaceOfTheV1,
    ) -> Result<(u64, String), String> {
        self.gui_use(handle)?;
        let multi = kind.eq_ignore_ascii_case("listbox")
            && (style.add & (0x0008 | 0x0800)) != 0
            && (style.remove & (0x0008 | 0x0800)) == 0;
        let check3 = kind.eq_ignore_ascii_case("checkbox")
            && ((style.add & 0x0006) == 0x0006 || (style.add & 0x0005) == 0x0005);
        let group = (style.add & 0x0002_0000) != 0;
        let disabled = (style.add & 0x0800_0000) != 0;
        let hidden = (style.remove & 0x1000_0000) != 0;
        let readonly = kind.eq_ignore_ascii_case("edit") && (style.add & 0x0800) != 0;
        let password = kind.eq_ignore_ascii_case("edit") && (style.add & 0x0020) != 0;
        let checked_json = match style.checked {
            Some(2) if kind.eq_ignore_ascii_case("checkbox") => "-1".to_string(),
            Some(v) => v.to_string(),
            None => "null".to_string(),
        };
        let choose_json = match style.choose {
            Some(c) => c.to_string(),
            None => "null".to_string(),
        };
        let w_json = match place.width {
            Some(ahk::desktop::TheSize::Absolute(w)) => w.to_string(),
            _ => "null".to_string(),
        };
        let h_json = match place.height {
            Some(ahk::desktop::TheSize::Absolute(h)) => h.to_string(),
            _ => "null".to_string(),
        };
        // `classes/gui.rs` follows `gui_add_with_options("ListView", ...)` with
        // explicit `gui_list_insert_col` calls for each column in the array.
        let send_text = if kind.eq_ignore_ascii_case("listview") {
            ""
        } else {
            text
        };
        let answer = self.the_gui_says(&format!(
            "{{\"op\": \"add\", \"kind\": {}, \"text\": {}, \"name\": {}, \
             \"from_options\": true, \"multi\": {}, \"check3\": {}, \"group\": {}, \
             \"disabled\": {}, \"hidden\": {}, \"readonly\": {}, \"password\": {}, \
             \"checked\": {}, \"choose\": {}, \"w\": {}, \"h\": {}}}",
            quoted(kind),
            quoted(send_text),
            quoted(name),
            multi,
            check3,
            group,
            disabled,
            hidden,
            readonly,
            password,
            checked_json,
            choose_json,
            w_json,
            h_json
        ))?;
        let id = the_number_in(&answer, "\"id\": ")
            .ok_or_else(|| format!("the control was not added: {answer}"))?;
        let classnn = the_text_in(&answer, "\"classnn\": ")
            .ok_or_else(|| format!("the control was not added: {answer}"))?;
        Ok((id as u64, classnn))
    }
    // ---- gui_combo_add
    fn gui_combo_add(&mut self, number: u64, text: &str) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-add\", \"id\": {}, \"text\": {}}}",
            number,
            quoted(text)
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the item was not added: {said}"))
        }
    }
    // ---- gui_combo_select
    fn gui_combo_select(
        &mut self,
        number: u64,
        wanted: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-select\", \"id\": {}, \"wanted\": {}, \"by_text\": {}}}",
            number,
            quoted(wanted),
            by_text
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the item was not chosen: {said}"))
    }
    // ---- gui_control_select
    fn gui_control_select(&mut self, number: u64, index: i64) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"control-select\", \"id\": {}, \"index\": {}}}",
            number, index
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the item was not chosen: {said}"))
        }
    }

    // ---- gui_combo_delete
    fn gui_combo_delete(&mut self, number: u64, index: &str) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-delete\", \"id\": {}, \"wanted\": {}}}",
            number,
            quoted(index)
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the item was not removed: {said}"))
        }
    }
    // ---- gui_combo_dropdown
    fn gui_combo_dropdown(&mut self, number: u64, show: bool) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-dropdown\", \"id\": {}, \"show\": {}}}",
            number, show
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the pop-up was not changed: {said}"))
        }
    }
    // ---- gui_list_add
    fn gui_list_add(&mut self, number: u64, cells: &[String]) -> Result<i64, String> {
        self.gui_list_add_with_options(number, "", cells)
    }
    fn gui_list_add_with_options(
        &mut self,
        number: u64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let list = cells
            .iter()
            .map(|cell| quoted(cell))
            .collect::<Vec<_>>()
            .join(", ");
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-add\", \"id\": {}, \"options\": {}, \"cells\": [{}]}}",
            number,
            quoted(options),
            list
        ))?;
        the_number_in(&said, "\"value\": ").ok_or_else(|| format!("the row was not added: {said}"))
    }
    fn gui_list_insert(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let list = cells
            .iter()
            .map(|cell| quoted(cell))
            .collect::<Vec<_>>()
            .join(", ");
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-insert\", \"id\": {}, \"row\": {}, \"options\": {}, \"cells\": [{}]}}",
            number,
            row,
            quoted(options),
            list
        ))?;
        the_number_in(&said, "\"value\": ").ok_or_else(|| format!("the row was not inserted: {said}"))
    }
    fn gui_status_text_part(
        &mut self,
        number: u64,
        text: &str,
        part: i64,
        _style: i64,
    ) -> Result<(), String> {
        if part == 1 {
            self.gui_value(number, Some(text)).map(|_| ())
        } else {
            Ok(())
        }
    }
    fn gui_status_parts(&mut self, number: u64, _widths: &[i32]) -> Result<i64, String> {
        Ok(number as i64)
    }
    fn gui_status_icon(
        &mut self,
        _number: u64,
        filename: &str,
        _icon_number: i64,
        _part: i64,
    ) -> Result<i64, String> {
        if filename.trim().is_empty() || !std::path::Path::new(filename).exists() {
            Err("Can't load icon.".to_string())
        } else {
            Ok(1)
        }
    }
    // ---- gui_list_modify
    fn gui_list_modify(&mut self, number: u64, row: i64, cells: &[String]) -> Result<i64, String> {
        let list = cells
            .iter()
            .map(|cell| quoted(cell))
            .collect::<Vec<_>>()
            .join(", ");
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-modify\", \"id\": {}, \"row\": {}, \"cells\": [{}]}}",
            number, row, list
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the row was not changed: {said}"))
    }
    fn gui_list_modify_with_options(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let list = cells
            .iter()
            .map(|cell| quoted(cell))
            .collect::<Vec<_>>()
            .join(", ");
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-modify\", \"id\": {}, \"row\": {}, \"options\": {}, \"cells\": [{}]}}",
            number,
            row,
            quoted(options),
            list
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the row was not changed: {said}"))
    }
    // ---- gui_tree_add
    fn gui_tree_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-add\", \"id\": {}, \"text\": {}, \"parent\": {}, \"options\": {}}}",
            number,
            quoted(text),
            parent,
            quoted(options)
        ))?;
        the_number_in(&said, "\"value\": ").ok_or_else(|| format!("the item was not added: {said}"))
    }
    // ---- gui_tree_modify
    fn gui_tree_modify(&mut self, number: u64, item: i64, options: &str) -> Result<i64, String> {
        self.gui_tree_modify_text(number, item, options, None)
    }
    fn gui_tree_modify_text(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<i64, String> {
        let text_json = match text {
            Some(t) => quoted(t),
            None => "null".to_string(),
        };
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-modify\", \"id\": {}, \"item\": {}, \"options\": {}, \"text\": {}}}",
            number,
            item,
            quoted(options),
            text_json
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the item was not changed: {said}"))
    }
    // ---- gui_tree_delete
    fn gui_tree_delete(&mut self, number: u64, item: i64) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-delete\", \"id\": {}, \"item\": {}}}",
            number, item
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the item was not deleted: {said}"))
    }
    // ---- gui_second_value
    fn gui_second_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        let command = match setting {
            Some(text) => format!(
                "{{\"op\": \"second-value\", \"id\": {}, \"text\": {}}}",
                number,
                quoted(text)
            ),
            None => format!("{{\"op\": \"second-value\", \"id\": {}}}", number),
        };
        let said = self.the_gui_says(&command)?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_menu_bar
    fn gui_menu_bar(&mut self, json: &str) -> Result<(), String> {
        let said = self.the_gui_says(&format!("{{\"op\": \"menu-bar\", \"items\": {}}}", json))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the menu bar was not shown: {said}"))
        }
    }
    // ---- gui_show
    fn gui_show(&mut self, _handle: u64) -> Result<(), String> {
        self.the_gui_says("{\"op\": \"show\"}").map(|_| ())
    }
    fn gui_window_is_shown(
        &mut self,
        handle: u64,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        hide: bool,
        mode: &str,
        centered: (bool, bool),
    ) -> Result<(), String> {
        self.gui_use(handle)?;
        let opt = |v: Option<i64>| match v {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        };
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"show-opts\", \"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}, \"hide\": {}, \"mode\": {}, \"centered\": [{}, {}]}}",
            opt(x),
            opt(y),
            opt(width),
            opt(height),
            hide,
            quoted(mode),
            centered.0,
            centered.1
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the window of the script was not shown: {said}"))
        }
    }
    // ---- gui_font
    fn gui_font(&mut self, _handle: u64, options: &str, name: &str) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"font\", \"options\": {}, \"name\": {}}}",
            quoted(options),
            quoted(name),
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the font of the window was not set: {said}"))
        }
    }
    fn gui_control_font(
        &mut self,
        handle: u64,
        number: u64,
        options: &str,
        name: &str,
    ) -> Result<(), String> {
        self.gui_use(handle)?;
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"control-font\", \"id\": {}, \"options\": {}, \"name\": {}}}",
            number,
            quoted(options),
            quoted(name),
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the font of the control was not set: {said}"))
        }
    }
    fn gui_back_color(&mut self, handle: u64, color: &str) -> Result<(), String> {
        self.gui_use(handle)?;
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"back-color\", \"color\": {}}}",
            quoted(color),
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the background colour of the window was not set: {said}"))
        }
    }
    fn dbg_gui_snapshot(&mut self) -> Vec<ahk::desktop::DebugGuiWindowInfo> {
        if self.gui.is_none() {
            return Vec::new();
        }
        let Ok(said) = self.the_gui_says("{\"op\": \"snapshot\"}") else {
            return Vec::new();
        };
        let Ok(parsed) = ahk::json::read(&said) else {
            return Vec::new();
        };
        let title = parsed.field_text("title").unwrap_or("").to_string();
        let visible = parsed
            .get("visible")
            .and_then(ahk::json::Read::as_bool)
            .unwrap_or(false);
        let rect_arr = parsed
            .get("rect")
            .map(ahk::json::Read::array)
            .unwrap_or(&[]);
        let rect = (
            rect_arr.first().and_then(ahk::json::Read::as_i64).unwrap_or(0) as i32,
            rect_arr.get(1).and_then(ahk::json::Read::as_i64).unwrap_or(0) as i32,
            rect_arr.get(2).and_then(ahk::json::Read::as_i64).unwrap_or(0) as i32,
            rect_arr.get(3).and_then(ahk::json::Read::as_i64).unwrap_or(0) as i32,
        );
        let controls = parsed
            .get("controls")
            .map(ahk::json::Read::array)
            .unwrap_or(&[])
            .iter()
            .map(|c| ahk::desktop::DebugGuiControlInfo {
                hwnd: c.get("id").and_then(ahk::json::Read::as_i64).unwrap_or(0) as u64,
                kind: c.field_text("kind").unwrap_or("").to_string(),
                class_name: c.field_text("classnn").unwrap_or("").to_string(),
                name: c.field_text("classnn").unwrap_or("").to_string(),
                text: c.field_text("text").unwrap_or("").to_string(),
            })
            .collect();
        vec![ahk::desktop::DebugGuiWindowInfo {
            hwnd: 1,
            name: String::new(),
            title,
            class_name: "AutoHotkeyGUI".to_string(),
            visible,
            shown_in_memory: false,
            rect,
            controls,
        }]
    }
    fn dbg_gui_set_visible(&mut self, hwnd: Option<u64>, show: bool) -> Vec<u64> {
        if self.gui.is_none() || hwnd.is_some_and(|h| h != 1) {
            return Vec::new();
        }
        let ok = if show {
            self.gui_show(1).is_ok()
        } else {
            self.gui_hide().is_ok()
        };
        if ok { vec![1] } else { Vec::new() }
    }
    // ---- gui_destroy
    fn gui_destroy(&mut self, _handle: u64) -> Result<(), String> {
        self.the_gui_says("{\"op\": \"destroy\"}").map(|_| ())?;
        // The helper goes with the window: it has nothing left to hold, and
        // letting it go frees the one place a window of the script can have.
        self.gui = None;
        Ok(())
    }
    // ---- gui_value
    fn gui_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        let command = match setting {
            Some(text) => format!(
                "{{\"op\": \"value\", \"id\": {}, \"text\": {}}}",
                number,
                quoted(text)
            ),
            None => format!("{{\"op\": \"value\", \"id\": {}}}", number),
        };
        let answer = self.the_gui_says(&command)?;
        the_text_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no value: {answer}"))
    }
    // ---- gui_flag
    fn gui_flag(&mut self, number: u64, name: &str, setting: Option<bool>) -> Result<i64, String> {
        let command = match setting {
            Some(on) => format!(
                "{{\"op\": \"flag\", \"id\": {}, \"name\": {}, \"on\": {}}}",
                number,
                quoted(name),
                if on { "true" } else { "false" }
            ),
            None => format!(
                "{{\"op\": \"flag\", \"id\": {}, \"name\": {}}}",
                number,
                quoted(name)
            ),
        };
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no flag: {answer}"))
    }
    // ---- gui_control_state
    fn gui_control_state(&mut self, classnn: &str, what: &str, on: bool) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"state\", \"classnn\": {}, \"what\": {}, \"on\": {}}}",
            quoted(classnn),
            quoted(what),
            if on { "true" } else { "false" }
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the state of the control was not set: {answer}"))
        }
    }
    // ---- gui_visibility
    fn gui_visibility(&mut self, classnn: &str, on: bool) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"visibility\", \"classnn\": {}, \"on\": {}}}",
            quoted(classnn),
            if on { "true" } else { "false" }
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the control was not shown or hidden: {answer}"))
        }
    }
    // ---- gui_option
    fn gui_option(&mut self, name: &str, on: bool) -> Result<(), String> {
        if name.eq_ignore_ascii_case("dpiresize") {
            self.gui_dpi_resize = on;
        }
        let command = format!(
            "{{\"op\": \"option\", \"name\": {}, \"on\": {}}}",
            quoted(name),
            if on { "true" } else { "false" }
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!(
                "the option {name} of the window was not set: {answer}"
            ))
        }
    }
    // ---- gui_hide
    fn gui_hide(&mut self) -> Result<(), String> {
        let answer = self.the_gui_says("{\"op\": \"hide\"}")?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the window of the script was not hidden: {answer}"))
        }
    }
    // ---- gui_focus
    fn gui_focus(&mut self, number: u64) -> Result<(), String> {
        let command = format!("{{\"op\": \"focus\", \"id\": {}}}", number);
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the focus did not move to the control: {answer}"))
        }
    }
    // ---- gui_size
    fn gui_size(&mut self, number: u64, width: i64, height: i64) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"size\", \"id\": {}, \"w\": {}, \"h\": {}}}",
            number, width, height
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the control of the script was not sized: {answer}"))
        }
    }
    // ---- gui_title
    fn gui_title(&mut self, _handle: u64, setting: Option<&str>) -> Result<String, String> {
        let command = match setting {
            Some(title) => format!("{{\"op\": \"title\", \"set\": {}}}", quoted(title)),
            None => "{\"op\": \"title\"}".to_string(),
        };
        let answer = self.the_gui_says(&command)?;
        the_text_in(&answer, "\"title\": ")
            .ok_or_else(|| format!("the window of the script gave no title: {answer}"))
    }
    // ---- gui_place
    fn gui_place(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
    ) -> Result<(), String> {
        let opt = |v: Option<i64>| match v {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        };
        let command = format!(
            "{{\"op\": \"window-move\", \"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}}}",
            opt(x),
            opt(y),
            opt(width),
            opt(height)
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the window of the script was not placed: {answer}"))
        }
    }
    fn v1_gui_open(&mut self, name: &str, title: &str) -> Result<String, String> {
        self.v1_gui.open(name, title)
    }
    fn v1_gui_add(
        &mut self,
        window: &str,
        kind: &str,
        variable: &str,
        text: &str,
        style: ahk::desktop::TheStyleOfTheV1,
    ) -> Result<(u64, String), String> {
        self.v1_gui.add(window, kind, variable, text, style)
    }
    fn v1_gui_place(
        &mut self,
        window: &str,
        number: u64,
        place: ahk::desktop::ThePlaceOfTheV1,
    ) -> Result<(), String> {
        self.v1_gui.place(window, number, place)
    }
    fn v1_gui_window_place(
        &mut self,
        window: &str,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        centered_x: bool,
        centered_y: bool,
    ) -> Result<(), String> {
        let screen = self.screen;
        self.v1_gui
            .window_place(window, x, y, width, height, centered_x, centered_y, screen)
    }
    fn v1_gui_value(
        &mut self,
        window: &str,
        number: u64,
        setting: Option<&str>,
    ) -> Result<String, String> {
        self.v1_gui.value(window, number, setting)
    }
    fn v1_gui_flag(
        &mut self,
        window: &str,
        number: u64,
        what: &str,
        setting: Option<bool>,
    ) -> Result<i64, String> {
        self.v1_gui.flag(window, number, what, setting)
    }
    fn v1_gui_visible(&mut self, window: &str, number: u64, on: bool) -> Result<(), String> {
        self.v1_gui.set_visible(window, number, on)
    }
    fn v1_gui_focus(&mut self, window: &str, number: u64) -> Result<(), String> {
        self.v1_gui.focus(window, number)
    }
    fn v1_gui_show(&mut self, window: &str, title: &str) -> Result<(), String> {
        let helper = the_helper_of_the_window().ok();
        self.v1_gui.show(window, title, true, helper.as_deref())
    }
    fn v1_gui_show_without_activating(&mut self, window: &str, title: &str) -> Result<(), String> {
        let helper = the_helper_of_the_window().ok();
        self.v1_gui.show(window, title, false, helper.as_deref())
    }
    fn v1_gui_auto_size(&mut self, window: &str) -> Result<(), String> {
        self.v1_gui.auto_size(window)
    }
    fn v1_gui_hide(&mut self, window: &str) -> Result<(), String> {
        self.v1_gui.hide(window)
    }
    fn v1_gui_destroy(&mut self, window: &str) -> Result<(), String> {
        self.v1_gui.destroy(window)
    }
    fn v1_gui_title(&mut self, window: &str, setting: Option<&str>) -> Result<String, String> {
        self.v1_gui.title(window, setting)
    }
    fn v1_gui_option(
        &mut self,
        window: &str,
        name: &str,
        value: Option<&str>,
        on: bool,
    ) -> Result<(), String> {
        self.v1_gui.option(window, name, value, on)
    }
    fn v1_gui_style(
        &mut self,
        window: &str,
        extended: bool,
        style: u32,
        on: bool,
    ) -> Result<(), String> {
        self.v1_gui.style(window, extended, style, on)
    }
    fn v1_gui_owner(
        &mut self,
        window: &str,
        owner: Option<&str>,
        parent: bool,
    ) -> Result<(), String> {
        self.v1_gui.owner(window, owner, parent)
    }
    fn v1_gui_choose(
        &mut self,
        window: &str,
        number: u64,
        value: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        self.v1_gui.choose(window, number, value, by_text)
    }
    fn v1_gui_tab(&mut self, window: &str, tab: i64) -> Result<(), String> {
        self.v1_gui.tab(window, tab)
    }
    fn v1_gui_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        self.v1_gui.color(window, color)
    }
    fn v1_gui_control_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        self.v1_gui.control_color(window, color)
    }
    fn v1_gui_margin(&mut self, window: &str, x: i64, y: i64) -> Result<(), String> {
        self.v1_gui.margin(window, x, y)
    }
    fn v1_gui_font(&mut self, window: &str, options: &str, name: &str) -> Result<(), String> {
        self.v1_gui.font(window, options, name)
    }
    fn v1_gui_control_font(&mut self, window: &str, number: u64) -> Result<(), String> {
        self.v1_gui.control_font(window, number)
    }
    fn v1_gui_menu_bar(
        &mut self,
        window: &str,
        name: &str,
        json: &str,
        _menu: u64,
    ) -> Result<(), String> {
        self.v1_gui.menu_bar(window, name, json)
    }
    fn v1_gui_menu_bar_is_updated(
        &mut self,
        name: &str,
        json: &str,
        _menu: u64,
    ) -> Result<(), String> {
        self.v1_gui.menu_bar_updated(name, json)
    }
    fn v1_gui_use_window(&mut self, window: &str) -> Result<(), String> {
        self.v1_gui.use_window(window);
        Ok(())
    }
    fn v1_lv_add(&mut self, number: u64, options: &str, cells: &[String]) -> Result<i64, String> {
        self.v1_gui.lv_add(number, options, cells)
    }
    fn v1_lv_insert(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        self.v1_gui.lv_insert(number, row, options, cells)
    }
    fn v1_lv_insertcol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: &str,
    ) -> Result<i64, String> {
        self.v1_gui.lv_insertcol(number, col, options, title)
    }
    fn v1_lv_deletecol(&mut self, number: u64, col: i64) -> Result<bool, String> {
        self.v1_gui.lv_deletecol(number, col)
    }
    fn v1_lv_delete(&mut self, number: u64, row: i64) -> Result<bool, String> {
        self.v1_gui.lv_delete(number, row)
    }
    fn v1_lv_modify(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<bool, String> {
        self.v1_gui.lv_modify(number, row, options, cells)
    }
    fn v1_lv_modifycol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Result<bool, String> {
        self.v1_gui.lv_modifycol(number, col, options, title)
    }
    fn v1_lv_setimagelist(&mut self, number: u64, list: i64, large: bool) -> Result<i64, String> {
        self.v1_gui.lv_setimagelist(number, list, large)
    }
    fn v1_sb_set_text(
        &mut self,
        window: &str,
        number: u64,
        text: &str,
        part: i64,
        style: i64,
    ) -> Result<bool, String> {
        self.v1_gui.sb_set_text(window, number, text, part, style)
    }
    fn v1_sb_set_parts(
        &mut self,
        window: &str,
        number: u64,
        widths: &[i32],
    ) -> Result<i64, String> {
        self.v1_gui.sb_set_parts(window, number, widths)
    }
    fn v1_il_create(&mut self, initial: i32, grow: i32, large: bool) -> Result<i64, String> {
        Ok(self.v1_gui.il_create(initial, grow, large))
    }
    fn v1_il_add(&mut self, list: i64, source: &str, icon_number: i64) -> Result<i64, String> {
        Ok(self.v1_gui.il_add(list, source, icon_number))
    }
    fn v1_il_destroy(&mut self, list: i64) -> Result<bool, String> {
        Ok(self.v1_gui.il_destroy(list))
    }
    fn v1_tv_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        self.v1_gui.tv_add(number, text, parent, options)
    }
    fn v1_tv_delete(&mut self, number: u64, item: i64) -> Result<bool, String> {
        self.v1_gui.tv_delete(number, item)
    }
    fn v1_tv_modify(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<bool, String> {
        self.v1_gui.tv_modify(number, item, options, text)
    }
    fn control_set_style(
        &mut self,
        control: &str,
        title: &str,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        if self.title_names_own_gui(title) {
            let number = self.own_control_number(control)?;
            return self.control_set_style_of_hwnd(number, style, extended);
        }
        Err("the style of a control is the number of the bits of a window of Windows, and the \
             compositor of this session draws the controls of the other programs itself: the bus \
             of the accessibility reads the role of a node and does not write the style of it."
            .to_string())
    }
    fn control_set_style_of_hwnd(
        &mut self,
        control: i64,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        if self.gui.is_some() && control > 0 {
            if !extended {
                let visible = (style & 0x1000_0000) != 0;
                let disabled = (style & 0x0800_0000) != 0;
                ahk::desktop::WindowsChange::gui_flag(self, control as u64, "visible", Some(visible))?;
                ahk::desktop::WindowsChange::gui_flag(self, control as u64, "enabled", Some(!disabled))?;
            }
            return Ok(());
        }
        Err("the style of a control is the number of the bits of a window of Windows, and the \
             compositor of this session draws the controls of the other programs itself: the bus \
             of the accessibility reads the role of a node and does not write the style of it."
            .to_string())
    }
    fn window_set_style(
        &mut self,
        title: &str,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        if self.title_names_own_gui(title) {
            if extended {
                let topmost = (style & 0x0000_0008) != 0;
                self.gui_always_on_top = topmost;
                let _ = ahk::desktop::WindowsChange::gui_option(self, "alwaysontop", topmost);
            } else {
                let caption = (style & 0x00C0_0000) == 0x00C0_0000;
                let resize = (style & 0x0004_0000) != 0;
                let disabled = (style & 0x0800_0000) != 0;
                self.gui_caption = caption;
                self.gui_resize = resize;
                self.gui_enabled = !disabled;
                let _ = ahk::desktop::WindowsChange::gui_option(self, "caption", caption);
                let _ = ahk::desktop::WindowsChange::gui_option(self, "resize", resize);
                let _ = ahk::desktop::WindowsChange::gui_option(self, "disabled", disabled);
            }
            return Ok(());
        }
        Err("the style of a window is the number of the bits of a window of Windows, and the \
             compositor of this session draws the windows of the other programs itself: no client \
             can change the frame of a window that is not its own."
            .to_string())
    }
    fn window_set_trans_color(&mut self, title: &str, color: &str) -> Result<(), String> {
        if self.title_names_own_gui(title) {
            self.gui_trans_color = if color.eq_ignore_ascii_case("off") {
                String::new()
            } else {
                color.to_string()
            };
            return Ok(());
        }
        Err("the colour key of a window is a thing of Windows: the X11 writes the alpha of the \
             window, and the compositor of this session draws the windows of the other programs \
             itself."
            .to_string())
    }
    fn set_window_alpha(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        alpha: i64,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            ahk::desktop::Screen::gui_opacity(self, Some(alpha))?;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine has no attribute for the
            // alpha of a window: it publishes the alpha of the windows of
            // the program that made them, and not of the others.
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
    // ---- the messages of the machine
    fn watch_a_message(&mut self, number: i64) -> Result<(), String> {
        if !self.watched_messages.contains(&number) {
            self.watched_messages.push(number);
        }
        Ok(())
    }
    fn minimize_all_windows(&mut self, undo: bool) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        if x_display().is_some() {
            let state = if undo { "off" } else { "on" };
            let _ = std::process::Command::new("wmctrl")
                .args(["-k", state])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
        let _ = undo;
        Ok(())
    }
    fn post_a_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<(), String> {
        if window == 1 || window == 0xFFFF {
            self.message_queue.push((message, wparam, lparam));
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_some() && window > 1 {
            return linux_x11_send_client_message(window, message, wparam, lparam);
        }
        #[cfg(target_os = "macos")]
        {
            use crate::macos::tools::{MacWin32Action, macos_win32_message_action};
            let action = macos_win32_message_action(message, wparam).ok_or_else(|| {
                format!(
                    "macOS has no Win32 message queue for message {message:#x} on foreign window {window}"
                )
            })?;
            if action == MacWin32Action::Custom {
                self.message_queue.push((message, wparam, lparam));
                return Ok(());
            }
            let target = crate::macos::windows::the_windows()?
                .into_iter()
                .find(|w| w.id == window)
                .ok_or_else(|| format!("target macOS window {window} was not found"))?;
            match action {
                MacWin32Action::Close => crate::macos::accessibility::the_button_is_pressed(
                    target.pid,
                    &target.title,
                    crate::macos::ffi::AX_CLOSE_BUTTON,
                ),
                MacWin32Action::Quit => {
                    let _ = Command::new("kill")
                        .args(["-TERM", &target.pid.to_string()])
                        .status();
                    Ok(())
                }
                MacWin32Action::Minimize => crate::macos::accessibility::the_button_is_pressed(
                    target.pid,
                    &target.title,
                    crate::macos::ffi::AX_MINIMIZE_BUTTON,
                ),
                MacWin32Action::Maximize => crate::macos::accessibility::the_button_is_pressed(
                    target.pid,
                    &target.title,
                    crate::macos::ffi::AX_ZOOM_BUTTON,
                ),
                MacWin32Action::Restore => {
                    crate::macos::accessibility::the_window_is_restored(target.pid, &target.title)
                }
                MacWin32Action::Activate => {
                    crate::macos::accessibility::the_window_is_raised(target.pid, &target.title)
                }
                MacWin32Action::Char(ch) => {
                    crate::macos::accessibility::the_char_is_posted_to_pid(target.pid, ch)
                }
                MacWin32Action::Custom => Ok(()),
            }
        }
        #[cfg(not(target_os = "macos"))]
        Err("this session of Wayland has no message of a window: the messages of Windows are the \
             ones of the X11 server (the client message), and the bus of the accessibility carries \
             the events of the session and not the messages of a window."
            .to_string())
    }
    fn send_a_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<i64, String> {
        self.post_a_message(window, message, wparam, lparam)?;
        Ok(0)
    }
    // ---- the place of a window
    fn move_window(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            return ahk::desktop::WindowsChange::gui_place(
                self,
                Some(x),
                Some(y),
                Some(width),
                Some(height),
            );
        }
        #[cfg(target_os = "linux")]
        if let Some(outcome) = linux_compositor_move_window(window, x, y, width, height) {
            return outcome;
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine writes the place and the size
            // of the window of another program.
            crate::macos::accessibility::the_window_is_moved(
                window.pid,
                &window.title,
                x,
                y,
                width,
                height,
            )
        }
        #[cfg(not(target_os = "macos"))]
        Err("the compositor of this session owns the geometry of the windows, and a client cannot \
             move the window of another program."
            .to_string())
    }
    fn set_window_title(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        title: &str,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            ahk::desktop::WindowsChange::gui_title(self, 1, Some(title))?;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine writes the title of a window
            // of another program.
            crate::macos::accessibility::the_title_is_set(window.pid, &window.title, title)
        }
        #[cfg(not(target_os = "macos"))]
        Err("the bus of the accessibility reads the title of a window and does not write it: the \
             protocols of the compositor carry the title of a window, and none of them writes it."
            .to_string())
    }
    fn set_window_region(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        // WHY the name with the underscore: the region is refused on every
        // host of the lab, and the name of the parameter says that the
        // shape of a window is not carried here.
        _region: &ahk::desktop::WindowRegion,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            // The helper of the window draws the window of the script, and
            // it has no shape of its own: the shape of a window is the
            // shape of the frame, and the frame of a window of the script
            // is the one of the helper. The tree refuses with that reason
            // instead of storing a shape that nobody would draw.
            return Err("the program that draws the windows of the script cannot give a shape to \
                        one: the shape of a window is the shape of its frame, and the frame of a \
                        window of the script is drawn by the helper"
                .to_string());
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine has no attribute for the
            // shape of a window: a window of a program is drawn by that
            // program.
            Err("the Accessibility of the machine has no attribute for the shape of a \
                 window of another program, and no way to write it."
                .to_string())
        }
        #[cfg(not(target_os = "macos"))]
        Err("the shape of a window is the region of the X11 server (the extension SHAPE), and the \
             compositor of this session draws the windows of the other programs themselves: a \
             client cannot give a shape to the window of another program."
            .to_string())
    }
    fn set_always_on_top(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            self.gui_always_on_top = on;
            return ahk::desktop::WindowsChange::gui_option(self, "alwaysontop", on);
        }
        #[cfg(target_os = "linux")]
        if let Some(outcome) = linux_compositor_pin_window(window, on) {
            return outcome;
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine has no attribute for a window
            // above the others: the state of it is not published and not
            // written.
            Err("the Accessibility of the machine has no state for a window above the \
                 others, and no way to write it."
                .to_string())
        }
        #[cfg(not(target_os = "macos"))]
        Err("the compositor of this session does not publish the state of a window above the \
             others, and a client cannot change it: the protocols of the session carry the title, \
             the identifier and the active state of a window."
            .to_string())
    }
    fn set_window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            self.gui_enabled = on;
            return ahk::desktop::WindowsChange::gui_option(self, "disabled", !on);
        }
        Err("this session of Wayland has no disabled window: the compositor owns the keyboard and \
             the pointer, and a client cannot take them away from the window of another program."
            .to_string())
    }
    fn set_window_state(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        state: &str,
    ) -> Result<bool, String> {
        if self.is_own_gui_window(window) {
            ahk::desktop::WindowsChange::gui_option(self, state, true)?;
            return Ok(true);
        }
        #[cfg(target_os = "linux")]
        {
            if state.eq_ignore_ascii_case("activate") {
                if let Some(outcome) = crate::wayland::compositor::activate_window(window) {
                    outcome?;
                    return Ok(true);
                }
            } else if let Some(outcome) =
                crate::wayland::compositor::set_window_state(window, state)
            {
                outcome?;
                return Ok(true);
            }
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine closes a window with the
            // button of the title bar, and zooms it with the other one. A
            // state that it cannot do is not handled, and the caller keeps
            // its own way of doing it.
            //
            // WHY the button of the minimize and not the one of the zoom:
            // the yellow button of the title bar minimizes the window into
            // the Dock (`kAXMinimizeButtonAttribute`) and the green one
            // adjusts its size (`kAXZoomButtonAttribute`). A `WinMinimize`
            // that zooms the window is the opposite of the command.
            let wanted = state.to_ascii_lowercase();
            let outcome = match wanted.as_str() {
                "close" => Some(crate::macos::accessibility::the_button_is_pressed(
                    window.pid,
                    &window.title,
                    crate::macos::ffi::AX_CLOSE_BUTTON,
                )),
                "minimize" => Some(crate::macos::accessibility::the_button_is_pressed(
                    window.pid,
                    &window.title,
                    crate::macos::ffi::AX_MINIMIZE_BUTTON,
                )),
                "maximize" => Some(crate::macos::accessibility::the_button_is_pressed(
                    window.pid,
                    &window.title,
                    crate::macos::ffi::AX_ZOOM_BUTTON,
                )),
                "restore" => Some(crate::macos::accessibility::the_window_is_restored(
                    window.pid,
                    &window.title,
                )),
                "hide" => Some(crate::macos::accessibility::the_application_is_hidden(
                    window.pid,
                    true,
                )),
                "show" => Some(crate::macos::accessibility::the_application_is_hidden(
                    window.pid,
                    false,
                )),
                "activate" => Some(crate::macos::accessibility::the_window_is_raised(
                    window.pid,
                    &window.title,
                )),
                _ => None,
            };
            match outcome {
                Some(outcome) => {
                    outcome?;
                    Ok(true)
                }
                None => Ok(false),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (window, state);
            Ok(false)
        }
    }
    fn control_command_hwnd(
        &mut self,
        control_hwnd: u64,
        sub_command: &str,
        value: &str,
    ) -> Result<(), String> {
        if self.gui.is_some() && control_hwnd > 0 {
            return match sub_command {
                "enable" => {
                    ahk::desktop::WindowsChange::gui_flag(self, control_hwnd, "enabled", Some(true))
                        .map(|_| ())
                }
                "disable" => ahk::desktop::WindowsChange::gui_flag(
                    self,
                    control_hwnd,
                    "enabled",
                    Some(false),
                )
                .map(|_| ()),
                "show" => {
                    ahk::desktop::WindowsChange::gui_flag(self, control_hwnd, "visible", Some(true))
                        .map(|_| ())
                }
                "hide" => ahk::desktop::WindowsChange::gui_flag(
                    self,
                    control_hwnd,
                    "visible",
                    Some(false),
                )
                .map(|_| ()),
                "check" => {
                    ahk::desktop::Screen::gui_checked(self, control_hwnd, Some(true)).map(|_| ())
                }
                "uncheck" => {
                    ahk::desktop::Screen::gui_checked(self, control_hwnd, Some(false)).map(|_| ())
                }
                "add" => ahk::desktop::WindowsChange::gui_combo_add(self, control_hwnd, value),
                "delete" => {
                    ahk::desktop::WindowsChange::gui_combo_delete(self, control_hwnd, value)
                }
                "choose" => {
                    let idx = value
                        .trim()
                        .parse::<i64>()
                        .map_err(|_| "invalid item index.".to_string())?;
                    if idx <= 0 {
                        return Err("invalid item index.".to_string());
                    }
                    ahk::desktop::WindowsChange::gui_control_select(self, control_hwnd, idx)
                }
                "choosestring" => {
                    let idx = ahk::desktop::WindowsChange::gui_combo_select(
                        self,
                        control_hwnd,
                        value,
                        true,
                    )?;
                    if idx <= 0 {
                        return Err("item text not found.".to_string());
                    }
                    Ok(())
                }
                "editpaste" => {
                    let command = format!(
                        "{{\"op\": \"paste\", \"id\": {}, \"text\": {}}}",
                        control_hwnd,
                        quoted(value)
                    );
                    self.the_gui_says(&command).map(|_| ())
                }
                "tableft" | "tabright" => {
                    let step = value.trim().parse::<i64>().unwrap_or(1).max(1);
                    let cur = ahk::desktop::WindowsRead::gui_control_choice(self, control_hwnd)?
                        .max(1);
                    let total =
                        ahk::desktop::WindowsRead::gui_control_items(self, control_hwnd)?.len()
                            as i64;
                    if total <= 0 {
                        return Err("tab control has no tabs.".to_string());
                    }
                    let next = if sub_command == "tableft" {
                        (cur - step).clamp(1, total)
                    } else {
                        (cur + step).clamp(1, total)
                    };
                    ahk::desktop::WindowsChange::gui_control_select(self, control_hwnd, next)
                }
                "showdropdown" => {
                    ahk::desktop::WindowsChange::gui_combo_dropdown(self, control_hwnd, true)
                }
                "hidedropdown" => {
                    ahk::desktop::WindowsChange::gui_combo_dropdown(self, control_hwnd, false)
                }
                _ => Err(format!("unknown Control sub-command: {sub_command}")),
            };
        }
        Err(
            "the bus of the accessibility does not deliver Win32 Control sub-commands by HWND \
             to external windows on this session."
                .to_string(),
        )
    }
    fn control_move_hwnd(
        &mut self,
        window_hwnd: u64,
        control_hwnd: u64,
        x: Option<i64>,
        y: Option<i64>,
        w: Option<i64>,
        h: Option<i64>,
    ) -> Result<(), String> {
        if self.gui.is_some() && window_hwnd == 1 && control_hwnd > 0 {
            let (cx, cy, cw, ch) =
                ahk::desktop::WindowsRead::gui_control_pos(self, control_hwnd)?;
            if w.is_some() || h.is_some() {
                ahk::desktop::WindowsChange::gui_size(
                    self,
                    control_hwnd,
                    w.unwrap_or(cw),
                    h.unwrap_or(ch),
                )?;
            }
            let x_changed = x.is_some_and(|nx| nx != cx);
            let y_changed = y.is_some_and(|ny| ny != cy);
            if x_changed || y_changed {
                return Err(
                    "the GTK box layout of the script GUI helper places controls automatically \
                     and only honours width/height changes."
                        .to_string(),
                );
            }
            return Ok(());
        }
        Err(
            "the compositor and accessibility bus of this session cannot move external controls \
             by Win32 HWND."
                .to_string(),
        )
    }
    fn control_click_pos(
        &mut self,
        window_hwnd: u64,
        x: i64,
        y: i64,
        button: &str,
        count: u32,
    ) -> Result<(), String> {
        let origin = if window_hwnd == 1 && self.gui.is_some() {
            let answer = self.the_gui_says("{\"op\": \"geometry\"}")?;
            let parsed = ahk::json::read(&answer)
                .map_err(|err| format!("failed to parse script GUI geometry: {err:?}"))?;
            let Some(value) = parsed.get("value") else {
                return Err(
                    "the script GUI helper is running without window geometry on this session."
                        .to_string(),
                );
            };
            let arr = value.array();
            if arr.len() < 2 {
                return Err(
                    "the script GUI helper is running without window geometry on this session."
                        .to_string(),
                );
            }
            let wx = arr[0].as_i64().unwrap_or(0);
            let wy = arr[1].as_i64().unwrap_or(0);
            Some((wx, wy))
        } else {
            let target = ahk::desktop::WindowsRead::window_geometry(
                self,
                &format!("ahk_id {window_hwnd}"),
                ahk::desktop::TitleMatch::Starts,
            )?;
            target.map(|geom| (geom.x, geom.y))
        };
        let Some((wx, wy)) = origin else {
            return Err(format!(
                "the compositor of this session does not publish screen geometry for window {window_hwnd}."
            ));
        };
        ahk::desktop::Pointer::click(self, wx + x, wy + y, button, count.max(1)).map(|_| ())
    }
    fn control_send_text_hwnd(&mut self, control_hwnd: u64, text: &str) -> Result<(), String> {
        if self.gui.is_some() && control_hwnd > 0 {
            let command = format!(
                "{{\"op\": \"paste\", \"id\": {}, \"text\": {}}}",
                control_hwnd,
                quoted(text)
            );
            return self.the_gui_says(&command).map(|_| ());
        }
        Err(
            "the bus of the accessibility does not accept text by Win32 control HWND on external \
             windows."
                .to_string(),
        )
    }
    fn control_post_key_hwnd(
        &mut self,
        control_hwnd: u64,
        vk: u16,
        _down: bool,
        _up: bool,
    ) -> Result<(), String> {
        if self.gui.is_some() && control_hwnd > 0 {
            let _ = ahk::desktop::WindowsChange::gui_focus(self, control_hwnd);
        }
        Err(format!(
            "this desktop has no Win32 PostMessage key queue for control handle {control_hwnd} \
             (vk {vk:#x})."
        ))
    }
    fn launch_window_spy(&mut self) -> Result<(), String> {
        let exe = std::env::current_exe()
            .map_err(|err| format!("failed to locate ahk executable for Window Spy: {err}"))?;
        Command::new(&exe)
            .arg("--spy")
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("failed to launch Window Spy: {err}"))
    }
    fn gui_flash(&mut self, handle: u64, _blink: bool) -> Result<(), String> {
        if self.gui.is_some() && (handle == 0 || handle == 1) {
            return Err(
                "the Wayland GUI helper has no taskbar attention flash protocol; use X11 for \
                 _NET_WM_STATE_DEMANDS_ATTENTION."
                    .to_string(),
            );
        }
        Err("this session has no script Gui window handle to flash.".to_string())
    }
    fn window_menu_select(&mut self, window_hwnd: u64, items: &[String]) -> Result<(), String> {
        if items.is_empty() {
            return Err("MenuSelect requires at least one menu item.".to_string());
        }
        Err(format!(
            "this session does not expose a Win32 menu bar (HMENU) on external window \
             {window_hwnd}."
        ))
    }
}

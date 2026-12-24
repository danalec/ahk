//! Unit tests for `LabDesktop`, Linux dialogs, and main-thread discovery.

    use super::{
        LabDesktop, name_matches, the_exit_code_of_the_stat, the_icon_of_the_message_box,
        the_items_of_the_answer, the_kind_of_the_object_of_the_guest, the_pid_of_the_window,
        title_matches,
    };
    use ahk::desktop::TitleMatch;

    /// The field 52 of `/proc/<pid>/stat` is the code of the exit of a
    /// process that has left, and it is read the way the kernel writes it:
    /// the name of the program may hold spaces and parentheses, and the
    /// fields after it are counted from the state.
    #[test]
    fn the_code_of_the_exit_of_a_zombie_is_the_field_52_of_the_stat() {
        // The field is the wait status: the `exit 7` of the box answered
        // 1792 there, which is `7 << 8`.
        let mut fields = vec!["S".to_string()];
        for field in 4..=51 {
            fields.push(field.to_string());
        }
        fields.push((7 << 8).to_string());
        let stat = format!("1234 (a program (x86)) {}\n", fields.join(" "));
        assert_eq!(the_exit_code_of_the_stat(&stat), Some(7));
        // A process that a signal killed carries the signal in the low
        // bits, and its code is the one of the shell: 128 and the signal.
        let mut fields = vec!["S".to_string()];
        for _ in 4..=51 {
            fields.push("0".to_string());
        }
        fields.push("9".to_string());
        let killed = format!("1234 (a program) {}\n", fields.join(" "));
        assert_eq!(the_exit_code_of_the_stat(&killed), Some(137));
        // A process that has not left carries the zero of the field, and
        // the caller decides by the state of the process whether it means
        // anything.
        let running = format!("1234 (init) {}\n", {
            let mut fields = vec!["S".to_string()];
            for _ in 4..=52 {
                fields.push("0".to_string());
            }
            fields.join(" ")
        });
        assert_eq!(the_exit_code_of_the_stat(&running), Some(0));
        // A stat that stops before the field has no code.
        assert_eq!(the_exit_code_of_the_stat("1234 (init) S 0 0 0"), None);
        assert_eq!(the_exit_code_of_the_stat("not a stat"), None);
    }

    #[test]
    fn the_kind_of_an_object_of_the_guest_is_the_one_of_the_machine() {
        // `unk` is an object that does not know dispatch: the kind is 13,
        // the one the machine of Windows answers for it. No object of the
        // box answers it -- measured with a sweep of the members of the nine
        // classes the guest registers -- so the rule is pinned here.
        assert_eq!(the_kind_of_the_object_of_the_guest("obj"), 9);
        assert_eq!(the_kind_of_the_object_of_the_guest("unk"), 13);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn guest_array_wire_format_decodes_1d_and_2d_variants() {
        let mut desktop = LabDesktop::new();
        let one_d = desktop
            .decode_guest_array("8204;0:3;s:6f6e65,i:42,b:1", "Scripting.Dictionary")
            .expect("decodes 1D array");
        assert_eq!(
            one_d,
            ahk::desktop::ComAnswer::Array {
                kind: 0x200C,
                pointer: 0,
                dims: vec![(0, 3)],
                items: vec![
                    ahk::desktop::ComAnswer::Text("one".into()),
                    ahk::desktop::ComAnswer::Number(42.0),
                    ahk::desktop::ComAnswer::Number(1.0),
                ],
            }
        );

        let empty = desktop
            .decode_guest_array("8204;0:0;", "Scripting.Dictionary")
            .expect("decodes empty array");
        assert_eq!(
            empty,
            ahk::desktop::ComAnswer::Array {
                kind: 0x200C,
                pointer: 0,
                dims: vec![(0, 0)],
                items: Vec::new(),
            }
        );

        let two_d = desktop
            .decode_guest_array("8195;0:2,0:2;i:1,i:2,i:3,i:4", "Test.Array")
            .expect("decodes 2D array");
        assert_eq!(
            two_d,
            ahk::desktop::ComAnswer::Array {
                kind: 0x2003,
                pointer: 0,
                dims: vec![(0, 2), (0, 2)],
                items: vec![
                    ahk::desktop::ComAnswer::Number(1.0),
                    ahk::desktop::ComAnswer::Number(2.0),
                    ahk::desktop::ComAnswer::Number(3.0),
                    ahk::desktop::ComAnswer::Number(4.0),
                ],
            }
        );
    }

    /// The icon that the script gives to the tray is the icon of the box
    /// of a message, and the box with no icon is the box of the system.
    #[test]
    fn the_icon_of_the_tray_is_the_icon_of_the_box_of_a_message() {
        assert_eq!(
            the_icon_of_the_message_box("/usr/share/ahk/ahk.ico"),
            Some("/usr/share/ahk/ahk.ico".to_string())
        );
        // The `Menu, Tray, NoIcon` of the v1 takes the icon away.
        assert_eq!(the_icon_of_the_message_box(""), None);
    }

    /// The process of a window of a Wayland session comes from the listing
    /// of the compositor: the window is the one whose application and whose
    /// title are the same.
    #[test]
    fn the_pid_of_a_window_comes_from_the_listing_of_the_compositor() {
        let known = vec![
            ahk::desktop::WindowInfo {
                id: 1,
                title: "A terminal".to_string(),
                class: "kitty".to_string(),
                active: true,
                exe: String::new(),
                pid: 4321,
                text: String::new(),
            },
            ahk::desktop::WindowInfo {
                id: 2,
                title: "An editor".to_string(),
                class: "code".to_string(),
                active: false,
                exe: String::new(),
                pid: 1234,
                text: String::new(),
            },
        ];
        // The application and the title name the same window: that is the
        // first answer.
        assert_eq!(the_pid_of_the_window(&known, "code", "An editor"), 1234);
        // The application alone is the second answer.
        assert_eq!(the_pid_of_the_window(&known, "code", "other"), 1234);
        // The title alone is the last one.
        assert_eq!(the_pid_of_the_window(&known, "other", "An editor"), 1234);
        // A window that the listing does not know has no process.
        assert_eq!(the_pid_of_the_window(&known, "other", "other"), 0);
        assert_eq!(the_pid_of_the_window(&[], "code", "An editor"), 0);
    }
    /// The items of a list-shaped control come from the helper joined by a
    /// line break, and the count of them says how many there are.
    #[test]
    fn the_items_of_a_control_are_read_from_the_answer() {
        let said = "{\"ok\": true, \"value\": \"alpha\\nbeta\\ngamma\", \"count\": 3}";
        assert_eq!(
            the_items_of_the_answer(said),
            vec!["alpha".to_string(), "beta".to_string(), "gamma".to_string()]
        );
    }

    /// A control that is not list-shaped has no items, and the answer of
    /// the helper says so with the count.
    #[test]
    fn a_control_that_is_not_list_shaped_has_no_items() {
        let said = "{\"ok\": true, \"value\": \"\", \"count\": 0}";
        assert!(the_items_of_the_answer(said).is_empty());
    }

    /// An item of the empty text is still an item: the count is what says
    /// that there is one, and the text of it is empty.
    #[test]
    fn an_item_of_the_empty_text_is_still_an_item() {
        let said = "{\"ok\": true, \"value\": \"\", \"count\": 1}";
        assert_eq!(the_items_of_the_answer(said), vec![String::new()]);
        let said = "{\"ok\": true, \"value\": \"alpha\\n\\ngamma\", \"count\": 3}";
        assert_eq!(
            the_items_of_the_answer(said),
            vec!["alpha".to_string(), String::new(), "gamma".to_string()]
        );
    }

    /// The mode of v2 is the default one, 2: the title of the window has
    /// to contain the text that was asked for.
    #[test]
    fn a_title_contains_the_text_that_was_asked_for() {
        let mode = TitleMatch::Contains;
        assert!(title_matches("<host>/Login - Chromium", "Login", mode, false).expect("it matches"));
        assert!(
            title_matches("<host>/Login - Chromium", "<host>/Login - Chromium", mode, false)
                .expect("it matches")
        );
    }

    /// The case matters, the way it matters in v2: the window titles and
    /// the text are case-sensitive.
    #[test]
    fn the_case_of_the_title_matters() {
        let mode = TitleMatch::Contains;
        assert!(title_matches("<host>/Login - Chromium", "Chromium", mode, false).expect("it matches"));
        assert!(
            !title_matches("<host>/Login - Chromium", "chromium", mode, false).expect("it does not match")
        );
    }

    /// The case of the pattern and the case of the name do not count: the
    /// machine of v2 is one that does not tell them apart.
    /// Measured on the binary of v2.0.19.
    #[test]
    fn the_case_of_the_pattern_does_not_count() {
        assert!(name_matches("*.TXT", "b.txt"));
        assert!(name_matches("*.txt", "b.TXT"));
        assert!(name_matches("A*", "a.txt"));
    }

    /// A title that is not there is not there, and a text that is empty
    /// is not a text that every title contains.
    #[test]
    fn a_title_that_is_not_there_is_not_there() {
        let mode = TitleMatch::Contains;
        assert!(
            !title_matches("<host>/Login - Chromium", "Firefox", mode, false).expect("it does not match")
        );
        assert!(!title_matches("<host>/Login - Chromium", "", mode, false).expect("it does not match"));
    }

    #[test]
    fn lab_menus_support_update_insert_submenus_icons_tray_and_delete() {
        use ahk::desktop::{WindowsChange, WindowsRead};
        let mut desktop = LabDesktop::new();
        let main = desktop.menu_create().unwrap();
        let sub = desktop.menu_create().unwrap();

        desktop.menu_add(main, "Open", "OnOpen").unwrap();
        desktop.menu_update(main, "Open", "OnOpen2").unwrap();
        desktop.menu_update(main, "Save", "OnSave").unwrap();
        assert_eq!(desktop.menu_count(main).unwrap(), 2);

        desktop.menu_insert(main, "New", "OnNew", "Open").unwrap();
        assert_eq!(desktop.menu_count(main).unwrap(), 3);
        assert!(desktop.menu_insert(main, "X", "OnX", "Missing").is_err());

        desktop.menu_add(sub, "Recent", "OnRecent").unwrap();
        desktop.menu_set_submenu(main, "Open", sub).unwrap();
        desktop.menu_set_icon(main, "Save", "save.png", 1).unwrap();
        desktop.menu_set_icon(main, "Save", "", 0).unwrap();
        desktop.the_menu_of_the_tray_of_the_script(main).unwrap();
        assert_eq!(desktop.menu_show_at(main, 10, 20).unwrap(), None);

        // Deleting a submenu also removes the parent item pointing to it.
        desktop.menu_delete_the_menu(sub).unwrap();
        assert_eq!(desktop.menu_count(main).unwrap(), 2);

        desktop.menu_delete_all(main).unwrap();
        assert_eq!(desktop.menu_count(main).unwrap(), 0);
        desktop.menu_delete_the_menu(main).unwrap();
        assert!(desktop.menu_count(main).is_err());
    }

    #[test]
    fn lab_com_refcounting_default_write_and_signal_parsing() {
        use super::parse_busctl_signal_member;
        use ahk::desktop::{Com, ComValue};

        let mut desktop = LabDesktop::new();
        let val = desktop
            .com_value_is_made(8, ComValue::Text("hello".to_string()))
            .unwrap();
        assert_eq!(desktop.com_pointer_is_counted(val.pointer).unwrap(), 2);
        assert_eq!(desktop.com_pointer_is_released(val.pointer).unwrap(), 1);
        desktop
            .com_default_is_written(&val, ComValue::Text("updated".to_string()))
            .unwrap();
        assert_eq!(
            desktop.the_made_value(val.pointer).unwrap().value,
            "updated"
        );
        assert_eq!(desktop.com_pointer_is_released(val.pointer).unwrap(), 0);
        assert!(desktop.com_pointer_is_counted(val.pointer).is_err());

        assert_eq!(
            parse_busctl_signal_member(
                "‣ Type=signal  Endian=l  Flags=1  Version=1 Cookie=42\n  Member=PropertiesChanged"
            ),
            Some("PropertiesChanged")
        );
        assert_eq!(
            parse_busctl_signal_member("‣ Type=method_call Member=Get"),
            None
        );

        use super::{
            dbus_send_typed_arg, parse_dbus_monitor_signal_member, parse_dbus_send_answer,
            parse_dbus_xml_interface_members,
        };
        assert_eq!(
            parse_dbus_monitor_signal_member(
                "signal time=1700000.0 sender=:1.42 -> destination=(null) serial=9 path=/org/example; interface=org.example.App; member=Changed"
            ),
            Some("Changed")
        );
        assert_eq!(
            parse_dbus_monitor_signal_member("method call sender=:1.42 member=Get"),
            None
        );
        assert_eq!(dbus_send_typed_arg('i', "42"), "int32:42");
        assert_eq!(dbus_send_typed_arg('s', "hello"), "string:hello");
        assert_eq!(
            parse_dbus_send_answer("method return time=1.0 sender=:1.1\n   variant       string \"ok\"\n"),
            ahk::desktop::ComAnswer::Text("ok".to_string())
        );
        assert_eq!(
            parse_dbus_send_answer("method return time=1.0 sender=:1.1\n   int32 42\n"),
            ahk::desktop::ComAnswer::Number(42.0)
        );
        let xml = "\
<node>
  <interface name=\"org.example.Player\">
    <method name=\"Play\"/>
    <method name=\"Pause\"/>
    <property name=\"Volume\" type=\"d\" access=\"readwrite\"/>
  </interface>
</node>";
        assert_eq!(
            parse_dbus_xml_interface_members(xml, "org.example.Player", "method"),
            vec!["Play", "Pause"]
        );
        assert_eq!(
            parse_dbus_xml_interface_members(xml, "org.example.Player", "property"),
            vec!["Volume"]
        );
    }

    #[test]
    fn lab_clip_cursor_script_window_and_messages() {
        use ahk::desktop::{Pointer, WindowsChange, WindowsRead};

        let mut desktop = LabDesktop::new();
        assert_eq!(desktop.clamp_pointer(500, 500), (500, 500));
        desktop.clip_cursor(Some((10, 20, 100, 200))).unwrap();
        assert_eq!(desktop.clamp_pointer(5, 500), (10, 200));
        assert_eq!(desktop.clamp_pointer(50, 80), (50, 80));
        desktop.clip_cursor(None).unwrap();
        assert_eq!(desktop.clamp_pointer(5, 500), (5, 500));

        let hwnd = desktop.script_window().unwrap();
        assert_eq!(hwnd, 1);
        desktop.watch_a_message(0x0401).unwrap();
        desktop.post_a_message(hwnd, 0x0401, 7, 9).unwrap();
        assert_eq!(desktop.send_a_message(hwnd, 0x0401, 1, 2).unwrap(), 0);
        assert_eq!(desktop.message_queue.len(), 2);
    }

    #[test]
    fn lab_v2_1_modeless_menu_cue_font_and_message_handlers() {
        use ahk::desktop::{WindowsChange, WindowsRead};

        let mut desktop = LabDesktop::new();
        let menu = desktop.menu_create().unwrap();
        desktop.menu_add(menu, "Open", "OnOpen").unwrap();
        // Modeless `menu_show_wait(menu, false)` returns immediately without blocking.
        assert_eq!(desktop.menu_show_wait(menu, false).unwrap(), None);

        desktop.gui_set_cue(1, "Edit1", "Type here...").unwrap();
        assert_eq!(
            desktop.gui_cues,
            vec![("edit1".to_string(), "Type here...".to_string())]
        );
        assert_eq!(desktop.gui_font_handle(0).unwrap(), 0);

        desktop.gui_on_message(1, 0x0005, "OnSize", true).unwrap();
        desktop
            .gui_control_on_message("Edit1", 0x0100, "OnKeyDown", true)
            .unwrap();
        assert_eq!(desktop.gui_message_handlers.len(), 2);
        desktop.gui_on_message(1, 0x0005, "OnSize", false).unwrap();
        assert_eq!(desktop.gui_message_handlers.len(), 1);
    }

    #[test]
    fn lab_com_shims_and_inputhook_run_end_to_end_from_ahk_scripts() {
        use ahk::Runtime;
        use std::time::Duration;

        // The InputHook of the script takes the keyboard of the machine.
        let _held = crate::hotkeys::the_keyboard_is_taken();
        let tmp = std::env::temp_dir().join(format!("ahk-lab-fso-{}.txt", std::process::id()));
        let tmp_str = tmp.to_string_lossy().replace('\\', "/");
        let mut source = format!(
            concat!(
                "d := ComObject(\"Scripting.Dictionary\")\n",
                "d.Add(\"alpha\", 10)\n",
                "d[\"beta\"] := \"hello\"\n",
                "FileAppend \"d_alpha=\" d[\"alpha\"] \"`n\", \"*\"\n",
                "FileAppend \"d_beta=\" d.Item(\"beta\") \"`n\", \"*\"\n",
                "FileAppend \"d_count=\" d.Count \"`n\", \"*\"\n",
                "FileAppend \"d_exists=\" d.Exists(\"alpha\") \"`n\", \"*\"\n",
                "ks := d.Keys()\n",
                "its := d.Items()\n",
                "FileAppend \"d_keys_type=\" Type(ks) \",\" ComObjType(ks) \",\" ks.MinIndex() \",\" ks.MaxIndex() \",\" ks[0] \",\" ks[1] \"`n\", \"*\"\n",
                "FileAppend \"d_items=\" its[0] \",\" its[1] \"`n\", \"*\"\n",
                "d.Remove(\"alpha\")\n",
                "FileAppend \"d_after=\" d.Count \"`n\", \"*\"\n",
                "\n",
                "sh := ComObject(\"WScript.Shell\")\n",
                "FileAppend \"exec_out=\" sh.Exec(\"printf 'linux-ok'\").StdOut.ReadAll() \"`n\", \"*\"\n",
                "\n",
                "fso := ComObject(\"Scripting.FileSystemObject\")\n",
                "f := fso.CreateTextFile(\"{tmp}\", true)\n",
                "f.WriteLine(\"line-one\")\n",
                "f.Close()\n",
                "FileAppend \"f_exists=\" fso.FileExists(\"{tmp}\") \"`n\", \"*\"\n",
                "r := fso.OpenTextFile(\"{tmp}\", 1)\n",
                "FileAppend \"f_content=\" r.ReadAll(), \"*\"\n",
                "r.Close()\n",
                "fso.DeleteFile(\"{tmp}\")\n",
                "FileAppend \"f_deleted=\" fso.FileExists(\"{tmp}\") \"`n\", \"*\"\n",
                "\n",
                "st := ComObject(\"ADODB.Stream\")\n",
                "st.Type := 2\n",
                "st.Charset := \"UTF-8\"\n",
                "st.Open()\n",
                "st.WriteText(\"stream-data\")\n",
                "st.Position := 0\n",
                "FileAppend \"st_text=\" st.ReadText() \"`n\", \"*\"\n",
                "st.Close()\n",
            ),
            tmp = tmp_str
        );
        if cfg!(target_os = "linux") {
            source.push_str(concat!(
                "\n",
                "ih := InputHook(\"L3 H\")\n",
                "ih.Start()\n",
                "FileAppend \"hook_active=\" A_KeybdHookInstalled \"`n\", \"*\"\n",
                "FileAppend \"in_prog=\" ih.InProgress \"`n\", \"*\"\n",
                "ih.Stop()\n",
                "FileAppend \"hook_after=\" A_KeybdHookInstalled \"`n\", \"*\"\n",
                "FileAppend \"end_reason=\" ih.EndReason \"`n\", \"*\"\n",
            ));
        }

        let statements = ahk::parse_with(&source, ahk::dialect::v2_1()).expect("parses");
        let mut desktop = LabDesktop::new();
        let report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(ahk::dialect::v2_1())
            .with_source(&source)
            .run(&statements);
        assert!(report.ok, "{:?}", report.error);

        let mut expected = vec![
            "d_alpha=10",
            "d_beta=hello",
            "d_count=2",
            // The v2 answers 1 for a true: measured on the binary of
            // v2.0.33, `dict.Exists("one")` is `1`. The shim carried the
            // `-1` of `VARIANT_TRUE` of the machine until the read of
            // `VT_BOOL` was corrected.
            "d_exists=1",
            "d_keys_type=ComObjArray,8204,0,1,alpha,beta",
            "d_items=10,hello",
            "d_after=1",
            "exec_out=linux-ok",
            "f_exists=1",
            "f_content=line-one",
            "f_deleted=0",
            "st_text=stream-data",
        ];
        if cfg!(target_os = "linux") {
            expected.extend([
                "hook_active=1",
                "in_prog=1",
                "hook_after=0",
                "end_reason=Stopped",
            ]);
        }
        let lines: Vec<&str> = report.console.lines().collect();
        assert_eq!(lines, expected);
    }

    #[test]
    fn lab_v1_and_v2_com_shims_and_inputhook_end_to_end() {
        use ahk::Runtime;
        use std::time::Duration;

        // The InputHook of the scripts takes the keyboard of the machine.
        let _held = crate::hotkeys::the_keyboard_is_taken();
        // 1. AutoHotkey v1: ComObjCreate / ComObj + Scripting.Dictionary + WScript.Shell + FSO + ADODB.Stream + InputHook
        let tmp = std::env::temp_dir().join(format!("ahk-lab-v1-fso-{}.txt", std::process::id()));
        let tmp_str = tmp.to_string_lossy().replace('\\', "/");
        let mut v1_source = format!(
            concat!(
                "d := ComObjCreate(\"Scripting.Dictionary\")\n",
                "d.Add(\"alpha\", 10)\n",
                "d.Item(\"beta\") := \"v1-val\"\n",
                "FileAppend, % \"d=\" d.Item(\"alpha\") \",\" d.Item(\"beta\") \",\" d.Count \"`n\", *\n",
                "sh := ComObj(\"WScript.Shell\")\n",
                "FileAppend, % \"sh=\" sh.Exec(\"printf 'v1-shell'\").StdOut.ReadAll() \"`n\", *\n",
                "fso := ComObjCreate(\"Scripting.FileSystemObject\")\n",
                "f := fso.CreateTextFile(\"{tmp}\", true)\n",
                "f.WriteLine(\"v1-file\")\n",
                "f.Close()\n",
                "r := fso.OpenTextFile(\"{tmp}\", 1)\n",
                "FileAppend, % \"fso=\" r.ReadAll(), *\n",
                "r.Close()\n",
                "fso.DeleteFile(\"{tmp}\")\n",
                "st := ComObjCreate(\"ADODB.Stream\")\n",
                "st.Type := 2\n",
                "st.Charset := \"UTF-8\"\n",
                "st.Open()\n",
                "st.WriteText(\"v1-stream\")\n",
                "st.Position := 0\n",
                "FileAppend, % \"st=\" st.ReadText() \"`n\", *\n",
                "st.Close()\n",
            ),
            tmp = tmp_str
        );
        if cfg!(target_os = "linux") {
            v1_source.push_str(concat!(
                "ih := InputHook(\"L3\")\n",
                "ih.Start()\n",
                "FileAppend, % \"hk=\" ih.InProgress \"`n\", *\n",
                "ih.Stop()\n",
                "FileAppend, % \"hk_after=\" ih.InProgress \",\" ih.EndReason \"`n\", *\n",
            ));
        }
        let v1_stmts = ahk::parse_with(&v1_source, ahk::dialect::v1()).expect("v1 parses");
        let mut desktop = LabDesktop::new();
        let v1_report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(ahk::dialect::v1())
            .with_source(&v1_source)
            .run(&v1_stmts);
        assert!(v1_report.ok, "{:?}", v1_report.error);
        let mut v1_expected = vec![
            "d=10,v1-val,2",
            "sh=v1-shell",
            "fso=v1-file",
            "st=v1-stream",
        ];
        if cfg!(target_os = "linux") {
            v1_expected.extend(["hk=1", "hk_after=0,Stopped"]);
        }
        assert_eq!(v1_report.console.lines().collect::<Vec<_>>(), v1_expected);

        // 2. AutoHotkey v2.0: ComObject shims + InputHook
        let mut v2_source = String::from(concat!(
            "d := ComObject(\"Scripting.Dictionary\")\n",
            "d[\"k\"] := \"v2-val\"\n",
            "FileAppend \"d=\" d[\"k\"] \"`n\", \"*\"\n",
            "sh := ComObject(\"WScript.Shell\")\n",
            "FileAppend \"sh=\" sh.Exec(\"printf 'v2-shell'\").StdOut.ReadAll() \"`n\", \"*\"\n",
        ));
        if cfg!(target_os = "linux") {
            v2_source.push_str(concat!(
                "ih := InputHook(\"L3\")\n",
                "ih.Start()\n",
                "FileAppend \"hk=\" ih.InProgress \"`n\", \"*\"\n",
                "ih.Stop()\n",
                "FileAppend \"hk_after=\" ih.InProgress \",\" ih.EndReason \"`n\", \"*\"\n",
            ));
        }
        let v2_stmts = ahk::parse_with(&v2_source, ahk::dialect::v2()).expect("v2 parses");
        let mut desktop2 = LabDesktop::new();
        let v2_report = Runtime::new(&mut desktop2, Duration::from_secs(10))
            .with_dialect(ahk::dialect::v2())
            .with_source(&v2_source)
            .run(&v2_stmts);
        assert!(v2_report.ok, "{:?}", v2_report.error);
        let mut v2_expected = vec!["d=v2-val", "sh=v2-shell"];
        if cfg!(target_os = "linux") {
            v2_expected.extend(["hk=1", "hk_after=0,Stopped"]);
        }
        assert_eq!(v2_report.console.lines().collect::<Vec<_>>(), v2_expected);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn lab_linux_dllcall_sigsegv_try_catch_and_a_last_error() {
        use ahk::Runtime;
        use std::time::Duration;

        let source = concat!(
            "caught := \"\"\n",
            "try {\n",
            "    DllCall(\"libc.so.6\\strlen\", \"Ptr\", 1, \"CDecl UPtr\")\n",
            "} catch as e {\n",
            "    caught := e.Message\n",
            "}\n",
            "FileAppend \"caught=\" caught \"`n\", \"*\"\n",
            "A_LastError := 0\n",
            "fd := DllCall(\"libc.so.6\\open\", \"AStr\", \"/no-such-ahk-file-xyz\", \"Int\", 0, \"CDecl Int\")\n",
            "FileAppend \"fd=\" fd \",err=\" A_LastError \"`n\", \"*\"\n",
        );
        let stmts = ahk::parse_with(source, ahk::dialect::v2_1()).expect("parses");
        let mut desktop = LabDesktop::new();
        let report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(ahk::dialect::v2_1())
            .with_source(source)
            .run(&stmts);
        assert!(report.ok, "{:?}", report.error);
        let lines: Vec<&str> = report.console.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("An exception was thrown."), "got {:?}", lines[0]);
        assert_eq!(lines[1], "fd=-1,err=2");
    }

    /// The names of the v1 ask for the part of the mixer and for the
    /// control: the master is the sink, the microphone is the source, and
    /// the wave is the component that has no control at all.
    #[test]
    fn the_names_of_the_v1_ask_for_the_part_of_the_mixer() {
        use super::{ThePart, the_mute_is_asked, the_part_of_the_v1};
        use ahk::desktop::SoundFailure;
        assert_eq!(the_part_of_the_v1(""), Ok(ThePart::TheSink));
        assert_eq!(the_part_of_the_v1("Master"), Ok(ThePart::TheSink));
        assert_eq!(the_part_of_the_v1("Speakers"), Ok(ThePart::TheSink));
        assert_eq!(the_part_of_the_v1("Microphone"), Ok(ThePart::TheSource));
        assert_eq!(the_part_of_the_v1("microphone:2"), Ok(ThePart::TheSource));
        // The wave is the component that the machine has and that has no
        // control at all.
        assert_eq!(the_part_of_the_v1("Wave"), Err(SoundFailure::NoControl));
        // A component that the mixer of the machine does not have.
        assert_eq!(the_part_of_the_v1("CD"), Err(SoundFailure::NoComponent));
        // The control of the v1 is the volume or the mute, and the empty
        // text is the volume: the `SoundGet, out` without a component and
        // without a control answers the volume of the master.
        assert_eq!(the_mute_is_asked(""), Ok(false));
        assert_eq!(the_mute_is_asked("Volume"), Ok(false));
        assert_eq!(the_mute_is_asked("vol"), Ok(false));
        assert_eq!(the_mute_is_asked("Mute"), Ok(true));
        assert_eq!(the_mute_is_asked("Balance"), Err(SoundFailure::NoControl));
    }

    /// The component of the v2 is the master of the device or the
    /// microphone, and every other name is a component that the mixer of
    /// the machine does not have.
    #[test]
    fn the_component_of_the_v2_is_the_master_or_the_microphone() {
        use super::{ThePart, the_part_of_the_v2};
        assert_eq!(the_part_of_the_v2(""), Ok(ThePart::TheSink));
        assert_eq!(the_part_of_the_v2("Microphone"), Ok(ThePart::TheSource));
        assert_eq!(
            the_part_of_the_v2("Master"),
            Err("Component not found".to_string())
        );
    }

    /// The device of the sound is named by its number or by its name, and
    /// the tree of the box writes the number with a `#` in front.
    #[test]
    fn the_device_of_the_sound_is_a_number_or_a_name() {
        use super::the_number_of_the_device;
        assert_eq!(the_number_of_the_device("2"), Some("2"));
        assert_eq!(the_number_of_the_device("#2"), Some("2"));
        assert_eq!(the_number_of_the_device("#"), None);
        assert_eq!(the_number_of_the_device(""), None);
        assert_eq!(the_number_of_the_device("alsa_output.pci-0000"), None);
        assert_eq!(the_number_of_the_device("#2a"), None);
    }

    /// The name of the X server is the name of the font of the cursor, and
    /// the dialect names the shape the way the Windows does.
    #[test]
    fn the_shape_of_the_cursor_is_the_name_of_the_dialect() {
        use super::the_shape_of_the_cursor;
        assert_eq!(the_shape_of_the_cursor("left_ptr"), Some("Arrow"));
        assert_eq!(the_shape_of_the_cursor("default"), Some("Arrow"));
        assert_eq!(the_shape_of_the_cursor("xterm"), Some("IBeam"));
        assert_eq!(the_shape_of_the_cursor("watch"), Some("Wait"));
        assert_eq!(the_shape_of_the_cursor("hand2"), Some("Hand"));
        assert_eq!(the_shape_of_the_cursor("fleur"), Some("SizeAll"));
        // A name that the server gives and that the dialect does not know
        // is the "Unknown" of the dialect.
        assert_eq!(the_shape_of_the_cursor("a-cursor-of-the-server"), Some("Unknown"));
        // The server has no name for the cursor: the shape of it is not a
        // thing that the tree can name.
        assert_eq!(the_shape_of_the_cursor(""), None);
    }

    /// FreeBSD `mixer(8)` volume and mute parsers handle FreeBSD 14+ and legacy formats.
    #[test]
    fn freebsd_mixer_parsers_read_volume_and_mute() {
        use super::{freebsd_mixer_muted, freebsd_mixer_volume};
        assert_eq!(freebsd_mixer_volume("vol.volume=0.75:0.75\n"), Some(75.0));
        assert_eq!(freebsd_mixer_volume("mic.volume=0.50:0.50"), Some(50.0));
        assert_eq!(
            freebsd_mixer_volume("Mixer vol      is currently set to  80:80"),
            Some(80.0)
        );
        assert_eq!(freebsd_mixer_volume(""), None);
        assert_eq!(freebsd_mixer_muted("vol.mute=1\n"), Some(true));
        assert_eq!(freebsd_mixer_muted("vol.mute=0\n"), Some(false));
        assert_eq!(freebsd_mixer_muted("mic.mute=on"), Some(true));
        assert_eq!(freebsd_mixer_muted("mic.mute=off"), Some(false));
        assert_eq!(freebsd_mixer_muted(""), None);
    }

    /// FreeBSD `sysctl`/`glabel`/`geom` drive parsers extract disks, labels, and serials.
    #[test]
    fn freebsd_drive_parsers_extract_disks_labels_and_serials() {
        use super::{
            freebsd_base_disk, freebsd_geom_disk_ident, freebsd_glabel_for_device,
            freebsd_sysctl_disks,
        };
        assert_eq!(freebsd_sysctl_disks("vtbd0 cd0 nda0\n"), vec!["vtbd0", "cd0", "nda0"]);
        assert_eq!(freebsd_base_disk("/dev/vtbd0p3"), "vtbd0");
        assert_eq!(freebsd_base_disk("/dev/ada0s1a"), "ada0");
        assert_eq!(freebsd_base_disk("/dev/cd0"), "cd0");

        let glabel = "\
                  Name  Status  Components\n\
         gpt/rootfs      N/A  vtbd0p3\n\
         gpt/efiboot0    N/A  vtbd0p1\n";
        assert_eq!(
            freebsd_glabel_for_device(glabel, "/dev/vtbd0p3").as_deref(),
            Some("rootfs")
        );
        assert_eq!(freebsd_glabel_for_device(glabel, "/dev/vtbd0p9"), None);

        let geom = "\
Geom name: vtbd0\n\
Providers:\n\
1. Name: vtbd0\n\
   Mediasize: 21474836480 (20G)\n\
   ident: BHYVE-1234-ABCD\n";
        assert_eq!(
            freebsd_geom_disk_ident(geom).as_deref(),
            Some("BHYVE-1234-ABCD")
        );
    }

    #[test]
    fn unix_sysget_runas_shutdown_and_block_input_helpers() {
        use super::{build_unix_run_as_args, unix_shutdown_plan, unix_system_metric};

        // SysGet metrics scale cleanly with DPI and monitor dimensions.
        assert_eq!(unix_system_metric(0, 1920, 1080, 96, 2), Some(1920));
        assert_eq!(unix_system_metric(1, 1920, 1080, 96, 2), Some(1080));
        assert_eq!(unix_system_metric(4, 1920, 1080, 96, 2), Some(23)); // SM_CYCAPTION at 100%
        assert_eq!(unix_system_metric(4, 3840, 2160, 192, 2), Some(46)); // SM_CYCAPTION at 200%
        assert_eq!(unix_system_metric(19, 1920, 1080, 96, 1), Some(1)); // SM_MOUSEPRESENT
        assert_eq!(unix_system_metric(43, 1920, 1080, 96, 1), Some(3)); // SM_CMOUSEBUTTONS
        assert_eq!(unix_system_metric(80, 1920, 1080, 96, 3), Some(3)); // SM_CMONITORS
        assert_eq!(unix_system_metric(999, 1920, 1080, 96, 1), None);

        // RunAs builds sudo -S (with password) and sudo -n (without password).
        assert_eq!(
            build_unix_run_as_args("alice", true, "id"),
            vec!["-S", "-u", "alice", "--", "sh", "-c", "id"]
        );
        assert_eq!(
            build_unix_run_as_args("alice", false, "id"),
            vec!["-n", "-u", "alice", "--", "sh", "-c", "id"]
        );

        // Shutdown plans map flags across Linux, macOS, and FreeBSD.
        let linux_reboot = unix_shutdown_plan(2 | 4, "linux", "alice");
        assert_eq!(linux_reboot[0].0, "systemctl");
        assert_eq!(linux_reboot[0].1, vec!["reboot", "-i"]);
        let linux_poweroff = unix_shutdown_plan(9, "linux", "alice");
        assert_eq!(linux_poweroff[0].1, vec!["poweroff"]);
        let linux_logoff = unix_shutdown_plan(0, "linux", "alice");
        assert_eq!(linux_logoff[0].0, "loginctl");
        let mac_reboot = unix_shutdown_plan(2, "macos", "alice");
        assert_eq!(mac_reboot[0].0, "osascript");
        let bsd_poweroff = unix_shutdown_plan(8, "freebsd", "alice");
        assert_eq!(bsd_poweroff[0].1, vec!["-p", "now"]);

        // LinuxInputBlocker safely turns Off without touching hardware.
        let mut blocker = crate::hotkeys::LinuxInputBlocker::new();
        assert!(!blocker.is_active());
        blocker.set_blocked(false).unwrap();
        assert!(!blocker.is_active());
    }

/// The number of the thread that started the process, on Linux.
#[cfg(all(test, target_os = "linux"))]
mod the_tests_of_the_main_thread {
    use super::super::the_main_thread_id;

    /// The kernel's thread id of the thread that asks.
    fn the_thread_of_this_one() -> i64 {
        unsafe extern "C" {
            fn gettid() -> i32;
        }
        unsafe { gettid() as i64 }
    }

    /// The number of the thread that started the process is read once and
    /// kept: a worker that asks for it reads the same number, whatever
    /// thread read it first. The runner reads it on the thread that makes
    /// the desktop, which is the thread the process started on.
    #[test]
    fn the_number_of_the_main_thread_does_not_move_to_a_worker() {
        let here = the_main_thread_id().expect("the box says the thread that started it");
        let mine = the_thread_of_this_one();
        let (of_the_worker, the_worker) = std::thread::spawn(|| {
            (
                the_main_thread_id().expect("the box says the thread that started it"),
                the_thread_of_this_one(),
            )
        })
        .join()
        .expect("the worker ends");
        assert_eq!(here, of_the_worker);
        assert_ne!(mine, the_worker, "the worker reads the thread it runs on");
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod the_tests_of_the_linux_dialogs {
    use super::super::*;
    use ahk::desktop::Dialogs;
    use std::ffi::OsString;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct EnvRestore(Vec<(&'static str, Option<OsString>)>);

    impl EnvRestore {
        fn capture(keys: &[&'static str]) -> Self {
            Self(keys.iter().map(|&k| (k, std::env::var_os(k))).collect())
        }
    }

    impl Drop for EnvRestore {
        fn drop(&mut self) {
            for (k, v) in &self.0 {
                match v {
                    Some(val) => unsafe { std::env::set_var(k, val) },
                    None => unsafe { std::env::remove_var(k) },
                }
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn ensure_session_env_suppresses_wayland_warning_on_x11_and_skips_lock_files() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _restore = EnvRestore::capture(&["WAYLAND_DISPLAY", "XDG_SESSION_TYPE", "DISPLAY", "XDG_RUNTIME_DIR"]);

        // 1. XDG_SESSION_TYPE=x11 with missing Wayland socket: no warning note.
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::set_var("XDG_SESSION_TYPE", "x11");
            std::env::set_var("DISPLAY", ":0");
        }
        let mut x11_lab = LabDesktop::new();
        x11_lab.ensure_session_env();
        assert!(x11_lab.notes.is_empty(), "{:?}", x11_lab.notes);

        // 2. XDG_SESSION_TYPE unset + DISPLAY=:0 + empty XDG_RUNTIME_DIR: no "no wayland socket" note.
        let tmp = std::env::temp_dir().join(format!("ahk-rt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::remove_var("XDG_SESSION_TYPE");
            std::env::set_var("DISPLAY", ":0");
            std::env::set_var("XDG_RUNTIME_DIR", &tmp);
        }
        let mut display_lab = LabDesktop::new();
        display_lab.ensure_session_env();
        assert!(display_lab.notes.is_empty(), "{:?}", display_lab.notes);

        // 3. With wayland-0.lock + wayland-1 in runtime dir: picks wayland-1, never .lock.
        std::fs::write(tmp.join("wayland-0.lock"), "").unwrap();
        std::fs::write(tmp.join("wayland-1"), "").unwrap();
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::remove_var("XDG_SESSION_TYPE");
            std::env::remove_var("DISPLAY");
            std::env::set_var("XDG_RUNTIME_DIR", &tmp);
        }
        let mut wayland_lab = LabDesktop::new();
        wayland_lab.ensure_session_env();
        assert_eq!(std::env::var("WAYLAND_DISPLAY").as_deref(), Ok("wayland-1"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn find_helper_script_checks_packaged_prefix_dirs_and_sibling_helper_dir() {
        let base = std::env::temp_dir().join(format!("ahk-helper-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let bin_dir = base.join("usr/bin");
        let lib_helper = base.join("usr/lib/ahk/helper/ahk-gui.py");
        let sibling_helper = base.join("portable/helper/ahk-gui.py");
        let manifest_fallback = base.join("crate");
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::create_dir_all(lib_helper.parent().unwrap()).unwrap();
        std::fs::create_dir_all(sibling_helper.parent().unwrap()).unwrap();
        std::fs::create_dir_all(&manifest_fallback).unwrap();
        std::fs::write(&lib_helper, "# lib").unwrap();
        std::fs::write(&sibling_helper, "# sibling").unwrap();

        let from_usr_bin = find_helper_script_from(
            "ahk-gui.py",
            &[bin_dir.join("ahk")],
            None,
            None,
            &manifest_fallback,
            "the helper",
        )
        .unwrap();
        assert_eq!(from_usr_bin, lib_helper);

        let from_portable = find_helper_script_from(
            "ahk-gui.py",
            &[base.join("portable/ahk")],
            None,
            None,
            &manifest_fallback,
            "the helper",
        )
        .unwrap();
        assert_eq!(from_portable, sibling_helper);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn zenity_kdialog_xmessage_specs_map_ahk_buttons_and_timeouts() {
        let z0 = the_zenity_message_spec("hello world", "", 0, None);
        assert!(z0.args.contains(&"--info".to_string()));
        assert!(z0.args.contains(&"--no-markup".to_string()));
        assert!(z0.args.contains(&"--title=ahk".to_string()));
        assert!(z0.args.contains(&"--text=hello world".to_string()));
        assert_eq!(interpret_zenity_message_result(&z0, "", 0).unwrap(), "OK");
        assert_eq!(interpret_zenity_message_result(&z0, "", 1).unwrap(), "OK");
        assert_eq!(interpret_zenity_message_result(&z0, "", 5).unwrap(), "Timeout");

        // Abort/Retry/Ignore (2) with Warning icon (48) + 2.5s timeout
        let z2 = the_zenity_message_spec("a & b", "Warn", 48 + 2, Some(2.5));
        assert!(z2.args.contains(&"--extra-button=Ignore".to_string()));
        assert!(z2.args.contains(&"--timeout=3".to_string()));
        assert_eq!(interpret_zenity_message_result(&z2, "Ignore\n", 1).unwrap(), "Ignore");
        assert_eq!(interpret_zenity_message_result(&z2, "", 0).unwrap(), "Retry");
        assert_eq!(interpret_zenity_message_result(&z2, "", 1).unwrap(), "Abort");

        let k6 = the_kdialog_message_spec("try", "Title", 6);
        assert_eq!(interpret_kdialog_message_result(&k6, 0).unwrap(), "Continue");
        assert_eq!(interpret_kdialog_message_result(&k6, 1).unwrap(), "Try Again");
        assert_eq!(interpret_kdialog_message_result(&k6, 2).unwrap(), "Cancel");

        let x1 = the_xmessage_spec("hi", "Box", 1, Some(1.2));
        assert_eq!(x1.buttons, vec!["OK", "Cancel"]);
        assert_eq!(interpret_xmessage_result(&x1, 101).unwrap(), "OK");
        assert_eq!(interpret_xmessage_result(&x1, 102).unwrap(), "Cancel");
        assert_eq!(interpret_xmessage_result(&x1, 0).unwrap(), "Timeout");
    }

    #[test]
    fn empty_wayland_clipboard_stderr_recognizes_standard_messages() {
        assert!(is_empty_wayland_clipboard_stderr("Nothing is copied"));
        assert!(is_empty_wayland_clipboard_stderr("No selection"));
        assert!(is_empty_wayland_clipboard_stderr("selection is empty"));
        assert!(!is_empty_wayland_clipboard_stderr("permission denied"));
    }

    #[test]
    fn headless_msg_box_answers_ok_without_display() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _restore = EnvRestore::capture(&["WAYLAND_DISPLAY", "DISPLAY"]);
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::remove_var("DISPLAY");
        }
        let mut desktop = LabDesktop::new();
        assert_eq!(desktop.msg_box("hello world", "", 0).unwrap(), "OK");
    }
}


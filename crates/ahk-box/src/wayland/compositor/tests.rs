//! Unit tests for Wayland compositor IPC parsers and scripts.

    use super::*;

    #[test]
    fn parses_hyprland_clients_json_with_geometry_and_pin() {
        let json = r#"[
            {"address": "0x55a1", "title": "Editor", "class": "code", "pid": 1234, "focusHistoryID": 0, "at": [10, 20], "size": [1280, 720], "pinned": true, "hidden": false, "fullscreen": 0},
            {"address": "0x55a2", "title": "Terminal", "class": "kitty", "pid": 5678, "focusHistoryID": 1, "at": [100, 200], "size": [600, 400], "pinned": false, "hidden": false, "fullscreen": 1}
        ]"#;
        let wins = parse_hyprland_clients_rich(json);
        assert_eq!(wins.len(), 2);
        assert_eq!(wins[0].info.title, "Editor");
        assert_eq!(wins[0].info.class, "code");
        assert_eq!(wins[0].info.pid, 1234);
        assert!(wins[0].info.active);
        assert_eq!(wins[0].info.id, 0x55a1);
        assert_eq!(
            wins[0].geometry,
            Some(WindowGeometry { x: 10, y: 20, width: 1280, height: 720 })
        );
        assert_eq!(wins[0].pinned, Some(true));
        assert!(!wins[0].maximized);
        assert!(wins[1].maximized);

        // Hit-test prefers active window on overlap
        let hit = hit_test_windows(&wins, 150, 250).unwrap();
        assert_eq!(hit.title, "Editor");
    }

    #[test]
    fn parses_sway_tree_json_with_rect_opacity_sticky_border() {
        let json = r#"{"id": 1, "nodes": [{"id": 42, "name": "Firefox", "app_id": "firefox", "pid": 9001, "focused": true, "sticky": true, "opacity": 0.8, "border": "none", "rect": {"x": 5, "y": 15, "width": 1000, "height": 800}, "nodes": []}]}"#;
        let wins = parse_sway_tree_rich(json);
        assert_eq!(wins.len(), 1);
        assert_eq!(wins[0].info.id, 42);
        assert_eq!(wins[0].info.title, "Firefox");
        assert_eq!(wins[0].pinned, Some(true));
        assert_eq!(wins[0].opacity, Some(204));
        assert_eq!(wins[0].borderless, Some(true));
        assert_eq!(
            wins[0].geometry,
            Some(WindowGeometry { x: 5, y: 15, width: 1000, height: 800 })
        );
    }

    #[test]
    fn parses_niri_and_kwin_and_cursorpos_json() {
        let niri = r#"[{"id": 7, "title": "Alacritty", "app_id": "Alacritty", "pid": 4444, "is_focused": true, "layout": {"window_size": [900, 600]}}]"#;
        let nw = parse_niri_windows_rich(niri);
        assert_eq!(nw.len(), 1);
        assert_eq!(nw[0].info.id, 7);
        assert!(nw[0].info.active);
        assert_eq!(nw[0].geometry.unwrap().width, 900);

        let kwin = r#"[{"id": 1, "title": "Dolphin", "class": "dolphin", "pid": 7777, "active": true, "x": 10, "y": 20, "width": 800, "height": 500, "minimized": false, "maximized": true, "keepAbove": true, "opacity": 200, "noBorder": true}]"#;
        let kw = parse_kwin_windows_rich(kwin);
        assert_eq!(kw.len(), 1);
        assert_eq!(kw[0].pinned, Some(true));
        assert_eq!(kw[0].opacity, Some(200));
        assert_eq!(kw[0].borderless, Some(true));
        assert!(kw[0].maximized);

        assert_eq!(
            parse_hyprland_cursorpos_json(r#"{"x": 412, "y": 889}"#),
            Some((412, 889))
        );
    }

    #[test]
    fn generates_kwin_scripts_for_window_actions() {
        let win = WindowInfo {
            id: 1,
            title: "Notes".into(),
            class: "kate".into(),
            active: false,
            exe: String::new(),
            pid: 4321,
            text: String::new(),
        };
        let mv = kwin_script_for_action(
            &win,
            KWinAction::Move {
                x: 10,
                y: 20,
                width: 800,
                height: 600,
            },
        )
        .unwrap();
        assert!(mv.contains("w.pid === 4321"));
        assert!(mv.contains("width: 800, height: 600"));
        let pin = kwin_script_for_action(&win, KWinAction::Pin(true)).unwrap();
        assert!(pin.contains("w.keepAbove = true"));
        let op = kwin_script_for_action(&win, KWinAction::Opacity(0.5)).unwrap();
        assert!(op.contains("w.opacity = 0.500"));
        let nb = kwin_script_for_action(&win, KWinAction::Borderless(true)).unwrap();
        assert!(nb.contains("w.noBorder = true"));
    }

    #[test]
    fn parses_gnome_windows_json_and_wmctrl_and_generates_gnome_scripts() {
        let raw = r#"(true, '[{"id":101,"title":"Files","class":"org.gnome.Nautilus","pid":2222,"active":true,"x":30,"y":40,"width":700,"height":500,"above":true,"opacity":180}]')"#;
        let wins = parse_gnome_windows_rich(raw);
        assert_eq!(wins.len(), 1);
        assert_eq!(wins[0].info.id, 101);
        assert_eq!(wins[0].info.title, "Files");
        assert_eq!(wins[0].pinned, Some(true));
        assert_eq!(wins[0].opacity, Some(180));
        assert_eq!(
            wins[0].geometry,
            Some(WindowGeometry { x: 30, y: 40, width: 700, height: 500 })
        );

        let script = gnome_script_for_action(&wins[0].info, "minimize").unwrap();
        assert!(script.contains("w.get_pid() === 2222"));
        assert!(script.contains("w.minimize()"));

        let op = gnome_opacity_script(&wins[0].info, 128).unwrap();
        assert!(op.contains("a.set_opacity(128)"));

        let mv = gnome_move_script(&wins[0].info, 10, 20, 640, 480).unwrap();
        assert!(mv.contains("move_resize_frame(false, 10, 20, 640, 480)"));

        let wmctrl = "0x02a00003  0 3333 host Terminal Window\n";
        let xw = parse_wmctrl_lp(wmctrl);
        assert_eq!(xw.len(), 1);
        assert_eq!(xw[0].id, 0x02a00003);
        assert_eq!(xw[0].pid, 3333);
        assert_eq!(xw[0].title, "Terminal Window");

        assert_eq!(
            parse_kdotool_mouse_location("x:640 y:360 screen:0 window:12345\n"),
            Some((640, 360))
        );
        assert_eq!(
            parse_kdotool_mouse_location("x:1280.4 y:719.6"),
            Some((1280, 720))
        );
        assert_eq!(parse_kdotool_mouse_location("invalid"), None);
    }

    #[test]
    fn parses_compositor_monitors_and_keyboard_layouts() {
        let hypr_mon = r#"[
            {"name": "DP-1", "x": 0, "y": 0, "width": 2560, "height": 1440, "scale": 1.0, "focused": false},
            {"name": "HDMI-A-1", "x": 2560, "y": 0, "width": 3840, "height": 2160, "scale": 2.0, "focused": true}
        ]"#;
        let hm = parse_hyprland_monitors_json(hypr_mon);
        assert_eq!(hm.len(), 2);
        assert!(!hm[0].1);
        assert!(hm[1].1);
        assert_eq!(hm[1].0.name, "HDMI-A-1");
        assert_eq!(hm[1].0.scale, 192);
        assert_eq!(hm[1].0.right - hm[1].0.left, 1920);

        let sway_out = r#"[
            {"name": "eDP-1", "active": true, "focused": true, "scale": 1.5, "rect": {"x": 0, "y": 0, "width": 1920, "height": 1200}},
            {"name": "DP-2", "active": false, "focused": false, "scale": 1.0, "rect": {"x": 0, "y": 0, "width": 1920, "height": 1080}}
        ]"#;
        let sm = parse_sway_outputs_json(sway_out);
        assert_eq!(sm.len(), 1);
        assert!(sm[0].1);
        assert_eq!(sm[0].0.scale, 144);

        assert_eq!(
            parse_cosmic_xkb_config("(model: \"pc105\", layout: \"br,us\")").as_deref(),
            Some("br")
        );
        assert_eq!(
            parse_kxkbrc_layouts("[Layout]\nLayoutList=de,us\nUse=true\n").as_deref(),
            Some("de")
        );
    }

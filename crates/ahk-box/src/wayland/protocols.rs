//! The Wayland protocols that this crate speaks beyond `wayland-protocols`.
//!
//! The definitions are the XML files of the protocols, in `protocols/`, and
//! the code here is generated from them by `wayland-scanner`. Those files
//! carry the MIT licence of their authors, which the AGPL-3.0-only licence of this tree
//! accepts.
//!
//! * `cosmic-toplevel-info-unstable-v1` + `cosmic-workspace-unstable-v1` —
//!   active/maximized/minimized/sticky state and geometry on COSMIC.
//! * `cosmic-toplevel-management-unstable-v1` — activate, close, maximize,
//!   minimize, restore, fullscreen, and sticky control on COSMIC.
//! * `wlr-foreign-toplevel-management-unstable-v1` — listing + state +
//!   activate, close, maximize, minimize, restore, and fullscreen control on
//!   wlroots-based compositors (Sway, Hyprland, Wayfire, Labwc, River, Niri, …).

pub mod client {
    use wayland_client;
    use wayland_client::protocol::*;
    use wayland_protocols::ext::foreign_toplevel_list::v1::client::*;
    use wayland_protocols::ext::workspace::v1::client::*;

    // Each `generate_interfaces!` emits module-private helper items of the
    // same name, so each XML gets its own `__interfaces_*` submodule.
    pub mod __interfaces_workspace {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/cosmic-workspace-unstable-v1.xml");
    }

    pub mod __interfaces_info {
        use super::__interfaces_workspace::*;
        use wayland_client::protocol::__interfaces::*;
        use wayland_protocols::ext::foreign_toplevel_list::v1::client::__interfaces::*;
        use wayland_protocols::ext::workspace::v1::client::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/cosmic-toplevel-info-unstable-v1.xml");
    }

    pub mod __interfaces_management {
        use super::__interfaces_info::*;
        use super::__interfaces_workspace::*;
        use wayland_client::protocol::__interfaces::*;
        use wayland_protocols::ext::workspace::v1::client::__interfaces::*;
        wayland_scanner::generate_interfaces!(
            "protocols/cosmic-toplevel-management-unstable-v1.xml"
        );
    }

    pub mod __interfaces_wlr {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!(
            "protocols/wlr-foreign-toplevel-management-unstable-v1.xml"
        );
    }

    use self::__interfaces_info::*;
    use self::__interfaces_management::*;
    use self::__interfaces_wlr::*;
    use self::__interfaces_workspace::*;

    wayland_scanner::generate_client_code!("protocols/cosmic-toplevel-info-unstable-v1.xml");
    wayland_scanner::generate_client_code!("protocols/cosmic-workspace-unstable-v1.xml");
    wayland_scanner::generate_client_code!("protocols/cosmic-toplevel-management-unstable-v1.xml");
    wayland_scanner::generate_client_code!(
        "protocols/wlr-foreign-toplevel-management-unstable-v1.xml"
    );
}

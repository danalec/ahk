//! The Wayland client of the box.
//!
//! Speaks four Wayland protocols in concert:
//!
//! * `ext-foreign-toplevel-list-v1` — portable read-only window listing.
//! * `zcosmic-toplevel-info-v1` — COSMIC state (active, maximized, minimized,
//!   fullscreen, sticky) and geometry.
//! * `zcosmic-toplevel-manager-v1` — COSMIC window control (activate, close,
//!   maximize, minimize, restore, fullscreen, sticky).
//! * `zwlr-foreign-toplevel-management-unstable-v1` — wlroots listing, state,
//!   and window control (Sway, Hyprland, Wayfire, Labwc, River, Niri, …).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use wayland_client::globals::{BindError, GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_output::{Event as OutputEvent, WlOutput};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{Event as SeatEvent, WlSeat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{Event as HandleEvent, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self, Event as ListEvent, ExtForeignToplevelListV1},
};

use super::protocols::client::{
    zcosmic_toplevel_handle_v1::{Event as CosmicEvent, ZcosmicToplevelHandleV1},
    zcosmic_toplevel_info_v1::{self, Event as CosmicInfoEvent, ZcosmicToplevelInfoV1},
    zcosmic_toplevel_manager_v1::{Event as CosmicManagerEvent, ZcosmicToplevelManagerV1},
    zwlr_foreign_toplevel_handle_v1::{Event as WlrHandleEvent, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{
        self, Event as WlrManagerEvent, ZwlrForeignToplevelManagerV1,
    },
};
use super::{Geometry, Window};
use ahk::desktop::Monitor;

/// State enum values shared by both `zcosmic_toplevel_handle_v1` and
/// `zwlr_foreign_toplevel_handle_v1`.
const STATE_MAXIMIZED: u32 = 0;
const STATE_MINIMIZED: u32 = 1;
const STATE_ACTIVATED: u32 = 2;
const STATE_FULLSCREEN: u32 = 3;
const STATE_STICKY: u32 = 4;

const STATE_TIMEOUT: Duration = Duration::from_millis(250);
const STATE_PACE: Duration = Duration::from_millis(5);

/// Native Wayland client driving `ext-foreign-toplevel-list-v1`, COSMIC, and wlroots globals.
pub struct Client {
    queue: EventQueue<State>,
    state: State,
    /// Stable runtime-local window IDs keyed by compositor identifier for the process lifetime.
    window_ids: BTreeMap<String, i64>,
    next_window_id: i64,
}

impl Client {
    pub fn open() -> Result<Self, String> {
        let conn = Connection::connect_to_env()
            .map_err(|error| format!("cannot connect to the Wayland display: {error}"))?;
        let (globals, queue) = registry_queue_init::<State>(&conn)
            .map_err(|error| format!("cannot read the registry of the compositor: {error}"))?;

        let mut client = Client {
            queue,
            state: State {
                globals: Some(globals),
                ..State::default()
            },
            window_ids: BTreeMap::new(),
            next_window_id: 1,
        };
        client.bind();
        client.refresh()?;
        Ok(client)
    }

    pub fn monitors(&mut self) -> Result<Vec<Monitor>, String> {
        self.refresh()?;
        if !self.state.outputs.is_empty() {
            return Ok(self.state.monitors());
        }
        if let Some(reason) = self.state.outputs_reason.clone() {
            return Err(reason);
        }
        Ok(Vec::new())
    }

    pub fn windows(&mut self) -> Result<Vec<Window>, String> {
        self.refresh()?;
        if self.state.list.is_some() && self.state.info.is_some() {
            self.wait_for_states(true)?;
            return Ok(self.state.windows());
        }
        if self.state.wlr_manager.is_some() {
            self.wait_for_states(false)?;
            return Ok(self.state.wlr_windows());
        }
        if self.state.list.is_some() {
            return Ok(self.state.windows());
        }
        if let Some(reason) = self.state.listing.clone() {
            return Err(reason);
        }
        Ok(Vec::new())
    }

    pub fn windows_with_ids(&mut self) -> Result<Vec<(i64, Window)>, String> {
        let windows = self.windows()?;
        Ok(windows
            .into_iter()
            .map(|window| (self.the_id_of(&window), window))
            .collect())
    }

    pub fn active(&mut self) -> Result<Option<Window>, String> {
        self.refresh()?;
        if self.state.list.is_some() && self.state.info.is_some() {
            self.wait_for_states(true)?;
            if let Some(reason) = self.state.pending_states() {
                return Err(reason);
            }
            return Ok(self.state.active());
        }
        if self.state.wlr_manager.is_some() {
            self.wait_for_states(false)?;
            return Ok(self.state.wlr_active());
        }
        if let Some(reason) = self.state.listing.clone() {
            return Err(reason);
        }
        if let Some(reason) = self.state.focus.clone() {
            return Err(reason);
        }
        Ok(None)
    }

    /// Request a window state transition (`activate`, `close`, `minimize`,
    /// `maximize`, `restore`, `fullscreen`, `hide`, `show`) via
    /// `zcosmic_toplevel_manager_v1` or `zwlr_foreign_toplevel_management_unstable_v1`.
    ///
    /// Returns `Ok(true)` when a native Wayland protocol handled the request,
    /// `Ok(false)` when no matching handle or management protocol is available.
    pub fn set_state(&mut self, title: &str, app_id: &str, state: &str) -> Result<bool, String> {
        self.refresh()?;
        let low = state.to_ascii_lowercase();

        // 1. COSMIC toplevel management protocol
        if let Some(manager) = self.state.cosmic_manager.clone()
            && let Some(handle) = self.state.find_cosmic_handle(title, app_id) {
                let handled = match low.as_str() {
                    "activate" | "show" => {
                        if let Some(seat) = self.state.seat.as_ref() {
                            if low == "show" {
                                manager.unset_minimized(&handle);
                            }
                            manager.activate(&handle, seat);
                            true
                        } else {
                            false
                        }
                    }
                    "close" => {
                        manager.close(&handle);
                        true
                    }
                    "minimize" | "hide" => {
                        manager.set_minimized(&handle);
                        true
                    }
                    "maximize" => {
                        manager.set_maximized(&handle);
                        true
                    }
                    "restore" => {
                        manager.unset_minimized(&handle);
                        manager.unset_maximized(&handle);
                        manager.unset_fullscreen(&handle);
                        true
                    }
                    "fullscreen" => {
                        manager.set_fullscreen(&handle, None);
                        true
                    }
                    _ => false,
                };
                if handled {
                    self.roundtrip()?;
                    return Ok(true);
                }
            }

        // 2. wlroots foreign toplevel management protocol
        if self.state.wlr_manager.is_some()
            && let Some(handle) = self.state.find_wlr_handle(title, app_id) {
                let handled = match low.as_str() {
                    "activate" | "show" => {
                        if let Some(seat) = self.state.seat.as_ref() {
                            if low == "show" {
                                handle.unset_minimized();
                            }
                            handle.activate(seat);
                            true
                        } else {
                            false
                        }
                    }
                    "close" => {
                        handle.close();
                        true
                    }
                    "minimize" | "hide" => {
                        handle.set_minimized();
                        true
                    }
                    "maximize" => {
                        handle.set_maximized();
                        true
                    }
                    "restore" => {
                        handle.unset_minimized();
                        handle.unset_maximized();
                        if handle.version() >= 2 {
                            handle.unset_fullscreen();
                        }
                        true
                    }
                    "fullscreen" if handle.version() >= 2 => {
                        handle.set_fullscreen(None);
                        true
                    }
                    _ => false,
                };
                if handled {
                    self.roundtrip()?;
                    return Ok(true);
                }
            }

        Ok(false)
    }

    /// Pin or unpin (`set_sticky` / `unset_sticky`) a window via
    /// `zcosmic_toplevel_manager_v1` (version >= 3).
    pub fn set_sticky(&mut self, title: &str, app_id: &str, on: bool) -> Result<bool, String> {
        self.refresh()?;
        if let Some(manager) = self.state.cosmic_manager.clone()
            && manager.version() >= 3
                && let Some(handle) = self.state.find_cosmic_handle(title, app_id) {
                    if on {
                        manager.set_sticky(&handle);
                    } else {
                        manager.unset_sticky(&handle);
                    }
                    self.roundtrip()?;
                    return Ok(true);
                }
        Ok(false)
    }

    /// Ask the compositor for the protocols of the windows.
    fn bind(&mut self) {
        let Some(globals) = self.state.globals.take() else {
            return;
        };
        let handle = self.queue.handle();

        // Seat (needed for `activate` requests on COSMIC and wlroots).
        if let Ok(seat) = globals.bind::<WlSeat, _, _>(&handle, 1..=9, ()) {
            self.state.seat = Some(seat);
        }

        // The listing of the windows: the portable one.
        match globals.bind::<ExtForeignToplevelListV1, _, _>(&handle, 1..=1, ()) {
            Ok(list) => self.state.list = Some(list),
            Err(BindError::NotPresent) => {
                self.state.listing = Some(
                    "the compositor does not publish ext_foreign_toplevel_list_v1, so its windows \
                     cannot be listed through Wayland."
                        .to_string(),
                );
            }
            Err(BindError::UnsupportedVersion) => {
                self.state.listing = Some(
                    "the compositor publishes ext_foreign_toplevel_list_v1, but not the version \
                     this runtime speaks."
                        .to_string(),
                );
            }
        }

        // COSMIC toplevel info (state + geometry).
        match globals.bind::<ZcosmicToplevelInfoV1, _, _>(&handle, 2..=3, ()) {
            Ok(info) => self.state.info = Some(info),
            Err(BindError::NotPresent) => {
                self.state.focus = Some(
                    "the compositor does not publish zcosmic_toplevel_info_v1, so it can list \
                     its windows but cannot say which one has the focus."
                        .to_string(),
                );
            }
            Err(BindError::UnsupportedVersion) => {
                self.state.focus = Some(
                    "the compositor publishes zcosmic_toplevel_info_v1, but not the version 2 \
                     that says which window is the active one."
                        .to_string(),
                );
            }
        }

        // COSMIC toplevel management (activate, close, maximize, minimize, sticky).
        if let Ok(manager) = globals.bind::<ZcosmicToplevelManagerV1, _, _>(&handle, 1..=4, ()) {
            self.state.cosmic_manager = Some(manager);
        }

        // wlroots foreign toplevel management (Sway, Hyprland, Wayfire, Labwc, River, Niri).
        if let Ok(wlr) = globals.bind::<ZwlrForeignToplevelManagerV1, _, _>(&handle, 1..=3, ()) {
            self.state.wlr_manager = Some(wlr);
            // When wlroots manager is present, listing and focus are available even without ext/cosmic.
            self.state.listing = None;
            self.state.focus = None;
        }

        // Monitors: one `wl_output` per display.
        let outputs: Vec<(u32, u32)> = globals
            .contents()
            .clone_list()
            .into_iter()
            .filter(|global| global.interface == WlOutput::interface().name)
            .map(|global| (global.name, global.version))
            .collect();
        if outputs.is_empty() {
            self.state.outputs_reason = Some(
                "the compositor does not publish wl_output, so its monitors cannot be read."
                    .to_string(),
            );
        }
        for (name, version) in outputs {
            let output: WlOutput = globals.registry().bind(name, version.min(4), &handle, ());
            let proto_id = output.id().protocol_id();
            self.state.outputs.insert(proto_id, OutputState::default());
            self.state.output_names.insert(name, proto_id);
            self.state.output_proxies.push(output);
        }

        self.state.globals = Some(globals);
    }

    fn the_id_of(&mut self, window: &Window) -> i64 {
        let key = window
            .identifier
            .clone()
            .unwrap_or_else(|| format!("{}|{}", window.app_id, window.title));
        if let Some(id) = self.window_ids.get(&key) {
            return *id;
        }
        let id = self.next_window_id;
        self.next_window_id += 1;
        self.window_ids.insert(key, id);
        id
    }

    fn refresh(&mut self) -> Result<(), String> {
        self.roundtrip()?;
        self.roundtrip()
    }

    fn wait_for_states(&mut self, cosmic: bool) -> Result<(), String> {
        let deadline = Instant::now() + STATE_TIMEOUT;
        while (if cosmic {
            self.state.has_pending_states()
        } else {
            self.state.has_pending_wlr_states()
        }) && Instant::now() < deadline
        {
            std::thread::sleep(STATE_PACE);
            self.roundtrip()?;
        }
        Ok(())
    }

    fn roundtrip(&mut self) -> Result<(), String> {
        self.queue
            .roundtrip(&mut self.state)
            .map_err(|error| format!("the compositor did not answer: {error}"))?;
        Ok(())
    }
}

#[derive(Debug, Default)]
struct State {
    globals: Option<GlobalList>,
    seat: Option<WlSeat>,
    /// Windows from `ext_foreign_toplevel_list_v1`, keyed by ext handle protocol id.
    toplevels: BTreeMap<u32, Toplevel>,
    handles: Vec<ExtForeignToplevelHandleV1>,
    /// Map from `zcosmic_toplevel_handle_v1` protocol id -> `ext` handle protocol id.
    cosmic: BTreeMap<u32, u32>,
    /// Map from `ext` handle protocol id -> `ZcosmicToplevelHandleV1` for control requests.
    cosmic_by_ext: BTreeMap<u32, ZcosmicToplevelHandleV1>,
    cosmic_handles: Vec<ZcosmicToplevelHandleV1>,
    list: Option<ExtForeignToplevelListV1>,
    info: Option<ZcosmicToplevelInfoV1>,
    cosmic_manager: Option<ZcosmicToplevelManagerV1>,
    /// Windows from `zwlr_foreign_toplevel_manager_v1`, keyed by wlr handle protocol id.
    wlr_manager: Option<ZwlrForeignToplevelManagerV1>,
    wlr_toplevels: BTreeMap<u32, Toplevel>,
    wlr_handles: BTreeMap<u32, ZwlrForeignToplevelHandleV1>,
    listing: Option<String>,
    focus: Option<String>,
    outputs: BTreeMap<u32, OutputState>,
    output_names: BTreeMap<u32, u32>,
    output_proxies: Vec<WlOutput>,
    outputs_reason: Option<String>,
}

fn decode_states(states: &[u8]) -> (bool, bool, bool, bool, bool) {
    let mut active = false;
    let mut maximized = false;
    let mut minimized = false;
    let mut fullscreen = false;
    let mut sticky = false;
    for chunk in states.as_chunks::<4>().0 {
        match u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) {
            STATE_MAXIMIZED => maximized = true,
            STATE_MINIMIZED => minimized = true,
            STATE_ACTIVATED => active = true,
            STATE_FULLSCREEN => fullscreen = true,
            STATE_STICKY => sticky = true,
            _ => {}
        }
    }
    (active, maximized, minimized, fullscreen, sticky)
}

fn toplevel_matches(toplevel: &Toplevel, title: &str, app_id: &str) -> bool {
    let title_ok = title.is_empty() || toplevel.title == title;
    let app_ok = app_id.is_empty() || toplevel.app_id.eq_ignore_ascii_case(app_id);
    if !title.is_empty() && !app_id.is_empty() {
        title_ok && app_ok
    } else if !title.is_empty() {
        toplevel.title == title
    } else if !app_id.is_empty() {
        toplevel.app_id.eq_ignore_ascii_case(app_id)
    } else {
        toplevel.active
    }
}

fn find_matching_handle<H: Clone>(
    toplevels: &BTreeMap<u32, Toplevel>,
    handles: &BTreeMap<u32, H>,
    title: &str,
    app_id: &str,
) -> Option<H> {
    for (id, toplevel) in toplevels {
        if toplevel_matches(toplevel, title, app_id)
            && let Some(handle) = handles.get(id)
        {
            return Some(handle.clone());
        }
    }
    // Fallback to title-only match when XWayland app_id/WM_CLASS differs from desktop id.
    if !title.is_empty() {
        for (id, toplevel) in toplevels {
            if toplevel.title == title
                && let Some(handle) = handles.get(id)
            {
                return Some(handle.clone());
            }
        }
    }
    None
}

impl State {
    fn windows(&self) -> Vec<Window> {
        self.toplevels.values().map(Toplevel::window).collect()
    }

    fn active(&self) -> Option<Window> {
        self.toplevels
            .values()
            .find(|toplevel| toplevel.active)
            .map(Toplevel::window)
    }

    fn wlr_windows(&self) -> Vec<Window> {
        self.wlr_toplevels.values().map(Toplevel::window).collect()
    }

    fn wlr_active(&self) -> Option<Window> {
        self.wlr_toplevels
            .values()
            .find(|toplevel| toplevel.active)
            .map(Toplevel::window)
    }

    fn find_cosmic_handle(&self, title: &str, app_id: &str) -> Option<ZcosmicToplevelHandleV1> {
        find_matching_handle(&self.toplevels, &self.cosmic_by_ext, title, app_id)
    }

    fn find_wlr_handle(&self, title: &str, app_id: &str) -> Option<ZwlrForeignToplevelHandleV1> {
        find_matching_handle(&self.wlr_toplevels, &self.wlr_handles, title, app_id)
    }

    fn monitors(&self) -> Vec<Monitor> {
        self.outputs
            .values()
            .filter(|output| output.width > 0 && output.height > 0)
            .map(OutputState::monitor)
            .collect()
    }

    fn has_pending_states(&self) -> bool {
        self.toplevels.values().any(|toplevel| !toplevel.state_seen)
    }

    fn has_pending_wlr_states(&self) -> bool {
        self.wlr_toplevels.values().any(|toplevel| !toplevel.state_seen)
    }

    fn pending_states(&self) -> Option<String> {
        let waiting = self
            .toplevels
            .values()
            .filter(|toplevel| !toplevel.state_seen)
            .count();
        if waiting == 0 {
            return None;
        }
        Some(format!(
            "the compositor did not say the state of {waiting} of the windows, so the window that \
             has the focus is not known."
        ))
    }
}

/// What is known about one window.
#[derive(Debug, Default)]
struct Toplevel {
    identifier: Option<String>,
    title: String,
    app_id: String,
    pending_title: Option<String>,
    pending_app_id: Option<String>,
    active: bool,
    maximized: bool,
    minimized: bool,
    fullscreen: bool,
    sticky: bool,
    geometry: Option<Geometry>,
    state_seen: bool,
}

impl Toplevel {
    fn window(&self) -> Window {
        Window {
            identifier: self.identifier.clone(),
            title: self.title.clone(),
            app_id: self.app_id.clone(),
            active: self.active,
            maximized: self.maximized,
            minimized: self.minimized,
            fullscreen: self.fullscreen,
            sticky: self.sticky,
            geometry: self.geometry,
        }
    }
}

/// What is known about one monitor of the compositor.
#[derive(Debug, Default)]
struct OutputState {
    name: String,
    description: String,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
    scale: i64,
    current: bool,
}

impl OutputState {
    fn monitor(&self) -> Monitor {
        Monitor {
            name: if self.name.is_empty() {
                self.description.clone()
            } else {
                self.name.clone()
            },
            left: self.x,
            top: self.y,
            right: self.x + self.width,
            bottom: self.y + self.height,
            scale: if self.scale > 0 { 96 * self.scale } else { 96 },
        }
    }

    fn take_mode(&mut self, flags: u32, width: i32, height: i32) {
        const CURRENT: u32 = 1;
        if flags & CURRENT != 0 {
            self.width = width as i64;
            self.height = height as i64;
            self.current = true;
        } else if !self.current {
            self.width = width as i64;
            self.height = height as i64;
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &WlSeat,
        _event: SeatEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlOutput, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &WlOutput,
        event: OutputEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let Some(output) = state.outputs.get_mut(&proxy.id().protocol_id()) else {
            return;
        };
        match event {
            OutputEvent::Geometry { x, y, .. } => {
                output.x = x as i64;
                output.y = y as i64;
            }
            OutputEvent::Mode {
                flags,
                width,
                height,
                ..
            } => output.take_mode(flags.into(), width, height),
            OutputEvent::Name { name } => output.name = name,
            OutputEvent::Description { description } => output.description = description,
            OutputEvent::Scale { factor } => output.scale = factor as i64,
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        proxy: &WlRegistry,
        event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => {
                if interface == ExtForeignToplevelListV1::interface().name {
                    let list: ExtForeignToplevelListV1 = proxy.bind(name, version.min(1), qh, ());
                    state.list = Some(list);
                } else if interface == ZcosmicToplevelManagerV1::interface().name {
                    let manager: ZcosmicToplevelManagerV1 = proxy.bind(name, version.min(4), qh, ());
                    state.cosmic_manager = Some(manager);
                } else if interface == ZwlrForeignToplevelManagerV1::interface().name {
                    let manager: ZwlrForeignToplevelManagerV1 =
                        proxy.bind(name, version.min(3), qh, ());
                    state.wlr_manager = Some(manager);
                    state.listing = None;
                    state.focus = None;
                } else if interface == WlSeat::interface().name && state.seat.is_none() {
                    let seat: WlSeat = proxy.bind(name, version.min(9), qh, ());
                    state.seat = Some(seat);
                } else if interface == WlOutput::interface().name
                    && !state.output_names.contains_key(&name)
                {
                    let output: WlOutput = proxy.bind(name, version.min(4), qh, ());
                    let proto_id = output.id().protocol_id();
                    state.outputs.insert(proto_id, OutputState::default());
                    state.output_names.insert(name, proto_id);
                    state.output_proxies.push(output);
                    state.outputs_reason = None;
                }
            }
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(proto_id) = state.output_names.remove(&name) {
                    state.outputs.remove(&proto_id);
                    state.output_proxies.retain(|o| o.id().protocol_id() != proto_id);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for State {
    fn event(
        state: &mut Self,
        _proxy: &ExtForeignToplevelListV1,
        event: ListEvent,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            ListEvent::Toplevel { toplevel } => {
                let id = toplevel.id().protocol_id();
                state.toplevels.entry(id).or_default();
                state.handles.push(toplevel.clone());

                let cosmic = state
                    .info
                    .as_ref()
                    .map(|info| info.get_cosmic_toplevel(&toplevel, qh, ()));
                if let Some(cosmic) = cosmic {
                    state.cosmic.insert(cosmic.id().protocol_id(), id);
                    state.cosmic_by_ext.insert(id, cosmic.clone());
                    state.cosmic_handles.push(cosmic);
                }
            }
            ListEvent::Finished => {}
            _ => {}
        }
    }

    event_created_child!(State, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &ExtForeignToplevelHandleV1,
        event: HandleEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let id = proxy.id().protocol_id();
        let Some(toplevel) = state.toplevels.get_mut(&id) else {
            return;
        };
        let mut closed = false;

        match event {
            HandleEvent::Identifier { identifier } => {
                toplevel.identifier = Some(identifier);
            }
            HandleEvent::Title { title } => {
                toplevel.pending_title = Some(title);
            }
            HandleEvent::AppId { app_id } => {
                toplevel.pending_app_id = Some(app_id);
            }
            HandleEvent::Done => {
                if let Some(title) = toplevel.pending_title.take() {
                    toplevel.title = title;
                }
                if let Some(app_id) = toplevel.pending_app_id.take() {
                    toplevel.app_id = app_id;
                }
            }
            HandleEvent::Closed => {
                closed = true;
            }
            _ => {}
        }

        if closed {
            state.toplevels.remove(&id);
            state.handles.retain(|h| h.id().protocol_id() != id);
            if let Some(cosmic) = state.cosmic_by_ext.remove(&id) {
                let cosmic_id = cosmic.id().protocol_id();
                state.cosmic.remove(&cosmic_id);
                state
                    .cosmic_handles
                    .retain(|h| h.id().protocol_id() != cosmic_id);
                cosmic.destroy();
            }
            proxy.destroy();
        }
    }
}

impl Dispatch<ZcosmicToplevelInfoV1, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &ZcosmicToplevelInfoV1,
        _event: CosmicInfoEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(State, ZcosmicToplevelInfoV1, [
        zcosmic_toplevel_info_v1::EVT_TOPLEVEL_OPCODE => (ZcosmicToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZcosmicToplevelManagerV1, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &ZcosmicToplevelManagerV1,
        _event: CosmicManagerEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZcosmicToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &ZcosmicToplevelHandleV1,
        event: CosmicEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let Some(id) = state.cosmic.get(&proxy.id().protocol_id()).copied() else {
            return;
        };
        let Some(toplevel) = state.toplevels.get_mut(&id) else {
            return;
        };

        if let CosmicEvent::State { state: states } = &event {
            let (active, maximized, minimized, fullscreen, sticky) = decode_states(states);
            toplevel.active = active;
            toplevel.maximized = maximized;
            toplevel.minimized = minimized;
            toplevel.fullscreen = fullscreen;
            toplevel.sticky = sticky;
            toplevel.state_seen = true;
        }

        if let CosmicEvent::Geometry {
            x,
            y,
            width,
            height,
            ..
        } = event
        {
            toplevel.geometry = Some(Geometry {
                x,
                y,
                width,
                height,
            });
        }
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _proxy: &ZwlrForeignToplevelManagerV1,
        event: WlrManagerEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            WlrManagerEvent::Toplevel { toplevel } => {
                let id = toplevel.id().protocol_id();
                let entry = Toplevel {
                    identifier: Some(format!("wlr:{id}")),
                    ..Toplevel::default()
                };
                state.wlr_toplevels.insert(id, entry);
                state.wlr_handles.insert(id, toplevel);
            }
            WlrManagerEvent::Finished => {}
        }
    }

    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &ZwlrForeignToplevelHandleV1,
        event: WlrHandleEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let id = proxy.id().protocol_id();
        let Some(toplevel) = state.wlr_toplevels.get_mut(&id) else {
            return;
        };
        let mut closed = false;
        match event {
            WlrHandleEvent::Title { title } => {
                toplevel.pending_title = Some(title);
            }
            WlrHandleEvent::AppId { app_id } => {
                toplevel.pending_app_id = Some(app_id);
            }
            WlrHandleEvent::State { state: states } => {
                let (active, maximized, minimized, fullscreen, sticky) = decode_states(&states);
                toplevel.active = active;
                toplevel.maximized = maximized;
                toplevel.minimized = minimized;
                toplevel.fullscreen = fullscreen;
                toplevel.sticky = sticky;
                toplevel.state_seen = true;
            }
            WlrHandleEvent::Done => {
                if let Some(title) = toplevel.pending_title.take() {
                    toplevel.title = title;
                }
                if let Some(app_id) = toplevel.pending_app_id.take() {
                    toplevel.app_id = app_id;
                }
            }
            WlrHandleEvent::Closed => {
                closed = true;
            }
            _ => {}
        }
        if closed {
            state.wlr_toplevels.remove(&id);
            if let Some(handle) = state.wlr_handles.remove(&id) {
                handle.destroy();
            } else {
                proxy.destroy();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_cosmic_and_wlr_state_arrays_correctly() {
        let mut bytes = Vec::new();
        for s in [STATE_MAXIMIZED, STATE_ACTIVATED, STATE_STICKY] {
            bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let (active, maximized, minimized, fullscreen, sticky) = decode_states(&bytes);
        assert!(active);
        assert!(maximized);
        assert!(!minimized);
        assert!(!fullscreen);
        assert!(sticky);

        let min_bytes = STATE_MINIMIZED.to_ne_bytes();
        let (active, maximized, minimized, fullscreen, sticky) = decode_states(&min_bytes);
        assert!(!active);
        assert!(!maximized);
        assert!(minimized);
        assert!(!fullscreen);
        assert!(!sticky);
    }

    #[test]
    fn find_matching_handle_falls_back_from_class_mismatch_to_exact_title() {
        let mut toplevels = BTreeMap::new();
        toplevels.insert(
            10,
            Toplevel {
                title: "Document - Editor".into(),
                app_id: "org.example.Editor".into(),
                ..Toplevel::default()
            },
        );
        let mut handles = BTreeMap::new();
        handles.insert(10, "handle-10");

        assert_eq!(
            find_matching_handle(&toplevels, &handles, "Document - Editor", "org.example.Editor"),
            Some("handle-10")
        );
        assert_eq!(
            find_matching_handle(&toplevels, &handles, "Document - Editor", "OtherClass"),
            Some("handle-10")
        );
        assert_eq!(
            find_matching_handle(&toplevels, &handles, "Missing", ""),
            None
        );
    }

    #[test]
    fn the_ids_of_the_windows_are_the_same_from_one_question_to_the_next() {
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return;
        }
        let mut client = match Client::open() {
            Ok(client) => client,
            Err(_) => return,
        };
        let first = match client.windows_with_ids() {
            Ok(windows) => windows,
            Err(reason) if reason.contains("ext_foreign_toplevel_list_v1") => return,
            Err(reason) => panic!("the windows are listed: {reason:?}"),
        };
        let second = client.windows_with_ids().expect("the windows are listed");
        assert_eq!(first.len(), second.len());
        for ((id, window), (other, other_window)) in first.iter().zip(second.iter()) {
            assert_eq!(id, other, "the id of {:?} moved", window.title);
            assert_eq!(window.title, other_window.title);
            assert_ne!(*id, 0, "no window takes the zero of no window");
        }
    }
}

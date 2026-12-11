// Copyright (c) 2026 Dan Alec and contributors
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Native Windows UI Automation (UIA) COM reader for the Apache-2.0 Window Spy.
//!
//! Uses runtime `CoCreateInstance` on `CLSID_CUIAutomation` so the binary keeps
//! zero static imports outside the Windows XP API floor and degrades cleanly on
//! systems without UI Automation installed.

use core::ffi::c_void;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SysFreeString};
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::System::Variant::{VARIANT, VariantClear};
use windows_sys::Win32::UI::WindowsAndMessaging::GetDesktopWindow;
use windows_sys::core::{GUID, HRESULT};

const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;
const VT_BOOL: u16 = 11;

const UIA_VALUE_PATTERN_ID: i32 = 10002;

const CLSID_CUI_AUTOMATION: GUID = GUID {
    data1: 0xff48_dba4,
    data2: 0x60ef,
    data3: 0x4201,
    data4: [0xaa, 0x87, 0x54, 0x10, 0x3e, 0xef, 0x59, 0x4e],
};

const IID_IUI_AUTOMATION: GUID = GUID {
    data1: 0x30cb_e57d,
    data2: 0xd9d0,
    data3: 0x452a,
    data4: [0xab, 0x13, 0x7a, 0xc5, 0xac, 0x48, 0x25, 0xee],
};

const IID_IUI_AUTOMATION_VALUE_PATTERN: GUID = GUID {
    data1: 0xa94c_d8b1,
    data2: 0x0844,
    data3: 0x4cd6,
    data4: [0x9d, 0x2d, 0x64, 0x05, 0x37, 0xab, 0x39, 0xe9],
};

/// Availability property IDs (`UIA_Is*PatternAvailablePropertyId`) and names.
const PATTERN_PROPS: &[(i32, &str)] = &[
    (30031, "Invoke"),
    (30043, "Value"),
    (30041, "Toggle"),
    (30036, "SelectionItem"),
    (30037, "Selection"),
    (30028, "ExpandCollapse"),
    (30040, "Text"),
    (30033, "RangeValue"),
    (30034, "Scroll"),
    (30035, "ScrollItem"),
    (30044, "Window"),
    (30042, "Transform"),
    (30090, "LegacyIAccessible"),
    (30030, "Grid"),
    (30029, "GridItem"),
    (30038, "Table"),
    (30039, "TableItem"),
    (30027, "Dock"),
    (30032, "MultipleView"),
    (30108, "ItemContainer"),
    (30109, "VirtualizedItem"),
];

/// Screen-coordinate rectangle for a UIA element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiaRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl UiaRect {
    pub fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    pub fn is_valid_nonempty(self) -> bool {
        self.width() > 0 && self.height() > 0
    }
}

/// Snapshot of a single Windows UI Automation element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UiaElementInfo {
    pub control_type_id: i32,
    pub control_type: &'static str,
    pub localized_control_type: String,
    pub name: String,
    pub automation_id: String,
    pub class_name: String,
    pub framework_id: String,
    pub aria_role: String,
    pub help_text: String,
    pub item_type: String,
    pub item_status: String,
    pub value: Option<String>,
    pub process_id: i32,
    pub native_hwnd: isize,
    pub is_enabled: bool,
    pub is_offscreen: bool,
    pub has_keyboard_focus: bool,
    pub is_keyboard_focusable: bool,
    pub is_password: bool,
    pub rect: UiaRect,
    pub patterns: Vec<&'static str>,
    pub path_nodes: Vec<String>,
    pub path: String,
}

impl UiaElementInfo {
    /// Multi-line summary of core UIA properties for the spy UI and `--once` CLI.
    pub fn format_multiline(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "Type:         {} ({})\r\n",
            self.control_type, self.control_type_id
        ));
        if !self.localized_control_type.is_empty()
            && !self
                .localized_control_type
                .eq_ignore_ascii_case(self.control_type)
        {
            out.push_str(&format!("Localized:    {}\r\n", self.localized_control_type));
        }
        out.push_str(&format!("Name:         {}\r\n", self.name));
        out.push_str(&format!("AutomationId: {}\r\n", self.automation_id));
        out.push_str(&format!("ClassName:    {}\r\n", self.class_name));
        out.push_str(&format!("Framework:    {}\r\n", self.framework_id));
        if !self.aria_role.is_empty() {
            out.push_str(&format!("AriaRole:     {}\r\n", self.aria_role));
        }
        if let Some(value) = &self.value {
            out.push_str(&format!("Value:        {value}\r\n"));
        }
        out.push_str(&format!(
            "Rect:         x: {} y: {} w: {} h: {}\r\n",
            self.rect.left,
            self.rect.top,
            self.rect.width(),
            self.rect.height()
        ));
        out.push_str(&format!(
            "State:        enabled={} focus={} focusable={} offscreen={}\r\n",
            self.is_enabled,
            self.has_keyboard_focus,
            self.is_keyboard_focusable,
            self.is_offscreen
        ));
        out.push_str(&format!(
            "Handle / PID: hwnd=0x{:X} ({}) pid={}\r\n",
            self.native_hwnd, self.native_hwnd, self.process_id
        ));
        if !self.help_text.is_empty() {
            out.push_str(&format!("HelpText:     {}\r\n", self.help_text));
        }
        if !self.item_type.is_empty() || !self.item_status.is_empty() {
            out.push_str(&format!(
                "Item:         type={:?} status={:?}\r\n",
                self.item_type, self.item_status
            ));
        }
        out
    }

    /// Indented ancestor tree from root window down to the inspected element.
    pub fn format_tree_indented(&self) -> String {
        if self.path_nodes.is_empty() {
            if self.path.is_empty() {
                return "  (root)".to_string();
            }
            return format!("  {}", self.path);
        }
        let mut lines = Vec::with_capacity(self.path_nodes.len());
        for (idx, node) in self.path_nodes.iter().enumerate() {
            if idx == 0 {
                lines.push(node.clone());
            } else {
                let indent = "  ".repeat(idx - 1);
                lines.push(format!("{indent}\u{2514}\u{2500} {node}"));
            }
        }
        lines.join("\r\n")
    }

    /// Detailed path and supported patterns block for the secondary UIA panel.
    pub fn format_tree_and_patterns(&self) -> String {
        let mut out = String::new();
        out.push_str("Patterns: ");
        if self.patterns.is_empty() {
            out.push_str("(none)\r\n\r\n");
        } else {
            out.push_str(&self.patterns.join(", "));
            out.push_str("\r\n\r\n");
        }
        out.push_str("UIA Tree:\r\n");
        out.push_str(&self.format_tree_indented());
        out
    }

    /// Compact copyable selector / summary string for "Copy UIA".
    pub fn format_selector(&self) -> String {
        let mut parts = vec![format!("Type={}", self.control_type)];
        if !self.name.is_empty() {
            parts.push(format!("Name={:?}", self.name));
        }
        if !self.automation_id.is_empty() {
            parts.push(format!("AutomationId={:?}", self.automation_id));
        }
        if !self.class_name.is_empty() {
            parts.push(format!("ClassName={:?}", self.class_name));
        }
        if !self.framework_id.is_empty() {
            parts.push(format!("Framework={:?}", self.framework_id));
        }
        let mut out = parts.join(" ");
        if !self.path.is_empty() {
            out.push_str("\r\nPath: ");
            out.push_str(&self.path);
        }
        out
    }

    /// Compact single-line representation for console `--spy` output.
    pub fn format_one_line(&self) -> String {
        let mut desc = self.control_type.to_string();
        if !self.name.is_empty() {
            desc.push_str(&format!(" {:?}", truncate_text(&self.name, 48)));
        }
        if !self.automation_id.is_empty() {
            desc.push_str(&format!(" id={}", self.automation_id));
        }
        if !self.class_name.is_empty() {
            desc.push_str(&format!(" cls={}", self.class_name));
        }
        desc
    }
}

/// Human-readable name for a Windows UI Automation `ControlTypeId` (`50000..=50040`).
pub fn control_type_name(id: i32) -> &'static str {
    match id {
        50000 => "Button",
        50001 => "Calendar",
        50002 => "CheckBox",
        50003 => "ComboBox",
        50004 => "Edit",
        50005 => "Hyperlink",
        50006 => "Image",
        50007 => "ListItem",
        50008 => "List",
        50009 => "Menu",
        50010 => "MenuBar",
        50011 => "MenuItem",
        50012 => "ProgressBar",
        50013 => "RadioButton",
        50014 => "ScrollBar",
        50015 => "Slider",
        50016 => "Spinner",
        50017 => "StatusBar",
        50018 => "Tab",
        50019 => "TabItem",
        50020 => "Text",
        50021 => "ToolBar",
        50022 => "ToolTip",
        50023 => "Tree",
        50024 => "TreeItem",
        50025 => "Custom",
        50026 => "Group",
        50027 => "Thumb",
        50028 => "DataGrid",
        50029 => "DataItem",
        50030 => "Document",
        50031 => "SplitButton",
        50032 => "Window",
        50033 => "Pane",
        50034 => "Header",
        50035 => "HeaderItem",
        50036 => "Table",
        50037 => "TitleBar",
        50038 => "Separator",
        50039 => "SemanticZoom",
        50040 => "AppBar",
        _ => "Unknown",
    }
}

struct ComPtr(*mut c_void);

impl ComPtr {
    unsafe fn from_raw(ptr: *mut c_void) -> Option<Self> {
        if ptr.is_null() { None } else { Some(Self(ptr)) }
    }

    fn as_ptr(&self) -> *mut c_void {
        self.0
    }

    unsafe fn vtable_slot(&self, slot: usize) -> *mut c_void {
        unsafe {
            let table = *(self.0 as *const *const *mut c_void);
            *table.add(slot)
        }
    }

    unsafe fn query_interface(&self, iid: &GUID) -> Option<Self> {
        type QueryInterfaceFn =
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
        let qi: QueryInterfaceFn = unsafe { std::mem::transmute(self.vtable_slot(0)) };
        let mut out: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { qi(self.0, iid, &mut out) };
        if hr >= 0 {
            unsafe { Self::from_raw(out) }
        } else {
            None
        }
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
            unsafe {
                let release: ReleaseFn = std::mem::transmute(self.vtable_slot(2));
                release(self.0);
            }
        }
    }
}

/// Active `IUIAutomation` session bound to the current thread's COM apartment.
pub struct UiaClient {
    automation: ComPtr,
    walker: Option<ComPtr>,
    owns_com: bool,
}

impl UiaClient {
    /// Initialize COM (MTA) and create a `CUIAutomation` instance.
    pub fn new() -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) };
        let owns_com = if hr >= 0 {
            true
        } else if hr == RPC_E_CHANGED_MODE {
            false
        } else {
            return Err(format!("CoInitializeEx failed: 0x{:08X}", hr as u32));
        };

        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_CUI_AUTOMATION,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_IUI_AUTOMATION,
                &mut raw,
            )
        };
        let Some(automation) = (unsafe { ComPtr::from_raw(raw) }) else {
            if owns_com {
                unsafe { CoUninitialize() };
            }
            return Err(format!("CoCreateInstance(CUIAutomation) failed: 0x{:08X}", hr as u32));
        };
        if hr < 0 {
            drop(automation);
            if owns_com {
                unsafe { CoUninitialize() };
            }
            return Err(format!("CoCreateInstance(CUIAutomation) failed: 0x{:08X}", hr as u32));
        }

        let walker = control_view_walker(&automation);
        Ok(Self {
            automation,
            walker,
            owns_com,
        })
    }

    /// Inspect the UIA element under screen coordinates `(x, y)`.
    pub fn element_from_point(&self, x: i32, y: i32) -> Option<UiaElementInfo> {
        type ElementFromPointFn =
            unsafe extern "system" fn(*mut c_void, POINT, *mut *mut c_void) -> HRESULT;
        let call: ElementFromPointFn =
            unsafe { std::mem::transmute(self.automation.vtable_slot(7)) };
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { call(self.automation.as_ptr(), POINT { x, y }, &mut raw) };
        if hr < 0 {
            return None;
        }
        let elem = unsafe { ComPtr::from_raw(raw) }?;
        Some(self.read_element(&elem))
    }

    /// Inspect the UIA element corresponding to a native window handle (`HWND`).
    pub fn element_from_hwnd(&self, hwnd: isize) -> Option<UiaElementInfo> {
        if hwnd == 0 {
            return None;
        }
        type ElementFromHandleFn =
            unsafe extern "system" fn(*mut c_void, HWND, *mut *mut c_void) -> HRESULT;
        let call: ElementFromHandleFn =
            unsafe { std::mem::transmute(self.automation.vtable_slot(6)) };
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { call(self.automation.as_ptr(), hwnd as HWND, &mut raw) };
        if hr < 0 {
            return None;
        }
        let elem = unsafe { ComPtr::from_raw(raw) }?;
        Some(self.read_element(&elem))
    }

    /// Inspect the currently focused UIA element.
    pub fn focused_element(&self) -> Option<UiaElementInfo> {
        type GetFocusedElementFn =
            unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
        let call: GetFocusedElementFn =
            unsafe { std::mem::transmute(self.automation.vtable_slot(8)) };
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { call(self.automation.as_ptr(), &mut raw) };
        if hr < 0 {
            return None;
        }
        let elem = unsafe { ComPtr::from_raw(raw) }?;
        Some(self.read_element(&elem))
    }

    fn read_element(&self, elem: &ComPtr) -> UiaElementInfo {
        let control_type_id = get_elem_i32(elem, 21);
        let is_password = get_elem_bool(elem, 35);
        let native_hwnd = get_elem_hwnd(elem, 36) as isize;
        let rect = get_elem_rect(elem, 43);

        let mut patterns = Vec::new();
        for &(prop_id, label) in PATTERN_PROPS {
            if get_elem_prop_bool(elem, prop_id) {
                patterns.push(label);
            }
        }

        let value = if !is_password && patterns.contains(&"Value") {
            get_elem_value_pattern(elem)
        } else {
            None
        };

        let path_nodes = self.build_ancestor_nodes(elem);
        let path = path_nodes.join(" > ");

        UiaElementInfo {
            control_type_id,
            control_type: control_type_name(control_type_id),
            localized_control_type: get_elem_bstr(elem, 22),
            name: get_elem_bstr(elem, 23),
            automation_id: get_elem_bstr(elem, 29),
            class_name: get_elem_bstr(elem, 30),
            framework_id: get_elem_bstr(elem, 40),
            aria_role: get_elem_bstr(elem, 45),
            help_text: get_elem_bstr(elem, 31),
            item_type: get_elem_bstr(elem, 37),
            item_status: get_elem_bstr(elem, 42),
            value,
            process_id: get_elem_i32(elem, 20),
            native_hwnd,
            is_enabled: get_elem_bool(elem, 28),
            is_offscreen: get_elem_bool(elem, 38),
            has_keyboard_focus: get_elem_bool(elem, 26),
            is_keyboard_focusable: get_elem_bool(elem, 27),
            is_password,
            rect,
            patterns,
            path_nodes,
            path,
        }
    }

    fn build_ancestor_nodes(&self, elem: &ComPtr) -> Vec<String> {
        let Some(walker) = &self.walker else {
            return Vec::new();
        };
        let desktop = unsafe { GetDesktopWindow() } as isize;
        let mut segments = vec![format_path_node(elem)];
        let mut current: Option<ComPtr> = None;

        for _ in 0..32 {
            let child = current.as_ref().unwrap_or(elem);
            let Some(parent) = get_parent_element(walker, child) else {
                break;
            };
            let parent_hwnd = get_elem_hwnd(&parent, 36) as isize;
            if parent_hwnd != 0 && parent_hwnd == desktop {
                break;
            }
            segments.push(format_path_node(&parent));
            current = Some(parent);
        }

        segments.reverse();
        segments
    }
}

impl Drop for UiaClient {
    fn drop(&mut self) {
        // Release UIA COM interfaces before uninitializing the apartment.
        self.walker.take();
        // Replace automation with a dummy null? Cannot move out in Drop, so drop
        // manually by swapping a zeroed ComPtr via ManuallyDrop or releasing
        // via CoUninitialize after taking walker: better to drop fields cleanly.
        if self.owns_com {
            // SAFETY: Automation COM pointer must be released before CoUninitialize;
            // null out pointer after releasing so ComPtr::drop is a no-op.
            let ptr = core::mem::replace(&mut self.automation.0, std::ptr::null_mut());
            if !ptr.is_null() {
                drop(ComPtr(ptr));
            }
            unsafe { CoUninitialize() };
        }
    }
}

fn control_view_walker(automation: &ComPtr) -> Option<ComPtr> {
    type GetControlViewWalkerFn =
        unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
    let call: GetControlViewWalkerFn = unsafe { std::mem::transmute(automation.vtable_slot(14)) };
    let mut raw: *mut c_void = std::ptr::null_mut();
    let hr = unsafe { call(automation.as_ptr(), &mut raw) };
    if hr >= 0 {
        unsafe { ComPtr::from_raw(raw) }
    } else {
        None
    }
}

fn get_parent_element(walker: &ComPtr, elem: &ComPtr) -> Option<ComPtr> {
    type GetParentFn =
        unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
    let call: GetParentFn = unsafe { std::mem::transmute(walker.vtable_slot(3)) };
    let mut raw: *mut c_void = std::ptr::null_mut();
    let hr = unsafe { call(walker.as_ptr(), elem.as_ptr(), &mut raw) };
    if hr >= 0 {
        unsafe { ComPtr::from_raw(raw) }
    } else {
        None
    }
}

fn format_path_node(elem: &ComPtr) -> String {
    let ct = control_type_name(get_elem_i32(elem, 21));
    let name = get_elem_bstr(elem, 23);
    let aid = get_elem_bstr(elem, 29);
    let mut out = ct.to_string();
    if !name.is_empty() {
        out.push_str(&format!("({:?})", truncate_text(&name, 28)));
    }
    if !aid.is_empty() {
        out.push_str(&format!("[id={}]", truncate_text(&aid, 24)));
    }
    out
}

fn get_elem_i32(elem: &ComPtr, slot: usize) -> i32 {
    type Getter = unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT;
    let call: Getter = unsafe { std::mem::transmute(elem.vtable_slot(slot)) };
    let mut val = 0i32;
    let hr = unsafe { call(elem.as_ptr(), &mut val) };
    if hr >= 0 { val } else { 0 }
}

fn get_elem_bool(elem: &ComPtr, slot: usize) -> bool {
    get_elem_i32(elem, slot) != 0
}

fn get_elem_hwnd(elem: &ComPtr, slot: usize) -> HWND {
    type Getter = unsafe extern "system" fn(*mut c_void, *mut HWND) -> HRESULT;
    let call: Getter = unsafe { std::mem::transmute(elem.vtable_slot(slot)) };
    let mut val: HWND = std::ptr::null_mut();
    let hr = unsafe { call(elem.as_ptr(), &mut val) };
    if hr >= 0 { val } else { std::ptr::null_mut() }
}

fn get_elem_rect(elem: &ComPtr, slot: usize) -> UiaRect {
    type Getter = unsafe extern "system" fn(*mut c_void, *mut RECT) -> HRESULT;
    let call: Getter = unsafe { std::mem::transmute(elem.vtable_slot(slot)) };
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let hr = unsafe { call(elem.as_ptr(), &mut rect) };
    if hr >= 0 {
        UiaRect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    } else {
        UiaRect::default()
    }
}

fn get_elem_bstr(elem: &ComPtr, slot: usize) -> String {
    type Getter = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HRESULT;
    let call: Getter = unsafe { std::mem::transmute(elem.vtable_slot(slot)) };
    let mut bstr: *mut u16 = std::ptr::null_mut();
    let hr = unsafe { call(elem.as_ptr(), &mut bstr) };
    if hr >= 0 {
        unsafe { take_bstr(bstr) }
    } else {
        if !bstr.is_null() {
            unsafe { SysFreeString(bstr.cast()) };
        }
        String::new()
    }
}

fn get_elem_prop_bool(elem: &ComPtr, prop_id: i32) -> bool {
    type GetPropFn = unsafe extern "system" fn(*mut c_void, i32, *mut VARIANT) -> HRESULT;
    let call: GetPropFn = unsafe { std::mem::transmute(elem.vtable_slot(10)) };
    let mut var: VARIANT = unsafe { std::mem::zeroed() };
    let hr = unsafe { call(elem.as_ptr(), prop_id, &mut var) };
    let answer = if hr >= 0 {
        unsafe {
            var.Anonymous.Anonymous.vt == VT_BOOL
                && var.Anonymous.Anonymous.Anonymous.boolVal != 0
        }
    } else {
        false
    };
    unsafe {
        VariantClear(&mut var);
    }
    answer
}

fn get_elem_value_pattern(elem: &ComPtr) -> Option<String> {
    type GetPatternFn = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> HRESULT;
    let call: GetPatternFn = unsafe { std::mem::transmute(elem.vtable_slot(16)) };
    let mut raw: *mut c_void = std::ptr::null_mut();
    let hr = unsafe { call(elem.as_ptr(), UIA_VALUE_PATTERN_ID, &mut raw) };
    if hr < 0 {
        return None;
    }
    let unk = unsafe { ComPtr::from_raw(raw) }?;
    let vp = unsafe { unk.query_interface(&IID_IUI_AUTOMATION_VALUE_PATTERN) }?;
    let val = get_elem_bstr(&vp, 4);
    Some(truncate_text(&val, 512))
}

unsafe fn take_bstr(bstr: *mut u16) -> String {
    if bstr.is_null() {
        return String::new();
    }
    // BSTR stores its byte length in the 4-byte prefix immediately before the buffer.
    let byte_len = unsafe { *(bstr.cast::<u32>().sub(1)) } as usize;
    let len = byte_len / 2;
    let slice = unsafe { std::slice::from_raw_parts(bstr, len) };
    let text = String::from_utf16_lossy(slice);
    unsafe { SysFreeString(bstr.cast()) };
    text
}

fn truncate_text(text: &str, max_chars: usize) -> String {
    let mut end = text.len();
    for (count, (idx, _)) in text.char_indices().enumerate() {
        if count == max_chars {
            end = idx;
            break;
        }
    }
    if end < text.len() {
        format!("{}...", &text[..end])
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_type_names_cover_common_types() {
        assert_eq!(control_type_name(50000), "Button");
        assert_eq!(control_type_name(50004), "Edit");
        assert_eq!(control_type_name(50020), "Text");
        assert_eq!(control_type_name(50030), "Document");
        assert_eq!(control_type_name(50032), "Window");
        assert_eq!(control_type_name(50040), "AppBar");
        assert_eq!(control_type_name(99999), "Unknown");
    }

    #[test]
    fn uia_client_inspects_desktop_on_windows() {
        let client = UiaClient::new().expect("UiaClient should initialize on Windows");
        let desktop = unsafe { GetDesktopWindow() };
        let info = client
            .element_from_hwnd(desktop as isize)
            .or_else(|| client.element_from_point(10, 10))
            .expect("UIA should inspect desktop or point element");
        assert_ne!(info.control_type, "");
        assert!(!info.format_multiline().is_empty());
        assert!(!info.format_selector().is_empty());
        assert!(!info.format_one_line().is_empty());
    }
}

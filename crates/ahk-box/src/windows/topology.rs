//! The topology of a device of the sound.
//!
//! The v1 of Windows Vista and later does not ask the volume of the
//! device for the components that are not the master: it walks the
//! topology of the device and finds the part that is the component, and
//! the control of it.
//!
//! The walk is the one of the `SoundSetGet_FindComponent` of
//! v1.1.37.02:
//!
//! - a `SoundGet, out, Microphone, Volume` walks the topology of the
//!   device that plays, and not of the device that records: the
//!   `Microphone` of the v1 is the part of the microphone of the device
//!   that plays, and not the master of the device that records.
//!
//! The topology is a tree of parts: each part is a connector or a
//! subunit, and the subunits have the parts that come into them and the
//! ones that go out of them. The connector is the one that has the name
//! of the component -- the `KSNODETYPE_MICROPHONE` and the
//! `KSNODETYPE_DESKTOP_MICROPHONE` are the microphone -- and the
//! subunit is the one that has the control.
//!
//! The comparison is the one of the v1: the `KSNODETYPE` of the machine is
//! converted into the type of the component of the mixer
//! (`MIXERLINE_COMPONENTTYPE_*`), and the type of the component is what
//! the search compares.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::core::HRESULT;

use super::com::{self, TheObject};

/// The direction of the part: what comes into the part and what goes
/// out of it.
const THE_IN: u32 = 0;

/// The type of the part: zero is a connector, one is a subunit.
const THE_CONNECTOR: u32 = 0;
const THE_SUBUNIT: u32 = 1;

/// The types of the component of the mixer.
///
/// The numbers are the ones of the `mmeapi.h` of the machine: the ones
/// of the destination begin at zero and the ones of the source at
/// `0x1000`.
pub const DST_SPEAKERS: u32 = 0x0004;
pub const DST_HEADPHONES: u32 = 0x0005;
pub const SRC_UNDEFINED: u32 = 0x1000;
pub const SRC_DIGITAL: u32 = 0x1001;
pub const SRC_LINE: u32 = 0x1002;
pub const SRC_MICROPHONE: u32 = 0x1003;
pub const SRC_SYNTHESIZER: u32 = 0x1004;
pub const SRC_COMPACTDISC: u32 = 0x1005;
pub const SRC_TELEPHONE: u32 = 0x1006;
pub const SRC_PCSPEAKER: u32 = 0x1007;
pub const SRC_ANALOG: u32 = 0x1008;
pub const SRC_AUXILIARY: u32 = 0x1009;
pub const SRC_WAVEOUT: u32 = 0x100A;

/// A part of the topology of a device.
struct ThePart {
    part: TheObject,
}

impl ThePart {
    /// The type of the part: the connector or the subunit.
    fn the_type(&self) -> Option<u32> {
        unsafe {
            type GetPartType = unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT;
            let get: GetPartType = std::mem::transmute(self.part.the_method(6));
            let mut kind: u32 = 0;
            let answer = get(self.part.pointer, &mut kind);
            if answer < 0 {
                return None;
            }
            Some(kind)
        }
    }

    /// The name of the type of the part, and the `KSNODETYPE` of the machine.
    fn the_sub_type(&self) -> Option<windows_sys::core::GUID> {
        unsafe {
            type GetSubType = unsafe extern "system" fn(*mut c_void, *mut windows_sys::core::GUID)
                -> HRESULT;
            let get: GetSubType = std::mem::transmute(self.part.the_method(7));
            let mut number: windows_sys::core::GUID = std::mem::zeroed();
            let answer = get(self.part.pointer, &mut number);
            if answer < 0 {
                return None;
            }
            Some(number)
        }
    }

    /// The parts that come into this part, or the ones that go out of
    /// it.
    ///
    /// The two calls of the machine do not take the direction: the `In`
    /// and the `Out` are different methods of the `IPart`, the tenth and
    /// the eleventh.
    fn the_parts(&self, direction: u32) -> Vec<ThePart> {
        let mut found = Vec::new();
        unsafe {
            type EnumParts = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
            let index = if direction == THE_IN { 10 } else { 11 };
            let enumerate: EnumParts = std::mem::transmute(self.part.the_method(index));
            let mut list: *mut c_void = null_mut();
            let answer = enumerate(self.part.pointer, &mut list);
            if answer < 0 || list.is_null() {
                return found;
            }
            // The list is given back to the machine only after the parts
            // were read: each part of the list is an object that the
            // machine counts, and the list is the owner of them.
            let table = *(list as *const *const *mut c_void);
            type GetCount = unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT;
            let count_of: GetCount = std::mem::transmute(*table.add(3));
            let mut count: u32 = 0;
            if count_of(list, &mut count) < 0 {
                return found;
            }
            type GetPart = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT;
            let part_of: GetPart = std::mem::transmute(*table.add(4));
            for index in 0..count {
                let mut pointer: *mut c_void = null_mut();
                if part_of(list, index, &mut pointer) < 0 || pointer.is_null() {
                    continue;
                }
                found.push(ThePart {
                    part: TheObject { pointer },
                });
            }
            // The list is given back: the parts that it had have a
            // count of use of each one, and the list loses its own.
            type Release = unsafe extern "system" fn(*mut c_void) -> u32;
            let release: Release = std::mem::transmute(*table.add(2));
            release(list);
        }
        found
    }

    /// The control of the part, when the part has it.
    ///
    /// The control is one of the shapes of the COM: the volume of a level
    /// (`IAudioVolumeLevel`) or the mute (`IAudioMute`).
    fn the_control(&self, interface: &windows_sys::core::GUID) -> Option<TheObject> {
        the_control_of_the_part(self.part.pointer, interface)
    }
}

/// The control of a part, from its raw pointer.
///
/// The function takes the raw pointer and does not let it go: the
/// connector that the search keeps is borrowed, and a temporary object
/// that let it go in the `Drop` would make its count short.
fn the_control_of_the_part(
    pointer: *mut c_void,
    interface: &windows_sys::core::GUID,
) -> Option<TheObject> {
    unsafe {
        type Activate = unsafe extern "system" fn(
            *mut c_void,
            u32,
            *const windows_sys::core::GUID,
            *mut *mut c_void,
        ) -> HRESULT;
        // The method 13 of the `IPart` is the `Activate`.
        let table = *(pointer as *const *const *mut c_void);
        let activate: Activate = std::mem::transmute(*table.add(13));
        let mut control: *mut c_void = null_mut();
        let answer = activate(
            pointer,
            // The v1 opens the control with the `CLSCTX_ALL`.
            0x17,
            interface,
            &mut control,
        );
        if answer < 0 || control.is_null() {
            return None;
        }
        Some(TheObject { pointer: control })
    }
}

/// The search of a component in the topology of a device.
///
/// The search is the one of the `SoundComponentSearch` of the v1.1.37.02:
/// the type of the component that is searched for, and the control that is
/// asked for.
pub struct TheSearch {
    /// The type of the component of the mixer that is searched for.
    pub wanted: u32,
    /// The shape of the control that is asked for, and `None` when the
    /// search is only by the component.
    pub control: Option<windows_sys::core::GUID>,
    /// The control that was found, and what the search gives back.
    pub found: Option<TheObject>,
    /// The connector of the type that is searched for, when it was found.
    ///
    /// The mute of a component lives in the connector, and the volume of it
    /// lives in the subunit: the two are searched for.
    connector: Option<*mut c_void>,
    /// How many components of the type searched for were found.
    pub count: u32,
    /// The search by the number of the component, and not by the type.
    ///
    /// The v2 names a component by its place in the list: the
    /// `SoundGetVolume("1")` is the first component of the topology.
    /// When it is `Some(N)`, the search counts all the components and
    /// stops at the N-th, whatever the type of it is.
    pub by_index: Option<u32>,
    /// Whether the component was found, even without its control.
    ///
    /// The v2 tells the component that is not there from the component that
    /// is there and has no control: the first is "Component not found" and
    /// the second is "Component doesn't support this control type".
    pub component_found: bool,
}

/// The type of the component of the mixer that the `KSNODETYPE` of the
/// machine is.
///
/// The map is the one of the `SoundSetGet_ComponentType` of the v1.1.37.02:
/// the microphone is the `KSNODETYPE_MICROPHONE` and the
/// `KSNODETYPE_DESKTOP_MICROPHONE`, and every component has its own.
pub fn the_component_type_of(sub_type: &windows_sys::core::GUID) -> u32 {
    use windows_sys::Win32::Media::KernelStreaming::{
        KSCATEGORY_AUDIO, KSNODETYPE_ANALOG_CONNECTOR, KSNODETYPE_CD_PLAYER,
        KSNODETYPE_DESKTOP_MICROPHONE, KSNODETYPE_LEGACY_AUDIO_CONNECTOR,
        KSNODETYPE_LINE_CONNECTOR, KSNODETYPE_MICROPHONE, KSNODETYPE_PHONE_LINE,
        KSNODETYPE_SPDIF_INTERFACE, KSNODETYPE_SPEAKER, KSNODETYPE_SYNTHESIZER,
        KSNODETYPE_TELEPHONE,
    };
    let same = |one: &windows_sys::core::GUID, other: &windows_sys::core::GUID| {
        one.data1 == other.data1
            && one.data2 == other.data2
            && one.data3 == other.data3
            && one.data4 == other.data4
    };
    if same(sub_type, &KSNODETYPE_MICROPHONE) || same(sub_type, &KSNODETYPE_DESKTOP_MICROPHONE) {
        SRC_MICROPHONE
    } else if same(sub_type, &KSNODETYPE_LEGACY_AUDIO_CONNECTOR)
        || same(sub_type, &KSCATEGORY_AUDIO)
        || same(sub_type, &KSNODETYPE_SPEAKER)
    {
        SRC_WAVEOUT
    } else if same(sub_type, &KSNODETYPE_CD_PLAYER) {
        SRC_COMPACTDISC
    } else if same(sub_type, &KSNODETYPE_SYNTHESIZER) {
        SRC_SYNTHESIZER
    } else if same(sub_type, &KSNODETYPE_LINE_CONNECTOR) {
        SRC_LINE
    } else if same(sub_type, &KSNODETYPE_TELEPHONE) || same(sub_type, &KSNODETYPE_PHONE_LINE) {
        SRC_TELEPHONE
    } else if same(sub_type, &KSNODETYPE_ANALOG_CONNECTOR) {
        SRC_ANALOG
    } else if same(sub_type, &KSNODETYPE_SPDIF_INTERFACE) {
        SRC_DIGITAL
    } else {
        SRC_UNDEFINED
    }
}

/// Walks the topology of the device and finds the component.
///
/// The topology begins at the connector zero of the device, and the
/// search follows the parts that come into it: the `Microphone` of the
/// v1 is the part of the microphone, and not the master of the device
/// that records.
pub fn the_component_of_the_device(
    device: &TheObject,
    wanted: u32,
    control: Option<windows_sys::core::GUID>,
) -> Option<TheObject> {
    let mut search = TheSearch {
        wanted,
        control,
        found: None,
        connector: None,
        count: 0,
        by_index: None,
        component_found: false,
    };
    if !the_search_of_the_device(device, &mut search) {
        return None;
    }
    search.found
}

/// The component of the device by its place in the list.
///
/// The v2 names a component by its number: the `SoundGetVolume("1")` is
/// the first component of the topology. The answer tells the component
/// that is not there from the component that is there and has no control.
///
/// Measured on the binary of v2.0.33: the `SoundGetVolume("1")` of a
/// device whose first component has no volume refuses with
/// "Component doesn't support this control type", and the
/// `SoundGetVolume("2")` refuses with "Component not found".
///
/// The answer is `None` when the topology does not open; `Some((false, _))`
/// when the component is not there; `Some((true, None))` when it is there
/// and has no control; and `Some((true, Some(control)))` when it is there
/// with the control.
pub fn the_component_of_the_device_by_index(
    device: &TheObject,
    index: u32,
    control: Option<windows_sys::core::GUID>,
) -> Option<(bool, Option<TheObject>)> {
    let mut search = TheSearch {
        wanted: SRC_UNDEFINED,
        control,
        found: None,
        connector: None,
        count: 0,
        by_index: Some(index),
        component_found: false,
    };
    if !the_search_of_the_device(device, &mut search) {
        return None;
    }
    Some((search.component_found, search.found))
}

/// Opens the topology of the device and walks it with the search.
///
/// The topology begins at the connector zero of the device, and the
/// search follows the parts that come into it: the `Microphone` of the
/// v1 is the part of the microphone, and not the master of the device
/// that records.
fn the_search_of_the_device(device: &TheObject, search: &mut TheSearch) -> bool {
    // The topology of the device: the machine gives its shape and the
    // connector zero.
    let topology = unsafe {
        // The `Activate` of the `IMMDevice` takes five arguments: the
        // object, the number of the shape, the context, the parameters
        // of the activation and the place of the answer.
        type Activate = unsafe extern "system" fn(
            *mut c_void,
            *const windows_sys::core::GUID,
            u32,
            *mut c_void,
            *mut *mut c_void,
        ) -> HRESULT;
        let activate: Activate = std::mem::transmute(device.the_method(3));
        let mut pointer: *mut c_void = null_mut();
        // The number of the shape is kept before the call: the
        // `IIDFromString` gives a new number every time, and the call
        // needs the same number during its whole life.
        let Some(number) = com::the_interface_of_the_topology().ok() else {
            return false;
        };
        let answer = activate(
            device.pointer,
            &number,
            // The v1 opens the topology with the `CLSCTX_ALL`: the
            // topology is an object that the machine gives, and not a
            // class that is instantiated.
            0x17, // CLSCTX_ALL
            null_mut(),
            &mut pointer,
        );
        if answer < 0 || pointer.is_null() {
            return false;
        }
        TheObject { pointer }
    };
    // The connector zero of the device, and the part where the search
    // begins.
    let connector = unsafe {
        type GetConnector = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT;
        // The method 4 of the `IDeviceTopology` is the `GetConnector`.
        let get: GetConnector = std::mem::transmute(topology.the_method(4));
        let mut pointer: *mut c_void = null_mut();
        let answer = get(topology.pointer, 0, &mut pointer);
        if answer < 0 || pointer.is_null() {
            return false;
        }
        TheObject { pointer }
    };
    // The flow of the connector: what comes into the device and what goes
    // out of it.
    let flow = unsafe {
        type GetDataFlow = unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT;
        // The method 4 of the `IConnector` is the `GetDataFlow`.
        let get: GetDataFlow = std::mem::transmute(connector.the_method(4));
        let mut flow: u32 = 0;
        let answer = get(connector.pointer, &mut flow);
        if answer < 0 {
            return false;
        }
        flow
    };
    // The part on the other side of the connector: it is by it that the
    // search begins. The `GetConnectedTo` gives a connector, and not a
    // part: the v1 asks the connector for the shape of the part.
    let root = unsafe {
        type GetConnectedTo = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
        // The method 8 of the `IConnector` is the `GetConnectedTo`.
        let get: GetConnectedTo = std::mem::transmute(connector.the_method(8));
        let mut pointer: *mut c_void = null_mut();
        let answer = get(connector.pointer, &mut pointer);
        if answer < 0 || pointer.is_null() {
            return false;
        }
        // The part is the other shape of the connector: the search uses
        // it and does not need its own shape.
        type QueryInterface = unsafe extern "system" fn(
            *mut c_void,
            *const windows_sys::core::GUID,
            *mut *mut c_void,
        ) -> HRESULT;
        // The `QueryInterface` is the method 0 of the `IUnknown`.
        let table = *(pointer as *const *const *mut c_void);
        let ask: QueryInterface = std::mem::transmute(*table.add(0));
        let mut part: *mut c_void = null_mut();
        let Some(shape) = com::the_interface_of_the_part().ok() else {
            return false;
        };
        let answer = ask(pointer, &shape, &mut part);
        if answer < 0 || part.is_null() {
            return false;
        }
        TheObject { pointer: part }
    };
    // The direction of the search: the v1 uses the `In` when the flow of
    // the connector is the `In`, and the `Out` when the flow is the `Out`.
    the_part_is_searched(&ThePart { part: root }, search, flow);
    // The connector that the search kept is given back to the machine by
    // the `Drop` of the object: the count of one more was made when it was
    // kept.
    if let Some(connector) = search.connector {
        drop(TheObject { pointer: connector });
    }
    true
}

/// Walks the parts and finds the component.
///
/// The search is the one of the `SoundSetGet_FindComponent` of
/// v1.1.37.02: the parts that come into the part are seen one by one,
/// and the connector whose type is the one that is wanted counts a
/// component. The subunit that has that connector is the one that has
/// the control, and this is why the search gives the control to it.
fn the_part_is_searched(part: &ThePart, search: &mut TheSearch, direction: u32) -> bool {
    let parts = part.the_parts(direction);
    let count = parts.len();
    for child in &parts {
        match child.the_type() {
            Some(THE_CONNECTOR) => {
                let Some(sub_type) = child.the_sub_type() else {
                    continue;
                };
                let the_type_matches = match search.by_index {
                    Some(_) => the_component_type_of(&sub_type) != SRC_UNDEFINED,
                    None => the_component_type_of(&sub_type) == search.wanted,
                };
                if the_type_matches {
                    search.count += 1;
                    let reached = match search.by_index {
                        Some(n) => search.count == n,
                        None => search.count == 1,
                    };
                    if reached {
                        search.component_found = true;
                        // The connector that was found is the one that
                        // gives the subunit that controls it: the search
                        // goes back and asks the control of the subunit
                        // that has the connector.
                        //
                        // And the connector is the one that has its mute:
                        // measured on the binary of v2.0.33, the
                        // `SoundGetMute("Microphone")` answers one, and the
                        // mute lives in the connector.
                        // The count of one more: the part that has the
                        // connector is given back to the machine when the
                        // way back of the search ends, and the pointer
                        // stays.
                        child.part.the_object_is_counted();
                        search.connector = Some(child.part.pointer);
                        return true;
                    }
                }
            }
            Some(THE_SUBUNIT) => {
                // The subunit that has the connector is the one that has
                // the control: the v1 asks the control of it, and only
                // the first time that it is found.
                //
                // And the v1 asks the control only of the first
                // subunit that has a connector: when the subunit has
                // more than one part, the controls that are further back
                // are the ones of the master, and not the ones of the
                // component.
                if !the_part_is_searched(child, search, direction) {
                    continue;
                }
                if let Some(interface) = search.control {
                    if search.found.is_none() {
                        search.found = child.the_control(&interface);
                    }
                    // The mute lives in the connector, and the volume in
                    // the subunit.
                    if search.found.is_none() {
                        if let Some(connector) = search.connector {
                            search.found = the_control_of_the_part(connector, &interface);
                        }
                    }
                    if count > 1 {
                        search.control = None;
                    }
                }
                return true;
            }
            _ => {}
        }
    }
    false
}

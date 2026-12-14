//! The sound of a Mac: its devices, its volume and its mute.
//!
//! The names of the devices are read with CoreAudio: the machine is an
//! object of the sound, it holds the devices, and two of them are the ones
//! the person chose -- the one that plays and the one that records. The
//! selectors and the shape of the address are the ones `objc2-core-audio`
//! generated from the headers of the SDK.
//!
//! The volume and the mute are the ones of the system, and the system is
//! asked with AppleScript: `get volume settings` answers one line with the
//! three volumes and the mute of the output, and `set volume` writes one of
//! them. The microphone has a volume and no mute that the system tells.
//!
//! Nothing here has run on a Mac.

use std::ffi::c_void;
use std::process::Command;

use super::ffi as f;
use super::tools;

/// Read a property of an object of the sound into a block.
fn the_property_of(object: f::AudioObjectID, selector: u32, scope: u32, out: &mut [u8]) -> Result<usize, String> {
    let address = f::AudioObjectPropertyAddress {
        selector,
        scope,
        element: f::AUDIO_ELEMENT_MAIN,
    };
    let mut size = out.len() as u32;
    let status = unsafe {
        f::AudioObjectGetPropertyData(
            object,
            &address,
            0,
            std::ptr::null(),
            &mut size,
            out.as_mut_ptr().cast::<c_void>(),
        )
    };
    if status != 0 {
        return Err(format!(
            "the sound of the machine did not answer: CoreAudio answered {status}"
        ));
    }
    Ok(size as usize)
}

/// The device the person chose: the one that plays, or the one that records.
fn the_default_device(input: bool) -> Result<f::AudioObjectID, String> {
    let mut device = [0u8; 4];
    the_property_of(
        f::AUDIO_SYSTEM_OBJECT,
        if input { f::AUDIO_DEFAULT_INPUT } else { f::AUDIO_DEFAULT_OUTPUT },
        f::AUDIO_SCOPE_GLOBAL,
        &mut device,
    )?;
    Ok(f::AudioObjectID::from_ne_bytes(device))
}

/// The devices of the machine.
fn the_devices() -> Result<Vec<f::AudioObjectID>, String> {
    // The room is sixty-four devices, and the size that comes back says how
    // many were read.
    let mut block = [0u8; 4 * 64];
    let read = the_property_of(f::AUDIO_SYSTEM_OBJECT, f::AUDIO_DEVICES, f::AUDIO_SCOPE_GLOBAL, &mut block)?;
    Ok(block[..read.min(block.len())]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&device| f::AudioObjectID::from_ne_bytes(device))
        .filter(|device| *device != 0)
        .collect())
}

/// The name of a device.
fn the_name_of(device: f::AudioObjectID) -> Result<String, String> {
    // The name is a string of CoreFoundation that the caller releases.
    let mut pointer = [0u8; std::mem::size_of::<usize>()];
    the_property_of(device, f::AUDIO_NAME, f::AUDIO_SCOPE_GLOBAL, &mut pointer)?;
    let string = usize::from_ne_bytes(pointer) as f::CFStringRef;
    if string.is_null() {
        return Err(format!("the device {device} of the sound has no name."));
    }
    let length = unsafe { f::CFStringGetLength(string) };
    let mut units = vec![0u16; length.max(0) as usize];
    if length > 0 {
        unsafe {
            f::CFStringGetCharacters(string, f::CFRange { location: 0, length }, units.as_mut_ptr());
        }
    }
    unsafe { f::CFRelease(string.cast()) };
    Ok(String::from_utf16_lossy(&units))
}

/// The names of the sound devices of the machine: the one that plays and
/// the one that records.
///
/// The empty text is the one the machine does not have: a Mac with no
/// microphone answers nothing for the one that records, and it is not a
/// failure of the question about the one that plays.
pub fn the_device_names() -> Result<(String, String), String> {
    let playback = the_default_device(false)?;
    let record = the_default_device(true).unwrap_or(0);
    let playback = if playback == 0 { String::new() } else { the_name_of(playback)? };
    let record = if record == 0 { String::new() } else { the_name_of(record)? };
    Ok((playback, record))
}

/// The device a text names, and the reason when the machine has none.
///
/// The empty text is the device that plays. A name is the first device
/// whose name begins with it, and the case does not matter -- the way the
/// dialect reads it.
pub fn the_device_named(device: &str) -> Result<String, String> {
    let wanted = device.trim().to_ascii_lowercase();
    if wanted.is_empty() {
        let (playback, _) = the_device_names()?;
        return Ok(playback);
    }
    let device = the_device_with_the_name(device).map_err(|_| "Component not found.".to_string())?;
    the_name_of(device)
}

/// The device of the machine whose name begins with the text.
///
/// The case does not matter -- the way the dialect reads it.
fn the_device_with_the_name(name: &str) -> Result<f::AudioObjectID, String> {
    let wanted = name.trim().to_ascii_lowercase();
    for device in the_devices()? {
        let name = the_name_of(device).unwrap_or_default();
        if name.to_ascii_lowercase().starts_with(&wanted) {
            return Ok(device);
        }
    }
    Err(format!(
        "the machine has no device of the sound named {name:?}"
    ))
}

/// Resolve a device selector (empty/`"0"` = default output/input, 1-based numeric
/// index, or case-insensitive name prefix) to its CoreAudio `AudioObjectID`.
fn resolve_device_id(device: &str, input: bool) -> Result<f::AudioObjectID, String> {
    let wanted = device.trim();
    if wanted.is_empty() || wanted == "0" {
        let system = the_default_device(input)?;
        if system == 0 {
            return Err("the machine has no device of the sound".to_string());
        }
        return Ok(system);
    }
    let devices = the_devices()?;
    if let Ok(number) = wanted.parse::<u32>() {
        return number
            .checked_sub(1)
            .and_then(|idx| devices.get(idx as usize))
            .copied()
            .ok_or_else(|| {
                format!(
                    "the machine has {} devices of the sound, and there is no device {number}",
                    devices.len()
                )
            });
    }
    the_device_with_the_name(wanted)
}

/// Validate that the requested CoreAudio device exists and can be opened.
pub fn the_mixer_of_the_device(device: &str, input: bool) -> Result<(), String> {
    resolve_device_id(device, input).map(|_| ())
}

/// Read an `f32` property from a CoreAudio device for a given scope and element.
fn get_f32_property(
    object: f::AudioObjectID,
    selector: u32,
    scope: u32,
    element: u32,
) -> Result<f32, String> {
    let address = f::AudioObjectPropertyAddress {
        selector,
        scope,
        element,
    };
    let mut value = 0.0f32;
    let mut size = std::mem::size_of::<f32>() as u32;
    let status = unsafe {
        f::AudioObjectGetPropertyData(
            object,
            &address,
            0,
            std::ptr::null(),
            &mut size,
            std::ptr::from_mut(&mut value).cast::<c_void>(),
        )
    };
    if status != 0 {
        return Err(format!(
            "CoreAudio refused to read float property {selector:#x} (status {status})"
        ));
    }
    Ok(value)
}

/// Write an `f32` property to a CoreAudio device for a given scope and element.
fn set_f32_property(
    object: f::AudioObjectID,
    selector: u32,
    scope: u32,
    element: u32,
    value: f32,
) -> Result<(), String> {
    let address = f::AudioObjectPropertyAddress {
        selector,
        scope,
        element,
    };
    let status = unsafe {
        f::AudioObjectSetPropertyData(
            object,
            &address,
            0,
            std::ptr::null(),
            std::mem::size_of::<f32>() as u32,
            std::ptr::from_ref(&value).cast::<c_void>(),
        )
    };
    if status != 0 {
        return Err(format!(
            "CoreAudio refused to write float property {selector:#x} (status {status})"
        ));
    }
    Ok(())
}

/// Read a CoreAudio device's volume (`0.0..=100.0`) via virtual main volume or
/// per-channel scalar volume.
fn coreaudio_device_volume(device: f::AudioObjectID, input: bool) -> Result<f64, String> {
    let scope = if input {
        f::AUDIO_SCOPE_INPUT
    } else {
        f::AUDIO_SCOPE_OUTPUT
    };
    if let Ok(scalar) =
        get_f32_property(device, f::AUDIO_VIRTUAL_MAIN_VOLUME, scope, f::AUDIO_ELEMENT_MAIN)
    {
        return Ok((f64::from(scalar) * 100.0).clamp(0.0, 100.0));
    }
    for element in [f::AUDIO_ELEMENT_MAIN, 1, 2] {
        if let Ok(scalar) = get_f32_property(device, f::AUDIO_VOLUME_SCALAR, scope, element) {
            return Ok((f64::from(scalar) * 100.0).clamp(0.0, 100.0));
        }
    }
    Err("the CoreAudio device does not expose a scalar volume control".to_string())
}

/// Set a CoreAudio device's volume (`0.0..=100.0`) via virtual main volume or
/// per-channel scalar volume (setting both stereo channels when main fails).
fn set_coreaudio_device_volume(
    device: f::AudioObjectID,
    input: bool,
    volume: f64,
) -> Result<(), String> {
    let scope = if input {
        f::AUDIO_SCOPE_INPUT
    } else {
        f::AUDIO_SCOPE_OUTPUT
    };
    let scalar = (volume.clamp(0.0, 100.0) / 100.0) as f32;
    if set_f32_property(
        device,
        f::AUDIO_VIRTUAL_MAIN_VOLUME,
        scope,
        f::AUDIO_ELEMENT_MAIN,
        scalar,
    )
    .is_ok()
    {
        return Ok(());
    }
    if set_f32_property(device, f::AUDIO_VOLUME_SCALAR, scope, f::AUDIO_ELEMENT_MAIN, scalar)
        .is_ok()
    {
        return Ok(());
    }
    let ch1 = set_f32_property(device, f::AUDIO_VOLUME_SCALAR, scope, 1, scalar).is_ok();
    let ch2 = set_f32_property(device, f::AUDIO_VOLUME_SCALAR, scope, 2, scalar).is_ok();
    if ch1 || ch2 {
        return Ok(());
    }
    Err("the CoreAudio device does not expose a writable scalar volume control".to_string())
}

/// Read a CoreAudio device's mute state via `kAudioDevicePropertyMute`.
fn coreaudio_device_muted(device: f::AudioObjectID, input: bool) -> Result<bool, String> {
    let scope = if input {
        f::AUDIO_SCOPE_INPUT
    } else {
        f::AUDIO_SCOPE_OUTPUT
    };
    for element in [f::AUDIO_ELEMENT_MAIN, 1, 2] {
        if let Ok(muted) = get_u32_property(device, f::AUDIO_MUTE, scope, element) {
            return Ok(muted != 0);
        }
    }
    Err("the CoreAudio device does not expose mute control".to_string())
}

/// Write a CoreAudio device's mute state via `kAudioDevicePropertyMute`.
fn set_coreaudio_device_muted(
    device: f::AudioObjectID,
    input: bool,
    muted: bool,
) -> Result<(), String> {
    let scope = if input {
        f::AUDIO_SCOPE_INPUT
    } else {
        f::AUDIO_SCOPE_OUTPUT
    };
    let val = u32::from(muted);
    if set_u32_property(device, f::AUDIO_MUTE, scope, f::AUDIO_ELEMENT_MAIN, val).is_ok() {
        return Ok(());
    }
    let ch1 = set_u32_property(device, f::AUDIO_MUTE, scope, 1, val).is_ok();
    let ch2 = set_u32_property(device, f::AUDIO_MUTE, scope, 2, val).is_ok();
    if ch1 || ch2 {
        return Ok(());
    }
    Err("the CoreAudio device does not expose writable mute control".to_string())
}

/// The line the system answers about its volume.
fn the_settings() -> Result<String, String> {
    let output = Command::new("osascript")
        .arg("-e")
        .arg("get volume settings")
        .output()
        .map_err(|error| format!("the volume of the machine cannot be read: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "the volume of the machine cannot be read: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Run a script that sets a volume or a mute.
fn the_script_is_run(script: &str) -> Result<(), String> {
    let output = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|error| format!("the volume of the machine cannot be set: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "the volume of the machine cannot be set: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

/// The volume of the output or of the input, from nought to a hundred.
///
/// The component is the one the script names: the "Microphone" asks for the
/// input, and anything else for the output.
pub fn the_volume(component: &str) -> Result<f64, String> {
    let line = the_settings()?;
    let volume = if tools::the_input_is_asked(component) {
        tools::the_input_volume_in(&line)
    } else {
        tools::the_volume_in(&line).map(|settings| settings.output)
    };
    volume
        .map(f64::from)
        .ok_or_else(|| "the system answered no volume for the component.".to_string())
}

/// Set the volume of the output or of the input, from nought to a hundred.
pub fn the_volume_is_set(component: &str, volume: f64) -> Result<(), String> {
    let whole = volume.round().clamp(0.0, 100.0) as u8;
    if tools::the_input_is_asked(component) {
        the_script_is_run(&tools::the_input_volume_script(whole))
    } else {
        the_script_is_run(&format!("set volume output volume {whole}"))
    }
}

/// Write a 32-bit property of an audio object (e.g. `kAudioDevicePropertyMute`).
fn set_u32_property(
    object: f::AudioObjectID,
    selector: u32,
    scope: u32,
    element: u32,
    value: u32,
) -> Result<(), String> {
    let address = f::AudioObjectPropertyAddress {
        selector,
        scope,
        element,
    };
    let status = unsafe {
        f::AudioObjectSetPropertyData(
            object,
            &address,
            0,
            std::ptr::null(),
            std::mem::size_of::<u32>() as u32,
            std::ptr::from_ref(&value).cast::<c_void>(),
        )
    };
    if status != 0 {
        return Err(format!(
            "CoreAudio refused to write property {selector:#x} (status {status})"
        ));
    }
    Ok(())
}

/// Read a 32-bit property of an audio object for a specific channel element.
fn get_u32_property(
    object: f::AudioObjectID,
    selector: u32,
    scope: u32,
    element: u32,
) -> Result<u32, String> {
    let address = f::AudioObjectPropertyAddress {
        selector,
        scope,
        element,
    };
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        f::AudioObjectGetPropertyData(
            object,
            &address,
            0,
            std::ptr::null(),
            &mut size,
            std::ptr::from_mut(&mut value).cast::<c_void>(),
        )
    };
    if status != 0 {
        return Err(format!(
            "CoreAudio refused to read property {selector:#x} (status {status})"
        ));
    }
    Ok(value)
}

/// Read the mute state of the default input (microphone) device via CoreAudio
/// `kAudioDevicePropertyMute`, probing element 0 (main) then channel 1.
fn the_input_is_muted() -> Result<bool, String> {
    let device = the_default_device(true)?;
    if device == 0 {
        return Err("the machine has no microphone device".to_string());
    }
    for element in [f::AUDIO_ELEMENT_MAIN, 1] {
        if let Ok(muted) = get_u32_property(device, f::AUDIO_MUTE, f::AUDIO_SCOPE_INPUT, element) {
            return Ok(muted != 0);
        }
    }
    Err("the default microphone device does not expose CoreAudio mute control".to_string())
}

/// Set the mute state of the default input (microphone) device via CoreAudio
/// `kAudioDevicePropertyMute`, probing element 0 (main) then channel 1.
fn the_input_is_muted_to(muted: bool) -> Result<(), String> {
    let device = the_default_device(true)?;
    if device == 0 {
        return Err("the machine has no microphone device".to_string());
    }
    let val = u32::from(muted);
    for element in [f::AUDIO_ELEMENT_MAIN, 1] {
        if set_u32_property(device, f::AUDIO_MUTE, f::AUDIO_SCOPE_INPUT, element, val).is_ok() {
            return Ok(());
        }
    }
    Err("the default microphone device does not expose CoreAudio mute control".to_string())
}

/// Whether the output or microphone is muted.
pub fn the_output_is_muted(component: &str) -> Result<bool, String> {
    if tools::the_input_is_asked(component) {
        return the_input_is_muted();
    }
    tools::the_volume_in(&the_settings()?)
        .map(|settings| settings.muted)
        .ok_or_else(|| "the system answered no mute for the output.".to_string())
}

/// Mute or unmute the output or microphone.
pub fn the_output_is_muted_to(component: &str, muted: bool) -> Result<(), String> {
    if tools::the_input_is_asked(component) {
        return the_input_is_muted_to(muted);
    }
    let line = the_settings()?;
    let output = tools::the_volume_in(&line)
        .map(|settings| settings.output)
        .unwrap_or(0);
    the_script_is_run(&tools::the_volume_script(output, muted))
}

/// The volume of the device that the component names (`0.0..=100.0`), supporting
/// both the default system device and any non-default CoreAudio device by name
/// or 1-based index.
pub fn the_volume_of_the_device(device: &str, component: &str) -> Result<f64, String> {
    let input = tools::the_part_of_the_v2(component)? == tools::ThePart::TheInput;
    let id = resolve_device_id(device, input)?;
    if let Ok(vol) = coreaudio_device_volume(id, input) {
        return Ok(vol);
    }
    if the_default_device(input).ok() == Some(id) {
        return the_volume(component);
    }
    Err("the CoreAudio device does not expose a readable volume control".to_string())
}

/// Set the volume of any CoreAudio device (`0.0..=100.0`).
pub fn the_volume_of_the_device_is_set(
    device: &str,
    component: &str,
    volume: f64,
) -> Result<(), String> {
    let input = tools::the_part_of_the_v2(component)? == tools::ThePart::TheInput;
    let id = resolve_device_id(device, input)?;
    if set_coreaudio_device_volume(id, input, volume).is_ok() {
        return Ok(());
    }
    if the_default_device(input).ok() == Some(id) {
        return the_volume_is_set(component, volume);
    }
    Err("the CoreAudio device does not expose a writable volume control".to_string())
}

/// Whether any CoreAudio device (default or non-default) is muted.
pub fn the_mute_of_the_device(device: &str, component: &str) -> Result<bool, String> {
    let input = tools::the_part_of_the_v2(component)? == tools::ThePart::TheInput;
    let id = resolve_device_id(device, input)?;
    if let Ok(muted) = coreaudio_device_muted(id, input) {
        return Ok(muted);
    }
    if the_default_device(input).ok() == Some(id) {
        return the_output_is_muted(component);
    }
    Err("the CoreAudio device does not expose mute control".to_string())
}

/// Mute or unmute any CoreAudio device (default or non-default).
pub fn the_mute_of_the_device_is_set(
    device: &str,
    component: &str,
    muted: bool,
) -> Result<(), String> {
    let input = tools::the_part_of_the_v2(component)? == tools::ThePart::TheInput;
    let id = resolve_device_id(device, input)?;
    if set_coreaudio_device_muted(id, input, muted).is_ok() {
        return Ok(());
    }
    if the_default_device(input).ok() == Some(id) {
        return the_output_is_muted_to(component, muted);
    }
    Err("the CoreAudio device does not expose writable mute control".to_string())
}

/// Direct v1 helper: read volume of any device (output or microphone).
pub fn the_v1_volume_of_device(device: &str, input: bool) -> Result<f64, String> {
    let id = resolve_device_id(device, input)?;
    if let Ok(vol) = coreaudio_device_volume(id, input) {
        return Ok(vol);
    }
    if the_default_device(input).ok() == Some(id) {
        return the_volume(if input { "Microphone" } else { "" });
    }
    Err("the CoreAudio device does not expose a readable volume control".to_string())
}

/// Direct v1 helper: set volume of any device (output or microphone).
pub fn the_v1_volume_of_device_is_set(device: &str, input: bool, volume: f64) -> Result<(), String> {
    let id = resolve_device_id(device, input)?;
    if set_coreaudio_device_volume(id, input, volume).is_ok() {
        return Ok(());
    }
    if the_default_device(input).ok() == Some(id) {
        return the_volume_is_set(if input { "Microphone" } else { "" }, volume);
    }
    Err("the CoreAudio device does not expose a writable volume control".to_string())
}

/// Direct v1 helper: read mute state of any device (output or microphone).
pub fn the_v1_mute_of_device(device: &str, input: bool) -> Result<bool, String> {
    let id = resolve_device_id(device, input)?;
    if let Ok(muted) = coreaudio_device_muted(id, input) {
        return Ok(muted);
    }
    if the_default_device(input).ok() == Some(id) {
        return the_output_is_muted(if input { "Microphone" } else { "" });
    }
    Err("the CoreAudio device does not expose mute control".to_string())
}

/// Direct v1 helper: set mute state of any device (output or microphone).
pub fn the_v1_mute_of_device_is_set(device: &str, input: bool, muted: bool) -> Result<(), String> {
    let id = resolve_device_id(device, input)?;
    if set_coreaudio_device_muted(id, input, muted).is_ok() {
        return Ok(());
    }
    if the_default_device(input).ok() == Some(id) {
        return the_output_is_muted_to(if input { "Microphone" } else { "" }, muted);
    }
    Err("the CoreAudio device does not expose writable mute control".to_string())
}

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
        .chunks_exact(4)
        .map(|device| f::AudioObjectID::from_ne_bytes([device[0], device[1], device[2], device[3]]))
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
    for device in the_devices()? {
        let name = the_name_of(device).unwrap_or_default();
        if name.to_ascii_lowercase().starts_with(&wanted) {
            return Ok(name);
        }
    }
    Err("Component not found.".to_string())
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

/// Whether the output is muted. The system does not tell a mute of the
/// microphone, and the question about one is refused with the reason.
pub fn the_output_is_muted(component: &str) -> Result<bool, String> {
    if tools::the_input_is_asked(component) {
        return Err(
            "the system of a Mac does not say whether the microphone is muted: only the output \
             has a mute."
                .to_string(),
        );
    }
    tools::the_volume_in(&the_settings()?)
        .map(|settings| settings.muted)
        .ok_or_else(|| "the system answered no mute for the output.".to_string())
}

/// Mute the output, or unmute it.
pub fn the_output_is_muted_to(component: &str, muted: bool) -> Result<(), String> {
    if tools::the_input_is_asked(component) {
        return Err(
            "the system of a Mac has no mute of the microphone to set: only the output has one."
                .to_string(),
        );
    }
    let line = the_settings()?;
    let output = tools::the_volume_in(&line)
        .map(|settings| settings.output)
        .unwrap_or(0);
    the_script_is_run(&tools::the_volume_script(output, muted))
}

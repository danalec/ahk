//! `Sound` trait implementation, FreeBSD mixer parsers, and tone synthesis.

use super::*;

/// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
/// AppleScript, and the mixer of PulseAudio is not there.
#[cfg_attr(target_os = "macos", allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// The part of the sound of the mixer that a component names.
///
/// The mixer of the box has a sink -- what plays -- and a source -- what
/// records. The master of the device is the sink, and the microphone is
/// the source.
///
pub(super) enum ThePart {
    /// The sink of the mixer: the master of the device.
    TheSink,
    /// The source of the mixer: the microphone.
    TheSource,
}

/// The part of the sound that the component of the v1 names.
///
/// The v1 treats the "Master" and the "Speakers" as the master of the
/// device, and the "Microphone" is the part that records. The "Wave" is
/// the component that the machine has and that has no control at all:
/// measured on the binary of v1.1.37.02, the `SoundGet, out, Wave, Volume`
/// answers the empty text and the `ErrorLevel` is "Component Doesn't
/// Support This Control Type".
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_part_of_the_v1(component: &str) -> Result<ThePart, ahk::desktop::SoundFailure> {    let wanted = component.trim().to_ascii_lowercase();
    // The name of a component may carry the number of the instance after
    // a colon: the "Microphone:2" is the second microphone.
    let wanted = wanted.split(':').next().unwrap_or_default();
    match wanted {
        "" | "master" | "speakers" => Ok(ThePart::TheSink),
        "microphone" => Ok(ThePart::TheSource),
        "wave" => Err(ahk::desktop::SoundFailure::NoControl),
        _ => Err(ahk::desktop::SoundFailure::NoComponent),
    }
}

/// The part of the sound that the component of the v2 names.
///
/// The component of the v2 is the master of the device -- the empty text
/// -- or the "Microphone". Every other name is a component that the mixer
/// of the machine does not have, and the v2 refuses it with the phrase of
/// its own: the `SoundGetVolume("Master")` of the binary of v2.0.33
/// refuses with "Component not found".
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_part_of_the_v2(component: &str) -> Result<ThePart, String> {
    let wanted = component.trim().to_ascii_lowercase();
    let wanted = wanted.split(':').next().unwrap_or_default();
    match wanted {
        "" => Ok(ThePart::TheSink),
        "microphone" => Ok(ThePart::TheSource),
        _ => Err("Component not found".to_string()),
    }
}

/// The number of the device of the mixer, when the text is one.
///
/// The v1 names the device of the sound by its number -- its place in the
/// list of every device of the machine -- and the tree of the box writes
/// it with a `#` in front, so that a number is not confused with the name
/// of a device. The two are the same place, and the count begins at one.
///
/// WHY the number wins over the name: a device of the mixer whose name is
/// a number is read as the number of it, and the Windows reads it the
/// same way.
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
pub(super) fn the_number_of_the_device(device: &str) -> Option<&str> {
    let text = device.strip_prefix('#').unwrap_or(device);
    if text.is_empty() || !text.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    Some(text)
}

/// Whether the control that the name asks for is the mute.
///
/// The control of the v1 is the "Volume" or the "Mute", and the empty text
/// is the volume: measured on the binary of v1.1.37.02, the
/// `SoundGet, out` without a component and without a control answers the
/// volume of the master, and the `SoundGet, out, , Mute` answers the mute
/// of the master.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_mute_is_asked(control: &str) -> Result<bool, ahk::desktop::SoundFailure> {
    let control = control.trim().to_ascii_lowercase();
    if matches!(control.as_str(), "" | "volume" | "vol") {
        return Ok(false);
    }
    if control == "mute" {
        return Ok(true);
    }
    Err(ahk::desktop::SoundFailure::NoControl)
}

impl ahk::desktop::Sound for LabDesktop {
    fn sound_control(
        &mut self,
        component: &str,
        control: &str,
        device: &str,
    ) -> Result<ahk::desktop::SoundControl, ahk::desktop::SoundFailure> {
        #[cfg(target_os = "macos")]
        {
            use crate::macos::tools::TheSoundControl;
            // The names of the v1 ask for a control of a component: the
            // master is the output of the machine and the microphone is
            // its input.
            let wanted = crate::macos::tools::the_sound_control(component, control)?;
            let input = matches!(
                wanted,
                TheSoundControl::Volume { input: true } | TheSoundControl::Mute { input: true }
            );
            crate::macos::sound::the_mixer_of_the_device(device, input)
                .map_err(|_| ahk::desktop::SoundFailure::NoMixer)?;
            match wanted {
                TheSoundControl::Volume { .. } => {
                    crate::macos::sound::the_v1_volume_of_device(device, input)
                        .map(ahk::desktop::SoundControl::Volume)
                        .map_err(|_| ahk::desktop::SoundFailure::NoSetting)
                }
                TheSoundControl::Mute { .. } => {
                    crate::macos::sound::the_v1_mute_of_device(device, input)
                        .map(ahk::desktop::SoundControl::Switch)
                        .map_err(|_| ahk::desktop::SoundFailure::NoSetting)
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The names of the v1 ask for a control of a component: the master
        // is the sink of the mixer and the microphone is its source.
        let part = the_part_of_the_v1(component)?;
        let is_the_mute = the_mute_is_asked(control)?;
        // The device of the system is the default sink or the default
        // source, and the mixer of a device that the machine does not have
        // cannot be opened.
        let name = self
            .the_device_of_the_mixer(part, device)
            .map_err(|_| ahk::desktop::SoundFailure::NoMixer)?;
        if is_the_mute {
            Ok(ahk::desktop::SoundControl::Switch(
                self.the_mute_of_the_mixer(part, &name)
                    .map_err(|_| ahk::desktop::SoundFailure::NoSetting)?,
            ))
        } else {
            Ok(ahk::desktop::SoundControl::Volume(
                self.the_volume_of_the_mixer(part, &name)
                    .map_err(|_| ahk::desktop::SoundFailure::NoSetting)?,
            ))
        }
        }
    }

    fn sound_control_is_set(
        &mut self,
        component: &str,
        control: &str,
        value: f64,
        device: &str,
    ) -> Result<(), ahk::desktop::SoundFailure> {
        #[cfg(target_os = "macos")]
        {
            use crate::macos::tools::TheSoundControl;
            let wanted = crate::macos::tools::the_sound_control(component, control)?;
            let input = matches!(
                wanted,
                TheSoundControl::Volume { input: true } | TheSoundControl::Mute { input: true }
            );
            crate::macos::sound::the_mixer_of_the_device(device, input)
                .map_err(|_| ahk::desktop::SoundFailure::NoMixer)?;
            match wanted {
                TheSoundControl::Volume { .. } => {
                    crate::macos::sound::the_v1_volume_of_device_is_set(device, input, value)
                        .map_err(|_| ahk::desktop::SoundFailure::NoChange)
                }
                TheSoundControl::Mute { .. } => {
                    crate::macos::sound::the_v1_mute_of_device_is_set(device, input, value != 0.0)
                        .map_err(|_| ahk::desktop::SoundFailure::NoChange)
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
        let part = the_part_of_the_v1(component)?;
        let is_the_mute = the_mute_is_asked(control)?;
        let name = self
            .the_device_of_the_mixer(part, device)
            .map_err(|_| ahk::desktop::SoundFailure::NoMixer)?;
        if is_the_mute {
            self.the_mute_of_the_mixer_is_set(part, &name, value != 0.0)
                .map_err(|_| ahk::desktop::SoundFailure::NoChange)
        } else {
            self.the_volume_of_the_mixer_is_set(part, &name, value)
                .map_err(|_| ahk::desktop::SoundFailure::NoChange)
        }
        }
    }

    fn sound_interface_of_the_device(
        &mut self,
        _device: &str,
        _interface: &str,
    ) -> Result<u64, String> {
        Ok(0)
    }
    fn sound_device_named(&mut self, device: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        { crate::macos::sound::the_device_named(device).map(Some) }
        #[cfg(not(target_os = "macos"))]
        {
        for kind in ["sinks", "sources"] {
            let listing = self.pactl(&["list", kind])?;
            // The description of a device comes after its name.
            let mut matched = false;
            for line in listing.lines() {
                let Some((key, value)) = line.split_once(':') else {
                    continue;
                };
                match key.trim() {
                    "Name" => matched = value.trim() == device,
                    "Description" if matched => {
                        return Ok(Some(value.trim().to_string()));
                    }
                    _ => {}
                }
            }
        }
        Ok(None)
            }
    }

    fn sound_device_names(&mut self) -> Result<(String, String), String> {
        #[cfg(target_os = "macos")]
        { crate::macos::sound::the_device_names() }
        #[cfg(not(target_os = "macos"))]
        {
        // The mixer of the session knows the device that plays and the one
        // that records, and the name it publishes for them is the long one
        // -- "Radeon High Definition Audio Controller Digital Stereo (HDMI)"
        // -- the way v2 names the device of Windows.
        let plays = self.the_description_of("sinks", "get-default-sink")?;
        let records = self.the_description_of("sources", "get-default-source")?;
        Ok((plays, records))
            }
    }
    fn sound_volume(&mut self, device: &str, component: &str) -> Result<f64, String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::sound::the_volume_of_the_device(device, component)
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The component of the v2 is the master of the device -- the empty
        // text -- or the microphone, and every other name is a component
        // that the mixer of the machine does not have.
        let part = the_part_of_the_v2(component)?;
        let name = self.the_device_of_the_mixer(part, device)?;
        self.the_volume_of_the_mixer(part, &name)
            }
    }

    fn sound_set_volume(
        &mut self,
        device: &str,
        component: &str,
        volume: f64,
    ) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::sound::the_volume_of_the_device_is_set(device, component, volume)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let part = the_part_of_the_v2(component)?;
        let name = self.the_device_of_the_mixer(part, device)?;
        self.the_volume_of_the_mixer_is_set(part, &name, volume)
            }
    }

    fn sound_muted(&mut self, device: &str, component: &str) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::sound::the_mute_of_the_device(device, component)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let part = the_part_of_the_v2(component)?;
        let name = self.the_device_of_the_mixer(part, device)?;
        self.the_mute_of_the_mixer(part, &name)
            }
    }

    fn sound_set_muted(
        &mut self,
        device: &str,
        component: &str,
        muted: bool,
    ) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::sound::the_mute_of_the_device_is_set(device, component, muted)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let part = the_part_of_the_v2(component)?;
        let name = self.the_device_of_the_mixer(part, device)?;
        self.the_mute_of_the_mixer_is_set(part, &name, muted)
            }
    }

    fn sound_play(&mut self, path: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            // The tool of the system is `afplay`, and it plays the file of
            // the sound and waits for the end of it.
            let output = Command::new("afplay")
                .arg(path)
                .output()
                .map_err(|error| format!("the mixer could not play {path:?}: {error}"))?;
            if !output.status.success() {
                return Err(format!(
                    "the mixer could not play {path:?}: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            Ok(format!("played {path:?}"))
        }
        #[cfg(not(target_os = "macos"))]
        {
            #[cfg(target_os = "freebsd")]
            {
                // Try installed audio players on FreeBSD (`paplay`, `pw-play`, `play`, `aplay`).
                for player in ["paplay", "pw-play", "play", "aplay"] {
                    match Command::new(player).arg(path).output() {
                        Ok(output) if output.status.success() => {
                            return Ok(format!("played {path:?}"));
                        }
                        Ok(output) => {
                            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                            if !err.is_empty() {
                                return Err(format!("the mixer could not play {path:?}: {err}"));
                            }
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(error) => return Err(error.to_string()),
                    }
                }
                Err(
                    "playing audio files on FreeBSD requires `paplay`, `pw-play`, `play` (sox), \
                     or `aplay`, none of which were found in PATH."
                        .to_string(),
                )
            }
            #[cfg(not(target_os = "freebsd"))]
            {
                let command = format!("paplay {}", shell_quote(path));
                let output = Command::new("sh")
                    .arg("-c")
                    .arg(&command)
                    .output()
                    .map_err(|error| error.to_string())?;
                if !output.status.success() {
                    return Err(format!(
                        "the mixer could not play {path:?}: {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    ));
                }
                Ok(format!("played {path:?}"))
            }
        }
    }

    fn sound_beep(&mut self, frequency: f64, duration_ms: u64) -> Result<String, String> {
        // The tone of v2 comes out of the speaker of the machine. The box
        // has no speaker of its own: the tone is written as a sound file
        // and the mixer of the session plays it.
        #[cfg(target_os = "macos")]
        let path = format!(
            "{}/ahk-tone-{}.wav",
            std::env::temp_dir().to_string_lossy(),
            millis()
        );
        #[cfg(not(target_os = "macos"))]
        let path = format!("/tmp/ahk-tone-{}.wav", millis());
        std::fs::write(&path, tone(frequency, duration_ms)).map_err(|error| error.to_string())?;
        let played = self.sound_play(&path);
        let _ = std::fs::remove_file(&path);
        played.map(|played| format!("{played}, a tone of {frequency} hertz"))
    }
}


impl LabDesktop {
    /// The sound device that the script asks about.
    ///
    /// The device of the system is the default device of the mixer, a
    /// number is the device of that number, and a name is the device of
    /// that name.
    ///
    /// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
    /// AppleScript, and the mixer of PulseAudio is not there.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    fn sink(&mut self, device: &str) -> Result<String, String> {
        if device.is_empty() {
            return Ok("@DEFAULT_SINK@".to_string());
        }
        let sinks = self.sinks()?;
        if let Some(number) = the_number_of_the_device(device) {
            let index: usize = number
                .parse()
                .map_err(|_| format!("the sound device {device:?} is not a number"))?;
            return sinks.get(index.saturating_sub(1)).cloned().ok_or_else(|| {
                format!(
                    "the mixer has {} devices, and there is no #{index}",
                    sinks.len()
                )
            });
        }
        if sinks.iter().any(|sink| sink == device) {
            return Ok(device.to_string());
        }
        Err(format!(
            "the mixer has no sound device named {device:?}: it has {}",
            sinks.join(", ")
        ))
    }

    /// The sound devices of the mixer, in the order of the mixer.
    ///
    /// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
    /// AppleScript, and the mixer of PulseAudio is not there.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    fn sinks(&mut self) -> Result<Vec<String>, String> {
        let output = self.pactl(&["list", "sinks", "short"])?;
        Ok(output
            .lines()
            .filter_map(|line| {
                let mut parts = line.split('\t');
                let _index = parts.next()?;
                parts.next().map(|name| name.to_string())
            })
            .collect())
    }

    /// The sound source that the script asks about.
    ///
    /// The source of the system is the default source of the mixer, a
    /// number is the source of that number, and a name is the source of
    /// that name.
    ///
    /// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
    /// AppleScript, and the mixer of PulseAudio is not there.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    fn source(&mut self, device: &str) -> Result<String, String> {
        if device.is_empty() {
            return Ok("@DEFAULT_SOURCE@".to_string());
        }
        let sources = self.sources()?;
        if let Some(number) = the_number_of_the_device(device) {
            let index: usize = number
                .parse()
                .map_err(|_| format!("the sound source {device:?} is not a number"))?;
            return sources.get(index.saturating_sub(1)).cloned().ok_or_else(|| {
                format!(
                    "the mixer has {} sources, and there is no #{index}",
                    sources.len()
                )
            });
        }
        if sources.iter().any(|source| source == device) {
            return Ok(device.to_string());
        }
        Err(format!(
            "the mixer has no sound source named {device:?}: it has {}",
            sources.join(", ")
        ))
    }

    /// The sound sources of the mixer, in the order of the mixer.
    ///
    /// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
    /// AppleScript, and the mixer of PulseAudio is not there.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    fn sources(&mut self) -> Result<Vec<String>, String> {
        let output = self.pactl(&["list", "sources", "short"])?;
        Ok(output
            .lines()
            .filter_map(|line| {
                let mut parts = line.split('\t');
                let _index = parts.next()?;
                parts.next().map(|name| name.to_string())
            })
            .collect())
    }

    /// The device of the mixer that the script asks about.
    ///
    /// The sink is what plays and the source is what records, and the
    /// device of the system is the default one of them.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_device_of_the_mixer(
        &mut self,
        part: ThePart,
        device: &str,
    ) -> Result<String, String> {
        #[cfg(target_os = "freebsd")]
        {
            let _ = part;
            let trimmed = device.trim();
            if trimmed.is_empty() || trimmed == "0" || trimmed == "1" {
                return Ok("/dev/mixer".to_string());
            }
            if let Ok(n) = trimmed.parse::<u32>() {
                return Ok(format!("/dev/mixer{}", n.saturating_sub(1)));
            }
            Ok(trimmed.to_string())
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            match part {
                ThePart::TheSink => self.sink(device),
                ThePart::TheSource => self.source(device),
            }
        }
    }

    /// The volume of the sink or of the source of the mixer.
    ///
    /// The mixer answers with a line like
    /// "Volume: front-left: 64881 /  99% / -0.26 dB,  front-right: ...".
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_volume_of_the_mixer(&mut self, part: ThePart, name: &str) -> Result<f64, String> {
        #[cfg(target_os = "freebsd")]
        {
            let control = match part {
                ThePart::TheSink => "vol",
                ThePart::TheSource => "mic",
            };
            let output = freebsd_mixer_run(name, &["-o", &format!("{control}.volume")])?;
            freebsd_mixer_volume(&output).ok_or_else(|| {
                format!("the FreeBSD mixer volume is not readable: {:?}", output.trim())
            })
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            let command = match part {
                ThePart::TheSink => "get-sink-volume",
                ThePart::TheSource => "get-source-volume",
            };
            let output = self.pactl(&[command, name])?;
            let head = output.split('%').next().unwrap_or_default();
            let percent = head.rsplit('/').next().unwrap_or_default().trim();
            percent
                .parse()
                .map_err(|_| format!("the volume of {name} is not a number: {:?}", output.trim()))
        }
    }

    /// Whether the sink or the source of the mixer is muted.
    ///
    /// The mixer answers with "Mute: yes" or with "Mute: no".
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_mute_of_the_mixer(&mut self, part: ThePart, name: &str) -> Result<bool, String> {
        #[cfg(target_os = "freebsd")]
        {
            let control = match part {
                ThePart::TheSink => "vol",
                ThePart::TheSource => "mic",
            };
            let output = freebsd_mixer_run(name, &["-o", &format!("{control}.mute")])?;
            freebsd_mixer_muted(&output).ok_or_else(|| {
                format!("the FreeBSD mixer mute state is not readable: {:?}", output.trim())
            })
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            let command = match part {
                ThePart::TheSink => "get-sink-mute",
                ThePart::TheSource => "get-source-mute",
            };
            let output = self.pactl(&[command, name])?;
            Ok(output.split_whitespace().last() == Some("yes"))
        }
    }

    /// Write the volume of the sink or of the source of the mixer.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_volume_of_the_mixer_is_set(
        &mut self,
        part: ThePart,
        name: &str,
        volume: f64,
    ) -> Result<(), String> {
        #[cfg(target_os = "freebsd")]
        {
            let control = match part {
                ThePart::TheSink => "vol",
                ThePart::TheSource => "mic",
            };
            let frac = (volume.clamp(0.0, 100.0) / 100.0).clamp(0.0, 1.0);
            freebsd_mixer_run(name, &[&format!("{control}={frac:.2}")])?;
            Ok(())
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            let command = match part {
                ThePart::TheSink => "set-sink-volume",
                ThePart::TheSource => "set-source-volume",
            };
            let volume = volume.clamp(0.0, 100.0);
            self.pactl(&[command, name, &format!("{volume:.0}%")])?;
            Ok(())
        }
    }

    /// Mute the sink or the source of the mixer, or unmute it.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_mute_of_the_mixer_is_set(
        &mut self,
        part: ThePart,
        name: &str,
        muted: bool,
    ) -> Result<(), String> {
        #[cfg(target_os = "freebsd")]
        {
            let control = match part {
                ThePart::TheSink => "vol",
                ThePart::TheSource => "mic",
            };
            let val = if muted { "1" } else { "0" };
            freebsd_mixer_run(name, &[&format!("{control}.mute={val}")])?;
            Ok(())
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            let command = match part {
                ThePart::TheSink => "set-sink-mute",
                ThePart::TheSource => "set-source-mute",
            };
            self.pactl(&[command, name, if muted { "yes" } else { "no" }])?;
            Ok(())
        }
    }

    /// Ask the PulseAudio mixer of the session.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    pub(super) fn pactl(&mut self, args: &[&str]) -> Result<String, String> {
        let command = format!("pactl {}", args.join(" "));
        let output = Command::new("sh")
            .arg("-c")
            .arg(&command)
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "the mixer refused: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

/// Run FreeBSD's native `/usr/sbin/mixer` command on `device` (or default mixer).
#[cfg(target_os = "freebsd")]
pub(super) fn freebsd_mixer_run(device: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("mixer");
    if device.starts_with("/dev/mixer") && device != "/dev/mixer" {
        cmd.args(["-f", device]);
    }
    cmd.args(args);
    let output = cmd
        .output()
        .map_err(|error| format!("the FreeBSD mixer failed to run: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "the FreeBSD mixer refused: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Parse volume percentage (0..=100) from FreeBSD `mixer(8)` output.
///
/// Supports both FreeBSD 14+ (`vol.volume=0.75:0.75`) and legacy FreeBSD 13
/// (`Mixer vol      is currently set to  75:75`).
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
pub(super) fn freebsd_mixer_volume(output: &str) -> Option<f64> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some((_, rhs)) = trimmed.split_once('=') {
            let first = rhs.split(':').next()?.trim();
            let v: f64 = first.parse().ok()?;
            return Some(if v <= 1.0 { (v * 100.0).round() } else { v });
        }
        if let Some((_, rhs)) = trimmed.rsplit_once(" to ") {
            let first = rhs.split(':').next()?.trim();
            return first.parse::<f64>().ok();
        }
    }
    None
}

/// Parse mute flag from FreeBSD `mixer(8)` `-o <dev>.mute` output
/// (`vol.mute=1`, `vol.mute=0`, `vol.mute=on`, `vol.mute=off`).
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
pub(super) fn freebsd_mixer_muted(output: &str) -> Option<bool> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some((_, rhs)) = trimmed.split_once('=') {
            match rhs.trim().to_ascii_lowercase().as_str() {
                "1" | "on" | "yes" | "true" => return Some(true),
                "0" | "off" | "no" | "false" => return Some(false),
                _ => {}
            }
        }
    }
    None
}


/// A tone, as a sound file.
///
/// The tone is one sine, and it starts and ends with a little silence,
/// so that it does not click.
pub(super) fn tone(frequency: f64, duration_ms: u64) -> Vec<u8> {
    const RATE: u32 = 44100;
    let samples = (RATE as u64 * duration_ms / 1000).max(1);
    let mut data = Vec::with_capacity(samples as usize * 2);
    for index in 0..samples {
        let time = index as f64 / RATE as f64;
        let position = index as f64 / samples as f64;
        let fade = (position * 20.0).min(1.0) * ((1.0 - position) * 20.0).min(1.0);
        let value = (2.0 * std::f64::consts::PI * frequency * time).sin() * fade * 0.3;
        data.extend_from_slice(&((value * i16::MAX as f64) as i16).to_le_bytes());
    }
    // The header of a wave file: the riff, the wave, the format and the
    // data, with their sizes.
    let mut out = Vec::with_capacity(data.len() + 44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

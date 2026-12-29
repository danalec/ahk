//! D-Bus / Guest / macOS `Com` implementation and introspection helpers.

use super::*;

impl ahk::desktop::Com for LabDesktop {
    // The object model of this session is D-Bus. A name is a bus name, a
    // member is a property or a method of an interface, and the calls go
    // through `busctl`. The object the script holds is a DBusObject.
    fn com_object_of_the_name(&mut self, name: &str) -> Result<ahk::desktop::ComObject, String> {
        if let Some(shim) = crate::com_shims::ComShim::from_prog_id(name) {
            self.com_things.push(ComThing::Shim(shim));
            self.com_refs.push(1);
            return Ok(ahk::desktop::ComObject {
                pointer: the_handle_of(self.com_things.len() - 1),
                kind: THE_DISPATCH,
            });
        }
        #[cfg(target_os = "macos")]
        {
            // The object model of a session of macOS is the one of
            // AppleScript: an object is an application, and its members are
            // asked of it with a `tell application "X" to ...`.
            self.com_things.push(ComThing::Mac(MacObject {
                application: name.to_string(),
                target: None,
            }));
            self.com_refs.push(1);
            Ok(ahk::desktop::ComObject {
                pointer: the_handle_of(self.com_things.len() - 1),
                kind: THE_DISPATCH,
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            // A name of a service of the bus is a name the bus has; a
            // `ProgID` of Windows is not, and the guest of the box makes
            // the object of it. The bus is asked first whether it knows
            // the name, and the guest answers only for the names it does
            // not have. A guest that refuses leaves the reason of the bus.
            #[cfg(target_os = "linux")]
            let paths = the_paths_of_the_bus(name);
            #[cfg(target_os = "linux")]
            if paths.is_none()
                && let Ok(Some(object)) = self.the_object_of_the_guest(name, None)
            {
                return Ok(object);
            }
            #[cfg(target_os = "linux")]
            return self.the_object_of_the_bus(name, "", paths);
            #[cfg(not(target_os = "linux"))]
            self.the_object_of_the_bus(name, "", None)
        }
    }

    fn com_object_of_the_class(
        &mut self,
        class: &str,
        interface: Option<&str>,
    ) -> Result<ahk::desktop::ComObject, String> {
        if let Some(shim) = crate::com_shims::ComShim::from_prog_id(class) {
            self.com_things.push(ComThing::Shim(shim));
            self.com_refs.push(1);
            return Ok(ahk::desktop::ComObject {
                pointer: the_handle_of(self.com_things.len() - 1),
                kind: THE_DISPATCH,
            });
        }
        #[cfg(target_os = "macos")]
        {
            // The class of an application of a Mac is its name, and an optional
            // interface string names an AppleScript sub-target (e.g. `"front window"`).
            self.com_things.push(ComThing::Mac(MacObject {
                application: class.to_string(),
                target: interface
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string),
            }));
            self.com_refs.push(1);
            Ok(ahk::desktop::ComObject {
                pointer: the_handle_of(self.com_things.len() - 1),
                kind: THE_DISPATCH,
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            #[cfg(target_os = "linux")]
            let paths = the_paths_of_the_bus(class);
            #[cfg(target_os = "linux")]
            if paths.is_none()
                && let Ok(Some(object)) = self.the_object_of_the_guest(class, interface)
            {
                return Ok(object);
            }
            #[cfg(target_os = "linux")]
            return self.the_object_of_the_bus(class, interface.unwrap_or(""), paths);
            #[cfg(not(target_os = "linux"))]
            self.the_object_of_the_bus(class, interface.unwrap_or(""), None)
        }
    }

    fn com_object_of_the_running(&mut self, class: &str) -> Result<ahk::desktop::ComObject, String> {
        self.com_object_of_the_name(class)
    }

    fn com_object_of_the_dll(
        &mut self,
        _module: u64,
        _class: &str,
        _interface: Option<&str>,
    ) -> Result<ahk::desktop::ComObject, String> {
        // The door of a dll that serves the COM is the one of a file of
        // the PE format, and this desktop loads no library of the machine.
        Err("the dll that serves a class of the COM is a thing of Windows: this desktop loads no library, and no dll of it has a class to give".to_string())
    }

    fn com_object_is_queried(
        &mut self,
        object: &ahk::desktop::ComObject,
        interface: &str,
    ) -> Result<ahk::desktop::ComObject, String> {
        if let Some(place) = self.the_place_of_the_object(object) {
            match &mut self.com_things[place] {
                ComThing::Object(proxy) => {
                    proxy.interface = interface.to_string();
                }
                #[cfg(target_os = "macos")]
                ComThing::Mac(mac) => {
                    mac.target = (!interface.trim().is_empty()).then(|| interface.trim().to_string());
                }
                _ => {}
            }
        }
        Ok(*object)
    }

    fn com_type_of_the_object(
        &mut self,
        object: &ahk::desktop::ComObject,
        _what: &str,
    ) -> Result<String, String> {
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Shim(shim)) = self.com_things.get(place)
        {
            return Ok(shim.type_name().to_string());
        }
        #[cfg(target_os = "linux")]
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Guest(guest)) = self.com_things.get(place)
        {
            return Ok(guest.progid.clone());
        }
        #[cfg(target_os = "macos")]
        {
            if let Some(place) = self.the_place_of_the_object(object)
                && let Some(ComThing::Mac(mac)) = self.com_things.get(place)
            {
                return Ok(mac.application.clone());
            }
            Err("the object is not there".to_string())
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.the_proxy_of(object)
                .map(|proxy| proxy.bus.clone())
                .ok_or_else(|| "the object is not there".to_string())
        }
    }

    fn com_member(
        &mut self,
        object: &ahk::desktop::ComObject,
        what: ahk::desktop::MemberWhat,
        name: &str,
        arguments: &[ahk::desktop::ComValue],
    ) -> Result<ahk::desktop::ComAnswer, String> {
        #[cfg(target_os = "linux")]
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Guest(guest)) = self.com_things.get(place).cloned()
        {
            let what = match what {
                ahk::desktop::MemberWhat::Get => "get",
                ahk::desktop::MemberWhat::Set => "put",
                ahk::desktop::MemberWhat::Call => "call",
            };
            let mut pairs = Vec::with_capacity(arguments.len());
            for argument in arguments {
                pairs.push(self.the_pair_of_the_guest_value(argument)?);
            }
            let (kind, value) = self
                .ensure_raven()
                .map_err(|failure| format!("{failure:?}"))?
                .com_member(guest.id, what, name, &pairs)?;
            return match kind.as_str() {
                "str" => Ok(ahk::desktop::ComAnswer::Text(crate::raven::text_of_hex(
                    &value,
                )?)),
                "int" => value
                    .parse::<f64>()
                    .map(ahk::desktop::ComAnswer::Number)
                    .map_err(|_| format!("the answer has a number that is not one: {value}")),
                "dbl" => crate::raven::double_of_hex(&value).map(ahk::desktop::ComAnswer::Number),
                "bool" => Ok(ahk::desktop::ComAnswer::Number(if value == "1" {
                    1.0
                } else {
                    0.0
                })),
                "obj" | "unk" => {
                    let id = value
                        .parse::<u32>()
                        .map_err(|_| format!("the answer has an id that is not one: {value}"))?;
                    self.com_things.push(ComThing::Guest(GuestObject {
                        id,
                        progid: guest.progid.clone(),
                    }));
                    self.com_refs.push(1);
                    Ok(ahk::desktop::ComAnswer::Object {
                        pointer: the_handle_of(self.com_things.len() - 1),
                        kind: the_kind_of_the_object_of_the_guest(&kind),
                    })
                }
                "empty" => Ok(ahk::desktop::ComAnswer::Empty),
                "arr" => self.decode_guest_array(&value, &guest.progid),
                // A kind the bridge does not read answers the number zero,
                // the way the desktop of Windows answers the kinds it does
                // not read.
                _ => Ok(ahk::desktop::ComAnswer::Number(0.0)),
            };
        }
        if let Some(place) = self.the_place_of_the_object(object)
            && matches!(self.com_things.get(place), Some(ComThing::Shim(_)))
        {
            let outcome = match self.com_things.get_mut(place) {
                Some(ComThing::Shim(shim)) => shim.invoke(what, name, arguments)?,
                _ => unreachable!(),
            };
            return Ok(match outcome {
                crate::com_shims::ShimOutcome::Answer(answer) => answer,
                crate::com_shims::ShimOutcome::Spawn(child) => {
                    self.com_things.push(ComThing::Shim(child));
                    self.com_refs.push(1);
                    ahk::desktop::ComAnswer::Object {
                        pointer: the_handle_of(self.com_things.len() - 1),
                        kind: THE_DISPATCH,
                    }
                }
            });
        }
        #[cfg(target_os = "macos")]
        {
            // The member of an application of a Mac is a line of AppleScript,
            // the way the member of the bus of Linux is a call of `busctl`.
            let place = self
                .the_place_of_the_object(object)
                .ok_or_else(|| "the object is not there".to_string())?;
            let Some(ComThing::Mac(mac)) = self.com_things.get(place) else {
                return Err("the object is not there".to_string());
            };
            let script = crate::macos::applescript::the_script_of_the_member_targeted(
                &mac.application,
                mac.target.as_deref(),
                what,
                name,
                arguments,
            );
            let answer = crate::macos::applescript::the_script_is_run(&script)?;
            if matches!(what, ahk::desktop::MemberWhat::Set) {
                return Ok(ahk::desktop::ComAnswer::Empty);
            }
            Ok(crate::macos::applescript::the_answer_of_the_script(&answer))
        }
        #[cfg(not(target_os = "macos"))]
        {
        let proxy = self
            .the_proxy_of(object)
            .ok_or_else(|| "the object is not there".to_string())?;
        let iface = if proxy.interface.is_empty() {
            proxy.bus.clone()
        } else {
            proxy.interface.clone()
        };
        let mut cmd = std::process::Command::new("busctl");
        cmd.arg("--user");
        // The names of the properties of the bus are written with their
        // case, and the name that the tree knows is in lower case: the
        // tree asks the bus for the properties of the interface and reads
        // the one that the script asks for.
        let spelled = match what {
            ahk::desktop::MemberWhat::Get | ahk::desktop::MemberWhat::Set => {
                the_name_of_the_property(&proxy.bus, &proxy.path, &iface, name)
                    .unwrap_or_else(|| name.to_string())
            }
            ahk::desktop::MemberWhat::Call => name.to_string(),
        };
        match what {
            ahk::desktop::MemberWhat::Get => {
                cmd.args(["get-property", &proxy.bus, &proxy.path, &iface, &spelled]);
            }
            ahk::desktop::MemberWhat::Set => {
                let (sig, val) = self.the_bus_value_of(arguments.first());
                cmd.args([
                    "set-property",
                    &proxy.bus,
                    &proxy.path,
                    &iface,
                    &spelled,
                    &sig,
                    &val,
                ]);
            }
            ahk::desktop::MemberWhat::Call => {
                cmd.args(["call", &proxy.bus, &proxy.path, &iface, name]);
                let mut sig = String::new();
                let mut vals = Vec::new();
                for arg in arguments {
                    let (s, v) = self.the_bus_value_of(Some(arg));
                    sig.push_str(&s);
                    vals.push(v);
                }
                cmd.arg(&sig);
                cmd.args(&vals);
            }
        }
        match cmd.output() {
            Ok(output) => {
                if !output.status.success() {
                    return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
                }
                if matches!(what, ahk::desktop::MemberWhat::Set) {
                    return Ok(ahk::desktop::ComAnswer::Empty);
                }
                Ok(the_bus_answer(&String::from_utf8_lossy(&output.stdout)))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // Fallback for FreeBSD and non-systemd Linux: invoke `dbus-send`
                // on the session bus directly.
                self.dbus_send_member(&proxy.bus, &proxy.path, &iface, what, &spelled, arguments)
            }
            Err(error) => Err(error.to_string()),
        }
        }
    }

    /// A value of the COM is made.
    ///
    /// The machine of Windows has a `VARIANT` to write the value in, and
    /// the number of the value is the address of that memory. A machine
    /// of Linux has no such memory: the tree makes the value and keeps
    /// it, and the handle of it is the place of it in the list of the
    /// desktop, plus one.
    ///
    /// The shape of the answer is the one of the machine of Windows: the
    /// kind of it is the kind that the value was made of, and the number
    /// of it is the handle of the value.
    fn com_value_is_made(
        &mut self,
        kind: i64,
        value: ahk::desktop::ComValue,
    ) -> Result<ahk::desktop::ComObject, String> {
        // A value of the kind of an object is the pointer of an object of
        // the session: the tree keeps the value, and the object that it
        // names is the one that the value is.
        let made_of = if the_kind_is_of_an_object(kind) {
            match value {
                ahk::desktop::ComValue::Pointer(pointer) => pointer,
                _ => 0,
            }
        } else {
            0
        };
        let (signature, text) = self.the_pair_of_the_value(kind, &value);
        self.com_things.push(ComThing::Value(MadeValue {
            kind,
            signature,
            value: text,
            made_of,
        }));
        self.com_refs.push(1);
        Ok(ahk::desktop::ComObject {
            pointer: the_handle_of(self.com_things.len() - 1),
            kind,
        })
    }

    fn com_pointer_is_counted(&mut self, pointer: u64) -> Result<u64, String> {
        let place = the_place_of(pointer).ok_or_else(|| "the pointer is zero".to_string())?;
        let refs = self
            .com_refs
            .get_mut(place)
            .ok_or_else(|| format!("there is no object with the pointer {pointer}"))?;
        if *refs == 0 {
            return Err(format!("the object {pointer} has already been released"));
        }
        *refs += 1;
        Ok(*refs)
    }

    fn com_pointer_is_released(&mut self, pointer: u64) -> Result<u64, String> {
        let place = the_place_of(pointer).ok_or_else(|| "the pointer is zero".to_string())?;
        // The object of the guest is let go of inside the guest when its last
        // reference goes.
        #[cfg(target_os = "linux")]
        if let Some(ComThing::Guest(guest)) = self.com_things.get(place).cloned()
            && self.com_refs.get(place).is_some_and(|refs| *refs <= 1)
            && let Ok(raven) = self.ensure_raven()
        {
            raven.com_release(guest.id);
        }
        let refs = self
            .com_refs
            .get_mut(place)
            .ok_or_else(|| format!("there is no object with the pointer {pointer}"))?;
        *refs = refs.saturating_sub(1);
        if *refs == 0 {
            self.com_monitors.retain(|m| m.object != pointer);
        }
        Ok(*refs)
    }

    fn com_default_is_written(
        &mut self,
        object: &ahk::desktop::ComObject,
        value: ahk::desktop::ComValue,
    ) -> Result<(), String> {
        let place = the_place_of(object.pointer).ok_or_else(|| "the object is not there".to_string())?;
        match self.com_things.get(place).cloned() {
            Some(ComThing::Value(mut made)) => {
                let (sig, text) = self.the_pair_of_the_value(made.kind, &value);
                made.signature = sig;
                made.value = text;
                self.com_things[place] = ComThing::Value(made);
                Ok(())
            }
            Some(ComThing::Object(_)) | Some(ComThing::Shim(_)) | Some(ComThing::Mac(_)) => {
                ahk::desktop::Com::com_member(
                    self,
                    object,
                    ahk::desktop::MemberWhat::Set,
                    "Value",
                    &[value],
                )?;
                Ok(())
            }
            #[cfg(target_os = "linux")]
            Some(ComThing::Guest(_)) => {
                // The member by default is `DISPID_VALUE`, and the bridge
                // reaches it with the empty name: the desktop of Windows
                // invokes the number `0` with `DISPATCH_PROPERTYPUT`.
                ahk::desktop::Com::com_member(
                    self,
                    object,
                    ahk::desktop::MemberWhat::Set,
                    "",
                    &[value],
                )?;
                Ok(())
            }
            None => Err("the object is not there".to_string()),
        }
    }

    fn com_object_is_connected(
        &mut self,
        object: &ahk::desktop::ComObject,
        prefix: &str,
    ) -> Result<(), String> {
        if let Some(place) = self.the_place_of_the_object(object)
            && matches!(self.com_things.get(place), Some(ComThing::Mac(_)))
        {
            self.com_monitors.retain(|m| m.object != object.pointer);
            let _ = prefix;
            return Ok(());
        }
        // An object that the shim made carries no container of connection
        // points, and the machine refuses it the way it refuses an object
        // of the COM that has none: measured on the binary of v2.0.33, the
        // `Scripting.Dictionary`, the `WScript.Shell`, the
        // `Scripting.FileSystemObject`, the `WinHttp.WinHttpRequest.5.1` and
        // the `ADODB.Stream` all answer "(0x80004002) No such interface
        // supported". The shim used to answer that the connection was made.
        if let Some(place) = self.the_place_of_the_object(object)
            && matches!(self.com_things.get(place), Some(ComThing::Shim(_)))
        {
            // 0x80004002 -- E_NOINTERFACE.
            return Err(crate::com_reason::the_message_of(-2147467262));
        }
        // The events of an object of the guest: the guest is asked what the
        // machine says about the source of the events of the object. An
        // object whose type names no source by default is refused the way
        // the v2.0.33 refuses such an object on Windows -- `E_NOINTERFACE`,
        // measured on the `WinHttp.WinHttpRequest.5.1` -- a refusal of the
        // machine is the refusal of the machine, and an object that names a
        // source is refused by the bridge, which does not carry the events.
        // A guest of an earlier build answers the number of the machine for
        // the question, and the bridge says what it said before.
        #[cfg(target_os = "linux")]
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Guest(guest)) = self.com_things.get(place).cloned()
        {
            let asked = self
                .ensure_raven()
                .map_err(|failure| format!("{failure:?}"))?
                .com_source(guest.id);
            let sentence =
                "the bridge of the guest does not carry the events of an object".to_string();
            return match asked {
                Ok((kind, value)) => match kind.as_str() {
                    "none" => Err(crate::com_reason::the_message_of(-2147467262)),
                    "machine" => {
                        let number = value.trim().trim_start_matches("0x").trim_start_matches("0X");
                        let number = u32::from_str_radix(number, 16).unwrap_or(0x8000_4002) as i32;
                        Err(crate::com_reason::the_message_of(number))
                    }
                    _ => Err(sentence),
                },
                Err(_) => Err(sentence),
            };
        }
        let proxy = self
            .the_proxy_of(object)
            .ok_or_else(|| "the object is not there".to_string())?;
        // Always detach any previous monitor for this object first.
        self.com_monitors.retain(|m| m.object != object.pointer);
        if prefix.is_empty() {
            return Ok(());
        }
        let mut match_rule = format!("type='signal',sender='{}'", proxy.bus);
        if !proxy.path.is_empty() && proxy.path != "/" {
            match_rule.push_str(&format!(",path='{}'", proxy.path));
        }
        if !proxy.interface.is_empty() {
            match_rule.push_str(&format!(",interface='{}'", proxy.interface));
        }
        let mut child = match Command::new("busctl")
            .args(["--user", "monitor", "--match", &match_rule])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Command::new("dbus-monitor")
                .args(["--session", &match_rule])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|err| format!("the D-Bus signal monitor could not start: {err}"))?,
            Err(error) => {
                return Err(format!("the D-Bus signal monitor could not start: {error}"));
            }
        };
        if let Some(stdout) = child.stdout.take() {
            let events = std::sync::Arc::clone(&self.com_events);
            let prefix = prefix.to_string();
            let handle = object.pointer;
            let kind = object.kind;
            std::thread::spawn(move || {
                use std::io::BufRead;
                let reader = std::io::BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if let Some(member) = parse_busctl_signal_member(&line)
                        .or_else(|| parse_dbus_monitor_signal_member(&line))
                        && let Ok(mut queue) = events.lock() {
                            queue.push(ahk::desktop::ComEvent {
                                name: format!("{prefix}{member}"),
                                object: handle,
                                kind,
                                arguments: Vec::new(),
                            });
                        }
                }
            });
        }
        self.com_monitors.push(ComMonitor {
            object: object.pointer,
            child,
        });
        Ok(())
    }

    fn com_enum_items(
        &mut self,
        object: &ahk::desktop::ComObject,
    ) -> Result<Option<Vec<(ahk::desktop::ComAnswer, i64)>>, String> {
        let Some(place) = self.the_place_of_the_object(object) else {
            return Ok(None);
        };
        match self.com_things.get(place) {
            Some(ComThing::Shim(shim)) => Ok(shim.enum_items()),
            _ => Ok(None),
        }
    }

    /// The call of a method of the object, by its place in the table.
    ///
    /// The table of an object of the bus is the list of the methods of its
    /// interface, in the order the interface declares them: the
    /// introspection of the bus is that list, and the place of the method
    /// is the place of it in that list.
    ///
    /// The object is the first argument of the call, the way it is on the
    /// machine of Windows: the receiver of the call is the object of the
    /// bus, and the object is not one of the arguments of the method.
    ///
    /// The bus has no memory of the script: an argument that is the
    /// address of a value cannot be written into, and the call says so
    /// instead of answering with a value that is not the one of the
    /// callee.
    ///
    /// The bus has no `HRESULT` either: the failure of a call is the error
    /// of the bus, and the flag of the machine of Windows has nothing to
    /// do here.
    fn com_method_is_called(
        &mut self,
        object: &ahk::desktop::ComObject,
        index: usize,
        arguments: &mut [ahk::dll::NativeArg],
        returns: ahk::dll::NativeType,
        _failure_is_an_error: bool,
    ) -> Result<NativeResult, ahk::dll::NativeFailure> {
        // A method of an object of the guest: the object is the first
        // argument of the call, and the place of the method is its place in
        // the table of the object. A pointer that comes back is an object of
        // the guest: the box keeps it, and the script gets the handle of the
        // place of the desktop.
        #[cfg(target_os = "linux")]
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Guest(guest)) = self.com_things.get(place).cloned()
        {
            let mut call = NativeCall {
                library: String::new(),
                function: String::new(),
                convention: Convention::Standard,
                returns,
                arguments: arguments.to_vec(),
            };
            let answer = self
                .ensure_raven()
                .map_err(|failure| ahk::dll::NativeFailure::invalid(&failure.reason))?
                .com_method(guest.id, index, &mut call)?;
            for argument in call.arguments.iter_mut().skip(1) {
                if !argument.address
                    || !matches!(argument.kind, NativeType::Ptr | NativeType::UPtr)
                {
                    continue;
                }
                let NativeValue::Bytes(bytes) = &argument.value else {
                    continue;
                };
                if bytes.len() < 8 {
                    continue;
                }
                let mut eight = [0u8; 8];
                eight.copy_from_slice(&bytes[..8]);
                let pointer = u64::from_le_bytes(eight);
                if pointer == 0 {
                    continue;
                }
                let Ok(id) = self
                    .ensure_raven()
                    .map_err(|failure| ahk::dll::NativeFailure::invalid(&failure.reason))?
                    .com_slot(pointer)
                else {
                    continue;
                };
                self.com_things.push(ComThing::Guest(GuestObject {
                    id,
                    progid: guest.progid.clone(),
                }));
                self.com_refs.push(1);
                let handle = the_handle_of(self.com_things.len() - 1);
                argument.value = NativeValue::Bytes(handle.to_le_bytes().to_vec());
            }
            arguments.clone_from_slice(&call.arguments);
            return Ok(answer);
        }
        let proxy = self
            .the_proxy_of(object)
            .ok_or_else(|| ahk::dll::NativeFailure::invalid("the object is not there"))?;
        let interface = if proxy.interface.is_empty() {
            proxy.bus.clone()
        } else {
            proxy.interface.clone()
        };
        let table = the_table_of_the_object(&proxy.bus, &proxy.path, &interface);
        let Some(method) = table.get(index) else {
            return Err(ahk::dll::NativeFailure::invalid(&format!(
                "the object has no method at the place {index}: its table has {} methods.",
                table.len()
            )));
        };
        // The signature and the values of the arguments: the object is the
        // first one, and the bus calls the method on the object.
        let mut signature = String::new();
        let mut values: Vec<String> = Vec::new();
        for argument in arguments.iter().skip(1) {
            if argument.address {
                return Err(ahk::dll::NativeFailure::invalid(
                    "the bus has no memory of the script to write the answer into.",
                ));
            }
            let (letter, value) = self.the_bus_value_of_a_native(argument);
            signature.push_str(&letter);
            values.push(value);
        }
        let mut cmd = std::process::Command::new("busctl");
        cmd.args([
            "--user",
            "call",
            &proxy.bus,
            &proxy.path,
            &interface,
            method.as_str(),
        ]);
        // The signature goes with the arguments: the bus refuses a call
        // that carries an empty signature.
        if !signature.is_empty() {
            cmd.arg(&signature);
            cmd.args(&values);
        }
        // The answer of the bus, in the type that the script asked for.
        let answer = match cmd.output() {
            Ok(output) => {
                if !output.status.success() {
                    let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    return Err(ahk::dll::NativeFailure::invalid(&reason));
                }
                the_bus_answer(&String::from_utf8_lossy(&output.stdout))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let mut dcmd = std::process::Command::new("dbus-send");
                dcmd.args([
                    "--session",
                    "--print-reply",
                    &format!("--dest={}", proxy.bus),
                    &proxy.path,
                    &format!("{interface}.{method}"),
                ]);
                for (letter, value) in signature.chars().zip(values.iter()) {
                    dcmd.arg(dbus_send_typed_arg(letter, value));
                }
                let output = dcmd
                    .output()
                    .map_err(|err| ahk::dll::NativeFailure::invalid(&err.to_string()))?;
                if !output.status.success() {
                    let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    return Err(ahk::dll::NativeFailure::invalid(&reason));
                }
                parse_dbus_send_answer(&String::from_utf8_lossy(&output.stdout))
            }
            Err(error) => return Err(ahk::dll::NativeFailure::invalid(&error.to_string())),
        };
        let value = match answer {
            ahk::desktop::ComAnswer::Bool(flag) => {
                let n = if flag { 1 } else { 0 };
                if returns.is_float() {
                    ahk::dll::NativeValue::Float(n as f64)
                } else {
                    ahk::dll::NativeValue::Integer(n)
                }
            }
            ahk::desktop::ComAnswer::Number(number) => {
                if returns.is_float() {
                    ahk::dll::NativeValue::Float(number)
                } else {
                    ahk::dll::NativeValue::Integer(number as i64)
                }
            }
            ahk::desktop::ComAnswer::Text(text) => {
                ahk::dll::NativeValue::Bytes(ahk::dll::encode(&text, returns))
            }
            ahk::desktop::ComAnswer::Object { .. }
            | ahk::desktop::ComAnswer::Array { .. }
            | ahk::desktop::ComAnswer::Empty => ahk::dll::NativeValue::Integer(0),
        };
        Ok(NativeResult { kind: returns, value })
    }

    fn prepare_com_events_pump(&mut self, wait_ms: u64) -> Option<Box<dyn FnOnce()>> {
        let com_events = self.com_events.clone();
        Some(Box::new(move || {
            if wait_ms > 0 {
                let deadline = std::time::Instant::now() + Duration::from_millis(wait_ms);
                while std::time::Instant::now() < deadline {
                    if let Ok(queue) = com_events.lock()
                        && !queue.is_empty()
                    {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }))
    }

    fn drain_com_events(&mut self) -> Vec<ahk::desktop::ComEvent> {
        self.com_events
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }

    fn com_events_are_taken(&mut self, wait_ms: u64) -> Vec<ahk::desktop::ComEvent> {
        if wait_ms > 0 {
            let deadline = std::time::Instant::now() + Duration::from_millis(wait_ms);
            while std::time::Instant::now() < deadline {
                if let Ok(queue) = self.com_events.lock()
                    && !queue.is_empty() {
                        break;
                    }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        self.com_events
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }
}

/// Extract the signal `Member=...` name from a `busctl monitor` header line.
pub(super) fn parse_busctl_signal_member(line: &str) -> Option<&str> {
    if !line.contains("Type=signal") {
        return None;
    }
    let (_, after) = line.split_once("Member=")?;
    let member = after.split_whitespace().next()?.trim_matches(';');
    if member.is_empty() {
        None
    } else {
        Some(member)
    }
}

/// Extract the signal `member=...` name from a `dbus-monitor --session` line.
pub(super) fn parse_dbus_monitor_signal_member(line: &str) -> Option<&str> {
    if !line.trim_start().starts_with("signal ") {
        return None;
    }
    let (_, after) = line.split_once("member=")?;
    let member = after.split_whitespace().next()?.trim_matches(';');
    (!member.is_empty()).then_some(member)
}

/// Format a D-Bus signature + value pair as a `dbus-send` typed argument.
pub(super) fn dbus_send_typed_arg(sig_letter: char, value: &str) -> String {
    match sig_letter {
        'b' => format!("boolean:{value}"),
        'i' => format!("int32:{value}"),
        'u' => format!("uint32:{value}"),
        'x' => format!("int64:{value}"),
        't' => format!("uint64:{value}"),
        'd' => format!("double:{value}"),
        'o' => format!("objpath:{value}"),
        _ => format!("string:{value}"),
    }
}

/// Parse the value printed by `dbus-send --session --print-reply` into a `ComAnswer`.
pub(super) fn parse_dbus_send_answer(text: &str) -> ahk::desktop::ComAnswer {
    for raw_line in text.lines().skip(1) {
        let mut line = raw_line.trim();
        if let Some(rest) = line.strip_prefix("variant") {
            line = rest.trim();
        }
        if let Some(rest) = line.strip_prefix("string ") {
            let unquoted = rest.trim().trim_matches('"');
            return ahk::desktop::ComAnswer::Text(unquoted.to_string());
        }
        if let Some(rest) = line.strip_prefix("object path ") {
            let path = rest.trim().trim_matches('"');
            return ahk::desktop::ComAnswer::Text(path.to_string());
        }
        if let Some(rest) = line.strip_prefix("boolean ") {
            return ahk::desktop::ComAnswer::Number(if rest.trim() == "true" { 1.0 } else { 0.0 });
        }
        for prefix in [
            "int16 ", "uint16 ", "int32 ", "uint32 ", "int64 ", "uint64 ", "byte ", "double ",
        ] {
            if let Some(rest) = line.strip_prefix(prefix)
                && let Ok(n) = rest.trim().parse::<f64>() {
                    return ahk::desktop::ComAnswer::Number(n);
                }
        }
    }
    ahk::desktop::ComAnswer::Empty
}

/// Parse `<method name="..."/>` or `<property name="..."/>` names belonging to
/// a specific `<interface name="..."/>` from D-Bus XML introspection output.
pub(super) fn parse_dbus_xml_interface_members(xml: &str, interface: &str, tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let iface_marker = format!("name=\"{interface}\"");
    let mut in_iface = false;
    let tag_prefix = format!("<{tag} ");
    for raw in xml.lines() {
        let line = raw.trim();
        if line.starts_with("<interface ") {
            in_iface = line.contains(&iface_marker);
            continue;
        }
        if line.starts_with("</interface>") {
            in_iface = false;
            continue;
        }
        if in_iface && line.starts_with(&tag_prefix)
            && let Some(start) = line.find("name=\"") {
                let rest = &line[start + 6..];
                if let Some(end) = rest.find('"') {
                    out.push(rest[..end].to_string());
                }
            }
    }
    out
}

/// Query D-Bus XML introspection via `dbus-send --session --print-reply`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn dbus_send_introspect_xml(bus: &str, path: &str) -> Option<String> {
    let output = Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply",
            &format!("--dest={bus}"),
            path,
            "org.freedesktop.DBus.Introspectable.Introspect",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let first_quote = text.find('"')?;
    let last_quote = text.rfind('"')?;
    if last_quote <= first_quote {
        return None;
    }
    Some(text[first_quote + 1..last_quote].replace("\\\"", "\""))
}

impl LabDesktop {
    /// Invoke a D-Bus property Get/Set or method Call using `dbus-send` on hosts
    /// without systemd `busctl` (FreeBSD and non-systemd Linux).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn dbus_send_member(
        &self,
        bus: &str,
        path: &str,
        iface: &str,
        what: ahk::desktop::MemberWhat,
        name: &str,
        arguments: &[ahk::desktop::ComValue],
    ) -> Result<ahk::desktop::ComAnswer, String> {
        let mut cmd = std::process::Command::new("dbus-send");
        cmd.args([
            "--session",
            "--print-reply",
            &format!("--dest={bus}"),
            path,
        ]);
        match what {
            ahk::desktop::MemberWhat::Get => {
                cmd.args([
                    "org.freedesktop.DBus.Properties.Get",
                    &format!("string:{iface}"),
                    &format!("string:{name}"),
                ]);
            }
            ahk::desktop::MemberWhat::Set => {
                let (sig, val) = self.the_bus_value_of(arguments.first());
                let letter = sig.chars().next().unwrap_or('s');
                cmd.args([
                    "org.freedesktop.DBus.Properties.Set",
                    &format!("string:{iface}"),
                    &format!("string:{name}"),
                    &format!("variant:{}", dbus_send_typed_arg(letter, &val)),
                ]);
            }
            ahk::desktop::MemberWhat::Call => {
                cmd.arg(format!("{iface}.{name}"));
                for arg in arguments {
                    let (sig, val) = self.the_bus_value_of(Some(arg));
                    let letter = sig.chars().next().unwrap_or('s');
                    cmd.arg(dbus_send_typed_arg(letter, &val));
                }
            }
        }
        let output = cmd.output().map_err(|error| {
            format!("neither `busctl` nor `dbus-send` is available for session D-Bus: {error}")
        })?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        if matches!(what, ahk::desktop::MemberWhat::Set) {
            return Ok(ahk::desktop::ComAnswer::Empty);
        }
        Ok(parse_dbus_send_answer(&String::from_utf8_lossy(&output.stdout)))
    }

    /// The object of the bus that the name of a service is.
    ///
    /// Uses `busctl` on systemd Linux and falls back seamlessly to `dbus-send`
    /// on FreeBSD and non-systemd Linux desktops. The paths of the service
    /// are the ones the caller already asked the bus for, when it did.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_object_of_the_bus(
        &mut self,
        name: &str,
        interface: &str,
        paths: Option<Vec<String>>,
    ) -> Result<ahk::desktop::ComObject, String> {
        if !name.contains('.') {
            return Err("(0x800401F3) Invalid class string".to_string());
        }
        let wanted = if interface.is_empty() { name } else { interface };
        let path = match &paths {
            Some(paths) => the_path_of_the_paths(name, wanted, paths),
            None => the_path_of_the_service(name, wanted),
        };
        self.com_things.push(ComThing::Object(DBusObject {
            bus: name.to_string(),
            path,
            interface: interface.to_string(),
        }));
        self.com_refs.push(1);
        Ok(ahk::desktop::ComObject {
            pointer: the_handle_of(self.com_things.len() - 1),
            kind: THE_DISPATCH,
        })
    }

    /// The object of a `ProgID` -- or of a class identifier -- that only
    /// exists on Windows, made by the guest of the box (the raven or Wine).
    ///
    /// The answer is `None` when the box has no guest: the caller keeps the
    /// reason of the bus, which is the one the machine gave.
    #[cfg(target_os = "linux")]
    fn the_object_of_the_guest(
        &mut self,
        progid: &str,
        interface: Option<&str>,
    ) -> Result<Option<ahk::desktop::ComObject>, String> {
        if crate::raven::Paths::discover().is_none() {
            return Ok(None);
        }
        let id = self
            .ensure_raven()
            .map_err(|failure| format!("{failure:?}"))?
            .com_create(progid, interface)?;
        self.com_things.push(ComThing::Guest(GuestObject {
            id,
            progid: progid.to_string(),
        }));
        self.com_refs.push(1);
        Ok(Some(ahk::desktop::ComObject {
            pointer: the_handle_of(self.com_things.len() - 1),
            kind: THE_DISPATCH,
        }))
    }

    /// The pair that the bridge of the guest carries for an argument of the
    /// script.
    ///
    /// An object that the guest made travels as the id it has inside the
    /// guest, and the guest hands it to the callee as a `VT_DISPATCH`. An
    /// object of the bus or of the shims is not one the guest holds, and the
    /// bridge does not carry it.
    #[cfg(target_os = "linux")]
    fn the_pair_of_the_guest_value(
        &self,
        value: &ahk::desktop::ComValue,
    ) -> Result<(String, String), String> {
        let ahk::desktop::ComValue::Pointer(pointer) = value else {
            return the_pair_of_a_value(value);
        };
        let object = ahk::desktop::ComObject {
            pointer: *pointer,
            kind: THE_DISPATCH,
        };
        let holds = self
            .the_place_of_the_object(&object)
            .and_then(|place| self.com_things.get(place));
        match holds {
            Some(ComThing::Guest(guest)) => Ok(("obj".to_string(), guest.id.to_string())),
            _ => Err("the bridge of the guest does not carry an object it does not hold".to_string()),
        }
    }

    /// Decode a serialized `SAFEARRAY` reply from `helper.exe` (`<vt>;<lb>:<cnt>,...;<tag>:<val>,...`).
    #[cfg(target_os = "linux")]
    pub(super) fn decode_guest_array(
        &mut self,
        payload: &str,
        progid: &str,
    ) -> Result<ahk::desktop::ComAnswer, String> {
        let mut sections = payload.splitn(3, ';');
        let kind_str = sections.next().unwrap_or("");
        let dims_str = sections.next().unwrap_or("");
        let items_str = sections.next().unwrap_or("");
        let kind = kind_str
            .parse::<i64>()
            .map_err(|_| format!("the array answer has a kind that is not one: {kind_str}"))?;
        let mut dims = Vec::new();
        if !dims_str.is_empty() {
            for part in dims_str.split(',') {
                let mut pair = part.splitn(2, ':');
                let lb = pair
                    .next()
                    .unwrap_or("0")
                    .parse::<i64>()
                    .map_err(|_| format!("invalid array lbound: {part}"))?;
                let count = pair
                    .next()
                    .unwrap_or("0")
                    .parse::<usize>()
                    .map_err(|_| format!("invalid array count: {part}"))?;
                dims.push((lb, count));
            }
        }
        let mut items = Vec::new();
        if !items_str.is_empty() {
            for entry in items_str.split(',') {
                let mut parts = entry.splitn(2, ':');
                let tag = parts.next().unwrap_or("");
                let val = parts.next().unwrap_or("");
                let answer = match tag {
                    "s" => ahk::desktop::ComAnswer::Text(crate::raven::text_of_hex(val)?),
                    "i" => ahk::desktop::ComAnswer::Number(
                        val.parse::<f64>()
                            .map_err(|_| format!("invalid array integer: {val}"))?,
                    ),
                    "d" => ahk::desktop::ComAnswer::Number(crate::raven::double_of_hex(val)?),
                    "b" => ahk::desktop::ComAnswer::Number(if val == "1" { 1.0 } else { 0.0 }),
                    "o" | "u" => {
                        let id = val
                            .parse::<u32>()
                            .map_err(|_| format!("invalid array object id: {val}"))?;
                        self.com_things.push(ComThing::Guest(GuestObject {
                            id,
                            progid: progid.to_string(),
                        }));
                        self.com_refs.push(1);
                        ahk::desktop::ComAnswer::Object {
                            pointer: the_handle_of(self.com_things.len() - 1),
                            kind: if tag == "u" { THE_UNKNOWN } else { THE_DISPATCH },
                        }
                    }
                    "e" => ahk::desktop::ComAnswer::Empty,
                    _ => ahk::desktop::ComAnswer::Number(0.0),
                };
                items.push(answer);
            }
        }
        Ok(ahk::desktop::ComAnswer::Array {
            kind,
            pointer: 0,
            dims,
            items,
        })
    }

    /// The place in the list of the desktop of the object of the bus that
    /// a handle names.    ///
    /// The handle of a thing is the place of it in the list, plus one. A
    /// handle of a value that the tree made names the object of the bus
    /// that the value was made of.
    fn the_place_of_the_object(&self, object: &ahk::desktop::ComObject) -> Option<usize> {
        let mut handle = object.pointer;
        for _ in 0..self.com_things.len() {
            let place = the_place_of(handle)?;
            match self.com_things.get(place)? {
                ComThing::Object(_) | ComThing::Shim(_) | ComThing::Mac(_) => return Some(place),
                #[cfg(target_os = "linux")]
                ComThing::Guest(_) => return Some(place),
                ComThing::Value(value) => {
                    if !the_kind_is_of_an_object(value.kind) {
                        return None;
                    }
                    handle = value.made_of;
                }
            }
        }
        None
    }

    /// The object of the bus that a handle names.
    fn the_proxy_of(&self, object: &ahk::desktop::ComObject) -> Option<DBusObject> {
        let place = self.the_place_of_the_object(object)?;
        match self.com_things.get(place)? {
            ComThing::Object(proxy) => Some(proxy.clone()),
            ComThing::Value(_) | ComThing::Shim(_) | ComThing::Mac(_) => None,
            #[cfg(target_os = "linux")]
            ComThing::Guest(_) => None,
        }
    }

    /// The path of the object of the bus that a handle names.
    fn the_path_of_the_handle(&self, handle: u64) -> Option<String> {
        let object = ahk::desktop::ComObject {
            pointer: handle,
            kind: THE_DISPATCH,
        };
        let place = self.the_place_of_the_object(&object)?;
        match self.com_things.get(place)? {
            ComThing::Object(proxy) => Some(proxy.path.clone()),
            ComThing::Value(_) | ComThing::Shim(_) | ComThing::Mac(_) => None,
            #[cfg(target_os = "linux")]
            ComThing::Guest(_) => None,
        }
    }

    /// The value that the tree made that a handle names.
    pub(super) fn the_made_value(&self, handle: u64) -> Option<&MadeValue> {
        let place = the_place_of(handle)?;
        match self.com_things.get(place)? {
            ComThing::Value(value) => Some(value),
            ComThing::Object(_) | ComThing::Shim(_) | ComThing::Mac(_) => None,
            #[cfg(target_os = "linux")]
            ComThing::Guest(_) => None,
        }
    }

    /// The (signature, value) pair of a value of the COM.
    ///
    /// The signature is the one of the bus, and the value is the text of
    /// it. The kind decides the shape of the value, the way it does on
    /// the machine of Windows: a text is a `BSTR`, and the numbers are
    /// the numbers of their kind. A value of the kind of an object is
    /// the path of the object of the bus that it names.
    fn the_pair_of_the_value(
        &self,
        kind: i64,
        value: &ahk::desktop::ComValue,
    ) -> (String, String) {
        match (kind, value) {
            (THE_BSTR, ahk::desktop::ComValue::Text(text)) => ("s".to_string(), text.clone()),
            (THE_I4, ahk::desktop::ComValue::Number(number)) => {
                ("i".to_string(), (*number as i32).to_string())
            }
            (THE_R8, ahk::desktop::ComValue::Number(number)) => {
                ("d".to_string(), number.to_string())
            }
            (THE_BOOL, ahk::desktop::ComValue::Number(number)) => {
                ("b".to_string(), (number != &0.0).to_string())
            }
            (THE_I8, ahk::desktop::ComValue::Number(number)) => {
                ("x".to_string(), (*number as i64).to_string())
            }
            (_, ahk::desktop::ComValue::Pointer(pointer)) => (
                "o".to_string(),
                self.the_path_of_the_handle(*pointer).unwrap_or_default(),
            ),
            (_, ahk::desktop::ComValue::Number(number)) => ("d".to_string(), number.to_string()),
            (_, ahk::desktop::ComValue::Text(text)) => ("s".to_string(), text.clone()),
        }
    }

    /// The signature and the text of a value that goes into a call of the
    /// bus.
    ///
    /// A value that the tree made is the pair that it keeps, and a
    /// pointer that names an object of the bus is the path of that
    /// object. A number is a double of the bus, and a text is a text.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_bus_value_of(
        &self,
        value: Option<&ahk::desktop::ComValue>,
    ) -> (String, String) {
        match value {
            Some(ahk::desktop::ComValue::Number(number)) => ("d".to_string(), number.to_string()),
            Some(ahk::desktop::ComValue::Text(text)) => ("s".to_string(), text.clone()),
            Some(ahk::desktop::ComValue::Pointer(pointer)) => {
                // The pointer is the handle of a value that the tree
                // made, or the one of an object of the bus.
                if let Some(made) = self.the_made_value(*pointer) {
                    return (made.signature.clone(), made.value.clone());
                }
                match self.the_path_of_the_handle(*pointer) {
                    Some(path) => ("o".to_string(), path),
                    None => ("s".to_string(), String::new()),
                }
            }
            None => ("s".to_string(), String::new()),
        }
    }

    /// The signature and the text of an argument of a call of the bus.
    ///
    /// The type of the argument decides the letter of the signature: a
    /// text is a text of the bus, a number is a number of it, and a
    /// pointer is the path of the object of the bus that it names.
    fn the_bus_value_of_a_native(
        &self,
        argument: &ahk::dll::NativeArg,
    ) -> (String, String) {
        match argument.kind {
            ahk::dll::NativeType::Str
            | ahk::dll::NativeType::WStr
            | ahk::dll::NativeType::AStr => {
                let text = match &argument.value {
                    ahk::dll::NativeValue::Bytes(bytes) => {
                        // The text of a native call is wide, and the tree
                        // knows the width of it.
                        ahk::dll::decode(bytes, argument.kind)
                    }
                    _ => String::new(),
                };
                ("s".to_string(), text)
            }
            ahk::dll::NativeType::Float | ahk::dll::NativeType::Double => {
                let number = match argument.value {
                    ahk::dll::NativeValue::Float(number) => number,
                    ahk::dll::NativeValue::Integer(number) => number as f64,
                    _ => 0.0,
                };
                ("d".to_string(), number.to_string())
            }
            ahk::dll::NativeType::Ptr | ahk::dll::NativeType::UPtr => {
                let pointer = match argument.value {
                    ahk::dll::NativeValue::Integer(number) => number as u64,
                    _ => 0,
                };
                // A pointer is the handle of a value that the tree made, or
                // the one of an object of the bus.
                if let Some(made) = self.the_made_value(pointer) {
                    return (made.signature.clone(), made.value.clone());
                }
                match self.the_path_of_the_handle(pointer) {
                    Some(path) => ("o".to_string(), path),
                    None => ("t".to_string(), pointer.to_string()),
                }
            }
            _ => {
                let number = match argument.value {
                    ahk::dll::NativeValue::Integer(number) => number,
                    ahk::dll::NativeValue::Float(number) => number as i64,
                    _ => 0,
                };
                ("x".to_string(), number.to_string())
            }
        }
    }
}

/// The first handle of a thing of the bus.
///
/// The v2 refuses a COM pointer that is under 65536 -- measured on the
/// binary of v2.0.19: the `ComCall` of a number that small throws
/// "Parameter #2 of ComCall is invalid." -- and the objects of the bus
/// are not pointers of a machine: they are handles of the tree. The
/// handles start where a pointer of a machine starts, so that the rules
/// of the dialect about a COM pointer hold for them.
pub(super) const THE_FIRST_HANDLE: u64 = 0x1_0000;

/// The handle of the thing that is at a place of the list of the desktop.
pub(super) fn the_handle_of(place: usize) -> u64 {
    THE_FIRST_HANDLE + place as u64 + 1
}

/// The place of the list of the desktop that a handle names.
pub(super) fn the_place_of(handle: u64) -> Option<usize> {
    Some(handle.checked_sub(THE_FIRST_HANDLE)?.checked_sub(1)? as usize)
}

/// The kind of an object that the guest answered.
///
/// `obj` is an object that knows dispatch and `unk` is one that does not
/// know it: the kind is the one the machine of Windows answers for the
/// object. No object of the box answers `unk` -- measured with a sweep of
/// the members of the nine classes the guest registers -- so the rule is
/// pinned by the case of this function. The bridge that calls it is the one
/// of Linux; a host that is not Linux compiles the function for its case.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) fn the_kind_of_the_object_of_the_guest(answer: &str) -> i64 {
    match answer {
        "unk" => THE_UNKNOWN,
        _ => THE_DISPATCH,
    }
}

/// The path of the object of a service of the bus.
///
/// The bus lists the objects of a service with `busctl --user tree`, and
/// the members of one object with the `Introspectable` of it. The path
/// of the object is the path of the object of the service that carries
/// the interface that the script means; and the first object of the
/// service when the script does not mean one, or when none of them
/// carries it.
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
pub(super) fn the_path_of_the_service(bus: &str, interface: &str) -> String {
    the_path_of_the_paths(bus, interface, &the_paths_of_the_service(bus))
}

/// The path of the object of a service of the bus among the paths of it.
///
/// The path is the path of the object of the service that carries the
/// interface that the script means; and the first object of the service
/// when the script does not mean one, or when none of them carries it.
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
pub(super) fn the_path_of_the_paths(bus: &str, interface: &str, paths: &[String]) -> String {
    let Some(first) = paths.first() else {
        // The bus says that the service has only the root object.
        return "/".to_string();
    };
    if paths.len() == 1 {
        return first.clone();
    }
    for path in paths {
        if the_object_carries(bus, path, interface) {
            return path.clone();
        }
    }
    first.clone()
}

/// The paths of the objects of a service of the bus.
///
/// The bus prints them as a tree of the paths of the service, and the
/// path is the last word of the line.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_paths_of_the_service(bus: &str) -> Vec<String> {
    // Fallback via `dbus-send` XML introspection (FreeBSD & non-systemd Linux).
    the_paths_of_the_bus(bus).unwrap_or_else(|| {
        let default_path = format!("/{}", bus.replace('.', "/"));
        vec![default_path, "/".to_string()]
    })
}

/// The paths of the objects of a service of the bus, when the bus knows
/// the name of the service.
///
/// The answer is `None` when the bus does not know the name: a `ProgID`
/// of Windows is not a name of the bus, and the guest of the box is the
/// one that makes the object of it. A host without `busctl` asks the
/// introspection of `dbus-send` whether the bus knows the name.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_paths_of_the_bus(bus: &str) -> Option<Vec<String>> {
    if let Ok(output) = Command::new("busctl").args(["--user", "tree", bus]).output() {
        if !output.status.success() {
            return None;
        }
        return Some(
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| {
                    let word = line.split_whitespace().last()?;
                    let path = if word.starts_with('/') {
                        word
                    } else {
                        let start = word.rfind('/')?;
                        &word[start..]
                    };
                    let clean = path.chars().all(|letter| {
                        letter.is_ascii_alphanumeric() || letter == '_' || letter == '/'
                    });
                    clean.then(|| path.to_string())
                })
                .collect(),
        );
    }
    let default_path = format!("/{}", bus.replace('.', "/"));
    dbus_send_introspect_xml(bus, &default_path).map(|_| vec![default_path, "/".to_string()])
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_object_carries(bus: &str, path: &str, interface: &str) -> bool {
    if let Ok(output) = Command::new("busctl")
        .args(["--user", "introspect", bus, path, interface])
        .output()
        && output.status.success() {
            return String::from_utf8_lossy(&output.stdout)
                .lines()
                .any(|line| !line.trim().is_empty() && !line.starts_with("NAME"));
        }
    if let Some(xml) = dbus_send_introspect_xml(bus, path) {
        return xml.contains(&format!("name=\"{interface}\""));
    }
    false
}

/// Whether a kind of a value is the kind of an object.
///
/// The kinds of an object are the `DISPATCH` and the `UNKNOWN`: the value
/// of them is the pointer of an object, and the members of that object
/// are read through it.
pub(super) fn the_kind_is_of_an_object(kind: i64) -> bool {
    let base = kind & 0x0FFF;
    base == THE_DISPATCH || base == THE_UNKNOWN
}

/// The table of an object of the bus: the methods of its interface, in the
/// order the interface declares them.
pub(super) fn the_table_of_the_object(bus: &str, path: &str, interface: &str) -> Vec<String> {
    if let Ok(output) = Command::new("busctl")
        .args(["--user", "introspect", bus, path, interface])
        .output()
        && output.status.success() {
            return String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| {
                    let mut words = line.split_whitespace();
                    let member = words.next()?.strip_prefix('.')?;
                    if words.next() != Some("method") {
                        return None;
                    }
                    Some(member.to_string())
                })
                .collect();
        }
    if let Some(xml) = dbus_send_introspect_xml(bus, path) {
        return parse_dbus_xml_interface_members(&xml, interface, "method");
    }
    Vec::new()
}

/// The name of a property of an interface of the bus (case-insensitive lookup).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_name_of_the_property(
    bus: &str,
    path: &str,
    interface: &str,
    name: &str,
) -> Option<String> {
    if let Ok(output) = Command::new("busctl")
        .args(["--user", "introspect", bus, path, interface])
        .output()
        && output.status.success() {
            return String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| {
                    let mut words = line.split_whitespace();
                    let member = words.next()?.strip_prefix('.')?;
                    if words.next() != Some("property") {
                        return None;
                    }
                    member
                        .eq_ignore_ascii_case(name)
                        .then(|| member.to_string())
                })
                .next();
        }
    let xml = dbus_send_introspect_xml(bus, path)?;
    parse_dbus_xml_interface_members(&xml, interface, "property")
        .into_iter()
        .find(|m| m.eq_ignore_ascii_case(name))
}

/// The answer of `busctl`: a signature letter and the value after it.
pub(super) fn the_bus_answer(text: &str) -> ahk::desktop::ComAnswer {
    let text = text.trim();
    let Some((sig, rest)) = text.split_once(' ') else {
        return ahk::desktop::ComAnswer::Text(text.to_string());
    };
    let rest = rest.trim();
    match sig.chars().next() {
        Some('s') | Some('o') | Some('g') => {
            ahk::desktop::ComAnswer::Text(rest.trim_matches('"').to_string())
        }
        Some('b') => ahk::desktop::ComAnswer::Number(if rest.starts_with("true") { 1.0 } else { 0.0 }),
        Some('u') | Some('i') | Some('x') | Some('t') | Some('n') | Some('q') | Some('d') => {
            ahk::desktop::ComAnswer::Number(rest.parse().unwrap_or(0.0))
        }
        _ => ahk::desktop::ComAnswer::Text(rest.to_string()),
    }
}

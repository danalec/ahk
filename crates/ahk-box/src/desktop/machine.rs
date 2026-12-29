//! `Machine` and `Network` implementations, FreeBSD disk parsers, and system metrics.

use super::*;

impl ahk::desktop::Machine for LabDesktop {
    fn shutdown(&mut self, flags: i64) -> Result<(), String> {
        if std::env::var_os("AHK_DRY_RUN_SHUTDOWN").is_some() {
            return Ok(());
        }
        let user = std::env::var("USER").unwrap_or_default();
        let candidates = unix_shutdown_plan(flags, std::env::consts::OS, &user);
        let mut last_error = String::new();
        for (prog, args) in candidates {
            match Command::new(prog).args(&args).output() {
                Ok(out) if out.status.success() => return Ok(()),
                Ok(out) => {
                    last_error = format!(
                        "{prog} failed: {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    );
                }
                Err(error) => {
                    last_error = format!("{prog}: {error}");
                }
            }
        }
        Err(if last_error.is_empty() {
            "Shutdown failed on this host".to_string()
        } else {
            last_error
        })
    }

    /// Put the icon of the script on the window of the script, and keep it
    /// for the box of a message.
    ///
    /// WHY the name is kept: the box of a message of a Mac is drawn by the
    /// helper of the window, and the icon of the box is the icon of the
    /// script. The icon of the script of the v2 is the one that the tray
    /// shows, and the box of a message of a Mac shows it too.
    fn main_window_set_icon(&mut self, _name: &str, _number: i64) -> Result<(), String> {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            self.icon_of_the_script = Some(_name.to_string());
        }
        Ok(())
    }
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        // The kernel's thread id: gettid of the C library on Linux.
        #[cfg(target_os = "linux")]
        {
            unsafe extern "C" {
                fn gettid() -> i32;
            }
            Ok(unsafe { gettid() } as i64)
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err("this desktop cannot say the thread it runs on".to_string())
        }
    }
    /// The number of the thread that started the process: the kernel's
    /// thread id of the first thread of the process, read once when the
    /// desktop was made.
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        #[cfg(target_os = "linux")]
        {
            the_main_thread_id()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err("this desktop cannot say the thread that started it".to_string())
        }
    }
    /// The handle of the module of the executable that runs the script is a
    /// handle of Windows: the machine of the box loads no module, and the
    /// `A_ModuleHandle` of the fork has no answer here.
    fn the_handle_of_the_module(&mut self) -> Result<i64, String> {
        Err("this desktop has no module whose handle it can say".to_string())
    }
    /// The cipher of the `CryptAES` of the fork is the CryptoAPI of Windows:
    /// the box has no such provider, and it is not about the desktop at all.
    fn crypt_aes(
        &mut self,
        _data: &mut Vec<u8>,
        _password: &str,
        _encrypt: bool,
        _algorithm: u32,
    ) -> Result<Option<u32>, String> {
        Err("this desktop has no AES of the machine to cipher with".to_string())
    }
    /// The module of the memory of the fork is a PE of Windows: the box has
    /// no loader of modules, and it is not about the desktop at all.
    fn memory_load_library(&mut self, _image: &[u8]) -> Result<i64, String> {
        Err("this desktop cannot load a module into the memory of the machine".to_string())
    }
    /// The exports of a module of the memory are the exports of a PE of
    /// Windows: the box has no such module.
    fn memory_get_proc_address(
        &mut self,
        _module: i64,
        _name: &str,
        _ordinal: Option<u16>,
    ) -> Result<i64, String> {
        Err("this desktop cannot read the exports of a module in memory".to_string())
    }
    /// The release of a module of the memory is the release of a PE of
    /// Windows: the box has no such module.
    fn memory_free_library(&mut self, _module: i64) -> Result<(), String> {
        Err("this desktop cannot release a module of the memory of the machine".to_string())
    }
    /// The resources of a module of the memory are the resources of a PE of
    /// Windows: the box has no such module.
    fn memory_find_resource(
        &mut self,
        _module: i64,
        _name: &ahk::desktop::TheNameOfAResource,
        _kind: &ahk::desktop::TheNameOfAResource,
        _language: Option<u16>,
    ) -> Result<i64, String> {
        Err("this desktop cannot read the resources of a module in memory".to_string())
    }
    /// The measure of a resource of a module of the memory is the measure of
    /// a resource of a PE of Windows: the box has no such module.
    fn memory_size_of_resource(&mut self, _module: i64, _resource: i64) -> Result<u32, String> {
        Err("this desktop cannot measure the resources of a module in memory".to_string())
    }
    /// The reading of a resource of a module of the memory is the reading of
    /// a resource of a PE of Windows: the box has no such module.
    fn memory_load_resource(&mut self, _module: i64, _resource: i64) -> Result<i64, String> {
        Err("this desktop cannot read the resources of a module in memory".to_string())
    }
    /// The strings of a module of the memory are the strings of a PE of
    /// Windows: the box has no such module.
    fn memory_load_string(
        &mut self,
        _module: i64,
        _id: u32,
        _language: Option<u16>,
    ) -> Result<String, String> {
        Err("this desktop cannot read the strings of a module in memory".to_string())
    }
    fn create_worker_thread(
        &mut self,
        source: &str,
        dialect: &str,
        function: &str,
        args: Vec<ahk::desktop::ThreadValue>,
        globals: Vec<(String, ahk::desktop::ThreadValue)>,
        shared: Option<ahk::desktop::SharedGlobals>,
    ) -> Result<u64, String> {
        crate::workers::create(a_lab_desktop, source, dialect, function, args, globals, shared)
    }

    fn start_a_thread_of_the_ahk_h(
        &mut self,
        thread: std::sync::Arc<ahk::h::threads::live::TheThread>,
        script: ahk::h::threads::live::TheScript,
        dialect: &'static str,
    ) -> Result<(), String> {
        crate::threads::start(a_lab_desktop, thread, script, dialect)
    }

    fn worker_thread_state(&mut self, id: u64) -> Result<ahk::desktop::WorkerState, String> {
        crate::workers::state(id)
    }

    fn worker_thread_list(&mut self) -> Result<Vec<(u64, String)>, String> {
        crate::workers::list()
    }

    fn tray_set_icon(&mut self, _name: &str) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            self.tray_set_icon(_name)
        }
        #[cfg(not(target_os = "linux"))]
        {
            // WHY the icon is kept on a Mac: the session of a Mac has no
            // tray, and the icon that the script gives to the tray is the
            // icon of the box of a message -- the box of a Mac is drawn by
            // the helper of the window, and the icon of the box is the icon
            // of the script. The tray still refuses, and the reason says
            // why.
            #[cfg(target_os = "macos")]
            {
                self.icon_of_the_script = the_icon_of_the_message_box(_name);
            }
            Err("the tray of the session is a thing of the session of the box.".to_string())
        }
    }

    fn tray_of_the_script_is_shown(&mut self) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            self.tray_of_the_script_is_shown()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err("the tray of the session is a thing of the session of the box.".to_string())
        }
    }

    fn tray_exit_was_asked(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        if !self.tray_exit_asked
            && let Ok(text) = std::fs::read_to_string(the_events_of_the_window())
            && text.lines().any(|line| line.trim() == "tray-exit")
        {
            self.tray_exit_asked = true;
        }
        self.tray_exit_asked
    }

    fn tray_of_the_script_is_removed(&mut self) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            self.tray_of_the_script_is_removed()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(())
        }
    }

    fn windows_directory(&mut self) -> Result<String, String> {
        #[cfg(target_os = "linux")]
        {
            self.windows_directory()
        }
        #[cfg(target_os = "macos")]
        {
            // A Mac has no directory of a Windows, and the root of the
            // machine is what it answers for the one.
            Ok("/".to_string())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            // The machine is a Windows of its own, and it says where its
            // system is.
            std::env::var("SystemRoot").map_err(|error| error.to_string())
        }
    }
    fn program_files(&mut self) -> Result<String, String> {
        #[cfg(target_os = "linux")]
        {
            self.program_files()
        }
        #[cfg(target_os = "macos")]
        {
            // The programs of a Mac are the applications of it, and they
            // are all in the same folder.
            Ok("/Applications".to_string())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            // The machine is a Windows of its own, and it says where the
            // programs of the user are.
            std::env::var("ProgramFiles").map_err(|error| error.to_string())
        }
    }

    fn registry_create_key(&mut self, key: &str) -> Result<(), String> {
        crate::registry::create_key(key)
    }

    /// The items of a key of the store, for the `Loop, Reg` of the v1.
    fn registry_enumerate(
        &mut self,
        key: &str,
        mode: &str,
        quiet: bool,
    ) -> Result<Vec<ahk::desktop::TheRegEntry>, String> {
        crate::registry::enumerate(key, mode, quiet)
    }

    /// The code of the last error of the machine.
    ///
    /// The error of a machine of Linux is the `errno` of the thread, and
    /// the tree reads the place where the C library keeps it.
    fn last_error(&mut self) -> Result<i64, String> {
        Ok(crate::errors::last_error())
    }

    /// The error of the machine is told, and it is the one that the next
    /// call of the script sees.
    fn set_last_error(&mut self, code: i64) -> Result<(), String> {
        crate::errors::set_last_error(code);
        Ok(())
    }

    /// The text that the machine says about the code of an error.
    fn the_text_of_an_error(&mut self, code: i64) -> Result<String, String> {
        Ok(crate::errors::the_text_of(code))
    }

    fn registry_delete_key(&mut self, key: &str) -> Result<(), String> {
        crate::registry::delete_key(key)
    }

    fn registry_delete(&mut self, key: &str, name: &str) -> Result<(), String> {
        crate::registry::delete(key, name)
    }

    fn registry_write(
        &mut self,
        key: &str,
        name: &str,
        kind: &str,
        value: &str,
    ) -> Result<(), String> {
        crate::registry::write(key, name, kind, value)
    }

    fn registry_value(
        &mut self,
        key: &str,
        name: &str,
    ) -> Result<Option<(String, String)>, String> {
        crate::registry::value_of(key, name)
    }
    fn drive_set_label(&mut self, path: &str, label: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let target = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("diskutil")
                .args(["rename", &target, label])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "the label of {path} was not written: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let fs = the_filesystem_of(path).unwrap_or_default();
            let output = match fs.as_str() {
                "ufs" => Command::new("tunefs").args(["-L", label, &device]).output(),
                "msdosfs" | "vfat" | "fat" => Command::new("mlabel")
                    .args(["-i", &device, &format!("::{label}")])
                    .output(),
                _ => Command::new("glabel").args(["label", label, &device]).output(),
            }
            .map_err(|error| error.to_string())?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "the label of {path} was not written: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = match the_device_of(path) {
                Some(device) => device,
                None => return Err(format!("the drive of {path} is not there")),
            };
            // The tool that writes a label is the filesystem's: ext* carries
            // e2label, the FAT family carries mlabel, and ntfs carries ntfslabel.
            let filesystem = the_filesystem_of(path).unwrap_or_default();
            let mut command = match filesystem.as_str() {
                fs if fs.starts_with("ext") => {
                    let mut command = Command::new("e2label");
                    command.arg(&device).arg(label);
                    command
                }
                "vfat" | "msdos" | "fat" => {
                    let mut command = Command::new("mlabel");
                    command.arg("-i").arg(&device).arg(format!("::{label}"));
                    command
                }
                "ntfs" => {
                    let mut command = Command::new("ntfslabel");
                    command.arg(&device).arg(label);
                    command
                }
                other => {
                    return Err(format!(
                        "the filesystem {other} of {path} has no label tool on this box"
                    ));
                }
            };
            let output = command.output().map_err(|error| error.to_string())?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "the label of {path} was not written: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
    }
    fn drive_retract(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.drive_eject(path)
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let mut cmd = Command::new("cdcontrol");
            if device.starts_with("/dev/") {
                cmd.args(["-f", &device]);
            }
            let output = cmd.arg("close").output().map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not retracted: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("udisksctl")
                .args(["power-off", "-b", &device])
                .output();
            match output {
                Ok(out) if out.status.success() => Ok(()),
                Ok(out) => Err(format!(
                    "the drive of {path} was not spun down: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(error) => Err(error.to_string()),
            }
        }
    }
    fn drive_unlock(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let target = the_device_of(path).unwrap_or_else(|| path.to_string());
            let apfs = Command::new("diskutil")
                .args(["apfs", "unlockVolume", &target])
                .output();
            if let Ok(out) = apfs
                && out.status.success()
            {
                return Ok(());
            }
            let output = Command::new("diskutil")
                .args(["mount", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not unlocked: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            // FreeBSD `<sys/cdio.h>`: `CDIOCALLOW = _IO('c', 27) = 0x2000_631b`.
            use std::os::unix::io::AsRawFd;
            const CDIOCALLOW: u64 = 0x2000_631b;
            let device = the_device_of(path).unwrap_or_else(|| {
                if path.starts_with("/dev/") {
                    path.to_string()
                } else {
                    "/dev/cd0".to_string()
                }
            });
            let file = std::fs::OpenOptions::new()
                .read(true)
                .open(&device)
                .map_err(|error| format!("the drive {device} could not be opened: {error}"))?;
            let rc = unsafe { crate::sys::ioctl_number(file.as_raw_fd(), CDIOCALLOW, 0) };
            if rc == 0 {
                return Ok(());
            }
            Err(format!(
                "the drive {device} was not unlocked: {}",
                std::io::Error::last_os_error()
            ))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("udisksctl")
                .args(["unlock", "-b", &device])
                .output();
            match output {
                Ok(out) if out.status.success() => Ok(()),
                Ok(out) => Err(format!(
                    "the drive of {path} was not unlocked: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(error) => Err(error.to_string()),
            }
        }
    }
    fn drive_lock(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let target = the_device_of(path).unwrap_or_else(|| path.to_string());
            let apfs = Command::new("diskutil")
                .args(["apfs", "lockVolume", &target])
                .output();
            if let Ok(out) = apfs
                && out.status.success()
            {
                return Ok(());
            }
            let output = Command::new("diskutil")
                .args(["unmount", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not locked: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            // FreeBSD `<sys/cdio.h>`: `CDIOCPREVENT = _IO('c', 26) = 0x2000_631a`.
            use std::os::unix::io::AsRawFd;
            const CDIOCPREVENT: u64 = 0x2000_631a;
            let device = the_device_of(path).unwrap_or_else(|| {
                if path.starts_with("/dev/") {
                    path.to_string()
                } else {
                    "/dev/cd0".to_string()
                }
            });
            let file = std::fs::OpenOptions::new()
                .read(true)
                .open(&device)
                .map_err(|error| format!("the drive {device} could not be opened: {error}"))?;
            let rc = unsafe { crate::sys::ioctl_number(file.as_raw_fd(), CDIOCPREVENT, 0) };
            if rc == 0 {
                return Ok(());
            }
            Err(format!(
                "the drive {device} was not locked: {}",
                std::io::Error::last_os_error()
            ))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("udisksctl")
                .args(["lock", "-b", &device])
                .output();
            match output {
                Ok(out) if out.status.success() => Ok(()),
                Ok(out) => Err(format!(
                    "the drive of {path} was not locked: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(error) => Err(error.to_string()),
            }
        }
    }
    fn drive_eject(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let target = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("diskutil")
                .args(["eject", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not ejected: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let mut cmd = Command::new("cdcontrol");
            if device.starts_with("/dev/") {
                cmd.args(["-f", &device]);
            }
            let output = cmd.arg("eject").output().map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not ejected: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let output = Command::new("eject").arg(path).output();
            match output {
                Ok(out) if out.status.success() => Ok(()),
                Ok(out) => Err(format!(
                    "the drive of {path} was not ejected: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(error) => Err(error.to_string()),
            }
        }
    }
    fn drive_status_cd(&mut self, path: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let target = match the_device_of(path) {
                Some(device) => device,
                None => return Ok(None),
            };
            let output = Command::new("diskutil")
                .args(["info", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Ok(None);
            }
            let text = String::from_utf8_lossy(&output.stdout);
            if crate::macos::tools::diskutil_field(&text, "Optical Media Type").is_some() {
                return Ok(Some("stopped".to_string()));
            }
            Ok(None)
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = match the_device_of(path) {
                Some(device) => device,
                None => return Ok(None),
            };
            if !device.starts_with("/dev/cd") {
                return Ok(None);
            }
            let output = Command::new("cdcontrol")
                .args(["-f", &device, "status"])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(Some("stopped".to_string()));
            }
            Ok(Some("not ready".to_string()))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = match the_device_of(path) {
                Some(device) => device,
                None => return Ok(None),
            };
            let output = Command::new("lsblk")
                .args(["-no", "TYPE", &device])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Ok(None);
            }
            let kind = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if kind != "rom" {
                return Ok(None);
            }
            Ok(Some("not ready".to_string()))
        }
    }
    fn drive_list(&mut self) -> Result<Vec<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let output = Command::new("diskutil")
                .arg("list")
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Err("the machine did not list its drives".to_string());
            }
            Ok(crate::macos::tools::diskutil_list_disks(
                &String::from_utf8_lossy(&output.stdout),
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            let output = Command::new("sysctl")
                .args(["-n", "kern.disks"])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Err("the machine did not list its drives".to_string());
            }
            Ok(freebsd_sysctl_disks(&String::from_utf8_lossy(&output.stdout)))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            // `-d` asks about the drives alone and not their partitions, and `-e 7`
            // leaves the loop and ram devices out: the drives of the machine are
            // the ones a script can hold and unmount.
            let output = Command::new("lsblk")
                .args(["-dno", "NAME", "-e", "7"])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Err("the machine did not list its drives".to_string());
            }
            Ok(String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::to_string)
                .filter(|name| !name.is_empty())
                .collect())
        }
    }
    fn drive_serial(&mut self, path: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let target = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            let output = Command::new("diskutil")
                .args(["info", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Ok(if std::path::Path::new(path).exists() {
                    Some(String::new())
                } else {
                    None
                });
            }
            let text = String::from_utf8_lossy(&output.stdout);
            let serial = crate::macos::tools::diskutil_field(&text, "Volume UUID")
                .or_else(|| crate::macos::tools::diskutil_field(&text, "Disk / Partition UUID"))
                .unwrap_or_default();
            Ok(Some(serial))
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            let disk = freebsd_base_disk(&device);
            let mut cmd = Command::new("geom");
            cmd.args(["disk", "list"]);
            if !disk.is_empty() {
                cmd.arg(&disk);
            }
            let output = cmd.output().map_err(|error| error.to_string())?;
            if output.status.success()
                && let Some(ident) =
                    freebsd_geom_disk_ident(&String::from_utf8_lossy(&output.stdout))
            {
                return Ok(Some(ident));
            }
            Ok(if std::path::Path::new(path).exists() {
                Some(String::new())
            } else {
                None
            })
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            // The serial lives on the DISK, and a path usually names a partition
            // of it: walk up to the parent device when the partition says none.
            let mut device = device;
            for _ in 0..2 {
                let output = Command::new("lsblk")
                    .args(["-no", "SERIAL", &device])
                    .output()
                    .map_err(|error| error.to_string())?;
                if output.status.success() {
                    let serial = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    if !serial.is_empty() {
                        return Ok(Some(serial));
                    }
                } else if std::path::Path::new(path).exists() {
                    return Ok(Some(String::new()));
                }
                let parent = Command::new("lsblk")
                    .args(["-no", "PKNAME", &device])
                    .output()
                    .map_err(|error| error.to_string())?;
                if !parent.status.success() {
                    break;
                }
                let name = String::from_utf8_lossy(&parent.stdout).trim().to_string();
                if name.is_empty() {
                    break;
                }
                device = format!("/dev/{name}");
            }
            Ok(None)
        }
    }
    fn drive_label(&mut self, path: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let target = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            let output = Command::new("diskutil")
                .args(["info", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Ok(if std::path::Path::new(path).exists() {
                    Some(String::new())
                } else {
                    None
                });
            }
            let text = String::from_utf8_lossy(&output.stdout);
            Ok(Some(
                crate::macos::tools::diskutil_field(&text, "Volume Name").unwrap_or_default(),
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            let output = Command::new("glabel")
                .arg("status")
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                return Ok(Some(
                    freebsd_glabel_for_device(&text, &device).unwrap_or_default(),
                ));
            }
            Ok(if std::path::Path::new(path).exists() {
                Some(String::new())
            } else {
                None
            })
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            match the_device_of(path) {
                Some(device) => {
                    let output = Command::new("lsblk")
                        .args(["-no", "LABEL", &device])
                        .output()
                        .map_err(|error| error.to_string())?;
                    if !output.status.success() {
                        return Ok(if std::path::Path::new(path).exists() {
                            Some(String::new())
                        } else {
                            None
                        });
                    }
                    Ok(Some(
                        String::from_utf8_lossy(&output.stdout).trim().to_string(),
                    ))
                }
                None => Ok(if std::path::Path::new(path).exists() {
                    Some(String::new())
                } else {
                    None
                }),
            }
        }
    }
    fn drive_space(&mut self, path: &str) -> Result<Option<ahk::desktop::DriveSpace>, String> {
        // WHY the gate is not on every machine: the space of a drive is read
        // with the `df` of the machine -- a program of every Unix -- and the
        // type of the filesystem comes from the table of the volumes, which
        // the kernel of a Mac and the `mount` of a FreeBSD publish. The
        // label, the serial and the ejection of a drive need the tools of a
        // Linux, and they refuse with that reason.
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        the_tools_of_the_drives()?;
        // The drive of a path is the filesystem that the path is on, and `df`
        // is the tool that says it. `-P` is the POSIX form, which is one line
        // per drive and a fixed order of the columns, and `-k` counts the
        // blocks in a thousand bytes, which is the unit the answer is in.
        let output = Command::new("df")
            .arg("-Pk")
            .arg(path)
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            // A path whose drive cannot be read is a drive that is not there:
            // the command that asked decides what that means, because v2 does
            // not answer the same thing for every one of them.
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let fields: Vec<&str> = text
            .lines()
            .nth(1)
            .unwrap_or_default()
            .split_whitespace()
            .collect();
        if fields.len() < 4 {
            return Err(format!("the machine did not describe the drive of {path}"));
        }
        let blocks: i64 = fields[1].parse().unwrap_or(0);
        let available: i64 = fields[3].parse().unwrap_or(0);
        let filesystem = the_filesystem_of(path).unwrap_or_default();
        let kind = if filesystem.is_empty() {
            String::new()
        } else {
            the_kind_of(&filesystem)
        };
        Ok(Some(ahk::desktop::DriveSpace {
            free: available / 1024,
            capacity: blocks / 1024,
            filesystem,
            kind,
        }))
    }
    fn executable(&mut self) -> Result<String, String> {
        crate::machine::executable()
    }
    fn user_name(&mut self) -> Result<String, String> {
        crate::machine::user_name()
    }
    fn computer_name(&mut self) -> Result<String, String> {
        crate::machine::computer_name()
    }
    fn shell(&mut self) -> Result<String, String> {
        crate::machine::shell()
    }
    fn folders(&mut self) -> Result<Folders, String> {
        crate::machine::folders()
    }
    fn os_version(&mut self) -> Result<String, String> {
        crate::machine::os_version()
    }
    fn language(&mut self) -> Result<String, String> {
        crate::machine::language()
    }
    fn system_language_id(&mut self) -> Result<u16, String> {
        crate::machine::system_language_id()
    }
    fn is_admin(&mut self) -> Result<bool, String> {
        crate::machine::is_admin()
    }
    fn idle_times(&mut self) -> Result<Idle, String> {
        // The Mac keeps the time of the last event of every kind, and the
        // box keeps none.
        #[cfg(target_os = "macos")]
        {
            Ok(self.mac()?.idle_times())
        }
        #[cfg(not(target_os = "macos"))]
        {
            crate::machine::idle_times()
        }
    }
    fn output_debug(&mut self, text: &str) -> Result<(), String> {
        // The debugger of the machine is the standard error of the process:
        // the report of the runner is the standard output, and it is not
        // touched.
        eprintln!("{text}");
        Ok(())
    }
    fn drive(&mut self, path: &str) -> Result<Option<ahk::desktop::Drive>, String> {
        crate::drives::drive(path)
    }
    /// The kind of the drive that a path is on.
    ///
    /// The kinds are the words of the v2 -- "Fixed", "Removable",
    /// "Network", "CDROM" and "Unknown" -- and the table of the mounted
    /// volumes of the machine says which one each of them is.
    fn drive_type(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::drives::drive_type(path)
    }
    /// The icon of a file of the machine.
    ///
    /// The icon of a file is the picture of it, and the tree reads the
    /// pictures it knows (the PNG and the ICO). A file that is not one of
    /// them has no icon that the tree can read, and the answer is the
    /// reason of the machine.
    ///
    /// The number is the place of the icon in the file: the tree reads the
    /// first picture of the file, and the icon of the file is the one.
    fn icon_of_a_file(&mut self, path: &str, _number: i64) -> Result<(), String> {
        crate::pictures::read(path).map(|_| ())
    }

    /// Resolve a bare module name to a file path on the machine: POSIX boxes
    /// do not search Windows PE icon resources (`shell32.dll` etc.).
    fn the_path_of_a_module(&mut self, _name: &str) -> Result<String, String> {
        Err("this desktop cannot resolve the modules of the machine".to_string())
    }

    /// The state of the drive that a path is on.
    ///
    /// The state of the v2 is "Ready" or "NotReady", and the mount of the
    /// volume says which one it is.
    fn drive_status(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::drives::drive_status(path)
    }
}

/// The dialogs of the box.
///
/// The box has zenity, and zenity is the window of the session: it
/// opens the dialog on the display of the user and waits for the
/// answer. The exit code of zenity says how the dialog ended: 0 is
/// the OK button, 1 is the Cancel button and 5 is the timeout.
///
/// Measured on the box: zenity 4.2.2 answers the entry
/// with the text of the user, and it exits with 5 when the timeout of
/// the options goes by.
impl ahk::desktop::Network for LabDesktop {
    fn send_mail(&mut self, message: &ahk::desktop::MailMessage) -> Result<(), String> {
        // The mail transfer agent of the box: `sendmail -t` reads the
        // recipients from the headers of the message.
        let mut text = String::new();
        if !message.from.is_empty() {
            text.push_str(&format!("From: {}\n", message.from));
        }
        text.push_str(&format!("To: {}\n", message.to.join(", ")));
        if !message.cc.is_empty() {
            text.push_str(&format!("Cc: {}\n", message.cc.join(", ")));
        }
        if !message.bcc.is_empty() {
            text.push_str(&format!("Bcc: {}\n", message.bcc.join(", ")));
        }
        text.push_str(&format!("Subject: {}\n\n", message.subject));
        text.push_str(&message.body);
        let mut child = std::process::Command::new("sendmail")
            .arg("-t")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?;
        if let Some(mut sin) = child.stdin.take() {
            use std::io::Write;
            sin.write_all(text.as_bytes())
                .map_err(|error| error.to_string())?;
        }
        let status = child.wait().map_err(|error| error.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("the mail transfer agent refused the message".to_string())
        }
    }
    fn download(&mut self, url: &str, file: &str) -> Result<String, String> {
        crate::network::download(url, file)
    }

    fn ip_addresses(&mut self) -> Result<Vec<String>, String> {
        crate::network::ip_addresses()
    }
}


/// Parse whitespace-separated disk names from FreeBSD `sysctl -n kern.disks`.
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
pub(super) fn freebsd_sysctl_disks(output: &str) -> Vec<String> {
    output
        .split_whitespace()
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

/// Extract the base FreeBSD disk name from a device node (e.g. `"/dev/vtbd0p3"` -> `"vtbd0"`,
/// `"/dev/nda0p2"` -> `"nda0"`).
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
pub(super) fn freebsd_base_disk(device: &str) -> String {
    let leaf = device.strip_prefix("/dev/").unwrap_or(device);
    if let Some((base, rest)) = leaf.split_once('p')
        && !base.is_empty()
        && rest.chars().all(|c| c.is_ascii_digit())
    {
        return base.to_string();
    }
    if let Some((base, rest)) = leaf.split_once('s')
        && !base.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
    {
        return base.to_string();
    }
    leaf.to_string()
}

/// Match a FreeBSD `glabel status` line for a device node and return its label.
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
pub(super) fn freebsd_glabel_for_device(output: &str, device: &str) -> Option<String> {
    let wanted = device.strip_prefix("/dev/").unwrap_or(device);
    for line in output.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 3 && cols[2] == wanted {
            let label = cols[0].rsplit('/').next().unwrap_or(cols[0]);
            if !label.is_empty() {
                return Some(label.to_string());
            }
        }
    }
    None
}

/// Extract the `ident:` (serial number) field from FreeBSD `geom disk list` output.
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
pub(super) fn freebsd_geom_disk_ident(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("ident:") {
            let val = rest.trim();
            if !val.is_empty() && val != "(null)" {
                return Some(val.to_string());
            }
        }
    }
    None
}


/// Compute Win32 `GetSystemMetrics` (`0..=102`) values for Unix desktops
/// (Linux X11/Wayland, macOS, FreeBSD) using live screen dimensions, DPI scale,
/// and monitor count.
pub(crate) fn unix_system_metric(
    metric: i32,
    width: i64,
    height: i64,
    dpi: i64,
    monitors: i64,
) -> Option<i64> {
    let scale = |base_96: i64| -> i64 { ((base_96 as f64) * (dpi.max(48) as f64) / 96.0).round() as i64 };
    let val = match metric {
        0 => width,                                 // SM_CXSCREEN
        1 => height,                                // SM_CYSCREEN
        2 => scale(17),                             // SM_CXVSCROLL
        3 => scale(17),                             // SM_CYHSCROLL
        4 => scale(23),                             // SM_CYCAPTION
        5 => scale(1),                              // SM_CXBORDER
        6 => scale(1),                              // SM_CYBORDER
        7 | 8 => scale(3),                          // SM_CXFIXEDFRAME / SM_CYFIXEDFRAME
        9 => scale(17),                             // SM_CYVTHUMB
        10 => scale(17),                            // SM_CXHTHUMB
        11 | 12 => scale(32),                       // SM_CXICON / SM_CYICON
        13 | 14 => scale(32),                       // SM_CXCURSOR / SM_CYCURSOR
        15 => scale(20),                            // SM_CYMENU
        16 => width,                                // SM_CXFULLSCREEN
        17 => (height - scale(23)).max(0),          // SM_CYFULLSCREEN
        18 => 0,                                    // SM_CYKANJIWINDOW
        19 => 1,                                    // SM_MOUSEPRESENT
        20 => scale(17),                            // SM_CYVSCROLL
        21 => scale(17),                            // SM_CXHSCROLL
        22 => 0,                                    // SM_DEBUG
        23 => 0,                                    // SM_SWAPBUTTON
        28 => scale(136),                           // SM_CXMIN
        29 => scale(39),                            // SM_CYMIN
        30 => scale(36),                            // SM_CXSIZE
        31 => scale(22),                            // SM_CYSIZE
        32 | 33 => scale(4),                        // SM_CXSIZEFRAME / SM_CYSIZEFRAME
        34 => scale(136),                           // SM_CXMINTRACK
        35 => scale(39),                            // SM_CYMINTRACK
        36 | 37 => scale(4),                        // SM_CXDOUBLECLK / SM_CYDOUBLECLK
        38 | 39 => scale(75),                       // SM_CXICONSPACING / SM_CYICONSPACING
        40 => 0,                                    // SM_MENUDROPALIGNMENT
        41 => 0,                                    // SM_PENWINDOWS
        42 => 1,                                    // SM_DBCSENABLED (UTF-8)
        43 => 3,                                    // SM_CMOUSEBUTTONS
        44 => 0,                                    // SM_SECURE
        45 | 46 => scale(2),                        // SM_CXEDGE / SM_CYEDGE
        47 => scale(160),                           // SM_CXMINSPACING
        48 => scale(24),                            // SM_CYMINSPACING
        49 | 50 => scale(16),                       // SM_CXSMICON / SM_CYSMICON
        51 => scale(22),                            // SM_CYSMCAPTION
        52 | 53 => scale(22),                       // SM_CXSMSIZE / SM_CYSMSIZE
        54 | 55 => scale(19),                       // SM_CXMENUSIZE / SM_CYMENUSIZE
        56 => 8,                                    // SM_ARRANGE
        57 => scale(154),                           // SM_CXMINIMIZED
        58 => scale(24),                            // SM_CYMINIMIZED
        59 => width + scale(20),                    // SM_CXMAXTRACK
        60 => height + scale(20),                   // SM_CYMAXTRACK
        61 => width,                                // SM_CXMAXIMIZED
        62 => height,                               // SM_CYMAXIMIZED
        63 => 3,                                    // SM_NETWORK (network present)
        67 => 0,                                    // SM_CLEANBOOT (normal boot)
        68 | 69 => scale(4),                        // SM_CXDRAG / SM_CYDRAG
        70 => 0,                                    // SM_SHOWSOUNDS
        71 | 72 => scale(15),                       // SM_CXMENUCHECK / SM_CYMENUCHECK
        73 => 0,                                    // SM_SLOWMACHINE
        74 => 0,                                    // SM_MIDEASTENABLED
        75 => 1,                                    // SM_MOUSEWHEELPRESENT
        76 | 77 => 0,                               // SM_XVIRTUALSCREEN / SM_YVIRTUALSCREEN
        78 => width,                                // SM_CXVIRTUALSCREEN
        79 => height,                               // SM_CYVIRTUALSCREEN
        80 => monitors.max(1),                      // SM_CMONITORS
        81 => 1,                                    // SM_SAMEDISPLAYFORMAT
        82 => 1,                                    // SM_IMMENABLED
        83 | 84 => scale(1),                        // SM_CXFOCUSBORDER / SM_CYFOCUSBORDER
        86..=89 => 0,                               // Tablet/MediaCenter/Starter/ServerR2
        91 => 1,                                    // SM_MOUSEHORIZONTALWHEELPRESENT
        92 => scale(4),                             // SM_CXPADDEDBORDER
        93..=102 => 0,                              // Digitizer/Touch/Remote/etc.
        _ => return None,
    };
    Some(val)
}



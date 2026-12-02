//! The network of the machine.
//!
//! The addresses of the machine are read with the API of the network of
//! Windows: `GetAdaptersAddresses` walks the adapters of the machine
//! and the addresses of them, and the loopback is not among them.
//!
//! The way out to the network is `curl`: the machine has had it since
//! Windows 10, and it is the way the download of a file is made.

use std::process::Command;

use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH, IP_ADAPTER_UNICAST_ADDRESS_LH,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC, SOCKADDR_IN};

/// The addresses of the machine, one for each adapter.
///
/// The shape is the one of the binary of v2.0.19, measured:
/// `SysGetIPAddresses` answers an array of the addresses of the machine,
/// the addresses of the loopback are not among them, and the addresses
/// are the ones of the version four.
pub fn ip_addresses() -> Result<Vec<String>, String> {
    let mut size = 0u32;
    // The first call asks the size of the list of the adapters: it
    // answers the error of the machine, and the size in the number.
    unsafe {
        GetAdaptersAddresses(
            AF_UNSPEC as u32,
            Default::default(),
            std::ptr::null(),
            std::ptr::null_mut(),
            &mut size,
        );
    }
    if size == 0 {
        return Err("the machine did not say the adapters of its network.".to_string());
    }
    let mut buffer = vec![0u8; size as usize];
    let adapters = buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
    let answer = unsafe {
        GetAdaptersAddresses(
            AF_UNSPEC as u32,
            Default::default(),
            std::ptr::null(),
            adapters,
            &mut size,
        )
    };
    if answer != 0 {
        return Err(format!(
            "the machine did not give the adapters of its network: the code is {answer}."
        ));
    }
    let mut addresses: Vec<String> = Vec::new();
    let mut adapter = adapters;
    while !adapter.is_null() {
        let mut unicast = unsafe { (*adapter).FirstUnicastAddress };
        while !unicast.is_null() {
            if let Some(address) = the_address_of(unsafe { &*unicast }) {
                if !addresses.contains(&address) {
                    addresses.push(address);
                }
            }
            unicast = unsafe { (*unicast).Next };
        }
        adapter = unsafe { (*adapter).Next };
    }
    Ok(addresses)
}

/// The address of one of the unicast addresses of an adapter.
///
/// The address is a socket address, and the one of the version four has
/// the four bytes of it after the port.
fn the_address_of(unicast: &IP_ADAPTER_UNICAST_ADDRESS_LH) -> Option<String> {
    let address = unicast.Address.lpSockaddr;
    if address.is_null() {
        return None;
    }
    let family = unsafe { (*address).sa_family };
    if family != AF_INET {
        return None;
    }
    let bytes = unsafe {
        let sin = address as *const SOCKADDR_IN;
        let union = &(*sin).sin_addr.S_un;
        let bytes = &union.S_un_b;
        [bytes.s_b1, bytes.s_b2, bytes.s_b3, bytes.s_b4]
    };
    let text = format!("{}.{}.{}.{}", bytes[0], bytes[1], bytes[2], bytes[3]);
    // The loopback is the machine talking to itself, and the binary does
    // not answer it.
    if text.starts_with("127.") {
        return None;
    }
    Some(text)
}

/// A file of the network is fetched and written on the disk.
///
/// The way out is `curl`, the tool that the machine has.
pub fn download(url: &str, file: &str) -> Result<String, String> {
    let output = Command::new("curl")
        .arg("-sS")
        .arg("-L")
        .arg("-o")
        .arg(file)
        .arg(url)
        .output()
        .map_err(|error| format!("the machine did not run curl: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "the file was not fetched: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(file.to_string())
}

/// Send an e-mail message over plain SMTP (`MailMessage.host:port`).
pub fn send_mail(message: &ahk::desktop::MailMessage) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    if message.host.trim().is_empty() {
        return Err("send_mail requires an SMTP host.".to_string());
    }
    let port = if message.port == 0 { 25 } else { message.port };
    let addr = format!("{}:{port}", message.host.trim());
    let stream = TcpStream::connect(&addr)
        .map_err(|error| format!("could not connect to SMTP server {addr}: {error}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
    let mut writer = stream
        .try_clone()
        .map_err(|error| format!("could not clone SMTP stream: {error}"))?;
    let mut reader = BufReader::new(stream);

    fn read_reply(reader: &mut BufReader<TcpStream>) -> Result<(u16, String), String> {
        let mut last = String::new();
        loop {
            last.clear();
            let n = reader
                .read_line(&mut last)
                .map_err(|error| format!("SMTP read failed: {error}"))?;
            if n == 0 {
                return Err("SMTP server closed the connection unexpectedly.".to_string());
            }
            let bytes = last.as_bytes();
            if bytes.len() >= 4 && bytes[3] == b'-' {
                continue;
            }
            let code = last
                .get(..3)
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            return Ok((code, last.trim().to_string()));
        }
    }

    fn expect(
        reader: &mut BufReader<TcpStream>,
        ok_prefix: u16,
    ) -> Result<(), String> {
        let (code, line) = read_reply(reader)?;
        if code / 100 == ok_prefix {
            Ok(())
        } else {
            Err(format!("SMTP server refused: {line}"))
        }
    }

    fn cmd(
        writer: &mut TcpStream,
        reader: &mut BufReader<TcpStream>,
        line: &str,
        ok_prefix: u16,
    ) -> Result<(), String> {
        writer
            .write_all(format!("{line}\r\n").as_bytes())
            .and_then(|_| writer.flush())
            .map_err(|error| format!("SMTP write failed: {error}"))?;
        expect(reader, ok_prefix)
    }

    expect(&mut reader, 2)?;
    cmd(&mut writer, &mut reader, "EHLO localhost", 2)?;
    cmd(
        &mut writer,
        &mut reader,
        &format!("MAIL FROM:<{}>", message.from.trim()),
        2,
    )?;
    for rcpt in message
        .to
        .iter()
        .chain(message.cc.iter())
        .chain(message.bcc.iter())
    {
        if !rcpt.trim().is_empty() {
            cmd(
                &mut writer,
                &mut reader,
                &format!("RCPT TO:<{}>", rcpt.trim()),
                2,
            )?;
        }
    }
    cmd(&mut writer, &mut reader, "DATA", 3)?;
    let mut payload = String::new();
    if !message.from.is_empty() {
        payload.push_str(&format!("From: {}\r\n", message.from));
    }
    if !message.to.is_empty() {
        payload.push_str(&format!("To: {}\r\n", message.to.join(", ")));
    }
    if !message.cc.is_empty() {
        payload.push_str(&format!("Cc: {}\r\n", message.cc.join(", ")));
    }
    if let Some(reply_to) = &message.reply_to {
        if !reply_to.is_empty() {
            payload.push_str(&format!("Reply-To: {reply_to}\r\n"));
        }
    }
    for (k, v) in &message.headers {
        payload.push_str(&format!("{k}: {v}\r\n"));
    }
    payload.push_str(&format!("Subject: {}\r\n\r\n", message.subject));
    for line in message.body.lines() {
        if line.starts_with('.') {
            payload.push('.');
        }
        payload.push_str(line);
        payload.push_str("\r\n");
    }
    payload.push_str(".\r\n");
    writer
        .write_all(payload.as_bytes())
        .and_then(|_| writer.flush())
        .map_err(|error| format!("SMTP DATA write failed: {error}"))?;
    expect(&mut reader, 2)?;
    let _ = cmd(&mut writer, &mut reader, "QUIT", 2);
    Ok(())
}

// SPDX-License-Identifier: Apache-2.0
//! The MCP server of the tree over a socket.
//!
//! WHY: the server on stdio (`--mcp`) is for a client that starts the
//! process and speaks to it through its pipes. A machine that is not the
//! one the client runs on -- a Windows XP guest of the lab, for instance --
//! has no such client: it is a machine on the other side of a network, and
//! the only thing it can offer is a port.
//!
//! So the same protocol goes over a TCP socket: one JSON object per line
//! in, one per line out, the framing of the stdio server unchanged. The
//! tools are the same tools, and they run against the desktop of the
//! machine that serves them -- which is the point: a script that runs in
//! the XP guest drives the keyboard, the pointer and the screen of the XP
//! guest, with the Win32 calls of the era (`SendInput`, `BitBlt`,
//! `EnumWindows`), and not with an emulation of them.
//!
//! The three answers of the host are the same as the ones of the stdio
//! server: `check`, `run` and `surface`. The `run` is the one that matters
//! for the instrumentation: it drives the desktop of the machine that
//! serves, and reports every statement, whether it worked and how long it
//! took.
//!
//! WHY the port is bound and not inherited: the server of a lab machine
//! is a service of the machine, and it listens where the caller says.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

use crate::mcp::handle_line;

/// The port the server listens on when the caller does not name one.
pub const DEFAULT_PORT: u16 = 7739;

/// Serve the MCP on a socket until the process is stopped.
///
/// The address is the one the caller names: `127.0.0.1:7739` by default,
/// which is the loopback of the machine itself. A service that other
/// machines reach listens on `0.0.0.0`.
pub fn serve(address: &str) -> Result<(), String> {
    let listener = TcpListener::bind(address)
        .map_err(|error| format!("the socket {address} is not there: {error}"))?;
    // The port that was bound is asked back, because a port of 0 is a
    // request for one that the machine chooses.
    let bound = listener
        .local_addr()
        .map(|address| address.port())
        .unwrap_or(DEFAULT_PORT);
    eprintln!("ahk: serving the MCP on {address} (port {bound})");
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        // A connection that breaks is a connection that ends: it must not
        // take the server down with it.
        if let Err(reason) = the_connection(stream) {
            eprintln!("ahk: a connection ended: {reason}");
        }
    }
    Ok(())
}

/// One connection: the lines that come in are answered, one by one.
fn the_connection(stream: TcpStream) -> Result<(), String> {
    let reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
    let mut writer = stream;
    for line in reader.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = handle_line(&line) {
            writeln!(writer, "{answer}").map_err(|error| error.to_string())?;
            writer.flush().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// The address the caller asked for, and the port it named.
///
/// WHY the two are separate: the address may be a name (`0.0.0.0`), and
/// the port may be absent, in which case the default of the module is the
/// one that is used.
pub fn the_address(argument: Option<&str>) -> String {
    let Some(argument) = argument else {
        return format!("127.0.0.1:{DEFAULT_PORT}");
    };
    if argument.contains(':') {
        return argument.to_string();
    }
    match argument.parse::<u16>() {
        Ok(port) => format!("127.0.0.1:{port}"),
        // Not a port and not an address: it is an address without a port.
        Err(_) => format!("{argument}:{DEFAULT_PORT}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_address_is_the_loopback() {
        assert_eq!(the_address(None), "127.0.0.1:7739");
    }

    #[test]
    fn a_port_alone_is_the_loopback_with_that_port() {
        assert_eq!(the_address(Some("9000")), "127.0.0.1:9000");
    }

    #[test]
    fn an_address_with_a_port_is_kept() {
        assert_eq!(the_address(Some("0.0.0.0:9000")), "0.0.0.0:9000");
    }

    #[test]
    fn an_address_alone_takes_the_default_port() {
        assert_eq!(the_address(Some("0.0.0.0")), "0.0.0.0:7739");
    }
}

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
//! server: `check`, `run` and `surface`, and the two that compare the tree
//! with the binary of the v1: `v1` and `diff`. The `run` is the one that
//! matters for the instrumentation: it drives the desktop of the machine
//! that serves, and reports every statement, whether it worked and how long
//! it took.
//!
//! WHY the port is bound and not inherited: the server of a lab machine
//! is a service of the machine, and it listens where the caller says.
//!
//! WHY the port is a thing to be careful with: the server has no sandbox,
//! and the scripts it runs drive the real desktop of the machine -- they
//! type, they click and they read the screen. A connection carries the
//! token of the server (`AHK_MCP_TOKEN`) before a single line of the
//! protocol is read, and the server does not listen at all when the
//! variable is not there: a port without a token is a port that anybody on
//! the network can use to drive the desktop. The default address is the
//! loopback of the machine, and the port is for a trusted network.

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::mcp::handle_line_bytes;
use crate::sandbox;
use tanukijson::{JsonWriter, KeyChoker, LazyOndemand, ParserScratch};

thread_local! {
    static SERVE_SCRATCH: RefCell<ParserScratch> = RefCell::new(ParserScratch::with_capacity(1024));
}

fn token_choker() -> &'static KeyChoker {
    static CHOKER: OnceLock<KeyChoker> = OnceLock::new();
    CHOKER.get_or_init(|| KeyChoker::new(&["token"]))
}

/// The port the server listens on when the caller does not name one.
pub const DEFAULT_PORT: u16 = 7739;

const DEFAULT_MAX_CONNECTIONS: usize = 64;
const MAX_HANDSHAKE_BLANK_LINES: usize = 4;
const HANDSHAKE_DEADLINE_SECS: u64 = 5;

static ACTIVE_CONNECTIONS: AtomicUsize = AtomicUsize::new(0);

fn max_connections_of_env() -> usize {
    std::env::var("AHK_MCP_MAX_CONNECTIONS")
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .map(|n| n.clamp(1, 1024))
        .unwrap_or(DEFAULT_MAX_CONNECTIONS)
}

struct ConnSlot;

impl ConnSlot {
    fn try_acquire(limit: usize) -> Option<Self> {
        let mut cur = ACTIVE_CONNECTIONS.load(Ordering::Acquire);
        while cur < limit {
            match ACTIVE_CONNECTIONS.compare_exchange_weak(
                cur,
                cur + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Some(Self),
                Err(actual) => cur = actual,
            }
        }
        None
    }
}

impl Drop for ConnSlot {
    fn drop(&mut self) {
        ACTIVE_CONNECTIONS.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Serve the MCP on a socket until the process is stopped.
///
/// The address is the one the caller names: `127.0.0.1:7739` by default,
/// which is the loopback of the machine itself. A service that other
/// machines reach listens on `0.0.0.0`.
///
/// The token is the variable of the environment `AHK_MCP_TOKEN`: the
/// server does not listen when it is not there, because a port that
/// anybody can use is a port that drives the desktop of the machine.
pub fn serve(address: &str) -> Result<(), String> {
    let token = the_token_of_the_environment();
    if token.is_some() {
        // SAFETY: Called once on the main thread before `serve_with_the_token` spawns
        // any listener or script threads, preventing scripts from reading `AHK_MCP_TOKEN`
        // or `AHK_MCP_TOKEN_FILE`.
        unsafe {
            std::env::remove_var("AHK_MCP_TOKEN");
            std::env::remove_var("AHK_MCP_TOKEN_FILE");
        }
    }
    serve_with_the_token(address, token)
}

/// The token of the server, from `AHK_MCP_TOKEN` or `AHK_MCP_TOKEN_FILE`.
///
/// A variable that is not there, and a variable that holds nothing but
/// spaces, are the same thing: no token.
fn the_token_of_the_environment() -> Option<String> {
    if let Some(tok) = std::env::var("AHK_MCP_TOKEN")
        .ok()
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty())
    {
        return Some(tok);
    }
    std::env::var("AHK_MCP_TOKEN_FILE")
        .ok()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty())
}

fn is_loopback_address(address: &str) -> bool {
    if let Ok(sa) = address.parse::<SocketAddr>() {
        return sa.ip().is_loopback();
    }
    let host = if let Some(rest) = address.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else if let Some((h, _)) = address.rsplit_once(':') {
        h
    } else {
        address
    };
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

fn allow_remote_serve() -> bool {
    std::env::var("AHK_MCP_ALLOW_REMOTE").is_ok_and(|v| {
        let t = v.trim();
        t == "1" || t.eq_ignore_ascii_case("true")
    })
}

/// Serve the MCP on a socket, with the token every connection has to carry.
///
/// The runner reads the token of the environment and comes here; a caller
/// that holds the token in its own hand -- a test, or a service that keeps
/// it somewhere else -- names it. `None` is a server that does not listen.
pub fn serve_with_the_token(address: &str, token: Option<String>) -> Result<(), String> {
    let Some(token) = token else {
        return Err(
            "the socket of the MCP needs a token: set AHK_MCP_TOKEN (or AHK_MCP_TOKEN_FILE), or do not serve on a socket"
                .to_string(),
        );
    };
    if !is_loopback_address(address) && !allow_remote_serve() {
        return Err(format!(
            "refusing to bind --serve on non-loopback address '{address}' without AHK_MCP_ALLOW_REMOTE=1"
        ));
    }
    let listener = TcpListener::bind(address)
        .map_err(|error| format!("the socket {address} is not there: {error}"))?;
    // The port that was bound is asked back, because a port of 0 is a
    // request for one that the machine chooses.
    let bound = listener
        .local_addr()
        .map(|address| address.port())
        .unwrap_or(DEFAULT_PORT);
    eprintln!("ahk: serving the MCP on {address} (port {bound})");
    let max_conns = max_connections_of_env();
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let Some(slot) = ConnSlot::try_acquire(max_conns) else {
            let _ = stream.shutdown(Shutdown::Both);
            continue;
        };
        let token = token.clone();
        if let Err(err) = std::thread::Builder::new()
            .name("ahk-mcp-conn".to_string())
            .spawn(move || {
                let _slot = slot;
                // A connection that breaks is a connection that ends: it must
                // not take the server down with it.
                if let Err(reason) = the_connection(stream, &token) {
                    eprintln!("ahk: a connection ended: {reason}");
                }
            })
        {
            eprintln!("ahk: refused to spawn connection thread: {err}");
        }
    }
    Ok(())
}

/// One connection: the token first, and then the lines that come in are
/// answered, one by one.
fn the_connection(stream: TcpStream, token: &str) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
    let mut writer = stream;
    if !the_handshake(&mut reader, &mut writer, token) {
        let _ = writer.shutdown(Shutdown::Write);
        let _ = writer.set_read_timeout(Some(Duration::from_secs(1)));
        let mut the_rest = [0u8; 512];
        while let Ok(read) = writer.read(&mut the_rest) {
            if read == 0 {
                break;
            }
        }
        return Ok(());
    }
    let _ = writer.set_read_timeout(None);
    let max_bytes = sandbox::max_line_bytes_of_env();
    let mut line = Vec::new();
    loop {
        match sandbox::read_line_bytes_bounded(&mut reader, max_bytes, &mut line) {
            Ok(false) => break,
            Ok(true) => {
                if line.trim_ascii().is_empty() {
                    continue;
                }
                if let Some(answer) = handle_line_bytes(&line) {
                    writeln!(writer, "{answer}").map_err(|error| error.to_string())?;
                    writer.flush().map_err(|error| error.to_string())?;
                    if answer.contains("invalid UTF-8 line") {
                        break;
                    }
                }
            }
            Err(reason) => {
                let err_json = JsonWriter::build(|w| {
                    w.object(|w| {
                        w.field_str("jsonrpc", "2.0")
                            .field_null("id")
                            .field_object("error", |w| {
                                w.field_i64("code", -32600).field_str("message", &reason);
                            });
                    });
                });
                let _ = writeln!(writer, "{err_json}");
                let _ = writer.flush();
                if reason.contains("UTF-8") || !reason.contains("maximum frame size") {
                    break;
                }
            }
        }
    }
    Ok(())
}

/// The handshake of a connection: the first line carries the token.
///
/// The answer is `{"ok":true}` when the token is the one of the server,
/// and `{"ok":false,...}` when it is not -- and a connection that is not
/// the one of the server ends there, before a line of the protocol is
/// read. A connection that ends before it says anything ends there too.
fn the_handshake(reader: &mut impl BufRead, writer: &mut impl Write, token: &str) -> bool {
    let deadline = Instant::now() + Duration::from_secs(HANDSHAKE_DEADLINE_SECS);
    let mut first = Vec::new();
    let mut blank_lines = 0usize;
    loop {
        if Instant::now() >= deadline {
            return false;
        }
        first.clear();
        match sandbox::read_line_bytes_bounded(reader, 64 * 1024, &mut first) {
            // The connection ended before it said anything, or sent an oversized handshake line.
            Ok(false) | Err(_) => return false,
            Ok(true) => {}
        }
        if !first.trim_ascii().is_empty() {
            break;
        }
        blank_lines += 1;
        if blank_lines >= MAX_HANDSHAKE_BLANK_LINES {
            return false;
        }
    }
    let given = the_token_of_the_line_bytes(&first);
    if given
        .as_deref()
        .is_some_and(|given| the_token_is_the_one(given, token))
    {
        let _ = writeln!(writer, "{{\"ok\":true}}");
        let _ = writer.flush();
        true
    } else {
        std::thread::sleep(Duration::from_millis(250));
        let _ = writeln!(
            writer,
            "{{\"ok\":false,\"error\":\"the token of the connection is not the token of the server\"}}"
        );
        let _ = writer.flush();
        false
    }
}

/// The token of the first line of a connection: the `token` of a JSON
/// object, and nothing when the line is not one or carries no token.
#[cfg(test)]
fn the_token_of_the_line(line: &str) -> Option<String> {
    the_token_of_the_line_bytes(line.as_bytes())
}

fn the_token_of_the_line_bytes(line: &[u8]) -> Option<String> {
    if line.trim_ascii_start().first() != Some(&b'{') {
        return None;
    }
    let mut scratch = SERVE_SCRATCH.with(|cell| core::mem::take(&mut *cell.borrow_mut()));
    let res = (|| -> Option<String> {
        let mut od = LazyOndemand::from_bytes_scratch(line, &mut scratch).ok()?;
        let root = od.root().ok()?;
        let mut token = None;
        let read = root.object_entries_choked(token_choker(), |slot, _key, value| {
            if slot == 0
                && let Ok(Some(text)) = value.as_str()
            {
                token = Some(text.into_owned());
            }
            Ok(true)
        });
        let ok = read.is_ok() && od.finish().is_ok();
        od.into_scratch(&mut scratch);
        if ok { token } else { None }
    })();
    SERVE_SCRATCH.with(|cell| {
        *cell.borrow_mut() = scratch;
    });
    res
}

/// Whether the token of a connection is the token of the server.
///
/// The comparison does not stop at the first character that differs, so
/// the time it takes does not say how much of the token was guessed.
fn the_token_is_the_one(given: &str, expected: &str) -> bool {
    let g = given.as_bytes();
    let e = expected.as_bytes();
    let mut diff = g.len() ^ e.len();
    for (i, &eb) in e.iter().enumerate() {
        let gb = g.get(i).copied().unwrap_or(0);
        diff |= usize::from(gb ^ eb);
    }
    std::hint::black_box(diff) == 0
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
    let trimmed = argument.trim();
    if trimmed.parse::<SocketAddr>().is_ok() {
        return trimmed.to_string();
    }
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return match ip {
            IpAddr::V6(v6) => format!("[{v6}]:{DEFAULT_PORT}"),
            IpAddr::V4(v4) => format!("{v4}:{DEFAULT_PORT}"),
        };
    }
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        return format!("{trimmed}:{DEFAULT_PORT}");
    }
    if trimmed.contains(':') {
        return trimmed.to_string();
    }
    match trimmed.parse::<u16>() {
        Ok(port) => format!("127.0.0.1:{port}"),
        // Not a port and not an address: it is an address without a port.
        Err(_) => format!("{trimmed}:{DEFAULT_PORT}"),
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

    /// The token of a connection is the `token` of the first line.
    #[test]
    fn the_token_of_the_first_line_is_read() {
        assert_eq!(
            the_token_of_the_line(r#"{"token":"abc"}"#).as_deref(),
            Some("abc")
        );
        assert_eq!(
            the_token_of_the_line(r#"{"a":1,"token":"abc","b":2}"#).as_deref(),
            Some("abc")
        );
    }

    /// A line that is not an object, that carries no token, or whose token
    /// is not a text, is not a token.
    #[test]
    fn a_line_without_a_token_is_not_a_token() {
        assert_eq!(the_token_of_the_line(r#"{"other":"abc"}"#), None);
        assert_eq!(the_token_of_the_line("not json"), None);
        assert_eq!(the_token_of_the_line(r#"{"token":7}"#), None);
        assert_eq!(the_token_of_the_line(""), None);
    }

    /// The token of a connection is the token of the server, whole.
    #[test]
    fn the_token_is_compared_whole() {
        assert!(the_token_is_the_one("abc", "abc"));
        assert!(!the_token_is_the_one("abc", "abd"));
        assert!(!the_token_is_the_one("abc", "ab"));
        assert!(!the_token_is_the_one("", "abc"));
    }

    /// A connection whose token is not the one of the server is refused
    /// before a line of the protocol is read: the request that follows it
    /// is never answered.
    #[test]
    fn a_connection_without_the_token_is_refused_before_the_protocol() {
        let mut reader = std::io::Cursor::new(
            b"{\"token\":\"wrong\"}\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n".to_vec(),
        );
        let mut writer: Vec<u8> = Vec::new();
        assert!(!the_handshake(&mut reader, &mut writer, "secret"));
        let answer = String::from_utf8(writer).expect("the answer is text");
        assert!(answer.contains("\"ok\":false"), "{answer}");
        assert!(
            answer.contains("the token of the connection is not the token of the server"),
            "{answer}"
        );
        assert!(!answer.contains("jsonrpc"), "the protocol was answered: {answer}");
    }

    /// A connection that carries the token is answered, and the protocol
    /// goes on behind it.
    #[test]
    fn a_connection_with_the_token_is_answered() {
        let mut reader = std::io::Cursor::new(b"{\"token\":\"secret\"}\n".to_vec());
        let mut writer: Vec<u8> = Vec::new();
        assert!(the_handshake(&mut reader, &mut writer, "secret"));
        assert_eq!(
            String::from_utf8(writer).expect("the answer is text").trim(),
            "{\"ok\":true}"
        );
    }

    /// A connection that ends before it says anything is answered with
    /// nothing: the server does not speak first.
    #[test]
    fn a_connection_that_ends_before_the_token_is_answered_with_nothing() {
        let mut reader = std::io::Cursor::new(Vec::new());
        let mut writer: Vec<u8> = Vec::new();
        assert!(!the_handshake(&mut reader, &mut writer, "secret"));
        assert!(
            writer.is_empty(),
            "the server answered a connection that said nothing"
        );
    }

    /// The socket does not listen when the environment names no token: a
    /// port that anybody can use is a port that drives the desktop.
    #[test]
    fn the_socket_does_not_listen_without_a_token() {
        let reason = serve_with_the_token("127.0.0.1:0", None).unwrap_err();
        assert!(reason.contains("AHK_MCP_TOKEN"), "{reason}");
    }

    #[test]
    fn handshake_rejects_blank_line_flood_and_ipv6_addresses_keep_brackets() {
        let mut reader = std::io::Cursor::new(b"\n\n\n\n\n{\"token\":\"secret\"}\n".to_vec());
        let mut writer = Vec::new();
        assert!(!the_handshake(&mut reader, &mut writer, "secret"));
        assert!(writer.is_empty());

        assert_eq!(the_address(Some("::1")), "[::1]:7739");
        assert_eq!(the_address(Some("[::1]")), "[::1]:7739");
        assert_eq!(the_address(Some("[::1]:8000")), "[::1]:8000");

        let slot = ConnSlot::try_acquire(1).expect("first slot");
        assert!(ConnSlot::try_acquire(1).is_none());
        drop(slot);
        assert!(ConnSlot::try_acquire(1).is_some());
    }
}

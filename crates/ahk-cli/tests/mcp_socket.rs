// SPDX-License-Identifier: AGPL-3.0-only
//! The MCP server on a socket: every connection has a thread of its own,
//! and every connection carries the token of the server first.
//!
//! WHY the cases matter: a client that keeps its connection open must not
//! take the other clients with it, and a client that is not the one of the
//! server must not reach the protocol at all. The server of the lab box is
//! a service of the machine, and a machine with two clients has two
//! answers.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

/// The request of the client.
const THE_REQUEST: &str =
    r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"check","arguments":{"source":"x := 1"}}}"#;

/// The token of the server of the test.
const THE_TOKEN: &str = "the-token-of-the-test";

/// A port that the machine has, and that the server of the test takes.
fn a_free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the port of the test");
    let port = listener.local_addr().expect("the address of the test").port();
    drop(listener);
    port
}

/// Connect to the server, and wait for it to be there.
fn connect(port: u16) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => return stream,
            Err(error) => {
                if Instant::now() >= deadline {
                    panic!("the server of the test did not come up: {error}");
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

/// The server of a case, on a port of its own.
fn the_server(port: u16) {
    let address = format!("127.0.0.1:{port}");
    std::thread::spawn(move || {
        let _ = ahk_cli::serve::serve_with_the_token(&address, Some(THE_TOKEN.to_string()));
    });
}

/// The handshake of a connection: the token, and the answer of the server.
fn the_handshake(stream: &mut TcpStream) -> String {
    writeln!(stream, "{{\"token\":\"{THE_TOKEN}\"}}").expect("the token of the client");
    stream.flush().expect("the client flushes the token");
    let mut answer = String::new();
    BufReader::new(stream.try_clone().expect("the stream of the client"))
        .read_line(&mut answer)
        .expect("the answer of the handshake");
    answer
}

/// The socket serves the connections that carry its token, and refuses the
/// others before a line of the protocol is read.
///
/// WHY one case and not two: the two would run at the same time in the same
/// process, and two servers that draw the same free port would leave one of
/// them without a socket. One server, three connections.
///
/// A client that keeps its connection open does not take the others with
/// it: the second client is answered while the first one is still there.
#[test]
fn the_socket_serves_the_clients_of_its_token_and_refuses_the_others() {
    let port = a_free_port();
    the_server(port);

    // A connection that does not carry the token is refused, and the
    // request that follows it is never answered.
    //
    // The lines after the request are the case that loses the refusal: the
    // server reads the first line, refuses it, and closes while the rest of
    // what the client sent is still on the socket -- and a close with data
    // that was not read answers the client with a reset of the connection
    // instead of the answer. The refusal is written and flushed, and the
    // client reads the reset. The server takes what the client sent off the
    // socket before the close now, so the refusal arrives.
    //
    // WHY the lines are a couple of hundred and not one: the reader of the
    // handshake reads a block of the socket at a time, so a handful of lines
    // fit in what it already took and no close would leave anything unread.
    // Two hundred of the hundred bytes of the request are past the block it
    // takes and inside the buffer of the socket, so what is left unread at
    // the close is a fact and not a race -- and the writing of them does not
    // block, or the case would be a client cut in the middle of a write it
    // was never promised: the connection is refused, and what the client
    // sends after that is its own.
    let mut stranger = connect(port);
    stranger
        .set_read_timeout(Some(Duration::from_secs(20)))
        .expect("the stranger waits");
    writeln!(stranger, "{THE_REQUEST}").expect("the request of the stranger");
    for _ in 0..200 {
        writeln!(stranger, "{THE_REQUEST}").expect("another request of the stranger");
    }
    stranger.flush().expect("the stranger flushes");
    let mut line = String::new();
    BufReader::new(stranger)
        .read_line(&mut line)
        .expect("the answer of the server");
    assert!(
        line.contains("\"ok\":false"),
        "the connection without the token was not refused: {line}"
    );
    assert!(
        !line.contains("jsonrpc"),
        "the protocol was answered without the token: {line}"
    );

    // The first client says who it is, asks something and keeps the
    // connection open.
    let mut first = connect(port);
    assert!(
        the_handshake(&mut first).contains("\"ok\":true"),
        "the first client was not accepted"
    );
    writeln!(first, "{THE_REQUEST}").expect("the request of the first client");
    first.flush().expect("the first client flushes");

    // The second client says who it is, asks something else, and it is
    // answered while the first one is still there.
    let mut second = connect(port);
    second
        .set_read_timeout(Some(Duration::from_secs(20)))
        .expect("the second client waits");
    assert!(
        the_handshake(&mut second).contains("\"ok\":true"),
        "the second client was not accepted"
    );
    writeln!(second, "{THE_REQUEST}").expect("the request of the second client");
    second.flush().expect("the second client flushes");
    let mut line = String::new();
    BufReader::new(second)
        .read_line(&mut line)
        .expect("the answer of the second client");
    assert!(
        line.contains("\"id\":1") && line.contains("\"ok\":true"),
        "the answer of the second client is {line}"
    );
}

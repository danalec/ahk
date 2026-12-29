#![no_main]
use ahk::core_ops::input::split_send;
use ahk::deflate::{deflate, inflate_with_limit};
use ahk::h::sevenz_format::read_7z;
use ahk::json;
use ahk::keys::parse_spec;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.is_empty() || data.len() > 16384 {
        return;
    }
    let payload = &data[1..];
    match data[0] % 5 {
        0 => {
            let _ = inflate_with_limit(payload, 256 * 1024);
        }
        1 => {
            let comp = deflate(payload, 6);
            if let Ok((dec, _)) = inflate_with_limit(&comp, 256 * 1024) {
                assert_eq!(payload, dec.as_slice());
            }
        }
        2 => {
            if let Ok(arch) = read_7z(payload) {
                for idx in 0..arch.items.len().min(8) {
                    let _ = arch.extract(idx);
                }
            }
        }
        3 => {
            if let Ok(s) = core::str::from_utf8(payload) {
                let _ = json::read(s);
            }
        }
        _ => {
            if let Ok(s) = core::str::from_utf8(payload) {
                let _ = split_send(s, (data[0] & 0x80) != 0);
                let _ = parse_spec(s);
            }
        }
    }
});

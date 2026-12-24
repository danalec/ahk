#![no_main]
use ahk::dialect;
use ahk::lexer::tokenize;
use ahk::parser::parse_with;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.is_empty() || data.len() > 8192 {
        return;
    }
    let dialect_idx = data[0] % 7;
    let Ok(src) = core::str::from_utf8(&data[1..]) else {
        return;
    };
    let d = match dialect_idx {
        0 => dialect::v1(),
        1 => dialect::h1(),
        2 => dialect::v2(),
        3 => dialect::v2_1(),
        4 => dialect::h2(),
        5 => dialect::ks(),
        _ => dialect::ks_20(),
    };
    let _ = tokenize(src);
    let _ = parse_with(src, d);
});

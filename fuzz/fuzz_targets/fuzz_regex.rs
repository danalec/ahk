#![no_main]
use ahk::regex::Regex;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.is_empty() || data.len() > 2048 {
        return;
    }
    let Ok(s) = core::str::from_utf8(data) else {
        return;
    };
    let (pat, hay) = match s.split_once('\0') {
        Some((p, h)) => (p, h),
        None => (s, "aaabbb123 xyz_🔥漢字"),
    };
    if let Ok(re) = Regex::new(pat) {
        let memo = re.find(hay);
        let plain = re.find_unmemoized(hay);
        if let (Ok(m1), Ok(m2)) = (&memo, &plain) {
            assert_eq!(m1.is_some(), m2.is_some(), "memo vs unmemo match mismatch");
            if let (Some(a), Some(b)) = (m1, m2) {
                for g in 0..re.groups_count() {
                    assert_eq!(a.span_of(g), b.span_of(g), "group #{g} mismatch");
                }
                assert_eq!(a.mark(), b.mark(), "MARK mismatch");
            }
        }
    }
});

//! The C ABI of the shape the crate is built with, on an instance of a
//! script: the symbols a host binds by name, called the way a host calls
//! them.
//!
//! The two forks name the same exports with two shapes, and one library
//! cannot carry both: the crate is built with the shape of the v1-H (no id
//! of a thread) by default, and with the shape of the v2-H (the id of the
//! thread last) under the feature `v2-shape`.
//!
//! The answers were measured on the two releases (`scripts/h8-probes`,
//! 2026-12-06, through the launcher of `scripts/h5-threads-probes`, every run
//! `violations=0`).

/// A wide text with its terminator, the `LPTSTR` of a build of Unicode.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(core::iter::once(0)).collect()
}

/// The text a `LPTSTR` answers, and nothing when the pointer is null.
fn the_text_of(pointer: *const u16) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    let mut units = Vec::new();
    let mut at = 0usize;
    loop {
        // SAFETY: the exports of the crate answer a pointer into a buffer
        // they keep until the next answer, and the terminator ends it.
        let unit = unsafe { *pointer.add(at) };
        if unit == 0 {
            break;
        }
        units.push(unit);
        at += 1;
    }
    Some(String::from_utf16_lossy(&units))
}

/// The ten parameters of `ahkFunction` and `ahkPostFunction`: the ones that
/// were not given are the empty text, the way the defaults of the fork are.
fn the_ten(values: &[&str]) -> Vec<Vec<u16>> {
    let mut out: Vec<Vec<u16>> = values.iter().map(|value| wide(value)).collect();
    while out.len() < 10 {
        out.push(wide(""));
    }
    out
}

#[cfg(not(feature = "v2-shape"))]
#[test]
fn the_c_exports_of_the_v1_act_on_the_instance_the_host_started() {
    use ahk_dll::exports::*;

    let script = wide(
        "#Persistent\n#NoTrayIcon\nmyvar := \"hello\"\ntouched := 0\n\
f(a, b) {\n    return a \"|\" b\n}\n\
setit() {\n    global posted\n    posted := 1\n}\n\
mylabel:\n    touched += 1\n",
    );
    let empty = wide("");
    // SAFETY: every pointer is a wide text that ends with a terminator, and
    // the exports of the crate read nothing else.
    unsafe {
        let handle = ahktextdll(script.as_ptr(), empty.as_ptr(), empty.as_ptr());
        assert_ne!(handle, 0, "the handle of the thread of the instance");
        assert_eq!(ahkReady(), 1);

        let myvar = wide("myvar");
        assert_eq!(
            the_text_of(ahkgetvar(myvar.as_ptr(), 0)).as_deref(),
            Some("hello")
        );
        let world = wide("world");
        assert_eq!(ahkassign(myvar.as_ptr(), world.as_ptr()), 0);
        assert_eq!(
            the_text_of(ahkgetvar(myvar.as_ptr(), 0)).as_deref(),
            Some("world")
        );

        // The address of the variable: the tree answers a handle of its own,
        // which the language crate makes, so this round refuses it.
        assert_eq!(the_text_of(ahkgetvar(myvar.as_ptr(), 1)).as_deref(), Some(""));
        let reason = the_text_of(ahkLastReason());
        assert!(
            reason.as_ref().is_some_and(|text| text.contains("handle")),
            "the reason of the refusal is there: {reason:?}"
        );

        let function = wide("f");
        let ten = the_ten(&["1", "2"]);
        assert_eq!(
            the_text_of(ahkFunction(
                function.as_ptr(),
                ten[0].as_ptr(),
                ten[1].as_ptr(),
                ten[2].as_ptr(),
                ten[3].as_ptr(),
                ten[4].as_ptr(),
                ten[5].as_ptr(),
                ten[6].as_ptr(),
                ten[7].as_ptr(),
                ten[8].as_ptr(),
                ten[9].as_ptr(),
            ))
            .as_deref(),
            Some("1|2")
        );
        let missing = wide("nosuchfunc");
        assert_eq!(
            the_text_of(ahkFunction(
                missing.as_ptr(),
                ten[0].as_ptr(),
                ten[1].as_ptr(),
                ten[2].as_ptr(),
                ten[3].as_ptr(),
                ten[4].as_ptr(),
                ten[5].as_ptr(),
                ten[6].as_ptr(),
                ten[7].as_ptr(),
                ten[8].as_ptr(),
                ten[9].as_ptr(),
            ))
            .as_deref(),
            Some("")
        );

        let setit = wide("setit");
        assert_eq!(
            ahkPostFunction(
                setit.as_ptr(),
                ten[0].as_ptr(),
                ten[1].as_ptr(),
                ten[2].as_ptr(),
                ten[3].as_ptr(),
                ten[4].as_ptr(),
                ten[5].as_ptr(),
                ten[6].as_ptr(),
                ten[7].as_ptr(),
                ten[8].as_ptr(),
                ten[9].as_ptr(),
            ),
            0
        );

        let label = wide("mylabel");
        assert_eq!(ahkLabel(label.as_ptr(), 0), 1);
        let touched = wide("touched");
        assert_eq!(
            the_text_of(ahkgetvar(touched.as_ptr(), 0)).as_deref(),
            Some("2")
        );
        assert_eq!(ahkLabel(wide("nolabel").as_ptr(), 0), 0);

        let code = wide("yy := 7");
        assert_eq!(ahkExec(code.as_ptr()), 1);
        assert_eq!(
            the_text_of(ahkgetvar(wide("yy").as_ptr(), 0)).as_deref(),
            Some("7")
        );
        // A text that does not load hangs the caller in the fork.
        assert_eq!(ahkExec(wide("this is not a line ((").as_ptr()), 0);

        assert!(addScript(wide("zz := 5").as_ptr(), 1) > 0);
        assert_eq!(
            the_text_of(ahkgetvar(wide("zz").as_ptr(), 0)).as_deref(),
            Some("5")
        );
        assert!(ahkExecuteLine(0, 0, 0) > 0);
        // A number where the pointer of a line is expected kills the caller
        // in the fork.
        assert_eq!(ahkExecuteLine(12345, 1, 1), 0);

        assert_eq!(ahkPause(empty.as_ptr()), 0);
        assert_eq!(ahkPause(wide("1").as_ptr()), 1);
        assert_eq!(ahkPause(empty.as_ptr()), 1);
        assert_eq!(ahkPause(wide("0").as_ptr()), 0);

        // A second instance: the exports of the v1-H act on the last one the
        // host started (measured: `v1-two`).
        let second = wide("#Persistent\n#NoTrayIcon\nmyvar := \"second\"\n");
        assert_ne!(ahktextdll(second.as_ptr(), empty.as_ptr(), empty.as_ptr()), 0);
        assert_eq!(
            the_text_of(ahkgetvar(myvar.as_ptr(), 0)).as_deref(),
            Some("second")
        );

        // The reload, and the end.
        assert_eq!(ahkReload(0), 0);
        assert_eq!(ahkTerminate(0), 0);
        assert_eq!(ahkReady(), 0);
        assert_eq!(the_text_of(ahkgetvar(myvar.as_ptr(), 0)), None);
        assert_eq!(ahkIsUnicode(), 1);
    }
}

#[cfg(feature = "v2-shape")]
#[test]
fn the_c_exports_of_the_v2_act_on_the_thread_the_id_names() {
    use ahk_dll::exports::*;

    let script = wide(
        "Persistent()\nmyvar := \"hello\"\ntouched := 0\n\
f(a, b) => a \"|\" b\n\
mylabel:\n    touched += 1\n",
    );
    let empty = wide("");
    // SAFETY: every pointer is a wide text that ends with a terminator, and
    // the exports of the crate read nothing else.
    unsafe {
        let id = NewThread(script.as_ptr(), empty.as_ptr(), wide("probe").as_ptr());
        assert_ne!(id, 0, "the id of the thread the host started");
        assert_eq!(ahkReady(id), 1);
        // The id 0 addresses the thread of the process that loaded the
        // library, and it is the first one the host started.
        assert_eq!(ahkReady(0), 1);

        let myvar = wide("myvar");
        assert_eq!(
            the_text_of(ahkgetvar(myvar.as_ptr(), 0, id)).as_deref(),
            Some("hello")
        );
        // A built-in variable and a name that is not a variable of the
        // thread fault in the caller in the release: the tree refuses them.
        assert_eq!(
            the_text_of(ahkgetvar(wide("A_ThreadID").as_ptr(), 0, id)).as_deref(),
            Some("")
        );
        assert_eq!(
            the_text_of(ahkgetvar(wide("nosuchvar").as_ptr(), 0, id)).as_deref(),
            Some("")
        );

        let function = wide("f");
        let ten = the_ten(&["1", "2"]);
        assert_eq!(
            the_text_of(ahkFunction(
                function.as_ptr(),
                ten[0].as_ptr(),
                ten[1].as_ptr(),
                ten[2].as_ptr(),
                ten[3].as_ptr(),
                ten[4].as_ptr(),
                ten[5].as_ptr(),
                ten[6].as_ptr(),
                ten[7].as_ptr(),
                ten[8].as_ptr(),
                ten[9].as_ptr(),
                id,
            ))
            .as_deref(),
            Some("1|2")
        );

        let label = wide("mylabel");
        assert_eq!(ahkLabel(label.as_ptr(), 0, id), 1);
        assert_eq!(
            the_text_of(ahkgetvar(wide("touched").as_ptr(), 0, id)).as_deref(),
            Some("2")
        );
        assert_eq!(ahkLabel(wide("nolabel").as_ptr(), 0, id), 0);

        assert_eq!(ahkExec(wide("yy := 7").as_ptr(), id), 1);
        assert!(addScript(wide("zz := 5").as_ptr(), 1, id) > 0);
        assert!(ahkExecuteLine(0, 0, 0, id) > 0);

        // The exports that die in the caller on a thread that runs.
        assert_eq!(ahkassign(myvar.as_ptr(), wide("world").as_ptr(), id), -1);
        assert_eq!(ahkPause(wide("1").as_ptr(), id), 0);
        assert_eq!(
            ahkPostFunction(
                function.as_ptr(),
                ten[0].as_ptr(),
                ten[1].as_ptr(),
                ten[2].as_ptr(),
                ten[3].as_ptr(),
                ten[4].as_ptr(),
                ten[5].as_ptr(),
                ten[6].as_ptr(),
                ten[7].as_ptr(),
                ten[8].as_ptr(),
                ten[9].as_ptr(),
                id,
            ),
            -1
        );

        // An id that names no thread: what the release answers (measured),
        // and the reason where the release faults.
        assert_eq!(ahkReady(12345), 0);
        assert_eq!(
            the_text_of(ahkgetvar(myvar.as_ptr(), 0, 12345)).as_deref(),
            Some("")
        );
        assert_eq!(ahkassign(myvar.as_ptr(), wide("world").as_ptr(), 12345), -1);
        assert_eq!(ahkExec(wide("yy := 7").as_ptr(), 12345), 0);
        assert_eq!(ahkLabel(label.as_ptr(), 0, 12345), 0);
        assert_eq!(ahkPause(empty.as_ptr(), 12345), 0);
        assert_eq!(addScript(wide("zz := 5").as_ptr(), 0, 12345), 0);
        assert_eq!(ahkExecuteLine(0, 0, 0, 12345), 0);
        assert_eq!(
            the_text_of(ahkFunction(
                function.as_ptr(),
                ten[0].as_ptr(),
                ten[1].as_ptr(),
                ten[2].as_ptr(),
                ten[3].as_ptr(),
                ten[4].as_ptr(),
                ten[5].as_ptr(),
                ten[6].as_ptr(),
                ten[7].as_ptr(),
                ten[8].as_ptr(),
                ten[9].as_ptr(),
                12345,
            ))
            .as_deref(),
            Some("")
        );
        let reason = the_text_of(ahkLastReason());
        assert!(
            reason.as_ref().is_some_and(|text| text.contains("fault")),
            "the reason of the refusal is there: {reason:?}"
        );

        // A script that does not load answers the id 0 (measured:
        // `v2-broken`).
        assert_eq!(
            NewThread(wide("this is not a script (((\n").as_ptr(), empty.as_ptr(), empty.as_ptr()),
            0
        );
        assert_eq!(ahkIsUnicode(), 1);
    }
}

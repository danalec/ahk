"""The corridor of the measurements: each probe runs on the machine that
measures it.

    python scripts/probe-vm-run.py                 # all the measurements
    python scripts/probe-vm-run.py --machine linux # only the ones of one machine
    python scripts/probe-vm-run.py --list

The measurements run **outside** the desktop of the one who uses the tree: a
window and a menu of a probe interrupt the desktop, and the desktop of the
one who works in the tree is not the machine of the measurement.

The order is the one of the machines:

1. **linux** -- the CachyOS of the Unraid (`192.168.0.40`), over `ssh`. It is
   the first because it is the machine that has the Rust toolchain and the
   `Xvfb`, and because the X11 measurements run on it without depending on a
   window environment.
2. **freebsd** -- the FreeBSD of the Unraid (`192.168.0.106`), over `ssh`. The
   machine of the X11 backend of a BSD.
3. **windows** -- the Windows 7 of the Unraid, through the channel of the
   collector (`scripts/probe-vm-collect.py`): the agent of the machine asks if
   there is a run, runs the probes of its payload and sends the answers over
   HTTP.

The channel of the Windows is the legacy one: the machine runs the probes
that the payload installed, and a new probe needs the new payload. The
runner of the Windows takes `--auto-ok`, and with it the box of a message is
answered with OK without a person touching it.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
THE_ANSWERS = REPO / "target" / "probe-vm"

# The machines of the measurements: the address, the user and the key.
#
# WHY ssh and not the HTTP channel: the channel of the Windows exists because
# the machine of the message boxes has no network to the outside. The Unix
# machines have network, and ssh is the shortest path for a probe that runs
# and returns its output.
THE_MACHINES = {
    "linux": {
        "host": "192.168.0.40",
        "user": "danalec",
        "key": "~/.ssh/rmc_linuxbox",
        "display": ":99",
        "screen": "1280x1024x24",
    },
    "freebsd": {
        "host": "192.168.0.106",
        "user": "root",
        "key": "~/.ssh/rgy_freebsd",
        "display": ":99",
        "screen": "1280x1024x24",
    },
    "windows": {
        # The measurement of the Windows runs on this machine: the runner of
        # the tree is a binary of Windows, and the desktop that the probes
        # measure is the one of this machine.
        #
        # WHY it is safe here: the probes write their answer in a file and
        # the runner answers a box with OK without showing it, so no window
        # of a measurement stays on the desktop.
        "local": True,
    },
    "windows7": {
        # The legacy of the Windows: the Windows 7 of the Unraid, whose
        # agent asks the collector of this machine whether there is a run.
        "host": "192.168.0.45",
        "port": 8000,
    },
}

# The order of the machines: the Linux first, and the Windows (the legacy one)
# last.
THE_ORDER = ("linux", "freebsd", "windows")

# The probes, and the machines where each one runs.
#
# WHY the probe and the machine together: the same probe measures the same
# thing on different machines, and the answer of each one is a different
# file.
THE_PROBES = (
    ("scripts/probe-vm-probes/probe-freebsd-dllcall.ahk", ("linux", "freebsd")),
    ("scripts/probe-vm-probes/probe-freebsd-x11.ahk", ("linux", "freebsd")),
    ("scripts/probe-vm-probes/probe-freebsd-process.ahk", ("linux", "freebsd")),
    ("scripts/probe-vm-probes/probe-freebsd-drive.ahk", ("linux", "freebsd")),
    ("scripts/probe-vm-probes/probe-linux-sound.ahk", ("linux",)),
    ("scripts/probe-vm-probes/probe-windows-capability.ahk", ("windows",)),
    ("scripts/probe-vm-probes/probe-windows-close.ahk", ("windows",)),
)

# The lines of each probe, and the ones that refuse on purpose.
#
# WHY the table: a probe asks the machine things that must fail -- a
# library that is not there, an address that is not readable -- and the
# refusal with its reason is the answer the probe expects. A gate that
# counts every refusal as a failure cannot tell the two apart, and a
# gate that cannot tell them apart says nothing.
#
# WHY the machine is in the key: the same probe runs on two machines,
# and the library of one is the library that the other does not have:
# the `libc.so.6` of a Linux is the `libc.so.7` of a FreeBSD.
THE_LINES = {
    ("probe-freebsd-dllcall", "linux"): {
        "lines": (
            "bare-getpid",
            "libc-strlen",
            "libc.so.6-strlen",
            "libc.so.7-strlen",
            "libc.so-strlen",
            "missing-lib",
            "numget-buffer",
            "numget-address",
            "numput-address",
            "numget-after-put",
            "numget-bad-address",
            "callback-eight",
        ),
        "refuses": (
            # The name of no library: `RTLD_DEFAULT` is the null of a
            # Linux, and the tree refuses instead of walking into it.
            "libc-strlen",
            "libc.so.7-strlen",
            "libc.so-strlen",
            # The name has no extension, and the loader of a Linux
            # resolves a library by its extension and by its prefix.
            "missing-lib",
            "numget-bad-address",
        ),
        "answers": {
            "libc.so.6-strlen": "5",
            "callback-eight": "36",
        },
    },
    ("probe-freebsd-dllcall", "freebsd"): {
        "lines": (
            "bare-getpid",
            "libc-strlen",
            "libc.so.6-strlen",
            "libc.so.7-strlen",
            "libc.so-strlen",
            "missing-lib",
            "numget-buffer",
            "numget-address",
            "numput-address",
            "numget-after-put",
            "numget-bad-address",
            "callback-eight",
        ),
        "refuses": (
            "libc.so.6-strlen",
            "libc.so-strlen",
            "missing-lib",
            # The procfs of a FreeBSD is an optional mount, and the
            # memory of the process is read through it.
            "numget-bad-address",
        ),
        "answers": {
            "libc-strlen": "5",
            "libc.so.7-strlen": "5",
            "callback-eight": "36",
        },
    },
    ("probe-freebsd-x11", "linux"): {
        "lines": (
            "monitors",
            "monitor-1",
            "primary",
            "hotkey",
            "keystate-ctrl",
            "capability-windowlist",
        ),
        "refuses": (),
        "answers": {
            "monitors": "1",
            "primary": "1",
            "capability-windowlist": "1",
            # The hotkeys of a Linux are the watcher of the real
            # keyboard (`/dev/input/eventN`), and a key made by XTEST
            # is not a real key: the grab of the X server is the path of
            # a host that has no `/dev/input`, and that is a FreeBSD.
            "hotkey": "SILENT",
            "keystate-ctrl": "0",
        },
    },
    ("probe-freebsd-x11", "freebsd"): {
        "lines": (
            "monitors",
            "monitor-1",
            "primary",
            "hotkey",
            "keystate-ctrl",
            "capability-windowlist",
        ),
        "refuses": (),
        "answers": {
            "monitors": "1",
            "primary": "1",
            "capability-windowlist": "1",
            # A FreeBSD has no `/dev/input`, and the hotkey is the grab
            # of the key on the root window of the X server.
            "hotkey": "the-hotkey-fired",
            "keystate-ctrl": "1",
        },
    },
    ("probe-freebsd-process", "linux"): {
        "lines": (
            "process-exist-script",
            "process-name-script",
            "process-path-script",
            "cursor-shape",
        ),
        "refuses": (),
        "answers": {
            # The table of the processes is not empty: the `ps` of a Linux
            # takes the list of the keywords with the commas.
            "process-exist-script": "yes",
            "process-name-script": "ahk",
            "process-path-script": "/tmp/ahk-tree/target/debug/ahk",
            # The X server of the measurement has no name for the cursor of
            # the pointer, and the call refuses with that reason. The
            # answer "no-xfixes" would be the library that is not there,
            # and the library is there.
            "cursor-shape": "no-name",
        },
    },
    ("probe-freebsd-process", "freebsd"): {
        "lines": (
            "process-exist-script",
            "process-name-script",
            "process-path-script",
            "cursor-shape",
        ),
        "refuses": (),
        "answers": {
            # The table of the processes is not empty: the `ps` of a FreeBSD
            # takes one keyword per `-o`, and the tree asks it that way.
            "process-exist-script": "yes",
            "process-name-script": "ahk",
            "process-path-script": "/tmp/ahk-tree/target/debug/ahk",
            # The X server of the measurement has no name for the cursor of
            # the pointer, and the call refuses with that reason.
            "cursor-shape": "no-name",
        },
    },
    ("probe-freebsd-drive", "freebsd"): {
        "lines": (
            "drive-free",
            "drive-filesystem",
            "drive-type",
            "drive-filesystem-proc",
            "drive-missing",
            "drive-label",
        ),
        "refuses": (),
        "answers": {
            # The space of a drive is read with the `df` of the machine, and
            # the type of the filesystem comes from the table of the volumes
            # that the `mount` of it publishes.
            "drive-free": "yes",
            "drive-filesystem": "named",
            "drive-type": "named",
            # The `/proc` of the machine is a volume of its own.
            "drive-filesystem-proc": "procfs",
            # A path that is not there is a drive that is not there.
            "drive-missing": "not-there",
            # The label of a drive is read with the `lsblk` of a Linux, and
            # a FreeBSD has none of them: the call refuses with the reason.
            "drive-label": "linux-tools",
        },
    },
    ("probe-freebsd-drive", "linux"): {
        "lines": (
            "drive-free",
            "drive-filesystem",
            "drive-type",
            "drive-filesystem-proc",
            "drive-missing",
            "drive-label",
        ),
        "refuses": (),
        "answers": {
            # The space of a drive is read with the `df` of the machine, and
            # the type of the filesystem comes from the table of the volumes.
            "drive-free": "yes",
            "drive-filesystem": "named",
            "drive-type": "named",
            # The `/proc` of the machine is a volume of its own, and the
            # name of it is the one of the platform: "proc" on a Linux and
            # "procfs" on a FreeBSD.
            "drive-filesystem-proc": "proc",
            # A path that is not there is a drive that is not there.
            "drive-missing": "not-there",
            # The root of the machine of the measurement has no label.
            "drive-label": "empty",
        },
    },
    ("probe-linux-sound", "linux"): {
        "lines": (
            "sound-get-master",
            "sound-master-volume",
            "sound-get-mute",
            "sound-get-wave",
            "sound-get-cd",
            "sound-get-microphone",
        ),
        "refuses": (),
        "answers": {
            # The `SoundGet` of the v1 without a component and without a
            # control answers the volume of the master, and the mute of the
            # master answers too.
            "sound-get-master": "ok",
            "sound-get-mute": "ok",
            # The wave is the component that the machine has and that has
            # no control at all, and the phrase is the one of the v1.
            "sound-get-wave": "Component Doesn't Support This Control Type",
            # A component that the mixer of the machine does not have.
            "sound-get-cd": "Mixer Doesn't Support This Component Type",
            # The microphone is the source of the mixer, and the machine of
            # the measurement has no capture source.
            "sound-get-microphone": "err",
        },
    },
    ("probe-windows-capability", "windows"): {
        "lines": (
            "WindowList",
            "AlwaysOnTopGet",
            "AlwaysOnTopSet",
            "WindowEnabledGet",
            "ControlEnabledGet",
            "WindowActivate",
            "WindowMinimize",
            "WindowClose",
            "winclose-of-a-foreign-window",
        ),
        "refuses": (),
        "answers": {
            "WindowList": "1",
            "AlwaysOnTopGet": "1",
            "AlwaysOnTopSet": "1",
            "WindowEnabledGet": "1",
            "ControlEnabledGet": "1",
            "WindowActivate": "1",
            "WindowMinimize": "1",
            "WindowClose": "1",
            "winclose-of-a-foreign-window": "OK",
        },
    },
    ("probe-windows-close", "windows"): {
        "lines": (
            "winminimize",
            "minimized",
            "winrestore",
            "winclose",
            "notepad-still-there",
        ),
        "refuses": (),
        "answers": {
            "winminimize": "OK",
            "minimized": "1",
            "winrestore": "OK",
            "winclose": "OK",
            "notepad-still-there": "0",
        },
    },
}


def the_runner() -> Path:
    """The binary of the runner, of the debug profile."""
    for name in ("ahk.exe", "ahk"):
        the_path = REPO / "target" / "debug" / name
        if the_path.is_file():
            return the_path
    raise SystemExit("the runner is not compiled: cargo build -p ahk-cli")


def the_tree_of_the_runner() -> str:
    """The folder of the source of the runner, on the machine of the measurement.

    WHY the source and not a binary: the runner is a binary of each platform,
    and a binary of Windows does not run on a FreeBSD. The machine of the
    measurement has its own toolchain, and it is the one that compiles the
    runner and measures it.

    WHY the text and not a `Path`: the path is of the Unix machine, and a
    `Path` of this machine would write the slashes backwards on that side,
    and the shell there would eat them as escapes.
    """
    return "/tmp/ahk-tree"


def the_prepare(machine: dict) -> str:
    """The runner on the machine: the source always goes, and the binary is
    compiled there.

    WHY the source always: the source changes, and a binary of an old
    measurement measures the tree of yesterday. The `cargo` of the machine
    rebuilds only what changed.
    """
    folder = the_tree_of_the_runner()
    the_binary = folder + "/target/debug/ahk"

    print("  the source goes to the machine and the runner is compiled there...")
    the_ssh(machine, f"rm -rf {folder} && mkdir -p {folder}")
    the_copy_tree(machine, folder)
    the_ssh(machine, f"cd {folder} && cargo build -p ahk-cli 2>&1 | tail -5")
    return the_binary


def the_copy_tree(machine: dict, folder: str) -> None:
    """The source of the tree goes to the machine, without what is big."""
    the_tar = subprocess.Popen(
        [
            "tar", "-cf", "-",
            "--exclude=target", "--exclude=target-fix", "--exclude=.git",
            "-C", str(REPO),
            "crates", "Cargo.toml", "Cargo.lock",
        ],
        stdout=subprocess.PIPE,
    )
    the_ssh_run = subprocess.run(
        [
            "ssh", "-i", the_key(machine),
            "-o", "IdentitiesOnly=yes",
            "-o", "StrictHostKeyChecking=no",
            "-o", "UserKnownHostsFile=/dev/null",
            "-o", "BatchMode=yes",
            f"{machine['user']}@{machine['host']}",
            f"tar -xf - -C {folder}",
        ],
        stdin=the_tar.stdout,
        capture_output=True,
        text=True,
        timeout=1800,
    )
    the_tar.stdout.close()
    the_tar.wait()
    if the_ssh_run.returncode:
        raise SystemExit(f"a copia da fonte para {machine['host']} falhou: {the_ssh_run.stderr}")


def the_key(machine: dict) -> str:
    return str(Path(os.path.expanduser(machine["key"])))


def the_ssh(machine: dict, command: str) -> subprocess.CompletedProcess:
    """A command on the machine, over the ssh."""
    return subprocess.run(
        [
            "ssh",
            "-i", the_key(machine),
            "-o", "IdentitiesOnly=yes",
            "-o", "StrictHostKeyChecking=no",
            "-o", "UserKnownHostsFile=/dev/null",
            "-o", "BatchMode=yes",
            "-o", "ConnectTimeout=10",
            f"{machine['user']}@{machine['host']}",
            command,
        ],
        capture_output=True,
        text=True,
        timeout=900,
    )


def the_copy(machine: dict, local: Path, remote: str) -> None:
    """The local file goes to the machine."""
    result = subprocess.run(
        [
            "scp",
            "-i", the_key(machine),
            "-o", "IdentitiesOnly=yes",
            "-o", "StrictHostKeyChecking=no",
            "-o", "UserKnownHostsFile=/dev/null",
            "-q",
            str(local),
            f"{machine['user']}@{machine['host']}:{remote}",
        ],
        capture_output=True,
        text=True,
        timeout=900,
    )
    if result.returncode:
        raise SystemExit(f"a copia de {local} para {machine['host']} falhou: {result.stderr}")


def the_display(machine: dict) -> str:
    """The `Xvfb` of the machine, when the machine has no window session.

    WHY: the X11 measurements need an X server, and a virtual server is a
    machine without windows that answers like one: the `XGrabKey` and the
    RandR do not depend on a screen that is lit.

    WHY the screen of the measurement is its own: the `Xvfb` of a display
    that already has one belongs to whoever put it there, and the
    measurement cannot kill it.
    """
    if machine.get("display") is None:
        return ""
    display = machine["display"]
    there = the_ssh(machine, f"DISPLAY={display} xdpyinfo >/dev/null 2>&1 && echo yes")
    if there.stdout.strip() == "yes":
        return display
    the_ssh(
        machine,
        f"(Xvfb {display} -screen 0 {machine['screen']} >/tmp/xvfb-{display[1:]}.log 2>&1 &); sleep 3",
    )
    return display


def the_run_on(machine_name: str, machine: dict, probe: Path, name: str) -> str:
    """Runs the probe on the machine and returns its output."""
    if machine.get("local"):
        return the_run_here(machine, probe, name)
    if machine_name == "windows7":
        return the_run_on_windows(machine, name)

    the_binary = the_prepare(machine)
    folder = f"/tmp/ahk-probe-{name}"
    the_ssh(machine, f"rm -rf {folder} && mkdir -p {folder}")
    the_copy(machine, probe, f"{folder}/{probe.name}")
    display = the_display(machine)
    the_environment = f"DISPLAY={display} AHK_DESKTOP=x11" if display else ""
    command = (
        f"cd {folder} && {the_environment} {the_binary} --auto-ok {probe.name} 2>&1"
    )
    result = the_ssh(machine, command)
    return result.stdout


def the_run_here(machine: dict, probe: Path, name: str) -> str:
    """The probe runs on this machine.

    WHY the runner answers the boxes with OK: a measurement that opens a box
    of a message on the desktop of the person that works in the tree is a
    measurement that interrupts it, and the `--auto-ok` answers the box
    without showing it.
    """
    runner = the_runner()
    folder = THE_ANSWERS / name
    folder.mkdir(parents=True, exist_ok=True)
    the_copy = folder / probe.name
    shutil.copyfile(probe, the_copy)
    result = subprocess.run(
        [str(runner), "--auto-ok", str(the_copy)],
        capture_output=True,
        text=True,
        cwd=str(folder),
        timeout=900,
    )
    if result.stdout.strip():
        return result.stdout
    return result.stderr or f"the probe did not answer ({result.returncode})"


def the_run_on_windows(machine: dict, name: str) -> str:
    """Asks the agent of the Windows machine for a run and waits for the answer.

    WHY the channel is the one of the collector: the machine of the message
    boxes has no network to the outside, and its agent is the one that asks
    the collector if there is a new run.
    """
    base = f"http://{machine['host']}:{machine['port']}"
    the_file = THE_ANSWERS / f"{name}.txt"
    if the_file.exists():
        the_file.unlink()
    try:
        request = urllib.request.Request(base + "/run", data=b"run", method="POST")
        with urllib.request.urlopen(request, timeout=30) as answer:
            answer.read()
    except urllib.error.URLError as reason:
        return f"the collector did not answer: {reason}"
    for _ in range(60):
        time.sleep(15)
        if the_file.exists():
            return the_file.read_text(encoding="utf-8", errors="replace")
    return "the answer did not arrive"


def the_console_of(answer: str) -> str:
    """The output of the runner, without the report around it.

    WHY: the runner writes a report in JSON, and the part that matters is
    the one the script wrote.

    WHY the variable: a probe builds its answer in the variable `out` and
    writes it to the console, and a runner on a Windows does not carry
    the console of the script into the report. The answer is the same
    either way, and the gate reads the answer and not the console.
    """
    try:
        the_report = json.loads(answer)
    except (json.JSONDecodeError, TypeError):
        return answer
    the_text = the_report.get("console")
    if isinstance(the_text, str) and the_text:
        return the_text
    the_variables = the_report.get("variables")
    if isinstance(the_variables, dict):
        the_out = the_variables.get("out")
        if isinstance(the_out, str) and the_out:
            return the_out
    return answer


def the_answers_folder() -> None:
    THE_ANSWERS.mkdir(parents=True, exist_ok=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--machine", choices=THE_MACHINES, help="the machine of the measurement")
    parser.add_argument("--list", action="store_true", help="the machines and the probes")
    arguments = parser.parse_args()

    if arguments.list:
        print("the machines:")
        for name in THE_ORDER:
            machine = THE_MACHINES[name]
            where = machine.get("host", "this machine")
            who = machine.get("user", "the agent of the collector")
            print(f"  {name}: {where} ({who})")
        print("the probes:")
        for probe, machines in THE_PROBES:
            print(f"  {probe}: {', '.join(machines)}")
        return 0

    the_answers_folder()
    bad = 0
    for probe_name, machines in THE_PROBES:
        probe = REPO / probe_name
        if not probe.is_file():
            print(f"{probe_name}: the probe does not exist", file=sys.stderr)
            bad += 1
            continue
        name = Path(probe_name).stem
        for machine_name in machines:
            if arguments.machine and arguments.machine != machine_name:
                continue
            machine = THE_MACHINES[machine_name]
            where = machine.get("host", "this machine")
            print(f"{name} on {machine_name} ({where})...")
            try:
                answer = the_run_on(machine_name, machine, probe, name)
            except subprocess.TimeoutExpired:
                answer = "the measurement timed out"
                bad += 1
            except SystemExit as failure:
                answer = str(failure)
                bad += 1
            the_file = THE_ANSWERS / f"{machine_name}-{name}.txt"
            the_file.write_text(answer, encoding="utf-8")
            print(f"  the answer is in {the_file}")
            the_lines = THE_LINES.get((name, machine_name), {"lines": (), "refuses": (), "answers": {}})
            refuses = the_lines["refuses"]
            answered = {}
            for line in the_console_of(answer).splitlines():
                print(f"  {line}")
                the_name = line.split("=", 1)[0].strip()
                answered[the_name] = line.split("=", 1)[1].strip() if "=" in line else ""
                # A refusal that the probe asks for on purpose is the
                # answer of the machine, and not a failure of the run.
                if "ERROR" in line and the_name not in refuses:
                    print(f"    the refusal of {the_name} is not one the probe asked for")
                    bad += 1
            # A line that the probe asks for and that is not in the answer
            # is a failure too: a probe that answers half is a probe that
            # measured nothing.
            for the_name in the_lines["lines"]:
                if the_name not in answered:
                    print(f"    the answer of {the_name} is not there")
                    bad += 1
            # And the answer that the measurement knows is compared with
            # the answer of the machine: a gate that prints the value and
            # does not compare it says nothing.
            for the_name, the_expected in the_lines["answers"].items():
                the_given = answered.get(the_name)
                if the_given is None:
                    continue
                if the_given != the_expected:
                    print(
                        f"    the answer of {the_name} is {the_given!r}, "
                        f"and the measurement knows {the_expected!r}"
                    )
                    bad += 1
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())

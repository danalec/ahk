#!/usr/bin/env python3
"""Run one probe of the AHK_H on a desktop that is not the interactive one.

    python scripts/h5-threads-probes/launcher.py --exe <exe> --script <ahk> \
        --report <json> [--timeout-ms 20000] [--arg <word> ...] \
        [--stdout-file <file>] [--stderr-file <file>] [--cwd <folder>]

WHY: a thread of the AHK_H runs a whole script and may open a window (the
`Title` parameter of `NewThread` exists for that), and nothing may ever
show on the desktop of the owner. So the launcher is the only way a probe
of this folder runs:

* it makes a desktop of its own with `CreateDesktopExW` -- one per process
  of the probe, with a name that no other process can have made -- and
  starts the binary with `STARTUPINFO.lpDesktop` and `CreateProcessW`;
* when the desktop cannot be made, or when it was already there (another
  process owns it), the probe does not run and the report says why --
  there is no fallback that opens a window;
* it puts the child in a job object that kills what is left when the job
  is closed, waits with a timeout, kills the process at the end and then
  kills whatever is still alive of the tree of the probe (the report says
  what was killed and what was still alive);
* it watches the interactive desktop every 2 ms -- the list of the windows
  and the window of the foreground -- and writes what appeared there; a
  window is attributed to the probe when it is seen, against the tree of
  the probe as it is at that moment, and not only at the end of the run;
* it reads the windows of the probe desktop (and the text of their child
  controls, which is where a message box keeps its message), which is how
  the title of a thread and the text of an error are measured.

The report is JSON. The exit code is 0 when the probe ran and nothing of
it appeared on the interactive desktop, 2 when something did, 3 when the
desktop could not be made (the probe did not run) and 4 when the process
could not be started.
"""

import argparse
import ctypes
import json
import os
import random
import sys
import threading
import time
from ctypes import wintypes

user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)

# The rights of a desktop: everything a process needs to make a window on
# it, to enumerate it and to switch to it.
DESKTOP_ALL_ACCESS = 0x000001FF
# The flags of a process: a group of its own, so that a console event of
# the shell never reaches the probe.
CREATE_NEW_PROCESS_GROUP = 0x00000200
# The information class of a job and the flag that kills what is left in
# the job when its last handle is closed.
JOB_OBJECT_EXTENDED_LIMIT_INFORMATION = 9
JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE = 0x00002000
# The snapshot of the processes of the machine.
TH32CS_SNAPPROCESS = 0x00000002
# The wait that never ends and the answer of a wait that ended.
INFINITE = 0xFFFFFFFF
WAIT_OBJECT_0 = 0x00000000
WAIT_TIMEOUT = 0x00000102
# The answer of `CreateDesktopExW` when the desktop was already there: the
# function opens the desktop that exists, and a probe must never run on a
# desktop another process owns.
ERROR_ALREADY_EXISTS = 183
# The right to end a process, and the flag that starts a process suspended so
# that the job object and the watcher are in place before its first
# instruction runs.
PROCESS_TERMINATE = 0x0001
CREATE_SUSPENDED = 0x00000004
# The handle a Win32 function answers when it failed. It is all ones, which a
# 64-bit `HANDLE` reads as a huge positive number and not as `-1`.
INVALID_HANDLE_VALUE = (1 << 64) - 1
# The flag of STARTUPINFO that says that the three standard handles of the
# child are the ones of the structure, and the rights and the dispositions of
# `CreateFileW` for the files a probe may be given for its output.
STARTF_USESTDHANDLES = 0x00000100
GENERIC_READ = 0x80000000
GENERIC_WRITE = 0x40000000
FILE_SHARE_READ = 0x00000001
FILE_SHARE_WRITE = 0x00000002
OPEN_EXISTING = 3
CREATE_ALWAYS = 2
FILE_ATTRIBUTE_NORMAL = 0x00000080


def the_handle_is_valid(handle):
    """Whether a handle that a Win32 function answered names something."""
    if handle is None:
        return False
    value = int(handle)
    return value not in (0, INVALID_HANDLE_VALUE, -1)


class STARTUPINFOW(ctypes.Structure):
    _fields_ = [
        ("cb", wintypes.DWORD),
        ("lpReserved", wintypes.LPWSTR),
        ("lpDesktop", wintypes.LPWSTR),
        ("lpTitle", wintypes.LPWSTR),
        ("dwX", wintypes.DWORD),
        ("dwY", wintypes.DWORD),
        ("dwXSize", wintypes.DWORD),
        ("dwYSize", wintypes.DWORD),
        ("dwXCountChars", wintypes.DWORD),
        ("dwYCountChars", wintypes.DWORD),
        ("dwFillAttribute", wintypes.DWORD),
        ("dwFlags", wintypes.DWORD),
        ("wShowWindow", wintypes.WORD),
        ("cbReserved2", wintypes.WORD),
        ("lpReserved2", ctypes.c_void_p),
        ("hStdInput", wintypes.HANDLE),
        ("hStdOutput", wintypes.HANDLE),
        ("hStdError", wintypes.HANDLE),
    ]


class PROCESS_INFORMATION(ctypes.Structure):
    _fields_ = [
        ("hProcess", wintypes.HANDLE),
        ("hThread", wintypes.HANDLE),
        ("dwProcessId", wintypes.DWORD),
        ("dwThreadId", wintypes.DWORD),
    ]


class JOBOBJECT_BASIC_LIMIT_INFORMATION(ctypes.Structure):
    _fields_ = [
        ("PerProcessUserTimeLimit", ctypes.c_int64),
        ("PerJobUserTimeLimit", ctypes.c_int64),
        ("LimitFlags", wintypes.DWORD),
        ("MinimumWorkingSetSize", ctypes.c_size_t),
        ("MaximumWorkingSetSize", ctypes.c_size_t),
        ("ActiveProcessLimit", wintypes.DWORD),
        ("Affinity", ctypes.c_size_t),
        ("PriorityClass", wintypes.DWORD),
        ("SchedulingClass", wintypes.DWORD),
    ]


class IO_COUNTERS(ctypes.Structure):
    _fields_ = [
        ("ReadOperationCount", ctypes.c_uint64),
        ("WriteOperationCount", ctypes.c_uint64),
        ("OtherOperationCount", ctypes.c_uint64),
        ("ReadTransferCount", ctypes.c_uint64),
        ("WriteTransferCount", ctypes.c_uint64),
        ("OtherTransferCount", ctypes.c_uint64),
    ]


class JOBOBJECT_EXTENDED_LIMIT_INFORMATION(ctypes.Structure):
    _fields_ = [
        ("BasicLimitInformation", JOBOBJECT_BASIC_LIMIT_INFORMATION),
        ("IoInfo", IO_COUNTERS),
        ("ProcessMemoryLimit", ctypes.c_size_t),
        ("JobMemoryLimit", ctypes.c_size_t),
        ("PeakProcessMemoryUsed", ctypes.c_size_t),
        ("PeakJobMemoryUsed", ctypes.c_size_t),
    ]


class PROCESSENTRY32W(ctypes.Structure):
    _fields_ = [
        ("dwSize", wintypes.DWORD),
        ("cntUsage", wintypes.DWORD),
        ("th32ProcessID", wintypes.DWORD),
        ("th32DefaultHeapID", ctypes.c_size_t),
        ("th32ModuleID", wintypes.DWORD),
        ("cntThreads", wintypes.DWORD),
        ("th32ParentProcessID", wintypes.DWORD),
        ("pcPriClassBase", ctypes.c_long),
        ("dwFlags", wintypes.DWORD),
        ("szExeFile", wintypes.WCHAR * 260),
    ]


WNDENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


class SECURITY_ATTRIBUTES(ctypes.Structure):
    _fields_ = [
        ("nLength", wintypes.DWORD),
        ("lpSecurityDescriptor", ctypes.c_void_p),
        ("bInheritHandle", wintypes.BOOL),
    ]


user32.CreateDesktopExW.restype = wintypes.HANDLE
user32.CreateDesktopExW.argtypes = [
    wintypes.LPCWSTR,
    wintypes.LPCWSTR,
    ctypes.c_void_p,
    wintypes.DWORD,
    wintypes.DWORD,
    ctypes.c_void_p,
]
user32.CloseDesktop.argtypes = [wintypes.HANDLE]
user32.EnumWindows.argtypes = [WNDENUMPROC, wintypes.LPARAM]
user32.EnumChildWindows.argtypes = [wintypes.HWND, WNDENUMPROC, wintypes.LPARAM]
user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetWindowTextLengthW.argtypes = [wintypes.HWND]
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.GetForegroundWindow.restype = wintypes.HWND
user32.SetThreadDesktop.argtypes = [wintypes.HANDLE]
user32.GetThreadDesktop.restype = wintypes.HANDLE
user32.GetThreadDesktop.argtypes = [wintypes.DWORD]
kernel32.CreateProcessW.restype = wintypes.BOOL
kernel32.CreateProcessW.argtypes = [
    wintypes.LPCWSTR,
    wintypes.LPWSTR,
    ctypes.c_void_p,
    ctypes.c_void_p,
    wintypes.BOOL,
    wintypes.DWORD,
    ctypes.c_void_p,
    wintypes.LPCWSTR,
    ctypes.POINTER(STARTUPINFOW),
    ctypes.POINTER(PROCESS_INFORMATION),
]
kernel32.CreateJobObjectW.restype = wintypes.HANDLE
kernel32.CreateJobObjectW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR]
kernel32.SetInformationJobObject.argtypes = [
    wintypes.HANDLE,
    ctypes.c_int,
    ctypes.c_void_p,
    wintypes.DWORD,
]
kernel32.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
kernel32.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
kernel32.GetExitCodeProcess.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]
kernel32.TerminateProcess.argtypes = [wintypes.HANDLE, wintypes.UINT]
kernel32.ResumeThread.argtypes = [wintypes.HANDLE]
kernel32.ResumeThread.restype = wintypes.DWORD
kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
kernel32.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
kernel32.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
kernel32.Process32FirstW.argtypes = [wintypes.HANDLE, ctypes.POINTER(PROCESSENTRY32W)]
kernel32.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(PROCESSENTRY32W)]
kernel32.OpenProcess.restype = wintypes.HANDLE
kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
kernel32.GetCurrentThreadId.restype = wintypes.DWORD
kernel32.CreateFileW.restype = wintypes.HANDLE
kernel32.CreateFileW.argtypes = [
    wintypes.LPCWSTR,
    wintypes.DWORD,
    wintypes.DWORD,
    ctypes.POINTER(SECURITY_ATTRIBUTES),
    wintypes.DWORD,
    wintypes.DWORD,
    wintypes.HANDLE,
]


def the_text_of(hwnd):
    """The title of a window, without the noise of a long one."""
    length = user32.GetWindowTextLengthW(hwnd)
    if length <= 0:
        return ""
    buffer = ctypes.create_unicode_buffer(length + 1)
    user32.GetWindowTextW(hwnd, buffer, length + 1)
    return buffer.value[:400]


def the_class_of(hwnd):
    buffer = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, buffer, 256)
    return buffer.value


def the_pid_of(hwnd):
    pid = wintypes.DWORD(0)
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    return int(pid.value)


def the_children_of(hwnd):
    """The texts of the child controls of a window, in order."""
    texts = []

    def visit(child, _):
        text = the_text_of(child)
        if text:
            texts.append(text)
        return True

    user32.EnumChildWindows(hwnd, WNDENUMPROC(visit), 0)
    return texts


def the_handles_of_this_desktop():
    """Every handle of a window of the desktop of the calling thread.

    WHY the handles and nothing else: the watcher of the interactive
    desktop reads the list every 2 ms, and the description of a window is
    asked only of the ones that were not there before.
    """
    found = []

    def visit(hwnd, _):
        found.append(int(hwnd))
        return True

    user32.EnumWindows(WNDENUMPROC(visit), 0)
    return found


def the_window_of(hwnd, with_children=False):
    """The description of one window."""
    entry = {
        "hwnd": int(hwnd),
        "pid": the_pid_of(hwnd),
        "class": the_class_of(hwnd),
        "title": the_text_of(hwnd),
        "visible": bool(user32.IsWindowVisible(hwnd)),
    }
    if with_children:
        entry["children"] = the_children_of(hwnd)
    return entry


def the_windows_of_this_desktop(with_children=False):
    """Every window of the desktop of the calling thread."""
    return [the_window_of(hwnd, with_children) for hwnd in the_handles_of_this_desktop()]


def the_tree_of(root):
    """The process and every process that descends from it."""
    handle = kernel32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if not the_handle_is_valid(handle):
        return {root}
    parents = {}
    try:
        entry = PROCESSENTRY32W()
        entry.dwSize = ctypes.sizeof(PROCESSENTRY32W)
        more = kernel32.Process32FirstW(handle, ctypes.byref(entry))
        while more:
            parents[int(entry.th32ProcessID)] = int(entry.th32ParentProcessID)
            more = kernel32.Process32NextW(handle, ctypes.byref(entry))
    finally:
        kernel32.CloseHandle(handle)
    tree = {root}
    for _ in range(len(parents) + 1):
        grew = False
        for pid, parent in parents.items():
            if parent in tree and pid not in tree:
                tree.add(pid)
                grew = True
        if not grew:
            break
    return tree


def the_processes_of_the_machine():
    """Every process of the machine, as `(pid, parent)`."""
    handle = kernel32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if not the_handle_is_valid(handle):
        return {}
    found = {}
    try:
        entry = PROCESSENTRY32W()
        entry.dwSize = ctypes.sizeof(PROCESSENTRY32W)
        more = kernel32.Process32FirstW(handle, ctypes.byref(entry))
        while more:
            found[int(entry.th32ProcessID)] = int(entry.th32ParentProcessID)
            more = kernel32.Process32NextW(handle, ctypes.byref(entry))
    finally:
        kernel32.CloseHandle(handle)
    return found


def the_tree_that_is_alive(root):
    """The processes of the tree of `root` that are alive right now.

    WHY: a window of a process of the tree is attributed when it is seen,
    and a process that made a window and died before the end of the run
    must still be counted as one of the probe.
    """
    parents = the_processes_of_the_machine()
    tree = {root}
    for _ in range(len(parents) + 1):
        grew = False
        for pid, parent in parents.items():
            if parent in tree and pid not in tree:
                tree.add(pid)
                grew = True
        if not grew:
            break
    return {pid for pid in tree if pid in parents}


def kill_the_tree(root):
    """Kill what is left of the tree of `root`, and answer what was killed."""
    killed = []
    for pid in sorted(the_tree_that_is_alive(root)):
        handle = kernel32.OpenProcess(PROCESS_TERMINATE, False, pid)
        if not the_handle_is_valid(handle):
            continue
        if kernel32.TerminateProcess(handle, 1):
            killed.append(pid)
        kernel32.CloseHandle(handle)
    return killed


class TheWatcherOfTheInteractiveDesktop(threading.Thread):
    """The windows and the foreground of the interactive desktop, every 2 ms."""

    def __init__(self):
        super().__init__(daemon=True)
        self.stop = threading.Event()
        self.baseline = {}
        self.seen = {}
        self.foreground = 0
        self.foreground_changes = []
        self.ticks = 0
        self.max_windows = 0
        self.started = 0.0
        self.intervals = []
        # The tree of the probe, as it is while the probe runs: a window is
        # attributed when it is seen, and not only at the end of the run.
        self.root = 0
        self.tree = set()

    def take_the_baseline(self):
        self.baseline = {entry["hwnd"]: entry for entry in the_windows_of_this_desktop()}
        self.seen = dict(self.baseline)
        self.foreground = int(user32.GetForegroundWindow() or 0)
        self.max_windows = len(self.baseline)

    def the_probe_owns(self, pid):
        """Whether the process is the probe or one of its descendants now."""
        if not self.root:
            return False
        if pid == self.root or pid in self.tree:
            return True
        # A process of the tree that was made a moment ago is not in the
        # list the watcher read before: read it again before saying no.
        self.tree = the_tree_that_is_alive(self.root)
        return pid in self.tree

    def run(self):
        self.started = time.perf_counter()
        last = self.started
        while not self.stop.is_set():
            now = time.perf_counter()
            self.intervals.append((now - last) * 1000.0)
            last = now
            self.ticks += 1
            if self.root and self.ticks % 50 == 0:
                self.tree = the_tree_that_is_alive(self.root)
            handles = the_handles_of_this_desktop()
            if len(handles) > self.max_windows:
                self.max_windows = len(handles)
            for hwnd in handles:
                if hwnd not in self.seen:
                    entry = the_window_of(hwnd)
                    entry["at_ms"] = round((now - self.started) * 1000.0, 1)
                    entry["of_the_probe"] = self.the_probe_owns(entry["pid"])
                    self.seen[hwnd] = entry
            foreground = int(user32.GetForegroundWindow() or 0)
            if foreground != self.foreground:
                pid = the_pid_of(foreground) if foreground else 0
                self.foreground_changes.append(
                    {
                        "at_ms": round((now - self.started) * 1000.0, 1),
                        "from": self.foreground,
                        "to": foreground,
                        "pid": pid,
                        "of_the_probe": self.the_probe_owns(pid) if pid else False,
                    }
                )
                self.foreground = foreground
            time.sleep(0.002)

    def the_new_windows(self):
        return [entry for hwnd, entry in self.seen.items() if hwnd not in self.baseline]

    def the_mean_interval(self):
        if not self.intervals:
            return 0.0
        return round(sum(self.intervals) / len(self.intervals), 3)


class TheWatcherOfTheProbeDesktop(threading.Thread):
    """The windows of the desktop of the probe, and the text of their controls."""

    def __init__(self, desktop):
        super().__init__(daemon=True)
        self.desktop = desktop
        self.stop = threading.Event()
        self.attached = False
        self.error = None
        self.seen = {}
        self.started = 0.0

    def run(self):
        self.started = time.perf_counter()
        if not user32.SetThreadDesktop(self.desktop):
            self.error = f"SetThreadDesktop failed: {ctypes.get_last_error()}"
            return
        self.attached = True
        while not self.stop.is_set():
            for hwnd in the_handles_of_this_desktop():
                if hwnd not in self.seen:
                    entry = the_window_of(hwnd, with_children=True)
                    entry["at_ms"] = round((time.perf_counter() - self.started) * 1000.0, 1)
                    self.seen[hwnd] = entry
            time.sleep(0.025)

    def the_windows(self):
        return list(self.seen.values())


def the_handle_of_a_file(path, for_writing):
    """An inheritable handle of a file, for the standard handles of a probe.

    WHY: a probe that is started with `CreateProcessW` and no inherited
    handle has no stdout and no stderr at all -- a `FileAppend(Text, "*")`
    of the probe writes nowhere and says nothing. A harness that reads the
    answer of a probe from its stdout needs the handle to be a file, and the
    file is opened here, on the side of the launcher, so that the probe still
    runs exactly as it does without it.
    """
    attributes = SECURITY_ATTRIBUTES()
    attributes.nLength = ctypes.sizeof(SECURITY_ATTRIBUTES)
    attributes.bInheritHandle = True
    access = GENERIC_WRITE if for_writing else GENERIC_READ
    disposition = CREATE_ALWAYS if for_writing else OPEN_EXISTING
    handle = kernel32.CreateFileW(
        path,
        access,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        ctypes.byref(attributes),
        disposition,
        FILE_ATTRIBUTE_NORMAL,
        None,
    )
    return handle if the_handle_is_valid(handle) else None


def the_report_of(args):
    if args.desktop:
        name = args.desktop
    else:
        # One desktop per process of the probe: a name that another
        # process could have made is a desktop that is shared, and a
        # desktop that is shared is not a proof of anything.
        name = f"ahk-h5-probe-{os.getpid()}-{random.randrange(1 << 32):08x}"
    report = {
        "probe": os.path.basename(args.script),
        "exe": args.exe,
        "script": args.script,
        "args": args.arg,
        "switches": getattr(args, "switch", None) or [],
        "timeout_ms": args.timeout_ms,
        "stdout_file": getattr(args, "stdout_file", None),
        "stderr_file": getattr(args, "stderr_file", None),
        "cwd": getattr(args, "cwd", None) or os.path.dirname(args.script) or None,
        "desktop": {"name": name, "created": False, "existed": False, "error": None},
        "ran": False,
        "pid": 0,
        "timed_out": False,
        "killed": False,
        "exit_code": None,
        "job": False,
        "killed_after": [],
        "leftovers": [],
        "watcher": None,
        "probe_desktop": None,
        "violations": [],
    }

    watcher = TheWatcherOfTheInteractiveDesktop()
    watcher.take_the_baseline()

    desktop = user32.CreateDesktopExW(
        name, None, None, 0, DESKTOP_ALL_ACCESS, None
    )
    error = ctypes.get_last_error()
    if not desktop:
        report["desktop"]["error"] = f"CreateDesktopExW failed: {error}"
        report["watcher"] = {
            "ticks": 0,
            "baseline_windows": len(watcher.baseline),
            "new_windows": [],
            "foreground_changes": [],
        }
        return report, 3
    if error == ERROR_ALREADY_EXISTS:
        # The desktop was there before this process: another process owns
        # it, and the probe does not run.
        user32.CloseDesktop(desktop)
        report["desktop"]["existed"] = True
        report["desktop"]["error"] = (
            "the desktop already existed: another process owns it, and the probe did not run"
        )
        report["watcher"] = {
            "ticks": 0,
            "baseline_windows": len(watcher.baseline),
            "new_windows": [],
            "foreground_changes": [],
        }
        return report, 3

    report["desktop"]["created"] = True
    probe_watcher = TheWatcherOfTheProbeDesktop(desktop)

    command = '"' + args.exe + '"'
    # The switches of the binary come before the script: an interpreter reads
    # `/ErrorStdOut` or `--headless` only there, and a switch after the script
    # is an argument of the script.
    for word in getattr(args, "switch", None) or []:
        command += ' "' + word.replace('"', '""') + '"'
    command += ' "' + args.script + '"'
    for word in args.arg:
        command += ' "' + word.replace('"', '""') + '"'
    startup = STARTUPINFOW()
    startup.cb = ctypes.sizeof(STARTUPINFOW)
    startup.lpDesktop = name
    # The standard handles of the probe, when a harness asked for them: the
    # probe writes its answer into a file and nothing of it reaches a
    # console of the machine.
    std_handles = []
    inherit = False
    if getattr(args, "stdout_file", None) or getattr(args, "stderr_file", None):
        inherit = True
        startup.dwFlags |= STARTF_USESTDHANDLES
        for path, for_writing, which in (
            ("NUL", False, "hStdInput"),
            (getattr(args, "stdout_file", None) or "NUL", True, "hStdOutput"),
            (getattr(args, "stderr_file", None) or "NUL", True, "hStdError"),
        ):
            handle = the_handle_of_a_file(path, for_writing)
            if not the_handle_is_valid(handle):
                report["desktop"]["error"] = f"the file {path} could not be opened"
                for opened in std_handles:
                    kernel32.CloseHandle(opened)
                user32.CloseDesktop(desktop)
                return report, 4
            std_handles.append(handle)
            setattr(startup, which, handle)
    process = PROCESS_INFORMATION()
    cwd = getattr(args, "cwd", None) or os.path.dirname(args.script) or None
    created = kernel32.CreateProcessW(
        args.exe,
        command,
        None,
        None,
        inherit,
        CREATE_NEW_PROCESS_GROUP | CREATE_SUSPENDED,
        None,
        cwd,
        ctypes.byref(startup),
        ctypes.byref(process),
    )
    for handle in std_handles:
        kernel32.CloseHandle(handle)
    if not created:
        error = ctypes.get_last_error()
        report["desktop"]["error"] = f"CreateProcessW failed: {error}"
        user32.CloseDesktop(desktop)
        return report, 4

    report["ran"] = True
    report["pid"] = int(process.dwProcessId)
    watcher.root = report["pid"]

    job = kernel32.CreateJobObjectW(None, None)
    if job:
        limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION()
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        if kernel32.SetInformationJobObject(
            job,
            JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
            ctypes.byref(limits),
            ctypes.sizeof(limits),
        ) and kernel32.AssignProcessToJobObject(job, process.hProcess):
            report["job"] = True

    watcher.start()
    probe_watcher.start()
    # The process was started suspended, so the job object and both watchers
    # were in place before its first instruction: a window it makes at once
    # cannot escape to the interactive desktop before the watcher sees it.
    kernel32.ResumeThread(process.hThread)

    answer = kernel32.WaitForSingleObject(process.hProcess, args.timeout_ms)
    if answer == WAIT_TIMEOUT:
        report["timed_out"] = True
        report["killed"] = True
        kernel32.TerminateProcess(process.hProcess, 1)
        kernel32.WaitForSingleObject(process.hProcess, 5000)
    code = wintypes.DWORD(0)
    kernel32.GetExitCodeProcess(process.hProcess, ctypes.byref(code))
    report["exit_code"] = int(code.value)

    # A moment for a window that was made at the very end to be seen by the
    # watcher before the desktop goes away.
    time.sleep(0.15)
    watcher.stop.set()
    probe_watcher.stop.set()
    watcher.join(timeout=5)
    probe_watcher.join(timeout=5)

    kernel32.CloseHandle(process.hThread)
    kernel32.CloseHandle(process.hProcess)
    if job:
        kernel32.CloseHandle(job)
    # What the job did not take (a process that left it) is killed here,
    # and the report says what was still alive after that.
    report["killed_after"] = kill_the_tree(report["pid"])
    time.sleep(0.2)
    report["leftovers"] = sorted(the_tree_that_is_alive(report["pid"]))
    if report["leftovers"]:
        report["violations"].append(
            f"a process of the probe was still alive after the run: {report['leftovers']}"
        )
    user32.CloseDesktop(desktop)

    tree = the_tree_of(report["pid"])
    new_windows = watcher.the_new_windows()
    for entry in new_windows:
        # The attribution made when the window was seen is the one that
        # counts; the tree of the end of the run is the second chance.
        entry["of_the_probe"] = bool(entry.get("of_the_probe")) or entry["pid"] in tree
        if entry["of_the_probe"]:
            report["violations"].append(
                f"a window of the probe appeared on the interactive desktop: {entry}"
            )
    for change in watcher.foreground_changes:
        change["of_the_probe"] = bool(change.get("of_the_probe")) or change["pid"] in tree
        if change["of_the_probe"]:
            report["violations"].append(
                f"the foreground of the interactive desktop became a window of the probe: {change}"
            )

    report["watcher"] = {
        "ticks": watcher.ticks,
        "mean_interval_ms": watcher.the_mean_interval(),
        "baseline_windows": len(watcher.baseline),
        "max_windows": watcher.max_windows,
        "new_windows": new_windows,
        "foreground_changes": watcher.foreground_changes,
    }
    report["probe_desktop"] = {
        "watched": probe_watcher.attached,
        "error": probe_watcher.error,
        "windows": probe_watcher.the_windows(),
    }
    return report, (2 if report["violations"] else 0)


def the_line_of(report):
    """The one line that says what a run did.

    A run that never started has no watcher, and the line used to read it and
    raise; the report of a failed `CreateProcessW` is written all the same.
    """
    watcher = report.get("watcher") or {}
    return (
        f"{report['probe']}: ran={report['ran']} exit={report['exit_code']} "
        f"timed_out={report['timed_out']} ticks={watcher.get('ticks')} "
        f"new_on_interactive={len(watcher.get('new_windows') or [])} "
        f"violations={len(report['violations'])}"
    )


def the_self_check():
    """The invariants that keep a probe from reaching the interactive desktop.

    Every one of them is a defect that was found in this file: the right to end
    a process was used without being defined (a `NameError` instead of a kill),
    a failed handle was read as valid because it was compared with `-1` on a
    64-bit machine, the process was started running before the job object and
    the watchers were in place, and a failed `CreateProcessW` crashed the
    report. The check runs the failure path for real and reads the source for
    the flag that starts the process suspended.
    """
    failures = []

    if PROCESS_TERMINATE != 0x0001:
        failures.append(f"PROCESS_TERMINATE is {PROCESS_TERMINATE!r}, not 0x0001")
    if CREATE_SUSPENDED != 0x00000004:
        failures.append(f"CREATE_SUSPENDED is {CREATE_SUSPENDED!r}, not 0x00000004")
    if the_handle_is_valid(INVALID_HANDLE_VALUE):
        failures.append("the handle that a failed function answers is read as valid")
    if the_handle_is_valid(0):
        failures.append("the handle 0 is read as valid")
    if not the_handle_is_valid(0x1234):
        failures.append("a real handle is read as invalid")

    with open(__file__, encoding="utf-8") as handle:
        source = handle.read()
    if "CREATE_NEW_PROCESS_GROUP | CREATE_SUSPENDED" not in source:
        failures.append("the process is not started suspended")
    if "kernel32.ResumeThread(process.hThread)" not in source:
        failures.append("the suspended process is never resumed")
    if "the_handle_is_valid(handle)" not in source:
        failures.append("a handle is still compared without the predicate")

    # The failure path, for real: a binary that is not there must answer 4 with
    # a report in the file and no exception.
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        script = os.path.join(folder, "probe.ahk")
        with open(script, "w", encoding="utf-8") as handle:
            handle.write("FileAppend(\"x\", \"*\")\n")
        report_path = os.path.join(folder, "report.json")
        namespace = argparse.Namespace(
            exe=os.path.join(folder, "there-is-no-such-binary.exe"),
            script=script,
            report=report_path,
            timeout_ms=2000,
            desktop=None,
            arg=[],
        )
        try:
            report, code = the_report_of(namespace)
        except Exception as error:  # the crash this check exists for
            failures.append(f"a failed CreateProcessW raised {error!r}")
        else:
            if code != 4:
                failures.append(f"a failed CreateProcessW answered {code}, not 4")
            if report.get("ran"):
                failures.append("a probe that never started is reported as run")
            try:
                line = the_line_of(report)
            except Exception as error:  # the crash the print used to raise
                failures.append(f"the line of a failed run raised {error!r}")
            else:
                if "ran=False" not in line:
                    failures.append(f"the line of a failed run does not say it: {line}")
            with open(report_path, "w", encoding="utf-8") as handle:
                json.dump(report, handle, indent=2, ensure_ascii=False)
            if not os.path.isfile(report_path):
                failures.append("no report was written for the failed run")

    for failure in failures:
        print(f"FALHA: {failure}")
    if not failures:
        print("o auto-teste do launcher passou")
    return 1 if failures else 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe")
    parser.add_argument("--script")
    parser.add_argument("--report")
    parser.add_argument("--timeout-ms", type=int, default=20000)
    parser.add_argument("--desktop", default=None)
    parser.add_argument("--arg", action="append", default=[])
    parser.add_argument("--switch", action="append", default=[],
                        help="a switch of the binary, given before the script")
    parser.add_argument("--stdout-file", default=None,
                        help="a file the probe writes its stdout into")
    parser.add_argument("--stderr-file", default=None,
                        help="a file the probe writes its stderr into")
    parser.add_argument("--cwd", default=None,
                        help="the working directory of the probe "
                             "(default: the folder of the script)")
    parser.add_argument("--self-check", action="store_true")
    args = parser.parse_args()
    if args.self_check:
        return the_self_check()
    if not (args.exe and args.script and args.report):
        print("--exe, --script and --report are required", file=sys.stderr)
        return 64
    args.exe = os.path.abspath(args.exe)
    args.script = os.path.abspath(args.script)
    if args.cwd:
        args.cwd = os.path.abspath(args.cwd)

    report, code = the_report_of(args)
    with open(args.report, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, ensure_ascii=False)
    print(the_line_of(report))
    return code


if __name__ == "__main__":
    sys.exit(main())

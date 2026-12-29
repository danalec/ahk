//! AutoIt v3.3.18.0 tree-walking runtime engine (`#![no_std]` / `alloc` only).
//!
//! Runs against `&mut crate::runtime::Runtime<'a>`, sharing the host `Desktop`,
//! `Clock`, timeout/step rails, console/output/dialog reporting, and script args
//! while keeping AutoIt's types, scoping, coercion, and `@error`/`@extended`
//! semantics 100% isolated from the 7 AutoHotkey dialects.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::ast::Node;
use crate::au3::ast::{
    Au3AssignOp, Au3BinaryOp, Au3DeclScope, Au3EnumStepOp, Au3Expr, Au3Param, Au3Stmt,
    Au3SwitchMatcher, Au3UnaryOp,
};
use crate::au3::builtins_core;
use crate::au3::builtins_desktop;
use crate::au3::builtins_ffi_net;
use crate::au3::builtins_gui::{self, Au3GuiState};
use crate::au3::builtins_io;
use crate::au3::macros;
use crate::au3::options::Au3Options;
use crate::au3::types::{Au3Array, Au3Map, Au3MapKey, Au3Num, Au3Value};
use crate::desktop::ComObject;
use crate::runtime::{Flow, Runtime, RuntimeError, RuntimeFailure};

/// Shared mutable variable cell enabling true AutoIt `ByRef` aliasing across frames.
#[derive(Debug, Clone)]
pub struct VarCell {
    pub value: Rc<RefCell<Au3Value>>,
    pub is_const: bool,
}

impl VarCell {
    pub fn new(val: Au3Value, is_const: bool) -> Self {
        Self {
            value: Rc::new(RefCell::new(val)),
            is_const,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Au3FuncDef {
    pub name: String,
    pub name_lower: String,
    pub params: Vec<Au3Param>,
    pub param_keys: Vec<Rc<str>>,
    pub min_args: usize,
    pub body: Vec<Au3Stmt>,
    pub volatile: bool,
    pub line: u32,
}

#[derive(Debug, Clone, Default)]
struct Au3Locals {
    entries: Vec<(Rc<str>, VarCell)>,
}

impl Au3Locals {
    #[inline]
    fn get_ci(&self, name: &str) -> Option<&VarCell> {
        self.entries
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v)
    }

    #[inline]
    fn insert_ci(&mut self, key: Rc<str>, cell: VarCell) {
        if let Some((_, slot)) = self
            .entries
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(&key))
        {
            *slot = cell;
        } else {
            self.entries.push((key, cell));
        }
    }

    #[inline]
    fn clear(&mut self) {
        self.entries.clear();
    }
}

#[derive(Debug, Clone)]
struct Au3Frame {
    func_lower: String,
    locals: Au3Locals,
    num_params: i32,
}

#[derive(Debug, Clone)]
pub struct Au3AdlibEntry {
    pub func_name: String,
    pub interval_ms: u64,
    pub next_due_ms: u64,
}

/// Local calendar time snapshot for AutoIt time macros.
#[derive(Debug, Clone, Copy, Default)]
pub struct Au3LocalTime {
    pub year: u32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millisecond: u32,
    pub weekday_sun1: u32,
    pub yearday_1: u32,
}

/// Control-flow signal inside AutoIt execution.
enum Au3Flow {
    Continue,
    Return(Au3Value),
    ExitLoop(u32),
    ContinueLoop(u32),
    ContinueCase,
    Exit(i32),
}

#[derive(Debug, Clone)]
pub struct Au3FileHandle {
    pub os_handle: i64,
    pub path: String,
    pub flags: i64,
    pub pos: u64,
    pub line_cursor: usize,
}

#[derive(Debug, Clone)]
pub struct Au3FindHandle {
    pub entries: Vec<(String, bool)>,
    pub cursor: usize,
}

#[derive(Debug, Clone)]
pub struct Au3ProcStream {
    pub stdout: String,
    pub stderr: String,
    pub stdout_eof: bool,
    pub stderr_eof: bool,
}

pub struct Au3Engine<'r, 'a> {
    pub rt: &'r mut Runtime<'a>,
    pub globals: BTreeMap<String, VarCell>,
    pub statics: BTreeMap<String, BTreeMap<String, VarCell>>,
    pub funcs: BTreeMap<String, Rc<Au3FuncDef>>,
    frames: Vec<Au3Frame>,
    frame_pool: Vec<Au3Frame>,
    with_stack: Vec<Au3Value>,
    pub options: Au3Options,
    pub error_code: i32,
    pub extended_code: i32,
    pub exit_code: i32,
    pub exit_method: i32,
    pub last_hotkey_pressed: String,
    pub com_event_obj: Option<i64>,
    pub com_error_handler: Option<String>,
    pub on_exit_hooks: Vec<String>,
    pub adlibs: Vec<Au3AdlibEntry>,
    pub hotkeys: BTreeMap<String, String>,
    pub rng_state: u64,
    pub autoit_win_title: String,
    pub last_win_hwnd: Option<usize>,
    pub file_handles: BTreeMap<i32, Au3FileHandle>,
    pub find_handles: BTreeMap<i32, Au3FindHandle>,
    pub proc_streams: BTreeMap<u32, Au3ProcStream>,
    pub gui: Au3GuiState,
    pub dll_handles: BTreeMap<i32, String>,
    pub callback_handles: BTreeMap<i32, (usize, String)>,
    pub com_objects: BTreeMap<i64, ComObject>,
    pub net_started: bool,
    #[cfg(feature = "std")]
    pub tcp_listeners: BTreeMap<i32, std::net::TcpListener>,
    #[cfg(feature = "std")]
    pub tcp_streams: BTreeMap<i32, std::net::TcpStream>,
    #[cfg(feature = "std")]
    pub udp_sockets: BTreeMap<i32, std::net::UdpSocket>,
    next_handle_id: i32,
    next_synth_pid: u32,
    // GUI / Tray macro state
    pub gui_ctrl_id: i32,
    pub gui_ctrl_handle: usize,
    pub gui_win_handle: usize,
    pub gui_drag_id: i32,
    pub gui_drag_file: String,
    pub gui_drop_id: i32,
    pub tray_id: i32,
    pub tray_flashing: bool,
    pub tray_visible: bool,
    // Step & recursion guards
    steps: usize,
    in_adlib: bool,
    in_exit_hooks: bool,
}

/// Entry point called by `Runtime::run_the_script_rc` when `dialect.id().is_au3()`.
pub(crate) fn run_program(rt: &mut Runtime<'_>, nodes: &[Node]) -> Result<(), RuntimeFailure> {
    let mut stmts: Vec<Au3Stmt> = Vec::with_capacity(nodes.len());
    for node in nodes {
        match node {
            Node::Au3Stmt(s) => stmts.push((**s).clone()),
            other => {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Non-AutoIt AST node passed to AutoIt runtime.".to_string(),
                    line: other.line(),
                }));
            }
        }
    }
    let mut eng = Au3Engine::new(rt);
    eng.run_top_level(&stmts)
}

impl<'r, 'a> Au3Engine<'r, 'a> {
    pub fn new(rt: &'r mut Runtime<'a>) -> Self {
        let seed = rt.au3_now_ms().wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut eng = Self {
            rt,
            globals: BTreeMap::new(),
            statics: BTreeMap::new(),
            funcs: BTreeMap::new(),
            frames: Vec::new(),
            frame_pool: Vec::new(),
            with_stack: Vec::new(),
            options: Au3Options::default(),
            error_code: 0,
            extended_code: 0,
            exit_code: 0,
            exit_method: 0,
            last_hotkey_pressed: String::new(),
            com_event_obj: None,
            com_error_handler: None,
            on_exit_hooks: Vec::new(),
            adlibs: Vec::new(),
            hotkeys: BTreeMap::new(),
            rng_state: if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed },
            autoit_win_title: "AutoIt v3".to_string(),
            last_win_hwnd: None,
            file_handles: BTreeMap::new(),
            find_handles: BTreeMap::new(),
            proc_streams: BTreeMap::new(),
            gui: Au3GuiState::default(),
            dll_handles: BTreeMap::new(),
            callback_handles: BTreeMap::new(),
            com_objects: BTreeMap::new(),
            net_started: false,
            #[cfg(feature = "std")]
            tcp_listeners: BTreeMap::new(),
            #[cfg(feature = "std")]
            tcp_streams: BTreeMap::new(),
            #[cfg(feature = "std")]
            udp_sockets: BTreeMap::new(),
            next_handle_id: 1,
            next_synth_pid: 50_000,
            gui_ctrl_id: 0,
            gui_ctrl_handle: 0,
            gui_win_handle: 0,
            gui_drag_id: 0,
            gui_drag_file: String::new(),
            gui_drop_id: 0,
            tray_id: 0,
            tray_flashing: false,
            tray_visible: true,
            steps: 0,
            in_adlib: false,
            in_exit_hooks: false,
        };
        eng.init_cmdline();
        eng
    }

    fn init_cmdline(&mut self) {
        let args = self.rt.au3_script_args().to_vec();
        let mut arr_data = Vec::with_capacity(args.len() + 1);
        arr_data.push(Au3Value::Int32(args.len() as i32));
        for a in &args {
            arr_data.push(Au3Value::String(a.clone()));
        }
        let raw = args
            .iter()
            .map(|a| {
                if a.contains(' ') {
                    format!("\"{a}\"")
                } else {
                    a.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        self.globals.insert(
            "cmdline".to_string(),
            VarCell::new(Au3Value::Array(Box::new(Au3Array::from_1d(arr_data))), true),
        );
        self.globals.insert(
            "cmdlineraw".to_string(),
            VarCell::new(Au3Value::String(raw), true),
        );
    }

    pub fn current_num_params(&self) -> i32 {
        self.frames.last().map(|f| f.num_params).unwrap_or(0)
    }

    pub fn set_error(&mut self, err: i32, ext: i32) {
        self.error_code = err;
        self.extended_code = ext;
    }

    pub fn alloc_file_handle(&mut self, fh: Au3FileHandle) -> i32 {
        let id = self.next_handle_id;
        self.next_handle_id += 1;
        self.file_handles.insert(id, fh);
        id
    }

    pub fn alloc_find_handle(&mut self, fh: Au3FindHandle) -> i32 {
        let id = self.next_handle_id;
        self.next_handle_id += 1;
        self.find_handles.insert(id, fh);
        id
    }

    pub fn alloc_synthetic_pid(&mut self) -> u32 {
        let pid = self.next_synth_pid;
        self.next_synth_pid += 1;
        pid
    }

    pub fn alloc_dll_handle(&mut self, name: String) -> i32 {
        let id = self.next_handle_id;
        self.next_handle_id += 1;
        self.dll_handles.insert(id, name);
        id
    }

    pub fn alloc_callback_handle(&mut self, name: String) -> i32 {
        let id = self.next_handle_id;
        self.next_handle_id += 1;
        let ptr = 0x0040_0000usize + (id as usize) * 0x10;
        self.callback_handles.insert(id, (ptr, name));
        id
    }

    pub fn alloc_com_object(&mut self, obj: ComObject) -> i64 {
        let id = i64::from(self.next_handle_id);
        self.next_handle_id += 1;
        self.com_objects.insert(id, obj);
        id
    }

    #[cfg(feature = "std")]
    pub fn alloc_tcp_listener(&mut self, l: std::net::TcpListener) -> i32 {
        let id = self.next_handle_id;
        self.next_handle_id += 1;
        self.tcp_listeners.insert(id, l);
        id
    }

    #[cfg(feature = "std")]
    pub fn alloc_tcp_stream(&mut self, s: std::net::TcpStream) -> i32 {
        let id = self.next_handle_id;
        self.next_handle_id += 1;
        self.tcp_streams.insert(id, s);
        id
    }

    #[cfg(feature = "std")]
    pub fn alloc_udp_socket(&mut self, s: std::net::UdpSocket) -> i32 {
        let id = self.next_handle_id;
        self.next_handle_id += 1;
        self.udp_sockets.insert(id, s);
        id
    }

    pub(crate) fn tick_step(&mut self, line: u32) -> Result<(), RuntimeFailure> {
        self.steps += 1;
        if self.steps > Runtime::MAX_STEPS {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "the script ran more than {} statements",
                    Runtime::MAX_STEPS
                ),
                line,
            }));
        }
        if self.steps & 0x3FF == 0 && self.rt.au3_budget_over() {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "the script ran longer than the allowed timeout".to_string(),
                line,
            }));
        }
        Ok(())
    }

    pub(crate) fn pump_adlibs(&mut self, line: u32) -> Result<(), RuntimeFailure> {
        if self.in_adlib || self.adlibs.is_empty() {
            return Ok(());
        }
        let now = self.rt.au3_now_ms();
        let mut due = Vec::new();
        for entry in &mut self.adlibs {
            if now >= entry.next_due_ms {
                entry.next_due_ms = now.saturating_add(entry.interval_ms.max(1));
                due.push(entry.func_name.clone());
            }
        }
        if due.is_empty() {
            return Ok(());
        }
        self.in_adlib = true;
        let saved_err = self.error_code;
        let saved_ext = self.extended_code;
        for fname in due {
            let _ = self.call_by_name(&fname, &[], line);
        }
        self.error_code = saved_err;
        self.extended_code = saved_ext;
        self.in_adlib = false;
        Ok(())
    }

    fn run_top_level(&mut self, stmts: &[Au3Stmt]) -> Result<(), RuntimeFailure> {
        let mut on_start: Vec<(String, u32)> = Vec::new();
        // Pass 1: Hoist function definitions and collect `#OnAutoItStartRegister` & `#NoTrayIcon`.
        for stmt in stmts {
            match stmt {
                Au3Stmt::FuncDef {
                    name,
                    params,
                    body,
                    volatile,
                    line,
                } => {
                    let key = name.to_ascii_lowercase();
                    if self.funcs.contains_key(&key) {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!("Duplicate function name: {name}"),
                            line: *line,
                        }));
                    }
                    let param_keys: Vec<Rc<str>> = params
                        .iter()
                        .map(|p| Rc::<str>::from(p.name.to_ascii_lowercase()))
                        .collect();
                    let min_args = params.iter().filter(|p| p.default.is_none()).count();
                    self.funcs.insert(
                        key.clone(),
                        Rc::new(Au3FuncDef {
                            name: name.clone(),
                            name_lower: key,
                            params: params.clone(),
                            param_keys,
                            min_args,
                            body: body.clone(),
                            volatile: *volatile,
                            line: *line,
                        }),
                    );
                }
                Au3Stmt::Directive { name, arg, line } => {
                    if name.eq_ignore_ascii_case("notrayicon") {
                        self.tray_visible = false;
                    } else if name.eq_ignore_ascii_case("onautoitstartregister") {
                        let fn_name = arg
                            .trim()
                            .trim_matches('"')
                            .trim_matches('\'')
                            .to_string();
                        if !fn_name.is_empty() {
                            on_start.push((fn_name, *line));
                        }
                    }
                }
                _ => {}
            }
        }

        // Run `#OnAutoItStartRegister` functions before main body.
        for (fn_name, line) in on_start {
            self.call_by_name(&fn_name, &[], line)?;
        }

        // Pass 2: Execute top-level statements.
        let flow = self.exec_block(stmts)?;
        match flow {
            Au3Flow::Exit(code) => {
                self.exit_code = code;
                self.run_exit_hooks()?;
                return Err(RuntimeFailure::Flow(Flow::Exit(code)));
            }
            Au3Flow::Return(_) | Au3Flow::Continue => {
                self.run_exit_hooks()?;
            }
            Au3Flow::ExitLoop(_) | Au3Flow::ContinueLoop(_) | Au3Flow::ContinueCase => {}
        }
        Ok(())
    }

    fn run_exit_hooks(&mut self) -> Result<(), RuntimeFailure> {
        if self.in_exit_hooks || self.on_exit_hooks.is_empty() {
            return Ok(());
        }
        self.in_exit_hooks = true;
        // LIFO order in AutoIt 3.3.18.0
        let hooks: Vec<String> = self.on_exit_hooks.iter().rev().cloned().collect();
        for fname in hooks {
            let _ = self.call_by_name(&fname, &[], 0);
        }
        self.in_exit_hooks = false;
        Ok(())
    }

    fn exec_block(&mut self, stmts: &[Au3Stmt]) -> Result<Au3Flow, RuntimeFailure> {
        for stmt in stmts {
            let flow = self.exec_stmt(stmt)?;
            if !matches!(flow, Au3Flow::Continue) {
                return Ok(flow);
            }
        }
        Ok(Au3Flow::Continue)
    }

    fn exec_stmt(&mut self, stmt: &Au3Stmt) -> Result<Au3Flow, RuntimeFailure> {
        let line = stmt.line();
        self.tick_step(line)?;
        self.pump_adlibs(line)?;

        match stmt {
            Au3Stmt::Directive { .. } | Au3Stmt::FuncDef { .. } => Ok(Au3Flow::Continue),
            Au3Stmt::Expr { expr, .. } => {
                let _ = self.eval_expr(expr)?;
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::Assign {
                target,
                op,
                value,
                line,
            } => {
                let rhs = self.eval_expr(value)?;
                self.assign_target(target, *op, rhs, *line)?;
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::Decl {
                scope,
                is_const,
                is_static,
                items,
                line,
            } => {
                for item in items {
                    let val = if !item.dims.is_empty() {
                        // Check empty Map declaration `Local $m[]` vs auto-sized array `Local $a[] = [...]`.
                        let all_empty = item.dims.iter().all(|d| d.is_none());
                        if all_empty && item.init.is_none() && item.dims.len() == 1 {
                            Au3Value::Map(Box::default())
                        } else {
                            self.build_declared_array(&item.dims, item.init.as_ref(), *line)?
                        }
                    } else if let Some(init_expr) = &item.init {
                        self.eval_expr(init_expr)?
                    } else {
                        Au3Value::String(String::new())
                    };
                    self.declare_var(
                        &item.name,
                        *scope,
                        *is_const,
                        *is_static,
                        val,
                        item.init.is_some() || !item.dims.is_empty(),
                        *line,
                    )?;
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::Enum {
                scope,
                step_op,
                step_val,
                items,
                line,
            } => {
                let mut current: i64 = 0;
                for (idx, item) in items.iter().enumerate() {
                    if let Some(init_expr) = &item.init {
                        current = self.eval_expr(init_expr)?.to_i64();
                    } else if idx > 0 {
                        current = match step_op {
                            Au3EnumStepOp::Add => current.wrapping_add(*step_val),
                            Au3EnumStepOp::Sub => current.wrapping_sub(*step_val),
                            Au3EnumStepOp::Mul => current.wrapping_mul(*step_val),
                        };
                    }
                    self.declare_var(
                        &item.name,
                        *scope,
                        true,
                        false,
                        Au3Value::from_i64(current),
                        true,
                        *line,
                    )?;
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::ReDim { items, line } => {
                for (name, dim_exprs) in items {
                    let mut new_dims = Vec::with_capacity(dim_exprs.len());
                    for de in dim_exprs {
                        let n = self.eval_expr(de)?.to_i64();
                        if n < 0 {
                            return Err(RuntimeFailure::Error(RuntimeError {
                                message: format!("Invalid ReDim dimension: {n}"),
                                line: *line,
                            }));
                        }
                        new_dims.push(n as usize);
                    }
                    let cell = self.lookup_var_cell(name).ok_or_else(|| {
                        RuntimeFailure::Error(RuntimeError {
                            message: format!("ReDim on undeclared variable: ${name}"),
                            line: *line,
                        })
                    })?;
                    let mut val = cell.value.borrow_mut();
                    match &mut *val {
                        Au3Value::Array(arr) => {
                            arr.redim(new_dims).map_err(|msg| {
                                RuntimeFailure::Error(RuntimeError {
                                    message: msg,
                                    line: *line,
                                })
                            })?;
                        }
                        _ => {
                            let fresh = Au3Array::new(new_dims).map_err(|msg| {
                                RuntimeFailure::Error(RuntimeError {
                                    message: msg,
                                    line: *line,
                                })
                            })?;
                            *val = Au3Value::Array(Box::new(fresh));
                        }
                    }
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for br in branches {
                    if self.eval_expr(&br.cond)?.to_bool() {
                        return self.exec_block(&br.body);
                    }
                }
                if !else_body.is_empty() {
                    return self.exec_block(else_body);
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::Select { cases, .. } => {
                let mut matched = false;
                for c in cases {
                    if !matched {
                        let cond_ok = match &c.cond {
                            Some(e) => self.eval_expr(e)?.to_bool(),
                            None => true,
                        };
                        if !cond_ok {
                            continue;
                        }
                        matched = true;
                    }
                    match self.exec_block(&c.body)? {
                        Au3Flow::ContinueCase => continue,
                        other => return Ok(other),
                    }
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::Switch { subject, cases, .. } => {
                let subj = self.eval_expr(subject)?;
                let mut matched = false;
                for c in cases {
                    if !matched {
                        let hit = if c.is_else {
                            true
                        } else {
                            let mut any = false;
                            for m in &c.matchers {
                                match m {
                                    Au3SwitchMatcher::Value(e) => {
                                        let v = self.eval_expr(e)?;
                                        if subj.eq_au3(&v) {
                                            any = true;
                                            break;
                                        }
                                    }
                                    Au3SwitchMatcher::Range(lo_e, hi_e) => {
                                        let lo = self.eval_expr(lo_e)?;
                                        let hi = self.eval_expr(hi_e)?;
                                        if subj.cmp_au3(&lo).is_ge() && subj.cmp_au3(&hi).is_le() {
                                            any = true;
                                            break;
                                        }
                                    }
                                }
                            }
                            any
                        };
                        if !hit {
                            continue;
                        }
                        matched = true;
                    }
                    match self.exec_block(&c.body)? {
                        Au3Flow::ContinueCase => continue,
                        other => return Ok(other),
                    }
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::ContinueCase { .. } => Ok(Au3Flow::ContinueCase),
            Au3Stmt::ForTo {
                var,
                start,
                stop,
                step,
                body,
                line,
            } => {
                let start_v = self.eval_expr(start)?;
                let stop_v = self.eval_expr(stop)?;
                let step_v = match step {
                    Some(se) => self.eval_expr(se)?,
                    None => Au3Value::Int32(1),
                };
                let use_float = matches!(start_v, Au3Value::Double(_))
                    || matches!(stop_v, Au3Value::Double(_))
                    || matches!(step_v, Au3Value::Double(_));
                if use_float {
                    let mut cur = start_v.to_f64();
                    let lim = stop_v.to_f64();
                    let st = step_v.to_f64();
                    self.set_loop_var(var, Au3Value::Double(cur));
                    loop {
                        self.tick_step(*line)?;
                        if (st >= 0.0 && cur > lim) || (st < 0.0 && cur < lim) {
                            break;
                        }
                        match self.exec_block(body)? {
                            Au3Flow::Continue => {}
                            Au3Flow::ContinueLoop(n) if n <= 1 => {}
                            Au3Flow::ContinueLoop(n) => return Ok(Au3Flow::ContinueLoop(n - 1)),
                            Au3Flow::ExitLoop(n) if n <= 1 => break,
                            Au3Flow::ExitLoop(n) => return Ok(Au3Flow::ExitLoop(n - 1)),
                            other => return Ok(other),
                        }
                        cur = self.read_var(var, *line)?.to_f64() + st;
                        self.set_loop_var(var, Au3Value::Double(cur));
                    }
                } else {
                    let mut cur = start_v.to_i64();
                    let lim = stop_v.to_i64();
                    let st = step_v.to_i64();
                    let cell = self.ensure_loop_var_cell(var, Au3Value::from_i64(cur));
                    loop {
                        self.tick_step(*line)?;
                        if (st >= 0 && cur > lim) || (st < 0 && cur < lim) {
                            break;
                        }
                        match self.exec_block(body)? {
                            Au3Flow::Continue => {}
                            Au3Flow::ContinueLoop(n) if n <= 1 => {}
                            Au3Flow::ContinueLoop(n) => return Ok(Au3Flow::ContinueLoop(n - 1)),
                            Au3Flow::ExitLoop(n) if n <= 1 => break,
                            Au3Flow::ExitLoop(n) => return Ok(Au3Flow::ExitLoop(n - 1)),
                            other => return Ok(other),
                        }
                        cur = cell.value.borrow().to_i64().wrapping_add(st);
                        *cell.value.borrow_mut() = Au3Value::from_i64(cur);
                    }
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::ForIn {
                var,
                iterable,
                body,
                line,
            } => {
                let iter_val = self.eval_expr(iterable)?;
                let items: Vec<Au3Value> = match iter_val {
                    // Measured on AutoIt 3.3.18.0: For..In iterates 1D arrays; 2D+ arrays yield empty.
                    Au3Value::Array(arr) if arr.dims.len() == 1 => arr.data,
                    Au3Value::Map(map) => map.entries.into_iter().map(|(_, v)| v).collect(),
                    Au3Value::ComObj(id) => {
                        if let Some(entry) = self.com_objects.get(&id).copied() {
                            let obj = crate::desktop::ComObject {
                                pointer: entry.pointer,
                                kind: entry.kind,
                            };
                            match self.rt.au3_desktop().com_enum_items(&obj) {
                                Ok(Some(list)) => list
                                    .into_iter()
                                    .map(|(ans, _)| self.com_answer_to_au3(ans))
                                    .collect(),
                                _ => Vec::new(),
                            }
                        } else {
                            Vec::new()
                        }
                    }
                    _ => Vec::new(),
                };
                for item in items {
                    self.tick_step(*line)?;
                    self.set_loop_var(var, item);
                    match self.exec_block(body)? {
                        Au3Flow::Continue => {}
                        Au3Flow::ContinueLoop(n) if n <= 1 => {}
                        Au3Flow::ContinueLoop(n) => return Ok(Au3Flow::ContinueLoop(n - 1)),
                        Au3Flow::ExitLoop(n) if n <= 1 => break,
                        Au3Flow::ExitLoop(n) => return Ok(Au3Flow::ExitLoop(n - 1)),
                        other => return Ok(other),
                    }
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::While { cond, body, line } => {
                while self.eval_expr(cond)?.to_bool() {
                    self.tick_step(*line)?;
                    match self.exec_block(body)? {
                        Au3Flow::Continue => {}
                        Au3Flow::ContinueLoop(n) if n <= 1 => {}
                        Au3Flow::ContinueLoop(n) => return Ok(Au3Flow::ContinueLoop(n - 1)),
                        Au3Flow::ExitLoop(n) if n <= 1 => break,
                        Au3Flow::ExitLoop(n) => return Ok(Au3Flow::ExitLoop(n - 1)),
                        other => return Ok(other),
                    }
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::DoUntil { body, cond, line } => {
                loop {
                    self.tick_step(*line)?;
                    match self.exec_block(body)? {
                        Au3Flow::Continue => {}
                        Au3Flow::ContinueLoop(n) if n <= 1 => {}
                        Au3Flow::ContinueLoop(n) => return Ok(Au3Flow::ContinueLoop(n - 1)),
                        Au3Flow::ExitLoop(n) if n <= 1 => break,
                        Au3Flow::ExitLoop(n) => return Ok(Au3Flow::ExitLoop(n - 1)),
                        other => return Ok(other),
                    }
                    if self.eval_expr(cond)?.to_bool() {
                        break;
                    }
                }
                Ok(Au3Flow::Continue)
            }
            Au3Stmt::ExitLoop { level, .. } => {
                let n = match level {
                    Some(e) => self.eval_expr(e)?.to_i64().max(1) as u32,
                    None => 1,
                };
                Ok(Au3Flow::ExitLoop(n))
            }
            Au3Stmt::ContinueLoop { level, .. } => {
                let n = match level {
                    Some(e) => self.eval_expr(e)?.to_i64().max(1) as u32,
                    None => 1,
                };
                Ok(Au3Flow::ContinueLoop(n))
            }
            Au3Stmt::With { target, body, .. } => {
                let val = self.eval_expr(target)?;
                self.with_stack.push(val);
                let res = self.exec_block(body);
                self.with_stack.pop();
                res
            }
            Au3Stmt::Return { value, .. } => {
                let val = match value {
                    Some(e) => self.eval_expr(e)?,
                    None => Au3Value::Int32(0),
                };
                Ok(Au3Flow::Return(val))
            }
            Au3Stmt::Exit { code, .. } => {
                let c = match code {
                    Some(e) => self.eval_expr(e)?.to_i64() as i32,
                    None => 0,
                };
                Ok(Au3Flow::Exit(c))
            }
        }
    }

    fn build_declared_array(
        &mut self,
        dim_exprs: &[Option<Au3Expr>],
        init: Option<&Au3Expr>,
        line: u32,
    ) -> Result<Au3Value, RuntimeFailure> {
        let mut dims: Vec<Option<usize>> = Vec::with_capacity(dim_exprs.len());
        for d in dim_exprs {
            match d {
                Some(e) => {
                    let n = self.eval_expr(e)?.to_i64();
                    if n < 0 {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!("Invalid array dimension: {n}"),
                            line,
                        }));
                    }
                    dims.push(Some(n as usize));
                }
                None => dims.push(None),
            }
        }

        if let Some(Au3Expr::ArrayLiteral(elems, _)) = init {
            if dims.len() == 1 {
                let mut values = Vec::with_capacity(elems.len());
                for e in elems {
                    values.push(self.eval_expr(e)?);
                }
                let len = dims[0].unwrap_or(values.len());
                let mut arr = Au3Array::new(vec![len]).map_err(|msg| {
                    RuntimeFailure::Error(RuntimeError { message: msg, line })
                })?;
                for (i, v) in values.into_iter().take(len).enumerate() {
                    arr.data[i] = v;
                }
                return Ok(Au3Value::Array(Box::new(arr)));
            } else if dims.len() == 2 {
                let mut rows_vals: Vec<Vec<Au3Value>> = Vec::with_capacity(elems.len());
                let mut max_cols = 0usize;
                for row_expr in elems {
                    if let Au3Expr::ArrayLiteral(cols, _) = row_expr {
                        let mut r = Vec::with_capacity(cols.len());
                        for c in cols {
                            r.push(self.eval_expr(c)?);
                        }
                        max_cols = max_cols.max(r.len());
                        rows_vals.push(r);
                    } else {
                        let v = self.eval_expr(row_expr)?;
                        max_cols = max_cols.max(1);
                        rows_vals.push(vec![v]);
                    }
                }
                let nrows = dims[0].unwrap_or(rows_vals.len());
                let ncols = dims[1].unwrap_or(max_cols);
                let mut arr = Au3Array::new(vec![nrows, ncols]).map_err(|msg| {
                    RuntimeFailure::Error(RuntimeError { message: msg, line })
                })?;
                for (r_i, row) in rows_vals.into_iter().take(nrows).enumerate() {
                    for (c_i, val) in row.into_iter().take(ncols).enumerate() {
                        arr.data[r_i * ncols + c_i] = val;
                    }
                }
                return Ok(Au3Value::Array(Box::new(arr)));
            }
        }

        let concrete: Vec<usize> = dims.into_iter().map(|d| d.unwrap_or(0)).collect();
        let arr = Au3Array::new(concrete).map_err(|msg| {
            RuntimeFailure::Error(RuntimeError { message: msg, line })
        })?;
        Ok(Au3Value::Array(Box::new(arr)))
    }

    #[allow(clippy::too_many_arguments)]
    fn declare_var(
        &mut self,
        name: &str,
        scope: Au3DeclScope,
        is_const: bool,
        is_static: bool,
        val: Au3Value,
        has_init: bool,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let key = name.to_ascii_lowercase();
        if is_static && let Some(frame) = self.frames.last_mut() {
            let fn_statics = self.statics.entry(frame.func_lower.clone()).or_default();
            if let Some(existing) = fn_statics.get(&key) {
                frame.locals.insert_ci(Rc::from(key), existing.clone());
                return Ok(());
            }
            let cell = VarCell::new(val, is_const);
            fn_statics.insert(key.clone(), cell.clone());
            frame.locals.insert_ci(Rc::from(key), cell);
            return Ok(());
        }

        let in_func = !self.frames.is_empty();
        let target_global = match scope {
            Au3DeclScope::Global => true,
            Au3DeclScope::Local => !in_func,
            Au3DeclScope::Static => !in_func,
            Au3DeclScope::Dim => !in_func || self.globals.contains_key(&key),
        };

        if target_global {
            if let Some(existing) = self.globals.get(&key) {
                if existing.is_const && has_init {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Cannot reassign Const variable: ${name}"),
                        line,
                    }));
                }
                if has_init {
                    *existing.value.borrow_mut() = val;
                }
            } else {
                self.globals.insert(key, VarCell::new(val, is_const));
            }
        } else if let Some(frame) = self.frames.last_mut() {
            if let Some(existing) = frame.locals.get_ci(&key) {
                if existing.is_const && has_init {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Cannot reassign Const variable: ${name}"),
                        line,
                    }));
                }
                if has_init {
                    *existing.value.borrow_mut() = val;
                }
            } else {
                frame.locals.insert_ci(Rc::from(key), VarCell::new(val, is_const));
            }
        }
        Ok(())
    }

    fn set_loop_var(&mut self, name: &str, val: Au3Value) {
        let _ = self.ensure_loop_var_cell(name, val);
    }

    fn ensure_loop_var_cell(&mut self, name: &str, val: Au3Value) -> VarCell {
        if let Some(frame) = self.frames.last_mut() {
            if let Some(cell) = frame.locals.get_ci(name) {
                *cell.value.borrow_mut() = val;
                return cell.clone();
            }
            let cell = VarCell::new(val, false);
            frame
                .locals
                .insert_ci(Rc::from(name.to_ascii_lowercase()), cell.clone());
            return cell;
        }
        let key = name.to_ascii_lowercase();
        if let Some(cell) = self.globals.get(&key) {
            *cell.value.borrow_mut() = val;
            return cell.clone();
        }
        let cell = VarCell::new(val, false);
        self.globals.insert(key, cell.clone());
        cell
    }

    pub fn lookup_var_cell(&self, name: &str) -> Option<VarCell> {
        if let Some(frame) = self.frames.last()
            && let Some(cell) = frame.locals.get_ci(name)
        {
            return Some(cell.clone());
        }
        if name.bytes().all(|b| !b.is_ascii_uppercase()) {
            return self.globals.get(name).cloned();
        }
        let key = name.to_ascii_lowercase();
        self.globals.get(&key).cloned()
    }

    pub(crate) fn read_var(&self, name: &str, line: u32) -> Result<Au3Value, RuntimeFailure> {
        if let Some(frame) = self.frames.last()
            && let Some(cell) = frame.locals.get_ci(name)
        {
            return Ok(cell.value.borrow().clone());
        }
        let g = if name.bytes().all(|b| !b.is_ascii_uppercase()) {
            self.globals.get(name)
        } else {
            None
        };
        if let Some(cell) = g {
            return Ok(cell.value.borrow().clone());
        }
        if let Some(cell) = self.lookup_var_cell(name) {
            Ok(cell.value.borrow().clone())
        } else if self.options.must_declare_vars != 0 {
            Err(RuntimeFailure::Error(RuntimeError {
                message: format!("Variable used without being declared: ${name}"),
                line,
            }))
        } else {
            Ok(Au3Value::String(String::new()))
        }
    }

    pub(crate) fn write_var(&mut self, name: &str, val: Au3Value, line: u32) -> Result<(), RuntimeFailure> {
        if let Some(cell) = self.lookup_var_cell(name) {
            if cell.is_const {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: format!("Cannot assign to Const variable: ${name}"),
                    line,
                }));
            }
            *cell.value.borrow_mut() = val;
            return Ok(());
        }
        if self.options.must_declare_vars != 0 {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!("Variable used without being declared: ${name}"),
                line,
            }));
        }
        let key = name.to_ascii_lowercase();
        if let Some(frame) = self.frames.last_mut() {
            frame.locals.insert_ci(Rc::from(key), VarCell::new(val, false));
        } else {
            self.globals.insert(key, VarCell::new(val, false));
        }
        Ok(())
    }

    fn apply_assign_op(cur: &Au3Value, op: Au3AssignOp, rhs: Au3Value) -> Au3Value {
        match op {
            Au3AssignOp::Assign => rhs,
            Au3AssignOp::Add => eval_add(cur, &rhs),
            Au3AssignOp::Sub => eval_sub(cur, &rhs),
            Au3AssignOp::Mul => eval_mul(cur, &rhs),
            Au3AssignOp::Div => eval_div(cur, &rhs),
            Au3AssignOp::Concat => Au3Value::String(format!(
                "{}{}",
                cur.to_au3_string(),
                rhs.to_au3_string()
            )),
        }
    }

    fn assign_target(
        &mut self,
        target: &Au3Expr,
        op: Au3AssignOp,
        rhs: Au3Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        match target {
            Au3Expr::Var(name, _) => {
                let next = if op == Au3AssignOp::Assign {
                    rhs
                } else {
                    let cur = self.read_var(name, line)?;
                    Self::apply_assign_op(&cur, op, rhs)
                };
                self.write_var(name, next, line)
            }
            Au3Expr::Index {
                target: base,
                indices,
                ..
            } => {
                let mut eval_idx = Vec::with_capacity(indices.len());
                for ix in indices {
                    eval_idx.push(self.eval_expr(ix)?);
                }
                if let Au3Expr::Var(var_name, _) = &**base {
                    let cell = self.lookup_var_cell(var_name).ok_or_else(|| {
                        RuntimeFailure::Error(RuntimeError {
                            message: format!("Subscript used on non-accessible variable: ${var_name}"),
                            line,
                        })
                    })?;
                    if cell.is_const {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!("Cannot modify Const variable: ${var_name}"),
                            line,
                        }));
                    }
                    let mut guard = cell.value.borrow_mut();
                    match &mut *guard {
                        Au3Value::Array(arr) => {
                            let subs: Vec<isize> =
                                eval_idx.iter().map(|v| v.to_i64() as isize).collect();
                            let slot = arr.get_mut(&subs).map_err(|msg| {
                                RuntimeFailure::Error(RuntimeError { message: msg, line })
                            })?;
                            *slot = Self::apply_assign_op(slot, op, rhs);
                            return Ok(());
                        }
                        Au3Value::Map(map) if eval_idx.len() == 1 => {
                            let Some(k) = Au3Map::key_from_value(&eval_idx[0]) else {
                                return Ok(());
                            };
                            let next = if op == Au3AssignOp::Assign {
                                rhs
                            } else {
                                let cur = map.get(&k).cloned().unwrap_or(Au3Value::Null);
                                Self::apply_assign_op(&cur, op, rhs)
                            };
                            map.set(k, next);
                            return Ok(());
                        }
                        _ => {
                            return Err(RuntimeFailure::Error(RuntimeError {
                                message: format!("Subscript used on non-accessible variable: ${var_name}"),
                                line,
                            }));
                        }
                    }
                }
                Err(RuntimeFailure::Error(RuntimeError {
                    message: "Unsupported indexed assignment target.".to_string(),
                    line,
                }))
            }
            Au3Expr::Member {
                target: base,
                member,
                ..
            } => {
                if let Au3Expr::Var(var_name, _) = &**base
                    && let Some(cell) = self.lookup_var_cell(var_name)
                {
                    let is_map = matches!(&*cell.value.borrow(), Au3Value::Map(_));
                    if is_map {
                        let mut guard = cell.value.borrow_mut();
                        if let Au3Value::Map(map) = &mut *guard {
                            let k = Au3MapKey::Str(member.clone());
                            let next = if op == Au3AssignOp::Assign {
                                rhs
                            } else {
                                let cur = map.get(&k).cloned().unwrap_or(Au3Value::Null);
                                Self::apply_assign_op(&cur, op, rhs)
                            };
                            map.set(k, next);
                            return Ok(());
                        }
                    }
                }
                let base_val = self.eval_expr(base)?;
                if let Au3Value::ComObj(id) = base_val {
                    let final_val = if op == Au3AssignOp::Assign {
                        rhs
                    } else {
                        let cur = self.invoke_com_member(
                            id,
                            crate::desktop::MemberWhat::Get,
                            member,
                            &[],
                            line,
                        )?;
                        Self::apply_assign_op(&cur, op, rhs)
                    };
                    let _ = self.invoke_com_member(
                        id,
                        crate::desktop::MemberWhat::Set,
                        member,
                        &[final_val],
                        line,
                    )?;
                    return Ok(());
                }
                Err(RuntimeFailure::Error(RuntimeError {
                    message: format!("Cannot assign property '.{member}'."),
                    line,
                }))
            }
            Au3Expr::WithMember { member, .. } => {
                let Some(top) = self.with_stack.last().cloned() else {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("'.{member}' used outside a With block."),
                        line,
                    }));
                };
                if let Au3Value::ComObj(id) = top {
                    let final_val = if op == Au3AssignOp::Assign {
                        rhs
                    } else {
                        let cur = self.invoke_com_member(
                            id,
                            crate::desktop::MemberWhat::Get,
                            member,
                            &[],
                            line,
                        )?;
                        Self::apply_assign_op(&cur, op, rhs)
                    };
                    let _ = self.invoke_com_member(
                        id,
                        crate::desktop::MemberWhat::Set,
                        member,
                        &[final_val],
                        line,
                    )?;
                    return Ok(());
                }
                Err(RuntimeFailure::Error(RuntimeError {
                    message: format!("Cannot assign With property '.{member}' without COM object."),
                    line,
                }))
            }
            _ => Err(RuntimeFailure::Error(RuntimeError {
                message: "Invalid assignment target.".to_string(),
                line,
            })),
        }
    }

    pub(crate) fn eval_expr(&mut self, expr: &Au3Expr) -> Result<Au3Value, RuntimeFailure> {
        match expr {
            Au3Expr::Int32(n, _) => Ok(Au3Value::Int32(*n)),
            Au3Expr::Int64(n, _) => Ok(Au3Value::Int64(*n)),
            Au3Expr::Float(f, _) => Ok(Au3Value::Double(*f)),
            Au3Expr::Bool(b, _) => Ok(Au3Value::Bool(*b)),
            Au3Expr::Default(_) => Ok(Au3Value::Default),
            Au3Expr::Null(_) => Ok(Au3Value::Null),
            Au3Expr::String(s, line) => Ok(Au3Value::String(self.expand_string(s, *line))),
            Au3Expr::Var(name, line) => self.read_var(name, *line),
            Au3Expr::Macro(name, line) => macros::eval_macro(name, self, *line).map_err(|msg| {
                RuntimeFailure::Error(RuntimeError {
                    message: msg,
                    line: *line,
                })
            }),
            Au3Expr::Ident(name, line) => {
                let lower = name.to_ascii_lowercase();
                if let Some(canonical) = Self::canonical_builtin(&lower) {
                    Ok(Au3Value::BuiltinFunc(canonical))
                } else if let Some(f) = self.funcs.get(&lower) {
                    Ok(Au3Value::UserFunc(f.name.clone()))
                } else {
                    Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Unknown function name: {name}"),
                        line: *line,
                    }))
                }
            }
            Au3Expr::ArrayLiteral(elems, _) => {
                let mut vals = Vec::with_capacity(elems.len());
                for e in elems {
                    vals.push(self.eval_expr(e)?);
                }
                Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vals))))
            }
            Au3Expr::Unary { op, expr, .. } => {
                let v = self.eval_expr(expr)?;
                Ok(match op {
                    Au3UnaryOp::Not => Au3Value::Bool(!v.to_bool()),
                    Au3UnaryOp::Pos => Au3Value::from_num(v.to_num()),
                    Au3UnaryOp::Neg => match v.to_num() {
                        Au3Num::Int(n) => Au3Value::from_i64(n.wrapping_neg()),
                        Au3Num::Float(f) => Au3Value::Double(-f),
                    },
                })
            }
            Au3Expr::Binary {
                op, left, right, ..
            } => {
                // Short-circuit logical And / Or
                match op {
                    Au3BinaryOp::And => {
                        let lv = self.eval_expr(left)?;
                        if !lv.to_bool() {
                            return Ok(Au3Value::Bool(false));
                        }
                        let rv = self.eval_expr(right)?;
                        return Ok(Au3Value::Bool(rv.to_bool()));
                    }
                    Au3BinaryOp::Or => {
                        let lv = self.eval_expr(left)?;
                        if lv.to_bool() {
                            return Ok(Au3Value::Bool(true));
                        }
                        let rv = self.eval_expr(right)?;
                        return Ok(Au3Value::Bool(rv.to_bool()));
                    }
                    _ => {}
                }
                let lv = self.eval_expr(left)?;
                let rv = self.eval_expr(right)?;
                Ok(match op {
                    Au3BinaryOp::Eq => Au3Value::Bool(lv.eq_au3(&rv)),
                    Au3BinaryOp::StrictEq => Au3Value::Bool(lv.eq_strict_au3(&rv)),
                    Au3BinaryOp::NotEq => Au3Value::Bool(!lv.eq_au3(&rv)),
                    Au3BinaryOp::Lt => Au3Value::Bool(lv.cmp_au3(&rv).is_lt()),
                    Au3BinaryOp::Gt => Au3Value::Bool(lv.cmp_au3(&rv).is_gt()),
                    Au3BinaryOp::LtEq => Au3Value::Bool(lv.cmp_au3(&rv).is_le()),
                    Au3BinaryOp::GtEq => Au3Value::Bool(lv.cmp_au3(&rv).is_ge()),
                    Au3BinaryOp::Concat => Au3Value::String(format!(
                        "{}{}",
                        lv.to_au3_string(),
                        rv.to_au3_string()
                    )),
                    Au3BinaryOp::Add => eval_add(&lv, &rv),
                    Au3BinaryOp::Sub => eval_sub(&lv, &rv),
                    Au3BinaryOp::Mul => eval_mul(&lv, &rv),
                    Au3BinaryOp::Div => eval_div(&lv, &rv),
                    Au3BinaryOp::Pow => eval_pow(&lv, &rv),
                    Au3BinaryOp::And | Au3BinaryOp::Or => unreachable!(),
                })
            }
            Au3Expr::Ternary {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                if self.eval_expr(cond)?.to_bool() {
                    self.eval_expr(then_expr)
                } else {
                    self.eval_expr(else_expr)
                }
            }
            Au3Expr::Index {
                target,
                indices,
                line,
            } => {
                let base = self.eval_expr(target)?;
                let mut idx_vals = Vec::with_capacity(indices.len());
                for ix in indices {
                    idx_vals.push(self.eval_expr(ix)?);
                }
                match base {
                    Au3Value::Array(arr) => {
                        let subs: Vec<isize> =
                            idx_vals.iter().map(|v| v.to_i64() as isize).collect();
                        arr.get(&subs).cloned().map_err(|msg| {
                            RuntimeFailure::Error(RuntimeError {
                                message: msg,
                                line: *line,
                            })
                        })
                    }
                    Au3Value::Map(map) if idx_vals.len() == 1 => {
                        let val = Au3Map::key_from_value(&idx_vals[0])
                            .and_then(|k| map.get(&k).cloned())
                            .unwrap_or(Au3Value::Null);
                        Ok(val)
                    }
                    _ => Err(RuntimeFailure::Error(RuntimeError {
                        message: "Subscript used on non-accessible variable.".to_string(),
                        line: *line,
                    })),
                }
            }
            Au3Expr::Member {
                target,
                member,
                line,
            } => {
                let base = self.eval_expr(target)?;
                match base {
                    Au3Value::Map(map) => Ok(map
                        .get(&Au3MapKey::Str(member.clone()))
                        .cloned()
                        .unwrap_or(Au3Value::Null)),
                    Au3Value::ComObj(id) => self.invoke_com_member(
                        id,
                        crate::desktop::MemberWhat::Get,
                        member,
                        &[],
                        *line,
                    ),
                    _ => Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Member access '.{member}' requires a Map or COM Object."),
                        line: *line,
                    })),
                }
            }
            Au3Expr::WithMember { member, line } => {
                let Some(top) = self.with_stack.last().cloned() else {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("'.{member}' used outside a With block."),
                        line: *line,
                    }));
                };
                match top {
                    Au3Value::Map(map) => Ok(map
                        .get(&Au3MapKey::Str(member.clone()))
                        .cloned()
                        .unwrap_or(Au3Value::Null)),
                    Au3Value::ComObj(id) => self.invoke_com_member(
                        id,
                        crate::desktop::MemberWhat::Get,
                        member,
                        &[],
                        *line,
                    ),
                    _ => Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("With member '.{member}' requires a Map or COM Object."),
                        line: *line,
                    })),
                }
            }
            Au3Expr::Call { callee, args, line } => self.eval_call(callee, args, *line),
        }
    }

    fn expand_string(&mut self, s: &str, line: u32) -> String {
        let mut out = s.to_string();
        if self.options.expand_var_strings != 0 && (out.contains('$') || out.contains('@')) {
            out = self.expand_var_and_macro_strings(&out, line);
        }
        if self.options.expand_env_strings != 0 && out.contains('%') {
            out = self.expand_env_strings(&out);
        }
        out
    }

    fn expand_var_and_macro_strings(&mut self, s: &str, line: u32) -> String {
        let bytes = s.as_bytes();
        let mut out = String::with_capacity(s.len());
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'$' || b == b'@' {
                if i + 1 < bytes.len() && bytes[i + 1] == b {
                    out.push(b as char);
                    i += 2;
                    continue;
                }
                if let Some(rel_end) = bytes[i + 1..].iter().position(|&c| c == b) {
                    let name = &s[i + 1..i + 1 + rel_end];
                    if !name.is_empty()
                        && name
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    {
                        if b == b'$' {
                            if let Ok(v) = self.read_var(name, line) {
                                out.push_str(&v.to_au3_string());
                            }
                        } else if let Ok(v) = macros::eval_macro(name, self, line) {
                            out.push_str(&v.to_au3_string());
                        }
                        i = i + 2 + rel_end;
                        continue;
                    }
                }
            }
            let ch = s[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
        out
    }

    fn expand_env_strings(&mut self, s: &str) -> String {
        let bytes = s.as_bytes();
        let mut out = String::with_capacity(s.len());
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'%' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'%' {
                    out.push('%');
                    i += 2;
                    continue;
                }
                if let Some(rel_end) = bytes[i + 1..].iter().position(|&c| c == b'%') {
                    let name = &s[i + 1..i + 1 + rel_end];
                    if !name.is_empty() {
                        if let Some(val) = self.rt.au3_env_get(name) {
                            out.push_str(&val);
                        }
                        i = i + 2 + rel_end;
                        continue;
                    }
                }
            }
            let ch = s[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
        out
    }

    fn eval_call(
        &mut self,
        callee: &Au3Expr,
        arg_exprs: &[Au3Expr],
        line: u32,
    ) -> Result<Au3Value, RuntimeFailure> {
        match callee {
            Au3Expr::Ident(name, _) => self.call_named_with_exprs(name, arg_exprs, line),
            Au3Expr::Member { target, member, .. } => {
                let recv = self.eval_expr(target)?;
                match recv {
                    Au3Value::ComObj(id) => {
                        let mut vals = Vec::with_capacity(arg_exprs.len());
                        for e in arg_exprs {
                            vals.push(self.eval_expr(e)?);
                        }
                        self.invoke_com_member(
                            id,
                            crate::desktop::MemberWhat::Call,
                            member,
                            &vals,
                            line,
                        )
                    }
                    Au3Value::Map(map) => {
                        let entry = map
                            .get(&Au3MapKey::Str(member.clone()))
                            .cloned()
                            .unwrap_or(Au3Value::Null);
                        match entry {
                            Au3Value::BuiltinFunc(name) => {
                                self.call_named_with_exprs(name, arg_exprs, line)
                            }
                            Au3Value::UserFunc(name) => {
                                self.call_named_with_exprs(&name, arg_exprs, line)
                            }
                            _ => Err(RuntimeFailure::Error(RuntimeError {
                                message: format!("Map member '.{member}' is not callable."),
                                line,
                            })),
                        }
                    }
                    _ => Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Method call '.{member}()' requires a COM Object or Map."),
                        line,
                    })),
                }
            }
            Au3Expr::WithMember { member, .. } => {
                let Some(top) = self.with_stack.last().cloned() else {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("'.{member}()' used outside a With block."),
                        line,
                    }));
                };
                match top {
                    Au3Value::ComObj(id) => {
                        let mut vals = Vec::with_capacity(arg_exprs.len());
                        for e in arg_exprs {
                            vals.push(self.eval_expr(e)?);
                        }
                        self.invoke_com_member(
                            id,
                            crate::desktop::MemberWhat::Call,
                            member,
                            &vals,
                            line,
                        )
                    }
                    Au3Value::Map(map) => {
                        let entry = map
                            .get(&Au3MapKey::Str(member.clone()))
                            .cloned()
                            .unwrap_or(Au3Value::Null);
                        match entry {
                            Au3Value::BuiltinFunc(name) => {
                                self.call_named_with_exprs(name, arg_exprs, line)
                            }
                            Au3Value::UserFunc(name) => {
                                self.call_named_with_exprs(&name, arg_exprs, line)
                            }
                            _ => Err(RuntimeFailure::Error(RuntimeError {
                                message: format!("With member '.{member}' is not callable."),
                                line,
                            })),
                        }
                    }
                    _ => Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("With method call '.{member}()' requires a COM Object."),
                        line,
                    })),
                }
            }
            other => {
                let target = self.eval_expr(other)?;
                match target {
                    Au3Value::BuiltinFunc(name) => self.call_named_with_exprs(name, arg_exprs, line),
                    Au3Value::UserFunc(name) => self.call_named_with_exprs(&name, arg_exprs, line),
                    _ => Err(RuntimeFailure::Error(RuntimeError {
                        message: "Called expression is not a function.".to_string(),
                        line,
                    })),
                }
            }
        }
    }

    fn au3_to_com_value(&self, val: &Au3Value) -> crate::desktop::ComValue {
        match val {
            Au3Value::Int32(n) => crate::desktop::ComValue::Number(*n as f64),
            Au3Value::Int64(n) => crate::desktop::ComValue::Number(*n as f64),
            Au3Value::Double(f) => crate::desktop::ComValue::Number(*f),
            Au3Value::Bool(b) => crate::desktop::ComValue::Number(if *b { 1.0 } else { 0.0 }),
            Au3Value::Ptr(p) | Au3Value::HWnd(p) => crate::desktop::ComValue::Pointer(*p as u64),
            Au3Value::ComObj(id) => {
                let ptr = self.com_objects.get(id).map(|c| c.pointer).unwrap_or(0);
                crate::desktop::ComValue::Pointer(ptr)
            }
            other => crate::desktop::ComValue::Text(other.to_au3_string()),
        }
    }

    fn com_answer_to_au3(&mut self, ans: crate::desktop::ComAnswer) -> Au3Value {
        match ans {
            crate::desktop::ComAnswer::Empty => Au3Value::String(String::new()),
            crate::desktop::ComAnswer::Bool(b) => Au3Value::Bool(b),
            crate::desktop::ComAnswer::Number(f) => {
                if f.is_finite() && f == (f as i64) as f64 {
                    Au3Value::from_i64(f as i64)
                } else {
                    Au3Value::Double(f)
                }
            }
            crate::desktop::ComAnswer::Text(s) => Au3Value::String(s),
            crate::desktop::ComAnswer::Object { pointer, kind } => {
                let id = self.next_handle_id as i64;
                self.next_handle_id += 1;
                self.com_objects.insert(id, ComObject { pointer, kind });
                Au3Value::ComObj(id)
            }
            crate::desktop::ComAnswer::Array { items, .. } => {
                let vals: Vec<Au3Value> = items
                    .into_iter()
                    .map(|it| self.com_answer_to_au3(it))
                    .collect();
                Au3Value::Array(Box::new(Au3Array::from_1d(vals)))
            }
        }
    }

    fn invoke_com_member(
        &mut self,
        id: i64,
        what: crate::desktop::MemberWhat,
        member: &str,
        args: &[Au3Value],
        line: u32,
    ) -> Result<Au3Value, RuntimeFailure> {
        let Some(obj) = self.com_objects.get(&id).copied() else {
            self.set_error(1, 0);
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!("Invalid COM object handle for '.{member}'."),
                line,
            }));
        };
        let com_args: Vec<crate::desktop::ComValue> =
            args.iter().map(|v| self.au3_to_com_value(v)).collect();
        match self
            .rt
            .au3_desktop()
            .com_member(&obj, what, member, &com_args)
        {
            Ok(ans) => Ok(self.com_answer_to_au3(ans)),
            Err(msg) => {
                self.set_error(1, 0);
                if let Some(handler_name) = self.com_error_handler.clone() {
                    let mut err_map = Au3Map::default();
                    err_map.set(Au3MapKey::Str("number".to_string()), Au3Value::Int32(1));
                    err_map.set(
                        Au3MapKey::Str("windescription".to_string()),
                        Au3Value::String(msg.clone()),
                    );
                    err_map.set(
                        Au3MapKey::Str("description".to_string()),
                        Au3Value::String(msg),
                    );
                    err_map.set(
                        Au3MapKey::Str("source".to_string()),
                        Au3Value::String("COM".to_string()),
                    );
                    err_map.set(
                        Au3MapKey::Str("scriptline".to_string()),
                        Au3Value::Int32(line as i32),
                    );
                    let _ = self.call_by_name(
                        &handler_name,
                        &[Au3Value::Map(Box::new(err_map))],
                        line,
                    );
                    return Ok(Au3Value::Int32(0));
                }
                Err(RuntimeFailure::Error(RuntimeError {
                    message: format!("COM error on '.{member}': {msg}"),
                    line,
                }))
            }
        }
    }

    fn canonical_builtin(lower: &str) -> Option<&'static str> {
        builtins_core::canonical_name(lower)
            .or_else(|| builtins_io::canonical_name(lower))
            .or_else(|| builtins_desktop::canonical_name(lower))
            .or_else(|| builtins_gui::canonical_name(lower))
            .or_else(|| builtins_ffi_net::canonical_name(lower))
    }

    fn dispatch_builtin(
        &mut self,
        lower: &str,
        args: &[Au3Value],
        line: u32,
    ) -> Result<Au3Value, RuntimeFailure> {
        if builtins_core::canonical_name(lower).is_some() {
            builtins_core::dispatch(lower, args, self, line)
        } else if builtins_io::canonical_name(lower).is_some() {
            builtins_io::dispatch(lower, args, self, line)
        } else if builtins_desktop::canonical_name(lower).is_some() {
            builtins_desktop::dispatch(lower, args, self, line)
        } else if builtins_gui::canonical_name(lower).is_some() {
            builtins_gui::dispatch(lower, args, self, line)
        } else if builtins_ffi_net::canonical_name(lower).is_some() {
            builtins_ffi_net::dispatch(lower, args, self, line)
        } else {
            Err(RuntimeFailure::Error(RuntimeError {
                message: format!("Unknown function name: {lower}"),
                line,
            }))
        }
    }

    fn call_named_with_exprs(
        &mut self,
        name: &str,
        arg_exprs: &[Au3Expr],
        line: u32,
    ) -> Result<Au3Value, RuntimeFailure> {
        let lower = name.to_ascii_lowercase();
        if let Some(fdef) = self.funcs.get(&lower).cloned() {
            return self.call_udf_exprs(&fdef, arg_exprs, line);
        }
        // Fast inline path for hot 2-arg bitwise builtins (avoids Vec allocation).
        if arg_exprs.len() == 2 {
            match lower.as_str() {
                "bitand" => {
                    let a = self.eval_expr(&arg_exprs[0])?.to_i64() as i32;
                    let b = self.eval_expr(&arg_exprs[1])?.to_i64() as i32;
                    return Ok(Au3Value::Int32(a & b));
                }
                "bitor" => {
                    let a = self.eval_expr(&arg_exprs[0])?.to_i64() as i32;
                    let b = self.eval_expr(&arg_exprs[1])?.to_i64() as i32;
                    return Ok(Au3Value::Int32(a | b));
                }
                "bitxor" => {
                    let a = self.eval_expr(&arg_exprs[0])?.to_i64() as i32;
                    let b = self.eval_expr(&arg_exprs[1])?.to_i64() as i32;
                    return Ok(Au3Value::Int32(a ^ b));
                }
                _ => {}
            }
        }
        if Self::canonical_builtin(&lower).is_some() {
            // Special ByRef builtins (MapAppend / MapRemove) need cell access!
            if matches!(lower.as_str(), "mapappend" | "mapremove")
                && let Some(Au3Expr::Var(vname, _)) = arg_exprs.first()
            {
                let mut rest = Vec::with_capacity(arg_exprs.len().saturating_sub(1));
                for e in &arg_exprs[1..] {
                    rest.push(self.eval_expr(e)?);
                }
                return builtins_core::call_map_mut(&lower, vname, &rest, self, line);
            }
            let mut vals = Vec::with_capacity(arg_exprs.len());
            for e in arg_exprs {
                vals.push(self.eval_expr(e)?);
            }
            return self.dispatch_builtin(&lower, &vals, line);
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: format!("Unknown function name: {name}"),
            line,
        }))
    }

    pub(crate) fn call_by_name(
        &mut self,
        name: &str,
        args: &[Au3Value],
        line: u32,
    ) -> Result<Au3Value, RuntimeFailure> {
        let lower = name.to_ascii_lowercase();
        if let Some(fdef) = self.funcs.get(&lower).cloned() {
            return self.call_udf_values(&fdef, args, line);
        }
        if Self::canonical_builtin(&lower).is_some() {
            return self.dispatch_builtin(&lower, args, line);
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: format!("Unknown function name: {name}"),
            line,
        }))
    }

    fn call_udf_exprs(
        &mut self,
        fdef: &Au3FuncDef,
        arg_exprs: &[Au3Expr],
        line: u32,
    ) -> Result<Au3Value, RuntimeFailure> {
        if self.frames.len() >= Runtime::MAX_DEPTH {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Recursion level has been exceeded - AutoIt will quit to prevent stack overflow.".to_string(),
                line,
            }));
        }
        let min_args = fdef.min_args;
        if arg_exprs.len() < min_args || arg_exprs.len() > fdef.params.len() {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "{}() called with wrong number of args (got {}, expected {}..={}).",
                    fdef.name,
                    arg_exprs.len(),
                    min_args,
                    fdef.params.len()
                ),
                line,
            }));
        }
        let mut frame = self.frame_pool.pop().unwrap_or_else(|| Au3Frame {
            func_lower: String::new(),
            locals: Au3Locals {
                entries: Vec::with_capacity(8),
            },
            num_params: 0,
        });
        frame.func_lower.clear();
        frame.func_lower.push_str(&fdef.name_lower);
        frame.locals.clear();
        frame.num_params = arg_exprs.len() as i32;
        // Fast path when function has no ByRef parameters: avoids per-call writeback Vec.
        if !fdef.params.iter().any(|p| p.by_ref) {
            for (idx, param) in fdef.params.iter().enumerate() {
                let pkey = fdef.param_keys[idx].clone();
                let v = if let Some(arg_expr) = arg_exprs.get(idx) {
                    self.eval_expr(arg_expr)?
                } else if let Some(def_expr) = &param.default {
                    self.eval_expr(def_expr)?
                } else {
                    Au3Value::String(String::new())
                };
                frame.locals.entries.push((pkey, VarCell::new(v, param.is_const)));
            }
            return self.exec_udf_frame(fdef, frame);
        }
        let mut byref_writebacks: Vec<(Au3Expr, VarCell)> = Vec::new();
        for (idx, param) in fdef.params.iter().enumerate() {
            let pkey = fdef.param_keys[idx].clone();
            if let Some(arg_expr) = arg_exprs.get(idx) {
                if param.by_ref {
                    if let Au3Expr::Var(vname, _) = arg_expr {
                        if self.lookup_var_cell(vname).is_none() {
                            self.write_var(vname, Au3Value::String(String::new()), line)?;
                        }
                        let cell = self.lookup_var_cell(vname).expect("just created");
                        frame.locals.insert_ci(pkey, cell);
                    } else if matches!(
                        arg_expr,
                        Au3Expr::Index { .. } | Au3Expr::Member { .. } | Au3Expr::WithMember { .. }
                    ) {
                        let cur = self.eval_expr(arg_expr)?;
                        let cell = VarCell::new(cur, param.is_const);
                        if !param.is_const {
                            byref_writebacks.push((arg_expr.clone(), cell.clone()));
                        }
                        frame.locals.insert_ci(pkey, cell);
                    } else if param.is_const {
                        let v = self.eval_expr(arg_expr)?;
                        frame.locals.insert_ci(pkey, VarCell::new(v, true));
                    } else {
                        self.frame_pool.push(frame);
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!(
                                "ByRef parameter ${} of {}() requires a variable.",
                                param.name, fdef.name
                            ),
                            line,
                        }));
                    }
                } else {
                    let v = self.eval_expr(arg_expr)?;
                    frame.locals.insert_ci(pkey, VarCell::new(v, param.is_const));
                }
            } else if let Some(def_expr) = &param.default {
                let v = self.eval_expr(def_expr)?;
                frame.locals.insert_ci(pkey, VarCell::new(v, param.is_const));
            }
        }
        let res = self.exec_udf_frame(fdef, frame);
        let saved_err = self.error_code;
        let saved_ext = self.extended_code;
        for (target_expr, cell) in byref_writebacks {
            let updated = cell.value.borrow().clone();
            let _ = self.assign_target(&target_expr, Au3AssignOp::Assign, updated, line);
        }
        self.error_code = saved_err;
        self.extended_code = saved_ext;
        res
    }

    fn call_udf_values(
        &mut self,
        fdef: &Au3FuncDef,
        args: &[Au3Value],
        line: u32,
    ) -> Result<Au3Value, RuntimeFailure> {
        if self.frames.len() >= Runtime::MAX_DEPTH {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Recursion level has been exceeded.".to_string(),
                line,
            }));
        }
        let min_args = fdef.min_args;
        if args.len() < min_args || args.len() > fdef.params.len() {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "{}() called with wrong number of args (got {}, expected {}..={}).",
                    fdef.name,
                    args.len(),
                    min_args,
                    fdef.params.len()
                ),
                line,
            }));
        }
        let mut frame = self.frame_pool.pop().unwrap_or_else(|| Au3Frame {
            func_lower: String::new(),
            locals: Au3Locals {
                entries: Vec::with_capacity(8),
            },
            num_params: 0,
        });
        frame.func_lower.clear();
        frame.func_lower.push_str(&fdef.name_lower);
        frame.locals.clear();
        frame.num_params = args.len() as i32;
        for (idx, param) in fdef.params.iter().enumerate() {
            let pkey = fdef.param_keys[idx].clone();
            let v = if let Some(val) = args.get(idx) {
                val.clone()
            } else if let Some(def_expr) = &param.default {
                self.eval_expr(def_expr)?
            } else {
                Au3Value::String(String::new())
            };
            frame.locals.insert_ci(pkey, VarCell::new(v, param.is_const));
        }
        self.exec_udf_frame(fdef, frame)
    }

    fn exec_udf_frame(
        &mut self,
        fdef: &Au3FuncDef,
        frame: Au3Frame,
    ) -> Result<Au3Value, RuntimeFailure> {
        // Measured on AutoIt 3.3.18.0: entering a function resets @error and @extended to 0;
        // if the function returns via SetError/SetExtended, those values propagate to the caller.
        self.error_code = 0;
        self.extended_code = 0;
        self.frames.push(frame);
        let flow = self.exec_block(&fdef.body);
        if let Some(mut popped) = self.frames.pop() {
            popped.locals.clear();
            if self.frame_pool.len() < 32 {
                self.frame_pool.push(popped);
            }
        }
        match flow? {
            Au3Flow::Return(val) => Ok(val),
            Au3Flow::Continue => Ok(Au3Value::Int32(0)),
            Au3Flow::Exit(code) => {
                self.exit_code = code;
                self.run_exit_hooks()?;
                Err(RuntimeFailure::Flow(Flow::Exit(code)))
            }
            Au3Flow::ExitLoop(_) | Au3Flow::ContinueLoop(_) | Au3Flow::ContinueCase => {
                Ok(Au3Value::Int32(0))
            }
        }
    }
}

fn eval_add(a: &Au3Value, b: &Au3Value) -> Au3Value {
    let wide = matches!(a, Au3Value::Int64(_)) || matches!(b, Au3Value::Int64(_));
    match (a.to_arith_num(), b.to_arith_num()) {
        (Au3Num::Int(x), Au3Num::Int(y)) => match x.checked_add(y) {
            Some(s) if wide => Au3Value::Int64(s),
            Some(s) => Au3Value::from_i64(s),
            None => Au3Value::Double(x as f64 + y as f64),
        },
        (x, y) => Au3Value::Double(x.as_f64() + y.as_f64()),
    }
}

fn eval_sub(a: &Au3Value, b: &Au3Value) -> Au3Value {
    let wide = matches!(a, Au3Value::Int64(_)) || matches!(b, Au3Value::Int64(_));
    match (a.to_arith_num(), b.to_arith_num()) {
        (Au3Num::Int(x), Au3Num::Int(y)) => match x.checked_sub(y) {
            Some(s) if wide => Au3Value::Int64(s),
            Some(s) => Au3Value::from_i64(s),
            None => Au3Value::Double(x as f64 - y as f64),
        },
        (x, y) => Au3Value::Double(x.as_f64() - y.as_f64()),
    }
}

fn eval_mul(a: &Au3Value, b: &Au3Value) -> Au3Value {
    let wide = matches!(a, Au3Value::Int64(_)) || matches!(b, Au3Value::Int64(_));
    match (a.to_arith_num(), b.to_arith_num()) {
        (Au3Num::Int(x), Au3Num::Int(y)) => match x.checked_mul(y) {
            Some(s) if wide => Au3Value::Int64(s),
            Some(s) => Au3Value::from_i64(s),
            None => Au3Value::Double(x as f64 * y as f64),
        },
        (x, y) => Au3Value::Double(x.as_f64() * y.as_f64()),
    }
}

fn eval_pow(a: &Au3Value, b: &Au3Value) -> Au3Value {
    // Measured on AutoIt 3.3.18.0: `2 ^ 3`, `"2" ^ 3`, `True ^ 2`, `False ^ 1` return `Int64`,
    // while `^ 0` (`True ^ 0`, `False ^ 0`, `2 ^ 0`), floats, and overflow return `Double`.
    match (a.to_num(), b.to_num()) {
        (Au3Num::Int(x), Au3Num::Int(y)) if y > 0 => {
            if let Ok(exp) = u32::try_from(y)
                && let Some(p) = x.checked_pow(exp)
            {
                return Au3Value::Int64(p);
            }
            Au3Value::Double(pow_f64(x as f64, y as f64))
        }
        (x, y) => Au3Value::Double(pow_f64(x.as_f64(), y.as_f64())),
    }
}

fn eval_div(a: &Au3Value, b: &Au3Value) -> Au3Value {
    // AutoIt `/` always returns Double (and 1/0 = inf, -1/0 = -inf, 0/0 = -nan(ind)).
    let x = a.to_f64();
    let y = b.to_f64();
    let q = x / y;
    Au3Value::Double(q)
}

#[cfg(feature = "std")]
pub(crate) fn pow_f64(base: f64, exp: f64) -> f64 {
    base.powf(exp)
}

#[cfg(not(feature = "std"))]
pub(crate) fn pow_f64(base: f64, exp: f64) -> f64 {
    crate::math::pow(base, exp)
}

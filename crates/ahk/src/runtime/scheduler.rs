use super::*;

impl<'a> Runtime<'a> {
    /// Construct and throw an `Error` instance whose `.What` is `what` and `.Message` is `message`.
    pub(crate) fn command_exception(&mut self, what: &str, message: &str, line: u32) -> RuntimeError {
        if let Ok(object) =
            crate::classes::error::construct("error", &[Value::Text(message.into())], self, line)
        {
            if let Value::Object(cell) = &object {
                let mut cell = cell.borrow_mut();
                cell.put("what", Value::Text(what.into()));
                cell.put("extra", Value::Text("".into()));
            }
            self.throw_the_value(object);
        }
        RuntimeError {
            message: message.to_string(),
            line,
        }
    }

    pub(crate) fn the_hotif(&mut self) -> Option<String> {
        // The condition of the next hotkey is the one the script set last,
        // and it is the answer when the script set one and no hotkey took
        // it yet.
        if let Some(condition) = crate::hotkeys::the_condition_of_the_script(self) {
            return Some(crate::hotkeys::the_text_of_a_condition(&condition));
        }
        // The condition of a hotkey is the one that applies to it, and the
        // last one that has it is the condition of the script.
        let mut answer = None;
        for hotkey in self.hotkeys().iter() {
            if let Some(condition) = &hotkey.condition {
                answer = Some(crate::hotkeys::the_text_of_a_condition(condition));
            }
        }
        answer
    }
    /// The most statements one script may execute.
    ///
    /// The guard rail is for a script that runs away, not for a script
    /// that types: a thousand characters are a thousand statements, and a
    /// script that clears a field of a thousand characters is doing its
    /// job. The timeout is the other bound.
    ///
    /// Measured on the binary of v2.0.33: the v2 has no bound of
    /// statements -- a loop of two hundred thousand turns runs and
    /// answers the count of it. The guard rail of the tree was at twenty
    /// thousand, and it stopped the scripts that the v2 runs: the
    /// enumeration of the threads of the machine is twelve thousand turns
    /// of the machine, and the tree stopped it with "the script ran more
    /// than 20000 statements".
    ///
    /// The rail is at ten million: the table of the handles of the machine
    /// is five hundred and seventy six thousand handles, and the script
    /// that walks it needs a million and a half statements -- the tree is
    /// slower than the v2, and every statement of it is counted.
    pub const MAX_STEPS: usize = 10_000_000;
    /// The most steps the report keeps in its trace.
    ///
    /// A loop of a million turns does not put a million steps in the
    /// report: the trace is bounded, and the detail of a step is only
    /// formatted while the trace is still being kept. The count of the
    /// statements is kept apart, in `steps_taken`.
    pub const MAX_RECORDED_STEPS: usize = 4_000;
    /// The most patterns of the regexes that the runtime keeps.
    pub const MAX_CACHED_REGEXES: usize = 128;
    /// The most steps the report keeps in its list of the slow ones.
    pub const MAX_SLOW_STEPS: usize = 64;
    /// The most details of steps that are formatted.
    ///
    /// The detail of a step says what the statement did, and it is a text
    /// that the run builds: a loop of a million turns does not pay for a
    /// million of them. The step itself is always kept -- the line, the
    /// name and the time of it -- and the slow ones keep their detail
    /// whatever the budget is.
    pub const MAX_FORMATTED_DETAILS: usize = Self::MAX_RECORDED_STEPS;
    /// The most characters a detail of a step has.
    pub const MAX_DETAIL_CHARS: usize = 240;
    /// The time a step takes to be a slow one.
    ///
    /// The threshold is in milliseconds, and `AHK_SLOW_MS` says another
    /// one.
    pub const SLOW_STEP_MS: u64 = 100;
    /// The most links that the chain of the aliases may have.
    ///
    /// A parameter that is an alias of a variable of the caller is that
    /// variable, and the chain of them ends at the variable that the script
    /// named. A script of the v1 has a chain of three of them.
    pub const MAX_ALIAS_DEPTH: usize = 64;
    /// The most nested calls a script may make.
    ///
    /// The v2 has no depth counter: it stops when the stack of the thread
    /// runs out, and the message of it is "Function recursion limit
    /// exceeded." -- the words of the source of the v2.0.33
    /// (`source/AutoHotkey.cpp:346`). How many nested calls reach that
    /// point is a property of the build: measured, the
    /// binary of the v2.0.19 answers up to 1 365 and the binary of the
    /// v2.0.33 up to 1 148. The tree has a counter of its own, and it
    /// stops a little before them.
    pub const MAX_DEPTH: usize = 1000;
    /// How much stack a run may use, when the host does not say.
    ///
    /// The frames of the tree are heavier than the ones of v2: a debug
    /// build uses about 50 KB of stack per call and a release build about
    /// 5 KB, and a SIMD debug build on a small-stack host (macOS of
    /// sixty-four bits ARM) heavier still. The budget is generous so a
    /// shallow run never reaches it by accident; the depth counter above
    /// is what stops a recursion that never ends, and a host with a stack
    /// of its own names its own budget (`with_stack_budget`).
    pub const MAX_STACK: usize = 8 * 1024 * 1024;

    /// A runtime that drives `desktop` for at most `timeout`, measured by
    /// the system clock.
    #[cfg(feature = "std")]
    pub fn new(desktop: &'a mut dyn Desktop, timeout: Duration) -> Self {
        let initial_working_dir = desktop.initial_working_directory().ok();
        Self {
            string_capacities: BTreeMap::new(),
            heap_allocated_variables: BTreeSet::new(),
            the_objects_of_the_mcode: BTreeMap::new(),
            string_memory: RefCell::new(Vec::new()),
            string_buffers: RefCell::new(Vec::new()),
            variable_memory: RefCell::new(BTreeMap::new()),
            owned_memory: RefCell::new(BTreeMap::new()),
            builtin_values: RefCell::new(BTreeMap::new()),
            random_seed: 0,
            random_state: 0,
            v1_random: crate::v1::random::TheRandomOfTheV1::new(),
            hotkeys_are_not_watched: false,
            the_fault: None,
            the_button_of_the_last_msg_box: None,
            the_boxes_that_answered_themselves: Vec::new(),
            callbacks_running: 0,
            in_the_pump: false,
            a_hotkey_is_being_dispatched: false,
            critical: false,
            the_events_that_wait: Vec::new(),
            the_jump_the_pump_asked_for: None,
            hotif_condition: None,
            finally_labels: Vec::new(),
            suspended: false,
            paused: false,
            persistent: false,
            resident: false,
            no_budget: false,
            #[cfg(feature = "std")]
            #[cfg(feature = "std")]
            trace: the_trace_is_asked(),
            the_desktop_cannot_wait: false,
            com_quoted_args: Vec::new(),
            suspend_exempt: false,
            hotkey_is_exempt: Vec::new(),
            hotkey_was_enabled: Vec::new(),
            reload_requested: false,
            thrown_value: None,
            thread: None,
            desktop: desktop as *mut (dyn Desktop + 'a),
            _desktop: core::marker::PhantomData,
            clock: ClockSource::System(SystemClock::new()),
            dialect: crate::dialect::v2(),
            modules: Vec::new(),
            module_paths: BTreeMap::new(),
            module_line_files: BTreeMap::new(),
            module_class_files: BTreeMap::new(),
            module_sources: BTreeMap::new(),
            module_variables: BTreeMap::new(),
            line_files: Vec::new(),
            line_origins: Vec::new(),
            module_nodes: BTreeMap::new(),
            module_executed: BTreeSet::new(),
            module_aliases: BTreeMap::new(),
            exported_names: BTreeMap::new(),
            the_module_being_executed: None,
            module_objects: BTreeMap::new(),
            module_loader: None,
            back_compat_mode: false,
            disable_fast_loop: false,
            the_no_value_is_tolerated: false,
            last_call_was_blank_return: false,
            last_call_was_compat_unset: false,
            included_requirement_lines: BTreeSet::new(),
            no_env: false,
            warnings: Vec::new(),
            the_warning_of_the_unset_read: None,
            modes: crate::warnings::TheModes::the_defaults_of_the_v2(),
            auto_trim: true,
            integer_format: IntegerFormat::Decimal,
            integer_format_fast: true,
            float_format: FloatFormat::DEFAULT,
            float_format_fast: true,
            float_format_name: "0.6".to_string(),
            case_sense: CaseSense::Off,
            batch_lines: "10ms".to_string(),
            timeout,
            variables: BTreeMap::new(),
            unset_variable_names: BTreeSet::new(),
            the_blank_of_the_line: TheBlankOfTheLine::No,
            last_eval_was_v1_string: false,
            the_holes_of_the_arguments: Vec::new(),
            the_labels_that_run: Vec::new(),
            hotstring_end_chars: "-()[]{}:;'\"/\\,.?!\n \t".to_string(),
            hotstring_mouse_reset: true,
            #[cfg(feature = "std")]
            shared_globals: None,
            h_posted: RefCell::new(Default::default()),
            a_thread_of_the_ahk_h: false,
            #[cfg(feature = "std")]
            h_thread: None,
            the_threads_of_the_report: Vec::new(),
            guis: Vec::new(),
            menus: Vec::new(),
            pointers: Vec::new(),
            pointer_index: BTreeMap::new(),
            buffer_addresses: BTreeMap::new(),
            h_structs: RefCell::new(Default::default()),
            h_zips: RefCell::new(Default::default()),
            h_critical_sections: RefCell::new(Vec::new()),
            variable_buffers: RefCell::new(BTreeMap::new()),
            groups: Vec::new(),
            the_last_group_used: None,
            last_window: None,
            last_window_of_the_v1: None,
            last_error: 0,
            default_listview_of_the_v1: None,
            default_window_of_the_v1: String::new(),
            default_treeview_of_the_v1: None,
            default_statusbar_of_the_v1: None,
            menus_of_the_v1: Vec::new(),
            the_callback_of_a_menu_that_is_waiting: None,
            clipboard_watcher: None,
            message_handlers: BTreeMap::new(),
            message_handlers_of_a_window: BTreeMap::new(),
            default_of_an_object: None,
            default_of_an_array: None,
            default_of_a_map: None,
            case_sense_of_the_maps: None,
            target_window_error: true,
            target_control_error: true,
            use_std_lib: true,
            tried_resource_libs: BTreeSet::new(),
            macro_overlays: Vec::new(),
            macro_reads: Vec::new(),
            macro_reads_of_the_caller: Vec::new(),
            legacy_message_handlers: BTreeMap::new(),
            image_lists: Vec::new(),
            image_list_addresses: 0,
            icon_of_the_script: None,
            scratch_numbers: Vec::new(),
            gui_controls: Vec::new(),
            splash_of_the_script: None,
            menu_use_error_level: false,
            tray_menu: None,
            statics: BTreeMap::new(),
            statics_run: BTreeMap::new(),
            regexes: RefCell::new(Vec::new()),
            callout_extra: None,
            initial_working_dir,
            scopes: Vec::new(),
            scope_pool: Vec::new(),
            has_destructors: false,
            deleting_objects: Vec::new(),
            last_call_returned_value: false,
            v1_set_return: None,
            label_scopes: Vec::new(),
            script_labels_cache: RefCell::new(None),
            in_the_body_of_a_hotkey: false,
            declarations: Vec::new(),
            super_globals: BTreeSet::new(),
            the_name_is_built: false,
            the_action_of_the_line: "",
            the_refusal_of_a_native_name: false,
            current_classes: Vec::new(),
            frames: Vec::new(),
            loop_output_files: Vec::new(),
            the_short_names_of_the_files_are_refused: false,
            source: Vec::new(),
            script_path: None,
            is_compiled: false,
            script_args: Vec::new(),
            thread_frames: vec![ThreadFrame::default()],
            interrupt_last_ms: 0,
            interrupt_lines: 0,
            the_window_of_the_interruption_is_open: false,
            the_window_of_the_interruption_ms: 17,
            the_window_of_the_interruption_lines: 1000,
            current_line: None,
            current_a_index: None,
            numget_shadowed: false,
            an_alias_was_made: false,
            com_events_connected: false,
            timeout_check_due: false,
            slow_threshold: the_slow_threshold(),
            auto_execute_line: 0,
            functions: BTreeMap::new(),
            closures: 0,
            classes: BTreeMap::new(),
            class_values: RefCell::new(BTreeMap::new()),
            func_values: RefCell::new(BTreeMap::new()),
            initialised: RefCell::new(BTreeSet::new()),
            steps: Vec::new(),
            steps_head: 0,
            slow_steps: Vec::new(),
            details_formatted: 0,
            output: Vec::new(),
            console: String::new(),
            stderr_console: String::new(),
            notes: Vec::new(),
            started_ms: 0,
            steps_taken: 0,
            depth: 0,
            stack_base: Self::stack_here(),
            stack_budget: Self::MAX_STACK,
            timers: Vec::new(),
            active_timers: Vec::new(),
            posted_callbacks: Vec::new(),
            the_statements_of_the_script: Rc::new(Vec::new()),
            hotkeys: Vec::new(),
            exit_requested: None,
            exit_callbacks: Vec::new(),
            the_exit_reason_of_the_request: None,
            script_message_callbacks: Vec::new(),
            script_tasks: Vec::new(),
            next_script_task: 1,
            own_script_pid: 0,
            own_script_ticks: 0,
            error_callbacks: Vec::new(),
            try_active: 0,
            failure_hidden: false,
            error_callbacks_notified: false,
            the_error_stack: None,
            caught_value: None,
            #[cfg(feature = "std")]
            trace_recorder: None,
            #[cfg(feature = "std")]
            debugger: None,
        }
    }

    /// A runtime that drives `desktop` for at most `timeout`, measured by
    /// `clock`.
    ///
    /// This is the constructor for a target with no `std`: the clock is
    /// the platform's, and so is the pause the `Sleep` statement asks
    /// for.
    pub fn with_clock(
        desktop: &'a mut dyn Desktop,
        clock: &'a mut dyn Clock,
        timeout: Duration,
    ) -> Self {
        let started_ms = clock.now_ms();
        let initial_working_dir = desktop.initial_working_directory().ok();
        Self {
            guis: Vec::new(),
            menus: Vec::new(),
            pointers: Vec::new(),
            pointer_index: BTreeMap::new(),
            buffer_addresses: BTreeMap::new(),
            h_structs: RefCell::new(Default::default()),
            h_zips: RefCell::new(Default::default()),
            h_critical_sections: RefCell::new(Vec::new()),
            variable_buffers: RefCell::new(BTreeMap::new()),
            groups: Vec::new(),
            the_last_group_used: None,
            last_window: None,
            last_window_of_the_v1: None,
            last_error: 0,
            default_listview_of_the_v1: None,
            default_window_of_the_v1: String::new(),
            default_treeview_of_the_v1: None,
            default_statusbar_of_the_v1: None,
            menus_of_the_v1: Vec::new(),
            the_callback_of_a_menu_that_is_waiting: None,
            clipboard_watcher: None,
            message_handlers: BTreeMap::new(),
            message_handlers_of_a_window: BTreeMap::new(),
            default_of_an_object: None,
            default_of_an_array: None,
            default_of_a_map: None,
            case_sense_of_the_maps: None,
            target_window_error: true,
            target_control_error: true,
            use_std_lib: true,
            tried_resource_libs: BTreeSet::new(),
            macro_overlays: Vec::new(),
            macro_reads: Vec::new(),
            macro_reads_of_the_caller: Vec::new(),
            legacy_message_handlers: BTreeMap::new(),
            image_lists: Vec::new(),
            image_list_addresses: 0,
            icon_of_the_script: None,
            scratch_numbers: Vec::new(),
            gui_controls: Vec::new(),
            splash_of_the_script: None,
            menu_use_error_level: false,
            tray_menu: None,
            desktop: desktop as *mut (dyn Desktop + 'a),
            _desktop: core::marker::PhantomData,
            clock: ClockSource::Borrowed(clock),
            random_seed: 0,
            random_state: 0,
            v1_random: crate::v1::random::TheRandomOfTheV1::new(),
            dialect: crate::dialect::v2(),
            modules: Vec::new(),
            module_paths: BTreeMap::new(),
            module_line_files: BTreeMap::new(),
            module_class_files: BTreeMap::new(),
            module_sources: BTreeMap::new(),
            module_variables: BTreeMap::new(),
            line_files: Vec::new(),
            line_origins: Vec::new(),
            module_nodes: BTreeMap::new(),
            module_executed: BTreeSet::new(),
            module_aliases: BTreeMap::new(),
            exported_names: BTreeMap::new(),
            the_module_being_executed: None,
            module_objects: BTreeMap::new(),
            module_loader: None,
            back_compat_mode: false,
            disable_fast_loop: false,
            the_no_value_is_tolerated: false,
            last_call_was_blank_return: false,
            last_call_was_compat_unset: false,
            included_requirement_lines: BTreeSet::new(),
            no_env: false,
            warnings: Vec::new(),
            the_warning_of_the_unset_read: None,
            modes: crate::warnings::TheModes::the_defaults_of_the_v2(),
            auto_trim: true,
            integer_format: IntegerFormat::Decimal,
            integer_format_fast: true,
            float_format: FloatFormat::DEFAULT,
            float_format_fast: true,
            float_format_name: "0.6".to_string(),
            case_sense: CaseSense::Off,
            batch_lines: "10ms".to_string(),
            timeout,
            variables: BTreeMap::new(),
            unset_variable_names: BTreeSet::new(),
            the_blank_of_the_line: TheBlankOfTheLine::No,
            last_eval_was_v1_string: false,
            the_holes_of_the_arguments: Vec::new(),
            the_labels_that_run: Vec::new(),
            hotstring_end_chars: "-()[]{}:;'\"/\\,.?!\n \t".to_string(),
            hotstring_mouse_reset: true,
            #[cfg(feature = "std")]
            shared_globals: None,
            h_posted: RefCell::new(Default::default()),
            a_thread_of_the_ahk_h: false,
            #[cfg(feature = "std")]
            h_thread: None,
            the_threads_of_the_report: Vec::new(),
            statics: BTreeMap::new(),
            statics_run: BTreeMap::new(),
            regexes: RefCell::new(Vec::new()),
            callout_extra: None,
            initial_working_dir,
            string_capacities: BTreeMap::new(),
            heap_allocated_variables: BTreeSet::new(),
            the_objects_of_the_mcode: BTreeMap::new(),
            string_memory: RefCell::new(Vec::new()),
            string_buffers: RefCell::new(Vec::new()),
            variable_memory: RefCell::new(BTreeMap::new()),
            owned_memory: RefCell::new(BTreeMap::new()),
            builtin_values: RefCell::new(BTreeMap::new()),
            scopes: Vec::new(),
            scope_pool: Vec::new(),
            has_destructors: false,
            deleting_objects: Vec::new(),
            last_call_returned_value: false,
            v1_set_return: None,
            label_scopes: Vec::new(),
            script_labels_cache: RefCell::new(None),
            in_the_body_of_a_hotkey: false,
            declarations: Vec::new(),
            super_globals: BTreeSet::new(),
            the_name_is_built: false,
            the_action_of_the_line: "",
            the_refusal_of_a_native_name: false,
            current_classes: Vec::new(),
            frames: Vec::new(),
            loop_output_files: Vec::new(),
            the_short_names_of_the_files_are_refused: false,
            source: Vec::new(),
            script_path: None,
            is_compiled: false,
            script_args: Vec::new(),
            thread_frames: vec![ThreadFrame::default()],
            interrupt_last_ms: 0,
            interrupt_lines: 0,
            the_window_of_the_interruption_is_open: false,
            the_window_of_the_interruption_ms: 17,
            the_window_of_the_interruption_lines: 1000,
            current_line: None,
            current_a_index: None,
            numget_shadowed: false,
            an_alias_was_made: false,
            com_events_connected: false,
            timeout_check_due: false,
            slow_threshold: the_slow_threshold(),
            auto_execute_line: 0,
            functions: BTreeMap::new(),
            closures: 0,
            classes: BTreeMap::new(),
            class_values: RefCell::new(BTreeMap::new()),
            func_values: RefCell::new(BTreeMap::new()),
            initialised: RefCell::new(BTreeSet::new()),
            steps: Vec::new(),
            steps_head: 0,
            slow_steps: Vec::new(),
            details_formatted: 0,
            output: Vec::new(),
            console: String::new(),
            stderr_console: String::new(),
            notes: Vec::new(),
            started_ms,
            steps_taken: 0,
            depth: 0,
            stack_base: Self::stack_here(),
            stack_budget: Self::MAX_STACK,
            timers: Vec::new(),
            active_timers: Vec::new(),
            posted_callbacks: Vec::new(),
            the_statements_of_the_script: Rc::new(Vec::new()),
            hotkeys: Vec::new(),
            hotkeys_are_not_watched: false,
            the_fault: None,
            the_button_of_the_last_msg_box: None,
            the_boxes_that_answered_themselves: Vec::new(),
            callbacks_running: 0,
            in_the_pump: false,
            a_hotkey_is_being_dispatched: false,
            critical: false,
            the_events_that_wait: Vec::new(),
            the_jump_the_pump_asked_for: None,
            hotif_condition: None,
            finally_labels: Vec::new(),
            suspended: false,
            paused: false,
            persistent: false,
            resident: false,
            no_budget: false,
            #[cfg(feature = "std")]
            trace: the_trace_is_asked(),
            the_desktop_cannot_wait: false,
            com_quoted_args: Vec::new(),
            suspend_exempt: false,
            hotkey_is_exempt: Vec::new(),
            hotkey_was_enabled: Vec::new(),
            reload_requested: false,
            exit_requested: None,
            thrown_value: None,
            thread: None,
            exit_callbacks: Vec::new(),
            the_exit_reason_of_the_request: None,
            script_message_callbacks: Vec::new(),
            script_tasks: Vec::new(),
            next_script_task: 1,
            own_script_pid: 0,
            own_script_ticks: 0,
            error_callbacks: Vec::new(),
            try_active: 0,
            failure_hidden: false,
            error_callbacks_notified: false,
            the_error_stack: None,
            caught_value: None,
            #[cfg(feature = "std")]
            trace_recorder: None,
            #[cfg(feature = "std")]
            debugger: None,
        }
    }

    /// A runtime whose run may use `bytes` of stack.
    ///
    /// The host that gives the run a deep stack says so here, and the run
    /// stops before the stack is gone.
    pub fn with_stack_budget(mut self, bytes: usize) -> Self {
        self.stack_budget = bytes;
        self
    }

    /// A runtime that knows the source of the script.
    ///
    /// The stack of an error of v2 names the source of the line that
    /// failed, and the host that reads the script gives it here.
    pub fn with_source(mut self, source: &str) -> Self {
        self.source = source.lines().map(|line| line.to_string()).collect();
        self.included_requirement_lines = the_requirements_of_includes(source);
        self
    }

    /// A runtime that starts with the globals a worker was given.
    ///
    /// The worker takes a picture of the globals of the script when it is
    /// created, and it starts with them.
    pub fn with_globals(mut self, globals: Vec<(String, Value)>) -> Self {
        for (name, value) in globals {
            self.set_global(&name, value);
        }
        self
    }

    /// A runtime that shares its globals with the worker threads, live.
    #[cfg(feature = "std")]
    pub fn with_shared_globals(
        mut self,
        shared: crate::desktop::SharedGlobals,
    ) -> Self {
        enable_shared_cell_multithreading();
        self.shared_globals = Some(shared);
        self
    }

    /// The table of the shared globals, when the run shares them.
    #[cfg(feature = "std")]
    pub fn the_shared_globals(&self) -> Option<crate::desktop::SharedGlobals> {
        self.shared_globals.clone()
    }

    /// Start sharing the globals with the workers: the table is made once,
    /// filled with the globals the script has, and kept by the run.
    #[cfg(feature = "std")]
    pub fn share_the_globals(&mut self) -> crate::desktop::SharedGlobals {
        enable_shared_cell_multithreading();
        if let Some(shared) = &self.shared_globals {
            return shared.clone();
        }
        let shared: crate::desktop::SharedGlobals =
            std::sync::Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::new()));
        if let Ok(mut store) = shared.lock() {
            for (name, value) in &self.variables {
                // The value crosses as it is: the object is held behind the
                // reentrant lock, so the worker shares the same object. A
                // reference to a variable is not a value that crosses.
                if !matches!(value, Value::Reference(_) | Value::Unset) {
                    store.insert(name.clone(), value.clone());
                }
            }
        }
        self.shared_globals = Some(shared.clone());
        shared
    }

    /// Read a global out of the shared table, when it is there.
    pub(super) fn read_shared_global(&self, name: &str) -> Option<Value> {
        #[cfg(feature = "std")]
        {
            let shared = self.shared_globals.as_ref()?;
            let store = shared.lock().ok()?;
            store.get(name).cloned()
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = name;
            None
        }
    }

    /// Write a global into the shared table: the value crosses as it is,
    /// the object included, for the cell of the object is shared. A
    /// reference to a variable is not a value that crosses.
    pub(super) fn write_shared_global(&self, name: &str, value: &Value) {
        #[cfg(feature = "std")]
        {
            if let Some(shared) = &self.shared_globals
                && let Ok(mut store) = shared.lock() {
                    if matches!(value, Value::Reference(_) | Value::Unset) {
                        store.remove(name);
                    } else {
                        store.insert(name.to_string(), value.clone());
                    }
                }
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = (name, value);
        }
    }

    /// A runtime that knows the file of the script.
    ///
    /// The runner of the tree reads the script from the standard input, and
    /// a script that comes from there has no file: the names of it are the
    /// asterisk, the way v2 says of the script that is typed in the console.
    /// A host that runs a file gives the path here, and the `Edit` and the
    /// `Reload` of v2.0.33 have a file to work with.
    pub fn with_script_path(mut self, path: &str) -> Self {
        self.script_path = Some(path.to_string());
        self
    }

    /// Mark whether this runtime executes an embedded compiled script (`A_IsCompiled`).
    pub fn with_compiled(mut self, compiled: bool) -> Self {
        self.is_compiled = compiled;
        self
    }

    /// True when executing from a compiled executable (`A_IsCompiled`).
    pub fn is_compiled(&self) -> bool {
        self.is_compiled
    }

    /// Pass command-line arguments to the script (`A_Args`, and in v1 legacy
    /// `%0%`, `%1%`, ...).
    pub fn with_args(mut self, args: Vec<String>) -> Self {
        let items: Vec<Value> = args.iter().cloned().map(Value::text).collect();
        self.variables
            .insert("a_args".to_string(), crate::classes::array::of_items(items));
        self.script_args = args;
        self
    }

    /// Enable in-memory structured trace and profiler collection for this run.
    #[cfg(feature = "std")]
    pub fn with_structured_trace(mut self, capacity: usize) -> Self {
        self.trace_recorder = Some(crate::trace::TraceRecorder::new(capacity));
        self
    }

    /// Enable in-memory structured trace with explicit head/tail split and event filter.
    #[cfg(feature = "std")]
    pub fn with_structured_trace_options(
        mut self,
        capacity: usize,
        head_capacity: usize,
        filter: crate::trace::TraceFilter,
    ) -> Self {
        self.trace_recorder = Some(crate::trace::TraceRecorder::with_options(
            capacity,
            head_capacity,
            filter,
        ));
        self
    }

    /// Attach a native DBGp client (`--debug` / `/Debug`) to this run.
    #[cfg(feature = "std")]
    pub fn with_debugger(mut self, dbg: crate::debug::DbgpClient) -> Self {
        self.debugger = Some(dbg);
        self
    }

    #[cfg(feature = "std")]
    #[inline]
    pub(crate) fn has_structured_trace(&self) -> bool {
        self.trace_recorder.is_some()
    }

    #[cfg(feature = "std")]
    pub(super) fn trace_loc_for(&mut self, line: u32) -> (u32, u32) {
        let (fpath, orig_line) = self.resolve_source_location(line);
        let file_index = self
            .trace_recorder
            .as_mut()
            .map(|rec| rec.file_index_of(&fpath))
            .unwrap_or(0);
        (file_index, orig_line)
    }

    #[cfg(feature = "std")]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_win32_outcome(
        &mut self,
        line: u32,
        api: &str,
        args: &str,
        ret: &str,
        ok: bool,
        last_error: u32,
        duration_us: f64,
        error_msg: Option<&str>,
    ) {
        if self.trace_recorder.is_none() {
            return;
        }
        let depth = (self.frames.len() + 1) as u16;
        let (file_index, orig_line) = self.trace_loc_for(line);
        if let Some(rec) = self.trace_recorder.as_mut() {
            rec.record_win32_outcome(
                file_index,
                orig_line,
                depth,
                api,
                args,
                ret,
                ok,
                last_error,
                duration_us,
                error_msg,
            );
        }
    }

    #[cfg_attr(not(feature = "std"), allow(dead_code))]
    pub(crate) fn record_timer_event(&mut self, line: u32, action: &str, name: &str, period: i64) {
        #[cfg(feature = "std")]
        {
            if self.trace_recorder.is_none() {
                return;
            }
            let depth = (self.frames.len() + 1) as u16;
            let (file_index, orig_line) = self.trace_loc_for(line);
            if let Some(rec) = self.trace_recorder.as_mut() {
                rec.record_timer(file_index, orig_line, depth, action, name, period);
            }
        }
        #[cfg(not(feature = "std"))]
        let _ = (line, action, name, period);
    }

    pub(crate) fn record_gui_event(&mut self, line: u32, action: &str, name: &str, detail: &str) {
        #[cfg(feature = "std")]
        {
            if self.trace_recorder.is_none() {
                return;
            }
            let depth = (self.frames.len() + 1) as u16;
            let (file_index, orig_line) = self.trace_loc_for(line);
            if let Some(rec) = self.trace_recorder.as_mut() {
                rec.record_gui(file_index, orig_line, depth, action, name, detail);
            }
        }
        #[cfg(not(feature = "std"))]
        let _ = (line, action, name, detail);
    }

    #[cfg(feature = "std")]
    pub(super) fn current_trace_line(&self) -> u32 {
        self.frames
            .last()
            .map(|f| f.line)
            .unwrap_or(self.auto_execute_line)
    }

    /// The file of the script, when the host gave one.
    pub fn script_path(&self) -> Option<&str> {
        self.script_path.as_deref()
    }

    /// The source of the script, as the lines joined again.
    ///
    /// A worker thread parses the source again on its own side, so the
    /// source is given to it as a text.
    pub fn the_source(&self) -> String {
        self.source.join("
")
    }

    /// The name of the dialect of the run.
    pub fn the_dialect_name(&self) -> &'static str {
        self.dialect.the_name_to_parse_again()
    }

    /// The globals of the script as values that cross a thread.
    ///
    /// A worker takes a picture of the globals when it is created, so it
    /// starts with the values the script had. Only the numbers and the
    /// text cross: an object holds references that do not cross a thread.
    pub fn the_globals_as_thread_values(&self) -> Vec<(String, crate::desktop::ThreadValue)> {
        self.variables
            .iter()
            .filter_map(|(name, value)| {
                let crossed = match value {
                    Value::Int(_) | Value::Float(_) | Value::Text(_) | Value::List(_) => {
                        crate::desktop::ThreadValue::of_value(value)
                    }
                    Value::Object(object)
                        if object.borrow().class.eq_ignore_ascii_case("array") =>
                    {
                        crate::desktop::ThreadValue::of_value(value)
                    }
                    _ => return None,
                };
                Some((name.clone(), crossed))
            })
            .collect()
    }

    /// The state of the thread that runs.
    ///
    /// WHY the last frame: the official of the v2.0.33 has one frame per
    /// thread, and the state that the script reads is the state of the
    /// thread that reads it.
    pub fn the_thread_state(&self) -> ThreadState {
        self.thread_frames
            .last()
            .map(|frame| frame.state)
            .unwrap_or_default()
    }

    /// The state of the one thread of the run, to write in it.
    ///
    /// The state that is written is the state of the thread that runs: the
    /// `Thread` of the v2.0.33 writes the state of the thread that calls
    /// it, and not the state of the script.
    ///
    /// Whether the thread may be interrupted now.
    ///
    /// The `Thread, Interrupt` sets the milliseconds and the lines of the
    /// window of the interruption: the thread is interruptible when
    /// either of the two has passed. A window of zero in both is the
    /// thread that is interruptible at every statement, which is the
    /// default of the tree.
    ///
    /// The v1: the window is the window of the current thread, and this is
    /// the question that the path of the pump asks before it runs the
    /// timers and the hotkeys.
    ///
    /// The v2: the window is the window of the threads that start later,
    /// and this is the question that the path of the dispatch asks before
    /// it starts one of them.
    pub(crate) fn the_thread_is_interruptible(&self) -> bool {
        let state = self.the_thread_state();
        let ms = state.uninterruptible_ms;
        let lines = state.uninterruptible_lines;
        if ms <= 0 && lines <= 0 {
            return true;
        }
        let now = self.now_ms();
        let time_ok = ms > 0 && now.saturating_sub(self.interrupt_last_ms) >= ms as u64;
        let lines_ok = lines > 0 && self.interrupt_lines >= lines as u64;
        time_ok || lines_ok
    }

    /// Write the state of the thread that runs.
    pub fn set_the_thread_state(&mut self, state: ThreadState) {
        let last = self.thread_frames.len().saturating_sub(1);
        self.thread_frames[last].state = state;
    }

    /// A thread that starts: its frame is a frame of its own.
    ///
    /// WHY: the official of the v2.0.33 has one frame per thread, and the
    /// frame of the thread that starts is the state that it reads. The
    /// priority of the frame is the priority of the timer that started it:
    /// measured on the binary of the v2.0.33, the timer of priority
    /// twelve that a callback of priority fifteen creates does not run
    /// while the callback runs -- the priority of the thread that it would
    /// interrupt is the priority of the timer that started the callback.
    ///
    /// The criticality of the new frame is zero: a thread that starts is
    /// not critical, and the criticality of the thread that was interrupted
    /// comes back when it resumes.
    ///
    /// The depth of the calls is zero as well: the depth is the depth of
    /// the thread, and the official has no counter of the whole run -- it
    /// stops when the stack of the thread runs out. A timer callback that
    /// waits is a thread of its own, and the calls of it do not count in
    /// the depth of the thread that it interrupted.
    pub(crate) fn a_thread_starts(&mut self, priority: i64) {
        let mut state = self.the_thread_state();
        state.priority = priority;
        state.critical = 0;
        // The depth of the thread that is interrupted is the one that comes
        // back when the new thread ends.
        let interrupted = self.depth;
        self.thread_frames.push(ThreadFrame {
            state,
            depth: interrupted,
        });
        self.depth = 0;
    }

    /// A thread that ends: its frame goes away, and the state of the thread
    /// that was interrupted comes back.
    pub(crate) fn a_thread_ends(&mut self) {
        if self.thread_frames.len() > 1 {
            let frame = self.thread_frames.pop().expect("there is a frame");
            self.depth = frame.depth;
        }
    }

    /// The criticality of the thread: the number that `A_IsCritical` answers.
    ///
    /// Measured on the binary of v2.0.33 (the headless build): the number
    /// is zero when the thread is not critical, and the `Critical` of the
    /// v2 writes it: `Critical()` leaves sixteen there and `Critical(x)`
    /// leaves the number of `x`.
    pub fn the_critical_flag(&self) -> i64 {
        self.the_thread_state().critical
    }

    /// The criticality of the thread, to write in it, and the number that
    /// was there.
    ///
    /// Measured on the binary of v2.0.33 (the headless build): the
    /// `Critical` of the v2 answers the criticality that was there -- the
    /// zero before the first call, and the number of the call before the
    /// next one -- and writes the new one.
    pub(crate) fn set_the_critical_flag(&mut self, flag: i64) -> i64 {
        let last = self.thread_frames.len().saturating_sub(1);
        let previous = self.thread_frames[last].state.critical;
        self.thread_frames[last].state.critical = flag;
        previous
    }

    pub(crate) fn the_current_label(&self) -> &str {
        self.the_labels_that_run
            .last()
            .map(|label| label.name.as_str())
            .unwrap_or("")
    }

    /// Whether the thread of the run is critical.
    ///
    /// The v1: the `Critical, On` of the v1 sets the flag, and the thread
    /// that is critical is not interrupted -- the hotkeys, the timers and
    /// the handlers of the messages wait for it to end.
    ///
    /// The v2: the `Critical` of the v2 writes the criticality of the
    /// thread, and the thread that is critical is not interrupted either.
    /// Measured on the binary of v2.0.33 (the headless build): the timers
    /// do not run while the thread is critical, and the first tick of a
    /// timer of fifty milliseconds comes after the critical ends.
    pub(crate) fn the_thread_is_critical(&self) -> bool {
        self.critical || self.the_thread_state().critical != 0
    }

    /// A runtime that speaks the dialect of this name.
    ///
    /// The v2 is the dialect of the tree, and a runtime that does not ask
    /// for another one speaks it. The v1 is behind the gate of the
    /// `--dialect=v1` of the runner.
    /// Give the run the source of a module the runner found on disk.
    ///
    /// The language crate does no I/O: the runner reads the file and hands
    /// its source here. The source waits until the namespace of the module
    /// is bound to the script.
    pub fn with_module(mut self, name: &str, source: &str) -> Self {
        self.modules.push((name.to_string(), source.to_string()));
        self
    }

    /// Give the run the path of the file a preloaded module came from, so
    /// the `A_LineFile` of the statements of the module answers the file of
    /// the module (measured on v2.1-alpha.40: an `#Import`ed file answers
    /// its own path, and not the path of the script).
    pub fn with_module_file(mut self, name: &str, path: &str) -> Self {
        self.module_paths
            .insert(name.to_ascii_lowercase(), path.to_string());
        self
    }

    /// Give the run the loader of modules at run time.
    ///
    /// The `Module.Import` of the `ks` dialect asks it for the name and the
    /// source of a module file: the runner is the one that has a disk, and
    /// it resolves the name the way the `#Import` of the load does. A run
    /// without a loader refuses the import of a module it does not carry.
    pub fn with_module_loader(mut self, loader: ModuleLoader) -> Self {
        self.module_loader = Some(loader);
        self
    }

    pub fn with_dialect(mut self, dialect: &'static dyn crate::dialect::Dialect) -> Self {
        self.dialect = dialect;
        self.back_compat_mode = dialect.policy().runtime.the_v2_1_mode_is_carried;
        // The settings of the script begin with the defaults of the dialect
        // that the run speaks: the v1 and the v2 do not begin with the same
        // values. The defaults are written when the script runs, and not
        // when the runtime is made: the settings live in a static, and the
        // write of the defaults belongs to the turn of the script.
        self
    }

    /// Disable the fast-loop compiler so differential tests can compare
    /// fast-loop execution directly against the general AST interpreter.
    #[must_use]
    pub fn with_fast_loop_disabled(mut self, disabled: bool) -> Self {
        self.disable_fast_loop = disabled;
        self
    }

    /// Whether the fast-loop compiler is disabled on this runtime instance.
    pub fn is_fast_loop_disabled(&self) -> bool {
        self.disable_fast_loop
    }

    /// The dialect that the run speaks.
    pub fn dialect(&self) -> &'static dyn crate::dialect::Dialect {
        self.dialect
    }

    /// Whether the text of a legacy assignment is trimmed.
    ///
    /// Measured on the binary of v1.1.37.02: the `AutoTrim`
    /// of the v1 is On when the script begins, and the command turns it off.
    pub fn auto_trim(&self) -> bool {
        self.auto_trim
    }

    /// The trim of the legacy assignments of the v1, on or off.
    pub fn set_auto_trim(&mut self, on: bool) {
        self.auto_trim = on;
    }

    /// The number of the lines that the script runs at once.
    ///
    /// Measured on the binary of v1.1.37.02: the number is
    /// "10ms" when the script begins, and the `SetBatchLines` turns it into
    /// the number that was written.
    pub fn batch_lines(&self) -> &str {
        &self.batch_lines
    }

    /// The number of the lines that the script runs at once.
    pub fn set_batch_lines(&mut self, text: &str) {
        self.batch_lines = text.to_string();
    }

    /// The format of the integers, the way the dialect formats them.
    pub fn integer_format(&self) -> IntegerFormat {
        self.integer_format
    }

    /// The format of the floats, the way the dialect formats them.
    pub fn float_format(&self) -> FloatFormat {
        self.float_format
    }

    /// The name of the format of the floats, as the `A_FormatFloat` of the
    /// v1 says it.
    pub fn float_format_name(&self) -> &str {
        &self.float_format_name
    }

    pub fn set_integer_format(&mut self, format: IntegerFormat) {
        self.integer_format = format;
        self.integer_format_fast = false;
    }

    /// Set the v1 integer format and whether `IntegerFast` lazy formatting is active.
    pub fn set_integer_format_mode(&mut self, format: IntegerFormat, fast: bool) {
        self.integer_format = format;
        self.integer_format_fast = fast;
    }

    /// The format of the floats, the way the dialect formats them, and the
    /// name of the format that the `A_FormatFloat` says.
    pub fn set_float_format(&mut self, format: FloatFormat, name: &str) {
        self.set_float_format_mode(format, name, false);
    }

    /// Set the v1 float format and whether `FloatFast` lazy formatting is active.
    /// When leaving `FloatFast` for slow `SetFormat, Float, ...`, materialize any
    /// cached binary floats using the prior active format (measured on v1.1.37.02).
    pub fn set_float_format_mode(&mut self, format: FloatFormat, name: &str, fast: bool) {
        if self.float_format_fast && !fast {
            let prev = self.float_format;
            self.materialize_cached_floats(prev);
        }
        self.float_format = format;
        self.float_format_fast = fast;
        self.float_format_name = name.to_string();
    }

    fn materialize_cached_floats(&mut self, format: FloatFormat) {
        for value in self.variables.values_mut() {
            if let Value::Float(number) = *value {
                *value = Value::Text(format.the_text_of(number).into());
            }
        }
        for scope in &self.scopes {
            let mut table = scope.borrow_mut();
            for (_, value) in &mut table.entries {
                if let Value::Float(number) = *value {
                    *value = Value::Text(format.the_text_of(number).into());
                }
            }
        }
        for table in self.statics.values_mut() {
            for value in table.values_mut() {
                if let Value::Float(number) = *value {
                    *value = Value::Text(format.the_text_of(number).into());
                }
            }
        }
    }

    /// The sense of the case, the way the dialect compares the letters.
    ///
    /// Measured on the binary of v1.1.37.02: the sense is Off
    /// when the script begins, and the `StringCaseSense` turns it into On or
    /// into Locale.
    pub fn case_sense(&self) -> CaseSense {
        self.case_sense
    }

    /// The write of the last error of the run, the way the v1 keeps it.
    ///
    /// Measured on the binary of v1.1.37.02: the `ErrorLevel`
    /// of the v1 is the built-in global variable of the script (accessible inside
    /// functions without `global`), and a command that fails writes it --
    /// `StringGetPos` writes zero when it finds the text and one when it does
    /// not, and `StringReplace` writes the number of the replacements when the
    /// parameter says "useerrorlevel" and zero when it does not.
    pub(crate) fn set_the_error_level(&mut self, value: Value) {
        if !self.dialect.is_the_v1() {
            return;
        }
        // Measured on the binary of v1.1.37.02: the command that writes a
        // number in the `ErrorLevel` -- the code of `RunWait`, the `pid`
        // of `Process`, the count of `StringReplace` -- keeps the text of
        // the format of that moment: `RunWait, ...` under `SetFormat,
        // Integer, H` leaves `0x3`. The flags of the commands are the
        // literal texts "0", "1" and "2", and they do not follow the
        // format.
        let value = self.the_value_kept_by_a_variable(value);
        #[cfg(feature = "std")]
        if self.trace_recorder.is_some() {
            let text = value.to_text();
            if !text.is_empty() && text != "0" {
                let line = self.current_trace_line();
                let depth = (self.frames.len() + 1) as u16;
                let (file_index, orig_line) = self.trace_loc_for(line);
                if let Some(rec) = self.trace_recorder.as_mut() {
                    rec.record_error_level(file_index, orig_line, depth, &text);
                }
            }
        }
        self.variables.insert(the_key_of("ErrorLevel"), value);
    }

    /// Read the script's global `ErrorLevel` in `v1` (defaults to `"0"`).
    pub(crate) fn the_error_level(&self) -> Value {
        self.variables
            .get(&the_key_of("ErrorLevel"))
            .cloned()
            .unwrap_or_else(|| Value::Text("0".into()))
    }

    /// Write the script's global `ErrorLevel` in `v1`, supporting compound ops.
    pub(crate) fn write_the_error_level(
        &mut self,
        op: AssignOp,
        value: Value,
        line: u32,
    ) -> Result<Value, RuntimeError> {
        if matches!(op, AssignOp::Set) {
            self.set_the_error_level(value);
            return Ok(self.the_error_level());
        }
        let current = Some(self.the_error_level());
        let stored = self
            .apply_assign(op, "ErrorLevel", current, value, line)
            .map_err(|failure| match failure {
                RuntimeFailure::Error(error) | RuntimeFailure::Detailed(error, _) => error,
                _ => RuntimeError {
                    message: "failed to assign ErrorLevel".to_string(),
                    line,
                },
            })?;
        self.set_the_error_level(stored);
        Ok(self.the_error_level())
    }

    /// Insert one `(key, value)` pair into a `v1` `Object(...)` following `v1.1.37.02` rules:
    /// unquoted integer keys remain distinct from quoted `"1"` keys, string keys are
    /// case-insensitive, and `"base"` with an object value sets the object's base.
    pub(crate) fn insert_v1_object_pair(
        &mut self,
        object: &Value,
        key: &Value,
        key_is_quoted: bool,
        value: Value,
        line: u32,
    ) -> Result<(), RuntimeError> {
        let Value::Object(cell) = object else {
            return Ok(());
        };
        let effective_int = if key_is_quoted {
            None
        } else {
            match key {
                Value::Int(n) => Some(*n),
                Value::Text(t) => {
                    let trimmed = t.trim();
                    if !trimmed.is_empty()
                        && !trimmed.contains('.')
                        && !trimmed.contains('e')
                        && !trimmed.contains('E')
                    {
                        if let Some(Value::Int(n)) = crate::v1::the_number_of_a_text(
                            &crate::v1::the_text_of_the_number_that_fits(trimmed),
                        ) {
                            Some(n)
                        } else {
                            trimmed.parse::<i64>().ok()
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            }
        };
        if let Some(n) = effective_int
            && self.dialect.the_item_of_an_object_is_its_property()
        {
            let field = format!("\u{2}int:{n}");
            let note = {
                let borrowed = cell.borrow();
                self.dialect.is_the_v1()
                    && borrowed.class.is_empty()
                    && !borrowed.properties.contains_key(&field)
            };
            if note {
                let count = the_count_of_the_v1_fields(&cell.borrow());
                note_the_insert_of_a_v1_field(cell, count);
            }
            cell.borrow_mut().properties.insert(
                field,
                Property {
                    name: n.to_string(),
                    value,
                    enumerable: true,
                    sequence: THE_WRITES.fetch_add(1, core::sync::atomic::Ordering::Relaxed),
                },
            );
            return Ok(());
        }
        let name = key.to_text();
        if name.eq_ignore_ascii_case("base") && matches!(value, Value::Object(_)) {
            self.set_base_of(object, value, line)?;
            return Ok(());
        }
        if name.eq_ignore_ascii_case("__delete") {
            self.has_destructors = true;
        }
        let note = {
            let borrowed = cell.borrow();
            self.dialect.is_the_v1()
                && borrowed.class.is_empty()
                && !borrowed.properties.contains_key(&name.to_lowercase())
        };
        if note {
            let count = the_count_of_the_v1_fields(&cell.borrow());
            note_the_insert_of_a_v1_field(cell, count);
        }
        put(&mut cell.borrow_mut().properties, &name, value);
        Ok(())
    }

    /// Whether the statement that runs is inside a `try`.
    ///
    /// The fork tells the two cases apart in the commands that answer an
    /// error with `ErrorLevel` instead of throwing
    /// (`Script::SetErrorLevelOrThrowStr`, `source/script.cpp:18761-18767`):
    /// outside a `try` it writes `ErrorLevel`, inside one it throws.
    pub(crate) fn in_a_try_block(&self) -> bool {
        self.try_active > 0
    }

    /// The built-in variables of the event of the window of the script, and
    /// the value that each one of them had before the event.
    ///
    /// The v1 gives them to the thread that the event launches, and the
    /// thread gives them back when it ends.
    ///
    /// Measured on the binary of v1.1.37.02: a script that reads
    /// `A_GuiWidth` after the window of the script was resized reads the
    /// value that was there before the event, and the `ErrorLevel` of the
    /// script is the one that the script wrote.
    pub(super) fn the_built_ins_of_the_event_are_saved(
        &self,
    ) -> Vec<(&'static str, Option<Value>)> {
        const THE_NAMES: &[&str] = &[
            "A_GuiWidth",
            "A_GuiHeight",
            "A_Gui",
            "A_GuiControl",
            "A_GuiEvent",
            "A_GuiControlEvent",
            "A_GuiX",
            "A_GuiY",
            "A_ThisMenu",
            "A_ThisMenuItem",
            "A_ThisMenuItemPos",
            "A_EventInfo",
            "ErrorLevel",
        ];
        THE_NAMES
            .iter()
            .map(|name| (*name, self.variables.get(&the_key_of(name)).cloned()))
            .collect()
    }

    /// Give the built-in variables of the event back to the script.
    pub(super) fn the_built_ins_of_the_event_are_given_back(
        &mut self,
        saved: Vec<(&'static str, Option<Value>)>,
    ) {
        for (name, value) in saved {
            match value {
                Some(value) => self.set_global(name, value),
                None => {
                    let key = the_key_of(name);
                    self.write_shared_global(&key, &Value::Unset);
                    self.variables.remove(&key);
                }
            }
        }
    }

    /// The sense of the case of the run.
    pub fn set_case_sense(&mut self, sense: CaseSense) {
        self.case_sense = sense;
    }

    /// Whether an object has no text in the dialect that runs.
    ///
    /// Measured on the binary of v1.1.37.02: the text of an
    /// object of the v1 is the empty text.
    pub(crate) fn an_object_has_no_text(&self) -> bool {
        self.dialect.an_object_has_no_text()
    }

    /// The text of a value, in the format of the dialect.
    ///
    /// Measured on the binary of v1.1.37.02: the numbers of
    /// the v1 are formatted by the `SetFormat`: the float is rounded to the
    /// decimals of the format, and the whole number is in the base of the
    /// format. The v2 writes the numbers the way they are.
    pub fn the_text_of(&self, value: &Value) -> String {
        // Measured on the binary of v1.1.37.02: the text of an
        // object of the v1 is the empty text -- `Object()` is a blank text,
        // and `Object() . "a"` is "a".
        if self.dialect.an_object_has_no_text()
            && let Value::Object(_) = value {
                return String::new();
            }
        if !self.dialect.formats_the_numbers() {
            return value.to_text();
        }
        match value {
            Value::Int(number) => self.integer_format.the_text_of(*number),
            Value::Float(number) => self.float_format.the_text_of(*number),
            other => other.to_text(),
        }
    }

    /// The value that a variable keeps when the dialect formats the
    /// numbers.
    ///
    /// Measured on the binary of v1.1.37.02: a number becomes its text
    /// at the moment it goes into a variable, with the `SetFormat` that
    /// is active then -- `SetFormat, Integer, H` and `x := 255 + 0` keep
    /// `x` at "0xFF" after the format is back to "D", and `x := 2 + 3`
    /// with "D" keeps "5" after the format turns to "H" -- and a later
    /// `SetFormat` does not touch the text that the variable holds. The
    /// v2 keeps the number itself.
    pub(super) fn the_value_kept_by_a_variable(&self, value: Value) -> Value {
        if !self.dialect.formats_the_numbers() {
            return value;
        }
        match value {
            Value::Int(number) if self.integer_format_fast => Value::Int(number),
            Value::Int(number) => Value::Text(self.integer_format.the_text_of(number).into()),
            Value::Float(number) if self.float_format_fast => Value::Float(number),
            Value::Float(number) => Value::Text(self.float_format.the_text_of(number).into()),
            other => other,
        }
    }

    /// The built-in of this name, in the dialect that runs.
    ///
    /// The name is matched the way AutoHotkey matches it: without regard
    /// to the case.
    pub(crate) fn builtin(&self, name: &str) -> Option<&'static crate::builtins::Builtin> {
        let wanted = name.to_lowercase();
        crate::builtins::the_builtin_in_the_dialect(self.dialect, &wanted)
    }

    /// Reinitialize the random number generator with the seed the script
    /// named, the way RandomSeed does.
    pub(crate) fn seed_the_random(&mut self, seed: i64) {
        self.random_seed = seed as u64;
        self.random_state = ((seed as u32) ^ 0x9E37_79B9) | 1;
    }

    /// Next pseudorandom 32-bit unsigned integer for `Random()` and `Sort(..., "Random")`.
    pub(crate) fn next_random_u32(&mut self) -> u32 {
        let mut state = self.random_state;
        if state == 0 {
            state = ((self.now_ms() ^ self.random_seed) as u32) ^ 0x9E37_79B9 | 1;
        }
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        self.random_state = state;
        state
    }

    /// Next pseudorandom `f64` in `[0.0, 1.0)`.
    pub(crate) fn next_random_unit(&mut self) -> f64 {
        self.next_random_u32() as f64 / (u32::MAX as f64 + 1.0)
    }

    /// Seed the generator of the v1 with the seed its `Random` command
    /// gives to `init_genrand`.
    pub(crate) fn seed_the_random_of_the_v1(&mut self, seed: u32) {
        self.v1_random.seed(seed);
    }

    /// Next 31-bit number of the generator of the v1 (`genrand_int31`).
    pub(crate) fn next_random_int31_of_the_v1(&mut self) -> u32 {
        let now = self.now_ms() as u32;
        self.v1_random.int31(|| now)
    }

    /// Next 32-bit number of the generator of the v1 (`genrand_int32`).
    pub(crate) fn next_random_int32_of_the_v1(&mut self) -> u32 {
        let now = self.now_ms() as u32;
        self.v1_random.int32(|| now)
    }

    /// Next number on `[0, 1]` of the generator of the v1 (`genrand_real1`).
    pub(crate) fn next_random_real1_of_the_v1(&mut self) -> f64 {
        let now = self.now_ms() as u32;
        self.v1_random.real1(|| now)
    }

    /// The built-in of this name and of this kind, in the dialect that runs.
    ///
    /// Measured on the binary of v1.1.37.02: the `GetKeyState`
    /// of the v1 is a command and a function, and the call of an expression
    /// is the function: it takes one parameter and it answers the state of
    /// the key. The name that the dialect carries once is the row of it,
    /// whatever the kind is.
    pub(crate) fn the_builtin_of_the_kind(
        &self,
        name: &str,
        kind: crate::builtins::BuiltinKind,
    ) -> Option<&'static crate::builtins::Builtin> {
        let builtins = self.dialect.builtins();
        // The row of the v2.1 is asked first for `Type`: the v2 keeps the
        // arity of the binary, and the v2.1 allows the omission.
        if name.eq_ignore_ascii_case("type")
            && self.dialect.policy().runtime.a_type_may_be_called_without_a_parameter
            && let Some(found) = self.dialect.the_builtin_of_the_extension("type") {
                return Some(found);
            }
        if (self.dialect.policy().parser.the_struct_keyword_is_known || self.dialect.is_keysharp())
            && matches!(
                name.to_lowercase().as_str(),
                "imagesearch"
                    | "pixelsearch"
                    | "filecreateshortcut"
                    | "trayseticon"
                    | "controlgetpos"
                    | "controlmove"
                    | "listviewgetcontent"
                    | "menuselect"
                    | "mouseclickdrag"
            )
            && let Some(found) = self.dialect.the_builtin_of_the_extension(&name.to_lowercase()) {
                return Some(found);
            }
        // The v2.1 row of `HotIf` carries optional 0..1 args.
        if name.eq_ignore_ascii_case("hotif")
            && self.dialect.policy().parser.the_struct_keyword_is_known
            && let Some(found) = self.dialect.the_builtin_of_the_extension("hotif")
        {
            return Some(found);
        }
        // The v2.1 row of `Edit` carries the optional file name; the row of
        // the v2 takes none.
        if name.eq_ignore_ascii_case("edit") && self.dialect.policy().parser.the_struct_keyword_is_known
            && let Some(found) = self.dialect.the_builtin_of_the_extension(&name.to_lowercase()) {
                return Some(found);
            }
        // The v2.1 may pass a callback as the replacement of a
        // `RegExReplace`; its row keeps the arity of the v2.
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && name.eq_ignore_ascii_case("regexreplace")
            && let Some(found) = self.dialect.the_builtin_of_the_extension("regexreplace") {
                return Some(found);
            }
        // The v2.1 may pass an array of types as the third argument of
        // `CallbackCreate`; its row keeps the arity of the v2.
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && name.eq_ignore_ascii_case("callbackcreate")
            && let Some(found) = self.dialect.the_builtin_of_the_extension("callbackcreate") {
                return Some(found);
            }
        #[cfg(feature = "std")]
        {
            if let Some(found) = lookup_builtin_fast(builtins, name, Some(kind)) {
                return Some(found);
            }
            let wanted = the_borrowed_key(name);
            self.dialect.the_builtin_of_the_extension(&wanted)
        }
        #[cfg(not(feature = "std"))]
        {
            let mut fallback: Option<&'static crate::builtins::Builtin> = None;
            for builtin in builtins {
                if builtin.name.eq_ignore_ascii_case(name) {
                    if builtin.kind == kind {
                        return Some(builtin);
                    }
                    if fallback.is_none() {
                        fallback = Some(builtin);
                    }
                }
            }
            if fallback.is_some() {
                return fallback;
            }
            let wanted = the_borrowed_key(name);
            self.dialect.the_builtin_of_the_extension(&wanted)
        }
    }

    /// The milliseconds since the run started.
    pub(crate) fn elapsed_ms(&self) -> u64 {
        self.clock.now_ms().saturating_sub(self.started_ms)
    }

    /// The milliseconds the run has left before the timeout of the script.
    ///
    /// The timeout is checked between the statements, and a built-in that
    /// waits inside one does not pass through that check.
    pub(crate) fn remaining_ms(&self) -> u64 {
        // A run with no budget has all the time there is: the daemon of
        // the runner stops when the script asks to stop.
        if self.no_budget {
            return u64::MAX;
        }
        let limit = self.timeout.as_millis() as u64;
        limit.saturating_sub(self.elapsed_ms())
    }

    /// The budget of the run is over: the script has run for longer than
    /// the time it was given.
    ///
    /// The check of the budget happens between the statements. A turn of a
    /// loop whose body has no statement in it never goes through that
    /// check, and the turn asks for itself.
    pub(crate) fn the_budget_is_over(&self) -> bool {
        !self.no_budget && self.elapsed_ms() >= self.timeout.as_millis() as u64
    }

    /// The hotkeys of the v1 are registered when the script loads.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// hotkey that is written in the body of another one is registered too,
    /// and the registration of it does not wait for the code that comes
    /// before it.
    pub(super) fn register_the_hotkeys_of_the_v1(&mut self, statements: &[Node]) -> Result<(), RuntimeError> {
        // The condition of the hotkeys is the one of the `#If` that comes
        // before them: the directives and the hotkeys are read in the order
        // of the script, the way the v1 reads them when it loads.
        let mut condition = self.hotif_condition.clone();
        for statement in statements {
            match statement {
                Node::Directive {
                    name,
                    argument,
                    line,
                } if name == "if" || name == "ifwinactive" => {
                    condition = the_condition_of_a_v1_if(name, argument, self.dialect).map_err(|_| {
                        RuntimeError {
                            message: "The condition of the #If is not one valid expression.".to_string(),
                            line: *line,
                        }
                    })?;
                }
                Node::LegacyCall {
                    name,
                    parameters,
                    line,
                } if name == "hotstring" => {
                    if let Some(crate::ast::LegacyParameter::Text(raw)) = parameters.first() {
                        crate::hotkeys::register_the_hotstring_of_a_definition(
                            self,
                            raw,
                            // The v1 has no block of code in a hotstring: its
                            // action is the text after the two colons, or
                            // the label that follows the line.
                            Vec::new(),
                            *line,
                            condition.clone(),
                        )
                        .map_err(|failure| match failure {
                            RuntimeFailure::Error(error) => error,
                            RuntimeFailure::Detailed(error, _) => error,
                            RuntimeFailure::Fatal(error) => error,
                            _ => RuntimeError {
                                message: "the hotstring could not be registered.".to_string(),
                                line: *line,
                            },
                        })?;
                    }
                }
                Node::HotkeyDefinition {
                    name, body, line, ..
                } => {
                    crate::hotkeys::register_the_hotkey_of_the_v1(
                        self,
                        name,
                        body.clone(),
                        *line,
                        condition.clone(),
                    )
                    .map_err(|failure| match failure {
                        RuntimeFailure::Error(error) => error,
                        RuntimeFailure::Detailed(error, _) => error,
                        RuntimeFailure::Fatal(error) => error,
                        _ => RuntimeError {
                            message: "the hotkey could not be registered.".to_string(),
                            line: *line,
                        },
                    })?;
                    self.hotkey_is_exempt.push(false);
                    self.hotkey_was_enabled.push(true);
                    self.register_the_hotkeys_of_the_v1(body)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The hotkeys of the v2 that the script writes in its own lines.
    ///
    /// Measured on the binary of v2.0.19: the hotkey of the v2
    /// is registered when the script loads, the way the one of the v1 is, and
    /// the desktop that cannot watch the keyboard does not make the script
    /// fail -- it says so in a note and the script runs, because v2 has no
    /// failure of the load for a hotkey.
    pub(super) fn register_the_hotkeys_of_the_v2(&mut self, statements: &[Node]) -> Result<(), RuntimeError> {
        for statement in statements {
            if let Node::HotkeyDefinition {
                name, body, line, ..
            } = statement
            {
                if crate::hotkeys::parse_hotstring_definition(name).is_some() {
                    crate::hotkeys::register_the_hotstring_of_a_definition(
                        self,
                        name,
                        body.clone(),
                        *line,
                        self.hotif_condition.clone(),
                    )
                    .map_err(|failure| match failure {
                        RuntimeFailure::Error(error) => error,
                        RuntimeFailure::Detailed(error, _) => error,
                        RuntimeFailure::Fatal(error) => error,
                        _ => RuntimeError {
                            message: "the hotstring could not be registered.".to_string(),
                            line: *line,
                        },
                    })?;
                    continue;
                }
                crate::hotkeys::register_the_hotkey_of_the_v2(
                    self,
                    name,
                    body.clone(),
                    *line,
                    self.hotif_condition.clone(),
                )
                .map_err(|failure| match failure {
                    RuntimeFailure::Error(error) => error,
                    RuntimeFailure::Detailed(error, _) => error,
                    RuntimeFailure::Fatal(error) => error,
                    _ => RuntimeError {
                        message: "the hotkey could not be registered.".to_string(),
                        line: *line,
                    },
                })?;
                // The exemption of `#SuspendExempt` is the one of the
                // directive that came before the definition in the source,
                // which is why the directives are walked here as well: the
                // table is built at the load, and the directive is applied by
                // that walk and by the run both.
                // A hotkey keeps the script alive after its statements end,
                // the way the original AutoHotkey does.
                self.the_script_asked_to_stay(true);
                self.hotkey_is_exempt.push(self.suspend_exempt);
                self.hotkey_was_enabled.push(true);
                self.register_the_hotkeys_of_the_v2(body)?;
                continue;
            }
            if let Node::Directive {
                name,
                argument,
                line,
                ..
            } = statement
            {
                if name.eq_ignore_ascii_case("suspendexempt")
                    && let Some(exempt) = the_boolean_of_a_directive(argument) {
                        self.suspend_exempt = exempt;
                    }
                // Measured on the binary of v2.0.19: `#HotIf`
                // sets the condition of the hotkeys that follow it, and the
                // condition that an empty directive leaves is none. The walk
                // is in source order, which is the order the script writes
                // them in.
                if name.eq_ignore_ascii_case("hotif") {
                    match the_condition_of_a_hotif(argument, self.dialect) {
                        Ok(condition) => {
                            if let Some(ref c) = condition {
                                crate::hotkeys::record_known_hotif(self, c);
                            }
                            self.hotif_condition = condition;
                        }
                        Err(()) => {
                            return Err(RuntimeError {
                                message: "The condition of #HotIf is not one valid expression.".to_string(),
                                line: *line,
                            })
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Run the script and report what happened.
    ///
    /// WHY the turn: the settings of a script live in a static of the
    /// crate, and a script that runs beside another one would change the
    /// settings of the other. The tree runs one script at a time, and the
    /// turn is the one that says so.
    pub fn run(mut self, statements: &[Node]) -> Report {
        let _turn = crate::settings::the_turn_of_the_script();
        // The settings of the script begin with the defaults of the
        // dialect that the run speaks, and the write of the defaults is
        // inside the turn of the script.
        self.dialect.the_defaults_of_the_settings();
        let outcome = self.run_the_script(statements);
        self.finish_the_run(statements, outcome)
    }

    /// Run one function of the script, and not the section that starts it.
    ///
    /// A worker thread runs a function on its own side: the functions are
    /// collected out of the statements, and the one that is named runs
    /// with the arguments. The answer is the report of the run and the
    /// value the function answered.
    pub fn run_the_function(
        mut self,
        statements: &[Node],
        name: &str,
        args: &[Value],
    ) -> (Report, Value) {
        // The turn of the script: the settings of a script live in a
        // static of the crate, and a script that runs beside another one
        // would change the settings of the other.
        let _turn = crate::settings::the_turn_of_the_script();
        self.dialect.the_defaults_of_the_settings();
        self.the_statements_of_the_script = Rc::new(statements.to_vec());
        *self.script_labels_cache.borrow_mut() = None;
        self.collect_functions(statements);
        self.collect_the_super_globals(statements);
        self.label_scopes.push(Rc::new(the_labels_of(statements)));
        let mut answer = Value::Unset;
        let outcome = match self.call_named(name, args, 0, Route::Written) {
            Ok(value) => {
                answer = value;
                Ok(())
            }
            Err(failure) => Err(failure),
        };
        let report = self.finish_the_run(statements, outcome);
        (report, answer)
    }

    /// Run the script and stay alive after it, when the run asks for it.
    ///
    /// The body of the script runs first. When it is over, the run goes on
    /// with the events of the machine -- the timers that are due, the
    /// events of the COM and the hotkeys that fired -- for as long as the
    /// script wants to live: it asked for it with `Persistent`, or the
    /// caller asked for it (`--wait` of the runner).
    ///
    /// The run ends when the script asks to stop (`ExitApp`), when it asks
    /// to run again (`Reload`), when the budget of the run is over, or when
    /// the script failed.
    pub fn run_and_stay(&mut self, statements: &[Node]) -> Report {
        self.finish_and_stay_alive(Rc::new(statements.to_vec()))
    }

    /// Run an owned statement list and stay alive when persistent/resident,
    /// avoiding a deep clone of the entire AST on CLI startup.
    pub fn run_and_stay_owned(&mut self, statements: Vec<Node>) -> Report {
        self.finish_and_stay_alive(Rc::new(statements))
    }

    pub(super) fn finish_and_stay_alive(&mut self, statements: Rc<Vec<Node>>) -> Report {
        // The turn of the script and the defaults of the dialect, the two
        // that `run` takes: the settings of a script live in a static, and
        // the v1 does not begin with the settings of the v2. Measured on the
        // binary of v1.1.37.02 (`scripts/v1-probes/probe-winquote.ahk`): the
        // v1 begins with the mode of the matching of the titles in 1, and a
        // run that comes through here began in 2 -- the runner is the caller
        // of this one, and every script of the v1 that the runner spoke took
        // the settings of the v2.
        let _turn = crate::settings::the_turn_of_the_script();
        self.dialect.the_defaults_of_the_settings();
        let mut outcome = self.run_the_script_rc(statements.clone());
        // The script asked to live after its statements, or the caller
        // asked for it: the run goes on with the events of the machine.
        if (self.resident || self.persistent || self.has_live_gui()) && !the_run_failed(&outcome) {
            if let Some(frame) = self.thread_frames.first_mut() {
                frame.state.critical = 0;
            }
            if let Err(failure) = self.stay_alive(&statements) {
                outcome = Err(failure);
            }
        }
        self.finish_the_run(&statements, outcome)
    }

    /// The run goes on after the statements of the script.
    ///
    /// The body of the script is over, and the run does not end: the
    /// events of the machine go on -- the timers that are due, the events
    /// of the COM and the hotkeys that fired -- until the script asks to
    /// stop, until it asks to run again, or until the budget of the run
    /// is over.
    ///
    /// The wait between the events is the wait of the machine: the
    /// desktop that watches the keyboard knows when a key was pressed
    /// without the runtime asking it every few milliseconds. A desktop
    /// that has no wait of this kind waits with the clock of the
    /// runtime, and says so once, in a note.
    pub(super) fn stay_alive(&mut self, statements: &[Node]) -> Result<(), RuntimeFailure> {
        // The menu of the tray of the script is always there, and the icon
        // of the tray opens it.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the menu of the
        // tray of the script has the standard items of the v1, and the icon
        // of the tray opens that menu.
        if self.dialect.is_the_v1() {
            crate::v1::menus::the_menu_of_the_tray(self);
        }
        // The icon of the script in the tray of the session, so that the
        // script can be closed from it, the way the original AutoHotkey.
        let _ = self.desktop().tray_of_the_script_is_shown();
        let outcome = self.the_run_stays_alive(statements);
        let _ = self.desktop().tray_of_the_script_is_removed();
        outcome
    }

    /// The loop of the run that stays alive, apart from the tray so that
    /// the icon is taken away however the loop ends.
    pub(super) fn the_run_stays_alive(&mut self, statements: &[Node]) -> Result<(), RuntimeFailure> {
        loop {
            // The script asked to stop, or to run again: the run ends.
            if self.exit_requested.is_some() || self.reload_requested {
                return Ok(());
            }
            // The Exit of the tray of the script was chosen.
            if self.desktop().tray_exit_was_asked() {
                return Ok(());
            }
            // No timer/hotkey/GUI/message handler keeps a non-persistent script alive
            // once its remaining GUIs have been destroyed.
            if !self.resident && !self.persistent && !self.has_live_gui() {
                return Ok(());
            }
            // The budget of the run is over: the run ends. A run with no
            // budget (`--timeout=0`) goes on until the script asks to stop.
            if !self.no_budget && self.elapsed_ms() > self.timeout.as_millis() as u64 {
                return Ok(());
            }
            // Service any synchronous `#HotIf` check queued by a hook thread before timers/hotkeys.
            crate::hotkeys::answer_pending_hotif(self);
            // The events of the machine: the timers that are due, the
            // events of the COM and the hotkeys that fired.
            self.run_timers(statements)?;
            #[cfg(feature = "std")]
            self.poll_debugger_between_statements(self.auto_execute_line)?;
            self.run_posted_callbacks()?;
            // The messaging of the scripts goes on while the run stays
            // alive: the exit requests end it with their reason, the
            // messages are delivered to the callbacks, and the tasks of
            // the Post and the Exit advance.
            self.take_the_script_exit_requests();
            self.run_script_messages()?;
            self.advance_script_tasks();
            // The events of the window of the script -- the Gui and the
            // messages of `OnMessage` -- are answered while the run stays
            // alive, the way they are between the statements of the script.
            // Without this the window of a Gui is never pumped and freezes.
            self.the_events_are_answered(statements, 0)
                .map_err(RuntimeFailure::Error)?;
            self.run_the_events_of_the_com(0)?;
            self.the_hotkeys_that_fired_run(statements)?;
            // The wait of the machine.
            self.the_machine_is_waited();
            crate::hotkeys::answer_pending_hotif(self);
        }
    }

    /// The wait of the script: the timers, the events of the machine and
    /// the hotkeys go on while it goes on.
    ///
    /// The v1: the timers of the script run while it waits, and the wait
    /// goes on for its whole time.
    ///
    /// Measured on the binary of the v1.1.37.02: the timer
    /// of a hundred milliseconds runs five times during a `Sleep, 600`,
    /// and the wait goes on for its whole time.
    ///
    /// The tree slept with the clock of the runtime and the timers of the
    /// script did not run at all: a script of the v1 has a timer of
    /// five milliseconds that drives its mouse and its panels, and it
    /// never ran.
    pub(crate) fn the_run_waits_for(
        &mut self,
        millis: u64,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let until = self.now_ms() + millis;
        loop {
            let left = until.saturating_sub(self.now_ms());
            if left == 0 {
                break;
            }
            // The statements of the script are lent to the timers: the
            // timer of a label runs the body of it, and the body is in
            // the statements of the script.
            let statements = self.the_statements_of_the_script.clone();
            let answer = self.the_events_of_the_machine_are_run(&statements, line);
            answer?;
            #[cfg(feature = "std")]
            self.poll_debugger_between_statements(line)?;
            // The wait of the machine, in pieces: the timers of the
            // script are read as often as the shortest of them.
            self.sleep_ms(left.min(THE_GAP_OF_A_WAIT));
        }
        Ok(())
    }

    /// The events of the machine run: the timers that are due, the
    /// callbacks that were posted, the messages of the windows of the
    /// script and the hotkeys that fired.
    pub(super) fn the_events_of_the_machine_are_run(
        &mut self,
        statements: &[Node],
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        // The thread that is critical is not interrupted: the timers and
        // the hotkeys wait for it to end. The messages of the windows are
        // answered all the same: the procedure of the window of the script
        // is the one of the machine, and it runs on the thread of the
        // script.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the critical
        // thread does not stop the machine, and the window of the script
        // keeps working while it is critical.
        //
        // Measured on the binary of v2.0.33 (the headless build): the
        // timers of the script do not run while the thread is critical
        // either -- the first tick of a timer of fifty milliseconds comes
        // after the critical ends.
        crate::hotkeys::answer_pending_hotif(self);
        if !self.the_thread_is_critical() {
            self.run_timers(statements)?;
            self.run_posted_callbacks()?;
            // The messaging of the scripts: the exit requests end the
            // script with their reason, the messages are delivered to the
            // callbacks, and the tasks of the Post and the Exit advance.
            self.take_the_script_exit_requests();
            self.run_script_messages()?;
            self.advance_script_tasks();
        }
        self.the_events_are_answered(statements, line)
            .map_err(RuntimeFailure::Error)?;
        self.run_the_events_of_the_com(0)?;
        if self.the_thread_is_critical() {
            return Ok(());
        }
        self.the_hotkeys_that_fired_run(statements)?;
        Ok(())
    }

    pub(crate) fn pump_events_while_waiting(&mut self, line: u32) -> Result<(), RuntimeFailure> {
        let statements = self.the_statements_of_the_script.clone();
        self.the_events_of_the_machine_are_run(&statements, line)
    }

    pub(crate) fn has_exit_requested(&self) -> bool {
        self.exit_requested.is_some()
    }

    /// The hotkeys that fired run, in the run that stays alive.
    ///
    /// The body of a hotkey of the v1 may jump to a label of the script,
    /// and the jump goes on at the label -- but the run that stays alive
    /// has no block for the jump, and the jump ends the run with the
    /// reason of the tree.
    pub(super) fn the_hotkeys_that_fired_run(&mut self, statements: &[Node]) -> Result<(), RuntimeFailure> {
        if self.hotkeys_are_not_watched || self.a_hotkey_is_being_dispatched {
            return Ok(());
        }
        self.a_hotkey_is_being_dispatched = true;
        // The action of a hotkey of the v1 is a label of the SCRIPT, and
        // the script is the scope of the label: the body of it is found
        // among the statements of the script, and not among the statements
        // of the block that is running.
        let script = self.the_statements_of_the_script.clone();
        let answer = crate::hotkeys::run_fired(self, script.as_slice());
        self.a_hotkey_is_being_dispatched = false;
        match answer {
            Ok(()) => Ok(()),
            Err(RuntimeFailure::Flow(Flow::Goto {
                name,
                line,
                computed,
            })) => {
                let failure = if computed {
                    self.the_failure_of_a_computed_jump(&name, statements, line)
                } else {
                    let error = self.the_label_is_not_there(&name, statements, line);
                    RuntimeFailure::Error(error)
                };
                Err(failure)
            }
            Err(failure) => {
                if self.dialect.policy().parser.the_hotkeys_are_of_the_v2 {
                    let message = match &failure {
                        RuntimeFailure::Error(error) => error.message.clone(),
                        RuntimeFailure::Detailed(error, _) => error.message.clone(),
                        RuntimeFailure::Fatal(error) => error.message.clone(),
                        _ => "hotkey callback failed".to_string(),
                    };
                    self.note(format!("hotkey runtime error: {message}"));
                    Ok(())
                } else {
                    Err(failure)
                }
            }
        }
    }

    pub(crate) fn mark_hotkeys_not_watched(&mut self, reason: &str) {
        if !self.hotkeys_are_not_watched {
            self.hotkeys_are_not_watched = true;
            self.note(format!(
                "the hotkeys of this script are not watched on this desktop: {reason}"
            ));
        }
    }

    /// The run waits for an event of the machine.
    ///
    /// The desktop that watches the keyboard knows when a key was pressed
    /// without the runtime asking it every few milliseconds: the wait is
    /// the wait of the machine. A desktop that has no wait of this kind
    /// refuses, and the runtime waits with its own clock -- and says so
    /// once, in a note: a run that waits a thousand times does not say it
    /// a thousand times.
    pub(super) fn the_machine_is_waited(&mut self) {
        #[cfg(feature = "std")]
        let waited = {
            let desktop: *mut (dyn crate::runtime::Desktop + 'a) = self.desktop();
            let _guard = crate::callback::guard_current(self);
            unsafe { (*desktop).wait_for_event(50) }
        };
        #[cfg(not(feature = "std"))]
        let waited = self.desktop().wait_for_event(50);
        match waited {
            Ok(_arrived) => {}
            Err(reason) => {
                if !self.the_desktop_cannot_wait {
                    self.the_desktop_cannot_wait = true;
                    self.note(format!(
                        "the run waits with the clock of the runtime: {reason}"
                    ));
                }
                self.clock.sleep_ms(10);
            }
        }
    }

    /// Whether the script asked to stay alive after its statements.
    ///
    /// The `Persistent` of v2.0.33 is the ask, and the answer of the
    /// binary is the zero: the ask is the thing that keeps a run alive.
    pub(crate) fn the_script_is_persistent(&self) -> bool {
        self.persistent
    }

    /// The script asks to stay alive after its statements -- or asks not
    /// to.
    ///
    /// The `Persistent` of v2.0.33 (`source/script2.cpp:1988-1996` of the
    /// reference) writes the new value and answers the old one.
    pub(crate) fn the_script_asked_to_stay(&mut self, asked: bool) {
        self.persistent = asked;
    }

    /// A run that goes on after the statements of the script end.
    ///
    /// The caller asked for it (`--wait` of the runner): the run is a
    /// resident one, and the rails of the tree stop stopping it.
    pub fn with_resident(mut self, resident: bool) -> Self {
        self.resident = resident;
        self
    }

    /// A run with no budget of time.
    ///
    /// The `--timeout=0` of the runner says "this script is a daemon":
    /// the run has no budget, and the way out of it is the pid file and
    /// the stop that reads it.
    pub fn with_no_budget(mut self, no_budget: bool) -> Self {
        self.no_budget = no_budget;
        self
    }

    /// Attach merged `#Include` line spans `(start, end, path)` (innermost
    /// first) so `A_LineFile` returns the included file's path at runtime.
    pub fn with_line_files(mut self, line_files: Vec<(u32, u32, String)>) -> Self {
        self.line_files = line_files;
        self
    }

    pub fn with_line_origins(mut self, line_origins: Vec<(u32, u32, u32, String)>) -> Self {
        self.line_origins = line_origins;
        self
    }

    pub(super) fn the_line_file_of(&self, line: u32) -> Option<&str> {
        // The statements of a module carry the lines of the file of the
        // module: while the body of a module runs, the line is read against
        // the file of the module, the way an `#Import`ed file answers its
        // own path for `A_LineFile` (measured on v2.1-alpha.40).
        if let Some(module) = &self.the_module_being_executed
            && let Some(path) = self.the_line_file_of_a_module(module, line)
        {
            return Some(path);
        }
        if let Some((_, _, path)) = self
            .line_files
            .iter()
            .find(|(start, end, _)| line >= *start && line <= *end)
        {
            return Some(path.as_str());
        }
        // A function or a method that a module defines answers the file of
        // the module too, wherever the script calls it from: the name of
        // the frame carries the module the class came from
        // (`UIA.Viewer.Prototype.CaptureCycle` names `UIA`).
        // A function or a method that a module defines answers the file of
        // the module too, wherever the script calls it from: the name of
        // the frame carries the class the method came from
        // (`UIA.Viewer.Prototype.CaptureCycle` names `UIA`), and the file
        // of the class is the file of the module that defines it.
        if let Some(frame) = self.frames.last()
            && let Some(top) = frame.name.split('.').next()
        {
            let lower = top.to_ascii_lowercase();
            if let Some(path) = self.module_class_files.get(&lower) {
                return Some(path.as_str());
            }
            return self.the_line_file_of_a_module(top, line);
        }
        None
    }

    /// The file of the module that a line belongs to, when the module
    /// carries a file at all.
    fn the_line_file_of_a_module(&self, module: &str, line: u32) -> Option<&str> {
        let spans = self
            .module_line_files
            .get(&module.to_ascii_lowercase())?;
        spans
            .iter()
            .find(|(start, end, _)| line >= *start && line <= *end)
            .map(|(_, _, path)| path.as_str())
    }

    /// The value of a variable of a module, by its qualified name.
    ///
    /// The first read of a name of the module runs the statements at the top
    /// of its file, once, the way the v2.1 executes a module on first
    /// reference (`source/script.cpp`, `ExecuteModule`).
    pub(crate) fn the_module_variable(&mut self, name: &str) -> Option<Value> {
        let key = name.to_lowercase();
        let (prefix, rest) = key.split_once('.')?;
        let actual = self.the_module_of(prefix)?;
        self.execute_the_module(&actual);
        if let Some(value) = self.module_variables.get(&format!("{actual}.{rest}")).cloned() {
            return Some(value);
        }
        // When `#Import "lib/WebView2.ahk" { WebView2 }` binds a class with the
        // same name as the module, `WebView2.BOUNDS_MODE` is parsed as a dotted
        // module reference; resolve it against the bound class/object value.
        if let Some(target) = self.lookup_variable(prefix) {
            let is_module = matches!(&target, Value::Object(o) if o.borrow().class == "module");
            if !is_module {
                let mut current = target;
                for segment in rest.split('.') {
                    current = self.read_property(&current, segment, 0).ok()?;
                }
                return Some(current);
            }
        }
        None
    }

    /// The module a name of the script refers to: an alias of an import,
    /// or the name of a module the runner loaded.
    pub(super) fn the_module_of(&self, prefix: &str) -> Option<String> {
        let key = prefix.to_lowercase();
        if let Some(actual) = self.module_aliases.get(&key) {
            return Some(actual.clone());
        }
        if self.module_nodes.contains_key(&key) {
            return Some(key);
        }
        crate::modules::carries(&key).then_some(key)
    }

    /// Run the top-level statements of a module, once, when one of its names
    /// is first used. The assignments declare the variables of the module;
    /// the other statements run for what they do.
    pub(super) fn execute_the_module(&mut self, module: &str) {
        let key = module.to_lowercase();
        if !self.module_executed.insert(key.clone()) {
            return;
        }
        let Some(nodes) = self.module_nodes.get(&key).cloned() else {
            return;
        };
        let previous = self.the_module_being_executed.replace(key);
        for node in &nodes {
            match node {
                Node::Assign { name, value, .. } => {
                    if let Ok(value) = self.evaluate(value) {
                        self.module_variables
                            .insert(format!("{module}.{name}").to_lowercase(), value);
                    }
                }
                // The declarations of functions and classes are already
                // collected; a statement of the module runs here for its
                // effect, and its variables are the ones of the module.
                Node::FunctionDef(..) => {}
                Node::ClassDef(cd) => {
                    let class_name = cd.name.clone();
                    let _ = self.execute(node);
                    if let Some(value) = self.class_value_of(&class_name) {
                        self.module_variables
                            .insert(format!("{module}.{class_name}").to_lowercase(), value);
                    }
                }
                other => {
                    let _ = self.execute(other);
                }
            }
        }
        self.the_module_being_executed = previous;
    }

    /// The names that a module passed on with `#Import Export`, by module.
    ///
    /// They are bound in the namespace of the module as well, so a script
    /// that imports it can reach them; this answers them for inspection.
    pub fn the_exported_names(&self) -> &BTreeMap<String, Vec<String>> {
        &self.exported_names
    }

    /// Bind the names of `from` in the namespace of `into`, the way
    /// `#Import Export from {*}` re-exports them (alpha.17).
    pub(super) fn reexport_the_names_of(&mut self, into: &str, from: &str, only: Option<&[String]>) {
        let prefix = format!("{from}.");
        let mut names: Vec<String> = self
            .functions
            .keys()
            .chain(self.module_variables.keys())
            .filter_map(|key| key.strip_prefix(&prefix))
            .map(|name| name.split_once('.').map(|(name, _)| name).unwrap_or(name).to_string())
            .collect();
        names.sort();
        names.dedup();
        let chosen: Vec<String> = match only {
            Some(list) if !list.is_empty() => names
                .into_iter()
                .filter(|name| list.iter().any(|wanted| wanted.eq_ignore_ascii_case(name)))
                .collect(),
            _ => names,
        };
        for name in chosen {
            let source = format!("{from}.{}", name.to_lowercase());
            let target = format!("{into}.{}", name.to_lowercase());
            if let Some(function) = self.functions.get(&source).cloned() {
                self.functions.insert(target.clone(), function);
            }
            if let Some(value) = self.module_variables.get(&source).cloned() {
                self.module_variables.insert(target, value);
            }
            let exported = self.exported_names.entry(into.to_lowercase()).or_default();
            if !exported.iter().any(|held| held.eq_ignore_ascii_case(&name)) {
                exported.push(name);
            }
        }
    }

    /// An instance of a struct class that holds the address it borrows.
    ///
    /// The `ObjCreateWithDataPtr` of the v2.1 makes this view: the object
    /// of the class carries the address, and the tree never reads memory
    /// that does not belong to a buffer it knows.
    pub(crate) fn the_struct_view_at_address(
        &self,
        class: &str,
        address: i64,
    ) -> Value {
        let object = self.the_object_of_a_class(class);
        if let Value::Object(cell) = &object {
            put(
                &mut cell.borrow_mut().properties,
                crate::classes::typed::THE_DATA_POINTER,
                Value::Int(address),
            );
        }
        object
    }

    pub(crate) fn is_builtin_module(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case("ahk")
            || name.eq_ignore_ascii_case("__main")
            || (self.dialect.is_keysharp() && name.eq_ignore_ascii_case("ks"))
    }

    /// A name of a module's namespace, as a value. The functions of the
    /// module are values of the kind `Func`, and its variables hold what
    /// their assignments answered.
    pub(crate) fn the_module_member(&mut self, module: &str, name: &str) -> Option<Value> {
        let key = format!("{}.{}", module.to_lowercase(), name.to_lowercase());
        if let Some(function) = self.functions.get(&key) {
            return Some(func_value(&function.name, function));
        }
        if let Some(val) = self.module_variables.get(&key).cloned() {
            return Some(val);
        }
        if module.eq_ignore_ascii_case("ahk")
            || (self.dialect.is_keysharp() && module.eq_ignore_ascii_case("ks"))
        {
            let lower = name.to_lowercase();
            if let Some(builtin) = self.builtin(&lower) {
                return Some(self.the_builtin_value_kept(
                    builtin.name,
                    builtin.min,
                    builtin.max as u32,
                ));
            }
            if (!self.dialect.is_the_v1() && crate::classes::is_type_of_the_key(&lower))
                || self.dialect.carries_the_class_of_the_extension(&lower)
                || (self.dialect.policy().parser.the_struct_keyword_is_known
                    && crate::structs::is_a_struct_class_name(&lower))
                || (self.dialect.carries_the_class_of_the_runtime(&lower) && lower == "module")
            {
                return self.class_value_of(&lower);
            }
            return self.the_value_of_a_variable_of_the_runtime(name);
        }
        None
    }

    /// The module whose script code is executing right now.
    ///
    /// The module whose body or function runs, and the main module of the
    /// script when none does: the `__Main` of KeySharp
    /// (`Language/Keywords.cs`, `MainModuleName`).
    pub(crate) fn the_current_module(&self) -> String {
        self.the_module_being_executed
            .clone()
            .unwrap_or_else(|| "__Main".to_string())
    }

    /// The object of a module: the same module answers the same object.
    ///
    /// The `A_ThisModule` and the `A_Modules` of KeySharp v0.0.0.19 read
    /// the canonical module objects, and the object an `#Import` binds is
    /// the same one: the cache keeps them identical.
    pub(crate) fn the_module_object(&mut self, name: &str) -> Value {
        let key = name.to_lowercase();
        if let Some(value) = self.module_objects.get(&key) {
            return value.clone();
        }
        let value = crate::classes::module::the_module_object(name);
        self.module_objects.insert(key, value.clone());
        value
    }

    /// The names of the modules the run carries: the script's own and the
    /// ones the runner loaded or the script declared inline.
    pub(crate) fn the_loaded_modules(&self) -> Vec<String> {
        let mut names = alloc::vec!["__Main".to_string()];
        names.extend(self.module_nodes.keys().cloned());
        names
    }

    /// The names a module declares, in name order, without what it imports.
    ///
    /// The functions and the variables of the module, minus the names it
    /// passed on with `#Import Export` -- those are imports, not
    /// declarations. The main module of the script declares the functions
    /// and the globals of the script. The enumeration of a module object
    /// of KeySharp v0.0.0.19 reads these names.
    pub(crate) fn the_declared_names_of_the_module(&self, module: &str) -> Vec<String> {
        let key = module.to_lowercase();
        let mut names: Vec<String> = if key == "__main" {
            self.functions
                .keys()
                .filter(|name| !name.contains('.'))
                .cloned()
                .chain(
                    self.variables
                        .keys()
                        .filter(|name| !the_runtime_owns_the_variable(name))
                        .cloned(),
                )
                .collect()
        } else {
            let prefix = format!("{key}.");
            self.functions
                .keys()
                .chain(self.module_variables.keys())
                .filter_map(|name| name.strip_prefix(&prefix))
                .map(|name| {
                    name.split_once('.')
                        .map(|(name, _)| name)
                        .unwrap_or(name)
                        .to_string()
                })
                .collect()
        };
        if let Some(exported) = self.exported_names.get(&key) {
            names.retain(|name| !exported.iter().any(|held| held.eq_ignore_ascii_case(name)));
        }
        names.sort();
        names.dedup();
        names
    }

    /// The value a module declares under a name: the function or the
    /// variable of the module. The main module of the script declares the
    /// functions and the globals of the script, under their plain names.
    pub(crate) fn the_declared_value_of_the_module(&mut self, module: &str, name: &str) -> Option<Value> {
        if module.eq_ignore_ascii_case("__main") {
            let key = name.to_lowercase();
            if let Some(function) = self.functions.get(&key) {
                return Some(self.func_value_of(&function.name, function));
            }
            return self.variables.get(&key).cloned();
        }
        self.the_module_member(module, name)
    }

    /// Import a module while the script runs: the `Module.Import` of
    /// KeySharp v0.0.0.19.
    ///
    /// A module the run already carries is not read twice: its body runs
    /// when it has not run, and its object is the answer. A new module is
    /// asked of the loader the runner installed; the file is parsed and
    /// registered the way the modules of the load are, and its body runs.
    /// A name no file answers is the refusal of the import, the same
    /// "Module not found" the directive gives.
    pub(crate) fn import_the_module(&mut self, name: &str, line: u32) -> Result<Value, RuntimeFailure> {
        let wanted = crate::modules::the_name_of_a_module(name).to_lowercase();
        if wanted.is_empty() {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Module not found".to_string(),
                line,
            }));
        }
        let mut actual = self
            .module_aliases
            .get(&wanted)
            .cloned()
            .unwrap_or_else(|| wanted.clone());
        let already = self.module_nodes.contains_key(&actual) || self.is_builtin_module(&actual);
        if !already {
            // The language crate does no I/O: the runner's loader finds the
            // file and reads it, with the includes resolved. The name goes
            // as the script wrote it: a `file:mod` specifier names a file,
            // and the loader is the one that splits it.
            let found = match &mut self.module_loader {
                Some(loader) => loader(name),
                None => Err("this run has no loader of modules".to_string()),
            };
            let (module_name, source) = match found {
                Ok(Some(found)) => found,
                Ok(None) => {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Module not found".to_string(),
                        line,
                    }));
                }
                Err(reason) => {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: reason,
                        line,
                    }));
                }
            };
            let dialect = self.dialect;
            let nodes = crate::modules::without_module(&module_name, || {
                crate::parse_with(&source, dialect)
            })
            .map_err(|error| {
                RuntimeFailure::Error(RuntimeError {
                    message: format!(
                        "module {module_name} failed to parse at line {}: {}",
                        error.line, error.message
                    ),
                    line,
                })
            })?;
            crate::modules::register(&module_name);
            self.register_module_nodes(&module_name, nodes);
            actual = module_name.to_lowercase();
        }
        self.execute_the_module(&actual);
        Ok(self.the_module_object(&actual))
    }

    // -- the messaging of the Script of the ks dialect -----------------------

    /// The full path of the script of this run, the `A_ScriptFullPath` of
    /// it: the path the host gave, and the asterisk of a script that comes
    /// on the standard input.
    pub(crate) fn the_own_script_path(&self) -> String {
        self.script_path.clone().unwrap_or_else(|| "*".to_string())
    }

    /// Start listening as this script, when the dialect carries the
    /// messaging: the socket of this run in the folder of the user, and
    /// the identity the requests of this run carry as the sender.
    ///
    /// A machine that cannot listen leaves the run unreachable, the way
    /// KeySharp leaves a script whose socket could not be made: the run
    /// goes on, and the names that ask the machine refuse with the reason.
    pub(crate) fn start_the_script_endpoint(&mut self) {
        if !self.dialect.carries_the_class_of_the_extension("script") {
            return;
        }
        let full_path = self.the_own_script_path();
        if self.desktop().start_script_endpoint(&full_path).is_err() {
            return;
        }
        self.own_script_pid = self.desktop().the_current_process_id().unwrap_or(0);
        let pid = self.own_script_pid;
        self.own_script_ticks = self.desktop().the_process_start_ticks(pid).unwrap_or(0);
    }

    /// The PID of the process of this run, for the sender of a message.
    pub(crate) fn the_own_script_pid(&self) -> u32 {
        self.own_script_pid
    }

    /// The start ticks of the process of this run, for the sender of a
    /// message.
    pub(crate) fn the_own_script_ticks(&self) -> i64 {
        self.own_script_ticks
    }

    /// The exit requests other scripts sent: the script ends itself with
    /// the reason of the request, the `Close` of a `Script.Exit`, and its
    /// exit functions read that reason.
    pub(super) fn take_the_script_exit_requests(&mut self) {
        let reasons = self.desktop().take_script_exit_requests();
        for reason in reasons {
            if reason == crate::script_message::EXIT_REASON_CLOSE && self.exit_requested.is_none() {
                self.the_exit_reason_of_the_request = Some("Close".to_string());
                self.exit_requested = Some(0);
            }
        }
    }

    /// The messages waiting for the callbacks of this script: each one is
    /// delivered to the callbacks in their order, and the first nonempty
    /// reply answers it. A callback that fails is reported and the next
    /// one is asked, the way KeySharp reports an uncaught error and goes on.
    pub(super) fn run_script_messages(&mut self) -> Result<(), RuntimeFailure> {
        let messages = self.desktop().take_script_messages();
        for message in messages {
            let data = if message.binary {
                crate::classes::buffer::of_bytes(message.payload.clone())
            } else {
                Value::Text(
                    alloc::string::String::from_utf8_lossy(&message.payload)
                        .into_owned()
                        .into(),
                )
            };
            let sender = crate::classes::script::the_script_object(
                message.sender_pid,
                message.sender_ticks,
                &message.sender_path,
            );
            let mut reply: Option<Vec<u8>> = None;
            let callbacks = self.script_message_callbacks.clone();
            for callback in callbacks {
                let values = [data.clone(), sender.clone()];
                let answer = if let Some(target) = &callback.target {
                    self.call_callback_target(target, &values, callback.line)
                } else {
                    self.call_named(&callback.name, &values, callback.line, Route::Written)
                };
                match answer {
                    Ok(value) => {
                        if let Some(frame) = crate::script_message::reply_frame(&value) {
                            reply = Some(frame);
                            break;
                        }
                    }
                    Err(failure) => {
                        self.note(format!(
                            "Script.OnMessage callback failed: {}",
                            the_message_of(&failure)
                        ));
                    }
                }
            }
            self.desktop().reply_script_message(
                message.id,
                reply.unwrap_or_else(|| alloc::vec![crate::script_message::EMPTY]),
            );
        }
        Ok(())
    }

    /// Advance the tasks of the messaging: a reply settles a `Post`, and
    /// the end of the original process settles an `Exit`.
    pub(crate) fn advance_script_tasks(&mut self) {
        for index in 0..self.script_tasks.len() {
            if self.script_tasks[index].status != 0 {
                continue;
            }
            match self.script_tasks[index].kind {
                ScriptTaskKind::Exchange { handle } => {
                    match self.desktop().poll_script_request(handle) {
                        crate::desktop::ScriptRequestState::Pending => {}
                        crate::desktop::ScriptRequestState::Answered(frame) => {
                            let result = match crate::script_message::decode_reply(&frame) {
                                crate::script_message::Reply::Empty => Value::Text("".into()),
                                crate::script_message::Reply::Text(text) => Value::Text(text.into()),
                                crate::script_message::Reply::Binary(bytes) => {
                                    crate::classes::buffer::of_bytes(bytes)
                                }
                            };
                            let task = &mut self.script_tasks[index];
                            task.status = 1;
                            task.result = result;
                        }
                        crate::desktop::ScriptRequestState::TimedOut => {
                            let task = &mut self.script_tasks[index];
                            task.status = 2;
                            task.error =
                                "The script did not answer within the timeout.".to_string();
                        }
                        crate::desktop::ScriptRequestState::TargetGone => {
                            let task = &mut self.script_tasks[index];
                            task.status = 2;
                            task.error =
                                "The script is not running or exited before it answered.".to_string();
                        }
                        crate::desktop::ScriptRequestState::Failed(reason) => {
                            let task = &mut self.script_tasks[index];
                            task.status = 2;
                            task.error = reason;
                        }
                    }
                }
                ScriptTaskKind::Exit {
                    handle,
                    pid,
                    ticks,
                    acknowledged,
                    process_handle,
                } => {
                    if !acknowledged {
                        match self.desktop().poll_script_request(handle) {
                            crate::desktop::ScriptRequestState::Pending => continue,
                            crate::desktop::ScriptRequestState::Answered(_) => {
                                self.script_tasks[index].kind = ScriptTaskKind::Exit {
                                    handle,
                                    pid,
                                    ticks,
                                    acknowledged: true,
                                    process_handle,
                                };
                            }
                            // An already-ended original process completes
                            // successfully, the way KeySharp settles it.
                            crate::desktop::ScriptRequestState::TargetGone => {
                                if let Some(ph) = process_handle {
                                    let _ = self.desktop().close_process(ph);
                                }
                                let task = &mut self.script_tasks[index];
                                task.status = 1;
                                task.result = Value::Text("".into());
                                continue;
                            }
                            crate::desktop::ScriptRequestState::TimedOut => {
                                if let Some(ph) = process_handle {
                                    let _ = self.desktop().close_process(ph);
                                }
                                let task = &mut self.script_tasks[index];
                                task.status = 2;
                                task.error =
                                    "The script did not answer within the timeout.".to_string();
                                continue;
                            }
                            crate::desktop::ScriptRequestState::Failed(reason) => {
                                if let Some(ph) = process_handle {
                                    let _ = self.desktop().close_process(ph);
                                }
                                let task = &mut self.script_tasks[index];
                                task.status = 2;
                                task.error = reason;
                                continue;
                            }
                        }
                    }
                    // The task settles when the original process is wholly
                    // gone. The handle waits for the signal of the process
                    // object, which comes after the code of the exit is set:
                    // a read of the exit code right after is then reliable.
                    // Without a handle, the state of the PID is the answer.
                    let ended = match process_handle {
                        Some(ph) => match self.desktop().the_state_of_a_process_handle(ph) {
                            Ok(state) => state.has_exited,
                            Err(_) => match self.desktop().the_state_of_a_process(pid) {
                                Ok(Some(state)) => state.has_exited,
                                _ => true,
                            },
                        },
                        None => match self.desktop().the_state_of_a_process(pid) {
                            Ok(Some(state)) => state.has_exited,
                            Ok(None) => true,
                            Err(_) => true,
                        },
                    };
                    if ended {
                        if let Some(ph) = process_handle {
                            let _ = self.desktop().close_process(ph);
                        }
                        let task = &mut self.script_tasks[index];
                        task.status = 1;
                        task.result = Value::Text("".into());
                    }
                }
            }
        }
    }

    /// Begin the exchange of a `Script.Send` or a `Script.Post`: the task
    /// that carries it, and its number.
    pub(crate) fn begin_script_exchange(
        &mut self,
        pid: u32,
        ticks: i64,
        frame: Vec<u8>,
        timeout_ms: u64,
        line: u32,
    ) -> Result<u64, RuntimeError> {
        let handle = self
            .desktop()
            .begin_script_request(pid, ticks, frame, timeout_ms)
            .map_err(|reason| RuntimeError {
                message: reason,
                line,
            })?;
        let id = self.next_script_task;
        self.next_script_task += 1;
        self.script_tasks.push(ScriptTask {
            id,
            kind: ScriptTaskKind::Exchange { handle },
            status: 0,
            result: Value::Unset,
            error: String::new(),
            object: None,
        });
        Ok(id)
    }

    /// Begin the task of a `Script.Exit`: the request of the exit, and
    /// then the wait for the end of the original process.
    pub(crate) fn begin_script_exit_task(
        &mut self,
        pid: u32,
        ticks: i64,
        line: u32,
    ) -> Result<u64, RuntimeError> {
        let frame = crate::script_message::exit_request(crate::script_message::EXIT_REASON_CLOSE, ticks);
        let handle = self
            .desktop()
            .begin_script_request(pid, ticks, frame, 0)
            .map_err(|reason| RuntimeError {
                message: reason,
                line,
            })?;
        // A handle of the original process, when the machine gives one: it
        // is the reliable signal of the end, and it keeps the PID queryable
        // until the task settles.
        let process_handle = self.desktop().open_process(pid).unwrap_or(None);
        let id = self.next_script_task;
        self.next_script_task += 1;
        self.script_tasks.push(ScriptTask {
            id,
            kind: ScriptTaskKind::Exit {
                handle,
                pid,
                ticks,
                acknowledged: false,
                process_handle,
            },
            status: 0,
            result: Value::Unset,
            error: String::new(),
            object: None,
        });
        Ok(id)
    }

    /// The object of a task: the same task answers the same object.
    pub(crate) fn the_script_task_object(&mut self, id: u64) -> Value {
        if let Some(task) = self.script_tasks.iter_mut().find(|task| task.id == id) {
            if let Some(object) = &task.object {
                return object.clone();
            }
            let object = crate::classes::task::the_task(id);
            task.object = Some(object.clone());
            return object;
        }
        crate::classes::task::the_task(id)
    }

    /// The state of a task: its status, its result and its error.
    pub(crate) fn the_script_task_state(&self, id: u64) -> Option<(u8, Value, String)> {
        self.script_tasks
            .iter()
            .find(|task| task.id == id)
            .map(|task| (task.status, task.result.clone(), task.error.clone()))
    }

    /// Wait for a task, pumping the events of the script while it waits:
    /// the timers, the messages and the other tasks go on. The answer is
    /// whether the task settled before the timeout; a timeout of zero
    /// waits while the run has budget.
    pub(crate) fn wait_script_task(
        &mut self,
        id: u64,
        timeout_ms: i64,
        line: u32,
    ) -> Result<bool, RuntimeFailure> {
        let started = self.now_ms();
        loop {
            self.advance_script_tasks();
            if let Some((status, _, _)) = self.the_script_task_state(id) {
                if status != 0 {
                    return Ok(true);
                }
            } else {
                return Ok(false);
            }
            if timeout_ms > 0 && self.now_ms().saturating_sub(started) >= timeout_ms as u64 {
                return Ok(false);
            }
            if timeout_ms <= 0 && !self.no_budget && self.remaining_ms() == 0 {
                return Ok(false);
            }
            self.pump_events_while_waiting(line)?;
            self.sleep_ms(5);
        }
    }

    /// Register a callback of `Script.OnMessage`: 1 appends, -1 prepends,
    /// 0 takes the registration away.
    pub(crate) fn set_script_message_callback(&mut self, callback: Callback, order: i32) {
        match order {
            0 => {
                self.script_message_callbacks
                    .retain(|existing| !existing.matches(&callback));
            }
            -1 => {
                self.script_message_callbacks
                    .retain(|existing| !existing.matches(&callback));
                self.script_message_callbacks.insert(0, callback);
            }
            _ => {
                let existing = self
                    .script_message_callbacks
                    .iter_mut()
                    .find(|existing| existing.matches(&callback));
                match existing {
                    Some(existing) => {
                        existing.line = callback.line;
                        if callback.target.is_some() {
                            existing.target = callback.target;
                        }
                    }
                    None => self.script_message_callbacks.push(callback),
                }
            }
        }
    }

    /// The callback objects of `Script.Callbacks`: the exact active
    /// registrations of this thread, in their order.
    pub(crate) fn the_script_message_callbacks(&self) -> Vec<Value> {
        self.script_message_callbacks
            .iter()
            .filter_map(|callback| callback.target.clone())
            .collect()
    }

    /// Whether this run carries the semantics of the v2.1 mode.
    ///
    /// The dialect is the default, and a `#Requires AutoHotkey` of the v2.1
    /// may ask for the v2.0 compatibility mode instead.
    pub(crate) fn the_v2_1_mode_is_carried(&self) -> bool {
        self.dialect.policy().runtime.the_v2_1_mode_is_carried && !self.back_compat_mode
    }

    /// Whether the current evaluation tolerates an unset item/call result
    /// (for example inside `IsSet(...)` or on the left side of `??` / `??=`).
    pub(crate) fn is_no_value_tolerated(&self) -> bool {
        self.the_no_value_is_tolerated
    }

    /// The answer of a function or a method that reaches its closing brace.
    ///
    /// In true v2.1 mode (`#Requires AutoHotkey >=2.1-alpha`), an implicit or
    /// bare `return` produces `unset`; in v2.0 compatibility mode and v2.0 it
    /// produces the blank string `""`.
    pub(super) fn the_blank_return_of(&self, _has_explicit_return: bool) -> Value {
        if self.the_v2_1_mode_is_carried() {
            Value::Unset
        } else {
            Value::Text("".into())
        }
    }

    /// The answer of a built-in with no documented answer.
    ///
    /// Returns `unset` in true v2.1 mode (`#Requires AutoHotkey >=2.1-alpha`)
    /// and `""` in v2.0 compatibility mode and v2.0.
    pub(crate) fn the_blank_unset(&self) -> Value {
        if self.the_v2_1_mode_is_carried() {
            Value::Unset
        } else {
            Value::Text("".into())
        }
    }

    /// The unset return value governed by the dialect (`v2.1` vs `v2.0`),
    /// independent of `#Requires` compatibility mode (e.g., `Array.Pop`/`Delete`/
    /// `RemoveAt` on empty slots, `ObjGetBase`, `Object.DeleteProp`).
    pub(crate) fn the_dialect_unset(&mut self) -> Value {
        if self.dialect.policy().runtime.the_v2_1_mode_is_carried {
            self.last_call_was_compat_unset = true;
            Value::Unset
        } else {
            Value::Text("".into())
        }
    }

    /// The alpha.29 translation of a blank-unset that reaches a caller in
    /// the v2.0 compatibility mode.
    ///
    /// The alpha: "If a function or property called from v2.0 mode returns
    /// blank-unset, it is translated to "" (an empty string)." The mode of
    /// this tree is the mode of the run, so the translation is the same at
    /// every boundary.
    ///
    /// Measured on the binary of v2.1-alpha.39: the v2.0 compatibility mode
    /// of the alpha.39 does **not** translate it. `IsSet(F())` answers zero
    /// for a function that answers `unset`, in both modes, and the value is
    /// the one that no use but `IsSet` and the `??` reads. The v2 keeps its
    /// translation, so only the dialect of the v2.1 leaves it alone.
    pub(super) fn the_compat_translation(&self, value: Value) -> Value {
        if self.back_compat_mode
            && !self.dialect.policy().runtime.the_v2_1_mode_is_carried
            && matches!(value, Value::Unset)
        {
            Value::Text("".into())
        } else {
            value
        }
    }

    /// The functions of a module, by the prefix of their qualified names.
    pub(super) fn the_functions_of_the_module(&self, name: &str) -> Vec<&Rc<Function>> {
        let prefix = format!("{name}.");
        self.functions
            .iter()
            .filter(|(key, _)| key.starts_with(&prefix))
            .map(|(_, function)| function)
            .collect()
    }

    /// Declare the functions of the modules the runner read from disk.
    ///
    /// The source of a module is parsed with the dialect of the script, and
    /// each function is kept under `Module.Function`, the name the parser
    /// gives a reference written that way. The statements at the top of a
    /// module are not run here: the v2.1 runs them on the first reference to
    /// a name of the module, which is the next piece of the namespace.
    /// Register the parsed nodes, classes, and qualified functions of one module.
    pub(super) fn register_module_nodes(&mut self, module: &str, nodes: Vec<Node>) {
        self.module_nodes
            .insert(module.to_lowercase(), nodes.clone());
        let class_nodes: Vec<Node> = nodes
            .iter()
            .filter(|node| matches!(node, Node::ClassDef(..)))
            .cloned()
            .collect();
        if !class_nodes.is_empty() {
            self.collect_functions(&class_nodes);
        }
        for node in &nodes {
            if let Node::FunctionDef(fd) = node {
                let crate::ast::FunctionDefNode {
                    name,
                    parameters,
                    body,
                    declarations,
                    is_macro,
                    ..
                } = fd.as_ref();
                let qualified = format!("{module}.{name}");
                self.functions.insert(
                    qualified.to_lowercase(),
                    Function::new(
                        &qualified,
                        parameters.clone(),
                        body.clone(),
                        declarations.clone(),
                        Vec::new(),
                        None,
                        Vec::new(),
                        *is_macro,
                    ),
                );
            }
        }
    }

    /// Partition inline `#Module <Name>` / `#Module __Main` sections when multiple module
    /// boundaries or `#Import <Name>` directives are present in a v2.1 script.
    #[allow(clippy::type_complexity)]
    pub(super) fn partition_inline_modules(statements: &[Node]) -> Option<(Vec<(String, Vec<Node>)>, Vec<Node>)> {
        let mut module_count = 0usize;
        let mut named_modules: Vec<String> = Vec::new();
        let mut has_main_module = false;
        let mut imports: Vec<String> = Vec::new();
        for node in statements {
            if let Node::Directive { name, argument, .. } = node {
                if name.eq_ignore_ascii_case("module") {
                    module_count += 1;
                    let target = argument.split_whitespace().next().unwrap_or("");
                    if target.is_empty() || target.eq_ignore_ascii_case("__main") {
                        has_main_module = true;
                    } else {
                        named_modules.push(target.to_lowercase());
                    }
                } else if name.eq_ignore_ascii_case("import") {
                    let text = argument.split('{').next().unwrap_or_default().trim();
                    let mut words = text.split_whitespace();
                    let first = words.next().unwrap_or_default();
                    let spec = if first.eq_ignore_ascii_case("export") {
                        words.next().unwrap_or_default()
                    } else {
                        first
                    }
                    .trim_matches(['"', '\'']);
                    if !spec.is_empty() {
                        imports.push(crate::modules::the_name_of_a_module(spec).to_lowercase());
                    }
                }
            }
        }
        if named_modules.is_empty() {
            return None;
        }
        let has_matching_import = named_modules.iter().any(|m| imports.contains(m));
        if module_count < 2 && !has_main_module && !has_matching_import {
            return None;
        }
        let mut modules: Vec<(String, Vec<Node>)> = Vec::new();
        let mut main_nodes: Vec<Node> = Vec::new();
        let mut current: Option<String> = None;
        for node in statements {
            if let Node::Directive { name, argument, .. } = node
                && name.eq_ignore_ascii_case("module")
            {
                let target = argument.split_whitespace().next().unwrap_or("");
                if target.is_empty() || target.eq_ignore_ascii_case("__main") {
                    current = None;
                } else {
                    current = Some(target.to_string());
                }
                continue;
            }
            match &current {
                None => main_nodes.push(node.clone()),
                Some(mod_name) => {
                    if let Some((_, list)) = modules
                        .iter_mut()
                        .find(|(existing, _)| existing.eq_ignore_ascii_case(mod_name))
                    {
                        list.push(node.clone());
                    } else {
                        modules.push((mod_name.clone(), vec![node.clone()]));
                    }
                }
            }
        }
        (!modules.is_empty()).then_some((modules, main_nodes))
    }

    pub(super) fn declare_the_modules(&mut self) {
        let modules = core::mem::take(&mut self.modules);
        let dialect = self.dialect;
        for (module, source) in modules {
            let nodes = match crate::modules::without_module(&module, || {
                crate::parse_with(&source, dialect)
            }) {
                Ok(nodes) => nodes,
                Err(error) => {
                    self.notes.push(format!(
                        "module {module} failed to parse at line {}: {}",
                        error.line, error.message
                    ));
                    continue;
                }
            };
            // The statements of the module carry the lines of the file of
            // the module: the whole file is the span of its own path, so
            // `A_LineFile` answers the file of the module inside it
            // (measured on v2.1-alpha.40).
            let key = module.to_ascii_lowercase();
            if let Some(path) = self.module_paths.get(&key) {
                let last_line = source.lines().count().max(1) as u32;
                self.module_line_files
                    .insert(key.clone(), vec![(1, last_line, path.clone())]);
                // The source of the file of the module: the source of the
                // line that a frame of the module names.
                self.module_sources.insert(path.clone(), source.clone());
                // The classes the module defines answer the file of the
                // module as well: the methods of them carry the name of the
                // class in the frame, and the script may call them from
                // anywhere.
                for node in &nodes {
                    if let Node::ClassDef(cd) = node {
                        self.module_class_files
                            .insert(cd.name.to_ascii_lowercase(), path.clone());
                    }
                }
            }
            self.register_module_nodes(&module, nodes);
        }
    }

    /// The body of the script, with the load of it.
    ///
    /// The functions of the script are collected, the warnings of it are
    /// computed, the hotkeys of it are registered, and then the statements
    /// run. The answer is the failure that ended the body, if any.
    /// The two flags of the targets that the directives of the script ask
    /// for, read before the first statement runs.
    ///
    /// Measured on the binary of the v2-H: the fork reads every directive of
    /// the file when it loads the script -- the ones of the body of a
    /// function that is never called and the ones of a body that comes after
    /// the main code included -- and the last directive of each kind governs
    /// the whole script. A directive that runs does not change the flag:
    /// `x := 1` before a `#TargetWindowError` and before a
    /// `#TargetWindowError On` that follows it answers "throws" three times.
    /// The two flags are independent: the last directive of the window says
    /// what a command that finds no window does, and the last directive of
    /// the control says what a command that finds a window and no control
    /// does.
    pub(super) fn the_directives_of_the_targets_are_read(&mut self, statements: &[Node]) {
        let mut found: Vec<(u32, bool, bool)> = Vec::new();
        the_directives_of_the_targets_of(statements, &mut found);
        // The order of the file is the order of the lines: the bodies of a
        // class are kept in vectors of their own, and the lines say which
        // directive was written last.
        found.sort_by_key(|(line, _, _)| *line);
        for (_, is_the_window, on) in found {
            if is_the_window {
                self.target_window_error = on;
            } else {
                self.target_control_error = on;
            }
        }
    }

    pub(super) fn run_the_script(&mut self, statements: &[Node]) -> Result<(), RuntimeFailure> {
        self.run_the_script_rc(Rc::new(statements.to_vec()))
    }

    pub(super) fn run_the_script_rc(&mut self, statements: Rc<Vec<Node>>) -> Result<(), RuntimeFailure> {
        if self.dialect.id().is_au3() {
            return crate::au3::runtime::run_program(self, statements.as_slice());
        }
        // The main window of the script carries the name of the file and
        // then " - AutoHotkey v{version}" after it: measured on the binaries
        // (mainwin-nohwnd.ahk / mainwin-nohwnd-v1.ahk, EnumWindows by PID),
        // the v2.0.34 writes the path plus " - AutoHotkey v2.0.34" and the
        // v1.1.37.02 the path plus " - AutoHotkey v1.1.37.02" -- the v1 names
        // the build as well. Both make the window at the start of the run,
        // hidden, and not when the script first asks for the A_ScriptHwnd.
        if let Some(path) = self.script_path.clone() {
            let (major, minor, patch, build) = self.dialect.policy().runtime.version;
            let version = if self.dialect.is_the_v1() {
                format!("{major}.{minor}.{patch}.{build:02}")
            } else {
                format!("{major}.{minor}.{patch}")
            };
            let title = format!("{path} - AutoHotkey v{version}");
            self.desktop().the_script_window_is_named(&title);
        }
        // A desktop that has no window of its own answers the reason and the
        // run goes on. Both dialects make the window of the script here.
        let _ = self.desktop().script_window();
        let partitioned = if self.dialect.policy().parser.the_struct_keyword_is_known {
            Self::partition_inline_modules(statements.as_slice())
        } else {
            None
        };
        let effective_statements = match partitioned {
            Some((inline_mods, main_nodes)) => {
                for (module, nodes) in inline_mods {
                    self.register_module_nodes(&module, nodes);
                }
                Rc::new(main_nodes)
            }
            None => statements,
        };
        // The statements are kept: a callback of the v1 that names a label
        // runs the body of it, and the body is found among these.
        self.the_statements_of_the_script = effective_statements.clone();
        *self.script_labels_cache.borrow_mut() = None;
        let statements = effective_statements.as_slice();
        // The two directives of the targets are read before the first
        // statement runs, the way the fork reads them when it loads the
        // script.
        self.the_directives_of_the_targets_are_read(statements);
        // The functions are collected before the first statement runs, so a
        // script may call a function it defines further down.
        self.collect_functions(statements);
        self.declare_the_modules();
        // The names that the `global` declarations outside of any function
        // declare are global in every function of the script.
        self.collect_the_super_globals(statements);
        // The warnings of the script are computed before the script runs, the
        // way the v2 computes them: the directives are all read, and then the
        // script is checked.
        //
        // Measured on the binary of AutoHotkey v2.0.19: the
        // warning of the unreachable line is given before the first statement
        // runs, and the mode of the "StdOut" writes it to the standard
        // output.
        self.warnings = self.the_warnings_of_the_script(statements);
        // The hotkeys of the v1 are registered when the script loads, and
        // the one that is written in the body of another one is registered
        // too.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // hotkey of the v1 is registered when the script loads, and not when
        // the code that comes before it runs.
        let registered = if self.dialect.policy().parser.the_hotkeys_are_of_the_v2 {
            self.register_the_hotkeys_of_the_v2(statements)
        } else {
            self.register_the_hotkeys_of_the_v1(statements)
        };
        // The socket of the script opens as the auto-execute section
        // starts, the way KeySharp opens it: other scripts can reach this
        // one from the first statement on.
        self.start_the_script_endpoint();
        // Measured on the binary of v2.0.19: `A_LineFile` is the
        // full path of the file that holds the statement that runs, and it is
        // the full path of the script in the main script. The script of this
        // runtime comes from a file when the host gave one, and the name of it
        // is then the path of that file; it comes on the standard input
        // otherwise, and the name of it is the asterisk -- the same name that
        // `A_ScriptFullPath` answers.
        let line_file = match &self.script_path {
            Some(path) => Value::Text(path.clone().into()),
            None => Value::Text("*".into()),
        };
        self.set_global("A_LineFile", line_file);
        // The static variables of the v1 are initialised when the script
        // loads, before the section that runs, in the order they appear
        // in the script.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // the initializer of a static of a function, of a class and of a
        // method runs before the first statement of the script, and the
        // three of them run in the order of the script.
        if self.dialect.the_statics_are_initialised_at_load() {
            self.the_statics_are_initialised_at_load(statements)?;
        }
        // The labels of the script are the scope of the script.
        self.label_scopes.push(Rc::new(the_labels_of(statements)));
        // The thread of the AHK_H is loaded: its names are published to the
        // other threads, and the one that waits for it to begin wakes.
        self.publish_the_names_of_the_script();
        #[cfg(feature = "std")]
        if self.a_thread_of_the_ahk_h && let Some(thread) = &self.h_thread {
            thread.it_started();
        }
        match registered {
            Ok(()) => self.run_block(statements),
            // The desktop cannot watch the keyboard, and the script is told
            // why: a hotkey that is registered and never fires is a hotkey
            // that does not work.
            Err(failure) => Err(RuntimeFailure::Error(failure)),
        }
    }

    /// The static variables of the v1 are initialised when the script loads.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// initializer of a static of a function, of a class and of a method
    /// runs before the first statement of the script, and the three of them
    /// run in the order of the script.
    ///
    /// The value of the static is the value of the moment of the load, and
    /// it is remembered: the function that holds it does not read it again.
    pub(super) fn the_statics_are_initialised_at_load(
        &mut self,
        statements: &[Node],
    ) -> Result<(), RuntimeFailure> {
        // The scope of the script is the scope of the initializers: the
        // value of a static of the v1 is read in the scope of the script.
        for statement in statements {
            match statement {
                Node::FunctionDef(fd) => {
                    self.the_statics_of_a_body_are_initialised(
                        &fd.name,
                        &fd.body,
                        &fd.declarations,
                    )?;
                }
                Node::ClassDef(cd) => {
                    let crate::ast::ClassDefNode {
                        name,
                        methods,
                        properties,
                        nested,
                        ..
                    } = cd.as_ref();
                    // The class object is made when the script loads, and
                    // the static variables of the class are assigned then.
                    let key = name.to_lowercase();
                    if self.classes.contains_key(&key)
                        && self.initialised.borrow_mut().insert(key.clone())
                    {
                        for property in properties {
                            if !property.is_static {
                                continue;
                            }
                            let Some(value) = &property.value else {
                                continue;
                            };
                            let value = self.evaluate(value)?;
                            let Some(class_value) = self.class_value_of(&key) else {
                                continue;
                            };
                            if let Value::Object(object) = class_value {
                                put(&mut object.borrow_mut().properties, &property.name, value);
                            }
                        }
                    }
                    for method in methods {
                        let frame = self.the_name_of_the_method(&key, method);
                        self.the_statics_of_a_body_are_initialised(
                            &frame,
                            &method.body,
                            &method.declarations,
                        )?;
                    }
                    self.the_statics_are_initialised_at_load(nested)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The static variables of the body of a function are initialised.
    ///
    /// The frame is the name of the function, and the body of a function
    /// that the v1 gives a name to is the body of the method.
    pub(super) fn the_statics_of_a_body_are_initialised(
        &mut self,
        frame: &str,
        body: &[Node],
        declarations: &Declarations,
    ) -> Result<(), RuntimeFailure> {
        // The static of the body is a variable of the frame, and the
        // declaration is read when the script is loaded.
        let statics: Vec<&Node> = body
            .iter()
            .filter(|statement| {
                matches!(statement, Node::Declare { scope: DeclareKind::Static, .. })
            })
            .collect();
        if statics.is_empty() {
            return Ok(());
        }
        self.frames.push(Frame {
            name: Text::from_str_slice(frame),
            static_key: Text::from_str_slice(frame),
            line: 0,
            closed_frames: None,
            closure_depth: 0,
            own_scope: None,
            closed_declarations: Vec::new(),
            parameters: Rc::new(BTreeSet::new()),
            force_local: false,
            binding_parameters: false,
            names_of_the_body: Rc::new(the_names_of_the_body_of_the_v1(body)),
        });
        self.declarations.push(Rc::new(declarations.clone()));
        for statement in statics {
            self.execute(statement)?;
        }
        self.declarations.pop();
        self.frames.pop();
        Ok(())
    }

    /// The report of a run that is over.
    ///
    /// The failure of the body is the error of the run, the code the script
    /// asked for is the code of the run, and the functions of the exit run
    /// now: the end is the moment the runtime knows, and it knows it
    /// whatever the reason the script ended.
    pub(super) fn finish_the_run(
        &mut self,
        statements: &[Node],
        outcome: Result<(), RuntimeFailure>,
    ) -> Report {
        // The machine memory of the run (the mirrors of the buffers) does
        // not outlive it: the addresses of a run are not the ones of the
        // next one.
        #[cfg(feature = "std")]
        crate::memory::forget_all();
        let mut error = None;
        let mut error_line = None;
        let mut exit_code = None;
        let mut reload = false;
        match outcome {
            Ok(()) => {}
            Err(RuntimeFailure::Flow(Flow::Break(_)))
            | Err(RuntimeFailure::Flow(Flow::Continue(_))) => {}
            Err(RuntimeFailure::Flow(Flow::Return(_))) => {}
            Err(RuntimeFailure::Flow(Flow::Exit(code))) => exit_code = Some(code),
            // The script asked to run again: the report carries the ask,
            // and the runner of the tree starts the new instance. The
            // old one ends, as the old one of v2 ends.
            Err(RuntimeFailure::Flow(Flow::Reload)) => {
                reload = true;
                exit_code = Some(0);
            }
            // The jump of a `Goto` that leaves the script: the label is not
            // in the scope of the script.
            Err(RuntimeFailure::Flow(Flow::Goto {
                name,
                line,
                computed,
            })) => {
                let failure = if computed {
                    self.the_failure_of_a_computed_jump(&name, statements, line)
                } else {
                    let error = self.the_label_is_not_there(&name, statements, line);
                    RuntimeFailure::Error(error)
                };
                let (message, line) = match failure {
                    RuntimeFailure::Error(error)
                    | RuntimeFailure::Detailed(error, _)
                    | RuntimeFailure::Fatal(error) => (error.message, error.line),
                    _ => (String::new(), line),
                };
                error = Some(message);
                error_line = Some(line);
            }
            Err(RuntimeFailure::Fatal(failure)) => {
                error = Some(failure.message);
                error_line = Some(failure.line);
            }
            Err(RuntimeFailure::Error(failure)) => {
                error = Some(failure.message);
                error_line = Some(failure.line);
            }
            Err(RuntimeFailure::Detailed(failure, _)) => {
                error = Some(failure.message);
                error_line = Some(failure.line);
            }
            Err(RuntimeFailure::Timeout(timeout)) => {
                error = Some(timeout.to_string());
            }
            // A value that was thrown and that no catch took. The line
            // is the line of the `throw` that threw it.
            Err(RuntimeFailure::Thrown(value, line)) => {
                error = Some(thrown_message(&value));
                if line != 0 {
                    error_line = Some(line);
                }
            }
        }
        // A failure that the functions of the error hid is not the error of
        // the run: the script asked for it to be hidden, and it is.
        if self.failure_hidden {
            error = None;
            error_line = None;
        }
        #[cfg(feature = "std")]
        if let Some(ref message) = error
            && (std::env::var_os("AHK_DEBUG_ERRORS").is_some()
                || std::env::var_os("AHK_DEBUG_CALLBACK").is_some())
            {
                eprintln!(
                    "AHK runtime error before OnExit (line {:?}): {}",
                    error_line, message
                );
            }
        // The script has ended. The functions it asked to run at its exit
        // run now: the end is the moment the runtime knows, and it knows
        // it whatever the reason the script ended. A `Script.Exit` of
        // another script gives the reason of its request: the Close of
        // KeySharp, which the exit functions read as any other reason.
        let requested_reason = self.the_exit_reason_of_the_request.take();
        let reason = if error.is_some() {
            "Error"
        } else {
            requested_reason.as_deref().unwrap_or("Exit")
        };
        // The socket of the script is taken away: the peers see it gone.
        self.desktop().stop_script_endpoint();
        let code = exit_code.unwrap_or(0);
        // The script has already stopped: the flag that stops it does not
        // stop the functions of the exit, and the code of the run is the
        // code the script asked with.
        self.exit_requested = None;
        let mut prevented = false;
        let callbacks: Vec<Callback> = core::mem::take(&mut self.exit_callbacks);
        for callback in callbacks {
            let values = [Value::Text(reason.to_string().into()), Value::Int(code as i64)];
            // The v1 names a label as well as a function: the label runs
            // as the body of a hotkey, and the `return` ends it.
            let answer = if let Some(target) = &callback.target {
                self.call_callback_target(target, &values, callback.line)
            } else if self.functions.contains_key(&callback.name.to_lowercase()) {
                self.call_named(&callback.name, &values, callback.line, Route::Written)
            } else {
                let statements = self.the_statements_of_the_script.clone();
                self.run_the_callback_of_the_v1_menu(&callback.name, statements.as_slice(), callback.line)
                    .map(|_| Value::Int(0))
            };
            match answer {
                Ok(answer) => {
                    // A function that answers a number that is not zero
                    // keeps the script alive, and the functions that come
                    // after it are not called.
                    if answer.to_number().unwrap_or(0.0) != 0.0 {
                        prevented = true;
                        break;
                    }
                }
                Err(failure) => {
                    let (message, line) = match failure {
                        RuntimeFailure::Error(error) => (error.message, error.line),
                        RuntimeFailure::Detailed(error, _) => (error.message, error.line),
                        RuntimeFailure::Fatal(error) => (error.message, error.line),
                        RuntimeFailure::Thrown(value, at) => (thrown_message(&value), at),
                        RuntimeFailure::Timeout(timeout) => (timeout.to_string(), 0),
                        RuntimeFailure::Flow(_) => (
                            "the function of the exit left the script in the middle of a block."
                                .to_string(),
                            0,
                        ),
                    };
                    if error.is_none() {
                        error = Some(message);
                        error_line = Some(if line == 0 { callback.line } else { line });
                    } else {
                        // The script had already failed: its failure is the
                        // error of the run, and the failure of the function of
                        // the exit is a note, so that it is not lost.
                        self.note(format!("the function of the exit failed: {message}"));
                    }
                }
            }
        }
        if prevented {
            // The exit was prevented, and the code the script asked for is
            // not the code of the run. This runtime has no way to keep a
            // script alive, so the run ends anyway.
            exit_code = None;
            self.note(
                "a function of the exit asked to keep the script alive, and this runtime ends the script when its statements end.",
            );
        }
        // A function of the exit may ask to stop with a code of its own,
        // and that code is the code of the run.
        if let Some(code) = self.exit_requested {
            exit_code = Some(code);
        }
        // The run of the main thread is over: the threads of the AHK_H it
        // made are asked to stop.
        #[cfg(feature = "std")]
        self.the_threads_of_the_ahk_h_are_stopped();
        #[cfg(feature = "std")]
        let (structured_trace, structured_profile) = match self.trace_recorder.take() {
            Some(rec) => {
                let (tr, pr) = rec.finish();
                (Some(tr), Some(pr))
            }
            None => (None, None),
        };
        #[cfg(not(feature = "std"))]
        let (structured_trace, structured_profile) = (None, None);
        let elapsed_ms = self.elapsed_ms();
        // The script asked to run again: the runner is the one that starts
        // the new instance, and the report tells it to.
        reload = reload || self.the_script_asked_to_run_again();
        Report {
            ok: error.is_none(),
            steps: {
                let mut raw = core::mem::take(&mut self.steps);
                let head = core::mem::replace(&mut self.steps_head, 0);
                if head > 0 && head < raw.len() {
                    raw.rotate_left(head);
                }
                raw.into_iter().map(RecordedStep::into_step).collect()
            },
            slow: core::mem::take(&mut self.slow_steps),
            output: self.the_output_of_the_report(),
            console: core::mem::take(&mut self.console),
            stderr_console: core::mem::take(&mut self.stderr_console),
            warnings: core::mem::take(&mut self.warnings),
            notes: core::mem::take(&mut self.notes),
            error,
            error_line,
            error_stack: core::mem::take(&mut self.the_error_stack),
            exit_code,
            reload,
            elapsed_ms,
            variables: if self.dialect.is_the_v1() {
                self.variables
                    .iter()
                    .map(|(k, v)| {
                        let materialized = match v {
                            Value::Int(_) | Value::Float(_) => {
                                Value::Text(self.the_text_of(v).into())
                            }
                            other => other.clone(),
                        };
                        (k.clone(), materialized)
                    })
                    .collect()
            } else {
                self.variables.clone()
            },
            dialogs: core::mem::take(&mut self.the_boxes_that_answered_themselves),
            threads: core::mem::take(&mut self.the_threads_of_the_report),
            structured_trace,
            structured_profile,
        }
    }

    /// The warnings of the script.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the check
    /// of the unreachable lines is made before the script runs, and the mode
    /// of the "StdOut" writes the warning to the standard output with the
    /// line of it. The tree has no dialog, and the warning goes to the
    /// report.
    pub(super) fn the_warnings_of_the_script(&mut self, statements: &[Node]) -> Vec<crate::warnings::Warning> {
        // The compatibility mode of a `#Requires AutoHotkey` line is read
        // before the script runs, the way the binary reads it at load.
        if self.dialect.policy().runtime.the_v2_1_mode_is_carried {
            for statement in statements {
                if let Node::Directive {
                    name, argument, line,
                } = statement
                {
                    // Only a directive at the top of the main module is
                    // read: a nested one is inside a function body, and
                    // an included one is inlined into the tree by the
                    // runner and named in the comment it left there
                    // (alpha.34).
                    if name.eq_ignore_ascii_case("requires")
                        && !self.included_requirement_lines.contains(line)
                        && let Some(back_compat) =
                            crate::dialect::the_requirement::the_mode_of(argument)
                        {
                            self.back_compat_mode = back_compat;
                        }
                }
            }
        }
        self.modes = crate::warnings::the_modes_of_the_script(
            statements,
            self.dialect,
            self.dialect.policy().parser.the_struct_keyword_is_known,
        );
        // The type of the warning that the tree does not carry yet is named in
        // the report: the script asks for it, and the tree does not give it.
        for kind in crate::warnings::the_types_of_the_script(statements, self.dialect) {
            if !crate::warnings::the_types_that_are_carried().contains(&kind) {
                self.note(format!(
                    "the warnings of the type \"{}\" are not carried by this runtime.",
                    crate::warnings::the_name_of_the_type(kind)
                ));
            }
        }
        let mut warnings = Vec::new();
        // The v2.1-alpha.13 warns when a script file read as UTF-8 has a byte
        // that is not part of a valid sequence: the byte cannot be decoded
        // and the text of the script carries U+FFFD in its place. The host
        // gives the lines of the script with `with_source`, and the warning
        // names the line that carries the replacement character. The runner
        // decodes the file before it parses it, so this check is made on the
        // text that the runtime was given, not on the bytes of a file.
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && self.modes.utf8 != crate::warnings::WarningMode::Off
        {
            let lines: Vec<u32> = self
                .source
                .iter()
                .enumerate()
                .filter(|(_, line)| line.contains('\u{fffd}'))
                .map(|(number, _)| number as u32 + 1)
                .collect();
            for line in lines {
                let warning = crate::warnings::Warning {
                    line,
                    message:
                        "The script contains an invalid UTF-8 byte sequence, replaced with U+FFFD."
                            .to_string(),
                };
                self.warn(warning.line, warning.message.clone(), self.modes.utf8);
                warnings.push(warning);
            }
        }
        // Measured on the binary of AutoHotkey v1.1.37.02 and on
        // the binary of AutoHotkey v2.0.19: the warning of the
        // local that has the name of a global is given when the script is
        // read, and it comes before the warning of the variable that is read
        // and never written.
        if self.modes.local_same_as_global != crate::warnings::WarningMode::Off {
            let mode = self.modes.local_same_as_global;
            for warning in crate::warnings::the_warnings_of_the_locals_that_are_globals(
                statements,
                self.dialect,
            ) {
                self.warn(warning.line, warning.message.clone(), mode);
                warnings.push(warning);
            }
        }
        // Measured on the binary of AutoHotkey v2.0.19: the
        // warning of the variable that is read and never written is given when
        // the script is read, and not when the variable is read.
        // The warning of the variable that is read and never written is
        // the `VarUnset`, and the `UseUnsetLocal` and the `UseUnsetGlobal`
        // are the two halves of it: any of the three that is on gives the
        // warning. The v1 gives this warning when the variable is read,
        // and not when the script is read, so the load keeps only the
        // `VarUnset` for it -- which the v1 never sets.
        let the_unset_mode = if self.dialect.is_the_v1() {
            None
        } else {
            (self.modes.var_unset != crate::warnings::WarningMode::Off)
                .then_some(self.modes.var_unset)
        };
        if let Some(mode) = the_unset_mode {
            for warning in crate::warnings::the_warnings_of_the_variables_that_are_never_written(
                statements,
                self.dialect,
            ) {
                self.warn(warning.line, warning.message.clone(), mode);
                warnings.push(warning);
            }
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // warning of the class that is overwritten comes after the warning of
        // the local that has the name of a global.
        if self.modes.class_overwrite != crate::warnings::WarningMode::Off {
            let mode = self.modes.class_overwrite;
            for warning in
                crate::warnings::the_warnings_of_the_classes_that_are_overwritten(statements)
            {
                self.warn(warning.line, warning.message.clone(), mode);
                warnings.push(warning);
            }
        }
        // Measured on the binary of AutoHotkey v1.1.37.02 and on
        // the binary of AutoHotkey v2.0.19: the warning of the
        // line that never runs comes last.
        if self.modes.unreachable != crate::warnings::WarningMode::Off {
            let mode = self.modes.unreachable;
            for warning in crate::warnings::the_warnings_of_the_script_in(statements, self.dialect) {
                self.warn(warning.line, warning.message.clone(), mode);
                warnings.push(warning);
            }
        }
        warnings
    }

    /// The warning of the script.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the mode
    /// of the "StdOut" writes the warning to the standard output with the
    /// line of it, and the tree has no dialog: the other modes write it to
    /// the report alone.
    pub(super) fn warn(&mut self, line: u32, message: String, mode: crate::warnings::WarningMode) {
        self.warnings.push(crate::warnings::Warning {
            line,
            message: message.clone(),
        });
        if mode == crate::warnings::WarningMode::StdOut {
            self.output
                .push(format!("({line}) : ==> Warning: {message}"));
        }
    }

    /// Warn again about the variable that has no value.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// value of an assignment, the value of an object and the value of a
    /// comparison are materialized twice by the v1, and a variable that has
    /// no value is warned about once for each materialization -- so the
    /// warning of the v1 is twice the warning of the tree in those three
    /// places.
    ///
    /// The value is the node that was read: the warning is said again only
    /// when the value is a name, because the v1 materializes the content of
    /// a variable and not the result of an expression.
    pub(super) fn warn_the_unset_read_again(&mut self, value: &Node) {
        if !self.dialect.is_the_v1() {
            return;
        }
        if !matches!(value, Node::Var { .. }) {
            return;
        }
        if let Some((line, message, mode)) = self.the_warning_of_the_unset_read.take() {
            self.warn(line, message, mode);
        }
    }

    /// The warning of the variable that is read and never written.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the
    /// warning is given before the failure of the run, and the text of it
    /// names the kind of the variable -- "This global variable appears to
    /// never be assigned a value." and "This local variable appears to never
    /// be assigned a value.".
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text of the v1 is one for the two kinds, and the kind is in the text
    /// that names the variable -- "This variable has not been assigned a
    /// value." and "nope  (a global variable)". A local variable that has the
    /// name of a global one says so -- "x  (a local variable with same name
    /// as a global)".
    pub(super) fn warn_about_the_variable_that_has_no_value(&mut self, name: &str, line: u32) {
        // Measured on the binary of AutoHotkey v2.0.19: the
        // warning of the v2 is given when the script is read, and not when the
        // variable is read: the runtime only fails.
        if !self.dialect.policy().runtime.unset_is_blank {
            return;
        }
        let local = !matches!(self.the_scope_of(name), Scope::Global);
        let kind = if local {
            if self.variables.contains_key(&the_key_of(name)) {
                "a local variable with same name as a global"
            } else {
                "a local variable"
            }
        } else {
            "a global variable"
        };
        let mode = if local {
            self.modes.use_unset_local
        } else {
            self.modes.use_unset_global
        };
        if mode == crate::warnings::WarningMode::Off {
            return;
        }
        let message = format!(
            "This variable has not been assigned a value.\n     Specifically: {name}  ({kind})"
        );
        self.warn(line, message.clone(), mode);
        // The warning is kept: the place that materializes the value of the
        // variable twice says it again, the way the v1 does.
        self.the_warning_of_the_unset_read = Some((line, message, mode));
    }

    /// The warning of the environment variable that is accessed.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text of it is "An environment variable is being accessed; see
    /// #NoEnv." and the name of the variable, and it is given when the
    /// environment is accessed.
    pub(super) fn warn_about_the_environment_that_is_accessed(&mut self, name: &str, line: u32) {
        let mode = self.modes.use_env;
        if mode == crate::warnings::WarningMode::Off {
            return;
        }
        let message = format!(
            "An environment variable is being accessed; see #NoEnv.\n     Specifically: {name}"
        );
        self.warn(line, message, mode);
    }

    /// A note for the report: a thing the script should know, and that is
    /// not the error of the run.
    pub fn note(&mut self, note: impl Into<String>) {
        self.notes.push(note.into());
    }

    /// Record a note at most once per run.
    pub(crate) fn note_once(&mut self, note: &str) {
        if !self.notes.iter().any(|existing| existing == note) {
            self.notes.push(note.to_string());
        }
    }

    /// Find the names that the `global` declarations outside of any
    /// function declare.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// declarations are read when the script is loaded -- the CHM of the
    /// v1.1.37.02 (`Functions.htm`, "More About Locals and Globals") says
    /// that the words `local`, `global` and `static` "are processed
    /// immediately when the script launches" -- and a name that one of them
    /// declares outside of any function is global in every function of the
    /// script.
    ///
    /// The walk does not go into the body of a function, of a method or of
    /// a hotkey: a `global` declaration there is the declaration of that
    /// function and not the declaration of the script.
    pub(super) fn collect_the_super_globals(&mut self, statements: &[Node]) {
        if !self.variables.contains_key("a_args") {
            let items: Vec<Value> = self
                .script_args
                .iter()
                .cloned()
                .map(Value::text)
                .collect();
            self.variables
                .insert("a_args".to_string(), crate::classes::array::of_items(items));
        }
        if !self.dialect.is_the_v1() {
            return;
        }
        self.super_globals = the_super_globals_of_the_script(statements);
        self.super_globals.insert("a_args".to_string());
        if !self.script_args.is_empty() {
            self.variables
                .entry("0".to_string())
                .or_insert_with(|| Value::Text(self.script_args.len().to_string().into()));
            for (index, arg) in self.script_args.iter().enumerate() {
                self.variables
                    .entry((index + 1).to_string())
                    .or_insert_with(|| Value::Text(arg.clone().into()));
            }
        }
    }

    /// Find the functions and the classes the script defines, wherever
    /// they are.
    pub(crate) fn collect_functions(&mut self, statements: &[Node]) {
        for statement in statements {
            match statement {
                Node::ClassDef(cd) => {
                    let crate::ast::ClassDefNode {
                        name,
                        extends,
                        methods,
                        properties,
                        accessors,
                        nested,
                        is_struct,
                        fields,
                        pack,
                        ..
                    } = cd.as_ref();
                    let mut table: BTreeMap<String, Rc<CompiledMethod>> = BTreeMap::new();
                    let mut static_table: BTreeMap<String, Rc<CompiledMethod>> = BTreeMap::new();
                    for method in methods {
                        let compiled = CompiledMethod::new(method.clone());
                        if method.is_static {
                            static_table.insert(method.name.to_lowercase(), compiled);
                        } else {
                            table.insert(method.name.to_lowercase(), compiled);
                        }
                    }
                    let mut properties_with_a_getter: BTreeMap<String, AccessDef> = BTreeMap::new();
                    for access in accessors {
                        properties_with_a_getter.insert(access.name.to_lowercase(), access.clone());
                    }
                    // The classes that a class holds are classes of their own.
                    let mut held = Vec::new();
                    for node in nested {
                        if let Node::ClassDef(inner_cd) = node {
                            held.push(inner_cd.name.to_lowercase());
                        }
                    }
                    if name.eq_ignore_ascii_case("numget") {
                        self.numget_shadowed = true;
                    }
                    if table.contains_key("__delete") {
                        self.has_destructors = true;
                    }
                    self.classes.insert(
                        name.to_lowercase(),
                        Class {
                            name: name.clone(),
                            extends: extends.clone(),
                            methods: table,
                            static_methods: static_table,
                            properties: properties.clone(),
                            accessors: properties_with_a_getter,
                            nested: held,
                            is_struct: *is_struct,
                            fields: fields.clone(),
                            pack: *pack,
                        },
                    );
                    self.collect_functions(nested);
                }
                Node::FunctionDef(fd) => {
                    let crate::ast::FunctionDefNode {
                        name,
                        parameters,
                        body,
                        declarations,
                        is_macro,
                        ..
                    } = fd.as_ref();
                    if name.eq_ignore_ascii_case("numget") {
                        self.numget_shadowed = true;
                    }
                    self.functions.insert(
                        name.to_lowercase(),
                        Function::new(
                            name.as_str(),
                            parameters.clone(),
                            body.clone(),
                            declarations.clone(),
                            Vec::new(),
                            None,
                            Vec::new(),
                            *is_macro,
                        ),
                    );
                }
                // A function definition may be the value of an assignment
                // in the v2.1: `f := (g() { return 5 })()`. It is a
                // definition of the run, and it is found here as well.
                Node::Assign { value, .. }
                    if self.dialect.policy().parser.a_function_definition_is_an_expression =>
                {
                    self.collect_a_function_definition_value(value);
                }
                // A definition may be the value of a statement of its own,
                // as `MsgBox (() { return 5 })()`: the parenthesis calls it
                // at once, and the call is the value of the statement.
                Node::Expression { value, .. }
                    if self.dialect.policy().parser.a_function_definition_is_an_expression =>
                {
                    self.collect_a_function_definition_value(value);
                }
                // A definition may be an argument of a call, as
                // `SetTimer(tick() { ... }, 1000)`, and may be called at
                // once there: `MsgBox (() { return 5 })()`.
                Node::Call { arguments, .. }
                    if self.dialect.policy().parser.a_function_definition_is_an_expression =>
                {
                    for argument in arguments {
                        self.collect_a_function_definition_value(argument);
                    }
                }
                Node::Block { body, .. } => self.collect_functions(body),
                Node::LegacyIf(li) => {
                    self.collect_functions(&li.body);
                    self.collect_functions(&li.otherwise);
                }
                Node::If {
                    branches,
                    otherwise,
                    ..
                } => {
                    for branch in branches {
                        self.collect_functions(&branch.tail);
                        self.collect_functions(&branch.body);
                    }
                    self.collect_functions(otherwise);
                }
                Node::Switch { cases, .. } => {
                    for case in cases {
                        self.collect_functions(&case.body);
                    }
                }
                Node::While(w) => self.collect_functions(&w.body),
                Node::Loop(l) => self.collect_functions(&l.body),
                Node::Try(t) => {
                    self.collect_functions(&t.body);
                    for catch in &t.catches {
                        self.collect_functions(&catch.body);
                    }
                    self.collect_functions(&t.otherwise);
                    self.collect_functions(&t.finally);
                }
                Node::For(f) => {
                    if !self.dialect.is_the_v1() {
                        self.collect_named_lambdas_in_node(&f.source, false);
                    }
                    self.collect_functions(&f.body);
                    if let Some(otherwise) = &f.otherwise {
                        self.collect_functions(otherwise);
                    }
                }
                _ => {}
            }
            if !self.dialect.is_the_v1()
                && !matches!(statement, Node::FunctionDef(..) | Node::ClassDef(..))
            {
                self.collect_named_lambdas_in_node(statement, false);
            }
        }
    }

    /// The definition of a function that is the value of a statement or of
    /// an assignment, in the v2.1. The parenthesis may call it at once, so
    /// the value is a call whose target is the definition.
    pub(super) fn collect_a_function_definition_value(&mut self, value: &Node) {
        let value = match value {
            Node::CallValue { target, .. } => &**target,
            other => other,
        };
        if let Node::FunctionDef(fd) = value {
            let crate::ast::FunctionDefNode {
                name,
                parameters,
                body,
                declarations,
                is_macro,
                ..
            } = fd.as_ref();
            self.functions.insert(
                name.to_lowercase(),
                Function::new(
                    name.as_str(),
                    parameters.clone(),
                    body.clone(),
                    declarations.clone(),
                    Vec::new(),
                    None,
                    Vec::new(),
                    *is_macro,
                ),
            );
        }
    }

    /// The functions that are written inside a function.
    ///
    /// v2 knows them when the function is read: a function that is written
    /// inside another one is there before the statement that defines it
    /// runs, and it closes over the scope of the function that has it.
    pub(super) fn collect_the_nested_functions(&mut self, statements: &[Node]) {
        for statement in statements {
            match statement {
                Node::FunctionDef(fd) => {
                    let crate::ast::FunctionDefNode {
                        name,
                        parameters,
                        body,
                        declarations,
                        line,
                        is_macro,
                        ..
                    } = fd.as_ref();
                    let static_key = self.nested_static_key(name, *line);
                    let mut function = Function::new(
                        name.clone(),
                        parameters.clone(),
                        body.clone(),
                        declarations.clone(),
                        self.lexical_scopes(),
                        self.lexical_frames(),
                        self.lexical_declarations(),
                        *is_macro,
                    );
                    Rc::make_mut(&mut function).static_key = static_key;
                    let closure = self.make_a_closure(function.clone());
                    let value = closure_value(&closure, &function, false);
                    self.assign_in_the_scope(name, value);
                }
                Node::Block { body, .. } => self.collect_the_nested_functions(body),
                Node::LegacyIf(li) => {
                    self.collect_the_nested_functions(&li.body);
                    self.collect_the_nested_functions(&li.otherwise);
                }
                Node::If {
                    branches,
                    otherwise,
                    ..
                } => {
                    for branch in branches {
                        self.collect_the_nested_functions(&branch.body);
                    }
                    self.collect_the_nested_functions(otherwise);
                }
                Node::Switch { cases, .. } => {
                    for case in cases {
                        self.collect_the_nested_functions(&case.body);
                    }
                }
                Node::While(w) => self.collect_the_nested_functions(&w.body),
                Node::Loop(l) => self.collect_the_nested_functions(&l.body),
                Node::Try(t) => {
                    self.collect_the_nested_functions(&t.body);
                    for catch in &t.catches {
                        self.collect_the_nested_functions(&catch.body);
                    }
                    self.collect_the_nested_functions(&t.otherwise);
                    self.collect_the_nested_functions(&t.finally);
                }
                Node::For(f) => {
                    if !self.dialect.is_the_v1() {
                        self.collect_named_lambdas_in_node(&f.source, true);
                    }
                    self.collect_the_nested_functions(&f.body);
                    if let Some(otherwise) = &f.otherwise {
                        self.collect_the_nested_functions(otherwise);
                    }
                }
                _ => {}
            }
            if !self.dialect.is_the_v1()
                && !matches!(statement, Node::FunctionDef(..) | Node::ClassDef(..))
            {
                self.collect_named_lambdas_in_node(statement, true);
            }
        }
    }

    /// Hoist named fat-arrow expressions (`f := fact(n) => ...`, `{m: g(x) => ...}`)
    /// into the top-level function table or the current nested function scope.
    /// Does not enter `FunctionDef` or `ClassDef` bodies so nested/class-scoped
    /// arrows stay isolated to their owning frame (measured on v2.0.33 / v2.1-alpha.40).
    pub(super) fn collect_named_lambdas_in_node(&mut self, node: &Node, nested: bool) {
        match node {
            Node::Lambda {
                name,
                parameters,
                body,
                line,
            } => {
                if let Some(fn_name) = name {
                    let body_nodes = vec![Node::Return {
                        value: Some(Box::new((**body).clone())),
                        tail: Vec::new(),
                        line: *line,
                        fat_arrow: true,
                    }];
                    let declarations =
                        crate::parser::the_declarations_of_a_body(&body_nodes, self.dialect)
                            .unwrap_or_default();
                    if nested {
                        let static_key = self.nested_static_key(fn_name, *line);
                        let mut function = Function::new(
                            fn_name.as_str(),
                            parameters.clone(),
                            body_nodes,
                            declarations,
                            self.lexical_scopes(),
                            self.lexical_frames(),
                            self.lexical_declarations(),
                            false,
                        );
                        Rc::make_mut(&mut function).static_key = static_key;
                        let captures = crate::warnings::the_names_that_a_node_reads(body)
                            .iter()
                            .any(|ident| self.the_scope_around_has(ident));
                        let closure = self.make_a_closure(function.clone());
                        let value = closure_value(&closure, &function, captures);
                        self.assign_in_the_scope(fn_name, value);
                    } else {
                        self.functions.insert(
                            fn_name.to_lowercase(),
                            Function::new(
                                fn_name.as_str(),
                                parameters.clone(),
                                body_nodes,
                                declarations,
                                Vec::new(),
                                None,
                                Vec::new(),
                                false,
                            ),
                        );
                    }
                }
                for param in parameters {
                    if let Some(default) = &param.default {
                        self.collect_named_lambdas_in_node(default, nested);
                    }
                }
                self.collect_named_lambdas_in_node(body, nested);
            }
            Node::Assign { value, .. }
            | Node::AssignDynamic { value, .. }
            | Node::Expression { value, .. }
            | Node::Spread { value, .. }
            | Node::Maybe { value, .. }
            | Node::GotoComputed { value, .. } => {
                self.collect_named_lambdas_in_node(value, nested);
            }
            Node::AssignProperty { target, value, .. } => {
                self.collect_named_lambdas_in_node(target, nested);
                self.collect_named_lambdas_in_node(value, nested);
            }
            Node::AssignIndex {
                target,
                index,
                also,
                value,
                ..
            } => {
                self.collect_named_lambdas_in_node(target, nested);
                self.collect_named_lambdas_in_node(index, nested);
                for item in also {
                    self.collect_named_lambdas_in_node(item, nested);
                }
                self.collect_named_lambdas_in_node(value, nested);
            }
            Node::Return {
                value: Some(value), ..
            }
            | Node::Throw {
                value: Some(value), ..
            } => {
                self.collect_named_lambdas_in_node(value, nested);
            }
            Node::Call { arguments, .. }
            | Node::New { arguments, .. }
            | Node::CallDynamic { arguments, .. } => {
                for arg in arguments {
                    self.collect_named_lambdas_in_node(arg, nested);
                }
            }
            Node::CallValue {
                target, arguments, ..
            }
            | Node::ConcatCall {
                target, arguments, ..
            }
            | Node::MethodCall {
                target, arguments, ..
            } => {
                self.collect_named_lambdas_in_node(target, nested);
                for arg in arguments {
                    self.collect_named_lambdas_in_node(arg, nested);
                }
            }
            Node::MethodCallByKey {
                target,
                key,
                arguments,
                ..
            } => {
                self.collect_named_lambdas_in_node(target, nested);
                self.collect_named_lambdas_in_node(key, nested);
                for arg in arguments {
                    self.collect_named_lambdas_in_node(arg, nested);
                }
            }
            Node::ObjectLiteral { items, .. } => {
                for item in items {
                    match item {
                        crate::ast::ObjectItem::Property(_, value)
                        | crate::ast::ObjectItem::Value(value) => {
                            self.collect_named_lambdas_in_node(value, nested);
                        }
                        crate::ast::ObjectItem::LegacyKey(key, value) => {
                            self.collect_named_lambdas_in_node(key, nested);
                            self.collect_named_lambdas_in_node(value, nested);
                        }
                    }
                }
            }
            Node::ArrayLiteral { items, .. } => {
                for item in items.iter().flatten() {
                    self.collect_named_lambdas_in_node(item, nested);
                }
            }
            Node::Binary { left, right, .. } => {
                self.collect_named_lambdas_in_node(left, nested);
                self.collect_named_lambdas_in_node(right, nested);
            }
            Node::Unary { operand, .. } => {
                self.collect_named_lambdas_in_node(operand, nested);
            }
            Node::Ternary {
                condition,
                then,
                otherwise,
                ..
            } => {
                self.collect_named_lambdas_in_node(condition, nested);
                self.collect_named_lambdas_in_node(then, nested);
                self.collect_named_lambdas_in_node(otherwise, nested);
            }
            Node::Group { items, .. } | Node::Legacy { items, .. } => {
                for item in items {
                    self.collect_named_lambdas_in_node(item, nested);
                }
            }
            Node::Index {
                target,
                index,
                also,
                ..
            } => {
                self.collect_named_lambdas_in_node(target, nested);
                self.collect_named_lambdas_in_node(index, nested);
                for item in also {
                    self.collect_named_lambdas_in_node(item, nested);
                }
            }
            Node::Property { target, .. } => {
                self.collect_named_lambdas_in_node(target, nested);
            }
            Node::If { branches, .. } => {
                for branch in branches {
                    self.collect_named_lambdas_in_node(&branch.condition, nested);
                }
            }
            Node::While(w) => {
                self.collect_named_lambdas_in_node(&w.condition, nested);
            }
            Node::Switch { subject, cases, .. } => {
                if let Some(subject) = subject {
                    self.collect_named_lambdas_in_node(subject, nested);
                }
                for case in cases {
                    for expr in &case.values {
                        self.collect_named_lambdas_in_node(expr, nested);
                    }
                }
            }
            Node::Loop(l) => {
                for arg in &l.arguments {
                    self.collect_named_lambdas_in_node(arg, nested);
                }
            }
            _ => {}
        }
    }

    /// The message of a label that is not there.
    ///
    /// Measured on the binary of v1.1.37.02: the complaint of the v1 is
    /// "Target label does not exist.", and the name of the label comes after
    /// it -- the label that a substitution builds and that is empty names
    /// nothing.
    pub(crate) fn the_message_of_a_label_that_is_not_there(&self, name: &str) -> String {
        if !self.dialect.is_the_v1() {
            return format!("Nonexistent label.\n     Specifically: {name}");
        }
        if name.is_empty() {
            return "Target label does not exist.".to_string();
        }
        format!("Target label does not exist.\n     Specifically: {name}")
    }

    /// The failure of a `Goto` that does not find its label.
    ///
    /// Measured on the binary of v2.0.19: a label of another
    /// scope is not found in the current one, and a label of a block that
    /// does not enclose the jump is refused with a failure of its own.
    pub(super) fn the_label_is_not_there(&self, name: &str, scope: &[Node], line: u32) -> RuntimeError {
        if the_labels_of(scope)
            .iter()
            .any(|label| label.eq_ignore_ascii_case(name))
        {
            return RuntimeError {
                message: self
                    .dialect
                    .the_refusal_of_a_jump_into_a_block()
                    .to_string(),
                line,
            };
        }
        RuntimeError {
            message: format!("Label not found in current scope.\n     Specifically: {name}"),
            line,
        }
    }

    /// Whether the jump leaves a `finally` block that is running.
    pub(super) fn the_jump_leaves_a_finally(&self, name: &str) -> bool {
        let Some(labels) = self.finally_labels.last() else {
            return false;
        };
        !labels.iter().any(|label| label.eq_ignore_ascii_case(name))
    }

    /// The failure of a jump whose label is computed, when the blocks that
    /// enclose the jump do not give it a place.
    ///
    /// Measured on the binary of v2.0.19: a label that is not in
    /// the scope is an `Error` with "Label not found in current scope." and the
    /// name in the `Extra`, and a label that is in the scope but in a block
    /// that does not enclose the jump is "A Goto must not jump into a block
    /// that doesn't enclose it.". Both are thrown and a catch takes them.
    pub(super) fn the_failure_of_a_computed_jump(
        &self,
        name: &str,
        scope: &[Node],
        line: u32,
    ) -> RuntimeFailure {
        if the_labels_of(scope)
            .iter()
            .any(|label| label.eq_ignore_ascii_case(name))
        {
            return RuntimeFailure::Error(RuntimeError {
                message: self
                    .dialect
                    .the_refusal_of_a_jump_into_a_block()
                    .to_string(),
                line,
            });
        }
        RuntimeFailure::Detailed(
            RuntimeError {
                message: "Label not found in current scope.".to_string(),
                line,
            },
            Detail {
                what: String::new(),
                extra: name.to_string(),
            },
        )
    }

    /// Whether the name is a label or a function of the script.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the callback of an
    /// item of a menu has to name a label or a function of the script, and
    /// the name of neither of them does not know its case. A label that is
    /// written inside a function is a label of the script too: the v1
    /// accepts it as the callback of an item of a menu.
    pub fn has_the_target_of_a_menu(&self, name: &str) -> bool {
        let key = name.to_lowercase();
        if self.functions.contains_key(&key) {
            return true;
        }
        let mut cache = self.script_labels_cache.borrow_mut();
        let labels = cache.get_or_insert_with(|| {
            the_labels_of_the_script(&self.the_statements_of_the_script)
                .into_iter()
                .map(|label| label.to_lowercase())
                .collect()
        });
        labels.contains(&key)
    }

    /// Whether the scope that runs holds the label.
    ///
    /// Measured on the binary of v2.0.19: the label is asked
    /// in the scope that runs, and the name of a label does not know its
    /// case.
    ///
    /// The action of a hotkey of the v1 is the name of a label of the
    /// SCRIPT, and the script is the scope of the label while the hotkey
    /// is dispatched: the label is not looked for in the scope of the
    /// function that was running when the hotkey was pressed.
    pub fn has_label(&self, name: &str) -> bool {
        let scope = if self.a_hotkey_is_being_dispatched {
            self.label_scopes.first()
        } else {
            self.label_scopes.last()
        };
        let Some(scope) = scope else {
            return false;
        };
        scope.iter().any(|label| label.eq_ignore_ascii_case(name))
    }

    /// Run a block of statements, and give the line of the caller back.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `op-null-assign.ahk`) and on the notes of v2.1-alpha: the
    /// `A_LineNumber` of the arguments of a call is the line of the call, and
    /// the body that the call runs has a line of its own -- the getter of a
    /// property that the arguments read may leave its line behind, and the
    /// argument after it has to see the line of the statement of the caller.
    pub(super) fn run_block(&mut self, statements: &[Node]) -> Result<(), RuntimeFailure> {
        if statements.is_empty() {
            return Ok(());
        }
        let caller_line = self.current_line;
        let answer = self.run_the_statements_of_a_block(statements);
        self.current_line = caller_line;
        answer
    }

    pub(super) fn run_the_statements_of_a_block(&mut self, statements: &[Node]) -> Result<(), RuntimeFailure> {
        self.run_the_statements_of_a_block_from(statements, 0)
    }

    /// Run the statements of a block, and go on at the statement that is
    /// named.
    ///
    /// The `from` is the place of the statement that runs first: the jump
    /// of a hotkey of the v1 goes on at the label of the script, and the
    /// script of the thread of the hotkey goes on from there.
    pub(super) fn run_the_statements_of_a_block_from(
        &mut self,
        statements: &[Node],
        from: usize,
    ) -> Result<(), RuntimeFailure> {
        let mut index = from;
        while index < statements.len() {
            let statement = &statements[index];
            self.interrupt_lines = self.interrupt_lines.saturating_add(1);
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the `A_LineNumber` is the line of the statement that runs, and
            // the tree did not write it.
            self.current_line = Some(statement.line());
            // The diagnostic of a slow script: the statements that take
            // longer than the threshold are named, with the time of each
            // one. It is off when `AHK_SLOW` is not there.
            let slow = self.slow_threshold;
            let started = if slow > 0 {
                Some(self.now_ms())
            } else {
                None
            };
            // A failure of the statement is given to the functions that
            // asked to see it, before the stack unwinds: one of them may
            // say that the thread continues.
            let outcome = self.execute(statement);
            // The stack of the first failure is captured here, while the
            // frames are still on the run: after the unwind they are gone,
            // and the dialog would have no stack to show.
            if self.the_error_stack.is_none()
                && matches!(
                    outcome,
                    Err(RuntimeFailure::Fatal(_))
                        | Err(RuntimeFailure::Error(_))
                        | Err(RuntimeFailure::Detailed(..))
                        | Err(RuntimeFailure::Thrown(..))
                        | Err(RuntimeFailure::Timeout(_))
                )
            {
                self.the_error_stack = Some(self.the_stack());
            }
            if let Some(started) = started {
                let elapsed = self.now_ms().saturating_sub(started);
                #[cfg(feature = "std")]
                if elapsed >= slow {
                    eprintln!(
                        "SLOW {} ms line {} op {}",
                        elapsed,
                        statement.line(),
                        op_name_in(statement, self.dialect)
                    );
                }
                #[cfg(not(feature = "std"))]
                let _ = elapsed;
            }
            match outcome {
                Ok(()) => {}
                // The jump of a `Goto` is not a failure: the run goes on at
                // the label when this block holds it, and it goes out of
                // the block when it does not.
                Err(RuntimeFailure::Flow(Flow::Goto {
                    name,
                    line,
                    computed,
                })) => match the_place_of_the_label(statements, &name) {
                    Some(place) => index = place,
                    None => {
                        return Err(RuntimeFailure::Flow(Flow::Goto {
                            name,
                            line,
                            computed,
                        }));
                    }
                },
                // A failure that no catch takes goes out at once.
                Err(failure @ RuntimeFailure::Fatal(_)) => return Err(failure),
                Err(failure) => match self.ask_the_error_callbacks(&failure) {
                    // The thread continues: the statement that failed is
                    // over, and the failure is not the error of the run.
                    TheError::Continues => {}
                    // The failure is hidden, and the thread ends.
                    TheError::Hidden => {
                        self.failure_hidden = true;
                        // The place of the failure names itself in the note:
                        // a script that catches its errors leaves the reader
                        // nothing else to find the line with.
                        let place = self
                            .frames
                            .last()
                            .map(|frame| {
                                if frame.name.is_empty() {
                                    format!("line {}", frame.line)
                                } else {
                                    format!("{}, line {}", frame.name, frame.line)
                                }
                            })
                            .unwrap_or_else(|| format!("line {}", self.auto_execute_line));
                        self.note(format!(
                            "the functions of the error hid the failure at ({}): {}",
                            place,
                            the_message_of(&failure)
                        ));
                        return Err(failure);
                    }
                    TheError::Goes => return Err(failure),
                },
            }
            // The messages of the machine are answered between the
            // statements of the script, wherever the statements are.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02: the v1
            // peeks between the commands, and a function of the script is
            // a command -- the hotkey that is pressed while a function
            // computes runs at once, and not when the function ends.
            self.the_machine_is_pumped(statements)?;
            // The body of a hotkey of the v1 may jump to a label of the
            // script, and the jump goes on at the label.
            if let Some(jump) = self.the_jump_the_pump_asked_for.take() {
                match jump {
                    RuntimeFailure::Flow(Flow::Goto {
                        name,
                        line,
                        computed,
                    }) => match the_place_of_the_label(statements, &name) {
                        Some(place) => index = place,
                        None => {
                            return Err(RuntimeFailure::Flow(Flow::Goto {
                                name,
                                line,
                                computed,
                            }));
                        }
                    },
                    other => return Err(other),
                }
            }
            // Measured on the binary of AutoHotkey v1.1.37.02 the section of the script that runs ends at
            // the first hotkey or at the first hotstring of the v1, and
            // the hotkey itself is registered when the script loads.
            if self.the_section_that_runs()
                && self.dialect.policy().parser.the_section_that_runs_ends_at_the_hotkey
                && self.the_statement_ends_the_section(statement)
            {
                return Ok(());
            }
            // A script that asked to stop, stops at the end of the
            // statement it asked in.
            if let Some(code) = self.exit_requested {
                return Err(RuntimeFailure::Flow(Flow::Exit(code)));
            }
            // A script that asked to run again ends here: the new instance
            // is the one that carries on, and the old one must not run the
            // statements that come after the ask. Measured on the binary of
            // v2.0.33.
            if self.reload_requested {
                return Err(RuntimeFailure::Flow(Flow::Reload));
            }
            index += 1;
        }
        Ok(())
    }

    /// The messages of the machine are answered between the statements of
    /// the script.
    ///
    /// The timers of the script, the callbacks it posted, the messages of
    /// its windows, the events of the COM and the hotkeys that fired all
    /// run between the statements, and they run wherever the statements
    /// are: a function of the script is a command of it, and the v1 peeks
    /// between the commands.
    ///
    /// The `Thread, Interrupt` sets the window of the interruption: the
    /// interruptions run only when the thread is interruptible.
    ///
    /// The pump does not run while the pump runs: the body of a timer, of
    /// a handler and of a hotkey asks for it again, and the ask is
    /// refused.
    /// Whether the script has any registered timer, hotkey, GUI, message
    /// handler, menu callback, tray menu, or COM event sink that requires
    /// pumping between every statement.
    #[inline]
    pub(super) fn has_active_pump_sources(&self) -> bool {
        !self.timers.is_empty()
            || !self.posted_callbacks.is_empty()
            || !self.hotkeys.is_empty()
            || !self.guis.is_empty()
            || !self.message_handlers.is_empty()
            || !self.message_handlers_of_a_window.is_empty()
            || !self.legacy_message_handlers.is_empty()
            || !self.the_events_that_wait.is_empty()
            || self.the_callback_of_a_menu_that_is_waiting.is_some()
            || self.tray_menu.is_some()
            || self.com_events_connected
    }

    pub(crate) fn mark_com_events_connected(&mut self) {
        self.com_events_connected = true;
    }

    #[inline]
    pub(super) fn the_machine_is_pumped(&mut self, statements: &[Node]) -> Result<(), RuntimeFailure> {
        if self.in_the_pump
            || self.callbacks_running > 0
            || self.in_the_body_of_a_hotkey
        {
            return Ok(());
        }
        // In compute-only scripts without any timers, GUIs, hotkeys, message
        // handlers, or COM sinks, avoid invoking Win32 `PeekMessageW` and clock
        // reads on every statement: pump the first 64 statements eagerly (so
        // short tests see immediate events) and every 1024th statement thereafter.
        if !self.has_active_pump_sources()
            && self.steps_taken > 64
            && (self.steps_taken & 1023) != 0
        {
            return Ok(());
        }
        // The window of the interruption.
        //
        // The v1: the window is the window of the current thread, and the
        // thread that is inside it is not interrupted -- the timers and the
        // hotkeys wait for it to end. The window opens again at every pump.
        //
        // The v2: the window is the window of the threads that start later
        // -- `Thread "Interrupt", 400` is the window of the threads that
        // start after it, and not the window of the thread that sets it --
        // and the current thread is not interrupted by it. Measured on the
        // binary of v2.0.33 (the headless build): the timer interrupts a
        // thread that is busy, with and without a window.
        if self.dialect.is_the_v1() {
            let state = self.the_thread_state();
            if state.uninterruptible_ms <= 0
                && state.uninterruptible_lines <= 0
                && self.the_callback_of_a_menu_that_is_waiting.is_none()
                && self.the_events_that_wait.is_empty()
                && self.posted_callbacks.is_empty()
                && self.steps_taken > 16
                && (self.steps_taken & 15) != 0
            {
                return Ok(());
            }
            if !self.the_thread_is_interruptible() {
                return Ok(());
            }
            self.interrupt_last_ms = self.now_ms();
            self.interrupt_lines = 0;
        }
        self.in_the_pump = true;
        let answer = self.the_machine_is_pumped_now(statements);
        self.in_the_pump = false;
        answer
    }

    /// The messages of the machine, answered.
    pub(super) fn the_machine_is_pumped_now(
        &mut self,
        statements: &[Node],
    ) -> Result<(), RuntimeFailure> {
        crate::hotkeys::answer_pending_hotif(self);
        // The timers of the script run between its statements.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the thread that
        // is critical is not interrupted -- the timer waits for it to end.
        // The message of the timer arrives all the same, and the timer runs
        // when the thread is not critical any more.
        //
        // Measured on the binary of v2.0.33 (the headless build): the
        // timers do not run while the thread is critical either.
        if !self.the_thread_is_critical() {
            self.run_timers(statements)?;
            // The callbacks the script posted run between the statements,
            // the way the timers do.
            self.run_posted_callbacks()?;
        }
        // The events of the window of the script (the messages of
        // `OnMessage`, the clicks of the controls) are answered between
        // the statements, the way the timers.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the critical
        // thread does not stop the machine: the procedure of the window of
        // the script is the one of the machine, and it runs on the thread of
        // the script. The messages of the machine are answered while the
        // thread is critical, and the window of the script keeps working.
        self.the_events_are_answered(statements, 0)
            .map_err(RuntimeFailure::Error)?;
        // The events of the COM arrive between the statements of the
        // script.
        self.run_the_events_of_the_com(0)?;
        // The hotkeys of the script run between its statements: the v1
        // peeks between the commands, and a function of the script is a
        // command. A hotkey runs with the scope of the script and not
        // with the scope of the function that was running.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02 the body of a hotkey of the v1 may jump to a
        // label of the script, and the jump goes on at the label.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the hotkey
        // waits for the thread that is critical to end.
        //
        // Measured on the binary of v2.0.33 (the headless build): the
        // hotkeys wait for the thread that is critical to end as well.
        if self.the_thread_is_critical()
            || self.hotkeys_are_not_watched
            || self.a_hotkey_is_being_dispatched
        {
            return Ok(());
        }
        self.a_hotkey_is_being_dispatched = true;
        let script = self.the_statements_of_the_script.clone();
        let answer = crate::hotkeys::run_fired(self, script.as_slice());
        self.a_hotkey_is_being_dispatched = false;
        match answer {
            Ok(()) => Ok(()),
            Err(RuntimeFailure::Flow(Flow::Goto {
                name,
                line,
                computed,
            })) => {
                // The jump is left for the loop of the statements: the pump
                // is between the statements, and the loop is the one that
                // goes on at the label.
                if self.the_jump_the_pump_asked_for.is_none() {
                    self.the_jump_the_pump_asked_for =
                        Some(RuntimeFailure::Flow(Flow::Goto {
                            name,
                            line,
                            computed,
                        }));
                }
                Ok(())
            }
            Err(failure) => {
                if self.dialect.policy().parser.the_hotkeys_are_of_the_v2 {
                    let message = match &failure {
                        RuntimeFailure::Error(error) => error.message.clone(),
                        RuntimeFailure::Detailed(error, _) => error.message.clone(),
                        RuntimeFailure::Fatal(error) => error.message.clone(),
                        _ => "hotkey callback failed".to_string(),
                    };
                    self.note(format!("hotkey runtime error: {message}"));
                    Ok(())
                } else {
                    Err(failure)
                }
            }
        }
    }

    /// Execute the body of a declarative v2/v2.1 hotkey in its own function-like
    /// frame so `static` variables persist across firings and `ThisHotkey` is bound.
    pub(crate) fn run_the_v2_body_of_a_hotkey(
        &mut self,
        hotkey_name: &str,
        line: u32,
        body: &[Node],
    ) -> Result<(), RuntimeFailure> {
        let was_in_the_body = self.in_the_body_of_a_hotkey;
        self.in_the_body_of_a_hotkey = true;
        let saved_scopes = core::mem::take(&mut self.scopes);
        let scope_cell = self.take_scope();
        scope_cell
            .borrow_mut()
            .push_unique(the_lower_text("ThisHotkey"), Value::Text(hotkey_name.into()));
        self.scopes.push(scope_cell);
        let declarations = crate::parser::the_declarations_of_a_body(body, self.dialect)
            .unwrap_or_default();
        let frame_key = Text::from_str_slice(&format!("__hotkey_{line}_{}", hotkey_name.to_lowercase()));
        self.frames.push(Frame {
            name: frame_key.clone(),
            static_key: frame_key,
            line,
            closed_frames: None,
            closure_depth: 0,
            own_scope: Some(0),
            closed_declarations: Vec::new(),
            parameters: Rc::new(BTreeSet::from(["thishotkey".to_string()])),
            names_of_the_body: Rc::new(the_names_of_the_body_of_the_v1(body)),
            force_local: false,
            binding_parameters: false,
        });
        self.declarations.push(Rc::new(declarations));
        self.label_scopes.push(Rc::new(the_labels_of(body)));
        let answer = self.run_block(body);
        self.label_scopes.pop();
        self.frames.pop();
        self.declarations.pop();
        self.pop_and_recycle_scope();
        self.scopes = saved_scopes;
        self.in_the_body_of_a_hotkey = was_in_the_body;
        match answer {
            Err(RuntimeFailure::Flow(Flow::Return(_))) => Ok(()),
            other => other,
        }
    }

    /// The body of a hotkey of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// body of a hotkey runs with the scope of the script, and the `return`
    /// of it ends the thread of the hotkey and not the script.
    pub(crate) fn run_the_body_of_a_hotkey(&mut self, body: &[Node]) -> Result<(), RuntimeFailure> {
        let was_in_the_body = self.in_the_body_of_a_hotkey;
        self.in_the_body_of_a_hotkey = true;
        // The body of a hotkey runs with the scope of the script: the v1
        // runs it in a thread of its own, and the variables of that thread
        // are the variables of the script.
        //
        // The scopes of the call are put away while the body runs: the
        // body must not write into the locals of the function that was
        // running when the hotkey was pressed.
        let scopes = core::mem::take(&mut self.scopes);
        let answer = self.run_block(body);
        // The jump of the body of the hotkey goes on at the label of the
        // script, and the script of the thread of the hotkey goes on from
        // there: the script of the main thread does not jump, and the loop
        // that was running goes on with its turns.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the hotkey
        // runs in a thread of its own, and the `Goto` of that thread jumps
        // the thread and not the script.
        let answer = match answer {
            Err(RuntimeFailure::Flow(Flow::Goto {
                name,
                line,
                computed,
            })) => self.the_jump_of_the_hotkey_goes_on_at_the_label(&name, line, computed),
            other => other,
        };
        self.scopes = scopes;
        self.in_the_body_of_a_hotkey = was_in_the_body;
        match answer {
            // The `return` ends the hotkey, and the script goes on.
            Err(RuntimeFailure::Flow(Flow::Return(_))) => Ok(()),
            other => other,
        }
    }

    /// The jump of the body of a hotkey goes on at the label of the
    /// script.
    ///
    /// The v1 runs the body of a hotkey in a thread of its own, and the
    /// thread jumps: the script of the main thread does not jump, and the
    /// loop that was running when the hotkey was pressed goes on with its
    /// turns.
    pub(super) fn the_jump_of_the_hotkey_goes_on_at_the_label(
        &mut self,
        name: &str,
        line: u32,
        computed: bool,
    ) -> Result<(), RuntimeFailure> {
        let statements = self.the_statements_of_the_script.clone();
        let Some(place) = the_place_of_the_label(statements.as_slice(), name) else {
            // The label is not there: the jump fails, and the failure is
            // the one of the jump.
            return Err(RuntimeFailure::Flow(Flow::Goto {
                name: name.to_string(),
                line,
                computed,
            }));
        };
        // The script goes on at the label, and the `return` of it ends the
        // thread of the hotkey.
        match self.run_the_statements_of_a_block_from(&statements, place) {
            Ok(()) => Ok(()),
            Err(RuntimeFailure::Flow(Flow::Return(_))) => Ok(()),
            other => other,
        }
    }

    /// Whether the runtime is running the section of the script that runs.
    ///
    /// The body of a hotkey of the v1 runs with the scope of the script, and
    /// it is not the section: the section does not end there.
    pub(super) fn the_section_that_runs(&self) -> bool {
        self.scopes.is_empty() && !self.in_the_body_of_a_hotkey
    }

    /// Whether the statement ends the section of the script that runs.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// section of the v1 ends at the first hotkey or at the first
    /// hotstring, and the code that comes after it does not run.
    pub(super) fn the_statement_ends_the_section(&self, statement: &Node) -> bool {
        match statement {
            Node::HotkeyDefinition { .. } => true,
            Node::LegacyCall { name, .. } => name == "hotstring",
            _ => false,
        }
    }

    /// The `try` of the dialect: the block is guarded, the catches take
    /// the values that were thrown, the `else` runs when nothing was
    /// thrown, and the `finally` always runs.
    pub(super) fn run_try(
        &mut self,
        body: &[Node],
        catches: &[crate::ast::Catch],
        otherwise: &[Node],
        finally: &[Node],
    ) -> Result<(), RuntimeFailure> {
        // `try { ... } finally { ... }` without a `catch` does not catch errors:
        // measured on v2.0.33, `OnError` runs at the failure site before `finally`
        // executes during unwind (and returning -1 continues inside `try`).
        let guards_errors = !catches.is_empty() || finally.is_empty();
        if guards_errors {
            self.try_active += 1;
        }
        let mut failure = self.run_block(body).err();
        if guards_errors {
            self.try_active -= 1;
        }
        let is_recursion_limit = matches!(
            failure.as_ref(),
            Some(RuntimeFailure::Error(error)) if error.message == "Function recursion limit exceeded."
        );
        let mut taken = false;
        // The value that the catch sees: the error of the runtime is an
        // object of the class `error`, and a thrown value is the value
        // itself. Recursion limit (`ExitApp`) bypasses `try/catch` (measured on
        // v2.0.33).
        let thrown = if is_recursion_limit {
            None
        } else {
            match failure.as_ref() {
                Some(RuntimeFailure::Error(error)) => Some(self.error_value(error)),
                Some(RuntimeFailure::Detailed(error, detail)) => {
                    Some(self.error_value_with(error, detail))
                }
                Some(RuntimeFailure::Thrown(value, _)) => Some(value.clone()),
                _ => None,
            }
        };
        // A refusal that a catch took is not travelling any more: the
        // condition that comes after it is not one that reports a failure.
        self.the_refusal_of_a_native_name = false;
        if let Some(value) = thrown {
            for catch in catches {
                let takes = match self.catch_takes(catch, &value) {
                    Ok(takes) => takes,
                    Err(err) => {
                        failure = Some(err);
                        break;
                    }
                };
                if !takes {
                    continue;
                }
                taken = true;
                if let Some(variable) = &catch.variable {
                    self.assign(variable, value.clone());
                }
                // The `throw` without a value throws again what this catch
                // took.
                let before = self.caught_value.replace(value);
                let result = self.run_block(&catch.body);
                self.caught_value = before;
                failure = result.err();
                break;
            }
        }
        if !taken && failure.is_none() {
            // Nothing was thrown: the `else` runs.
            failure = self.run_block(otherwise).err();
        }
        // The `finally` always runs, and the failure it leaves is the one
        // that is left. The labels of the block are the ones a jump may
        // reach from it: a jump that leaves the block is refused, the way v2
        // refuses it.
        self.finally_labels.push(the_labels_of(finally));
        let in_finally = self.run_block(finally);
        self.finally_labels.pop();
        if let Err(other) = in_finally {
            failure = Some(other);
        }
        // The `try` that has no `catch` swallows the failure of the block,
        // and the script goes on -- but only when it has no `finally` either.
        //
        // Measured on the binary of v2.0.33: the `try` of the v2 that has
        // no `catch` swallows the failure of the block -- the `try
        // FileDelete "a file that is not there"` of a script of the v2
        // leaves the script running, and the failure is not the error of
        // the run. A `try` that has a `finally` lets the failure out: the
        // `finally` runs, and the script ends with the failure. A value
        // that the script threw is not swallowed by it either: the `try
        // throw "a value"` of a script of the v2 ends the script with
        // "Unhandled exception.".
        //
        // Measured on the binary of v1.1.37.02: the `Try` of the v1 that
        // has no `Catch` swallows the failure and the script goes on -- the
        // `Try x := new C()` of a script of the v1, whose constructor
        // throws, and the statements after it run. The `Throw` of the v1
        // throws a value, and the `Try` of the v1 swallows it too.
        if catches.is_empty() && finally.is_empty() && !is_recursion_limit {
            let swallowed = match &failure {
                Some(RuntimeFailure::Error(_)) | Some(RuntimeFailure::Detailed(_, _)) => true,
                Some(RuntimeFailure::Thrown(value, _)) => {
                    self.dialect.is_the_v1()
                        || self
                            .the_class_of_a_catch_takes("error", value)
                            .unwrap_or(false)
                }
                _ => false,
            };
            if swallowed {
                return Ok(());
            }
        }
        match failure {
            Some(failure) => Err(failure),
            None => Ok(()),
        }
    }

    /// Whether the catch takes the value that was thrown.
    ///
    /// The class of the catch is a name: `any` takes everything, `error`
    /// takes the errors of the runtime, and a class of the script takes the
    /// objects of that class and of the classes that extend it.
    pub(super) fn catch_takes(
        &self,
        catch: &crate::ast::Catch,
        value: &Value,
    ) -> Result<bool, RuntimeFailure> {
        // Measured on the binary of v2.1-alpha.39: a catch may name more than
        // one class -- the `catch TargetError, IndexError` takes the values of
        // both -- and the catch takes the value when one of its classes does.
        for name in core::iter::once(&catch.class).chain(catch.also.iter()) {
            if self.the_class_of_a_catch_takes(name, value)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the class that a catch names takes the value that was thrown.
    pub(super) fn the_class_of_a_catch_takes(
        &self,
        name: &str,
        value: &Value,
    ) -> Result<bool, RuntimeFailure> {
        let class = name.to_lowercase();
        if class == "any" {
            return Ok(true);
        }
        if class == "error" {
            // Measured on the binary of v2.0.19: a catch that
            // names no class takes every error of the runtime. The errors
            // are a tree of classes, and every one of them is an `Error`,
            // including user classes that extend `Error` (or any subclass).
            let Value::Object(object) = value else {
                return Ok(false);
            };
            let mut current = object.borrow().class.clone();
            let mut visited = BTreeSet::new();
            loop {
                if crate::classes::error::is_a_class(&current)
                    || (self.dialect.is_keysharp()
                        && crate::classes::error::is_a_ks_class(&current))
                {
                    return Ok(true);
                }
                if !visited.insert(current.to_lowercase()) {
                    return Ok(false);
                }
                match self.classes.get(&current.to_lowercase()) {
                    Some(definition) => match &definition.extends {
                        Some(base) => current = base.clone(),
                        None => return Ok(false),
                    },
                    None => return Ok(false),
                }
            }
        }
        // A class of the script. A class that the tree does not know is a
        // question it cannot answer, and it says so.
        let known = self.classes.contains_key(&class)
            || crate::classes::is_type(&class)
            || (self.dialect.is_keysharp() && crate::classes::error::is_a_ks_class(&class))
            || class == "object";
        if !known {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "the class of a catch is not a class of this runtime: {}",
                    name
                ),
                line: 0,
            }));
        }
        Ok(self.value_has_class(value, &class))
    }

    /// Whether the value is an object of the class, or of one that extends
    /// it.
    pub(super) fn value_has_class(&self, value: &Value, class: &str) -> bool {
        let Value::Object(object) = value else {
            return false;
        };
        let mut name = object.borrow().class.clone();
        let mut visited = BTreeSet::new();
        loop {
            if name.eq_ignore_ascii_case(class) {
                return true;
            }
            if !visited.insert(name.to_lowercase()) {
                return false;
            }
            match self.classes.get(&name.to_lowercase()) {
                Some(definition) => match &definition.extends {
                    Some(base) => name = base.clone(),
                    None => return false,
                },
                None => match crate::classes::error::the_base_of(&name).or_else(|| {
                    self.dialect
                        .is_keysharp()
                        .then(|| crate::classes::error::the_ks_base_of(&name))
                        .flatten()
                }) {
                    Some(parent) => name = parent.to_string(),
                    None => return false,
                },
            }
        }
    }

    /// The error of the runtime as a value: an object of the class `error`,
    /// the way v2 hands it to a catch.
    pub(super) fn error_class_of(&self, message: &str, what: &str) -> &'static str {
        if message == "Invalid parameter(s)." && what.eq_ignore_ascii_case("Mod") {
            return "TypeError";
        }
        if message == "Invalid parameter(s)."
            && (what.eq_ignore_ascii_case("Menu.Prototype.Add")
                || what.eq_ignore_ascii_case("Menu.Prototype.Insert"))
        {
            return "Error";
        }
        if self.dialect.is_keysharp()
            && matches!(
                message,
                "Too few parameters passed to function."
                    | "Missing a required parameter."
                    | "A required parameter was omitted or unset."
            )
        {
            return "ArgumentError";
        }
        crate::classes::error::the_class_of(message)
    }

    pub(super) fn error_value(&self, error: &RuntimeError) -> Value {
        crate::classes::error::error_value_of(
            self.error_class_of(&error.message, ""),
            &error.message,
            "",
            "",
            error.line,
            self.script_path().unwrap_or(""),
            &self.the_stack(),
            crate::classes::error::the_number_of_the_error(&error.message),
        )
    }

    /// The error of the runtime as a value, with the detail of it.
    ///
    /// The detail is the name of the thing that raised the failure, and
    /// the detail that goes with it.
    pub(super) fn error_value_with(&self, error: &RuntimeError, detail: &Detail) -> Value {
        let class = self.error_class_of(&error.message, &detail.what);
        crate::classes::error::error_value_of(
            class,
            &error.message,
            &detail.what,
            &detail.extra,
            error.line,
            self.script_path().unwrap_or(""),
            &self.the_stack(),
            crate::classes::error::the_number_of_the_error(&error.message),
        )
    }

    /// The stack of an error, the way v2 writes it.
    ///
    /// Measured on the binary of v2.0.19: every frame is a
    /// line of its own -- the file, the line, the name of the frame and
    /// the source of the line -- and the last line names the section
    /// that starts the script.
    ///
    /// The script of the runner has no file of its own, and the file of
    /// every frame is empty.
    pub(crate) fn the_stack(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        for frame in self.frames.iter().rev() {
            lines.push(self.the_line_of_a_frame(&frame.name, frame.line));
        }
        lines.push(self.the_line_of_a_frame("", self.auto_execute_line));
        lines.push("> Auto-execute".to_string());
        lines.join("\n")
    }

    /// The line of a frame of the stack.
    ///
    /// The file of the script goes before the line when the host gave one,
    /// the way v2 names the file of every frame. The file of a frame is
    /// the file the code of the frame came from: a function that a module
    /// defines answers the file of the module, and a line of the script
    /// that came from an included file answers the file of the include
    /// (measured on v2.1-alpha.40: the stack of an error names the file of
    /// every frame, and the file of a frame inside an `#Import`ed library
    /// is the file of the library).
    pub(super) fn the_line_of_a_frame(&self, name: &str, line: u32) -> String {
        let (file, shown, text_line) = self.the_file_of_a_frame(name, line);
        format!(
            "{file} ({shown}) : [{name}] {}",
            self.the_source_of_the_frame(&file, text_line)
        )
    }

    /// The file, the line the script wrote, and the line of the whole
    /// source that a frame of the stack names.
    ///
    /// The line of a frame of the script is the flattened line of the
    /// whole source: the file of it is the file of the include that line
    /// came from when there is one, and the line the script wrote is the
    /// original one -- an include shifts the lines of the main file behind
    /// it, so the two come apart. The line of a frame of a module is a
    /// line of the file of the module, and the class prefix of the name of
    /// the frame names the module the code came from
    /// (`UIA.Viewer.Prototype.CaptureCycle` names `UIA`).
    pub(super) fn the_file_of_a_frame(&self, name: &str, line: u32) -> (String, u32, u32) {
        if line > 0
            && let Some(top) = name.split('.').next()
            && let Some(path) = self.module_class_files.get(&top.to_ascii_lowercase())
        {
            return (path.clone(), line, line);
        }
        #[cfg(feature = "std")]
        if line > 0 && !self.line_origins.is_empty() {
            // The map answers the original line of the file the line came
            // from, for the lines of the script itself as well: the text
            // of the line stays the one of the whole source, and the line
            // the stack shows is the one the script wrote.
            let (file, origin_line) = self.resolve_source_location(line);
            return (file, origin_line, line);
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = name;
        }
        let own = self.script_path.clone().unwrap_or_default();
        (own, line, line)
    }

    /// The source of a line of the file that a frame names.
    fn the_source_of_the_frame(&self, file: &str, line: u32) -> String {
        if let Some(source) = self.module_sources.get(file) {
            return source
                .lines()
                .nth(line.saturating_sub(1) as usize)
                .map(|text| text.trim().to_string())
                .unwrap_or_default();
        }
        self.the_source_of_the_line(line)
    }

    /// The source of a line of the script, when the host gave it.
    ///
    /// Measured on the binary of v2.0.19: the source that
    /// the stack names is the text of the line without the space that
    /// indents it.
    pub(super) fn the_source_of_the_line(&self, line: u32) -> String {
        self.source
            .get(line.saturating_sub(1) as usize)
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    }

    /// The name of the thing that runs where an error of the v2 is made.
    ///
    /// Measured on the binaries of v2.0.33 and of v2.1-alpha.39 and on the
    /// binary of the v2-H: the `What` of an error whose call gives none is
    /// the name of the innermost function or method the object is made in,
    /// and the empty text at the top level of the script and in a function
    /// that has no name. The name is the one of the place the object is made
    /// in, and the `throw` does not change it: an error that the runtime
    /// raises and the script throws again keeps the `What` the runtime gave
    /// it.
    ///
    /// The answer is the name of the frame, so it carries the spelling the
    /// tree gives a member of a class: "C.Prototype.M" for a method of the
    /// prototype, which is the one the binaries give. The frame of a static
    /// method and of the getter of a property is not spelled the way the
    /// binaries spell it -- the binaries answer "C.S" and
    /// "C.Prototype.p.get", and the tree answers "C.Prototype.S" and
    /// "C.Prototype.p" -- and that is the work of another day.
    pub(crate) fn the_name_of_the_maker_of_an_error_of_the_v2(&self) -> String {
        self.frames
            .last()
            .map(|frame| frame.name.as_str().to_string())
            .unwrap_or_default()
    }

    /// The name of the thing that runs where an `Exception` of the v1 is made.
    ///
    /// Measured on the binaries of v1.1.37.02 and of the v1-H: the `What` of
    /// an `Exception` whose call gives none is the name of the innermost
    /// function or method the object is made in -- the name of a method of
    /// the v1 has no `Prototype` in it, "C1.M", and it is the name of the
    /// class the method is defined in --, the name of the innermost
    /// subroutine of a label when no function runs, and the empty text at the
    /// top level of the script. The name is the one of the place the object is
    /// made in, and the `throw` does not change it.
    pub(crate) fn the_name_of_the_maker_of_an_exception_of_the_v1(&self) -> String {
        // A subroutine that runs in a thread of its own -- the timer and the
        // hotkey of the v1 -- names itself, and the frames that were there
        // when it began are the frames of the thread it interrupted.
        if let Some(label) = self.the_labels_that_run.last()
            && label.a_thread_of_its_own
            && self.frames.len() <= label.frames
        {
            return label.name.clone();
        }
        if let Some(frame) = self.frames.last() {
            return frame.name.as_str().replace(".Prototype.", ".");
        }
        self.the_labels_that_run
            .last()
            .map(|label| label.name.clone())
            .unwrap_or_default()
    }

    /// The objects of the timers the script set, the way `A_Timers` reads
    /// them.
    ///
    /// KeySharp v0.0.0.19 makes each timer one object of the class `Timer`,
    /// and the same timer answers the same object: the object is bound to
    /// the timer of the run, and the facts of it are written into the
    /// object when they change. The snapshot carries the active timers
    /// only, the way the `GetInfoSnapshot` of KeySharp filters them.
    pub(crate) fn the_timer_objects(&mut self) -> Vec<Value> {
        let mut objects = Vec::new();
        for index in 0..self.timers.len() {
            let callback = self.the_callback_of_the_timer(index);
            let timer = &mut self.timers[index];
            let object = timer.object.get_or_insert_with(crate::classes::timer::the_timer);
            crate::classes::timer::sync(
                object,
                &callback,
                the_configured_period(timer.period, timer.once),
                timer.priority,
                timer.last_start,
                "",
            );
            objects.push(object.clone());
        }
        objects
    }

    /// The callable of a timer: the function value the script gave, or the
    /// `Func` of the named function. A name the function table does not
    /// know answers as the text of the name.
    pub(super) fn the_callback_of_the_timer(&self, index: usize) -> Value {
        let timer = &self.timers[index];
        if let Some(value) = &timer.function {
            return value.clone();
        }
        let key = timer.name.to_lowercase();
        match self.functions.get(&key) {
            Some(function) => self.func_value_of(&function.name, function),
            None => Value::Text(timer.name.clone().into()),
        }
    }

    /// Write the facts of a timer into its object, when the script has read
    /// one. The reason of the end is empty while the timer is enabled.
    pub(super) fn sync_the_timer_object(&self, index: usize, end_reason: &'static str) {
        let Some(object) = self.timers[index].object.as_ref() else {
            return;
        };
        let callback = self.the_callback_of_the_timer(index);
        let timer = &self.timers[index];
        crate::classes::timer::sync(
            object,
            &callback,
            the_configured_period(timer.period, timer.once),
            timer.priority,
            timer.last_start,
            end_reason,
        );
    }

    pub(super) fn run_timers(&mut self, statements: &[Node]) -> Result<(), RuntimeFailure> {
        // `Thread "NoTimers", 1` turns the timers off: the due ones wait
        // until the thread lets them run again, and they are not dropped.
        // Measured on the binary of v2.0.33.
        if !self.the_thread_state().allow_timers || self.paused {
            return Ok(());
        }
        // The v1: the timed subroutines do not run while a menu of the
        // script is visible. The menu would be sluggish, and the script
        // would change the menu while the user is in it.
        if self.desktop().the_menu_is_visible() {
            return Ok(());
        }
        // The window of the interruption of the threads that start later
        // (the v2): the path of the dispatch reads it here, and the path
        // of the pump and the path of the wait both come to this place.
        //
        // The tree starts a thread that starts later and runs it to its
        // end, so the window of the thread that started before it is
        // closed when the next one starts, and the timer that is due
        // runs.
        //
        // Measured on the binary of v2.0.33 (the headless build): the
        // timer interrupts a thread that is busy, with and without a
        // window, and the duration of the window does not change the
        // interruption of the timers -- the timer interrupts the thread
        // fifteen milliseconds after it started, with 0, 400 and 2000 as
        // the duration.
        if !self.dialect.is_the_v1() && self.the_window_holds_a_thread_that_starts_later() {
            return Ok(());
        }
        let now = self.now_ms();
        // The order of the timers that are due is the order in which they
        // were made, and not the order of their priority.
        //
        // Measured on the binary of AutoHotkey v2.0.33 (the headless
        // build), with the script of the measurement being:
        //
        // ```ahk
        // SetTimer(() => Emit("tick15"), 50, 15)
        // SetTimer(() => Emit("tick10"), 50, 10)
        // SetTimer(() => Emit("tick5"), 50, 5)
        // Thread "Priority", 10
        // Sleep(300)
        // ```
        //
        // The answer of the official is `tick15` and then `tick10`: the
        // timer of priority five does not run -- its priority is under
        // the priority of the thread -- and the two that run go in the
        // order in which they were made.
        let mut due: Vec<(i64, usize, String, Option<Value>, i64)> = Vec::new();
        let mut spent: Vec<usize> = Vec::new();
        // The priority of the thread: a timer runs only if its priority
        // is at least the priority of the thread that would interrupt it.
        //
        // Measured on the binary of v2.0.33 (the headless build): a
        // thread of priority ten does not run the timer of priority five,
        // and a thread of priority twenty runs no timer at all -- the
        // timers of priority five and of priority ten stay quiet.
        // Measured on the binary of v1.1.37.02: the same is true of the
        // v1 -- `Thread, Priority, 10` and a timer of priority five do
        // not run the timer.
        let priority_of_the_thread = self.the_thread_state().priority;
        for (index, timer) in self.timers.iter_mut().enumerate() {
            if timer.running {
                continue;
            }
            if now.saturating_sub(timer.last) < timer.period {
                continue;
            }
            if timer.priority < priority_of_the_thread {
                // The timer does not run, and it is not spent: it waits
                // for a thread that it may interrupt.
                continue;
            }
            timer.last = now;
            timer.last_start = Some(now);
            // The trace of the timer: the timer ran, and the period of it
            // is negative when it runs once.
            let period_signed = the_period_in_the_trace(timer.period, timer.once);
            crate::trace::timer(&timer.name, period_signed);
            if timer.once {
                // The timer of one run is over when it ran.
                spent.push(index);
            }
            due.push((
                timer.priority,
                index,
                timer.name.clone(),
                timer.function.clone(),
                period_signed,
            ));
        }
        // The objects of the timers that ran read the new moment of the
        // start; a timer of one run is over when it ran, and its object
        // keeps the reason of the end.
        for (_, index, _, _, _) in &due {
            self.sync_the_timer_object(*index, "");
        }
        for index in &spent {
            self.sync_the_timer_object(*index, "Completed");
        }
        for index in spent.into_iter().rev() {
            self.timers.remove(index);
        }
        // The timers that are due run in the order in which they were
        // made: the tree keeps them in that order, and the loop that
        // gathers them walks the list of them in that order.
        for (priority, _, name, function, _period_signed) in due {
            #[cfg(feature = "std")]
            if self.trace_recorder.is_some() {
                let cur_line = self.current_trace_line();
                self.record_timer_event(cur_line, "fire", &name, _period_signed);
            }
            if self
                .timers
                .iter()
                .any(|timer| Self::same_timer(timer, &name, function.as_ref()) && timer.running)
            {
                continue;
            }
            for timer in &mut self.timers {
                if Self::same_timer(timer, &name, function.as_ref()) {
                    timer.running = true;
                }
            }
            // A thread that starts later: the window of the interruption
            // opens when it starts, and it closes when it ends.
            self.the_window_of_the_interruption_opens();
            // The thread that starts has a frame of its own: the priority
            // of it is the priority of the timer that started it, and the
            // state of the thread that was interrupted comes back when it
            // ends.
            //
            // Measured on the binary of the v2.0.33: the timer of priority
            // twelve that a callback of priority fifteen creates does not
            // run while the callback runs.
            self.a_thread_starts(priority);
            self.active_timers.push((name.clone(), function.clone()));
            // The timer that runs a function of the script that has no
            // name: the function itself is the timer.
            let answer = if let Some(ref func) = function {
                match crate::classes::func::call_the_value(func, &[], self, 0) {
                    Some(Ok(_)) => Ok(()),
                    Some(Err(failure)) => Err(failure),
                    None => Ok(()),
                }
            } else if let Some(func) = self.functions.get(&name.to_lowercase()).cloned() {
                self.call_function(&func, &[], 0, Route::Written).map(|_| ())
            } else {
                // Read in the CHM of the v1.1.37.02 (`SetTimer.htm`) and
                // measured on the binary of v1.1.37.02: the
                // `SetTimer, Label, 200` of the v1 names a label of the
                // script, and the timer runs the subroutine that begins
                // there, up to the `Return` of it.
                self.run_the_subroutine_of_the_label(statements, &name)
            };
            self.active_timers.pop();
            self.a_thread_ends();
            self.the_window_of_the_interruption_closes();
            let now_after = self.now_ms();
            for timer in &mut self.timers {
                if Self::same_timer(timer, &name, function.as_ref()) {
                    timer.running = false;
                    timer.last = now_after;
                }
            }
            answer?;
        }
        Ok(())
    }

    /// The window of the interruption opens: a thread that starts later
    /// is uninterruptible while it runs.
    ///
    /// The v2: the window of the interruption is the window of the
    /// threads that start later -- `Thread "Interrupt", 400` is the
    /// window of the threads that start after it, and not the window of
    /// the thread that sets it.
    ///
    /// The v1: the window is the window of the current thread, and it
    /// opens at every pump of the path of the pump.
    pub(super) fn the_window_of_the_interruption_opens(&mut self) {
        if self.dialect.is_the_v1() {
            return;
        }
        self.the_window_of_the_interruption_is_open = true;
        self.interrupt_last_ms = self.now_ms();
        self.interrupt_lines = 0;
    }

    /// The window of the interruption closes: the thread that started
    /// later ended, and nothing is left to interrupt.
    pub(super) fn the_window_of_the_interruption_closes(&mut self) {
        self.the_window_of_the_interruption_is_open = false;
    }

    /// The window of the interruption of the threads that start later, to
    /// write in it.
    ///
    /// The window is of the whole script and not of the thread that writes
    /// it: the `Thread "Interrupt"` of the v2 writes two values that the
    /// whole script has, and the threads that start later read them when
    /// they start.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33 (the headless build),
    /// with the script of the measurement being:
    ///
    /// ```ahk
    /// Thread "Interrupt", 400
    /// ```
    ///
    /// The thread that writes the window is not changed by it: the timers
    /// of the script run during a wait, with and without the window.
    pub(crate) fn set_the_window_of_the_interruption(&mut self, ms: i64, lines: i64) {
        self.the_window_of_the_interruption_ms = ms;
        self.the_window_of_the_interruption_lines = lines;
    }

    /// The milliseconds of the window of the interruption of the threads
    /// that start later.
    pub(crate) fn the_window_of_the_interruption_ms(&self) -> i64 {
        self.the_window_of_the_interruption_ms
    }

    /// The lines of the window of the interruption of the threads that
    /// start later.
    pub(crate) fn the_window_of_the_interruption_lines(&self) -> i64 {
        self.the_window_of_the_interruption_lines
    }

    /// Whether the window of the interruption holds back a thread that
    /// starts later.
    ///
    /// The v2: the window of the interruption is the window of the
    /// threads that start later. A thread that starts later is
    /// uninterruptible while the window holds, and the tree runs it to its
    /// end: the window closes with the thread, and the timer that is due
    /// runs.
    ///
    /// A thread that starts later is uninterruptible only when the window
    /// has both of its parts: the official starts a thread uninterruptible
    /// when the milliseconds and the lines of the window are both there
    /// (`g_script.mUninterruptibleTime && g_script.mUninterruptedLineCountMax`,
    /// `source/application.cpp:1924` of the v2.0.33), and the window that
    /// the script begins with is the one of the official -- seventeen
    /// milliseconds and a thousand lines
    /// (`source/script.cpp:344` of the v2.0.33).
    ///
    /// Measured on the binary of v2.0.33 (the headless build): the
    /// duration of the window does not change the interruption of the
    /// timers -- the timer interrupts a thread that is busy fifteen
    /// milliseconds after it started, with 0, 400 and 2000 as the
    /// duration.
    pub(super) fn the_window_holds_a_thread_that_starts_later(&self) -> bool {
        if !self.the_window_of_the_interruption_is_open {
            return false;
        }
        // The window of the interruption has passed: the thread that
        // started later is interruptible again.
        let ms = self.the_window_of_the_interruption_ms;
        let lines = self.the_window_of_the_interruption_lines;
        // The window of the official has both of its parts, or it has
        // none: a thread that starts later with one of them is
        // interruptible.
        if ms <= 0 || lines <= 0 {
            return false;
        }
        let now = self.now_ms();
        let time_ok = now.saturating_sub(self.interrupt_last_ms) >= ms as u64;
        let lines_ok = self.interrupt_lines >= lines as u64;
        !(time_ok || lines_ok)
    }

    /// The subroutine of a label of the script, run to its `Return`.
    ///
    /// Measured on the binary of v1.1.37.02: the timer of the
    /// v1 names a label, and the whole of the subroutine runs -- the
    /// statements from the label to the `Return` that ends it.
    pub(super) fn run_the_subroutine_of_the_label(
        &mut self,
        statements: &[Node],
        name: &str,
    ) -> Result<(), RuntimeFailure> {
        let Some(place) = the_place_of_the_label(statements, name) else {
            return Ok(());
        };
        let mut rest = Vec::new();
        for statement in &statements[place..] {
            // The label that begins the subroutine is not a statement that
            // runs, and the subroutine ends at the `Return` of it.
            if matches!(statement, Node::Label { .. }) {
                continue;
            }
            if matches!(statement, Node::Return { .. }) {
                break;
            }
            rest.push(statement.clone());
        }
        // Measured on the binaries of v1.1.37.02 and of the v1-H: the `What`
        // of an `Exception` that the subroutine of a label makes is the name
        // of the label, and the frames of the thread that the timer
        // interrupted are not its own.
        self.the_labels_that_run.push(TheLabelThatRuns {
            name: name.to_string(),
            frames: self.frames.len(),
            a_thread_of_its_own: true,
        });
        let answer = self.run_the_statements_of_a_block(&rest);
        self.the_labels_that_run.pop();
        match answer {
            Ok(()) => Ok(()),
            // The `Return` of the subroutine is the end of it, and it is
            // not the end of the run.
            Err(RuntimeFailure::Flow(Flow::Return(_))) => Ok(()),
            Err(failure) => Err(failure),
        }
    }

    pub(super) fn same_timer(timer: &Timer, name: &str, function: Option<&Value>) -> bool {
        match (&timer.function, function) {
            (Some(a), Some(b)) => match (a, b) {
                (Value::Object(oa), Value::Object(ob)) => SharedCell::ptr_eq(oa, ob),
                _ => a == b,
            },
            (None, None) => !name.is_empty() && timer.name.eq_ignore_ascii_case(name),
            _ => false,
        }
    }

    /// Set a timer of the script, of one run or of many.
    /// Set a timer of the script that runs a function of it that has
    /// no name.
    pub(crate) fn add_the_timer_with_a_function(
        &mut self,
        name: &str,
        function: Option<Value>,
        period: u64,
        priority: i64,
        once: bool,
    ) {
        let last = self.now_ms();
        #[cfg(feature = "std")]
        if self.trace_recorder.is_some() {
            let cur_line = self.current_trace_line();
            let signed = the_period_in_the_trace(period, once);
            self.record_timer_event(cur_line, "schedule", name, signed);
        }
        if let Some(index) = self
            .timers
            .iter()
            .position(|timer| Self::same_timer(timer, name, function.as_ref()))
        {
            let existing = &mut self.timers[index];
            existing.period = period;
            existing.priority = priority;
            existing.once = once;
            existing.last = last;
            // The object of the timer reads the new configuration, and the
            // timer is enabled again.
            self.sync_the_timer_object(index, "");
            return;
        }
        self.timers.push(Timer {
            name: name.to_string(),
            function,
            period,
            last,
            last_start: None,
            priority,
            once,
            running: false,
            object: None,
        });
    }

    /// Take the timer of a name or callback away.
    ///
    /// Read in the CHM of the v1.1.37.02 (`SetTimer.htm`): the
    /// `SetTimer, Label, Off` deletes the timer, and a timer that is not
    /// there is not a failure.
    pub(crate) fn current_timer(&self) -> Option<&(String, Option<Value>)> {
        self.active_timers.last()
    }

    pub(crate) fn delete_timer(&mut self, name: &str, function: Option<&Value>) {
        #[cfg(feature = "std")]
        if self.trace_recorder.is_some() {
            let cur_line = self.current_trace_line();
            self.record_timer_event(cur_line, "delete", name, 0);
        }
        // The object of a timer that is taken away keeps the reason of the
        // end: Stopped, the way KeySharp writes it.
        for index in 0..self.timers.len() {
            if Self::same_timer(&self.timers[index], name, function) {
                self.sync_the_timer_object(index, "Stopped");
            }
        }
        self.timers
            .retain(|timer| !Self::same_timer(timer, name, function));
    }

    /// Put a callback in the queue of the thread.
    ///
    /// The `Post` of a thread puts the callback here, and the runtime runs
    /// it between the statements of the script, the way it runs the timers.
    pub(crate) fn post_callback(&mut self, callback: Callback) {
        self.posted_callbacks.push(callback);
    }

    /// Run the callbacks the script posted to the thread.
    ///
    /// The queue is taken whole before the callbacks run: a callback that
    /// posts another one puts it in the queue of the next round, and the
    /// round does not grow while it runs.
    pub(super) fn run_posted_callbacks(&mut self) -> Result<(), RuntimeFailure> {
        // The thread of the AHK_H first answers what the other threads asked
        // of it -- a call, code, a label, or a flag of its record: the ask
        // to stop, to run again or to pause comes before any callback.
        #[cfg(feature = "std")]
        {
            let thread = self.h_thread.take();
            if let Some(thread) = &thread {
                crate::h::threads::live::the_asks_are_served(self, thread);
            }
            self.h_thread = thread;
            if self.exit_requested.is_some() || self.reload_requested {
                return Ok(());
            }
        }
        self.run_what_the_h_names_posted()?;
        if self.posted_callbacks.is_empty() {
            return Ok(());
        }
        let callbacks = core::mem::take(&mut self.posted_callbacks);
        for callback in callbacks {
            // The callback is a thread of its own: the state of the thread
            // that posted it comes back when it ends.
            let priority = self.the_thread_state().priority;
            self.a_thread_starts(priority);
            let answer = if let Some(target) = &callback.target {
                match crate::classes::func::call_the_value(target, &[], self, callback.line) {
                    Some(result) => result,
                    None => Err(self.no_method(target, "Call", callback.line)),
                }
            } else {
                self.call_named(&callback.name, &[], callback.line, Route::Written)
            };
            self.a_thread_ends();
            answer?;
        }
        Ok(())
    }

    /// Run the callback an item of the menu bar of the v1 carries.
    ///
    /// The callback is a function of the script or a label of it: the
    /// function is called by its name, and the label runs as the body of a
    /// hotkey -- the statements after it until the next label, and the
    /// `return` ends it.
    pub(crate) fn run_the_callback_of_the_v1_menu(
        &mut self,
        raw: &str,
        statements: &[Node],
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let (name, meta) = if let Some((cb, rest)) = raw.split_once('\x1f') {
            let mut parts = rest.splitn(3, '\x1f');
            let item_name = parts.next().unwrap_or("").to_string();
            let item_pos: i64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
            let machine_id: u64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
            (cb, Some((item_name, item_pos, machine_id)))
        } else {
            (raw, None)
        };
        // The standard items of the menu of the tray are not the labels of
        // the script: what choosing them does is the action that the tree
        // knows them by.
        if let Some(action) = crate::v1::menus::the_action_of_a_standard_item(name) {
            self.a_thread_starts(0);
            let answer = self.the_action_of_a_standard_item_is_run(action, line);
            self.a_thread_ends();
            return answer;
        }
        let saved = self.the_built_ins_of_the_event_are_saved();
        self.a_thread_starts(0);
        let menu_name = if let Some((ref item_name, item_pos, machine_id)) = meta {
            let menu_name =
                crate::v1::menus::menu_name_for_machine(self, machine_id).unwrap_or_default();
            self.set_global("A_ThisMenu", Value::Text(menu_name.clone().into()));
            self.set_global("A_ThisMenuItem", Value::Text(item_name.clone().into()));
            self.set_global("A_ThisMenuItemPos", Value::Int(item_pos));
            menu_name
        } else {
            String::new()
        };
        let answer = if let Some(func) = self.functions.get(&name.to_lowercase()).cloned() {
            if let Some((item_name, item_pos, _)) = meta {
                let menu_args = [
                    Value::Text(item_name.into()),
                    Value::Int(item_pos),
                    Value::Text(menu_name.into()),
                ];
                let is_variadic = func.parameters.last().is_some_and(|p| p.variadic);
                let take = if is_variadic {
                    menu_args.len()
                } else {
                    menu_args.len().min(func.parameters.len())
                };
                self.call_named(name, &menu_args[..take], line, Route::Written)
                    .map(|_| ())
            } else {
                self.call_named(name, &[], line, Route::Written).map(|_| ())
            }
        } else if let Some(place) = the_place_of_the_label(statements, name) {
            let body = the_body_of_a_label(statements, place);
            self.run_the_body_of_a_hotkey(&body)
        } else {
            Err(RuntimeFailure::Error(RuntimeError {
                message: format!("Call to nonexistent function.\n     Specifically: {name}"),
                line,
            }))
        };
        self.a_thread_ends();
        self.the_built_ins_of_the_event_are_given_back(saved);
        answer
    }

    /// Stop the script with this code.
    pub(crate) fn exit_with(&mut self, code: i32) {
        self.exit_requested = Some(code);
    }

    /// What choosing a standard item of the menu of the tray does.
    ///
    /// The v1: the "&Suspend Hotkeys" suspends the hotkeys, the "&Pause
    /// Script" pauses the script, the "&Reload This Script" runs the script
    /// again, the "&Edit This Script" opens the script in the editor, the
    /// "&Window Spy" launches the built-in Window Spy (UIA), and
    /// the "E&xit" ends the script.
    pub(super) fn the_action_of_a_standard_item_is_run(
        &mut self,
        action: &str,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        match action {
            "Exit" => {
                self.exit_with(0);
                Ok(())
            }
            "WindowSpy" => self.desktop().launch_window_spy().map_err(|message| {
                RuntimeFailure::Error(RuntimeError { message, line })
            }),
            "Suspend" => crate::builtins::suspend(self, &[], line, 0)
                .map(|_| ())
                .map_err(RuntimeFailure::from),
            "Pause" => crate::builtins::pause(self, &[], line, 0)
                .map(|_| ())
                .map_err(RuntimeFailure::from),
            "Reload" => crate::builtins::reload(self, &[], line, 0)
                .map(|_| ())
                .map_err(RuntimeFailure::from),
            "Edit" => crate::builtins::edit(self, &[], line, 0)
                .map(|_| ())
                .map_err(RuntimeFailure::from),
            other => Err(RuntimeFailure::Error(RuntimeError {
                message: format!("the tree does not carry the {other} of the v1."),
                line,
            })),
        }
    }

    /// The script asked to run again.
    ///
    /// Measured on the binary of v2.0.33: the `Reload` of the
    /// v2 starts the script again in a process of its own, and the old
    /// instance ends. The runner is the one that starts the new instance:
    /// the runtime marks the ask, and the report carries it.
    pub(crate) fn ask_for_the_script_to_run_again(&mut self) {
        self.reload_requested = true;
    }

    /// Whether the script asked to run again.
    pub(crate) fn the_script_asked_to_run_again(&self) -> bool {
        self.reload_requested
    }

    // -- the threads of the AHK_H ----------------------------------------------------

    /// A run that is a thread of the AHK_H another script made: it shows no
    /// icon of the tray, and its record is not the one of the main thread.
    pub fn with_a_thread_of_the_ahk_h(mut self, asked: bool) -> Self {
        self.a_thread_of_the_ahk_h = asked;
        self
    }

    /// Whether this run is a thread of the AHK_H another script made.
    pub fn is_a_thread_of_the_ahk_h(&self) -> bool {
        self.a_thread_of_the_ahk_h
    }

    /// The number of the parameters a function requires, when the script
    /// has the function or the dialect carries the built-in of the name.
    ///
    /// The `ahkFunction`, `ahkPostFunction`, `ahkFindFunc` and `ahkgetvar`
    /// of the AHK_H ask this of the name they are given; nothing means that
    /// there is no such name, and they answer the empty text or -1.
    pub(crate) fn the_required_parameters_of(&self, name: &str) -> Option<usize> {
        if let Some(function) = self.functions.get(&name.to_lowercase()) {
            return Some(function.required_params);
        }
        self.builtin(name).map(|builtin| usize::from(builtin.min))
    }

    /// Add code to the script that runs (`addScript`, `addFile` and
    /// `ahkExec` of the AHK_H), and answer the place of its first line
    /// among the lines of the script.
    ///
    /// The functions and the classes of the code are collected, the labels
    /// of it join the scope of the script, and the names are published to
    /// the other threads.
    pub(crate) fn the_code_is_added(&mut self, lines: &[Node]) -> usize {
        let first = self.the_statements_of_the_script.len();
        let mut statements: Vec<Node> = self.the_statements_of_the_script.as_ref().clone();
        statements.extend(lines.iter().cloned());
        self.the_statements_of_the_script = Rc::new(statements);
        *self.script_labels_cache.borrow_mut() = None;
        self.collect_functions(lines);
        let added = the_labels_of(lines);
        if !added.is_empty() {
            let mut scope: Vec<String> = self
                .label_scopes
                .last()
                .map(|scope| scope.as_ref().clone())
                .unwrap_or_default();
            scope.extend(added);
            match self.label_scopes.last_mut() {
                Some(last) => *last = Rc::new(scope),
                None => self.label_scopes.push(Rc::new(scope)),
            }
        }
        self.publish_the_names_of_the_script();
        first
    }

    /// The number of the lines of the script, the ones that were added
    /// included.
    pub(crate) fn the_count_of_the_lines(&self) -> usize {
        self.the_statements_of_the_script.len()
    }

    /// The lines of the script.
    pub(crate) fn the_lines(&self) -> Rc<Vec<Node>> {
        self.the_statements_of_the_script.clone()
    }

    /// The lines of an `addScript` or of an `ahkExecuteLine` that does not
    /// wait: they run at the next point of interruption of the thread.
    pub(crate) fn the_lines_are_posted(&mut self, first: usize, last: usize, one: bool) {
        self.h_posted.borrow_mut().lines.push((first, last, one));
    }

    /// The label of an `ahkLabel` that does not wait: it runs at the next
    /// point of interruption of the thread.
    pub(crate) fn the_label_is_posted(&mut self, name: String) {
        self.h_posted.borrow_mut().labels.push(name);
    }

    /// The call of an `ahkPostFunction`: it runs at the next point of
    /// interruption of the thread.
    pub(crate) fn the_call_is_posted(&mut self, name: String, values: Vec<Value>) {
        self.h_posted.borrow_mut().calls.push((name, values));
    }

    /// Run what the names of the AHK_H posted to this thread, each one as a
    /// thread of its own.
    pub(crate) fn run_what_the_h_names_posted(&mut self) -> Result<(), RuntimeFailure> {
        crate::h::threads::run_what_was_posted(self)
    }

    /// Run a label of the script the way the `ahkLabel` of the AHK_H does:
    /// the statements after the label until the next label, in the scope of
    /// the script, and the `return` ends it.
    pub(crate) fn run_the_label(&mut self, name: &str) -> Result<(), RuntimeFailure> {
        let statements = self.the_statements_of_the_script.clone();
        let Some(place) = the_place_of_the_label(statements.as_slice(), name) else {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!("Label not found in current scope.\n     Specifically: {name}"),
                line: 0,
            }));
        };
        let body = the_body_of_a_label(statements.as_slice(), place);
        self.run_the_body_of_a_hotkey(&body)
    }

    /// Write the names of the functions and of the labels of the script into
    /// the record of the thread, where the other threads read them.
    #[cfg(feature = "std")]
    pub(super) fn publish_the_names_of_the_script(&mut self) {
        let Some(thread) = self.h_thread.clone() else {
            return;
        };
        *thread
            .functions
            .write()
            .unwrap_or_else(|error| error.into_inner()) = self
            .functions
            .iter()
            .map(|(name, function)| (name.clone(), function.required_params))
            .collect();
        let scope = self.label_scopes.last().cloned().unwrap_or_default();
        *thread.labels.write().unwrap_or_else(|error| error.into_inner()) =
            scope.iter().cloned().collect();
    }

    #[cfg(not(feature = "std"))]
    pub(super) fn publish_the_names_of_the_script(&mut self) {}

    /// A runtime that runs on a thread of the AHK_H with this record.
    #[cfg(feature = "std")]
    pub fn with_h_thread(
        mut self,
        thread: std::sync::Arc<crate::h::threads::live::TheThread>,
    ) -> Self {
        self.h_thread = Some(thread);
        self
    }

    /// The record of the thread of the AHK_H this runtime runs on.
    ///
    /// The main thread has none until the script asks for it the first time
    /// -- `AhkExported()`, `AhkThread()` and `NewThread("")` make it. The
    /// record shares the table of the globals of this runtime, which is
    /// made here as well, and the other threads read and write the globals
    /// of this script there.
    #[cfg(feature = "std")]
    pub fn the_h_thread(&mut self) -> std::sync::Arc<crate::h::threads::live::TheThread> {
        if let Some(thread) = &self.h_thread {
            return thread.clone();
        }
        let globals = self.share_the_globals();
        let id = self.desktop().the_current_thread_id().unwrap_or(0);
        let thread = crate::h::threads::live::TheThread::the_main(globals, id);
        self.h_thread = Some(thread.clone());
        thread
    }

    /// Whether this run made threads of the AHK_H that are still alive.
    #[cfg(feature = "std")]
    pub fn the_run_has_live_threads_of_the_ahk_h(&mut self) -> bool {
        match &self.h_thread {
            Some(thread) => !thread.the_threads_it_made().is_empty(),
            None => false,
        }
    }

    /// The record of the thread this run is, when it has one: the proxy of
    /// the decision D6 asks it for the thread that owns what it serves, and
    /// it is not made here when the run has none.
    #[cfg(feature = "std")]
    pub(crate) fn the_record_of_this_thread(
        &self,
    ) -> Option<std::sync::Arc<crate::h::threads::live::TheThread>> {
        self.h_thread.clone()
    }

    /// Run the script as a thread of the AHK_H that another script made,
    /// and report what happened.
    ///
    /// The body of the script runs, and the run goes on with the events of
    /// the machine for as long as the script wants to live -- the way
    /// [`Runtime::run_and_stay`] does -- but a thread shows no icon in the
    /// tray and has no menu of the tray of its own.
    #[cfg(feature = "std")]
    pub fn run_as_a_thread_of_the_ahk_h(&mut self, statements: &[Node]) -> Report {
        let _turn = crate::settings::the_turn_of_the_script();
        self.dialect.the_defaults_of_the_settings();
        let mut outcome = self.run_the_script(statements);
        if (self.resident || self.persistent)
            && !the_run_failed(&outcome)
            && let Err(failure) = self.the_run_stays_alive(statements)
        {
            outcome = Err(failure);
        }
        self.finish_the_run(statements, outcome)
    }

    /// The run of the main thread is over: the threads of the AHK_H it made
    /// are read for the report, asked to stop, and waited for a bounded
    /// time -- the way the threads of a process end with the process of the
    /// fork.
    ///
    /// The report says whether each thread still ran when the run ended:
    /// the answer is read before the threads are asked to stop, and the
    /// tree never waits for a thread that does not end.
    #[cfg(feature = "std")]
    pub(super) fn the_threads_of_the_ahk_h_are_stopped(&mut self) {
        if self.a_thread_of_the_ahk_h {
            return;
        }
        let Some(thread) = self.h_thread.take() else {
            return;
        };
        self.the_threads_of_the_report = thread.the_threads_of_the_report_at_the_end();
        crate::report::the_run_ended_with(&self.the_threads_of_the_report);
        self.h_thread = Some(thread);
    }

    /// The value that a built-in threw, waiting for the caller.
    ///
    /// A built-in answers with a value or with a failure, and a value
    /// that the script threw is neither: it waits here, and the caller
    /// takes it when the built-in has failed.
    pub(crate) fn throw_the_value(&mut self, value: Value) {
        self.thrown_value = Some(value);
    }

    /// The value that a built-in threw, if it threw one.
    pub(crate) fn take_the_thrown_value(&mut self) -> Option<Value> {
        self.thrown_value.take()
    }

    /// The one thread of the run: the pseudo-thread the script runs in.
    ///
    /// There is exactly one, and every answer of it is the same object,
    /// so that `thr == A_Thread` is the test for "am I in this thread".
    pub(crate) fn the_current_thread(&mut self) -> Value {
        if let Some(thread) = &self.thread {
            return thread.clone();
        }
        let thread = crate::classes::object("thread");
        self.thread = Some(thread.clone());
        thread
    }

    /// The properties of a value, the way `Props` names them.
    ///
    /// A value of the script owns the properties that its class declares
    /// and the ones that the script wrote in it; anything else has no
    /// properties of its own, and the answer is nothing.
    pub(crate) fn the_properties_of_a_value(
        &mut self,
        target: &Value,
        line: u32,
    ) -> Option<Vec<(Value, Value)>> {
        let Value::Object(object) = target else {
            return None;
        };
        let class = object.borrow().class.to_lowercase();
        let mut names: Vec<String> = Vec::new();
        let mut push_unique = |name: &str| {
            if !names.iter().any(|existing| existing.eq_ignore_ascii_case(name)) {
                names.push(name.to_string());
            }
        };
        // Collect declared instance properties and getter accessors across the
        // class inheritance chain.
        for ancestor in self.class_chain(&class) {
            if let Some(definition) = self.classes.get(&ancestor) {
                for property in &definition.properties {
                    if !property.is_static {
                        push_unique(&property.name);
                    }
                }
                for access in definition.accessors.values() {
                    if !access.is_static
                        && access.getter.is_some()
                        && access.parameters.iter().all(|p| !p.is_required())
                    {
                        push_unique(&access.name);
                    }
                }
            }
        }
        // Own enumerable properties written onto the object itself.
        {
            let borrowed = object.borrow();
            for (key, property) in the_properties_in_the_order_of_the_object(&borrowed) {
                if key.as_str() == BASE
                    || key.as_str() == CLASS_NAME
                    || key.as_str() == "prototype"
                    || key.starts_with('\u{1}')
                    || !property.enumerable
                {
                    continue;
                }
                push_unique(&property.name);
            }
        }
        // Measured on v2.1-alpha.40: `obj.Props()` enumerates properties in
        // case-insensitive alphabetical order and evaluates getter accessors.
        names.sort_by_key(|n| n.to_lowercase());
        let mut pairs: Vec<(Value, Value)> = Vec::with_capacity(names.len());
        for name in names {
            let value = if let Some(own) = object.borrow().properties.get(&name.to_lowercase()) {
                let own_val = own.value.clone();
                if self.is_a_descriptor(&own_val) {
                    self.the_value_of_the_descriptor(&own_val, target, &name, line)
                        .ok()
                        .flatten()
                        .unwrap_or(Value::Unset)
                } else {
                    own_val
                }
            } else if let Ok(Some(val)) = self.the_value_of_an_accessor(target, &name, &[], line) {
                val
            } else {
                Value::Unset
            };
            pairs.push((Value::Text(name.into()), value));
        }
        Some(pairs)
    }

    /// A method of the base object, for the names that ask about an
    /// object.
    pub(crate) fn base_object(
        &mut self,
        target: &Value,
        name: &str,
        arguments: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeError> {
        match self.base_method(target, name, arguments, line) {
            Some(Ok(value)) => Ok(value),
            Some(Err(RuntimeFailure::Error(error))) => Err(error),
            Some(Err(RuntimeFailure::Detailed(error, _))) => Err(error),
            Some(Err(_)) => Err(RuntimeError {
                message: "the runtime cannot answer that.".into(),
                line,
            }),
            None => Err(RuntimeError {
                message: format!(
                    "This value of type \"{}\" has no method named {name:?}.",
                    self.the_type_of(target)
                ),
                line,
            }),
        }
    }

}

#[cfg(feature = "std")]
impl Runtime<'_> {
    pub(super) fn resolve_source_location(&self, flat_line: u32) -> (String, u32) {
        if flat_line > 0 && !self.line_origins.is_empty() {
            let idx = self
                .line_origins
                .partition_point(|(start, _, _, _)| *start <= flat_line);
            if let Some((start, end, orig_start, file)) =
                idx.checked_sub(1).and_then(|i| self.line_origins.get(i))
                && flat_line <= *end
            {
                let file_out = if file == "*" {
                    self.script_path.as_deref().unwrap_or("*").to_string()
                } else {
                    file.clone()
                };
                return (file_out, orig_start + (flat_line - *start));
            }
        }
        (
            self.script_path.as_deref().unwrap_or("*").to_string(),
            flat_line,
        )
    }

    pub(super) fn poll_debugger_between_statements(&mut self, cur_line: u32) -> Result<(), RuntimeFailure> {
        let Some(mut dbg) = self.debugger.take() else {
            return Ok(());
        };
        let flat_line = if cur_line == 0 {
            self.auto_execute_line.max(1)
        } else {
            cur_line
        };
        let (fpath, line) = self.resolve_source_location(flat_line);
        let frame_depth = self.frames.len();
        let mut stopped = false;
        if let Some(reason) = dbg.should_pause(&fpath, line, frame_depth)
            && dbg.pause_and_serve(self, frame_depth, reason) == crate::debug::DebugAction::Stop
        {
            stopped = true;
        }
        self.debugger = Some(dbg);
        if stopped {
            return Err(RuntimeFailure::Flow(Flow::Exit(0)));
        }
        Ok(())
    }
}

#[cfg(feature = "std")]
fn value_to_debug_prop(name: &str, fullname: &str, value: &Value) -> crate::debug::DebugPropertyInfo {
    let (kind, classname, text) = match value {
        Value::Int(n) => ("integer", String::new(), n.to_string()),
        Value::Float(f) => ("float", String::new(), f.to_string()),
        Value::Text(t) => ("string", String::new(), t.as_str().to_string()),
        Value::Unset | Value::Skipped => ("undefined", String::new(), String::new()),
        Value::List(items) => ("object", "Array".to_string(), format!("[len={}]", items.len())),
        Value::MapData(map) => ("object", "Map".to_string(), format!("Map(count={})", map.borrow().len())),
        Value::Bytes(buf) => ("object", "Buffer".to_string(), format!("Buffer(size={})", buf.borrow().len())),
        Value::Object(obj) => {
            let g = obj.borrow();
            ("object", g.class.clone(), g.class.clone())
        }
        Value::Reference(r) => ("undefined", String::new(), r.name.clone()),
    };
    crate::debug::DebugPropertyInfo {
        name: name.to_string(),
        fullname: fullname.to_string(),
        kind,
        classname,
        value: text,
    }
}

#[cfg(feature = "std")]
impl crate::debug::DebugHost for Runtime<'_> {
    fn dbg_script_file(&self) -> String {
        self.script_path.as_deref().unwrap_or("*").to_string()
    }

    fn dbg_stack(&self) -> Vec<crate::debug::DebugFrameInfo> {
        let mut out = Vec::with_capacity(self.frames.len() + 1);
        let mut lvl = 0i32;
        for f in self.frames.iter().rev() {
            let (filename, line) = self.resolve_source_location(f.line);
            out.push(crate::debug::DebugFrameInfo {
                level: lvl,
                filename,
                line,
                func_where: format!("{}()", f.name.as_str()),
            });
            lvl += 1;
        }
        let (filename, line) = self.resolve_source_location(self.auto_execute_line.max(1));
        out.push(crate::debug::DebugFrameInfo {
            level: lvl,
            filename,
            line,
            func_where: "Auto-execute thread".to_string(),
        });
        out
    }

    fn dbg_context(&self, context_id: i32, depth: usize) -> Vec<crate::debug::DebugPropertyInfo> {
        let mut out = Vec::new();
        if context_id == 0 {
            // Level 0..N-1 are active function/method frames; deepest frame is top-level (no local scope).
            if depth < self.frames.len() {
                let frame_idx = self.frames.len() - 1 - depth;
                if let Some(scope_idx) = self.frames[frame_idx].own_scope
                    && let Some(scope) = self.scopes.get(scope_idx)
                {
                    let borrowed = scope.borrow();
                    for (k, v) in &borrowed.entries {
                        if matches!(v, Value::Unset | Value::Skipped) {
                            continue;
                        }
                        out.push(value_to_debug_prop(k.as_str(), k.as_str(), v));
                    }
                }
            } else {
                // At auto-execute level, local context also exposes globals (matching AutoHotkey).
                for (k, v) in &self.variables {
                    if matches!(v, Value::Unset | Value::Skipped) {
                        continue;
                    }
                    out.push(value_to_debug_prop(k, k, v));
                }
            }
        } else {
            for (k, v) in &self.variables {
                if matches!(v, Value::Unset | Value::Skipped) {
                    continue;
                }
                out.push(value_to_debug_prop(k, k, v));
            }
        }
        out
    }

    fn dbg_property_get(
        &self,
        name: &str,
        context_id: i32,
        depth: usize,
    ) -> Option<crate::debug::DebugPropertyInfo> {
        let mut parts = name.split('.');
        let root = parts.next()?;
        let root_key = the_key_of(root);
        let mut current = if context_id == 0 && depth < self.frames.len() {
            let frame_idx = self.frames.len() - 1 - depth;
            self.frames[frame_idx]
                .own_scope
                .and_then(|scope_idx| self.scopes.get(scope_idx))
                .and_then(|scope| scope.borrow().get(&root_key).cloned())
                .or_else(|| self.variables.get(&*root_key).cloned())
        } else {
            self.variables.get(&*root_key).cloned()
        };
        if current.is_none() {
            current = match root_key.as_ref() {
                "a_iconfile" => self
                    .icon_of_the_script
                    .as_ref()
                    .map(|(path, _)| Value::Text(path.clone().into())),
                "a_iconnumber" => self
                    .icon_of_the_script
                    .as_ref()
                    .map(|(_, num)| Value::Int(*num)),
                "a_initialworkingdir" => self
                    .initial_working_dir
                    .as_ref()
                    .map(|dir| Value::Text(dir.clone().into())),
                "a_workingdir" => std::env::current_dir()
                    .ok()
                    .map(|dir| Value::Text(dir.to_string_lossy().into_owned().into())),
                "a_scriptfullpath" => self
                    .script_path
                    .as_ref()
                    .map(|path| Value::Text(path.clone().into())),
                "a_scriptdir" => self.script_path.as_ref().and_then(|path| {
                    std::path::Path::new(path)
                        .parent()
                        .map(|p| Value::Text(p.to_string_lossy().into_owned().into()))
                }),
                _ => None,
            };
        }
        let mut value = current?;
        for prop in parts {
            let Value::Object(obj) = value else {
                return None;
            };
            let prop_key = the_key_of(prop);
            let next = obj
                .borrow()
                .properties
                .get(&*prop_key)
                .map(|p| p.value.clone())?;
            value = next;
        }
        Some(value_to_debug_prop(name, name, &value))
    }

    fn dbg_property_set(
        &mut self,
        name: &str,
        context_id: i32,
        depth: usize,
        kind: &str,
        value: &str,
    ) -> bool {
        let key = the_key_of(name);
        let parsed = match kind.to_ascii_lowercase().as_str() {
            "integer" | "int" => value
                .trim()
                .parse::<i64>()
                .map(Value::Int)
                .unwrap_or_else(|_| Value::Text(value.to_string().into())),
            "float" => value
                .trim()
                .parse::<f64>()
                .map(Value::Float)
                .unwrap_or_else(|_| Value::Text(value.to_string().into())),
            _ => Value::Text(value.to_string().into()),
        };
        if context_id == 0 && depth < self.frames.len() {
            let frame_idx = self.frames.len() - 1 - depth;
            if let Some(scope_idx) = self.frames[frame_idx].own_scope
                && let Some(scope) = self.scopes.get(scope_idx)
            {
                let mut borrowed = scope.borrow_mut();
                if borrowed.contains_key(&key) {
                    borrowed.insert(key, parsed);
                    return true;
                }
            }
        }
        self.variables.insert(key.to_string(), parsed);
        true
    }

    fn dbg_gui_snapshot(&mut self) -> Vec<crate::desktop::DebugGuiWindowInfo> {
        self.desktop().dbg_gui_snapshot()
    }

    fn dbg_gui_set_visible(&mut self, hwnd: Option<u64>, show: bool) -> Vec<u64> {
        self.desktop().dbg_gui_set_visible(hwnd, show)
    }
}

/// Host bridge methods exposed to the isolated `crate::au3` runtime.
impl<'a> Runtime<'a> {
    pub(crate) fn au3_now_ms(&self) -> u64 {
        self.now_ms()
    }

    pub(crate) fn au3_sleep_ms(&mut self, ms: u64) {
        self.sleep_ms(ms);
    }

    pub(crate) fn au3_budget_over(&self) -> bool {
        self.the_budget_is_over()
    }

    pub(crate) fn au3_console_write(&mut self, text: &str) {
        self.console.push_str(text);
        self.output.push(text.to_string());
    }

    pub(crate) fn au3_console_write_error(&mut self, text: &str) {
        self.stderr_console.push_str(text);
    }

    pub(crate) fn au3_script_args(&self) -> &[String] {
        &self.script_args
    }

    pub(crate) fn au3_script_path(&self) -> Option<&str> {
        self.script_path.as_deref()
    }

    pub(crate) fn au3_is_compiled(&self) -> bool {
        self.is_compiled
    }

    pub(crate) fn au3_pid(&mut self) -> u32 {
        #[cfg(feature = "std")]
        {
            std::process::id()
        }
        #[cfg(not(feature = "std"))]
        {
            0
        }
    }

    pub(crate) fn au3_exe_path(&mut self) -> String {
        self.desktop().executable().unwrap_or_default()
    }

    pub(crate) fn au3_working_dir(&mut self) -> String {
        self.desktop()
            .working_directory()
            .ok()
            .or_else(|| self.initial_working_dir.clone())
            .unwrap_or_default()
    }

    pub(crate) fn au3_is_admin(&mut self) -> bool {
        self.desktop().is_admin().unwrap_or(false)
    }

    pub(crate) fn au3_computer_name(&mut self) -> String {
        self.desktop().computer_name().unwrap_or_default()
    }

    pub(crate) fn au3_user_name(&mut self) -> String {
        self.desktop().user_name().unwrap_or_default()
    }

    pub(crate) fn au3_os_version(&mut self) -> String {
        self.desktop().os_version().unwrap_or_else(|_| "WIN_11".to_string())
    }

    pub(crate) fn au3_os_build(&mut self) -> String {
        if let Ok(ver) = self.desktop().os_version()
            && let Some(build) = ver.rsplit('.').next()
            && build.chars().all(|c| c.is_ascii_digit())
            && !build.is_empty()
        {
            return build.to_string();
        }
        "0".to_string()
    }

    pub(crate) fn au3_env_get(&mut self, name: &str) -> Option<String> {
        self.desktop().env_get(name).ok().flatten()
    }

    pub(crate) fn au3_screen_dims(&mut self) -> (i32, i32) {
        if let Ok((w, h)) = self.desktop().screen_size() {
            (w as i32, h as i32)
        } else {
            (1920, 1080)
        }
    }

    pub(crate) fn au3_ip_address(&mut self, _index: usize) -> String {
        "0.0.0.0".to_string()
    }

    pub(crate) fn au3_folder(&mut self, which: &str) -> String {
        let env = |rt: &mut Self, key: &str| rt.desktop().env_get(key).ok().flatten();
        let picked = match which {
            "windows" => env(self, "SystemRoot").or_else(|| env(self, "WINDIR")),
            "system" => env(self, "SystemRoot")
                .or_else(|| env(self, "WINDIR"))
                .map(|w| format!("{}\\System32", w.trim_end_matches(['\\', '/']))),
            "programfiles" => env(self, "ProgramFiles"),
            "commonfiles" => env(self, "CommonProgramFiles"),
            "localappdata" => env(self, "LOCALAPPDATA"),
            "userprofile" => env(self, "USERPROFILE").or_else(|| env(self, "HOME")),
            "documentscommon" => env(self, "PUBLIC")
                .map(|p| format!("{}\\Documents", p.trim_end_matches(['\\', '/']))),
            "favorites" => env(self, "USERPROFILE")
                .map(|p| format!("{}\\Favorites", p.trim_end_matches(['\\', '/']))),
            "favoritescommon" => env(self, "PUBLIC")
                .map(|p| format!("{}\\Favorites", p.trim_end_matches(['\\', '/']))),
            _ => self.desktop().folders().ok().and_then(|f| match which {
                "temp" => f.temp,
                "appdata" => f.app_data,
                "appdatacommon" => f.app_data_common,
                "desktop" => f.desktop,
                "desktopcommon" => f.desktop_common,
                "mydocuments" => f.my_documents,
                "programs" => f.programs,
                "programscommon" => f.programs_common,
                "startmenu" => f.start_menu,
                "startmenucommon" => f.start_menu_common,
                "startup" => f.startup,
                "startupcommon" => f.startup_common,
                _ => None,
            }),
        };
        picked
            .map(|p| p.trim_end_matches(['\\', '/']).to_string())
            .unwrap_or_default()
    }

    pub(crate) fn au3_local_time(&self) -> crate::au3::runtime::Au3LocalTime {
        if let Some(wc) = self.clock.wall_clock() {
            let loc = wc.local;
            // Compute day-of-year and weekday (1=Sun..7=Sat) from civil date.
            let y = loc.year as i32;
            let m = loc.month as u32;
            let d = loc.day as u32;
            let leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
            let mdays = [
                31u32,
                if leap { 29 } else { 28 },
                31,
                30,
                31,
                30,
                31,
                31,
                30,
                31,
                30,
                31,
            ];
            let yday: u32 = mdays.iter().take((m.saturating_sub(1)) as usize).sum::<u32>() + d;
            // Sakamoto's algorithm: 0=Sun..6=Sat -> +1 for AutoIt @WDAY (1=Sun..7=Sat)
            let t = [0i32, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
            let yy = if m < 3 { y - 1 } else { y };
            let w0 = (yy + yy / 4 - yy / 100 + yy / 400 + t[(m.saturating_sub(1) as usize).min(11)] + d as i32)
                .rem_euclid(7) as u32;
            crate::au3::runtime::Au3LocalTime {
                year: loc.year as u32,
                month: m,
                day: d,
                hour: loc.hour as u32,
                minute: loc.minute as u32,
                second: loc.second as u32,
                millisecond: loc.millisecond as u32,
                weekday_sun1: w0 + 1,
                yearday_1: yday,
            }
        } else {
            crate::au3::runtime::Au3LocalTime::default()
        }
    }

    pub(crate) fn au3_desktop(&mut self) -> &mut (dyn Desktop + 'a) {
        self.desktop()
    }

    pub(crate) fn au3_record_dialog(&mut self, dialog: TheBox) {
        self.the_boxes_that_answered_themselves.push(dialog);
    }
}


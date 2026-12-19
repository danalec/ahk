//! Explicit per-dialect policy tables (`DialectPolicy`).
//!
//! Neither `DialectPolicy` nor any of its sub-structs derives `Default`. Adding
//! a new policy flag forces an explicit decision for every dialect (`V1`, `H1`,
//! `V2_0`, `V2_1`, `H2`, `Ks`, `Ks20`) at compile time rather than silently
//! inheriting a v1 or v2 default.

use crate::dialect::DialectId;

/// Lexer-level behavioral flags for a single dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LexerPolicy {
    pub the_backslash_is_a_letter_of_a_name: bool,
    pub the_lexer_knows_the_null_assignment: bool,
    pub carries_the_macro_keyword: bool,
}

/// Parser-level behavioral flags for a single dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParserPolicy {
    pub the_arity_of_the_call_is_checked_at_the_load: bool,
    pub the_hotkeys_are_of_the_v2: bool,
    pub the_hotstrings_are_of_the_v2: bool,
    pub the_name_of_a_label_may_carry_any_character: bool,
    pub a_comma_separates_statements: bool,
    pub legacy_commands: bool,
    pub assign_with_equal: bool,
    pub hotstrings_are_statements: bool,
    pub the_hotkeys_are_labels: bool,
    pub the_section_that_runs_ends_at_the_hotkey: bool,
    pub a_while_may_carry_an_until: bool,
    pub the_struct_keyword_is_known: bool,
    pub the_chain_may_be_skipped: bool,
    pub a_throw_may_be_a_function: bool,
    pub a_function_definition_is_an_expression: bool,
    pub a_required_parameter_may_follow_an_optional_one: bool,
    pub an_expression_may_be_the_left_of_the_maybe: bool,
    pub the_item_after_the_member_point_is_a_whole_number: bool,
}

/// Runtime and object-model behavioral flags and metadata for a single dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimePolicy {
    pub version: (u16, u16, u16, u16),
    pub class_of_an_object: &'static str,
    pub extension_rows: &'static str,
    pub a_single_character_is_the_name_of_a_key: bool,
    pub a_descriptor_may_carry_enumerability: bool,
    pub an_implicit_ahk_module_is_carried: bool,
    pub a_module_may_reexport_names: bool,
    pub a_type_may_be_called_without_a_parameter: bool,
    pub the_v2_1_mode_is_carried: bool,
    pub the_absent_value_may_be_the_class_of_the_is: bool,
    pub an_operator_refuses_the_unset_operand: bool,
    pub a_property_that_holds_a_function_is_a_method: bool,
    pub percent_looks_at_the_environment: bool,
    pub unset_is_blank: bool,
    pub division_by_zero_is_blank: bool,
    pub add_concatenates: bool,
    pub is_the_h: bool,
    pub the_message_handler_takes_a_window: bool,
    pub carries_the_default_of_an_object: bool,
    pub carries_the_map_from_an_object: bool,
    pub carries_the_sleep_of_a_send: bool,
    pub carries_the_address_of_a_text: bool,
    pub carries_the_struct_instance: bool,
    pub carries_the_native_calls: bool,
    pub the_name_of_a_method_is_the_type_of_the_answer: bool,
}

/// Complete compile-time policy table for one AutoHotkey dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialectPolicy {
    pub id: DialectId,
    pub lexer: LexerPolicy,
    pub parser: ParserPolicy,
    pub runtime: RuntimePolicy,
}

pub const V1_POLICY: DialectPolicy = DialectPolicy {
    id: DialectId::V1,
    lexer: LexerPolicy {
        the_backslash_is_a_letter_of_a_name: true,
        the_lexer_knows_the_null_assignment: false,
        carries_the_macro_keyword: false,
    },
    parser: ParserPolicy {
        the_arity_of_the_call_is_checked_at_the_load: false,
        the_hotkeys_are_of_the_v2: false,
        the_hotstrings_are_of_the_v2: false,
        the_name_of_a_label_may_carry_any_character: true,
        a_comma_separates_statements: false,
        legacy_commands: true,
        assign_with_equal: true,
        hotstrings_are_statements: true,
        the_hotkeys_are_labels: true,
        the_section_that_runs_ends_at_the_hotkey: true,
        a_while_may_carry_an_until: false,
        the_struct_keyword_is_known: false,
        the_chain_may_be_skipped: false,
        a_throw_may_be_a_function: false,
        a_function_definition_is_an_expression: false,
        a_required_parameter_may_follow_an_optional_one: false,
        an_expression_may_be_the_left_of_the_maybe: false,
        the_item_after_the_member_point_is_a_whole_number: false,
    },
    runtime: RuntimePolicy {
        version: (1, 1, 37, 2),
        class_of_an_object: "",
        extension_rows: "",
        a_single_character_is_the_name_of_a_key: false,
        a_descriptor_may_carry_enumerability: false,
        an_implicit_ahk_module_is_carried: false,
        a_module_may_reexport_names: false,
        a_type_may_be_called_without_a_parameter: false,
        the_v2_1_mode_is_carried: false,
        the_absent_value_may_be_the_class_of_the_is: false,
        an_operator_refuses_the_unset_operand: false,
        a_property_that_holds_a_function_is_a_method: false,
        percent_looks_at_the_environment: true,
        unset_is_blank: true,
        division_by_zero_is_blank: true,
        add_concatenates: true,
        is_the_h: false,
        the_message_handler_takes_a_window: false,
        carries_the_default_of_an_object: false,
        carries_the_map_from_an_object: false,
        carries_the_sleep_of_a_send: false,
        carries_the_address_of_a_text: false,
        carries_the_struct_instance: false,
        carries_the_native_calls: false,
        the_name_of_a_method_is_the_type_of_the_answer: false,
    },
};

pub const H1_POLICY: DialectPolicy = DialectPolicy {
    id: DialectId::H1,
    lexer: LexerPolicy {
        the_backslash_is_a_letter_of_a_name: true,
        the_lexer_knows_the_null_assignment: false,
        carries_the_macro_keyword: false,
    },
    parser: ParserPolicy {
        the_arity_of_the_call_is_checked_at_the_load: false,
        the_hotkeys_are_of_the_v2: false,
        the_hotstrings_are_of_the_v2: false,
        the_name_of_a_label_may_carry_any_character: true,
        a_comma_separates_statements: false,
        legacy_commands: true,
        assign_with_equal: true,
        hotstrings_are_statements: true,
        the_hotkeys_are_labels: true,
        the_section_that_runs_ends_at_the_hotkey: true,
        a_while_may_carry_an_until: false,
        the_struct_keyword_is_known: false,
        the_chain_may_be_skipped: false,
        a_throw_may_be_a_function: false,
        a_function_definition_is_an_expression: false,
        a_required_parameter_may_follow_an_optional_one: false,
        an_expression_may_be_the_left_of_the_maybe: false,
        the_item_after_the_member_point_is_a_whole_number: true,
    },
    runtime: RuntimePolicy {
        version: (1, 1, 37, 2),
        class_of_an_object: "",
        extension_rows: crate::h::SURFACE,
        a_single_character_is_the_name_of_a_key: false,
        a_descriptor_may_carry_enumerability: false,
        an_implicit_ahk_module_is_carried: false,
        a_module_may_reexport_names: false,
        a_type_may_be_called_without_a_parameter: false,
        the_v2_1_mode_is_carried: false,
        the_absent_value_may_be_the_class_of_the_is: false,
        an_operator_refuses_the_unset_operand: false,
        a_property_that_holds_a_function_is_a_method: false,
        percent_looks_at_the_environment: true,
        unset_is_blank: true,
        division_by_zero_is_blank: true,
        add_concatenates: true,
        is_the_h: true,
        the_message_handler_takes_a_window: false,
        carries_the_default_of_an_object: false,
        carries_the_map_from_an_object: false,
        carries_the_sleep_of_a_send: true,
        carries_the_address_of_a_text: true,
        carries_the_struct_instance: true,
        carries_the_native_calls: true,
        the_name_of_a_method_is_the_type_of_the_answer: true,
    },
};

pub const V2_0_POLICY: DialectPolicy = DialectPolicy {
    id: DialectId::V2_0,
    lexer: LexerPolicy {
        the_backslash_is_a_letter_of_a_name: false,
        the_lexer_knows_the_null_assignment: false,
        carries_the_macro_keyword: false,
    },
    parser: ParserPolicy {
        the_arity_of_the_call_is_checked_at_the_load: true,
        the_hotkeys_are_of_the_v2: true,
        the_hotstrings_are_of_the_v2: true,
        the_name_of_a_label_may_carry_any_character: false,
        a_comma_separates_statements: true,
        legacy_commands: false,
        assign_with_equal: false,
        hotstrings_are_statements: false,
        the_hotkeys_are_labels: false,
        the_section_that_runs_ends_at_the_hotkey: false,
        a_while_may_carry_an_until: false,
        the_struct_keyword_is_known: false,
        the_chain_may_be_skipped: false,
        a_throw_may_be_a_function: false,
        a_function_definition_is_an_expression: false,
        a_required_parameter_may_follow_an_optional_one: false,
        an_expression_may_be_the_left_of_the_maybe: false,
        the_item_after_the_member_point_is_a_whole_number: false,
    },
    runtime: RuntimePolicy {
        version: (2, 0, 34, 0),
        class_of_an_object: "Object",
        extension_rows: "",
        a_single_character_is_the_name_of_a_key: true,
        a_descriptor_may_carry_enumerability: false,
        an_implicit_ahk_module_is_carried: false,
        a_module_may_reexport_names: false,
        a_type_may_be_called_without_a_parameter: false,
        the_v2_1_mode_is_carried: false,
        the_absent_value_may_be_the_class_of_the_is: false,
        an_operator_refuses_the_unset_operand: false,
        a_property_that_holds_a_function_is_a_method: true,
        percent_looks_at_the_environment: false,
        unset_is_blank: false,
        division_by_zero_is_blank: false,
        add_concatenates: false,
        is_the_h: false,
        the_message_handler_takes_a_window: false,
        carries_the_default_of_an_object: false,
        carries_the_map_from_an_object: false,
        carries_the_sleep_of_a_send: false,
        carries_the_address_of_a_text: false,
        carries_the_struct_instance: false,
        carries_the_native_calls: false,
        the_name_of_a_method_is_the_type_of_the_answer: false,
    },
};

pub const V2_1_POLICY: DialectPolicy = DialectPolicy {
    id: DialectId::V2_1,
    lexer: LexerPolicy {
        the_backslash_is_a_letter_of_a_name: false,
        the_lexer_knows_the_null_assignment: true,
        carries_the_macro_keyword: false,
    },
    parser: ParserPolicy {
        the_arity_of_the_call_is_checked_at_the_load: true,
        the_hotkeys_are_of_the_v2: true,
        the_hotstrings_are_of_the_v2: true,
        the_name_of_a_label_may_carry_any_character: false,
        a_comma_separates_statements: true,
        legacy_commands: false,
        assign_with_equal: false,
        hotstrings_are_statements: false,
        the_hotkeys_are_labels: false,
        the_section_that_runs_ends_at_the_hotkey: false,
        a_while_may_carry_an_until: false,
        the_struct_keyword_is_known: true,
        the_chain_may_be_skipped: true,
        a_throw_may_be_a_function: true,
        a_function_definition_is_an_expression: true,
        a_required_parameter_may_follow_an_optional_one: true,
        an_expression_may_be_the_left_of_the_maybe: true,
        the_item_after_the_member_point_is_a_whole_number: false,
    },
    runtime: RuntimePolicy {
        version: (2, 1, 0, 0),
        class_of_an_object: "Object",
        extension_rows: crate::extensions::V2_1_SURFACE_ROWS,
        a_single_character_is_the_name_of_a_key: true,
        a_descriptor_may_carry_enumerability: true,
        an_implicit_ahk_module_is_carried: true,
        a_module_may_reexport_names: true,
        a_type_may_be_called_without_a_parameter: true,
        the_v2_1_mode_is_carried: true,
        the_absent_value_may_be_the_class_of_the_is: true,
        an_operator_refuses_the_unset_operand: true,
        a_property_that_holds_a_function_is_a_method: true,
        percent_looks_at_the_environment: false,
        unset_is_blank: false,
        division_by_zero_is_blank: false,
        add_concatenates: false,
        is_the_h: false,
        the_message_handler_takes_a_window: false,
        carries_the_default_of_an_object: false,
        carries_the_map_from_an_object: false,
        carries_the_sleep_of_a_send: false,
        carries_the_address_of_a_text: false,
        carries_the_struct_instance: false,
        carries_the_native_calls: false,
        the_name_of_a_method_is_the_type_of_the_answer: false,
    },
};

pub const H2_POLICY: DialectPolicy = DialectPolicy {
    id: DialectId::H2,
    lexer: LexerPolicy {
        the_backslash_is_a_letter_of_a_name: false,
        the_lexer_knows_the_null_assignment: false,
        carries_the_macro_keyword: true,
    },
    parser: ParserPolicy {
        the_arity_of_the_call_is_checked_at_the_load: true,
        the_hotkeys_are_of_the_v2: true,
        the_hotstrings_are_of_the_v2: true,
        the_name_of_a_label_may_carry_any_character: false,
        a_comma_separates_statements: true,
        legacy_commands: false,
        assign_with_equal: false,
        hotstrings_are_statements: false,
        the_hotkeys_are_labels: false,
        the_section_that_runs_ends_at_the_hotkey: false,
        a_while_may_carry_an_until: false,
        the_struct_keyword_is_known: false,
        the_chain_may_be_skipped: false,
        a_throw_may_be_a_function: false,
        a_function_definition_is_an_expression: false,
        a_required_parameter_may_follow_an_optional_one: false,
        an_expression_may_be_the_left_of_the_maybe: false,
        the_item_after_the_member_point_is_a_whole_number: true,
    },
    runtime: RuntimePolicy {
        version: (2, 0, 34, 0),
        class_of_an_object: "Object",
        extension_rows: crate::h::SURFACE,
        a_single_character_is_the_name_of_a_key: true,
        a_descriptor_may_carry_enumerability: false,
        an_implicit_ahk_module_is_carried: false,
        a_module_may_reexport_names: false,
        a_type_may_be_called_without_a_parameter: false,
        the_v2_1_mode_is_carried: false,
        the_absent_value_may_be_the_class_of_the_is: false,
        an_operator_refuses_the_unset_operand: false,
        a_property_that_holds_a_function_is_a_method: true,
        percent_looks_at_the_environment: false,
        unset_is_blank: false,
        division_by_zero_is_blank: false,
        add_concatenates: false,
        is_the_h: true,
        the_message_handler_takes_a_window: true,
        carries_the_default_of_an_object: true,
        carries_the_map_from_an_object: true,
        carries_the_sleep_of_a_send: true,
        carries_the_address_of_a_text: false,
        carries_the_struct_instance: true,
        carries_the_native_calls: true,
        the_name_of_a_method_is_the_type_of_the_answer: false,
    },
};

pub const KS_POLICY: DialectPolicy = DialectPolicy {
    id: DialectId::Ks,
    lexer: LexerPolicy {
        the_backslash_is_a_letter_of_a_name: false,
        the_lexer_knows_the_null_assignment: true,
        carries_the_macro_keyword: false,
    },
    parser: ParserPolicy {
        the_arity_of_the_call_is_checked_at_the_load: false,
        the_hotkeys_are_of_the_v2: true,
        the_hotstrings_are_of_the_v2: true,
        the_name_of_a_label_may_carry_any_character: false,
        a_comma_separates_statements: true,
        legacy_commands: false,
        assign_with_equal: false,
        hotstrings_are_statements: false,
        the_hotkeys_are_labels: false,
        the_section_that_runs_ends_at_the_hotkey: false,
        a_while_may_carry_an_until: true,
        the_struct_keyword_is_known: false,
        the_chain_may_be_skipped: true,
        a_throw_may_be_a_function: true,
        a_function_definition_is_an_expression: true,
        a_required_parameter_may_follow_an_optional_one: true,
        an_expression_may_be_the_left_of_the_maybe: true,
        the_item_after_the_member_point_is_a_whole_number: false,
    },
    runtime: RuntimePolicy {
        version: (2, 1, 0, 0),
        class_of_an_object: "Object",
        extension_rows: crate::extensions::SURFACE_ROWS,
        a_single_character_is_the_name_of_a_key: true,
        a_descriptor_may_carry_enumerability: true,
        an_implicit_ahk_module_is_carried: true,
        a_module_may_reexport_names: true,
        a_type_may_be_called_without_a_parameter: true,
        the_v2_1_mode_is_carried: true,
        the_absent_value_may_be_the_class_of_the_is: true,
        an_operator_refuses_the_unset_operand: false,
        a_property_that_holds_a_function_is_a_method: true,
        percent_looks_at_the_environment: false,
        unset_is_blank: false,
        division_by_zero_is_blank: false,
        add_concatenates: false,
        is_the_h: false,
        the_message_handler_takes_a_window: false,
        carries_the_default_of_an_object: false,
        carries_the_map_from_an_object: false,
        carries_the_sleep_of_a_send: false,
        carries_the_address_of_a_text: false,
        carries_the_struct_instance: false,
        carries_the_native_calls: false,
        the_name_of_a_method_is_the_type_of_the_answer: false,
    },
};

pub const KS20_POLICY: DialectPolicy = DialectPolicy {
    id: DialectId::Ks20,
    lexer: LexerPolicy {
        the_backslash_is_a_letter_of_a_name: false,
        the_lexer_knows_the_null_assignment: false,
        carries_the_macro_keyword: false,
    },
    parser: ParserPolicy {
        the_arity_of_the_call_is_checked_at_the_load: false,
        the_hotkeys_are_of_the_v2: true,
        the_hotstrings_are_of_the_v2: true,
        the_name_of_a_label_may_carry_any_character: false,
        a_comma_separates_statements: true,
        legacy_commands: false,
        assign_with_equal: false,
        hotstrings_are_statements: false,
        the_hotkeys_are_labels: false,
        the_section_that_runs_ends_at_the_hotkey: false,
        a_while_may_carry_an_until: false,
        the_struct_keyword_is_known: false,
        the_chain_may_be_skipped: false,
        a_throw_may_be_a_function: false,
        a_function_definition_is_an_expression: false,
        a_required_parameter_may_follow_an_optional_one: false,
        an_expression_may_be_the_left_of_the_maybe: false,
        the_item_after_the_member_point_is_a_whole_number: false,
    },
    runtime: RuntimePolicy {
        version: (2, 0, 34, 0),
        class_of_an_object: "Object",
        extension_rows: crate::extensions::SURFACE_ROWS,
        a_single_character_is_the_name_of_a_key: true,
        a_descriptor_may_carry_enumerability: false,
        an_implicit_ahk_module_is_carried: false,
        a_module_may_reexport_names: false,
        a_type_may_be_called_without_a_parameter: false,
        the_v2_1_mode_is_carried: false,
        the_absent_value_may_be_the_class_of_the_is: false,
        an_operator_refuses_the_unset_operand: false,
        a_property_that_holds_a_function_is_a_method: true,
        percent_looks_at_the_environment: false,
        unset_is_blank: false,
        division_by_zero_is_blank: false,
        add_concatenates: false,
        is_the_h: false,
        the_message_handler_takes_a_window: false,
        carries_the_default_of_an_object: false,
        carries_the_map_from_an_object: false,
        carries_the_sleep_of_a_send: false,
        carries_the_address_of_a_text: false,
        carries_the_struct_instance: false,
        carries_the_native_calls: false,
        the_name_of_a_method_is_the_type_of_the_answer: false,
    },
};

/// Return the explicit policy table for `id` with no implicit defaults.
pub const fn policy_for(id: DialectId) -> &'static DialectPolicy {
    match id {
        DialectId::V1 => &V1_POLICY,
        DialectId::H1 => &H1_POLICY,
        DialectId::V2_0 => &V2_0_POLICY,
        DialectId::V2_1 => &V2_1_POLICY,
        DialectId::H2 => &H2_POLICY,
        DialectId::Ks => &KS_POLICY,
        DialectId::Ks20 => &KS20_POLICY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialect::by_id;

    #[test]
    fn every_dialect_policy_matches_trait_surface() {
        for id in DialectId::ALL {
            let d = by_id(id);
            let p = policy_for(id);
            assert_eq!(p.id, id);
            assert_eq!(d.policy().id, id);

            // Lexer
            assert_eq!(d.carries_the_macro_keyword(), p.lexer.carries_the_macro_keyword, "{id:?}");

            // Parser
            assert_eq!(d.the_hotkeys_are_of_the_v2(), p.parser.the_hotkeys_are_of_the_v2, "{id:?}");
            assert_eq!(d.legacy_commands(), p.parser.legacy_commands, "{id:?}");
            assert_eq!(d.the_struct_keyword_is_known(), p.parser.the_struct_keyword_is_known, "{id:?}");
            assert_eq!(d.the_chain_may_be_skipped(), p.parser.the_chain_may_be_skipped, "{id:?}");

            // Runtime
            assert_eq!(d.version(), p.runtime.version, "{id:?}");
            assert_eq!(d.class_of_an_object(), p.runtime.class_of_an_object, "{id:?}");
            assert_eq!(d.the_extension_rows(), p.runtime.extension_rows, "{id:?}");
            assert_eq!(d.a_single_character_is_the_name_of_a_key(), p.runtime.a_single_character_is_the_name_of_a_key, "{id:?}");
            assert_eq!(d.a_module_may_reexport_names(), p.runtime.a_module_may_reexport_names, "{id:?}");
            assert_eq!(d.a_type_may_be_called_without_a_parameter(), p.runtime.a_type_may_be_called_without_a_parameter, "{id:?}");
            assert_eq!(d.the_v2_1_mode_is_carried(), p.runtime.the_v2_1_mode_is_carried, "{id:?}");
            assert_eq!(d.the_absent_value_may_be_the_class_of_the_is(), p.runtime.the_absent_value_may_be_the_class_of_the_is, "{id:?}");
            assert_eq!(d.unset_is_blank(), p.runtime.unset_is_blank, "{id:?}");
            assert_eq!(d.is_the_h(), p.runtime.is_the_h, "{id:?}");
            assert_eq!(d.the_message_handler_takes_a_window(), p.runtime.the_message_handler_takes_a_window, "{id:?}");
            assert_eq!(d.carries_the_default_of_an_object(), p.runtime.carries_the_default_of_an_object, "{id:?}");
            assert_eq!(d.carries_the_map_from_an_object(), p.runtime.carries_the_map_from_an_object, "{id:?}");
            assert_eq!(d.carries_the_sleep_of_a_send(), p.runtime.carries_the_sleep_of_a_send, "{id:?}");
            assert_eq!(d.carries_the_struct_instance(), p.runtime.carries_the_struct_instance, "{id:?}");
            assert_eq!(d.carries_the_native_calls(), p.runtime.carries_the_native_calls, "{id:?}");
            assert_eq!(d.the_name_of_a_method_is_the_type_of_the_answer(), p.runtime.the_name_of_a_method_is_the_type_of_the_answer, "{id:?}");
        }
    }
}

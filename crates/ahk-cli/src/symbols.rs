// SPDX-License-Identifier: AGPL-3.0-only
// Scope-aware symbol extraction from the parsed AST.
//
// Walks the real parser AST (not line regexes) so symbols respect AHK scope:
// global vs nested functions, class methods/properties/fields/accessors with
// their container and static flag, hotkeys and labels. Strings and comments
// never produce symbols because the parser already discarded them.

use std::path::Path;

use ahk::ast::Node;
use ahk::dialect::Dialect;
use tanukijson::JsonWriter;

use crate::load;

fn write_params(w: &mut JsonWriter<'_>, params: &[ahk::ast::Parameter]) {
    w.field_array("params", |w| {
        for p in params {
            w.value_str(&p.name);
        }
    });
}

fn walk(nodes: &[Node], container: &str, w: &mut JsonWriter<'_>, count: &mut i64) {
    for node in nodes {
        match node {
            Node::FunctionDef(fd) => {
                *count += 1;
                w.object(|w| {
                    w.field_str("name", &fd.name)
                        .field_str("kind", "function")
                        .field_i64("line", i64::from(fd.line));
                    if container.is_empty() {
                        w.field_str("scope", "global");
                    } else {
                        w.field_str("scope", "nested")
                            .field_str("container", container);
                    }
                    write_params(w, &fd.parameters);
                });
                walk(&fd.body, &fd.name, w, count);
            }
            Node::ClassDef(cd) => {
                *count += 1;
                w.object(|w| {
                    w.field_str("name", &cd.name)
                        .field_str("kind", if cd.is_struct { "struct" } else { "class" })
                        .field_i64("line", i64::from(cd.line));
                    if !container.is_empty() {
                        w.field_str("container", container);
                    }
                    if let Some(e) = &cd.extends {
                        w.field_str("extends", e);
                    }
                });
                for m in &cd.methods {
                    *count += 1;
                    w.object(|w| {
                        w.field_str("name", &m.name)
                            .field_str("kind", "method")
                            .field_i64("line", i64::from(m.line))
                            .field_str("container", &cd.name)
                            .field_bool("static", m.is_static);
                        write_params(w, &m.parameters);
                    });
                    walk(&m.body, &cd.name, w, count);
                }
                for p in &cd.properties {
                    *count += 1;
                    w.object(|w| {
                        w.field_str("name", &p.name)
                            .field_str("kind", "property")
                            .field_i64("line", i64::from(p.line))
                            .field_str("container", &cd.name)
                            .field_bool("static", p.is_static);
                    });
                }
                for a in &cd.accessors {
                    *count += 1;
                    w.object(|w| {
                        w.field_str("name", &a.name)
                            .field_str("kind", "accessor")
                            .field_i64("line", i64::from(a.line))
                            .field_str("container", &cd.name)
                            .field_bool("static", a.is_static);
                    });
                }
                for f in &cd.fields {
                    *count += 1;
                    w.object(|w| {
                        w.field_str("name", &f.name)
                            .field_str("kind", "field")
                            .field_i64("line", i64::from(f.line))
                            .field_str("container", &cd.name)
                            .field_str("type", &f.type_name);
                    });
                }
                walk(&cd.nested, &cd.name, w, count);
            }
            Node::HotkeyDefinition {
                name, line, body, ..
            } => {
                *count += 1;
                w.object(|w| {
                    w.field_str("name", name)
                        .field_str("kind", "hotkey")
                        .field_i64("line", i64::from(*line));
                    if !container.is_empty() {
                        w.field_str("container", container);
                    }
                });
                walk(body, container, w, count);
            }
            Node::Label { name, line } => {
                *count += 1;
                w.object(|w| {
                    w.field_str("name", name)
                        .field_str("kind", "label")
                        .field_i64("line", i64::from(*line));
                    if !container.is_empty() {
                        w.field_str("container", container);
                    }
                });
            }
            Node::Block { body, .. } => walk(body, container, w, count),
            Node::If {
                branches,
                otherwise,
                ..
            } => {
                for b in branches {
                    walk(&b.body, container, w, count);
                }
                walk(otherwise, container, w, count);
            }
            Node::Loop(n) => {
                walk(&n.body, container, w, count);
                if let Some(o) = &n.otherwise {
                    walk(o, container, w, count);
                }
            }
            Node::While(n) => {
                walk(&n.body, container, w, count);
                if let Some(o) = &n.otherwise {
                    walk(o, container, w, count);
                }
            }
            Node::For(n) => {
                walk(&n.body, container, w, count);
                if let Some(o) = &n.otherwise {
                    walk(o, container, w, count);
                }
            }
            Node::Try(n) => {
                walk(&n.body, container, w, count);
                for c in &n.catches {
                    walk(&c.body, container, w, count);
                }
                walk(&n.otherwise, container, w, count);
                walk(&n.finally, container, w, count);
            }
            Node::LegacyIf(n) => {
                walk(&n.body, container, w, count);
                walk(&n.otherwise, container, w, count);
            }
            Node::Switch { cases, .. } => {
                for c in cases {
                    walk(&c.body, container, w, count);
                }
            }
            Node::Au3Stmt(stmt) => {
                if let ahk::au3::ast::Au3Stmt::FuncDef {
                    name, params, line, ..
                } = stmt.as_ref()
                {
                    *count += 1;
                    w.object(|w| {
                        w.field_str("name", name)
                            .field_str("kind", "function")
                            .field_i64("line", i64::from(*line))
                            .field_str("scope", "global")
                            .field_array("params", |w| {
                                for p in params {
                                    w.value_str(&p.name);
                                }
                            });
                    });
                }
            }
            _ => {}
        }
    }
}

/// The `symbols` tool: parse the script and return its scope-aware symbols.
pub fn the_symbols(
    source: &str,
    base: &Path,
    file: Option<&Path>,
    asked: Option<&'static dyn Dialect>,
) -> Result<String, load::Refusal> {
    let load = load::the_load(source, base, file, asked)?;
    let mut syms_buf = Vec::with_capacity(512);
    let mut count = 0i64;
    JsonWriter::new(&mut syms_buf).array(|w| walk(&load.statements, "", w, &mut count));
    let syms_json = std::str::from_utf8(&syms_buf).unwrap_or("[]");
    Ok(JsonWriter::build(|w| {
        w.object(|w| {
            w.field_bool("ok", true)
                .field_str("dialect", load.dialect.the_name_to_parse_again())
                .field_i64("count", count)
                .field_raw("symbols", syms_json);
        });
    }))
}

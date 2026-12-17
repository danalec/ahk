// SPDX-License-Identifier: Apache-2.0
// Scope-aware symbol extraction from the parsed AST.
//
// Walks the real parser AST (not line regexes) so symbols respect AHK scope:
// global vs nested functions, class methods/properties/fields/accessors with
// their container and static flag, hotkeys and labels. Strings and comments
// never produce symbols because the parser already discarded them.

use std::path::Path;

use ahk::ast::Node;
use ahk::dialect::Dialect;
use ahk::json::Object;

use crate::load;

fn param_names(params: &[ahk::ast::Parameter]) -> Vec<String> {
    params.iter().map(|p| p.name.clone()).collect()
}

fn walk(nodes: &[Node], container: &str, out: &mut Vec<String>) {
    for node in nodes {
        match node {
            Node::FunctionDef(fd) => {
                let mut o = Object::new(8);
                o.text("name", &fd.name)
                    .text("kind", "function")
                    .number("line", i64::from(fd.line));
                if container.is_empty() {
                    o.text("scope", "global");
                } else {
                    o.text("scope", "nested").text("container", container);
                }
                o.texts("params", &param_names(&fd.parameters));
                out.push(o.finish());
                walk(&fd.body, &fd.name, out);
            }
            Node::ClassDef(cd) => {
                let mut o = Object::new(8);
                o.text("name", &cd.name)
                    .text("kind", if cd.is_struct { "struct" } else { "class" })
                    .number("line", i64::from(cd.line));
                if !container.is_empty() {
                    o.text("container", container);
                }
                if let Some(e) = &cd.extends {
                    o.text("extends", e);
                }
                out.push(o.finish());
                for m in &cd.methods {
                    let mut mo = Object::new(8);
                    mo.text("name", &m.name)
                        .text("kind", "method")
                        .number("line", i64::from(m.line))
                        .text("container", &cd.name)
                        .boolean("static", m.is_static)
                        .texts("params", &param_names(&m.parameters));
                    out.push(mo.finish());
                    walk(&m.body, &cd.name, out);
                }
                for p in &cd.properties {
                    let mut po = Object::new(6);
                    po.text("name", &p.name)
                        .text("kind", "property")
                        .number("line", i64::from(p.line))
                        .text("container", &cd.name)
                        .boolean("static", p.is_static);
                    out.push(po.finish());
                }
                for a in &cd.accessors {
                    let mut ao = Object::new(6);
                    ao.text("name", &a.name)
                        .text("kind", "accessor")
                        .number("line", i64::from(a.line))
                        .text("container", &cd.name)
                        .boolean("static", a.is_static);
                    out.push(ao.finish());
                }
                for f in &cd.fields {
                    let mut fo = Object::new(6);
                    fo.text("name", &f.name)
                        .text("kind", "field")
                        .number("line", i64::from(f.line))
                        .text("container", &cd.name)
                        .text("type", &f.type_name);
                    out.push(fo.finish());
                }
                walk(&cd.nested, &cd.name, out);
            }
            Node::HotkeyDefinition { name, line, body, .. } => {
                let mut o = Object::new(6);
                o.text("name", name)
                    .text("kind", "hotkey")
                    .number("line", i64::from(*line));
                if !container.is_empty() {
                    o.text("container", container);
                }
                out.push(o.finish());
                walk(body, container, out);
            }
            Node::Label { name, line } => {
                let mut o = Object::new(6);
                o.text("name", name)
                    .text("kind", "label")
                    .number("line", i64::from(*line));
                if !container.is_empty() {
                    o.text("container", container);
                }
                out.push(o.finish());
            }
            Node::Block { body, .. } => walk(body, container, out),
            Node::If { branches, otherwise, .. } => {
                for b in branches {
                    walk(&b.body, container, out);
                }
                walk(otherwise, container, out);
            }
            Node::Loop(n) => {
                walk(&n.body, container, out);
                if let Some(o) = &n.otherwise {
                    walk(o, container, out);
                }
            }
            Node::While(n) => {
                walk(&n.body, container, out);
                if let Some(o) = &n.otherwise {
                    walk(o, container, out);
                }
            }
            Node::For(n) => {
                walk(&n.body, container, out);
                if let Some(o) = &n.otherwise {
                    walk(o, container, out);
                }
            }
            Node::Try(n) => {
                walk(&n.body, container, out);
                for c in &n.catches {
                    walk(&c.body, container, out);
                }
                walk(&n.otherwise, container, out);
                walk(&n.finally, container, out);
            }
            Node::LegacyIf(n) => {
                walk(&n.body, container, out);
                walk(&n.otherwise, container, out);
            }
            Node::Switch { cases, .. } => {
                for c in cases {
                    walk(&c.body, container, out);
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
    let mut syms: Vec<String> = Vec::new();
    walk(&load.statements, "", &mut syms);
    let mut o = Object::new(8);
    o.boolean("ok", true)
        .text("dialect", load.dialect.the_name_to_parse_again())
        .number("count", syms.len() as i64);
    o.field("symbols", |out| {
        out.push('[');
        for (i, s) in syms.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(s);
        }
        out.push(']');
    });
    Ok(o.finish())
}

//! Hoisting friend definitions out of nested classes.
//!
//! A hidden friend's `class_name` is the nested spelling, but its signature
//! must register like any other friend, so the declarations move to the top
//! level while keeping their owner.

use crate::parser::*;

/// Emits friend functions before the class so their signatures are
/// registered by the time the class is processed.
pub(in crate::parser) fn emit_friends(
    mut body: super::parse::StructBody,
    bases: Vec<(String, BaseAccess)>,
) -> Vec<Decl> {
    let class_name = body.name.clone();
    let mut decls: Vec<Decl> = body
        .friends
        .drain(..)
        .map(|func| Decl::FriendFunction {
            class_name: class_name.clone(),
            func,
        })
        .collect();
    decls.push(body.into_decl(bases));
    decls
}

/// Moves friend functions declared in nested classes to the top level, after
/// the outer friends and before the class declarations. Their `class_name`
/// stays the nested spelling, so ADL associates them with the nested class.
pub(in crate::parser) fn hoist_nested_friends(decls: &mut Vec<Decl>) {
    let mut hoisted = Vec::new();
    for decl in decls.iter_mut() {
        match decl {
            Decl::StructDecl { nested_structs, .. } => {
                take_nested_friends(nested_structs, &mut hoisted)
            }
            Decl::Template(t) => {
                if let TemplateKind::Class(c) = &mut t.kind {
                    take_nested_friends(&mut c.nested_structs, &mut hoisted);
                }
            }
            _ => {}
        }
    }
    let insert_at = decls
        .iter()
        .take_while(|d| matches!(d, Decl::FriendFunction { .. }))
        .count();
    for (i, friend) in hoisted.into_iter().enumerate() {
        decls.insert(insert_at + i, friend);
    }
}

fn take_nested_friends(children: &mut Vec<Decl>, out: &mut Vec<Decl>) {
    let mut kept = Vec::new();
    for mut child in std::mem::take(children) {
        let is_friend = matches!(child, Decl::FriendFunction { .. });
        match &mut child {
            Decl::StructDecl { nested_structs, .. } => take_nested_friends(nested_structs, out),
            Decl::Template(t) => {
                if let TemplateKind::Class(c) = &mut t.kind {
                    take_nested_friends(&mut c.nested_structs, out);
                }
            }
            _ => {}
        }
        if is_friend {
            out.push(child);
        } else {
            kept.push(child);
        }
    }
    *children = kept;
}

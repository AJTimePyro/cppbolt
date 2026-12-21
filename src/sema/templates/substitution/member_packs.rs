//! Pack detection helper for template substitution.

use crate::ast::expr::Expr;
use crate::collections::HashMap;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::templates::packs::expand::find_unexpanded_packs;

pub(in crate::sema) fn has_unexpanded_member_pack(
    exprs: &[Expr],
    mapping: &HashMap<String, TemplateArg>,
) -> bool {
    let known: crate::collections::HashSet<String> = mapping
        .iter()
        .filter(|(_, v)| v.is_pack())
        .map(|(k, _)| k.clone())
        .collect();
    exprs.iter().any(|e| {
        if let Expr::PackExpansion { pattern, .. } = e {
            find_unexpanded_packs(pattern, &known).is_empty()
        } else {
            false
        }
    })
}

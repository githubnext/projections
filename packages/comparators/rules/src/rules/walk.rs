use crate::children::children;
use cel::common::ast::{Expr, IdedExpr};
use std::collections::BTreeSet;

/// The identifiers and function names an expression mentions.
pub fn names(expr: &IdedExpr, out: &mut BTreeSet<String>) {
    match &expr.expr {
        Expr::Ident(name) => {
            out.insert(name.clone());
        }
        Expr::Call(call) => {
            out.insert(call.func_name.clone());
        }
        _ => {}
    }
    children(expr).for_each(|child| names(child, out));
}

/// The author functions an expression calls, by name: global calls only, since
/// `graph.entity(…)` is a library function, not an author `entity`.
pub fn calls(expr: &IdedExpr, out: &mut BTreeSet<String>) {
    if let Expr::Call(call) = &expr.expr
        && call.target.is_none()
    {
        out.insert(call.func_name.clone());
    }
    children(expr).for_each(|child| calls(child, out));
}

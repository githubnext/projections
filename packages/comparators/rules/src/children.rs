//! The children of a rules AST node, for every read-only analysis.
//!
//! Each analysis that recurses over an expression (the names and author
//! functions it mentions, its highest node ID, its source span, its
//! conditional chains) asks [`children`] which subexpressions a node has,
//! so they all agree. Its match is exhaustive: a new kind of node doesn't
//! compile until it says what its children are.
//!
//! Transformations (cost instrumentation, coverage probes, macro expansion)
//! rebuild nodes and keep their own matches, and so do analyses that depend on
//! scope, such as which comprehension variables are bound where.

use cel::common::ast::{EntryExpr, Expr, IdedEntryExpr, IdedExpr};
use std::{array, option, slice};

/// A comprehension's subexpressions, in evaluation order.
const COMPREHENSION_PARTS: usize = 5;

/// The subexpressions of `expr`, in a fixed order:
///
/// - a call: its target, if any, then its arguments;
/// - a comprehension: `iter_range`, `accu_init`, `loop_cond`, `loop_step`,
///   `result`;
/// - a list: its elements;
/// - a map: each entry's key, then its value;
/// - a struct: each field's value;
/// - a select: its operand.
///
/// Identifiers, literals and unspecified nodes are leaves. Names aren't
/// children: a call's function, a select's field, a struct's type and
/// field names, and a comprehension's variables.
pub fn children(expr: &IdedExpr) -> Children<'_> {
    Children(match &expr.expr {
        Expr::Call(call) => Inner::Call(call.target.as_deref().into_iter().chain(call.args.iter())),
        Expr::Comprehension(c) => Inner::Comprehension([&c.iter_range, &c.accu_init, &c.loop_cond, &c.loop_step, &c.result].into_iter()),
        Expr::List(list) => Inner::List(list.elements.iter()),
        Expr::Map(map) => Inner::Entries {
            entries: map.entries.iter(),
            value: None,
        },
        Expr::Struct(structure) => Inner::Entries {
            entries: structure.entries.iter(),
            value: None,
        },
        Expr::Select(select) => Inner::Select(Some(&select.operand)),
        Expr::Ident(_) | Expr::Literal(_) | Expr::Unspecified => Inner::Leaf,
    })
}

/// The iterator [`children`] returns.
pub struct Children<'a>(Inner<'a>);

enum Inner<'a> {
    Leaf,
    Call(std::iter::Chain<option::IntoIter<&'a IdedExpr>, slice::Iter<'a, IdedExpr>>),
    Comprehension(array::IntoIter<&'a IdedExpr, COMPREHENSION_PARTS>),
    List(slice::Iter<'a, IdedExpr>),
    /// A map's or a struct's entries; `value` is a map entry's value, due
    /// after its key.
    Entries {
        entries: slice::Iter<'a, IdedEntryExpr>,
        value: Option<&'a IdedExpr>,
    },
    Select(Option<&'a IdedExpr>),
}

impl<'a> Iterator for Children<'a> {
    type Item = &'a IdedExpr;

    fn next(&mut self) -> Option<&'a IdedExpr> {
        match &mut self.0 {
            Inner::Leaf => None,
            Inner::Call(children) => children.next(),
            Inner::Comprehension(children) => children.next(),
            Inner::List(children) => children.next(),
            Inner::Entries { entries, value } => value.take().or_else(|| {
                entries.next().map(|entry| match &entry.expr {
                    EntryExpr::MapEntry(entry) => {
                        *value = Some(&entry.value);
                        &entry.key
                    }
                    EntryExpr::StructField(field) => &field.value,
                })
            }),
            Inner::Select(operand) => operand.take(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::children;
    use cel::common::ast::{
        CallExpr, ComprehensionExpr, EntryExpr, Expr, IdedEntryExpr, IdedExpr, ListExpr, LiteralValue, MapEntryExpr, MapExpr, SelectExpr,
        StructExpr, StructFieldExpr,
    };

    fn node(id: u64, expr: Expr) -> IdedExpr {
        IdedExpr { id, expr }
    }

    fn ident(id: u64) -> IdedExpr {
        node(id, Expr::Ident(format!("x{id}")))
    }

    fn ids(expr: &IdedExpr) -> Vec<u64> {
        children(expr).map(|child| child.id).collect()
    }

    /// Every node's ID, depth first, each node before its children.
    fn preorder(expr: &IdedExpr, out: &mut Vec<u64>) {
        out.push(expr.id);
        children(expr).for_each(|child| preorder(child, out));
    }

    fn call(target: Option<IdedExpr>, args: Vec<IdedExpr>) -> Expr {
        Expr::Call(CallExpr {
            func_name: "f".into(),
            target: target.map(Box::new),
            args,
        })
    }

    fn map_entry(id: u64, key: IdedExpr, value: IdedExpr) -> IdedEntryExpr {
        IdedEntryExpr {
            id,
            expr: EntryExpr::MapEntry(MapEntryExpr {
                key,
                value,
                optional: false,
            }),
        }
    }

    fn struct_field(id: u64, value: IdedExpr) -> IdedEntryExpr {
        IdedEntryExpr {
            id,
            expr: EntryExpr::StructField(StructFieldExpr {
                field: "field".into(),
                value,
                optional: false,
            }),
        }
    }

    #[test]
    fn each_kind_has_its_children_in_order() {
        assert_eq!(ids(&node(1, call(Some(ident(2)), vec![ident(3), ident(4)]))), [2, 3, 4]);
        assert_eq!(ids(&node(1, call(None, vec![ident(2), ident(3)]))), [2, 3]);
        let comprehension = ComprehensionExpr {
            iter_range: ident(2),
            iter_var: "i".into(),
            iter_var2: None,
            accu_var: "a".into(),
            accu_init: ident(3),
            loop_cond: ident(4),
            loop_step: ident(5),
            result: ident(6),
        };
        assert_eq!(ids(&node(1, Expr::Comprehension(Box::new(comprehension)))), [2, 3, 4, 5, 6]);
        let list = ListExpr {
            elements: vec![ident(2), ident(3)],
            optional_indices: vec![],
        };
        assert_eq!(ids(&node(1, Expr::List(list))), [2, 3]);
        let map = MapExpr {
            entries: vec![map_entry(10, ident(2), ident(3)), map_entry(11, ident(4), ident(5))],
        };
        assert_eq!(ids(&node(1, Expr::Map(map))), [2, 3, 4, 5]);
        let structure = StructExpr {
            type_name: "T".into(),
            entries: vec![struct_field(10, ident(2)), struct_field(11, ident(3))],
        };
        assert_eq!(ids(&node(1, Expr::Struct(structure))), [2, 3]);
        let select = SelectExpr {
            operand: Box::new(ident(2)),
            field: "y".into(),
            test: false,
        };
        assert_eq!(ids(&node(1, Expr::Select(select))), [2]);
        assert!(ids(&ident(1)).is_empty());
        assert!(ids(&node(1, Expr::Literal(LiteralValue::Null))).is_empty());
        assert!(ids(&node(1, Expr::Unspecified)).is_empty());
    }

    /// Every kind of node nested in every other reaches every node, each once,
    /// in source order.
    #[test]
    fn a_walk_reaches_every_node_of_every_kind() {
        let select = node(
            9,
            Expr::Select(SelectExpr {
                operand: Box::new(ident(10)),
                field: "y".into(),
                test: true,
            }),
        );
        let structure = node(
            7,
            Expr::Struct(StructExpr {
                type_name: "T".into(),
                entries: vec![struct_field(
                    100,
                    node(
                        8,
                        Expr::List(ListExpr {
                            elements: vec![select],
                            optional_indices: vec![],
                        }),
                    ),
                )],
            }),
        );
        let map = node(
            4,
            Expr::Map(MapExpr {
                entries: vec![map_entry(
                    101,
                    node(5, Expr::Literal(LiteralValue::Int(1.into()))),
                    node(6, call(None, vec![structure])),
                )],
            }),
        );
        let comprehension = node(
            3,
            Expr::Comprehension(Box::new(ComprehensionExpr {
                iter_range: map,
                iter_var: "i".into(),
                iter_var2: None,
                accu_var: "a".into(),
                accu_init: ident(11),
                loop_cond: ident(12),
                loop_step: node(13, Expr::Unspecified),
                result: ident(14),
            })),
        );
        let root = node(1, call(Some(ident(2)), vec![comprehension, ident(15)]));
        let mut visited = Vec::new();
        preorder(&root, &mut visited);
        assert_eq!(visited, (1..=15).collect::<Vec<_>>());
    }
}

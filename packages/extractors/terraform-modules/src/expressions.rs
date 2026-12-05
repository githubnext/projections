//! What an expression refers to, and how it reads as one line of text.

use hcl::edit::expr::{Expression, ForExpr, TraversalOperator};
use hcl::edit::template::{Element, ForDirective, StringTemplate};
use hcl::edit::visit::{Visit, visit_expr};
use hcl::format::{Format, Formatter};

/// Names Terraform defines inside a block or expression rather than declarations
/// of the module: `count.index`, `each.value`, `self.id`, `path.module`, `terraform.workspace`.
const BUILT_IN: [&str; 5] = ["count", "each", "self", "path", "terraform"];

/// The references an expression makes, each as its attribute path without
/// indexes or splats: `aws_subnet.private[0].id` is `["aws_subnet", "private", "id"]`.
/// Names a `for` expression, a template `for` or an enclosing `dynamic` block
/// (`scope`) binds are not references.
pub(crate) fn references(expression: &Expression, scope: &[String]) -> Vec<Vec<String>> {
    let mut collector = Collector {
        scope: scope.to_vec(),
        found: vec![],
    };
    collector.visit_expr(expression);
    collector.found
}

struct Collector {
    scope: Vec<String>,
    found: Vec<Vec<String>>,
}

impl Collector {
    fn add(&mut self, path: Vec<String>) {
        let root = path[0].as_str();
        if path.len() < 2 || BUILT_IN.contains(&root) || self.scope.iter().any(|name| name == root) {
            return;
        }
        self.found.push(path);
    }

    fn scoped(&mut self, names: impl IntoIterator<Item = String>, visit: impl FnOnce(&mut Self)) {
        let depth = self.scope.len();
        self.scope.extend(names);
        visit(self);
        self.scope.truncate(depth);
    }
}

impl Visit for Collector {
    fn visit_expr(&mut self, expression: &Expression) {
        match expression {
            Expression::Traversal(traversal) => {
                let Expression::Variable(root) = &traversal.expr else {
                    return visit_expr(self, expression);
                };
                let mut path = vec![root.as_str().to_owned()];
                for operator in &traversal.operators {
                    match operator.value() {
                        TraversalOperator::GetAttr(name) => path.push(name.as_str().to_owned()),
                        TraversalOperator::Index(index) => self.visit_expr(index),
                        _ => {}
                    }
                }
                self.add(path);
            }
            Expression::Variable(name) => self.add(vec![name.as_str().to_owned()]),
            _ => visit_expr(self, expression),
        }
    }

    fn visit_for_expr(&mut self, node: &ForExpr) {
        self.visit_expr(&node.intro.collection_expr);
        let names = node
            .intro
            .key_var
            .iter()
            .chain([&node.intro.value_var])
            .map(|name| name.as_str().to_owned());
        self.scoped(names.collect::<Vec<_>>(), |this| {
            if let Some(key) = &node.key_expr {
                this.visit_expr(key);
            }
            this.visit_expr(&node.value_expr);
            if let Some(condition) = &node.cond {
                this.visit_expr(&condition.expr);
            }
        });
    }

    fn visit_for_directive(&mut self, node: &ForDirective) {
        let intro = &node.for_expr;
        self.visit_expr(&intro.collection_expr);
        let names = intro.key_var.iter().chain([&intro.value_var]).map(|name| name.as_str().to_owned());
        self.scoped(names.collect::<Vec<_>>(), |this| this.visit_template(&intro.template));
    }
}

/// The expression as one line of canonical HCL (`["a", "b"]`, `{ x = 1 }`,
/// `var.x != null ? var.x : "default"`), however it was laid out. Heredocs
/// keep their lines.
pub(crate) fn text(expression: &Expression) -> String {
    let converted = hcl::Expression::from(expression.clone());
    let mut formatter = Formatter::builder().compact(true).build_vec();
    match converted.format_string(&mut formatter) {
        Ok(text) => text,
        // Formatting into memory doesn't fail; the source is the fallback all the same.
        Err(_) => expression.to_string().trim().to_owned(),
    }
}

/// Whether the expression is a string written out in full: no interpolation, reference or call.
pub(crate) fn literal_string(expression: &Expression) -> bool {
    let literal = |template: &StringTemplate| template.iter().all(|element| matches!(element, Element::Literal(_)));
    match expression {
        Expression::String(_) => true,
        Expression::StringTemplate(template) => literal(template),
        Expression::HeredocTemplate(heredoc) => heredoc.template.iter().all(|element| matches!(element, Element::Literal(_))),
        _ => false,
    }
}

//! Measures cognitive complexity and identifies the branches that increase nesting.

use crate::lang::{go, Language};
use std::collections::BTreeMap;
use tree_sitter::Node;

/// Grammar fields whose children run one nesting level deeper. An empty name
/// selects children without a field name, such as the cases of a Go switch.
pub type Fields = &'static [&'static str];

const LOGICAL: &[&str] = &["&&", "||", "and", "or"];

/// Only an explicit function query needs the locations of individual increments.
pub type Costs = BTreeMap<usize, Cost>;

/// Points on one source line, indented to the first contributing expression.
#[derive(Default)]
pub struct Cost {
    pub depth: u32,
    pub base: u32,
    pub nesting: u32,
    pub logic: u32,
}

fn at<'a>(costs: &'a mut Costs, token: Node<'_>, depth: u32) -> &'a mut Cost {
    costs.entry(token.start_position().row + 1).or_insert(Cost {
        depth,
        ..Cost::default()
    })
}

/// Returns the points added at this node and the fields that increase nesting.
pub fn increment(
    language: Language,
    node: Node<'_>,
    nesting: u32,
    costs: Option<&mut Costs>,
) -> (u32, Fields) {
    let (points, fields) = branch(language, node, nesting);
    if points == 0 {
        return (logical_sequences(node, nesting, costs), fields);
    }
    if let Some(costs) = costs {
        let cost = at(costs, decision(node), nesting);
        cost.base += 1;
        cost.nesting += points - 1;
    }
    (points, fields)
}

/// A multiline conditional can start several lines before its deciding token.
fn decision(node: Node<'_>) -> Node<'_> {
    let token = match node.kind() {
        "ternary_expression" => "?",
        "conditional_expression" => "if",
        "block" => return go::else_token(node),
        _ => return node,
    };
    let mut cursor = node.walk();
    let mut children = node.children(&mut cursor);
    children.find(|n| n.kind() == token).unwrap_or(node)
}

/// Scores control flow. Alternatives and labelled jumps carry no nesting penalty.
fn branch(language: Language, node: Node<'_>, nesting: u32) -> (u32, Fields) {
    let kind = node.kind();
    let is_if = |n: Node| matches!(n.kind(), "if_expression" | "if_statement");
    let else_if = || {
        let mut cursor = node.walk();
        let first = node.named_children(&mut cursor).find(|c| !c.is_extra());
        first.is_some_and(is_if)
    };
    match kind {
        _ if language == Language::Go && go::alternative(node) => (1, &["consequence", ""]),
        "elif_clause" => (1, &["consequence"]),
        "if_statement" | "if_expression" => {
            let chained = node.parent().is_some_and(|p| p.kind() == "else_clause");
            (if chained { 1 } else { 1 + nesting }, &["consequence"])
        }
        "else_clause" if else_if() => (0, &[]),
        "else_clause" => (1, &["", "body"]),
        "break_expression" | "continue_expression" | "break_statement" | "continue_statement" => {
            (u32::from(labelled(node)), &[])
        }
        _ => match structure(kind) {
            Some(nested) => (1 + nesting, nested),
            None => (0, &[]),
        },
    }
}

/// Fields nested one level deeper by a loop, switch, catch or conditional expression.
fn structure(kind: &str) -> Option<Fields> {
    match kind {
        "match_expression" | "match_statement" | "switch_statement" | "catch_clause"
        | "for_expression" | "while_expression" | "loop_expression" | "for_statement"
        | "for_in_statement" | "while_statement" | "do_statement" => Some(&["body"]),
        "except_clause"
        | "conditional_expression"
        | "expression_switch_statement"
        | "type_switch_statement"
        | "select_statement" => Some(&[""]),
        "ternary_expression" => Some(&["consequence", "alternative"]),
        _ => None,
    }
}

/// Recognizes a jump to a label, given as a field (TypeScript) or a child (Rust, Go).
fn labelled(jump: Node<'_>) -> bool {
    let first = jump.named_child(0).map(|child| child.kind());
    jump.child_by_field_name("label").is_some() || matches!(first, Some("label" | "label_name"))
}

/// Counts runs of like logical operators in the expression rooted here (`a && b || c` is 2).
fn logical_sequences(node: Node<'_>, nesting: u32, mut costs: Option<&mut Costs>) -> u32 {
    if !is_logical(node) {
        return 0;
    }
    let mut ancestors = std::iter::successors(node.parent(), |node| node.parent());
    let parent = ancestors.find(|parent| parent.kind() != "parenthesized_expression");
    if parent.is_some_and(is_logical) {
        return 0;
    }
    let (mut previous, mut runs) = ("", 0);
    flatten(node, &mut |op| {
        if op.kind() != previous {
            previous = op.kind();
            runs += 1;
            if let Some(costs) = costs.as_deref_mut() {
                at(costs, op, nesting).logic += 1;
            }
        }
    });
    runs
}

/// Lists the logical operators of a logical expression, through parentheses, in source
/// order.
fn flatten(node: Node<'_>, visit: &mut impl FnMut(Node<'_>)) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if LOGICAL.contains(&child.kind()) {
            visit(child);
        } else if is_logical(child) || child.kind() == "parenthesized_expression" {
            flatten(child, visit);
        }
    }
}

/// Recognizes a logical expression; a Rust let chain is a run of `&&`.
fn is_logical(node: Node<'_>) -> bool {
    let operator = node.child_by_field_name("operator");
    let logical = operator.is_some_and(|operator| LOGICAL.contains(&operator.kind()));
    node.kind() == "let_chain" || logical
}

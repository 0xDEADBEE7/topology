//! Interprets Rust impl targets, visibility, doc attributes and grouped use paths.

use super::Import;
use tree_sitter::Node;

/// Strip references, generic arguments and module paths from the type an impl names.
pub(super) fn implemented(source: &str, class: Node<'_>) -> Option<String> {
    let named = std::iter::successors(class.child_by_field_name("type"), |node| {
        let field = match node.kind() {
            "reference_type" | "generic_type" => "type",
            "scoped_type_identifier" => "name",
            _ => return None,
        };
        node.child_by_field_name(field)
    });
    let text = source.get(named.last()?.byte_range())?;
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Rust marks visibility with a modifier before the declaration.
pub(super) fn exported(declaration: Node<'_>) -> bool {
    declaration
        .child(0)
        .is_some_and(|c| c.kind() == "visibility_modifier")
}

/// Decode the body of a quoted doc attribute.
pub fn doc_attribute(text: &str) -> String {
    let value = text[9..].trim_end_matches("\"]").replace("\\\"", "\"");
    value.replace("\\n", "\n") + "\n"
}

/// A use declaration can name several imports, all on the declaration's source line.
pub(super) fn imports(node: Node<'_>, source: &str, list: &mut Vec<Import>) {
    if node.kind() == "use_declaration" {
        if let Some(tree) = node.child_by_field_name("argument") {
            use_tree(tree, "", node.start_position().row + 1, source, list);
        }
    }
}

/// Expands a Rust use tree into one import per path; `self` in a list names its prefix.
fn use_tree(node: Node<'_>, prefix: &str, line: usize, source: &str, list: &mut Vec<Import>) {
    let own = match node.kind() {
        "scoped_use_list" | "use_as_clause" => node.child_by_field_name("path"),
        _ => Some(node),
    };
    let own = own.map_or("", |own| &source[own.byte_range()]);
    let path = match (prefix, own) {
        ("", own) | (own, "self") => own.to_owned(),
        _ => format!("{prefix}::{own}"),
    };
    match node.kind() {
        "use_list" => {
            for child in node.named_children(&mut node.walk()) {
                use_tree(child, prefix, line, source, list);
            }
        }
        "scoped_use_list" => {
            if let Some(tree) = node.child_by_field_name("list") {
                use_tree(tree, &path, line, source, list);
            }
        }
        kind if kind.ends_with("comment") => {}
        _ => list.push(Import {
            line,
            source: path,
            name: None,
        }),
    }
}

//! Recognises Go structs, receivers, exported names, package comments and control flow.

use tree_sitter::Node;

/// The field list marks the end of a named Go struct's signature.
pub fn fields(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() != "type_spec" {
        return None;
    }
    let ty = node.child_by_field_name("type")?;
    (ty.kind() == "struct_type").then(|| ty.named_child(0))?
}

/// Follows a Go receiver through its parameter, pointer and type arguments to its base name.
pub(super) fn receiver(member: Node<'_>) -> Option<Node<'_>> {
    let mut node = member.child_by_field_name("receiver")?;
    while node.kind() != "type_identifier" {
        node = node.child_by_field_name("type").or_else(|| {
            node.named_children(&mut node.walk())
                .find(|c| !c.is_extra())
        })?;
    }
    Some(node)
}

/// Exported Go names start with an uppercase letter, including names after a receiver.
pub(super) fn exported(declaration: Node<'_>, name: &str) -> bool {
    let parent = std::iter::successors(declaration.parent(), Node::parent)
        .find(|p| p.kind() != "type_declaration");
    matches!(
        declaration.kind(),
        "type_spec" | "method_declaration" | "function_declaration"
    ) && parent.is_some_and(|p| p.kind() == "source_file")
        && name
            .rsplit('.')
            .next()
            .is_some_and(|s| s.starts_with(char::is_uppercase))
}

/// Both grouped and single imports have one specifier per quoted path.
pub(super) fn import_path(node: Node<'_>) -> Option<Node<'_>> {
    (node.kind() == "import_spec").then(|| node.child_by_field_name("path"))?
}

/// Collects the contiguous comment group above a declaration or package.
pub fn comments(source: &str, mut anchor: Node<'_>) -> String {
    let mut lines = Vec::new();
    while let Some(comment) = anchor.prev_named_sibling() {
        let prefix = source[..comment.start_byte()]
            .rsplit('\n')
            .next()
            .unwrap_or_default();
        if comment.kind() != "comment"
            || comment.end_position().row + 1 != anchor.start_position().row
            || !prefix.trim().is_empty()
        {
            break;
        }
        let text = &source[comment.byte_range()];
        if !text.starts_with("//go:") {
            lines.push(text[2..].trim_end_matches("*/"));
        }
        anchor = comment;
    }
    lines.reverse();
    lines.join("\n")
}

/// Go puts a block or another if directly in the alternative field, without an else node.
pub fn alternative(node: Node<'_>) -> bool {
    let alternative = || node.parent()?.child_by_field_name("alternative");
    matches!(node.kind(), "block" | "if_statement") && alternative() == Some(node)
}

/// The else token sits before its block, sometimes separated by a comment.
pub fn else_token(block: Node<'_>) -> Node<'_> {
    std::iter::successors(block.prev_sibling(), Node::prev_sibling)
        .find(|n| n.kind() == "else")
        .unwrap_or(block)
}

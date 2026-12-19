//! Extracts signatures and summarises documentation for declarations and files.

use crate::lang::{self, go, python, rust, Language};
use tree_sitter::Node;

/// The outermost node starting on the declaration's row short of the object, class body or
/// block holding it, which a doc comment sits above, such as its export or statement.
pub fn anchor(declaration: Node<'_>) -> Node<'_> {
    let row = declaration.start_position().row;
    let same_row = |node: &Node<'_>| {
        let container = matches!(
            node.kind(),
            "object" | "class_body" | "declaration_list" | "statement_block" | "block"
        );
        node.start_position().row == row && !container && node.parent().is_some()
    };
    let outer = std::iter::successors(Some(declaration), |node| node.parent().filter(same_row));
    outer.last().unwrap_or(declaration)
}

/// The declaration from its anchor up to its body or first comment, on one line.
pub fn signature(source: &str, node: Node<'_>, anchor: Node<'_>) -> String {
    let body = node.child_by_field_name("body");
    let end = (node.children(&mut node.walk())).find(|c| c.is_extra() || Some(*c) == body);
    let end = end.or_else(|| go::fields(node));
    let header = &source[anchor.start_byte()..end.map_or(node.end_byte(), |e| e.start_byte())];
    header.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Summarizes the doc comments above a declaration's anchor (past attributes and plain
/// comments; a JSDoc block ends the search), or the docstring opening its body.
pub fn doc(language: Language, source: &str, node: Node<'_>, anchor: Node<'_>) -> Option<String> {
    if language == Language::Go {
        return summary(&go::comments(source, anchor));
    }
    if language == Language::Python {
        let doc = python::docstring(source, node.child_by_field_name("body")?)?;
        return summary(&doc_text(source, doc));
    }
    let mut text = String::new();
    let mut sibling = anchor.prev_named_sibling();
    while let Some(node) = sibling {
        let doc = is_doc(language, &source[node.byte_range()]);
        if doc {
            text.insert_str(0, &doc_text(source, node));
        } else if !matches!(node.kind(), "attribute_item" | "decorator")
            && !lang::COMMENTS.contains(&node.kind())
        {
            break;
        }
        let block = node.kind() == "comment" && doc;
        sibling = node.prev_named_sibling().filter(|_| !block);
    }
    summary(&text)
}

/// Recognizes a doc comment or attribute (`///` but not `////`, `/**` but not `/***`, or
/// `#[doc = "…"]`).
fn is_doc(language: Language, text: &str) -> bool {
    let prefixes: &[&str] = match language {
        Language::Rust => &["///", "/**", "#[doc = \""],
        _ => &["/**"],
    };
    prefixes.iter().any(|prefix| {
        let rest = text.strip_prefix(prefix);
        rest.is_some_and(|rest| !rest.starts_with(['/', '*']))
    })
}

/// Describes a file by its module docstring, or by the doc comments before its first
/// code, skipping licenses, shebangs, directives and inner attributes.
pub fn module_doc(language: Language, source: &str, root: Node<'_>) -> Option<String> {
    if language == Language::Python {
        return summary(&doc_text(source, python::docstring(source, root)?));
    }
    let mut text = String::new();
    for child in root.named_children(&mut root.walk()) {
        if child.kind() == "package_clause" {
            return summary(&go::comments(source, child));
        }
        let code = &source[child.byte_range()];
        let markers = ["//!", "/*!", "/**"];
        if markers.iter().any(|doc| code.starts_with(doc)) {
            text += &doc_text(source, child);
        } else if !child.is_extra() && !preamble(child) {
            break;
        }
    }
    summary(&text)
}

/// The text of a doc node: a Rust doc comment's `doc` part and string contents, one
/// line each, or a whole JSDoc block as its own paragraph.
fn doc_text(source: &str, node: Node<'_>) -> String {
    let text = source[node.byte_range()].trim_end();
    match node.kind() {
        "comment" if summary(text).is_none() => String::new(),
        "comment" => format!("{text}\n\n"),
        "doc_comment" | "string_content" => format!("{text}\n"),
        "attribute_item" => rust::doc_attribute(text),
        _ => (node.named_children(&mut node.walk()))
            .map(|part| doc_text(source, part))
            .collect(),
    }
}

/// Recognizes what may precede a module doc: shebangs, inner attributes and directives
/// such as `'use client'`.
fn preamble(node: Node<'_>) -> bool {
    match node.kind() {
        "expression_statement" => node.named_child(0).is_some_and(|c| c.kind() == "string"),
        kind => matches!(kind, "hash_bang_line" | "shebang" | "inner_attribute_item"),
    }
}

/// Joins the first paragraph up to its tags (`@param`), past a reStructuredText title
/// and comment markers; None when that paragraph is a license or only tags.
fn summary(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().map(unmarked).collect();
    let mut paragraphs = lines.split(|line| line.is_empty());
    let paragraph = paragraphs.find(|p| !p.is_empty() && !is_heading(p))?;
    let prose = paragraph.iter().take_while(|line| !line.starts_with('@'));
    let prose: Vec<&str> = prose.copied().collect();
    (!license(paragraph) && !prose.is_empty()).then(|| prose.join(" "))
}

/// A line without its comment markers (`/**`, `/*!`, `*`, `*/`) or surrounding space.
fn unmarked(line: &str) -> &str {
    let line = line.trim();
    let markers = ["/**/", "/**", "/*!", "//!", "* "];
    let marker = markers.iter().find_map(|m| line.strip_prefix(m));
    let line = marker.unwrap_or(if line == "*" { "" } else { line });
    line.trim_end_matches("*/").trim()
}

/// Recognizes a license paragraph, which never describes code.
fn license(paragraph: &[&str]) -> bool {
    let lower = paragraph.join(" ").to_ascii_lowercase();
    let markers = ["spdx-license", "@license", "licensed under"];
    lower.starts_with("copyright") || markers.iter().any(|marker| lower.contains(marker))
}

/// Recognizes a reStructuredText title: one line of text above an underline.
fn is_heading(paragraph: &[&str]) -> bool {
    matches!(paragraph, [_, underline] if underline.chars().all(|c| "=-~^".contains(c)))
}

//! Reads Python docstrings, module visibility and imports, including relative packages.

use super::Import;
use std::path::PathBuf;
use tree_sitter::Node;

/// Public definitions are top-level, including those wrapped by decorators.
pub(super) fn exported(declaration: Node<'_>, name: &str) -> bool {
    let parent = std::iter::successors(declaration.parent(), Node::parent)
        .find(|p| p.kind() != "decorated_definition");
    parent.is_some_and(|p| p.kind() == "module") && !name.starts_with('_')
}

/// Recognizes a bare string statement, which documents rather than computes.
pub fn is_docstring(node: Node<'_>) -> bool {
    node.kind() == "expression_statement"
        && node.named_child_count() == 1
        && node
            .named_child(0)
            .is_some_and(|child| matches!(child.kind(), "string" | "concatenated_string"))
}

/// Finds the docstring that opens a Python body or module.
pub fn docstring<'t>(source: &str, body: Node<'t>) -> Option<Node<'t>> {
    let first = (body.named_children(&mut body.walk())).find(|s| !s.is_extra())?;
    let doc = is_docstring(first) && !formatted(source, first);
    doc.then_some(first)
}

/// Whether a string statement holds an f-string or bytes literal, which Python never
/// takes as a docstring.
fn formatted(source: &str, node: Node<'_>) -> bool {
    node.kind() == "string_start" && source[node.byte_range()].contains(['f', 'F', 'b', 'B'])
        || (node.named_children(&mut node.walk())).any(|child| formatted(source, child))
}

/// Python `import a.b as c` and `from ..a import b, *`: one import per name, keeping the
/// module's leading dots.
pub(super) fn imports(node: Node<'_>, source: &str, list: &mut Vec<Import>) {
    if !matches!(node.kind(), "import_statement" | "import_from_statement") {
        return;
    }
    let line = node.start_position().row + 1;
    let text = |node: Node<'_>| source[node.byte_range()].to_owned();
    let module = node.child_by_field_name("module_name").map(text);
    let wildcard = text(node).ends_with('*').then(|| "*".to_owned());
    let mut cursor = node.walk();
    let names = node.children_by_field_name("name", &mut cursor);
    let names = names.map(|n| text(n.child_by_field_name("name").unwrap_or(n)));
    for name in names.chain(wildcard) {
        let (source, name) = match &module {
            Some(module) => (module.clone(), Some(name)),
            None => (name, None),
        };
        list.push(Import { line, source, name });
    }
}

/// Lists files `from ..a.b import c` may name: each dot after the first climbs a package,
/// and `c` may be a submodule.
pub(super) fn candidates(mut base: PathBuf, import: &Import) -> Vec<PathBuf> {
    let module = import.source.trim_start_matches('.');
    for _ in 1..import.source.len() - module.len() {
        base.pop();
    }
    base.extend(module.split('.').filter(|part| !part.is_empty()));
    let named = import.name.as_ref().map(|name| base.join(name));
    let modules = named.into_iter().chain([base]);
    let files = |m: PathBuf| {
        let pair = move |ext: &str| [m.join(format!("__init__.{ext}")), m.with_extension(ext)];
        ["py", "pyi"].into_iter().flat_map(pair)
    };
    modules.flat_map(files).collect()
}

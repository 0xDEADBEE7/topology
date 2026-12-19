//! Interprets JavaScript and TypeScript bindings, component wrappers, exports and imports.

use super::{Language, Source, FUNCTIONS, SCRIPTS};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

/// JavaScript and TypeScript expressions a binding sees through to its function.
const WRAPPERS: &[&str] = &[
    "parenthesized_expression",
    "as_expression",
    "satisfies_expression",
    "non_null_expression",
];

/// The field holding the public name of a JavaScript or TypeScript binding.
fn binding(kind: &str) -> Option<&'static str> {
    match kind {
        "variable_declarator" | "public_field_definition" => Some("name"),
        "pair" => Some("key"),
        "assignment_expression" => Some("left"),
        _ => None,
    }
}

/// A shared declaration prefix can cover earlier siblings, as in
/// `const a = () => 1, b = () => 2`. Keep the binding of the selected callback.
pub(super) fn selection_start(node: Node<'_>, start: usize) -> usize {
    let ancestors = std::iter::successors(Some(node), Node::parent);
    for n in ancestors.take_while(|n| n.start_byte() > start) {
        let sibling = match n.kind() {
            "variable_declarator" => n.prev_sibling().is_some_and(|v| v.kind() == ","),
            "arrow_function" | "function_expression" => n.next_named_sibling().is_some_and(|s| {
                FUNCTIONS.contains(&s.kind()) && s.start_position().row == n.end_position().row
            }),
            _ => false,
        };
        if sibling {
            return n.start_byte();
        }
    }
    start
}

/// Names a function by itself, its binding, or the call receiving it; None folds a nested
/// callback.
pub(super) fn unit_name(src: &Source<'_>, node: Node<'_>, nested: bool) -> Option<String> {
    if let Some(name) = node.child_by_field_name("name") {
        let own = src.qualify(node, src.node_text(name)?);
        if node.parent()?.kind() == "arguments" {
            let binding = bound_name(src, node, true).filter(|s| s != "default");
            return Some(binding.unwrap_or(own));
        }
        return Some(own);
    }
    bound_name(src, node, nested).or_else(|| call_name(src, node, nested))
}

/// Follows wrappers (and, at the top level, any call) up to the binding that names `node`.
pub(super) fn bound_name(src: &Source<'_>, node: Node<'_>, nested: bool) -> Option<String> {
    let (mut child, mut current) = (node, node.parent()?);
    loop {
        let call = current
            .parent()
            .filter(|_| passes_arguments(src, current, child));
        if WRAPPERS.contains(&current.kind()) {
            (child, current) = (current, current.parent()?);
        } else if let Some(call) = call.filter(|call| !nested || is_wrapper_call(src, *call)) {
            (child, current) = (call, call.parent()?);
        } else {
            break;
        }
    }
    if current.kind() == "export_statement" {
        return Some("default".to_owned());
    }
    let name = current.child_by_field_name(binding(current.kind())?)?;
    let name = src.node_text(name.child_by_field_name("property").unwrap_or(name))?;
    let name = name.trim_matches(['"', '\'']);
    let simple = !name.is_empty() && !name.contains(['{', '[', ' ']);
    simple.then(|| src.qualify(current, name.to_owned()))
}

/// Names a callback after the call receiving it and a string passed before it, such as
/// `it("undoes")` or `app.get("/users")`, or, outside any unit, as `describe(…)`.
fn call_name(src: &Source<'_>, node: Node<'_>, nested: bool) -> Option<String> {
    let arguments = node.parent().filter(|parent| parent.kind() == "arguments");
    let call = arguments.and_then(|arguments| arguments.parent());
    let callee = call.and_then(|call| callee(src, call.child_by_field_name("function")?));
    let label = (arguments.and_then(|arguments| arguments.named_child(0))).filter(|first| {
        first.id() != node.id() && matches!(first.kind(), "string" | "template_string")
    });
    let label = label.and_then(|label| src.node_text(label));
    let label = label.map(|label| label.lines().map(str::trim).collect::<Vec<_>>().join(" "));
    match (callee, label) {
        (Some(callee), Some(label)) => Some(format!("{callee}({label})")),
        (Some(callee), None) if !nested => Some(format!("{callee}(…)")),
        _ => (!nested).then(|| "<anonymous>".to_owned()),
    }
}

/// Renders a callee without its arguments, as in `describe.each(…)` or `app.get`.
fn callee(src: &Source<'_>, node: Node<'_>) -> Option<String> {
    let field = |name| node.child_by_field_name(name);
    match node.kind() {
        "call_expression" => Some(format!("{}(…)", callee(src, field("function")?)?)),
        "member_expression" => {
            let object = callee(src, field("object")?)?;
            Some(format!("{object}.{}", src.node_text(field("property")?)?))
        }
        _ => src
            .node_text(node)
            .filter(|text| !text.contains('\n'))
            .or(Some("…".to_owned())),
    }
}

/// Whether `child` is a callback its call binds: the first argument of a wrapper call, or
/// one that no function or call argument precedes.
fn passes_arguments(src: &Source<'_>, arguments: Node<'_>, child: Node<'_>) -> bool {
    if arguments.kind() != "arguments" {
        return false;
    }
    let wrapper = arguments.parent().is_some_and(|c| is_wrapper_call(src, c));
    let mut cursor = arguments.walk();
    let mut earlier = arguments
        .named_children(&mut cursor)
        .take_while(|&a| a != child);
    let blocks = |a: Node| FUNCTIONS.contains(&a.kind()) || a.kind() == "call_expression";
    !earlier.any(|a| !a.is_extra() && (wrapper || blocks(a)))
}

/// Follows wrappers and declarations so a unit starts where its JSDoc attaches.
pub(super) fn declaration<'t>(src: &Source<'_>, mut node: Node<'t>) -> Node<'t> {
    while let Some(parent) = node.parent().filter(|parent| climbs(src, *parent, node)) {
        node = parent;
    }
    node
}

/// Whether a declaration reaches `parent`: a wrapper, a declaration, a binding, the
/// arguments that bind `child`, or a call, unless that call is a method whose value is
/// neither bound nor declared (so `items.filter(cb)` starts at its arguments but
/// `it.each(table)(cb)` takes its table).
fn climbs(src: &Source<'_>, parent: Node<'_>, child: Node<'_>) -> bool {
    let kind = parent.kind();
    let method = parent
        .child_by_field_name("function")
        .is_some_and(|callee| callee.kind() == "member_expression");
    match kind {
        "arguments" => passes_arguments(src, parent, child),
        "call_expression" if method => parent
            .parent()
            .is_some_and(|outer| climbs(src, outer, parent)),
        "lexical_declaration" | "variable_declaration" | "export_statement" | "call_expression" => {
            true
        }
        _ => WRAPPERS.contains(&kind) || binding(kind).is_some(),
    }
}

/// Recognizes calls such as `memo(...)` or `React.forwardRef(...)` that wrap a component.
fn is_wrapper_call(src: &Source<'_>, call: Node<'_>) -> bool {
    let function = call.child_by_field_name("function");
    let callee = function.and_then(|f| src.node_text(f)).unwrap_or_default();
    let name = callee.rsplit('.').next().unwrap_or_default();
    matches!(
        name,
        "forwardRef" | "memo" | "useCallback" | "useMemo" | "lazy" | "observer"
    )
}

/// A local declaration can also be exported by a separate export statement.
pub(super) fn exported(declaration: Node<'_>, name: &str, exports: &[String]) -> bool {
    declaration.kind() == "export_statement"
        || declaration.parent().is_some_and(|p| p.kind() == "program")
            && exports.iter().any(|e| e == name)
}

/// Names that local `export { a, b as c }` and `export default a` statements expose.
pub(super) fn export_names(root: Node<'_>, source: &str) -> Vec<String> {
    let mut cursor = root.walk();
    let local = (root.named_children(&mut cursor))
        .filter(|s| s.kind() == "export_statement" && s.child_by_field_name("source").is_none());
    let names = local.flat_map(|statement| {
        let clause = statement
            .named_child(0)
            .filter(|c| c.kind() == "export_clause");
        let count = clause.map_or(0, |clause| clause.named_child_count());
        let specifiers =
            (0..count).filter_map(move |i| clause?.named_child(i)?.child_by_field_name("name"));
        let default = statement.child_by_field_name("value");
        specifiers.chain(default.filter(|value| value.kind() == "identifier"))
    });
    names
        .map(|name| source[name.byte_range()].to_owned())
        .collect()
}

/// Static imports and re-exports have a source field. Dynamic calls take a string.
pub(super) fn import_path<'t>(node: Node<'t>, source: &str) -> Option<Node<'t>> {
    let path = match node.kind() {
        "import_statement" | "export_statement" | "import_require_clause" => {
            node.child_by_field_name("source")
        }
        "call_expression" => called(node, source),
        _ => None,
    };
    path.filter(|s| s.kind() == "string")
}

/// The string named by `import("x")` or `require("x")`, past any comment argument.
fn called<'t>(call: Node<'t>, source: &str) -> Option<Node<'t>> {
    let callee = &source[call.child(0)?.byte_range()];
    let arguments = call.child_by_field_name("arguments")?;
    let first = (arguments.named_children(&mut arguments.walk())).find(|a| a.kind() != "comment");
    first.filter(|_| matches!(callee, "import" | "require"))
}

/// Lists files a relative script import may name: the path itself, the path with each
/// script extension or index file, and TypeScript sources imported by their `.js` names.
pub(super) fn candidates(base: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![base.to_owned()];
    for (extension, _) in SCRIPTS {
        let mut file = base.as_os_str().to_owned();
        file.push(format!(".{extension}"));
        candidates.push(file.into());
    }
    let index = SCRIPTS
        .iter()
        .map(|(ext, _)| base.join(format!("index.{ext}")));
    candidates.extend(index);
    if Language::from_path(base) == Some(Language::JavaScript) {
        let typescript = SCRIPTS
            .iter()
            .filter(|(_, language)| matches!(language, Language::TypeScript | Language::Tsx));
        candidates.extend(typescript.map(|(extension, _)| base.with_extension(extension)));
    }
    candidates
}

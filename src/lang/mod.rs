//! Selects grammars and translates syntax into names, declaration ranges and imports.

pub mod go;
mod javascript;
pub mod python;
pub mod rust;
mod svelte;

use std::path::{Path, PathBuf};
use tree_sitter::{Node, Parser, Tree};
use tree_sitter_typescript as ts;

/// A module a file imports, as written, and the Python name taken from it.
pub struct Import {
    pub line: usize,
    pub source: String,
    pub name: Option<String>,
}

/// A supported source language.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Go,
    Rust,
    Python,
    TypeScript,
    Tsx,
    JavaScript,
    Svelte,
}

/// Script extensions in import resolution order.
const SCRIPTS: &[(&str, Language)] = &[
    ("ts", Language::TypeScript),
    ("tsx", Language::Tsx),
    ("mts", Language::TypeScript),
    ("cts", Language::TypeScript),
    ("js", Language::JavaScript),
    ("jsx", Language::JavaScript),
    ("mjs", Language::JavaScript),
    ("cjs", Language::JavaScript),
    ("svelte", Language::Svelte),
];

impl Language {
    /// Recognizes a supported source file by its extension.
    pub fn from_path(path: impl AsRef<Path>) -> Option<Self> {
        let extension = path.as_ref().extension()?.to_str()?;
        match extension {
            "go" => Some(Self::Go),
            "rs" => Some(Self::Rust),
            "py" | "pyi" => Some(Self::Python),
            _ => SCRIPTS
                .iter()
                .find(|(ext, _)| *ext == extension)
                .map(|p| p.1),
        }
    }

    /// Names the language in reports and extracted records.
    pub fn name(self) -> &'static str {
        match self {
            Self::Go => "go",
            Self::Rust => "rust",
            Self::Python => "python",
            Self::TypeScript | Self::Tsx => "typescript",
            Self::JavaScript => "javascript",
            Self::Svelte => "svelte",
        }
    }

    /// JSX, TSX and the scripts embedded in Svelte use the same binding rules.
    fn is_script(self) -> bool {
        matches!(
            self,
            Self::JavaScript | Self::TypeScript | Self::Tsx | Self::Svelte
        )
    }

    /// Discard comments and Python string statements before counting code rows.
    pub fn is_comment(self, node: Node<'_>) -> bool {
        COMMENTS.contains(&node.kind()) || self == Self::Python && python::is_docstring(node)
    }

    /// Recognise declarations that appear as classes or structs in an outline.
    pub fn is_class(self, node: Node<'_>) -> bool {
        match self {
            Self::Go => go::fields(node).is_some(),
            Self::Rust => node.kind() == "struct_item",
            _ => CLASSES.contains(&node.kind()),
        }
    }

    /// Name of the container in find and extract output.
    pub fn class_kind(self) -> &'static str {
        match self {
            Self::Go | Self::Rust => "struct",
            _ => "class",
        }
    }

    /// Relative imports have an ordered set of candidate paths to check on disk.
    pub fn import_candidates(self, directory: PathBuf, import: &Import) -> Vec<PathBuf> {
        match self {
            _ if !import.source.starts_with('.') => Vec::new(),
            Self::Go | Self::Rust => Vec::new(),
            Self::Python => python::candidates(directory, import),
            Self::JavaScript | Self::TypeScript | Self::Tsx | Self::Svelte => {
                javascript::candidates(&directory.join(&import.source))
            }
        }
    }

    /// Parses a whole file, or the independent module and instance scripts of a component.
    pub fn parse(self, source: &str) -> Result<Vec<Tree>, String> {
        let grammar = match self {
            Self::Go => tree_sitter_go::LANGUAGE,
            Self::Rust => tree_sitter_rust::LANGUAGE,
            Self::Python => tree_sitter_python::LANGUAGE,
            Self::TypeScript | Self::Svelte => ts::LANGUAGE_TYPESCRIPT,
            Self::Tsx | Self::JavaScript => ts::LANGUAGE_TSX,
        };
        let mut parser = Parser::new();
        parser
            .set_language(&grammar.into())
            .map_err(|error| format!("could not configure the parser: {error}"))?;
        if self == Self::Svelte {
            return svelte::parse(parser, source);
        }
        let tree = parser
            .parse(source, None)
            .ok_or("the parser returned no tree")?;
        Ok(vec![tree])
    }
}

/// A named function owns its rows. Closures always fold into the surrounding function.
pub const FUNCTIONS: &[&str] = &[
    "function_item",
    "function_definition",
    "function_declaration",
    "method_declaration",
    "function_expression",
    "arrow_function",
    "method_definition",
    "generator_function_declaration",
    "generator_function",
];
pub const CLOSURES: &[&str] = &["closure_expression", "lambda", "func_literal"];
pub const COMMENTS: &[&str] = &["comment", "line_comment", "block_comment"];

/// Classes and impls qualify members, except inside detached expressions.
const CLASSES: &[&str] = &[
    "class_definition",
    "class_declaration",
    "abstract_class_declaration",
    "class",
];
const DETACHED: &[&str] = &[
    "object",
    "decorator",
    "class_heritage",
    "class_static_block",
];

/// Source text and language conventions for naming a declaration and finding its extent.
pub struct Source<'a> {
    pub language: Language,
    pub text: &'a str,
    exports: Vec<String>,
}

impl<'a> Source<'a> {
    pub fn new(language: Language, text: &'a str) -> Self {
        Self {
            language,
            text,
            exports: Vec::new(),
        }
    }

    /// Record one import per path, sharing the handling of quoted module specifiers.
    pub fn imports(&self, node: Node<'_>, list: &mut Vec<Import>) {
        let path = match self.language {
            Language::Rust => return rust::imports(node, self.text, list),
            Language::Python => return python::imports(node, self.text, list),
            Language::Go => go::import_path(node),
            Language::JavaScript | Language::TypeScript | Language::Tsx | Language::Svelte => {
                javascript::import_path(node, self.text)
            }
        };
        if let Some(path) = path.filter(|p| !p.has_error()) {
            let quoted = &self.text[path.byte_range()];
            list.push(Import {
                line: node.start_position().row + 1,
                source: quoted[1..quoted.len() - 1].to_owned(),
                name: None,
            });
        }
    }

    /// A script can export a name after declaring it. Each Svelte script has its own scope.
    pub fn read_exports(&mut self, root: Node<'_>) {
        if self.language.is_script() {
            self.exports = javascript::export_names(root, self.text);
        }
    }

    /// Test visibility using the declaration and any separate export list.
    pub fn exported(&self, declaration: Node<'_>, name: &str) -> bool {
        match self.language {
            Language::Go => go::exported(declaration, name),
            Language::Python => python::exported(declaration, name),
            Language::Rust => rust::exported(declaration),
            Language::JavaScript | Language::TypeScript | Language::Tsx | Language::Svelte => {
                javascript::exported(declaration, name, &self.exports)
            }
        }
    }

    /// Named declarations use the grammar's name field. Scripts also bind callbacks.
    pub fn unit_name(&self, node: Node<'_>, nested: bool) -> Option<String> {
        if self.language.is_script() {
            return javascript::unit_name(self, node, nested);
        }
        let name = self.node_text(node.child_by_field_name("name")?)?;
        Some(self.qualify(node, name))
    }

    /// Include the binding and any wrappers that name a script declaration.
    pub fn declaration<'t>(&self, node: Node<'t>) -> Node<'t> {
        if self.language.is_script() {
            javascript::declaration(self, node)
        } else {
            node
        }
    }

    /// A shared declaration can hold several separately addressable bindings.
    pub fn selection_start(&self, node: Node<'_>, start: usize) -> usize {
        if self.language.is_script() {
            javascript::selection_start(node, start)
        } else {
            start
        }
    }

    /// Prefixes a member with its containers up to the nearest function or detached
    /// expression, as in `View.render`, `Type::method` or `Outer.Inner.method`.
    fn qualify(&self, member: Node<'_>, name: String) -> String {
        match self.scope(member) {
            Some(scope) if self.language == Language::Rust => format!("{scope}::{name}"),
            Some(scope) => format!("{scope}.{name}"),
            None => name,
        }
    }

    /// Names the class, impl or trait holding a member, unless a function or a detached
    /// expression (an object, decorator, heritage clause or static block) holds it first.
    pub fn scope(&self, member: Node<'_>) -> Option<String> {
        if self.language == Language::Go {
            return self.node_text(go::receiver(member)?);
        }
        for node in std::iter::successors(member.parent(), Node::parent) {
            let kind = node.kind();
            if CLASSES.contains(&kind) || matches!(kind, "impl_item" | "trait_item") {
                return Some(self.class_name(node));
            }
            let stops = [FUNCTIONS, CLOSURES, DETACHED];
            if stops.iter().any(|kinds| kinds.contains(&kind)) {
                break;
            }
        }
        None
    }

    /// Names a class or container by itself (qualified), its implemented type's own name, or
    /// its binding.
    pub fn class_name(&self, class: Node<'_>) -> String {
        if let Some(name) = class
            .child_by_field_name("name")
            .and_then(|n| self.node_text(n))
        {
            return self.qualify(class, name);
        }
        match self.language {
            Language::Rust => rust::implemented(self.text, class).map(|n| self.qualify(class, n)),
            lang if lang.is_script() => javascript::bound_name(self, class, true),
            _ => None,
        }
        .unwrap_or_else(|| "<anonymous>".to_owned())
    }

    fn node_text(&self, node: Node<'_>) -> Option<String> {
        self.text.get(node.byte_range()).map(str::to_owned)
    }
}

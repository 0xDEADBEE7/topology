//! Parses source with tree-sitter into the record every command reads: what one file
//! declares, imports and measures, with each function unit measured from its language's
//! grammar.

use crate::complexity::{self, Costs, Fields};
use crate::lang::{self, Import, Language, Source};
use crate::location::Selector;
use crate::syntax;
use std::{cmp::Reverse, ops::Range};
use tree_sitter::Node;

/// A function, or a class with zero metrics: its extent, description, header and measures.
pub struct Unit {
    pub name: String,
    pub line_start: usize,
    pub line_end: usize,
    /// Half-open source bytes, distinguishing declarations on the same line.
    pub span: Range<usize>,
    /// Code lines the function owns: those no smaller unit's range holds.
    pub loc: usize,
    pub cognitive: u32,
    /// Only functions selected for a score explanation keep per-line costs.
    pub costs: Option<Box<Costs>>,
    /// First paragraph of its doc comment or docstring.
    pub doc: Option<String>,
    /// Declaration text up to the body, with whitespace collapsed.
    pub signature: String,
    /// Whether this declaration is public under its language's visibility rules.
    pub exported: bool,
    /// The class, impl or trait whose name qualifies this one.
    pub parent: Option<String>,
}

/// Collects a file's declarations, imports, size, description and parse status.
pub struct FileInfo {
    pub language: Language,
    pub path: String,
    /// Code lines: lines with text that is neither a comment nor a Python string statement.
    pub loc: usize,
    pub doc: Option<String>,
    /// Counts syntax-error nodes; nonzero means only the recoverable code was measured.
    pub parse_errors: usize,
    pub fns: Vec<Unit>,
    pub classes: Vec<Unit>,
    pub imports: Vec<Import>,
}

impl FileInfo {
    /// Pairs each declaration with its kind: `function`, or `class` (`struct` in Rust and Go).
    pub fn units(&self) -> impl Iterator<Item = (&Unit, &'static str)> {
        let class = self.language.class_kind();
        let fns = self.fns.iter().map(|unit| (unit, "function"));
        fns.chain(self.classes.iter().map(move |unit| (unit, class)))
    }
}

/// Matches the full name or the last segment of `View.render` or `Type::method`.
pub fn is_named(symbol: &str, query: &str) -> bool {
    symbol == query || symbol.rsplit(['.', ':']).next() == Some(query)
}

/// Measures one source file, warning when only part of it could be parsed.
pub fn analyse(
    path: &str,
    source: &str,
    explain: Option<Selector<'_>>,
) -> Result<FileInfo, String> {
    let language = Language::from_path(path).ok_or("unsupported language")?;
    let trees = language.parse(source)?;
    let mut walker = Walker {
        source: Source::new(language, source),
        explain,
        code: vec![false; source.lines().count() + 1],
        fns: Vec::new(),
        classes: Vec::new(),
        imports: Vec::new(),
        spans: Vec::new(),
    };
    let (mut parse_errors, mut doc) = (0, None);
    for tree in trees {
        let root = tree.root_node();
        walker.source.read_exports(root);
        walker.walk(root, None, 0);
        parse_errors += syntax_errors(root);
        doc = doc.or_else(|| syntax::module_doc(language, source, root));
    }
    if parse_errors > 0 {
        eprintln!("warning: {path}: syntax errors: {parse_errors}; measured the recoverable code");
    }
    Ok(FileInfo {
        language,
        path: path.to_owned(),
        loc: walker.code.iter().filter(|code| **code).count(),
        doc,
        parse_errors,
        fns: walker.units(),
        classes: walker.classes,
        imports: walker.imports,
    })
}

/// Counts the ERROR and MISSING nodes left by tree-sitter's error recovery.
fn syntax_errors(node: Node<'_>) -> usize {
    if node.is_error() || node.is_missing() {
        return 1;
    }
    let mut cursor = node.walk();
    let children = node.children(&mut cursor).filter(|child| child.has_error());
    children.map(syntax_errors).sum()
}

/// Walks one syntax tree and collects units, classes, imports and code rows.
struct Walker<'a> {
    source: Source<'a>,
    explain: Option<Selector<'a>>,
    /// Whether each row holds code: text that is neither a comment nor a string statement.
    code: Vec<bool>,
    fns: Vec<Unit>,
    classes: Vec<Unit>,
    imports: Vec<Import>,
    /// Original declaration lengths for line ownership, before separating siblings.
    spans: Vec<usize>,
}

impl Walker<'_> {
    /// Visits a node inside `unit`: opens named units, folds unnamed callbacks, and adds
    /// cognitive increments and code rows to the unit that owns them.
    fn walk(&mut self, node: Node<'_>, unit: Option<usize>, nesting: u32) {
        if self.source.language.is_comment(node) {
            return;
        }
        let start = (node.start_position().row, node.start_byte());
        if node.child_count() == 0 {
            return self.mark_code(start, node.end_byte());
        }
        if self.source.language.is_class(node) {
            self.classes
                .push(self.unit(node, self.source.class_name(node)));
        }
        self.source.imports(node, &mut self.imports);
        let (unit, nesting, nested) = self.enter(node, unit, nesting);
        let (mut cursor, mut gap) = (node.walk(), start);
        let mut more = cursor.goto_first_child();
        while more {
            let child = cursor.node();
            let deeper = nested.contains(&cursor.field_name().unwrap_or(""));
            self.mark_code(gap, child.start_byte());
            self.walk(child, unit, nesting + u32::from(deeper));
            gap = (child.end_position().row, child.end_byte());
            more = cursor.goto_next_sibling();
        }
        self.mark_code(gap, node.end_byte());
    }

    /// Starts a named function, folds a closure or charges a decision to the active function.
    fn enter(
        &mut self,
        node: Node<'_>,
        unit: Option<usize>,
        nesting: u32,
    ) -> (Option<usize>, u32, Fields) {
        let kind = node.kind();
        let function = lang::FUNCTIONS.contains(&kind);
        if function {
            if let Some(name) = self.source.unit_name(node, unit.is_some()) {
                let mut f = self.unit(node, name);
                self.spans.push(f.span.len());
                f.span.start = self.source.selection_start(node, f.span.start);
                if self.explain.is_some_and(|s| s.matches(&f)) {
                    f.costs = Some(Box::default());
                }
                self.fns.push(f);
                return (Some(self.fns.len() - 1), 0, &[]);
            }
        }
        if function || lang::CLOSURES.contains(&kind) {
            return (unit, nesting, &["body"]);
        }
        let Some(index) = unit else {
            return (unit, nesting, &[]);
        };
        let f = &mut self.fns[index];
        let (points, nested) =
            complexity::increment(self.source.language, node, nesting, f.costs.as_deref_mut());
        f.cognitive += points;
        (unit, nesting, nested)
    }

    /// Describes a function or class from its declaration: where it starts, its doc, its
    /// header up to the body, whether it is exported, and its container.
    fn unit(&self, node: Node<'_>, name: String) -> Unit {
        let declaration = self.source.declaration(node);
        let anchor = syntax::anchor(declaration);
        let line_start = declaration.start_position().row + 1;
        let line_end = node.end_position().row + 1;
        Unit {
            line_start,
            line_end,
            span: declaration.start_byte()..node.end_byte(),
            loc: 0,
            cognitive: 0,
            costs: None,
            doc: syntax::doc(self.source.language, self.source.text, node, anchor),
            signature: syntax::signature(self.source.text, node, anchor),
            exported: self.source.exported(declaration, &name),
            parent: self.source.scope(node),
            name,
        }
    }

    /// Gives each code row to the smallest unit holding it, in rows and then bytes, and to
    /// the earlier one on equal ranges.
    fn units(&mut self) -> Vec<Unit> {
        let mut owners = vec![None; self.code.len()];
        let mut order: Vec<_> = (0..self.fns.len()).collect();
        let rows = |i: usize| self.fns[i].line_end - self.fns[i].line_start;
        order.sort_by_key(|&i| Reverse((rows(i), self.spans[i], i)));
        for i in order {
            let unit = &self.fns[i];
            owners[unit.line_start - 1..unit.line_end.min(self.code.len())].fill(Some(i));
        }
        for (owner, code) in owners.into_iter().zip(&self.code) {
            if let (Some(i), true) = (owner, code) {
                self.fns[i].loc += 1;
            }
        }
        std::mem::take(&mut self.fns)
    }

    /// Marks the rows of source text that no child node covers, such as tokens and the
    /// grammar's hidden tokens, as code; Unicode and zero-width spaces are blank.
    fn mark_code(&mut self, (row, start): (usize, usize), end: usize) {
        let text = self.source.text.get(start..end).unwrap_or_default();
        let blank = |c: char| c.is_whitespace() || "\u{200B}\u{2060}\u{FEFF}".contains(c);
        for (code, line) in self.code.iter_mut().skip(row).zip(text.split('\n')) {
            *code |= !line.trim_matches(blank).is_empty();
        }
    }
}

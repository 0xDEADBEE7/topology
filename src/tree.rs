//! Renders repository, file, and symbol topology, and finds declarations by name.

use crate::location::{self, Selector};
use crate::walk::{is_named, FileInfo, Unit};
use std::{cmp::Reverse, collections::BTreeMap, fs, path::Path};

/// Displays repository, file, or symbol detail according to the target path, returning
/// false when a symbol is missing or ambiguous.
pub fn inspect(target: &str) -> Result<bool, String> {
    if let Some((path, symbol)) = location::target(target) {
        return show_symbol(path, symbol, false);
    }
    match Path::new(target).is_file() {
        true => show_file(target)?,
        false => run_directory(target)?,
    }
    Ok(true)
}

/// A directory with sorted children, or a file with its description.
#[derive(Default)]
struct Entry {
    children: BTreeMap<String, Entry>,
    doc: Option<String>,
}

type Rows = Vec<(String, Option<String>)>;

/// Builds the directory tree once so rendering a branch never scans later files.
fn run_directory(root: &str) -> Result<(), String> {
    let canonical = fs::canonicalize(root).map_err(|e| format!("{root}: {e}"))?;
    let mut tree = Entry::default();
    for file in crate::paths::analyse(&[&canonical], &canonical, true)? {
        let mut entry = &mut tree;
        for name in file.path.split('/') {
            entry = entry.children.entry(name.to_owned()).or_default();
        }
        entry.doc = file.doc;
    }
    let path = Path::new(root);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or(root);
    let mut rows = Vec::new();
    branches(tree, path, "", &mut rows);
    listing(&format!("{name}/"), read_docstring(path), rows);
    Ok(())
}

/// Adds a continuation rail down each subtree followed by another sibling.
fn branches(tree: Entry, path: &Path, prefix: &str, rows: &mut Rows) {
    let last = tree.children.len().saturating_sub(1);
    for (i, (name, child)) in tree.children.into_iter().enumerate() {
        let (branch, rail) = if i == last {
            ("└─ ", "   ")
        } else {
            ("├─ ", "│  ")
        };
        let label = format!("{prefix}{branch}{name}");
        if child.children.is_empty() {
            rows.push((label, child.doc));
        } else {
            let dir = path.join(name);
            rows.push((label + "/", read_docstring(&dir)));
            branches(child, &dir, &format!("{prefix}{rail}"), rows);
        }
    }
}

/// Reads a directory's description: the first line of its `.docstring` file.
fn read_docstring(directory: &Path) -> Option<String> {
    let content = fs::read_to_string(directory.join(".docstring")).ok()?;
    let line = content.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// Displays a file description and its declaration outline.
fn show_file(path: &str) -> Result<(), String> {
    let (_, file) = read(path, None)?;
    let mut units: Vec<_> = file.units().collect();
    units.sort_by_key(|(u, kind)| (u.line_start, Reverse(u.line_end), *kind == "function"));
    let mut rows = Vec::new();
    let mut containers = Vec::new();
    for (unit, _) in units {
        let range = (unit.line_start, unit.line_end);
        containers.retain(|&(_, end)| end >= unit.line_end);
        if containers.last() != Some(&range) {
            containers.push(range);
        }
        let indent = "  ".repeat(containers.len());
        rows.push((indent + &unit.label(), unit.doc.clone()));
    }
    listing(path, file.doc, rows);
    Ok(())
}

impl Unit {
    /// A symbol with its source range, as shown in outlines and scores.
    pub fn label(&self) -> String {
        format!("{} (L{}–{})", self.name, self.line_start, self.line_end)
    }
}

/// Aligns short entries, ignoring long labels when choosing the description column.
fn listing(header: &str, doc: Option<String>, rows: Rows) {
    let widths = rows
        .iter()
        .map(|(s, _)| s.trim_end_matches('/').chars().count());
    let width = widths.filter(|&w| w <= 40).max().unwrap_or(0) + 2;
    print_entry(header, doc, width);
    for (prefix, description) in rows {
        print_entry(&prefix, description, width);
    }
}

/// Shows source or score for each exact match, falling back to a unique short name.
pub fn show_symbol(path: &str, selector: Selector<'_>, explain: bool) -> Result<bool, String> {
    if let Selector::At(pos) = selector {
        pos.validate()?;
    }
    let (source, file) = read(path, explain.then_some(selector))?;
    let name = match selector {
        Selector::At(pos) => return Ok(location::show(&source, file, pos, explain)),
        Selector::Name(name) => name,
    };
    let mut shown: Vec<_> = file
        .units()
        .filter(|(_, kind)| !explain || *kind == "function")
        .map(|(u, _)| u)
        .filter(|u| is_named(&u.name, name))
        .collect();
    if shown.iter().any(|u| u.name == name) {
        shown.retain(|u| u.name == name);
    } else if shown.len() != 1 {
        println!("{} matches for '{path}::{name}':", shown.len());
        for unit in shown {
            println!("{path}::{}", unit.label());
        }
        return Ok(false);
    }
    for unit in shown {
        let lines = source.lines().take(unit.line_end).skip(unit.line_start - 1);
        show_unit(path, unit, lines);
    }
    Ok(true)
}

pub fn show_unit<'a>(path: &str, unit: &Unit, lines: impl Iterator<Item = &'a str>) {
    if let Some(costs) = &unit.costs {
        return crate::report::explain(path, unit, lines, costs);
    }
    println!("{path}::{}", unit.label());
    for line in lines {
        println!("{line}");
    }
}

/// Reads and analyses one named file, refusing anything else (a FIFO would block).
pub fn read(path: &str, explain: Option<Selector<'_>>) -> Result<(String, FileInfo), String> {
    let error = |e: std::io::Error| format!("{path}: {e}");
    if !fs::metadata(path).map_err(error)?.is_file() {
        return Err(format!("{path}: not a file"));
    }
    let source = fs::read_to_string(path).map_err(error)?;
    let file = crate::walk::analyse(path, &source, explain).map_err(|e| format!("{path}: {e}"))?;
    Ok((source, file))
}

/// Prints the declarations under `directory` that `query` names, returning false when none
/// does.
pub fn find(query: &str, directory: &str) -> Result<bool, String> {
    let mut found = Vec::new();
    for file in crate::paths::analyse(&[directory], Path::new("."), true)? {
        let named = |(unit, _): &(&Unit, _)| matches(&file.path, &unit.name, query);
        let mut units: Vec<_> = file.units().filter(named).collect();
        units.sort_by_key(|(unit, _)| unit.line_start);
        found.extend(units.iter().map(|(unit, kind)| {
            let (start, end) = (unit.line_start, unit.line_end);
            format!("{}::{} [{kind}] (L{start}–{end})", file.path, unit.name)
        }));
    }
    println!("{} matches for '{query}':", found.len());
    for row in &found {
        println!("{row}");
    }
    Ok(!found.is_empty())
}

/// Matches a declaration by name, or by `path::name` with or without the extension.
fn matches(path: &str, name: &str, query: &str) -> bool {
    let stem = path.rsplit_once('.').map_or(path, |(stem, _)| stem);
    is_named(name, query)
        || [path, stem]
            .iter()
            .any(|path| query == format!("{path}::{name}"))
}

/// Fits a description beside a tree entry, cutting it to the line.
fn print_entry(prefix: &str, description: Option<String>, target_width: usize) {
    let Some(description) = description else {
        return println!("{prefix}");
    };
    let width = prefix.chars().count();
    let separator = "─".repeat(target_width.saturating_sub(width).max(2));
    let available = 78usize.saturating_sub(width + separator.chars().count() + 4);
    let description = truncate_right(&description, available.max(24));
    println!("{prefix}  #{separator} {description}");
}

pub fn truncate_right(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    text.chars().take(width - 3).collect::<String>() + "..."
}

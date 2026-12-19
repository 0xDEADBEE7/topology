//! Maps source locations from the command line or a stream of diagnostics to declarations.

use crate::{
    lang::Language,
    tree,
    walk::{is_named, FileInfo, Unit},
};
use std::{
    cmp::Reverse,
    collections::HashSet,
    io::{self, BufRead, IsTerminal},
};

#[derive(Clone, Copy)]
pub enum Selector<'a> {
    Name(&'a str),
    At(Position),
}

impl Selector<'_> {
    /// Keep scoring detail only for candidates while walking the file.
    pub fn matches(&self, unit: &Unit) -> bool {
        match self {
            Self::Name(query) => is_named(&unit.name, query),
            Self::At(pos) => (unit.line_start..=unit.line_end).contains(&pos.line),
        }
    }
}

/// One-based line and optional byte column, as reported by ripgrep.
#[derive(Clone, Copy)]
pub struct Position {
    line: usize,
    column: Option<usize>,
}

impl Position {
    pub fn validate(self) -> Result<(), String> {
        if self.line == 0 || self.column == Some(0) {
            return Err("line and column start at 1".to_owned());
        }
        Ok(())
    }
}

/// Symbol names can themselves contain colons, including Rust paths.
pub fn target(arg: &str) -> Option<(&str, Selector<'_>)> {
    if let Some((path, name)) = arg.split_once("::") {
        return Some((path, Selector::Name(name)));
    }
    parse(arg, false).map(|(path, pos)| (path, Selector::At(pos)))
}

/// A diagnostic may have arbitrary text after its location. Ignore drive letters
/// and colons in directory names before the line number.
fn parse(input: &str, diagnostic: bool) -> Option<(&str, Position)> {
    let mut separators = input.match_indices(':');
    let (i, _) =
        separators.find(|(i, _)| input[i + 1..].starts_with(|c: char| c.is_ascii_digit()))?;
    let path = &input[..i];
    let mut parts = input[i + 1..].split(':');
    let line = parts.next()?.parse().ok()?;
    let next = parts.next();
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let column = match next {
        Some(s) if number(s) => Some(s.parse().ok()?),
        Some(_) if !diagnostic => return None,
        _ => None,
    };
    if path.is_empty() || !diagnostic && parts.next().is_some() {
        return None;
    }
    Some((path, Position { line, column }))
}

/// Keep only the current file's declarations and line offsets between hits.
struct Outline {
    file: FileInfo,
    offsets: Vec<usize>,
}

impl Outline {
    fn read(path: &str) -> Result<Self, String> {
        let (source, file) = tree::read(path, None)?;
        Ok(Self::new(&source, file))
    }

    fn new(source: &str, mut file: FileInfo) -> Self {
        let mut offsets = vec![0];
        offsets.extend(source.match_indices('\n').map(|(i, _)| i + 1));
        offsets.push(source.len());
        // A selected binding may start several lines after a shared `const`.
        // Align the excerpt and its cost rows without changing ownership metrics.
        for u in &mut file.fns {
            if u.span.start >= offsets[u.line_start] {
                u.line_start = offsets.partition_point(|&start| start <= u.span.start);
            }
        }
        Self { file, offsets }
    }

    fn offset(&self, pos: Position) -> Option<usize> {
        let start = *self.offsets.get(pos.line.checked_sub(1)?)?;
        let byte = start.checked_add(pos.column?.checked_sub(1)?)?;
        (byte < *self.offsets.get(pos.line)?).then_some(byte)
    }

    /// Keep the innermost declaration at each hit. Separate siblings on a line
    /// remain candidates until the caller supplies a column.
    fn enclosing(&self, pos: Position) -> Vec<&Unit> {
        let byte = self.offset(pos);
        let matches = |u: &&Unit| match pos.column {
            Some(_) => byte.is_some_and(|b| u.span.contains(&b)),
            None => (u.line_start..=u.line_end).contains(&pos.line),
        };
        let mut hits: Vec<_> = self.file.units().map(|(u, _)| u).filter(matches).collect();
        hits.sort_by_key(|u| (u.span.start, Reverse(u.span.end)));
        let mut leaves: Vec<&Unit> = Vec::new();
        for u in hits {
            if leaves.last().is_some_and(|p| p.span.end >= u.span.end) {
                leaves.pop();
            }
            leaves.push(u);
        }
        leaves
    }

    /// Fall back to a copyable location when a name or a line is ambiguous.
    fn label(&self, u: &Unit) -> String {
        let path = &self.file.path;
        let others = || {
            self.file
                .units()
                .map(|(v, _)| v)
                .filter(|v| v.span != u.span)
        };
        if others().any(|v| v.line_start == u.line_start) {
            let line = u.line_start;
            let column = u.span.start - self.offsets[line - 1] + 1;
            return format!("{path}:{line}:{column}  {}", u.label());
        }
        if others().any(|v| v.name == u.name) {
            return format!("{path}:{}  {}", u.line_start, u.label());
        }
        format!("{path}::{}", u.label())
    }

    fn labels(&self, pos: Position) -> impl Iterator<Item = String> + '_ {
        self.enclosing(pos).into_iter().map(|u| self.label(u))
    }

    fn excerpt<'a>(&self, source: &'a str, u: &Unit) -> &'a str {
        let adjacent = |(v, _): (&Unit, _)| {
            v.line_end == u.line_start && v.span.end <= u.span.start
                || v.line_start == u.line_end && v.span.start >= u.span.end
        };
        if self.file.units().any(adjacent) {
            return &source[u.span.clone()];
        }
        &source[self.offsets[u.line_start - 1]..self.offsets[u.line_end]]
    }
}

/// Read just one declaration, keeping adjacent declarations out of the excerpt.
pub fn show(source: &str, file: FileInfo, pos: Position, explain: bool) -> bool {
    let outline = Outline::new(source, file);
    let path = &outline.file.path;
    let mut hits = outline.enclosing(pos);
    if explain {
        hits.retain(|u| u.costs.is_some());
    }
    let [u] = hits.as_slice() else {
        println!("{} matches at {path}:{}:", hits.len(), pos.line);
        for u in hits {
            println!("{}", outline.label(u));
        }
        return false;
    };
    tree::show_unit(path, u, outline.excerpt(source, u).lines());
    true
}

const EXPECTED: &str = "at expects file:line[:column] or a pipe of locations";

pub fn at(target: &str) -> Result<bool, String> {
    let (path, pos) = parse(target, false).ok_or(EXPECTED)?;
    pos.validate()?;
    let mut found = false;
    for label in Outline::read(path)?.labels(pos) {
        println!("{label}");
        found = true;
    }
    Ok(found)
}

/// Ignore non-location text such as diagnostic summaries. Keep first-hit order.
pub fn pipe() -> Result<bool, String> {
    let input = io::stdin();
    if input.is_terminal() {
        return Err(EXPECTED.to_owned());
    }
    let mut last = String::new();
    let mut outline = None;
    let mut seen = HashSet::new();
    for row in input.lock().lines() {
        let row = row.map_err(|e| format!("stdin: {e}"))?;
        let Some((path, pos)) = parse(&row, true) else {
            continue;
        };
        if last != path {
            last = path.to_owned();
            outline = Language::from_path(path).and_then(|_| {
                Outline::read(path)
                    .map_err(|e| eprintln!("warning: {e}"))
                    .ok()
            });
        }
        let Some(current) = &outline else { continue };
        for label in current.labels(pos) {
            if seen.insert(label.clone()) {
                println!("{label}");
            }
        }
    }
    Ok(!seen.is_empty())
}

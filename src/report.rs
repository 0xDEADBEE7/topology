//! Rates functions and shows the strongest findings first, or a full per-file breakdown.

use crate::complexity::{Cost, Costs};
use crate::walk::{FileInfo, Unit};
use std::{cmp::Reverse, collections::BinaryHeap, io::IsTerminal};

/// Upper bounds for green and yellow, in code lines and cognitive complexity.
const LINES: (usize, usize) = (40, 75);
const COG: (u32, u32) = (10, 15);

/// A function takes the worse band of its two metrics.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    Green,
    Yellow,
    Red,
}

impl Band {
    /// Stable, uncoloured spelling for JSON records.
    pub fn name(self) -> &'static str {
        ["green", "yellow", "red"][self as usize]
    }

    /// Pads before adding terminal escapes so every column stays aligned.
    fn label(self, colour: bool) -> String {
        let name = self.name();
        if colour {
            let code = [32, 33, 31][self as usize];
            format!("\x1b[{code}m{name:6}\x1b[0m")
        } else {
            format!("{name:6}")
        }
    }
}

/// Rates a function by length and cognitive complexity.
pub fn function_band(f: &Unit) -> Band {
    if f.loc > LINES.1 || f.cognitive > COG.1 {
        Band::Red
    } else if f.loc > LINES.0 || f.cognitive > COG.0 {
        Band::Yellow
    } else {
        Band::Green
    }
}

/// Higher bands and metrics come first, followed by source order and the display target.
type Finding = (Reverse<(Band, u32, usize)>, usize, String);

/// Whole-scan totals stay independent of the display limit.
#[derive(Default)]
struct Totals {
    files: usize,
    partial: usize,
    functions: usize,
    counts: [usize; 3],
    lines: [usize; 3],
    docs: [usize; 2],
    top: BinaryHeap<Finding>,
}

impl Totals {
    /// Counts every function and evicts the lowest ranked finding at the limit.
    fn add(&mut self, path: &str, f: &Unit, limit: usize) {
        let band = function_band(f);
        self.counts[band as usize] += 1;
        self.lines[band as usize] += f.loc;
        self.docs[1] += usize::from(f.doc.is_some());
        self.functions += 1;
        if band != Band::Green && limit > 0 {
            let key = Reverse((band, f.cognitive, f.loc));
            let target = format!("{path}::{}", f.label());
            self.top.push((key, self.functions, target));
            if self.top.len() > limit {
                self.top.pop();
            }
        }
    }

    /// Shows counts for the whole scan and optional line shares and coverage.
    fn print(&self, detail: bool) -> Result<(), String> {
        if self.files == 0 {
            return Err("no supported source files to score (tests need --tests)".to_owned());
        }
        let [_, yellow, red] = self.counts;
        let (files, functions) = (self.files, self.functions);
        let partial = match self.partial {
            0 => String::new(),
            n => format!(", {n} partially parsed"),
        };
        println!("Files {files}, functions {functions}, {red} red, {yellow} yellow{partial}");
        if detail {
            let total = self.lines.iter().sum::<usize>().max(1) as f64;
            let [_, y, r] = self.lines.map(|n| 100.0 * n as f64 / total);
            let [modules, docs] = self.docs;
            println!("Function lines {r:.1}% red, {y:.1}% yellow. Docs on {modules}/{files} files and {docs}/{functions} functions.");
        }
        Ok(())
    }
}

fn use_colour() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
}

/// Keeps only the requested number of findings, breaking ties in scan order.
pub fn score(files: impl Iterator<Item = FileInfo>, limit: Option<usize>) -> Result<(), String> {
    let colour = use_colour();
    let (detail, limit) = (limit.is_none(), limit.unwrap_or(0));
    let mut totals = Totals::default();
    for file in files {
        if detail {
            breakdown(&file, colour, totals.files == 0);
        }
        totals.files += 1;
        totals.partial += usize::from(file.parse_errors > 0);
        totals.docs[0] += usize::from(file.doc.is_some());
        for f in &file.fns {
            totals.add(&file.path, f, limit);
        }
    }
    totals.print(detail)?;
    let omitted = totals.functions - totals.counts[0] - totals.top.len();
    for (Reverse((band, cog, loc)), _, target) in totals.top.into_sorted_vec() {
        finding(band.label(colour), cog, loc, &target);
    }
    if omitted > 0 && limit > 0 {
        println!("{omitted} more. Narrow the path or increase --limit.");
    }
    Ok(())
}

fn finding(label: String, cog: u32, loc: usize, target: &str) {
    println!("{label} {cog:>3} cog {loc:>4} lines  {target}");
}

/// Keeps the score row intact, followed by each contributing line in source order.
pub fn explain<'a>(path: &str, f: &Unit, mut lines: impl Iterator<Item = &'a str>, costs: &Costs) {
    let target = format!("{path}::{}", f.label());
    finding(
        function_band(f).label(use_colour()),
        f.cognitive,
        f.loc,
        &target,
    );
    let mut previous = f.line_start - 1;
    for (&line, cost) in costs {
        let code = lines.nth(line - previous - 1).unwrap_or_default().trim();
        previous = line;
        let indent = "  ".repeat(cost.depth as usize);
        let note = causes(cost);
        let width = 96usize.saturating_sub(10 + indent.len() + note.len());
        let code = crate::tree::truncate_right(code, width.max(24));
        let points = cost.base + cost.nesting + cost.logic;
        println!("{line:>4} {points:+3}  {indent}{code}{note}");
    }
}

/// A single decision is visible from its indentation. Spell out compound costs.
fn causes(cost: &Cost) -> String {
    if cost.base == 1 && cost.logic == 0 {
        return String::new();
    }
    let mut terms = Vec::new();
    if cost.base > 0 {
        terms.push(format!("{} base", cost.base));
    }
    if cost.nesting > 0 {
        terms.push(format!("{} nesting", cost.nesting));
    }
    if cost.logic > 0 {
        terms.push(format!("{} logic", cost.logic));
    }
    format!("  [{}]", terms.join(" + "))
}

/// Explains each metric without repeating thresholds on every row.
pub fn guide(explain: bool) {
    let (a, b) = LINES;
    let (c, d) = COG;
    println!("Yellow above {a} lines or {c} cog. Red above {b} lines or {d} cog.");
    println!("Cog measures cognitive complexity. File lines and docs are unrated.");
    if explain {
        println!("Rows show line number, points and source. Indentation shows nesting.");
        println!("Base counts decisions and labelled jumps. Logic counts runs of like boolean operators.");
    }
}

/// Prints all functions in source order, leaving paths and names intact.
fn breakdown(file: &FileInfo, colour: bool, first: bool) {
    if first {
        println!("Band   Lines  Cog  Doc  File / function");
    }
    let doc = |present| if present { "yes" } else { " no" };
    let mark = if file.parse_errors > 0 { " ~" } else { "" };
    let (loc, path) = (file.loc, &file.path);
    let module = doc(file.doc.is_some());
    println!("       {loc:>5}       {module}  {path}{mark}");
    for f in &file.fns {
        let band = function_band(f).label(colour);
        let doc = doc(f.doc.is_some());
        let (loc, cog) = (f.loc, f.cognitive);
        println!("{band} {loc:>5} {cog:>4}  {doc}    {}", f.label());
    }
}

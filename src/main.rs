//! Dispatches progressive inspection, scoring, and extraction commands.

mod complexity;
mod extract;
mod lang;
mod location;
mod paths;
mod report;
mod syntax;
mod tree;
mod walk;

use std::{ffi::OsString, path::Path};

#[cfg(unix)]
extern "C" {
    fn signal(signum: i32, handler: usize) -> usize;
}

/// Every command form, printed by `--help` and with a usage error.
const USAGE: &str = "usage: topo [<path> | <file>::<symbol> | <file>:<line>[:<column>]]
       topo find <name> [<dir>]
       topo at [<file>:<line>[:<column>]]
       topo score [--limit N | --detail] [--guide] [--tests] [<path>...]
       topo score [--guide] <file>::<function>
       topo score [--guide] <file>:<line>[:<column>]
       topo extract [<path>]
       topo --help | --version

score shows the top 5 red or yellow functions. Use --limit 0 for totals,
--detail for every function, --tests to include tests, --guide for thresholds.
Score a file::function to see which lines contribute to its complexity.
at shows enclosing declarations. Pipe in rg -n or file:line:column diagnostics.
Lines and byte columns start at 1.";

/// Runs one command and exits 0 on success, 1 when nothing matched and 2 on an error.
fn main() {
    // SAFETY: restores the default action (SIG_DFL) for SIGPIPE (13) before any output,
    // so a closed pipe such as `topo extract . | head` ends the process quietly.
    #[cfg(unix)]
    unsafe {
        signal(13, 0);
    }
    let status = match run(std::env::args_os().skip(1).collect()) {
        Ok(found) => i32::from(!found),
        Err(error) => {
            eprintln!("error: {error}");
            2
        }
    };
    std::process::exit(status);
}

/// Routes arguments to a command, returning false when it found nothing; an argument that
/// is not Unicode reads as an unknown option.
fn run(args: Vec<OsString>) -> Result<bool, String> {
    let args: Vec<&str> = args.iter().map(|arg| arg.to_str().unwrap_or("-")).collect();
    match args.as_slice() {
        _ if args.contains(&"--help") || args.contains(&"-h") => println!("{USAGE}"),
        ["--version" | "-V"] => println!("topo {}", env!("CARGO_PKG_VERSION")),
        ["score", rest @ ..] => return score(rest),
        _ if args.iter().any(|arg| arg.starts_with('-')) => return Err(USAGE.to_owned()),
        ["at"] => return location::pipe(),
        ["at", target] => return location::at(target),
        ["find", name] | ["find", name, _] => return tree::find(name, args.get(2).unwrap_or(&".")),
        ["extract"] => extract::run(".")?,
        ["extract", target] => extract::run(target)?,
        [] => return tree::inspect("."),
        [target] if *target != "find" => return tree::inspect(target),
        _ => return Err(USAGE.to_owned()),
    }
    Ok(true)
}

/// Explains one function or ranks the functions in a scan.
fn score(args: &[&str]) -> Result<bool, String> {
    let (mut limit, mut detail, mut tests, mut guide) = (None, false, false, false);
    let mut paths = Vec::new();
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        match arg {
            "--limit" => {
                let n = args.next().and_then(|n| n.parse::<usize>().ok());
                limit = Some(n.ok_or("--limit needs a non-negative integer")?);
            }
            "--detail" => detail = true,
            "--guide" => guide = true,
            "--tests" => tests = true,
            flag if flag.starts_with('-') => return Err(format!("unknown option: {flag}")),
            path => paths.push(path),
        }
    }
    let target = paths.iter().find_map(|p| location::target(p));
    let found = match target {
        Some(_) if paths.len() != 1 || detail || limit.is_some() => {
            return Err("score a function on its own, without --limit or --detail".to_owned());
        }
        Some((path, selector)) => tree::show_symbol(path, selector, true)?,
        None => {
            score_paths(&paths, limit, detail, tests)?;
            true
        }
    };
    if found && guide {
        report::guide(target.is_some());
    }
    Ok(found)
}

/// Scores the given paths or the working directory by default.
fn score_paths(
    paths: &[&str],
    limit: Option<usize>,
    detail: bool,
    tests: bool,
) -> Result<(), String> {
    if detail && limit.is_some() {
        return Err("choose either --limit or --detail".to_owned());
    }
    let paths = if paths.is_empty() { &["."] } else { paths };
    let files = paths::analyse(paths, Path::new("."), tests)?;
    report::score(files, (!detail).then_some(limit.unwrap_or(5)))
}

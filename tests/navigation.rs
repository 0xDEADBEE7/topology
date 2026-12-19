//! Exercises location lookup, source selection and scoring on the same declarations.

use std::process::Command;

fn topo(args: &[&str], status: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_topo"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(status), "{args:?}: {out:?}");
    assert!(out.stderr.is_empty(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn locations_select_the_innermost_named_declaration() {
    for (file, line, name) in [
        ("rust/semantics.rs", 47, "helper"),
        ("rust/semantics.rs", 49, "Shape::new"),
        ("typescript/semantics.tsx", 12, "select"),
        ("typescript/semantics.tsx", 14, "List"), // folded callback
        ("python/semantics.py", 70, "Popen.Inner.deep"),
        ("go/primes.go", 42, "classify"),
    ] {
        let path = format!("tests/fixtures/{file}");
        let location = format!("{path}:{line}");
        let symbol = format!("{path}::{name}");
        let source = topo(&[&symbol], 0);
        assert_eq!(
            topo(&["at", &location], 0).trim(),
            source.lines().next().unwrap()
        );
        assert_eq!(topo(&[&location], 0), source);
        assert_eq!(topo(&["score", &location], 0), topo(&["score", &symbol], 0));
    }
}

#[test]
fn classes_and_structs_have_source_but_no_function_score() {
    for (location, name) in [
        ("python/semantics.py:68", "Popen.Inner"),
        ("go/primes.go:29", "Box"),
    ] {
        let target = format!("tests/fixtures/{location}");
        let label = topo(&["at", &target], 0);
        assert!(label.contains(&format!("::{name} (L")), "{label}");
        assert!(topo(&[&target], 0).starts_with(&label));
        topo(&["score", &target], 1);
    }
}

#[test]
fn svelte_locations_distinguish_same_name_functions_in_the_original_file() {
    let path = "tests/fixtures/svelte/Counter.svelte";
    for (line, cog, snippet) in [(4, 0, "return n.toString()"), (13, 1, "n > 0 ? n : 0")] {
        let target = format!("{path}:{line}");
        let label = format!("format (L{line}–{line})");
        let at = topo(&["at", &target], 0);
        assert!(
            at.trim().ends_with(&label) && at.lines().count() == 1,
            "{at}"
        );
        let source = topo(&[&target], 0);
        assert!(
            source.contains(snippet) && source.lines().count() == 2,
            "{source}"
        );
        let score = topo(&["score", &target], 0);
        assert!(
            score.contains(&format!("{cog} cog")) && score.contains(&label),
            "{score}"
        );
        assert_eq!(score.lines().count(), 1 + cog);
    }
    // Blank lines and markup belong to neither script.
    for line in [7, 19] {
        assert_eq!(topo(&["at", &format!("{path}:{line}")], 1), "");
    }
}

#[test]
fn columns_distinguish_nested_functions_with_identical_line_ranges() {
    let path = "tests/fixtures/typescript/ranges.tsx";
    for (where_at, name) in [
        ("31:14", "withAuth"),
        ("31:49", "WithAuth"),
        ("32", "WithAuth"),
    ] {
        let location = format!("{path}:{where_at}");
        let at = topo(&["at", &location], 0);
        assert!(at.trim().ends_with(&format!("{name} (L31–38)")), "{at}");
        let symbol = format!("{path}::{name}");
        assert_eq!(topo(&["score", &location], 0), topo(&["score", &symbol], 0));
    }
}

#[test]
fn same_line_siblings_offer_copyable_columns_that_isolate_their_source() {
    for (location, left, right) in [
        ("typescript/declarations.ts:69", "home:", "about:"),
        ("typescript/semantics.tsx:79", "() => 1", "() => 2"),
    ] {
        let target = format!("tests/fixtures/{location}");
        let candidates = topo(&["at", &target], 0);
        assert_eq!(candidates.lines().count(), 2, "{candidates}");
        assert!(topo(&[&target], 1).contains(&candidates));
        assert!(topo(&["score", &target], 1).contains(&candidates));
        for (row, (own, other)) in candidates.lines().zip([(left, right), (right, left)]) {
            let selector = row.split_whitespace().next().unwrap();
            assert!(selector.starts_with(&format!("{target}:")), "{row}");
            assert_eq!(topo(&["at", selector], 0).trim(), row);
            let source = topo(&[selector], 0);
            assert!(source.contains(own) && !source.contains(other), "{source}");
            assert_eq!(topo(&["score", selector], 0).lines().count(), 1);
        }
    }
}

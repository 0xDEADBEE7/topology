//! Prints one JSON record per file, import and declaration, resolving relative imports.

use crate::{lang::Import, walk::FileInfo};
use serde_json::json;
use std::{collections::HashMap, fs, path::Path};

/// Prints the records of every supported file under `target`, one JSON object per line.
pub fn run(target: &str) -> Result<(), String> {
    let target = fs::canonicalize(target).map_err(|e| format!("{target}: {e}"))?;
    let root = target.parent().filter(|_| target.is_file());
    let root = root.unwrap_or(&target);
    for file in crate::paths::analyse(&[&target], root, true)? {
        records(root, &file);
    }
    Ok(())
}

/// Builds a file's record, then its imports and declarations, with ids unique in the file.
fn records(root: &Path, file: &FileInfo) {
    let write = |record: serde_json::Value| println!("{record}");
    let path = &file.path;
    write(json!({
        "id": path, "type": "file", "path": path, "description": file.doc,
        "metrics": {"language": file.language.name(), "loc": file.loc, "parse_errors": file.parse_errors},
    }));
    for (ordinal, import) in file.imports.iter().enumerate() {
        write(json!({
            "id": format!("{path}#import:{}:{ordinal}", import.line),
            "type": "import", "path": path, "line": import.line,
            "source": import.source, "imported_name": import.name,
            "resolved_path": resolve_import(root, file, import),
        }));
    }
    let mut seen = HashMap::new();
    for (unit, kind) in file.units() {
        let key = (kind, &unit.name, unit.line_start);
        let repeats: &mut usize = seen.entry(key).or_default();
        let mut id = format!("{path}#{kind}:{}:{}", unit.name, unit.line_start);
        if *repeats > 0 {
            id.push_str(&format!("~{repeats}"));
        }
        *repeats += 1;
        let band = crate::report::function_band(unit).name();
        let metrics = json!({"band": band, "cognitive": unit.cognitive, "loc": unit.loc});
        write(json!({
            "id": id, "type": kind, "path": path, "name": unit.name, "language": file.language.name(),
            "exported": unit.exported, "parent": unit.parent, "signature": unit.signature,
            "lines": [unit.line_start, unit.line_end], "description": unit.doc,
            "metrics": (kind == "function").then_some(metrics),
        }));
    }
}

/// Resolves a relative script specifier or Python module to a file under `root`.
fn resolve_import(root: &Path, file: &FileInfo, import: &Import) -> Option<String> {
    let directory = root.join(&file.path).parent()?.to_owned();
    let candidates = file.language.import_candidates(directory, import);
    let mut files = candidates.into_iter().filter(|path| path.is_file());
    files.find_map(|file| {
        let path = file.canonicalize().ok()?;
        Some(path.strip_prefix(root).ok()?.to_string_lossy().into_owned())
    })
}

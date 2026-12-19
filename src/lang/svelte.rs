//! Parses each embedded Svelte script independently at its original file offsets.

use tree_sitter::{Parser, Point, Range, Tree};

pub(super) fn parse(mut parser: Parser, source: &str) -> Result<Vec<Tree>, String> {
    let mut trees = Vec::new();
    for script in scripts(source) {
        parser
            .set_included_ranges(&[script])
            .map_err(|_| "invalid script range")?;
        trees.push(
            parser
                .parse(source, None)
                .ok_or("the parser returned no tree")?,
        );
    }
    Ok(trees)
}

/// Finds script bodies outside comments and styles, keeping their original file positions.
fn scripts(source: &str) -> Vec<Range> {
    let point = |offset| {
        let prefix = &source[..offset];
        let column = offset - prefix.rfind('\n').map_or(0, |i| i + 1);
        Point::new(prefix.matches('\n').count(), column)
    };
    let mut ranges = Vec::new();
    let mut rest = source;
    while let Some((_, tag)) = rest.split_once('<') {
        rest = tag;
        let close = match tag.split(['>', ' ', '\t', '\r', '\n']).next() {
            _ if tag.starts_with("!--") => "-->",
            Some("style") => "</style>",
            Some("svelte:head") => "</svelte:head>",
            Some("script") => "</script>",
            _ => continue,
        };
        let (block, after) = tag.split_once(close).unwrap_or((tag, ""));
        rest = after;
        if let Some(body) = tag_body(block).filter(|_| close == "</script>") {
            let end_byte = source.len() - tag.len() + block.len();
            let start_byte = end_byte - body.len();
            ranges.push(Range {
                start_byte,
                end_byte,
                start_point: point(start_byte),
                end_point: point(end_byte),
            });
        }
    }
    ranges
}

/// Skips quoted attributes such as `generics="T extends Map<K, V>"` before the opening tag ends.
fn tag_body(mut tag: &str) -> Option<&str> {
    loop {
        let start = tag.find(['>', '"', '\''])?;
        let (mark, tail) = tag[start..].split_at(1);
        if mark == ">" {
            return Some(tail);
        }
        tag = tail.split_once(mark)?.1;
    }
}

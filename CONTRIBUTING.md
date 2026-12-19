# Contributing to topo

Topology is a lightweight, syntax-aware code explorer. Start each proposal with
a question someone needs to answer in an unfamiliar repository. Show the shortest
command that answers it, what the reader sees and how to follow one result into
the code.

## Design principles

| Principle | What to check in review |
|---|---|
| Exploration | What can a reader now discover or understand? |
| Progressive disclosure | Can they start small and follow one result into more detail? |
| High signal | Does each line help them answer the question or choose what to read next? |
| Composability | Can another command consume the output directly? |
| Simplicity | Could an existing command or syntax rule do the job? |
| Portability | Can one binary inspect a checkout without installing its dependencies or starting a language server? |
| Transparency | Can a reader trace a measurement back to the code that produced it? |
| Read-only operation | Does inspection leave the checkout untouched and avoid running project code? |
| Human judgement | Can a reader see why code deserves attention and decide whether to change it? |
| Separation of concerns | Can a project apply its own policy without changing file discovery or measurement? |

## Keep the first answer small

- Try the change on a clean project and on one with hundreds of findings. Compare the
  number of lines and bytes printed. A clean score takes one line. A busy score gives
  totals, five places to start, and a count of what remains.
- Keep paths and names usable. A reader should be able to copy a target into
  `topo 'path::name'` and see the relevant source. Preserve deterministic ordering and
  line numbers, including in embedded scripts.
- Put exhaustive detail behind an explicit request. Reuse path selection, `--detail`
  and `extract` before adding a new mode. Check piped output without colour and keep
  warnings on stderr.

## Work well in a pipeline

Let topo answer questions that need a syntax tree. Leave text search, filtering,
sorting and slicing to tools such as `rg`, `awk`, `sort` and `head`. Before adding an
option, try writing the pipeline a reader would use. If it answers the question
clearly, document it.

For example, topo computes how much each line adds to cognitive complexity.
A reader can select lines worth at least four points with one filter.

```sh
topo score tests/fixtures/score/orders.py::dispatch | awk '$2 ~ /^\+/ && $2 >= 4'
```

Keep one result per line with consistent fields. Check that a pipe to `head`
closes quietly and that filtering leaves enough information to find the code.

## Keep modules focused

Give each module a responsibility you can describe in one sentence. Keep code that
changes together close together. Split a module when a reader can understand or test
one responsibility independently. A new file is useful when it makes that boundary
clearer.

There is no project-wide limit on lines or files. Review growth by asking what a
change enables, where it duplicates existing logic and whether a simpler design
would be easier to follow. Keep useful names, comments, tests and error handling.
Avoid packing unrelated work into one function or spreading one operation across
pass-through helpers to hit a number.

Share file and declaration records across commands. Prefer a shared syntax rule or
a standard library operation to another parser, framework or dependency.

**Localise language-specific knowledge. Share language-independent algorithms.**
For example, Go's grammar attaches the `else` branch directly to the `if` node.
Recognise that shape in `src/lang/go.rs`. Keep the rules for scoring branches
and nesting in `src/complexity.rs` so every language uses the same arithmetic.
See [Add a language](docs/usage.md#add-a-language).

Keep discovery, measurement and evaluation separate. For example, `topo score`
uses bands to suggest a reading order. Each project can use `topo extract` to
decide which measurements should fail its own CI checks.

## What CI checks

[The CLI tests](tests/cli.rs) run topo on its own production source. Use
`topo score --detail src` to see the measurements for each file and function.

| Scope | Limit |
|---|---|
| Each source file | Module description, clean parse, at most 400 code lines |
| Each function | Green on both [metrics](docs/metrics.md), at most 40 code lines and cognitive complexity of 10 |
| Direct dependencies | At most 6, including the four grammar crates |

When a function is hard to follow, try removing a branch, naming a decision or
extracting a self-contained operation. For a new grammar or dependency, explain
what it enables and measure its effect on binary size and runtime.

## Verify a change

Use Rust 1.90 or newer and git. Run these from the repository root.

```sh
make check
make metrics
```

`make check` runs rustfmt, Clippy, CLI tests, and the commands in README console blocks.
`make metrics` builds the release binary and reports its size and the project's scores.

Add a small fixture and exercise the public CLI. For parser changes, work out the
expected scores by hand, check the source range and import records, and test another
language that shares the same syntax rule. Update [usage](docs/usage.md) and
[metrics](docs/metrics.md) when behavior changes.

For changes that affect many files, compare the pinned repositories before and after.
This optional check uses git and jq. The first command downloads the checkouts.

```sh
.scripts/corpus.sh fetch
make build
.scripts/corpus.sh run target/release/topo .local/runs/before
# Apply the change and rebuild.
make build
.scripts/corpus.sh run target/release/topo .local/runs/after
.scripts/corpus.sh diff .local/runs/before .local/runs/after
wc -lc .local/runs/{before,after}/*.score.out
```

In the pull request, include a small before-and-after example, the checks you ran,
any change in binary size or runtime, and any known limits. Explain unexpected
record changes before asking for review.

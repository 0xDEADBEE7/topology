# Usage

```text
topo [<path> | <file>::<symbol> | <file>:<line>[:<column>]]
topo find <name> [<dir>]           every declaration with that name
topo at [<file>:<line>[:<column>]] enclosing declarations for one location or stdin
topo score [--limit N | --detail] [--guide] [--tests] [<path>...]
topo score [--guide] <file>::<function>
topo score [--guide] <file>:<line>[:<column>]
topo extract [<path>]              one JSON record per file, import and declaration
topo --help | --version
```

Paths default to the working directory. Colour is used only on a terminal and never when
`NO_COLOR` is set to a non-empty value.

## Read a repository progressively

Use the smallest view that answers the question, and pass what it prints to the next
command:

```text
topo .                       repository shape with each file's description
topo src/walk.rs             the file's description and its declarations with line ranges
topo src/walk.rs::Walker::walk  one declaration's source
topo find walk               where a name is declared, as path::name [kind] (Lstart–end)
```

- Outlines are not source dumps: pick one or two declarations, then read only those.
- `find` matches the full name (`Walker::walk`), its last segment (`walk`), or
  the path and full name, with or without the extension (`src/walk::Walker::walk`,
  not `src/walk::walk`). Search is exact, so try compound variants (`import`,
  `imports`, `resolve_import`) or browse the file outline when a guess finds nothing.
- `file::symbol` looks only in that file and shows every declaration named exactly
  `symbol` (two `fmt` impls, say). With no exact match it shows the one declaration whose
  last segment matches, and when several or none do it lists the candidates instead.
- Use `score` to prioritize reading. Check the source before deciding whether a
  long or complex function needs a change. See [metrics](./metrics.md).
- Use `extract` when another tool needs the data, for example
  `topo extract . | jq -c 'select(.type == "import" and .path == "src/main.rs")'`.

## Start from a source location

Use a location from a search result or diagnostic. Lines and UTF-8 byte columns
start at 1, as in `rg --column`. Use just the line if your editor counts columns
differently. Svelte locations refer to the original file.

| Question | Command |
|---|---|
| Which declaration encloses the hit? | `topo at tests/fixtures/go/primes.go:42` |
| What does it do? | `topo tests/fixtures/go/primes.go:42` |
| Why did it receive that score? | `topo score tests/fixtures/go/primes.go:42` |

The innermost declaration wins. Inside a method you get the method, and inside
an unnamed callback you get its enclosing function. Classes and structs can be
inspected. Only functions can be scored. A location at a call identifies the
caller. Use `find` with the callee's name to look for its declaration.

When siblings share a line, `at` lists the candidates with copyable columns.
Reading or scoring that line requires choosing one. Repeated names on different
lines can be selected by line alone.

```console
$ topo at tests/fixtures/typescript/declarations.ts:69
tests/fixtures/typescript/declarations.ts:69:25  home (L69–69)
tests/fixtures/typescript/declarations.ts:69:42  about (L69–69)
$ topo tests/fixtures/typescript/declarations.ts:69:42
tests/fixtures/typescript/declarations.ts::about (L69–69)
about: () => "/about"
```

### Pipe in search hits or diagnostics

```sh
rg -nH --no-heading 'if order\.' tests/fixtures/score | topo at
rg -nH --column -o '=>|function' tests/fixtures/typescript/declarations.ts | topo at
ruff check --output-format concise src | topo at
```

Run both tools from the same directory. Supply one plain-text
`file:line[:column]` per row, optionally followed by a colon and a message.
`-H` makes ripgrep include the path even for a single file. Use `--column -o`
for separate hits on one line.

The first hit in a declaration prints its target and range. Later hits in that
declaration are suppressed. Input order is preserved. Summaries, unsupported
paths and hits outside declarations are skipped. Unreadable source files produce
warnings on stderr. An empty result exits 1. In a script, preserve the original
linter's status separately if it determines whether a check passes.

## Follow a score into the code

```sh
topo score
topo score --limit 3 tests/fixtures/score
topo score tests/fixtures/score/orders.py::dispatch
topo tests/fixtures/score/orders.py::dispatch
topo score --detail tests/fixtures/score/orders.py
```

The default view counts all files and functions in scope. It lists up to five
red or yellow functions across the whole scan, then says how many more there are.
Each row gives the band, cognitive complexity (`cog`), code lines, a `file::symbol`
target and the source range. Quote the target in your shell if it contains spaces,
brackets or other special characters.

Ranking uses the worst band first, then higher complexity, then more code lines.
Ties keep scan order. This puts complex control flow ahead of lengthy straight-line
code within a band. Generated code can still rank highly. Narrow the path to focus
on the code you maintain.

| Option | Effect |
|---|---|
| `--limit N` | Show at most N findings. Zero prints totals alone. |
| `--detail` | Show every file and function in source order, including green functions, line shares and documentation coverage. Use separately from `--limit`. |
| `--guide` | Append the thresholds and explain the columns. |
| `--tests` | Include tests, stories, mocks and Python stubs discovered by a scan. |

### Explain one function

Copy a `file::symbol` from a finding into `topo score`. The first line repeats the
score. Each following line gives a source line number, the points it adds and a
short excerpt. A zero score needs only the first line. Add `--guide` for the key.
See [cognitive complexity](metrics.md#cognitive-complexity) for the arithmetic.

The first two fields stay in place when piped. To see only lines worth at least
four points, run

```sh
topo score tests/fixtures/score/orders.py::dispatch | awk '$2 ~ /^\+/ && $2 >= 4'
```

This reads only the named file and uses the same name matching as source inspection,
restricted to functions. Exact duplicates get separate explanations. Use one target
at a time. `--limit` and `--detail` apply to scans. Drop `score` to see the full source.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | The command succeeded. For `find` and `at`, at least one declaration matched. |
| 1 | No match, or a source or score request needs a more precise target. Multiple exact name matches are shown together. |
| 2 | A usage error (unknown option, extra or missing argument, or an argument that is not Unicode) or a failure: a named path that does not exist or a directory that cannot be listed, a file to inspect that cannot be read or is not supported, or nothing left to score. |

Help (`--help` or `-h`, anywhere) and the version print to stdout and exit 0. Results and
match counts go to stdout; warnings and errors go to stderr, prefixed `warning:` or
`error:`. A closed pipe (`topo extract . | head`) ends topo quietly.

## What topo reads

topo runs git with the repository's file monitor hook turned off. It never installs
dependencies or runs code from the scanned project.

| Source | What topo reads |
|---|---|
| Rust (`.rs`) | Functions, structs, impls, trait methods with bodies and `use` paths |
| Go (`.go`) | Functions, methods, named structs and imports. Other named types and interface signatures are omitted. |
| Python (`.py`, `.pyi`) | Functions, async definitions, classes, methods, docstrings and imports |
| TypeScript (`.ts`, `.mts`, `.cts`, `.tsx`) | TypeScript and TSX use separate grammars. |
| JavaScript (`.js`, `.jsx`, `.mjs`, `.cjs`) | JavaScript and JSX use the TSX grammar. |
| Svelte (`.svelte`) | Inline JavaScript and TypeScript in lowercase `<script>` blocks, with the original source positions |

React components, hooks, Next.js pages, layouts and route handlers are declarations
in the underlying JS or TS files. Try `topo find GET app` or
`topo 'app/items/[id]/page.tsx::Page'`. topo does no framework routing or rendering.

Svelte module and instance scripts are parsed separately with the TypeScript grammar.
The scanner skips HTML comments, styles and `<svelte:head>`. Markup, template
expressions, external script sources and preprocessors are outside its scope.
A template-only file appears in the tree with zero measured code lines.

A directory scan takes the files git tracks or would track there
(`git ls-files -co --exclude-standard`), or every file a walk finds outside a repository.
Either way it leaves out hidden entries, symbolic links, dependency and install folders
(`node_modules`, `vendor`, `venv`, `site-packages`, `__pycache__`), build output
(`target`, `dist`), `coverage`, TypeScript declarations (`*.d.ts`) and minified scripts
(`*.min.js`). Hidden directories include `.next` and `.svelte-kit`. topo scans `bin`
and `build` because they often hold sources.

Unless given `--tests`, `score` skips the `test`, `tests`, `__tests__`, `__mocks__` and
`e2e` folders, filenames matching `*.test.*`, `*.spec.*`, `*.stories.*`, `*.story.*`
or `test_*`, and the files `*_test.go`, `*_test.py`, `conftest.py` and `*.pyi`.

A path named on the command line is always read: a directory even when its name is
excluded, ignored or a symbolic link, and a file whatever its name (score, find and extract
warn and skip one in an unsupported language; inspecting it is an error). A file reached
through several spellings is read once, under the first.

When tree-sitter recovers from a syntax error, topo measures the recovered code and
warns on stderr. The score counts partial files, `--detail` marks them with `~`, and
`extract` records `parse_errors`. The display limit applies only to findings.

Score, find, extract and the tree warn and skip unreadable files, even named ones.
Git can silently skip a directory it cannot open. Extreme nesting in generated code
can overflow topo's stack and abort the run.

### Descriptions

A file's description is its module docstring or the `//!`, `/*!` and `/** */` blocks
before its first code, past shebangs, inner attributes and directives such as
`'use client'`. A declaration's is the doc comment above it, past attributes, decorators
and plain comments, or the docstring opening its body (never an f-string or bytes
literal). In Go, a contiguous group of `//` or `/* */` comments directly above a package
or declaration supplies its description. A description is the first paragraph of prose
up to its first `@` tag. topo skips tag-only JSDoc, license blocks and reStructuredText
titles. It keeps Markdown headings such as `# Safety` as written.
A directory's description is the first line of its `.docstring` file. The score's Doc
column marks exactly what has a description.

### Imports

- JavaScript, TypeScript and Svelte scripts include `import`, `export … from`,
  `import x = require()`, and `import()` or `require()` of a quoted string. Relative
  specifiers resolve to existing script files, Svelte components and directory indexes.
- Python imports preserve leading dots, with one record per imported name. Relative
  imports resolve by dot level, preferring packages over same-named modules and
  falling back to `.pyi` stubs. Future statements are omitted.
- Rust `use` trees yield one record per expanded path. Go imports yield one record
  per path, including in groups.

Go and Rust paths, external packages, TypeScript path aliases and absolute Python
imports stay unresolved.

## Extract records

`topo extract` prints one JSON object per line, with sorted keys: each file, then its
imports, functions and classes. Ids are unique within a file. The shape is internal and
pinned by `tests/fixtures/typescript/basic.jsonl`.

| `type` | Fields |
|---|---|
| `file` | `id`, `path`, `description`, `metrics` (`language`, `loc`, `parse_errors`) |
| `import` | `id`, `path`, `line`, `source` as written, `imported_name` (Python names), `resolved_path` or null |
| `function`, `class`, `struct` | `id`, `path`, `name`, `language`, `lines` [start, end], `signature` (up to the body), `description`, `exported`, `parent`, and for functions `metrics` (`loc`, `cognitive`, `band`) |

`exported` is true for `export` (or a top-level name a local `export { }` or
`export default` names), Rust `pub`, public top-level Python names and uppercase Go
declarations at package scope or on a receiver. `parent` is the class, impl, trait
or Go receiver type that qualifies a declaration.

## Add a language

1. Check whether an existing grammar can parse the source. For a new dependency,
   follow the [contribution guidelines](../CONTRIBUTING.md).
2. Register the extension and grammar in `src/lang/mod.rs`. Reuse a shared node
   group only when the node has the same meaning across grammars.
3. Keep language-specific rules in `src/lang/`. Go, Python and Rust each have a
   module. `javascript.rs` covers JavaScript, TypeScript, JSX and TSX. `svelte.rs`
   isolates script blocks so they retain their original positions.
4. Reuse the shared code for tree traversal and line ownership (`walk.rs`),
   common syntax (`syntax.rs`), scoring (`complexity.rs`) and record output
   (`extract.rs`).
5. Test the public commands with a small fixture. Check names, source ranges,
   imports and hand-computed scores. Compare the pinned corpus before and after.

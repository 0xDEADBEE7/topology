# Metrics

`topo score` gives each function the worse of two bands. `topo score --guide`
prints the thresholds.

| Metric | Green | Yellow | Red |
|---|---|---|---|
| Code lines | ≤ 40 | 41–75 | > 75 |
| Cognitive complexity | ≤ 10 | 11–15 | > 15 |

The summary counts all functions in scope, even when the list is limited.
The [default ranking](usage.md#follow-a-score-into-the-code) uses band, cognitive
complexity and code lines. `--detail` adds file size, documentation coverage and
the percentage of all function lines held by each non-green band. File size and
documentation have no effect on the rating.

## Code lines

A code line is a row holding source text, string contents included, that is neither a
comment nor a Python string statement (a docstring or a string used as a comment). Blank
rows, including rows of Unicode or zero-width spaces, never count.

A function's range runs from its declaration to the end of its body. The declaration is
its binding (`const`, a class field, an object key, an assignment), its `export`, the
wrapper call that names it (`memo(...)`, `forwardRef(...)`), or the test call that labels
it, together with a `.each` table. A callback passed to a method, as in
`items.filter(...)`, starts at its arguments unless the call itself is bound. Each code
line belongs to the smallest range holding it, in rows and then bytes, so functions never
share lines: a `describe` block is not charged for its `it` units, and a component
returned by a higher-order function owns its own body. A file's lines are all its code
lines. In a Svelte component only inline script bodies contribute code lines.

## Cognitive complexity

topo follows the SonarSource specification (version 1.7) in every language:

- `if`, ternaries, loops and `catch`/`except` add 1 plus the nesting depth.
- `switch`, `match` and Go `select` add 1 plus nesting once. Cases add nothing.
- `else`, `else if` and `elif` add 1 and do not deepen nesting.
- Each run of like boolean operators (`&&`, `||`, `and`, `or`) adds 1; a Rust let chain
  is a run of `&&`.
- `??`, `?.` and Rust's `?` add nothing.
- A labelled `break` or `continue` adds 1.
- Unnamed callbacks, lambdas, closures and Go function literals fold into the enclosing
  function and nest their bodies.

`topo score file::function` shows where the points come from. For example,
`topo score tests/fixtures/go/primes.go::classify` includes this line.

```text
  42  +4    if n == 0 && flag || n < 0 {  [1 base + 1 nesting + 2 logic]
```

The `if` adds one point. It sits inside a `switch`, adding one for nesting.
The `&&` and `||` start two different operator runs, adding two more. A run of
five consecutive `||` operators would add just one point.

Each line appears once per function. Its signed total combines all increments
on that line, including multiple decisions. Indentation follows the nesting depth
of the first contribution. A boolean run appears on its first operator's line.
The totals add up to the function's cognitive complexity even when the excerpt
is shortened. A named nested function has its own explanation.

Deviations from the specification: recursion adds nothing, named nested functions are
units of their own, JavaScript's exemption for a "declarative" outer function is not
applied, Rust `let … else` adds nothing (as in SonarSource's own Rust analyzer), and code
inside macro bodies is not measured.

## Units and names

A unit is a named function, a method, or a callback named by a binding, wrapper call
or label. Other nested callbacks fold into their parent.

- Class members use `Class.method` or `Outer.Inner.method`, including Python methods
  under `if` or `try`.
- Rust methods use the implemented type's name, as in `Error::from` or `[u8; 4]::size`.
- Go methods use `Box.String` for a receiver of type `Box`, including pointer and
  generic receivers.
- Components and handlers use the binding through `memo` and `forwardRef`.
  For `const Buy = memo(function BuyButton() { … })`, use `Buy`. A named function in
  `export default memo(function Cart() { … })` keeps `Cart`.
- A callback passed after a string keeps the label, as in `it("undoes")` or
  `app.get("/users")`. Earlier calls omit arguments, as in `describe.each(…)("adds %i")`.
- Unlabelled top-level callbacks use `callee(…)`. An anonymous default export takes
  the name `default`. Other unnamed top-level functions use `<anonymous>`.

Functions in objects, decorators, heritage clauses and static blocks are not class
members.

## Cross-checks

The walker is checked against independent tools on a pinned corpus (excalidraw, zustand,
bulletproof-react, docusaurus, requests and ripgrep; see `.scripts/corpus.sh`):

- Python's `ast` on requests: 711 of 711 function names, 709 exact spans (the other two
  end at trailing comments), 711 of 711 docstrings.
- The `cognitive_complexity` package (1.3.0) on requests: 96.9% exact, 99.9% in the same
  band. Every difference is topo's nested-function deviation or that package's `elif`
  nesting bug.
- eslint-plugin-sonarjs (4.2.2) on the TypeScript repositories: 88% exact and 99% in the
  same band. sonarjs scores callbacks separately, ignores `||` runs and exempts JSX `&&`,
  so its numbers are lower by design.
- The whitepaper's examples are pinned in `tests/fixtures` for Rust, TypeScript, Go
  and Python.
  `sumOfPrimes` scores 7 as published (6 in Python, which has no labelled `continue`).

## Pitfalls

- A file-level score can mostly reflect length. Splitting a file can improve that
  score without making the code easier to follow. topo rates functions. When reviewing
  a large file, look for responsibilities that can change independently. See
  [Contributing](../CONTRIBUTING.md#keep-modules-focused) for topo's own checks.
- A band is a reading priority, not a verdict. Long test suites, generated tables and
  reducers are often red for good reasons.
- `score` leaves tests and stories out by default, since long test suites would dominate
  the bands; `--tests` includes them.
- A partially parsed file (`~` in `--detail`) is measured from tree-sitter's recovered
  tree, so its numbers are approximate.

## Dropped metrics

The maintainability index, Halstead volume and cyclomatic complexity are not computed.
The maintainability index is 70–95% explained by the logarithm of file length, Halstead
volume duplicates length, and one complexity metric is enough. Docs are shown but not
rated: there is no evidence that they predict maintainability.

## Sources

- G. Ann Campbell, *Cognitive Complexity: A new way of measuring understandability*,
  SonarSource white paper, version 1.7.
- K. El Emam, S. Benlarbi, N. Goel and S. N. Rai, "The Confounding Effect of Class Size on
  the Validity of Object-Oriented Metrics", *IEEE Transactions on Software Engineering*
  27(7), 2001.

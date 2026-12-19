---
tags: [topo, code-quality, cognitive-complexity]
state: note
type: knowledge
---

# Explain a function's cognitive complexity

Pass the `file::name` from a ranked result to `topo score`. This also works for
green functions.

```console
$ topo score tests/fixtures/go/primes.go::classify
green   10 cog   15 lines  tests/fixtures/go/primes.go::classify (L39–53)
  40  +1  switch n := v.(type) {
  42  +4    if n == 0 && flag || n < 0 {  [1 base + 1 nesting + 2 logic]
  44  +1    } else if n > 10 {
  46  +1    } else {
  47  +3      for i := 0; i < n; i++ {
```

The left columns are the original line number and the points added there.
Indentation shows nesting. The five rows add up to 10.

| Line 42 | Points | Why |
|---|---:|---|
| Base | 1 | One `if` |
| Nesting | 1 | Inside a `switch` |
| Logic | 2 | One run of `&&`, then one run of `\|\|` |

Five consecutive `&&` operators still count as one run. The `else if` and
`else` each cost one at any depth. The loop inside the `else` costs three.

Several decisions on one line share a row. On a multiline expression, look
for the first operator of each run. An unnamed callback can add a nesting
level. A separately named function has its own score.

```bash
topo score --guide tests/fixtures/typescript/semantics.tsx::List
topo score tests/fixtures/typescript/semantics.tsx::select
```

Here `List` owns two decisions in callbacks. The boolean expression in
`select` counts toward that function alone. Sum one header's rows at a time.

## Related

- [find-the-costliest-lines](find-the-costliest-lines.md)
- [compare-sections-of-a-function](compare-sections-of-a-function.md)
- [SKILL](SKILL.md)

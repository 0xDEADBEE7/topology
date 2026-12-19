---
tags: [topo, navigation, pipelines]
state: note
type: knowledge
---

# Find the declaration at a location

When a search finds many lines, first ask how many functions contain them.
Keep the filename with `-H` even when searching a single file.

```console
$ rg -nH 'if order\.' tests/fixtures/score
tests/fixtures/score/orders.py:7:        if order.paid:
tests/fixtures/score/orders.py:10:                    if order.priority:
tests/fixtures/score/orders.py:19:        if order.paid:
$ rg -nH 'if order\.' tests/fixtures/score | topo at
tests/fixtures/score/orders.py::dispatch (L4–14)
tests/fixtures/score/orders.py::needs_stock (L17–25)
```

Lines 7 and 10 both belong to `dispatch`. To see how much the priority check
adds to cognitive complexity, take line 10 straight to the score. Drop
`score` to read the function when you need to see what happens after the check.

```console
$ topo score tests/fixtures/score/orders.py:10
red     16 cog   10 lines  tests/fixtures/score/orders.py::dispatch (L4–14)
   6  +1  for order in orders:
   7  +2    if order.paid:
   8  +3      for depot in warehouses:
   9  +4        if depot.has_stock(order):
  10  +5          if order.priority:
  12  +1          else:
```

Plain linter diagnostics in `file:line:column: message` form work in the same
pipeline. Run from the directory the paths are relative to. Keep the original
diagnostics for the rule and message. Topo skips hits outside declarations.

## When a line contains two callbacks

Ask for the candidates, then copy the location of the one you want.

```console
$ topo at tests/fixtures/typescript/semantics.tsx:79
tests/fixtures/typescript/semantics.tsx:79:10  register(…) (L79–79)
tests/fixtures/typescript/semantics.tsx:79:19  register(…) (L79–79)
$ topo tests/fixtures/typescript/semantics.tsx:79:19
tests/fixtures/typescript/semantics.tsx::register(…) (L79–79)
() => 2
```

Lines and byte columns start at 1, matching `rg --column`. If a tool counts
characters or uses zero-based columns, start with the line alone. At a call
site, `topo at` identifies the surrounding declaration. Use `topo find` to
look for declarations of the name being called.

## Related

- [find-uses-of-a-name](find-uses-of-a-name.md)
- [distinguish-same-name-declarations](distinguish-same-name-declarations.md)
- [explain-a-complexity-score](explain-a-complexity-score.md)
- [SKILL](SKILL.md)

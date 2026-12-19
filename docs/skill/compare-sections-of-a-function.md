---
tags: [topo, cognitive-complexity, awk, code-review]
state: note
type: knowledge
---

# Compare the complexity of sections within one function

Pick boundaries from the source. In `dispatch`, lines 8–14 search the depots
and queue an order. How much of the function's score sits in that loop?

For a quick subtotal after confirming one match, sum column two over the
inclusive **file** line range in column one.

```console
$ topo score tests/fixtures/score/orders.py::dispatch | awk '$1 >= 8 && $1 <= 14 {n += $2} END {print n + 0}'
13
```

For a reusable comparison, check for one score header. This prevents a
missing name from looking like zero points or two same-name functions from
being counted together.

```bash
topo score tests/fixtures/score/orders.py::dispatch |
  awk -v lo=8 -v hi=14 '
    $1 ~ /^(green|yellow|red)$/ { headers++; total = $2 }
    $2 ~ /^[+]/ && $1 >= lo && $1 <= hi { points += $2 }
    END {
      if (headers != 1) exit 1
      print points + 0, "of", total
    }'
```

```text
13 of 16
```

For several sections, partition the rows once. The first matching rule wins.

```bash
topo score tests/fixtures/score/orders.py::dispatch |
  awk '
    $1 ~ /^(green|yellow|red)$/ { headers++ }
    $2 !~ /^[+]/ { next }
    $1 < 8  { order += $2; next }
    $1 < 10 { stock += $2; next }
    { queue += $2 }
    END {
      if (headers != 1) exit 1
      print "order", order, "stock", stock, "queue", queue
    }'
```

```text
order 3 stock 7 queue 6
```

The three sections sum to 16. The last two together account for the 13 above.

## What changed in a real review

A comment made the geometry fallback in a Go importer easy to spot. Measuring
the sections exposed a larger concentration of decisions earlier in the function.

| Section | File lines | Points out of 79 |
|---|---|---:|
| Connection processing | 285–336 | 37 |
| Geometry fallback | 352–390 | 23 |
| Everything else | Remaining lines | 19 |

Read the connection loop first to understand the complexity. The geometry
fallback might still be easier to extract. A subtotal includes the cost of
surrounding nesting. Re-score after an edit to measure the actual change.

## Related

- [distinguish-same-name-declarations](distinguish-same-name-declarations.md)
- [check-what-a-refactor-must-preserve](check-what-a-refactor-must-preserve.md)
- [measure-a-refactor-across-functions](measure-a-refactor-across-functions.md)
- [SKILL](SKILL.md)

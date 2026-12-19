---
tags: [topo, code-review, refactoring]
state: note
type: knowledge
---

# Check what a refactor must preserve

A complexity view omits statements that add no points. Those statements can
decide whether a proposed change is safe.

```console
$ topo score tests/fixtures/score/orders.py::dispatch | tail -n 3
   9  +4        if depot.has_stock(order):
  10  +5          if order.priority:
  12  +1          else:
$ sed -n '9,14p' tests/fixtures/score/orders.py
                if depot.has_stock(order):
                    if order.priority:
                        depot.expedite(order)
                    else:
                        depot.queue(order)
                    break
```

The unlabelled `break` adds zero points. It still prevents a second depot from
receiving the same order. A helper that returns after queuing an order leaves
the caller's loop running unless the caller also stops.

Before proposing an extraction, identify one behaviour that could change and
look for a test that distinguishes the two outcomes.

| Input to check | Expected behaviour from the source |
|---|---|
| Two depots have stock | Only the first receives the order |
| The first depot has no stock | The next eligible depot receives it |
| Paid priority order with stock | The selected depot expedites it |
| Unpaid order | No depot receives it |

These are test cases to look for. State which ones you actually found or ran.
If the code stays together, explain which shared state or control flow makes
that clearer.

## Related

- [find-uses-of-a-name](find-uses-of-a-name.md)
- [compare-sections-of-a-function](compare-sections-of-a-function.md)
- [measure-a-refactor-across-functions](measure-a-refactor-across-functions.md)
- [SKILL](SKILL.md)

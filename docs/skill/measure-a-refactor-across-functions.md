---
tags: [topo, code-quality, refactoring]
state: note
type: knowledge
---

# Measure a refactor across all affected functions

Moving a decision into a helper changes where its points are counted.
Measure the caller and the helper together.

```console
$ topo score --detail tests/fixtures/score/orders.py | grep -F ' dispatch ('
red       10   16  yes    dispatch (L4–14)
```

The priority decision at lines 10–13 contributes six points. To try extracting
it without changing the original, put this version in an empty scratch
directory as `after.py`.

```python
def dispatch(orders, warehouses):
    """Assign each paid order to the first depot with stock."""
    for order in orders:
        if order.paid:
            for depot in warehouses:
                if depot.has_stock(order):
                    queue_order(depot, order)
                    break


def queue_order(depot, order):
    if order.priority:
        depot.expedite(order)
    else:
        depot.queue(order)
```

From that directory, use `--detail` so green functions stay visible.

```console
$ topo score --detail after.py
Band   Lines  Cog  Doc  File / function
          12        no  after.py
green      7   10  yes    dispatch (L1–8)
green      5    2   no    queue_order (L11–15)
Files 1, functions 2, 0 red, 0 yellow
Function lines 0.0% red, 0.0% yellow. Docs on 0/1 files and 1/2 functions.
```

The caller lost six points. The helper costs two. **Four nesting points
disappeared**, while the measured code grew from ten lines to twelve.
This sum describes the affected functions in this comparison.

Would you look for the priority rule under `queue_order`? Can you still see
why only one depot receives an order? Use those questions and the relevant
tests to decide whether the change earns the extra function.

## Related

- [compare-sections-of-a-function](compare-sections-of-a-function.md)
- [check-what-a-refactor-must-preserve](check-what-a-refactor-must-preserve.md)
- [SKILL](SKILL.md)

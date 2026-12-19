---
tags: [topo, code-review, context]
state: note
type: assertion
---

# Read short functions directly

Choose the view that answers the question. A score can hide the very detail
you need.

```console
$ topo score tests/fixtures/score/orders.py::unpaid
green    0 cog    2 lines  tests/fixtures/score/orders.py::unpaid (L28–29)
$ topo tests/fixtures/score/orders.py::unpaid
tests/fixtures/score/orders.py::unpaid (L28–29)
def unpaid(orders):
    return [order for order in orders if not order.paid]
```

To check which orders survive the filter, the return expression settles it.
For a long function with several responsibilities, the score can tell you
which part to open first.

| Example from a review | Source output | Score output |
|---|---:|---:|
| Keyboard handler | 17 lines | 12 lines |
| Go model importer | 143 lines | 36 lines |
| React explorer component | 309 lines | 34 lines |
| Rust action handler | 434 lines | 72 lines |

These are printed lines including headers. Across 50 ranked findings the
median fell from 122 to 32. The keyboard handler saved only five lines and
several conditions were cut short. Read the handler directly when checking
a particular shortcut.

Compare output sizes for a new example without reading both views into
context. `wc -lc` prints the line count and byte count.

```bash
target=tests/fixtures/score/orders.py::dispatch
topo "$target" | wc -lc
topo score "$target" | wc -lc
```

If you already know the line in question, skip both views.

```bash
sed -n '27,29p' tests/fixtures/score/orders.py
```

## Related

- [narrow-a-directory-to-one-function](narrow-a-directory-to-one-function.md)
- [find-the-costliest-lines](find-the-costliest-lines.md)
- [SKILL](SKILL.md)

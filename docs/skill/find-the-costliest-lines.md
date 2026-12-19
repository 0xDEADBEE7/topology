---
tags: [topo, cognitive-complexity, awk, pipelines]
state: note
type: knowledge
---

# Find the lines that add the most complexity

On a function score, field one is the source line and field two is a signed
increment. Match the leading `+` to skip the header. Keep the original order
when you want to see clusters of nearby decisions.

```console
$ topo score tests/fixtures/score/orders.py::dispatch | awk '$2 ~ /^[+]/ && $2 >= 4'
   9  +4        if depot.has_stock(order):
  10  +5          if order.priority:
```

When you have no useful threshold, rank the increments. Adding zero in `awk`
turns `+5` into `5`. Some versions of `sort -n` ignore the leading plus and
treat every increment as zero.

```bash
topo score tests/fixtures/score/orders.py::dispatch |
  awk '$2 ~ /^[+]/ { print $2 + 0, "points at line", $1 }' |
  sort -nr | head -n 2
```

```text
5 points at line 10
4 points at line 9
```

Here one `if` sits inside the other. Read both in the original file.
Piping the score into `sed -n '9,14p'` would count rows of output instead.

```bash
sed -n '9,14p' tests/fixtures/score/orders.py
```

## Related

- [explain-a-complexity-score](explain-a-complexity-score.md)
- [compare-sections-of-a-function](compare-sections-of-a-function.md)
- [SKILL](SKILL.md)

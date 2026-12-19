---
tags: [topo, code-quality, scoring]
state: note
type: knowledge
---

# Choose the scope of a quality review

Read the paths in the first few results. Do they belong to the code you
intend to change? In one application review all five came from research and
benchmark directories.

| Scope in that checkout | Functions | Red | Yellow |
|---|---:|---:|---:|
| Repository (two partially parsed files) | 3,803 | 170 | 112 |
| API and frontend source | 378 | 25 | 26 |

Pass the maintained directories together to rank their functions in a single
list. The examples below use two small directories in Topology.

```console
$ topo score --limit 1 tests/fixtures/go tests/fixtures/score
Files 2, functions 8, 1 red, 1 yellow
red     16 cog   10 lines  tests/fixtures/score/orders.py::dispatch (L4–14)
1 more. Narrow the path or increase --limit.
```

Changing `--limit` changes the display. Changing paths or adding `--tests`
changes what is measured.

```console
$ topo score --limit 0 tests/fixtures/go tests/fixtures/score
Files 2, functions 8, 1 red, 1 yellow
$ topo score --limit 0 --tests tests/fixtures/go tests/fixtures/score
Files 3, functions 9, 1 red, 1 yellow
```

| Question | Command |
|---|---|
| Which five functions would I read first? | `topo score` |
| What crosses a threshold? | `topo score --guide tests/fixtures/score` |
| Is the problem concentrated in one function? | `topo score --detail tests/fixtures/score/orders.py` |

Rankings use band, then complexity, then code lines. A clean scan prints one
line. Keep warnings visible. A partial parse makes a score approximate.

## Related

- [read-short-functions-directly](read-short-functions-directly.md)
- [explain-a-complexity-score](explain-a-complexity-score.md)
- [SKILL](SKILL.md)

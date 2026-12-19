---
tags: [topo, cli, troubleshooting]
state: note
type: knowledge
---

# Check which topo is running

If `topo score file::function` treats the whole target as a missing path,
check the executable selected by the shell.

```bash
command -v topo
topo --help | grep -F 'score [--guide] <file>::'
```

The build used in these examples advertises function scoring.

```text
       topo score [--guide] <file>::<function>
```

To try a local build without replacing an installed copy, run this from
the Topology checkout. The subshell keeps the path change local.

```bash
(
  export PATH="$PWD/target/release:$PATH"
  command -v topo
  topo score tests/fixtures/score/orders.py::dispatch
)
```

If the release binary is missing, build it with `cargo build --release`
in the Topology checkout. The project being inspected needs no build.

## Related

- [explain-a-complexity-score](explain-a-complexity-score.md)
- [SKILL](SKILL.md)

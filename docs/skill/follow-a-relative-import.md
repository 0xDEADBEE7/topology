---
tags: [topo, navigation, imports, jq]
state: note
type: knowledge
---

# Follow a relative import

A page renders `<Buy />`. Which file supplies it? Use `topo extract` on the
smallest directory that contains both files. Filter the JSON lines with `jq`
before reading them. Paths in these records are relative to the directory given
to `extract`.

```bash
topo extract tests/fixtures/frameworks/app |
  jq -r 'select(.type == "import" and .path == "items/[id]/page.tsx")
         | "\(.path):\(.line) -> \(.resolved_path // .source)"'
```

```text
items/[id]/page.tsx:1 -> items/buy.jsx
```

Use the original directory prefix when opening the destination.

```console
$ topo tests/fixtures/frameworks/app/items/buy.jsx
tests/fixtures/frameworks/app/items/buy.jsx
  Buy (L5–7)  #──── Buys an available item.
  Cart (L9–11)
```

Reverse the filter to ask which files import the module.

```bash
topo extract tests/fixtures/frameworks/app |
  jq -r 'select(.type == "import" and .resolved_path == "items/buy.jsx")
         | "\(.path):\(.line)"'
```

```text
items/[id]/page.tsx:1
```

The record identifies a module with two components. Which one does the page use?
Read the import and the expression that renders it.

```console
$ rg -nF 'import' 'tests/fixtures/frameworks/app/items/[id]/page.tsx'
1:import { Buy } from '../buy';
$ topo 'tests/fixtures/frameworks/app/items/[id]/page.tsx::Page' | grep -F '<Buy'
  return <Buy id={id} />;
```

Python relative imports can resolve too. For Go, Rust, external packages and
TypeScript aliases, inspect `.source` when `.resolved_path` is null.

## Related

- [find-a-declaration-by-name](find-a-declaration-by-name.md)
- [find-uses-of-a-name](find-uses-of-a-name.md)
- [SKILL](SKILL.md)

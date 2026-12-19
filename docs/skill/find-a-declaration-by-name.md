---
tags: [topo, navigation, declarations]
state: note
type: knowledge
---

# Find a declaration by name

Use `topo find` when you know the spelling but need the file. A directory limits
the search. The name matches exactly, including case, or by its last segment.

```console
$ topo find increment tests/fixtures/typescript
2 matches for 'increment':
tests/fixtures/typescript/declarations.ts::Counter.increment [function] (L25–27)
tests/fixtures/typescript/semantics.tsx::Store.increment [function] (L25–27)
```

If the owner is known, qualify it. Copy just the `file::name` part to open it.

```console
$ topo find Counter.increment tests/fixtures/typescript
1 matches for 'Counter.increment':
tests/fixtures/typescript/declarations.ts::Counter.increment [function] (L25–27)
$ topo tests/fixtures/typescript/declarations.ts::Counter.increment
tests/fixtures/typescript/declarations.ts::Counter.increment (L25–27)
  increment = () => {
    this.count += 1;
  };
```

| Clue | Try |
|---|---|
| Rust method | `topo find 'Vec::size' tests/fixtures/rust` |
| Python method | `topo find Shape.area tests/fixtures/python` |
| Next.js handler | `topo find GET tests/fixtures/frameworks/app` |
| Next.js dynamic page | `topo 'tests/fixtures/frameworks/app/items/[id]/page.tsx::Page'` |

Quote brackets so the shell passes them literally. If a React component is
bound as `const Buy = memo(function BuyButton(...)`, try the binding `Buy`.
A miss exits 1. For a partial name, search the file outline or use `rg`.

## Related

- [distinguish-same-name-declarations](distinguish-same-name-declarations.md)
- [find-uses-of-a-name](find-uses-of-a-name.md)
- [SKILL](SKILL.md)

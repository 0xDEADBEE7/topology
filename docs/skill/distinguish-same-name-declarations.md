---
tags: [topo, navigation, rust, svelte]
state: note
type: knowledge
---

# Distinguish declarations with the same name

**Several owners.** A short name with several possible owners lists candidates
and exits 1. Pick a qualified name from the list.

```console
$ topo tests/fixtures/rust/impls.rs::size
4 matches for 'tests/fixtures/rust/impls.rs::size':
tests/fixtures/rust/impls.rs::[u8; 4]::size (L8–8)
tests/fixtures/rust/impls.rs::(A, B)::size (L12–12)
tests/fixtures/rust/impls.rs::*const u8::size (L20–20)
tests/fixtures/rust/impls.rs::Vec::size (L24–27)
$ topo 'tests/fixtures/rust/impls.rs::[u8; 4]::size'
tests/fixtures/rust/impls.rs::[u8; 4]::size (L8–8)
    fn size(&self) -> usize { 4 }
```

**Several exact matches.** Source inspection and scoring by name return
all of them and exit 0. Use a line number to read just one.

```console
$ topo find format tests/fixtures/svelte
2 matches for 'format':
tests/fixtures/svelte/Counter.svelte::format [function] (L4–4)
tests/fixtures/svelte/Counter.svelte::format [function] (L13–13)
$ topo tests/fixtures/svelte/Counter.svelte:13
tests/fixtures/svelte/Counter.svelte::format (L13–13)
  const format = (n: number) => n > 0 ? n : 0
```

The first `format` belongs to the module script, the second to the instance
script. The line numbers refer to the original Svelte file. Only inline scripts
are analysed. Use text search for template expressions.

## Related

- [find-a-declaration-by-name](find-a-declaration-by-name.md)
- [find-the-declaration-at-a-location](find-the-declaration-at-a-location.md)
- [compare-sections-of-a-function](compare-sections-of-a-function.md)
- [SKILL](SKILL.md)

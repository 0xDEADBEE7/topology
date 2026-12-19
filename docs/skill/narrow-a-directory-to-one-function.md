---
tags: [topo, navigation, outlines]
state: note
type: knowledge
---

# Narrow a directory to one function

Start at the smallest path you already know. If you have only a repository root,
`topo . | head -n 20` samples the tree. A directory argument also reduces the
work topo does. `head` alone limits what you see.

```console
$ topo tests/fixtures/go
go/
├─ primes.go  #─────── Package primes demonstrates loops, receivers and fun...
└─ primes_test.go
```

Look for the type that owns the behaviour. A file argument gives an outline.

```console
$ topo tests/fixtures/go/primes.go | grep -F 'Box.'
  Box.String (L33–35)  #─── String formats a result.
  Box.empty (L37–37)
```

The receiver is part of the name. Copy it exactly, leaving off the line range.

```console
$ topo tests/fixtures/go/primes.go::Box.String
tests/fixtures/go/primes.go::Box.String (L33–35)
func (b *Box[T]) String() string {
	return s.TrimSpace(fmt.Sprint(b.value))
}
```

If the question was whether `String` trims whitespace, stop here. To understand
why a particular value was stored, follow the writes to `value`.

## Related

- [find-uses-of-a-name](find-uses-of-a-name.md)
- [find-a-declaration-by-name](find-a-declaration-by-name.md)
- [SKILL](SKILL.md)

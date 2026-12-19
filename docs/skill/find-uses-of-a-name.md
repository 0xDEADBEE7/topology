---
tags: [topo, navigation, ripgrep, tests]
state: note
type: knowledge
---

# Find uses of a name

Start with the declaration to learn the exact spelling.

```console
$ topo find SumOfPrimes tests/fixtures/go
1 matches for 'SumOfPrimes':
tests/fixtures/go/primes.go::SumOfPrimes [function] (L11–23)
```

Search for a use with `rg`. Narrow by the kind of evidence you need. Here the
question is which input a test covers.

```console
$ rg -nF 'SumOfPrimes(' tests/fixtures/go --glob '*_test.go'
tests/fixtures/go/primes_test.go:6:	if SumOfPrimes(5) != 10 {
$ rg -nHF 'SumOfPrimes(' tests/fixtures/go --glob '*_test.go' | topo at
tests/fixtures/go/primes_test.go::TestPrimes (L5–9)
```

The hit at line 6 falls inside `TestPrimes`. Read the assertion in context.

```console
$ topo tests/fixtures/go/primes_test.go::TestPrimes
tests/fixtures/go/primes_test.go::TestPrimes (L5–9)
func TestPrimes(t *testing.T) {
	if SumOfPrimes(5) != 10 {
		t.Fatal("expected 10")
	}
}
```

The fixture expects 10 for input 5. Reading it establishes that expectation.
Only running the test would establish that it passes.

For references passed as values, widen to `rg -nw 'SumOfPrimes' tests/fixtures/go`.
Text hits can include comments and unrelated names. Check the surrounding code
and imports before calling a hit a caller. Aliases can hide uses.

## Related

- [follow-a-relative-import](follow-a-relative-import.md)
- [find-the-declaration-at-a-location](find-the-declaration-at-a-location.md)
- [check-what-a-refactor-must-preserve](check-what-a-refactor-must-preserve.md)
- [SKILL](SKILL.md)

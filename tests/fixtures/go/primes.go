// Package primes demonstrates loops, receivers
// and function literals.
package primes

import (
	"fmt"
	s `strings`
) // Standard library imports.
// SumOfPrimes adds the primes up to max.
//go:noinline
func SumOfPrimes(max int) int {
	total := 0
outer:
	for i := 2; i <= max; i++ {
		for j := 2; j < i; j++ {
			if i%j == 0 {
				continue outer
			}
		}
		total += i
	}
	return total
}

type count int

// Box holds a result.
type Box[T any] struct {
	value T
}

/* String formats a result. */
func (b *Box[T]) String() string {
	return s.TrimSpace(fmt.Sprint(b.value))
}

func (Box[T]) empty() bool { return false }

func classify(v any, flag bool) bool {
	switch n := v.(type) {
	case int:
		if n == 0 && flag || n < 0 {
			return true
		} else if n > 10 {
			return false
		} else {
			for i := 0; i < n; i++ {
				flag = !flag
			}
		}
	}
	return flag
}

func handle(ch <-chan int) {
	go func() {
		select {
		case n := <-ch:
			switch n {
			case 0:
				fmt.Println(n)
			}
		default:
		}
	}()
}

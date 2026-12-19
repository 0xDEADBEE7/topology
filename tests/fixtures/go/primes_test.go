package primes

import "testing"

func TestPrimes(t *testing.T) {
	if SumOfPrimes(5) != 10 {
		t.Fatal("expected 10")
	}
}

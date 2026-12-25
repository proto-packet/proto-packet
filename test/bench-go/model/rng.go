package model

// rng is a small generator of numbers, so the data is the same on every run.
type rng struct {
	state uint64
}

// below gets the next number that is less than the bound.
func (r *rng) below(bound uint64) uint64 {
	return r.next() % bound
}

// float gets the next float from -100 to 100 with 3 decimals. It is never -0.0 or a NaN.
func (r *rng) float() float32 {
	return float32(r.below(200_000))/1000 - 100
}

// next gets the next number.
func (r *rng) next() uint64 {
	r.state ^= r.state << 13
	r.state ^= r.state >> 7
	r.state ^= r.state << 17
	return r.state * 0x2545_F491_4F6C_DD1D
}

// pick gets one of the items.
func pick[T any](r *rng, items []T) T {
	return items[r.below(uint64(len(items)))]
}

package model

import (
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// Small is a small record of mixed fields, which shows the cost of one value.
type Small struct {
	ID      uint64
	UserID  uint32
	Created int64
	Name    string
	Email   string

	// The tag number of the role.
	Role uint16

	Active bool
	Age    protopacket.Option[uint32]
}

// NewSmall creates the dataset.
func NewSmall() Small {
	return Small{
		ID:      0x0123_4567_89AB_CDEF,
		UserID:  48_151_623,
		Created: 1_763_424_000_123,
		Name:    "Alice Johnson",
		Email:   "alice.johnson@example.com",
		Role:    2,
		Active:  true,
		Age:     protopacket.Some[uint32](34),
	}
}

// Title gets the name of the dataset.
func (s Small) Title() string {
	return "small"
}

// Checksum folds every field of the dataset into a checksum.
func (s Small) Checksum() uint64 {
	h := Mix(Seed, s.ID)
	h = Mix(h, uint64(s.UserID))
	h = Mix(h, uint64(s.Created))
	h = MixText(h, s.Name)
	h = MixText(h, s.Email)
	h = Mix(h, uint64(s.Role))
	h = MixBool(h, s.Active)
	return MixOption(h, s.Age)
}

// ReadOne gets the length of the email.
func (s Small) ReadOne() uint64 {
	return uint64(len(s.Email))
}

package protopacket

import "fmt"

// Absence is how an absent optional value is encoded.
type Absence uint8

const (
	// AbsencePresenceByte marks an absent value with a presence byte or bit.
	AbsencePresenceByte Absence = iota

	// AbsenceZeroTag marks an absent enum with tag number 0.
	AbsenceZeroTag

	// AbsenceEmpty marks an absent variant with no bytes.
	AbsenceEmpty
)

// Layout is how the values of a generated type are stored.
type Layout struct {
	Size    int
	Absence Absence
}

// CheckDependency checks that the values of a type are stored the way the code that uses them expects.
func CheckDependency(name string, actual Layout, expected Layout) {
	if actual != expected {
		panic(fmt.Sprintf("`%s` is from another version of its schema", name))
	}
}

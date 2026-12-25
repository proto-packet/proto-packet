// Package model has the data of the benchmarks, as plain Go values that every case is built from.
package model

// Dataset is a dataset of the benchmarks.
type Dataset interface {
	// Title gets the name of the dataset with its size. (ex: "log-100")
	Title() string

	// Checksum folds every field of the dataset into a checksum.
	//
	//   - A case folds the same values in the same order, so one that reads a wrong value fails its
	//     check.
	Checksum() uint64

	// ReadOne gets the value that the ReadOne benchmark reads.
	ReadOne() uint64
}

// Package protopacket is the runtime of the Go code that the ProtoPacket compiler generates.
//
// The generated types encode & decode themselves with the binary format & with JSON.
// The runtime has the types & the reading & writing that they share.
//
// A reader accepts exactly one encoding of each value.
// Both directions fail a value nested more than [MaxLevels] deep.
package protopacket

// Package protopacket is the runtime of the Go code that the ProtoPacket compiler generates.
//
// The generated types encode and decode themselves with the binary format and with JSON.
// The runtime has the types and the reading and writing that they share.
//
// A reader accepts exactly one encoding of each value.
// Both directions fail a value nested more than [MaxLevels] deep.
package protopacket

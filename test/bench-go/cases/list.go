package cases

import "github.com/proto-packet/proto-packet/test/bench-go/model"

// Entry is a case of the list, which is created when it is run.
type Entry struct {
	Name   string
	Create func() Case
}

// All has every case.
var All = []Entry{
	{"small/message", func() Case { return smallMessage(model.NewSmall()) }},
	{"small/struct", func() Case { return smallStruct(model.NewSmall()) }},
	{"log-1/message", func() Case { return logMessage(model.NewLog(1)) }},
	{"log-1/struct", func() Case { return logStruct(model.NewLog(1)) }},
	{"log-100/message", func() Case { return logMessage(model.NewLog(100)) }},
	{"log-100/struct", func() Case { return logStruct(model.NewLog(100)) }},
	{"log-10000/message", func() Case { return logMessage(model.NewLog(10_000)) }},
	{"log-10000/struct", func() Case { return logStruct(model.NewLog(10_000)) }},
	{"mesh-100/message", func() Case { return meshMessage(model.NewMesh(100)) }},
	{"mesh-100/struct", func() Case { return meshStruct(model.NewMesh(100)) }},
	{"mesh-10000/message", func() Case { return meshMessage(model.NewMesh(10_000)) }},
	{"mesh-10000/struct", func() Case { return meshStruct(model.NewMesh(10_000)) }},
	{"mesh-100000/message", func() Case { return meshMessage(model.NewMesh(100_000)) }},
	{"mesh-100000/struct", func() Case { return meshStruct(model.NewMesh(100_000)) }},
	{"order-1/message", func() Case { return orderMessage(model.NewOrder(1)) }},
	{"order-1/struct", func() Case { return orderStruct(model.NewOrder(1)) }},
	{"order-20/message", func() Case { return orderMessage(model.NewOrder(20)) }},
	{"order-20/struct", func() Case { return orderStruct(model.NewOrder(20)) }},
	{"order-1000/message", func() Case { return orderMessage(model.NewOrder(1_000)) }},
	{"order-1000/struct", func() Case { return orderStruct(model.NewOrder(1_000)) }},
	{"wide-2/message", func() Case { return wideMessage(model.NewWide(2, false)) }},
	{"wide-2/struct", func() Case { return wideStruct(model.NewWide(2, false)) }},
	{"wide-8/message", func() Case { return wideMessage(model.NewWide(8, false)) }},
	{"wide-8/struct", func() Case { return wideStruct(model.NewWide(8, false)) }},
	{"wide-32/message", func() Case { return wideMessage(model.NewWide(32, false)) }},
	{"wide-32/struct", func() Case { return wideStruct(model.NewWide(32, false)) }},
	{"high-2/message", func() Case { return highTagsMessage(model.NewWide(2, true)) }},
	{"high-8/message", func() Case { return highTagsMessage(model.NewWide(8, true)) }},
	{"high-32/message", func() Case { return highTagsMessage(model.NewWide(32, true)) }},
}

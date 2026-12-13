package tests

import (
	boxing "github.com/proto-packet/proto-packet/test/test-go/schema/boxing"
	deprecated "github.com/proto-packet/proto-packet/test/test-go/schema/deprecated"
	enumsFields "github.com/proto-packet/proto-packet/test/test-go/schema/enums/fields"
	genericMessages "github.com/proto-packet/proto-packet/test/test-go/schema/generic_names/messages"
	genericStructs "github.com/proto-packet/proto-packet/test/test-go/schema/generic_names/structs"
	genericVariants "github.com/proto-packet/proto-packet/test/test-go/schema/generic_names/variants"
	imports "github.com/proto-packet/proto-packet/test/test-go/schema/imports"
	levelsMessages "github.com/proto-packet/proto-packet/test/test-go/schema/levels/messages"
	levelsStructs "github.com/proto-packet/proto-packet/test/test-go/schema/levels/structs"
	levelsVariants "github.com/proto-packet/proto-packet/test/test-go/schema/levels/variants"
	messagesCollections "github.com/proto-packet/proto-packet/test/test-go/schema/messages/collections"
	messagesEmpty "github.com/proto-packet/proto-packet/test/test-go/schema/messages/empty"
	messagesFields "github.com/proto-packet/proto-packet/test/test-go/schema/messages/fields"
	messagesNames "github.com/proto-packet/proto-packet/test/test-go/schema/messages/names"
	messagesNested "github.com/proto-packet/proto-packet/test/test-go/schema/messages/nested"
	msgOptFields "github.com/proto-packet/proto-packet/test/test-go/schema/messages/optional_fields"
	messagesTags "github.com/proto-packet/proto-packet/test/test-go/schema/messages/tags"
	messagesVersions "github.com/proto-packet/proto-packet/test/test-go/schema/messages/versions"
	bigInts "github.com/proto-packet/proto-packet/test/test-go/schema/numbers/big_ints"
	fixed "github.com/proto-packet/proto-packet/test/test-go/schema/numbers/fixed"
	floats "github.com/proto-packet/proto-packet/test/test-go/schema/numbers/floats"
	probabilities "github.com/proto-packet/proto-packet/test/test-go/schema/numbers/probabilities"
	renames "github.com/proto-packet/proto-packet/test/test-go/schema/renames"
	services "github.com/proto-packet/proto-packet/test/test-go/schema/services"
	structsArrays "github.com/proto-packet/proto-packet/test/test-go/schema/structs/arrays"
	structsBitsets "github.com/proto-packet/proto-packet/test/test-go/schema/structs/bitsets"
	structsEmpty "github.com/proto-packet/proto-packet/test/test-go/schema/structs/empty"
	structsFields "github.com/proto-packet/proto-packet/test/test-go/schema/structs/fields"
	structsKeys "github.com/proto-packet/proto-packet/test/test-go/schema/structs/keys"
	structsLayout "github.com/proto-packet/proto-packet/test/test-go/schema/structs/layout"
	structsLists "github.com/proto-packet/proto-packet/test/test-go/schema/structs/lists"
	structsMaps "github.com/proto-packet/proto-packet/test/test-go/schema/structs/maps"
	structsNames "github.com/proto-packet/proto-packet/test/test-go/schema/structs/names"
	structsNested "github.com/proto-packet/proto-packet/test/test-go/schema/structs/nested"
	structOptFields "github.com/proto-packet/proto-packet/test/test-go/schema/structs/optional_fields"
	structOptValues "github.com/proto-packet/proto-packet/test/test-go/schema/structs/optional_values"
	structsPlain "github.com/proto-packet/proto-packet/test/test-go/schema/structs/plain"
	structsSets "github.com/proto-packet/proto-packet/test/test-go/schema/structs/sets"
	structsTypes "github.com/proto-packet/proto-packet/test/test-go/schema/structs/types"
	timeOfDay "github.com/proto-packet/proto-packet/test/test-go/schema/time_of_day"
	variantsCases "github.com/proto-packet/proto-packet/test/test-go/schema/variants/cases"
	variantsEmptyCases "github.com/proto-packet/proto-packet/test/test-go/schema/variants/empty_cases"
	variantsFields "github.com/proto-packet/proto-packet/test/test-go/schema/variants/fields"
	variantsNames "github.com/proto-packet/proto-packet/test/test-go/schema/variants/names"
	variantOptCases "github.com/proto-packet/proto-packet/test/test-go/schema/variants/optional_cases"
	variantsShapes "github.com/proto-packet/proto-packet/test/test-go/schema/variants/shapes"
)

// codecs has the codec of each type of the test vectors, by its schema name.
var codecs = map[string]codec{
	"boxing.BoxedFields":  packet[boxing.BoxedFields](),
	"boxing.BoxedMessage": packet[boxing.BoxedMessage](),
	"boxing.BoxedPoint":   packet[boxing.BoxedPoint](),
	"boxing.BoxedPoints":  packet[boxing.BoxedPoints](),
	"boxing.BoxedVariant": variant(
		boxing.UnmarshalBoxedVariant,
		boxing.UnmarshalBoxedVariantJSON,
	),
	"boxing.Chain": variant(
		boxing.UnmarshalChain,
		boxing.UnmarshalChainJSON,
	),
	"boxing.Expression": variant(
		boxing.UnmarshalExpression,
		boxing.UnmarshalExpressionJSON,
	),
	"boxing.Fork":                  packet[boxing.Fork](),
	"boxing.Link":                  packet[boxing.Link](),
	"boxing.Node":                  packet[boxing.Node](),
	"boxing.Tree":                  packet[boxing.Tree](),
	"deprecated.Holder":            packet[deprecated.Holder](),
	"enums.fields.EnumCollections": packet[enumsFields.EnumCollections](),
	"enums.fields.EnumFields":      packet[enumsFields.EnumFields](),
	"enums.fields.EnumMessage":     packet[enumsFields.EnumMessage](),
	"generic_names.messages.A":     packet[genericMessages.A](),
	"generic_names.structs.A":      packet[genericStructs.A](),
	"generic_names.variants.A": variant(
		genericVariants.UnmarshalA,
		genericVariants.UnmarshalAJSON,
	),
	"generic_names.variants.E": variant(
		genericVariants.UnmarshalE,
		genericVariants.UnmarshalEJSON,
	),
	"imports.Aliases":       packet[imports.Aliases](),
	"levels.messages.Vine":  packet[levelsMessages.Vine](),
	"levels.structs.Branch": packet[levelsStructs.Branch](),
	"levels.structs.Bud":    packet[levelsStructs.Bud](),
	"levels.structs.Pot":    packet[levelsStructs.Pot](),
	"levels.variants.Fruit": variant(
		levelsVariants.UnmarshalFruit,
		levelsVariants.UnmarshalFruitJSON,
	),
	"messages.collections.Collections":       packet[messagesCollections.Collections](),
	"messages.collections.Entry":             packet[messagesCollections.Entry](),
	"messages.empty.Empty":                   packet[messagesEmpty.Empty](),
	"messages.fields.FloatFields":            packet[messagesFields.FloatFields](),
	"messages.fields.GeneralFields":          packet[messagesFields.GeneralFields](),
	"messages.fields.IntegerFields":          packet[messagesFields.IntegerFields](),
	"messages.fields.ListFields":             packet[messagesFields.ListFields](),
	"messages.fields.NamedFields":            packet[messagesFields.NamedFields](),
	"messages.fields.TimeFields":             packet[messagesFields.TimeFields](),
	"messages.names.ClearNames":              packet[messagesNames.ClearNames](),
	"messages.names.FunctionNames":           packet[messagesNames.FunctionNames](),
	"messages.nested.Label":                  packet[messagesNested.Label](),
	"messages.nested.MessageFields":          packet[messagesNested.MessageFields](),
	"messages.nested.NamedFields":            packet[messagesNested.NamedFields](),
	"messages.optional_fields.FloatFields":   packet[msgOptFields.FloatFields](),
	"messages.optional_fields.GeneralFields": packet[msgOptFields.GeneralFields](),
	"messages.optional_fields.IntegerFields": packet[msgOptFields.IntegerFields](),
	"messages.optional_fields.ListFields":    packet[msgOptFields.ListFields](),
	"messages.optional_fields.NamedFields":   packet[msgOptFields.NamedFields](),
	"messages.optional_fields.TimeFields":    packet[msgOptFields.TimeFields](),
	"messages.tags.EdgeTags":                 packet[messagesTags.EdgeTags](),
	"messages.tags.UnorderedTags":            packet[messagesTags.UnorderedTags](),
	"messages.versions.VersionOne":           packet[messagesVersions.VersionOne](),
	"messages.versions.VersionTwo":           packet[messagesVersions.VersionTwo](),
	"numbers.big_ints.BigIntCase": variant(
		bigInts.UnmarshalBigIntCase,
		bigInts.UnmarshalBigIntCaseJSON,
	),
	"numbers.big_ints.BigIntFields":  packet[bigInts.BigIntFields](),
	"numbers.big_ints.BigIntMessage": packet[bigInts.BigIntMessage](),
	"numbers.fixed.FixedCase": variant(
		fixed.UnmarshalFixedCase,
		fixed.UnmarshalFixedCaseJSON,
	),
	"numbers.fixed.FixedFields":  packet[fixed.FixedFields](),
	"numbers.fixed.FixedMessage": packet[fixed.FixedMessage](),
	"numbers.fixed.Prices":       packet[fixed.Prices](),
	"numbers.floats.FloatCase": variant(
		floats.UnmarshalFloatCase,
		floats.UnmarshalFloatCaseJSON,
	),
	"numbers.floats.FloatFields":  packet[floats.FloatFields](),
	"numbers.floats.FloatMessage": packet[floats.FloatMessage](),
	"numbers.floats.Halves":       packet[floats.Halves](),
	"numbers.floats.Quads":        packet[floats.Quads](),
	"numbers.probabilities.Odds":  packet[probabilities.Odds](),
	"numbers.probabilities.ProbabilityCase": variant(
		probabilities.UnmarshalProbabilityCase,
		probabilities.UnmarshalProbabilityCaseJSON,
	),
	"numbers.probabilities.ProbabilityFields":  packet[probabilities.ProbabilityFields](),
	"numbers.probabilities.ProbabilityMessage": packet[probabilities.ProbabilityMessage](),
	"renames.Camel":   packet[renames.Camel](),
	"renames.Coords":  packet[renames.Coords](),
	"renames.Labeled": packet[renames.Labeled](),
	"renames.NodeRef": packet[renames.NodeLink](),
	"renames.Value": variant(
		renames.UnmarshalValue,
		renames.UnmarshalValueJSON,
	),
	"services.GreetRequest":         packet[services.GreetRequest](),
	"services.GreetResponse":        packet[services.GreetResponse](),
	"structs.arrays.ArrayFields":    packet[structsArrays.ArrayFields](),
	"structs.bitsets.BitsetFields":  packet[structsBitsets.BitsetFields](),
	"structs.bitsets.BitsetMessage": packet[structsBitsets.BitsetMessage](),
	"structs.bitsets.BitsetVariant": variant(
		structsBitsets.UnmarshalBitsetVariant,
		structsBitsets.UnmarshalBitsetVariantJSON,
	),
	"structs.empty.Empty":                    packet[structsEmpty.Empty](),
	"structs.fields.FloatFields":             packet[structsFields.FloatFields](),
	"structs.fields.GeneralFields":           packet[structsFields.GeneralFields](),
	"structs.fields.IntegerFields":           packet[structsFields.IntegerFields](),
	"structs.fields.ListFields":              packet[structsFields.ListFields](),
	"structs.fields.NamedFields":             packet[structsFields.NamedFields](),
	"structs.fields.TimeFields":              packet[structsFields.TimeFields](),
	"structs.keys.KeyOrder":                  packet[structsKeys.KeyOrder](),
	"structs.keys.Labeled":                   packet[structsKeys.Labeled](),
	"structs.keys.Pair":                      packet[structsKeys.Pair](),
	"structs.layout.FlagHolder":              packet[structsLayout.FlagHolder](),
	"structs.layout.Flags":                   packet[structsLayout.Flags](),
	"structs.layout.ManyBits":                packet[structsLayout.ManyBits](),
	"structs.layout.OddArrays":               packet[structsLayout.OddArrays](),
	"structs.layout.TextHolder":              packet[structsLayout.TextHolder](),
	"structs.layout.Texts":                   packet[structsLayout.Texts](),
	"structs.lists.ListFields":               packet[structsLists.ListFields](),
	"structs.lists.Tree":                     packet[structsLists.Tree](),
	"structs.maps.MapFields":                 packet[structsMaps.MapFields](),
	"structs.names.ClearNames":               packet[structsNames.ClearNames](),
	"structs.names.FunctionNames":            packet[structsNames.FunctionNames](),
	"structs.names.KeywordNames":             packet[structsNames.KeywordNames](),
	"structs.nested.Point":                   packet[structsNested.Point](),
	"structs.nested.StructFields":            packet[structsNested.StructFields](),
	"structs.optional_fields.FloatFields":    packet[structOptFields.FloatFields](),
	"structs.optional_fields.GeneralFields":  packet[structOptFields.GeneralFields](),
	"structs.optional_fields.IntegerFields":  packet[structOptFields.IntegerFields](),
	"structs.optional_fields.ListFields":     packet[structOptFields.ListFields](),
	"structs.optional_fields.NamedFields":    packet[structOptFields.NamedFields](),
	"structs.optional_fields.TimeFields":     packet[structOptFields.TimeFields](),
	"structs.optional_values.OptionalValues": packet[structOptValues.OptionalValues](),
	"structs.optional_values.Shape": variant(
		structOptValues.UnmarshalShape,
		structOptValues.UnmarshalShapeJSON,
	),
	"structs.plain.Glyph":        packet[structsPlain.Glyph](),
	"structs.plain.Letters":      packet[structsPlain.Letters](),
	"structs.plain.Padded":       packet[structsPlain.Padded](),
	"structs.plain.PlainLists":   packet[structsPlain.PlainLists](),
	"structs.plain.Triangle":     packet[structsPlain.Triangle](),
	"structs.plain.Vector":       packet[structsPlain.Vector](),
	"structs.plain.Weighted":     packet[structsPlain.Weighted](),
	"structs.plain.Wide":         packet[structsPlain.Wide](),
	"structs.sets.SetFields":     packet[structsSets.SetFields](),
	"structs.types.SpecialTypes": packet[structsTypes.SpecialTypes](),
	"time_of_day.Hours":          packet[timeOfDay.Hours](),
	"time_of_day.TimeOfDayCase": variant(
		timeOfDay.UnmarshalTimeOfDayCase,
		timeOfDay.UnmarshalTimeOfDayCaseJSON,
	),
	"time_of_day.TimeOfDayFields":  packet[timeOfDay.TimeOfDayFields](),
	"time_of_day.TimeOfDayMessage": packet[timeOfDay.TimeOfDayMessage](),
	"variants.cases.FloatCases": variant(
		variantsCases.UnmarshalFloatCases,
		variantsCases.UnmarshalFloatCasesJSON,
	),
	"variants.cases.GeneralCases": variant(
		variantsCases.UnmarshalGeneralCases,
		variantsCases.UnmarshalGeneralCasesJSON,
	),
	"variants.cases.IntegerCases": variant(
		variantsCases.UnmarshalIntegerCases,
		variantsCases.UnmarshalIntegerCasesJSON,
	),
	"variants.cases.ListCases": variant(
		variantsCases.UnmarshalListCases,
		variantsCases.UnmarshalListCasesJSON,
	),
	"variants.cases.NamedCases": variant(
		variantsCases.UnmarshalNamedCases,
		variantsCases.UnmarshalNamedCasesJSON,
	),
	"variants.cases.TimeCases": variant(
		variantsCases.UnmarshalTimeCases,
		variantsCases.UnmarshalTimeCasesJSON,
	),
	"variants.empty_cases.Signal": variant(
		variantsEmptyCases.UnmarshalSignal,
		variantsEmptyCases.UnmarshalSignalJSON,
	),
	"variants.empty_cases.Value": variant(
		variantsEmptyCases.UnmarshalValue,
		variantsEmptyCases.UnmarshalValueJSON,
	),
	"variants.fields.VariantFields":  packet[variantsFields.VariantFields](),
	"variants.fields.VariantMessage": packet[variantsFields.VariantMessage](),
	"variants.names.EmptyFormNames": variant(
		variantsNames.UnmarshalEmptyFormNames,
		variantsNames.UnmarshalEmptyFormNamesJSON,
	),
	"variants.names.FunctionNames": variant(
		variantsNames.UnmarshalFunctionNames,
		variantsNames.UnmarshalFunctionNamesJSON,
	),
	"variants.optional_cases.FloatCases": variant(
		variantOptCases.UnmarshalFloatCases,
		variantOptCases.UnmarshalFloatCasesJSON,
	),
	"variants.optional_cases.GeneralCases": variant(
		variantOptCases.UnmarshalGeneralCases,
		variantOptCases.UnmarshalGeneralCasesJSON,
	),
	"variants.optional_cases.IntegerCases": variant(
		variantOptCases.UnmarshalIntegerCases,
		variantOptCases.UnmarshalIntegerCasesJSON,
	),
	"variants.optional_cases.ListCases": variant(
		variantOptCases.UnmarshalListCases,
		variantOptCases.UnmarshalListCasesJSON,
	),
	"variants.optional_cases.NamedCases": variant(
		variantOptCases.UnmarshalNamedCases,
		variantOptCases.UnmarshalNamedCasesJSON,
	),
	"variants.optional_cases.TimeCases": variant(
		variantOptCases.UnmarshalTimeCases,
		variantOptCases.UnmarshalTimeCasesJSON,
	),
	"variants.shapes.Empty": variant(
		variantsShapes.UnmarshalEmpty,
		variantsShapes.UnmarshalEmptyJSON,
	),
	"variants.shapes.Shape": variant(
		variantsShapes.UnmarshalShape,
		variantsShapes.UnmarshalShapeJSON,
	),
	"variants.shapes.ShapeTwo": variant(
		variantsShapes.UnmarshalShapeTwo,
		variantsShapes.UnmarshalShapeTwoJSON,
	),
}

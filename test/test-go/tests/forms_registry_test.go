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

// forms has the fns that make the forms of a type, which the tests call by reflection.
type forms struct {
	// newRef checks bytes and views them. (ex: NewPointRef)
	newRef any

	// newBuf checks bytes and copies them into a buf. (ex: NewPointBuf)
	newBuf any

	// bufOf encodes a value into a buf. (ex: PointBufOf)
	bufOf any

	// newMut checks the bytes of a struct and views them to set fields, or is nil for another type.
	newMut any

	// builderOf gets the builder of a value, or is nil when the type is its own builder.
	builderOf any
}

// formsOf has the forms of each type of the test vectors, by its schema name.
var formsOf = map[string]forms{}

// viewMutsOf has the fn that views a native struct to set its fields, for each struct of the test vectors. (ex: PointViewMutOf)
var viewMutsOf = map[string]any{
	"boxing.BoxedFields":                     boxing.BoxedFieldsViewMutOf,
	"boxing.BoxedPoint":                      boxing.BoxedPointViewMutOf,
	"boxing.BoxedPoints":                     boxing.BoxedPointsViewMutOf,
	"boxing.Fork":                            boxing.ForkViewMutOf,
	"boxing.Link":                            boxing.LinkViewMutOf,
	"boxing.Node":                            boxing.NodeViewMutOf,
	"deprecated.Holder":                      deprecated.HolderViewMutOf,
	"enums.fields.EnumCollections":           enumsFields.EnumCollectionsViewMutOf,
	"enums.fields.EnumFields":                enumsFields.EnumFieldsViewMutOf,
	"generic_names.structs.A":                genericStructs.AViewMutOf,
	"levels.structs.Branch":                  levelsStructs.BranchViewMutOf,
	"levels.structs.Bud":                     levelsStructs.BudViewMutOf,
	"levels.structs.Pot":                     levelsStructs.PotViewMutOf,
	"messages.nested.MessageFields":          messagesNested.MessageFieldsViewMutOf,
	"renames.Camel":                          renames.CamelViewMutOf,
	"renames.Coords":                         renames.CoordsViewMutOf,
	"renames.NodeRef":                        renames.NodeLinkViewMutOf,
	"structs.arrays.ArrayFields":             structsArrays.ArrayFieldsViewMutOf,
	"structs.bitsets.BitsetFields":           structsBitsets.BitsetFieldsViewMutOf,
	"structs.empty.Empty":                    structsEmpty.EmptyViewMutOf,
	"structs.fields.FloatFields":             structsFields.FloatFieldsViewMutOf,
	"structs.fields.GeneralFields":           structsFields.GeneralFieldsViewMutOf,
	"structs.fields.IntegerFields":           structsFields.IntegerFieldsViewMutOf,
	"structs.fields.ListFields":              structsFields.ListFieldsViewMutOf,
	"structs.fields.NamedFields":             structsFields.NamedFieldsViewMutOf,
	"structs.fields.TimeFields":              structsFields.TimeFieldsViewMutOf,
	"structs.keys.KeyOrder":                  structsKeys.KeyOrderViewMutOf,
	"structs.keys.Labeled":                   structsKeys.LabeledViewMutOf,
	"structs.keys.Pair":                      structsKeys.PairViewMutOf,
	"structs.layout.FlagHolder":              structsLayout.FlagHolderViewMutOf,
	"structs.layout.Flags":                   structsLayout.FlagsViewMutOf,
	"structs.layout.ManyBits":                structsLayout.ManyBitsViewMutOf,
	"structs.layout.OddArrays":               structsLayout.OddArraysViewMutOf,
	"structs.layout.TextHolder":              structsLayout.TextHolderViewMutOf,
	"structs.layout.Texts":                   structsLayout.TextsViewMutOf,
	"structs.lists.ListFields":               structsLists.ListFieldsViewMutOf,
	"structs.lists.Tree":                     structsLists.TreeViewMutOf,
	"structs.maps.MapFields":                 structsMaps.MapFieldsViewMutOf,
	"structs.names.ClearNames":               structsNames.ClearNamesViewMutOf,
	"structs.names.FunctionNames":            structsNames.FunctionNamesViewMutOf,
	"structs.names.KeywordNames":             structsNames.KeywordNamesViewMutOf,
	"structs.nested.Point":                   structsNested.PointViewMutOf,
	"structs.nested.StructFields":            structsNested.StructFieldsViewMutOf,
	"structs.optional_fields.FloatFields":    structOptFields.FloatFieldsViewMutOf,
	"structs.optional_fields.GeneralFields":  structOptFields.GeneralFieldsViewMutOf,
	"structs.optional_fields.IntegerFields":  structOptFields.IntegerFieldsViewMutOf,
	"structs.optional_fields.ListFields":     structOptFields.ListFieldsViewMutOf,
	"structs.optional_fields.NamedFields":    structOptFields.NamedFieldsViewMutOf,
	"structs.optional_fields.TimeFields":     structOptFields.TimeFieldsViewMutOf,
	"structs.optional_values.OptionalValues": structOptValues.OptionalValuesViewMutOf,
	"structs.plain.Glyph":                    structsPlain.GlyphViewMutOf,
	"structs.plain.Letters":                  structsPlain.LettersViewMutOf,
	"structs.plain.Padded":                   structsPlain.PaddedViewMutOf,
	"structs.plain.PlainLists":               structsPlain.PlainListsViewMutOf,
	"structs.plain.Triangle":                 structsPlain.TriangleViewMutOf,
	"structs.plain.Vector":                   structsPlain.VectorViewMutOf,
	"structs.plain.Weighted":                 structsPlain.WeightedViewMutOf,
	"structs.plain.Wide":                     structsPlain.WideViewMutOf,
	"structs.sets.SetFields":                 structsSets.SetFieldsViewMutOf,
	"structs.types.SpecialTypes":             structsTypes.SpecialTypesViewMutOf,
	"time_of_day.Hours":                      timeOfDay.HoursViewMutOf,
	"time_of_day.TimeOfDayFields":            timeOfDay.TimeOfDayFieldsViewMutOf,
	"variants.fields.VariantFields":          variantsFields.VariantFieldsViewMutOf,
}

func init() {
	formsOf["boxing.BoxedFields"] = forms{boxing.NewBoxedFieldsRef, boxing.NewBoxedFieldsBuf, boxing.BoxedFieldsBufOf, boxing.NewBoxedFieldsMut, nil}
	formsOf["boxing.BoxedMessage"] = forms{boxing.NewBoxedMessageRef, boxing.NewBoxedMessageBuf, boxing.BoxedMessageBufOf, nil, nil}
	formsOf["boxing.BoxedPoint"] = forms{boxing.NewBoxedPointRef, boxing.NewBoxedPointBuf, boxing.BoxedPointBufOf, boxing.NewBoxedPointMut, nil}
	formsOf["boxing.BoxedPoints"] = forms{boxing.NewBoxedPointsRef, boxing.NewBoxedPointsBuf, boxing.BoxedPointsBufOf, boxing.NewBoxedPointsMut, boxing.BoxedPointsBuilderOf}
	formsOf["boxing.BoxedVariant"] = forms{boxing.NewBoxedVariantRef, boxing.NewBoxedVariantBuf, boxing.BoxedVariantBufOf, nil, nil}
	formsOf["boxing.Chain"] = forms{boxing.NewChainRef, boxing.NewChainBuf, boxing.ChainBufOf, nil, nil}
	formsOf["boxing.Expression"] = forms{boxing.NewExpressionRef, boxing.NewExpressionBuf, boxing.ExpressionBufOf, nil, boxing.ExpressionBuilderOf}
	formsOf["boxing.Fork"] = forms{boxing.NewForkRef, boxing.NewForkBuf, boxing.ForkBufOf, boxing.NewForkMut, nil}
	formsOf["boxing.Link"] = forms{boxing.NewLinkRef, boxing.NewLinkBuf, boxing.LinkBufOf, boxing.NewLinkMut, nil}
	formsOf["boxing.Node"] = forms{boxing.NewNodeRef, boxing.NewNodeBuf, boxing.NodeBufOf, boxing.NewNodeMut, nil}
	formsOf["boxing.Tree"] = forms{boxing.NewTreeRef, boxing.NewTreeBuf, boxing.TreeBufOf, nil, nil}
	formsOf["deprecated.Holder"] = forms{deprecated.NewHolderRef, deprecated.NewHolderBuf, deprecated.HolderBufOf, deprecated.NewHolderMut, nil}
	formsOf["enums.fields.EnumCollections"] = forms{enumsFields.NewEnumCollectionsRef, enumsFields.NewEnumCollectionsBuf, enumsFields.EnumCollectionsBufOf, enumsFields.NewEnumCollectionsMut, enumsFields.EnumCollectionsBuilderOf}
	formsOf["enums.fields.EnumFields"] = forms{enumsFields.NewEnumFieldsRef, enumsFields.NewEnumFieldsBuf, enumsFields.EnumFieldsBufOf, enumsFields.NewEnumFieldsMut, nil}
	formsOf["enums.fields.EnumMessage"] = forms{enumsFields.NewEnumMessageRef, enumsFields.NewEnumMessageBuf, enumsFields.EnumMessageBufOf, nil, enumsFields.EnumMessageBuilderOf}
	formsOf["generic_names.messages.A"] = forms{genericMessages.NewARef, genericMessages.NewABuf, genericMessages.ABufOf, nil, nil}
	formsOf["generic_names.structs.A"] = forms{genericStructs.NewARef, genericStructs.NewABuf, genericStructs.ABufOf, genericStructs.NewAMut, nil}
	formsOf["generic_names.variants.A"] = forms{genericVariants.NewARef, genericVariants.NewABuf, genericVariants.ABufOf, nil, nil}
	formsOf["generic_names.variants.E"] = forms{genericVariants.NewERef, genericVariants.NewEBuf, genericVariants.EBufOf, nil, nil}
	formsOf["imports.Aliases"] = forms{imports.NewAliasesRef, imports.NewAliasesBuf, imports.AliasesBufOf, nil, nil}
	formsOf["levels.messages.Vine"] = forms{levelsMessages.NewVineRef, levelsMessages.NewVineBuf, levelsMessages.VineBufOf, nil, levelsMessages.VineBuilderOf}
	formsOf["levels.structs.Branch"] = forms{levelsStructs.NewBranchRef, levelsStructs.NewBranchBuf, levelsStructs.BranchBufOf, levelsStructs.NewBranchMut, levelsStructs.BranchBuilderOf}
	formsOf["levels.structs.Bud"] = forms{levelsStructs.NewBudRef, levelsStructs.NewBudBuf, levelsStructs.BudBufOf, levelsStructs.NewBudMut, nil}
	formsOf["levels.structs.Pot"] = forms{levelsStructs.NewPotRef, levelsStructs.NewPotBuf, levelsStructs.PotBufOf, levelsStructs.NewPotMut, levelsStructs.PotBuilderOf}
	formsOf["levels.variants.Fruit"] = forms{levelsVariants.NewFruitRef, levelsVariants.NewFruitBuf, levelsVariants.FruitBufOf, nil, levelsVariants.FruitBuilderOf}
	formsOf["messages.collections.Collections"] = forms{messagesCollections.NewCollectionsRef, messagesCollections.NewCollectionsBuf, messagesCollections.CollectionsBufOf, nil, messagesCollections.CollectionsBuilderOf}
	formsOf["messages.collections.Entry"] = forms{messagesCollections.NewEntryRef, messagesCollections.NewEntryBuf, messagesCollections.EntryBufOf, nil, nil}
	formsOf["messages.empty.Empty"] = forms{messagesEmpty.NewEmptyRef, messagesEmpty.NewEmptyBuf, messagesEmpty.EmptyBufOf, nil, nil}
	formsOf["messages.fields.FloatFields"] = forms{messagesFields.NewFloatFieldsRef, messagesFields.NewFloatFieldsBuf, messagesFields.FloatFieldsBufOf, nil, nil}
	formsOf["messages.fields.GeneralFields"] = forms{messagesFields.NewGeneralFieldsRef, messagesFields.NewGeneralFieldsBuf, messagesFields.GeneralFieldsBufOf, nil, nil}
	formsOf["messages.fields.IntegerFields"] = forms{messagesFields.NewIntegerFieldsRef, messagesFields.NewIntegerFieldsBuf, messagesFields.IntegerFieldsBufOf, nil, nil}
	formsOf["messages.fields.ListFields"] = forms{messagesFields.NewListFieldsRef, messagesFields.NewListFieldsBuf, messagesFields.ListFieldsBufOf, nil, messagesFields.ListFieldsBuilderOf}
	formsOf["messages.fields.NamedFields"] = forms{messagesFields.NewNamedFieldsRef, messagesFields.NewNamedFieldsBuf, messagesFields.NamedFieldsBufOf, nil, nil}
	formsOf["messages.fields.TimeFields"] = forms{messagesFields.NewTimeFieldsRef, messagesFields.NewTimeFieldsBuf, messagesFields.TimeFieldsBufOf, nil, nil}
	formsOf["messages.names.ClearNames"] = forms{messagesNames.NewClearNamesRef, messagesNames.NewClearNamesBuf, messagesNames.ClearNamesBufOf, nil, nil}
	formsOf["messages.names.FunctionNames"] = forms{messagesNames.NewFunctionNamesRef, messagesNames.NewFunctionNamesBuf, messagesNames.FunctionNamesBufOf, nil, nil}
	formsOf["messages.nested.Label"] = forms{messagesNested.NewLabelRef, messagesNested.NewLabelBuf, messagesNested.LabelBufOf, nil, nil}
	formsOf["messages.nested.MessageFields"] = forms{messagesNested.NewMessageFieldsRef, messagesNested.NewMessageFieldsBuf, messagesNested.MessageFieldsBufOf, messagesNested.NewMessageFieldsMut, nil}
	formsOf["messages.nested.NamedFields"] = forms{messagesNested.NewNamedFieldsRef, messagesNested.NewNamedFieldsBuf, messagesNested.NamedFieldsBufOf, nil, nil}
	formsOf["messages.optional_fields.FloatFields"] = forms{msgOptFields.NewFloatFieldsRef, msgOptFields.NewFloatFieldsBuf, msgOptFields.FloatFieldsBufOf, nil, nil}
	formsOf["messages.optional_fields.GeneralFields"] = forms{msgOptFields.NewGeneralFieldsRef, msgOptFields.NewGeneralFieldsBuf, msgOptFields.GeneralFieldsBufOf, nil, nil}
	formsOf["messages.optional_fields.IntegerFields"] = forms{msgOptFields.NewIntegerFieldsRef, msgOptFields.NewIntegerFieldsBuf, msgOptFields.IntegerFieldsBufOf, nil, nil}
	formsOf["messages.optional_fields.ListFields"] = forms{msgOptFields.NewListFieldsRef, msgOptFields.NewListFieldsBuf, msgOptFields.ListFieldsBufOf, nil, msgOptFields.ListFieldsBuilderOf}
	formsOf["messages.optional_fields.NamedFields"] = forms{msgOptFields.NewNamedFieldsRef, msgOptFields.NewNamedFieldsBuf, msgOptFields.NamedFieldsBufOf, nil, nil}
	formsOf["messages.optional_fields.TimeFields"] = forms{msgOptFields.NewTimeFieldsRef, msgOptFields.NewTimeFieldsBuf, msgOptFields.TimeFieldsBufOf, nil, nil}
	formsOf["messages.tags.EdgeTags"] = forms{messagesTags.NewEdgeTagsRef, messagesTags.NewEdgeTagsBuf, messagesTags.EdgeTagsBufOf, nil, nil}
	formsOf["messages.tags.UnorderedTags"] = forms{messagesTags.NewUnorderedTagsRef, messagesTags.NewUnorderedTagsBuf, messagesTags.UnorderedTagsBufOf, nil, nil}
	formsOf["messages.versions.VersionOne"] = forms{messagesVersions.NewVersionOneRef, messagesVersions.NewVersionOneBuf, messagesVersions.VersionOneBufOf, nil, nil}
	formsOf["messages.versions.VersionTwo"] = forms{messagesVersions.NewVersionTwoRef, messagesVersions.NewVersionTwoBuf, messagesVersions.VersionTwoBufOf, nil, messagesVersions.VersionTwoBuilderOf}
	formsOf["numbers.big_ints.BigIntCase"] = forms{bigInts.NewBigIntCaseRef, bigInts.NewBigIntCaseBuf, bigInts.BigIntCaseBufOf, nil, bigInts.BigIntCaseBuilderOf}
	formsOf["numbers.big_ints.BigIntFields"] = forms{bigInts.NewBigIntFieldsRef, bigInts.NewBigIntFieldsBuf, bigInts.BigIntFieldsBufOf, bigInts.NewBigIntFieldsMut, bigInts.BigIntFieldsBuilderOf}
	formsOf["numbers.big_ints.BigIntMessage"] = forms{bigInts.NewBigIntMessageRef, bigInts.NewBigIntMessageBuf, bigInts.BigIntMessageBufOf, nil, bigInts.BigIntMessageBuilderOf}
	formsOf["numbers.fixed.FixedCase"] = forms{fixed.NewFixedCaseRef, fixed.NewFixedCaseBuf, fixed.FixedCaseBufOf, nil, nil}
	formsOf["numbers.fixed.FixedFields"] = forms{fixed.NewFixedFieldsRef, fixed.NewFixedFieldsBuf, fixed.FixedFieldsBufOf, fixed.NewFixedFieldsMut, fixed.FixedFieldsBuilderOf}
	formsOf["numbers.fixed.FixedMessage"] = forms{fixed.NewFixedMessageRef, fixed.NewFixedMessageBuf, fixed.FixedMessageBufOf, nil, fixed.FixedMessageBuilderOf}
	formsOf["numbers.fixed.Prices"] = forms{fixed.NewPricesRef, fixed.NewPricesBuf, fixed.PricesBufOf, fixed.NewPricesMut, nil}
	formsOf["numbers.floats.FloatCase"] = forms{floats.NewFloatCaseRef, floats.NewFloatCaseBuf, floats.FloatCaseBufOf, nil, nil}
	formsOf["numbers.floats.FloatFields"] = forms{floats.NewFloatFieldsRef, floats.NewFloatFieldsBuf, floats.FloatFieldsBufOf, floats.NewFloatFieldsMut, floats.FloatFieldsBuilderOf}
	formsOf["numbers.floats.FloatMessage"] = forms{floats.NewFloatMessageRef, floats.NewFloatMessageBuf, floats.FloatMessageBufOf, nil, floats.FloatMessageBuilderOf}
	formsOf["numbers.floats.Halves"] = forms{floats.NewHalvesRef, floats.NewHalvesBuf, floats.HalvesBufOf, floats.NewHalvesMut, nil}
	formsOf["numbers.floats.Quads"] = forms{floats.NewQuadsRef, floats.NewQuadsBuf, floats.QuadsBufOf, floats.NewQuadsMut, nil}
	formsOf["numbers.probabilities.Odds"] = forms{probabilities.NewOddsRef, probabilities.NewOddsBuf, probabilities.OddsBufOf, probabilities.NewOddsMut, nil}
	formsOf["numbers.probabilities.ProbabilityCase"] = forms{probabilities.NewProbabilityCaseRef, probabilities.NewProbabilityCaseBuf, probabilities.ProbabilityCaseBufOf, nil, nil}
	formsOf["numbers.probabilities.ProbabilityFields"] = forms{probabilities.NewProbabilityFieldsRef, probabilities.NewProbabilityFieldsBuf, probabilities.ProbabilityFieldsBufOf, probabilities.NewProbabilityFieldsMut, probabilities.ProbabilityFieldsBuilderOf}
	formsOf["numbers.probabilities.ProbabilityMessage"] = forms{probabilities.NewProbabilityMessageRef, probabilities.NewProbabilityMessageBuf, probabilities.ProbabilityMessageBufOf, nil, nil}
	formsOf["renames.Camel"] = forms{renames.NewCamelRef, renames.NewCamelBuf, renames.CamelBufOf, renames.NewCamelMut, nil}
	formsOf["renames.Coords"] = forms{renames.NewCoordsRef, renames.NewCoordsBuf, renames.CoordsBufOf, renames.NewCoordsMut, nil}
	formsOf["renames.Labeled"] = forms{renames.NewLabeledRef, renames.NewLabeledBuf, renames.LabeledBufOf, nil, nil}
	formsOf["renames.NodeRef"] = forms{renames.NewNodeLinkRef, renames.NewNodeLinkBuf, renames.NodeLinkBufOf, renames.NewNodeLinkMut, nil}
	formsOf["renames.Value"] = forms{renames.NewValueRef, renames.NewValueBuf, renames.ValueBufOf, nil, nil}
	formsOf["services.GreetRequest"] = forms{services.NewGreetRequestRef, services.NewGreetRequestBuf, services.GreetRequestBufOf, nil, nil}
	formsOf["services.GreetResponse"] = forms{services.NewGreetResponseRef, services.NewGreetResponseBuf, services.GreetResponseBufOf, nil, nil}
	formsOf["structs.arrays.ArrayFields"] = forms{structsArrays.NewArrayFieldsRef, structsArrays.NewArrayFieldsBuf, structsArrays.ArrayFieldsBufOf, structsArrays.NewArrayFieldsMut, structsArrays.ArrayFieldsBuilderOf}
	formsOf["structs.bitsets.BitsetFields"] = forms{structsBitsets.NewBitsetFieldsRef, structsBitsets.NewBitsetFieldsBuf, structsBitsets.BitsetFieldsBufOf, structsBitsets.NewBitsetFieldsMut, structsBitsets.BitsetFieldsBuilderOf}
	formsOf["structs.bitsets.BitsetMessage"] = forms{structsBitsets.NewBitsetMessageRef, structsBitsets.NewBitsetMessageBuf, structsBitsets.BitsetMessageBufOf, nil, nil}
	formsOf["structs.bitsets.BitsetVariant"] = forms{structsBitsets.NewBitsetVariantRef, structsBitsets.NewBitsetVariantBuf, structsBitsets.BitsetVariantBufOf, nil, nil}
	formsOf["structs.empty.Empty"] = forms{structsEmpty.NewEmptyRef, structsEmpty.NewEmptyBuf, structsEmpty.EmptyBufOf, structsEmpty.NewEmptyMut, nil}
	formsOf["structs.fields.FloatFields"] = forms{structsFields.NewFloatFieldsRef, structsFields.NewFloatFieldsBuf, structsFields.FloatFieldsBufOf, structsFields.NewFloatFieldsMut, nil}
	formsOf["structs.fields.GeneralFields"] = forms{structsFields.NewGeneralFieldsRef, structsFields.NewGeneralFieldsBuf, structsFields.GeneralFieldsBufOf, structsFields.NewGeneralFieldsMut, nil}
	formsOf["structs.fields.IntegerFields"] = forms{structsFields.NewIntegerFieldsRef, structsFields.NewIntegerFieldsBuf, structsFields.IntegerFieldsBufOf, structsFields.NewIntegerFieldsMut, nil}
	formsOf["structs.fields.ListFields"] = forms{structsFields.NewListFieldsRef, structsFields.NewListFieldsBuf, structsFields.ListFieldsBufOf, structsFields.NewListFieldsMut, structsFields.ListFieldsBuilderOf}
	formsOf["structs.fields.NamedFields"] = forms{structsFields.NewNamedFieldsRef, structsFields.NewNamedFieldsBuf, structsFields.NamedFieldsBufOf, structsFields.NewNamedFieldsMut, nil}
	formsOf["structs.fields.TimeFields"] = forms{structsFields.NewTimeFieldsRef, structsFields.NewTimeFieldsBuf, structsFields.TimeFieldsBufOf, structsFields.NewTimeFieldsMut, nil}
	formsOf["structs.keys.KeyOrder"] = forms{structsKeys.NewKeyOrderRef, structsKeys.NewKeyOrderBuf, structsKeys.KeyOrderBufOf, structsKeys.NewKeyOrderMut, structsKeys.KeyOrderBuilderOf}
	formsOf["structs.keys.Labeled"] = forms{structsKeys.NewLabeledRef, structsKeys.NewLabeledBuf, structsKeys.LabeledBufOf, structsKeys.NewLabeledMut, nil}
	formsOf["structs.keys.Pair"] = forms{structsKeys.NewPairRef, structsKeys.NewPairBuf, structsKeys.PairBufOf, structsKeys.NewPairMut, nil}
	formsOf["structs.layout.FlagHolder"] = forms{structsLayout.NewFlagHolderRef, structsLayout.NewFlagHolderBuf, structsLayout.FlagHolderBufOf, structsLayout.NewFlagHolderMut, nil}
	formsOf["structs.layout.Flags"] = forms{structsLayout.NewFlagsRef, structsLayout.NewFlagsBuf, structsLayout.FlagsBufOf, structsLayout.NewFlagsMut, nil}
	formsOf["structs.layout.ManyBits"] = forms{structsLayout.NewManyBitsRef, structsLayout.NewManyBitsBuf, structsLayout.ManyBitsBufOf, structsLayout.NewManyBitsMut, nil}
	formsOf["structs.layout.OddArrays"] = forms{structsLayout.NewOddArraysRef, structsLayout.NewOddArraysBuf, structsLayout.OddArraysBufOf, structsLayout.NewOddArraysMut, nil}
	formsOf["structs.layout.TextHolder"] = forms{structsLayout.NewTextHolderRef, structsLayout.NewTextHolderBuf, structsLayout.TextHolderBufOf, structsLayout.NewTextHolderMut, nil}
	formsOf["structs.layout.Texts"] = forms{structsLayout.NewTextsRef, structsLayout.NewTextsBuf, structsLayout.TextsBufOf, structsLayout.NewTextsMut, nil}
	formsOf["structs.lists.ListFields"] = forms{structsLists.NewListFieldsRef, structsLists.NewListFieldsBuf, structsLists.ListFieldsBufOf, structsLists.NewListFieldsMut, structsLists.ListFieldsBuilderOf}
	formsOf["structs.lists.Tree"] = forms{structsLists.NewTreeRef, structsLists.NewTreeBuf, structsLists.TreeBufOf, structsLists.NewTreeMut, structsLists.TreeBuilderOf}
	formsOf["structs.maps.MapFields"] = forms{structsMaps.NewMapFieldsRef, structsMaps.NewMapFieldsBuf, structsMaps.MapFieldsBufOf, structsMaps.NewMapFieldsMut, structsMaps.MapFieldsBuilderOf}
	formsOf["structs.names.ClearNames"] = forms{structsNames.NewClearNamesRef, structsNames.NewClearNamesBuf, structsNames.ClearNamesBufOf, structsNames.NewClearNamesMut, nil}
	formsOf["structs.names.FunctionNames"] = forms{structsNames.NewFunctionNamesRef, structsNames.NewFunctionNamesBuf, structsNames.FunctionNamesBufOf, structsNames.NewFunctionNamesMut, nil}
	formsOf["structs.names.KeywordNames"] = forms{structsNames.NewKeywordNamesRef, structsNames.NewKeywordNamesBuf, structsNames.KeywordNamesBufOf, structsNames.NewKeywordNamesMut, nil}
	formsOf["structs.nested.Point"] = forms{structsNested.NewPointRef, structsNested.NewPointBuf, structsNested.PointBufOf, structsNested.NewPointMut, nil}
	formsOf["structs.nested.StructFields"] = forms{structsNested.NewStructFieldsRef, structsNested.NewStructFieldsBuf, structsNested.StructFieldsBufOf, structsNested.NewStructFieldsMut, nil}
	formsOf["structs.optional_fields.FloatFields"] = forms{structOptFields.NewFloatFieldsRef, structOptFields.NewFloatFieldsBuf, structOptFields.FloatFieldsBufOf, structOptFields.NewFloatFieldsMut, nil}
	formsOf["structs.optional_fields.GeneralFields"] = forms{structOptFields.NewGeneralFieldsRef, structOptFields.NewGeneralFieldsBuf, structOptFields.GeneralFieldsBufOf, structOptFields.NewGeneralFieldsMut, nil}
	formsOf["structs.optional_fields.IntegerFields"] = forms{structOptFields.NewIntegerFieldsRef, structOptFields.NewIntegerFieldsBuf, structOptFields.IntegerFieldsBufOf, structOptFields.NewIntegerFieldsMut, nil}
	formsOf["structs.optional_fields.ListFields"] = forms{structOptFields.NewListFieldsRef, structOptFields.NewListFieldsBuf, structOptFields.ListFieldsBufOf, structOptFields.NewListFieldsMut, structOptFields.ListFieldsBuilderOf}
	formsOf["structs.optional_fields.NamedFields"] = forms{structOptFields.NewNamedFieldsRef, structOptFields.NewNamedFieldsBuf, structOptFields.NamedFieldsBufOf, structOptFields.NewNamedFieldsMut, nil}
	formsOf["structs.optional_fields.TimeFields"] = forms{structOptFields.NewTimeFieldsRef, structOptFields.NewTimeFieldsBuf, structOptFields.TimeFieldsBufOf, structOptFields.NewTimeFieldsMut, nil}
	formsOf["structs.optional_values.OptionalValues"] = forms{structOptValues.NewOptionalValuesRef, structOptValues.NewOptionalValuesBuf, structOptValues.OptionalValuesBufOf, structOptValues.NewOptionalValuesMut, structOptValues.OptionalValuesBuilderOf}
	formsOf["structs.optional_values.Shape"] = forms{structOptValues.NewShapeRef, structOptValues.NewShapeBuf, structOptValues.ShapeBufOf, nil, nil}
	formsOf["structs.plain.Glyph"] = forms{structsPlain.NewGlyphRef, structsPlain.NewGlyphBuf, structsPlain.GlyphBufOf, structsPlain.NewGlyphMut, nil}
	formsOf["structs.plain.Letters"] = forms{structsPlain.NewLettersRef, structsPlain.NewLettersBuf, structsPlain.LettersBufOf, structsPlain.NewLettersMut, nil}
	formsOf["structs.plain.Padded"] = forms{structsPlain.NewPaddedRef, structsPlain.NewPaddedBuf, structsPlain.PaddedBufOf, structsPlain.NewPaddedMut, nil}
	formsOf["structs.plain.PlainLists"] = forms{structsPlain.NewPlainListsRef, structsPlain.NewPlainListsBuf, structsPlain.PlainListsBufOf, structsPlain.NewPlainListsMut, structsPlain.PlainListsBuilderOf}
	formsOf["structs.plain.Triangle"] = forms{structsPlain.NewTriangleRef, structsPlain.NewTriangleBuf, structsPlain.TriangleBufOf, structsPlain.NewTriangleMut, nil}
	formsOf["structs.plain.Vector"] = forms{structsPlain.NewVectorRef, structsPlain.NewVectorBuf, structsPlain.VectorBufOf, structsPlain.NewVectorMut, nil}
	formsOf["structs.plain.Weighted"] = forms{structsPlain.NewWeightedRef, structsPlain.NewWeightedBuf, structsPlain.WeightedBufOf, structsPlain.NewWeightedMut, nil}
	formsOf["structs.plain.Wide"] = forms{structsPlain.NewWideRef, structsPlain.NewWideBuf, structsPlain.WideBufOf, structsPlain.NewWideMut, nil}
	formsOf["structs.sets.SetFields"] = forms{structsSets.NewSetFieldsRef, structsSets.NewSetFieldsBuf, structsSets.SetFieldsBufOf, structsSets.NewSetFieldsMut, structsSets.SetFieldsBuilderOf}
	formsOf["structs.types.SpecialTypes"] = forms{structsTypes.NewSpecialTypesRef, structsTypes.NewSpecialTypesBuf, structsTypes.SpecialTypesBufOf, structsTypes.NewSpecialTypesMut, nil}
	formsOf["time_of_day.Hours"] = forms{timeOfDay.NewHoursRef, timeOfDay.NewHoursBuf, timeOfDay.HoursBufOf, timeOfDay.NewHoursMut, nil}
	formsOf["time_of_day.TimeOfDayCase"] = forms{timeOfDay.NewTimeOfDayCaseRef, timeOfDay.NewTimeOfDayCaseBuf, timeOfDay.TimeOfDayCaseBufOf, nil, nil}
	formsOf["time_of_day.TimeOfDayFields"] = forms{timeOfDay.NewTimeOfDayFieldsRef, timeOfDay.NewTimeOfDayFieldsBuf, timeOfDay.TimeOfDayFieldsBufOf, timeOfDay.NewTimeOfDayFieldsMut, timeOfDay.TimeOfDayFieldsBuilderOf}
	formsOf["time_of_day.TimeOfDayMessage"] = forms{timeOfDay.NewTimeOfDayMessageRef, timeOfDay.NewTimeOfDayMessageBuf, timeOfDay.TimeOfDayMessageBufOf, nil, nil}
	formsOf["variants.cases.FloatCases"] = forms{variantsCases.NewFloatCasesRef, variantsCases.NewFloatCasesBuf, variantsCases.FloatCasesBufOf, nil, nil}
	formsOf["variants.cases.GeneralCases"] = forms{variantsCases.NewGeneralCasesRef, variantsCases.NewGeneralCasesBuf, variantsCases.GeneralCasesBufOf, nil, nil}
	formsOf["variants.cases.IntegerCases"] = forms{variantsCases.NewIntegerCasesRef, variantsCases.NewIntegerCasesBuf, variantsCases.IntegerCasesBufOf, nil, nil}
	formsOf["variants.cases.ListCases"] = forms{variantsCases.NewListCasesRef, variantsCases.NewListCasesBuf, variantsCases.ListCasesBufOf, nil, variantsCases.ListCasesBuilderOf}
	formsOf["variants.cases.NamedCases"] = forms{variantsCases.NewNamedCasesRef, variantsCases.NewNamedCasesBuf, variantsCases.NamedCasesBufOf, nil, nil}
	formsOf["variants.cases.TimeCases"] = forms{variantsCases.NewTimeCasesRef, variantsCases.NewTimeCasesBuf, variantsCases.TimeCasesBufOf, nil, nil}
	formsOf["variants.empty_cases.Signal"] = forms{variantsEmptyCases.NewSignalRef, variantsEmptyCases.NewSignalBuf, variantsEmptyCases.SignalBufOf, nil, nil}
	formsOf["variants.empty_cases.Value"] = forms{variantsEmptyCases.NewValueRef, variantsEmptyCases.NewValueBuf, variantsEmptyCases.ValueBufOf, nil, nil}
	formsOf["variants.fields.VariantFields"] = forms{variantsFields.NewVariantFieldsRef, variantsFields.NewVariantFieldsBuf, variantsFields.VariantFieldsBufOf, variantsFields.NewVariantFieldsMut, nil}
	formsOf["variants.fields.VariantMessage"] = forms{variantsFields.NewVariantMessageRef, variantsFields.NewVariantMessageBuf, variantsFields.VariantMessageBufOf, nil, variantsFields.VariantMessageBuilderOf}
	formsOf["variants.names.EmptyFormNames"] = forms{variantsNames.NewEmptyFormNamesRef, variantsNames.NewEmptyFormNamesBuf, variantsNames.EmptyFormNamesBufOf, nil, nil}
	formsOf["variants.names.FunctionNames"] = forms{variantsNames.NewFunctionNamesRef, variantsNames.NewFunctionNamesBuf, variantsNames.FunctionNamesBufOf, nil, nil}
	formsOf["variants.optional_cases.FloatCases"] = forms{variantOptCases.NewFloatCasesRef, variantOptCases.NewFloatCasesBuf, variantOptCases.FloatCasesBufOf, nil, nil}
	formsOf["variants.optional_cases.GeneralCases"] = forms{variantOptCases.NewGeneralCasesRef, variantOptCases.NewGeneralCasesBuf, variantOptCases.GeneralCasesBufOf, nil, nil}
	formsOf["variants.optional_cases.IntegerCases"] = forms{variantOptCases.NewIntegerCasesRef, variantOptCases.NewIntegerCasesBuf, variantOptCases.IntegerCasesBufOf, nil, nil}
	formsOf["variants.optional_cases.ListCases"] = forms{variantOptCases.NewListCasesRef, variantOptCases.NewListCasesBuf, variantOptCases.ListCasesBufOf, nil, variantOptCases.ListCasesBuilderOf}
	formsOf["variants.optional_cases.NamedCases"] = forms{variantOptCases.NewNamedCasesRef, variantOptCases.NewNamedCasesBuf, variantOptCases.NamedCasesBufOf, nil, nil}
	formsOf["variants.optional_cases.TimeCases"] = forms{variantOptCases.NewTimeCasesRef, variantOptCases.NewTimeCasesBuf, variantOptCases.TimeCasesBufOf, nil, nil}
	formsOf["variants.shapes.Empty"] = forms{variantsShapes.NewEmptyRef, variantsShapes.NewEmptyBuf, variantsShapes.EmptyBufOf, nil, nil}
	formsOf["variants.shapes.Shape"] = forms{variantsShapes.NewShapeRef, variantsShapes.NewShapeBuf, variantsShapes.ShapeBufOf, nil, nil}
	formsOf["variants.shapes.ShapeTwo"] = forms{variantsShapes.NewShapeTwoRef, variantsShapes.NewShapeTwoBuf, variantsShapes.ShapeTwoBufOf, nil, variantsShapes.ShapeTwoBuilderOf}
}

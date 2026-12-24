package io.github.protopacket.bench.cases;

import io.github.protopacket.Source;
import io.github.protopacket.bench.model.Checksum;
import io.github.protopacket.bench.model.WideData;
import io.github.protopacket.bench.pp_message.wide.HighTags;
import io.github.protopacket.bench.pp_message.wide.HighTagsBuilder;
import io.github.protopacket.bench.pp_message.wide.HighTagsRef;

/** The {@code high} dataset, as a message. */
final class HighTagsMessage extends Case<WideData, HighTags, HighTagsRef> {

    /**
     * Creates the case.
     *
     * @param data the data
     */
    HighTagsMessage(WideData data) {
        super(data, create(data), HighTags.CODEC, HighTagsRef.VIEWER);
    }

    @Override
    HighTags toNative(WideData data) {
        return create(data);
    }

    @Override
    Source<HighTags> toBuilder(WideData data) {
        Integer[] fields = data.fields();
        HighTagsBuilder builder = new HighTagsBuilder();
        if (fields[0] != null) {
            builder.setF01(fields[0]);
        }
        if (fields[1] != null) {
            builder.setF02(fields[1]);
        }
        if (fields[2] != null) {
            builder.setF03(fields[2]);
        }
        if (fields[3] != null) {
            builder.setF04(fields[3]);
        }
        if (fields[4] != null) {
            builder.setF05(fields[4]);
        }
        if (fields[5] != null) {
            builder.setF06(fields[5]);
        }
        if (fields[6] != null) {
            builder.setF07(fields[6]);
        }
        if (fields[7] != null) {
            builder.setF08(fields[7]);
        }
        if (fields[8] != null) {
            builder.setF09(fields[8]);
        }
        if (fields[9] != null) {
            builder.setF10(fields[9]);
        }
        if (fields[10] != null) {
            builder.setF11(fields[10]);
        }
        if (fields[11] != null) {
            builder.setF12(fields[11]);
        }
        if (fields[12] != null) {
            builder.setF13(fields[12]);
        }
        if (fields[13] != null) {
            builder.setF14(fields[13]);
        }
        if (fields[14] != null) {
            builder.setF15(fields[14]);
        }
        if (fields[15] != null) {
            builder.setF16(fields[15]);
        }
        if (fields[16] != null) {
            builder.setF17(fields[16]);
        }
        if (fields[17] != null) {
            builder.setF18(fields[17]);
        }
        if (fields[18] != null) {
            builder.setF19(fields[18]);
        }
        if (fields[19] != null) {
            builder.setF20(fields[19]);
        }
        if (fields[20] != null) {
            builder.setF21(fields[20]);
        }
        if (fields[21] != null) {
            builder.setF22(fields[21]);
        }
        if (fields[22] != null) {
            builder.setF23(fields[22]);
        }
        if (fields[23] != null) {
            builder.setF24(fields[23]);
        }
        if (fields[24] != null) {
            builder.setF25(fields[24]);
        }
        if (fields[25] != null) {
            builder.setF26(fields[25]);
        }
        if (fields[26] != null) {
            builder.setF27(fields[26]);
        }
        if (fields[27] != null) {
            builder.setF28(fields[27]);
        }
        if (fields[28] != null) {
            builder.setF29(fields[28]);
        }
        if (fields[29] != null) {
            builder.setF30(fields[29]);
        }
        if (fields[30] != null) {
            builder.setF31(fields[30]);
        }
        if (fields[31] != null) {
            builder.setF32(fields[31]);
        }
        return builder;
    }

    @Override
    long sum(HighTagsRef highTags) {
        long h = Checksum.SEED;
        h = Checksum.mixOption(h, highTags.f01());
        h = Checksum.mixOption(h, highTags.f02());
        h = Checksum.mixOption(h, highTags.f03());
        h = Checksum.mixOption(h, highTags.f04());
        h = Checksum.mixOption(h, highTags.f05());
        h = Checksum.mixOption(h, highTags.f06());
        h = Checksum.mixOption(h, highTags.f07());
        h = Checksum.mixOption(h, highTags.f08());
        h = Checksum.mixOption(h, highTags.f09());
        h = Checksum.mixOption(h, highTags.f10());
        h = Checksum.mixOption(h, highTags.f11());
        h = Checksum.mixOption(h, highTags.f12());
        h = Checksum.mixOption(h, highTags.f13());
        h = Checksum.mixOption(h, highTags.f14());
        h = Checksum.mixOption(h, highTags.f15());
        h = Checksum.mixOption(h, highTags.f16());
        h = Checksum.mixOption(h, highTags.f17());
        h = Checksum.mixOption(h, highTags.f18());
        h = Checksum.mixOption(h, highTags.f19());
        h = Checksum.mixOption(h, highTags.f20());
        h = Checksum.mixOption(h, highTags.f21());
        h = Checksum.mixOption(h, highTags.f22());
        h = Checksum.mixOption(h, highTags.f23());
        h = Checksum.mixOption(h, highTags.f24());
        h = Checksum.mixOption(h, highTags.f25());
        h = Checksum.mixOption(h, highTags.f26());
        h = Checksum.mixOption(h, highTags.f27());
        h = Checksum.mixOption(h, highTags.f28());
        h = Checksum.mixOption(h, highTags.f29());
        h = Checksum.mixOption(h, highTags.f30());
        h = Checksum.mixOption(h, highTags.f31());
        h = Checksum.mixOption(h, highTags.f32());
        return h;
    }

    @Override
    long one(HighTagsRef highTags) {
        return highTags.f20OrDefault();
    }

    /**
     * Creates the value of the data.
     *
     * @param data the data
     * @return the value
     */
    private static HighTags create(WideData data) {
        Integer[] fields = data.fields();
        HighTags value = new HighTags();
        if (fields[0] != null) {
            value.setF01(fields[0]);
        }
        if (fields[1] != null) {
            value.setF02(fields[1]);
        }
        if (fields[2] != null) {
            value.setF03(fields[2]);
        }
        if (fields[3] != null) {
            value.setF04(fields[3]);
        }
        if (fields[4] != null) {
            value.setF05(fields[4]);
        }
        if (fields[5] != null) {
            value.setF06(fields[5]);
        }
        if (fields[6] != null) {
            value.setF07(fields[6]);
        }
        if (fields[7] != null) {
            value.setF08(fields[7]);
        }
        if (fields[8] != null) {
            value.setF09(fields[8]);
        }
        if (fields[9] != null) {
            value.setF10(fields[9]);
        }
        if (fields[10] != null) {
            value.setF11(fields[10]);
        }
        if (fields[11] != null) {
            value.setF12(fields[11]);
        }
        if (fields[12] != null) {
            value.setF13(fields[12]);
        }
        if (fields[13] != null) {
            value.setF14(fields[13]);
        }
        if (fields[14] != null) {
            value.setF15(fields[14]);
        }
        if (fields[15] != null) {
            value.setF16(fields[15]);
        }
        if (fields[16] != null) {
            value.setF17(fields[16]);
        }
        if (fields[17] != null) {
            value.setF18(fields[17]);
        }
        if (fields[18] != null) {
            value.setF19(fields[18]);
        }
        if (fields[19] != null) {
            value.setF20(fields[19]);
        }
        if (fields[20] != null) {
            value.setF21(fields[20]);
        }
        if (fields[21] != null) {
            value.setF22(fields[21]);
        }
        if (fields[22] != null) {
            value.setF23(fields[22]);
        }
        if (fields[23] != null) {
            value.setF24(fields[23]);
        }
        if (fields[24] != null) {
            value.setF25(fields[24]);
        }
        if (fields[25] != null) {
            value.setF26(fields[25]);
        }
        if (fields[26] != null) {
            value.setF27(fields[26]);
        }
        if (fields[27] != null) {
            value.setF28(fields[27]);
        }
        if (fields[28] != null) {
            value.setF29(fields[28]);
        }
        if (fields[29] != null) {
            value.setF30(fields[29]);
        }
        if (fields[30] != null) {
            value.setF31(fields[30]);
        }
        if (fields[31] != null) {
            value.setF32(fields[31]);
        }
        return value;
    }
}

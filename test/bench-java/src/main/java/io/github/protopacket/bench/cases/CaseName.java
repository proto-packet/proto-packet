package io.github.protopacket.bench.cases;

import io.github.protopacket.bench.model.LogData;
import io.github.protopacket.bench.model.MeshData;
import io.github.protopacket.bench.model.OrderData;
import io.github.protopacket.bench.model.SmallData;
import io.github.protopacket.bench.model.WideData;

import java.util.function.Supplier;

/**
 * The name of each case, which is a dataset in a flavour.
 *
 * <p>A case is created when it is run, since the data of every case is a lot to make at once.
 */
public enum CaseName {
    /** The small dataset, as a message. */
    SMALL_MESSAGE(() -> new SmallMessage(SmallData.create())),

    /** The small dataset, as a struct. */
    SMALL_STRUCT(() -> new SmallStruct(SmallData.create())),

    /** A log of 1 entry, as messages. */
    LOG_1_MESSAGE(() -> new LogMessage(LogData.create(1))),

    /** A log of 1 entry, as structs. */
    LOG_1_STRUCT(() -> new LogStruct(LogData.create(1))),

    /** A log of 100 entries, as messages. */
    LOG_100_MESSAGE(() -> new LogMessage(LogData.create(100))),

    /** A log of 100 entries, as structs. */
    LOG_100_STRUCT(() -> new LogStruct(LogData.create(100))),

    /** A log of 10,000 entries, as messages. */
    LOG_10000_MESSAGE(() -> new LogMessage(LogData.create(10_000))),

    /** A log of 10,000 entries, as structs. */
    LOG_10000_STRUCT(() -> new LogStruct(LogData.create(10_000))),

    /** A mesh of 100 triangles, as a message of structs. */
    MESH_100_MESSAGE(() -> new MeshMessage(MeshData.create(100))),

    /** A mesh of 100 triangles, as structs. */
    MESH_100_STRUCT(() -> new MeshStruct(MeshData.create(100))),

    /** A mesh of 10,000 triangles, as a message of structs. */
    MESH_10000_MESSAGE(() -> new MeshMessage(MeshData.create(10_000))),

    /** A mesh of 10,000 triangles, as structs. */
    MESH_10000_STRUCT(() -> new MeshStruct(MeshData.create(10_000))),

    /** A mesh of 100,000 triangles, as a message of structs. */
    MESH_100000_MESSAGE(() -> new MeshMessage(MeshData.create(100_000))),

    /** A mesh of 100,000 triangles, as structs. */
    MESH_100000_STRUCT(() -> new MeshStruct(MeshData.create(100_000))),

    /** An order of 1 line item, as messages. */
    ORDER_1_MESSAGE(() -> new OrderMessage(OrderData.create(1))),

    /** An order of 1 line item, as structs. */
    ORDER_1_STRUCT(() -> new OrderStruct(OrderData.create(1))),

    /** An order of 20 line items, as messages. */
    ORDER_20_MESSAGE(() -> new OrderMessage(OrderData.create(20))),

    /** An order of 20 line items, as structs. */
    ORDER_20_STRUCT(() -> new OrderStruct(OrderData.create(20))),

    /** An order of 1,000 line items, as messages. */
    ORDER_1000_MESSAGE(() -> new OrderMessage(OrderData.create(1_000))),

    /** An order of 1,000 line items, as structs. */
    ORDER_1000_STRUCT(() -> new OrderStruct(OrderData.create(1_000))),

    /** A record with 2 of its 32 fields, as a message. */
    WIDE_2_MESSAGE(() -> new WideMessage(WideData.create(2))),

    /** A record with 2 of its 32 fields, as a struct. */
    WIDE_2_STRUCT(() -> new WideStruct(WideData.create(2))),

    /** A record with 8 of its 32 fields, as a message. */
    WIDE_8_MESSAGE(() -> new WideMessage(WideData.create(8))),

    /** A record with 8 of its 32 fields, as a struct. */
    WIDE_8_STRUCT(() -> new WideStruct(WideData.create(8))),

    /** A record with all of its 32 fields, as a message. */
    WIDE_32_MESSAGE(() -> new WideMessage(WideData.create(32))),

    /** A record with all of its 32 fields, as a struct. */
    WIDE_32_STRUCT(() -> new WideStruct(WideData.create(32))),

    /** A message with 2 of its 32 fields, whose tag numbers are above 100. */
    HIGH_2_MESSAGE(() -> new HighTagsMessage(WideData.create(2))),

    /** A message with 8 of its 32 fields, whose tag numbers are above 100. */
    HIGH_8_MESSAGE(() -> new HighTagsMessage(WideData.create(8))),

    /** A message with all of its 32 fields, whose tag numbers are above 100. */
    HIGH_32_MESSAGE(() -> new HighTagsMessage(WideData.create(32)));

    /** The function that creates the case. */
    private final Supplier<Case<?, ?, ?>> supplier;

    /**
     * Creates the name.
     *
     * @param supplier the function that creates the case
     */
    CaseName(Supplier<Case<?, ?, ?>> supplier) {
        this.supplier = supplier;
    }

    /**
     * Creates the case and checks it.
     *
     * @return the case
     */
    public Case<?, ?, ?> create() {
        Case<?, ?, ?> created = this.supplier.get();
        created.check();
        return created;
    }
}

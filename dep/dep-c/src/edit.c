#include "pp_internal.h"

#include <stdlib.h>

/* Fields */

/** A list, an array, a set or a map field of a struct or a message in a buf, to change. */
typedef struct pp_edited {
    /** The type of the value of the field. */
    const pp_type *type;

    /** Whether the field is present. */
    bool present;

    /** The encoded value of the field, which has no bytes when it is absent. */
    pp_bytes bytes;
} pp_edited;

/**
 * Finds the `field` of the `type` in the `buf`, and sets the `edited` to it.
 *
 * The `field` is the index of a field of a struct, or the tag of a field of a message.
 */
static pp_error pp_edit_find(
    const pp_type *type,
    const void *buf,
    size_t field,
    pp_edited *edited
) {
    pp_bytes empty = {NULL, 0};
    edited->bytes = empty;
    edited->present = false;
    pp_buf_layout layout;
    memcpy(&layout, buf, sizeof layout);
    if (type->kind == PP_KIND_MESSAGE) {
        const pp_message_field *known = NULL;
        if (field <= UINT16_MAX) {
            known = pp_message_field_of(PP_INFO(pp_message_info, type), (uint16_t)field);
        }
        if (known == NULL) {
            return PP_ERROR_INVALID_MESSAGE;
        }
        edited->type = PP_INFO(pp_option_info, known->type)->base;
        edited->present = pp_ref_message_find(layout.data, layout.len, known->tag, &edited->bytes);
        return PP_OK;
    }
    if (type->kind != PP_KIND_STRUCT || field >= PP_INFO(pp_struct_info, type)->count) {
        return PP_ERROR_NULL;
    }
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    if (layout.len < info->header_size) {
        return PP_ERROR_NULL;
    }
    edited->type = pp_field_base(&info->fields[field]);
    if (layout.data != NULL) {
        pp_bytes encoded = {layout.data, layout.len};
        edited->present = pp_struct_slice(info, encoded, &info->fields[field], &edited->bytes);
    }
    return PP_OK;
}

/* Items */

/** The size of the count that a list of items with ends starts with. */
#define PP_COUNT_SIZE 4

/**
 * The encoded elements of a list, an array or a set, or the encoded keys or values of a map.
 *
 * - The items of a list, a set or keys have their count before them, or a 1 bit after bits.
 * - The items of an array or values have neither.
 */
typedef struct pp_items {
    const pp_type *element;
    pp_bytes bytes;
    size_t count;
    bool is_list;
} pp_items;

/** A change at an index of the items, which removes the item there, adds one there, or both. */
typedef struct pp_change {
    size_t index;
    bool removes;
    bool adds;
    pp_bytes added;
} pp_change;

/** Gets the number of the `items` after the `change`. */
static size_t pp_changed_count(const pp_items *items, const pp_change *change) {
    return items->count + (change->adds ? 1 : 0) - (change->removes ? 1 : 0);
}

/** Gets the bytes of the item at the `index`, which is less than the count. */
static pp_bytes pp_item_at(const pp_items *items, size_t index) {
    return pp_element_slice(items->element, items->bytes, items->count, items->is_list, index);
}

/** Gets where the item at the `index` ends in the bytes of items with ends. */
static size_t pp_item_end(const pp_items *items, size_t index) {
    if (index + 1 == items->count) {
        return items->bytes.len;
    }
    size_t ends = items->is_list ? PP_COUNT_SIZE : 0;
    return ends + pp_read_u32(items->bytes.data + ends + PP_END_SIZE * index);
}

/** Gets the length of the count and the ends before the `count` of the `items`. */
static size_t pp_head_len(const pp_items *items, size_t count) {
    size_t fixed_size = items->element->fixed_size;
    bool has_ends = fixed_size == PP_VARIABLE_SIZE || (fixed_size == 0 && items->is_list);
    if (!has_ends || count == 0) {
        return 0;
    }
    return (items->is_list ? PP_COUNT_SIZE : 0) + PP_END_SIZE * (count - 1);
}

/** Gets the length of the `items` after the `change`. */
static uint64_t pp_changed_len(const pp_items *items, const pp_change *change) {
    size_t count = pp_changed_count(items, change);
    if (count == 0) {
        return 0;
    }
    if (items->element->kind == PP_KIND_BOOL) {
        return (count + (items->is_list ? 1 : 0) + 7) / 8;
    }
    uint64_t len = items->bytes.len;
    len -= pp_head_len(items, items->count);
    len += pp_head_len(items, count);
    if (change->removes) {
        len -= pp_item_at(items, change->index).len;
    }
    if (change->adds) {
        len += change->added.len;
    }
    return len;
}

/** Gets the bit at the `index` of the `items` after the `change`, or the 1 bit after the last. */
static bool pp_changed_bit(const pp_items *items, const pp_change *change, size_t index) {
    if (index == pp_changed_count(items, change)) {
        return true;
    }
    if (change->adds && index == change->index) {
        return change->added.data[0] == 1;
    }
    size_t old = index;
    if (index >= change->index) {
        old += change->removes ? 1 : 0;
        old -= change->adds ? 1 : 0;
    }
    return pp_bit(items->bytes.data, old / 8, (uint8_t)(old % 8));
}

/** Writes the bits of the `items` after the `change` to the `out`. */
static void pp_write_bits(const pp_items *items, const pp_change *change, uint8_t *out) {
    size_t len = pp_changed_count(items, change) + (items->is_list ? 1 : 0);
    for (size_t start = 0; start < len; start += 8) {
        unsigned byte = 0;
        for (size_t bit = 0; bit < 8 && start + bit < len; bit++) {
            byte |= (pp_changed_bit(items, change, start + bit) ? 1U : 0U) << bit;
        }
        out[start / 8] = (uint8_t)byte;
    }
}

/** Writes the `items` after the `change` to the `out`, which has room for them. */
static void pp_write_items(const pp_items *items, const pp_change *change, uint8_t *out) {
    size_t count = pp_changed_count(items, change);
    if (count == 0) {
        return;
    }
    if (items->element->kind == PP_KIND_BOOL) {
        pp_write_bits(items, change, out);
        return;
    }

    // the old bytes are kept before the start of the change, and after its end
    pp_bytes old = items->bytes;
    size_t old_head = pp_head_len(items, items->count);
    size_t start = old.len;
    size_t end = old.len;
    if (change->index < items->count) {
        pp_bytes item = pp_item_at(items, change->index);
        start = (size_t)(item.data - old.data);
        end = start + (change->removes ? item.len : 0);
    }
    size_t head = pp_head_len(items, count);
    size_t added = head + (start - old_head);
    size_t rest = added + (change->adds ? change->added.len : 0);
    if (start > old_head) {
        memcpy(out + head, old.data + old_head, start - old_head);
    }
    if (rest > added) {
        memcpy(out + added, change->added.data, rest - added);
    }
    if (old.len > end) {
        memcpy(out + rest, old.data + end, old.len - end);
    }
    if (head == 0) {
        return;
    }

    // each end moves with its item
    uint8_t *ends = out;
    if (items->is_list) {
        pp_put_u32(out, (uint32_t)count);
        ends += PP_COUNT_SIZE;
    }
    size_t at = 0;
    for (size_t i = 0; i < change->index; i++) {
        pp_put_end(ends, at++, count, out + head + (pp_item_end(items, i) - old_head));
    }
    if (change->adds) {
        pp_put_end(ends, at++, count, out + rest);
    }
    for (size_t i = change->index + (change->removes ? 1 : 0); i < items->count; i++) {
        pp_put_end(ends, at++, count, out + rest + (pp_item_end(items, i) - end));
    }
}

/* Changes */

/**
 * Sets the item of the `items` in the `buf` to the one the `change` adds, in place.
 *
 * Gets `false` and changes nothing when their sizes are different.
 */
static bool pp_set_in_place(const void *buf, const pp_items *items, const pp_change *change) {
    pp_buf_layout layout;
    memcpy(&layout, buf, sizeof layout);
    uint8_t *data = layout.data + (items->bytes.data - layout.data);
    if (items->element->kind == PP_KIND_BOOL) {
        bool bit = change->added.data[0] == 1;
        pp_set_bit(data, change->index / 8, (uint8_t)(change->index % 8), bit);
        return true;
    }
    pp_bytes item = pp_item_at(items, change->index);
    if (item.len != change->added.len) {
        return false;
    }
    if (item.len > 0) {
        memcpy(data + (item.data - items->bytes.data), change->added.data, item.len);
    }
    return true;
}

/** Sets the `field` of the `type` in the `buf` to its `items` after the `change`. */
static pp_error pp_change_items(
    const pp_type *type,
    void *buf,
    size_t field,
    const pp_items *items,
    const pp_change *change
) {
    uint64_t len = pp_changed_len(items, change);
    if (len > UINT32_MAX) {
        return PP_ERROR_TOO_LARGE;
    }
    pp_bytes value = {NULL, 0};
    uint8_t *data = NULL;
    if (len > 0) {
        data = malloc((size_t)len);
        if (data == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        pp_write_items(items, change, data);
        value.data = data;
        value.len = (size_t)len;
    }
    pp_error error = pp_buf_set_encoded(type, buf, field, value);
    free(data);
    return error;
}

/**
 * Sets the map `field` of the `type` in the `buf` to its keys and values after a change of each.
 *
 * - The `items` and the `changes` are the ones of the keys, and then the ones of the values.
 * - A map is the end of its keys, its keys and its values, or no bytes when it is empty.
 */
static pp_error pp_change_map(
    const pp_type *type,
    void *buf,
    size_t field,
    const pp_items items[2],
    const pp_change changes[2]
) {
    pp_bytes value = {NULL, 0};
    if (pp_changed_count(&items[0], &changes[0]) == 0) {
        return pp_buf_set_encoded(type, buf, field, value);
    }
    uint64_t keys_end = PP_END_SIZE + pp_changed_len(&items[0], &changes[0]);
    uint64_t len = keys_end + pp_changed_len(&items[1], &changes[1]);
    if (len > UINT32_MAX) {
        return PP_ERROR_TOO_LARGE;
    }
    uint8_t *data = malloc((size_t)len);
    if (data == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    size_t end = (size_t)keys_end;
    pp_put_u32(data, (uint32_t)end);
    pp_write_items(&items[0], &changes[0], data + PP_END_SIZE);
    pp_write_items(&items[1], &changes[1], data + end);
    value.data = data;
    value.len = (size_t)len;
    pp_error error = pp_buf_set_encoded(type, buf, field, value);
    free(data);
    return error;
}

/* Elements */

/** Gets the items of the `edited` list, array or set. */
static pp_items pp_elements_of(const pp_edited *edited) {
    const pp_type *type = edited->type;
    bool is_list = type->kind != PP_KIND_ARRAY;
    const pp_type *element =
        is_list ? PP_INFO(pp_list_info, type)->element : PP_INFO(pp_array_info, type)->element;
    size_t count = pp_ref_len(type, edited->bytes.data, edited->bytes.len);
    pp_items items = {element, edited->bytes, count, is_list};
    return items;
}

pp_error pp_buf_set_element(
    const pp_type *type,
    void *buf,
    size_t field,
    size_t index,
    const void *value
) {
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    if (type->kind == PP_KIND_STRUCT && field < info->count &&
        info->fields[field].layout != PP_FIELD_TAIL) {
        pp_mut_layout mut;
        memcpy(&mut, buf, sizeof mut);
        return pp_mut_set_element(type, mut.data, mut.len, field, index, value);
    }
    pp_edited edited;
    pp_error error = pp_edit_find(type, buf, field, &edited);
    if (error != PP_OK) {
        return error;
    }
    pp_kind kind = edited.type->kind;
    if ((kind != PP_KIND_ARRAY && kind != PP_KIND_LIST) || value == NULL) {
        return PP_ERROR_NULL;
    }
    pp_items items = pp_elements_of(&edited);
    if (!edited.present || index >= items.count) {
        return PP_ERROR_INDEX_OUT_OF_RANGE;
    }
    pp_encoded_value encoded;
    error = pp_encode_field_value(items.element, value, &encoded);
    if (error == PP_OK) {
        pp_change change = {index, true, true, {encoded.data, encoded.len}};
        if (!pp_set_in_place(buf, &items, &change)) {
            error = pp_change_items(type, buf, field, &items, &change);
        }
    }
    pp_encoded_value_free(&encoded);
    return error;
}

pp_error pp_buf_add_element(
    const pp_type *type,
    void *buf,
    size_t field,
    const void *value,
    bool *added
) {
    if (added != NULL) {
        *added = false;
    }
    pp_edited edited;
    pp_error error = pp_edit_find(type, buf, field, &edited);
    if (error != PP_OK) {
        return error;
    }
    if (edited.type->kind != PP_KIND_SET || value == NULL) {
        return PP_ERROR_NULL;
    }
    pp_items items = pp_elements_of(&edited);
    pp_encoded_value encoded;
    error = pp_encode_field_value(items.element, value, &encoded);
    if (error == PP_OK) {
        pp_change change = {0, false, true, {encoded.data, encoded.len}};
        bool found =
            pp_search_slices(items.element, items.bytes, items.count, change.added, &change.index);
        if (!found) {
            error = pp_change_items(type, buf, field, &items, &change);
            if (added != NULL) {
                *added = error == PP_OK;
            }
        }
    }
    pp_encoded_value_free(&encoded);
    return error;
}

/**
 * Finds the C `key` of the `keys`, or of the elements of a set, to remove it with the `change`.
 *
 * - Sets whether it is `found`.
 * - A key that can't be encoded isn't found.
 */
static pp_error pp_find_removed(
    const pp_items *keys,
    const void *key,
    pp_change *change,
    bool *found
) {
    *found = false;
    pp_encoded_value encoded;
    pp_error error = pp_encode_field_value(keys->element, key, &encoded);
    if (error == PP_OK) {
        pp_bytes bytes = {encoded.data, encoded.len};
        *found = pp_search_slices(keys->element, keys->bytes, keys->count, bytes, &change->index);
    }
    pp_encoded_value_free(&encoded);
    return error == PP_ERROR_OUT_OF_MEMORY ? error : PP_OK;
}

pp_error pp_buf_remove_element(
    const pp_type *type,
    void *buf,
    size_t field,
    const void *value,
    bool *removed
) {
    if (removed != NULL) {
        *removed = false;
    }
    pp_edited edited;
    pp_error error = pp_edit_find(type, buf, field, &edited);
    if (error != PP_OK) {
        return error;
    }
    if (edited.type->kind != PP_KIND_SET || value == NULL) {
        return PP_ERROR_NULL;
    }
    pp_items items = pp_elements_of(&edited);
    pp_change change = {0, true, false, {NULL, 0}};
    bool found;
    error = pp_find_removed(&items, value, &change, &found);
    if (error == PP_OK && found) {
        error = pp_change_items(type, buf, field, &items, &change);
        if (removed != NULL) {
            *removed = error == PP_OK;
        }
    }
    return error;
}

/* Entries */

/**
 * Finds the map `field` of the `type` in the `buf`, and sets the `items` to its keys and values.
 */
static pp_error pp_entries_of(
    const pp_type *type,
    const void *buf,
    size_t field,
    pp_items items[2]
) {
    pp_edited edited;
    pp_error error = pp_edit_find(type, buf, field, &edited);
    if (error != PP_OK) {
        return error;
    }
    if (edited.type->kind != PP_KIND_MAP) {
        return PP_ERROR_NULL;
    }
    const pp_map_info *info = PP_INFO(pp_map_info, edited.type);
    size_t count = pp_ref_len(edited.type, edited.bytes.data, edited.bytes.len);
    pp_bytes values;
    pp_bytes keys = pp_map_keys(edited.bytes, &values);
    items[0] = (pp_items){info->key, keys, count, true};
    items[1] = (pp_items){info->value, values, count, false};
    return PP_OK;
}

pp_error pp_buf_set_entry(
    const pp_type *type,
    void *buf,
    size_t field,
    const void *key,
    const void *value
) {
    pp_items items[2];
    pp_error error = pp_entries_of(type, buf, field, items);
    if (error != PP_OK || key == NULL || value == NULL) {
        return error != PP_OK ? error : PP_ERROR_NULL;
    }
    pp_encoded_value encoded_key;
    pp_encoded_value encoded_value;
    error = pp_encode_field_value(items[0].element, key, &encoded_key);
    if (error != PP_OK) {
        pp_encoded_value_free(&encoded_key);
        return error;
    }
    error = pp_encode_field_value(items[1].element, value, &encoded_value);
    if (error == PP_OK) {
        pp_bytes added = {encoded_key.data, encoded_key.len};
        size_t index;
        bool found =
            pp_search_slices(items[0].element, items[0].bytes, items[0].count, added, &index);
        pp_change changes[2] = {
            {index, found, true, added},
            {index, found, true, {encoded_value.data, encoded_value.len}},
        };
        if (!found || !pp_set_in_place(buf, &items[1], &changes[1])) {
            error = pp_change_map(type, buf, field, items, changes);
        }
    }
    pp_encoded_value_free(&encoded_value);
    pp_encoded_value_free(&encoded_key);
    return error;
}

pp_error pp_buf_remove_entry(
    const pp_type *type,
    void *buf,
    size_t field,
    const void *key,
    bool *removed
) {
    if (removed != NULL) {
        *removed = false;
    }
    pp_items items[2];
    pp_error error = pp_entries_of(type, buf, field, items);
    if (error != PP_OK || key == NULL) {
        return error != PP_OK ? error : PP_ERROR_NULL;
    }
    pp_change change = {0, true, false, {NULL, 0}};
    bool found;
    error = pp_find_removed(&items[0], key, &change, &found);
    if (error == PP_OK && found) {
        pp_change changes[2] = {change, change};
        error = pp_change_map(type, buf, field, items, changes);
        if (removed != NULL) {
            *removed = error == PP_OK;
        }
    }
    return error;
}

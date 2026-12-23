#include "pp_internal.h"

/* Fields */

/**
 * A list, an array, a set or a map field of a struct or a message in a buf, to change.
 *
 * The field is changed as its C value, which is then encoded in its place.
 */
typedef struct pp_edited {
    /** The type of the value of the field. */
    const pp_type *type;

    /** Whether the field is present. */
    bool present;

    /** The encoded value of the field, when it is present. */
    pp_bytes bytes;

    /** The C value of the field, which is empty when it is absent. */
    void *value;

    /** The memory of the C value. */
    pp_arena arena;
} pp_edited;

/**
 * Finds the `field` of the `type` in the `buf`, and sets the `edited` to it.
 *
 * - The `field` is the index of a field of a struct, or the tag of a field of a message.
 * - The arena of the `edited` is empty until its C value is decoded.
 */
static pp_error pp_edit_find(
    const pp_type *type,
    const void *buf,
    size_t field,
    pp_edited *edited
) {
    pp_arena_init(&edited->arena);
    edited->value = NULL;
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

/** Decodes the C value of the `edited` field, which is empty when it is absent. */
static pp_error pp_edit_decode(pp_edited *edited) {
    const pp_type *type = edited->type;
    edited->value = pp_arena_zeros(&edited->arena, type->size, type->align);
    if (edited->value == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    if (!edited->present) {
        return PP_OK;
    }
    pp_bytes bytes = edited->bytes;
    return pp_decode_value(
        type,
        bytes.data,
        bytes.len,
        &edited->arena,
        PP_FIELD_LEVELS,
        edited->value
    );
}

/** Sets the `field` of the `type` in the `buf` to the changed C value of the `edited` field. */
static pp_error pp_edit_set(const pp_type *type, void *buf, size_t field, const pp_edited *edited) {
    if (type->kind == PP_KIND_MESSAGE) {
        return pp_buf_set_message_field(type, buf, (uint16_t)field, edited->value);
    }
    return pp_buf_set_struct_field(type, buf, field, edited->value);
}

/* Sorted Lists */

/**
 * Finds the C `key` in the `count` increasing values at the `data`, `stride` bytes apart.
 *
 * Sets whether it is `found`, and the `index` of it or of where it would go.
 */
static pp_error pp_search(
    const pp_type *type,
    const uint8_t *data,
    size_t stride,
    size_t count,
    const void *key,
    bool *found,
    size_t *index
) {
    size_t low = 0;
    size_t high = count;
    *found = false;
    while (low < high && !*found) {
        size_t middle = low + (high - low) / 2;
        int order = 0;
        pp_error error =
            pp_compare_values(type, data + middle * stride, key, PP_FIELD_LEVELS, &order);
        if (error != PP_OK) {
            return error;
        }
        *found = order == 0;
        if (order == 0) {
            low = middle;
        } else if (order < 0) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    *index = low;
    return PP_OK;
}

/**
 * Decodes the `edited` field, and finds the C `key` of the `key_type` in its sorted list.
 *
 * The values of the list are `stride` bytes apart, and each starts with its key.
 */
static pp_error pp_edit_search(
    pp_edited *edited,
    const pp_type *key_type,
    size_t stride,
    const void *key,
    bool *found,
    size_t *index
) {
    *found = false;
    *index = 0;
    pp_error error = pp_edit_decode(edited);
    if (error != PP_OK) {
        return error;
    }
    pp_list_layout list = pp_list_of(edited->value);
    return pp_search(key_type, list.data, stride, list.len, key, found, index);
}

/**
 * Copies the `list` to the `arena`, with the `inserted` value of the `stride` bytes at the `index`.
 *
 * With no `inserted` value, the value at the `index` is left out instead.
 */
static pp_error pp_splice(
    pp_arena *arena,
    pp_list_layout *list,
    size_t stride,
    size_t align,
    size_t index,
    const void *inserted
) {
    size_t skip = inserted == NULL ? 1 : 0;
    size_t len = list->len + 1 - 2 * skip;
    if (len == 0) {
        list->data = NULL;
        list->len = 0;
        return PP_OK;
    }
    if (len > SIZE_MAX / stride) {
        return PP_ERROR_TOO_LARGE;
    }
    uint8_t *data = pp_arena_alloc(arena, len * stride, align);
    if (data == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    const uint8_t *old = list->data;
    if (index > 0) {
        memcpy(data, old, index * stride);
    }
    if (inserted != NULL) {
        memcpy(data + index * stride, inserted, stride);
    }
    size_t rest = list->len - index - skip;
    if (rest > 0) {
        memcpy(data + (index + 1 - skip) * stride, old + (index + skip) * stride, rest * stride);
    }
    list->data = data;
    list->len = len;
    return PP_OK;
}

/**
 * Inserts the `inserted` value at the `index` of the list of the decoded `edited` field, or
 * removes the value there with none, and sets the `field` of the `type` in the `buf` to it.
 */
static pp_error pp_edit_splice(
    const pp_type *type,
    void *buf,
    size_t field,
    pp_edited *edited,
    size_t stride,
    size_t align,
    size_t index,
    const void *inserted
) {
    pp_list_layout list = pp_list_of(edited->value);
    pp_error error = pp_splice(&edited->arena, &list, stride, align, index, inserted);
    if (error != PP_OK) {
        return error;
    }
    memcpy(edited->value, &list, sizeof list);
    return pp_edit_set(type, buf, field, edited);
}

/* Elements */

/** Gets the elements of the C value of the array or the list `type`, and the `element` type. */
static uint8_t *pp_elements_of(const pp_type *type, void *value, const pp_type **element) {
    if (type->kind == PP_KIND_ARRAY) {
        *element = PP_INFO(pp_array_info, type)->element;
        return value;
    }
    *element = PP_INFO(pp_list_info, type)->element;
    return pp_list_of(value).data;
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
    pp_bytes bytes = edited.bytes;
    if (!edited.present || index >= pp_ref_len(edited.type, bytes.data, bytes.len)) {
        return PP_ERROR_INDEX_OUT_OF_RANGE;
    }
    error = pp_edit_decode(&edited);
    if (error == PP_OK) {
        const pp_type *element;
        uint8_t *elements = pp_elements_of(edited.type, edited.value, &element);
        memcpy(elements + index * element->size, value, element->size);
        error = pp_edit_set(type, buf, field, &edited);
    }
    pp_arena_free(&edited.arena);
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
    const pp_type *element = PP_INFO(pp_list_info, edited.type)->element;
    size_t len;
    error = pp_value_len(element, value, PP_FIELD_LEVELS, &len);
    if (error != PP_OK) {
        return error;
    }
    bool found;
    size_t index;
    error = pp_edit_search(&edited, element, element->size, value, &found, &index);
    if (error == PP_OK && !found) {
        error =
            pp_edit_splice(type, buf, field, &edited, element->size, element->align, index, value);
        if (added != NULL) {
            *added = error == PP_OK;
        }
    }
    pp_arena_free(&edited.arena);
    return error;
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
    const pp_type *element = PP_INFO(pp_list_info, edited.type)->element;
    size_t len;
    if (!edited.present || pp_value_len(element, value, PP_FIELD_LEVELS, &len) != PP_OK) {
        return PP_OK;
    }
    bool found;
    size_t index;
    error = pp_edit_search(&edited, element, element->size, value, &found, &index);
    if (error == PP_OK && found) {
        error =
            pp_edit_splice(type, buf, field, &edited, element->size, element->align, index, NULL);
        if (removed != NULL) {
            *removed = error == PP_OK;
        }
    }
    pp_arena_free(&edited.arena);
    return error;
}

/* Entries */

/** Finds the map `field` of the `type` in the `buf`, and gets the info of the map or `NULL`. */
static const pp_map_info *pp_edit_find_map(
    const pp_type *type,
    const void *buf,
    size_t field,
    pp_edited *edited,
    pp_error *error
) {
    *error = pp_edit_find(type, buf, field, edited);
    if (*error != PP_OK) {
        return NULL;
    }
    if (edited->type->kind != PP_KIND_MAP) {
        *error = PP_ERROR_NULL;
        return NULL;
    }
    return PP_INFO(pp_map_info, edited->type);
}

pp_error pp_buf_set_entry(
    const pp_type *type,
    void *buf,
    size_t field,
    const void *key,
    const void *value
) {
    pp_edited edited;
    pp_error error;
    const pp_map_info *info = pp_edit_find_map(type, buf, field, &edited, &error);
    if (info == NULL || key == NULL || value == NULL) {
        return info == NULL ? error : PP_ERROR_NULL;
    }
    size_t len;
    error = pp_value_len(info->key, key, PP_FIELD_LEVELS, &len);
    if (error == PP_OK) {
        error = pp_value_len(info->value, value, PP_FIELD_LEVELS, &len);
    }
    if (error != PP_OK) {
        return error;
    }
    bool found;
    size_t index;
    error = pp_edit_search(&edited, info->key, info->entry_size, key, &found, &index);
    if (error == PP_OK && found) {
        uint8_t *entry = (uint8_t *)pp_list_of(edited.value).data + index * info->entry_size;
        memcpy(entry + info->value_offset, value, info->value->size);
        error = pp_edit_set(type, buf, field, &edited);
    } else if (error == PP_OK) {
        uint8_t *entry = pp_arena_zeros(&edited.arena, info->entry_size, info->entry_align);
        if (entry == NULL) {
            error = PP_ERROR_OUT_OF_MEMORY;
        } else {
            memcpy(entry, key, info->key->size);
            memcpy(entry + info->value_offset, value, info->value->size);
            error = pp_edit_splice(
                type,
                buf,
                field,
                &edited,
                info->entry_size,
                info->entry_align,
                index,
                entry
            );
        }
    }
    pp_arena_free(&edited.arena);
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
    pp_edited edited;
    pp_error error;
    const pp_map_info *info = pp_edit_find_map(type, buf, field, &edited, &error);
    if (info == NULL || key == NULL) {
        return info == NULL ? error : PP_ERROR_NULL;
    }
    size_t len;
    if (!edited.present || pp_value_len(info->key, key, PP_FIELD_LEVELS, &len) != PP_OK) {
        return PP_OK;
    }
    bool found;
    size_t index;
    error = pp_edit_search(&edited, info->key, info->entry_size, key, &found, &index);
    if (error == PP_OK && found) {
        error = pp_edit_splice(
            type,
            buf,
            field,
            &edited,
            info->entry_size,
            info->entry_align,
            index,
            NULL
        );
        if (removed != NULL) {
            *removed = error == PP_OK;
        }
    }
    pp_arena_free(&edited.arena);
    return error;
}

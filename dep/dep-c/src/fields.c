#include "pp_internal.h"

/** Gets the unknown fields of the message `value` of the `type`. */
static pp_unknown_fields pp_unknown_fields_of(const pp_type *type, const void *value) {
    pp_unknown_fields fields;
    size_t offset = PP_INFO(pp_message_info, type)->unknown_offset;
    memcpy(&fields, (const uint8_t *)value + offset, sizeof fields);
    return fields;
}

/** Sets the unknown fields of the message `value` of the `type` to the `fields`. */
static void pp_set_unknown_fields(const pp_type *type, void *value, pp_unknown_fields fields) {
    size_t offset = PP_INFO(pp_message_info, type)->unknown_offset;
    memcpy((uint8_t *)value + offset, &fields, sizeof fields);
}

/** Finds the field with the `tag` in the `fields`, or `NULL`. */
static pp_unknown_field *pp_find_unknown_field(pp_unknown_fields fields, uint16_t tag) {
    size_t low = 0;
    size_t high = fields.data == NULL ? 0 : fields.len;
    while (low < high) {
        size_t middle = low + (high - low) / 2;
        uint16_t found = fields.data[middle].tag;
        if (found == tag) {
            return &fields.data[middle];
        }
        if (found < tag) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return NULL;
}

const void *pp_get_field(const pp_type *type, const void *value, uint16_t tag) {
    if (type->kind != PP_KIND_MESSAGE) {
        return NULL;
    }
    const pp_message_field *field = pp_message_field_of(PP_INFO(pp_message_info, type), tag);
    if (field == NULL) {
        return NULL;
    }
    const void *base;
    return pp_option_get(field->type, (const uint8_t *)value + field->offset, &base) ? base : NULL;
}

const pp_unknown_field *pp_get_unknown_field(const pp_type *type, const void *value, uint16_t tag) {
    if (type->kind != PP_KIND_MESSAGE) {
        return NULL;
    }
    return pp_find_unknown_field(pp_unknown_fields_of(type, value), tag);
}

bool pp_remove_field(const pp_type *type, void *value, uint16_t tag) {
    if (type->kind != PP_KIND_MESSAGE) {
        return false;
    }
    const pp_message_field *known = pp_message_field_of(PP_INFO(pp_message_info, type), tag);
    if (known != NULL) {
        uint8_t *option = (uint8_t *)value + known->offset;
        const void *base;
        bool is_present = pp_option_get(known->type, option, &base);
        memset(option, 0, known->type->size);
        return is_present;
    }
    pp_unknown_fields fields = pp_unknown_fields_of(type, value);
    pp_unknown_field *unknown = pp_find_unknown_field(fields, tag);
    if (unknown == NULL) {
        return false;
    }
    size_t index = (size_t)(unknown - fields.data);
    fields.len--;
    memmove(unknown, unknown + 1, (fields.len - index) * sizeof *unknown);
    pp_set_unknown_fields(type, value, fields);
    return true;
}

void pp_remove_unknown_fields(const pp_type *type, void *value) {
    if (type->kind == PP_KIND_MESSAGE) {
        pp_unknown_fields none = {NULL, 0};
        pp_set_unknown_fields(type, value, none);
    }
}

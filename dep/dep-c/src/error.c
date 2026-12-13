#include "pp_internal.h"

const char *pp_error_text(pp_error error) {
    switch (error) {
        case PP_OK:
            return "no error";
        case PP_ERROR_TOO_SHORT:
            return "too short";
        case PP_ERROR_TOO_LONG:
            return "too long";
        case PP_ERROR_TOO_LARGE:
            return "too large";
        case PP_ERROR_INVALID_BIT_PADDING:
            return "invalid bit padding";
        case PP_ERROR_INVALID_END:
            return "invalid end";
        case PP_ERROR_INVALID_UTF8:
            return "invalid UTF-8";
        case PP_ERROR_INVALID_CHAR:
            return "invalid char";
        case PP_ERROR_INVALID_FLOAT:
            return "invalid float";
        case PP_ERROR_INVALID_FIXED:
            return "invalid fixed";
        case PP_ERROR_INVALID_BIG_INT:
            return "invalid bigint";
        case PP_ERROR_INVALID_TIME_OF_DAY:
            return "invalid time of day";
        case PP_ERROR_INVALID_OPTIONAL:
            return "invalid optional";
        case PP_ERROR_INVALID_BOOL:
            return "invalid bool";
        case PP_ERROR_INVALID_LIST:
            return "invalid list";
        case PP_ERROR_INVALID_MAP:
            return "invalid map";
        case PP_ERROR_INVALID_SET:
            return "invalid set";
        case PP_ERROR_INVALID_MESSAGE:
            return "invalid message";
        case PP_ERROR_INVALID_ENUM:
            return "invalid enum";
        case PP_ERROR_INVALID_VARIANT:
            return "invalid variant";
        case PP_ERROR_NESTED_TOO_DEEP:
            return "too many nested levels";
        case PP_ERROR_INDEX_OUT_OF_RANGE:
            return "index out of range";
        case PP_ERROR_NULL:
            return "a needed pointer is null";
        case PP_ERROR_OUT_OF_MEMORY:
            return "out of memory";
        case PP_ERROR_JSON_SYNTAX:
            return "invalid JSON";
        case PP_ERROR_JSON_VALUE:
            return "a JSON value is not a value of its type";
        case PP_ERROR_JSON_MISSING_FIELD:
            return "a JSON object is missing a field";
        case PP_ERROR_JSON_REPEATED:
            return "a JSON key or element is repeated";
        case PP_ERROR_JSON_UNKNOWN_NAME:
            return "a JSON name is not a case";
        case PP_ERROR_SERVICE:
            return "a call failed with a service error";
        case PP_ERROR_CLIENT:
            return "a call failed with a client error";
    }
    return "unknown error";
}

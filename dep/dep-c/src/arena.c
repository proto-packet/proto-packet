#include "pp_internal.h"

#include <stdlib.h>

/** The least size of a block from `malloc`. */
#define PP_BLOCK_SIZE 4096

/** The alignment of the memory of a block. */
#define PP_BLOCK_ALIGN _Alignof(max_align_t)

/** A block of memory from `malloc`, with its bytes after it. */
struct pp_arena_block {
    /** The block before this one. */
    pp_arena_block *next;

    /** Aligns the bytes after the block. */
    max_align_t align;
};

void pp_arena_init(pp_arena *arena) {
    arena->data = NULL;
    arena->used = 0;
    arena->capacity = 0;
    arena->blocks = NULL;
    arena->grows = true;
}

void pp_arena_init_buffer(pp_arena *arena, void *buffer, size_t size) {
    arena->data = buffer;
    arena->used = 0;
    arena->capacity = buffer == NULL ? 0 : size;
    arena->blocks = NULL;
    arena->grows = false;
}

/** Gets the offset of the `used` bytes of a block at the `data`, aligned to the `align`. */
static size_t pp_align_up(const uint8_t *data, size_t used, size_t align) {
    uintptr_t address = (uintptr_t)(data + used);
    uintptr_t aligned = (address + (align - 1)) & ~(uintptr_t)(align - 1);
    return used + (size_t)(aligned - address);
}

/** Adds a new block of the `capacity` to the blocks of the `arena`, and gets its bytes. */
static uint8_t *pp_add_block(pp_arena *arena, size_t capacity) {
    pp_arena_block *block = malloc(sizeof(pp_arena_block) + capacity);
    if (block == NULL) {
        return NULL;
    }
    block->next = arena->blocks;
    arena->blocks = block;
    return (uint8_t *)(block + 1);
}

/**
 * Gets new memory from a new block, when the block the `arena` gives memory from is full.
 *
 * - The blocks double in size, so the arena allocates few of them.
 * - Memory larger than the next block gets a block of its own, and the arena keeps its block.
 */
static void *pp_arena_grow(pp_arena *arena, size_t size, size_t align) {
    if (size > SIZE_MAX - align - sizeof(pp_arena_block)) {
        return NULL;
    }
    bool is_first = arena->data == NULL;
    size_t next = is_first || arena->capacity < PP_BLOCK_SIZE ? PP_BLOCK_SIZE : 2 * arena->capacity;
    if (size + align > next) {
        uint8_t *data = pp_add_block(arena, size + align);
        return data == NULL ? NULL : data + pp_align_up(data, 0, align);
    }
    uint8_t *data = pp_add_block(arena, next);
    if (data == NULL) {
        return NULL;
    }
    arena->data = data;
    arena->capacity = next;
    size_t start = pp_align_up(data, 0, align);
    arena->used = start + size;
    return data + start;
}

void *pp_arena_alloc(pp_arena *arena, size_t size, size_t align) {
    if (align == 0 || (align & (align - 1)) != 0) {
        return NULL;
    }
    if (size == 0) {
        size = 1;
    }
    if (arena->data != NULL) {
        size_t start = pp_align_up(arena->data, arena->used, align);
        if (start <= arena->capacity && size <= arena->capacity - start) {
            arena->used = start + size;
            return arena->data + start;
        }
    }
    return arena->grows ? pp_arena_grow(arena, size, align) : NULL;
}

void *pp_arena_zeros(pp_arena *arena, size_t size, size_t align) {
    void *memory = pp_arena_alloc(arena, size, align);
    if (memory != NULL) {
        memset(memory, 0, size);
    }
    return memory;
}

void pp_arena_free(pp_arena *arena) {
    if (!arena->grows) {
        arena->used = 0;
        return;
    }
    pp_arena_block *block = arena->blocks;
    while (block != NULL) {
        pp_arena_block *next = block->next;
        free(block);
        block = next;
    }
    pp_arena_init(arena);
}

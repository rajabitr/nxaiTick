/*
 * A conformance runner in C: plays case files through the C ABI of the chart core and
 * compares every byte. Usage: run_case <case.nxc>... Exits 0 when every case passes,
 * 1 at the first mismatch, 2 on a bad file.
 *
 * Build (macOS, static):  cc -I include run_case.c libnxt_abi.a -o run_case
 * See include/README.md for other platforms.
 */
#include "nxaitick.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint32_t u32_at(const uint8_t *p) {
    return (uint32_t)p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24;
}

static size_t pad8(size_t len) { return (len + 7) / 8 * 8; }

static uint8_t *read_file(const char *path, size_t *len) {
    FILE *f = fopen(path, "rb");
    if (!f) return NULL;
    fseek(f, 0, SEEK_END);
    long size = ftell(f);
    fseek(f, 0, SEEK_SET);
    uint8_t *bytes = malloc(size > 0 ? (size_t)size : 1);
    if (bytes && fread(bytes, 1, (size_t)size, f) != (size_t)size) {
        free(bytes);
        bytes = NULL;
    }
    fclose(f);
    *len = (size_t)size;
    return bytes;
}

/* Compares `len` bytes the core holds at `got` with the case's. */
static int same(const char *what, size_t step, const uint8_t *got, uint32_t got_len,
                const uint8_t *want, uint32_t want_len) {
    if (got_len != want_len || (want_len && memcmp(got, want, want_len) != 0)) {
        fprintf(stderr, "step %zu: %s differs (%u bytes, the case has %u)\n", step, what,
                got_len, want_len);
        return 0;
    }
    return 1;
}

/* Plays one case. Returns 0 when it passes, 1 on a mismatch, 2 on a bad file. */
static int run(const char *path) {
    size_t len = 0;
    uint8_t *bytes = read_file(path, &len);
    if (!bytes || len < 16 || memcmp(bytes, "NXTCASE\0", 8) != 0 || u32_at(bytes + 8) != 0) {
        fprintf(stderr, "%s: not a case file\n", path);
        free(bytes);
        return 2;
    }
    uint32_t steps = u32_at(bytes + 12);
    uint32_t engine = nxt_engine_new();
    size_t at = 16;
    int result = 0;
    for (size_t step = 0; step < steps && result == 0; step++) {
        if (at + 16 > len) { result = 2; break; }
        uint32_t kind = u32_at(bytes + at), a = u32_at(bytes + at + 4),
                 b = u32_at(bytes + at + 8), c = u32_at(bytes + at + 12);
        at += 16;
        if (kind == 1) {
            if (at + pad8(a) > len) { result = 2; break; }
            uint8_t *input = nxt_input_reserve(engine, a);
            if (!input) { result = 1; break; }
            memcpy(input, bytes + at, a);
            uint32_t status = nxt_input_submit(engine, a);
            if (status != b) {
                fprintf(stderr, "step %zu: submit returned %u, the case has %u\n", step, status, b);
                result = 1;
            }
            at += pad8(a);
        } else if (kind == 2) {
            if (at + pad8(b) + pad8(c) > len) { result = 2; break; }
            uint32_t status = nxt_render(engine);
            if (status != a) {
                fprintf(stderr, "step %zu: render returned %u, the case has %u\n", step, status, a);
                result = 1;
            } else if (!same("display list", step, nxt_display_ptr(engine), nxt_display_len(engine),
                             bytes + at, b) ||
                       !same("events", step, nxt_events_ptr(engine), nxt_events_len(engine),
                             bytes + at + pad8(b), c)) {
                result = 1;
            }
            at += pad8(b) + pad8(c);
        } else {
            result = 2;
        }
    }
    if (result == 0 && at != len) result = 2;
    nxt_engine_free(engine);
    free(bytes);
    if (result) fprintf(stderr, "%s: %s\n", path, result == 1 ? "MISMATCH" : "bad file");
    return result;
}

int main(int argc, char **argv) {
    if (nxt_abi_version() != NXT_PROTOCOL_VERSION) {
        fprintf(stderr, "the core speaks protocol %u, this runner %u\n", nxt_abi_version(),
                NXT_PROTOCOL_VERSION);
        return 2;
    }
    for (int i = 1; i < argc; i++) {
        int result = run(argv[i]);
        if (result) return result;
    }
    printf("%d cases passed\n", argc - 1);
    return 0;
}

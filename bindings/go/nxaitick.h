/*
 * nxaitick.h: the C ABI of the nxaiTick chart core.
 *
 * The core is a library with ten functions. A host writes commands into a buffer the
 * core owns, submits them, renders, and reads a display list and an events buffer. The
 * bytes of those buffers are specified in docs/reference/protocol.md, and that document's
 * "C ABI" section is the reference for the declarations below; a test checks that they
 * agree.
 *
 * Link with libnxt_abi (see include/README.md).
 */
#ifndef NXAITICK_H
#define NXAITICK_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The protocol version this header describes. Refuse a core that reports another. */
#define NXT_PROTOCOL_VERSION 0u

/* The largest buffer nxt_input_reserve gives: 16 MiB. */
#define NXT_MAX_INPUT_LEN (1u << 24)

/* Status codes. Any non-zero value is a failure; treat an unknown one as a failure. */
#define NXT_STATUS_OK 0u
#define NXT_STATUS_TRUNCATED 1u
#define NXT_STATUS_UNKNOWN_TAG 2u
#define NXT_STATUS_BAD_PAYLOAD 3u
#define NXT_STATUS_BAD_ENGINE 4u
#define NXT_STATUS_TOO_LARGE 5u

uint32_t nxt_abi_version(void);

/* Creates an engine and returns its handle, or 0 if no engine could be created. */
uint32_t nxt_engine_new(void);
/* Destroys an engine and its buffers. */
void     nxt_engine_free(uint32_t engine);

/* Returns a zero-filled buffer of `len` bytes to write commands into, or null. */
uint8_t *nxt_input_reserve(uint32_t engine, uint32_t len);
/* Applies the first `len` bytes of that buffer. Returns a status code. */
uint32_t nxt_input_submit(uint32_t engine, uint32_t len);

/* Builds a frame. Returns a status code. */
uint32_t nxt_render(uint32_t engine);
/* Length in bytes of the frame built by the last nxt_render. */
uint32_t nxt_display_len(uint32_t engine);
/* Address of the frame built by the last nxt_render. */
const uint8_t *nxt_display_ptr(uint32_t engine);

/* Length in bytes of the events buffer closed by the last nxt_render. */
uint32_t nxt_events_len(uint32_t engine);
/* Address of the events buffer closed by the last nxt_render. */
const uint8_t *nxt_events_ptr(uint32_t engine);

#ifdef __cplusplus
}
#endif

#endif /* NXAITICK_H */

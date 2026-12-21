/*
 * nxaitick_sim.h: the C ABI of the nxaiTick simulator (simulated broker and backtests).
 *
 * Eight functions, with the same handle and buffer rules as the chart core. The bytes of
 * the commands and events are specified in docs/reference/sim-protocol.md, whose C block
 * is the reference for the declarations below; a test checks that they agree.
 *
 * Link with libnxt_sim_abi (see include/README.md).
 */
#ifndef NXAITICK_SIM_H
#define NXAITICK_SIM_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The simulator protocol version this header describes. */
#define NXS_PROTOCOL_VERSION 0u

/* The largest buffer nxs_input_reserve gives: 128 MiB. */
#define NXS_MAX_INPUT_LEN (1u << 27)

/* Status codes: those of the chart core. */
#define NXS_STATUS_OK 0u
#define NXS_STATUS_TRUNCATED 1u
#define NXS_STATUS_UNKNOWN_TAG 2u
#define NXS_STATUS_BAD_PAYLOAD 3u
#define NXS_STATUS_BAD_ENGINE 4u
#define NXS_STATUS_TOO_LARGE 5u

uint32_t nxs_abi_version(void);                     // 0
uint32_t nxs_engine_new(void);                      // 0 when no engine can be made
void     nxs_engine_free(uint32_t engine);
uint8_t *nxs_input_reserve(uint32_t engine, uint32_t len);
uint32_t nxs_input_submit(uint32_t engine, uint32_t len);   // a status
uint32_t nxs_step(uint32_t engine, uint32_t max_bars);      // a status
uint32_t nxs_events_len(uint32_t engine);
const uint8_t *nxs_events_ptr(uint32_t engine);

#ifdef __cplusplus
}
#endif

#endif /* NXAITICK_SIM_H */

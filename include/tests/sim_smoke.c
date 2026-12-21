/*
 * Compiles against nxaitick_sim.h and links the simulator library: every function is
 * called once. Exits 0 when the calls answer as docs/reference/sim-protocol.md says.
 */
#include "nxaitick_sim.h"

#include <stdio.h>

int main(void) {
    if (nxs_abi_version() != NXS_PROTOCOL_VERSION) return 1;
    uint32_t engine = nxs_engine_new();
    if (engine == 0) return 2;
    /* An empty submit is accepted; a step with nothing to run closes an empty buffer. */
    if (nxs_input_reserve(engine, 0) == NULL && nxs_input_reserve(engine, 8) == NULL) return 3;
    if (nxs_input_submit(engine, 0) != NXS_STATUS_OK) return 4;
    if (nxs_step(engine, 0) != NXS_STATUS_OK) return 5;
    (void)nxs_events_ptr(engine);
    uint32_t events = nxs_events_len(engine);
    nxs_engine_free(engine);
    /* A freed handle is refused, not used. */
    if (nxs_step(engine, 0) != NXS_STATUS_BAD_ENGINE) return 6;
    printf("simulator: %u bytes of events\n", events);
    return 0;
}

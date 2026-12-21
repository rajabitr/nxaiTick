/*
 * Compiles against nxaitick.h as C and links the chart library: every function is
 * called once, and a freed handle is refused.
 */
#include "nxaitick.h"

#include <stdio.h>
#include <string.h>

int main(void) {
    if (nxt_abi_version() != NXT_PROTOCOL_VERSION) return 1;
    uint32_t engine = nxt_engine_new();
    if (engine == 0) return 2;
    /* Resize 640 x 360 at ratio 1: tag 0x0001, payload 16 bytes. */
    static const uint8_t resize[24] = {1, 0, 0, 0, 16, 0, 0, 0, 0, 0, 32, 68, 0, 0, 180, 67,
                                       0, 0, 128, 63, 0, 0, 0, 0};
    uint8_t *input = nxt_input_reserve(engine, sizeof resize);
    if (!input) return 3;
    memcpy(input, resize, sizeof resize);
    if (nxt_input_submit(engine, sizeof resize) != NXT_STATUS_OK) return 4;
    if (nxt_render(engine) != NXT_STATUS_OK) return 5;
    if (nxt_display_len(engine) == 0 || nxt_display_ptr(engine) == NULL) return 6;
    (void)nxt_events_ptr(engine);
    (void)nxt_events_len(engine);
    nxt_engine_free(engine);
    if (nxt_render(engine) != NXT_STATUS_BAD_ENGINE) return 7;
    printf("chart: ok\n");
    return 0;
}

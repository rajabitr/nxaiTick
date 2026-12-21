#include <stdio.h>
#include <string.h>
#include "nxaitick.h"

int main(void) {
    uint32_t chart = nxt_engine_new();
    /* Resize to 800 x 400 at a pixel ratio of 1: tag 1, 16 bytes of payload. */
    static const uint8_t resize[24] = {1, 0, 0, 0, 16, 0, 0, 0, 0, 0, 72, 68, 0, 0, 200, 67, 0, 0, 128, 63, 0, 0, 0, 0};
    memcpy(nxt_input_reserve(chart, sizeof resize), resize, sizeof resize);
    nxt_input_submit(chart, sizeof resize);
    nxt_render(chart);
    printf("%u bytes of display list, %u bytes of events\n", nxt_display_len(chart), nxt_events_len(chart));
    nxt_engine_free(chart);
    return 0;
}

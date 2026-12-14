#include "c6655_timer.h"
#include <xdc/runtime/Timestamp.h>
#include <xdc/runtime/Types.h>

static uint64_t timestamp_hz;
static uint64_t ticks_per_us;

int c6655_timer_init(void)
{
    Types_FreqHz freq;
    Timestamp_getFreq(&freq);
    timestamp_hz = ((uint64_t)freq.hi << 32) | freq.lo;
    if (!timestamp_hz) return -1;
    ticks_per_us = timestamp_hz % 1000000u == 0 ? timestamp_hz / 1000000u : 0;
    return 0;
}

uint32_t pil_time_us(void)
{
    Types_Timestamp64 ticks;
    uint64_t value;
    Timestamp_get64(&ticks);
    value = ((uint64_t)ticks.hi << 32) | ticks.lo;
    if (ticks_per_us) return (uint32_t)(value / ticks_per_us);
    /* Split before multiply to preserve the full TSC lifetime. */
    return (uint32_t)((value / timestamp_hz) * 1000000u +
                      ((value % timestamp_hz) * 1000000u) / timestamp_hz);
}

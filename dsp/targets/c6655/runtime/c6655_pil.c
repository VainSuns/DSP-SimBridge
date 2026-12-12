#include "c6655_pil.h"
#include "pil_internal.h"

/* Core remains the authority for progress timers and protocol timeouts. */
static Uint32 deadline(Pil *block, Uint32 now)
{
    const Pil_Runtime *r = &block->runtime;
    Uint32 limit, elapsed;
    if (r->state != PIL_STATE_RECEIVING && r->state != PIL_STATE_SENDING)
        return C6655_WAIT_FOREVER;
    limit = r->state == PIL_STATE_RECEIVING &&
            r->receive_wait_kind == PIL_WAIT_INTERACTION ?
            block->config->interaction_timeout_us : block->config->transfer_timeout_us;
    elapsed = now - r->progress_start_us;
    return elapsed >= limit ? 0 : limit - elapsed;
}
int c6655_pil_init(C6655Pil *pil)
{
    Uint16 i, j;
    if (!pil || !pil->instances || !pil->items || !pil->retry || !pil->count ||
        !pil->time_us || !pil->wait || !pil->wait_context) return -1;
    for (i = 0; i < pil->count; ++i) {
        Pil *block = pil->instances[i];
        if (!block || !block->config || block->config->time_us != pil->time_us) return -1;
        for (j = 0; j < i; ++j)
            if (block == pil->instances[j]) return -1;
        Pil_Init(block);
        if (block->runtime.state == PIL_STATE_INERT) return -1;
    }
    return 0;
}
/* Advance at most one frame per instance per round. Each I/O call is
 * nonblocking. A partial transfer or a close returns control to the waiter. */
static void service_instance(C6655Pil *pil, Uint16 i)
{
    Pil *block = pil->instances[i];
    Pil_Runtime *r = &block->runtime;
    C6655PilRetry *retry = &pil->retry[i];
    retry->delay_us = 0;
    if (r->state == PIL_STATE_WAIT_CONNECTION)
        Pil_Run(block);
    if (r->state == PIL_STATE_RECEIVING) {
        Pil_RxPhase phase = r->rx_phase;
        Pil_Run(block);
        if (phase == PIL_RX_HEADER && r->state == PIL_STATE_RECEIVING &&
            r->rx_phase == PIL_RX_PAYLOAD)
            Pil_Run(block);
    }
    if (r->state == PIL_STATE_FRAME_READY && pil->running)
        Pil_Run(block);
    if (r->state == PIL_STATE_SENDING && pil->running) {
        Uint32 sent = r->tx_sent_octets;
        Pil_Run(block);
        if (r->state == PIL_STATE_SENDING && sent == r->tx_sent_octets) {
            retry->start_us = pil->time_us();
            retry->delay_us = 1000u;
        }
    }
}

/* A callback on a later instance can consume an earlier instance's entire
 * timeout. Build the wait set from one fresh timestamp after all callbacks. */
static Uint32 prepare_wait(C6655Pil *pil, Uint32 now)
{
    Uint16 i;
    Uint32 wait_us = C6655_WAIT_FOREVER;
    for (i = 0; i < pil->count; ++i) {
        Pil *block = pil->instances[i];
        Pil_Runtime *r = &block->runtime;
        C6655PilRetry *retry = &pil->retry[i];
        C6655IoWaitItem *item = &pil->items[i];
        Uint32 remaining = deadline(block, now);
        if (remaining < wait_us) wait_us = remaining;
        item->interest = C6655_WAIT_NONE;
        if (retry->delay_us) {
            Uint32 elapsed = now - retry->start_us;
            if (elapsed < retry->delay_us) {
                Uint32 delay = retry->delay_us - elapsed;
                if (delay < wait_us) wait_us = delay;
                continue;
            }
        }
        if (r->state == PIL_STATE_RECEIVING ||
            (r->state == PIL_STATE_WAIT_CONNECTION && !r->close_pending))
            item->interest = C6655_WAIT_RECEIVE;
        else if (r->state != PIL_STATE_INERT)
            item->interest = C6655_WAIT_RUN;
    }
    return wait_us;
}

int c6655_pil_run(C6655Pil *pil)
{
    Uint16 i;
    int result = 0;
    for (i = 0; i < pil->count; ++i) {
        Pil_Init(pil->instances[i]);
        pil->retry[i].delay_us = 0;
        pil->items[i].result = C6655_WAIT_READY;
    }
    while (pil->running) {
        Uint32 now = 0, wait_us;
        int have_time = 0;
        for (i = 0; i < pil->count && pil->running; ++i) {
            if (!pil->items[i].result) {
                const C6655PilRetry *retry = &pil->retry[i];
                if (!have_time) {
                    now = pil->time_us();
                    have_time = 1;
                }
                if (deadline(pil->instances[i], now) != 0 &&
                    (!retry->delay_us || now - retry->start_us < retry->delay_us))
                    continue;
            }
            service_instance(pil, i);
            /* Callbacks may have consumed another channel's remaining time. */
            have_time = 0;
        }
        if (!pil->running) break;
        wait_us = prepare_wait(pil, pil->time_us());
        if (pil->wait(pil->wait_context, pil->items, pil->count, wait_us) < 0) {
            if (pil->running) result = -1;
            break;
        }
    }
    for (i = 0; i < pil->count; ++i) {
        Pil *block = pil->instances[i];
        if (block->runtime.algorithm_started) {
            block->config->algorithm->on_stop(block->config->algorithm_context);
            block->runtime.algorithm_started = 0;
        }
        if (block->config->iodevice_ops->close(block->config->iodevice_channel) <= 0)
            result = -1;
    }
    return result;
}

#include "c6655_pil.h"
#include "c2837x_block_internal.h"

/* Core remains the authority for progress timers and protocol timeouts. */
static Uint32 deadline(C2837xBlock *block, Uint32 now)
{
    const C2837xBlock_Runtime *r = &block->runtime;
    Uint32 limit, elapsed;
    if (r->state != C2837X_BLOCK_STATE_RECEIVING && r->state != C2837X_BLOCK_STATE_SENDING)
        return C6655_WAIT_FOREVER;
    limit = r->state == C2837X_BLOCK_STATE_RECEIVING &&
            r->receive_wait_kind == C2837X_BLOCK_WAIT_INTERACTION ?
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
        C2837xBlock *block = pil->instances[i];
        if (!block || !block->config || block->config->time_us != pil->time_us) return -1;
        for (j = 0; j < i; ++j)
            if (block == pil->instances[j]) return -1;
        C2837xBlock_Init(block);
        if (block->runtime.state == C2837X_BLOCK_STATE_INERT) return -1;
    }
    return 0;
}
int c6655_pil_run(C6655Pil *pil)
{
    Uint16 i;
    int result = 0;
    for (i = 0; i < pil->count; ++i) {
        C2837xBlock_Init(pil->instances[i]);
        pil->retry[i].delay_us = 0;
        pil->items[i].result = C6655_WAIT_READY;
    }
    while (pil->running) {
        Uint32 wait_us = C6655_WAIT_FOREVER;
        for (i = 0; i < pil->count; ++i) {
            C2837xBlock *block = pil->instances[i];
            C2837xBlock_Runtime *r = &block->runtime;
            C6655PilRetry *retry = &pil->retry[i];
            C6655IoWaitItem *item = &pil->items[i];
            Uint32 now = pil->time_us(), remaining = deadline(block, now);
            Uint32 sent = r->tx_sent_octets;
            C2837xBlock_State state = r->state;
            if (item->result || remaining == 0) {
                retry->delay_us = 0;
                C2837xBlock_Run(block);
                if (state == C2837X_BLOCK_STATE_SENDING &&
                    r->state == C2837X_BLOCK_STATE_SENDING && sent == r->tx_sent_octets) {
                    retry->start_us = pil->time_us();
                    retry->delay_us = 1000u;
                }
            }
            now = pil->time_us();
            item->interest = C6655_WAIT_NONE;
            if (r->state == C2837X_BLOCK_STATE_RECEIVING ||
                (r->state == C2837X_BLOCK_STATE_WAIT_CONNECTION && !r->close_pending))
                item->interest = C6655_WAIT_RECEIVE;
            else if (r->state != C2837X_BLOCK_STATE_INERT)
                item->interest = C6655_WAIT_RUN;
            if (retry->delay_us) {
                Uint32 elapsed = now - retry->start_us;
                Uint32 delay = elapsed >= retry->delay_us ? 0u : retry->delay_us - elapsed;
                if (delay) item->interest = C6655_WAIT_NONE;
                if (delay < wait_us) wait_us = delay;
            }
            remaining = deadline(block, now);
            if (remaining < wait_us) wait_us = remaining;
        }
        if (!pil->running) break;
        if (pil->wait(pil->wait_context, pil->items, pil->count, wait_us) < 0) {
            if (pil->running) result = -1;
            break;
        }
    }
    for (i = 0; i < pil->count; ++i) {
        C2837xBlock *block = pil->instances[i];
        if (block->runtime.algorithm_started) {
            block->config->algorithm->on_stop(block->config->algorithm_context);
            block->runtime.algorithm_started = 0;
        }
        if (block->config->iodevice_ops->close(block->config->iodevice_channel) <= 0)
            result = -1;
    }
    return result;
}

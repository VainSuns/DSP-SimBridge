#include "c6655_ndk_wait.h"

int c6655_ndk_wait(void *context, C6655IoWaitItem *items, Uint16 count, Uint32 wait_us)
{
    C6655NdkWait *wait = (C6655NdkWait *)context;
    Uint32 now = 0;
    int have_time = 0;
    Uint16 i;
    int ready = 0, result;
    int32_t timeout;
    (void)count; /* Count and binding are checked once by firmware assembly. */
    for (i = 0; i < wait->count; ++i) {
        C6655NdkUdpChannel *channel = wait->channels[i];
        C6655NdkRetry *retry = &wait->retry[i];
        FDPOLLITEM *poll = &wait->poll[i];
        items[i].result = 0;
        poll->fd = INVALID_SOCKET;
        poll->eventsRequested = poll->eventsDetected = 0;
        if (channel->retry_pending || retry->active) {
            Uint32 elapsed;
            if (!have_time) {
                now = wait->time_us();
                have_time = 1;
            }
            if (channel->retry_pending) {
                channel->retry_pending = 0;
                retry->active = 1;
                retry->start_us = now;
            }
            elapsed = now - retry->start_us;
            if (elapsed < 100000u) {
                Uint32 remaining = 100000u - elapsed;
                if (remaining < wait_us) wait_us = remaining;
                continue;
            }
            retry->active = 0;
        }
        if (items[i].interest == C6655_WAIT_NONE) continue;
        if (channel->faulted) items[i].result = C6655_WAIT_ERROR;
        else if (items[i].interest == C6655_WAIT_RUN ||
                 channel->socket == INVALID_SOCKET || channel->datagram_size)
            items[i].result = C6655_WAIT_READY;
        else {
            poll->fd = channel->socket;
            poll->eventsRequested = POLLIN;
        }
        if (items[i].result) ready = 1;
    }
    if (ready) wait_us = 0;
    /* NDK UDP is always writable; send backpressure uses the runner's 1 ms retry. */
    timeout = wait_us == C6655_WAIT_FOREVER ? POLLINFTIM :
              (int32_t)(wait_us / 1000u + (wait_us % 1000u != 0));
    result = fdPoll(wait->poll, wait->count, timeout);
    if (result < 0) return -1;
    for (i = 0; i < wait->count; ++i) {
        if (!wait->poll[i].eventsRequested) continue;
        if (wait->poll[i].eventsDetected & POLLNVAL) {
            c6655_ndk_udp_invalidate(wait->channels[i]);
            items[i].result = C6655_WAIT_ERROR;
        } else if (wait->poll[i].eventsDetected & POLLIN)
            items[i].result = C6655_WAIT_READY;
    }
    return 0;
}
void c6655_ndk_wait_reset(C6655NdkWait *wait)
{
    Uint16 i;
    for (i = 0; i < wait->count; ++i) {
        wait->channels[i]->retry_pending = 0;
        wait->retry[i].active = 0;
        wait->poll[i].fd = INVALID_SOCKET;
        wait->poll[i].eventsRequested = wait->poll[i].eventsDetected = 0;
    }
}

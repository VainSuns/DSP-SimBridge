#ifndef C6655_NDK_WAIT_H
#define C6655_NDK_WAIT_H
#include "c6655_ndk_udp.h"
#include "c6655_io_wait.h"
typedef struct {
    Uint32 start_us;
    Uint16 active;
} C6655NdkRetry;
typedef struct {
    C6655NdkUdpChannel **channels;
    FDPOLLITEM *poll;
    C6655NdkRetry *retry;
    Uint16 count;
    Uint32 (*time_us)(void);
} C6655NdkWait;
int c6655_ndk_wait(void *context, C6655IoWaitItem *items, Uint16 count, Uint32 wait_us);
/* Clear wait registrations between cycles without discarding failed close handles. */
void c6655_ndk_wait_reset(C6655NdkWait *wait);
#endif

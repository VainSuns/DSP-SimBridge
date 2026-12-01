#ifndef C6655_PIL_H
#define C6655_PIL_H
#include "c2837x_block.h"
#include "c6655_io_wait.h"
typedef struct {
    Uint32 start_us, delay_us;
} C6655PilRetry;
typedef struct {
    C2837xBlock **instances;
    C6655IoWaitItem *items;
    C6655PilRetry *retry;
    Uint16 count;
    Uint32 (*time_us)(void);
    C6655IoWait wait;
    void *wait_context;
    volatile int running;
} C6655Pil;
int c6655_pil_init(C6655Pil *pil);
int c6655_pil_run(C6655Pil *pil);
#endif

#ifndef C6655_IO_WAIT_H
#define C6655_IO_WAIT_H
#include "c2837x_block_types.h"
#define C6655_WAIT_FOREVER 0xffffffffu
#define C6655_WAIT_NONE 0u
#define C6655_WAIT_RECEIVE 1u
#define C6655_WAIT_RUN 2u
#define C6655_WAIT_READY 1u
#define C6655_WAIT_ERROR 2u
typedef struct {
    Uint16 interest, result;
} C6655IoWaitItem;
/* This target-local wait contract does not extend the four transport operations. */
typedef int (*C6655IoWait)(void *context, C6655IoWaitItem *items, Uint16 count, Uint32 wait_us);
#endif

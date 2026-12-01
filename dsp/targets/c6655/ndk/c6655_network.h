#ifndef C6655_NETWORK_H
#define C6655_NETWORK_H
#include <xdc/std.h>
typedef struct {
    void (*opened)(void *context);
    void (*closing)(void *context);
    void (*stopped)(void *context);
    void *context;
} C6655NetworkHooks;
void c6655_network_task(UArg hooks, UArg unused);
void c6655_network_request_stop(void);
#endif

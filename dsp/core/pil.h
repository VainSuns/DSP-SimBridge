#ifndef PIL_H
#define PIL_H

#include "pil_types.h"

#define PIL_CORE_API_VERSION  3u

#if defined(PIL_EXPECTED_CORE_API_VERSION) && \
    (PIL_EXPECTED_CORE_API_VERSION != PIL_CORE_API_VERSION)
#error "Pil Core API version mismatch"
#endif

typedef struct Pil Pil;

typedef enum
{
    PIL_ERROR_NONE = 0,
    PIL_ERROR_INVALID_ARGUMENT,
    PIL_ERROR_PROTOCOL,
    PIL_ERROR_TIMEOUT,
    PIL_ERROR_DISCONNECTED,
    PIL_ERROR_IODEVICE,
    PIL_ERROR_ALGORITHM_START,
    PIL_ERROR_ALGORITHM_STEP,
    PIL_ERROR_INTERNAL
} Pil_Error;

typedef enum
{
    PIL_PLATFORM_OK                    =  0,
    PIL_PLATFORM_ERROR_TIMER_INIT      = -1,
    PIL_PLATFORM_ERROR_W5300_INIT      = -2,
    PIL_PLATFORM_ERROR_W5300_MEMORY    = -3,
    PIL_PLATFORM_ERROR_NETWORK_CONFIG  = -4,
    PIL_PLATFORM_ERROR_SCI_INIT        = -5
} Pil_PlatformResult;

int16 Pil_PlatformInit(void);
void Pil_Init(Pil *instance);
void Pil_Run(Pil *instance);
Pil_Error Pil_GetLastError(const Pil *instance);

#endif /* PIL_H */

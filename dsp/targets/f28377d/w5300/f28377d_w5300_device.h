#ifndef F28377D_W5300_DEVICE_H
#define F28377D_W5300_DEVICE_H
#include "pil_types.h"
typedef struct
{
    Uint16 mac[6];
    Uint32 ip_address;
    Uint32 gateway;
    Uint32 subnet;
} F28377dW5300ProjectConfig;

extern const F28377dW5300ProjectConfig
    f28377d_w5300_project_config;

/* Returns Pil_PlatformResult; never called by an IoDevice. */
int16 f28377d_w5300_device_init(void);
#endif

#ifndef C2837X_W5300_DEVICE_H
#define C2837X_W5300_DEVICE_H
#include "c2837x_block_types.h"
typedef struct
{
    Uint16 mac[6];
    Uint32 ip_address;
    Uint32 gateway;
    Uint32 subnet;
} C2837xW5300ProjectConfig;

extern const C2837xW5300ProjectConfig
    c2837x_w5300_project_config;

/* Returns C2837xBlock_PlatformResult; never called by an IoDevice. */
int16 c2837x_w5300_device_init(void);
#endif

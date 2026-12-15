#ifndef C6655_PLATFORM_H
#define C6655_PLATFORM_H

#include "device/c6655_timer.h"

typedef enum {
    C6655_STARTUP_FIRMWARE,
    C6655_STARTUP_DEVICE,
    C6655_STARTUP_BOARD,
    C6655_STARTUP_BIOS,
    C6655_STARTUP_NETWORK,
    C6655_STARTUP_MAC,
    C6655_STARTUP_PHY,
    C6655_STARTUP_EMAC,
    C6655_STARTUP_READY,
    C6655_STARTUP_CUSTOM
} C6655StartupStage;

typedef struct {
    C6655StartupStage stage;
    int error;
    const char *custom_init;
} C6655StartupStatus;

extern volatile C6655StartupStatus c6655_startup_status;
void c6655_startup_stage(C6655StartupStage stage);
int c6655_startup_failure(int error);

#endif

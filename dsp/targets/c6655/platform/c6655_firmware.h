#ifndef C6655_FIRMWARE_H
#define C6655_FIRMWARE_H
#include "runtime/c6655_pil.h"
#include "ndk/c6655_ndk_wait.h"
#include "c6655_platform.h"
/* Dedicated Core 0 firmware; all arrays are generated at their actual size. */
int c6655_firmware_start(C6655Pil *pil, C6655NdkWait *network);
int c6655_firmware_start_with_init(C6655Pil *pil, C6655NdkWait *network,
                                   int (*custom_init)(void));
void c6655_firmware_idle(void);
#endif

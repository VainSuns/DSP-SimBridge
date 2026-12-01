#ifndef C6655_EMAC_LIFECYCLE_H
#define C6655_EMAC_LIFECYCLE_H

#include <ti/csl/tistdtypes.h>

#define C6655_EMAC_REGISTER_TIMEOUT_US 100000u
#define C6655_EMAC_LINK_TIMEOUT_US 3000000u

extern volatile int c6655_emac_dma_fault;
void c6655_emac_disarm(void);
int c6655_emac_rearm(void);
int c6655_emac_wait_register(volatile Uint32 *reg, Uint32 mask,
                             Uint32 expected, Uint32 timeout_us);

#endif

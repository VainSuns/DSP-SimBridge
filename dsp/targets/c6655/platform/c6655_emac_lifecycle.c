#include "c6655_emac_lifecycle.h"
#include "c6655_platform.h"
#include <ti/sysbios/family/c64p/Hwi.h>

/* Interrupt vectors assigned by the C6657 PDK NIMU port-zero driver. */
#define C6655_EMAC_RX_VECTOR 9
#define C6655_EMAC_TX_VECTOR 10

volatile int c6655_emac_dma_fault;

void c6655_emac_disarm(void)
{
    UInt key = Hwi_disable();
    Hwi_disableInterrupt(C6655_EMAC_RX_VECTOR);
    Hwi_disableInterrupt(C6655_EMAC_TX_VECTOR);
    Hwi_restore(key);
}

int c6655_emac_rearm(void)
{
    UInt key;
    if (!Hwi_getHandle(C6655_EMAC_RX_VECTOR) || !Hwi_getHandle(C6655_EMAC_TX_VECTOR))
        return -1;
    key = Hwi_disable();
    Hwi_enableInterrupt(C6655_EMAC_RX_VECTOR);
    Hwi_enableInterrupt(C6655_EMAC_TX_VECTOR);
    Hwi_restore(key);
    return 0;
}

int c6655_emac_wait_register(volatile Uint32 *reg, Uint32 mask,
                             Uint32 expected, Uint32 timeout_us)
{
    Uint32 started = c2837x_block_time_us();
    while ((*reg & mask) != expected) {
        if (c2837x_block_time_us() - started >= timeout_us)
            return -1;
    }
    return 0;
}

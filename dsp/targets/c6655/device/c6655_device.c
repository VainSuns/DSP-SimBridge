#include "c6655_device.h"
#include "c6655_timer.h"
#include <c6x.h>
#include <ti/csl/csl_bootcfgAux.h>
#include <ti/csl/csl_pscAux.h>

int c6655_device_init(void)
{
    uint32_t tries;
    if (DNUM != 0) return -1;
    if (c6655_timer_init() != 0) return -2;
    CSL_PSC_enablePowerDomain(CSL_PSC_PD_ALWAYSON);
    CSL_PSC_setModuleNextState(CSL_PSC_LPSC_EMAC_SS, PSC_MODSTATE_ENABLE);
    CSL_PSC_startStateTransition(CSL_PSC_PD_ALWAYSON);
    for (tries = 0; tries < 1000000u; ++tries)
        if (CSL_PSC_isStateTransitionDone(CSL_PSC_PD_ALWAYSON)) return 0;
    return -3;
}

void c6655_device_read_mac(uint8_t mac[6])
{
    uint32_t low, high;
    CSL_BootCfgGetMacIdentifier(&low, &high);
    mac[0] = (uint8_t)(high >> 8);
    mac[1] = (uint8_t)high;
    mac[2] = (uint8_t)(low >> 24);
    mac[3] = (uint8_t)(low >> 16);
    mac[4] = (uint8_t)(low >> 8);
    mac[5] = (uint8_t)low;
}

#include "c6655_network.h"
#include "c6655_ndk_api.h"
#include "c6655_nimu_lifecycle.h"
#include "c6655_emac_lifecycle.h"
#include "c6655_network_config.h"
#include <string.h>
static const C6655NetworkHooks *hooks;
static int cycle_started;
static void network_open(void)
{
    if (!c6655_nimu_initialized() || c6655_emac_rearm() != 0) {
        NC_NetStop(-1);
        return;
    }
    cycle_started = 1;
    hooks->opened(hooks->context);
}
static void network_close(void)
{
    /* NDK also calls close when the open callback rejected this cycle. */
    if (!cycle_started) return;
    cycle_started = 0;
    hooks->closing(hooks->context);
}
void c6655_network_request_stop(void) { NC_NetStop(-1); }
void c6655_network_task(UArg a0, UArg a1)
{
    HANDLE config;
    CI_IPNET network;
    CI_ROUTE route;
    int result;
    (void)a1;
    hooks = (const C6655NetworkHooks *)a0;
    if (NC_SystemOpen(NC_PRIORITY_HIGH, NC_OPMODE_INTERRUPT)) goto stopped;
    config = CfgNew();
    if (!config) goto cleanup;
    memset(&network, 0, sizeof(network));
    network.IPAddr = inet_addr(C6655_IP_ADDRESS);
    network.IPMask = inet_addr(C6655_IP_MASK);
    if (CfgAddEntry(config, CFGTAG_IPNET, 1, 0, sizeof(network), (UINT8 *)&network, 0) < 0) goto cleanup;
    memset(&route, 0, sizeof(route));
    route.IPGateAddr = inet_addr(C6655_IP_GATEWAY);
    if (route.IPGateAddr &&
        CfgAddEntry(config, CFGTAG_ROUTE, 0, 0, sizeof(route), (UINT8 *)&route, 0) < 0) goto cleanup;
    if (c6655_nimu_prepare() < 0) goto cleanup;
    do { result = NC_NetStart(config, network_open, network_close, 0); }
    while (result > 0 && !c6655_emac_dma_fault && c6655_nimu_initialized());
cleanup:
    /* Preserve the NDK arena until board reset when DMA could still own buffers. */
    if (c6655_emac_dma_fault) goto stopped;
    if (config) CfgFree(config);
    NC_SystemClose();
stopped:
    hooks->stopped(hooks->context);
    hooks = 0;
}

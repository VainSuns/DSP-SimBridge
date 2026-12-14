#include "c6655_network.h"
#include "c6655_ndk_api.h"
#include "c6655_nimu_lifecycle.h"
#include "platform/c6655_emac_lifecycle.h"
#include "platform/c6655_platform.h"
#include "project/c6655_network_config.h"
#include <string.h>
static const C6655NetworkHooks *hooks;
static int cycle_started;
static void network_open(void)
{
    if (!c6655_nimu_initialized() || c6655_emac_rearm() != 0) {
        c6655_startup_failure(-1);
        NC_NetStop(-1);
        return;
    }
    c6655_startup_stage(C6655_STARTUP_READY);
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
    void *config;
    CI_IPNET network;
    CI_ROUTE route;
    int result;
    (void)a1;
    hooks = (const C6655NetworkHooks *)a0;
    c6655_startup_stage(C6655_STARTUP_NETWORK);
    result = NC_SystemOpen(NC_PRIORITY_HIGH, NC_OPMODE_INTERRUPT);
    if (result) {
        c6655_startup_failure(result);
        goto stopped;
    }
    config = CfgNew();
    if (!config) { result = -1; goto cleanup; }
    memset(&network, 0, sizeof(network));
    network.IPAddr = inet_addr(C6655_IP_ADDRESS);
    network.IPMask = inet_addr(C6655_IP_MASK);
    result = CfgAddEntry(config, CFGTAG_IPNET, 1, 0, sizeof(network), (uint8_t *)&network, 0);
    if (result < 0) goto cleanup;
    memset(&route, 0, sizeof(route));
    route.IPGateAddr = inet_addr(C6655_IP_GATEWAY);
    if (route.IPGateAddr) {
        result = CfgAddEntry(config, CFGTAG_ROUTE, 0, 0, sizeof(route), (uint8_t *)&route, 0);
        if (result < 0) goto cleanup;
    }
    result = c6655_nimu_prepare();
    if (result < 0) goto cleanup;
    do {
        c6655_startup_stage(C6655_STARTUP_NETWORK);
        result = NC_NetStart(config, network_open, network_close, 0);
    } while (result > 0 && !c6655_emac_dma_fault && c6655_nimu_initialized());
cleanup:
    if (c6655_startup_status.stage != C6655_STARTUP_READY)
        c6655_startup_failure(result ? result : -1);
    /* Preserve the NDK arena until board reset when DMA could still own buffers. */
    if (c6655_emac_dma_fault) goto stopped;
    if (config) CfgFree(config);
    NC_SystemClose();
stopped:
    hooks->stopped(hooks->context);
    hooks = 0;
}

#include "c6655_nimu_lifecycle.h"
#include <ti/ndk/inc/stkmain.h>

/* MCSDK 2.1 NIMU owns one EMAC interface. Keep the original driver and only
   complete its missing private-data cleanup after its stop has quiesced DMA. */
static int (*driver_init)(STKEVENT_Handle event);
static int (*driver_stop)(NETIF_DEVICE *device);
static int cycle_initialized;

static int stop_and_release(NETIF_DEVICE *device)
{
    int result;
    if (!device->pvt_data) return 0;
    result=driver_stop(device);
    if (result<0) {
        /* A failed stop cannot safely release driver-owned memory or restart. */
        cycle_initialized=0;
        return result;
    }
    mmFree(device->pvt_data);
    device->pvt_data=0;
    return result;
}

static int initialize_and_attach(STKEVENT_Handle event)
{
    NETIF_DEVICE *device;
    int result;
    cycle_initialized=0;
    result=driver_init(event);
    /* NIMU calls this before starting the scheduler/configuration task. The
       sole interface gets index 1; no concurrent registry access exists yet. */
    device=NIMUFindByIndex(1);
    if (!device || !device->stop || !device->pvt_data) return -1;
    driver_stop=device->stop;
    device->stop=stop_and_release;
    cycle_initialized=(result>=0);
    return result;
}

int c6655_nimu_prepare(void)
{
    if (NIMUDeviceTable[0].init==initialize_and_attach) return 0;
    if (!NIMUDeviceTable[0].init || NIMUDeviceTable[1].init || driver_init)
        return -1;
    driver_init=NIMUDeviceTable[0].init;
    NIMUDeviceTable[0].init=initialize_and_attach;
    return 0;
}

int c6655_nimu_initialized(void)
{
    /* Deliberately survives a successful stop: network_task reads this after
       NC_NetStart returns to decide whether another cycle is safe. The SDK
       drops init errors; a missing interface must end the cycle, not retry
       allocations that its private, unregistered objects make unreachable. */
    return cycle_initialized;
}

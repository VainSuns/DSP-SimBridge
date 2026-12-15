#include "c6655_firmware.h"
#include "ndk/c6655_network.h"
#include "project/c6655_network_config.h"
#include <xdc/runtime/Error.h>
#include <ti/sysbios/BIOS.h>
#include <ti/sysbios/knl/Task.h>
#include <ti/sysbios/knl/Semaphore.h>
#include <ti/sysbios/knl/Clock.h>

/* The default heap is uncached DMA memory. Supply both Task stacks from L2. */
#pragma DATA_SECTION(pil_stack, ".far:pilTaskStacks")
#pragma DATA_ALIGN(pil_stack, 8)
static unsigned char pil_stack[32768];
#pragma DATA_SECTION(network_stack, ".far:pilTaskStacks")
#pragma DATA_ALIGN(network_stack, 8)
static unsigned char network_stack[32768];

static C6655Pil *runner;
static C6655NdkWait *network_wait;
static Task_Handle pil_task_handle, network_task_handle;
static Semaphore_Handle started, stopped;
static volatile int network_finished, cycle_result;

static void dispose(void)
{
    if (pil_task_handle) Task_delete(&pil_task_handle);
    if (network_task_handle) Task_delete(&network_task_handle);
    if (started) Semaphore_delete(&started);
    if (stopped) Semaphore_delete(&stopped);
    runner = 0;
    network_wait = 0;
}
void c6655_firmware_idle(void)
{
    /* The network Task cannot delete its own object or stack. */
    if (network_finished) {
        dispose();
        network_finished = 0;
    }
}
static void network_opened(void *context)
{
    C6655Pil *pil = (C6655Pil *)context;
    cycle_result = 0;
    pil->running = 1;
    Semaphore_post(started);
}
static void network_closing(void *context)
{
    C6655Pil *pil = (C6655Pil *)context;
    pil->running = 0;
    fdSelectAbort((void *)pil_task_handle);
    Semaphore_pend(stopped, BIOS_WAIT_FOREVER);
    if (cycle_result < 0) c6655_network_request_stop();
}
static void network_stopped(void *context)
{
    ((C6655Pil *)context)->running = 0;
    network_finished = 1;
}
static C6655NetworkHooks network_hooks = {
    network_opened, network_closing, network_stopped, 0
};
static void pil_task(UArg a0, UArg a1)
{
    (void)a0; (void)a1;
    for (;;) {
        int opened = 0, result = 0;
        Semaphore_pend(started, BIOS_WAIT_FOREVER);
        while (runner->running && !(opened = fdOpenSession(TaskSelf())))
            Task_sleep((100000u + Clock_tickPeriod - 1u) / Clock_tickPeriod);
        if (opened) {
            result = c6655_pil_run(runner);
            fdCloseSession(TaskSelf());
            c6655_ndk_wait_reset(network_wait);
        }
        /* A stop request can preempt this Task; acknowledge before requesting it. */
        cycle_result = result;
        Semaphore_post(stopped);
        if (result < 0 && runner->running) c6655_network_request_stop();
    }
}
int c6655_firmware_start(C6655Pil *pil, C6655NdkWait *network)
{
    return c6655_firmware_start_with_init(pil, network, 0);
}

int c6655_firmware_start_with_init(C6655Pil *pil, C6655NdkWait *network,
                                   int (*custom_init)(void))
{
    Error_Block error;
    Task_Params params;
    Uint16 i, j;
    c6655_startup_stage(C6655_STARTUP_FIRMWARE);
    if (runner || !network || !network->channels || !network->poll || !network->retry ||
        !network->count || network->count > C6655_NDK_CHANNEL_LIMIT ||
        !pil || pil->count != network->count || network->time_us != pil->time_us ||
        pil->time_us != pil_time_us || pil->wait != c6655_ndk_wait ||
        pil->wait_context != network || c6655_pil_init(pil) < 0) return c6655_startup_failure(-1);
    for (i = 0; i < network->count; ++i) {
        if (!network->channels[i] || !network->channels[i]->port) return c6655_startup_failure(-1);
        for (j = 0; j < i; ++j)
            if (network->channels[i]->port == network->channels[j]->port) return c6655_startup_failure(-1);
    }
    if (Pil_PlatformInit()) return -2;
    if (custom_init) {
        int result;
        c6655_startup_stage(C6655_STARTUP_CUSTOM);
        result = custom_init();
        if (result) return c6655_startup_failure(result);
    }
    c6655_startup_stage(C6655_STARTUP_BIOS);
    runner = pil;
    network_wait = network;
    network_hooks.context = pil;
    Error_init(&error);
    started = Semaphore_create(0, 0, &error);
    stopped = Semaphore_create(0, 0, &error);
    if (!started || !stopped) goto fail;
    Task_Params_init(&params);
    params.priority = 5;
    params.stack = pil_stack;
    params.stackSize = sizeof(pil_stack);
    pil_task_handle = Task_create(pil_task, &params, &error);
    if (!pil_task_handle) goto fail;
    params.priority = 8;
    params.stack = network_stack;
    params.stackSize = sizeof(network_stack);
    params.arg0 = (UArg)&network_hooks;
    network_task_handle = Task_create(c6655_network_task, &params, &error);
    if (!network_task_handle) goto fail;
    BIOS_start();
    return c6655_startup_failure(-4);
fail:
    dispose();
    return c6655_startup_failure(-3);
}

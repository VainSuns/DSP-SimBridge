#include "c6655_platform.h"
#include "board/c6655_board.h"
#include "device/c6655_device.h"
#include "project/c6655_network_config.h"
#include "pil.h"
#include <c6x.h>
#include <ti/csl/csl_bootcfgAux.h>
#include <ti/platform/platform.h>
#include <string.h>

volatile C6655StartupStatus c6655_startup_status;

void c6655_startup_stage(C6655StartupStage stage)
{
    c6655_startup_status.stage = stage;
    c6655_startup_status.error = 0;
    c6655_startup_status.custom_init = 0;
}

int c6655_startup_failure(int error)
{
    /* NIMU and NDK can both report the same startup failure. Preserve
       the original driver or board error for inspection in CCS. */
    if (!c6655_startup_status.error) c6655_startup_status.error = error;
    return error;
}

int16 Pil_PlatformInit(void)
{
    int result;
    c6655_startup_stage(C6655_STARTUP_DEVICE);
    result = c6655_device_init();
    if (result) {
        c6655_startup_failure(result);
        return -1;
    }
    c6655_startup_stage(C6655_STARTUP_BOARD);
    result = c6655_board_init();
    if (result) {
        c6655_startup_failure(result);
        return -1;
    }
    return 0;
}

uint32_t platform_get_coreid(void) { return DNUM; }
int32_t platform_get_phy_addr(uint32_t port)
{
    return port == 0 ? (int32_t)C6655_PHY_ADDRESS : -1;
}
Platform_STATUS platform_get_emac_start_evt_id(void) { return CSL_GEM_MACRXINTN; }

uint32_t Convert_CoreLocal2GlobalAddr(uint32_t address)
{
    if (address >= 0x00800000u && address < 0x00900000u)
        return 0x10000000u | (DNUM << 24) | (address & 0xffffffu);
    return address;
}

int32_t platform_get_macaddr(PLATFORM_MAC_TYPE type, uint8_t *mac)
{
    /* The pinned NIMU port requests EFUSE for its single station address.
       Resolve the selected source once and never fall back to a shared MAC. */
    c6655_startup_stage(C6655_STARTUP_MAC);
    if (type != PLATFORM_MAC_TYPE_EFUSE || !mac)
        return c6655_startup_failure(Platform_EUNSUPPORTED);
#if C6655_MAC_SOURCE == 0
    c6655_device_read_mac(mac);
#elif C6655_MAC_SOURCE == 1
    {
        static const uint8_t configured[6] = C6655_MAC_ADDRESS;
        memcpy(mac, configured, sizeof(configured));
    }
#elif C6655_MAC_SOURCE == 2
    {
        int result = c6655_board_get_mac(mac);
        if (result) return c6655_startup_failure(result);
    }
#else
#error Unsupported C6655 MAC source
#endif
    if ((mac[0] & 1u) || !(mac[0] | mac[1] | mac[2] | mac[3] | mac[4] | mac[5]))
        return c6655_startup_failure(Platform_EINVALID);
    c6655_startup_stage(C6655_STARTUP_NETWORK);
    return Platform_EOK;
}

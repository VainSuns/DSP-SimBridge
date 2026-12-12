/* Shared W5300 bring-up; called once before any channel is opened. */
#include "pil.h"
#include "f28377d_w5300_device.h"
#include "f28377d_w5300_hal.h"

#define F28377D_W5300_MODE_VALUE       0xB800u
#define F28377D_W5300_ID_VALUE         0x5300u
#define F28377D_W5300_MEMORY_PAIR      \
    ((Uint16)((F28377D_W5300_SOCKET_MEMORY_KB << 8) | \
              F28377D_W5300_SOCKET_MEMORY_KB))
#define F28377D_W5300_MEMORY_TYPE      0x00FFu

static int16 f28377d_w5300_sockets_are_closed(void)
{
    Uint16 sn;

    for (sn = 0u; sn < F28377D_W5300_MAX_SOCK_NUM; sn++)
    {
        if (f28377d_w5300_get_sn_ssr(sn) != SOCK_CLOSED)
            return -1;
    }

    return 0;
}

static int16 f28377d_w5300_initialize(void)
{
    Uint16 mode;

    if (f28377d_w5300_init() != 0)
        return -1;
    if (f28377d_w5300_read16(IDR) != F28377D_W5300_ID_VALUE)
        return -1;

    f28377d_w5300_write16(MR, F28377D_W5300_MODE_VALUE);
    mode = f28377d_w5300_read16(MR);
    f28377d_w5300_fifo_swap = (mode & MR_FS) ? 1u : 0u;
    f28377d_w5300_write16(RTR, F28377D_W5300_RTR);
    f28377d_w5300_write16(RCR, F28377D_W5300_RCR);

    return f28377d_w5300_sockets_are_closed();
}

static int16 f28377d_w5300_configure_memory(void)
{
    static const Uint32 tx_registers[4] = {TMS01R, TMS23R, TMS45R, TMS67R};
    static const Uint32 rx_registers[4] = {RMS01R, RMS23R, RMS45R, RMS67R};
    Uint16 i;

    for (i = 0u; i < 4u; i++)
    {
        f28377d_w5300_write16(tx_registers[i], F28377D_W5300_MEMORY_PAIR);
        f28377d_w5300_write16(rx_registers[i], F28377D_W5300_MEMORY_PAIR);
    }
    f28377d_w5300_write16(MTYPER, F28377D_W5300_MEMORY_TYPE);

    for (i = 0u; i < 4u; i++)
    {
        if ((f28377d_w5300_read16(tx_registers[i]) != F28377D_W5300_MEMORY_PAIR) ||
            (f28377d_w5300_read16(rx_registers[i]) != F28377D_W5300_MEMORY_PAIR))
        {
            return -1;
        }
    }

    return (f28377d_w5300_read16(MTYPER) == F28377D_W5300_MEMORY_TYPE) ? 0 : -1;
}

static int16 f28377d_w5300_configure_network(void)
{
    const Uint16 mac01 =
        (Uint16)((f28377d_w5300_project_config.mac[0] << 8) |
                 f28377d_w5300_project_config.mac[1]);
    const Uint16 mac23 =
        (Uint16)((f28377d_w5300_project_config.mac[2] << 8) |
                 f28377d_w5300_project_config.mac[3]);
    const Uint16 mac45 =
        (Uint16)((f28377d_w5300_project_config.mac[4] << 8) |
                 f28377d_w5300_project_config.mac[5]);

    f28377d_w5300_set_shar(mac01, mac23, mac45);
    f28377d_w5300_set_gar(f28377d_w5300_project_config.gateway);
    f28377d_w5300_set_subr(f28377d_w5300_project_config.subnet);
    f28377d_w5300_set_sipr(f28377d_w5300_project_config.ip_address);

    if ((f28377d_w5300_read16(SHAR0) != mac01) ||
        (f28377d_w5300_read16(SHAR2) != mac23) ||
        (f28377d_w5300_read16(SHAR4) != mac45) ||
        (f28377d_w5300_read16(GAR0) != (Uint16)(f28377d_w5300_project_config.gateway >> 16)) ||
        (f28377d_w5300_read16(GAR2) != (Uint16)f28377d_w5300_project_config.gateway) ||
        (f28377d_w5300_read16(SUBR0) != (Uint16)(f28377d_w5300_project_config.subnet >> 16)) ||
        (f28377d_w5300_read16(SUBR2) != (Uint16)f28377d_w5300_project_config.subnet) ||
        (f28377d_w5300_read16(SIPR0) != (Uint16)(f28377d_w5300_project_config.ip_address >> 16)) ||
        (f28377d_w5300_read16(SIPR2) != (Uint16)f28377d_w5300_project_config.ip_address))
    {
        return -1;
    }

    return 0;
}

int16 f28377d_w5300_device_init(void)
{
    if (f28377d_w5300_initialize() != 0)
        return (int16)PIL_PLATFORM_ERROR_W5300_INIT;

    if (f28377d_w5300_configure_memory() != 0)
        return (int16)PIL_PLATFORM_ERROR_W5300_MEMORY;

    if (f28377d_w5300_configure_network() != 0)
        return (int16)PIL_PLATFORM_ERROR_NETWORK_CONFIG;
    return 0;
}

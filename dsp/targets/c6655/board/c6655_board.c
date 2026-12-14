/* USER-EDITABLE FILE. SOM-TL665xF reference board. */
#include "c6655_board.h"
#include <c6x.h>
#include <ti/csl/csl_bootcfgAux.h>

static void delay_cycles(uint32_t count)
{
    uint32_t start = TSCL;
    while ((uint32_t)(TSCL - start) < count) { }
}

int c6655_board_init(void)
{
    uint32_t tries, status;
    /* Bootloader/GEL has configured the CPU PLL and DDR3. SYS/BIOS has
       not started. Place GPIO and external PHY hardware reset here. */
    CSL_BootCfgUnlockKicker();
    CSL_BootCfgSetSGMIIConfigPLL(0x51);
    delay_cycles(100);
    CSL_BootCfgSetSGMIIRxConfig(0, 0x00700621);
    CSL_BootCfgSetSGMIITxConfig(0, 0x000108A1);
    for (tries = 0; tries < 1000; ++tries) {
        CSL_BootCfgGetSGMIISERDESStatus(&status);
        if (status & 1u) break;
        delay_cycles(1000);
    }
    CSL_BootCfgLockKicker();
    return tries == 1000 ? -1 : 0;
}

int c6655_board_phy_init(uint32_t phy_addr)
{
    /* MDIO is ready. Apply any PHY-specific settings on each open.
       The EMAC driver owns SGMII reset, configuration and link wait. */
    (void)phy_addr;
    return 0;
}

int c6655_board_get_mac(uint8_t mac[6])
{
    /* Supply a unique unicast address when using the board MAC source. */
    (void)mac;
    return -1;
}

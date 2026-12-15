/* USER-EDITABLE FILE. SOM-TL665xF reference board. */
#include "c6655_board.h"
#include <c6x.h>
#include <ti/csl/csl_bootcfgAux.h>
#include <ti/csl/csl_tmr.h>

/* TL665xF IFD: TIMO0 selects Timer 2 low (2 * timer ID).
   Invert its idle level to keep the fan on without a running counter. */
static int fan_on(void)
{
    const Uint8 timer = 2;
    CSL_TmrObj obj = {0};
    CSL_TmrHwSetup setup = CSL_TMR_HWSETUP_DEFAULTS;
    CSL_Status status;
    CSL_TmrHandle handle = CSL_tmrOpen(&obj, timer, NULL, &status);
    if (!handle) return -2;

    setup.tmrTimerMode = CSL_TMR_TIMMODE_DUAL_UNCHAINED;
    setup.tmrInvOutpLo = CSL_TMR_INVOUTP_INVERTED;
    if (CSL_tmrHwControl(handle, CSL_TMR_CMD_STOP_TIMLO, NULL) != CSL_SOK ||
        CSL_tmrHwSetup(handle, &setup) != CSL_SOK ||
        CSL_tmrHwControl(handle, CSL_TMR_CMD_RESET_TIMLO, NULL) != CSL_SOK) {
        CSL_tmrClose(handle);
        return -2;
    }
    CSL_FINST(handle->regs->TGCR, TMR_TGCR_TIMLORS, RESET_OFF);
    status = CSL_FEXT(handle->regs->TCR, TMR_TCR_INVOUTP_LO);
    CSL_tmrClose(handle);
    if (status != CSL_TMR_INVOUTP_INVERTED) return -2;

    CSL_BootCfgUnlockKicker();
    CSL_FINS(hBootCfg->TOUTSEL, BOOTCFG_TOUTSEL_TOUTSEL0, 2u * timer);
    CSL_BootCfgLockKicker();
    return CSL_FEXT(hBootCfg->TOUTSEL, BOOTCFG_TOUTSEL_TOUTSEL0) == 2u * timer ? 0 : -2;
}

static void delay_cycles(uint32_t count)
{
    uint32_t start = TSCL;
    while ((uint32_t)(TSCL - start) < count) { }
}

int c6655_board_init(void)
{
    uint32_t tries, status;
    if (fan_on() != 0) return -2;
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

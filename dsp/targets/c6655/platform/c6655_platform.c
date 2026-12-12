#include "c6655_platform.h"
#include <c6x.h>
#include <xdc/runtime/Types.h>
#include <xdc/runtime/Timestamp.h>
#include <ti/csl/csl_bootcfgAux.h>
#include <ti/csl/csl_pscAux.h>
#include <ti/platform/platform.h>
static uint64_t timestamp_hz;
static uint64_t ticks_per_us;
Uint32 pil_time_us(void)
{
    Types_Timestamp64 ticks;
    uint64_t value;
    Timestamp_get64(&ticks);
    value=((uint64_t)ticks.hi<<32)|ticks.lo;
    if (ticks_per_us) return (Uint32)(value / ticks_per_us);
    /* Split before multiply to preserve the full TSC lifetime. */
    return (Uint32)((value/timestamp_hz)*1000000u+
                   ((value%timestamp_hz)*1000000u)/timestamp_hz);
}
static void delay_cycles(Uint32 count)
{
    Uint32 start=TSCL;
    while ((Uint32)(TSCL-start)<count) { }
}
int c6655_board_init(void)
{
    Types_FreqHz freq;
    Uint32 tries,status;
    Timestamp_getFreq(&freq);
    timestamp_hz=((uint64_t)freq.hi<<32)|freq.lo;
    if (!timestamp_hz || DNUM) return -1;
    ticks_per_us = timestamp_hz % 1000000u == 0 ? timestamp_hz / 1000000u : 0;
    CSL_PSC_enablePowerDomain(CSL_PSC_PD_ALWAYSON);
    CSL_PSC_setModuleNextState(CSL_PSC_LPSC_EMAC_SS,PSC_MODSTATE_ENABLE);
    CSL_PSC_startStateTransition(CSL_PSC_PD_ALWAYSON);
    for(tries=0;tries<1000000u;++tries)
        if(CSL_PSC_isStateTransitionDone(CSL_PSC_PD_ALWAYSON)) break;
    if(tries==1000000u) return -1;
    /* SOM-TL665xF board constants from the existing reference firmware.
       Bootloader/GEL must already have configured the CPU PLL and DDR3. */
    CSL_BootCfgUnlockKicker();
    CSL_BootCfgSetSGMIIConfigPLL(0x51);
    delay_cycles(100);
    CSL_BootCfgSetSGMIIRxConfig(0,0x00700621);
    CSL_BootCfgSetSGMIITxConfig(0,0x000108A1);
    for(tries=0;tries<1000;++tries) {
        CSL_BootCfgGetSGMIISERDESStatus(&status);
        if(status&1u) break;
        delay_cycles(1000);
    }
    CSL_BootCfgLockKicker();
    return tries==1000 ? -1 : 0;
}
int16 Pil_PlatformInit(void) { return (int16)c6655_board_init(); }
uint32_t platform_get_coreid(void) { return DNUM; }
int32_t platform_get_phy_addr(uint32_t port) { return port==0 ? 1u : 0xffffffffu; }
Platform_STATUS platform_get_emac_start_evt_id(void) { return CSL_GEM_MACRXINTN; }
uint32_t Convert_CoreLocal2GlobalAddr(uint32_t address)
{
    if(address>=0x00800000u && address<0x00900000u)
        return 0x10000000u|(DNUM<<24)|(address&0xffffffu);
    return address;
}
int32_t platform_get_macaddr(PLATFORM_MAC_TYPE type,uint8_t *mac)
{
    uint32_t low,high;
    if(type!=PLATFORM_MAC_TYPE_EFUSE || !mac) return Platform_EUNSUPPORTED;
    CSL_BootCfgGetMacIdentifier(&low,&high);
    mac[0]=(uint8_t)(high>>8); mac[1]=(uint8_t)high;
    mac[2]=(uint8_t)(low>>24); mac[3]=(uint8_t)(low>>16);
    mac[4]=(uint8_t)(low>>8); mac[5]=(uint8_t)low;
    return 0;
}

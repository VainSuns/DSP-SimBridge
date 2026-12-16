/* CPU1 standalone Flash image. Addresses and lengths are in 16-bit words.
 * Keep the boot entry, the last 16 Flash words and RAM errata reserves clear.
 * GS0..GS15 are owned by CPU1. D1 holds the stack before C initialization.
 */
MEMORY
{
    PAGE 0:
    BEGIN    : origin = 0x080000, length = 0x000002
    FLASH    : origin = 0x080002, length = 0x03FFEE
    LS_D0    : origin = 0x008000, length = 0x003800
    GS_DATA  : origin = 0x00C000, length = 0x00FFF8
    RESET    : origin = 0x3FFFC0, length = 0x000002
    PAGE 1:
    M1       : origin = 0x000400, length = 0x0003F8
    D1       : origin = 0x00B800, length = 0x000800
}
SECTIONS
{
    codestart     : > BEGIN, PAGE = 0, ALIGN(8)
    .reset        : > RESET, PAGE = 0, TYPE = DSECT
    .stack        : > D1, PAGE = 1
    pil_ram_start : > FLASH, PAGE = 0, ALIGN(8)
    .text         : > FLASH, PAGE = 0, ALIGN(8)
    .cinit        : > FLASH, PAGE = 0, ALIGN(8)
    .switch       : > FLASH, PAGE = 0, ALIGN(8)

    /* InitSysCtrl copies these functions before calling InitFlash. */
    .TI.ramfunc : {} LOAD = FLASH, RUN = LS_D0,
#if defined(__TI_EABI__)
        LOAD_START(RamfuncsLoadStart), LOAD_SIZE(RamfuncsLoadSize),
        LOAD_END(RamfuncsLoadEnd), RUN_START(RamfuncsRunStart),
        RUN_SIZE(RamfuncsRunSize), RUN_END(RamfuncsRunEnd),
#else
        LOAD_START(_RamfuncsLoadStart), LOAD_SIZE(_RamfuncsLoadSize),
        LOAD_END(_RamfuncsLoadEnd), RUN_START(_RamfuncsRunStart),
        RUN_SIZE(_RamfuncsRunSize), RUN_END(_RamfuncsRunEnd),
#endif
        PAGE = 0, ALIGN(8)

#if defined(__TI_EABI__)
    .init_array : > FLASH, PAGE = 0, ALIGN(8)
    .const      : > FLASH, PAGE = 0, ALIGN(8)
    .bss        : >> GS_DATA | LS_D0, PAGE = 0
    .bss:output : > GS_DATA | LS_D0, PAGE = 0
    .data       : >> GS_DATA | LS_D0, PAGE = 0
    .sysmem     : > M1, PAGE = 1
#else
    .pinit      : > FLASH, PAGE = 0, ALIGN(8)
    .econst     : > FLASH, PAGE = 0, ALIGN(8)
    .ebss       : >> GS_DATA | LS_D0, PAGE = 0
    .esysmem    : > M1, PAGE = 1
#endif
}

/* F28377D CPU1, 16-bit words. CPU2 must not claim GS0..15.
 * Keep the boot stack and the final eight words of M1 and GS15 reserved.
 * Keep the startup hook in CPU-local RAM, before the large split sections.
 */
MEMORY
{
    PAGE 0:
    BEGIN   : origin = 0x000000, length = 0x000002
    M0      : origin = 0x000123, length = 0x0002DD
    LS_D0   : origin = 0x008000, length = 0x003800
    GS_CODE : origin = 0x00C000, length = 0x008000
    GS_DATA : origin = 0x014000, length = 0x007FF8
    RESET   : origin = 0x3FFFC0, length = 0x000002
    PAGE 1:
    M1      : origin = 0x000400, length = 0x0003F8
    D1      : origin = 0x00B800, length = 0x000800
}
SECTIONS
{
    codestart   : > BEGIN, PAGE = 0
    .reset      : > RESET, PAGE = 0, TYPE = DSECT
    .stack      : > D1, PAGE = 1
    pil_ram_start : > LS_D0, PAGE = 0
    .TI.ramfunc : > LS_D0, PAGE = 0
    .cinit      : > GS_CODE | LS_D0 | GS_DATA, PAGE = 0
    .switch     : >> M0 | LS_D0 | GS_CODE, PAGE = 0
#if defined(__TI_EABI__)
    .init_array : > M0 | LS_D0, PAGE = 0
    .bss        : >> GS_DATA | LS_D0 | GS_CODE, PAGE = 0
    .bss:output : > GS_DATA | LS_D0, PAGE = 0
    .data       : >> GS_DATA | LS_D0 | GS_CODE, PAGE = 0
    .const      : >> GS_CODE | LS_D0 | GS_DATA, PAGE = 0
    .sysmem     : > M1, PAGE = 1
#else
    .pinit      : > M0 | LS_D0, PAGE = 0
    .ebss       : >> GS_DATA | LS_D0 | GS_CODE, PAGE = 0
    .econst     : >> GS_CODE | LS_D0 | GS_DATA, PAGE = 0
    .esysmem    : > M1, PAGE = 1
#endif
    .text       : >> LS_D0 | GS_CODE | GS_DATA, PAGE = 0
}

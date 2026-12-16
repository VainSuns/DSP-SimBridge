/* CPU1-only image. The C runtime calls this before initializing .data
 * and .bss. Do not clear GS RAM here: the loader has already populated it.
 */
#include "F28x_Project.h"

/* Custom command files can use the default .text placement. */
#ifndef PIL_CUSTOM_CMD
#pragma CODE_SECTION(_system_pre_init, "pil_ram_start")
#endif
int _system_pre_init(void)
{
    EALLOW;
    MemCfgRegs.GSxMSEL.all = 0UL;
    EDIS;
    if ((MemCfgRegs.GSxMSEL.all & 0xFFFFUL) != 0UL)
    {
        /* A locked GS bank would make C initialization unsafe. */
        for (;;) {}
    }
    return 1;
}

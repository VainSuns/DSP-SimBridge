#ifndef F28377D_PLATFORM_H
#define F28377D_PLATFORM_H

#include "F28x_Project.h"
#include "pil_project.h"

#if !defined(PIL_PLATFORM_HAS_W5300) || \
    !defined(PIL_PLATFORM_HAS_SCI)
#error "Project transport facts are required by the Platform contract"
#endif

#if !PIL_PLATFORM_HAS_W5300 && !PIL_PLATFORM_HAS_SCI
#error "A DSP project must select at least one transport"
#endif

#if PIL_PLATFORM_HAS_SCI
#include "f28377d_sci.h"
#endif

/* Current fixed F28377D target clock. Override only for matching hardware. */
#ifndef F28377D_CPU_CLOCK_MHZ
#define F28377D_CPU_CLOCK_MHZ  200u
#endif

#if PIL_PLATFORM_HAS_SCI
/*
 * DSP-SimBridge uses one fixed project-level SCI clock when SCI is present.
 * The value is the TI LOSPCP/LSPCLKDIV encoding for SYSCLK / 4 on F2837xD.
 */
#define F28377D_SCI_LSPCLK_DIVISOR  4u
#define F28377D_SCI_LOSPCP_VALUE     2u
#endif

/*
 * Project-owned, immutable Platform contract.  The SCI collection contains
 * only the descriptors used by this project.
 */
typedef struct
{
#if PIL_PLATFORM_HAS_W5300
    Uint16 use_w5300;
#endif
#if PIL_PLATFORM_HAS_SCI
    F28377dSciDescriptorCollection sci_descriptors;
#endif
} F28377dPlatformConfig;

extern const F28377dPlatformConfig f28377d_platform_config;

/* Define PIL_PLATFORM_CONFIG_EXTERN when the project owns it. */

#if PIL_PLATFORM_HAS_SCI
/* Project-level SYSCLK/4 action; no read-back is performed. */
void f28377d_sci_lspclk_bringup(void);
int16 f28377d_sci_platform_init(
    const F28377dSciDescriptorCollection *descriptors);
#endif

int16 f28377d_timer2_init(void);
Uint32 pil_time_us(void);
Uint32 f28377d_platform_generation(void);

#endif /* F28377D_PLATFORM_H */

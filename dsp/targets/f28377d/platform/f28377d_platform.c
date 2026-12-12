#include "pil.h"
#include "f28377d_platform.h"
#if PIL_PLATFORM_HAS_W5300
#include "f28377d_w5300_device.h"
#endif


#if PIL_PLATFORM_HAS_SCI
#define F28377D_SCI_GPIO_WORDS \
    ((F28377D_SCI_MAX_GPIO / 32u) + 1u)
#endif

#ifndef PIL_PLATFORM_CONFIG_EXTERN
const F28377dPlatformConfig f28377d_platform_config =
{
#if PIL_PLATFORM_HAS_W5300
    1u,
#endif
#if PIL_PLATFORM_HAS_SCI
    { 0, 0u }
#endif
};
#endif

static Uint32 platform_generation;

Uint32 f28377d_platform_generation(void)
{
    return platform_generation;
}

#if PIL_PLATFORM_HAS_SCI
static int16 f28377d_sci_mark_gpio(Uint32 *used, Uint16 gpio)
{
    const Uint16 word = (Uint16)(gpio / 32u);
    const Uint32 mask = ((Uint32)1u << (gpio % 32u));

    if ((used[word] & mask) != 0u)
        return -1;
    used[word] |= mask;
    return 0;
}

static int16 f28377d_sci_config_is_valid(
    const F28377dSciDescriptorCollection *descriptors)
{
    Uint32 used_gpio[F28377D_SCI_GPIO_WORDS] = {0u};
    Uint16 used_modules = 0u;
    Uint16 index;

    if (descriptors == 0)
        return -1;
    if (descriptors->count == 0u)
        return 0;
    if (descriptors->items == 0)
        return -1;

    for (index = 0u; index < descriptors->count; index++)
    {
        const F28377dSciDescriptor *descriptor =
            &descriptors->items[index];

        if ((Uint32)descriptor->module >
            (Uint32)F28377D_SCI_MODULE_D)
            return -1;
        /* Uint16 storage enforces the upper bound of F28377D_SCI_BRR_MAX. */
        if ((Uint32)descriptor->brr < F28377D_SCI_BRR_MIN)
            return -1;
        if ((descriptor->rx.pin.gpio > F28377D_SCI_MAX_GPIO) ||
            (descriptor->rx.pin.mux == 0u) ||
            (descriptor->rx.pin.mux > 15u) ||
            (descriptor->tx.pin.gpio > F28377D_SCI_MAX_GPIO) ||
            (descriptor->tx.pin.mux == 0u) ||
            (descriptor->tx.pin.mux > 15u))
        {
            return -1;
        }
        if (((Uint32)descriptor->rx.pin_type >
             (Uint32)F28377D_SCI_PIN_PULLUP) ||
            ((Uint32)descriptor->tx.pin_type >
             (Uint32)F28377D_SCI_PIN_PULLUP) ||
            ((Uint32)descriptor->rx.qualification >
             (Uint32)F28377D_SCI_QUALIFICATION_ASYNC))
        {
            return -1;
        }
        if ((used_modules & ((Uint16)1u << descriptor->module)) != 0u)
            return -1;
        used_modules |= (Uint16)1u << descriptor->module;

        if (f28377d_sci_mark_gpio(used_gpio,
                                       descriptor->rx.pin.gpio) != 0)
            return -1;
        if (f28377d_sci_mark_gpio(used_gpio,
                                       descriptor->tx.pin.gpio) != 0)
            return -1;

        if (descriptor->ctrl.gpio != F28377D_SCI_NO_CTRL_GPIO)
        {
            if ((descriptor->ctrl.gpio > F28377D_SCI_MAX_GPIO) ||
                ((Uint32)descriptor->ctrl.pin_type >
                 (Uint32)F28377D_SCI_PIN_PULLUP) ||
                ((Uint32)descriptor->ctrl.tx_active_level >
                 (Uint32)F28377D_SCI_CTRL_TX_ACTIVE_HIGH))
            {
                return -1;
            }
            if (f28377d_sci_mark_gpio(used_gpio,
                                           descriptor->ctrl.gpio) != 0)
                return -1;
        }
    }

    return 0;
}
#endif

#if PIL_PLATFORM_HAS_SCI
static volatile struct SCI_REGS *f28377d_sci_registers(
    F28377dSciModule module)
{
    switch (module)
    {
    case F28377D_SCI_MODULE_A:
        return &SciaRegs;
    case F28377D_SCI_MODULE_B:
        return &ScibRegs;
    case F28377D_SCI_MODULE_C:
        return &ScicRegs;
    case F28377D_SCI_MODULE_D:
        return &ScidRegs;
    default:
        return 0;
    }
}

static Uint16 f28377d_sci_pullup_flag(F28377dSciPinType pin_type)
{
    return (pin_type == F28377D_SCI_PIN_PULLUP) ? GPIO_PULLUP : 0u;
}

static Uint16 f28377d_sci_rx_flags(
    const F28377dSciRxEndpoint *rx)
{
    const Uint16 qualification =
        (rx->qualification == F28377D_SCI_QUALIFICATION_ASYNC) ?
        GPIO_ASYNC : GPIO_SYNC;

    return (Uint16)(f28377d_sci_pullup_flag(rx->pin_type) |
                    qualification);
}

static Uint16 f28377d_sci_ctrl_rx_level(
    F28377dSciCtrlTxActiveLevel active_level)
{
    return (active_level == F28377D_SCI_CTRL_TX_ACTIVE_HIGH) ? 0u : 1u;
}

static void f28377d_sci_configure_pins(
    const F28377dSciDescriptor *descriptor)
{
    GPIO_SetupPinMux(descriptor->rx.pin.gpio, GPIO_MUX_CPU1,
                     descriptor->rx.pin.mux);
    GPIO_SetupPinOptions(descriptor->rx.pin.gpio, GPIO_INPUT,
                         f28377d_sci_rx_flags(&descriptor->rx));

    GPIO_SetupPinMux(descriptor->tx.pin.gpio, GPIO_MUX_CPU1,
                     descriptor->tx.pin.mux);
    GPIO_SetupPinOptions(
        descriptor->tx.pin.gpio, GPIO_OUTPUT,
        f28377d_sci_pullup_flag(descriptor->tx.pin_type));

    if (descriptor->ctrl.gpio != F28377D_SCI_NO_CTRL_GPIO)
    {
        GPIO_SetupPinMux(descriptor->ctrl.gpio, GPIO_MUX_CPU1, 0u);
        GPIO_SetupPinOptions(
            descriptor->ctrl.gpio, GPIO_OUTPUT,
            f28377d_sci_pullup_flag(descriptor->ctrl.pin_type));
        GPIO_WritePin(descriptor->ctrl.gpio,
                      f28377d_sci_ctrl_rx_level(
                          descriptor->ctrl.tx_active_level));
    }
}

static void f28377d_sci_configure_peripheral(
    const F28377dSciDescriptor *descriptor)
{
    volatile struct SCI_REGS *sci =
        f28377d_sci_registers(descriptor->module);

    /* Validation guarantees that this lookup cannot fail. */
    sci->SCICTL1.all = 0u;
    sci->SCICCR.all = 0u;
    sci->SCICTL2.all = 0u;
    sci->SCIFFTX.all = 0u;
    sci->SCIFFRX.all = 0u;
    sci->SCIFFCT.all = 0u;

    /* BRR is generated/precomputed; the DSP does not recalculate Baud. */
    sci->SCIHBAUD.bit.BAUD =
        (Uint16)((descriptor->brr >> 8) & 0x00FFu);
    sci->SCILBAUD.bit.BAUD =
        (Uint16)(descriptor->brr & 0x00FFu);

    /* 8 data bits, no parity, one stop bit, asynchronous SCI. */
    sci->SCICCR.bit.SCICHAR = 7u;
    sci->SCICCR.bit.ADDRIDLE_MODE = 0u;
    sci->SCICCR.bit.LOOPBKENA = 0u;
    sci->SCICCR.bit.PARITYENA = 0u;
    sci->SCICCR.bit.PARITY = 0u;
    sci->SCICCR.bit.STOPBITS = 0u;

    /* Polling only: SCI and FIFO interrupt sources remain disabled. */
    sci->SCICTL2.bit.TXINTENA = 0u;
    sci->SCICTL2.bit.RXBKINTENA = 0u;
    sci->SCICTL1.bit.RXERRINTENA = 0u;

    /* Enable the SCI FIFO with no transmit delay and no autobaud. */
    sci->SCIFFCT.bit.FFTXDLY = 0u;
    sci->SCIFFCT.bit.CDC = 0u;
    sci->SCIFFCT.bit.ABD = 0u;
    sci->SCIFFTX.bit.TXFFIENA = 0u;
    sci->SCIFFTX.bit.TXFFINTCLR = 1u;
    sci->SCIFFTX.bit.SCIFFENA = 1u;
    sci->SCIFFTX.bit.TXFIFORESET = 1u;
    sci->SCIFFTX.bit.SCIRST = 1u;
    sci->SCIFFRX.bit.RXFFIENA = 0u;
    sci->SCIFFRX.bit.RXFFINTCLR = 1u;
    sci->SCIFFRX.bit.RXFFOVRCLR = 1u;
    sci->SCIFFRX.bit.RXFIFORESET = 1u;

    sci->SCICTL1.bit.RXENA = 1u;
    sci->SCICTL1.bit.TXENA = 1u;
    sci->SCICTL1.bit.SWRESET = 1u;
}

void f28377d_sci_lspclk_bringup(void)
{
    EALLOW;
    ClkCfgRegs.LOSPCP.all = F28377D_SCI_LOSPCP_VALUE;
    EDIS;
}

static void f28377d_sci_configure_descriptors(
    const F28377dSciDescriptorCollection *descriptors)
{
    Uint16 index;

    for (index = 0u; index < descriptors->count; index++)
    {
        const F28377dSciDescriptor *descriptor =
            &descriptors->items[index];

        f28377d_sci_configure_pins(descriptor);
        f28377d_sci_configure_peripheral(descriptor);
    }
}

int16 f28377d_sci_platform_init(
    const F28377dSciDescriptorCollection *descriptors)
{
    /* Validate the complete collection before touching any hardware. */
    if (f28377d_sci_config_is_valid(descriptors) != 0)
        return -1;

    f28377d_sci_configure_descriptors(descriptors);
    return 0;
}
#endif /* PIL_PLATFORM_HAS_SCI */



int16 Pil_PlatformInit(void)
{
    if (f28377d_timer2_init() != 0)
        return (int16)PIL_PLATFORM_ERROR_TIMER_INIT;

#if PIL_PLATFORM_HAS_W5300
    if (f28377d_platform_config.use_w5300 != 0u)
    {
        int16 result = f28377d_w5300_device_init();
        if (result != 0) return result;
    }
#endif

#if PIL_PLATFORM_HAS_SCI
    if (f28377d_platform_config.sci_descriptors.count != 0u)
    {
        if (f28377d_sci_config_is_valid(
                &f28377d_platform_config.sci_descriptors) != 0)
            return (int16)PIL_PLATFORM_ERROR_SCI_INIT;

        f28377d_sci_lspclk_bringup();
        f28377d_sci_configure_descriptors(
            &f28377d_platform_config.sci_descriptors);
    }
#endif

    platform_generation++;
    if (platform_generation == 0u)
        platform_generation = 1u;

    return (int16)PIL_PLATFORM_OK;
}

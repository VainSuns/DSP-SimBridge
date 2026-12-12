#include "f28377d_sci.h"

/* Generated configuration is validated before use; diagnose caller errors in debug. */
#ifdef _DEBUG
#include <assert.h>
#define F28377D_SCI_ASSERT(condition) assert(condition)
#else
#define F28377D_SCI_ASSERT(condition) ((void)0)
#endif

#define F28377D_SCI_TX_FIFO_DEPTH 16u

static Uint16 f28377d_sci_ctrl_rx_level(
    F28377dSciCtrlTxActiveLevel active_level)
{
    return (active_level == F28377D_SCI_CTRL_TX_ACTIVE_HIGH) ? 0u : 1u;
}

static Uint16 f28377d_sci_ctrl_tx_level(
    F28377dSciCtrlTxActiveLevel active_level)
{
    return (active_level == F28377D_SCI_CTRL_TX_ACTIVE_HIGH) ? 1u : 0u;
}

static Uint16 f28377d_sci_has_ctrl(
    const F28377dSciDescriptor *config)
{
    F28377D_SCI_ASSERT(config != 0);
    return config->ctrl.gpio != F28377D_SCI_NO_CTRL_GPIO;
}

static volatile struct SCI_REGS *f28377d_sci_registers(
    F28377dSciModule module)
{
    F28377D_SCI_ASSERT((Uint32)module <= (Uint32)F28377D_SCI_MODULE_D);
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

static void f28377d_sci_clear_tx_pending(
    F28377dSciChannelRuntime *runtime)
{
    runtime->software_pending = 0u;
    runtime->tx_pending_data_words = 0;
    runtime->tx_pending_total_octets = 0u;
    runtime->tx_pending_queued_octets = 0u;
}

static void f28377d_sci_reset_software_runtime(
    F28377dSciChannel *channel)
{
    const F28377dSciDescriptor *config;

    config = channel->hardware_config;
    channel->runtime.rx_staging_octet = 0u;
    channel->runtime.rx_staging_valid = 0u;
    f28377d_sci_clear_tx_pending(&channel->runtime);
    channel->runtime.ctrl_tx_active = 0u;

    /* PlatformInit owns PinMux/pad configuration; cleanup only drives RX. */
    if (f28377d_sci_has_ctrl(config) != 0u)
    {
        GPIO_WritePin(config->ctrl.gpio,
                      f28377d_sci_ctrl_rx_level(
                          config->ctrl.tx_active_level));
    }
}

static void f28377d_sci_session_cleanup(
    F28377dSciChannel *channel)
{
    const F28377dSciDescriptor *config;
    volatile struct SCI_REGS *sci;

    F28377D_SCI_ASSERT(channel != 0 && channel->hardware_config != 0);
    config = channel->hardware_config;
    f28377d_sci_reset_software_runtime(channel);

    sci = f28377d_sci_registers(config->module);

    /* SWRESET clears the latched SCI RX error without reconfiguring format. */
    sci->SCICTL1.bit.SWRESET = 0u;
    sci->SCIFFRX.bit.RXFFOVRCLR = 1u;
    sci->SCIFFRX.bit.RXFIFORESET = 0u;
    sci->SCIFFTX.bit.TXFIFORESET = 0u;
    sci->SCIFFRX.bit.RXFIFORESET = 1u;
    sci->SCIFFTX.bit.TXFIFORESET = 1u;
    sci->SCICTL1.bit.SWRESET = 1u;
}

static Uint16 f28377d_sci_has_rx_error(
    volatile struct SCI_REGS *sci)
{
    F28377D_SCI_ASSERT(sci != 0);
    return (sci->SCIRXST.bit.RXERROR != 0u) ||
        (sci->SCIFFRX.bit.RXFFOVF != 0u);
}

static void f28377d_sci_close_after_error(
    F28377dSciChannel *channel)
{
    f28377d_sci_session_cleanup(channel);
    channel->runtime.connection_state = PIL_IODEVICE_CONNECTION_CLOSED;
    channel->runtime.session_cleanup_done = 1u;
}

static Uint16 f28377d_sci_read_octet(
    volatile struct SCI_REGS *sci)
{
    return (Uint16)(sci->SCIRXBUF.all & 0x00FFu);
}

void f28377d_sci_channel_init(F28377dSciChannel *channel)
{
    if (channel == 0)
        return;

    F28377D_SCI_ASSERT(channel->hardware_config != 0);
    channel->runtime.connection_state =
        PIL_IODEVICE_CONNECTION_CLOSED;
    channel->runtime.session_cleanup_done = 0u;
    f28377d_sci_reset_software_runtime(channel);
}



static void open_channel(void *channel_ref)
{
    F28377dSciChannel *channel =
        (F28377dSciChannel *)channel_ref;

    F28377D_SCI_ASSERT(channel != 0 &&
        channel->runtime.connection_state == PIL_IODEVICE_CONNECTION_CLOSED);

    channel->runtime.connection_state = PIL_IODEVICE_CONNECTION_OPEN;
}

static void listen_channel(void *channel_ref)
{
    F28377dSciChannel *channel =
        (F28377dSciChannel *)channel_ref;

    F28377D_SCI_ASSERT(channel != 0 &&
        channel->runtime.connection_state == PIL_IODEVICE_CONNECTION_OPEN);

    if (channel->runtime.session_cleanup_done == 0u)
    {
        f28377d_sci_session_cleanup(channel);
        channel->runtime.session_cleanup_done = 1u;
    }
    channel->runtime.connection_state =
        PIL_IODEVICE_CONNECTION_LISTENING;
}

static Pil_IoConnectionState get_connection_state(
    void *channel_ref)
{
    F28377dSciChannel *channel =
        (F28377dSciChannel *)channel_ref;
    volatile struct SCI_REGS *sci;

    F28377D_SCI_ASSERT(channel != 0 && channel->hardware_config != 0);

    switch (channel->runtime.connection_state)
    {
    case PIL_IODEVICE_CONNECTION_CLOSED:
    case PIL_IODEVICE_CONNECTION_OPEN:
    case PIL_IODEVICE_CONNECTION_CONNECTED:
        return channel->runtime.connection_state;
    case PIL_IODEVICE_CONNECTION_LISTENING:
        sci = f28377d_sci_registers(channel->hardware_config->module);
        if (f28377d_sci_has_rx_error(sci) != 0u)
        {
            f28377d_sci_close_after_error(channel);
            return PIL_IODEVICE_CONNECTION_ERROR;
        }
        if (sci->SCIFFRX.bit.RXFFST != 0u)
        {
            channel->runtime.connection_state =
                PIL_IODEVICE_CONNECTION_CONNECTED;
            return PIL_IODEVICE_CONNECTION_CONNECTED;
        }
        return PIL_IODEVICE_CONNECTION_LISTENING;
    default:
        f28377d_sci_close_after_error(channel);
        return PIL_IODEVICE_CONNECTION_ERROR;
    }
}

static int32 receive(void *channel_ref, Uint16 *data_words,
                     Uint32 capacity_octets)
{
    F28377dSciChannel *channel =
        (F28377dSciChannel *)channel_ref;
    const F28377dSciDescriptor *config;
    volatile struct SCI_REGS *sci;
    Uint32 produced_octets = 0u;
    Uint16 available_octets;
    Uint16 first_octet;
    Uint16 second_octet;

    F28377D_SCI_ASSERT(channel != 0 && channel->hardware_config != 0 &&
        channel->runtime.connection_state == PIL_IODEVICE_CONNECTION_CONNECTED &&
        (capacity_octets & 1u) == 0u);

    config = channel->hardware_config;

    if ((f28377d_sci_has_ctrl(config) != 0u) &&
        (channel->runtime.ctrl_tx_active != 0u))
    {
        f28377d_sci_close_after_error(channel);
        return -1;
    }

    sci = f28377d_sci_registers(config->module);
    if (f28377d_sci_has_rx_error(sci) != 0u)
    {
        f28377d_sci_close_after_error(channel);
        return -1;
    }
    if (capacity_octets == 0u)
        return 0;
    F28377D_SCI_ASSERT(data_words != 0);

    available_octets = sci->SCIFFRX.bit.RXFFST;

    if ((channel->runtime.rx_staging_valid != 0u) &&
        (available_octets != 0u))
    {
        first_octet = (Uint16)(channel->runtime.rx_staging_octet & 0x00FFu);
        second_octet = f28377d_sci_read_octet(sci);
        data_words[0] = (Uint16)(first_octet | (second_octet << 8));
        channel->runtime.rx_staging_valid = 0u;
        available_octets--;
        produced_octets = 2u;
    }

    while ((available_octets >= 2u) &&
           ((produced_octets + 2u) <= capacity_octets))
    {
        first_octet = f28377d_sci_read_octet(sci);
        second_octet = f28377d_sci_read_octet(sci);
        data_words[produced_octets / 2u] =
            (Uint16)(first_octet | (second_octet << 8));
        available_octets -= 2u;
        produced_octets += 2u;
    }

    if ((available_octets != 0u) && (produced_octets < capacity_octets))
    {
        F28377D_SCI_ASSERT(channel->runtime.rx_staging_valid == 0u);
        channel->runtime.rx_staging_octet =
            f28377d_sci_read_octet(sci);
        channel->runtime.rx_staging_valid = 1u;
    }

    return (int32)produced_octets;
}

static int32 send(void *channel_ref, const Uint16 *data_words,
                  Uint32 count_octets)
{
    F28377dSciChannel *channel =
        (F28377dSciChannel *)channel_ref;
    const F28377dSciDescriptor *config;
    volatile struct SCI_REGS *sci;
    Uint16 has_ctrl;
    Uint16 fifo_occupied;
    Uint32 available_slots;
    Uint32 remaining_octets;
    Uint32 write_octets;
    Uint32 index;
    Uint32 wire_offset;
    Uint16 word;
    int32 completed_octets;

    F28377D_SCI_ASSERT(channel != 0 && channel->hardware_config != 0 &&
        channel->runtime.connection_state == PIL_IODEVICE_CONNECTION_CONNECTED);

    if (channel->runtime.software_pending != 0u)
    {
        if ((data_words != channel->runtime.tx_pending_data_words) ||
            (count_octets != channel->runtime.tx_pending_total_octets))
        {
            f28377d_sci_close_after_error(channel);
            return -1;
        }
        F28377D_SCI_ASSERT(channel->runtime.tx_pending_data_words != 0 &&
            channel->runtime.tx_pending_total_octets != 0u &&
            (channel->runtime.tx_pending_total_octets & 1u) == 0u &&
            channel->runtime.tx_pending_queued_octets <=
                channel->runtime.tx_pending_total_octets);
    }
    else
    {
        if (count_octets == 0u)
            return 0;
        F28377D_SCI_ASSERT(data_words != 0 && (count_octets & 1u) == 0u);
    }

    config = channel->hardware_config;
    has_ctrl = f28377d_sci_has_ctrl(config);

    if (channel->runtime.software_pending != 0u)
    {
        if (((has_ctrl != 0u) &&
             (channel->runtime.ctrl_tx_active != 1u)) ||
            ((has_ctrl == 0u) &&
             (channel->runtime.ctrl_tx_active != 0u)))
        {
            f28377d_sci_close_after_error(channel);
            return -1;
        }
    }
    else if (channel->runtime.ctrl_tx_active != 0u)
    {
        f28377d_sci_close_after_error(channel);
        return -1;
    }

    sci = f28377d_sci_registers(config->module);

    if (channel->runtime.software_pending == 0u)
    {
        channel->runtime.software_pending = 1u;
        channel->runtime.tx_pending_data_words = data_words;
        channel->runtime.tx_pending_total_octets = count_octets;
        channel->runtime.tx_pending_queued_octets = 0u;

        if (has_ctrl != 0u)
        {
            GPIO_WritePin(
                config->ctrl.gpio,
                f28377d_sci_ctrl_tx_level(
                    config->ctrl.tx_active_level));
            channel->runtime.ctrl_tx_active = 1u;
            return 0;
        }
    }

    fifo_occupied = sci->SCIFFTX.bit.TXFFST;
    if (fifo_occupied > F28377D_SCI_TX_FIFO_DEPTH)
    {
        f28377d_sci_close_after_error(channel);
        return -1;
    }

    if (channel->runtime.tx_pending_queued_octets ==
        channel->runtime.tx_pending_total_octets)
    {
        if ((fifo_occupied == 0u) &&
            (sci->SCICTL2.bit.TXEMPTY != 0u))
        {
            completed_octets =
                (int32)channel->runtime.tx_pending_total_octets;

            if (has_ctrl != 0u)
            {
                GPIO_WritePin(
                    config->ctrl.gpio,
                    f28377d_sci_ctrl_rx_level(
                        config->ctrl.tx_active_level));
                channel->runtime.ctrl_tx_active = 0u;
            }
            f28377d_sci_clear_tx_pending(&channel->runtime);
            return completed_octets;
        }
        return 0;
    }

    available_slots = F28377D_SCI_TX_FIFO_DEPTH - fifo_occupied;
    remaining_octets = channel->runtime.tx_pending_total_octets -
        channel->runtime.tx_pending_queued_octets;
    write_octets = (available_slots < remaining_octets) ?
        available_slots : remaining_octets;

    /* One bounded pass: never wait for FIFO space or TXEMPTY. */
    for (index = 0u; index < write_octets; index++)
    {
        wire_offset = channel->runtime.tx_pending_queued_octets + index;
        word = channel->runtime.tx_pending_data_words[wire_offset / 2u];
        if ((wire_offset & 1u) == 0u)
            sci->SCITXBUF.all = (Uint16)(word & 0x00FFu);
        else
            sci->SCITXBUF.all = (Uint16)((word >> 8) & 0x00FFu);
    }

    channel->runtime.tx_pending_queued_octets += write_octets;
    return 0;
}

static int16 close_channel(void *channel_ref)
{
    F28377dSciChannel *channel =
        (F28377dSciChannel *)channel_ref;

    F28377D_SCI_ASSERT(channel != 0 && channel->hardware_config != 0);

    if ((channel->runtime.session_cleanup_done == 0u) ||
        (channel->runtime.connection_state !=
         PIL_IODEVICE_CONNECTION_CLOSED))
        f28377d_sci_session_cleanup(channel);
    channel->runtime.connection_state = PIL_IODEVICE_CONNECTION_CLOSED;
    channel->runtime.session_cleanup_done = 1u;
    return 1;
}

/* Fold device-specific opening/listening into one bounded transport step. */
static int16 transport_open(void *ref)
{
    Pil_IoConnectionState state;
    state = get_connection_state(ref);
    switch (state)
    {
    case PIL_IODEVICE_CONNECTION_CLOSED:
        open_channel(ref);
        return 0;
    case PIL_IODEVICE_CONNECTION_OPEN:
        listen_channel(ref);
        return 0;
    case PIL_IODEVICE_CONNECTION_LISTENING:
        return 0;
    case PIL_IODEVICE_CONNECTION_CONNECTED:
        return 1;
    case PIL_IODEVICE_CONNECTION_PEER_CLOSED:
        return PIL_IODEVICE_DISCONNECTED;
    default:
        return PIL_IODEVICE_ERROR;
    }
}

const Pil_IoDeviceOps f28377d_sci_iodevice_ops = {
    transport_open, receive, send, close_channel
};

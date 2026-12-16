/* Bounded W5300 socket operations for Pil. */

#include "f28377d_w5300_socket.h"
#include "pil_iodevice.h"

#ifdef _DEBUG
static int16 socket_is_valid(const F28377dW5300Socket *sk)
{
    if ((sk == 0) || (sk->sn >= F28377D_W5300_MAX_SOCK_NUM))
        return 0;
    if (((Uint32)sk->pending_command >
         (Uint32)F28377D_W5300_COMMAND_DUMMY_SEND) ||
        ((Uint32)sk->command_phase >
         (Uint32)F28377D_W5300_COMMAND_PHASE_WAIT_TARGET_STATE))
        return 0;
    if ((sk->udp_rx_datagram_active > 1u) ||
        (sk->udp_rx_residual_valid > 1u) ||
        ((sk->udp_rx_datagram_active == 0u) &&
         ((sk->udp_rx_data_remaining != 0u) ||
          (sk->udp_rx_residual_valid != 0u))))
        return 0;
    if ((sk->udp_rx_residual_valid != 0u) &&
        (sk->udp_rx_data_remaining == 0u))
        return 0;
    return (((sk->pending_command == F28377D_W5300_COMMAND_NONE) &&
             (sk->command_phase == F28377D_W5300_COMMAND_PHASE_IDLE)) ||
            ((sk->pending_command != F28377D_W5300_COMMAND_NONE) &&
             (sk->command_phase != F28377D_W5300_COMMAND_PHASE_IDLE))) ? 1 : 0;
}

#endif

static void clear_udp_rx_datagram(F28377dW5300Socket *sk)
{
    sk->udp_rx_datagram_active = 0u;
    sk->udp_rx_data_remaining = 0u;
    sk->udp_rx_residual_byte = 0u;
    sk->udp_rx_residual_valid = 0u;
}

static Uint16 udp_packet_info_u16(Uint16 dsp_word)
{
    return (Uint16)(((dsp_word & 0x00FFu) << 8) |
                    ((dsp_word >> 8) & 0x00FFu));
}

static void clear_socket_interrupts(Uint16 sn)
{
    f28377d_w5300_set_sn_ir(sn, 0x00FFu);
    f28377d_w5300_write16(IR, (Uint16)(1u << sn));
}

static void complete_pending(F28377dW5300Socket *sk)
{
    if (sk->pending_command == F28377D_W5300_COMMAND_RECV)
        clear_udp_rx_datagram(sk);
    sk->pending_command = F28377D_W5300_COMMAND_NONE;
    sk->command_phase = F28377D_W5300_COMMAND_PHASE_IDLE;
}

static int16 advance_target_state(F28377dW5300Socket *sk)
{
    Uint16 status = f28377d_w5300_get_sn_ssr(sk->sn);

    switch (sk->pending_command)
    {
    case F28377D_W5300_COMMAND_OPEN:
        if (status == SOCK_INIT)
        {
            complete_pending(sk);
            return 1;
        }
        return ((status == SOCK_CLOSED) || (status == SOCK_ARP)) ? 0 : -1;

    case F28377D_W5300_COMMAND_NATIVE_UDP_OPEN:
        if (status == SOCK_UDP)
        {
            complete_pending(sk);
            return 1;
        }
        return f28377d_w5300_is_socket_status(status) ? 0 : -1;

    case F28377D_W5300_COMMAND_LISTEN:
        if ((status == SOCK_LISTEN) || (status == SOCK_SYNRECV) ||
            (status == SOCK_ESTABLISHED) || (status == SOCK_CLOSE_WAIT))
        {
            complete_pending(sk);
            return 1;
        }
        /* A SYN may arrive before the first LISTEN completion poll.
         * Leave the command pending under its original deadline. */
        return (status == SOCK_INIT || !f28377d_w5300_is_socket_status(status)) ? 0 : -1;

    case F28377D_W5300_COMMAND_DISCONNECT:
        if (status == SOCK_CLOSED)
        {
            complete_pending(sk);
            return 1;
        }
        return ((status == SOCK_ESTABLISHED) ||
                (status == SOCK_CLOSE_WAIT) || (status == SOCK_FIN_WAIT) ||
                (status == SOCK_CLOSING) || (status == SOCK_TIME_WAIT) ||
                (status == SOCK_LAST_ACK)) ? 0 : -1;

    case F28377D_W5300_COMMAND_CLOSE:
        if (status == SOCK_CLOSED)
        {
            complete_pending(sk);
            return 1;
        }
        return f28377d_w5300_is_socket_status(status) ? 0 : -1;

    default:
        return -1;
    }
}

static int16 advance_pending(F28377dW5300Socket *sk)
{
    int16 result;

    if (sk->command_phase == F28377D_W5300_COMMAND_PHASE_WAIT_CR_CLEAR)
    {
        F28377D_W5300_ASSERT(sk->pending_command != F28377D_W5300_COMMAND_RECV ||
            !sk->udp_rx_datagram_active ||
            (sk->udp_rx_data_remaining == 0u && !sk->udp_rx_residual_valid));
        result = f28377d_w5300_poll_sn_cr(sk->sn);
        if (result <= 0)
            return result;
        if ((sk->pending_command == F28377D_W5300_COMMAND_SEND) ||
            (sk->pending_command == F28377D_W5300_COMMAND_RECV))
        {
            complete_pending(sk);
            return 1;
        }
        sk->command_phase = F28377D_W5300_COMMAND_PHASE_WAIT_TARGET_STATE;
        return 0;
    }
    F28377D_W5300_ASSERT(sk->command_phase == F28377D_W5300_COMMAND_PHASE_WAIT_TARGET_STATE);
    return advance_target_state(sk);
}

static int16 advance_for(F28377dW5300Socket *sk,
                         F28377dW5300PendingCommand requested)
{
    F28377dW5300PendingCommand pending = sk->pending_command;
    int16 result = advance_pending(sk);

    if (result < 0)
        return result;
    return ((result > 0) && (pending == requested)) ? 1 : 0;
}

int16 f28377d_w5300_socket_poll_open(F28377dW5300Socket *sk,
                                    Uint32 elapsed_us, Uint32 timeout_us)
{
    int16 result;
    F28377D_W5300_ASSERT(sk->pending_command == F28377D_W5300_COMMAND_OPEN ||
                         sk->pending_command == F28377D_W5300_COMMAND_LISTEN ||
                         sk->pending_command == F28377D_W5300_COMMAND_NATIVE_UDP_OPEN);
    result = advance_pending(sk);
    if (result != 0 || elapsed_us < timeout_us)
        return result;

    /* A delayed poll may first observe Sn_CR clear at the deadline. Check
     * the target state once before declaring a stalled command. */
    if (sk->command_phase == F28377D_W5300_COMMAND_PHASE_WAIT_TARGET_STATE &&
        advance_target_state(sk) > 0)
        return 1;
    return -1;
}

static void issue(F28377dW5300Socket *sk, Uint16 command,
                  F28377dW5300PendingCommand pending)
{
    f28377d_w5300_issue_sn_cr(sk->sn, command);
    sk->pending_command = pending;
    sk->command_phase = F28377D_W5300_COMMAND_PHASE_WAIT_CR_CLEAR;
}

int16 f28377d_w5300_socket_open(F28377dW5300Socket *sk, Uint16 protocol,
                               Uint16 port, Uint16 flags)
{
    if (protocol == Sn_MR_UDP)
    {
        F28377D_W5300_ASSERT(flags == 0u);
        return f28377d_w5300_socket_udp_open(sk, port);
    }
    F28377D_W5300_ASSERT(socket_is_valid(sk));
    if (sk->pending_command != F28377D_W5300_COMMAND_NONE)
        return advance_for(sk, F28377D_W5300_COMMAND_OPEN);

    clear_udp_rx_datagram(sk);
    clear_socket_interrupts(sk->sn);
    f28377d_w5300_write16(Sn_MR(sk->sn), (Uint16)(protocol | flags));
    if (protocol == Sn_MR_TCP)
    {
        f28377d_w5300_write16(Sn_TTLR(sk->sn), 128u);
        f28377d_w5300_write16(Sn_TOSR(sk->sn), 0u);
        f28377d_w5300_write16(Sn_IMR(sk->sn), 0x1Fu);
        f28377d_w5300_write16(Sn_PROTOR(sk->sn), 0x100u);
    }
    f28377d_w5300_write16(Sn_PORTR(sk->sn), port);
    issue(sk, Sn_CR_OPEN, F28377D_W5300_COMMAND_OPEN);
    return 0;
}

int16 f28377d_w5300_socket_udp_open(F28377dW5300Socket *sk, Uint16 port)
{
    F28377D_W5300_ASSERT(socket_is_valid(sk));
    if (sk->pending_command != F28377D_W5300_COMMAND_NONE)
        return advance_for(sk, F28377D_W5300_COMMAND_NATIVE_UDP_OPEN);

    clear_udp_rx_datagram(sk);
    clear_socket_interrupts(sk->sn);
    f28377d_w5300_write16(Sn_MR(sk->sn), Sn_MR_UDP);
    f28377d_w5300_write16(Sn_PORTR(sk->sn), port);
    issue(sk, Sn_CR_OPEN, F28377D_W5300_COMMAND_NATIVE_UDP_OPEN);
    return 0;
}

int16 f28377d_w5300_socket_listen(F28377dW5300Socket *sk)
{
    F28377D_W5300_ASSERT(socket_is_valid(sk));
    if (sk->pending_command != F28377D_W5300_COMMAND_NONE)
        return advance_for(sk, F28377D_W5300_COMMAND_LISTEN);
    clear_socket_interrupts(sk->sn);
    issue(sk, Sn_CR_LISTEN, F28377D_W5300_COMMAND_LISTEN);
    return 0;
}

int16 f28377d_w5300_socket_disconnect(F28377dW5300Socket *sk)
{
    F28377D_W5300_ASSERT(socket_is_valid(sk));
    if (sk->pending_command != F28377D_W5300_COMMAND_NONE)
        return advance_for(sk, F28377D_W5300_COMMAND_DISCONNECT);
    issue(sk, Sn_CR_DISCON, F28377D_W5300_COMMAND_DISCONNECT);
    return 0;
}

int16 f28377d_w5300_socket_take_pending(F28377dW5300Socket *sk)
{
    int16 result;

    F28377D_W5300_ASSERT(socket_is_valid(sk));
    if (sk->pending_command == F28377D_W5300_COMMAND_NONE)
        return 1;
    if (sk->command_phase == F28377D_W5300_COMMAND_PHASE_WAIT_CR_CLEAR)
    {
        result = f28377d_w5300_poll_sn_cr(sk->sn);
        if (result <= 0)
            return result;
    }
    else {
        F28377D_W5300_ASSERT(sk->command_phase == F28377D_W5300_COMMAND_PHASE_WAIT_TARGET_STATE);
    }
    complete_pending(sk);
    return 1;
}

int16 f28377d_w5300_socket_check_close_erratum(
    F28377dW5300Socket *sk, Uint16 *needed)
{
    Uint16 mode;
    Uint32 free_octets;

    F28377D_W5300_ASSERT(socket_is_valid(sk) && needed != 0 && sk->tx_mem_size != 0u &&
        sk->pending_command == F28377D_W5300_COMMAND_NONE);
    mode = f28377d_w5300_get_sn_mr(sk->sn);
    if (f28377d_w5300_get_sn_tx_fsr(sk->sn, &free_octets) < 0)
        return 0;
    *needed = ((((mode & F28377D_W5300_SN_MR_PROTOCOL_MASK) == Sn_MR_TCP) &&
                (free_octets != sk->tx_mem_size)) ? 1u : 0u);
    return 1;
}

int16 f28377d_w5300_socket_dummy_tx_ready(F28377dW5300Socket *sk)
{
    Uint32 free_octets;

    F28377D_W5300_ASSERT(socket_is_valid(sk) &&
        sk->pending_command == F28377D_W5300_COMMAND_NONE);
    if (f28377d_w5300_get_sn_tx_fsr(sk->sn, &free_octets) < 0)
        return 0;
    return (free_octets >= 1u) ? 1 : 0;
}

void f28377d_w5300_socket_issue_udp_open(F28377dW5300Socket *sk, Uint16 port)
{
    F28377D_W5300_ASSERT(socket_is_valid(sk) &&
        sk->pending_command == F28377D_W5300_COMMAND_NONE);
    clear_socket_interrupts(sk->sn);
    f28377d_w5300_write16(Sn_MR(sk->sn), Sn_MR_UDP);
    f28377d_w5300_write16(Sn_PORTR(sk->sn), port);
    issue(sk, Sn_CR_OPEN, F28377D_W5300_COMMAND_UDP_OPEN);
}

void f28377d_w5300_socket_issue_dummy_send(F28377dW5300Socket *sk,
                                        Uint32 ip, Uint16 port)
{
    static const Uint16 dummy_word = 0u;

    F28377D_W5300_ASSERT(socket_is_valid(sk) &&
        sk->pending_command == F28377D_W5300_COMMAND_NONE);
    f28377d_w5300_write16(Sn_DIPR(sk->sn), (Uint16)(ip >> 16));
    f28377d_w5300_write16(Sn_DIPR2(sk->sn), (Uint16)ip);
    f28377d_w5300_write16(Sn_DPORTR(sk->sn), port);
    f28377d_w5300_set_sn_ir(sk->sn, Sn_IR_SENDOK | Sn_IR_TIMEOUT);
    f28377d_w5300_write_stream(sk->sn, &dummy_word, 1u);
    f28377d_w5300_set_sn_tx_wrsr(sk->sn, 1u);
    issue(sk, Sn_CR_SEND, F28377D_W5300_COMMAND_DUMMY_SEND);
}

void f28377d_w5300_socket_issue_close(F28377dW5300Socket *sk)
{
    F28377D_W5300_ASSERT(socket_is_valid(sk) &&
        sk->pending_command == F28377D_W5300_COMMAND_NONE);

    clear_udp_rx_datagram(sk);
    clear_socket_interrupts(sk->sn);
    issue(sk, Sn_CR_CLOSE, F28377D_W5300_COMMAND_CLOSE);
}

int16 f28377d_w5300_socket_poll_close_command(
    F28377dW5300Socket *sk, F28377dW5300PendingCommand expected)
{
    int16 result;

    F28377D_W5300_ASSERT(socket_is_valid(sk) && sk->pending_command == expected &&
        sk->command_phase == F28377D_W5300_COMMAND_PHASE_WAIT_CR_CLEAR);
    (void)expected;
    result = f28377d_w5300_poll_sn_cr(sk->sn);
    if (result > 0)
        sk->command_phase = F28377D_W5300_COMMAND_PHASE_WAIT_TARGET_STATE;
    return result;
}

void f28377d_w5300_socket_complete_close_command(
    F28377dW5300Socket *sk, F28377dW5300PendingCommand expected)
{
    F28377D_W5300_ASSERT(socket_is_valid(sk) && sk->pending_command == expected &&
        sk->command_phase == F28377D_W5300_COMMAND_PHASE_WAIT_TARGET_STATE);
    (void)expected;
    complete_pending(sk);
}

static int16 tcp_disconnected(Uint16 status)
{
    return status == SOCK_CLOSED || status == SOCK_FIN_WAIT ||
        status == SOCK_CLOSING || status == SOCK_TIME_WAIT || status == SOCK_LAST_ACK;
}

#if __TI_COMPILER_VERSION__ >= 15009000
    #pragma CODE_SECTION(f28377d_w5300_socket_send, ".TI.ramfunc");
#else
    #pragma CODE_SECTION(f28377d_w5300_socket_send, "ramfuncs");
#endif
int32 f28377d_w5300_socket_send(F28377dW5300Socket *sk,
                               const Uint16 *data_words,
                               Uint32 wire_byte_count)
{
    Uint16 status;
    Uint32 free_size;
    Uint32 chunk;

    if (wire_byte_count == 0u)
        return 0;
    F28377D_W5300_ASSERT(sk != 0 && data_words != 0 && (wire_byte_count & 1u) == 0u &&
        sk->pending_command == F28377D_W5300_COMMAND_NONE &&
        sk->command_phase == F28377D_W5300_COMMAND_PHASE_IDLE);

    status = f28377d_w5300_get_sn_ssr(sk->sn);
    if ((status != SOCK_ESTABLISHED) && (status != SOCK_CLOSE_WAIT))
        return tcp_disconnected(status) ? PIL_IODEVICE_DISCONNECTED : 0;
    if (f28377d_w5300_get_sn_tx_fsr(sk->sn, &free_size) < 0)
        return -1;

    chunk = wire_byte_count;
    if (chunk > free_size) chunk = free_size;
    if (chunk > sk->tx_mem_size) chunk = sk->tx_mem_size;
    chunk &= ~1u;
    if (chunk == 0u)
        return 0;

    f28377d_w5300_set_sn_ir(sk->sn, Sn_IR_SENDOK | Sn_IR_TIMEOUT);
    f28377d_w5300_write_stream(sk->sn, data_words, chunk);
    f28377d_w5300_set_sn_tx_wrsr(sk->sn, chunk);
    issue(sk, Sn_CR_SEND, F28377D_W5300_COMMAND_SEND);
    return (int32)chunk;
}

#if __TI_COMPILER_VERSION__ >= 15009000
    #pragma CODE_SECTION(f28377d_w5300_socket_udp_send, ".TI.ramfunc");
#else
    #pragma CODE_SECTION(f28377d_w5300_socket_udp_send, "ramfuncs");
#endif
int32 f28377d_w5300_socket_udp_send(F28377dW5300Socket *sk,
                                   Uint32 destination_ip,
                                   Uint16 destination_port,
                                   const Uint16 *data_words,
                                   Uint32 wire_byte_count)
{
    Uint16 status;
    Uint32 free_size;

    F28377D_W5300_ASSERT(sk != 0 &&
        sk->pending_command == F28377D_W5300_COMMAND_NONE);

    /* UDP owns its SEND transaction in the Channel, not in generic TCP state. */
    if (wire_byte_count == 0u)
        return 0;
    F28377D_W5300_ASSERT((wire_byte_count & 1u) == 0u && data_words != 0);

    status = f28377d_w5300_get_sn_ssr(sk->sn);
    if (status != SOCK_UDP)
        return 0;
    if (f28377d_w5300_get_sn_tx_fsr(sk->sn, &free_size) < 0)
        return -1;
    if (free_size < wire_byte_count)
        return 0;

    f28377d_w5300_write16(Sn_DIPR(sk->sn),
                         (Uint16)(destination_ip >> 16));
    f28377d_w5300_write16(Sn_DIPR2(sk->sn), (Uint16)destination_ip);
    f28377d_w5300_write16(Sn_DPORTR(sk->sn), destination_port);
    f28377d_w5300_set_sn_ir(sk->sn, Sn_IR_SENDOK | Sn_IR_TIMEOUT);
    f28377d_w5300_write_stream(sk->sn, data_words, wire_byte_count);
    f28377d_w5300_set_sn_tx_wrsr(sk->sn, wire_byte_count);
    f28377d_w5300_issue_sn_cr(sk->sn, Sn_CR_SEND);
    return (int32)wire_byte_count;
}

int16 f28377d_w5300_socket_advance_send_command(F28377dW5300Socket *sk)
{
    F28377D_W5300_ASSERT(sk != 0 && sk->pending_command == F28377D_W5300_COMMAND_SEND &&
        sk->command_phase == F28377D_W5300_COMMAND_PHASE_WAIT_CR_CLEAR);
    return advance_pending(sk);
}

int16 f28377d_w5300_socket_advance_recv_command(F28377dW5300Socket *sk)
{
    F28377D_W5300_ASSERT(sk != 0 && sk->pending_command == F28377D_W5300_COMMAND_RECV &&
        sk->command_phase == F28377D_W5300_COMMAND_PHASE_WAIT_CR_CLEAR);
    return advance_pending(sk);
}

int16 f28377d_w5300_socket_udp_rx_available(F28377dW5300Socket *sk)
{
    Uint16 status;
    Uint32 rx_size;

    F28377D_W5300_ASSERT(sk != 0);
    if (sk->pending_command != F28377D_W5300_COMMAND_NONE)
        return 0;

    status = f28377d_w5300_get_sn_ssr(sk->sn);
    if (status != SOCK_UDP)
        return 0;
    if (sk->udp_rx_datagram_active != 0u)
        return 1;
    if (f28377d_w5300_get_sn_rx_rsr(sk->sn, &rx_size) < 0)
        return -1;
    return (rx_size != 0u) ? 1 : 0;
}

int16 f28377d_w5300_socket_udp_read_packet_info(
    F28377dW5300Socket *sk, F28377dW5300UdpPacketInfo *packet_info)
{
    Uint16 packet_info_words[4];
    Uint32 rx_size;

    F28377D_W5300_ASSERT(sk != 0 && packet_info != 0);
    if (sk->pending_command != F28377D_W5300_COMMAND_NONE)
        return 0;
    F28377D_W5300_ASSERT(!sk->udp_rx_datagram_active);

    if (f28377d_w5300_get_sn_rx_rsr(sk->sn, &rx_size) < 0)
        return -1;
    if (rx_size < F28377D_W5300_UDP_PACKET_INFO_BYTES)
        return 0;

    f28377d_w5300_read_stream(sk->sn, packet_info_words,
                             F28377D_W5300_UDP_PACKET_INFO_BYTES);

    /* HAL returns low-byte-first DSP words; PACKET-INFO fields are network order. */
    packet_info->source_ip = ((Uint32)udp_packet_info_u16(packet_info_words[0])
                              << 16) |
                             (Uint32)udp_packet_info_u16(packet_info_words[1]);
    packet_info->source_port = udp_packet_info_u16(packet_info_words[2]);
    packet_info->data_size = udp_packet_info_u16(packet_info_words[3]);
    sk->udp_rx_datagram_active = 1u;
    sk->udp_rx_data_remaining = (Uint32)packet_info->data_size;
    return 1;
}

int32 f28377d_w5300_socket_udp_read_data(F28377dW5300Socket *sk,
                                        Uint16 *data_words,
                                        Uint32 wire_capacity_bytes)
{
    Uint16 status;
    Uint16 fifo_word;
    Uint16 fifo_byte;
    Uint32 remaining_before;
    Uint32 copy_size;
    Uint32 fifo_byte_count;
    Uint32 fifo_word_count;
    Uint32 word_index;
    Uint32 byte_index;
    Uint32 output_index;

    if (wire_capacity_bytes == 0u)
        return 0;
    F28377D_W5300_ASSERT(sk != 0 && data_words != 0);
    if (sk->pending_command != F28377D_W5300_COMMAND_NONE)
        return 0;
    if ((sk->udp_rx_datagram_active == 0u) ||
        (sk->udp_rx_data_remaining == 0u))
        return 0;

    status = f28377d_w5300_get_sn_ssr(sk->sn);
    if (status != SOCK_UDP)
        return 0;

    remaining_before = sk->udp_rx_data_remaining;
    copy_size = wire_capacity_bytes;
    if (copy_size > remaining_before)
        copy_size = remaining_before;

    /*
     * A residual byte is already the first byte of this read. Keep the
     * caller's DSP-native byte packing while filling the rest from complete
     * FIFO words. The word read below deliberately uses the HAL stream helper
     * so both FIFO-swap modes retain their existing mapping.
     */
    output_index = 0u;
    if (sk->udp_rx_residual_valid != 0u)
    {
        data_words[0] = (Uint16)(sk->udp_rx_residual_byte & 0x00FFu);
        sk->udp_rx_residual_byte = 0u;
        sk->udp_rx_residual_valid = 0u;
        output_index = 1u;
    }

    fifo_byte_count = copy_size - output_index;
    fifo_word_count = (fifo_byte_count + 1u) >> 1;
    for (word_index = 0u; word_index < fifo_word_count; word_index++)
    {
        fifo_word = 0u;
        f28377d_w5300_read_stream(sk->sn, &fifo_word, 2u);
        for (byte_index = 0u; byte_index < 2u; byte_index++)
        {
            fifo_byte = (byte_index == 0u) ?
                (Uint16)(fifo_word & 0x00FFu) :
                (Uint16)((fifo_word >> 8) & 0x00FFu);
            if (fifo_byte_count != 0u)
            {
                if ((output_index & 1u) == 0u)
                    data_words[output_index >> 1] = fifo_byte;
                else
                    data_words[output_index >> 1] =
                        (Uint16)(data_words[output_index >> 1] |
                                 (Uint16)(fifo_byte << 8));
                output_index++;
                fifo_byte_count--;
            }
            else if ((copy_size < remaining_before) &&
                     (sk->udp_rx_residual_valid == 0u))
            {
                /* The extra byte is still current-Datagram DATA, not padding. */
                sk->udp_rx_residual_byte = fifo_byte;
                sk->udp_rx_residual_valid = 1u;
            }
        }
    }

    sk->udp_rx_data_remaining -= copy_size;
    return (int32)copy_size;
}

int32 f28377d_w5300_socket_udp_drop_data(F28377dW5300Socket *sk)
{
    Uint16 status;
    Uint16 discard_word;
    Uint32 dropped_size;
    Uint32 physical_size;
    Uint32 word_index;
    Uint32 word_count;

    F28377D_W5300_ASSERT(sk != 0);
    if (sk->pending_command != F28377D_W5300_COMMAND_NONE)
        return 0;
    if (sk->udp_rx_datagram_active == 0u)
        return 0;

    status = f28377d_w5300_get_sn_ssr(sk->sn);
    if (status != SOCK_UDP)
        return 0;

    dropped_size = sk->udp_rx_data_remaining;
    physical_size = dropped_size;
    if (sk->udp_rx_residual_valid != 0u)
    {
        /* This byte was already read from the FIFO and is part of this DATA. */
        physical_size--;
        sk->udp_rx_residual_byte = 0u;
        sk->udp_rx_residual_valid = 0u;
    }
    word_count = (physical_size + 1u) >> 1;
    for (word_index = 0u; word_index < word_count; word_index++)
    {
        /* The count is known; each read consumes one current-Datagram word. */
        discard_word = 0u;
        f28377d_w5300_read_stream(sk->sn, &discard_word, 2u);
    }
    sk->udp_rx_data_remaining = 0u;
    return (int32)dropped_size;
}

int16 f28377d_w5300_socket_udp_commit_recv(F28377dW5300Socket *sk)
{
    Uint16 status;

    F28377D_W5300_ASSERT(sk != 0 && sk->udp_rx_datagram_active &&
        sk->udp_rx_data_remaining == 0u && !sk->udp_rx_residual_valid);
    if (sk->pending_command == F28377D_W5300_COMMAND_RECV)
        return f28377d_w5300_socket_advance_recv_command(sk);
    if (sk->pending_command != F28377D_W5300_COMMAND_NONE)
        return -1;

    status = f28377d_w5300_get_sn_ssr(sk->sn);
    if (status != SOCK_UDP)
        return -1;
    issue(sk, Sn_CR_RECV, F28377D_W5300_COMMAND_RECV);
    return 0;
}

#if __TI_COMPILER_VERSION__ >= 15009000
    #pragma CODE_SECTION(f28377d_w5300_socket_recv, ".TI.ramfunc");
#else
    #pragma CODE_SECTION(f28377d_w5300_socket_recv, "ramfuncs");
#endif
int32 f28377d_w5300_socket_recv(F28377dW5300Socket *sk, Uint16 *data_words,
                               Uint32 wire_capacity_bytes)
{
    Uint16 status;
    Uint32 rx_size;
    Uint32 copy_size;

    if (wire_capacity_bytes == 0u)
        return 0;
    F28377D_W5300_ASSERT(sk != 0 && data_words != 0 && (wire_capacity_bytes & 1u) == 0u);
    if (sk->pending_command == F28377D_W5300_COMMAND_NONE)
    {
        F28377D_W5300_ASSERT(sk->command_phase == F28377D_W5300_COMMAND_PHASE_IDLE);
    }
    else
    {
        F28377D_W5300_ASSERT(sk->command_phase != F28377D_W5300_COMMAND_PHASE_IDLE);
        return (advance_pending(sk) < 0) ? -1 : 0;
    }

    status = f28377d_w5300_get_sn_ssr(sk->sn);
    if ((status != SOCK_ESTABLISHED) && (status != SOCK_CLOSE_WAIT))
        return tcp_disconnected(status) ? PIL_IODEVICE_DISCONNECTED : 0;
    if (f28377d_w5300_get_sn_rx_rsr(sk->sn, &rx_size) < 0)
        return -1;

    copy_size = rx_size;
    if (copy_size > wire_capacity_bytes) copy_size = wire_capacity_bytes;
    if (copy_size > sk->rx_mem_size) copy_size = sk->rx_mem_size;
    copy_size &= ~1u;
    if (copy_size == 0u)
        return status == SOCK_CLOSE_WAIT ? PIL_IODEVICE_DISCONNECTED : 0;

    f28377d_w5300_read_stream(sk->sn, data_words, copy_size);
    issue(sk, Sn_CR_RECV, F28377D_W5300_COMMAND_RECV);
    return (int32)copy_size;
}

#include "f28377d_w5300_channel.h"
#include "f28377d_platform.h"
#include "f28377d_w5300_hal.h"

#define F28377D_W5300_ERRATUM_DUMMY_IP   0x00000001u
#define F28377D_W5300_ERRATUM_DUMMY_PORT 5000u
/* Allow ARP timeout plus one polling interval for the dummy SEND only. */
#define F28377D_W5300_DUMMY_SEND_TIMEOUT_US \
    (100UL * F28377D_W5300_RTR * (F28377D_W5300_RCR + 2u))

static void reset_runtime(F28377dW5300Channel *channel)
{
    channel->connected = 0u;
    channel->socket.pending_command = F28377D_W5300_COMMAND_NONE;
    channel->socket.command_phase = F28377D_W5300_COMMAND_PHASE_IDLE;
    channel->send_state = F28377D_W5300_SEND_IDLE;
    channel->pending_octets = 0u;
    channel->faulted = 0u;
    channel->close_state = F28377D_W5300_CLOSE_IDLE;
    channel->command_start_us = 0u;
    channel->waiting_for_status = 0u;
}

static void sync_platform_generation(F28377dW5300Channel *channel)
{
    Uint32 generation = f28377d_platform_generation();

    if (generation != channel->observed_platform_generation)
    {
        reset_runtime(channel);
        channel->observed_platform_generation = generation;
    }
}

static int32 receive(void *channel_ref, Uint16 *data_words,
                     Uint32 capacity_octets)
{
    F28377dW5300Channel *channel = (F28377dW5300Channel *)channel_ref;

    F28377D_W5300_ASSERT(channel->close_state == F28377D_W5300_CLOSE_IDLE || channel->faulted);
    if (channel->faulted) return -1;
    return f28377d_w5300_socket_recv(&channel->socket, data_words, capacity_octets);
}

static int32 send(void *channel_ref, const Uint16 *data_words,
                  Uint32 count_octets)
{
    F28377dW5300Channel *channel = (F28377dW5300Channel *)channel_ref;
    Uint32 completed_octets;
    int32 submitted_octets;
    Uint16 status;
    Uint16 ir;
    Uint16 clear_mask;

    F28377D_W5300_ASSERT(channel->close_state == F28377D_W5300_CLOSE_IDLE || channel->faulted);
    if (channel->faulted) return -1;
    if (channel->send_state == F28377D_W5300_SEND_PENDING)
    {
        F28377D_W5300_ASSERT(channel->pending_octets != 0u &&
                             (channel->pending_octets & 1u) == 0u);

        if (channel->socket.pending_command == F28377D_W5300_COMMAND_SEND)
        {
            f28377d_w5300_socket_advance_send_command(&channel->socket);
            return 0;
        }
        if (channel->socket.pending_command != F28377D_W5300_COMMAND_NONE)
            goto send_error;

        status = f28377d_w5300_get_sn_ssr(channel->socket.sn);
        ir = f28377d_w5300_get_sn_ir(channel->socket.sn);
        clear_mask = ir & (Sn_IR_SENDOK | Sn_IR_TIMEOUT);
        if ((ir & Sn_IR_TIMEOUT) != 0u)
        {
            f28377d_w5300_set_sn_ir(channel->socket.sn, clear_mask);
            goto send_error;
        }
        if ((status != SOCK_ESTABLISHED) && (status != SOCK_CLOSE_WAIT))
        {
            if (status == SOCK_CLOSED || status == SOCK_FIN_WAIT ||
                status == SOCK_CLOSING || status == SOCK_TIME_WAIT ||
                status == SOCK_LAST_ACK) goto send_disconnected;
            goto send_error;
        }
        if ((ir & Sn_IR_SENDOK) == 0u)
            return 0;

        completed_octets = channel->pending_octets;
        f28377d_w5300_set_sn_ir(channel->socket.sn, Sn_IR_SENDOK);
        channel->send_state = F28377D_W5300_SEND_IDLE;
        channel->pending_octets = 0u;
        return (int32)completed_octets;
    }

    F28377D_W5300_ASSERT(channel->send_state == F28377D_W5300_SEND_IDLE &&
                         channel->pending_octets == 0u);

    if (channel->socket.pending_command == F28377D_W5300_COMMAND_RECV)
    {
        f28377d_w5300_socket_advance_recv_command(&channel->socket);
        return 0;
    }
    if (channel->socket.pending_command != F28377D_W5300_COMMAND_NONE)
        goto send_error;

    submitted_octets = f28377d_w5300_socket_send(&channel->socket, data_words,
                                                 count_octets);
    if (submitted_octets <= 0)
        return submitted_octets;
    F28377D_W5300_ASSERT(((Uint32)submitted_octets & 1u) == 0u &&
                         (Uint32)submitted_octets <= count_octets);

    channel->pending_octets = (Uint32)submitted_octets;
    channel->send_state = F28377D_W5300_SEND_PENDING;
    return 0;

send_disconnected:
    channel->send_state = F28377D_W5300_SEND_IDLE;
    channel->pending_octets = 0u;
    return PIL_IODEVICE_DISCONNECTED;

send_error:
    channel->send_state = F28377D_W5300_SEND_IDLE;
    channel->pending_octets = 0u;
    return -1;
}

static int16 close_fault(F28377dW5300Channel *channel)
{
    channel->faulted = 1u;
    channel->close_state = F28377D_W5300_CLOSE_FAULTED;
    channel->send_state = F28377D_W5300_SEND_IDLE;
    channel->pending_octets = 0u;
    return -1;
}

static int16 close_done(F28377dW5300Channel *channel)
{
    reset_runtime(channel);
    return 1;
}

static int16 close_channel(void *channel_ref)
{
    F28377dW5300Channel *channel = (F28377dW5300Channel *)channel_ref;
    int16 result;
    Uint16 status;
    Uint16 ir;
    Uint16 needed;
    Uint16 expired;
    Uint32 now;
    Uint32 timeout_us;

    sync_platform_generation(channel);
    if (channel->faulted != 0u)
        return -1;
    F28377D_W5300_ASSERT(channel->socket.sn < F28377D_W5300_MAX_SOCK_NUM &&
        channel->time_us != 0 && channel->command_timeout_us != 0u &&
        channel->command_timeout_us < 0x80000000u);

    now = channel->time_us();
    if (channel->close_state == F28377D_W5300_CLOSE_IDLE)
    {
        channel->command_start_us = now;
        if ((channel->socket.pending_command == F28377D_W5300_COMMAND_NONE) &&
            (f28377d_w5300_get_sn_ssr(channel->socket.sn) == SOCK_CLOSED))
            return close_done(channel);
        channel->send_state = F28377D_W5300_SEND_IDLE;
        channel->pending_octets = 0u;
        channel->close_state =
            (channel->socket.pending_command == F28377D_W5300_COMMAND_NONE) ?
            F28377D_W5300_CLOSE_CHECK_ERRATUM :
            F28377D_W5300_CLOSE_WAIT_EXISTING_CR;
        return 0;
    }
    timeout_us = channel->command_timeout_us;
    if (channel->socket.pending_command == F28377D_W5300_COMMAND_DUMMY_SEND &&
        timeout_us < F28377D_W5300_DUMMY_SEND_TIMEOUT_US)
        timeout_us = F28377D_W5300_DUMMY_SEND_TIMEOUT_US;
    expired = (now - channel->command_start_us >= timeout_us);
    if (expired &&
        channel->socket.pending_command != F28377D_W5300_COMMAND_DUMMY_SEND)
    {
        /* A late poll may find CLOSE already complete. */
        if (f28377d_w5300_poll_sn_cr(channel->socket.sn) > 0 &&
            f28377d_w5300_get_sn_ssr(channel->socket.sn) == SOCK_CLOSED)
            return close_done(channel);
        return close_fault(channel);
    }

    switch (channel->close_state)
    {
    case F28377D_W5300_CLOSE_WAIT_EXISTING_CR:
        result = f28377d_w5300_socket_take_pending(&channel->socket);
        if (result > 0)
            channel->close_state = F28377D_W5300_CLOSE_CHECK_ERRATUM;
        return 0;

    case F28377D_W5300_CLOSE_CHECK_ERRATUM:
        result = f28377d_w5300_socket_check_close_erratum(&channel->socket,
                                                         &needed);
        if (result == 0)
            return 0;
        channel->close_state = needed ?
            F28377D_W5300_CLOSE_UDP_OPEN_ISSUE :
            F28377D_W5300_CLOSE_CLOSE_ISSUE;
        return 0;

    case F28377D_W5300_CLOSE_UDP_OPEN_ISSUE:
        f28377d_w5300_socket_issue_udp_open(
                &channel->socket, F28377D_W5300_ERRATUM_DUMMY_PORT);
        channel->close_state = F28377D_W5300_CLOSE_UDP_OPEN_WAIT_CR;
        return 0;

    case F28377D_W5300_CLOSE_UDP_OPEN_WAIT_CR:
        result = f28377d_w5300_socket_poll_close_command(
            &channel->socket, F28377D_W5300_COMMAND_UDP_OPEN);
        if (result > 0)
            channel->close_state = F28377D_W5300_CLOSE_UDP_OPEN_WAIT_STATE;
        return 0;

    case F28377D_W5300_CLOSE_UDP_OPEN_WAIT_STATE:
        status = f28377d_w5300_get_sn_ssr(channel->socket.sn);
        if (status == SOCK_UDP)
        {
            f28377d_w5300_socket_complete_close_command(
                    &channel->socket, F28377D_W5300_COMMAND_UDP_OPEN);
            channel->close_state = F28377D_W5300_CLOSE_DUMMY_WAIT_TX_SPACE;
        }
        else if (!f28377d_w5300_is_socket_status(status))
            return close_fault(channel);
        return 0;

    case F28377D_W5300_CLOSE_DUMMY_WAIT_TX_SPACE:
        result = f28377d_w5300_socket_dummy_tx_ready(&channel->socket);
        if (result > 0)
            channel->close_state = F28377D_W5300_CLOSE_DUMMY_SEND_ISSUE;
        return 0;

    case F28377D_W5300_CLOSE_DUMMY_SEND_ISSUE:
        channel->command_start_us = now;
        f28377d_w5300_socket_issue_dummy_send(
                &channel->socket, F28377D_W5300_ERRATUM_DUMMY_IP,
                F28377D_W5300_ERRATUM_DUMMY_PORT);
        channel->close_state = F28377D_W5300_CLOSE_DUMMY_SEND_WAIT_CR;
        return 0;

    case F28377D_W5300_CLOSE_DUMMY_SEND_WAIT_CR:
        result = f28377d_w5300_socket_poll_close_command(
            &channel->socket, F28377D_W5300_COMMAND_DUMMY_SEND);
        if (result <= 0)
            return expired ? close_fault(channel) : 0;
        channel->close_state = F28377D_W5300_CLOSE_DUMMY_SEND_WAIT_RESULT;
        if (!expired)
            return 0;
        /* Fall through to check the result on this last poll. */

    case F28377D_W5300_CLOSE_DUMMY_SEND_WAIT_RESULT:
        status = f28377d_w5300_get_sn_ssr(channel->socket.sn);
        if (status == SOCK_CLOSED)
            return close_done(channel);
        if (!f28377d_w5300_is_socket_status(status))
            return close_fault(channel);
        ir = f28377d_w5300_get_sn_ir(channel->socket.sn);
        ir &= (Sn_IR_SENDOK | Sn_IR_TIMEOUT);
        if (ir != 0u)
        {
            f28377d_w5300_set_sn_ir(channel->socket.sn, ir);
            f28377d_w5300_socket_complete_close_command(
                    &channel->socket, F28377D_W5300_COMMAND_DUMMY_SEND);
            channel->command_start_us = now;
            channel->close_state = F28377D_W5300_CLOSE_CLOSE_ISSUE;
        }
        else if (expired)
            return close_fault(channel);
        return 0;

    case F28377D_W5300_CLOSE_CLOSE_ISSUE:
        f28377d_w5300_socket_issue_close(&channel->socket);
        channel->close_state = F28377D_W5300_CLOSE_CLOSE_WAIT_CR;
        return 0;

    case F28377D_W5300_CLOSE_CLOSE_WAIT_CR:
        result = f28377d_w5300_socket_poll_close_command(
            &channel->socket, F28377D_W5300_COMMAND_CLOSE);
        if (result > 0)
            channel->close_state = F28377D_W5300_CLOSE_CLOSE_WAIT_STATE;
        return 0;

    case F28377D_W5300_CLOSE_CLOSE_WAIT_STATE:
        status = f28377d_w5300_get_sn_ssr(channel->socket.sn);
        if (status == SOCK_CLOSED)
        {
            f28377d_w5300_socket_complete_close_command(
                    &channel->socket, F28377D_W5300_COMMAND_CLOSE);
            return close_done(channel);
        }
        if (!f28377d_w5300_is_socket_status(status))
            return close_fault(channel);
        return 0;

    default:
        return close_fault(channel);
    }
}

static int16 transport_open(void *ref)
{
    F28377dW5300Channel *channel = (F28377dW5300Channel *)ref;
    Uint16 status;
    F28377D_W5300_ASSERT(channel != 0);
    sync_platform_generation(channel);
    F28377D_W5300_ASSERT(channel->close_state == F28377D_W5300_CLOSE_IDLE || channel->faulted);
    /* close_fault already reported the error. Park this socket until
     * successful platform reinitialization changes its generation. */
    if (channel->faulted) return 0;
    if (channel->socket.pending_command != F28377D_W5300_COMMAND_NONE)
        return f28377d_w5300_socket_poll_open(&channel->socket,
            channel->time_us() - channel->command_start_us,
            channel->command_timeout_us) < 0 ? PIL_IODEVICE_ERROR : 0;
    status = f28377d_w5300_get_sn_ssr(channel->socket.sn);
    if (status != SOCK_ESTABLISHED) channel->connected = 0u;
    /* An unrecognized Sn_SSR (observed: 0x11) can pass between LISTEN
     * and ESTABLISHED. Do not abort the handshake on one sample. A stuck
     * status must still reach the existing close/recovery path. */
    if (!f28377d_w5300_is_socket_status(status))
    {
        Uint32 now = channel->time_us();
        if (!channel->waiting_for_status)
        {
            channel->waiting_for_status = 1u;
            channel->command_start_us = now;
        }
        return now - channel->command_start_us >= channel->command_timeout_us
            ? PIL_IODEVICE_ERROR : 0;
    }
    channel->waiting_for_status = 0u;
    switch (status)
    {
    case SOCK_CLOSED:
        channel->command_start_us = channel->time_us();
        return f28377d_w5300_socket_open(&channel->socket, Sn_MR_TCP,
            channel->tcp_port, Sn_MR_ALIGN) < 0 ? PIL_IODEVICE_ERROR : 0;
    case SOCK_INIT:
        channel->command_start_us = channel->time_us();
        return f28377d_w5300_socket_listen(&channel->socket) < 0 ? PIL_IODEVICE_ERROR : 0;
    case SOCK_ARP:
    case SOCK_SYNSENT:
    case SOCK_SYNRECV:
    case SOCK_LISTEN:
        return 0;
    case SOCK_ESTABLISHED:
        if (!channel->connected) {
            f28377d_w5300_set_sn_ir(channel->socket.sn, Sn_IR_CON);
            channel->connected = 1u;
        }
        return 1;
    case SOCK_FIN_WAIT:
    case SOCK_CLOSING:
    case SOCK_TIME_WAIT:
    case SOCK_CLOSE_WAIT:
    case SOCK_LAST_ACK:
        return PIL_IODEVICE_DISCONNECTED;
    default:
        return PIL_IODEVICE_ERROR;
    }
}

const Pil_IoDeviceOps f28377d_w5300_iodevice_ops = {
    transport_open, receive, send, close_channel
};

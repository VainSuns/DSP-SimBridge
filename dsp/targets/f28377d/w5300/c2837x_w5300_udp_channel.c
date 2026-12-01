#include "c2837x_w5300_udp_channel.h"
#include "c2837x_block_platform.h"

#define C2837X_W5300_UDP_HEADER_BYTES 4u
#define C2837X_W5300_UDP_MAX_DATA_BYTES 1472u

static void clear_socket_runtime(C2837xW5300Socket *socket)
{
    socket->pending_command = C2837X_W5300_COMMAND_NONE;
    socket->command_phase = C2837X_W5300_COMMAND_PHASE_IDLE;
    socket->udp_rx_datagram_active = 0u;
    socket->udp_rx_data_remaining = 0u;
    socket->udp_rx_residual_byte = 0u;
    socket->udp_rx_residual_valid = 0u;
}

static void clear_datagram(C2837xW5300UdpChannel *channel)
{
    channel->datagram_active = 0u;
    channel->datagram_data_size = 0u;
    channel->datagram_consumed = 0u;
}

static void clear_candidate_and_datagram(C2837xW5300UdpChannel *channel)
{
    channel->candidate_ip = 0u;
    channel->candidate_port = 0u;
    channel->candidate_valid = 0u;
    clear_datagram(channel);
}

static void reset_runtime(C2837xW5300UdpChannel *channel)
{
    clear_candidate_and_datagram(channel);
    clear_socket_runtime(&channel->socket);
    channel->tx_state = C2837X_W5300_UDP_TX_IDLE;
    channel->pending_octets = 0u;
    channel->faulted = 0u;
    channel->close_state = C2837X_W5300_UDP_CLOSE_IDLE;
    channel->close_start_us = 0u;
}

static void sync_platform_generation(C2837xW5300UdpChannel *channel)
{
    Uint32 generation = c2837x_block_platform_generation();

    if (generation != channel->observed_platform_generation)
    {
        reset_runtime(channel);
        channel->observed_platform_generation = generation;
    }
}


static void stage_datagram(C2837xW5300UdpChannel *channel,
                           const C2837xW5300UdpPacketInfo *packet_info)
{
    channel->datagram_active = 1u;
    channel->datagram_data_size = (Uint32)packet_info->data_size;
    channel->datagram_consumed = 0u;
}

static int16 commit_datagram(C2837xW5300UdpChannel *channel)
{
    int16 result = c2837x_w5300_socket_udp_commit_recv(&channel->socket);

    if (result > 0)
        clear_datagram(channel);
    return result;
}

static int16 drop_datagram(C2837xW5300UdpChannel *channel)
{
    c2837x_w5300_socket_udp_drop_data(&channel->socket);
    channel->datagram_consumed = channel->datagram_data_size;
    return commit_datagram(channel);
}

static int16 acquire_next_receive_datagram(
    C2837xW5300UdpChannel *channel)
{
    C2837xW5300UdpPacketInfo packet_info;
    int16 result;

    if (c2837x_w5300_get_sn_ssr(channel->socket.sn) != SOCK_UDP) return 0;
    result = c2837x_w5300_socket_udp_read_packet_info(&channel->socket, &packet_info);

    if (result <= 0)
        return result;

    stage_datagram(channel, &packet_info);
    if ((packet_info.source_ip != channel->candidate_ip) ||
        (packet_info.source_port != channel->candidate_port))
    {
        /* Filtering happens before any V1 framing interpretation. */
        result = drop_datagram(channel);
        if (result < 0)
            return -1;
        return 0;
    }

    return 1;
}



static int32 receive(void *channel_ref, Uint16 *data_words,
                     Uint32 capacity_octets)
{
    C2837xW5300UdpChannel *channel =
        (C2837xW5300UdpChannel *)channel_ref;
    Uint32 consumed_before;
    Uint32 read_capacity;
    Uint32 remaining;
    Uint16 payload_length;
    int16 commit_result;
    int16 acquire_result;
    int32 received;

    C2837X_W5300_ASSERT(channel->close_state == C2837X_W5300_UDP_CLOSE_IDLE || channel->faulted);
    if (channel->faulted) return -1;

    if (channel->datagram_active != 0u)
    {
        if (channel->socket.pending_command == C2837X_W5300_COMMAND_RECV)
        {
            commit_result = commit_datagram(channel);
            return (commit_result < 0) ? -1 : 0;
        }
    }
    else
    {
        C2837X_W5300_ASSERT(channel->candidate_valid);

        acquire_result = acquire_next_receive_datagram(channel);
        if (acquire_result < 0)
            return -1;
        if (acquire_result == 0)
            return 0;
    }

    if (channel->datagram_consumed < C2837X_W5300_UDP_HEADER_BYTES)
    {
        /* Validate external PACKET-INFO before reading its header, not again
         * for every chunk of the already staged DATA. */
        if ((channel->datagram_data_size < C2837X_W5300_UDP_HEADER_BYTES) ||
            (channel->datagram_data_size > C2837X_W5300_UDP_MAX_DATA_BYTES))
            return -1;
        if (capacity_octets == 0u)
            return 0;

        read_capacity = C2837X_W5300_UDP_HEADER_BYTES -
            channel->datagram_consumed;
        if (read_capacity > capacity_octets)
            read_capacity = capacity_octets;
        consumed_before = channel->datagram_consumed;
        received = c2837x_w5300_socket_udp_read_data(
            &channel->socket, data_words, read_capacity);
        if (received == 0)
            return 0;
        C2837X_W5300_ASSERT(((Uint32)received & 1u) == 0u &&
            (Uint32)received <= read_capacity);

        channel->datagram_consumed += (Uint32)received;
        if (channel->datagram_consumed < C2837X_W5300_UDP_HEADER_BYTES)
            return received;

        payload_length = data_words[1u - (consumed_before >> 1)];

        if (channel->datagram_data_size !=
            (C2837X_W5300_UDP_HEADER_BYTES + (Uint32)payload_length))
            return -1;

        if (channel->datagram_data_size ==
            C2837X_W5300_UDP_HEADER_BYTES)
        {
            commit_result = commit_datagram(channel);
            if (commit_result < 0)
                return -1;
        }
        return received;
    }

    remaining = channel->datagram_data_size - channel->datagram_consumed;
    if (capacity_octets == 0u)
        return 0;

    read_capacity = (capacity_octets < remaining) ?
        capacity_octets : remaining;
    consumed_before = channel->datagram_consumed;
    received = c2837x_w5300_socket_udp_read_data(
        &channel->socket, data_words, read_capacity);
    if (received == 0)
        return 0;
    C2837X_W5300_ASSERT(((Uint32)received & 1u) == 0u &&
        (Uint32)received <= read_capacity);

    channel->datagram_consumed = consumed_before + (Uint32)received;
    if (channel->datagram_consumed == channel->datagram_data_size)
    {
        commit_result = commit_datagram(channel);
        if (commit_result < 0)
            return -1;
    }
    return received;
}

static void reset_udp_tx(C2837xW5300UdpChannel *channel)
{
    channel->tx_state = C2837X_W5300_UDP_TX_IDLE;
    channel->pending_octets = 0u;
}

static int32 advance_udp_tx(C2837xW5300UdpChannel *channel)
{
    Uint32 completed_octets;
    Uint16 ir;

    if (channel->tx_state == C2837X_W5300_UDP_TX_WAIT_CR_CLEAR)
    {
        if (c2837x_w5300_poll_sn_cr(channel->socket.sn) == 0)
            return 0;
        channel->tx_state = C2837X_W5300_UDP_TX_WAIT_RESULT;
    }
    ir = c2837x_w5300_get_sn_ir(channel->socket.sn);
    if ((ir & Sn_IR_TIMEOUT) != 0u)
    {
        c2837x_w5300_set_sn_ir(channel->socket.sn, Sn_IR_TIMEOUT);
        reset_udp_tx(channel);
        return -1;
    }
    if ((ir & Sn_IR_SENDOK) != 0u)
    {
        completed_octets = channel->pending_octets;
        c2837x_w5300_set_sn_ir(channel->socket.sn, Sn_IR_SENDOK);
        reset_udp_tx(channel);
        return (int32)completed_octets;
    }
    return 0;
}

static int32 send(void *channel_ref, const Uint16 *data_words,
                  Uint32 count_octets)
{
    C2837xW5300UdpChannel *channel =
        (C2837xW5300UdpChannel *)channel_ref;
    int32 submitted_octets;
    int16 commit_result;

    C2837X_W5300_ASSERT(channel->close_state == C2837X_W5300_UDP_CLOSE_IDLE || channel->faulted);
    if (channel->faulted) return -1;

    if (channel->tx_state != C2837X_W5300_UDP_TX_IDLE)
        return advance_udp_tx(channel);
    C2837X_W5300_ASSERT(channel->candidate_valid);

    /* The caller may reply after rejecting a header, without consuming the
     * remaining DATA. Release only that staged datagram before transmitting;
     * keep its candidate endpoint and advance RECV without waiting here. */
    if ((channel->datagram_active != 0u) &&
        (channel->socket.pending_command == C2837X_W5300_COMMAND_NONE))
    {
        commit_result = drop_datagram(channel);
        if (commit_result < 0)
            goto send_error;
        if (commit_result == 0)
            return 0;
    }

    /* A complete RX datagram must own no FIFO bytes before SEND is issued. */
    if (channel->socket.pending_command == C2837X_W5300_COMMAND_RECV)
    {
        C2837X_W5300_ASSERT(channel->datagram_active);
        commit_result = commit_datagram(channel);
        if (commit_result < 0)
            goto send_error;
        if (commit_result == 0)
            return 0;
    }
    C2837X_W5300_ASSERT(!channel->datagram_active);

    if (count_octets == 0u)
        return 0;
    C2837X_W5300_ASSERT(data_words != 0 && (count_octets & 1u) == 0u &&
        count_octets <= C2837X_W5300_UDP_MAX_DATA_BYTES);

    submitted_octets = c2837x_w5300_socket_udp_send(
        &channel->socket,
        channel->candidate_ip,
        channel->candidate_port,
        data_words,
        count_octets);
    if (submitted_octets < 0)
        goto send_error;
    if (submitted_octets == 0)
        return 0;
    C2837X_W5300_ASSERT((Uint32)submitted_octets == count_octets);

    channel->tx_state = C2837X_W5300_UDP_TX_WAIT_CR_CLEAR;
    channel->pending_octets = count_octets;
    return 0;

send_error:
    reset_udp_tx(channel);
    return -1;
}

static int16 close_fault(C2837xW5300UdpChannel *channel)
{
    channel->faulted = 1u;
    channel->close_state = C2837X_W5300_UDP_CLOSE_FAULTED;
    reset_udp_tx(channel);
    return -1;
}

static int16 close_done(C2837xW5300UdpChannel *channel)
{
    reset_runtime(channel);
    return 1;
}

static int16 close_channel(void *channel_ref)
{
    C2837xW5300UdpChannel *channel =
        (C2837xW5300UdpChannel *)channel_ref;
    int16 result;
    Uint16 status;

    sync_platform_generation(channel);
    if (channel->faulted != 0u)
        return -1;
    C2837X_W5300_ASSERT(channel->socket.sn < C2837X_W5300_MAX_SOCK_NUM &&
        channel->time_us != 0 && channel->close_timeout_us != 0u &&
        channel->close_timeout_us < 0x80000000u);

    if (channel->close_state == C2837X_W5300_UDP_CLOSE_IDLE)
    {
        channel->close_start_us = channel->time_us();
        if ((channel->socket.pending_command ==
             C2837X_W5300_COMMAND_NONE) &&
            (channel->tx_state == C2837X_W5300_UDP_TX_IDLE) &&
            (c2837x_w5300_get_sn_ssr(channel->socket.sn) == SOCK_CLOSED))
            return close_done(channel);

        channel->close_state =
            ((channel->tx_state != C2837X_W5300_UDP_TX_IDLE) ||
             (channel->socket.pending_command !=
              C2837X_W5300_COMMAND_NONE)) ?
                C2837X_W5300_UDP_CLOSE_WAIT_EXISTING_CR :
                C2837X_W5300_UDP_CLOSE_ISSUE;
        return 0;
    }
    if ((channel->time_us() - channel->close_start_us) >=
        channel->close_timeout_us)
        return close_fault(channel);

    switch (channel->close_state)
    {
    case C2837X_W5300_UDP_CLOSE_WAIT_EXISTING_CR:
        if (channel->tx_state != C2837X_W5300_UDP_TX_IDLE)
        {
            if (channel->tx_state ==
                C2837X_W5300_UDP_TX_WAIT_CR_CLEAR)
            {
                result = c2837x_w5300_poll_sn_cr(channel->socket.sn);
                if (result == 0)
                    return 0;
            }
            else if (channel->tx_state !=
                     C2837X_W5300_UDP_TX_WAIT_RESULT)
            {
                return close_fault(channel);
            }
            reset_udp_tx(channel);
            channel->close_state = C2837X_W5300_UDP_CLOSE_ISSUE;
            return 0;
        }
        result = c2837x_w5300_socket_take_pending(&channel->socket);
        if (result > 0)
            channel->close_state = C2837X_W5300_UDP_CLOSE_ISSUE;
        return 0;

    case C2837X_W5300_UDP_CLOSE_ISSUE:
        c2837x_w5300_socket_issue_close(&channel->socket);
        channel->close_state = C2837X_W5300_UDP_CLOSE_WAIT_CR;
        return 0;

    case C2837X_W5300_UDP_CLOSE_WAIT_CR:
        result = c2837x_w5300_socket_poll_close_command(
            &channel->socket, C2837X_W5300_COMMAND_CLOSE);
        if (result > 0)
            channel->close_state = C2837X_W5300_UDP_CLOSE_WAIT_STATE;
        return 0;

    case C2837X_W5300_UDP_CLOSE_WAIT_STATE:
        status = c2837x_w5300_get_sn_ssr(channel->socket.sn);
        if (status == SOCK_CLOSED)
        {
            c2837x_w5300_socket_complete_close_command(
                    &channel->socket,
                    C2837X_W5300_COMMAND_CLOSE);
            return close_done(channel);
        }
        if (!c2837x_w5300_is_socket_status(status))
            return close_fault(channel);
        return 0;

    default:
        return close_fault(channel);
    }
}

static int16 transport_open(void *ref)
{
    C2837xW5300UdpChannel *channel = (C2837xW5300UdpChannel *)ref;
    C2837xW5300UdpPacketInfo packet_info;
    int16 result;
    Uint16 status;
    C2837X_W5300_ASSERT(channel != 0);
    sync_platform_generation(channel);
    C2837X_W5300_ASSERT(channel->close_state == C2837X_W5300_UDP_CLOSE_IDLE || channel->faulted);
    if (channel->faulted) return C2837X_IODEVICE_ERROR;
    if (channel->socket.pending_command == C2837X_W5300_COMMAND_NATIVE_UDP_OPEN)
        return c2837x_w5300_socket_udp_open(&channel->socket, channel->udp_port) < 0
            ? C2837X_IODEVICE_ERROR : 0;
    status = c2837x_w5300_get_sn_ssr(channel->socket.sn);
    if (status == SOCK_CLOSED)
        return c2837x_w5300_socket_udp_open(&channel->socket, channel->udp_port) < 0
            ? C2837X_IODEVICE_ERROR : 0;
    if (status != SOCK_UDP) return C2837X_IODEVICE_ERROR;
    if (channel->candidate_valid) return 1;
    C2837X_W5300_ASSERT(!channel->datagram_active);
    result = c2837x_w5300_socket_udp_read_packet_info(&channel->socket, &packet_info);
    if (result <= 0) return result;
    channel->candidate_ip = packet_info.source_ip;
    channel->candidate_port = packet_info.source_port;
    channel->candidate_valid = 1u;
    stage_datagram(channel, &packet_info);
    return 1;
}

const C2837xBlock_IoDeviceOps c2837x_w5300_udp_iodevice_ops = {
    transport_open, receive, send, close_channel
};

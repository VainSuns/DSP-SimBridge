#ifndef F28377D_W5300_SOCKET_H
#define F28377D_W5300_SOCKET_H

/*
 * W5300 socket abstraction for Pil project.
 * Provides TCP stream send/recv without PIL packet-length semantics.
 * Run-reachable operations do bounded work per call. Platform initialization
 * retains the datasheet reset delays.
 * Internal callers supply initialized sockets, valid pointers and generated
 * configuration. _DEBUG builds assert these preconditions; runtime checks
 * handle hardware readiness, command progression and communication failures.
 */

#include "F28x_Project.h"
#include "f28377d_w5300_hal.h"

typedef enum {
    F28377D_W5300_COMMAND_NONE = 0,
    F28377D_W5300_COMMAND_OPEN,
    F28377D_W5300_COMMAND_LISTEN,
    F28377D_W5300_COMMAND_RECV,
    F28377D_W5300_COMMAND_SEND,
    F28377D_W5300_COMMAND_DISCONNECT,
    F28377D_W5300_COMMAND_CLOSE,
    F28377D_W5300_COMMAND_UDP_OPEN,          /* TCP close erratum only */
    F28377D_W5300_COMMAND_NATIVE_UDP_OPEN,
    F28377D_W5300_COMMAND_DUMMY_SEND
} F28377dW5300PendingCommand;

typedef enum {
    F28377D_W5300_COMMAND_PHASE_IDLE = 0,
    F28377D_W5300_COMMAND_PHASE_WAIT_CR_CLEAR,
    F28377D_W5300_COMMAND_PHASE_WAIT_TARGET_STATE
} F28377dW5300CommandPhase;

#define F28377D_W5300_UDP_PACKET_INFO_BYTES 8u

typedef struct {
    Uint32 source_ip;
    Uint16 source_port;
    Uint16 data_size;
} F28377dW5300UdpPacketInfo;

typedef struct {
    Uint16 sn;                    /* socket number (0-7) */
    Uint32 tx_mem_size;           /* TX buffer size in bytes */
    Uint32 rx_mem_size;           /* RX buffer size in bytes */
    F28377dW5300PendingCommand pending_command;
    F28377dW5300CommandPhase command_phase;
    Uint16 udp_rx_datagram_active; /* current UDP PACKET-INFO was consumed */
    Uint32 udp_rx_data_remaining;  /* current UDP DATA not yet consumed */
    Uint16 udp_rx_residual_byte;   /* one FIFO byte read ahead of the caller */
    Uint16 udp_rx_residual_valid;  /* residual_byte belongs to current DATA */
} F28377dW5300Socket;

#define F28377D_W5300_SOCKET_INITIALIZER(sn_, tx_, rx_) \
    { (sn_), (tx_), (rx_), F28377D_W5300_COMMAND_NONE, \
      F28377D_W5300_COMMAND_PHASE_IDLE, 0u, 0u, 0u, 0u }

/*
 * Open a TCP socket with the given port and flags. Native UDP callers should
 * use f28377d_w5300_socket_udp_open() so that SOCK_UDP is the target state.
 * Returns >0 when complete, 0 while advancing, negative on error.
 */
int16 f28377d_w5300_socket_open(F28377dW5300Socket* sk,
                               Uint16 protocol,
                               Uint16 port,
                               Uint16 flags);

/*
 * Open a native UDP socket on the configured local port.
 * Writes UDP mode and Sn_PORTR once, then advances OPEN across calls until
 * SOCK_UDP is observed. Returns >0 when complete, 0 while advancing, negative
 * on error.
 */
int16 f28377d_w5300_socket_udp_open(F28377dW5300Socket *sk, Uint16 port);

/* Poll only an issued OPEN or LISTEN. A completed command does not imply
 * a connected peer. The channel checks the connection on its next pass. */
int16 f28377d_w5300_socket_poll_open(F28377dW5300Socket *sk,
                                    Uint32 elapsed_us, Uint32 timeout_us);

/*
 * Bounded primitives owned by the Channel close state machine. The generic
 * CLOSE issue/poll/complete sequence is also the native UDP simple CLOSE
 * progression; the TCP erratum workaround remains Channel-owned.
 * Issue/complete helpers have no failure result; poll/take/ready helpers return
 * 0 while waiting and 1 when complete. The Channel owns timeout/fault recovery.
 */
int16 f28377d_w5300_socket_take_pending(F28377dW5300Socket *sk);
int16 f28377d_w5300_socket_check_close_erratum(
    F28377dW5300Socket *sk, Uint16 *needed);
int16 f28377d_w5300_socket_dummy_tx_ready(F28377dW5300Socket *sk);
/* Temporary UDP OPEN used only by the TCP close erratum workaround. */
void f28377d_w5300_socket_issue_udp_open(F28377dW5300Socket *sk,
                                      Uint16 port);
void f28377d_w5300_socket_issue_dummy_send(F28377dW5300Socket *sk,
                                        Uint32 ip, Uint16 port);
void f28377d_w5300_socket_issue_close(F28377dW5300Socket *sk);
int16 f28377d_w5300_socket_poll_close_command(
    F28377dW5300Socket *sk, F28377dW5300PendingCommand expected);
void f28377d_w5300_socket_complete_close_command(
    F28377dW5300Socket *sk, F28377dW5300PendingCommand expected);

/*
 * Put socket into TCP LISTEN mode.
 * Caller observes SOCK_INIT before issuing LISTEN; pending commands are advanced here.
 * Returns >0 when complete, 0 while advancing, negative on error.
 */
int16 f28377d_w5300_socket_listen(F28377dW5300Socket* sk);

/*
 * Send TCP data. Sends only what W5300 TX buffer can accept right now.
 * This is a raw TCP stream send — no packet-length prefix is added.
 * @param data_words  Pointer to DSP-native Uint16 array.
 * @param wire_byte_count  Number of wire bytes to send.
 * @return Bytes submitted to the W5300 FIFO and SEND command, 0 if no segment
 *         was submitted, negative on error. A positive value is only for the
 *         owning Channel to save as pending_octets; it is not IoDevice send
 *         progress and must not be returned directly to the Core.
 */
int32 f28377d_w5300_socket_send(F28377dW5300Socket* sk,
                                const Uint16* data_words,
                                Uint32 wire_byte_count);

/*
 * Submit one complete UDP datagram using the W5300 sendto register/FIFO
 * sequence. The destination fields are raw hardware values supplied by the
 * caller; this primitive has no peer or session ownership and does not record
 * a generic socket pending command. Returns wire_byte_count when the complete
 * datagram and exactly one SEND command were submitted, 0 when the complete
 * datagram cannot be submitted now, and negative on local error. Sn_CR
 * clearing and SENDOK/TIMEOUT completion remain the UDP Channel's
 * responsibility.
 */
int32 f28377d_w5300_socket_udp_send(F28377dW5300Socket *sk,
                                    Uint32 destination_ip,
                                    Uint16 destination_port,
                                    const Uint16 *data_words,
                                    Uint32 wire_byte_count);

/*
 * Advance only a pending SEND command by one Sn_CR read.
 * Returns >0 when no SEND command-register phase remains, 0 while Sn_CR is
 * nonzero. Caller owns a pending SEND command in WAIT_CR_CLEAR.
 * This does not inspect SEND_OK/TIMEOUT or submit data.
 */
int16 f28377d_w5300_socket_advance_send_command(F28377dW5300Socket* sk);

/*
 * Advance only a pending RECV command by one Sn_CR read.
 * Returns >0 when the RECV command-register phase is complete, 0 while
 * Sn_CR is nonzero. Caller owns a pending RECV command in WAIT_CR_CLEAR.
 */
int16 f28377d_w5300_socket_advance_recv_command(F28377dW5300Socket* sk);

/*
 * Check whether a native UDP socket has a datagram available. A current
 * datagram remains available until its DATA is consumed/dropped and RECV is
 * committed. Returns >0 when available, 0 for no UDP data or a non-UDP
 * socket, and negative on a local/read error. This never waits for RX data.
 */
int16 f28377d_w5300_socket_udp_rx_available(F28377dW5300Socket *sk);

/*
 * Consume exactly the 8-octet W5300 UDP PACKET-INFO from the RX FIFO.
 * Caller has observed SOCK_UDP in this progression; this helper does not reread SSR.
 * Returns >0 when fields were returned, 0 when no complete PACKET-INFO is
 * available, and negative on an unstable RX size read. No RECV
 * command is issued by this primitive.
 */
int16 f28377d_w5300_socket_udp_read_packet_info(
    F28377dW5300Socket *sk, F28377dW5300UdpPacketInfo *packet_info);

/*
 * Read at most wire_capacity_bytes from the current UDP DATA region. The
 * current datagram remains staged across calls and no RECV command is issued.
 * Returns wire bytes read or 0 for no progress.
 */
int32 f28377d_w5300_socket_udp_read_data(F28377dW5300Socket *sk,
                                        Uint16 *data_words,
                                        Uint32 wire_capacity_bytes);

/*
 * Explicitly drop the unread DATA of the current UDP datagram. This consumes
 * the corresponding RX FIFO words before the later RECV commit. Returns the
 * number of DATA bytes dropped or 0 for no progress.
 */
int32 f28377d_w5300_socket_udp_drop_data(F28377dW5300Socket *sk);

/*
 * Commit the current UDP datagram only after all DATA was read or dropped.
 * The first call issues one Sn_CR_RECV and returns 0. Later calls advance the
 * existing bounded RECV command, returning >0 when it clears, 0 while busy,
 * and negative on a hardware state error or conflicting command. The caller
 * owns an active, fully consumed datagram; _DEBUG checks this invariant.
 */
int16 f28377d_w5300_socket_udp_commit_recv(F28377dW5300Socket *sk);

/**
 * Disconnect a socket.
 * @param sk  Pointer to the socket structure.
 * @return >0 when SOCK_CLOSED is confirmed, 0 while advancing,
 *         negative on error.
 */
int16 f28377d_w5300_socket_disconnect(F28377dW5300Socket* sk);

/*
 * Receive TCP data. Reads whatever is available in the RX FIFO,
 * up to the caller's capacity. This is a raw TCP stream recv —
 * no packet-length prefix is consumed.
 * @param data_words  Destination DSP-native Uint16 array.
 * @param wire_capacity_bytes  Max wire bytes to receive.
 * @return Wire bytes received, 0 if none available, -2 on confirmed closure
 *         after draining CLOSE_WAIT data, -1 on socket error.
 */
int32 f28377d_w5300_socket_recv(F28377dW5300Socket* sk,
                                Uint16* data_words,
                                Uint32 wire_capacity_bytes);

/*
 * Get current socket status register value.
 */
static inline Uint16 f28377d_w5300_socket_get_status(const F28377dW5300Socket* sk)
{
    return f28377d_w5300_read8(Sn_SSR(sk->sn));
}

#endif /* F28377D_W5300_SOCKET_H */

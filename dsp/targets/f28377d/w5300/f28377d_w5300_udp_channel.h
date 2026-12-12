#ifndef F28377D_W5300_UDP_CHANNEL_H
#define F28377D_W5300_UDP_CHANNEL_H

#include "pil_iodevice.h"
#include "f28377d_w5300_socket.h"

typedef Uint32 (*F28377dW5300UdpTimeUs)(void);

typedef enum
{
    F28377D_W5300_UDP_TX_IDLE = 0,
    F28377D_W5300_UDP_TX_WAIT_CR_CLEAR,
    F28377D_W5300_UDP_TX_WAIT_RESULT
} F28377dW5300UdpTxState;

/* Native UDP close is only the generic W5300 CLOSE progression. */
typedef enum
{
    F28377D_W5300_UDP_CLOSE_IDLE = 0,
    F28377D_W5300_UDP_CLOSE_WAIT_EXISTING_CR,
    F28377D_W5300_UDP_CLOSE_ISSUE,
    F28377D_W5300_UDP_CLOSE_WAIT_CR,
    F28377D_W5300_UDP_CLOSE_WAIT_STATE,
    F28377D_W5300_UDP_CLOSE_FAULTED
} F28377dW5300UdpCloseState;

typedef struct
{
    F28377dW5300Socket socket;
    Uint16 udp_port;
    F28377dW5300UdpTimeUs time_us;
    Uint32 command_timeout_us;

    /* Candidate endpoint storage is also the UDP TX destination. */
    Uint32 candidate_ip;
    Uint16 candidate_port;
    Uint16 candidate_valid;

    /* Current W5300 UDP DATA remains owned/staged by the socket. */
    Uint16 datagram_active;
    Uint32 datagram_data_size;
    Uint32 datagram_consumed;

    /* One complete UDP datagram owned by the dedicated TX transaction. */
    F28377dW5300UdpTxState tx_state;
    Uint32 pending_octets;

    F28377dW5300UdpCloseState close_state;
    Uint32 command_start_us;
    Uint16 faulted;
    Uint32 observed_platform_generation;
} F28377dW5300UdpChannel;

#define F28377D_W5300_UDP_CHANNEL_INITIALIZER( \
    sn_, tx_, rx_, port_, time_, timeout_) \
    { F28377D_W5300_SOCKET_INITIALIZER((sn_), (tx_), (rx_)), \
      (port_), (time_), (timeout_), \
      0u, 0u, 0u, 0u, 0u, 0u, \
      F28377D_W5300_UDP_TX_IDLE, 0u, \
      F28377D_W5300_UDP_CLOSE_IDLE, 0u, 0u, 0u }

extern const Pil_IoDeviceOps f28377d_w5300_udp_iodevice_ops;

#endif /* F28377D_W5300_UDP_CHANNEL_H */

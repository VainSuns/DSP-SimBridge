#ifndef F28377D_W5300_CHANNEL_H
#define F28377D_W5300_CHANNEL_H

#include "pil_iodevice.h"
#include "f28377d_w5300_socket.h"

typedef enum
{
    F28377D_W5300_SEND_IDLE = 0,
    F28377D_W5300_SEND_PENDING
} F28377dW5300SendState;

typedef enum
{
    F28377D_W5300_CLOSE_IDLE = 0,
    F28377D_W5300_CLOSE_WAIT_EXISTING_CR,
    F28377D_W5300_CLOSE_CHECK_ERRATUM,
    F28377D_W5300_CLOSE_UDP_OPEN_ISSUE,
    F28377D_W5300_CLOSE_UDP_OPEN_WAIT_CR,
    F28377D_W5300_CLOSE_UDP_OPEN_WAIT_STATE,
    F28377D_W5300_CLOSE_DUMMY_WAIT_TX_SPACE,
    F28377D_W5300_CLOSE_DUMMY_SEND_ISSUE,
    F28377D_W5300_CLOSE_DUMMY_SEND_WAIT_CR,
    F28377D_W5300_CLOSE_DUMMY_SEND_WAIT_RESULT,
    F28377D_W5300_CLOSE_CLOSE_ISSUE,
    F28377D_W5300_CLOSE_CLOSE_WAIT_CR,
    F28377D_W5300_CLOSE_CLOSE_WAIT_STATE,
    F28377D_W5300_CLOSE_FAULTED
} F28377dW5300CloseState;

typedef Uint32 (*F28377dW5300TimeUs)(void);

typedef struct
{
    F28377dW5300Socket socket;
    Uint16 tcp_port;
    F28377dW5300TimeUs time_us;
    Uint32 command_timeout_us;
    Uint16 connected;
    F28377dW5300SendState send_state; /* one segment awaiting SEND_OK */
    Uint32 pending_octets;           /* submitted, not Core-committed */
    Uint16 faulted;
    F28377dW5300CloseState close_state;
    Uint32 command_start_us; /* Shared by commands and the idle handshake wait. */
    Uint32 observed_platform_generation;
    Uint16 waiting_for_status;
} F28377dW5300Channel;

#define F28377D_W5300_CHANNEL_INITIALIZER(sn_, tx_, rx_, port_, time_, timeout_) \
    { F28377D_W5300_SOCKET_INITIALIZER((sn_), (tx_), (rx_)), (port_), (time_), \
      (timeout_), 0u, F28377D_W5300_SEND_IDLE, 0u, 0u, \
      F28377D_W5300_CLOSE_IDLE, 0u, 0u, 0u }

extern const Pil_IoDeviceOps f28377d_w5300_iodevice_ops;

#endif /* F28377D_W5300_CHANNEL_H */

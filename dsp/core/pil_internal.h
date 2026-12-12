#ifndef PIL_INTERNAL_H
#define PIL_INTERNAL_H

#include "pil.h"
#include "pil_config_internal.h"
#include "pil_protocol.h"

typedef enum
{
    PIL_STATE_INERT = 0,
    PIL_STATE_WAIT_CONNECTION,
    PIL_STATE_RECEIVING,
    PIL_STATE_FRAME_READY,
    PIL_STATE_SENDING
} Pil_State;

typedef enum
{
    PIL_PROTOCOL_WAIT_SIM_START = 0,
    PIL_PROTOCOL_SIM_RUNNING
} Pil_ProtocolPhase;

typedef enum
{
    PIL_RX_HEADER = 0,
    PIL_RX_PAYLOAD
} Pil_RxPhase;

typedef enum
{
    PIL_WAIT_TRANSFER = 0,
    PIL_WAIT_INTERACTION
} Pil_WaitKind;

typedef enum
{
    PIL_TX_DONE_CLOSE = 0,
    PIL_TX_DONE_ENTER_SIM_RUNNING,
    PIL_TX_DONE_RECEIVE_NEXT,
    PIL_TX_DONE_ADVANCE_STEP
} Pil_TxDoneAction;

#define PIL_SIM_START_PAYLOAD_SIZE_BYTES  6u
#define PIL_RESPONSE_PAYLOAD_SIZE_BYTES   2u

typedef struct
{
    Pil_State state;
    Pil_ProtocolPhase protocol_phase;
    Pil_RxPhase rx_phase;
    Uint32 rx_header_received_octets;
    Uint16 rx_msg_type;
    Uint16 rx_payload_length_octets;
    Uint32 rx_payload_received_octets;
    Uint32 tx_total_octets;
    Uint32 tx_sent_octets;
    Uint32 expected_step_index;
    Uint32 progress_start_us;
    Pil_WaitKind receive_wait_kind;
    Uint16 algorithm_started;
    Uint16 close_pending;
    Uint16 primary_error_latched;
    Uint16 normal_end_pending;
    Pil_TxDoneAction tx_done_action;
    Uint16 response_error;
    Pil_Error last_error;
} Pil_Runtime;

struct Pil
{
    const Pil_Config *config;
    Pil_Runtime runtime;
};

#define PIL_INSTANCE_INITIALIZER(config_ptr) \
    { (config_ptr), { PIL_STATE_INERT } }

#endif /* PIL_INTERNAL_H */

/* Device-independent, non-blocking Pil protocol Core. */

#define PIL_EXPECTED_CORE_API_VERSION 3u
#include "pil.h"
#include "pil_internal.h"
#include "pil_protocol.h"
#include <string.h>

typedef enum
{
    PIL_HEADER_VALID = 0,
    PIL_HEADER_UNKNOWN_TYPE,
    PIL_HEADER_STATE_ERROR,
    PIL_HEADER_LENGTH_ERROR
} Pil_HeaderResult;

typedef enum
{
    PIL_TERMINATE_ERROR = 0,
    PIL_TERMINATE_NORMAL
} Pil_TerminationKind;

static Uint32 pil_maximum_inbound_payload_octets(
    const Pil_Config *config)
{
    return (config->input_payload_octets >
            PIL_SIM_START_PAYLOAD_SIZE_BYTES)
        ? config->input_payload_octets
        : PIL_SIM_START_PAYLOAD_SIZE_BYTES;
}

static int16 pil_config_is_valid(const Pil_Config *config)
{
    const Pil_IoDeviceOps *ops;
    const Pil_AlgorithmAdapter *algorithm;
    Uint32 minimum_rx_octets;
    Uint32 minimum_tx_octets;

    if ((config == NULL) || (config->iodevice_ops == NULL) ||
        (config->iodevice_channel == NULL) ||
        (config->rx_frame_words == NULL) || (config->tx_frame_words == NULL) ||
        (config->input_object == NULL) || (config->output_object == NULL) ||
        (config->algorithm == NULL))
        return 0;

    ops = config->iodevice_ops;
    algorithm = config->algorithm;
    if ((ops->open == NULL) || (ops->recv == NULL) || (ops->send == NULL) ||
        (ops->close == NULL) || (algorithm->reset_io == NULL) ||
        (algorithm->on_start == NULL) || (algorithm->decode_input == NULL) ||
        (algorithm->on_step == NULL) || (algorithm->encode_output == NULL) ||
        (algorithm->on_stop == NULL))
        return 0;

    if (((config->rx_frame_capacity_octets & 1u) != 0u) ||
        ((config->tx_frame_capacity_octets & 1u) != 0u) ||
        ((config->input_payload_octets & 1u) != 0u) ||
        ((config->output_payload_octets & 1u) != 0u) ||
        ((config->max_payload_octets & 1u) != 0u) ||
        (config->input_payload_octets < 4u) ||
        (config->output_payload_octets < 4u) ||
        (config->max_payload_octets < PIL_SIM_START_PAYLOAD_SIZE_BYTES) ||
        (config->input_payload_octets > config->max_payload_octets) ||
        (config->output_payload_octets > config->max_payload_octets))
        return 0;

    minimum_rx_octets = (Uint32)PIL_HEADER_SIZE_BYTES +
        pil_maximum_inbound_payload_octets(config);
    minimum_tx_octets = (Uint32)PIL_HEADER_SIZE_BYTES +
        ((config->output_payload_octets > PIL_RESPONSE_PAYLOAD_SIZE_BYTES)
            ? config->output_payload_octets
            : PIL_RESPONSE_PAYLOAD_SIZE_BYTES);
    if ((config->rx_frame_capacity_octets < minimum_rx_octets) ||
        (config->tx_frame_capacity_octets < minimum_tx_octets) ||
        (config->time_us == NULL) ||
        (config->interaction_timeout_us == 0u) ||
        (config->interaction_timeout_us >= 0x80000000u) ||
        (config->transfer_timeout_us == 0u) ||
        (config->transfer_timeout_us >= 0x80000000u))
        return 0;

    return 1;
}

static void pil_latch_error(Pil *ctx,
                                     Pil_Error error)
{
    if (ctx->runtime.primary_error_latched == 0u)
    {
        ctx->runtime.last_error = error;
        ctx->runtime.primary_error_latched = 1u;
    }
}

static int16 pil_timeout_expired(const Pil *ctx,
                                           Uint32 start_us,
                                           Uint32 timeout_us)
{
    Uint32 now_us = ctx->config->time_us();
    Uint32 elapsed_us = now_us - start_us;

    return (elapsed_us >= timeout_us) ? 1 : 0;
}

static void pil_reset_rx(Pil *ctx)
{
    Pil_Runtime *runtime = &ctx->runtime;
    runtime->rx_phase = PIL_RX_HEADER;
    runtime->rx_header_received_octets = 0u;
    runtime->rx_msg_type = 0u;
    runtime->rx_payload_length_octets = 0u;
    runtime->rx_payload_received_octets = 0u;
}

static void pil_reset_tx(Pil *ctx)
{
    ctx->runtime.tx_total_octets = 0u;
    ctx->runtime.tx_sent_octets = 0u;
    ctx->runtime.response_error = PIL_ERR_OK;
    ctx->runtime.tx_done_action = PIL_TX_DONE_CLOSE;
}

static void pil_start_receiving(Pil *ctx,
                                          Pil_WaitKind wait_kind,
                                          Uint32 start_us)
{
    pil_reset_rx(ctx);
    ctx->runtime.receive_wait_kind = wait_kind;
    ctx->runtime.progress_start_us = start_us;
    ctx->runtime.state = PIL_STATE_RECEIVING;
}

static void pil_start_sending(Pil *ctx,
                                       Uint32 total_octets,
                                       Pil_TxDoneAction action)
{
    ctx->runtime.tx_total_octets = total_octets;
    ctx->runtime.tx_sent_octets = 0u;
    ctx->runtime.tx_done_action = action;
    ctx->runtime.progress_start_us = ctx->config->time_us();
    ctx->runtime.state = PIL_STATE_SENDING;
}

static void pil_terminate_session(
    Pil *ctx, Pil_TerminationKind kind)
{
    Pil_Runtime *runtime = &ctx->runtime;

    if (runtime->algorithm_started != 0u)
    {
        ctx->config->algorithm->on_stop(ctx->config->algorithm_context);
        runtime->algorithm_started = 0u;
    }
    ctx->config->algorithm->reset_io(ctx->config->algorithm_context,
                                     ctx->config->input_object,
                                     ctx->config->output_object);
    pil_reset_rx(ctx);
    pil_reset_tx(ctx);
    runtime->protocol_phase = PIL_PROTOCOL_WAIT_SIM_START;
    runtime->expected_step_index = 0u;
    runtime->close_pending = 1u;
    runtime->normal_end_pending =
        (kind == PIL_TERMINATE_NORMAL) ? 1u : 0u;
    runtime->state = PIL_STATE_WAIT_CONNECTION;
}

static void pil_start_error_response(Pil *ctx,
                                              Pil_Error primary_error,
                                              Uint16 wire_error)
{
    Uint32 frame_octets;

    pil_latch_error(ctx, primary_error);
    ctx->runtime.response_error = wire_error;
    frame_octets = pil_build_response(ctx->config->tx_frame_words,
                                               wire_error);
    pil_start_sending(ctx, frame_octets,
                               PIL_TX_DONE_CLOSE);
}

static Pil_HeaderResult pil_validate_header(
    Pil *ctx)
{
    Pil_Runtime *runtime = &ctx->runtime;
    Uint16 type = ctx->config->rx_frame_words[0];
    Uint16 length = ctx->config->rx_frame_words[1];
    Uint16 expected_length;
    int16 allowed;

    switch (type)
    {
    case PIL_MSG_SIM_START:
        allowed = (runtime->protocol_phase ==
                   PIL_PROTOCOL_WAIT_SIM_START) ? 1 : 0;
        expected_length = PIL_SIM_START_PAYLOAD_SIZE_BYTES;
        break;
    case PIL_MSG_INPUT_DATA:
        allowed = (runtime->protocol_phase ==
                   PIL_PROTOCOL_SIM_RUNNING) ? 1 : 0;
        expected_length = ctx->config->input_payload_octets;
        break;
    case PIL_MSG_SIM_STOP:
        allowed = (runtime->protocol_phase ==
                   PIL_PROTOCOL_SIM_RUNNING) ? 1 : 0;
        expected_length = 0u;
        break;
    case PIL_MSG_OUTPUT_DATA:
    case PIL_MSG_RESPONSE:
        return PIL_HEADER_STATE_ERROR;
    default:
        return PIL_HEADER_UNKNOWN_TYPE;
    }

    if (allowed == 0)
        return PIL_HEADER_STATE_ERROR;

    if (((length & 1u) != 0u) ||
        (length > ctx->config->max_payload_octets) ||
        (((Uint32)PIL_HEADER_SIZE_BYTES + (Uint32)length) >
         ctx->config->rx_frame_capacity_octets) ||
        (length != expected_length))
        return PIL_HEADER_LENGTH_ERROR;

    runtime->rx_msg_type = type;
    runtime->rx_payload_length_octets = length;
    return PIL_HEADER_VALID;
}

static void pil_handle_header_result(Pil *ctx,
                                               Pil_HeaderResult result)
{
    if (result == PIL_HEADER_UNKNOWN_TYPE)
        pil_start_error_response(ctx, PIL_ERROR_PROTOCOL,
                                          PIL_ERR_UNKNOWN_TYPE);
    else if (result == PIL_HEADER_STATE_ERROR)
        pil_start_error_response(ctx, PIL_ERROR_PROTOCOL,
                                          PIL_ERR_STATE);
    else if (result == PIL_HEADER_LENGTH_ERROR)
        pil_start_error_response(ctx, PIL_ERROR_PROTOCOL,
                                          PIL_ERR_PAYLOAD_LENGTH);
}

static void pil_service_receiving(Pil *ctx)
{
    Pil_Runtime *runtime = &ctx->runtime;
    Uint16 *destination;
    Uint32 remaining_octets;
    int32 received_octets;

    if (runtime->rx_phase == PIL_RX_HEADER)
    {
        remaining_octets = PIL_HEADER_SIZE_BYTES -
            runtime->rx_header_received_octets;
        destination = &ctx->config->rx_frame_words[
            runtime->rx_header_received_octets / 2u];
    }
    else
    {
        remaining_octets = (Uint32)runtime->rx_payload_length_octets -
            runtime->rx_payload_received_octets;
        destination = &ctx->config->rx_frame_words[
            (PIL_HEADER_SIZE_BYTES +
             runtime->rx_payload_received_octets) / 2u];
    }

    received_octets = ctx->config->iodevice_ops->recv(
        ctx->config->iodevice_channel, destination, remaining_octets);
    if (received_octets < 0)
    {
        pil_latch_error(ctx, received_octets == PIL_IODEVICE_DISCONNECTED
            ? PIL_ERROR_DISCONNECTED : PIL_ERROR_IODEVICE);
        pil_terminate_session(ctx, PIL_TERMINATE_ERROR);
        return;
    }
    if (received_octets == 0)
    {
        Uint32 timeout_us =
            (runtime->receive_wait_kind == PIL_WAIT_INTERACTION)
                ? ctx->config->interaction_timeout_us
                : ctx->config->transfer_timeout_us;
        if (pil_timeout_expired(
                ctx, runtime->progress_start_us, timeout_us) != 0)
        {
            pil_latch_error(ctx, PIL_ERROR_TIMEOUT);
            pil_terminate_session(
                ctx, PIL_TERMINATE_ERROR);
        }
        return;
    }
    if ((((Uint32)received_octets & 1u) != 0u) ||
        ((Uint32)received_octets > remaining_octets))
    {
        pil_latch_error(ctx, PIL_ERROR_IODEVICE);
        pil_terminate_session(ctx, PIL_TERMINATE_ERROR);
        return;
    }

    if (runtime->receive_wait_kind == PIL_WAIT_INTERACTION)
        runtime->receive_wait_kind = PIL_WAIT_TRANSFER;

    if (runtime->rx_phase == PIL_RX_HEADER)
    {
        Pil_HeaderResult result;
        runtime->rx_header_received_octets += (Uint32)received_octets;
        if (runtime->rx_header_received_octets <
            PIL_HEADER_SIZE_BYTES)
        {
            runtime->progress_start_us = ctx->config->time_us();
            return;
        }

        result = pil_validate_header(ctx);
        if (result != PIL_HEADER_VALID)
        {
            pil_handle_header_result(ctx, result);
            return;
        }
        if (runtime->rx_payload_length_octets == 0u)
            runtime->state = PIL_STATE_FRAME_READY;
        else
            runtime->rx_phase = PIL_RX_PAYLOAD;
        runtime->progress_start_us = ctx->config->time_us();
        return;
    }

    runtime->rx_payload_received_octets += (Uint32)received_octets;
    if (runtime->rx_payload_received_octets ==
        (Uint32)runtime->rx_payload_length_octets)
        runtime->state = PIL_STATE_FRAME_READY;
    runtime->progress_start_us = ctx->config->time_us();
}

static void pil_handle_sim_start(Pil *ctx)
{
    Pil_Runtime *runtime = &ctx->runtime;
    const Pil_Config *config = ctx->config;
    const Uint16 *payload = &config->rx_frame_words[2];
    Uint32 interface_hash = (Uint32)payload[1] | ((Uint32)payload[2] << 16);
    Uint32 frame_octets;

    if (runtime->protocol_phase != PIL_PROTOCOL_WAIT_SIM_START)
    {
        pil_start_error_response(ctx, PIL_ERROR_PROTOCOL,
                                          PIL_ERR_STATE);
        return;
    }
    if (payload[0] != config->protocol_version)
    {
        pil_start_error_response(ctx, PIL_ERROR_PROTOCOL,
                                          PIL_ERR_PROTOCOL_VERSION);
        return;
    }
    if (interface_hash != config->interface_hash)
    {
        pil_start_error_response(ctx, PIL_ERROR_PROTOCOL,
                                          PIL_ERR_CONFIG_MISMATCH);
        return;
    }
    if (config->algorithm->on_start(config->algorithm_context) != 0)
    {
        pil_start_error_response(
            ctx, PIL_ERROR_ALGORITHM_START, PIL_ERR_INTERNAL);
        return;
    }

    runtime->algorithm_started = 1u;
    frame_octets = pil_build_response(config->tx_frame_words,
                                               PIL_ERR_OK);
    pil_start_sending(ctx, frame_octets,
                               PIL_TX_DONE_ENTER_SIM_RUNNING);
}

static void pil_handle_input_data(Pil *ctx)
{
    Pil_Runtime *runtime = &ctx->runtime;
    const Pil_Config *config = ctx->config;
    const Uint16 *payload = &config->rx_frame_words[2];
    Uint16 *tx = config->tx_frame_words;
    Uint32 step_index = (Uint32)payload[0] | ((Uint32)payload[1] << 16);

    if (step_index != runtime->expected_step_index)
    {
        pil_start_error_response(ctx, PIL_ERROR_PROTOCOL,
                                          PIL_ERR_STEP_INDEX);
        return;
    }
    config->algorithm->decode_input(config->input_object, &payload[2]);
    if (config->algorithm->on_step(config->algorithm_context,
            config->input_object, config->output_object) != 0)
    {
        pil_start_error_response(
            ctx, PIL_ERROR_ALGORITHM_STEP, PIL_ERR_INTERNAL);
        return;
    }

    tx[0] = PIL_MSG_OUTPUT_DATA;
    tx[1] = config->output_payload_octets;
    tx[2] = (Uint16)(step_index & 0xffffu);
    tx[3] = (Uint16)(step_index >> 16);
    config->algorithm->encode_output(config->output_object, &tx[4]);

    pil_start_sending(
        ctx, (Uint32)PIL_HEADER_SIZE_BYTES + (Uint32)config->output_payload_octets,
        PIL_TX_DONE_ADVANCE_STEP);
}

static void pil_service_frame_ready(Pil *ctx)
{
    switch (ctx->runtime.rx_msg_type)
    {
    case PIL_MSG_SIM_START:
        pil_handle_sim_start(ctx);
        break;
    case PIL_MSG_INPUT_DATA:
        pil_handle_input_data(ctx);
        break;
    case PIL_MSG_SIM_STOP:
        pil_terminate_session(ctx, PIL_TERMINATE_NORMAL);
        break;
    default:
        pil_start_error_response(ctx, PIL_ERROR_PROTOCOL,
                                          PIL_ERR_UNKNOWN_TYPE);
        break;
    }
}

static void pil_finish_sending(Pil *ctx, Uint32 now_us)
{
    Pil_TxDoneAction action = ctx->runtime.tx_done_action;
    ctx->runtime.tx_done_action = PIL_TX_DONE_CLOSE;

    if (action == PIL_TX_DONE_ENTER_SIM_RUNNING)
    {
        ctx->runtime.protocol_phase = PIL_PROTOCOL_SIM_RUNNING;
        ctx->runtime.expected_step_index = 0u;
        pil_start_receiving(
            ctx, PIL_WAIT_INTERACTION, now_us);
    }
    else if (action == PIL_TX_DONE_RECEIVE_NEXT)
    {
        pil_start_receiving(
            ctx, PIL_WAIT_INTERACTION, now_us);
    }
    else if (action == PIL_TX_DONE_ADVANCE_STEP)
    {
        ctx->runtime.expected_step_index++;
        pil_start_receiving(
            ctx, PIL_WAIT_INTERACTION, now_us);
    }
    else
    {
        pil_terminate_session(ctx, PIL_TERMINATE_ERROR);
    }
}

static void pil_service_sending(Pil *ctx)
{
    Pil_Runtime *runtime = &ctx->runtime;
    Uint32 remaining_octets = runtime->tx_total_octets -
        runtime->tx_sent_octets;
    int32 sent_octets = ctx->config->iodevice_ops->send(
        ctx->config->iodevice_channel,
        &ctx->config->tx_frame_words[runtime->tx_sent_octets / 2u],
        remaining_octets);

    if (sent_octets < 0)
    {
        pil_latch_error(ctx, sent_octets == PIL_IODEVICE_DISCONNECTED
            ? PIL_ERROR_DISCONNECTED : PIL_ERROR_IODEVICE);
        pil_terminate_session(ctx, PIL_TERMINATE_ERROR);
        return;
    }
    if (sent_octets == 0)
    {
        if (pil_timeout_expired(
                ctx, runtime->progress_start_us,
                ctx->config->transfer_timeout_us) != 0)
        {
            pil_latch_error(ctx, PIL_ERROR_TIMEOUT);
            pil_terminate_session(
                ctx, PIL_TERMINATE_ERROR);
        }
        return;
    }
    if ((((Uint32)sent_octets & 1u) != 0u) ||
        ((Uint32)sent_octets > remaining_octets))
    {
        pil_latch_error(ctx, PIL_ERROR_IODEVICE);
        pil_terminate_session(ctx, PIL_TERMINATE_ERROR);
        return;
    }

    runtime->tx_sent_octets += (Uint32)sent_octets;
    runtime->progress_start_us = ctx->config->time_us();
    if (runtime->tx_sent_octets == runtime->tx_total_octets)
        pil_finish_sending(ctx, runtime->progress_start_us);
}

static void pil_accept_connection(Pil *ctx)
{
    Pil_Runtime *runtime = &ctx->runtime;
    pil_reset_rx(ctx);
    pil_reset_tx(ctx);
    ctx->config->algorithm->reset_io(ctx->config->algorithm_context,
                                     ctx->config->input_object,
                                     ctx->config->output_object);
    runtime->protocol_phase = PIL_PROTOCOL_WAIT_SIM_START;
    runtime->expected_step_index = 0u;
    runtime->algorithm_started = 0u;
    runtime->close_pending = 0u;
    runtime->normal_end_pending = 0u;
    runtime->primary_error_latched = 0u;
    pil_start_receiving(
        ctx, PIL_WAIT_TRANSFER, ctx->config->time_us());
}

static void pil_service_wait_connection(Pil *ctx)
{
    Pil_Runtime *runtime = &ctx->runtime;
    int16 result;

    if (runtime->close_pending != 0u)
    {
        result = ctx->config->iodevice_ops->close(
            ctx->config->iodevice_channel);
        if (result == 0)
            return;
        runtime->close_pending = 0u;
        if (result < 0)
        {
            runtime->normal_end_pending = 0u;
            pil_latch_error(ctx, PIL_ERROR_IODEVICE);
        }
        else
        {
            if (runtime->normal_end_pending != 0u)
                runtime->last_error = PIL_ERROR_NONE;
            runtime->normal_end_pending = 0u;
            runtime->primary_error_latched = 0u;
        }
        return;
    }

    result = ctx->config->iodevice_ops->open(ctx->config->iodevice_channel);
    if (result > 0)
        pil_accept_connection(ctx);
    else if (result < 0)
    {
        pil_latch_error(ctx, result == PIL_IODEVICE_DISCONNECTED
            ? PIL_ERROR_DISCONNECTED : PIL_ERROR_IODEVICE);
        pil_terminate_session(ctx, PIL_TERMINATE_ERROR);
    }
}

void Pil_Init(Pil *instance)
{
    if (instance == NULL)
        return;

    memset(&instance->runtime, 0, sizeof(instance->runtime));
    instance->runtime.state = PIL_STATE_INERT;
    if (!pil_config_is_valid(instance->config))
    {
        instance->runtime.last_error = PIL_ERROR_INVALID_ARGUMENT;
        return;
    }

    instance->runtime.protocol_phase =
        PIL_PROTOCOL_WAIT_SIM_START;
    instance->config->algorithm->reset_io(
        instance->config->algorithm_context,
        instance->config->input_object,
        instance->config->output_object);
    instance->runtime.state = PIL_STATE_WAIT_CONNECTION;
}

void Pil_Run(Pil *instance)
{
    if (instance == NULL)
        return;

    switch (instance->runtime.state)
    {
    case PIL_STATE_INERT:
        return;
    case PIL_STATE_WAIT_CONNECTION:
        pil_service_wait_connection(instance);
        break;
    case PIL_STATE_RECEIVING:
        pil_service_receiving(instance);
        break;
    case PIL_STATE_FRAME_READY:
        pil_service_frame_ready(instance);
        break;
    case PIL_STATE_SENDING:
        pil_service_sending(instance);
        break;
    default:
        pil_latch_error(instance, PIL_ERROR_INTERNAL);
        pil_terminate_session(
            instance, PIL_TERMINATE_ERROR);
        break;
    }
}

Pil_Error Pil_GetLastError(const Pil *instance)
{
    return (instance != NULL) ? instance->runtime.last_error
                              : PIL_ERROR_INVALID_ARGUMENT;
}

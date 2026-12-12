#ifndef PIL_PC_ERROR_H
#define PIL_PC_ERROR_H

/*
 * Transport-neutral PC diagnostics shared by the generated W5300 protocol
 * runtime and the Windows serial adapter.
 *
 * The functions are header-only on purpose.  A SCI-only MEX can therefore
 * use the same PcError contract without linking the TCP socket transport.
 */

#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum
{
    PIL_PC_ERROR_NONE = 0,
    PIL_PC_ERROR_ARGUMENT = 1,
    PIL_PC_ERROR_TIMEOUT = 2,
    PIL_PC_ERROR_DISCONNECT = 3,
    PIL_PC_ERROR_SOCKET = 4,
    PIL_PC_ERROR_TRUNCATED = 5,
    PIL_PC_ERROR_MESSAGE_TYPE = 6,
    PIL_PC_ERROR_PAYLOAD_LENGTH = 7,
    PIL_PC_ERROR_PAYLOAD_CAPACITY = 8,
    PIL_PC_ERROR_DSP_RESPONSE = 9,
    PIL_PC_ERROR_INTERNAL = 10,
    PIL_PC_ERROR_STEP_INDEX = 11,
    PIL_PC_ERROR_FIELD_DECODE = 12,
    PIL_PC_ERROR_PORT_ACCESS = 13,
    PIL_PC_ERROR_SERIAL = 14
} pil_pc_error_kind_t;

enum
{
    PIL_PC_ERROR_HAS_STEP_INDEX = 1u << 0,
    PIL_PC_ERROR_HAS_EXPECTED_TYPE = 1u << 1,
    PIL_PC_ERROR_HAS_ACTUAL_TYPE = 1u << 2,
    PIL_PC_ERROR_HAS_EXPECTED_LENGTH = 1u << 3,
    PIL_PC_ERROR_HAS_ACTUAL_LENGTH = 1u << 4,
    PIL_PC_ERROR_HAS_EXPECTED_STEP = 1u << 5,
    PIL_PC_ERROR_HAS_ACTUAL_STEP = 1u << 6,
    PIL_PC_ERROR_HAS_DSP_ERROR = 1u << 7,
    PIL_PC_ERROR_HAS_OS_ERROR = 1u << 8,
    PIL_PC_ERROR_HAS_COM_NUMBER = 1u << 9,
    PIL_PC_ERROR_HAS_REQUESTED_BAUD = 1u << 10,
    PIL_PC_ERROR_HAS_SYSTEM_ERROR_TEXT = 1u << 11,
    PIL_PC_ERROR_HAS_OS_ERROR_CODE = 1u << 12,
    PIL_PC_ERROR_HAS_ACTUAL_BAUD = 1u << 13
};

#define PIL_PC_ERROR_SYSTEM_TEXT_CAPACITY 128u

#define PIL_PC_ERROR_STAGE_SERIAL_OPEN "serial_open"
#define PIL_PC_ERROR_STAGE_SERIAL_CONFIGURE "serial_configure"
#define PIL_PC_ERROR_STAGE_SERIAL_PURGE "serial_purge"
#define PIL_PC_ERROR_STAGE_SEND_FRAME "send_frame"
#define PIL_PC_ERROR_STAGE_RECV_HEADER "recv_header"
#define PIL_PC_ERROR_STAGE_RECV_PAYLOAD "recv_payload"
#define PIL_PC_ERROR_STAGE_WAIT_RESPONSE "wait_response"
#define PIL_PC_ERROR_STAGE_WAIT_OUTPUT_DATA "wait_output_data"

typedef struct
{
    const char *instance;
    pil_pc_error_kind_t kind;
    const char *stage;
    uint32_t available;
    uint32_t com_number;
    uint32_t requested_baud;
    double actual_baud;
    uint32_t step_index;
    uint32_t expected_step;
    uint32_t actual_step;
    uint16_t expected_type;
    uint16_t actual_type;
    uint16_t expected_length;
    uint16_t actual_length;
    uint16_t dsp_error;
    int os_error;
    uint32_t os_error_code;
    char system_error_text[PIL_PC_ERROR_SYSTEM_TEXT_CAPACITY];
} pil_pc_error_t;

static inline void pil_pc_error_reset(pil_pc_error_t *error,
    const char *instance, const char *stage)
{
    if (error != NULL) {
        memset(error, 0, sizeof(*error));
        error->instance = instance;
        error->stage = stage;
    }
}

static inline void pil_pc_error_set_com_and_baud(
    pil_pc_error_t *error, uint32_t com_number, uint32_t requested_baud)
{
    if (error != NULL) {
        error->available |= PIL_PC_ERROR_HAS_COM_NUMBER |
            PIL_PC_ERROR_HAS_REQUESTED_BAUD;
        error->com_number = com_number;
        error->requested_baud = requested_baud;
    }
}

static inline void pil_pc_error_set_com_and_actual_baud(
    pil_pc_error_t *error, uint32_t com_number, uint32_t requested_baud,
    double actual_baud)
{
    pil_pc_error_set_com_and_baud(error, com_number, requested_baud);
    if (error != NULL) {
        error->available |= PIL_PC_ERROR_HAS_ACTUAL_BAUD;
        error->actual_baud = actual_baud;
    }
}

static inline uint16_t pil_pc_error_length_value(uint32_t value)
{
    return value > UINT16_MAX ? UINT16_MAX : (uint16_t)value;
}

static inline void pil_pc_error_set_lengths(pil_pc_error_t *error,
    uint32_t expected_length, uint32_t actual_length)
{
    if (error != NULL) {
        error->available |= PIL_PC_ERROR_HAS_EXPECTED_LENGTH |
            PIL_PC_ERROR_HAS_ACTUAL_LENGTH;
        error->expected_length = pil_pc_error_length_value(expected_length);
        error->actual_length = pil_pc_error_length_value(actual_length);
    }
}

static inline void pil_pc_error_set_system_error_text(
    pil_pc_error_t *error, const char *text)
{
    if (error == NULL) return;
    error->available &= ~PIL_PC_ERROR_HAS_SYSTEM_ERROR_TEXT;
    error->system_error_text[0] = '\0';
    if (text == NULL || text[0] == '\0') return;
    strncpy(error->system_error_text, text,
        PIL_PC_ERROR_SYSTEM_TEXT_CAPACITY - 1u);
    error->system_error_text[PIL_PC_ERROR_SYSTEM_TEXT_CAPACITY - 1u] = '\0';
    if (error->system_error_text[0] != '\0') {
        error->available |= PIL_PC_ERROR_HAS_SYSTEM_ERROR_TEXT;
    }
}

static inline const char *pil_pc_error_kind_name(
    pil_pc_error_kind_t kind)
{
    switch (kind) {
    case PIL_PC_ERROR_NONE: return "none";
    case PIL_PC_ERROR_ARGUMENT: return "argument";
    case PIL_PC_ERROR_TIMEOUT: return "timeout";
    case PIL_PC_ERROR_DISCONNECT: return "disconnect";
    case PIL_PC_ERROR_SOCKET: return "socket";
    case PIL_PC_ERROR_TRUNCATED: return "truncated";
    case PIL_PC_ERROR_MESSAGE_TYPE: return "message_type";
    case PIL_PC_ERROR_PAYLOAD_LENGTH: return "payload_length";
    case PIL_PC_ERROR_PAYLOAD_CAPACITY: return "payload_capacity";
    case PIL_PC_ERROR_DSP_RESPONSE: return "dsp_response";
    case PIL_PC_ERROR_INTERNAL: return "internal";
    case PIL_PC_ERROR_STEP_INDEX: return "step_index";
    case PIL_PC_ERROR_FIELD_DECODE: return "field_decode";
    case PIL_PC_ERROR_PORT_ACCESS: return "port_access";
    case PIL_PC_ERROR_SERIAL: return "serial";
    default: return "unknown";
    }
}

static inline int pil_pc_error_append(char *buffer, size_t capacity,
    size_t *used, const char *format, ...)
{
    int count;
    va_list args;
    if (*used >= capacity) return -1;
    va_start(args, format);
    count = vsnprintf(buffer + *used, capacity - *used, format, args);
    va_end(args);
    if (count < 0 || (size_t)count >= capacity - *used) {
        buffer[capacity - 1u] = '\0';
        return -1;
    }
    *used += (size_t)count;
    return 0;
}

static inline int pil_pc_error_format(const pil_pc_error_t *error,
    char *buffer, size_t capacity)
{
    size_t used = 0u;
    int status = 0;
    if (error == NULL || buffer == NULL || capacity == 0u) return -1;
    buffer[0] = '\0';
    status |= pil_pc_error_append(buffer, capacity, &used,
        "instance=%s", error->instance != NULL ? error->instance : "unknown");
    if ((error->available & PIL_PC_ERROR_HAS_COM_NUMBER) != 0u) {
        status |= pil_pc_error_append(buffer, capacity, &used,
            " COM=%lu", (unsigned long)error->com_number);
    }
    if ((error->available & PIL_PC_ERROR_HAS_REQUESTED_BAUD) != 0u) {
        status |= pil_pc_error_append(buffer, capacity, &used,
            " baud=%lu", (unsigned long)error->requested_baud);
    }
    status |= pil_pc_error_append(buffer, capacity, &used,
        " stage=%s category=%s",
        error->stage != NULL ? error->stage : "unknown",
        pil_pc_error_kind_name(error->kind));
    if ((error->available & PIL_PC_ERROR_HAS_ACTUAL_BAUD) != 0u) {
        status |= pil_pc_error_append(buffer, capacity, &used,
            " actual_baud=%.17g", error->actual_baud);
    }
#define PIL_PC_ERROR_APPEND_IF(flag_, ...) \
    do { if ((error->available & (flag_)) != 0u) { \
        status |= pil_pc_error_append(buffer, capacity, &used, __VA_ARGS__); \
    } } while (0)
    PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_STEP_INDEX,
        " step_index=%lu", (unsigned long)error->step_index);
    PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_EXPECTED_TYPE,
        " expected_type=%u", (unsigned int)error->expected_type);
    PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_ACTUAL_TYPE,
        " actual_type=%u", (unsigned int)error->actual_type);
    PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_EXPECTED_LENGTH,
        " expected_length=%u", (unsigned int)error->expected_length);
    PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_ACTUAL_LENGTH,
        " actual_length=%u", (unsigned int)error->actual_length);
    PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_EXPECTED_STEP,
        " expected_step=%lu", (unsigned long)error->expected_step);
    PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_ACTUAL_STEP,
        " actual_step=%lu", (unsigned long)error->actual_step);
    PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_DSP_ERROR,
        " dsp_error=%u", (unsigned int)error->dsp_error);
    if ((error->available & PIL_PC_ERROR_HAS_OS_ERROR_CODE) != 0u) {
        status |= pil_pc_error_append(buffer, capacity, &used,
            " os_error=%lu", (unsigned long)error->os_error_code);
    } else {
        PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_OS_ERROR,
            " os_error=%d", error->os_error);
    }
    PIL_PC_ERROR_APPEND_IF(PIL_PC_ERROR_HAS_SYSTEM_ERROR_TEXT,
        " system_error=\"%s\"", error->system_error_text);
#undef PIL_PC_ERROR_APPEND_IF
    return status == 0 ? 0 : -1;
}

#ifdef __cplusplus
}
#endif

#endif /* PIL_PC_ERROR_H */

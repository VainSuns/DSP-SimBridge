#ifndef PIL_PROTOCOL_H
#define PIL_PROTOCOL_H

/*
 * Protocol types, error codes, and frame helper declarations
 * for the Pil communication module.
 */

#include "pil_types.h"

/* ---- Message types ---- */
#define PIL_MSG_SIM_START    0x0001u
#define PIL_MSG_INPUT_DATA   0x0002u
#define PIL_MSG_OUTPUT_DATA  0x0003u
#define PIL_MSG_SIM_STOP     0x0004u
#define PIL_MSG_RESPONSE     0x0005u

/* ---- Error codes ---- */
#define PIL_ERR_OK                    0u
#define PIL_ERR_UNKNOWN_TYPE          1u
#define PIL_ERR_PAYLOAD_LENGTH        2u
#define PIL_ERR_CONFIG_MISMATCH       3u
#define PIL_ERR_STATE                 4u
#define PIL_ERR_INTERNAL              5u
#define PIL_ERR_PROTOCOL_VERSION      6u
#define PIL_ERR_STEP_INDEX            7u
#define PIL_ERR_UNSUPPORTED_TYPE      8u

/* ---- Frame size constants ---- */
#define PIL_HEADER_SIZE_BYTES   4u

/* ---- Frame helper functions ---- */

/*
 * Build a frame into tx_frame_words[].
 * Returns total wire bytes (header + payload).
 * tx_frame_words must have enough capacity.
 * payload_words can be NULL if payload_wire_bytes == 0.
 */
Uint32 pil_build_frame(Uint16* tx_frame_words,
                                 Uint16 msg_type,
                                 Uint16 payload_wire_bytes,
                                 const Uint16* payload_words);

/*
 * Parse a 4-byte header (already received as 2 Uint16 words).
 * Extracts type and length in host byte order.
 * Returns 0 on success, -1 on error (e.g. odd length).
 */
int16 pil_parse_header(const Uint16* header_words,
                                 Uint16* msg_type,
                                 Uint16* payload_length);

/*
 * Build a RESPONSE frame with the given error code.
 * Returns total wire bytes.
 */
Uint32 pil_build_response(Uint16* tx_frame_words,
                                    Uint16 error_code);

#endif /* PIL_PROTOCOL_H */

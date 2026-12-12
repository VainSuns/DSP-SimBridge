#ifndef PIL_IODEVICE_H
#define PIL_IODEVICE_H

#include "pil_types.h"

typedef enum
{
    PIL_IODEVICE_CONNECTION_CLOSED = 0,
    PIL_IODEVICE_CONNECTION_OPEN,
    PIL_IODEVICE_CONNECTION_LISTENING,
    PIL_IODEVICE_CONNECTION_CONNECTED,
    PIL_IODEVICE_CONNECTION_PEER_CLOSED,
    PIL_IODEVICE_CONNECTION_ERROR
} Pil_IoConnectionState;

#define PIL_IODEVICE_ERROR (-1)
#define PIL_IODEVICE_DISCONNECTED (-2)

/* Initialize each context once before use. Every operation is non-blocking;
 * negative results distinguish device failure from confirmed peer closure.
 * Shared peripheral initialization is not part of this per-channel contract. */
typedef struct
{
    /* >0: session ready, 0: opening/listening, <0: failure. */
    int16 (*open)(void *channel);
    /* >0: received wire octets; 0: no data; <0: failure. */
    int32 (*recv)(void *channel, Uint16 *data_words,
                  Uint32 capacity_octets);
    /* >0: confirmed send completion; 0: none; <0: failure. */
    int32 (*send)(void *channel, const Uint16 *data_words,
                  Uint32 count_octets);
    /* Every valid positive receive/send result is an even wire-octet count. */
    /* >0: DONE, 0: BUSY, <0: ERROR. Already closed is DONE. */
    int16 (*close)(void *channel);
} Pil_IoDeviceOps;

#endif /* PIL_IODEVICE_H */

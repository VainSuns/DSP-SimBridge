#ifndef C2837X_BLOCK_IODEVICE_H
#define C2837X_BLOCK_IODEVICE_H

#include "c2837x_block_types.h"

typedef enum
{
    C2837X_IODEVICE_CONNECTION_CLOSED = 0,
    C2837X_IODEVICE_CONNECTION_OPEN,
    C2837X_IODEVICE_CONNECTION_LISTENING,
    C2837X_IODEVICE_CONNECTION_CONNECTED,
    C2837X_IODEVICE_CONNECTION_PEER_CLOSED,
    C2837X_IODEVICE_CONNECTION_ERROR
} C2837xBlock_IoConnectionState;

#define C2837X_IODEVICE_ERROR (-1)
#define C2837X_IODEVICE_DISCONNECTED (-2)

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
} C2837xBlock_IoDeviceOps;

#endif /* C2837X_BLOCK_IODEVICE_H */

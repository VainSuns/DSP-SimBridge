#include "c6655_ndk_udp.h"
#include <string.h>
#include <limits.h>
#if !defined(_LITTLE_ENDIAN)
#error C6655 UDP transport requires the little-endian TI target
#endif
typedef char C6655WireLayout[(CHAR_BIT == 8 && sizeof(Uint16) == 2) ? 1 : -1];
static void reset(C6655NdkUdpChannel *c)
{
    c->socket = INVALID_SOCKET;
    c->peer_valid = c->faulted = c->datagram_size = c->consumed = c->retry_pending = 0;
    memset(&c->peer, 0, sizeof(c->peer));
}
/* POLLNVAL and NDK_EBADF mean the descriptor is no longer ours. Leave the
 * fault visible until Core has terminated this session and called close. */
void c6655_ndk_udp_invalidate(C6655NdkUdpChannel *c)
{
    c->socket = INVALID_SOCKET;
    c->faulted = c->retry_pending = 1;
}
static int16 close_channel(void *ref)
{
    C6655NdkUdpChannel *c = (C6655NdkUdpChannel *)ref;
    if (c->socket != INVALID_SOCKET && fdClose(c->socket) < 0) {
        int error = fdError();
        /* The socket may already have released its open reference.
         * Never retry a close against a potentially recycled descriptor. */
        reset(c);
        c->retry_pending = 1;
        return error == NDK_EBADF ? 1 : PIL_IODEVICE_ERROR;
    }
    reset(c);
    return 1;
}
static int16 open_channel(void *ref)
{
    C6655NdkUdpChannel *c = (C6655NdkUdpChannel *)ref;
    struct sockaddr_in address;
    int blocking = 0;
    c->socket = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    if (c->socket == INVALID_SOCKET) { c->retry_pending = 1; return -1; }
    memset(&address, 0, sizeof(address));
    address.sin_family = AF_INET;
    address.sin_port = NDK_htons(c->port);
    address.sin_addr.s_addr = INADDR_ANY;
    if (setsockopt(c->socket, SOL_SOCKET, SO_BLOCKING, &blocking, sizeof(blocking)) < 0 ||
        bind(c->socket, (struct sockaddr *)&address, sizeof(address)) < 0) {
        if (fdError() == NDK_EBADF) c6655_ndk_udp_invalidate(c);
        else (void)close_channel(c);
        c->retry_pending = 1;
        return -1;
    }
    return 1;
}
static int stage(C6655NdkUdpChannel *c)
{
    struct sockaddr_in from;
    int size = sizeof(from), count;
    if (c->datagram_size) return 1;
    /* Initialize the sender address family before recvfrom. */
    from.sin_family = AF_INET;
    count = recvfrom(c->socket, c->rx, sizeof(c->rx), MSG_DONTWAIT,
                    (struct sockaddr *)&from, &size);
    if (count < 0) {
        int error = fdError();
        if (error == NDK_EBADF) c6655_ndk_udp_invalidate(c);
        return error == NDK_EWOULDBLOCK ? 0 : -1;
    }
    /* Peer filtering precedes framing, matching the mature UDP channel. */
    if (c->peer_valid && (from.sin_addr.s_addr != c->peer.sin_addr.s_addr ||
                         from.sin_port != c->peer.sin_port)) return 0;
    if (!c->peer_valid) { c->peer = from; c->peer_valid = 1; }
    if (count < 4 || (unsigned)count > C6655_NDK_MAX_DATAGRAM || (count & 1) ||
        (unsigned)count != 4u + (c->rx[2] | ((unsigned)c->rx[3] << 8))) return -1;
    c->datagram_size = (Uint16)count; c->consumed = 0;
    return 1;
}
static int32 receive(void *ref, Uint16 *words, Uint32 capacity)
{
    C6655NdkUdpChannel *c = (C6655NdkUdpChannel *)ref;
    Uint32 n;
    int ready;
    if (c->faulted) return -1;
    if (!capacity) return 0;
    ready = stage(c);
    if (ready <= 0) { if (ready < 0) c->faulted = 1; return ready; }
    n = c->datagram_size - c->consumed;
    if (n > capacity) n = capacity;
    /* Never combine two datagrams into one Core receive call. */
    memcpy(words, c->rx + c->consumed, n);
    c->consumed += (Uint16)n;
    if (c->consumed == c->datagram_size) c->datagram_size = c->consumed = 0;
    return (int32)n;
}
static int32 transmit(void *ref, const Uint16 *words, Uint32 count)
{
    C6655NdkUdpChannel *c = (C6655NdkUdpChannel *)ref;
    int result;
    if (c->faulted || count > C6655_NDK_MAX_DATAGRAM) return -1;
    if (!count) return 0;
    /* Core can reject a header before consuming the buffered datagram body. */
    c->datagram_size = c->consumed = 0;
    /* NDK sendto copies the whole datagram before returning. */
    result = sendto(c->socket, (void *)words, (int)count, MSG_DONTWAIT,
                   (struct sockaddr *)&c->peer, sizeof(c->peer));
    if (result < 0) {
        int error = fdError();
        if (error == NDK_EWOULDBLOCK || error == NDK_ENOBUFS) return 0;
        if (error == NDK_EBADF) c6655_ndk_udp_invalidate(c);
        else c->faulted = 1;
        return -1;
    }
    /* Complete local datagram submission is not a remote acknowledgement. */
    if ((Uint32)result != count) { c->faulted = 1; return -1; }
    return result;
}
static int16 transport_open(void *ref)
{
    C6655NdkUdpChannel *c = (C6655NdkUdpChannel *)ref;
    int ready;
    if (c->faulted) return PIL_IODEVICE_ERROR;
    if (c->socket == INVALID_SOCKET)
        return open_channel(c) < 0 ? PIL_IODEVICE_ERROR : 0;
    if (c->peer_valid) return 1;
    ready = stage(c);
    if (ready < 0) c->faulted = 1;
    return ready;
}
const Pil_IoDeviceOps c6655_ndk_udp_ops = {
    transport_open, receive, transmit, close_channel
};

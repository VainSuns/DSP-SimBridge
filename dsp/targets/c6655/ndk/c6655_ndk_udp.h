#ifndef C6655_NDK_UDP_H
#define C6655_NDK_UDP_H
#include "pil_iodevice.h"
#include "c6655_ndk_api.h"
#define C6655_NDK_MAX_DATAGRAM 1472u
typedef struct {
    Uint16 port;
    SOCKET socket;
    struct sockaddr_in peer;
    Uint16 peer_valid, faulted, datagram_size, consumed, retry_pending;
    /* An extra octet detects oversized datagrams even if recvfrom truncates. */
    unsigned char rx[C6655_NDK_MAX_DATAGRAM + 1u];
} C6655NdkUdpChannel;
#define C6655_NDK_UDP_CHANNEL_INITIALIZER(port_) { (port_), INVALID_SOCKET, {0}, 0, 0, 0, 0, 0, {0} }
void c6655_ndk_udp_invalidate(C6655NdkUdpChannel *channel);
extern const Pil_IoDeviceOps c6655_ndk_udp_ops;
#endif

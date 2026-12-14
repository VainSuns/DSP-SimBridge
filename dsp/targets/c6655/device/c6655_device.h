#ifndef C6655_DEVICE_H
#define C6655_DEVICE_H

#include <stdint.h>

int c6655_device_init(void);
void c6655_device_read_mac(uint8_t mac[6]);

#endif

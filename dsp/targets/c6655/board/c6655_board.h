#ifndef C6655_BOARD_H
#define C6655_BOARD_H

#include <stdint.h>

/* Board hooks return zero on success. The startup status retains failures. */
int c6655_board_init(void);                       /* Before BIOS_start. */
int c6655_board_phy_init(uint32_t phy_addr);      /* Each MDIO open, before link wait. */
int c6655_board_get_mac(uint8_t mac[6]);          /* Board MAC source only. */

#endif

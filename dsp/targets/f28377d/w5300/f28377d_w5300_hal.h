#ifndef F28377D_W5300_HAL_H
#define F28377D_W5300_HAL_H

/*
 * W5300 hardware abstraction layer for F28377D.
 * Provides register read/write, FIFO stream I/O, and socket register helpers.
 */

#include "F28x_Project.h"
#include "f28377d_w5300_regs.h"

/* Driver-internal preconditions; _DEBUG builds diagnose programmer errors.
 * Generated release configurations require no per-call validation. */
#ifdef _DEBUG
#include <assert.h>
#define F28377D_W5300_ASSERT(condition) assert(condition)
#else
#define F28377D_W5300_ASSERT(condition) ((void)0)
#endif

/* ---- Reset pin ---- */
#define F28377D_W5300_RESET_PIN 99
#define F28377D_W5300_RESET_ASSERT_US  2u
#define F28377D_W5300_RESET_SETTLE_US  10000u

/* RTR is in units of 100 us. ARP timeout spans RCR + 1 intervals. */
#define F28377D_W5300_RTR 2000u
#define F28377D_W5300_RCR 8u

/* Fixed first-version allocation for every W5300 socket. */
#define F28377D_W5300_SOCKET_MEMORY_KB     8u
#define F28377D_W5300_SOCKET_MEMORY_BYTES  \
    (F28377D_W5300_SOCKET_MEMORY_KB * 1024u)

/* Project bound for volatile 32-bit size-register snapshots. */
#define F28377D_W5300_STABLE_READ_ATTEMPTS 3u

/* ---- FIFO byte-swap flag ---- */
extern Uint16 f28377d_w5300_fifo_swap;

/* ---- Low-level init / reset ---- */
int16 f28377d_w5300_init(void);
void f28377d_w5300_reset(void);

/* ---- 16-bit register access ---- */
Uint16 f28377d_w5300_read16(Uint32 addr);
void   f28377d_w5300_write16(Uint32 addr, Uint16 data);

/* ---- 8-bit register access (inline) ---- */
static inline Uint16 f28377d_w5300_read8(Uint32 addr)
{
    return (Uint16)(f28377d_w5300_read16(addr) & 0x00FFu);
}

static inline void f28377d_w5300_write8(Uint32 addr, Uint16 data)
{
    f28377d_w5300_write16(addr, data & 0x00FFu);
}

/* ---- Bounded socket command helpers ----
 * issue: one Sn_CR write; configuration and command are caller-owned.
 * poll:  one Sn_CR read, 1 when clear, 0 while busy; caller owns the deadline.
 */
void f28377d_w5300_issue_sn_cr(Uint16 sn, Uint16 command);
int16 f28377d_w5300_poll_sn_cr(Uint16 sn);

/* ---- Socket register inline helpers ---- */
static inline Uint16 f28377d_w5300_is_socket_status(Uint16 status)
{
    return ((status == SOCK_CLOSED) ||
            (status == SOCK_ARP) ||
            (status == SOCK_INIT) ||
            (status == SOCK_LISTEN) ||
            (status == SOCK_SYNSENT) ||
            (status == SOCK_SYNRECV) ||
            (status == SOCK_ESTABLISHED) ||
            (status == SOCK_FIN_WAIT) ||
            (status == SOCK_CLOSING) ||
            (status == SOCK_TIME_WAIT) ||
            (status == SOCK_CLOSE_WAIT) ||
            (status == SOCK_LAST_ACK) ||
            (status == SOCK_UDP) ||
            (status == SOCK_IPRAW) ||
            (status == SOCK_MACRAW) ||
            (status == SOCK_PPPoE)) ? 1u : 0u;
}

static inline Uint16 f28377d_w5300_get_sn_ssr(Uint16 sn)
{
    return f28377d_w5300_read8(Sn_SSR(sn));
}

static inline Uint16 f28377d_w5300_get_sn_mr(Uint16 sn)
{
    return f28377d_w5300_read8(Sn_MR(sn));
}

static inline Uint16 f28377d_w5300_get_sn_ir(Uint16 sn)
{
    return f28377d_w5300_read8(Sn_IR(sn));
}

static inline void f28377d_w5300_set_sn_ir(Uint16 sn, Uint16 ir)
{
    f28377d_w5300_write8(Sn_IR(sn), ir);
}

static inline void f28377d_w5300_set_sn_tx_wrsr(Uint16 sn, Uint32 size)
{
    f28377d_w5300_write16(Sn_TX_WRSR(sn),  (Uint16)(size >> 16));
    f28377d_w5300_write16(Sn_TX_WRSR2(sn), (Uint16)size);
}

/* ---- Network register inline helpers ---- */
static inline void f28377d_w5300_set_subr(Uint32 submask)
{
    f28377d_w5300_write16(SUBR0, (Uint16)(submask >> 16));
    f28377d_w5300_write16(SUBR2, (Uint16)submask);
}

static inline void f28377d_w5300_clear_subr(void)
{
    f28377d_w5300_write16(SUBR0, 0);
    f28377d_w5300_write16(SUBR2, 0);
}

static inline void f28377d_w5300_set_gar(Uint32 gateway)
{
    f28377d_w5300_write16(GAR0, (Uint16)(gateway >> 16));
    f28377d_w5300_write16(GAR2, (Uint16)gateway);
}

static inline void f28377d_w5300_set_sipr(Uint32 ip)
{
    f28377d_w5300_write16(SIPR0, (Uint16)(ip >> 16));
    f28377d_w5300_write16(SIPR2, (Uint16)ip);
}

static inline void f28377d_w5300_set_shar(Uint16 mac01, Uint16 mac23, Uint16 mac45)
{
    f28377d_w5300_write16(SHAR0, mac01);
    f28377d_w5300_write16(SHAR2, mac23);
    f28377d_w5300_write16(SHAR4, mac45);
}

/* ---- Multi-read register helpers ---- */
int16 f28377d_w5300_get_sn_tx_fsr(Uint16 sn, Uint32 *value);
int16 f28377d_w5300_get_sn_rx_rsr(Uint16 sn, Uint32 *value);

/* ---- FIFO stream I/O ----
 *
 * Word mapping documentation:
 *   W5300 FIFO is 16-bit wide. Each FIFO word carries 2 wire bytes.
 *   DSP-native data stores wire byte 0 in the low byte and wire byte 1 in
 *   the high byte. With f28377d_w5300_fifo_swap == 0, write_stream applies
 *   swap16 before the bus write, so the value written is
 *   (byte0 << 8) | byte1. This is the same word produced by the official
 *   WIZnet W5300 wiz_send_data() implementation. With fifo_swap == 1, the
 *   hardware bus performs that byte swap, so the CPU value is unchanged.
 *
 * DSP-native char packing:
 *   Each DSP char (Uint16, lower 8 bits meaningful) maps to one wire byte.
 *   dspData[i] low byte = wire byte (2*i), dspData[i] high byte = wire byte (2*i+1)
 *   This matches the byteswap_L8exp_PIL convention.
 */
Uint32 f28377d_w5300_write_stream(Uint16 sn, const Uint16* dsp_data, Uint32 wire_byte_count);
Uint32 f28377d_w5300_read_stream(Uint16 sn, Uint16* dsp_data, Uint32 wire_byte_count);

#endif /* F28377D_W5300_HAL_H */

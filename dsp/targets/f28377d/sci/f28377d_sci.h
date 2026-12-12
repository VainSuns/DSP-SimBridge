#ifndef F28377D_SCI_H
#define F28377D_SCI_H

#include "pil_iodevice.h"

/*
 * SCI-S2-03 descriptor contract.
 *
 * The descriptor contains only immutable hardware facts.  It deliberately
 * does not contain a generated instance name, a baud-rate request, or any
 * mutable transport state.  RX and TX are independent endpoints.
 */
typedef enum
{
    F28377D_SCI_MODULE_A = 0,
    F28377D_SCI_MODULE_B,
    F28377D_SCI_MODULE_C,
    F28377D_SCI_MODULE_D
} F28377dSciModule;

typedef enum
{
    F28377D_SCI_PIN_STANDARD = 0,
    F28377D_SCI_PIN_PULLUP
} F28377dSciPinType;

typedef enum
{
    F28377D_SCI_QUALIFICATION_SYNC = 0,
    F28377D_SCI_QUALIFICATION_ASYNC
} F28377dSciQualification;

typedef enum
{
    F28377D_SCI_CTRL_TX_ACTIVE_LOW = 0,
    F28377D_SCI_CTRL_TX_ACTIVE_HIGH
} F28377dSciCtrlTxActiveLevel;

typedef struct
{
    Uint16 gpio;
    Uint16 mux;
} F28377dSciPinMuxDescriptor;

typedef struct
{
    F28377dSciPinMuxDescriptor pin;
    F28377dSciPinType pin_type;
    F28377dSciQualification qualification;
} F28377dSciRxEndpoint;

typedef struct
{
    F28377dSciPinMuxDescriptor pin;
    F28377dSciPinType pin_type;
} F28377dSciTxEndpoint;

/* F28377D_SCI_NO_CTRL_GPIO means that no CTRL GPIO is touched. */
#define F28377D_SCI_NO_CTRL_GPIO  0xFFFFu
#define F28377D_SCI_BRR_MIN       1u
#define F28377D_SCI_BRR_MAX       0xFFFFu

typedef struct
{
    Uint16 gpio;
    F28377dSciPinType pin_type;
    F28377dSciCtrlTxActiveLevel tx_active_level;
} F28377dSciCtrlEndpoint;

typedef struct F28377dSciDescriptor
{
    F28377dSciModule module;
    Uint16 brr;
    F28377dSciRxEndpoint rx;
    F28377dSciTxEndpoint tx;
    F28377dSciCtrlEndpoint ctrl;
} F28377dSciDescriptor;

typedef struct
{
    const F28377dSciDescriptor *items;
    Uint16 count;
} F28377dSciDescriptorCollection;

/* F2837xD GPIO numbering is GPIO0 through GPIO168. */
#define F28377D_SCI_MAX_GPIO  168u

/*
 * SCI channel runtime is intentionally per-instance.  The connection state
 * is logical; no SCI peripheral state is cached here.
 */
typedef struct
{
    Uint16 rx_staging_octet;
    Uint16 rx_staging_valid;
    Uint16 software_pending;
    Uint16 ctrl_tx_active;
    const Uint16 *tx_pending_data_words;
    Uint32 tx_pending_total_octets;
    Uint32 tx_pending_queued_octets;
    Pil_IoConnectionState connection_state;
    Uint16 session_cleanup_done;
} F28377dSciChannelRuntime;

typedef struct
{
    const F28377dSciDescriptor *hardware_config;
    F28377dSciChannelRuntime runtime;
} F28377dSciChannel;

#define F28377D_SCI_CHANNEL_INITIALIZER(config_ptr_) \
    { (config_ptr_), { 0u, 0u, 0u, 0u, 0, 0u, 0u, \
                       PIL_IODEVICE_CONNECTION_CLOSED, 0u } }

/* Initializes this channel; the first open->listen owns initial cleanup. */
void f28377d_sci_channel_init(F28377dSciChannel *channel);

extern const Pil_IoDeviceOps f28377d_sci_iodevice_ops;

#endif /* F28377D_SCI_H */

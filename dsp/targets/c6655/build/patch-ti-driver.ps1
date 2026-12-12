# Apply the C6655 lifecycle fixes to build-local copies of the pinned PDK sources.
function Replace-TiDriverText([string]$Source, [string]$Original, [string]$Replacement,
                              [int]$ExpectedCount=1) {
    $Original = $Original.Replace("`r`n", "`n")
    $Replacement = $Replacement.Replace("`r`n", "`n")
    if ([regex]::Matches($Source, [regex]::Escape($Original)).Count -ne $ExpectedCount) {
        throw "Unexpected TI driver source near: $Original"
    }
    return $Source.Replace($Original, $Replacement)
}

function Get-C6655DriverSources([string]$Pdk, [string]$OutputDirectory) {
    $paths = @{
        'nimu_eth.c' = 'ti/transport/ndk/nimu/nimu_eth.c'
        'emac_drv.c' = 'ti/drv/emac/src/emac_drv.c'
        'emac.c' = 'ti/drv/emac/src/emac.c'
        'sgmii.c' = 'ti/drv/emac/src/sgmii.c'
    }
    $sources = @{}
    $encoding = [Text.Encoding]::GetEncoding(28591)
    foreach ($file in $paths.Keys) {
        $original = [IO.File]::ReadAllText((Join-Path $Pdk $paths[$file]), $encoding)
        $sources[$file] = $original.Replace("`r`n", "`n") -replace '(?m)[ \t]+$', ''
    }

    $nimu = $sources['nimu_eth.c']
    $nimu = Replace-TiDriverText $nimu '#include "inc/nimu_eth.h"' @'
#include <xdc/std.h>
#include "inc/nimu_eth.h"
#include "c6655_emac_lifecycle.h"
'@
    $nimu = Replace-TiDriverText $nimu '        Emac_interrupt_init(NIMU_PORT_NUM_USED);' ''
    $nimu = Replace-TiDriverText $nimu '            Osal_emacExitSingleCoreCriticalSection(0);' ''
    $nimu = Replace-TiDriverText $nimu '    emac_close (NIMU_PORT_NUM_USED);' @'
    if (emac_close (NIMU_PORT_NUM_USED) != EMAC_DRV_RESULT_OK)
        return -1;

    pPDI[NIMU_PORT_NUM_USED] = NULL;
    while (PBMQ_count(&ptr_pvt_data->pdi.PBMQ_rawtx))
        PBM_free(PBMQ_deq(&ptr_pvt_data->pdi.PBMQ_rawtx));
    while (PBMQ_count(&ptr_pvt_data->pdi.PBMQ_tx))
        PBM_free(PBMQ_deq(&ptr_pvt_data->pdi.PBMQ_tx));
'@
    $nimu = Replace-TiDriverText $nimu @'
    EMACInit_Core(hEvent);

    return 0;
'@ '    return EMACInit_Core(hEvent);'
    $nimu = Replace-TiDriverText $nimu '        printf ("Error: Unable to allocate memory for the EMAC\n");' @'
        printf ("Error: Unable to allocate memory for the EMAC\n");
        mmFree(ptr_pvt_data);
'@
    $nimu = Replace-TiDriverText $nimu @'
        printf ("Error: Unable to register the EMAC\n");
        return -1;
    }

    pPDI[NIMU_PORT_NUM_USED] = &ptr_pvt_data->pdi;
'@ @'
        printf ("Error: Unable to register the EMAC\n");
        if (!c6655_emac_dma_fault) {
            mmFree(ptr_pvt_data);
            mmFree(ptr_device);
        }
        return -1;
    }

    pPDI[NIMU_PORT_NUM_USED] = &ptr_pvt_data->pdi;
    /* NDK Interrupt_add can enable the RX vector as soon as it creates it. */
    Emac_interrupt_init(NIMU_PORT_NUM_USED);
'@

    $driver = $sources['emac_drv.c']
    $driver = Replace-TiDriverText $driver '#include "inc/emac_loc.h"' @'
#include "inc/emac_loc.h"
#include "c6655_emac_lifecycle.h"

/* CCS diagnostics. EMAC owns the packet on both failures. A negative return
 * from NIMU would make NDK free the same packet a second time. */
volatile Uint32 c6655_emac_tx_no_descriptor;
volatile Uint32 c6655_emac_tx_submit_errors;
'@
    $driver = Replace-TiDriverText $driver @'
    EMAC_FREE_PKT(port_num, (EMAC_PKT_DESC_T *)p_cslPkt_desc);
    emac_queue_push( port_num, &EMAC_TX_QUEUE(port_num), p_cslPkt_desc );
'@ @'
    EMAC_FREE_PKT(port_num, (EMAC_PKT_DESC_T *)p_cslPkt_desc);
    /* Recycled RX descriptors also appear in emac_reset_queue's RX array. */
    p_cslPkt_desc->AppPrivate = 0;
    emac_queue_push( port_num, &EMAC_TX_QUEUE(port_num), p_cslPkt_desc );
'@
    $driver = Replace-TiDriverText $driver '                EMAC_FREE_PKT(port_num, (EMAC_PKT_DESC_T *)&pkt_desc[i]);' @'
                EMAC_FREE_PKT(port_num, (EMAC_PKT_DESC_T *)&pkt_desc[i]);
                pkt_desc[i].AppPrivate = 0;
'@
    $driver = Replace-TiDriverText $driver @'
            EMAC_FREE_PKT(port_num, p_pkt_desc);

            emac_queue_push( port_num, &EMAC_TX_QUEUE(port_num), csl_send_pkt );
'@ @'
            ++c6655_emac_tx_submit_errors;
            EMAC_FREE_PKT(port_num, p_pkt_desc);
            csl_send_pkt->AppPrivate = 0;

            emac_queue_push( port_num, &EMAC_TX_QUEUE(port_num), csl_send_pkt );
'@
    $driver = Replace-TiDriverText $driver @'
        /* Free the packet as the packet did not go on the wire. */
        EMAC_FREE_PKT(port_num, p_pkt_desc);
'@ @'
        ++c6655_emac_tx_no_descriptor;
        EMAC_FREE_PKT(port_num, p_pkt_desc);
'@
    $driver = Replace-TiDriverText $driver '    Uint32                  stat;' ''
    $driver = Replace-TiDriverText $driver @'
        emac_debug_print(("emac_open core %d port %d EMAC_coreInit returned error %08x\n",
               EMAC_CORE_NUM, port_num, i));
        EMAC_CSL_ERROR(port_num)++;
        EMAC_coreDeInit( (Handle)EMAC_COMM_DEV(port_num) );
'@ @'
        emac_debug_print(("emac_open core %d port %d EMAC_coreInit returned error %08x\n",
               EMAC_CORE_NUM, port_num, i));
        EMAC_CSL_ERROR(port_num)++;
        /* All CoreInit failure paths precede RX descriptor handoff to DMA. */
        (void)EMAC_commonDeInit((Handle)EMAC_COMM_DEV(port_num));
'@
    $driver = Replace-TiDriverText $driver @'
        else
        {
            emac_debug_print(("SGMII reset NOT successful........\n"));
        }
'@ @'
        else
        {
            emac_debug_print(("SGMII reset NOT successful........\n"));
            goto sgmii_failed;
        }
'@
    $driver = Replace-TiDriverText $driver @'
            emac_debug_print(("SGMII config NOT successful........\n"));
            return EMAC_DRV_RESULT_OPEN_PORT_ERR;
        }

        /* wait for the Link to Come Up */
        do
        {
            stat = SGMII_REGS->STATUS;
            stat = stat & 0x1;
        } while( stat != 0x1 );
'@ @'
            emac_debug_print(("SGMII config NOT successful........\n"));
            goto sgmii_failed;
        }

        if (c6655_emac_wait_register(&SGMII_REGS->STATUS, 1u, 1u,
                                    C6655_EMAC_LINK_TIMEOUT_US) < 0) {
            printf("C6655 EMAC: SGMII link startup timed out\n");
            goto sgmii_failed;
        }
'@
    $driver = Replace-TiDriverText $driver @'
    return EMAC_DRV_RESULT_OK;
}


/**
 *  @b emac_close
'@ @'
    return EMAC_DRV_RESULT_OK;

sgmii_failed:
    /* Core initialization has handed RX buffers to DMA. Close owns rollback. */
    (void)emac_close(port_num);
    return EMAC_DRV_RESULT_OPEN_PORT_ERR;
}


/**
 *  @b emac_close
'@
    $driver = Replace-TiDriverText $driver @'
    Emac_osalEnterSingleCoreCriticalSection(port_num);

#ifdef MULTI_CORE_DEV
    Emac_osalEnterMultipleCoreCriticalSection(port_num);
    Emac_osalBeginMemAccess((void *)EMAC_COMM_DEV(port_num), sizeof(EMAC_Device));
#endif
    i = EMAC_close( (Handle)EMAC_COMM_DEV(port_num) );
'@ @'
    c6655_emac_disarm();

#ifdef MULTI_CORE_DEV
    Emac_osalEnterMultipleCoreCriticalSection(port_num);
    Emac_osalBeginMemAccess((void *)EMAC_COMM_DEV(port_num), sizeof(EMAC_Device));
#endif
    i = EMAC_close( (Handle)EMAC_COMM_DEV(port_num) );
'@
    $driver = Replace-TiDriverText $driver '        return EMAC_DRV_RESULT_CLOSE_PORT_ERR;' @'
        c6655_emac_dma_fault = 1;
        return EMAC_DRV_RESULT_CLOSE_PORT_ERR;
'@

    $emac = $sources['emac.c']
    $emac = Replace-TiDriverText $emac '#include "inc/emac_loc.h"' @'
#include "inc/emac_loc.h"
#include "c6655_emac_lifecycle.h"
'@
    $emac = Replace-TiDriverText $emac 'while (ECTL_REGS->SOFT_RESET != 0x00000000);  /* Wait until reset has occured */' @'
if (c6655_emac_wait_register(&ECTL_REGS->SOFT_RESET, ~0u, 0u,
                                     C6655_EMAC_REGISTER_TIMEOUT_US) < 0)
        return EMAC_ERROR_DEVICE;
'@
    $emac = Replace-TiDriverText $emac 'while (EMAC_REGS->SOFTRESET != 0x00000000); /* Wait until reset has occured */' @'
if (c6655_emac_wait_register(&EMAC_REGS->SOFTRESET, ~0u, 0u,
                                     C6655_EMAC_REGISTER_TIMEOUT_US) < 0)
        return EMAC_ERROR_DEVICE;
'@
    $emac = Replace-TiDriverText $emac '    Uint32          tmp, index;' '    Uint32          index;'
    $emac = Replace-TiDriverText $emac @'
    /* Teardown RX */
'@ @'
    if (pd->FatalError && (pd->CoreConfig[corenum].ChannelInfo.RxChanEnable ||
                          pd->CoreConfig[corenum].ChannelInfo.TxChanEnable))
        return EMAC_ERROR_MACFATAL;

    /* Teardown RX */
'@
    $teardownWait = @'
            for (tmp = 0; tmp != 0xFFFFFFFC; tmp = *(pRegAddr + index));
          }
          *(pRegAddr + index) = tmp;
'@
    $boundedTeardownWait = @'
            if (c6655_emac_wait_register(pRegAddr + index, ~0u, 0xFFFFFFFCu,
                                         C6655_EMAC_REGISTER_TIMEOUT_US) < 0)
                return EMAC_ERROR_DEVICE;
            *(pRegAddr + index) = 0xFFFFFFFCu;
          }
'@
    $emac = Replace-TiDriverText $emac $teardownWait $boundedTeardownWait 2
    $emac = Replace-TiDriverText $emac '                pd->pEMACCore[corenum]->TxCh[index].WaitQueue.Count--;' ''

    $sgmii = $sources['sgmii.c']
    $sgmii = Replace-TiDriverText $sgmii '#include "inc/emac_loc.h"' @'
#include "inc/emac_loc.h"
#include "c6655_emac_lifecycle.h"
'@
    $boundedSgmiiReset = @'
if (c6655_emac_wait_register(&SGMII_REGS->SOFT_RESET, ~0u, 0u,
                                     C6655_EMAC_REGISTER_TIMEOUT_US) < 0)
        return SGMII_ERROR_DEVICE;
'@
    $sgmii = Replace-TiDriverText $sgmii 'while (SGMII_REGS->SOFT_RESET != 0x00000000);' $boundedSgmiiReset 2

    New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
    $patched = [ordered]@{'nimu_eth.c'=$nimu; 'emac_drv.c'=$driver; 'emac.c'=$emac; 'sgmii.c'=$sgmii}
    foreach ($file in $patched.Keys) {
        $destination = Join-Path $OutputDirectory $file
        [IO.File]::WriteAllText($destination, $patched[$file], $encoding)
        Get-Item -LiteralPath $destination
    }
}

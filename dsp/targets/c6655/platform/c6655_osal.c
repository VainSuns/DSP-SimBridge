#include <xdc/std.h>
#include <xdc/runtime/Error.h>
#include <xdc/runtime/Memory.h>
#include <ti/sysbios/family/c64p/Hwi.h>
#include <ti/sysbios/family/c66/Cache.h>
#include <ti/csl/tistdtypes.h>
#include <c6x.h>
#include <stdint.h>
/* Isolated cache lines prevent descriptor invalidation from losing heap data. */
static uint32_t rounded(uint32_t size) { return (size+127u)&~127u; }
Ptr Osal_nimuMalloc(uint32_t size,uint32_t alignment)
{
    Error_Block error;
    Error_init(&error);
    return Memory_alloc(0,rounded(size),alignment>128u?alignment:128u,&error);
}
void Osal_nimuFree(Ptr ptr,uint32_t size) { if(ptr) Memory_free(0,ptr,rounded(size)); }
void *Osal_emacMalloc(Uint32 size) { return Osal_nimuMalloc(size,128); }
void Osal_emacFree(void *ptr,Uint32 size) { Osal_nimuFree(ptr,size); }
void Osal_emacBeginMemAccess(void *ptr,Uint32 size)
{ Cache_inv(ptr,size,Cache_Type_ALL,TRUE); }
void Osal_emacEndMemAccess(void *ptr,Uint32 size)
{ Cache_wb(ptr,size,Cache_Type_ALL,TRUE); }
static unsigned depth[2];
static unsigned saved[2];
void Osal_emacEnterSingleCoreCriticalSection(Uint32 port)
{
    UInt key;
    unsigned mask;
    if(port>1) return;
    key=Hwi_disable(); mask=port==0 ? (3u<<9) : (3u<<11);
    if(depth[port]++==0) { saved[port]=IER&mask; IER&=~mask; }
    Hwi_restore(key);
}
void Osal_emacExitSingleCoreCriticalSection(Uint32 port)
{
    UInt key;
    unsigned mask;
    if(port>1) return;
    key=Hwi_disable(); mask=port==0 ? (3u<<9) : (3u<<11);
    if(--depth[port]==0) IER=(IER&~mask)|saved[port];
    Hwi_restore(key);
}
/* This firmware is restricted to C6655 core zero. Same-core callers use the
   interrupt mask above; there is no second core sharing EMAC descriptors. */
void Osal_emacEnterMultipleCoreCriticalSection(Uint32 port) { (void)port; }
void Osal_emacExitMultipleCoreCriticalSection(Uint32 port) { (void)port; }

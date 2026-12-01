/* Reuse the mature serial fake and its production-transport regression cases. */
#define main mature_serial_transport_main
#include "pc_serial_host_test.c"
#undef main
#include "pc_case_protocol.h"
#include <assert.h>
#include <math.h>
int main(void)
{
    fake_serial_t fake;c2837x_pc_serial_t serial;c2837x_pc_serial_error_t serial_error;c2837x_pc_error_t error={0};
    uint8_t payload[8];uint16_t type,length;
    assert(mature_serial_transport_main()==0);
    initialize_fake(&fake);assert(initialize_serial(&fake,&serial,&serial_error)==0);
    assert(c2837x_pc_serial_open(&serial,12,&serial_error)==0);
    assert(c2837x_pc_serial_configure(&serial,115200,&serial_error)==0&&fake.configured_baud==115200);
    fake.write_success=0;fake.write_os_error=123;
    assert(pc_case_protocol_send_sim_start(&serial,5,0x11223344,100,&error)==-1);
    assert(error.kind==C2837X_PC_ERROR_SERIAL&&error.os_error_code==123&&!strcmp(error.stage,"send_frame"));
    assert(error.com_number==12&&error.requested_baud==115200&&(error.available&C2837X_PC_ERROR_HAS_ACTUAL_BAUD));
    assert(fabs(error.actual_baud-(50000000.0/(8.0*54.0)))<1e-9&&fake.close_calls==1);
    initialize_fake(&fake);assert(initialize_serial(&fake,&serial,&serial_error)==0);
    assert(c2837x_pc_serial_open(&serial,12,&serial_error)==0);
    {const uint8_t response[]={5,0,2,0,0,0};memcpy(fake.read_source,response,sizeof(response));fake.read_source_length=sizeof(response);}
    fake.read_plan[0]=4;fake.read_plan[1]=1;fake.read_plan_count=2;fake.read_advance_ms=6;
    assert(pc_case_protocol_recv_frame(&serial,&type,&length,payload,sizeof(payload),10,&error)==-1);
    assert(error.kind==C2837X_PC_ERROR_TIMEOUT&&!strcmp(error.stage,"recv_payload")&&error.actual_length==1);
    assert(error.requested_baud==115200&&fabs(error.actual_baud-(50000000.0/(8.0*54.0)))<1e-9);
    puts("Generated SCI binding: nominal configuration, actual-baud diagnostics, saved OS failure and one absolute frame deadline passed.");
    return 0;
}

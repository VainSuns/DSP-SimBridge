#include "pc_case_sfun.h"
#include <assert.h>
#include <string.h>
#include <stdio.h>
int main(void)
{
    const uint8_t golden[]={0x78,0x56,0x34,0x12,0xef,0xbe,0,0,0,0,0,0,0xf4,0x3f};
    SimStruct sim={0};c2837x_pc_error_t error={0};PcCaseSfunOutputTemp temporary,before;
    uint16_t input=0xbeef,output=123;double wide=1.25,out_wide=456;
    uint8_t payload[sizeof(golden)],untouched[sizeof(golden)];
    memset(payload,0xa5,sizeof(payload));memcpy(untouched,payload,sizeof(payload));
    sim.inputs[0]=&input;sim.inputs[1]=NULL;
    assert(pc_case_sfun_pack_input_payload(&sim,0x12345678,payload,&error)==-1);
    assert(error.kind==C2837X_PC_ERROR_PORT_ACCESS&&!memcmp(payload,untouched,sizeof(payload)));
    sim.inputs[1]=&wide;
    assert(pc_case_sfun_pack_input_payload(&sim,0x12345678,payload,&error)==0&&!memcmp(payload,golden,sizeof(payload)));
    memset(&temporary,0xa5,sizeof(temporary));memcpy(&before,&temporary,sizeof(before));
    assert(pc_case_sfun_decode_output_payload(payload,7,&temporary,&error)==-1);
    assert(!memcmp(&before,&temporary,sizeof(before))&&error.kind==C2837X_PC_ERROR_STEP_INDEX&&error.expected_step==7&&error.actual_step==0x12345678);
    assert(pc_case_sfun_decode_output_payload(payload,0x12345678,&temporary,&error)==0);
    sim.outputs[0]=&output;sim.outputs[1]=NULL;
    assert(pc_case_sfun_commit_output_ports(&sim,&temporary,&error)==-1);
    assert(output==123&&out_wide==456&&error.kind==C2837X_PC_ERROR_PORT_ACCESS);
    sim.outputs[1]=&out_wide;
    assert(pc_case_sfun_commit_output_ports(&sim,&temporary,&error)==0&&output==input&&out_wide==wide);
    puts("Generated codec: missing input leaves payload untouched, bad step leaves temporary untouched, output ports commit atomically.");
    return 0;
}

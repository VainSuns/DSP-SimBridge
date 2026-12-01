#include "pc_case_protocol.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>
#ifdef PC_TEST_UDP
typedef PcCasePcUdpSocket Client;
#define START_DEADLINE pc_case_pc_udp_deadline_start
#else
typedef PcCasePcSocket Client;
#define START_DEADLINE pc_case_pc_deadline_start
#endif
static uint64_t now;
static unsigned send_calls,recv_calls,close_calls,send_limit,recv_limit,rx_size,rx_offset,tx_size;
static unsigned wait_delay,receive_delay,send_error_once;
static int last_error;
static uint8_t received[1600],sent[1600];
SOCKET pc_forbidden_socket(int a,int b,int c){(void)a;(void)b;(void)c;assert(!"real socket creation forbidden");return INVALID_SOCKET;}
int pc_forbidden_connect(SOCKET s,const struct sockaddr *a,int n){(void)s;(void)a;(void)n;assert(!"real connect forbidden");return -1;}
BOOL pc_fake_counter(LARGE_INTEGER *value){value->QuadPart=(LONGLONG)now;return TRUE;}
int pc_fake_error(void){return last_error;}
int pc_fake_close(SOCKET s){assert(s==77);++close_calls;return 0;}
int pc_fake_select(int n,fd_set *r,fd_set *w,fd_set *e,const struct timeval *timeout)
{
    unsigned remaining=(unsigned)(timeout->tv_sec*1000+timeout->tv_usec/1000);
    (void)n;(void)r;(void)w; if(e)FD_ZERO(e);
    if(wait_delay>=remaining&&wait_delay){now+=remaining;return 0;}
    now+=wait_delay;return 1;
}
int pc_fake_send(SOCKET s,const char *bytes,int count,int flags)
{
    unsigned n=(unsigned)count;(void)flags;assert(s==77&&send_calls++<20);
    if(send_error_once){send_error_once=0;last_error=WSAEWOULDBLOCK;return SOCKET_ERROR;}
    if(send_limit&&n>send_limit)n=send_limit;
    memcpy(sent+tx_size,bytes,n);tx_size+=n;return (int)n;
}
int pc_fake_recv(SOCKET s,char *bytes,int count,int flags)
{
    unsigned n=rx_size-rx_offset;(void)flags;assert(s==77&&recv_calls++<20);
    if(n>(unsigned)count)n=(unsigned)count;
    if(recv_limit&&n>recv_limit)n=recv_limit;
    memcpy(bytes,received+rx_offset,n);rx_offset+=n;now+=receive_delay;return (int)n;
}
static void prepare(Client *client,PcCasePcError *error,const uint8_t *data,unsigned size)
{
    memset(client,0,sizeof(*client));memset(error,0,sizeof(*error));
    client->native_handle=77;client->valid=1;client->clock_frequency_hz=1000;
    now=send_calls=recv_calls=close_calls=send_limit=recv_limit=rx_offset=tx_size=wait_delay=receive_delay=send_error_once=0;
    rx_size=size;if(size)memcpy(received,data,size);
}
int main(void)
{
    const uint8_t start[]={1,0,6,0,5,0,0x44,0x33,0x22,0x11};
    const uint8_t response[]={5,0,2,0,0,0};
    const uint8_t dsp_error[]={5,0,2,0,4,0};
    const uint8_t wrong_type[]={3,0,2,0,0,0};
    Client client;PcCasePcError error;uint8_t payload[8];uint16_t type,length;
    prepare(&client,&error,0,0);
#ifndef PC_TEST_UDP
    send_limit=3;send_error_once=1;
#endif
    assert(pc_case_protocol_send_sim_start(&client,5,0x11223344,100,&error)==0);
    assert(tx_size==sizeof(start)&&memcmp(sent,start,sizeof(start))==0);
#ifdef PC_TEST_UDP
    assert(send_calls==1);
#else
    assert(send_calls==5);
#endif
    prepare(&client,&error,response,sizeof(response));
#ifndef PC_TEST_UDP
    recv_limit=2;
#endif
    assert(pc_case_protocol_wait_response(&client,100,&error)==0);
#ifdef PC_TEST_UDP
    assert(recv_calls==1);
#else
    assert(recv_calls==3);
#endif
    prepare(&client,&error,dsp_error,sizeof(dsp_error));
    assert(pc_case_protocol_wait_response(&client,100,&error)==-1);
    assert(error.kind==C2837X_PC_ERROR_DSP_RESPONSE&&error.dsp_error==4&&close_calls==1);
    prepare(&client,&error,wrong_type,sizeof(wrong_type));
    assert(pc_case_protocol_wait_response(&client,100,&error)==-1);
    assert(error.kind==C2837X_PC_ERROR_MESSAGE_TYPE&&error.expected_type==5&&error.actual_type==3&&close_calls==1);
    prepare(&client,&error,response,sizeof(response));memset(payload,0xa5,sizeof(payload));
#ifdef PC_TEST_UDP
    receive_delay=10;
#else
    wait_delay=6;
#endif
    assert(pc_case_protocol_recv_frame(&client,&type,&length,payload,sizeof(payload),10,&error)==-1);
    assert(error.kind==C2837X_PC_ERROR_TIMEOUT&&!strcmp(error.stage,"recv_payload")&&close_calls==1&&now==10);
    assert(payload[0]==0xa5);
    prepare(&client,&error,response,3);
    assert(pc_case_protocol_recv_frame(&client,&type,&length,payload,sizeof(payload),100,&error)==-1);
    assert(error.kind==C2837X_PC_ERROR_TRUNCATED&&!strcmp(error.stage,"recv_header")&&error.actual_length==3&&close_calls==1);
#ifdef PC_TEST_UDP
    prepare(&client,&error,0,0);send_limit=3;
    assert(pc_case_protocol_send_sim_start(&client,5,0x11223344,100,&error)==-1);
    assert(send_calls==1&&error.kind==C2837X_PC_ERROR_SOCKET&&close_calls==1&&client.last_transfer_count==3);
    prepare(&client,&error,0,0);send_error_once=1;
    assert(pc_case_protocol_send_sim_stop(&client,100,&error)==-1);
    assert(send_calls==1&&error.kind==C2837X_PC_ERROR_SOCKET&&error.os_error==WSAEWOULDBLOCK&&close_calls==1);
    prepare(&client,&error,response,5);memset(payload,0xa5,sizeof(payload));
    assert(pc_case_protocol_recv_frame(&client,&type,&length,payload,sizeof(payload),100,&error)==-1);
    assert(recv_calls==1&&error.kind==C2837X_PC_ERROR_TRUNCATED&&error.expected_length==2&&error.actual_length==1&&payload[0]==0xa5);
    {const uint8_t extra[]={5,0,2,0,0,0,1,1};prepare(&client,&error,extra,sizeof(extra));}
    assert(pc_case_protocol_recv_frame(&client,&type,&length,payload,sizeof(payload),100,&error)==-1);
    assert(recv_calls==1&&error.kind==C2837X_PC_ERROR_PAYLOAD_LENGTH&&error.actual_length==4);
    prepare(&client,&error,0,0);
    assert(pc_case_protocol_recv_frame(&client,&type,&length,payload,sizeof(payload),100,&error)==-1);
    assert(recv_calls==1&&error.kind==C2837X_PC_ERROR_TRUNCATED&&close_calls==1);
    puts("Generated UDP: one datagram, no retransmission, atomic staging, frame diagnostics and shared deadline passed.");
#else
    prepare(&client,&error,response,5);
    assert(pc_case_protocol_recv_frame(&client,&type,&length,payload,sizeof(payload),100,&error)==-1);
    assert(error.kind==C2837X_PC_ERROR_TRUNCATED&&!strcmp(error.stage,"recv_payload")&&error.actual_length==1&&close_calls==1);
    puts("Generated TCP: partial transfer, would-block retry, frame diagnostics and shared header/payload deadline passed.");
#endif
    return 0;
}

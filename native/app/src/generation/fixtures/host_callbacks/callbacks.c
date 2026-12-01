#include <assert.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include "simstruc.h"
#include "axis_alpha_sfun.h"
static int allocations,frees,fail_allocate;
static void *host_calloc(size_t count,size_t size) {void *p;if(fail_allocate)return NULL;p=calloc(count,size);if(p)allocations++;return p;}
static void host_free(void *p) {if(p)frees++;free(p);}
#define calloc host_calloc
#define free host_free
#include "axis_alpha_sfun.c"
#undef calloc
#undef free
#include "axis_alpha_sfun_io.c"
#ifdef HOST_SCI
typedef c2837x_pc_serial_t Connection;
#define connection(context) (&(context)->serial)
#elif defined(HOST_UDP)
typedef AxisAlphaPcUdpSocket Connection;
#define transport_init axis_alpha_pc_udp_init
#define transport_connect axis_alpha_pc_udp_connect
#define transport_close axis_alpha_pc_udp_close
#define transport_cleanup axis_alpha_pc_udp_cleanup
#define transport_valid axis_alpha_pc_udp_is_valid
#define connection(context) (&(context)->socket)
#else
typedef AxisAlphaPcSocket Connection;
#define transport_init axis_alpha_pc_socket_init
#define transport_connect axis_alpha_pc_socket_connect
#define transport_close axis_alpha_pc_socket_close
#define transport_cleanup axis_alpha_pc_socket_cleanup
#define transport_valid axis_alpha_pc_socket_is_valid
#define connection(context) (&(context)->socket)
#endif
static char events[4096];
static const char *fail_event;
static int receive_mode;
static unsigned next_handle,stop_count;
static uint32_t steps[128];
static uint16_t input_a[2]={0x1234,0x5678};
static float input_b=-2.5f;
static int16_t output_a[2];
static double output_b;
static int event(const char *name) {
    size_t length=strlen(events);assert(length+strlen(name)+2<sizeof(events));
    strcat(events,name);strcat(events,";");return fail_event&&strcmp(fail_event,name)==0;
}
static int error_at(c2837x_pc_error_t *error,const char *name) {
    if(!event(name))return 0;
    c2837x_pc_error_reset(error,"axis_alpha",name);error->kind=C2837X_PC_ERROR_TIMEOUT;return -1;
}
#ifndef HOST_SCI
int transport_init(Connection *socket,c2837x_pc_error_t *error) {memset(socket,0,sizeof(*socket));return error_at(error,"init");}
int transport_connect(Connection *socket,const char *ip,uint16_t port,uint32_t timeout,c2837x_pc_error_t *error) {
    assert(strcmp(ip,"192.168.1.100")==0);assert(port==5000);assert(timeout==123);
    if(error_at(error,"connect"))return -1;socket->valid=1;socket->native_handle=++next_handle;return 0;
}
void transport_close(Connection *socket) {event("close");socket->valid=0;}
void transport_cleanup(Connection *socket) {(void)socket;event("cleanup");}
int transport_valid(const Connection *socket) {return socket&&socket->valid;}
#else
static int serial_event(c2837x_pc_serial_error_t *error,const char *name) {
    if(!event(name))return 0;memset(error,0,sizeof(*error));error->kind=C2837X_PC_SERIAL_ERROR_OS;error->operation=name;error->os_error=5;return -1;
}
int c2837x_pc_serial_init(Connection *serial,c2837x_pc_serial_error_t *error) {memset(serial,0,sizeof(*serial));return serial_event(error,"init");}
int c2837x_pc_serial_open(Connection *serial,uint32_t com,c2837x_pc_serial_error_t *error) {assert(com>0);if(serial_event(error,"open"))return -1;serial->valid=1;serial->com_number=com;serial->native_handle=++next_handle;return 0;}
int c2837x_pc_serial_configure(Connection *serial,uint32_t baud,c2837x_pc_serial_error_t *error) {(void)serial;assert(baud==115200);return serial_event(error,"configure");}
int c2837x_pc_serial_purge(Connection *serial,uint32_t flags,c2837x_pc_serial_error_t *error) {(void)serial;assert(flags==3);return serial_event(error,"purge");}
void c2837x_pc_serial_close(Connection *serial) {event("close");serial->valid=0;}
int c2837x_pc_serial_is_valid(const Connection *serial) {return serial&&serial->valid;}
void c2837x_pc_serial_error_to_pc_error(const c2837x_pc_serial_error_t *source,const char *instance,const char *stage,uint32_t baud,c2837x_pc_error_t *error) {
    c2837x_pc_error_reset(error,instance,stage);error->kind=C2837X_PC_ERROR_SERIAL;error->os_error_code=source->os_error;error->available=C2837X_PC_ERROR_HAS_OS_ERROR_CODE;c2837x_pc_error_set_com_and_baud(error,source->com_number,baud);
}
#endif
int axis_alpha_protocol_send_sim_start(Connection *socket,uint16_t version,uint32_t hash,uint32_t timeout,c2837x_pc_error_t *error) {
    assert(socket->valid);assert(version==1);assert(hash==AXIS_ALPHA_SFUN_INTERFACE_HASH);assert(timeout==456);return error_at(error,"start");
}
int axis_alpha_protocol_wait_response(Connection *socket,uint32_t timeout,c2837x_pc_error_t *error) {assert(socket->valid);assert(timeout==456);return error_at(error,"response");}
int axis_alpha_protocol_send_sim_stop(Connection *socket,uint32_t timeout,c2837x_pc_error_t *error) {assert(socket->valid);assert(timeout==78);stop_count++;return error_at(error,"stop");}
static uint32_t read32(const uint8_t *p) {return (uint32_t)p[0]|((uint32_t)p[1]<<8)|((uint32_t)p[2]<<16)|((uint32_t)p[3]<<24);}
static void write32(uint8_t *p,uint32_t value) {unsigned i;for(i=0;i<4;i++)p[i]=(uint8_t)(value>>(i*8));}
int axis_alpha_protocol_send_input_data(Connection *socket,uint8_t *frame,uint16_t length,uint32_t timeout,c2837x_pc_error_t *error) {
    static const uint8_t golden[]={0x34,0x12,0x78,0x56,0,0,0x20,0xc0};
    assert(socket->valid);assert(length==12);assert(timeout==456);
    assert(memcmp(frame+8,golden,sizeof(golden))==0);steps[socket->native_handle]=read32(frame+4);return error_at(error,"input");
}
int axis_alpha_protocol_wait_output_data(Connection *socket,uint8_t *payload,uint16_t *length,uint32_t capacity,uint32_t timeout,c2837x_pc_error_t *error) {
    assert(socket->valid);assert(capacity==16);assert(timeout==456);
    if(error_at(error,"output"))return -1;
    if(receive_mode==1||receive_mode==2) {
        c2837x_pc_error_reset(error,"axis_alpha","recv_payload");error->kind=receive_mode==1?C2837X_PC_ERROR_TIMEOUT:C2837X_PC_ERROR_TRUNCATED;
        error->available=C2837X_PC_ERROR_HAS_ACTUAL_TYPE|C2837X_PC_ERROR_HAS_ACTUAL_LENGTH;
        error->actual_type=AXIS_ALPHA_TYPE_OUTPUT_DATA;error->actual_length=2;return -1;
    }
    memset(payload,0,16);write32(payload,steps[socket->native_handle]+(receive_mode==3?1:0));
    payload[4]=0xf9;payload[5]=0xff;payload[6]=9;payload[14]=0xf4;payload[15]=0x3f;
    *length=receive_mode==4?14:16;return 0;
}
static void prepare(SimStruct *sim,mxArray *parameter) {
    memset(sim,0,sizeof(*sim));memset(parameter,0,sizeof(*parameter));memset(&observed,0,sizeof(observed));
    memset(events,0,sizeof(events));fail_event=NULL;fail_allocate=0;receive_mode=0;output_a[0]=11;output_a[1]=22;output_b=33;
    sim->inputs[0]=input_a;sim->inputs[1]=&input_b;sim->outputs[0]=output_a;sim->outputs[1]=&output_b;
#ifdef HOST_SCI
    parameter->numeric=1;parameter->elements=1;parameter->value=7;sim->params[0]=parameter;sim->params_count=1;sim->param_tunable[0]=-1;
#endif
}
static void initialize(SimStruct *sim) {
    mdlInitializeSizes(sim);mdlInitializeSampleTimes(sim);assert(sim->error_status==NULL);
#ifdef HOST_SCI
    mdlCheckParameters(sim);assert(sim->param_tunable[0]==0);
#endif
}
static void test_initialization(void) {
    SimStruct sim;mxArray parameter;int failure;
    prepare(&sim,&parameter);initialize(&sim);
    assert(sim.input_port_count==2&&sim.output_port_count==2);
    assert(observed.input_width[0]==2&&observed.input_width[1]==1&&observed.output_width[0]==2&&observed.output_width[1]==1);
    assert(observed.input_type[0]==SS_UINT16&&observed.input_type[1]==SS_SINGLE&&observed.output_type[0]==SS_INT16&&observed.output_type[1]==SS_DOUBLE);
    assert(observed.feedthrough[0]&&observed.feedthrough[1]&&observed.contiguous[0]&&observed.contiguous[1]);
    assert(observed.samples==1&&observed.sample==0.000125&&observed.offset==0&&observed.pwork==1&&observed.dwork==1);
    assert(sim.dwork_width==512&&observed.dwork_type==SS_UINT8&&observed.dwork_state==0);
    assert(sim.options==(SS_OPTION_EXCEPTION_FREE_CODE|SS_OPTION_CALL_TERMINATE_ON_EXIT));assert(events[0]==0);
    for(failure=0;failure<3;failure++) {
        prepare(&sim,&parameter);observed.fail_input=failure==0;observed.fail_output=failure==1;observed.fail_dwork=failure==2;
        mdlInitializeSizes(&sim);assert(sim.error_status!=NULL);assert(events[0]==0);assert(sim.pwork==NULL);mdlTerminate(&sim);
    }
    prepare(&sim,&parameter);sim.params_count=3;mdlInitializeSizes(&sim);assert(sim.input_port_count==0&&observed.pwork==0);
}
static void test_start_failures(void) {
    static const char *failures[]={"init",
#ifdef HOST_SCI
        "open","configure","purge",
#else
        "connect",
#endif
        "start","response"};
    SimStruct sim;mxArray parameter;size_t index;
    for(index=0;index<sizeof(failures)/sizeof(failures[0]);index++) {
        int before_allocations=allocations,before_frees=frees;unsigned stops=stop_count;
        prepare(&sim,&parameter);initialize(&sim);fail_event=failures[index];mdlStart(&sim);
        assert(sim.pwork==NULL&&sim.error_status!=NULL&&strstr(sim.error_status,"instance=axis_alpha")!=NULL);
#ifdef HOST_SCI
        assert(strstr(sim.error_status,"COM=7")&&strstr(sim.error_status,"baud=115200")&&strstr(sim.error_status,"actual_baud="));
#else
        assert(strstr(events,"cleanup;")!=NULL);
#endif
        assert(allocations-before_allocations==1&&frees-before_frees==1);mdlTerminate(&sim);assert(stop_count==stops);
    }
    prepare(&sim,&parameter);initialize(&sim);fail_allocate=1;mdlStart(&sim);assert(sim.pwork==NULL&&sim.error_status!=NULL&&events[0]==0);
}
static void test_lifecycle_and_isolation(void) {
    SimStruct first,second;mxArray p1,p2;AxisAlphaSfunContext *a,*b;unsigned stops;
    prepare(&first,&p1);initialize(&first);mdlStart(&first);a=first.pwork;assert(a&&a->step_index==0&&a->session_started);
#ifdef HOST_SCI
    assert(strcmp(events,"init;open;configure;purge;start;response;")==0);
#else
    assert(strcmp(events,"init;connect;start;response;")==0);
#endif
    prepare(&second,&p2);initialize(&second);mdlStart(&second);b=second.pwork;assert(b&&a!=b&&connection(a)->native_handle!=connection(b)->native_handle);
    events[0]=0;mdlOutputs(&first,0);assert(strcmp(events,"input;output;")==0);assert(first.error_status==NULL&&a->step_index==1&&b->step_index==0);
    assert(output_a[0]==-7&&output_a[1]==9&&output_b==1.25);mdlOutputs(&first,0);mdlOutputs(&second,0);assert(a->step_index==2&&b->step_index==1);
    stops=stop_count;fail_event="stop";first.error_status="existing simulation failure";mdlTerminate(&first);
    assert(first.pwork==NULL&&strcmp(first.error_status,"existing simulation failure")==0&&stop_count==stops+1);
    mdlTerminate(&first);assert(stop_count==stops+1);fail_event=NULL;mdlOutputs(&second,0);assert(b->step_index==2&&second.error_status==NULL);mdlTerminate(&second);
}
static void test_step_failures(void) {
    SimStruct sim;mxArray parameter;int failure;
    for(failure=0;failure<9;failure++) {
        AxisAlphaSfunContext *context;unsigned stops;
        prepare(&sim,&parameter);initialize(&sim);mdlStart(&sim);context=sim.pwork;assert(context);events[0]=0;
        if(failure==0)sim.inputs[1]=NULL;
        if(failure==1)fail_event="input";
        if(failure==2)fail_event="output";
        if(failure>=3&&failure<=6)receive_mode=failure-2;
        if(failure==7)sim.outputs[1]=NULL;
        if(failure==8)context->session_started=0;
        mdlOutputs(&sim,0);assert(sim.error_status&&context->step_index==0&&!context->session_started&&!connection(context)->valid);
        assert(output_a[0]==11&&output_a[1]==22&&output_b==33);assert(strstr(sim.error_status,"step_index=0"));
        if(failure==0||failure==8)assert(strstr(events,"input;")==NULL);
        if(failure==5)assert(context->error.kind==C2837X_PC_ERROR_STEP_INDEX);
        if(failure==6||failure==4)assert(context->error.kind==C2837X_PC_ERROR_PAYLOAD_LENGTH);
        if(failure==7)assert(context->error.kind==C2837X_PC_ERROR_PORT_ACCESS);
#ifdef HOST_SCI
        assert(strstr(sim.error_status,"COM=7")&&strstr(sim.error_status,"actual_baud="));
        if(failure==3)assert(context->error.kind==C2837X_PC_ERROR_TIMEOUT);
#else
        /* Preserve the original TCP/UDP callback's legacy error normalization. */
        if(failure==3)assert(context->error.kind==C2837X_PC_ERROR_PAYLOAD_LENGTH);
#endif
        stops=stop_count;mdlTerminate(&sim);assert(stop_count==stops&&sim.pwork==NULL);
    }
    prepare(&sim,&parameter);observed.no_error_storage=1;mdlOutputs(&sim,0);assert(sim.error_status&&strstr(sim.error_status,"context is not initialized"));
}
#ifdef HOST_SCI
static void test_parameters(void) {
    SimStruct sim;mxArray parameter;uint32_t parsed;size_t index;
    const double invalid[]={0,-1,1.5,NAN,INFINITY,4294967296.0};
    for(index=0;index<sizeof(invalid)/sizeof(invalid[0]);index++) {
        prepare(&sim,&parameter);parameter.value=invalid[index];mdlCheckParameters(&sim);assert(sim.error_status);mdlStart(&sim);assert(sim.pwork==NULL&&events[0]==0);
    }
    for(index=0;index<4;index++) {
        prepare(&sim,&parameter);if(index==0)parameter.numeric=0;if(index==1)parameter.complex_value=1;if(index==2)parameter.elements=2;if(index==3)sim.params[0]=NULL;
        mdlCheckParameters(&sim);assert(sim.error_status);mdlStart(&sim);assert(sim.pwork==NULL&&events[0]==0);
    }
    prepare(&sim,&parameter);parameter.value=4294967295.0;assert(axis_alpha_sfun_parse_com_number(&sim,&parsed)==0&&parsed==UINT32_MAX);
}
#endif
int main(void) {
    test_initialization();test_start_failures();test_lifecycle_and_isolation();test_step_failures();
#ifdef HOST_SCI
    test_parameters();
#endif
    assert(allocations==frees);puts("HOST_CALLBACK_BEHAVIOR_PASS");return 0;
}

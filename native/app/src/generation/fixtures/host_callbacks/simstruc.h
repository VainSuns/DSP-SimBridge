#ifndef HOST_CALLBACK_OBSERVER_H
#define HOST_CALLBACK_OBSERVER_H
/* Extend the existing MATLAB-era SimStruct stub; only external Simulink effects are observed. */
#include "legacy_simstruc.h"
#include <string.h>
typedef struct {
    int input_width[8],output_width[8],input_type[8],output_type[8];
    int feedthrough[8],contiguous[8],samples,pwork,dwork,dwork_type,dwork_state;
    double sample,offset;
    int fail_input,fail_output,fail_dwork,no_error_storage;
} HostObservation;
static HostObservation observed;
#undef ssSetNumInputPorts
#undef ssSetNumOutputPorts
#define ssSetNumInputPorts(S,N) ((S)->input_port_count=(N),!observed.fail_input)
#define ssSetNumOutputPorts(S,N) ((S)->output_port_count=(N),!observed.fail_output)
#undef ssSetInputPortWidth
#undef ssSetOutputPortWidth
#undef ssSetInputPortDataType
#undef ssSetOutputPortDataType
#undef ssSetInputPortDirectFeedThrough
#undef ssSetInputPortRequiredContiguous
#define ssSetInputPortWidth(S,P,W) ((void)(S),observed.input_width[P]=(W))
#define ssSetOutputPortWidth(S,P,W) ((void)(S),observed.output_width[P]=(W))
#define ssSetInputPortDataType(S,P,T) ((void)(S),observed.input_type[P]=(T))
#define ssSetOutputPortDataType(S,P,T) ((void)(S),observed.output_type[P]=(T))
#define ssSetInputPortDirectFeedThrough(S,P,V) ((void)(S),observed.feedthrough[P]=(V))
#define ssSetInputPortRequiredContiguous(S,P,V) ((void)(S),observed.contiguous[P]=(V))
#undef ssSetNumSampleTimes
#undef ssSetSampleTime
#undef ssSetOffsetTime
#undef ssSetNumPWork
#undef ssSetNumDWork
#undef ssSetDWorkDataType
#undef ssSetDWorkUsedAsDState
#undef ssGetDWork
#define ssSetNumSampleTimes(S,N) ((void)(S),observed.samples=(N))
#define ssSetSampleTime(S,I,T) ((void)(S),(void)(I),observed.sample=(T))
#define ssSetOffsetTime(S,I,T) ((void)(S),(void)(I),observed.offset=(T))
#define ssSetNumPWork(S,N) ((void)(S),observed.pwork=(N))
#define ssSetNumDWork(S,N) ((void)(S),observed.dwork=(N),!observed.fail_dwork)
#define ssSetDWorkDataType(S,I,T) ((void)(S),(void)(I),observed.dwork_type=(T))
#define ssSetDWorkUsedAsDState(S,I,V) ((void)(S),(void)(I),observed.dwork_state=(V))
#define ssGetDWork(S,I) ((void)(I),observed.no_error_storage?NULL:(void *)(S)->dwork)
#endif

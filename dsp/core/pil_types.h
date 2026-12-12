#ifndef PIL_TYPES_H
#define PIL_TYPES_H
#if defined(PIL_TARGET_C6655)
#include <stdint.h>
typedef uint16_t Uint16;
typedef uint32_t Uint32;
typedef int16_t int16;
typedef int32_t int32;
typedef float float32;
typedef double float64;
#else
#include "F28x_Project.h"
#endif
#endif

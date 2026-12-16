/* CPU1 standalone RAM image. 20 MHz XTAL, 200 MHz SYSCLK. */
#include "F28x_Project.h"
#include "f28377d_board.h"

void Board_Init(void)
{
    DINT;
    InitSysCtrl();
    InitGpio();
    InitPieCtrl();
    IER = 0;
    IFR = 0;
    InitPieVectTable();
}

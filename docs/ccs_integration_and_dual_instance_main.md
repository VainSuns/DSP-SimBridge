# F28377D 的 CCS 集成与双实例入口

PIL Workbench V5 支持 CPU1 的 RAM 和 Flash 工程。新建板卡和旧项目默认使用 RAM 与内置 CMD，也可只生成源码并集成到已有工程。W5300/TCP、W5300/UDP 和 SCI 按板卡实际使用的 IoDevice 生成。C6655 固件参见 [C6655 构建说明](c6655_integration.md)。

## 快速构建

1. 打开构建设置，在开发环境中选择 F28377D。CCS 根目录应包含 `ccs/eclipse/eclipsec.exe`，C2000Ware 根目录应包含 `device_support/f2837xd`。已验证的组合为 CCS 12.7、C2000 CGT 22.6.1.LTS、C2000Ware 5.04.00.00。
2. 在板卡页启用「生成 CCS 工程文件」，选择开发环境、ABI 和运行位置。目标为 F28377D CPU1，内置板级实现假定 20 MHz 外部晶振和 200 MHz 系统时钟。不同硬件请在板级源码页提供匹配的 `void Board_Init(void)`。
3. 配置算法和通信，设置 DSP 输出目录，选择 Debug 或 Release，执行「生成并全部构建」。只编译 DSP 时可先「生成工程」再「编译 DSP」。产物位于 `target_<id>/Debug/` 或 `target_<id>/Release/`，包括工程同名的 .out 与 .map。Debug 和 Release 都可选择 RAM 或 Flash。Release 使用 -O2。构建只生成文件，不会连接或烧写板卡。
4. 切换运行位置、CMD、ABI 或开发环境时，重新生成并核对 CCS 元数据的替换提示，再重新构建。手工改动过的工程配置会进入冲突确认流程。SDK 文件是外部链接，迁移机器后需重新关联本机环境并重新生成。

### 链接命令文件

- 在「CCS 工程」中选择「内置」或「自定义」。两者都只向工程写入一个主链接文件 `linker/F28377D_cpu1.cmd`。首次升级时，工作台会清理未修改的旧 `linker/ram.cmd`。如果改过旧文件，先将需要的内容保存到工程外，再在预览中选择归档。保留两个主链接文件会导致重复定义。
- 内置 RAM 将 `codestart` 放在 `0x000000`。内置 Flash 放在 `0x080000`，使用同一个 `F2837xD_CodeStartBranch.asm`。Flash 模式为两种构建配置定义 `_FLASH`。`InitSysCtrl` 将 `.TI.ramfunc` 复制到本地 RAM 后调用 `InitFlash`。上电启动还取决于板卡启动配置。
- 自定义时从目标工程外选择主 `.cmd` 文件。工作台按字节复制并复核外部文件，原件不会被修改。改动原件后请重新生成。本地副本已修改时需在预览中选择保留或归档并替换。依赖的其他文件不会随主 CMD 自动复制。
- 自定义布局须匹配当前运行位置与 ABI。CCS 已链接 `F2837xD_Headers_nonBIOS_cpu1.cmd`。请勿再次包含寄存器 CMD。自定义模式下 `_system_pre_init` 使用默认代码段，必须在 C 数据初始化前即可执行。Flash 布局须提供 `RamfuncsLoadStart`、`RamfuncsLoadSize`、`RamfuncsRunStart` 等符号，COFFABI 需加前导下划线。自定义板级实现需负责对应的初始化。

### 启动与内存

- 独立工程包含 .project、.ccsproject、.cproject、`linker/F28377D_cpu1.cmd`、`project/ram_start.c`、`board/f28377d_board.c` 及 `main.c`。TI 的启动汇编、寄存器定义和设备初始化源码由工程链接到 C2000Ware。不要重复加入 SDK 自带的 RAM 主链接文件。
- 仅用于 CPU1 独占 GS0～GS15 的场景。加载前须确保 CPU2 未占用共享 RAM。运行库调用 `_system_pre_init`，在 C 数据初始化前配置并检查所有 GS 块归属，不清空已加载的内容。若归属锁定且无法切换，启动会停在检查处。
- 内置 Flash 布局将代码和常量放入 Flash，GS0～GS15 用于数据。内置 RAM 布局中，GS0～GS7 优先用于代码和常量，GS8～GS15 优先用于全局数据，允许大段使用其他可用区域。D1 用于栈，M1 用于堆。保留引导区域以及 M1 和 GS15 末尾各 8 个字。使用 .map 核对实际分配，单个大数组仍需连续空间。
- `main` 依次执行 `Board_Init`、自定义文件中选定的初始化函数、`Pil_PlatformInit`、各实例的 `Pil_Init`，然后轮询 `Pil_Run`。自定义函数返回非零或平台初始化失败时不进入轮询。
- 已有 CPU1 工程可关闭「生成 CCS 工程文件」，保留源码输出。此时工作台跳过该目标的 CCS 编译，入口、板级初始化、自定义函数调用、启动和链接布局由已有工程负责。建议单独使用一个干净的输出目录，避免旧入口或旧链接文件参与构建。

## 1. 生成输出与编译边界

在 PIL Workbench 中生成文件后，每块板对应的 `target_<id>` 目录包含以下内容。

~~~text
<dsp_root>/target_<id>/
  sources.json
  compiler.opt
  core/
  platform/
  w5300/        # 按需
  sci/          # 按需
  project/
  instances/<internal_name>/
~~~

手动集成时，以本次生成的 `sources.json` 加入 C 源文件，按 `compiler.opt` 设置 ABI 和包含路径。每个公共源文件只加入一次。旧输出可能留在磁盘上，使用本次清单可避免编入旧实例或同名核心文件。

公共 DSP 文件始终存在：

~~~text
core/pil.h
core/pil_types.h
core/pil_protocol.h
core/pil_iodevice.h
core/pil.c
core/pil_protocol.c
core/pil_internal.h
core/pil_config_internal.h
platform/pil_platform.h
platform/f28377d_platform.h
platform/f28377d_platform.c
platform/f28377d_timer2.c
~~~

工程描述文件始终由生成器提供：

~~~text
project/pil_project.h
project/pil_project.c
~~~

### W5300 条件文件

只要工程中存在 W5300/TCP 或 W5300/UDP 实例，就会生成共享 W5300 文件：

~~~text
w5300/f28377d_w5300_regs.h
w5300/f28377d_w5300_device.h
w5300/f28377d_w5300_device.c
w5300/f28377d_w5300_hal.h
w5300/f28377d_w5300_socket.h
w5300/f28377d_w5300_hal.c
w5300/f28377d_w5300_socket.c
~~~

只有存在 W5300/TCP 实例时才生成 TCP channel：

~~~text
w5300/f28377d_w5300_channel.h
w5300/f28377d_w5300_channel.c
~~~

只有存在 W5300/UDP 实例时才生成 UDP channel：

~~~text
w5300/f28377d_w5300_udp_channel.h
w5300/f28377d_w5300_udp_channel.c
~~~

### SCI 条件文件

只要工程中存在 SCI 实例，还会生成：

~~~text
sci/f28377d_sci.h
sci/f28377d_sci.c
~~~

因此 SCI-only 工程不应从旧 W5300 工程手工带入 W5300 源文件；TCP-only、
UDP-only、TCP+UDP、UDP+SCI 和 TCP+UDP+SCI 工程分别只加入本次 Generate
实际列出的条件文件。生成器会在项目描述中设置平台能力标志，使平台初始化
只启用当前工程存在的传输。

### 实例文件

每个实例都生成配置、用户配置、算法头文件和 I/O 文件：

~~~text
instances/<internal_name>/<internal_name>_config.h
instances/<internal_name>/<internal_name>_user_config.h
instances/<internal_name>/<internal_name>_algorithm.h
instances/<internal_name>/<internal_name>_config.c
instances/<internal_name>/<internal_name>_io.c
~~~

算法源码支持内置源码、外部源码和手动导入。前两种方式输出
`instances/<internal_name>/<internal_name>_algorithm.c`，外部源码按原始字节复制。
手动导入时由用户提供实现，生成器仍然输出接口头文件、实例配置和 I/O 文件。
自定义文件按板卡复制到指定目录。请结合 `sources.json` 核对编译源文件，避免同时编译原件与副本。

## 2. 手动集成的 CCS 工程设置

按目标板和 TI 编译器版本设置 C28x 编译选项、链接命令文件和启动代码。
生成输出的公共 include 根为：

~~~text
target_<id>
target_<id>/custom
target_<id>/core
target_<id>/platform
target_<id>/project
target_<id>/w5300    # 按需
target_<id>/sci      # 按需
target_<id>/instances/<internal_name>
~~~

头文件与源文件位于同一模块；按生成的 compiler.opt 配置包含路径。需要同时加入目标工程实际使用的 TI device
support/bitfield 头文件与库，并确保 F28x_Project.h 和对应外设寄存器定义
可见。

V5 使用 DSP Core API 3。CCS 工程的 EABI/COFFABI 设置须与该 Target 一致。升级旧工程时整体重新生成并编译 DSP 文件。

## 3. 手动集成的 main 示例

平台初始化只调用一次，且必须在任何实例运行前完成。典型结构为：

~~~c
#include "pil.h"
#include "pil_project.h"

int16 main(void)
{
    /* 按目标板工程完成时钟、PIE、看门狗和 TI 外设基础初始化。 */

    if (Pil_PlatformInit() < 0) {
        /* 记录平台错误；不要继续运行实例。 */
        for (;;) {
        }
    }

    Pil_Init(&g_instance_a);
    Pil_Init(&g_instance_b);

    for (;;) {
        Pil_Run(&g_instance_a);
        Pil_Run(&g_instance_b);
    }
}
~~~

g_instance_a、g_instance_b 只是说明调用顺序的占位名；真实实例对象和
实例数量由生成的 pil_project.h/.c 决定。单实例工程只调用一次
Init 和 Run；双实例工程按生成文件中声明的对象逐个调用。

运行期间可通过：

~~~c
Pil_Error error =
    Pil_GetLastError(&g_instance_a);
~~~

读取实例的最后错误。Pil 是不透明类型，应用代码不应直接改写其
内部状态、协议缓冲区或 SCI 运行时结构。

## 4. PlatformInit 的实际行为

当前 PlatformInit 顺序是：

1. 初始化 Timer2。
2. 若工程含 W5300/TCP 或 W5300/UDP，初始化 W5300、片上/外部存储配置和
   网络参数；W5300 platform 只初始化一次。
3. 若工程含 SCI，检查 SCI descriptor，设置 SCI 使用的 LSPCLK，再初始化
   SCI GPIO 复用、pin options 和 SCI 外设。
4. 完成平台初始化并返回成功或平台错误。

SCI 时钟合同为 SYSCLK 200 MHz、LSPCLK divisor 4、LOSPCP encoding 2，
所以 LSPCLK 为 50 MHz。LOSPCP=2 在 SCI 外设初始化前设置一次；没有 SCI
实例时，PlatformInit 不会仅为了 SCI 修改 LSPCLK。SCI descriptor 已包含
生成的 module、BRR、RX/TX 端点 mux、pin type、qualification 和可选 CTRL
配置；CCS main 不应再次手工覆盖这些字段。Actual Baud、Baud Error 和
COM 不属于 DSP SCI descriptor；Actual Baud/错误信息由 PC generated
config 或 PcError 作为诊断提供，LSPCLK 由项目级 Platform configuration
统一设置。

DSP SCI 侧是轮询实现，不使用 SCI 中断或 DMA。SCI CTRL GPIO（若配置）在
发送前置为 TX-active，发送完成后等待 TX FIFO empty 和 TXEMPTY，再恢复
为接收状态。未配置 CTRL 时不执行方向 GPIO 操作。

## 5. TI device support 与硬件责任

DSP 平台代码通过 TI device support/bitfield 接口完成 SCI 外设和 GPIO
配置。用户 CCS 工程必须提供：

- 正确的 TMS320F28377D 设备头文件和寄存器定义；
- 与目标板匹配的时钟、启动和链接配置；
- 所选 SCI 模块对应的 RX/TX GPIO 复用与电气连接；
- 若使用 CTRL GPIO，匹配收发器方向控制的电平极性；
- 与 SCI 端点匹配的物理收发器、地线和电平；
- 手动导入的算法实现以及所需的外部依赖。

App 能力文件只保证生成配置在目标能力范围内，不会验证目标板上实际跳线、
收发器或连接器是否正确。本文不把 half-duplex 方向控制描述为已经完成
硬件验证。

不要在 CCS 工程中增加 bootloader "A" 握手、autobaud 或固定延时来补偿
协议。DSP 平台代码已关闭 SCI autobaud；PC 和 DSP 应使用同一生成的请求
波特率合同。

## 6. W5300、SCI 和混合工程差异

| 工程类型 | 需要的传输源 | PlatformInit 行为 |
| --- | --- | --- |
| 仅 W5300/TCP | W5300 HAL/socket/TCP channel | 初始化 W5300 与网络 |
| 仅 W5300/UDP | W5300 HAL/socket/UDP channel | 初始化 W5300 与网络 |
| W5300/TCP + W5300/UDP | 一份 W5300 HAL/socket + 两类 channel | 共享一次 W5300 与网络初始化 |
| 仅 SCI | SCI 头文件与 c 文件 | 设置 LSPCLK 并初始化 SCI |
| W5300/TCP 或 W5300/UDP + SCI | 对应 W5300 文件与 SCI 文件 | 按生成配置启用 W5300/网络与 SCI |
| W5300/TCP + W5300/UDP + SCI | W5300 common、TCP channel、UDP channel、SCI | 共享一次 W5300/网络并初始化 SCI |

W5300 的网络配置属于板卡上的 W5300 外设。TCP 和 UDP 共用该外设的硬件 Socket 池，每个 IoDevice 的 Socket 和会话状态各自独立。

## 7. 双实例注意事项

双实例的公共平台初始化只有一次。实例之间的 I/O、协议 step、传输资源和
错误状态独立。使用两个 SCI 实例时，必须选择不同的 SCI module；即使两个
模块的 baud 相同，也不能复用同一 SCI 资源或冲突 GPIO。

混合示例的原则是：

~~~text
Pil_PlatformInit()      once
Pil_Init(instance_A)    once
Pil_Init(instance_B)    once
loop:
    Pil_Run(instance_A)
    Pil_Run(instance_B)
~~~

现有 [双实例 main](../examples/f28377d/dual_instance/main.c) 是仓库中的双
W5300/TCP 示例，可用于理解 main 的调用顺序。W5300/UDP 或混合工程应以本次
Generate 的 pil_project.h/.c 和实例符号为准，不要照抄旧实例名
或旧传输初始化代码。

## 8. 错误和停止行为

PlatformInit 返回负值表示平台初始化失败；当前错误类别覆盖 Timer、
W5300 初始化/内存/网络和 SCI 初始化。失败后应用应记录错误并停止实例，
而不是继续调用 Run。

运行时错误由实例错误状态保存，PC 侧生成的 PcError 也会带 instance、
传输类别、阶段以及 SCI 的 requested/actual baud 等诊断信息。应用代码应
保留这些诊断，不要在 main 中静默清除后继续通信。

当前通信实现没有自动重连、重试、重发或固定 sleep。UDP 也不提供 ACK/NAK、
heartbeat、keepalive、peer takeover 或 IP fragmentation based larger-frame
支持；目标板复位、线缆、收发器或参数变化后，应由上层停止并重新初始化
整个会话。

## 9. CCS 集成检查清单

在下载前确认：

- 只使用同一次 Generate 的模块和实例文件；
- 公共核心和 project C 文件没有重复编译；
- 工程 ABI 与该 Target 的 `compiler.opt` 一致；
- F28x_Project.h、TI device support 和链接文件来自目标工程；
- SCI descriptor 的 module、RX/TX GPIO、baud 和 CTRL 电平与硬件一致；
- 混合工程同时包含本次 Generate 列出的 TCP、UDP、SCI 条件文件；W5300 common
  源文件只加入一次；
- 所有实例的 algorithm、I/O 和配置源文件来自同一生成批次；
- PlatformInit 在 Init/Run 之前且只调用一次；
- PlatformInit 失败路径不会进入 Run；
- 下载前保存并记录 CCS 工程使用的生成目录。

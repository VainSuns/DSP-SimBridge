# C6655 固件构建与排障

C6655 使用 Core 0 上的专用 PIL 固件。SYS/BIOS 和 TI NIMU 处理 EMAC RX/TX 中断，PIL 任务通过 NDK 等待 UDP Socket。每块板最多配置 16 路静态 IoDevice，每路使用独立的 UDP 端口和会话。16 路是配置上限，满载时延取决于板上算法和网络负载。

## 板卡与 SDK

- 参考板为 SOM-TL665xF。Bootloader 或 GEL 负责 CPU PLL 和 DDR3。工程中的主频和 DDR3 参数必须与硬件设置一致。
- 内置 SOM-TL665xF 板级源码在 `c6655_board_init()` 开头开启风机，使用 Timer 2 低半部反相输出到 TIMO0。请为风机保留 Timer 2 和 TIMO0。配置失败时启动停止，`c6655_startup_status` 显示 `C6655_STARTUP_BOARD` 和错误码 `-2`。寄存器回读无法确认风机实际转动。已有工程重新生成时，请确认输出的 `board/c6655_board.c` 已包含 `fan_on()`，保留旧副本不会自动合入此改动。
- 使用 CCS 9.3、C6000 Compiler 8.3.5、XDCtools 3.60.02.34 和同一 Processor SDK RTOS C665x 目录下的 SYS/BIOS 6.76.03.01、NDK 3.61.01.01、PDK 2.0.16。不要混入旧 MCSDK 的头文件或库。
- 内置和外部源码模式使用 `board/c6655_board.c`。手动导入模式下由用户提供实现，接口见 `board/c6655_board.h`。启动前的 GPIO、硬件复位和 SERDES 配置放在 `c6655_board_init`。每次 MDIO 打开后通过 `c6655_board_phy_init` 初始化外部 PHY，默认实现不写寄存器。EMAC 负责 MDIO 和 SGMII 控制器，板级代码无需重复初始化。
- 默认 PHY 地址为 1，MAC 来自 eFuse。选择板级 MAC 时需实现 `c6655_board_get_mac`，默认返回失败。三个接口均以 0 表示成功。

## 从工作台生成并编译

1. 在菜单栏右侧打开「设置」，在左侧选择或添加开发环境，在右侧设置 CCS 根目录（包含 `ccs` 和 `xdctools_3_60_02_34_core`）和 SDK 根目录（包含 `bios_6_76_03_01`、`pdk_c665x_2_0_16`、`ndk_3_61_01_01`）。点击「检查环境」，再点「应用」。自动检测只查常用安装位置。配置保存到本机 `%LOCALAPPDATA%/C2837xBlock/environments.json`。
2. 在项目树中选择 C6655 板卡，在「CCS 工程」区启用「生成 CCS 工程文件」。填写英文工程名或留空自动命名。环境可自动匹配，存在多套时选择具体环境。工程配置随项目保存，生成后的 XML 包含本机 SDK 路径，换机后需重新生成。
3. 通过「构建 → DSP 输出目录」选择输出根目录，切换为全部目标、当前目标或勾选多块板。点击「构建 → 生成工程」仅写 DSP，原有「生成预览」仍可同时导出 Host。首次接管已有目录及文件冲突时请核对差异。选择覆盖会先归档冲突文件到输出根目录下的 `.pil-archive`。算法跨板迁移请用完整生成预览核对两块板的文件。
4. 选择 Debug 或 Release，点击「生成并编译」。「构建 → 增量编译」使用已有工程。「构建」菜单还提供全量重建、清理和重建工作空间。不要同时在外部 IDE 构建同一目标。停止构建后如遇工作空间锁或残留产物，确认外部 CCS 已退出，再重建工作空间和全量构建。
5. 点击菜单栏右侧「输出」展开编辑区底部的面板。拖动面板上边缘可调整高度，状态栏与项目树保持原位。切换标签、收起再展开均保留高度。在「问题」中点击带文件行号的 TI 编译诊断可查看源码上下文。构建结果显示每个目标的耗时和产物位置，输出在 `target_<id>/Debug` 或 `target_<id>/Release`。出现错误时检查原始日志。
6. 工作台在 `%LOCALAPPDATA%/C2837xBlock/workspaces` 下按项目、板卡和开发环境创建独立工作空间。重建会启用新的工作空间，保留旧数据。不会复制工程源码。F28377D 可使用独立的 [CCS 12.7 开发环境](ccs_integration_and_dual_instance_main.md) 参与同一批构建。

## 使用 CCS IDE

在 CCS 9.3 使用 Import CCS Projects，选择单个 `target_<id>`。保持工程原位置，避免导入归档或其他板卡。工程包含 .project、.ccsproject、.cproject 和 project/c6655.cfg，已配置 C66 小端 EABI、evm6657 RTSC 平台、目标宏、POSIX 和 SDK 搜索路径。手动导入模式需要自行补齐实现和依赖。使用外部编辑器改动源码后在 IDE 刷新。不要再次添加 SDK 自带的 EMAC、NIMU 源码。

## 开发者回归

在 `native` 下运行 `cargo test -p pil-workbench`。已安装配套工具链时，运行 `cargo test -p pil-workbench ccs_smoke -- --ignored --nocapture`，测试会打印并保留独立临时目录，供核对产物和链接记录。

## 链接核对

- MAP 中的 nimu_eth、emac_drv、emac、sgmii 来自适配源码。参考构建中 `ti.drv.emac.ae66` 只提供 chip、mdio。
- L2 为 768 KiB SRAM 和 256 KiB Cache，两个任务栈共 64 KiB。MSM 从 `0x0C000000` 起使用 1 MiB。
- 从配置的 DDR3 起始地址划出首个 16 MiB 非缓存窗口。确认 `.far:NDK_PACKETMEM`、`emacComm` 和 `systemHeap` 都位于该窗口。
- Simulink 端按 [Simulink/MEX 使用指南](simulink_mex_user_guide.md) 构建对应 MEX。

## 关键问题

- **启动失败。** 在 CCS 查看 `c6655_startup_status.stage` 和 `error`，定位最先失败的初始化阶段及返回码。若阶段是 `C6655_STARTUP_CUSTOM`，查看 `c6655_startup_status.custom_init` 获取当前函数名。[自定义初始化函数](../native/README.md)在板级初始化之后、创建任务之前按列表顺序执行。返回非零时跳过后续函数和 `BIOS_start()`。
- **启动后无法握手。** 先确认固件已启动、SGMII 链路正常、IP 与 UDP 端口和生成配置一致。驱动到达链路等待阶段后，最多等待 3 秒。超时会结束本次启动，排除链路问题后重新启动固件。
- **发送成功但 Host 收不到响应。** 在 CCS 查看两个板级累计计数器。`c6655_emac_tx_no_descriptor` 增长表示没有空闲 TX 描述符，`c6655_emac_tx_submit_errors` 增长表示 EMAC 提交失败。这些计数包含整个网口的流量，无法单独定位某个 Socket。
- **网络退出后无法恢复。** 用 CCS 检查 `c6655_emac_dma_fault`。若置位，说明驱动无法确认 DMA 已停止。固件保留相关缓冲区并停止网络重启，需要复位目标板。
- **仿真异常退出后立即重跑失败。** UDP 会话清理有超时，详见 [UDP 停止与超时](simulink_mex_user_guide.md#udp-停止与超时)。

已使用 TI 工具链完成编译、链接及 map 核对。冷启动、断链恢复及 16 路运行时延仍需实机确认。

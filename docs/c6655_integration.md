# C6655 固件构建与排障

C6655 使用 Core 0 上的专用 PIL 固件。SYS/BIOS 和 TI NIMU 处理 EMAC RX/TX 中断，PIL 任务通过 NDK 等待 UDP Socket。每块板最多配置 16 路静态 IoDevice，每路使用独立的 UDP 端口和会话。16 路是配置上限，满载时延取决于板上算法和网络负载。

## 板卡与 SDK

- 参考板为 SOM-TL665xF。Bootloader 或 GEL 负责 CPU PLL 和 DDR3。工程中的主频和 DDR3 参数必须与硬件设置一致。
- 固定依赖为 MCSDK 2.1.2.6、PDK C6657 1.1.2.6、NDK 2.21.02.43、SYS/BIOS 6.33.06.50 和 XDCtools 3.23.04.60。参考环境为 CCS 9.3 和 C6000 Compiler 8.3.5。
- 内置和外部源码模式使用 `board/c6655_board.c`。手动导入模式下由用户提供实现，接口见 `board/c6655_board.h`。启动前的 GPIO、硬件复位和 SERDES 配置放在 `c6655_board_init`。每次 MDIO 打开后通过 `c6655_board_phy_init` 初始化外部 PHY，默认实现不写寄存器。EMAC 负责 MDIO 和 SGMII 控制器，板级代码无需重复初始化。
- 默认 PHY 地址为 1，MAC 来自 eFuse。选择板级 MAC 时需实现 `c6655_board_get_mac`，默认返回失败。三个接口均以 0 表示成功。

## CCS 手动编译

1. 建立独立的 C66x SYS/BIOS 工程，选择小端 EABI、C99、RTSC Target `ti.targets.elf.C66` 和 Platform `ti.platforms.evm6657`。通过 RTSC 加载上述 BIOS、NDK、PDK 和 XDCtools。
2. 将单个 `target_<id>` 目录作为链接文件夹加入工程，保持 `project/pil_main.c` 和 `project/c6655.cfg` 各一份。排除工程向导生成的入口、CFG 及重复的内存布局文件。链接文件夹的上级目录包含其他板卡及归档文件，不要一同加入。
3. 在所有编译配置中定义构建变量 `PIL_ROOT` 和 `PDK_PACKAGES`，分别指向该板卡的实际生成目录和 PDK 的 `packages` 目录。设置宏 `PIL_TARGET_C6655`、`C665_PLATFORMS`、`SOC_C6657`、`C6657`。
4. 在 RTSC 的搜索路径之外加入 `${PIL_ROOT}`、`${PIL_ROOT}/core`、`${PIL_ROOT}/instances`、`${PIL_ROOT}/custom`、`${PDK_PACKAGES}/ti/csl`。驱动私有宏由 `drivers/ti/pil_ti_driver_config.h` 提供。
5. CCS 编译 `drivers/ti` 下的四个适配源码。保留 CFG 对 EMAC 库的引用，避免再添加 SDK 原版源码。外部源码会复制到生成目录。手动导入的实现及其 BSP 依赖由 CCS 引入，可用 `sources.json` 核对生成的源文件。已有板级接口实现时，只保留一套实现参与编译。
6. 重新生成后刷新 CCS 工程并手动构建。首次接管旧输出时检查残留的 CFG、驱动和构建目录。新增算法无需单独添加实例头文件路径。

## 链接核对

- MAP 中的 nimu_eth、emac_drv、emac、sgmii 来自适配源码。参考构建中 `ti.drv.emac.ae66` 只提供 chip、mdio。
- L2 为 768 KiB SRAM 和 256 KiB Cache，两个任务栈共 64 KiB。MSM 从 `0x0C000000` 起使用 1 MiB。
- 从配置的 DDR3 起始地址划出首个 16 MiB 非缓存窗口。确认 `.far:NDK_PACKETMEM`、`emacComm` 和 `systemHeap` 都位于该窗口。
- Simulink 端按 [Simulink/MEX 使用指南](simulink_mex_user_guide.md) 构建对应 MEX。

## 关键问题

- **启动失败。** 在 CCS 查看 `c6655_startup_status.stage` 和 `error`，定位最先失败的初始化阶段及返回码。
- **启动后无法握手。** 先确认固件已启动、SGMII 链路正常、IP 与 UDP 端口和生成配置一致。驱动到达链路等待阶段后，最多等待 3 秒。超时会结束本次启动，排除链路问题后重新启动固件。
- **发送成功但 Host 收不到响应。** 在 CCS 查看两个板级累计计数器。`c6655_emac_tx_no_descriptor` 增长表示没有空闲 TX 描述符，`c6655_emac_tx_submit_errors` 增长表示 EMAC 提交失败。这些计数包含整个网口的流量，无法单独定位某个 Socket。
- **网络退出后无法恢复。** 用 CCS 检查 `c6655_emac_dma_fault`。若置位，说明驱动无法确认 DMA 已停止。固件保留相关缓冲区并停止网络重启，需要复位目标板。
- **仿真异常退出后立即重跑失败。** UDP 会话清理有超时，详见 [UDP 停止与超时](simulink_mex_user_guide.md#udp-停止与超时)。

已使用 TI 工具链完成编译、链接及 map 核对。冷启动、断链恢复及 16 路运行时延仍需实机确认。

[TI NDK 2.21 用户指南](https://downloads.ti.com/dsps/dsps_public_sw/sdo_sb/targetcontent/ndk/2_21_00_32/exports/ndk_2_21_00_32/docs/spru523h.pdf)

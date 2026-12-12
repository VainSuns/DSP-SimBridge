# C6655 固件构建与排障

C6655 使用 Core 0 上的专用 PIL 固件。SYS/BIOS 和 TI NIMU 处理 EMAC RX/TX 中断，PIL 任务通过 NDK 等待 UDP Socket。每块板最多配置 16 路静态 IoDevice，每路使用独立的 UDP 端口和会话。16 路是配置上限，满载时延取决于板上算法和网络负载。

## 板卡与 SDK

- 当前板级配置以 SOM-TL665xF 为基线，PHY 地址为 1，MAC 来自芯片 eFuse。启动固件前由板卡 bootloader 或 GEL 初始化 CPU PLL 和 DDR。
- 构建脚本使用 MCSDK 2.1.2.6、PDK C6657 1.1.2.6、NDK 2.21.02.43 和 SYS/BIOS 6.33.06.50。脚本将驱动源复制到构建目录并打补丁，TI 安装目录保持原样。
- `0x80000000` 至 `0x80FFFFFF` 是 NDK 包缓冲区、EMAC 共享区和驱动堆使用的非缓存 DDR 窗口。板卡 DDR 布局调整时，先核对该窗口可用，并在构建后检查 `pil.map` 的 `.far:NDK_PACKETMEM`、`emacComm` 和 `systemHeap`。

## 构建

在 PIL Workbench 生成的 `target_<id>` 目录中运行 PowerShell。将下方路径改为本机的 TI 安装路径。

~~~powershell
.\build_project.ps1 `
  -SdkRoot 'E:\CodeComposerStudio\bios_mcsdk_02_01_02_06' `
  -CompilerRoot 'E:\CodeComposerStudio\CCS9.3\ccs\tools\compiler\ti-cgt-c6000_8.3.5'
~~~

固件为 `build-c6655/pil.out`，链接映射为 `build-c6655/pil.map`。映射中应能找到 `ti_nimu_eth.obj`、`ti_emac_drv.obj`、`ti_emac.obj` 和 `ti_sgmii.obj`。PIL 与网络任务的栈位于 L2 的 `.far:pilTaskStacks` 段，共 64 KiB。Simulink 端按 [Simulink/MEX 使用指南](simulink_mex_user_guide.md) 构建对应 MEX。

## 关键问题

- **启动后无法握手。** 先确认固件已启动、SGMII 链路正常、IP 与 UDP 端口和生成配置一致。驱动到达链路等待阶段后，最多等待 3 秒。超时会结束本次启动，排除链路问题后重新启动固件。
- **发送成功但 Host 收不到响应。** 在 CCS 查看两个板级累计计数器。`c6655_emac_tx_no_descriptor` 增长表示没有空闲 TX 描述符，`c6655_emac_tx_submit_errors` 增长表示 EMAC 提交失败。这些计数包含整个网口的流量，无法单独定位某个 Socket。
- **网络退出后无法恢复。** 用 CCS 检查 `c6655_emac_dma_fault`。若置位，说明驱动无法确认 DMA 已停止。固件保留相关缓冲区并停止网络重启，需要复位目标板。
- **仿真异常退出后立即重跑失败。** UDP 会话清理有超时，详见 [UDP 停止与超时](simulink_mex_user_guide.md#udp-停止与超时)。

已使用 TI 工具链完成编译、链接及 map 核对。冷启动、断链恢复及 16 路运行时延仍需实机确认。

[TI NDK 2.21 用户指南](https://downloads.ti.com/dsps/dsps_public_sw/sdo_sb/targetcontent/ndk/2_21_00_32/exports/ndk_2_21_00_32/docs/spru523h.pdf)

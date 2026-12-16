# PIL Workbench

当前版本为 **V5（5.0.0）**：独立 Rust/egui 配置工具，使用 UTF-8 JSON 工程。一个工程可配置多个 F28377D 和 C6655 板卡，每个算法独占引用一个 IoDevice，IoDevice 再引用板卡和外设。

- F28377D：CPU1 RAM / Flash 编译、内置或自定义 CMD、W5300 TCP/UDP、SCI-A～D，按实际使用的外设生成代码。
- C6655：NDK/UDP、多 Socket、专用 PIL 固件，使用 TI 中断与事件服务。
- Wire V1、Interface Hash、自定义 C MEX S-Function 和逐步仿真方式保持；DSP Core API 已更新为 3，IoDevice 使用 `open/recv/send/close`。旧 DSP 产物须整体重新生成并编译。

从 [GitHub Releases](https://github.com/VainSuns/DSP-SimBridge/releases/latest) 下载 Windows x64 压缩包，解压后运行 `pil-workbench.exe`。也可按 [V5 构建说明](native/README.md#构建与核心检查) 编译后，运行 `native/target/release/pil-workbench.exe`。打开 [多 Target 示例](examples/multi_target/project.json)，按实际板卡修改配置，在代码模块预览，再选择输出目录生成文件。V5 不直接读取 MAT 或旧版本项目，也不自动转换。

V5 使用和源码构建见 [V5 使用说明](native/README.md)。目标固件和仿真分别见 [F28377D/CCS 集成](docs/ccs_integration_and_dual_instance_main.md)、[C6655 固件构建与排障](docs/c6655_integration.md)和 [Simulink/MEX 使用指南](docs/simulink_mex_user_guide.md)。

## 构建环境

| 目标 | 工具链 | 构建配置 |
| --- | --- | --- |
| F28377D CPU1 | CCS 12.7、C2000Ware 5.04 | RAM / Flash，EABI / COFFABI，Debug / Release |
| C6655 | CCS 9.3 | Debug / Release |
| S-Function | MATLAB、Simulink、受支持的 MEX 编译器 | 可单独构建，也可与 DSP 并行构建 |

## 从旧版升级

V5 使用独立的 JSON 工程格式。需要维护旧版 MAT 工程时，可查阅 [V4 MATLAB 配置器及配套测试](https://github.com/VainSuns/DSP-SimBridge/tree/45dc145)。[Wire V1 协议测试向量](Protocol_Test_Vectors.md)继续保留。

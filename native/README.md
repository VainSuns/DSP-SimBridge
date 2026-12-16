# PIL Workbench V5

Rust 配置工具。独立编辑 Target、IoDevice、算法和代码配置；成熟协议、S-Function 与仿真推动方式保持不变。

DSP Core API 现为 3：IoDevice 使用 `open/recv/send/close` 四函数接口。升级旧生成工程时，请整体重新生成并编译 DSP 文件，勿混用 API 2 的头文件和驱动；通信协议和 Host S-Function 不变。

## 使用

1. 按下方说明编译后，打开 `native/target/release/pil-workbench.exe`。新建项目或打开 `examples/multi_target/project.json`，也可从帮助菜单载入示例。
2. 在 Target 中创建板卡及外设，在 IoDevice 中选择所属板卡/外设并配置通道，在算法中选择 IoDevice 并编辑自身接口。一个 IoDevice 只能被一个算法使用。
3. 在「代码」中配置算法源码和 C6655 板级源码，按板卡添加所需的自定义文件。
4. 校验项目并创建生成预览，直接查看文件内容，无需设置输出目录。需要写入时点击“生成文件…”，设置 DSP 和 S-Function 输出目录，核对创建/跳过/替换/保留动作，再点击“写入文件”。
5. 保存为 V5 JSON。打开、退出、载入示例等操作会保护未保存修改；配置不完整时可以确认保存草稿。旧版和 MAT 文件不直接打开。

DSP 和 S-Function 使用两个互不包含的绝对路径。每个输出目录只属于一个工程，另存为独立工程时需重新选择。首次接管非空目录前请核对已有文件，未登记的源文件会保留，可能继续参与 CCS 编译。

每块板卡输出到 `target_<id>`。F28377D 可选择 RAM 或 Flash，默认使用内置 CMD，也可选择外部主 CMD 文件。包含路径见 `compiler.opt`，C6655 的板级实现放在 `board/`，配置文件位于 `project/c6655.cfg`。各板卡的 `sources.json` 列出参与编译的源文件。

写入前核对待确认项。算法实现、用户配置和板级实现默认保留。选择替换已修改文件时，原文件先存入输出根目录的 `.pil-archive/`。算法换板时可以迁移用户实现，修改生成名称则需自行调整旧实现的接口。原始外部文件始终由用户管理。

通过项目菜单的“清理过期文件…”可独立清理，支持已删除全部算法的工程。只有清单中已停用且未修改的生成文件可以直接清理。过期用户文件和修改过的文件需要选择归档或保留。删除板卡后，默认保留其输出目录。

修改算法或外部源码后必须重新预览；仅修改输出目录不影响内容预览。准备写入后修改配置或输出文件会阻止写入，需要重新预览并核对。生成中途失败会列出已完成、失败和未执行文件，不承诺整工程回滚。

## 支持范围

- F28377D：W5300 TCP/UDP 共用 Socket 池；SCI-A～D 各独占通道、GPIO 与波特率校验。
- C6655：Processor SDK RTOS / NDK 3.61 UDP、多 Socket、专用 PIL 固件；使用 TI NIMU 中断与事件服务。每个 NDK 模块首版最多 16 个静态 IoDevice；使用按实际数量生成的 fdPoll 等待表，该配置预算不代表芯片或 FD_SETSIZE 限制。
- 一个工程可含不同型号和同型号多板。依赖按实际使用解析，共享外设只生成/初始化一次。
- 编辑、JSON、规则、接口 Hash、生成与提交全部在 Rust 内运行。仅生成的 MEX 构建脚本和 Simulink 仿真需要 MATLAB。

使用「项目 → 检查配置」检查项目，通过「项目 → 配置问题」定位字段。编译诊断请在底部构建输出的「问题」页查看。

## MATLAB 和联合构建

在「构建 → 构建设置」中指定 MATLAB 根目录、启动方式和可选的 MinGW 根目录。Windows 版内嵌原生 C++ 客户端，运行时直接加载指定 MATLAB 的 Engine 库。建议先在「会话管理」检查版本和编译器。选择输出目录后可生成并全部构建，或分别编译 DSP 与 S-Function。详细步骤见 [MEX 使用指南](../docs/simulink_mex_user_guide.md) 和 [自动构建需求](../requirements/requirements_matlab_auto_build_v1.0.md)。

## CCS 工程

菜单栏右侧的构建工具支持选择目标、配置开发环境、生成与构建。C6655 使用 CCS 9.3，F28377D 使用 CCS 12.7 和 C2000Ware 5.04。两种板卡可在同一项目中按各自环境后台编译。详见 [C6655 操作说明](../docs/c6655_integration.md) 和 [需求与验收](../requirements/requirements_ccs_project_generation_v1.0.md)。

## 源码来源

| 方式 | 算法和板级入口 |
| --- | --- |
| 内置源码 | 提供算法示例、SOM-TL665xF 或 F28377D CPU1 板级实现。 |
| 外部源码 | 按入口选择一个 .c 文件，将其原始内容复制到规定的实现文件名。 |
| 手动导入 | 生成接口和适配文件，入口实现由用户自行复制到工程或在 CCS 中提供。 |

旧 V5 项目使用“引用外部源码”时，打开后需重新选择来源。选择外部源码可沿用原路径。切换到手动导入时，选择“解除管理”可保留先前的实现文件，后续不再更新或清理该文件。

在「自定义文件」中选择板卡，可批量添加 .c、.h 文件。目标目录默认是 `custom`，支持 `platform`、`project`、自定义相对目录和根目录 `.`。保留原文件名，禁止与已有输出重名。只有 .c 文件列入 `sources.json`。额外的包含路径、静态库和手动导入的实现由用户在 CCS 管理。

每个自定义 .c 文件可选择一个初始化函数。新增时只有一个候选就选中它。多个候选时，若仅有一个名称符合 `init`、前缀 `init_` 或后缀 `_init`（忽略大小写），则选中它，否则默认「不调用」。选择和顺序随工程保存，旧工程默认不调用。打开下拉框会重新读取源文件。支持直接定义的外部函数 `void F(void)` 和 `int F(void)`，也接受空括号定义。静态函数、仅声明、宏展开和条件编译块内的定义不参与识别。需要时可在条件块外提供无参包装函数。

F28377D 独立工程的 main.c 在 Board_Init 后、Pil_PlatformInit 前按列表顺序执行自定义初始化，非零返回停止启动。仅生成源码时由已有工程负责调用。

C6655 生成的 `project/pil_main.c` 将初始化回调传给固件。芯片和板级初始化成功后，按列表从上到下执行，可用箭头调整顺序。此时尚未创建任务，也未执行 `BIOS_start()`。`void` 或返回 0 表示继续。非零返回立即停止启动，在 CCS 查看 `c6655_startup_status` 的 `stage`（`C6655_STARTUP_CUSTOM`）、`custom_init`（函数名）和 `error`（原始返回码）。

外部源码和自定义文件共用更新规则。原文件变化时，未修改的副本自动更新。仅修改副本时默认保留。两边都改动时，写入前必须选择保留或归档并替换。缺少原文件时停止生成。已选函数必须在原文件和选择保留的副本中匹配，名称或签名变化后请重新选择。移除自定义文件或更改目标目录后，旧副本可单独选择保留或归档。

## 构建与核心检查

从源码构建 Windows 工作台需要 x64 MSVC、Windows SDK 和 MATLAB C++ Engine 开发文件。可设置环境变量 `PIL_MATLAB_SDK` 为包含 `extern/include/MatlabEngine.hpp` 的 MATLAB 根目录。未指定时从本机注册的安装目录中按路径排序选择首个可用 SDK。建议使用目标环境中最早的版本构建。客户端随工作台单文件发布，运行时 MATLAB 版本由构建设置独立选择。

PC 核心测试覆盖工程、生成器与 Host 自身功能；Host C 测试需要 PATH 中可用的 GCC。Host 的 SimStruct 替身检查不代表真实 MATLAB/MEX 已通过。DSP 代码只使用 TI 目标工具链检查：F28377D CPU1 RAM 和 Flash 已验证 EABI 和 COFFABI 的 Debug、Release 编译链接。C6655 已有编译链接产物。运行验证由用户在实机完成。

在仓库根目录执行：

~~~powershell
cargo build --offline --locked --manifest-path native/Cargo.toml --workspace --bins --examples
cargo test --offline --locked --manifest-path native/Cargo.toml -p pil-workbench --bin pil-workbench
cargo build --offline --locked --release --manifest-path native/Cargo.toml -p pil-workbench --bin pil-workbench
~~~

## 源码模块职责

下表路径相对仓库 `native/`，独立工具包不包含这些源码目录。

| 位置 | 职责 |
| --- | --- |
| app/src/model.rs、project_edit.rs | 工程对象、引用和编辑规则 |
| app/src/session.rs | 工程会话与 Hash 同步 |
| app/src/app/files.rs、generation.rs、jobs.rs | 分别负责文件流程、校验/生成命令和后台任务结果分发 |
| app/src/project_file.rs、project_paths.rs、file_picker.rs | V5 JSON、路径和原生选择器 |
| app/src/devices/ | 外设目录与默认值、通道适配/复制、资源校验和统一依赖解析 |
| app/src/interface.rs | 原接口文本、CRC/Hash 和字节布局 |
| app/src/sources.rs | 外部输入及自定义文件的目标路径校验 |
| app/src/generation/ | DSP/Host 各职责生成器及复用模板 |
| app/src/output.rs、output/ | 预览快照、清单、差异、归档和受保护提交 |
| app/src/pages/、navigation.rs、chrome.rs | 专用页面、导航和命令入口 |
| crates/shared-ui/ | 现有公共控件、主题、字体和图标，无 PIL 业务 |
| ../dsp/core/ | 公共协议、PIL 状态机与四函数接口 |
| ../dsp/targets/f28377d/ | platform、W5300、SCI 模块，头文件与源文件就近放置 |
| ../dsp/targets/c6655/ | device、board、platform、drivers/ti、NDK、runtime 和内部编译检查 |
| ../examples/ | 当前多 Target 工程与 F28377D 双实例入口 |

目标固件和仿真说明见 [F28377D/CCS 集成](../docs/ccs_integration_and_dual_instance_main.md)、[C6655 固件构建与排障](../docs/c6655_integration.md)和 [Simulink/MEX 使用指南](../docs/simulink_mex_user_guide.md)。

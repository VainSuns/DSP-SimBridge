# PIL Workbench V5

Rust 配置工具。独立编辑 Target、IoDevice、算法和代码配置；成熟协议、S-Function 与仿真推动方式保持不变。

DSP Core API 现为 3：IoDevice 使用 `open/recv/send/close` 四函数接口。升级旧生成工程时，请整体重新生成并编译 DSP 文件，勿混用 API 2 的头文件和驱动；通信协议和 Host S-Function 不变。

## 使用

1. 按下方说明编译后，打开 `native/target/release/pil-workbench.exe`。新建项目或打开 `examples/multi_target/project.json`，也可从帮助菜单载入示例。
2. 在 Target 中创建板卡及外设，在 IoDevice 中选择所属板卡/外设并配置通道，在算法中选择 IoDevice 并编辑自身接口。一个 IoDevice 只能被一个算法使用。
3. 在代码模块设置源码模式。支持生成示例、复制外部源码、引用外部源码。
4. 校验项目并创建生成预览，直接查看文件内容，无需设置输出目录。需要写入时点击“生成文件…”，设置 DSP 和 S-Function 输出目录，核对创建/跳过/替换/保留动作，再点击“写入文件”。
5. 保存为 V5 JSON。打开、退出、载入示例等操作会保护未保存修改；配置不完整时可以确认保存草稿。旧版和 MAT 文件不直接打开。

路径沿用绝对路径规则。将示例移动到其他目录后，写入前修改两个输出目录；外部源码路径需指向本机文件。输出不会自动清理历史文件；重命名/删除算法后，旧产物仍保留。C6655 构建使用 sources.json 精确源文件清单，F28377D 工程也应按此清单选取源文件。

生成输出按每个 `target_<id>` 独立组织为 `core/`、`platform/`、`project/`、`instances/<名称>/` 和按需外设模块。C6655 的网络、调度和构建文件分别位于 `ndk/`、`runtime/` 和 `build/`。头文件和源文件位于同一模块。F28377D 的包含路径见 `compiler.opt`，源文件见 `sources.json`。已有 CCS 工程需更新包含路径和源文件列表。

用户算法文件默认保留。修改算法或外部源码后必须重新预览；仅修改输出目录不影响内容预览。准备写入后修改配置或输出文件会阻止写入，需要重新预览并核对。生成中途失败会列出已完成、失败和未执行文件，不承诺整工程回滚。

## 支持范围

- F28377D：W5300 TCP/UDP 共用 Socket 池；SCI-A～D 各独占通道、GPIO 与波特率校验。
- C6655：MCSDK 2.1 / NDK 2.21 UDP、多 Socket、专用 PIL 固件；使用 TI NIMU 中断与事件服务。每个 NDK 模块首版最多 16 个静态 IoDevice；使用按实际数量生成的 fdPoll 等待表，该配置预算不代表芯片或 FD_SETSIZE 限制。
- 一个工程可含不同型号和同型号多板。依赖按实际使用解析，共享外设只生成/初始化一次。
- 编辑、JSON、规则、接口 Hash、生成与提交全部在 Rust 内运行。仅生成的 MEX 构建脚本和 Simulink 仿真需要 MATLAB。

## 构建与核心检查

PC 核心测试覆盖工程、生成器与 Host 自身功能；Host C 测试需要 PATH 中可用的 GCC。Host 的 SimStruct 替身检查不代表真实 MATLAB/MEX 已通过。DSP 代码只使用 TI 目标工具链检查：F28377D 当前记录为编译检查，完整板级链接依赖用户现有工程；C6655 已有编译链接产物。运行验证由用户在实机完成。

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
| app/src/session.rs | 工程会话、Hash 同步和旧产物提示 |
| app/src/app/files.rs、generation.rs、jobs.rs | 分别负责文件流程、校验/生成命令和后台任务结果分发 |
| app/src/project_file.rs、project_paths.rs、file_picker.rs | V5 JSON、路径和原生选择器 |
| app/src/devices/ | 外设目录与默认值、通道适配/复制、资源校验和统一依赖解析 |
| app/src/interface.rs | 原接口文本、CRC/Hash 和字节布局 |
| app/src/generation/ | DSP/Host 各职责生成器及复用模板 |
| app/src/output.rs | 快照、文件动作和受保护提交 |
| app/src/pages/、navigation.rs、chrome.rs | 专用页面、导航和命令入口 |
| crates/shared-ui/ | 现有公共控件、主题、字体和图标，无 PIL 业务 |
| ../dsp/core/ | 公共协议、PIL 状态机与四函数接口 |
| ../dsp/targets/f28377d/ | platform、W5300、SCI 模块，头文件与源文件就近放置 |
| ../dsp/targets/c6655/ | platform、NDK、runtime、build 模块 |
| ../examples/ | 当前多 Target 工程与 F28377D 双实例入口 |

目标固件和仿真说明见 [F28377D/CCS 集成](../docs/ccs_integration_and_dual_instance_main.md)、[C6655 固件构建与排障](../docs/c6655_integration.md)和 [Simulink/MEX 使用指南](../docs/simulink_mex_user_guide.md)。

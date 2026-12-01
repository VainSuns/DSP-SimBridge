//! C6655 dedicated PIL firmware assembly and offline build entry.
use super::*;
use crate::devices::{ResolvedInstance, ResolvedTarget};
use std::fmt::Write;
pub(super) fn assets(root: &Path, result: &mut Build) {
    macro_rules! asset { ($($path:literal),+ $(,)?) => { $(add(result,root,$path,Category::Core,"C6655",None,include_str!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../dsp/targets/c6655/",$path)).into());)+ }; }
    asset!(
        "build/c6655.cfg",
        "build/build.ps1",
        "build/patch-ti-driver.ps1",
        "runtime/c6655_io_wait.h",
        "platform/c6655_platform.h",
        "platform/c6655_emac_lifecycle.h",
        "platform/c6655_emac_lifecycle.c",
        "platform/c6655_firmware.h",
        "platform/c6655_firmware.c",
        "ndk/c6655_network.h",
        "ndk/c6655_nimu_lifecycle.h",
        "ndk/c6655_ndk_wait.h",
        "ndk/c6655_ndk_wait.c",
        "runtime/c6655_pil.h",
        "ndk/c6655_ndk_udp.h",
        "ndk/c6655_ndk_api.h",
        "platform/c6655_platform.c",
        "runtime/c6655_pil.c",
        "platform/c6655_osal.c",
        "ndk/c6655_network.c",
        "ndk/c6655_nimu_lifecycle.c",
        "ndk/c6655_ndk_udp.c"
    );
    add(result,root,"platform/c2837x_block_platform.h",Category::Generated,"C6655",None,"#ifndef C2837X_BLOCK_PLATFORM_H\n#define C2837X_BLOCK_PLATFORM_H\n#include \"c6655_platform.h\"\n#endif\n".into());
}
pub(super) fn project(
    project: &Project,
    target: &ResolvedTarget,
    instances: &[&ResolvedInstance],
    root: &Path,
    result: &mut Build,
) -> Result<(), String> {
    let network = target
        .peripherals
        .iter()
        .find_map(|p| {
            if let PeripheralSettings::Ndk(n) = &p.settings {
                Some(n)
            } else {
                None
            }
        })
        .ok_or("缺少 C6655 网络配置。")?;
    let config = format!(
        "#ifndef C6655_NETWORK_CONFIG_H\n#define C6655_NETWORK_CONFIG_H\n#define C6655_IP_ADDRESS \"{}\"\n#define C6655_IP_MASK \"{}\"\n#define C6655_IP_GATEWAY \"{}\"\n#define C6655_NDK_CHANNEL_LIMIT {}u\n#endif\n",
        devices::canonical_ip(&network.ip).ok_or("IPv4 地址无效。")?,
        devices::canonical_ip(&network.subnet).ok_or("子网掩码无效。")?,
        devices::canonical_ip(&network.gateway).ok_or("网关地址无效。")?,
        devices::NDK_CHANNEL_LIMIT
    );
    add(
        result,
        root,
        "project/c6655_network_config.h",
        Category::Generated,
        "C6655",
        None,
        config,
    );
    let names = instances
        .iter()
        .map(|i| {
            project
                .algorithm(i.algorithm_id)
                .map(|a| a.generated_name.as_str())
                .ok_or("算法不存在。".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut main = String::from("#include \"c6655_firmware.h\"\n#include \"c2837x_block_project.h\"\n");
    for name in &names {
        writeln!(
            main,
            "extern C6655NdkUdpChannel c2837x_block_{name}_iodevice_channel;"
        )
        .unwrap();
    }
    writeln!(
        main,
        "static C2837xBlock *instances[] = {{ {} }};",
        names
            .iter()
            .map(|n| format!("&g_{n}"))
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();
    writeln!(
        main,
        "static C6655NdkUdpChannel *channels[] = {{ {} }};",
        names
            .iter()
            .map(|n| format!("&c2837x_block_{n}_iodevice_channel"))
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();
    writeln!(
        main,
        "static C6655IoWaitItem wait_items[{n}];\n\
         static C6655PilRetry pil_retry[{n}];\n\
         static FDPOLLITEM poll_items[{n}];\n\
         static C6655NdkRetry ndk_retry[{n}];\n\
         static C6655NdkWait network_wait = {{ channels, poll_items, ndk_retry, {n}u, c2837x_block_time_us }};\n\
         static C6655Pil pil = {{ instances, wait_items, pil_retry, {n}u, c2837x_block_time_us, c6655_ndk_wait, &network_wait, 0 }};\n\
         int main(void)\n{{\n    return c6655_firmware_start(&pil, &network_wait);\n}}",
        n = names.len()
    )
    .unwrap();
    add(
        result,
        root,
        "project/pil_main.c",
        Category::Generated,
        "C6655",
        None,
        main,
    );
    let script = format!(
        "param([Parameter(Mandatory=$true)][string]$SdkRoot,[Parameter(Mandatory=$true)][string]$CompilerRoot,[string]$XdcRoot)\n$ErrorActionPreference='Stop'\n& (Join-Path $PSScriptRoot 'build/build.ps1') -SdkRoot $SdkRoot -CompilerRoot $CompilerRoot -ProjectRoot $PSScriptRoot -XdcRoot $XdcRoot\n"
    );
    add(
        result,
        root,
        "build_project.ps1",
        Category::Generated,
        "C6655",
        None,
        script,
    );
    Ok(())
}

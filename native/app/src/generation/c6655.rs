//! C6655 firmware assets and project-specific RTSC/NDK configuration.
use super::*;
use crate::devices::{C6655_NDK_BYTES, ResolvedInstance, ResolvedTarget};
use std::fmt::Write;

pub(super) fn assets(root: &Path, result: &mut Build) {
    macro_rules! assets {
        ($category:expr, $($path:literal),+ $(,)?) => {
            $(add(result, root, $path, $category, "C6655", None,
                include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../dsp/targets/c6655/", $path)).into()
            );)+
        };
    }

    assets!(
        Category::Core,
        "board/c6655_board.h",
        "device/c6655_device.h",
        "device/c6655_device.c",
        "device/c6655_timer.h",
        "device/c6655_timer.c",
        "drivers/ti/pil_ti_driver_config.h",
        "drivers/ti/nimu_eth.c",
        "drivers/ti/emac_drv.c",
        "drivers/ti/emac.c",
        "drivers/ti/sgmii.c",
        "platform/c6655_platform.h",
        "platform/c6655_platform.c",
        "platform/c6655_osal.c",
        "platform/c6655_emac_lifecycle.h",
        "platform/c6655_emac_lifecycle.c",
        "platform/c6655_firmware.h",
        "platform/c6655_firmware.c",
        "ndk/c6655_network.h",
        "ndk/c6655_network.c",
        "ndk/c6655_nimu_lifecycle.h",
        "ndk/c6655_nimu_lifecycle.c",
        "ndk/c6655_ndk_wait.h",
        "ndk/c6655_ndk_wait.c",
        "ndk/c6655_ndk_udp.h",
        "ndk/c6655_ndk_udp.c",
        "ndk/c6655_ndk_api.h",
        "runtime/c6655_io_wait.h",
        "runtime/c6655_pil.h",
        "runtime/c6655_pil.c",
    );
}

fn rtsc_config(config: &C6655Config) -> String {
    // Resolution has checked the usable DDR window and its MAR alignment.
    let base = u64::from(config.ddr3_base);
    let ddr_base = base + C6655_NDK_BYTES;
    let ddr_length = (u64::from(config.ddr3_size_mib) << 20) - C6655_NDK_BYTES;
    render(
        include_str!("templates/c6655.cfg.in"),
        &[
            (
                "CPU_HZ",
                (u64::from(config.cpu_mhz) * 1_000_000).to_string(),
            ),
            ("NDK_BASE", format!("0x{base:08X}")),
            ("NDK_BYTES", format!("0x{C6655_NDK_BYTES:08X}")),
            ("DDR_BASE", format!("0x{ddr_base:08X}")),
            ("DDR_LENGTH", format!("0x{ddr_length:08X}")),
        ],
    )
}

fn network_config(network: &Network) -> Result<String, String> {
    let source = match network.mac_source {
        MacSource::Efuse => 0,
        MacSource::Project => 1,
        MacSource::Board => 2,
    };
    let mut config = format!(
        "#ifndef C6655_NETWORK_CONFIG_H\n\
         #define C6655_NETWORK_CONFIG_H\n\
         #define C6655_IP_ADDRESS \"{}\"\n\
         #define C6655_IP_MASK \"{}\"\n\
         #define C6655_IP_GATEWAY \"{}\"\n\
         #define C6655_NDK_CHANNEL_LIMIT {}u\n\
         #define C6655_PHY_ADDRESS {}u\n\
         #define C6655_MAC_SOURCE {source}\n",
        devices::canonical_ip(&network.ip).ok_or("IPv4 地址无效。")?,
        devices::canonical_ip(&network.subnet).ok_or("子网掩码无效。")?,
        devices::canonical_ip(&network.gateway).ok_or("网关地址无效。")?,
        devices::NDK_CHANNEL_LIMIT,
        network.phy_addr,
    );
    if matches!(network.mac_source, MacSource::Project) {
        let mac = devices::mac_octets(&network.mac).ok_or("MAC 地址无效。")?;
        let values = mac.map(|byte| format!("0x{byte:02X}u")).join(", ");
        writeln!(config, "#define C6655_MAC_ADDRESS {{ {values} }}").unwrap();
    }
    config.push_str("#endif\n");
    Ok(config)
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
    let config = target.c6655.as_ref().ok_or("缺少 C6655 板卡配置。")?;
    add(
        result,
        root,
        "project/c6655.cfg",
        Category::Generated,
        "C6655",
        None,
        rtsc_config(config),
    );
    add(
        result,
        root,
        "project/c6655_network_config.h",
        Category::Generated,
        "C6655",
        None,
        network_config(network)?,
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
    let mut main =
        String::from("#include \"platform/c6655_firmware.h\"\n#include \"pil_project.h\"\n");
    for name in &names {
        writeln!(
            main,
            "extern C6655NdkUdpChannel pil_{name}_iodevice_channel;"
        )
        .unwrap();
    }
    writeln!(
        main,
        "static Pil *instances[] = {{ {} }};",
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
            .map(|n| format!("&pil_{n}_iodevice_channel"))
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
         static C6655NdkWait network_wait = {{ channels, poll_items, ndk_retry, {n}u, pil_time_us }};\n\
         static C6655Pil pil = {{ instances, wait_items, pil_retry, {n}u, pil_time_us, c6655_ndk_wait, &network_wait, 0 }};",
        n = names.len()
    )
    .unwrap();
    let functions: Vec<_> = target
        .custom_files
        .iter()
        .filter_map(|f| f.init.as_ref())
        .collect();
    let start = if functions.is_empty() {
        "c6655_firmware_start(&pil, &network_wait)"
    } else {
        for f in &functions {
            writeln!(main, "extern {};", f.signature()).unwrap();
        }
        main.push_str("\nstatic int pil_custom_init(void)\n{\n");
        if functions.iter().any(|f| f.return_type == InitReturn::Int) {
            main.push_str("    int pil_custom_result;\n");
        }
        for f in functions {
            writeln!(
                main,
                "    c6655_startup_status.custom_init = \"{}\";",
                f.name
            )
            .unwrap();
            match f.return_type {
                InitReturn::Void => writeln!(main, "    {}();", f.name),
                InitReturn::Int => writeln!(main, "    pil_custom_result = {}();\n    if (pil_custom_result) return pil_custom_result;", f.name),
            }.unwrap();
        }
        main.push_str("    return 0;\n}\n\n");
        "c6655_firmware_start_with_init(&pil, &network_wait, pil_custom_init)"
    };
    writeln!(main, "int main(void)\n{{\n    return {start};\n}}").unwrap();
    add(
        result,
        root,
        "project/pil_main.c",
        Category::Generated,
        "C6655",
        None,
        main,
    );
    Ok(())
}

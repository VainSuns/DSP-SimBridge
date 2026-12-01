//! Board-scoped runtime assembly and typed algorithm adapters.
use super::*;
use crate::devices::{ResolvedProject, ResolvedTarget};

macro_rules! core { ($result:expr,$root:expr,$base:literal,$($path:literal),+ $(,)?) => { $(add($result,$root,$path,Category::Core,"runtime",None,include_str!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../dsp/",$base,$path)).into());)+ }; }

pub(super) fn target(
    project: &Project,
    target: &ResolvedTarget,
    resolved: &ResolvedProject,
    root: &Path,
    result: &mut Build,
) -> Result<(), String> {
    let instances: Vec<_> = resolved
        .instances
        .iter()
        .filter(|i| i.target_id == target.id)
        .collect();
    if instances.is_empty() {
        return Ok(());
    }
    let c6655 = target.kind == TargetKind::C6655;
    core!(
        result,
        root,
        "",
        "core/c2837x_block.h",
        "core/c2837x_block_types.h",
        "core/c2837x_block_protocol.h",
        "core/c2837x_block_iodevice.h",
        "core/c2837x_block.c",
        "core/c2837x_block_protocol.c",
        "core/c2837x_block_internal.h",
        "core/c2837x_block_config_internal.h"
    );
    let tcp = instances
        .iter()
        .any(|i| matches!(i.channel, Channel::W5300Tcp { .. }));
    let udp = instances
        .iter()
        .any(|i| matches!(i.channel, Channel::W5300Udp { .. }));
    let sci = instances
        .iter()
        .any(|i| matches!(i.channel, Channel::Serial));
    if !c6655 {
        core!(
            result,
            root,
            "targets/f28377d/",
            "platform/c2837x_block_platform.h",
            "platform/c2837x_block_platform.c",
            "platform/c2837x_block_timer2.c"
        );
        if tcp || udp {
            core!(
                result,
                root,
                "targets/f28377d/",
                "w5300/c2837x_w5300_device.h",
                "w5300/c2837x_w5300_device.c",
                "w5300/c2837x_w5300_regs.h",
                "w5300/c2837x_w5300_hal.h",
                "w5300/c2837x_w5300_socket.h",
                "w5300/c2837x_w5300_hal.c",
                "w5300/c2837x_w5300_socket.c"
            );
        }
        if tcp {
            core!(
                result,
                root,
                "targets/f28377d/",
                "w5300/c2837x_w5300_channel.h",
                "w5300/c2837x_w5300_channel.c"
            );
        }
        if udp {
            core!(
                result,
                root,
                "targets/f28377d/",
                "w5300/c2837x_w5300_udp_channel.h",
                "w5300/c2837x_w5300_udp_channel.c"
            );
        }
        if sci {
            core!(
                result,
                root,
                "targets/f28377d/",
                "sci/c2837x_block_sci.h",
                "sci/c2837x_block_sci.c"
            );
        }
    } else {
        super::c6655::assets(root, result);
    }
    super::dsp_project::render(project, target, &instances, root, result, tcp || udp, sci)?;
    for instance in &instances {
        super::dsp_instance::render(
            project
                .algorithm(instance.algorithm_id)
                .ok_or("算法不存在。")?,
            target,
            instance,
            root,
            result,
        )?;
    }
    let mut sources = result
        .candidates
        .iter()
        .filter(|file| file.path.extension().is_some_and(|ext| ext == "c"))
        .filter_map(|file| file.path.strip_prefix(root).ok())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect::<Vec<_>>();
    sources.extend(
        instances
            .iter()
            .filter_map(|i| project.algorithm(i.algorithm_id))
            .filter(|a| a.source_mode == SourceMode::ExternalReference)
            .map(|a| a.source_path.clone()),
    );
    let manifest = serde_json::to_string_pretty(&sources).map_err(|error| error.to_string())?;
    add(
        result,
        root,
        "sources.json",
        Category::Generated,
        "project",
        None,
        manifest,
    );
    Ok(())
}

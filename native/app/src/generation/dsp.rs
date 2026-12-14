//! Board-scoped runtime assembly and typed algorithm adapters.
use super::*;
use crate::devices::{ResolvedProject, ResolvedTarget};

pub(super) fn platform_header(c6655: bool) -> &'static str {
    if c6655 {
        "platform/pil_platform.h"
    } else {
        "pil_platform.h"
    }
}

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
        "core/pil.h",
        "core/pil_types.h",
        "core/pil_protocol.h",
        "core/pil_iodevice.h",
        "core/pil.c",
        "core/pil_protocol.c",
        "core/pil_internal.h",
        "core/pil_config_internal.h"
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
            "platform/f28377d_platform.h",
            "platform/f28377d_platform.c",
            "platform/f28377d_timer2.c"
        );
        if tcp || udp {
            core!(
                result,
                root,
                "targets/f28377d/",
                "w5300/f28377d_w5300_device.h",
                "w5300/f28377d_w5300_device.c",
                "w5300/f28377d_w5300_regs.h",
                "w5300/f28377d_w5300_hal.h",
                "w5300/f28377d_w5300_socket.h",
                "w5300/f28377d_w5300_hal.c",
                "w5300/f28377d_w5300_socket.c"
            );
        }
        if tcp {
            core!(
                result,
                root,
                "targets/f28377d/",
                "w5300/f28377d_w5300_channel.h",
                "w5300/f28377d_w5300_channel.c"
            );
        }
        if udp {
            core!(
                result,
                root,
                "targets/f28377d/",
                "w5300/f28377d_w5300_udp_channel.h",
                "w5300/f28377d_w5300_udp_channel.c"
            );
        }
        if sci {
            core!(
                result,
                root,
                "targets/f28377d/",
                "sci/f28377d_sci.h",
                "sci/f28377d_sci.c"
            );
        }
    } else {
        super::c6655::assets(root, result);
        super::source::entry(
            result,
            &target.board_source,
            root.join("board/c6655_board.c"),
            "C6655",
            None,
            || {
                crate::sources::builtins::C6655_BOARD
                    .template(target.board_source.builtin.as_deref())
                    .map(str::to_owned)
            },
        )?;
    }
    let (owner, platform) = if c6655 {
        ("C6655", "c6655_platform.h")
    } else {
        ("F28377D", "f28377d_platform.h")
    };
    add(
        result,
        root,
        "platform/pil_platform.h",
        Category::Generated,
        owner,
        None,
        format!(
            "#ifndef PIL_PLATFORM_H\n#define PIL_PLATFORM_H\n#include \"{platform}\"\n#endif\n"
        ),
    );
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
    super::source::custom(result, root, &target.custom_files)?;
    let sources = result
        .candidates
        .iter()
        .filter(|file| {
            file.path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("c"))
        })
        .filter_map(|file| file.path.strip_prefix(root).ok())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect::<Vec<_>>();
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

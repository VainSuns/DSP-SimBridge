//! Standalone CPU1 RAM or Flash project. TI device support stays linked to C2000Ware.
use super::*;
use crate::{ccs, devices::ResolvedInstance, sources::builtins};
use std::fmt::Write;

pub(super) fn generate(
    project: &Project,
    t: &Target,
    instances: &[&ResolvedInstance],
    paths: &[String],
    root: &Path,
    result: &mut Build,
) -> Result<(), String> {
    let name = ccs::name(project, t)?;
    let sdk = match ccs::resolve(t) {
        Ok(e) => e.sdk.to_string_lossy().replace('\\', "/"),
        Err(_)
            if t.ccs.environment.is_empty()
                && t.ccs.profile == ccs::PROFILE
                && ccs::load()?
                    .iter()
                    .filter(|e| e.kind == t.kind)
                    .all(|e| e.check().is_err()) =>
        {
            "${C2000WARE_ROOT}".into()
        }
        Err(e) => return Err(e),
    };
    let device = format!(
        "{}/device_support/f2837xd",
        quick_xml::escape::escape(sdk.trim_end_matches('/'))
    );

    let main = entry_point(project, t, instances)?;
    let mut includes = String::new();
    for path in paths {
        writeln!(
            includes,
            r#"<listOptionValue builtIn="false" value="&quot;${{PROJECT_ROOT}}/{path}&quot;"/>"#
        )
        .unwrap();
    }
    let elf = t.abi == "eabi";
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<?fileVersion 4.0.0?>\n<cproject storage_type_id=\"org.eclipse.cdt.core.XmlProjectDescriptionStorage\">\n<storageModule configRelations=\"2\" moduleId=\"org.eclipse.cdt.core.settings\">\n",
    );
    for (config, id, opt) in [
        ("Debug", "1", ""),
        (
            "Release",
            "2",
            r#"<option id="com.ti.ccstudio.buildDefinitions.C2000_22.6.compilerID.OPT_LEVEL.2" superClass="com.ti.ccstudio.buildDefinitions.C2000_22.6.compilerID.OPT_LEVEL" value="com.ti.ccstudio.buildDefinitions.C2000_22.6.compilerID.OPT_LEVEL.2" valueType="enumerated"/>"#,
        ),
    ] {
        xml.push_str(
            &include_str!("templates/f28377d_ccs/configuration.xml.in")
                .replace("@CONFIG@", config)
                .replace("@LOCATION@", if t.ccs.flash { "Flash" } else { "RAM" })
                .replace(
                    "@FLASH_DEFINE@",
                    if t.ccs.flash {
                        "\n              <listOptionValue builtIn=\"false\" value=\"_FLASH\" />"
                    } else {
                        ""
                    },
                )
                .replace("@ID@", id)
                .replace("@ABI@", &t.abi)
                .replace("@FORMAT@", if elf { "ELF" } else { "COFF" })
                .replace("@OPT@", opt)
                .replace("@INCLUDES@", &includes)
                .replace("@DEVICE@", &device),
        );
    }
    writeln!(xml,r#"</storageModule>
<storageModule moduleId="cdtBuildSystem" version="4.0.0">
<project id="{name}.com.ti.ccstudio.buildDefinitions.C2000.ProjectType.253935156" name="C2000" projectType="com.ti.ccstudio.buildDefinitions.C2000.ProjectType"/>
</storageModule>
</cproject>"#).unwrap();
    for (path, text) in [
        (
            ".project",
            include_str!("templates/f28377d_ccs/project.xml.in")
                .replace("@NAME@", &name)
                .replace("@DEVICE@", &device),
        ),
        (
            ".ccsproject",
            include_str!("templates/f28377d_ccs/ccsproject.xml.in")
                .replace("@ELF@", &elf.to_string()),
        ),
        (".cproject", xml),
        (
            "project/ram_start.c",
            if t.ccs.custom_cmd.is_some() {
                concat!(
                    "#define PIL_CUSTOM_CMD\n",
                    include_str!("templates/f28377d_ccs/ram_start.c")
                )
                .into()
            } else {
                include_str!("templates/f28377d_ccs/ram_start.c").into()
            },
        ),
        (
            "board/f28377d_board.h",
            "#ifndef F28377D_BOARD_H\n#define F28377D_BOARD_H\nvoid Board_Init(void);\n#endif\n"
                .into(),
        ),
        ("main.c", main),
    ] {
        add(
            result,
            root,
            path,
            Category::Generated,
            if path.starts_with('.') {
                "CCS"
            } else {
                "F28377D"
            },
            None,
            text,
        );
    }
    if let Some(path) = &t.ccs.custom_cmd {
        if descendant(root, Path::new(path)) {
            return Err("请从当前 CCS 工程目录外选择 CMD，避免原件和副本同时参与链接。".into());
        }
        let bytes = super::source::external(Path::new(path), result)?;
        if bytes.is_empty() {
            return Err("自定义 CMD 文件为空。".into());
        }
        result.candidates.push(Candidate {
            path: root.join(ccs::CPU1_CMD),
            category: Category::Generated,
            owner: "F28377D".into(),
            algorithm_id: None,
            bytes,
            origin: None,
        });
    } else {
        let cmd = if t.ccs.flash {
            include_str!("templates/f28377d_ccs/flash.cmd")
        } else {
            include_str!("templates/f28377d_ccs/ram.cmd")
        };
        add(
            result,
            root,
            ccs::CPU1_CMD,
            Category::Generated,
            "F28377D",
            None,
            cmd.into(),
        );
    }
    super::source::entry(
        result,
        &t.board_source,
        root.join("board/f28377d_board.c"),
        "F28377D",
        None,
        || {
            builtins::board(t.kind)
                .template(t.board_source.builtin.as_deref())
                .map(str::to_owned)
        },
    )
}

fn entry_point(
    project: &Project,
    t: &Target,
    instances: &[&ResolvedInstance],
) -> Result<String, String> {
    let mut main = String::from("#include \"pil_project.h\"\n#include \"f28377d_board.h\"\n");
    for f in t.custom_files.iter().filter_map(|f| f.init.as_ref()) {
        writeln!(main, "extern {};", f.signature()).unwrap();
    }
    main.push_str("\nint main(void)\n{\n    Board_Init();\n");
    for f in t.custom_files.iter().filter_map(|f| f.init.as_ref()) {
        match f.return_type {
            InitReturn::Void => writeln!(main, "    {}();", f.name),
            InitReturn::Int => writeln!(main, "    if ({}() != 0) return 1;", f.name),
        }
        .unwrap();
    }
    main.push_str("    if (Pil_PlatformInit() < 0) return 1;\n");
    let mut run = String::new();
    for instance in instances {
        let n = &project
            .algorithm(instance.algorithm_id)
            .ok_or("算法不存在")?
            .generated_name;
        writeln!(main, "    Pil_Init(&g_{n});").unwrap();
        writeln!(run, "        Pil_Run(&g_{n});").unwrap();
    }
    writeln!(main, "    for (;;) {{\n{run}    }}\n}}").unwrap();
    Ok(main)
}

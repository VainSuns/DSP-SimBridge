use super::*;
use crate::ccs;
pub(super) fn generate(
    project: &Project,
    t: &Target,
    root: &Path,
    result: &mut Build,
) -> Result<(), String> {
    if !t.ccs.enabled {
        return Ok(());
    }
    let name = ccs::name(project, t)?;
    let sdk = match ccs::resolve(t) {
        Ok(e) => e.sdk.to_string_lossy().replace('\\', "/"),
        // Source generation also works on machines without CCS installed.
        Err(_)
            if t.ccs.environment.is_empty()
                && t.ccs.profile == ccs::PROFILE
                && ccs::load()?
                    .iter()
                    .filter(|e| e.kind == t.kind)
                    .all(|e| e.check().is_err()) =>
        {
            "${PIL_C665X_SDK}".to_owned()
        }
        Err(e) => return Err(e),
    };
    let sdk = sdk
        .trim_end_matches('/')
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
    for (file, template) in [
        (
            ".project",
            include_str!("templates/c6655_ccs/project.xml.in"),
        ),
        (
            ".cproject",
            include_str!("templates/c6655_ccs/cproject.xml.in"),
        ),
        (
            ".ccsproject",
            include_str!("templates/c6655_ccs/ccsproject.xml.in"),
        ),
    ] {
        add(
            result,
            root,
            file,
            Category::Generated,
            "CCS",
            None,
            template.replace("@NAME@", &name).replace("@SDK@", &sdk),
        );
    }
    Ok(())
}

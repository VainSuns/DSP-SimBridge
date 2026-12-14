//! Backups are always outside the linked target directory and never replace a prior archive.
use super::*;
use std::path::Path;

pub(super) fn backup(
    project: &Project,
    batch: &str,
    candidate: &Candidate,
    expected: &[u8],
) -> Result<PathBuf, WriteFailure> {
    let (root, relative) = manifest::roots(project)
        .into_iter()
        .find_map(|(root, _)| candidate.path.strip_prefix(root).ok().map(|r| (root, r)))
        .ok_or_else(|| "归档路径不属于输出目录。".to_owned())?;
    let path = root.join(".pil-archive").join(batch).join(relative);
    validate_path(&path)?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| format!("无法创建归档目录：{e}"))?;
    let archived = Candidate {
        origin: None,
        path: path.clone(),
        bytes: expected.to_vec(),
        category: Category::User,
        owner: candidate.owner.clone(),
        algorithm_id: candidate.algorithm_id,
    };
    write_file(&archived, Action::Create, &None)?;
    Ok(path)
}

pub(super) fn remove_checked(path: &Path, expected: &[u8]) -> Result<(), String> {
    if state(path)?.as_deref() != Some(expected) {
        return Err(format!("文件已变化，未清理：{}", path.display()));
    }
    fs::remove_file(path).map_err(|e| format!("未能清理 {}：{e}", path.display()))
}

pub(super) fn apply(
    snapshot: &Preview,
    index: usize,
    batch: &str,
    message: &mut String,
) -> Result<Outcome, WriteFailure> {
    let file = &snapshot.files[index];
    let c = &file.candidate;
    let expected = &snapshot.states[index];
    if let Some(plan) = &snapshot.plan {
        if plan.is_retained(&c.path) {
            return Ok(Outcome::Kept);
        }
        if (file.action == Action::Archive
            || (plan.backups.contains(&index)
                && matches!(file.action, Action::Replace | Action::Migrate)))
            && let Some(bytes) = expected
        {
            let path = backup(&snapshot.project, batch, c, bytes)?;
            *message = format!("已归档到 {}", path.display());
        }
    }
    match file.action {
        Action::Skip => Ok(Outcome::Skipped),
        Action::Keep | Action::Detach => Ok(Outcome::Kept),
        Action::Create | Action::Replace | Action::Migrate => {
            let action = if expected.is_some() {
                Action::Replace
            } else {
                Action::Create
            };
            write_file(c, action, expected)?;
            Ok(match file.action {
                Action::Create => Outcome::Created,
                Action::Migrate => Outcome::Migrated,
                _ => Outcome::Replaced,
            })
        }
        Action::Archive | Action::Remove => {
            remove_checked(&c.path, &c.bytes)?;
            // Never recurse. The manifest keeps the scope directory alive until its final commit.
            if let Some(plan) = &snapshot.plan {
                for dir in c.path.ancestors().skip(1) {
                    if plan.catalog.groups.contains(dir) || fs::remove_dir(dir).is_err() {
                        break;
                    }
                }
            }
            Ok(if file.action == Action::Archive {
                Outcome::Archived
            } else {
                Outcome::Removed
            })
        }
        _ => Err("文件尚未准备写入。".to_owned().into()),
    }
}

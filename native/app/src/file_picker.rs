//! Native project path selection. Call from the application's dialog worker.

use std::path::{Path, PathBuf};

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq)]
enum Filter {
    Project,
    Source,
    LinkerCmd,
    Custom,
}
#[cfg(windows)]
fn pick_filtered(
    save: bool,
    suggested: &Path,
    owner: isize,
    filter: Filter,
) -> Result<Vec<PathBuf>, String> {
    use std::{
        ffi::OsString,
        os::windows::ffi::{OsStrExt, OsStringExt},
    };
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::Controls::Dialogs::{
            CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_ALLOWMULTISELECT,
            OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
            OFN_PATHMUSTEXIST, OPENFILENAMEW,
        },
    };

    let suggested = if suggested.as_os_str().is_empty() || suggested.is_absolute() {
        suggested.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| format!("无法读取当前目录：{error}"))?
            .join(suggested)
    };
    let name: Vec<u16> = suggested.as_os_str().encode_wide().collect();
    let mut file = vec![0u16; 32768];
    if name.contains(&0) {
        return Err("项目路径包含无效的空字符。".into());
    }
    if name.len() >= file.len() {
        return Err("项目路径过长，无法在文件对话框中显示。".into());
    }
    file[..name.len()].copy_from_slice(&name);

    let source = filter != Filter::Project;
    let multiple = filter == Filter::Custom;
    let cmd = filter == Filter::LinkerCmd;
    let filter = if cmd {
        "链接命令文件 (*.cmd)\0*.cmd\0\0".to_owned()
    } else if multiple {
        "C 源文件与头文件 (*.c, *.h)\0*.c;*.h\0\0".to_owned()
    } else if source {
        "C 源文件 (*.c)\0*.c\0\0".to_owned()
    } else {
        format!("{} 项目 (*.json)\0*.json\0\0", crate::APP_NAME)
    };
    let filter: Vec<u16> = filter.encode_utf16().collect();
    let extension: Vec<u16> = (if cmd {
        "cmd\0"
    } else if source {
        "c\0"
    } else {
        "json\0"
    })
    .encode_utf16()
    .collect();
    let title: Vec<u16> = (if cmd {
        "选择 F28377D 链接命令文件\0"
    } else if source {
        "选择源码文件\0"
    } else if save {
        "保存项目\0"
    } else {
        "打开项目\0"
    })
    .encode_utf16()
    .collect();
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as HWND,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrDefExt: extension.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | if multiple { OFN_ALLOWMULTISELECT } else { 0 }
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };

    // All UTF-16 buffers outlive the synchronous native call; the output buffer's
    // capacity is supplied in WCHARs. No callback or pointer escapes this call.
    let accepted = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if accepted == 0 {
        // This API distinguishes cancellation (zero) from a dialog failure.
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 {
            Ok(Vec::new())
        } else {
            Err(format!("文件对话框失败（错误码 0x{code:08X}）。"))
        };
    }
    let end = file
        .iter()
        .position(|value| *value == 0)
        .filter(|end| *end > 0)
        .ok_or_else(|| "文件对话框未返回有效路径。".to_owned())?;

    // Keep exactly the path confirmed by the dialog, including its default
    // extension and overwrite prompt; never change the destination afterwards.
    let first = PathBuf::from(OsString::from_wide(&file[..end]));
    if multiple && file.get(end + 1).is_some_and(|next| *next != 0) {
        Ok(file[end + 1..]
            .split(|v| *v == 0)
            .take_while(|s| !s.is_empty())
            .map(|s| first.join(OsString::from_wide(s)))
            .collect())
    } else {
        Ok(vec![first])
    }
}

#[cfg(not(windows))]
pub fn pick(_save: bool, _suggested: &Path, _owner: isize) -> Result<Option<PathBuf>, String> {
    Err("当前平台暂不支持原生项目文件对话框。".into())
}

#[cfg(windows)]
pub fn pick(save: bool, suggested: &Path, owner: isize) -> Result<Option<PathBuf>, String> {
    Ok(pick_filtered(save, suggested, owner, Filter::Project)?.pop())
}
#[cfg(windows)]
pub fn linker_cmd(suggested: &Path, owner: isize) -> Result<Option<PathBuf>, String> {
    Ok(pick_filtered(false, suggested, owner, Filter::LinkerCmd)?.pop())
}
#[cfg(not(windows))]
pub fn linker_cmd(_suggested: &Path, _owner: isize) -> Result<Option<PathBuf>, String> {
    Err("此平台不支持文件选择。".into())
}
#[cfg(windows)]
pub fn source(suggested: &Path, owner: isize) -> Result<Option<PathBuf>, String> {
    Ok(pick_filtered(false, suggested, owner, Filter::Source)?.pop())
}
#[cfg(not(windows))]
pub fn source(_suggested: &Path, _owner: isize) -> Result<Option<PathBuf>, String> {
    Err("此平台不支持文件选择。".into())
}
#[cfg(windows)]
pub fn custom(owner: isize) -> Result<Vec<PathBuf>, String> {
    pick_filtered(false, Path::new(""), owner, Filter::Custom)
}
#[cfg(not(windows))]
pub fn custom(_owner: isize) -> Result<Vec<PathBuf>, String> {
    Err("此平台不支持文件选择。".into())
}
#[cfg(windows)]
pub fn directory(owner: isize) -> Result<Option<PathBuf>, String> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::{
        System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize},
        UI::Shell::*,
    };
    let initialized = unsafe { CoInitializeEx(std::ptr::null(), 2) };
    if initialized < 0 {
        return Err(format!("无法打开目录选择窗口（{initialized:#X}）。"));
    }
    let mut display = vec![0u16; 260];
    let title: Vec<u16> = "选择输出目录\0".encode_utf16().collect();
    let info = BROWSEINFOW {
        hwndOwner: owner as _,
        pszDisplayName: display.as_mut_ptr(),
        lpszTitle: title.as_ptr(),
        ulFlags: BIF_NEWDIALOGSTYLE | BIF_RETURNONLYFSDIRS,
        ..Default::default()
    };
    let item = unsafe { SHBrowseForFolderW(&info) };
    let result = if item.is_null() {
        Ok(None)
    } else {
        let mut buffer = vec![0u16; 32768];
        let ok =
            unsafe { SHGetPathFromIDListEx(item, buffer.as_mut_ptr(), buffer.len() as u32, 0) };
        if ok == 0 {
            Err("无法读取所选目录。".into())
        } else {
            let end = buffer.iter().position(|v| *v == 0).unwrap_or(buffer.len());
            Ok(Some(PathBuf::from(OsString::from_wide(&buffer[..end]))))
        }
    };
    unsafe {
        if !item.is_null() {
            CoTaskMemFree(item as _);
        }
        CoUninitialize();
    }
    result
}
#[cfg(not(windows))]
pub fn directory(_owner: isize) -> Result<Option<PathBuf>, String> {
    Err("此平台不支持目录选择。".into())
}

use std::{
    cell::RefCell,
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use crate::model::Mode;

use super::codec::stream_transform;

thread_local! {
    /// 每个工作线程记住已经确认存在（或已创建）的父目录，避免为每个文件重复调用
    /// `create_dir_all`——在 Windows 上这是每个文件一次昂贵的文件系统往返。
    static KNOWN_DIRECTORIES: RefCell<HashSet<PathBuf>> = RefCell::new(HashSet::new());
}

fn forget_directory(parent: &Path) {
    KNOWN_DIRECTORIES.with(|known| {
        known.borrow_mut().remove(parent);
    });
}

/// 确保父目录存在；已缓存且仍有效的目录直接返回。若缓存的目录已被外部删除，
/// 调用方的重试路径会调用 `forget_directory` 后再重新创建。
fn ensure_parent(parent: &Path) -> Result<(), String> {
    let cached = KNOWN_DIRECTORIES.with(|known| known.borrow().contains(parent));
    if cached {
        return Ok(());
    }
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    KNOWN_DIRECTORIES.with(|known| {
        known.borrow_mut().insert(parent.to_path_buf());
    });
    Ok(())
}

fn remove_quietly(path: &Path) {
    let _ = fs::remove_file(path);
}

enum DirectError {
    AlreadyExists,
    Other(String),
}

/// 在目标文件上直接流式写入（不经过临时文件）。仅在目标文件原本不存在时使用：
/// 失败时删除半成品，不覆盖任何已有文件；取消时由队列清理统一删除已写出的文件。
///
/// 直接用 `create_new` 判断目标是否存在，省去每个文件一次额外的 `exists()` 元数据查询。
fn write_direct(
    destination: &Path,
    write: &dyn Fn(&mut File) -> Result<(), String>,
) -> Result<(), DirectError> {
    let mut file = match OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(destination)
    {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            return Err(DirectError::AlreadyExists);
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            // 缓存的父目录已被删除：重新创建后重试一次。
            if let Some(parent) = destination.parent()
                && !parent.as_os_str().is_empty()
            {
                forget_directory(parent);
                ensure_parent(parent).map_err(DirectError::Other)?;
            }
            match OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(destination)
            {
                Ok(file) => file,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    return Err(DirectError::AlreadyExists);
                }
                Err(error) => return Err(DirectError::Other(error.to_string())),
            }
        }
        Err(error) => return Err(DirectError::Other(error.to_string())),
    };
    match write(&mut file) {
        Ok(()) => Ok(()),
        Err(error) => {
            drop(file);
            remove_quietly(destination);
            Err(DirectError::Other(error))
        }
    }
}

/// 目标文件已存在时的安全替换路径：先写同目录临时文件，成功后再重命名覆盖，
/// 失败时原文件保持不动。
fn write_atomic(
    destination: &Path,
    write: &dyn Fn(&mut File) -> Result<(), String>,
) -> Result<(), String> {
    let temporary = destination.with_extension(format!(
        "{}.incomplete",
        destination
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("tmp")
    ));
    let mut file = match OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)
    {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            remove_quietly(&temporary);
            File::create(&temporary).map_err(|error| error.to_string())?
        }
        Err(error) => return Err(error.to_string()),
    };
    if let Err(error) = write(&mut file) {
        drop(file);
        remove_quietly(&temporary);
        return Err(error);
    }
    drop(file);
    if let Err(error) = fs::rename(&temporary, destination) {
        remove_quietly(&temporary);
        return Err(error.to_string());
    }
    Ok(())
}

fn write_streaming_file(
    destination: &Path,
    write: &dyn Fn(&mut File) -> Result<(), String>,
) -> Result<(), String> {
    if let Some(parent) = destination.parent()
        && !parent.as_os_str().is_empty()
    {
        ensure_parent(parent)?;
    }
    match write_direct(destination, write) {
        Ok(()) => Ok(()),
        // 目标已存在：走同目录临时文件 + 重命名的安全替换路径。
        Err(DirectError::AlreadyExists) => write_atomic(destination, write),
        Err(DirectError::Other(error)) => Err(error),
    }
}

fn copy_atomically(source: &Path, destination: &Path) -> Result<(), String> {
    write_atomic(destination, &|writer| {
        let mut input = File::open(source).map_err(|error| error.to_string())?;
        io::copy(&mut input, writer)
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
}

pub(crate) fn write_folder_file(
    input: &Path,
    destination: &Path,
    mode: &Mode,
    key: &str,
    mz: bool,
) -> Result<String, String> {
    let name = super::formats::output_name(input, mode, mz);
    let write = |writer: &mut File| stream_transform(input, writer, mode, key, mz).map(|_| ());
    write_streaming_file(destination, &write)?;
    Ok(name)
}

pub(crate) fn copy_folder_file(input: &Path, destination: &Path) -> Result<(), String> {
    if let Some(parent) = destination.parent()
        && !parent.as_os_str().is_empty()
    {
        ensure_parent(parent)?;
    }
    if destination.exists() {
        return copy_atomically(input, destination);
    }
    // 新文件优先使用系统级复制（不经过用户态缓冲区）。
    match fs::copy(input, destination) {
        Ok(_) => Ok(()),
        Err(_) if destination.exists() => {
            // 目标在检查后被其他进程创建：改用原子替换。
            copy_atomically(input, destination)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            // 可能是缓存的父目录被删除了：刷新缓存、重建目录后重试一次。
            if let Some(parent) = destination.parent()
                && !parent.as_os_str().is_empty()
            {
                forget_directory(parent);
                ensure_parent(parent)?;
                match fs::copy(input, destination) {
                    Ok(_) => return Ok(()),
                    Err(_) if destination.exists() => {
                        return copy_atomically(input, destination);
                    }
                    Err(retry_error) => return Err(retry_error.to_string()),
                }
            }
            Err(error.to_string())
        }
        Err(error) => Err(error.to_string()),
    }
}

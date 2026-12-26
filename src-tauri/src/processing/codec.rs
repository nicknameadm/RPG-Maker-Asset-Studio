use std::{
    cell::RefCell,
    fs::File,
    io::{Read, Write},
    path::Path,
};

use crate::model::Mode;

use super::formats::{HEADER_LEN, PNG_HEADER, extension, output_name};
use super::keys::{fake_header, key_bytes, xor_prefix};

/// 128 KiB 在 Windows 上是实测吞吐与缓存占用的平衡点；缓冲区按工作线程复用，
/// 避免每个文件都在栈上分配并清零一大块内存。
pub(crate) const STREAM_BUFFER_SIZE: usize = 128 * 1024;

thread_local! {
    static COPY_BUFFER: RefCell<Vec<u8>> = RefCell::new(vec![0u8; STREAM_BUFFER_SIZE]);
}

pub(crate) fn copy_to_end<R: Read, W: Write>(reader: &mut R, writer: &mut W) -> Result<(), String> {
    COPY_BUFFER.with(|buffer| {
        let mut buffer = buffer.borrow_mut();
        loop {
            let count = reader
                .read(&mut buffer[..])
                .map_err(|error| error.to_string())?;
            if count == 0 {
                return Ok(());
            }
            writer
                .write_all(&buffer[..count])
                .map_err(|error| error.to_string())?;
        }
    })
}

/// 在固定大小缓冲区中完成转换，避免把整个资源文件读入内存。
pub(crate) fn stream_transform<W: Write>(
    input: &Path,
    writer: &mut W,
    mode: &Mode,
    key: &str,
    mz: bool,
) -> Result<String, String> {
    let file = File::open(input).map_err(|error| error.to_string())?;
    let mut reader = file;
    let name = output_name(input, mode, mz);

    match mode {
        Mode::Decrypt => {
            let is_encrypted = matches!(
                extension(input).as_str(),
                "rpgmvp" | "png_" | "rpgmvm" | "m4a_" | "rpgmvo" | "ogg_"
            );
            if !is_encrypted {
                copy_to_end(&mut reader, writer)?;
                return Ok(name);
            }
            let mut header = [0u8; HEADER_LEN];
            reader
                .read_exact(&mut header)
                .map_err(|_| "加密资源长度不足".to_string())?;
            if header != fake_header() {
                return Err("伪造文件头不匹配；请确认这是加密资源".to_string());
            }
            if key.trim().is_empty() && matches!(extension(input).as_str(), "rpgmvp" | "png_") {
                let mut encrypted_png_header = [0u8; HEADER_LEN];
                reader
                    .read_exact(&mut encrypted_png_header)
                    .map_err(|_| "PNG 加密头长度不足，无法无密钥恢复".to_string())?;
                writer
                    .write_all(&PNG_HEADER)
                    .map_err(|error| error.to_string())?;
                copy_to_end(&mut reader, writer)?;
                return Ok(name);
            }
            if key.trim().is_empty() {
                return Err("加密资源需要密钥；请填写密钥，或从 System.json 检测后重试".to_string());
            }
            let key = key_bytes(key)?;
            let mut prefix = [0u8; HEADER_LEN];
            let mut read = 0;
            while read < HEADER_LEN {
                let count = reader
                    .read(&mut prefix[read..])
                    .map_err(|error| error.to_string())?;
                if count == 0 {
                    break;
                }
                read += count;
            }
            xor_prefix(&mut prefix[..read], &key);
            writer
                .write_all(&prefix[..read])
                .map_err(|error| error.to_string())?;
            copy_to_end(&mut reader, writer)?;
        }
        Mode::Encrypt => {
            if key.trim().is_empty() {
                return Err("加密操作需要密钥".to_string());
            }
            let key = key_bytes(key)?;
            writer
                .write_all(&fake_header())
                .map_err(|error| error.to_string())?;
            let mut prefix = [0u8; HEADER_LEN];
            let mut read = 0;
            while read < HEADER_LEN {
                let count = reader
                    .read(&mut prefix[read..])
                    .map_err(|error| error.to_string())?;
                if count == 0 {
                    break;
                }
                read += count;
            }
            xor_prefix(&mut prefix[..read], &key);
            writer
                .write_all(&prefix[..read])
                .map_err(|error| error.to_string())?;
            copy_to_end(&mut reader, writer)?;
        }
    }
    Ok(name)
}

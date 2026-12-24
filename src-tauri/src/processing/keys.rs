use std::{
    fs::{self, File},
    io::Read,
    path::Path,
};

use walkdir::WalkDir;

use super::formats::{HEADER_LEN, PNG_HEADER, extension};

pub(crate) fn detect_key_from_path(file_path: &Path) -> Result<Option<String>, String> {
    if matches!(extension(file_path).as_str(), "rpgmvp" | "png_") {
        let mut file = File::open(file_path).map_err(|error| error.to_string())?;
        let mut header = [0u8; HEADER_LEN * 2];
        if file.read_exact(&mut header).is_err() || header[..HEADER_LEN] != fake_header() {
            return Ok(None);
        }
        let key: Vec<u8> = PNG_HEADER
            .iter()
            .zip(&header[HEADER_LEN..])
            .map(|(plain, encrypted)| plain ^ encrypted)
            .collect();
        return Ok(Some(hex::encode(key)));
    }
    let bytes = fs::read(file_path).map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
        && let Some(key) = value.get("encryptionKey").and_then(|value| value.as_str())
    {
        return Ok(Some(key.to_string()));
    }
    if let Some(start) = text.find("_encryptionKey") {
        let tail = &text[start + "_encryptionKey".len()..];
        if let Some(separator) = tail.find(':').or_else(|| tail.find('=')) {
            let value = &tail[separator + 1..];
            if let Some(first) = value.find('"')
                && let Some(second) = value[first + 1..].find('"')
            {
                return Ok(Some(value[first + 1..first + 1 + second].to_string()));
            }
        }
    }
    Ok(None)
}

pub(crate) fn discover_key(root: &Path) -> Option<String> {
    let mut candidates = Vec::new();
    for relative in ["data/System.json", "www/data/System.json", "System.json"] {
        candidates.push(root.join(relative));
    }
    if let Ok(entries) = WalkDir::new(root)
        .max_depth(5)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
    {
        candidates.extend(
            entries
                .into_iter()
                .filter(|entry| {
                    entry.file_type().is_file()
                        && entry
                            .file_name()
                            .to_string_lossy()
                            .eq_ignore_ascii_case("System.json")
                })
                .map(|entry| entry.into_path()),
        );
    }
    for candidate in candidates {
        if let Ok(Some(key)) = detect_key_from_path(&candidate) {
            return Some(key);
        }
    }
    for ancestor in root.ancestors().skip(1).take(5) {
        for relative in ["data/System.json", "www/data/System.json", "System.json"] {
            if let Ok(Some(key)) = detect_key_from_path(&ancestor.join(relative)) {
                return Some(key);
            }
        }
    }
    if let Ok(entries) = WalkDir::new(root)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
    {
        for entry in entries {
            if entry.file_type().is_file()
                && matches!(extension(entry.path()).as_str(), "rpgmvp" | "png_")
                && let Ok(Some(key)) = detect_key_from_path(entry.path())
            {
                return Some(key);
            }
        }
    }
    None
}

pub(crate) fn fake_header() -> [u8; HEADER_LEN] {
    [
        0x52, 0x50, 0x47, 0x4d, 0x56, 0, 0, 0, 0, 3, 1, 0, 0, 0, 0, 0,
    ]
}

pub(crate) fn key_bytes(key: &str) -> Result<Vec<u8>, String> {
    let bytes = hex::decode(key.trim()).map_err(|_| "密钥必须是十六进制字符串".to_string())?;
    if bytes.len() < HEADER_LEN {
        return Err("密钥至少需要 16 字节（32 位十六进制字符）".to_string());
    }
    Ok(bytes)
}

pub(crate) fn xor_prefix(prefix: &mut [u8], key: &[u8]) {
    for (index, byte) in prefix.iter_mut().enumerate().take(HEADER_LEN) {
        *byte ^= key[index];
    }
}

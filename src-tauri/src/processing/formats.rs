use std::path::{Path, PathBuf};

use crate::model::Mode;

pub(crate) const HEADER_LEN: usize = 16;
pub(crate) const PNG_HEADER: [u8; HEADER_LEN] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52,
];

fn supported(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|value| {
            matches!(
                value.to_ascii_lowercase().as_str(),
                "rpgmvp" | "rpgmvm" | "rpgmvo" | "png_" | "ogg_" | "m4a_" | "png" | "ogg" | "m4a"
            )
        })
        .unwrap_or(false)
}

pub(crate) fn transform_supported(path: &Path, mode: &Mode) -> bool {
    match mode {
        Mode::Decrypt => matches!(
            extension(path).as_str(),
            "rpgmvp" | "png_" | "rpgmvm" | "m4a_" | "rpgmvo" | "ogg_"
        ),
        Mode::Encrypt => matches!(extension(path).as_str(), "png" | "ogg" | "m4a"),
    }
}

pub(crate) fn supported_for_mode(path: &Path, mode: &Mode) -> bool {
    supported(path) && transform_supported(path, mode)
}

pub(crate) fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub(crate) fn output_name(path: &Path, mode: &Mode, mz: bool) -> String {
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("resource");
    match mode {
        Mode::Decrypt => {
            let source_extension = extension(path);
            let output_extension = match source_extension.as_str() {
                "rpgmvp" | "png_" => "png",
                "rpgmvm" | "m4a_" => "m4a",
                "rpgmvo" | "ogg_" => "ogg",
                other => other,
            };
            format!("{stem}.{output_extension}")
        }
        Mode::Encrypt => {
            let source_extension = extension(path);
            let output_extension = match source_extension.as_str() {
                "png" => {
                    if mz {
                        "png_"
                    } else {
                        "rpgmvp"
                    }
                }
                "m4a" => {
                    if mz {
                        "m4a_"
                    } else {
                        "rpgmvm"
                    }
                }
                "ogg" => {
                    if mz {
                        "ogg_"
                    } else {
                        "rpgmvo"
                    }
                }
                other => other,
            };
            format!("{stem}.{output_extension}")
        }
    }
}

pub(crate) fn relative_output(relative: &str, generated_name: &str) -> String {
    let path = Path::new(relative);
    path.parent()
        .map(|parent| parent.join(generated_name))
        .unwrap_or_else(|| PathBuf::from(generated_name))
        .to_string_lossy()
        .replace('\\', "/")
}

mod codec;
mod formats;
mod keys;
mod storage;

pub(crate) use codec::{STREAM_BUFFER_SIZE, copy_to_end, stream_transform};
#[cfg(test)]
pub(crate) use formats::{HEADER_LEN, PNG_HEADER};
pub(crate) use formats::{
    extension, output_name, relative_output, supported_for_mode, transform_supported,
};
pub(crate) use keys::{detect_key_from_path, discover_key};
#[cfg(test)]
pub(crate) use keys::{fake_header, xor_prefix};
pub(crate) use storage::{copy_folder_file, write_folder_file};

use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    path::Path,
};

use crate::model::Mode;

use super::codec::{STREAM_BUFFER_SIZE, copy_to_end, stream_transform};

fn write_streaming_file(
    destination: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> Result<(), String>,
) -> Result<(), String> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temporary = destination.with_extension(format!(
        "{}.incomplete",
        destination
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("tmp")
    ));
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary);
    let file = match file {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            fs::remove_file(&temporary).map_err(|remove_error| remove_error.to_string())?;
            File::create(&temporary).map_err(|create_error| create_error.to_string())?
        }
        Err(error) => return Err(error.to_string()),
    };
    let mut writer = BufWriter::with_capacity(STREAM_BUFFER_SIZE, file);
    if let Err(error) = write(&mut writer) {
        drop(writer);
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    let finalize = (|| -> Result<(), String> {
        writer.flush().map_err(|error| error.to_string())?;
        // Flush userspace buffering before the atomic rename. Forcing a device
        // sync on every resource serializes large folder jobs on disk latency.
        drop(writer.into_inner().map_err(|error| error.to_string())?);
        fs::rename(&temporary, destination).map_err(|error| error.to_string())
    })();
    if let Err(error) = finalize {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

pub(crate) fn write_folder_file(
    input: &Path,
    destination: &Path,
    mode: &Mode,
    key: &str,
    mz: bool,
) -> Result<String, String> {
    let name = super::formats::output_name(input, mode, mz);
    write_streaming_file(destination, |writer| {
        stream_transform(input, writer, mode, key, mz).map(|_| ())
    })?;
    Ok(name)
}

pub(crate) fn copy_folder_file(input: &Path, destination: &Path) -> Result<(), String> {
    write_streaming_file(destination, |writer| {
        let file = File::open(input).map_err(|error| error.to_string())?;
        let mut reader = file;
        copy_to_end(&mut reader, writer)
    })
}

use std::{fs, path::Path};

use tempfile::tempdir;

use crate::{
    model::{FileScope, Mode, TaskState},
    processing::{PNG_HEADER, fake_header, xor_prefix},
    sources::collect_source_groups,
};

const KEY: &str = "00112233445566778899aabbccddeeff";

fn write_file(path: &Path, content: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn encrypted_png() -> Vec<u8> {
    let mut encrypted = fake_header().to_vec();
    let mut prefix = PNG_HEADER;
    xor_prefix(&mut prefix, &hex::decode(KEY).unwrap());
    encrypted.extend_from_slice(&prefix);
    encrypted.extend_from_slice(b"payload");
    encrypted
}

#[test]
fn directory_sources_keep_root_prefix_and_auto_discover_decrypt_key() {
    let workspace = tempdir().unwrap();
    let root = workspace.path().join("TestGame");
    write_file(
        &root.join("data/System.json"),
        format!(r#"{{"encryptionKey":"{KEY}"}}"#).as_bytes(),
    );
    write_file(&root.join("img/a.rpgmvp"), &encrypted_png());
    write_file(&root.join("audio/theme.ogg"), b"audio");
    write_file(&root.join("notes.txt"), b"ignored");

    let groups = collect_source_groups(
        vec![root.to_string_lossy().to_string()],
        &Mode::Decrypt,
        "",
        &FileScope::Encrypted,
    );

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "TestGame");
    assert_eq!(groups[0].key, KEY);
    assert!(!groups[0].key_provided);
    assert_eq!(groups[0].tasks.len(), 1);
    let relatives: Vec<_> = groups[0]
        .tasks
        .iter()
        .map(|task| task.relative.as_ref())
        .collect();
    assert!(relatives.contains(&"TestGame/img/a.rpgmvp"));
    assert!(!relatives.contains(&"TestGame/audio/theme.ogg"));
    assert!(
        groups[0]
            .tasks
            .iter()
            .all(|task| task.state == TaskState::Pending)
    );
}

#[test]
fn directory_sources_filter_by_mode_and_keep_explicit_key() {
    let workspace = tempdir().unwrap();
    let encrypt_root = workspace.path().join("EncryptGame");
    write_file(&encrypt_root.join("img/a.png"), b"image");
    write_file(&encrypt_root.join("audio/theme.ogg"), b"audio");
    write_file(&encrypt_root.join("img/already.rpgmvp"), &encrypted_png());
    write_file(&encrypt_root.join("notes.txt"), b"ignored");

    let groups = collect_source_groups(
        vec![encrypt_root.to_string_lossy().to_string()],
        &Mode::Encrypt,
        "explicit-key",
        &FileScope::Encrypted,
    );

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "EncryptGame");
    assert_eq!(groups[0].key, "explicit-key");
    assert!(groups[0].key_provided);
    assert_eq!(groups[0].tasks.len(), 2);
    let relatives: Vec<_> = groups[0]
        .tasks
        .iter()
        .map(|task| task.relative.as_ref())
        .collect();
    assert!(relatives.contains(&"EncryptGame/img/a.png"));
    assert!(relatives.contains(&"EncryptGame/audio/theme.ogg"));

    let restore_root = workspace.path().join("RestoreGame");
    write_file(&restore_root.join("img/a.rpgmvp"), &encrypted_png());
    write_file(&restore_root.join("img/b.png_"), &encrypted_png());
    write_file(&restore_root.join("audio/theme.rpgmvo"), &encrypted_png());
    write_file(&restore_root.join("img/plain.png"), b"plain");

    let decrypt_groups = collect_source_groups(
        vec![restore_root.to_string_lossy().to_string()],
        &Mode::Decrypt,
        "",
        &FileScope::Encrypted,
    );

    assert_eq!(decrypt_groups.len(), 1);
    assert_eq!(decrypt_groups[0].tasks.len(), 3);
    assert!(decrypt_groups[0].tasks.iter().all(|task| !task.copy_only));

    let unsupported_root = workspace.path().join("UnsupportedGame");
    write_file(&unsupported_root.join("notes.txt"), b"ignored");
    assert!(
        collect_source_groups(
            vec![unsupported_root.to_string_lossy().to_string()],
            &Mode::Decrypt,
            "",
            &FileScope::Encrypted,
        )
        .is_empty()
    );
}

#[test]
fn direct_files_are_grouped_and_auto_detect_key_for_decrypt_only() {
    let directory = tempdir().unwrap();
    let encrypted = directory.path().join("a.rpgmvp");
    let plain_audio = directory.path().join("theme.ogg");
    let ignored = directory.path().join("notes.txt");
    write_file(&encrypted, &encrypted_png());
    write_file(&plain_audio, b"audio");
    write_file(&ignored, b"ignored");

    let groups = collect_source_groups(
        vec![
            encrypted.to_string_lossy().to_string(),
            ignored.to_string_lossy().to_string(),
            plain_audio.to_string_lossy().to_string(),
        ],
        &Mode::Decrypt,
        "",
        &FileScope::Encrypted,
    );

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "选中的文件");
    assert_eq!(groups[0].key, KEY);
    assert!(!groups[0].key_provided);
    let relatives: Vec<_> = groups[0]
        .tasks
        .iter()
        .map(|task| task.relative.as_ref())
        .collect();
    assert_eq!(relatives, vec!["a.rpgmvp"]);
    assert_eq!(groups[0].tasks[0].path.as_ref(), &encrypted);

    let isolated = tempdir().unwrap();
    let isolated_audio = isolated.path().join("theme.ogg");
    write_file(&isolated_audio, b"audio");
    let plain_groups = collect_source_groups(
        vec![isolated_audio.to_string_lossy().to_string()],
        &Mode::Decrypt,
        "",
        &FileScope::Encrypted,
    );
    assert!(plain_groups.is_empty());
}

#[test]
fn all_file_scope_keeps_plain_files_as_copy_tasks() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("Game");
    write_file(&root.join("img/a.rpgmvp"), &encrypted_png());
    write_file(&root.join("audio/theme.ogg"), b"audio");
    write_file(&root.join("data/System.json"), b"{}");

    let groups = collect_source_groups(
        vec![root.to_string_lossy().to_string()],
        &Mode::Decrypt,
        KEY,
        &FileScope::All,
    );

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].tasks.len(), 3);
    let plain = groups[0]
        .tasks
        .iter()
        .find(|task| task.relative.ends_with("audio/theme.ogg"))
        .unwrap();
    assert!(plain.copy_only);
    assert!(
        !groups[0]
            .tasks
            .iter()
            .find(|task| task.relative.ends_with("img/a.rpgmvp"))
            .unwrap()
            .copy_only
    );
}

use std::{
    fs,
    path::{Path, PathBuf},
};

use tempfile::tempdir;
use walkdir::WalkDir;

use crate::{
    model::Mode,
    processing::{
        HEADER_LEN, PNG_HEADER, copy_folder_file, detect_key_from_path, discover_key, fake_header,
        relative_output, stream_transform, xor_prefix,
    },
};

#[test]
fn stream_encrypt_and_decrypt_match_legacy_layout() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("a.png");
    let encrypted = directory.path().join("a.rpgmvp");
    let decrypted = directory.path().join("a-out.png");
    fs::write(&source, b"0123456789abcdefpayload").unwrap();
    let key = "00112233445566778899aabbccddeeff";
    let mut output = Vec::new();
    stream_transform(&source, &mut output, &Mode::Encrypt, key, false).unwrap();
    assert_eq!(&output[..HEADER_LEN], &fake_header());
    fs::write(&encrypted, output).unwrap();
    let mut restored = Vec::new();
    stream_transform(&encrypted, &mut restored, &Mode::Decrypt, key, false).unwrap();
    fs::write(&decrypted, restored).unwrap();
    assert_eq!(fs::read(source).unwrap(), fs::read(decrypted).unwrap());
}

#[test]
fn plain_resources_do_not_require_key() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("theme.ogg");
    fs::write(&source, b"audio").unwrap();
    let mut output = Vec::new();
    stream_transform(&source, &mut output, &Mode::Decrypt, "", false).unwrap();
    assert_eq!(output, b"audio");
}

#[test]
fn streaming_copy_preserves_plain_file_bytes() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("data/System.json");
    let destination = directory.path().join("output/Game/data/System.json");
    let content = vec![b'x'; 256 * 1024 + 17];
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, &content).unwrap();

    copy_folder_file(&source, &destination).unwrap();

    assert_eq!(fs::read(destination).unwrap(), content);
    assert!(
        !directory
            .path()
            .join("output/Game/data/System.json.incomplete")
            .exists()
    );
}

#[test]
fn encrypted_resources_without_key_report_detection_hint() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("locked.rpgmvo");
    let mut bytes = fake_header().to_vec();
    bytes.extend_from_slice(b"encrypted payload");
    fs::write(&source, bytes).unwrap();
    let error =
        stream_transform(&source, &mut Vec::new(), &Mode::Decrypt, "  ", false).unwrap_err();
    assert!(error.contains("System.json"));
}

#[test]
fn encrypted_png_without_key_restores_standard_header() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("sample.png_");
    let key = hex::decode("00112233445566778899aabbccddeeff").unwrap();
    let mut bytes = fake_header().to_vec();
    let mut encrypted_png_header = PNG_HEADER;
    xor_prefix(&mut encrypted_png_header, &key);
    bytes.extend_from_slice(&encrypted_png_header);
    bytes.extend_from_slice(b"png payload");
    fs::write(&source, bytes).unwrap();

    let mut output = Vec::new();
    stream_transform(&source, &mut output, &Mode::Decrypt, "", false).unwrap();

    assert!(output.starts_with(&PNG_HEADER));
    assert_eq!(&output[HEADER_LEN..], b"png payload");
}

#[test]
fn encrypted_png_without_key_rejects_invalid_fake_header() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("invalid.rpgmvp");
    fs::write(&source, [0u8; HEADER_LEN * 2]).unwrap();

    let error = stream_transform(&source, &mut Vec::new(), &Mode::Decrypt, "", false).unwrap_err();

    assert!(error.contains("伪造文件头不匹配"));
}

#[test]
fn encrypted_png_without_key_rejects_truncated_png_header() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("short.rpgmvp");
    let mut bytes = fake_header().to_vec();
    bytes.extend_from_slice(&[0u8; HEADER_LEN - 1]);
    fs::write(&source, bytes).unwrap();

    let error = stream_transform(&source, &mut Vec::new(), &Mode::Decrypt, "", false).unwrap_err();

    assert!(error.contains("PNG 加密头长度不足"));
}

#[test]
fn encrypted_png_without_key_rejects_wrong_extension() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("misnamed.rpgmvo");
    let mut bytes = fake_header().to_vec();
    bytes.extend_from_slice(&[0u8; HEADER_LEN]);
    fs::write(&source, bytes).unwrap();

    let error = stream_transform(&source, &mut Vec::new(), &Mode::Decrypt, "", false).unwrap_err();

    assert!(error.contains("需要密钥"));
}

#[test]
fn relative_output_keeps_selected_root_directory() {
    assert_eq!(
        relative_output("TestGame/data/System.json", "System.json"),
        "TestGame/data/System.json"
    );
    assert_eq!(
        relative_output("TestGame/img/Clouds.rpgmvp", "Clouds.png"),
        "TestGame/img/Clouds.png"
    );
}

#[test]
fn png_key_detection_matches_the_validated_encrypted_header() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("sample.rpgmvp");
    let key = "00112233445566778899aabbccddeeff";
    let mut encrypted = fake_header().to_vec();
    let mut prefix = PNG_HEADER;
    xor_prefix(&mut prefix, &hex::decode(key).unwrap());
    encrypted.extend_from_slice(&prefix);
    encrypted.extend_from_slice(&[0u8; 1024]);
    fs::write(&path, encrypted).unwrap();

    assert_eq!(detect_key_from_path(&path).unwrap().as_deref(), Some(key));
}

#[test]
fn discovers_key_from_game_system_json() {
    let directory = tempdir().unwrap();
    let data = directory.path().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(
        data.join("System.json"),
        r#"{"encryptionKey":"00112233445566778899aabbccddeeff"}"#,
    )
    .unwrap();
    assert_eq!(
        discover_key(directory.path()).as_deref(),
        Some("00112233445566778899aabbccddeeff")
    );
}

#[test]
fn invalid_fake_header_is_rejected() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("a.rpgmvp");
    fs::write(&source, [0u8; 32]).unwrap();
    let result = stream_transform(
        &source,
        &mut Vec::new(),
        &Mode::Decrypt,
        "00112233445566778899aabbccddeeff",
        false,
    );
    assert!(result.is_err());
}

#[test]
fn short_file_encryption_round_trip_is_lossless() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("short.ogg");
    fs::write(&source, b"tiny").unwrap();
    let key = "00112233445566778899aabbccddeeff";
    let mut encrypted = Vec::new();
    stream_transform(&source, &mut encrypted, &Mode::Encrypt, key, false).unwrap();
    let encrypted_path = directory.path().join("short.rpgmvo");
    fs::write(&encrypted_path, encrypted).unwrap();
    let mut decrypted = Vec::new();
    stream_transform(&encrypted_path, &mut decrypted, &Mode::Decrypt, key, false).unwrap();
    assert_eq!(decrypted, b"tiny");
}

#[test]
#[ignore = "optional external game fixture; set RPG_TEST_GAME, RPG_TEST_UNPACKED, and RPG_TEST_KEY"]
fn external_game_sampled_corpus_matches_unpack_directory() {
    let game = PathBuf::from(std::env::var("RPG_TEST_GAME").expect("set RPG_TEST_GAME"));
    let unpacked =
        PathBuf::from(std::env::var("RPG_TEST_UNPACKED").expect("set RPG_TEST_UNPACKED"));
    let key = std::env::var("RPG_TEST_KEY").expect("set RPG_TEST_KEY");
    let mut extensions = std::collections::HashSet::new();
    let samples: Vec<_> = WalkDir::new(&game)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| {
            let extension = entry.path().extension()?.to_str()?.to_ascii_lowercase();
            let output_extension = match extension.as_str() {
                "rpgmvp" | "png_" => "png",
                "rpgmvo" | "ogg_" => "ogg",
                "rpgmvm" | "m4a_" => "m4a",
                _ => return None,
            };
            extensions.insert(output_extension).then(|| {
                let relative = entry.path().strip_prefix(&game).unwrap();
                (
                    entry.path().to_path_buf(),
                    unpacked.join(replace_extension(relative, output_extension)),
                )
            })
        })
        .collect();
    assert!(
        !samples.is_empty(),
        "external fixture contains no encrypted resources"
    );
    for (input, expected) in samples {
        assert!(
            expected.is_file(),
            "missing fixture output: {}",
            expected.display()
        );
        let mut output = Vec::new();
        stream_transform(&input, &mut output, &Mode::Decrypt, &key, false).unwrap();
        assert_eq!(
            output,
            fs::read(expected).unwrap(),
            "sample output does not match expected unpacked file: {}",
            input.display()
        );
    }
}

#[test]
#[ignore = "optional full external game corpus; set RPG_TEST_GAME, RPG_TEST_UNPACKED, and RPG_TEST_KEY"]
fn external_game_full_encrypted_corpus_matches_unpack_directory() {
    let game = PathBuf::from(std::env::var("RPG_TEST_GAME").expect("set RPG_TEST_GAME"));
    let unpacked =
        PathBuf::from(std::env::var("RPG_TEST_UNPACKED").expect("set RPG_TEST_UNPACKED"));
    let key = std::env::var("RPG_TEST_KEY").expect("set RPG_TEST_KEY");
    let mut checked = 0usize;
    for entry in WalkDir::new(&game)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
    {
        let input = entry.path();
        let extension = input.extension().and_then(|value| value.to_str());
        let Some(output_extension) =
            extension.and_then(|value| match value.to_ascii_lowercase().as_str() {
                "rpgmvp" | "png_" => Some("png"),
                "rpgmvo" | "ogg_" => Some("ogg"),
                "rpgmvm" | "m4a_" => Some("m4a"),
                _ => None,
            })
        else {
            continue;
        };
        let relative = input.strip_prefix(&game).unwrap();
        let relative = replace_extension(relative, output_extension);
        let expected = unpacked.join(relative);
        assert!(expected.is_file(), "缺少解密样本：{}", expected.display());

        let mut output = Vec::new();
        stream_transform(input, &mut output, &Mode::Decrypt, &key, false)
            .unwrap_or_else(|error| panic!("解密失败 {}：{error}", input.display()));
        assert_eq!(
            output,
            fs::read(&expected)
                .unwrap_or_else(|error| panic!("读取样本失败 {}：{error}", expected.display())),
            "full sample output does not match expected unpacked file: {}",
            input.display()
        );
        checked += 1;
    }
    assert!(
        checked > 0,
        "fixture contains no supported encrypted resources"
    );
}

fn replace_extension(path: &Path, extension: &str) -> PathBuf {
    let mut output = path.to_path_buf();
    output.set_extension(extension);
    output
}

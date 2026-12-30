use serde_json::Value;
use std::process::Command;

fn invoke(args: &[&str], expected: i32) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_tts-bench-cli"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(expected), "{out:?}");
    if expected == 0 {
        serde_json::from_slice(&out.stdout).unwrap()
    } else {
        assert!(out.stdout.is_empty());
        let err: Value = serde_json::from_slice(&out.stderr).unwrap();
        assert!(err["error"].is_string());
        err
    }
}

#[test]
fn discovers_models_and_voices_without_setup() {
    let models = invoke(&["models"], 0);
    let kokoro = models
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "kokoro")
        .unwrap();
    assert!(kokoro["downloaded"].is_boolean());
    let voices = invoke(&["voices", "--model", "kokoro"], 0);
    assert!(
        voices
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == "af_heart")
    );
}

#[test]
fn errors_are_machine_readable() {
    invoke(&["voices", "--model", "unknown"], 1);
    invoke(
        &[
            "generate",
            "--model",
            "kokoro",
            "--voice",
            "af_heart",
            "--output",
            "unused.wav",
        ],
        2,
    );
    invoke(
        &[
            "generate",
            "--model",
            "kokoro",
            "--voice",
            "af_heart",
            "--output",
            "unused.wav",
            "--text",
            "Hello",
            "--input",
            "-",
        ],
        2,
    );
    let err = invoke(&["download", "--model", "woof"], 1);
    assert!(
        err["error"]
            .as_str()
            .unwrap()
            .contains("--accept-noncommercial")
    );
}

#[test]
#[ignore = "requires Kokoro installed for the current user"]
fn writes_audio_and_protects_existing_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("speech test.wav");
    let args = [
        "generate",
        "--model",
        "kokoro",
        "--voice",
        "af_heart",
        "--output",
        path.to_str().unwrap(),
        "--text",
        "Hello from the command line.",
    ];
    let result = invoke(&args, 0);
    let mut wav = hound::WavReader::open(&path).unwrap();
    assert_eq!(result["sampleRate"], wav.spec().sample_rate);
    assert_eq!(wav.spec().channels, 1);
    assert!(
        wav.samples::<i16>()
            .any(|s| s.unwrap().unsigned_abs() > 100)
    );
    let original = std::fs::read(&path).unwrap();
    invoke(&args, 1);
    assert_eq!(original, std::fs::read(path).unwrap());
}

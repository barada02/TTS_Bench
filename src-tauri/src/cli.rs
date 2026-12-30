use crate::{
    download,
    engines::{self, Engine},
};
use clap::{Args, Parser, Subcommand};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufWriter},
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    version,
    about = "Local speech synthesis. Results go to stdout as JSON. Use generate --help for options."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List model IDs, installation status and licenses.
    Models,
    /// List voice IDs and descriptions, even before downloading.
    Voices {
        #[arg(long)]
        model: String,
    },
    /// Download a model and set up its runtime.
    Download(Target),
    /// Write a mono 16-bit PCM WAV using an installed model.
    Generate {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        voice: String,
        /// Literal speech text.
        #[arg(long, conflicts_with = "input", required_unless_present = "input")]
        text: Option<String>,
        /// UTF-8 text file, or - for standard input.
        #[arg(long)]
        input: Option<PathBuf>,
        #[arg(long)]
        output: PathBuf,
        /// Replace an existing WAV after successful generation.
        #[arg(long)]
        force: bool,
    },
}

#[derive(Args)]
struct Target {
    #[arg(long)]
    model: String,
    /// Acknowledge Woof's non-commercial use and credit requirements.
    #[arg(long)]
    accept_noncommercial: bool,
}

pub fn run() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) if err.use_stderr() => {
            eprintln!("{}", json!({"error":err.to_string()}));
            return ExitCode::from(2);
        }
        Err(err) => {
            let _ = err.print();
            return ExitCode::SUCCESS;
        }
    };
    match execute(cli.command) {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", json!({"error":error}));
            ExitCode::FAILURE
        }
    }
}

fn installed(engine: &dyn Engine, root: &Path) -> bool {
    engine.downloads(root).iter().all(|f| f.dest.is_file()) && !engine.needs_setup(root)
}

fn execute(command: Command) -> Result<Value, String> {
    let base = dirs::data_dir()
        .ok_or("Cannot locate app data")?
        .join("com.barada02.tts-bench")
        .join("engines");
    let registry = engines::registry();
    let id = match &command {
        Command::Models => {
            return Ok(Value::Array(
                registry
                    .iter()
                    .map(|e| {
                        json!({"id":e.id(),"name":e.name(),"license":e.license(),
                   "downloaded":installed(e.as_ref(), &base.join(e.id()))})
                    })
                    .collect(),
            ));
        }
        Command::Voices { model } => model,
        Command::Download(t) | Command::Generate { target: t, .. } => &t.model,
    };
    let engine = registry
        .iter()
        .find(|e| e.id() == id.as_str())
        .ok_or_else(|| format!("Unknown model {id}. Run models to list IDs."))?
        .as_ref();
    let root = base.join(engine.id());
    let target = match &command {
        Command::Download(t) | Command::Generate { target: t, .. } => t,
        Command::Voices { .. } => return Ok(json!(engine.voices(&root))),
        Command::Models => unreachable!(),
    };
    let license = engine.license();
    if !license.commercial_ok && !target.accept_noncommercial {
        return Err(format!(
            "{} {} See {} and pass --accept-noncommercial if agreed.",
            license.summary,
            license.credit.unwrap_or_default(),
            license.url
        ));
    }
    if let Command::Generate {
        voice,
        text,
        input,
        output,
        force,
        ..
    } = command
    {
        if !engine.voices(&root).iter().any(|v| v.id == voice) {
            return Err(format!(
                "Unknown voice {voice}. Run voices --model {}.",
                engine.id()
            ));
        }
        if !installed(engine, &root) {
            return Err(format!("Run download --model {} first.", engine.id()));
        }
        let text = match input {
            Some(p) if p == Path::new("-") => io::read_to_string(io::stdin()),
            Some(p) => fs::read_to_string(p),
            None => Ok(text.unwrap_or_default()),
        }
        .map_err(|e| format!("Cannot read UTF-8 input: {e}"))?;
        let text = text.trim_start_matches('\u{feff}').trim();
        if text.is_empty() {
            return Err("Speech text is empty".into());
        }
        let result = generate(engine, &root, text, &voice, &output, force);
        engine.shutdown();
        return result;
    }
    if !installed(engine, &root) {
        let events = tauri::ipc::Channel::new(|body| {
            if let tauri::ipc::InvokeResponseBody::Json(s) = body {
                eprintln!("{s}");
            }
            Ok(())
        });
        tauri::async_runtime::block_on(download::run(
            &Default::default(),
            &engine.downloads(&root),
            &events,
        ))?;
        if engine.needs_setup(&root) {
            engine.setup(&root, &mut |msg| eprintln!("{}", json!({"installing":msg})))?;
        }
    }
    Ok(json!({"model":engine.id(),"downloaded":true}))
}

fn generate(
    engine: &dyn Engine,
    root: &Path,
    text: &str,
    voice: &str,
    output: &Path,
    force: bool,
) -> Result<Value, String> {
    if !output
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
    {
        return Err("Output must end in .wav".into());
    }
    let output = std::path::absolute(output).map_err(|e| e.to_string())?;
    if output.exists() && !force {
        return Err("Output exists. Use --force to replace it.".into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(output.parent().ok_or("Invalid output")?)
        .map_err(|e| format!("Cannot create WAV in output directory: {e}"))?;
    let rate = engine.load(root)?;
    engine.prepare_voice(root, voice)?;
    let mut wav = hound::WavWriter::new(
        BufWriter::new(tmp.as_file_mut()),
        hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .map_err(|e| e.to_string())?;
    let mut failure = None;
    let result = engine.speak(root, text, voice, &mut |chunk| {
        for sample in chunk {
            if let Err(e) = wav.write_sample((sample.clamp(-1., 1.) * 32767.).round() as i16) {
                failure = Some(e.to_string());
                return false;
            }
        }
        true
    });
    if let Some(error) = failure {
        return Err(error);
    }
    if result?.sample_rate != rate || wav.duration() == 0 {
        return Err("Invalid or empty audio".into());
    }
    let duration = wav.duration() as f64 / rate as f64;
    wav.finalize().map_err(|e| e.to_string())?;
    if force {
        tmp.persist(&output)
    } else {
        tmp.persist_noclobber(&output)
    }
    .map_err(|e| format!("Cannot save WAV: {e}"))?;
    Ok(
        json!({"model":engine.id(),"voice":voice,"output":output,"sampleRate":rate,
        "durationSeconds":duration,"credit":engine.license().credit}),
    )
}

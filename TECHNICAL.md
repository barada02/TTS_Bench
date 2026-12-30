# TTS Bench 0.1.0 technical guide

[Installation](#installation) · [CLI contract](#cli-contract) · [Agent integration](#agent-integration) · [Architecture](#architecture) · [Operations](#operations) · [Build and verification](#build-and-verification)

## Installation

Download **one** Windows x64 package from [GitHub Releases](https://github.com/barada02/TTS_Bench/releases/tag/v0.1.0).

| Package | When to choose it |
| --- | --- |
| setup.exe | Interactive Windows setup |
| MSI | Windows Installer deployment |
| Portable ZIP | Extract both executables and Quickstart.md to a directory you control |

Compare the hash of the downloaded file with its line in SHA256SUMS.txt before running it. For example, run `Get-FileHash .\tts-bench_0.1.0_x64-setup.exe -Algorithm SHA256` in PowerShell. A matching hash checks the downloaded bytes against the published file list.

Open **tts-bench.exe** for Studio, voice comparison and benchmarking. **tts-bench-cli.exe** is the console entry point. It can run while Studio is closed. The installer does not add it to PATH. Use an absolute path in unattended jobs. WebView2 is needed for the GUI. Neither executable needs a source checkout.

### First run without Python

Open PowerShell in the directory containing both programs. The first download requires network access. This example discovers a valid voice instead of assuming that a display name is a voice ID.

```powershell
$tts = (Resolve-Path .\tts-bench-cli.exe).Path
& $tts download --model phonon
if ($LASTEXITCODE -ne 0) { throw "Model setup failed" }
$voices = & $tts voices --model phonon | ConvertFrom-Json
$voice = $voices[0].id
$result = & $tts generate --model phonon --voice $voice --text "Welcome to Studio." --output .\welcome.wav
if ($LASTEXITCODE -ne 0) { throw "Speech generation failed" }
Start-Process -FilePath ($result | ConvertFrom-Json).output
```

### Engines

| Model ID | Implementation | Setup and voice selection |
| --- | --- | --- |
| phonon | Phonon 31M, Rust ptts and xn | Native inference. Use the opaque ID returned by voices. |
| kokoro | Kokoro 82M, ONNX | Shared Python environment. Example voice af_heart. Voice IDs beginning with b select British English. |
| kitten-nano, kitten-micro, kitten-mini | Kitten TTS 0.8, ONNX CPU | Shared Python environment. Each size has its own model files. |
| woof | Underdog Woof, NumPy | Separate Python environment. IDs juno and mira. |

For Python engines install [uv](https://docs.astral.sh/uv/) or a compatible Python accessible to the account running setup. With uv the ONNX environment uses Python 3.12. Setup installs the packages, checks imports and records the environment version. Model weights and these environments are downloaded separately from the Windows packages.

Run `models` to inspect license metadata before automating setup. Woof requires non-commercial use and the credit **Voice by Underdog Woof**. Review its license first. Only after agreement, pass `--accept-noncommercial` on both download and generate. Studio acknowledgements do not replace that flag.

## CLI contract

Run `tts-bench-cli.exe --help` or append `--help` to a subcommand. Help and version are plain text. All successful data commands write a single JSON value to stdout.

| Command and required arguments | JSON result |
| --- | --- |
| `models` | Array of id, name, downloaded and license. The license object includes name, url, summary, commercialOk and credit. |
| `voices --model ID` | Array of id, name, locale, gender, age, description and custom. Available before setup. |
| `download --model ID` | Object containing model and downloaded. Skips setup if files and runtime are present. |
| `generate --model ID --voice ID --output PATH` | Also requires one text source below. Returns model, voice, output, sampleRate, durationSeconds and credit. |

Choose exactly one source. Text must be nonempty after trimming whitespace and the leading UTF-8 BOM.

```powershell
& $tts download --model kokoro
& $tts generate --model kokoro --voice af_heart --text "Hello." --output .\a.wav
& $tts generate --model kokoro --voice af_heart --input .\script.txt --output .\b.wav
"Hello from stdin." | & $tts generate --model kokoro --voice af_heart --input - --output .\c.wav
```

File and stdin input must be UTF-8. Stdin is read to EOF before synthesis. For non-ASCII text, use a UTF-8 file or a subprocess that explicitly encodes input as UTF-8. Older PowerShell versions can change the encoding of piped text.

The output directory must exist. Relative paths resolve against the caller's working directory. Output must end in .wav. The CLI writes a temporary file in that directory, finalizes it, checks for nonempty audio at the expected rate and publishes the file on success. Use a fresh filename for each job. Only use `--force` to deliberately replace an existing WAV.

| Exit code | Caller action |
| --- | --- |
| 0 | Parse stdout. For generation, use the absolute path in output. |
| 1 | Execution failed. Inspect the final error on stderr for model, voice, runtime, text or filesystem problems. |
| 2 | Argument parsing failed. Correct the invocation before retrying. |

Read stdout and stderr independently. Progress may precede the final JSON error on stderr. A process killed by the OS may have no JSON result. Never infer success from an existing output file.

## Agent integration

Give a local agent permission to execute the CLI and write to a dedicated output directory. A remote agent needs a local execution tool. The app does not expose an HTTP endpoint. Run setup once under the same Windows account as the agent, then reuse the downloaded models.

This optional Python client uses only the standard library. It expects Kokoro to be installed and accepts the CLI path as its first argument. Sending speech over stdin avoids shell interpolation and command-line length limits.

```python
import json
from pathlib import Path
import subprocess
import sys
import uuid

cli = Path(sys.argv[1]).resolve(strict=True)
directory = Path.cwd() / "audio"
directory.mkdir(exist_ok=True)
output = directory / f"{uuid.uuid4().hex}.wav"
text = "Today's briefing is ready."
job = subprocess.run(
    [str(cli), "generate", "--model", "kokoro", "--voice", "af_heart",
     "--input", "-", "--output", str(output)],
    input=text.encode("utf-8"), capture_output=True, timeout=300,
)
if job.returncode:
    raise RuntimeError(job.stderr.decode("utf-8", errors="replace"))
audio = json.loads(job.stdout)
if Path(audio["output"]) != output or not output.is_file():
    raise RuntimeError("Unexpected output path")
print(audio["output"], audio["durationSeconds"])
```

The timeout is an example. Allow more time for long passages or slower hardware. Each CLI call loads its own model. Queue calls on memory-constrained systems. For multi-user automation, keep the executable and output directory under application control. Avoid granting callers arbitrary output paths or overwrite privileges.

## Architecture

```mermaid
flowchart TD
  UI[React Studio] -->|Tauri IPC| GUI[Rust desktop commands]
  Agent[Local agent or terminal] -->|arguments and stdin| CLI[Rust console process]
  GUI --> Registry[Engine registry]
  CLI --> Registry
  Registry --> Native[Phonon in process]
  Registry --> Worker[Python worker over pipes]
  Worker --> ONNX[Kokoro or Kitten]
  Worker --> Woof[Woof]
  Registry --> Data[Per-user model files and environments]
```

The executables share Rust code and disk storage. Each process has its own registry and runtime state. A model loaded in Studio does not warm up the next CLI invocation.

| Source | Responsibility |
| --- | --- |
| [main.rs](src-tauri/src/main.rs) and [lib.rs](src-tauri/src/lib.rs) | Desktop entry point, Tauri commands, worker lifetime, run statistics and Studio WAV saving |
| [bin/tts-bench-cli.rs](src-tauri/src/bin/tts-bench-cli.rs) and [cli.rs](src-tauri/src/cli.rs) | Console entry point, clap argument validation, license checks, JSON and WAV output |
| [engines/mod.rs](src-tauri/src/engines/mod.rs) | Engine trait, model registry, voice and license types |
| [download.rs](src-tauri/src/download.rs) | Space checks, partial transfers, hash verification and progress |
| [pyworker.rs](src-tauri/src/engines/pyworker.rs) | Python selection, environment setup, worker startup, framed messages and shutdown |
| [worker_base.py](src-tauri/data/worker_base.py) | Request queue, cancellation and audio frame emission |

### Synthesis lifecycle

1. Resolve the model through the registry and build the storage path from its registered ID. Check the license and voice ID.
2. Check required files and the environment marker. Generation fails if setup is missing. The downloaded flag is a readiness check, not a full integrity scan on each invocation.
3. Load the engine, obtain its sample rate and prepare the voice. The Python worker signals readiness after loading the model.
4. The engine emits mono float samples in chunks. The CLI clamps each sample to [-1, 1], scales by 32767 and rounds to signed 16-bit PCM. Duration is sample count divided by sample rate.
5. Finalize the WAV, publish the output, shut down the worker and return JSON. Studio can instead retain workers across requests and stream chunks for playback.

### Internal Python protocol

The Rust parent sends newline-delimited JSON on the child's stdin. Commands are prepare, speak, cancel and quit. The child's stdout is reserved for binary frames. Each header is one type byte followed by a four-byte little-endian unsigned payload length.

| Type | Payload |
| --- | --- |
| 0 READY | JSON model information including sample rate |
| 1 PREPARED | JSON preparation timing in milliseconds |
| 2 AUDIO | Mono little-endian float32 samples |
| 3 DONE | Empty payload |
| 4 ERROR | UTF-8 diagnostic |

The [ONNX worker](src-tauri/data/onnx_worker.py) emits Kokoro audio by sentence and Kitten audio from its streaming generator. The [Woof worker](src-tauri/data/woof_worker.py) uses the same framing. These pipes are internal. External clients should consume the CLI JSON contract.

## Operations

The Windows data root is `%APPDATA%\com.barada02.tts-bench\`.

| Relative location | Contents |
| --- | --- |
| engines\MODEL_ID | Model files and, for Python engines, generated scripts and worker.log |
| engines\_onnx-env | Python environment shared by Kokoro and Kitten |
| outputs | Studio saves. CLI output goes to the explicit --output path. |

Downloads use sibling .part files and HTTP range requests. Completed transfers are verified against SHA-256 before being moved into place. Retry the download command after an interruption. Serialize setup across processes and avoid deleting models while a job is active. Studio can remove model files and clean up the shared environment when its last dependent model is removed.

| Symptom | Check |
| --- | --- |
| Agent reports a missing model that Studio can use | Compare Windows accounts and run models from the agent process. |
| Unknown voice | Query voices for that exact model and copy id with its original capitalization. |
| Worker stops before audio | Inspect worker.log under the engine folder. Verify the runtime and available memory. |
| Job appears to hang with --input - | Close stdin after writing. Allow time for model loading. |
| Cannot create or publish WAV | Check parent directory, free space, existing output, permissions and file locks. |
| Corrupt model despite downloaded=true | Close active jobs, remove that model through Studio and download again. Back up local data first. |

## Build and verification

Maintainers need Node.js with npm, Rust with the Windows MSVC toolchain, Windows build tools and WebView2. From the repository root, run `npm ci` followed by `npm run tauri dev` to launch Studio in development mode. To verify and build a release, run the following commands.

```powershell
npm ci
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml --test cli
npm run tauri build -- --ci
```

With Kokoro already installed, run the full CLI integration suite:

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml --test cli -- --include-ignored
```

[Integration tests](src-tauri/tests/cli.rs) check discovery, machine-readable errors, argument conflicts, Woof acknowledgement, non-silent Kokoro output and overwrite protection. The audio test is opt-in because it reads the current user's installed model.

The release folder is `src-tauri/target/release`. Verify both executables in the generated NSIS and WiX manifests. Package the portable ZIP separately with both executables and Quickstart.md. Compute checksums after packaging. On a clean Windows machine, check installation, GUI startup, model download, CLI generation from stdin and uninstall before wider deployment.

```text
 _____ _____ ____    ____  _____ _   _  ____ _   _
|_   _|_   _/ ___|  | __ )| ____| \ | |/ ___| | | |
  | |   | | \___ \  |  _ \|  _| |  \| | |   | |_| |
  | |   | |  ___) | | |_) | |___| |\  | |___|  _  |
  |_|   |_| |____/  |____/|_____|_| \_|\____|_| |_|
```

# TTS Bench

[Download the Windows installer (x64)](https://github.com/barada02/TTS_Bench/releases/download/v0.1.0/tts-bench_0.1.0_x64-setup.exe) · [Latest release](https://github.com/barada02/TTS_Bench/releases/latest) · [CLI quick start](#use-the-cli-in-powershell) · [Coding agent prompt](#give-your-coding-agent-a-task)

Use **Studio** to hear different voices read the same sentence and compare their speed and memory use. Use the **CLI** to turn scripts or text files into WAV audio with Studio closed.

## Download and install

Choose **one** Windows x64 download for v0.1.0. All three include Studio and the CLI. You can skip the source code downloads.

| Download | What to do |
| --- | --- |
| [Setup EXE](https://github.com/barada02/TTS_Bench/releases/download/v0.1.0/tts-bench_0.1.0_x64-setup.exe) (recommended) | Run the installer, follow the prompts and open **tts-bench** from Start. |
| [MSI](https://github.com/barada02/TTS_Bench/releases/download/v0.1.0/tts-bench_0.1.0_x64_en-US.msi) | Choose this if you use Windows Installer. Run the MSI, finish setup and open **tts-bench** from Start. |
| [Portable ZIP](https://github.com/barada02/TTS_Bench/releases/download/v0.1.0/tts-bench_0.1.0_x64-portable.zip) | Right-click the ZIP, choose **Extract All**, then open `tts-bench.exe` in the extracted folder. Keep both EXE files together. |

Studio needs WebView2. Connect to the internet for the first model download. Studio and the CLI share models under the same Windows account. Once setup finishes, you can generate speech offline.

## Make your first recording in Studio

1. In **Studio**, select **Phonon 31M** and click **Download**. Phonon runs without Python.
2. Type a sentence, choose a voice and click **Speak with** followed by the voice name.
3. In the run history, click the **Save as WAV** icon. Paste `%APPDATA%\com.barada02.tts-bench\outputs` into File Explorer to find the recording.
4. To compare voices, star at least two. Open **Compare**, select the voices, enter the same test sentence and click **Compare**. A real-time factor below 1 means generation took less time than the recording lasts.

## Use the CLI in PowerShell

**1. Find the CLI.** Open the folder containing `tts-bench-cli.exe`. For the ZIP, use the extracted folder. For an installation, right-click **tts-bench** in Start and choose **More → Open file location**. If that shows a shortcut, right-click it and choose **Open file location** again.

**2. Open PowerShell.** In that folder, type `powershell` in File Explorer's address bar and press Enter. Paste this block. It stores the full path for this session because setup leaves the CLI off your PATH.

```powershell
$tts = (Resolve-Path .\tts-bench-cli.exe).Path
$tts
& $tts --help
```

**3. Set up Phonon.** In the same window, skip the download command if you already installed Phonon in Studio. The last two lines list the available voice IDs.

```powershell
& $tts download --model phonon
$voices = & $tts voices --model phonon | ConvertFrom-Json
$voices.id
```

**4. Generate and play a WAV.** This uses the first voice and saves a new file in your Windows home folder. Change the quoted sentence to try your own text.

```powershell
$voice = $voices[0].id
$out = Join-Path $HOME "hello-$(Get-Date -Format yyyyMMdd-HHmmss).wav"
& $tts generate --model phonon --voice $voice --text "Hello from my computer." --output $out
if ($LASTEXITCODE -eq 0) { Start-Process -FilePath $out }
```

To read a UTF-8 text file, replace `--text "Hello from my computer."` with `--input "$HOME\story.txt"` and rerun the block. In a new PowerShell session, repeat steps 1–3, skipping the download.

## Give your coding agent a task

Copy this prompt and replace the path with the one printed by `$tts` in step 2.

```text
Use the installed TTS Bench CLI at "<paste full path to tts-bench-cli.exe>".
Generate a WAV saying "Hello from my computer." in the current workspace.

Run --help and models. Parse the models JSON. If Phonon is missing,
run download --model phonon. Run voices --model phonon and use the
first returned voice ID. Run generate with --model phonon, --voice,
--input - and --output pointing to a new WAV file. Pass arguments
separately, write the sentence to stdin as UTF-8, then close stdin.
Do not overwrite files. Stop on a nonzero exit and show the error
from stderr. On success, parse stdout as JSON, verify the WAV exists
and report its absolute path and durationSeconds.
```

## Other models and help

- **Kokoro, Kitten and Woof** need [uv](https://docs.astral.sh/uv/) or a compatible Python installation before setup.
- **Woof** is for non-commercial use only. Credit “Voice by Underdog Woof” and pass `--accept-noncommercial` for both download and generation.
- See the [CLI reference](TECHNICAL.md#cli-contract), [troubleshooting guide](TECHNICAL.md#operations) or [instructions for building from source](TECHNICAL.md#build-and-verification).

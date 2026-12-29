# speech-engine-tinyasr

A speech engine made of [tinyasr](https://github.com/dkaraush/tinyasr), Telegram's small speech recognition
library: audio in on standard input, text out on standard output. Nothing leaves the computer.

It follows the speech engine protocol described below, so any app that speaks
it can use this engine. [Hata](https://usehata.com) is one: it runs the engine as a program of its own for
dictation. The engine is not a part of Hata and works without it.

## Use

Put the engine and tinyasr's model files, unpacked, into one folder, then:

```
ffmpeg -i speech.m4a -f s16le -ar 16000 -ac 1 - | ./engine --lang uk
```

The audio is mono, 16 kHz, signed 16-bit little-endian samples with no header.

| | |
|---|---|
| `--lang <code>` | the language spoken, or `auto` to have it told from the speech |
| `--phrase <words>` | a name or a term to listen for; may be given many times |
| `--live` | write the text while the audio still comes, see below |
| `--describe` | what this engine is and which languages it has here, as JSON |
| `--models <dir>` | where the model files are (default: the folder the engine is in) |
| `--threads <n>`, `--beam <n>` | threads to work on (4), beam width (4; 1 is fastest) |
| `--license` | print the license |

With `--live` the audio is given as it is spoken, and a line of JSON comes whenever the text changes:
`{"text": …, "open": …}`, what will not change any more and what still may. When the audio ends, the whole
recording is recognised once more and the last line is `{"final": …}`.

## Models

The models are tinyasr's own, unchanged, and are not in this repository. Get them from
[Hugging Face](https://huggingface.co/TelegramMessenger/TinyASR/tree/main/models) and unpack them with
`gunzip`: a language pack (`en-ru-uk.tzf`, …), `silero_vad.onnx`, and for `--lang auto` `tinylid.bin`.
[`engine.json`](engine.json) lists every pack with its languages, at one fixed version of that repository,
with checksums. Their float32 checkpoints and training scripts are in the same place.

## Build

```
cargo build --release     # target/release/speech-engine-tinyasr
./release.sh              # the archive an app installs: engine for Apple Silicon and Intel, LICENSE, README.md
```

No dependencies but tinyasr, whose source is in `tinyasr/`: a copy of `dkaraush/tinyasr` at commit
`39021c5372df3d311c9968583c60331e03ab097b`, unchanged (its `models/` and `web/` are left out). What was
written for the engine, in December 2026, is `src/main.rs`, `engine.json`, `release.sh` and this file.

## License

GPL-3.0-or-later, as tinyasr and its models are: see [LICENSE](LICENSE). This program comes with no warranty.

- tinyasr and its models: Telegram, GPL-3.0-or-later. Trained primarily on
  [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (CC BY 3.0).
- Silero VAD: Silero Team, MIT.
- tinylid is built on the encoder of Whisper-tiny: OpenAI, MIT.

"Telegram" and "tinyasr" name whose work this is made of; this engine is not made or endorsed by Telegram.

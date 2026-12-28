// speech-engine-tinyasr: a speech engine made of tinyasr. Audio in on standard input, text out on standard output.
// Copyright (C) 2026 the Hata authors
//
// This program is a work based on tinyasr (https://github.com/dkaraush/tinyasr, GPL-3.0-or-later), whose
// source is in tinyasr/ unchanged. This file was written for it in December 2026.
//
// This program is free software: you can redistribute it and/or modify it under the terms of the GNU General
// Public License as published by the Free Software Foundation, either version 3 of the License, or (at your
// option) any later version. This program is distributed in the hope that it will be useful, but WITHOUT ANY
// WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License in the file LICENSE for more details.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const HELP: &str = r#"speech-engine-tinyasr: speech to text with tinyasr

  speech-engine-tinyasr --lang <code|auto> [--phrase <words>]... < audio > text
  speech-engine-tinyasr --live --lang <code|auto> [--phrase <words>]... < audio as it is spoken > lines
  speech-engine-tinyasr --describe

The audio comes on standard input: mono, 16 kHz, signed 16-bit little-endian samples, no header.
The text goes to standard output, in UTF-8. What went wrong goes to standard error, and the exit code is 1.

  --lang <code>     the language spoken, or auto to have it told from the speech
  --phrase <words>  a name or a term to listen for; may be given many times
  --live            write the text while the audio still comes: a line of JSON whenever it changes,
                    {"text": what will not change any more, "open": what still may}, and when the audio
                    ends, {"final": the whole text, recognised once more from all of the recording}
  --describe        say what this engine is and which languages it has here, as JSON, and stop
  --models <dir>    where the model files are (default: the folder this program is in)
  --threads <n>     threads to work on (default 4)
  --beam <n>        beam width, 1 is greedy and fastest (default 4)
  --license         print the license and stop

The model files are tinyasr's own, unpacked: language packs (*.tzf), silero_vad.onnx, and for --lang auto
tinylid.bin. A language is recognised when a pack that has it is in the folder.

This program comes with ABSOLUTELY NO WARRANTY. It is free software, and you are welcome to redistribute it
under the GNU General Public License, version 3 or later: see --license.
"#;

const LICENSE: &str = include_str!("../LICENSE");
const SOURCE: &str = "https://github.com/usehata/speech-engine-tinyasr";

fn fail(what: impl AsRef<str>) -> ! {
    eprintln!("speech-engine-tinyasr: {}", what.as_ref());
    std::process::exit(1)
}

/// The language packs in the folder, by name
fn packs(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "tzf")).collect();
    found.sort();
    found
}

fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut lang, mut dir, mut describe, mut live) = (None, None, false, false);
    let (mut beam, mut threads, mut phrases) = (tinyasr::DEFAULT_BEAM, 4usize, Vec::<String>::new());
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().unwrap_or_else(|| fail(format!("{name} needs a value")));
        match arg.as_str() {
            "--lang" => lang = Some(value("--lang")),
            "--phrase" => phrases.push(value("--phrase")),
            "--models" => dir = Some(PathBuf::from(value("--models"))),
            "--beam" => beam = value("--beam").parse().unwrap_or_else(|_| fail("--beam takes a number")),
            "--threads" => threads = value("--threads").parse().unwrap_or_else(|_| fail("--threads takes a number")),
            "--describe" => describe = true,
            "--live" => live = true,
            "--license" => {
                print!("{LICENSE}");
                return;
            }
            "--help" | "-h" => {
                print!("{HELP}");
                return;
            }
            other => fail(format!("unknown argument {other}; see --help")),
        }
    }
    let dir = dir.or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf))).unwrap_or_else(|| PathBuf::from("."));
    let vad = dir.join("silero_vad.onnx");
    let lid = dir.join("tinylid.bin");

    // Each pack with its languages. A pack that does not load is said, and the others still work
    let mut loaded: Vec<(tinyasr::Models, Vec<String>)> = Vec::new();
    if vad.is_file() {
        for pack in packs(&dir) {
            match tinyasr::Models::load_file(&pack, &vad) {
                Ok(models) => {
                    let langs = models.langs().iter().map(|l| l.to_string()).collect();
                    loaded.push((models, langs));
                }
                Err(e) => eprintln!("speech-engine-tinyasr: {}: {e}", pack.display()),
            }
        }
    }
    let mut all: Vec<String> = loaded.iter().flat_map(|(_, langs)| langs.iter().cloned()).collect();
    all.sort();
    all.dedup();

    if describe {
        let langs: Vec<String> = all.iter().map(|l| json(l)).collect();
        println!(
            "{{\"protocol\":1,\"name\":\"TinyASR\",\"version\":{},\"license\":\"GPL-3.0-or-later\",\"source\":{},\"languages\":[{}],\"auto\":{},\"phrases\":true,\"live\":true}}",
            json(env!("CARGO_PKG_VERSION")),
            json(SOURCE),
            langs.join(","),
            lid.is_file() && !all.is_empty()
        );
        return;
    }

    let lang = lang.unwrap_or_else(|| fail("--lang is needed; see --help"));
    if loaded.is_empty() {
        fail(format!("no language pack with silero_vad.onnx in {}", dir.display()));
    }
    let mut input = Input { bytes: Vec::new() };
    let mut audio: Vec<f32> = Vec::new();
    let mut more = true;
    // To write while the audio comes only as much is awaited as tells the language; else all of it
    while more && !(live && (lang != "auto" || audio.len() >= LANGUAGE_IN)) {
        more = input.read(&mut audio);
    }

    let lang = if lang == "auto" {
        if !lid.is_file() {
            fail("--lang auto needs tinylid.bin beside the language packs");
        }
        let lid = tinyasr::lid::Model::from_file(&lid).unwrap_or_else(|e| fail(e));
        let among: Vec<&str> = all.iter().map(String::as_str).collect();
        match lid.detect(&audio, &among) {
            Some((code, _)) => code,
            // No speech in it: nothing to write down
            None => return,
        }
    } else {
        lang
    };
    // The pack that has the language: by its own code first, then by the plain one ("uz" for "uz-Latn")
    let plain = |code: &str| code.split(['-', '_']).next().unwrap_or(code).to_ascii_lowercase();
    let at = loaded
        .iter()
        .position(|(_, langs)| langs.iter().any(|l| l.eq_ignore_ascii_case(&lang)))
        .or_else(|| loaded.iter().position(|(_, langs)| langs.iter().any(|l| plain(l) == plain(&lang))))
        .unwrap_or_else(|| fail(format!("no language pack here has the language {lang}; there are: {}", all.join(", "))));
    let (mut models, _) = loaded.swap_remove(at);
    models.set_threads(threads.max(1));

    let phrases: Vec<&str> = phrases.iter().map(String::as_str).collect();
    if live {
        let mut session = tinyasr::Session::new(&models, &lang, tinyasr::Options { beam: beam.max(1), ..Default::default() }).unwrap_or_else(|e| fail(e));
        session.set_context_phrases(&phrases, 0.0);
        let (mut settled, mut shown, mut given) = (String::new(), String::new(), 0);
        loop {
            let mut open = None;
            for event in session.push(&audio[given..]) {
                match event {
                    tinyasr::Event::Commit(words) => write(&mut settled, &words),
                    tinyasr::Event::Replace(words) => {
                        settled.clear();
                        write(&mut settled, &words);
                    }
                    tinyasr::Event::Partial { open: sure, tail } => {
                        // Read together with what stands before it, so that a word joined to the last one is
                        let mut whole = settled.clone();
                        write(&mut whole, &sure);
                        write(&mut whole, &tail);
                        open = Some(whole);
                    }
                    tinyasr::Event::Eou { .. } => {}
                }
            }
            given = audio.len();
            if let Some(whole) = open {
                let rest = whole.strip_prefix(settled.as_str()).unwrap_or("");
                let line = format!("{{\"text\":{},\"open\":{}}}", json(&settled), json(rest));
                if line != shown {
                    say(&line);
                    shown = line;
                }
            }
            if !more {
                break;
            }
            more = input.read(&mut audio);
        }
        say(&format!("{{\"final\":{}}}", json(&whole(&models, &lang, beam, &phrases, &audio))));
        return;
    }
    say(&whole(&models, &lang, beam, &phrases, &audio));
}

/// As much speech as the language is told from while more of it comes: three seconds
const LANGUAGE_IN: usize = 48_000;

/// The samples on standard input, as they come
struct Input {
    /// A byte of a sample whose other byte has not come yet
    bytes: Vec<u8>,
}

impl Input {
    /// Waits for some more; false when there is no more
    fn read(&mut self, audio: &mut Vec<f32>) -> bool {
        let mut buffer = [0u8; 65536];
        let n = std::io::stdin().lock().read(&mut buffer).unwrap_or_else(|e| fail(format!("the audio could not be read: {e}")));
        self.bytes.extend_from_slice(&buffer[..n]);
        let whole = self.bytes.len() / 2 * 2;
        audio.extend(self.bytes.drain(..whole).collect::<Vec<u8>>().chunks_exact(2).map(|s| f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0));
        n > 0
    }
}

fn write(text: &mut String, words: &[tinyasr::Word]) {
    for word in words {
        if !word.join && !text.is_empty() && !text.ends_with('\n') {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
}

/// A line on standard output, at once. Nobody reading it any more is the end of the work
fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
        std::process::exit(0);
    }
}

/// The text of a finished recording
fn whole(models: &tinyasr::Models, lang: &str, beam: usize, phrases: &[&str], audio: &[f32]) -> String {
    let mut recording = tinyasr::Transcription::new(models, lang, beam.max(1)).unwrap_or_else(|e| fail(e));
    if !phrases.is_empty() {
        recording.set_context_phrases(phrases, 0.0);
    }
    recording.push(audio);
    recording.finish();
    let mut text = String::new();
    for piece in &mut recording {
        write(&mut text, &piece);
    }
    text.trim().to_string()
}

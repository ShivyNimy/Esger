//! Small ready-made jobs the network does not have to guess at: common coding tasks
//! (write the code, save the file, say how to run it), small multi-file projects, running a
//! script, the tests or a linter, and simple video jobs (trim, convert, resize, caption or
//! join a named file with ffmpeg when it is installed, otherwise open the video editor).
//! Anything that does not match — fixing or testing unseen code, say — falls through unchanged.

fn words(low: &str) -> Vec<&str> {
    low.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect()
}

fn word_in(low: &str, word: &str) -> bool {
    words(low).iter().any(|w| *w == word)
}

fn has(low: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| low.contains(p))
}

/// The first whole number in the text.
fn first_int(low: &str) -> Option<i64> {
    let mut digits = String::new();
    for c in low.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if !digits.is_empty() {
            return digits.parse().ok();
        }
    }
    digits.parse().ok()
}

/// Text in quotes, or after "called / saying / prints ...", with quotes and line breaks removed.
fn quoted(text: &str) -> Option<String> {
    let clean = |s: &str| -> String {
        s.trim().trim_matches(|c| c == '.' || c == '"' || c == '\'' || c == '”' || c == '“')
            .chars().filter(|c| *c != '\n' && *c != '\r' && *c != '"').collect::<String>().trim().to_string()
    };
    if let Some(start) = text.find('"') {
        if let Some(end) = text[start + 1..].find('"') {
            return Some(clean(&text[start + 1..start + 1 + end]));
        }
    }
    for marker in ["that says", "called", "saying", "prints", "print", "writes"] {
        if let Some(pos) = text.to_lowercase().find(marker) {
            let rest = clean(&text[pos + marker.len()..]);
            if !rest.is_empty() {
                return Some(rest);
            }
        }
    }
    None
}

/// A file name with one of these extensions, as spoken (leading verbs like "trim" removed).
/// Code file names have no spaces; video names may, so only those are walked back over spaces.
fn file_named(low: &str, exts: &[&str], spaces: bool) -> Option<String> {
    for ext in exts {
        let needle = format!(".{ext}");
        let mut from = 0;
        while let Some(rel) = low[from..].find(&needle) {
            let dot = from + rel;
            let end = dot + needle.len();
            from = end;
            if low[end..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) {
                continue; // ".py" inside ".python" is not the end of a name
            }
            let bytes = low.as_bytes();
            let mut begin = dot;
            while begin > 0 {
                let b = bytes[begin - 1];
                let allowed = b.is_ascii_alphanumeric()
                    || matches!(b, b'_' | b'-' | b'.' | b'/' | b'\\' | b':' | b'(' | b')')
                    || (spaces && b == b' ');
                if allowed {
                    begin -= 1;
                } else {
                    break;
                }
            }
            let mut name = low[begin..end].trim().to_string();
            if spaces {
                if let Some(pos) = name.rfind(" from ") {
                    name = name[pos + 6..].trim_start().to_string(); // "remove sound from video.mp4"
                }
                for sep in [" to ", " à ", " al ", " a ", " ao ", " para "] {
                    if let Some(pos) = name.rfind(sep) {
                        // "add subtitles from subs.srt to movie.mp4": the name is after the last
                        // separator when what precedes it already looks like a file name.
                        if name[..pos].contains('.') {
                            name = name[pos + sep.len()..].trim_start().to_string();
                        }
                    }
                }
            }
            loop {
                let trimmed = [
                    "please ", "trim ", "cut ", "edit ", "convert ", "create ", "make ", "open ", "run ",
                    "execute ", "start ", "compress ", "resize ", "remove ", "mute ", "the ",
                    "speed up ", "slow down ", "rotate ", "crop ", "add ", "join ", "merge ",
                    "make a ", "take a ", "create a ", "extract a ", "grab a ",
                    "a thumbnail of ", "thumbnail of ", "thumbnail de ", "una thumbnail de ",
                    "of ", "de ", "del ", "a ", "an ", "una ", "un ", "la ", "el ", "le ", "les ",
                    "des ", "von ", "di ", "y ", "et ", "und ", "e ", "do ", "da ", "and ",
                ]
                .iter()
                .find_map(|p| name.strip_prefix(p));
                match trimmed {
                    Some(rest) => name = rest.trim_start().to_string(),
                    None => break,
                }
            }
            if name.len() > needle.len() {
                return Some(name);
            }
        }
    }
    None
}

fn base(name: &str) -> String {
    name.rsplit(['/', '\\']).next().unwrap_or(name).to_string()
}

/// Runs a shell command in Terminal; the app's safety check still asks before anything is typed there.
fn terminal_script(cmd: &str, done: String) -> String {
    let escaped = cmd.replace('\\', "/").replace('"', "\\\"");
    format!("open \"terminal\"\nwait 1\ntype \"{escaped}\\n\"\ndone {done}\n")
}

fn seconds_of(token: &str) -> Option<f64> {
    let token = token.trim_matches(|c: char| !(c.is_alphanumeric() || c == ':' || c == '.'));
    if token.contains(':') {
        let mut total = 0.0;
        for part in token.split(':') {
            total = total * 60.0 + part.parse::<f64>().ok()?;
        }
        return Some(total);
    }
    token.parse().ok()
}

fn time_tokens(low: &str) -> Vec<String> {
    low.split_whitespace()
        .map(|t| t.trim_matches(|c: char| !(c.is_alphanumeric() || c == ':' || c == '.')).to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

fn time_at(tokens: &[String], i: usize) -> Option<f64> {
    let value = seconds_of(tokens.get(i)?)?;
    if tokens[i].contains(':') {
        return Some(value);
    }
    match tokens.get(i + 1).map(|t| t.as_str()) {
        Some(n) if n.starts_with("min") => Some(value * 60.0),
        _ => Some(value),
    }
}

fn fmt_secs(v: f64) -> String {
    if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") }
}

fn renamed(input: &str, suffix: &str, ext: &str) -> String {
    match input.rfind('.') {
        Some(dot) => format!("{}{}.{}", &input[..dot], suffix, ext),
        None => format!("{input}{suffix}.{ext}"),
    }
}

fn ext_of(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or("")
}

fn all_named(low: &str, exts: &[&str], spaces: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = low;
    loop {
        let Some(name) = file_named(rest, exts, spaces) else { break };
        if out.contains(&name) {
            break;
        }
        out.push(name.clone());
        let Some(pos) = rest.find(&name) else { break };
        rest = &rest[pos + name.len()..];
        if out.len() >= 5 {
            break;
        }
    }
    out
}

fn atempo_chain(factor: f64) -> String {
    let mut factors: Vec<f64> = Vec::new();
    let mut v = factor;
    while v > 2.0 { factors.push(2.0); v /= 2.0; }
    while v < 0.5 { factors.push(0.5); v /= 0.5; }
    factors.push(v);
    factors.iter().map(|f| format!("atempo={f}")).collect::<Vec<_>>().join(",")
}

fn save_files(editor: &str, files: &[(&str, &str)], done: String) -> String {
    let mut out = format!("open \"{editor}\"\nwait 2\n");
    for (i, (name, code)) in files.iter().enumerate() {
        if i > 0 { out.push_str("press ctrl+n\nwait 1\n"); }
        out.push_str(&format!(
            "paste <<<\n{}\n>>>\npress ctrl+s\nfill \"File name:\" \"{}\"\nclick button \"Save\"\n",
            code.trim_matches('\n'), name
        ));
    }
    out.push_str(&format!("done {done}\n"));
    out
}

/// "run main.py", "run the tests", "check my code with ruff": Terminal commands, confirmed by the usual safety check.
fn run_script(low: &str) -> Option<String> {
    if has(low, &["run", "execute"]) {
        if let Some(file) = file_named(low, &["py"], false) {
            return Some(terminal_script(
                &format!("python \"{file}\""),
                format!("Running {file} in Terminal. Its output will appear there."),
            ));
        }
        if let Some(file) = file_named(low, &["js"], false) {
            return Some(terminal_script(
                &format!("node \"{file}\""),
                format!("Running {file} in Terminal. Its output will appear there."),
            ));
        }
        if let Some(file) = file_named(low, &["java"], false) {
            let stem = base(&file).trim_end_matches(".java").to_string();
            return Some(terminal_script(
                &format!("javac \"{file}\"; java {stem}"),
                format!("Running {file} in Terminal. Its output will appear there."),
            ));
        }
        if let Some(file) = file_named(low, &["c", "cpp"], false) {
            let stem = base(&file).rsplit('.').nth(1).unwrap_or("program").to_string();
            let exe = if stem.is_empty() { "program".to_string() } else { stem };
            return Some(terminal_script(
                &format!("gcc \"{file}\" -o {exe}; .\\{exe}"),
                format!("Running {file} in Terminal. Its output will appear there."),
            ));
        }
        if has(low, &["pytest", "tests", "test"]) {
            return Some(terminal_script(
                "python -m pytest",
                "Running your tests in Terminal. Their output will appear there.".into(),
            ));
        }
    }
    if has(low, &["lint", "flake8", "pylint", "ruff"]) && has(low, &["run", "execute", "check"]) {
        let (cmd, tool) = if low.contains("flake8") {
            ("python -m flake8 .", "flake8")
        } else if low.contains("pylint") {
            ("python -m pylint .", "pylint")
        } else {
            ("python -m ruff check .", "ruff")
        };
        return Some(terminal_script(
            cmd,
            format!("Checking your code with {tool} in Terminal. Its output will appear there."),
        ));
    }
    None
}

/// Trimming or converting a named video file with ffmpeg, or opening a video editor.
fn video(low: &str) -> Option<String> {
    let input = file_named(low, &["mp4", "mov", "mkv", "avi", "webm", "m4v"], true);
    if let Some(input) = &input {
        if has(low, &["extract frames", "frame sequence", "png frames", "frames from"]) {
            let stem = base(input).rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or_else(|| base(input));
            let dir = format!("{stem}_frames");
            let cmd = format!("mkdir \"{dir}\"; ffmpeg -i \"{input}\" \"{dir}/frame_%04d.png\"");
            return Some(terminal_script(
                &cmd,
                format!("Extracting frames from {input} into {dir} in Terminal."),
            ));
        }
        if has(low, &["contact sheet", "contact-sheet", "thumbnail grid", "preview grid", "storyboard"]) {
            let out = renamed(input, "_sheet", "jpg");
            let cmd = format!("ffmpeg -i \"{input}\" -vf \"fps=1,scale=320:-1,tile=4x4\" -frames:v 1 \"{out}\"");
            return Some(terminal_script(
                &cmd,
                format!("Making a contact sheet from {input} as {out} in Terminal."),
            ));
        }
        let converting = has(low, &["convert", "extract"]);
        let target = if low.contains("mp3") {
            Some("mp3")
        } else if low.contains("wav") {
            Some("wav")
        } else if low.contains("gif") {
            Some("gif")
        } else if converting {
            ["webm", "mov", "avi", "mp4"].iter().find(|e| low.contains(**e) && **e != ext_of(input)).copied()
        } else {
            None
        };
        if converting || target.is_some() {
            let target = target.unwrap_or("mp3");
            let out = renamed(input, "", target);
            let cmd = if target == "gif" {
                format!("ffmpeg -i \"{input}\" -vf \"fps=10,scale=480:-1\" \"{out}\"")
            } else if target == "mp3" || target == "wav" {
                format!("ffmpeg -i \"{input}\" -vn \"{out}\"")
            } else {
                format!("ffmpeg -i \"{input}\" \"{out}\"")
            };
            return Some(terminal_script(
                &cmd,
                format!("Converting {input} to {out} in Terminal. If ffmpeg is not installed, Windows will say so there."),
            ));
        }
        if has(low, &["trim", "cut"]) {
            let tokens = time_tokens(low);
            if let Some(pos) = tokens.iter().position(|t| t == "last") {
                if let Some(d) = time_at(&tokens, pos + 1) {
                    let out = renamed(input, "_last", ext_of(input));
                    let cmd = format!(
                        "ffmpeg -sseof -{} -i \"{input}\" -c:v libx264 -preset veryfast -c:a aac \"{out}\"",
                        fmt_secs(d)
                    );
                    return Some(terminal_script(
                        &cmd,
                        format!("Trimming the last {} seconds of {input} into {out} in Terminal.", fmt_secs(d)),
                    ));
                }
            }
            let range = if let Some(pos) = tokens.iter().position(|t| t == "first") {
                time_at(&tokens, pos + 1).map(|d| (0.0, Some(d), None))
            } else if let Some(pos) = tokens.iter().position(|t| t == "from") {
                let start = time_at(&tokens, pos + 1);
                let to = tokens.iter().skip(pos + 1).position(|t| t == "to").map(|p| p + pos + 1);
                let dur = tokens.iter().skip(pos + 1).position(|t| t == "for").map(|p| p + pos + 1);
                match (start, to, dur) {
                    (Some(s), Some(t), _) => time_at(&tokens, t + 1).map(|e| (s, None, Some(e))),
                    (Some(s), _, Some(f)) => time_at(&tokens, f + 1).map(|d| (s, Some(d), None)),
                    _ => None,
                }
            } else {
                None
            };
            if let Some((start, dur, end)) = range {
                let out = renamed(input, "_trimmed", ext_of(input));
                let span = match (dur, end) {
                    (Some(d), _) => format!("-t {}", fmt_secs(d)),
                    (_, Some(e)) => format!("-to {}", fmt_secs(e)),
                    _ => String::new(),
                };
                let cmd = format!(
                    "ffmpeg -i \"{input}\" -ss {} {span} -c:v libx264 -preset veryfast -c:a aac \"{out}\"",
                    fmt_secs(start)
                );
                return Some(terminal_script(
                    &cmd,
                    format!("Trimming {input} into {out} in Terminal. If ffmpeg is not installed, Windows will say so there."),
                ));
            }
        }
            if has(low, &["thumbnail", "poster frame", "preview image", "still image", "screenshot of"]) {
                let tokens = time_tokens(low);
                let mut secs = None;
                for (i, token) in tokens.iter().enumerate() {
                    if ["at", "à", "a", "los", "al", "the"].contains(&token.as_str()) {
                        if let Some(value) = time_at(&tokens, i + 1) {
                            secs = Some(value);
                            break;
                        }
                    }
                }
                let secs = secs.unwrap_or(1.0);
                let out = renamed(input, "_thumb", "jpg");
                let cmd = format!("ffmpeg -ss {} -i \"{input}\" -frames:v 1 -q:v 2 \"{out}\"", fmt_secs(secs));
                return Some(terminal_script(
                    &cmd,
                    format!("Extracting a thumbnail from {input} at {} seconds into {out} in Terminal.", fmt_secs(secs)),
                ));
            }
            if has(low, &["speed up", "faster", "make it faster", "2x", "3x", "4x"]) {
                let factor = if low.contains("4x") { 4.0 } else if low.contains("3x") { 3.0 } else if low.contains("2x") { 2.0 } else { 2.0 };
                let out = renamed(input, "_fast", ext_of(input));
                let cmd = format!(
                    "ffmpeg -i \"{input}\" -filter:v \"setpts=PTS/{factor}\" -filter:a \"{}\" \"{out}\"",
                    atempo_chain(factor)
                );
                return Some(terminal_script(&cmd, format!("Speeding {input} up into {out} in Terminal.")));
            }
            if has(low, &["slow down", "slower", "0.5x"]) {
                let factor = if low.contains("0.25") { 0.25 } else { 0.5 };
                let out = renamed(input, "_slow", ext_of(input));
                let cmd = format!(
                    "ffmpeg -i \"{input}\" -filter:v \"setpts=PTS/{}\" -filter:a \"{}\" \"{out}\"",
                    1.0 / factor,
                    atempo_chain(factor)
                );
                return Some(terminal_script(&cmd, format!("Slowing {input} down into {out} in Terminal.")));
            }
            if word_in(low, "rotate") || has(low, &["flip upside"]) {
                let expr = if low.contains("270") {
                    "transpose=2"
                } else if low.contains("180") {
                    "transpose=1,transpose=1"
                } else {
                    "transpose=1"
                };
                let out = renamed(input, "_rotated", ext_of(input));
                let cmd = format!("ffmpeg -i \"{input}\" -vf \"{expr}\" -c:a copy \"{out}\"");
                return Some(terminal_script(&cmd, format!("Rotating {input} into {out} in Terminal.")));
            }
            if word_in(low, "crop") {
                let tokens = time_tokens(low);
                let expr = if low.contains("square") {
                    Some("crop=min(iw\\,ih):min(iw\\,ih)".to_string())
                } else {
                    tokens.iter().find_map(|t| {
                        let (w, h) = t.split_once('x')?;
                        if w.parse::<i64>().is_ok() && h.parse::<i64>().is_ok() {
                            Some(format!("crop={w}:{h}"))
                        } else {
                            None
                        }
                    })
                };
                if let Some(expr) = expr {
                    let out = renamed(input, "_cropped", ext_of(input));
                    let cmd = format!("ffmpeg -i \"{input}\" -vf \"{expr}\" -c:a copy \"{out}\"");
                    return Some(terminal_script(&cmd, format!("Cropping {input} into {out} in Terminal.")));
                }
            }
            if has(low, &["subtitle", "subtitles", "captions"]) {
                if let Some(sub) = file_named(low, &["srt"], false) {
                    if sub != *input && has(low, &["burn", "hardcode", "hard-code", "hard subtitles", "embedded subtitles"]) {
                        let out = renamed(input, "_hardsub", "mp4");
                        let subarg = if sub.contains(' ') { format!("subtitles='{sub}'") } else { format!("subtitles={sub}") };
                        let cmd = format!("ffmpeg -i \"{input}\" -vf \"{subarg}\" -c:a copy \"{out}\"");
                        return Some(terminal_script(
                            &cmd,
                            format!("Burning subtitles from {sub} into {input} as {out} in Terminal."),
                        ));
                    }
                    if sub != *input {
                        let out = renamed(input, "_subtitled", "mp4");
                        let cmd = format!("ffmpeg -i \"{input}\" -i \"{sub}\" -c copy -c:s mov_text \"{out}\"");
                        return Some(terminal_script(
                            &cmd,
                            format!("Adding subtitles from {sub} to {input} as {out} in Terminal."),
                        ));
                    }
                }
            }
            if has(low, &["join", "merge", "concat"]) {
                let files = all_named(low, &["mp4", "mov", "mkv", "avi", "webm", "m4v"], true);
                if files.len() >= 2 {
                    let out = renamed(&files[0], "_joined", ext_of(&files[0]));
                    let inputs: Vec<String> = files.iter().map(|f| format!("-i \"{f}\"")).collect();
                    let chain: Vec<String> = files.iter().enumerate().map(|(i, _)| format!("[{i}:v][{i}:a]")).collect();
                    let cmd = format!(
                        "ffmpeg {} -filter_complex \"{}concat=n={}:v=1:a=1[v][a]\" -map \"[v]\" -map \"[a]\" \"{out}\"",
                        inputs.join(" "),
                        chain.join(""),
                        files.len()
                    );
                    let second = if files.len() == 2 {
                        files[1].clone()
                    } else {
                        format!("{} more", files.len() - 1)
                    };
                    return Some(terminal_script(
                        &cmd,
                        format!("Joining {} and {} into {} in Terminal.", files[0], second, out),
                    ));
                }
            }
            if has(low, &["fade in", "fade out", "fade-in", "fade-out"]) {
                let tokens = time_tokens(low);
                let dur = tokens
                    .iter()
                    .position(|t| t.starts_with("second"))
                    .and_then(|pos| if pos > 0 { seconds_of(&tokens[pos - 1]) } else { None })
                    .unwrap_or(1.0);
                let fade_in = low.contains("fade in") || low.contains("fade-in");
                let fade_out = low.contains("fade out") || low.contains("fade-out");
                let d = fmt_secs(dur);
                let out_st = format!("$($d-{d})");
                let mut vf: Vec<String> = Vec::new();
                let mut af: Vec<String> = Vec::new();
                if fade_in {
                    vf.push(format!("fade=in:st=0:d={d}"));
                    af.push(format!("afade=in:st=0:d={d}"));
                }
                if fade_out {
                    vf.push(format!("fade=out:st={out_st}:d={d}"));
                    af.push(format!("afade=out:st={out_st}:d={d}"));
                }
                let out = renamed(input, "_faded", ext_of(input));
                let prefix = if fade_out {
                    format!("$d = [double](ffprobe -v error -show_entries format=duration -of csv=p=0 \"{input}\"); ")
                } else {
                    String::new()
                };
                let cmd = format!(
                    "{prefix}ffmpeg -i \"{input}\" -vf \"{}\" -af \"{}\" -c:v libx264 -preset veryfast -c:a aac \"{out}\"",
                    vf.join(","),
                    af.join(",")
                );
                return Some(terminal_script(&cmd, format!("Fading {input} into {out} in Terminal.")));
            }
            if has(low, &["louder", "boost the volume", "boost volume", "normalize the audio", "normalize audio"]) {
                let out = renamed(input, "_loud", ext_of(input));
                let cmd = format!("ffmpeg -i \"{input}\" -af loudnorm -c:v copy \"{out}\"");
                return Some(terminal_script(
                    &cmd,
                    format!("Making the audio in {input} louder as {out} in Terminal."),
                ));
            }
            let height = [("1080p", 1080), ("720p", 720), ("480p", 480)]
                .iter()
                .find(|(label, _)| low.contains(label))
                .map(|(_, h)| *h);
            if let Some(h) = height.filter(|_| has(low, &["resize", "scale", "smaller", "compress"])) {
                let out = renamed(input, &format!("_{h}p"), ext_of(input));
                let cmd = format!(
                    "ffmpeg -i \"{input}\" -vf \"scale=-2:{h}\" -c:v libx264 -preset veryfast -c:a aac \"{out}\""
                );
                return Some(terminal_script(
                    &cmd,
                    format!("Resizing {input} to {h}p as {out} in Terminal."),
                ));
            }
            if has(low, &["compress", "shrink"]) {
                let out = renamed(input, "_compressed", ext_of(input));
                let cmd = format!(
                    "ffmpeg -i \"{input}\" -c:v libx264 -crf 28 -preset veryfast -c:a aac \"{out}\""
                );
                return Some(terminal_script(
                    &cmd,
                    format!("Compressing {input} into {out} in Terminal."),
                ));
            }
            if has(low, &["remove sound", "remove the sound", "mute the video", "silent video", "no sound", "without sound"]) {
                let out = renamed(input, "_silent", ext_of(input));
                let cmd = format!("ffmpeg -i \"{input}\" -an \"{out}\"");
                return Some(terminal_script(
                    &cmd,
                    format!("Removing the sound from {input} into {out} in Terminal."),
                ));
            }
    }
    if word_in(low, "edit") && (low.contains("video") || input.is_some()) {
        let editor = if low.contains("capcut") {
            "CapCut"
        } else if low.contains("davinci") || low.contains("resolve") {
            "DaVinci Resolve"
        } else if low.contains("premiere") {
            "Adobe Premiere Pro"
        } else if word_in(low, "vlc") {
            "VLC"
        } else {
            "Clipchamp"
        };
        return Some(format!(
            "open \"{editor}\"\nsay I opened {editor}. Import your video, drag it to the timeline, then tell me the cuts or captions you want.\ndone Opened {editor} for your video.\n"
        ));
    }
    None
}

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    Python,
    JavaScript,
    Html,
    Java,
    C,
}

fn lang_of(low: &str) -> Lang {
    // An explicitly named language beats a webpage or a game mentioned in passing.
    if low.contains("javascript") || word_in(low, "js") || word_in(low, "node") {
        Lang::JavaScript
    } else if word_in(low, "python") {
        Lang::Python
    } else if word_in(low, "java") {
        Lang::Java
    } else if low.contains("c++") || word_in(low, "cpp") || word_in(low, "c") {
        Lang::C
    } else if has(low, &["html", "website", "web page", "webpage", "game"]) {
        Lang::Html
    } else {
        Lang::Python
    }
}

fn exts_of(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::Python => &["py"],
        Lang::JavaScript => &["js"],
        Lang::Html => &["html", "htm"],
        Lang::Java => &["java"],
        Lang::C => &["c", "cpp"],
    }
}

fn default_name(lang: Lang, task: &str) -> String {
    let ext = match lang {
        Lang::Python => "py",
        Lang::JavaScript => "js",
        Lang::Html => "html",
        Lang::Java => "java",
        Lang::C => "c",
    };
    let stem = if lang == Lang::Java { "Main" } else { task };
    format!("{stem}.{ext}")
}

fn run_hint(lang: Lang, file: &str) -> String {
    match lang {
        Lang::Python => format!("run it with: python {file}"),
        Lang::JavaScript => format!("run it with: node {file}"),
        Lang::Html => format!("open {file} in your browser to see it"),
        Lang::Java => format!("run it with: javac {file}; java {}", file.trim_end_matches(".java")),
        Lang::C => format!("compile and run it from Terminal with: gcc {file} -o program; .\\program"),
    }
}

/// One of the ready-made programs: (file stem, code) for this task in this language, if it is a known one.
fn template(lang: Lang, low: &str, text: &str) -> Option<(String, String)> {
    let number = first_int(low).unwrap_or(5);
    let message = quoted(text).unwrap_or_else(|| "Hello, World!".into()).replace('"', "'");
    let desc = low.contains("descending") || low.contains("largest first") || low.contains("reverse order");
    let sample = quoted(text).unwrap_or_else(|| "hello world".into()).replace('"', "'");
    let code = |s: &str| s.trim_matches('\n').to_string();
    match lang {
        Lang::Python => {
            if low.contains("hello world") {
                Some(("hello".into(), code(&format!("print(\"{message}\")\n"))))
            } else if low.contains("bubble") {
                Some((
                    "bubble_sort".into(),
                    "numbers = [5, 2, 9, 1, 7]\nfor i in range(len(numbers)):\n    for j in range(len(numbers) - i - 1):\n        if numbers[j] > numbers[j + 1]:\n            numbers[j], numbers[j + 1] = numbers[j + 1], numbers[j]\nprint(numbers)\n".into(),
                ))
            } else if low.contains("merge sort") {
                Some((
                    "merge_sort".into(),
                    code(
                        "def merge_sort(values):\n    if len(values) <= 1:\n        return values\n    mid = len(values) // 2\n    left, right = merge_sort(values[:mid]), merge_sort(values[mid:])\n    merged = []\n    i = j = 0\n    while i < len(left) and j < len(right):\n        if left[i] <= right[j]:\n            merged.append(left[i])\n            i += 1\n        else:\n            merged.append(right[j])\n            j += 1\n    return merged + left[i:] + right[j:]\n\n\nprint(merge_sort([5, 2, 9, 1, 7]))\n",
                    )
                ))
            } else if low.contains("quick sort") || low.contains("quicksort") {
                Some((
                    "quick_sort".into(),
                    code(
                        "def quick_sort(values):\n    if len(values) <= 1:\n        return values\n    pivot = values[len(values) // 2]\n    return (\n        quick_sort([x for x in values if x < pivot])\n        + [x for x in values if x == pivot]\n        + quick_sort([x for x in values if x > pivot])\n    )\n\n\nprint(quick_sort([5, 2, 9, 1, 7]))\n",
                    )
                ))
            } else if low.contains("sort") {
                Some((
                    "sort_list".into(),
                    code(&format!(
                        "numbers = [5, 2, 9, 1, 7]\nnumbers.sort(reverse={})\nprint(numbers)\n",
                        if desc { "True" } else { "False" }
                    )),
                ))
            } else if low.contains("reverse") && has(low, &["string", "text", "word", "sentence"]) {
                Some(("reverse_text".into(), code(&format!("text = \"{sample}\"\nprint(text[::-1])\n"))))
            } else if low.contains("reverse") {
                Some((
                    "reverse_list".into(),
                    "numbers = [1, 2, 3, 4, 5]\nnumbers.reverse()\nprint(numbers)\n".into(),
                ))
            } else if low.contains("factorial") {
                Some((
                    "factorial".into(),
                    code(&format!(
                        "def factorial(n):\n    if n <= 1:\n        return 1\n    return n * factorial(n - 1)\n\n\nprint(factorial(__N__))\n"
                    ))
                    .replace("__N__", &number.to_string()),
                ))
            } else if low.contains("fibonacci") {
                Some((
                    "fibonacci".into(),
                    code(&format!(
                        "a, b = 0, 1\nfor _ in range(__N__):\n    print(a, end=\" \")\n    a, b = b, a + b\nprint()\n"
                    ))
                    .replace("__N__", &number.max(1).to_string()),
                ))
            } else if low.contains("prime") {
                Some((
                    "prime".into(),
                    code(
                        "def is_prime(n):\n    if n < 2:\n        return False\n    for i in range(2, int(n ** 0.5) + 1):\n        if n % i == 0:\n            return False\n    return True\n\n\nn = __N__\nprint(n, \"is prime\" if is_prime(n) else \"is not prime\")\n",
                    )
                    .replace("__N__", &number.to_string()),
                ))
            } else if low.contains("palindrome") {
                Some((
                    "palindrome".into(),
                    code(&format!("text = \"{sample}\"\nprint(text == text[::-1])\n")),
                ))
            } else if low.contains("even") || low.contains("odd") {
                Some((
                    "even_odd".into(),
                    "for n in range(1, 11):\n    print(n, \"even\" if n % 2 == 0 else \"odd\")\n".into(),
                ))
            } else if low.contains("vowel") {
                Some((
                    "count_vowels".into(),
                    code(&format!(
                        "text = \"{sample}\"\ncount = sum(1 for c in text.lower() if c in \"aeiou\")\nprint(count)\n"
                    )),
                ))
            } else if has(low, &["frequenc", "count each", "occurrences", "most common"]) && !low.contains("character") {
                Some((
                    "word_frequency".into(),
                    code(&format!("from collections import Counter\n\ntext = \"{sample}\"\nprint(Counter(text.split()))\n")),
                ))
            } else if low.contains("word") && low.contains("count") {
                Some((
                    "word_count".into(),
                    code(&format!("text = \"{sample}\"\nprint(len(text.split()))\n")),
                ))
            } else if low.contains("csv") {
                let file = file_named(low, &["csv"], false).unwrap_or_else(|| "data.csv".into());
                Some((
                    "read_csv".into(),
                    code(&format!(
                        "import csv\n\nwith open(\"{}\", newline=\"\") as f:\n    for row in csv.DictReader(f):\n        print(row)\n",
                        base(&file)
                    )),
                ))
            } else if low.contains("average") || low.contains("mean of") {
                Some((
                    "average".into(),
                    "numbers = [5, 2, 9, 1, 7]\nprint(sum(numbers) / len(numbers))\n".into(),
                ))
            } else if has(low, &["largest", "biggest", "maximum number"]) {
                Some((
                    "largest".into(),
                    "numbers = [5, 2, 9, 1, 7]\nprint(max(numbers))\n".into(),
                ))
            } else if low.contains("duplicate") {
                Some((
                    "duplicates".into(),
                    "numbers = [1, 2, 2, 3, 1, 4]\nprint(list(dict.fromkeys(numbers)))\n".into(),
                ))
            } else if low.contains("multiplication") || low.contains("table of") {
                Some((
                    "table".into(),
                    code(&format!("n = __N__\nfor i in range(1, 11):\n    print(n, \"x\", i, \"=\", n * i)\n"))
                        .replace("__N__", &number.to_string()),
                ))
            } else if low.contains("calculator") || (low.contains("add") && has(low, &["number", "two"])) {
                let ints: Vec<i64> = low
                    .split(|c: char| !c.is_ascii_digit())
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| s.parse().ok())
                    .collect();
                let (a, b) = (ints.first().copied().unwrap_or(10), ints.get(1).copied().unwrap_or(20));
                Some((
                    "calculator".into(),
                    code(&format!(
                        "a, b = {a}, {b}\nprint(\"add:\", a + b)\nprint(\"subtract:\", a - b)\nprint(\"multiply:\", a * b)\nprint(\"divide:\", a / b)\n"
                    )),
                ))
            } else if low.contains("gcd") || low.contains("greatest common") {
                Some((
                    "gcd".into(),
                    "import math\n\nprint(math.gcd(48, 18))\n".into(),
                ))
            } else if low.contains("leap year") {
                Some((
                    "leap_year".into(),
                    code(&format!("year = __N__\nprint(year, \"is a leap year\" if year % 4 == 0 and (year % 100 != 0 or year % 400 == 0) else \"is not a leap year\")\n")).replace("__N__", &number.to_string()),

                ))
            } else if low.contains("area of") {
                if low.contains("circle") {
                    Some(("area".into(), code(&format!("import math\n\nradius = __N__\nprint(math.pi * radius ** 2)\n")).replace("__N__", &number.to_string())))
                } else {
                    Some(("area".into(), "length, width = 6, 4\nprint(length * width)\n".into()))
                }
            } else if has(low, &["celsius", "fahrenheit", "temperature"]) {
                Some((
                    "temperature".into(),
                    "celsius = 25\nprint(celsius, \"C =\", celsius * 9 / 5 + 32, \"F\")\n".into(),

                ))
            } else if low.contains("password") {
                Some((
                    "password".into(),
                    "import random, string\n\nalphabet = string.ascii_letters + string.digits\npassword = ''.join(random.choice(alphabet) for _ in range(12))\nprint(password)\n".into(),
                ))
            } else if low.contains("random number") {
                Some((
                    "random_number".into(),
                    code(&format!("import random\n\nprint(random.randint(1, __N__))\n")).replace("__N__", &number.max(2).to_string()),
                ))
            } else if low.contains("character") && low.contains("count") {
                Some((
                    "count_characters".into(),
                    code(&format!("from collections import Counter\n\ntext = \"{sample}\"\nprint(Counter(text))\n")),
                ))
            } else if low.contains("simple interest") {
                Some((
                    "interest".into(),
                    "principal, rate, time = 1000, 5, 2\ninterest = principal * rate * time / 100\nprint(interest)\n".into(),
                ))
            } else if has(low, &["text file", "read a file", "write to a file"]) {
                Some((
                    "text_file".into(),
                    "with open(\"example.txt\", \"w\") as f:\n    f.write(\"Hello from Python\\n\")\n\nwith open(\"example.txt\") as f:\n    print(f.read())\n".into(),
                ))
            } else if low.contains("binary search") {
                Some((
                    "binary_search".into(),
                    code(
                        "def binary_search(values, target):\n    lo, hi = 0, len(values) - 1\n    while lo <= hi:\n        mid = (lo + hi) // 2\n        if values[mid] == target:\n            return mid\n        if values[mid] < target:\n            lo = mid + 1\n        else:\n            hi = mid - 1\n    return -1\n\n\nnumbers = [1, 3, 5, 7, 9, 11]\nprint(binary_search(numbers, 7))\n",
                    )
                ))
            } else if low.contains("linked list") {
                Some((
                    "linked_list".into(),
                    code(
                        "class Node:\n    def __init__(self, value, next_node=None):\n        self.value = value\n        self.next = next_node\n\n\nhead = Node(1, Node(2, Node(3)))\ncurrent = head\nwhile current is not None:\n    print(current.value)\n    current = current.next\n",
                    )
                ))
            } else if word_in(low, "stack") {
                Some((
                    "stack".into(),
                    code("stack = []\nstack.append(1)\nstack.append(2)\nprint(stack.pop())\nprint(stack)\n"),
                ))
            } else if word_in(low, "queue") {
                Some((
                    "queue".into(),
                    code("from collections import deque\n\nqueue = deque([1, 2, 3])\nprint(queue.popleft())\nprint(list(queue))\n"),
                ))
            } else if low.contains("json") {
                Some((
                    "json_example".into(),
                    code(
                        "import json\n\nperson = {\"name\": \"Asha\", \"age\": 20}\ntext = json.dumps(person)\nprint(text)\nprint(json.loads(text)[\"name\"])\n",
                    )
                ))
            } else if has(low, &["api", "urllib", "http request", "fetch a", "fetch the", "fetch data"]) {
                Some((
                    "fetch_url".into(),
                    code(
                        "from urllib.request import urlopen\n\ntry:\n    with urlopen(\"https://example.com\", timeout=10) as response:\n        print(response.status)\nexcept OSError as error:\n    print(\"Could not fetch:\", error)\n",
                    )
                ))
            } else if has(low, &["sqlite", "database"]) {
                Some((
                    "database".into(),
                    code(
                        "import sqlite3\n\nconnection = sqlite3.connect(\":memory:\")\nconnection.execute(\"CREATE TABLE people (name TEXT, age INTEGER)\")\nconnection.execute(\"INSERT INTO people VALUES (?, ?)\", (\"Asha\", 20))\nfor row in connection.execute(\"SELECT name, age FROM people\"):\n    print(row)\nconnection.close()\n",
                    )
                ))
            } else if low.contains("oop") || low.contains("object-oriented") || low.contains("object oriented") || (low.contains("class") && has(low, &["python", "object", "oop"])) {
                Some((
                    "person_class".into(),
                    code(
                        "class Person:\n    def __init__(self, name, age):\n        self.name = name\n        self.age = age\n\n    def describe(self):\n        return f\"{self.name} is {self.age}\"\n\n\nperson = Person(\"Asha\", 20)\nprint(person.describe())\n",
                    )
                ))
            } else if has(low, &["argparse", "command line", "command-line", "cli argument"]) {
                Some((
                    "cli".into(),
                    code(
                        "import argparse\n\n\ndef main():\n    parser = argparse.ArgumentParser(description=\"Greet someone by name.\")\n    parser.add_argument(\"name\", nargs=\"?\", default=\"world\", help=\"who to greet\")\n    args = parser.parse_args()\n    print(f\"Hello, {args.name}!\")\n\n\nif __name__ == \"__main__\":\n    main()\n",
                    )
                ))
            } else if has(low, &["web server", "http server", "serve a page", "httpserver"]) {
                Some((
                    "server".into(),
                    code(
                        "from http.server import BaseHTTPRequestHandler, HTTPServer\n\n\nclass Handler(BaseHTTPRequestHandler):\n    def do_GET(self):\n        body = b\"<h1>Hello from Python</h1>\"\n        self.send_response(200)\n        self.send_header(\"Content-Type\", \"text/html\")\n        self.send_header(\"Content-Length\", str(len(body)))\n        self.end_headers()\n        self.wfile.write(body)\n\n\nif __name__ == \"__main__\":\n    print(\"Serving on http://localhost:8000\")\n    HTTPServer((\"localhost\", 8000), Handler).serve_forever()\n",
                    )
                ))
            } else if low.contains("countdown") {
                Some((
                    "countdown".into(),
                    code(&format!(
                        "import time\n\nfor remaining in range(__N__, 0, -1):\n    print(remaining)\n    time.sleep(1)\nprint(\"Time's up!\")\n"
                    ))
                    .replace("__N__", &number.max(1).to_string()),
                ))
            } else {
                None
            }
        }
        Lang::JavaScript => {
            if low.contains("hello world") {
                Some(("hello".into(), code(&format!("console.log(\"{message}\");\n"))))
            } else if low.contains("sort") {
                Some((
                    "sort_list".into(),
                    code(&format!(
                        "const numbers = [5, 2, 9, 1, 7];\nnumbers.sort((a, b) => {});\nconsole.log(numbers);\n",
                        if desc { "b - a" } else { "a - b" }
                    )),
                ))
            } else if low.contains("reverse") {
                Some((
                    "reverse".into(),
                    code(&format!("const text = \"{sample}\";\nconsole.log(text.split(\"\").reverse().join(\"\"));\n")),
                ))
            } else if low.contains("factorial") {
                Some((
                    "factorial".into(),
                    code(
                        "function factorial(n) {\n  return n <= 1 ? 1 : n * factorial(n - 1);\n}\n\nconsole.log(factorial(__N__));\n",
                    )
                    .replace("__N__", &number.to_string()),
                ))
            } else if low.contains("fibonacci") {
                Some((
                    "fibonacci".into(),
                    code(
                        "const fib = [0, 1];\nfor (let i = 2; i < __N__; i++) fib.push(fib[i - 1] + fib[i - 2]);\nconsole.log(fib.slice(0, __N__));\n",
                    )
                    .replace("__N__", &number.max(2).to_string()),
                ))
            } else if low.contains("prime") {
                Some((
                    "prime".into(),
                    code(
                        "function isPrime(n) {\n  if (n < 2) return false;\n  for (let i = 2; i * i <= n; i++) if (n % i === 0) return false;\n  return true;\n}\n\nconsole.log(__N__, isPrime(__N__));\n",
                    )
                    .replace("__N__", &number.to_string()),
                ))
            } else if low.contains("palindrome") {
                Some((
                    "palindrome".into(),
                    code(&format!("const text = \"{sample}\";\nconsole.log(text === text.split(\"\").reverse().join(\"\"));\n")),
                ))
            } else if has(low, &["map", "filter", "reduce"]) {
                Some((
                    "array_methods".into(),
                    code(
                        "const numbers = [1, 2, 3, 4, 5, 6];\nconsole.log(numbers.map((n) => n * 2));\nconsole.log(numbers.filter((n) => n % 2 === 0));\nconsole.log(numbers.reduce((sum, n) => sum + n, 0));\n",
                    )
                ))
            } else if has(low, &["fetch", "api"]) {
                Some((
                    "fetch_api".into(),
                    code(
                        "async function load() {\n  try {\n    const response = await fetch(\"https://example.com\");\n    console.log(\"Status:\", response.status);\n  } catch (error) {\n    console.log(\"Could not fetch:\", error.message);\n  }\n}\n\nload();\n",
                    )
                ))
            } else if low.contains("class") {
                Some((
                    "person_class".into(),
                    code(
                        "class Person {\n  constructor(name, age) {\n    this.name = name;\n    this.age = age;\n  }\n  describe() {\n    return `${this.name} is ${this.age}`;\n  }\n}\n\nconsole.log(new Person(\"Asha\", 20).describe());\n",
                    )
                ))
            } else {
                None
            }
        }
        Lang::Html => {
            let title = quoted(text).unwrap_or_else(|| "My Page".into()).replace('"', "'");
            let page = |body: &str| {
                code(&format!(
                    "<!DOCTYPE html>
<html lang=\"en\">
<head>
  <meta charset=\"utf-8\">
  <title>{title}</title>
  <style>body {{ font-family: sans-serif; margin: 2rem; }}</style>
</head>
<body>
{body}
</body>
</html>
"
                ))
            };
            if has(low, &["form", "login", "sign up", "signup", "contact"]) {
                Some((
                    "index".into(),
                    page("  <h1>Sign up</h1>
  <form>
    <label>Name <input name=\"name\" required></label><br>
    <label>Email <input name=\"email\" type=\"email\" required></label><br>
    <button type=\"submit\">Send</button>
  </form>"),
                ))
            } else if low.contains("table") {
                Some((
                    "index".into(),
                    page("  <h1>Table</h1>
  <table border=\"1\">
    <tr><th>Name</th><th>Age</th></tr>
    <tr><td>Asha</td><td>20</td></tr>
  </table>"),
                ))
            } else {
                Some(("index".into(), page(&format!("  <h1>{message}</h1>
  <p>Welcome to my page.</p>"))))
            }
        }
        Lang::Java => {
            if low.contains("hello world") {
                Some((
                    "Main".into(),
                    code(&format!(
                        "public class Main {{\n    public static void main(String[] args) {{\n        System.out.println(\"{message}\");\n    }}\n}}\n"
                    )),
                ))
            } else if low.contains("factorial") {
                Some((
                    "Main".into(),
                    code(
                        "public class Main {\n    static long factorial(int n) {\n        return n <= 1 ? 1 : n * factorial(n - 1);\n    }\n\n    public static void main(String[] args) {\n        System.out.println(factorial(__N__));\n    }\n}\n",
                    )
                    .replace("__N__", &number.to_string()),
                ))
            } else if low.contains("fibonacci") {
                Some((
                    "Main".into(),
                    code(
                        "public class Main {\n    public static void main(String[] args) {\n        long a = 0, b = 1;\n        for (int i = 0; i < __N__; i++) {\n            System.out.print(a + \" \");\n            long next = a + b;\n            a = b;\n            b = next;\n        }\n        System.out.println();\n    }\n}\n",
                    )
                    .replace("__N__", &number.max(1).to_string()),
                ))
            } else if low.contains("sort") {
                Some((
                    "Main".into(),
                    code(
                        "import java.util.Arrays;\n\npublic class Main {\n    public static void main(String[] args) {\n        int[] numbers = {5, 2, 9, 1, 7};\n        Arrays.sort(numbers);\n        System.out.println(Arrays.toString(numbers));\n    }\n}\n",
                    )
                ))
            } else if low.contains("reverse") {
                Some((
                    "Main".into(),
                    code(&format!(
                        "public class Main {{\n    public static void main(String[] args) {{\n        String text = \"{sample}\";\n        System.out.println(new StringBuilder(text).reverse());\n    }}\n}}\n"
                    )),
                ))
            } else {
                None
            }
        }
        Lang::C => {
            if low.contains("hello world") {
                Some((
                    "hello".into(),
                    code(&format!(
                        "#include <stdio.h>\n\nint main(void) {{\n    printf(\"{message}\\n\");\n    return 0;\n}}\n"
                    )),
                ))
            } else if low.contains("factorial") {
                Some((
                    "main".into(),
                    code(
                        "#include <stdio.h>\n\nlong factorial(int n) {\n    return n <= 1 ? 1 : n * factorial(n - 1);\n}\n\nint main(void) {\n    printf(\"%ld\\n\", factorial(__N__));\n    return 0;\n}\n",
                    )
                    .replace("__N__", &number.to_string()),
                ))
            } else if low.contains("fibonacci") {
                Some((
                    "main".into(),
                    code(
                        "#include <stdio.h>\n\nint main(void) {\n    long a = 0, b = 1;\n    for (int i = 0; i < __N__; i++) {\n        printf(\"%ld \", a);\n        long next = a + b;\n        a = b;\n        b = next;\n    }\n    printf(\"\\n\");\n    return 0;\n}\n",
                    )
                    .replace("__N__", &number.max(1).to_string()),
                ))
            } else if low.contains("sort") {
                Some((
                    "main".into(),
                    code(
                        "#include <stdio.h>\n\nint main(void) {\n    int numbers[] = {5, 2, 9, 1, 7};\n    int n = 5;\n    for (int i = 0; i < n; i++)\n        for (int j = 0; j + 1 < n - i; j++)\n            if (numbers[j] > numbers[j + 1]) {\n                int tmp = numbers[j];\n                numbers[j] = numbers[j + 1];\n                numbers[j + 1] = tmp;\n            }\n    for (int i = 0; i < n; i++) printf(\"%d \", numbers[i]);\n    printf(\"\\n\");\n    return 0;\n}\n",
                    )
                ))
            } else {
                None
            }
        }
    }
}

fn scaffold(lang: Lang, text: &str) -> (String, String) {
    let task: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| *c != '"' && *c != '`')
        .take(90)
        .collect();
    let task = task.replace(">>>", "");
    match lang {
        Lang::Python => (
            "main".into(),
            format!("# {task}\n# TODO: finish this, then remove this comment.\n\ndef main():\n    pass\n\n\nif __name__ == \"__main__\":\n    main()\n"),
        ),
        Lang::JavaScript => (
            "script".into(),
            format!("// {task}\n// TODO: finish this, then remove this comment.\n\nfunction main() {{\n  // Your code here.\n}}\n\nmain();\n"),
        ),
        Lang::Html => (
            "index".into(),
            format!(
                "<!DOCTYPE html>\n<html>\n<head><title>My Page</title></head>\n<body>\n  <!-- {task} -->\n  <!-- TODO: build it here. -->\n</body>\n</html>\n"
            ),
        ),
        Lang::Java => (
            "Main".into(),
            format!("// {task}\n// TODO: finish this, then remove this comment.\n\npublic class Main {{\n    public static void main(String[] args) {{\n        // Your code here.\n    }}\n}}\n"),
        ),
        Lang::C => (
            "main".into(),
            format!("// {task}\n// TODO: finish this, then remove this comment.\n#include <stdio.h>\n\nint main(void) {{\n    // Your code here.\n    return 0;\n}}\n"),
        ),
    }
}

/// A small multi-file project (app module + entry point, or a webpage with its CSS and JS),
/// saved file by file in the editor the same way single files are.
fn project(low: &str, text: &str) -> Option<String> {
    if word_in(low, "fix") || word_in(low, "debug") {
        return None;
    }
    let verb = has(low, &["create", "build", "make", "generate", "write", "new", "start", "scaffold"]);
    let project_word = low.split(|c: char| !c.is_alphanumeric()).any(|w| w == "project" || w == "projects");
    let wants = verb
        && (project_word
            || low.contains("scaffold")
            || low.contains("web app")
            || (word_in(low, "app") && has(low, &["python", "javascript"])));
    if !wants {
        return None;
    }
    let editor = if low.contains("notepad") { "notepad" } else { "VS Code" };
    let task: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| *c != '"' && *c != '`').take(70).collect();
    match lang_of(low) {
        Lang::Python => {
            let app = "# Small helpers for this project.\n\ndef greet(name=\"world\"):\n    return f\"Hello, {name}!\"\n\n\ndef add(a, b):\n    return a + b\n";
            let main = format!(
                "# {task}\n\"\"\"Run with: python main.py\"\"\"\n\nfrom app import add, greet\n\n\ndef main():\n    print(greet())\n    print(\"2 + 3 =\", add(2, 3))\n\n\nif __name__ == \"__main__\":\n    main()\n"
            );
            Some(save_files(
                editor,
                &[("app.py", app), ("main.py", &main)],
                "Done — I wrote app.py and main.py in VS Code and saved it. To try it: run it with: python main.py.".replace("VS Code", editor),
            ))
        }
        Lang::Html => {
            let title = quoted(text).unwrap_or_else(|| "My Page".into()).replace('"', "'");
            let index = format!(
                "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>{title}</title>\n  <link rel=\"stylesheet\" href=\"style.css\">\n</head>\n<body>\n  <h1>{title}</h1>\n  <p id=\"msg\">Hello from your new project.</p>\n  <script src=\"script.js\"></script>\n</body>\n</html>\n"
            );
            let css = "body { font-family: sans-serif; margin: 2rem; }\nh1 { color: #2563eb; }\n";
            let js = "document.addEventListener(\"DOMContentLoaded\", () => {\n  const msg = document.getElementById(\"msg\");\n  if (msg) msg.textContent = \"Hello from script.js!\";\n});\n";
            Some(save_files(
                editor,
                &[("index.html", &index), ("style.css", css), ("script.js", js)],
                format!("Done — I wrote index.html, style.css and script.js in {editor} and saved it. To try it: open index.html in your browser to see it."),
            ))
        }
        Lang::JavaScript => {
            let util = "function greet(name) {\n  return \"Hello, \" + (name || \"world\") + \"!\";\n}\n\nfunction add(a, b) {\n  return a + b;\n}\n\nmodule.exports = { greet, add };\n";
            let main = format!(
                "// {task}\nconst {{ greet, add }} = require(\"./util\");\n\nconsole.log(greet());\nconsole.log(\"2 + 3 =\", add(2, 3));\n"
            );
            Some(save_files(
                editor,
                &[("util.js", util), ("main.js", &main)],
                format!("Done — I wrote util.js and main.js in {editor} and saved it. To try it: run it with: node main.js."),
            ))
        }
        _ => None,
    }
}


/// Tests for a subject whose code Esger itself generates, so the test file stands alone:
/// the function under test is included, and running the file checks it with plain asserts
/// (the same file also works under pytest). Subjects it does not know stay refused.
fn template_tests(lang: Lang, low: &str) -> Option<(String, String)> {
    if lang != Lang::Python || !low.contains("test") {
        return None;
    }
    let code = |s: &str| s.trim_matches('\n').to_string();
    if low.contains("factorial") {
        Some(("test_factorial".into(), code(
            "def factorial(n):\n    if n <= 1:\n        return 1\n    return n * factorial(n - 1)\n\n\ndef test_factorial():\n    assert factorial(0) == 1\n    assert factorial(1) == 1\n    assert factorial(5) == 120\n\n\nif __name__ == \"__main__\":\n    test_factorial()\n    print(\"All factorial tests passed\")\n",
        )))
    } else if low.contains("bubble") || (low.contains("sort") && low.contains("test")) {
        Some(("test_bubble_sort".into(), code(
            "def bubble_sort(values):\n    result = list(values)\n    for i in range(len(result)):\n        for j in range(len(result) - i - 1):\n            if result[j] > result[j + 1]:\n                result[j], result[j + 1] = result[j + 1], result[j]\n    return result\n\n\ndef test_bubble_sort():\n    assert bubble_sort([5, 2, 9, 1, 7]) == [1, 2, 5, 7, 9]\n    assert bubble_sort([]) == []\n    assert bubble_sort([3]) == [3]\n\n\nif __name__ == \"__main__\":\n    test_bubble_sort()\n    print(\"All sort tests passed\")\n",
        )))
    } else if low.contains("fibonacci") {
        Some(("test_fibonacci".into(), code(
            "def fibonacci(n):\n    seq = []\n    a, b = 0, 1\n    for _ in range(n):\n        seq.append(a)\n        a, b = b, a + b\n    return seq\n\n\ndef test_fibonacci():\n    assert fibonacci(0) == []\n    assert fibonacci(7) == [0, 1, 1, 2, 3, 5, 8]\n\n\nif __name__ == \"__main__\":\n    test_fibonacci()\n    print(\"All fibonacci tests passed\")\n",
        )))
    } else if low.contains("prime") {
        Some(("test_prime".into(), code(
            "def is_prime(n):\n    if n < 2:\n        return False\n    for i in range(2, int(n ** 0.5) + 1):\n        if n % i == 0:\n            return False\n    return True\n\n\ndef test_is_prime():\n    assert is_prime(2)\n    assert is_prime(7)\n    assert not is_prime(9)\n    assert not is_prime(1)\n\n\nif __name__ == \"__main__\":\n    test_is_prime()\n    print(\"All prime tests passed\")\n",
        )))
    } else if low.contains("palindrome") {
        Some(("test_palindrome".into(), code(
            "def is_palindrome(text):\n    return text == text[::-1]\n\n\ndef test_is_palindrome():\n    assert is_palindrome(\"racecar\")\n    assert is_palindrome(\"\")\n    assert not is_palindrome(\"hello\")\n\n\nif __name__ == \"__main__\":\n    test_is_palindrome()\n    print(\"All palindrome tests passed\")\n",
        )))
    } else {
        None
    }
}

fn coding(text: &str, low: &str) -> Option<String> {
    if word_in(low, "fix") || word_in(low, "debug") {
        return None; // fixing unseen code by guessing would be worse than saying so
    }
    let lang = lang_of(low);
    let tests = template_tests(lang, low);
    if tests.is_none() && has(low, &["tests for", "test my code", "pytest for", "unit tests for"]) {
        return None; // testing unseen code by guessing would be worse than saying so
    }
    let verb = has(low, &["write", "create", "make", "build", "generate", "develop"]);
    let context = has(
        low,
        &["python", "javascript", "html", "code", "program", "script", "function", "website", "web page", "webpage", "game"],
    ) || word_in(low, "js")
        || word_in(low, "java")
        || word_in(low, "c")
        || word_in(low, "app");
    if !verb && !context {
        return None;
    }
    let lang = lang_of(low);
    let (stem, code) = tests.or_else(|| template(lang, low, text))
        .or_else(|| (verb && context).then(|| scaffold(lang, text)))?;
    let file = file_named(low, exts_of(lang), false).map(|f| base(&f)).unwrap_or_else(|| default_name(lang, &stem));
    let editor = if low.contains("notepad") { "notepad" } else { "VS Code" };
    let code = code.trim_matches('\n');
    Some(format!(
        "open \"{editor}\"\nwait 2\npaste <<<\n{code}\n>>>\npress ctrl+s\nfill \"File name:\" \"{file}\"\nclick button \"Save\"\ndone Done — I wrote {file} in {editor} and saved it. To try it: {}.\n",
        run_hint(lang, &file)
    ))
}

/// A ready-made script for this request, if it is one of the jobs above; otherwise None.
pub fn reply(text: &str) -> Option<String> {
    let low = text.to_lowercase();
    run_script(&low).or_else(|| video(&low)).or_else(|| project(&low, text)).or_else(|| coding(text, &low))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_writes_common_code_and_saves_it() {
        let out = reply("write a Python function to sort a list").unwrap();
        assert!(out.starts_with("open \"VS Code\"\n"), "{out}");
        assert!(out.contains("paste <<<\nnumbers = [5, 2, 9, 1, 7]"), "{out}");
        assert!(out.contains("sort_list.py"), "{out}");
        assert!(out.contains("done Done — I wrote sort_list.py"), "{out}");
        assert!(reply("write code to read a csv file").unwrap().contains("import csv"));
        assert!(reply("make a hello world in javascript").unwrap().contains("console.log"));
        assert!(reply("create a webpage that says Welcome").unwrap().contains("<h1>"));
        assert!(reply("write a program to find the factorial").unwrap().contains("def factorial"));
    }

    #[test]
    fn it_leaves_the_rest_to_the_model() {
        assert_eq!(reply("open notepad"), None);
        assert_eq!(reply("what time is it"), None);
        assert_eq!(reply("fix the bug in my code"), None);
        assert_eq!(reply("write an email to Asha about leave"), None);
    }

    #[test]
    fn it_trims_and_converts_named_videos() {
        let trim = reply("trim video.mp4 from 5 to 20 seconds").unwrap();
        assert!(trim.starts_with("open \"terminal\""), "{trim}");
        assert!(trim.contains("ffmpeg -i"), "{trim}");
        assert!(trim.contains("-ss 5"), "{trim}");
        assert!(trim.contains("-to 20"), "{trim}");
        assert!(trim.contains("video_trimmed.mp4"), "{trim}");
        let first = reply("cut clip.mp4 first 10 seconds").unwrap();
        assert!(first.contains("-t 10"), "{first}");
        assert!(reply("trim clip.mp4 last 15 seconds").unwrap().contains("-sseof -15"));
        assert!(reply("compress video.mp4").unwrap().contains("video_compressed.mp4"));
        assert!(reply("resize video.mp4 to 720p").unwrap().contains("scale=-2:720"));
        assert!(reply("remove sound from video.mp4").unwrap().contains("-an"));
        assert!(reply("write a bubble sort in python").unwrap().contains("bubble_sort.py"));
        assert!(reply("write a program to find the gcd in python").unwrap().contains("math.gcd"));
        let mp3 = reply("convert song.mp4 to mp3").unwrap();
        assert!(mp3.contains("song.mp3"), "{mp3}");
        let edit = reply("edit my video").unwrap();
        assert!(edit.starts_with("open \"Clipchamp\""), "{edit}");
        assert!(reply("run main.py").unwrap().contains("python \\\"main.py\\\"") || reply("run main.py").unwrap().contains("python \"main.py\""));
    }

    #[test]
    fn it_builds_small_projects_and_better_templates() {
        let project = reply("create a python project").unwrap();
        assert!(project.contains("app.py"), "{project}");
        assert!(project.contains("main.py"), "{project}");
        assert!(project.contains("from app import"), "{project}");
        assert!(project.contains("press ctrl+n"), "{project}");
        let site = reply("build a website project").unwrap();
        assert!(site.contains("style.css") && site.contains("script.js"), "{site}");
        assert!(reply("write a merge sort in python").unwrap().contains("def merge_sort"));
        assert!(reply("write a binary search in python").unwrap().contains("def binary_search"));
        assert!(reply("write python code to use sqlite database").unwrap().contains("sqlite3"));
        assert!(reply("write a python class for a person").unwrap().contains("class Person"));
        assert!(reply("write a factorial program in java").unwrap().contains("factorial"));
        assert!(reply("write a sort program in c").unwrap().contains("numbers[j] > numbers[j + 1]"));
        assert!(reply("create a login form html page").unwrap().contains("<form>"));
        assert_eq!(reply("write unit tests for my code"), None);
    }

    #[test]
    fn it_runs_and_edits_more_things() {
        assert!(reply("run app.js").unwrap().contains("node") && reply("run app.js").unwrap().contains("app.js"));
        assert!(reply("check my python code with ruff").unwrap().contains("ruff check"));
        assert!(reply("make a thumbnail of video.mp4 at 5 seconds").unwrap().contains("_thumb.jpg"));
        assert!(reply("speed up clip.mp4 2x").unwrap().contains("atempo=2"));
        assert!(reply("slow down clip.mp4").unwrap().contains("_slow"));
        assert!(reply("rotate video.mp4 90 degrees").unwrap().contains("transpose=1"));
        assert!(reply("crop video.mp4 square").unwrap().contains("crop="));
        assert!(reply("add subtitles from subs.srt to movie.mp4").unwrap().contains("mov_text"));
        assert!(reply("join first.mp4 and second.mp4").unwrap().contains("concat=n=2"));
        assert!(reply("make the audio louder in song.mp4").unwrap().contains("loudnorm"));
        assert!(reply("convert voice.mp4 to wav").unwrap().contains("-vn"));
        assert!(reply("burn subtitles from subs.srt into movie.mp4").unwrap().contains("_hardsub.mp4"));
        let sheet = reply("make a contact sheet of video.mp4").unwrap();
        assert!(sheet.contains("tile=4x4") && sheet.contains("video_sheet.jpg"), "{sheet}");
        let frames = reply("extract frames from video.mp4").unwrap();
        assert!(frames.contains("video_frames") && frames.contains("frame_%04d.png"), "{frames}");
        let fade = reply("fade in video.mp4 2 seconds").unwrap();
        assert!(fade.contains("fade=in:st=0:d=2") && fade.contains("_faded.mp4"), "{fade}");
        let faded_out = reply("fade out video.mp4").unwrap();
        assert!(faded_out.contains("ffprobe") && faded_out.contains("fade=out"), "{faded_out}");
        let joined = reply("join a.mp4, b.mp4 and c.mp4").unwrap();
        assert!(joined.contains("concat=n=3") && joined.contains("c.mp4"), "{joined}");
        let tests = reply("write tests for factorial in python").unwrap();
        assert!(tests.contains("test_factorial.py") && tests.contains("def test_factorial"), "{tests}");
        assert!(reply("write a command line program in python with argparse").unwrap().contains("argparse"));
        assert!(reply("write a web server in python").unwrap().contains("HTTPServer"));
    }
}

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
/// Editing a named image with ffmpeg (resize, convert, rotate, flip, grayscale,
/// compress) — the picture version of the video jobs. No named image, no action:
/// guessing which picture to change would be worse than saying nothing.
fn image(low: &str) -> Option<String> {
    let input = file_named(low, &["jpg", "jpeg", "png", "gif", "webp", "bmp"], true)?;
    let done = |what: &str, out: &str| {
        format!("{what} {input} into {out} in Terminal. If ffmpeg is not installed, Windows will say so there.")
    };
    if has(low, &["black and white", "black-and-white", "grayscale", "greyscale", "b&w"]) {
        let out = renamed(&input, "_bw", ext_of(&input));
        let cmd = format!("ffmpeg -i \"{input}\" -vf \"format=gray\" \"{out}\"");
        return Some(terminal_script(&cmd, done("Converting", &out)));
    }
    if has(low, &["flip", "mirror"]) {
        let vf = if has(low, &["vertical", "upside"]) { "vflip" } else { "hflip" };
        let out = renamed(&input, "_flipped", ext_of(&input));
        let cmd = format!("ffmpeg -i \"{input}\" -vf \"{vf}\" \"{out}\"");
        return Some(terminal_script(&cmd, done("Flipping", &out)));
    }
    if has(low, &["rotate", "turn"]) && (low.contains("rotate") || has(low, &["degrees", "clockwise", "counterclockwise", "anticlockwise"])) {
        let vf = if has(low, &["counterclockwise", "anticlockwise", "left"]) {
            "transpose=2"
        } else if low.contains("180") {
            "hflip,vflip"
        } else {
            "transpose=1"
        };
        let out = renamed(&input, "_rotated", ext_of(&input));
        let cmd = format!("ffmpeg -i \"{input}\" -vf \"{vf}\" \"{out}\"");
        return Some(terminal_script(&cmd, done("Rotating", &out)));
    }
    if has(low, &["resize", "shrink", "thumbnail"]) {
        let tail = low.rsplit(" to ").next().unwrap_or(low);
        let nums: Vec<i64> = tail.split(|c: char| !c.is_ascii_digit()).filter_map(|t| t.parse().ok()).collect();
        let number_after = |word: &str| -> Option<i64> {
            low.split(word).nth(1)?.split(|c: char| !c.is_ascii_digit()).filter_map(|t| t.parse().ok()).next()
        };
        let (w, h) = if nums.len() >= 2 && tail.contains('x') {
            (Some(nums[0]), Some(nums[1]))
        } else {
            (number_after("width").or_else(|| if low.contains("width") { None } else { nums.first().copied() }),
             number_after("height"))
        };
        let scale = match (w, h) {
            (Some(w), Some(h)) => format!("scale={w}:{h}"),
            (Some(w), None) => format!("scale={w}:-1"),
            (None, Some(h)) => format!("scale=-1:{h}"),
            (None, None) if low.contains("thumbnail") => "scale=320:-1".to_string(),
            _ => return None,
        };
        let out = renamed(&input, "_resized", ext_of(&input));
        let cmd = format!("ffmpeg -i \"{input}\" -vf \"{scale}\" \"{out}\"");
        return Some(terminal_script(&cmd, done("Resizing", &out)));
    }
    if has(low, &["compress", "smaller file"]) {
        let out = renamed(&input, "_compressed", "jpg");
        let cmd = format!("ffmpeg -i \"{input}\" -q:v 6 \"{out}\"");
        return Some(terminal_script(&cmd, done("Compressing", &out)));
    }
    if has(low, &["convert", "change format", "save as"]) {
        let target = ["jpg", "jpeg", "png", "webp", "gif", "bmp"].iter().find(|e| has(low, &[&format!("to {e}"), &format!("as {e}")])).copied()?;
        let out = renamed(&input, "", target);
        let cmd = format!("ffmpeg -i \"{input}\" \"{out}\"");
        return Some(terminal_script(&cmd, done("Converting", &out)));
    }
    None
}

/// Small everyday jobs done deterministically: a screenshot (opens the Windows
/// snipping tool) and a note saved as a text file with the user's own words.
fn everyday(low: &str, text: &str) -> Option<String> {
    if word_in(low, "screenshot") || has(low, &["screen shot", "capture the screen", "capture screen", "capture my screen"]) {
        return Some("press win+shift+s\ndone I opened the Snipping Tool — drag to select the area you want. It is copied to your clipboard and saved in Pictures\\Screenshots.\\n".into());
    }
    if has(low, &["write a note", "make a note", "save a note", "note this", "note down", "take a note"]) {
        let words: Vec<&str> = text.split_whitespace().collect();
        let start = words.iter().position(|w| w.eq_ignore_ascii_case("about")).map(|i| i + 1).unwrap_or(0);
        let content_words = &words[start.min(words.len())..];
        if content_words.is_empty() {
            return None;
        }
        let content = content_words.join(" ").trim_matches(|c| c == '"' || c == '`').to_string();
        let slug: String = content_words.iter().take(5)
            .map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase())
            .filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
        let slug = if slug.is_empty() { "note".to_string() } else { slug.chars().take(40).collect::<String>().trim_matches('-').to_string() };
        let path = format!("~/Documents/Notes/{slug}.txt");
        return Some(format!(
            "projectwrite \"{path}\" <<<\n{content}\n>>>\nprojectopen \"{path}\"\ndone Done — I saved your note as {slug}.txt in Documents\\Notes and opened it for you.\n"
        ));
    }
    None
}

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
    if low.contains("gcd") {
        Some(("test_gcd".into(), code(
            "import math\n\n\ndef gcd(a, b):\n    return math.gcd(a, b)\n\n\ndef test_gcd():\n    assert gcd(48, 18) == 6\n    assert gcd(7, 13) == 1\n    assert gcd(0, 5) == 5\n\n\nif __name__ == \"__main__\":\n    test_gcd()\n    print(\"All gcd tests passed\")\n",
        )))
    } else if low.contains("binary search") {
        Some(("test_binary_search".into(), code(
            "def binary_search(values, target):\n    lo, hi = 0, len(values) - 1\n    while lo <= hi:\n        mid = (lo + hi) // 2\n        if values[mid] == target:\n            return mid\n        if values[mid] < target:\n            lo = mid + 1\n        else:\n            hi = mid - 1\n    return -1\n\n\ndef test_binary_search():\n    assert binary_search([1, 3, 5, 7, 9], 7) == 3\n    assert binary_search([1, 3, 5, 7, 9], 4) == -1\n    assert binary_search([], 1) == -1\n\n\nif __name__ == \"__main__\":\n    test_binary_search()\n    print(\"All binary search tests passed\")\n",
        )))
    } else if low.contains("merge sort") {
        Some(("test_merge_sort".into(), code(
            "def merge_sort(values):\n    if len(values) <= 1:\n        return values\n    mid = len(values) // 2\n    left, right = merge_sort(values[:mid]), merge_sort(values[mid:])\n    merged = []\n    i = j = 0\n    while i < len(left) or j < len(right):\n        if j >= len(right) or (i < len(left) and left[i] <= right[j]):\n            merged.append(left[i])\n            i += 1\n        else:\n            merged.append(right[j])\n            j += 1\n    return merged\n\n\ndef test_merge_sort():\n    assert merge_sort([5, 2, 9, 1, 7]) == [1, 2, 5, 7, 9]\n    assert merge_sort([]) == []\n    assert merge_sort([3]) == [3]\n\n\nif __name__ == \"__main__\":\n    test_merge_sort()\n    print(\"All merge sort tests passed\")\n",
        )))
    } else if low.contains("factorial") {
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

const SHOOTER_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>NEON STRIKE — Arcade Shooter</title>
  <link rel="stylesheet" href="style.css">
</head>
<body>
  <main id="cabinet">
    <h1>NEON <span>STRIKE</span></h1>
    <div id="hud">
      <div>SCORE <b id="score">0</b></div>
      <div>LEVEL <b id="level">1</b></div>
      <div id="lives"></div>
      <div>BEST <b id="best">0</b></div>
    </div>
    <div id="stage">
      <canvas id="game" width="960" height="600"></canvas>
      <div id="overlay">
        <h2 id="ovTitle">NEON STRIKE</h2>
        <p id="ovText">Wave after wave of invaders. Every fifth level, something big comes.</p>
        <button id="startBtn" type="button">START MISSION</button>
        <p class="hint">Arrows or WASD move &middot; Space fire &middot; P pause &middot; M mute</p>
      </div>
    </div>
    <p id="controls">Move: Arrows / WASD &nbsp;&middot;&nbsp; Fire: Space &nbsp;&middot;&nbsp; Pause: P &nbsp;&middot;&nbsp; Mute: M</p>
  </main>
  <script src="game.js"></script>
</body>
</html>"##;

const SHOOTER_CSS: &str = r##"* { box-sizing: border-box; }

body {
  margin: 0;
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  background: radial-gradient(1200px 800px at 50% 20%, #0b1226 0%, #04060d 60%, #020308 100%);
  color: #d7f6ff;
  font-family: "Segoe UI", system-ui, sans-serif;
  overflow-x: hidden;
}

#cabinet {
  width: min(1000px, 96vw);
  padding: 18px 0 10px;
  text-align: center;
}

h1 {
  margin: 0 0 10px;
  font-size: clamp(28px, 5vw, 44px);
  letter-spacing: 0.35em;
  font-weight: 800;
  color: #67e8f9;
  text-shadow: 0 0 18px rgba(34, 211, 238, 0.8), 0 0 46px rgba(34, 211, 238, 0.4);
}

h1 span { color: #f472b6; text-shadow: 0 0 18px rgba(244, 114, 182, 0.8), 0 0 46px rgba(244, 114, 182, 0.4); }

#hud {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  padding: 8px 14px;
  margin-bottom: 10px;
  border: 1px solid rgba(103, 232, 249, 0.35);
  border-radius: 10px;
  background: rgba(8, 15, 30, 0.75);
  font-family: Consolas, "Courier New", monospace;
  font-size: 15px;
  letter-spacing: 0.12em;
}

#hud b { color: #fde68a; }

#lives { color: #fb7185; letter-spacing: 0.2em; }

#stage {
  position: relative;
  border-radius: 14px;
  overflow: hidden;
  border: 1px solid rgba(103, 232, 249, 0.45);
  box-shadow: 0 0 34px rgba(34, 211, 238, 0.35), inset 0 0 60px rgba(0, 0, 0, 0.55);
}

#stage::after {
  content: "";
  position: absolute;
  inset: 0;
  pointer-events: none;
  background: repeating-linear-gradient(0deg, rgba(255, 255, 255, 0.025) 0 1px, transparent 1px 3px);
}

canvas {
  display: block;
  width: 100%;
  height: auto;
  background: #030510;
}

#overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  background: rgba(2, 4, 12, 0.72);
  backdrop-filter: blur(2px);
  padding: 20px;
}

#overlay.hidden { display: none; }

#ovTitle {
  margin: 0;
  font-size: clamp(30px, 6vw, 54px);
  letter-spacing: 0.3em;
  color: #67e8f9;
  text-shadow: 0 0 22px rgba(34, 211, 238, 0.9);
}

#ovText { margin: 0; max-width: 560px; color: #a5f3fc; font-size: 16px; line-height: 1.5; }

#startBtn {
  cursor: pointer;
  border: 2px solid #67e8f9;
  background: rgba(8, 47, 73, 0.85);
  color: #ecfeff;
  font-size: 17px;
  font-weight: 700;
  letter-spacing: 0.25em;
  padding: 13px 34px;
  border-radius: 999px;
  box-shadow: 0 0 18px rgba(34, 211, 238, 0.55);
  transition: transform 0.12s ease, box-shadow 0.12s ease;
}

#startBtn:hover { transform: scale(1.05); box-shadow: 0 0 28px rgba(34, 211, 238, 0.9); }

.hint, #controls { color: #7dd3fc; font-size: 13px; letter-spacing: 0.08em; margin: 0; }

#controls { margin-top: 10px; opacity: 0.85; }"##;

const SHOOTER_GAME: &str = r##"// NEON STRIKE — a complete arcade space shooter.
// Move: Arrows / WASD · Fire: Space · Pause: P · Mute: M
"use strict";

const W = 960, H = 600;
const canvas = document.getElementById("game");
const ctx = canvas.getContext("2d");
const hudScore = document.getElementById("score");
const hudLevel = document.getElementById("level");
const hudLives = document.getElementById("lives");
const hudBest = document.getElementById("best");
const overlay = document.getElementById("overlay");
const ovTitle = document.getElementById("ovTitle");
const ovText = document.getElementById("ovText");
const startBtn = document.getElementById("startBtn");

let best = 0;
try { best = parseInt(localStorage.getItem("neonStrikeBest") || "0", 10) || 0; } catch (e) { best = 0; }

// ---------- sound (tiny WebAudio bleeps, no audio files) ----------
let actx = null, muted = false;
function audio() {
  if (!actx) {
    try { actx = new (window.AudioContext || window.webkitAudioContext)(); } catch (e) { actx = null; }
  }
  if (actx && actx.state === "suspended") actx.resume();
  return actx;
}
function tone(freq, dur, type, vol, slideTo) {
  if (muted) return;
  const ac = audio();
  if (!ac) return;
  const t = ac.currentTime;
  const osc = ac.createOscillator();
  const gain = ac.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(freq, t);
  if (slideTo) osc.frequency.exponentialRampToValueAtTime(Math.max(20, slideTo), t + dur);
  gain.gain.setValueAtTime(vol, t);
  gain.gain.exponentialRampToValueAtTime(0.001, t + dur);
  osc.connect(gain);
  gain.connect(ac.destination);
  osc.start(t);
  osc.stop(t + dur + 0.02);
}
function noiseBurst(dur, vol) {
  if (muted) return;
  const ac = audio();
  if (!ac) return;
  const len = Math.max(1, Math.floor(ac.sampleRate * dur));
  const buffer = ac.createBuffer(1, len, ac.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < len; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / len);
  const src = ac.createBufferSource();
  src.buffer = buffer;
  const gain = ac.createGain();
  gain.gain.value = vol;
  src.connect(gain);
  gain.connect(ac.destination);
  src.start();
}
const sndShoot = () => tone(920, 0.09, "square", 0.035, 240);
const sndBoom = (big) => { noiseBurst(big ? 0.5 : 0.22, big ? 0.5 : 0.28); tone(big ? 90 : 140, big ? 0.5 : 0.25, "sawtooth", 0.2, 40); };
const sndPickup = () => { tone(660, 0.08, "sine", 0.12); setTimeout(() => tone(990, 0.12, "sine", 0.12), 70); };
const sndHit = () => tone(180, 0.2, "sawtooth", 0.25, 60);
const sndLevel = () => { [523, 659, 784].forEach((f, i) => setTimeout(() => tone(f, 0.16, "triangle", 0.14), i * 90)); };

// ---------- game state ----------
let state = "menu"; // menu | playing | paused | gameover
let score = 0, lives = 3, level = 1, kills = 0, quota = 12;
let time = 0, shake = 0, banner = "", bannerT = 0;
let spawnT = 0, boss = null, bossSpawned = false;

const player = { x: W / 2, y: H - 70, w: 46, h: 30, speed: 350, fire: 0, weapon: 1, rapid: 0, invuln: 0, shield: false };
let bullets = [], enemyBullets = [], enemies = [], particles = [], powerups = [], floaters = [];
const stars = [];
for (let i = 0; i < 110; i++) {
  stars.push({ x: Math.random() * W, y: Math.random() * H, z: 0.3 + Math.random() * 0.7 });
}

const keys = {};
window.addEventListener("keydown", (e) => {
  const k = e.key.toLowerCase();
  if ([" ", "arrowup", "arrowdown", "arrowleft", "arrowright"].includes(k)) e.preventDefault();
  keys[k] = true;
  audio();
  if (k === "m") muted = !muted;
  if (k === "p" && (state === "playing" || state === "paused")) togglePause();
  if ((k === "enter" || k === " ") && (state === "menu" || state === "gameover")) startGame();
});
window.addEventListener("keyup", (e) => { keys[e.key.toLowerCase()] = false; });
startBtn.addEventListener("click", () => {
  audio();
  if (state === "paused") togglePause();
  else if (state === "menu" || state === "gameover") startGame();
});

function showOverlay(title, text, button) {
  ovTitle.textContent = title;
  ovText.textContent = text;
  startBtn.textContent = button;
  overlay.classList.remove("hidden");
}
function hideOverlay() { overlay.classList.add("hidden"); }

function startGame() {
  score = 0; lives = 3; level = 1;
  player.x = W / 2; player.y = H - 70; player.weapon = 1; player.rapid = 0;
  player.invuln = 1; player.shield = false; player.fire = 0;
  bullets = []; enemyBullets = []; enemies = []; particles = []; powerups = []; floaters = [];
  boss = null; bossSpawned = false; shake = 0;
  beginLevel();
  state = "playing";
  hideOverlay();
  updateHud();
}

function beginLevel() {
  kills = 0;
  spawnT = 0.6;
  bannerT = 2.2;
  if (level % 5 === 0) {
    quota = 1; // the boss is the level
    banner = "LEVEL " + level + " — CAPITAL SHIP";
  } else {
    quota = 9 + level * 3;
    banner = "LEVEL " + level;
  }
  bossSpawned = false;
  boss = null;
  if (hudLevel) hudLevel.textContent = String(level);
}

function togglePause() {
  if (state === "playing") {
    state = "paused";
    showOverlay("PAUSED", "Take a breath, pilot.", "RESUME");
  } else if (state === "paused") {
    state = "playing";
    hideOverlay();
  }
}
function updateHud() {
  hudScore.textContent = String(score);
  hudLevel.textContent = String(level);
  hudLives.textContent = "♥".repeat(Math.max(0, lives)) || "—";
  hudBest.textContent = String(best);
}

function addScore(points, x, y) {
  score += points;
  floaters.push({ x: x, y: y, text: "+" + points, t: 0, life: 0.9, vy: -46 });
  if (score > best) {
    best = score;
    try { localStorage.setItem("neonStrikeBest", String(best)); } catch (e) { /* private mode */ }
  }
  updateHud();
}

function explode(x, y, color, count, big) {
  for (let i = 0; i < count; i++) {
    const a = Math.random() * Math.PI * 2;
    const sp = (40 + Math.random() * (big ? 340 : 220));
    particles.push({
      x: x, y: y,
      vx: Math.cos(a) * sp, vy: Math.sin(a) * sp,
      life: 0, max: 0.4 + Math.random() * (big ? 0.9 : 0.6),
      size: 2 + Math.random() * (big ? 5 : 3.5),
      color: color,
    });
  }
}

function spawnEnemy() {
  const roll = Math.random();
  let type = "drone";
  if (level >= 2 && roll > 0.78) type = "weaver";
  else if (level >= 3 && roll > 0.62) type = "gunner";
  else if (level >= 4 && roll > 0.5) type = "tank";
  const x = 50 + Math.random() * (W - 100);
  const base = { type: type, x: x, y: -40, t: Math.random() * 10, fireT: 1 + Math.random() * 1.5, flash: 0 };
  if (type === "drone") Object.assign(base, { w: 36, h: 26, hp: 1, vy: 75 + level * 5, points: 100, color: "#e879f9" });
  if (type === "weaver") Object.assign(base, { w: 38, h: 28, hp: 2, vy: 95 + level * 4, points: 150, color: "#a78bfa", baseX: x });
  if (type === "gunner") Object.assign(base, { w: 44, h: 30, hp: 3, vy: 110, points: 200, color: "#facc15", held: false });
  if (type === "tank") Object.assign(base, { w: 66, h: 48, hp: 7 + level, vy: 38, points: 300, color: "#fb923c" });
  enemies.push(base);
}

function spawnBoss() {
  boss = {
    type: "boss", x: W / 2, y: -90, w: 210, h: 86,
    hp: 55 + level * 14, maxHp: 55 + level * 14,
    t: 0, attackT: 2, flash: 0, entering: true,
  };
  bossSpawned = true;
}

function firePlayer() {
  const salute = player.weapon;
  const bx = player.x, by = player.y - 20;
  bullets.push({ x: bx, y: by, vx: 0, vy: -660, r: 4 });
  if (salute >= 2) {
    bullets.push({ x: bx - 20, y: by + 8, vx: -40, vy: -630, r: 4 });
    bullets.push({ x: bx + 20, y: by + 8, vx: 40, vy: -630, r: 4 });
  }
  if (salute >= 3) {
    bullets.push({ x: bx - 12, y: by + 4, vx: -170, vy: -600, r: 4 });
    bullets.push({ x: bx + 12, y: by + 4, vx: 170, vy: -600, r: 4 });
  }
  sndShoot();
}

function enemyShoot(e, aimed) {
  const speed = 230 + level * 6;
  if (aimed) {
    const dx = player.x - e.x, dy = player.y - e.y;
    const d = Math.hypot(dx, dy) || 1;
    enemyBullets.push({ x: e.x, y: e.y + e.h / 2, vx: dx / d * speed, vy: dy / d * speed, r: 5 });
  } else {
    enemyBullets.push({ x: e.x, y: e.y + e.h / 2, vx: 0, vy: speed, r: 5 });
  }
}

function dropPowerup(x, y) {
  const roll = Math.random();
  let kind = "rapid";
  if (roll < 0.3) kind = "spread";
  else if (roll < 0.55) kind = "shield";
  else if (roll < 0.68 && lives < 5) kind = "life";
  powerups.push({ kind: kind, x: x, y: y, vy: 110, t: 0 });
}

function damagePlayer() {
  if (player.invuln > 0) return;
  if (player.shield) {
    player.shield = false;
    player.invuln = 1.2;
    explode(player.x, player.y, "#67e8f9", 22, false);
    sndHit();
    return;
  }
  lives -= 1;
  player.weapon = Math.max(1, player.weapon - 1);
  player.invuln = 2;
  shake = 12;
  explode(player.x, player.y, "#fb7185", 30, false);
  sndHit();
  updateHud();
  if (lives < 0) gameOver();
}

function gameOver() {
  state = "gameover";
  explode(player.x, player.y, "#67e8f9", 60, true);
  explode(player.x, player.y, "#f472b6", 40, true);
  sndBoom(true);
  showOverlay("SHIP DESTROYED", "Final score " + score + " · Best " + best, "FLY AGAIN");
}

function levelClear() {
  level += 1;
  sndLevel();
  if (level % 3 === 1 && lives < 5) { lives += 1; updateHud(); } // +1 life every 3 levels
  beginLevel();
}

function overlaps(a, b) {
  return Math.abs(a.x - b.x) * 2 < (a.w || 8) + (b.w || 8) - 6 &&
         Math.abs(a.y - b.y) * 2 < (a.h || 8) + (b.h || 8) - 6;
}

function update(dt) {
  time += dt;
  // starfield always scrolls, even on the menu
  for (const s of stars) {
    s.y += s.z * (state === "playing" ? 150 : 45) * dt;
    if (s.y > H + 2) { s.y = -2; s.x = Math.random() * W; }
  }
  if (bannerT > 0) bannerT -= dt;
  if (shake > 0) shake = Math.max(0, shake - dt * 26);
  for (const p of particles) {
    p.life += dt;
    p.x += p.vx * dt; p.y += p.vy * dt;
    p.vx *= (1 - dt * 1.6); p.vy *= (1 - dt * 1.6);
  }
  particles = particles.filter((p) => p.life < p.max);
  for (const f of floaters) { f.t += dt; f.y += f.vy * dt; }
  floaters = floaters.filter((f) => f.t < f.life);
  if (state !== "playing") return;

  // --- player movement ---
  let dx = 0, dy = 0;
  if (keys["arrowleft"] || keys["a"]) dx -= 1;
  if (keys["arrowright"] || keys["d"]) dx += 1;
  if (keys["arrowup"] || keys["w"]) dy -= 1;
  if (keys["arrowdown"] || keys["s"]) dy += 1;
  const mag = Math.hypot(dx, dy) || 1;
  player.x += (dx / mag) * player.speed * dt * (dx || dy ? 1 : 0);
  player.y += (dy / mag) * player.speed * dt * (dx || dy ? 1 : 0);
  player.x = Math.max(28, Math.min(W - 28, player.x));
  player.y = Math.max(40, Math.min(H - 30, player.y));
  if (player.invuln > 0) player.invuln -= dt;
  if (player.rapid > 0) player.rapid -= dt;
  // engine trail
  particles.push({
    x: player.x + (Math.random() * 8 - 4), y: player.y + 16,
    vx: Math.random() * 20 - 10, vy: 120 + Math.random() * 60,
    life: 0, max: 0.35, size: 2.5, color: "#22d3ee",
  });

  // --- firing ---
  player.fire -= dt;
  if ((keys[" "] || keys["z"]) && player.fire <= 0) {
    firePlayer();
    player.fire = player.rapid > 0 ? 0.09 : 0.16;
  }

  // --- spawning ---
  if (level % 5 === 0) {
    if (!bossSpawned && kills === 0) spawnBoss();
  } else {
    spawnT -= dt;
    if (spawnT <= 0 && enemies.length < 9 + level) {
      spawnEnemy();
      spawnT = Math.max(0.45, 1.25 - level * 0.08) * (0.7 + Math.random() * 0.6);
    }
  }

  // --- boss ---
  if (boss) {
    boss.t += dt;
    if (boss.entering) {
      boss.y += 55 * dt;
      if (boss.y >= 95) boss.entering = false;
    } else {
      boss.x = W / 2 + Math.sin(boss.t * 0.55) * (W / 2 - 170);
      boss.y = 95 + Math.sin(boss.t * 1.3) * 16;
      boss.attackT -= dt;
      const enraged = boss.hp < boss.maxHp / 2;
      if (boss.attackT <= 0) {
        boss.attackT = enraged ? 1.1 : 1.7;
        if (Math.random() < 0.5) {
          for (let i = 0; i < 3; i++) enemyShoot(boss, true);
        } else {
          const n = enraged ? 14 : 9;
          for (let i = 0; i < n; i++) {
            const a = (i / n) * Math.PI * 2 + boss.t;
            enemyBullets.push({ x: boss.x, y: boss.y + 20, vx: Math.cos(a) * 170, vy: Math.sin(a) * 170 + 60, r: 5 });
          }
        }
      }
    }
    if (boss.flash > 0) boss.flash -= dt;
  }

  // --- enemies ---
  for (const e of enemies) {
    e.t += dt;
    if (e.flash > 0) e.flash -= dt;
    if (e.type === "drone") {
      e.y += e.vy * dt;
      e.x += (player.x - e.x) * 0.12 * dt;
    } else if (e.type === "weaver") {
      e.y += e.vy * dt;
      e.x = e.baseX + Math.sin(e.t * 2.6) * 70;
    } else if (e.type === "gunner") {
      if (!e.held) {
        e.y += e.vy * dt;
        if (e.y > 130) e.held = true;
      } else {
        e.x += Math.sin(e.t * 1.4) * 120 * dt;
        e.fireT -= dt;
        if (e.fireT <= 0) { enemyShoot(e, true); e.fireT = 1.6 + Math.random(); }
      }
    } else if (e.type === "tank") {
      e.y += e.vy * dt;
    }
    e.x = Math.max(30, Math.min(W - 30, e.x));
  }

  // --- bullets / powerups ---
  for (const b of bullets) { b.x += b.vx * dt; b.y += b.vy * dt; }
  bullets = bullets.filter((b) => b.y > -20 && b.x > -20 && b.x < W + 20);
  for (const b of enemyBullets) { b.x += b.vx * dt; b.y += b.vy * dt; }
  enemyBullets = enemyBullets.filter((b) => b.y < H + 20 && b.y > -20 && b.x > -20 && b.x < W + 20);
  for (const p of powerups) { p.t += dt; p.y += p.vy * dt; p.x += Math.sin(p.t * 3) * 24 * dt; }
  powerups = powerups.filter((p) => p.y < H + 24);

  // --- collisions: player bullets vs enemies and boss ---
  const targets = boss ? enemies.concat([boss]) : enemies;
  for (const b of bullets) {
    for (const e of targets) {
      if (e.dead) continue;
      if (Math.abs(b.x - e.x) * 2 < e.w + 6 && Math.abs(b.y - e.y) * 2 < e.h + 6) {
        b.dead = true;
        e.hp -= 1;
        e.flash = 0.08;
        explode(b.x, b.y, "#fde68a", 4, false);
        if (e.hp <= 0) killEnemy(e);
        break;
      }
    }
  }
  bullets = bullets.filter((b) => !b.dead);
  enemies = enemies.filter((e) => !e.dead && e.y < H + 60);

  // --- collisions: enemies/bullets vs player, powerups vs player ---
  for (const e of enemies) {
    if (!e.dead && overlaps(player, e)) { killEnemy(e, true); damagePlayer(); }
  }
  if (boss && overlaps(player, boss)) damagePlayer();
  for (const b of enemyBullets) {
    if (Math.abs(b.x - player.x) < 20 && Math.abs(b.y - player.y) < 16) { b.dead = true; damagePlayer(); }
  }
  enemyBullets = enemyBullets.filter((b) => !b.dead);
  for (const p of powerups) {
    if (Math.abs(p.x - player.x) < 34 && Math.abs(p.y - player.y) < 30) {
      p.dead = true;
      applyPowerup(p.kind, p.x, p.y);
    }
  }
  powerups = powerups.filter((p) => !p.dead);

  // --- level progress ---
  if (!boss && kills >= quota && state === "playing") levelClear();
}

function killEnemy(e, rammed) {
  if (e.dead) return;
  e.dead = true;
  const big = e.type === "tank" || e.type === "boss";
  explode(e.x, e.y, e.flash > 0 ? "#ffffff" : e.color, big ? 46 : 20, big);
  sndBoom(big);
  if (e.type === "boss") {
    boss = null;
    shake = 18;
    addScore(e.points, e.x, e.y);
    kills += 1;
    levelClear();
    return;
  }
  addScore(rammed ? 0 : e.points, e.x, e.y - 10);
  kills += 1;
  if (!rammed && Math.random() < 0.14) dropPowerup(e.x, e.y);
}

function applyPowerup(kind, x, y) {
  sndPickup();
  if (kind === "spread") {
    player.weapon = Math.min(3, player.weapon + 1);
    floaters.push({ x: x, y: y, text: "TRIPLE SHOT", t: 0, life: 1.1, vy: -40 });
  } else if (kind === "rapid") {
    player.rapid = 10;
    floaters.push({ x: x, y: y, text: "RAPID FIRE", t: 0, life: 1.1, vy: -40 });
  } else if (kind === "shield") {
    player.shield = true;
    floaters.push({ x: x, y: y, text: "SHIELD UP", t: 0, life: 1.1, vy: -40 });
  } else if (kind === "life" && lives < 5) {
    lives += 1;
    updateHud();
    floaters.push({ x: x, y: y, text: "+1 LIFE", t: 0, life: 1.1, vy: -40 });
  }
}

// ---------- drawing ----------
function drawShip(x, y, blink) {
  ctx.save();
  ctx.translate(x, y);
  if (blink && Math.floor(time * 14) % 2 === 0) ctx.globalAlpha = 0.35;
  // engine flame
  const flame = 16 + Math.random() * 10;
  const grad = ctx.createLinearGradient(0, 12, 0, 12 + flame);
  grad.addColorStop(0, "rgba(251,191,36,0.95)");
  grad.addColorStop(1, "rgba(239,68,68,0)");
  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.moveTo(-7, 12);
  ctx.lineTo(0, 12 + flame);
  ctx.lineTo(7, 12);
  ctx.closePath();
  ctx.fill();
  // hull
  ctx.shadowColor = "#22d3ee";
  ctx.shadowBlur = 16;
  const hull = ctx.createLinearGradient(0, -20, 0, 14);
  hull.addColorStop(0, "#ecfeff");
  hull.addColorStop(0.5, "#67e8f9");
  hull.addColorStop(1, "#0e7490");
  ctx.fillStyle = hull;
  ctx.beginPath();
  ctx.moveTo(0, -20);
  ctx.lineTo(7, -4);
  ctx.lineTo(23, 12);
  ctx.lineTo(9, 14);
  ctx.lineTo(-9, 14);
  ctx.lineTo(-23, 12);
  ctx.lineTo(-7, -4);
  ctx.closePath();
  ctx.fill();
  ctx.shadowBlur = 0;
  // cockpit
  ctx.fillStyle = "#f0abfc";
  ctx.beginPath();
  ctx.ellipse(0, -6, 4.5, 8, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
  if (player.shield) {
    ctx.save();
    ctx.strokeStyle = "rgba(103,232,249,0.85)";
    ctx.lineWidth = 2.5;
    ctx.shadowColor = "#22d3ee";
    ctx.shadowBlur = 14;
    ctx.beginPath();
    ctx.arc(x, y, 34 + Math.sin(time * 6) * 2, 0, Math.PI * 2);
    ctx.stroke();
    ctx.restore();
  }
}

function drawEnemy(e) {
  ctx.save();
  ctx.translate(e.x, e.y);
  const flash = e.flash > 0;
  ctx.shadowColor = flash ? "#ffffff" : e.color;
  ctx.shadowBlur = flash ? 22 : 12;
  ctx.fillStyle = flash ? "#ffffff" : e.color;
  if (e.type === "drone") {
    ctx.beginPath();
    ctx.moveTo(0, 16);
    ctx.lineTo(16, -8);
    ctx.lineTo(6, -12);
    ctx.lineTo(-6, -12);
    ctx.lineTo(-16, -8);
    ctx.closePath();
    ctx.fill();
  } else if (e.type === "weaver") {
    ctx.beginPath();
    ctx.moveTo(0, 18);
    ctx.lineTo(19, -4);
    ctx.lineTo(0, -14);
    ctx.lineTo(-19, -4);
    ctx.closePath();
    ctx.fill();
  } else if (e.type === "gunner") {
    ctx.fillRect(-20, -10, 40, 20);
    ctx.beginPath();
    ctx.moveTo(-20, -10); ctx.lineTo(0, -22); ctx.lineTo(20, -10);
    ctx.closePath(); ctx.fill();
    ctx.fillRect(-4, 10, 8, 10);
  } else if (e.type === "tank") {
    ctx.fillRect(-32, -20, 64, 40);
    ctx.beginPath();
    ctx.moveTo(-32, -20); ctx.lineTo(0, -32); ctx.lineTo(32, -20);
    ctx.moveTo(-32, 20); ctx.lineTo(0, 30); ctx.lineTo(32, 20);
    ctx.closePath(); ctx.fill();
    ctx.fillStyle = flash ? "#ffffff" : "#7c2d12";
    ctx.beginPath();
    ctx.arc(0, 0, 10, 0, Math.PI * 2);
    ctx.fill();
  } else if (e.type === "boss") {
    ctx.fillStyle = flash ? "#ffffff" : "#dc2626";
    ctx.beginPath();
    ctx.moveTo(-105, -24);
    ctx.lineTo(-60, 30);
    ctx.lineTo(60, 30);
    ctx.lineTo(105, -24);
    ctx.lineTo(50, -40);
    ctx.lineTo(-50, -40);
    ctx.closePath();
    ctx.fill();
    ctx.fillStyle = flash ? "#ffffff" : "#450a0a";
    ctx.beginPath();
    ctx.arc(0, 2, 22, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = flash ? "#ffffff" : "#fca5a5";
    ctx.beginPath();
    ctx.arc(0, 2, 10, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillRect(-86, 18, 14, 26);
    ctx.fillRect(72, 18, 14, 26);
  }
  ctx.restore();
  if (e.type === "boss") {
    const wBar = 320, x0 = e.x - wBar / 2, y0 = 14;
    ctx.fillStyle = "rgba(255,255,255,0.18)";
    ctx.fillRect(x0, y0, wBar, 10);
    ctx.fillStyle = "#ef4444";
    ctx.fillRect(x0, y0, wBar * Math.max(0, e.hp / e.maxHp), 10);
    ctx.fillStyle = "#fecaca";
    ctx.font = "bold 13px Consolas, monospace";
    ctx.textAlign = "center";
    ctx.fillText("CAPITAL SHIP", e.x, y0 - 6);
  }
}

function drawPowerup(p) {
  ctx.save();
  ctx.translate(p.x, p.y);
  const bob = Math.sin(p.t * 5) * 3;
  ctx.translate(0, bob);
  ctx.shadowBlur = 16;
  let label = "R", color = "#facc15";
  if (p.kind === "spread") { label = "3"; color = "#4ade80"; }
  if (p.kind === "shield") { label = "S"; color = "#67e8f9"; }
  if (p.kind === "life") { label = "+"; color = "#fb7185"; }
  ctx.strokeStyle = color;
  ctx.shadowColor = color;
  ctx.lineWidth = 2.5;
  ctx.beginPath();
  ctx.arc(0, 0, 15, 0, Math.PI * 2);
  ctx.stroke();
  ctx.fillStyle = color;
  ctx.font = "bold 17px Consolas, monospace";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(label, 0, 1);
  ctx.restore();
}

function draw() {
  ctx.save();
  if (shake > 0) ctx.translate((Math.random() - 0.5) * shake, (Math.random() - 0.5) * shake);
  const bg = ctx.createLinearGradient(0, 0, 0, H);
  bg.addColorStop(0, "#04061a");
  bg.addColorStop(0.55, "#030510");
  bg.addColorStop(1, "#0a0620");
  ctx.fillStyle = bg;
  ctx.fillRect(-20, -20, W + 40, H + 40);
  // stars
  ctx.fillStyle = "#e0f2fe";
  for (const s of stars) {
    ctx.globalAlpha = 0.25 + s.z * 0.75;
    const sz = s.z * 2.2;
    ctx.fillRect(s.x, s.y, sz, sz * (state === "playing" ? 2.4 : 1));
  }
  ctx.globalAlpha = 1;

  for (const p of powerups) drawPowerup(p);
  for (const e of enemies) drawEnemy(e);
  if (boss) drawEnemy(boss);

  // bullets
  ctx.shadowBlur = 12;
  ctx.fillStyle = "#a5f3fc";
  ctx.shadowColor = "#22d3ee";
  for (const b of bullets) ctx.fillRect(b.x - 2.5, b.y - 9, 5, 16);
  ctx.fillStyle = "#fecdd3";
  ctx.shadowColor = "#f43f5e";
  for (const b of enemyBullets) {
    ctx.beginPath();
    ctx.arc(b.x, b.y, b.r, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.shadowBlur = 0;

  if (state === "playing" || state === "paused") {
    drawShip(player.x, player.y, player.invuln > 0);
  }

  // particles
  for (const p of particles) {
    ctx.globalAlpha = 1 - p.life / p.max;
    ctx.fillStyle = p.color;
    ctx.fillRect(p.x - p.size / 2, p.y - p.size / 2, p.size, p.size);
  }
  ctx.globalAlpha = 1;

  // floating score text
  ctx.font = "bold 16px Consolas, monospace";
  ctx.textAlign = "center";
  for (const f of floaters) {
    ctx.globalAlpha = 1 - f.t / f.life;
    ctx.fillStyle = "#fde68a";
    ctx.fillText(f.text, f.x, f.y);
  }
  ctx.globalAlpha = 1;

  // level banner
  if (bannerT > 0 && state === "playing") {
    ctx.globalAlpha = Math.min(1, bannerT);
    ctx.font = "800 44px Verdana, sans-serif";
    ctx.textAlign = "center";
    ctx.shadowColor = "#22d3ee";
    ctx.shadowBlur = 24;
    ctx.fillStyle = "#ecfeff";
    ctx.fillText(banner, W / 2, 150);
    ctx.shadowBlur = 0;
    ctx.globalAlpha = 1;
  }
  ctx.restore();
}

let lastTs = 0;
function loop(ts) {
  const dt = Math.min(0.033, lastTs ? (ts - lastTs) / 1000 : 0.016);
  lastTs = ts;
  if (state !== "paused") update(dt);
  draw();
  requestAnimationFrame(loop);
}
updateHud();
showOverlay("NEON STRIKE", "Wave after wave of invaders. Every fifth level, something big comes.", "START MISSION");
requestAnimationFrame(loop);"##;
const SNAKE_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>NEON SNAKE</title>
  <link rel="stylesheet" href="style.css">
</head>
<body>
  <main id="cabinet">
    <h1>NEON <span>SNAKE</span></h1>
    <div id="hud">
      <div>SCORE <b id="score">0</b></div>
      <div>LENGTH <b id="length">4</b></div>
      <div>BEST <b id="best">0</b></div>
    </div>
    <div id="stage">
      <canvas id="game" width="480" height="480"></canvas>
      <div id="overlay">
        <h2 id="ovTitle">NEON SNAKE</h2>
        <p id="ovText">Eat the glowing fruit, don't bite yourself, don't hit the walls.</p>
        <button id="startBtn" type="button">START</button>
        <p class="hint">Arrows / WASD steer &middot; Space pause</p>
      </div>
    </div>
    <p id="controls">Steer: Arrows / WASD &nbsp;&middot;&nbsp; Pause: Space</p>
  </main>
  <script src="snake.js"></script>
</body>
</html>"##;

const SNAKE_CSS: &str = r##"* { box-sizing: border-box; }

body {
  margin: 0;
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  background: radial-gradient(900px 700px at 50% 20%, #0a1f14 0%, #04100a 60%, #020805 100%);
  color: #d1fae5;
  font-family: "Segoe UI", system-ui, sans-serif;
}

#cabinet { width: min(540px, 94vw); padding: 18px 0 10px; text-align: center; }

h1 {
  margin: 0 0 10px;
  font-size: clamp(26px, 6vw, 40px);
  letter-spacing: 0.35em;
  font-weight: 800;
  color: #4ade80;
  text-shadow: 0 0 18px rgba(74, 222, 128, 0.8), 0 0 46px rgba(74, 222, 128, 0.4);
}

h1 span { color: #f472b6; text-shadow: 0 0 18px rgba(244, 114, 182, 0.8); }

#hud {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 14px;
  margin-bottom: 10px;
  border: 1px solid rgba(74, 222, 128, 0.35);
  border-radius: 10px;
  background: rgba(4, 20, 12, 0.8);
  font-family: Consolas, "Courier New", monospace;
  font-size: 15px;
  letter-spacing: 0.12em;
}

#hud b { color: #fde68a; }

#stage {
  position: relative;
  border-radius: 14px;
  overflow: hidden;
  border: 1px solid rgba(74, 222, 128, 0.45);
  box-shadow: 0 0 30px rgba(74, 222, 128, 0.3), inset 0 0 50px rgba(0, 0, 0, 0.5);
}

canvas { display: block; width: 100%; height: auto; background: #03130a; }

#overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  background: rgba(2, 10, 5, 0.74);
  padding: 20px;
}

#overlay.hidden { display: none; }

#ovTitle {
  margin: 0;
  font-size: clamp(26px, 6vw, 42px);
  letter-spacing: 0.3em;
  color: #4ade80;
  text-shadow: 0 0 20px rgba(74, 222, 128, 0.9);
}

#ovText { margin: 0; color: #a7f3d0; font-size: 15px; line-height: 1.5; }

#startBtn {
  cursor: pointer;
  border: 2px solid #4ade80;
  background: rgba(5, 46, 22, 0.9);
  color: #ecfdf5;
  font-size: 16px;
  font-weight: 700;
  letter-spacing: 0.25em;
  padding: 12px 32px;
  border-radius: 999px;
  box-shadow: 0 0 18px rgba(74, 222, 128, 0.5);
}

#startBtn:hover { box-shadow: 0 0 28px rgba(74, 222, 128, 0.9); }

.hint, #controls { color: #6ee7b7; font-size: 13px; margin: 0; }
#controls { margin-top: 10px; opacity: 0.85; }"##;

const SNAKE_SNAKE: &str = r##"// NEON SNAKE — the classic, with glow. Steer: Arrows / WASD · Pause: Space
"use strict";

const CELLS = 24, CELL = 20, SIZE = CELLS * CELL; // 480x480
const canvas = document.getElementById("game");
const ctx = canvas.getContext("2d");
const hudScore = document.getElementById("score");
const hudLength = document.getElementById("length");
const hudBest = document.getElementById("best");
const overlay = document.getElementById("overlay");
const ovTitle = document.getElementById("ovTitle");
const ovText = document.getElementById("ovText");
const startBtn = document.getElementById("startBtn");

let best = 0;
try { best = parseInt(localStorage.getItem("neonSnakeBest") || "0", 10) || 0; } catch (e) { best = 0; }

let actx = null;
function audio() {
  if (!actx) {
    try { actx = new (window.AudioContext || window.webkitAudioContext)(); } catch (e) { actx = null; }
  }
  if (actx && actx.state === "suspended") actx.resume();
  return actx;
}
function blip(freq, dur) {
  const ac = audio();
  if (!ac) return;
  const t = ac.currentTime;
  const osc = ac.createOscillator();
  const gain = ac.createGain();
  osc.type = "sine";
  osc.frequency.setValueAtTime(freq, t);
  gain.gain.setValueAtTime(0.14, t);
  gain.gain.exponentialRampToValueAtTime(0.001, t + dur);
  osc.connect(gain);
  gain.connect(ac.destination);
  osc.start(t);
  osc.stop(t + dur + 0.02);
}

let state = "menu"; // menu | playing | paused | gameover
let snake = [], dir = { x: 1, y: 0 }, nextDir = { x: 1, y: 0 }, food = { x: 8, y: 8 };
let score = 0, eaten = 0, stepMs = 150, accumulator = 0, lastTs = 0, pulse = 0;

function placeFood() {
  while (true) {
    const x = Math.floor(Math.random() * CELLS);
    const y = Math.floor(Math.random() * CELLS);
    if (!snake.some((s) => s.x === x && s.y === y)) { food = { x: x, y: y }; return; }
  }
}

function reset() {
  snake = [{ x: 8, y: 12 }, { x: 7, y: 12 }, { x: 6, y: 12 }, { x: 5, y: 12 }];
  dir = { x: 1, y: 0 };
  nextDir = { x: 1, y: 0 };
  score = 0; eaten = 0; stepMs = 150; accumulator = 0;
  placeFood();
  updateHud();
}

function updateHud() {
  hudScore.textContent = String(score);
  hudLength.textContent = String(snake.length);
  hudBest.textContent = String(best);
}

function showOverlay(title, text, button) {
  ovTitle.textContent = title;
  ovText.textContent = text;
  startBtn.textContent = button;
  overlay.classList.remove("hidden");
}

function startGame() {
  audio();
  reset();
  state = "playing";
  overlay.classList.add("hidden");
}

function gameOver() {
  state = "gameover";
  blip(160, 0.4);
  if (score > best) {
    best = score;
    try { localStorage.setItem("neonSnakeBest", String(best)); } catch (e) { /* private mode */ }
  }
  showOverlay("GAME OVER", "Length " + snake.length + " · Score " + score + " · Best " + best, "PLAY AGAIN");
}

function step() {
  dir = nextDir;
  const head = { x: snake[0].x + dir.x, y: snake[0].y + dir.y };
  if (head.x < 0 || head.y < 0 || head.x >= CELLS || head.y >= CELLS) { gameOver(); return; }
  if (snake.some((s) => s.x === head.x && s.y === head.y)) { gameOver(); return; }
  snake.unshift(head);
  if (head.x === food.x && head.y === food.y) {
    score += 10;
    eaten += 1;
    blip(660 + Math.min(400, eaten * 20), 0.12);
    if (score > best) {
      best = score;
      try { localStorage.setItem("neonSnakeBest", String(best)); } catch (e) { /* private mode */ }
    }
    stepMs = Math.max(62, 150 - eaten * 4);
    placeFood();
  } else {
    snake.pop();
  }
  updateHud();
}

window.addEventListener("keydown", (e) => {
  const k = e.key.toLowerCase();
  if (k.startsWith("arrow") || k === " ") e.preventDefault();
  audio();
  const want = {
    arrowup: { x: 0, y: -1 }, w: { x: 0, y: -1 },
    arrowdown: { x: 0, y: 1 }, s: { x: 0, y: 1 },
    arrowleft: { x: -1, y: 0 }, a: { x: -1, y: 0 },
    arrowright: { x: 1, y: 0 }, d: { x: 1, y: 0 },
  }[k];
  if (want && !(want.x === -dir.x && want.y === -dir.y)) nextDir = want;
  if (k === " " && state === "playing") {
    state = "paused";
    showOverlay("PAUSED", "Press Space to keep going.", "RESUME");
  } else if (k === " " && state === "paused") {
    state = "playing";
    overlay.classList.add("hidden");
  } else if ((k === "enter" || k === " ") && (state === "menu" || state === "gameover")) {
    startGame();
  }
});

startBtn.addEventListener("click", () => {
  audio();
  if (state === "paused") { state = "playing"; overlay.classList.add("hidden"); }
  else startGame();
});

function roundRect(x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.lineTo(x + w - r, y);
  ctx.arcTo(x + w, y, x + w, y + r, r);
  ctx.lineTo(x + w, y + h - r);
  ctx.arcTo(x + w, y + h, x + w - r, y + h, r);
  ctx.lineTo(x + r, y + h);
  ctx.arcTo(x, y + h, x, y + h - r, r);
  ctx.lineTo(x, y + r);
  ctx.arcTo(x, y, x + r, y, r);
  ctx.closePath();
}

function draw() {
  pulse += 0.05;
  ctx.fillStyle = "#03130a";
  ctx.fillRect(0, 0, SIZE, SIZE);
  // board grid
  ctx.strokeStyle = "rgba(74,222,128,0.07)";
  ctx.lineWidth = 1;
  for (let i = 1; i < CELLS; i++) {
    ctx.beginPath();
    ctx.moveTo(i * CELL, 0); ctx.lineTo(i * CELL, SIZE);
    ctx.moveTo(0, i * CELL); ctx.lineTo(SIZE, i * CELL);
    ctx.stroke();
  }
  // food: a glowing berry
  const fx = food.x * CELL + CELL / 2, fy = food.y * CELL + CELL / 2;
  const r = 8 + Math.sin(pulse * 2) * 1.6;
  ctx.shadowColor = "#f472b6";
  ctx.shadowBlur = 18;
  ctx.fillStyle = "#ec4899";
  ctx.beginPath();
  ctx.arc(fx, fy + 2, r, 0, Math.PI * 2);
  ctx.fill();
  ctx.shadowBlur = 0;
  ctx.fillStyle = "#4ade80";
  ctx.beginPath();
  ctx.ellipse(fx + 3, fy - 7, 5, 2.6, -0.6, 0, Math.PI * 2);
  ctx.fill();

  // snake, tail to head so the head stays on top
  for (let i = snake.length - 1; i >= 0; i--) {
    const s = snake[i];
    const fade = 1 - (i / Math.max(1, snake.length)) * 0.45;
    ctx.shadowColor = "#22c55e";
    ctx.shadowBlur = i === 0 ? 16 : 8;
    ctx.fillStyle = i === 0 ? "#86efac" : "rgba(34,197,94," + fade.toFixed(2) + ")";
    roundRect(s.x * CELL + 1.5, s.y * CELL + 1.5, CELL - 3, CELL - 3, 6);
    ctx.fill();
  }
  ctx.shadowBlur = 0;

  // eyes on the head, looking where it is going
  const head = snake[0];
  if (head) {
    const cx = head.x * CELL + CELL / 2, cy = head.y * CELL + CELL / 2;
    const ex = dir.x * 3.5, ey = dir.y * 3.5;
    const px = dir.y * 5, py = dir.x * 5;
    ctx.fillStyle = "#052e16";
    for (const sgn of [-1, 1]) {
      ctx.beginPath();
      ctx.arc(cx + ex + px * sgn, cy + ey + py * sgn, 2.6, 0, Math.PI * 2);
      ctx.fill();
    }
  }
}

function loop(ts) {
  const dt = lastTs ? ts - lastTs : 16;
  lastTs = ts;
  if (state === "playing") {
    accumulator += dt;
    while (accumulator >= stepMs && state === "playing") {
      accumulator -= stepMs;
      step();
    }
  }
  draw();
  requestAnimationFrame(loop);
}

reset();
showOverlay("NEON SNAKE", "Eat the glowing fruit, don't bite yourself, don't hit the walls.", "START");
requestAnimationFrame(loop);"##;
const RACER_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>NEON RUSH — Arcade Racer</title>
  <link rel="stylesheet" href="style.css">
</head>
<body>
  <main id="cabinet">
    <h1>NEON <span>RUSH</span></h1>
    <div id="hud">
      <div>SCORE <b id="score">0</b></div>
      <div id="lives"></div>
      <div><b id="speed">0</b> KM/H</div>
      <div>BEST <b id="best">0</b></div>
    </div>
    <div id="stage">
      <canvas id="game" width="480" height="640"></canvas>
      <div id="overlay">
        <h2 id="ovTitle">NEON RUSH</h2>
        <p id="ovText">Late-night highway. Weave through traffic — near misses pay double.</p>
        <button id="startBtn" type="button">START ENGINE</button>
        <p class="hint">Left/Right or A/D steer &middot; Up/W boost &middot; Down/S brake &middot; P pause &middot; M mute</p>
      </div>
    </div>
    <p id="controls">Steer: Left/Right &nbsp;&middot;&nbsp; Boost: Up &nbsp;&middot;&nbsp; Brake: Down &nbsp;&middot;&nbsp; Pause: P &nbsp;&middot;&nbsp; Mute: M</p>
  </main>
  <script src="race.js"></script>
</body>
</html>"##;

const RACER_CSS: &str = r##"* { box-sizing: border-box; }

body {
  margin: 0;
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  background: radial-gradient(900px 700px at 50% 15%, #160a2e 0%, #070313 60%, #030108 100%);
  color: #e0e7ff;
  font-family: "Segoe UI", system-ui, sans-serif;
}

#cabinet { width: min(520px, 94vw); padding: 18px 0 10px; text-align: center; }

h1 {
  margin: 0 0 10px;
  font-size: clamp(26px, 6vw, 42px);
  letter-spacing: 0.35em;
  font-weight: 800;
  font-style: italic;
  color: #c084fc;
  text-shadow: 0 0 18px rgba(192, 132, 252, 0.85), 0 0 46px rgba(192, 132, 252, 0.4);
}

h1 span { color: #67e8f9; text-shadow: 0 0 18px rgba(103, 232, 249, 0.85); }

#hud {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 10px;
  padding: 8px 14px;
  margin-bottom: 10px;
  border: 1px solid rgba(192, 132, 252, 0.4);
  border-radius: 10px;
  background: rgba(12, 6, 28, 0.8);
  font-family: Consolas, "Courier New", monospace;
  font-size: 14px;
  letter-spacing: 0.1em;
}

#hud b { color: #fde68a; }
#lives { color: #fb7185; letter-spacing: 0.2em; }

#stage {
  position: relative;
  border-radius: 14px;
  overflow: hidden;
  border: 1px solid rgba(192, 132, 252, 0.5);
  box-shadow: 0 0 30px rgba(168, 85, 247, 0.35), inset 0 0 50px rgba(0, 0, 0, 0.5);
}

canvas { display: block; width: 100%; height: auto; background: #050308; }

#overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  background: rgba(5, 2, 14, 0.74);
  padding: 20px;
}

#overlay.hidden { display: none; }

#ovTitle {
  margin: 0;
  font-size: clamp(26px, 6vw, 44px);
  letter-spacing: 0.3em;
  font-style: italic;
  color: #c084fc;
  text-shadow: 0 0 22px rgba(192, 132, 252, 0.9);
}

#ovText { margin: 0; color: #ddd6fe; font-size: 15px; line-height: 1.5; }

#startBtn {
  cursor: pointer;
  border: 2px solid #c084fc;
  background: rgba(46, 16, 101, 0.9);
  color: #f5f3ff;
  font-size: 16px;
  font-weight: 700;
  letter-spacing: 0.25em;
  padding: 12px 32px;
  border-radius: 999px;
  box-shadow: 0 0 18px rgba(168, 85, 247, 0.55);
}

#startBtn:hover { box-shadow: 0 0 28px rgba(168, 85, 247, 0.95); }

.hint, #controls { color: #a5b4fc; font-size: 13px; margin: 0; }
#controls { margin-top: 10px; opacity: 0.85; }"##;

const RACER_RACE: &str = r##"// NEON RUSH — a late-night highway racer.
// Steer: Left/Right or A/D · Boost: Up/W · Brake: Down/S · Pause: P · Mute: M
"use strict";

const W = 480, H = 640;
const ROAD_X = 62, ROAD_W = W - ROAD_X * 2; // 356 wide, 3 lanes
const LANE_W = ROAD_W / 3;
const canvas = document.getElementById("game");
const ctx = canvas.getContext("2d");
const hudScore = document.getElementById("score");
const hudLives = document.getElementById("lives");
const hudSpeed = document.getElementById("speed");
const hudBest = document.getElementById("best");
const overlay = document.getElementById("overlay");
const ovTitle = document.getElementById("ovTitle");
const ovText = document.getElementById("ovText");
const startBtn = document.getElementById("startBtn");

let best = 0;
try { best = parseInt(localStorage.getItem("neonRushBest") || "0", 10) || 0; } catch (e) { best = 0; }

// ---------- sound: engine hum + bleeps ----------
let actx = null, muted = false, engineOsc = null, engineGain = null;
function audio() {
  if (!actx) {
    try { actx = new (window.AudioContext || window.webkitAudioContext)(); } catch (e) { actx = null; }
  }
  if (actx && actx.state === "suspended") actx.resume();
  return actx;
}
function engineStart() {
  const ac = audio();
  if (!ac || engineOsc) return;
  engineOsc = ac.createOscillator();
  engineGain = ac.createGain();
  engineOsc.type = "sawtooth";
  engineOsc.frequency.value = 55;
  engineGain.gain.value = muted ? 0 : 0.035;
  engineOsc.connect(engineGain);
  engineGain.connect(ac.destination);
  engineOsc.start();
}
function engineStop() {
  if (engineOsc) { try { engineOsc.stop(); } catch (e) { /* already stopped */ } }
  engineOsc = null;
  engineGain = null;
}
function blip(freq, dur, vol, slideTo) {
  if (muted) return;
  const ac = audio();
  if (!ac) return;
  const t = ac.currentTime;
  const osc = ac.createOscillator();
  const gain = ac.createGain();
  osc.type = "square";
  osc.frequency.setValueAtTime(freq, t);
  if (slideTo) osc.frequency.exponentialRampToValueAtTime(Math.max(20, slideTo), t + dur);
  gain.gain.setValueAtTime(vol, t);
  gain.gain.exponentialRampToValueAtTime(0.001, t + dur);
  osc.connect(gain);
  gain.connect(ac.destination);
  osc.start(t);
  osc.stop(t + dur + 0.02);
}
function crashSound() {
  if (muted) return;
  const ac = audio();
  if (!ac) return;
  const len = Math.floor(ac.sampleRate * 0.35);
  const buffer = ac.createBuffer(1, len, ac.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < len; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / len);
  const src = ac.createBufferSource();
  src.buffer = buffer;
  const gain = ac.createGain();
  gain.gain.value = 0.5;
  src.connect(gain);
  gain.connect(ac.destination);
  src.start();
}

// ---------- state ----------
let state = "menu"; // menu | playing | paused | gameover
let score = 0, lives = 3, dist = 0, speed = 0; // speed is px/sec of road scroll
let roadOff = 0, spawnT = 0, shake = 0, invuln = 0, time = 0;
const player = { x: W / 2, y: H - 118, w: 46, h: 82 };
let traffic = [], particles = [], floaters = [];
const ENEMY_COLORS = ["#ef4444", "#f97316", "#a855f7", "#eab308", "#38bdf8", "#f472b6"];

const keys = {};
window.addEventListener("keydown", (e) => {
  const k = e.key.toLowerCase();
  if (k.startsWith("arrow") || k === " ") e.preventDefault();
  keys[k] = true;
  audio();
  if (k === "m") {
    muted = !muted;
    if (engineGain && actx) engineGain.gain.value = muted ? 0 : 0.035;
  }
  if (k === "p" && (state === "playing" || state === "paused")) togglePause();
  if ((k === "enter" || k === " ") && (state === "menu" || state === "gameover")) startGame();
});
window.addEventListener("keyup", (e) => { keys[e.key.toLowerCase()] = false; });
startBtn.addEventListener("click", () => {
  audio();
  if (state === "paused") togglePause();
  else if (state === "menu" || state === "gameover") startGame();
});

function showOverlay(title, text, button) {
  ovTitle.textContent = title;
  ovText.textContent = text;
  startBtn.textContent = button;
  overlay.classList.remove("hidden");
}
function hideOverlay() { overlay.classList.add("hidden"); }

function startGame() {
  score = 0; lives = 3; dist = 0; speed = 240;
  player.x = W / 2;
  traffic = []; particles = []; floaters = [];
  invuln = 1; shake = 0; spawnT = 1.2;
  state = "playing";
  hideOverlay();
  engineStart();
  updateHud();
}

function togglePause() {
  if (state === "playing") {
    state = "paused";
    engineStop();
    showOverlay("PAUSED", "Catch your breath, driver.", "RESUME");
  } else if (state === "paused") {
    state = "playing";
    hideOverlay();
    engineStart();
  }
}

function updateHud() {
  hudScore.textContent = String(score);
  hudLives.textContent = "♥".repeat(Math.max(0, lives)) || "—";
  hudSpeed.textContent = String(Math.round(speed * 0.42));
  hudBest.textContent = String(best);
}

function addScore(points, x, y, label) {
  score += points;
  floaters.push({ x: x, y: y, text: label || ("+" + points), t: 0, life: 1.0 });
  if (score > best) {
    best = score;
    try { localStorage.setItem("neonRushBest", String(best)); } catch (e) { /* private mode */ }
  }
  updateHud();
}

function sparks(x, y, n, color) {
  for (let i = 0; i < n; i++) {
    const a = Math.random() * Math.PI * 2;
    const sp = 60 + Math.random() * 260;
    particles.push({
      x: x, y: y, vx: Math.cos(a) * sp, vy: Math.sin(a) * sp,
      life: 0, max: 0.3 + Math.random() * 0.5, size: 2 + Math.random() * 3, color: color,
    });
  }
}

function spawnTraffic() {
  const lane = Math.floor(Math.random() * 3);
  const x = ROAD_X + LANE_W * lane + LANE_W / 2;
  traffic.push({
    x: x, y: -100, w: 46, h: 84,
    speed: 120 + Math.random() * 90, // the other car's own speed, px/sec
    color: ENEMY_COLORS[Math.floor(Math.random() * ENEMY_COLORS.length)],
    passed: false,
  });
}

function crash(car) {
  car.dead = true;
  lives -= 1;
  invuln = 2;
  shake = 14;
  speed = Math.max(180, speed * 0.45);
  sparks(player.x, player.y - 30, 34, "#fbbf24");
  sparks(player.x, player.y - 30, 18, "#f87171");
  crashSound();
  updateHud();
  if (lives < 0) gameOver();
}

function gameOver() {
  state = "gameover";
  engineStop();
  sparks(player.x, player.y, 60, "#fbbf24");
  showOverlay("WRECKED", "Score " + score + " · Best " + best, "DRIVE AGAIN");
}

function update(dt) {
  time += dt;
  if (shake > 0) shake = Math.max(0, shake - dt * 30);
  for (const p of particles) {
    p.life += dt; p.x += p.vx * dt; p.y += p.vy * dt;
    p.vx *= (1 - dt * 1.8); p.vy *= (1 - dt * 1.8);
  }
  particles = particles.filter((p) => p.life < p.max);
  for (const f of floaters) { f.t += dt; f.y -= 42 * dt; }
  floaters = floaters.filter((f) => f.t < f.life);
  if (state !== "playing") {
    roadOff += 60 * dt; // gentle scroll behind the menus
    return;
  }

  // speed: cruises up on its own, boost and brake on top
  const boosting = keys["arrowup"] || keys["w"];
  const braking = keys["arrowdown"] || keys["s"];
  const topSpeed = boosting ? 640 : 430;
  speed += ((braking ? 170 : topSpeed) - speed) * Math.min(1, dt * (braking ? 2.2 : 0.7));
  roadOff += speed * dt;
  dist += speed * dt * 0.045;
  const whole = Math.floor(dist);
  if (whole !== Math.floor(dist - speed * dt * 0.045)) { score += 1; updateHud(); }
  if (engineOsc && actx) engineOsc.frequency.value = 52 + speed * 0.16;

  // steering
  let steer = 0;
  if (keys["arrowleft"] || keys["a"]) steer -= 1;
  if (keys["arrowright"] || keys["d"]) steer += 1;
  player.x += steer * 330 * dt * (0.55 + speed / 700);
  player.x = Math.max(ROAD_X + 30, Math.min(ROAD_X + ROAD_W - 30, player.x));
  if (invuln > 0) invuln -= dt;

  // exhaust
  particles.push({
    x: player.x + (Math.random() * 14 - 7), y: player.y + 44,
    vx: Math.random() * 16 - 8, vy: 60 + Math.random() * 40,
    life: 0, max: 0.3, size: 3, color: "rgba(167,139,250,0.8)",
  });

  // traffic
  spawnT -= dt;
  if (spawnT <= 0 && traffic.length < 6) {
    spawnTraffic();
    spawnT = 0.9 + Math.random() * 0.9;
  }
  for (const c of traffic) {
    c.y += (speed - c.speed) * dt; // closing speed
    if (!c.passed && c.y > player.y + player.h / 2) {
      c.passed = true;
      const gap = Math.abs(c.x - player.x);
      if (gap < 78) { addScore(50, c.x, c.y - 40, "NEAR MISS +50"); blip(1180, 0.1, 0.08); }
      else addScore(25, c.x, c.y - 40);
    }
    if (!c.dead && invuln <= 0 &&
        Math.abs(c.x - player.x) * 2 < c.w + player.w - 14 &&
        Math.abs(c.y - player.y) * 2 < c.h + player.h - 18) {
      crash(c);
    }
  }
  traffic = traffic.filter((c) => !c.dead && c.y < H + 120 && c.y > -160);
}

function roundRect(x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.lineTo(x + w - r, y);
  ctx.arcTo(x + w, y, x + w, y + r, r);
  ctx.lineTo(x + w, y + h - r);
  ctx.arcTo(x + w, y + h, x + w - r, y + h, r);
  ctx.lineTo(x + r, y + h);
  ctx.arcTo(x, y + h, x, y + h - r, r);
  ctx.lineTo(x, y + r);
  ctx.arcTo(x, y, x + r, y, r);
  ctx.closePath();
}

function drawCar(x, y, w, h, color, isPlayer, blink) {
  ctx.save();
  ctx.translate(x, y);
  if (blink && Math.floor(time * 12) % 2 === 0) ctx.globalAlpha = 0.35;
  // shadow
  ctx.fillStyle = "rgba(0,0,0,0.45)";
  roundRect(-w / 2 + 4, -h / 2 + 8, w, h, 14);
  ctx.fill();
  // body
  ctx.shadowColor = color;
  ctx.shadowBlur = isPlayer ? 20 : 10;
  ctx.fillStyle = color;
  roundRect(-w / 2, -h / 2, w, h, 14);
  ctx.fill();
  ctx.shadowBlur = 0;
  // wheels
  ctx.fillStyle = "#0b0b12";
  for (const sx of [-1, 1]) {
    ctx.fillRect(sx * (w / 2) - 3, -h / 2 + 8, 7, 16);
    ctx.fillRect(sx * (w / 2) - 3, h / 2 - 24, 7, 16);
  }
  // windshield + roof + rear window
  ctx.fillStyle = "rgba(15,23,42,0.92)";
  roundRect(-w / 2 + 6, -h / 2 + 16, w - 12, 16, 6);
  ctx.fill();
  ctx.fillStyle = "rgba(226,232,240,0.85)";
  roundRect(-w / 2 + 5, -h / 2 + 36, w - 10, 20, 7);
  ctx.fill();
  ctx.fillStyle = "rgba(15,23,42,0.9)";
  roundRect(-w / 2 + 7, h / 2 - 22, w - 14, 10, 5);
  ctx.fill();
  // headlights (front = up)
  ctx.fillStyle = "#fef9c3";
  ctx.shadowColor = "#fde68a";
  ctx.shadowBlur = 12;
  ctx.beginPath(); ctx.arc(-w / 2 + 9, -h / 2 + 4, 4, 0, Math.PI * 2); ctx.fill();
  ctx.beginPath(); ctx.arc(w / 2 - 9, -h / 2 + 4, 4, 0, Math.PI * 2); ctx.fill();
  ctx.shadowBlur = 0;
  // taillights
  ctx.fillStyle = "#f87171";
  ctx.fillRect(-w / 2 + 4, h / 2 - 6, 10, 4);
  ctx.fillRect(w / 2 - 14, h / 2 - 6, 10, 4);
  if (isPlayer) {
    // spoiler + racing stripe
    ctx.fillStyle = "#111827";
    ctx.fillRect(-w / 2 - 3, h / 2 - 12, w + 6, 6);
    ctx.fillStyle = "rgba(255,255,255,0.85)";
    ctx.fillRect(-4, -h / 2 + 2, 8, h - 4);
  }
  ctx.restore();
}

function draw() {
  ctx.save();
  if (shake > 0) ctx.translate((Math.random() - 0.5) * shake, (Math.random() - 0.5) * shake);
  // surroundings: night gradient + side glow + drifting light dots
  const bg = ctx.createLinearGradient(0, 0, 0, H);
  bg.addColorStop(0, "#0a0618");
  bg.addColorStop(1, "#05030d");
  ctx.fillStyle = bg;
  ctx.fillRect(-20, -20, W + 40, H + 40);
  ctx.fillStyle = "rgba(34,211,238,0.5)";
  for (let y = -60; y < H + 60; y += 90) {
    const yy = ((y + roadOff * 0.9) % (H + 90)) - 45;
    ctx.fillRect(10, yy, 5, 22);
    ctx.fillStyle = "rgba(232,121,249,0.5)";
    ctx.fillRect(W - 15, yy + 45, 5, 22);
    ctx.fillStyle = "rgba(34,211,238,0.5)";
  }
  // road
  const road = ctx.createLinearGradient(ROAD_X, 0, ROAD_X + ROAD_W, 0);
  road.addColorStop(0, "#14101f");
  road.addColorStop(0.5, "#1d1830");
  road.addColorStop(1, "#14101f");
  ctx.fillStyle = road;
  ctx.fillRect(ROAD_X, 0, ROAD_W, H);
  // edge glow strips
  ctx.shadowBlur = 14;
  ctx.shadowColor = "#22d3ee";
  ctx.fillStyle = "#0891b2";
  ctx.fillRect(ROAD_X - 4, 0, 4, H);
  ctx.shadowColor = "#e879f9";
  ctx.fillStyle = "#a21caf";
  ctx.fillRect(ROAD_X + ROAD_W, 0, 4, H);
  ctx.shadowBlur = 0;
  // lane dashes
  ctx.fillStyle = "rgba(226,232,240,0.75)";
  for (let lane = 1; lane < 3; lane++) {
    const x = ROAD_X + lane * LANE_W;
    for (let y = -70; y < H + 70; y += 70) {
      const yy = y + (roadOff % 70);
      ctx.fillRect(x - 3, yy, 6, 38);
    }
  }

  for (const c of traffic) drawCar(c.x, c.y, c.w, c.h, c.color, false, false);
  if (state === "playing" || state === "paused") {
    drawCar(player.x, player.y, player.w, player.h, "#22d3ee", true, invuln > 0);
  }

  for (const p of particles) {
    ctx.globalAlpha = 1 - p.life / p.max;
    ctx.fillStyle = p.color;
    ctx.fillRect(p.x - p.size / 2, p.y - p.size / 2, p.size, p.size);
  }
  ctx.globalAlpha = 1;

  ctx.font = "bold 15px Consolas, monospace";
  ctx.textAlign = "center";
  for (const f of floaters) {
    ctx.globalAlpha = 1 - f.t / f.life;
    ctx.fillStyle = "#fde68a";
    ctx.fillText(f.text, f.x, f.y);
  }
  ctx.globalAlpha = 1;
  ctx.restore();
}

let lastTs = 0;
function loop(ts) {
  const dt = Math.min(0.033, lastTs ? (ts - lastTs) / 1000 : 0.016);
  lastTs = ts;
  if (state !== "paused") update(dt);
  draw();
  updateHud();
  requestAnimationFrame(loop);
}
updateHud();
showOverlay("NEON RUSH", "Late-night highway. Weave through traffic — near misses pay double.", "START ENGINE");
requestAnimationFrame(loop);"##;

/// A complete, playable game when the user asks to write one: real HTML/CSS/JS files
/// under ~/Games, opened in the browser ready to play — no installs, no editor typing.
const PLATFORMER_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>NEON JUMP — a platform adventure</title>
  <link rel="stylesheet" href="style.css">
</head>
<body>
  <main class="wrap">
    <h1>NEON <span>JUMP</span></h1>
    <div class="hud">
      <div>Score <strong id="hudScore">0</strong></div>
      <div>Coins <strong id="hudCoins">0</strong></div>
      <div>Lives <strong id="hudLives">3</strong></div>
      <div>Level <strong id="hudLevel">1</strong></div>
      <div>Best <strong id="hudBest">0</strong></div>
    </div>
    <div class="stage">
      <canvas id="game" width="960" height="540"></canvas>
      <div id="overlay" class="overlay">
        <h2 id="overlayTitle">NEON JUMP</h2>
        <p id="overlayText">Run and jump across 3 neon levels. Grab coins, stomp the walkers, dodge the spikes, and reach the flag!</p>
        <button id="startBtn">Start jumping</button>
      </div>
    </div>
    <p class="help">
      <kbd>&larr;</kbd><kbd>&rarr;</kbd> or <kbd>A</kbd><kbd>D</kbd> move &middot;
      <kbd>Space</kbd> / <kbd>&uarr;</kbd> / <kbd>W</kbd> jump &middot;
      <kbd>P</kbd> pause &middot; <kbd>M</kbd> mute
    </p>
  </main>
  <script src="jump.js"></script>
</body>
</html>"##;

const PLATFORMER_CSS: &str = r##"* { box-sizing: border-box; }
body {
  margin: 0;
  min-height: 100vh;
  display: grid;
  place-items: center;
  background: radial-gradient(1200px 600px at 50% -10%, #12233f 0%, #05070d 60%);
  color: #e8f4ff;
  font-family: "Segoe UI", system-ui, Arial, sans-serif;
  padding: 16px;
}
.wrap { width: min(1000px, 96vw); }
h1 { text-align: center; letter-spacing: .35em; margin: 6px 0 12px; font-size: clamp(26px, 4vw, 40px); }
h1 span { color: #37e0ff; text-shadow: 0 0 18px #37e0ff; }
.hud {
  display: flex; justify-content: space-between; gap: 8px; flex-wrap: wrap;
  background: rgba(255,255,255,.06); border: 1px solid rgba(120,200,255,.25);
  border-radius: 12px; padding: 10px 16px; margin-bottom: 10px; font-size: 15px;
}
.hud strong { color: #ffd75e; }
.stage { position: relative; border-radius: 14px; overflow: hidden; box-shadow: 0 24px 60px rgba(0,0,0,.55); }
canvas { display: block; width: 100%; height: auto; background: #070b14; }
.overlay {
  position: absolute; inset: 0; display: flex; flex-direction: column;
  align-items: center; justify-content: center; text-align: center; gap: 10px;
  background: rgba(3, 6, 12, .82); padding: 20px;
}
.overlay h2 { margin: 0; font-size: clamp(30px, 5vw, 52px); letter-spacing: .18em; color: #37e0ff; text-shadow: 0 0 22px #37e0ff; }
.overlay p { max-width: 560px; color: #b9d4ea; margin: 0 0 8px; }
button {
  font: inherit; font-weight: 700; font-size: 17px; cursor: pointer;
  color: #04121c; background: linear-gradient(180deg, #7df0ff, #1fb6dd);
  border: 0; border-radius: 999px; padding: 12px 30px;
  box-shadow: 0 6px 20px rgba(31,182,221,.45);
}
button:hover, button:focus-visible { filter: brightness(1.12); }
.help { text-align: center; color: #8fb3cc; font-size: 14px; }
kbd { background: #16233a; border: 1px solid #33507a; border-bottom-width: 2px; border-radius: 6px; padding: 1px 7px; font-family: inherit; }"##;

const PLATFORMER_JUMP: &str = r##""use strict";
// NEON JUMP — a complete platformer. Move: Arrows/A,D · Jump: Space/Up/W · Pause: P · Mute: M
const canvas = document.getElementById("game");
const ctx = canvas.getContext("2d");
const W = canvas.width, H = canvas.height;
const overlay = document.getElementById("overlay");
const overlayTitle = document.getElementById("overlayTitle");
const overlayText = document.getElementById("overlayText");
const startBtn = document.getElementById("startBtn");
const hudScore = document.getElementById("hudScore");
const hudCoins = document.getElementById("hudCoins");
const hudLives = document.getElementById("hudLives");
const hudLevel = document.getElementById("hudLevel");
const hudBest = document.getElementById("hudBest");
const BEST_KEY = "neonJumpBest";

const GRAV = 0.55, MOVE = 4.4, JUMP_V = -12.6;

// Level format: world width 2400. Platforms are solid rects; coins float; spikes sit on
// platforms; walkers patrol between x1..x2; the flag ends the level.
const LEVELS = [
  {
    platforms: [
      [0, 500, 520, 40], [620, 500, 420, 40], [1160, 500, 520, 40], [1780, 500, 620, 40],
      [430, 400, 140, 18], [820, 380, 140, 18], [1330, 390, 140, 18], [1900, 390, 150, 18],
      [2080, 300, 140, 18],
    ],
    coins: [[470, 360], [880, 340], [1400, 350], [1960, 350], [2140, 260], [300, 460], [1250, 460], [1850, 460]],
    spikes: [[760, 500, 60], [1500, 500, 60]],
    walkers: [[700, 500, 640, 1000], [1700, 500, 1650, 2050]],
    flagX: 2300,
  },
  {
    platforms: [
      [0, 500, 380, 40], [500, 500, 340, 40], [960, 500, 380, 40], [1460, 500, 340, 40], [1920, 500, 480, 40],
      [330, 410, 130, 18], [700, 350, 130, 18], [1120, 400, 130, 18], [1520, 340, 140, 18], [1760, 410, 130, 18],
      [2050, 320, 140, 18],
    ],
    coins: [[380, 370], [750, 310], [1170, 360], [1590, 300], [2110, 280], [200, 460], [1020, 460], [1980, 460]],
    spikes: [[600, 500, 70], [1250, 500, 70], [1700, 500, 60]],
    walkers: [[520, 500, 520, 800], [1480, 500, 1480, 1780], [1950, 500, 1950, 2300]],
    flagX: 2320,
  },
  {
    platforms: [
      [0, 500, 340, 40], [460, 500, 300, 40], [880, 500, 320, 40], [1320, 500, 300, 40], [1740, 500, 660, 40],
      [300, 400, 120, 18], [620, 330, 120, 18], [980, 390, 120, 18], [1460, 320, 130, 18], [1820, 400, 130, 18],
      [2050, 310, 140, 18],
    ],
    coins: [[350, 360], [670, 290], [1030, 350], [1520, 280], [2110, 270], [150, 460], [940, 460], [1850, 460]],
    spikes: [[560, 500, 80], [1080, 500, 80], [1560, 500, 70], [1950, 500, 80]],
    walkers: [[480, 500, 480, 720], [1340, 500, 1340, 1600], [1760, 500, 1760, 2150]],
    flagX: 2330,
  },
];

let state = "menu"; // menu | play | pause | over | win
let levelIndex = 0, score = 0, coinsGot = 0, lives = 3;
let best = Number(localStorage.getItem(BEST_KEY) || 0);
let platforms = [], coins = [], spikes = [], walkers = [], flagX = 0;
let particles = [], shake = 0, time = 0;
const player = { x: 40, y: 440, w: 34, h: 44, vx: 0, vy: 0, grounded: false, face: 1 };
const keys = {};

// ---------- sound ----------
let audioCtx = null, muted = false;
function beep(freq, dur, type, vol) {
  if (muted) return;
  try {
    if (!audioCtx) audioCtx = new (window.AudioContext || window.webkitAudioContext)();
    if (audioCtx.state === "suspended") audioCtx.resume();
    const o = audioCtx.createOscillator(), g = audioCtx.createGain();
    o.type = type || "square"; o.frequency.value = freq;
    g.gain.setValueAtTime(vol || 0.06, audioCtx.currentTime);
    g.gain.exponentialRampToValueAtTime(0.0001, audioCtx.currentTime + dur);
    o.connect(g); g.connect(audioCtx.destination);
    o.start(); o.stop(audioCtx.currentTime + dur + 0.02);
  } catch (e) { /* no audio available */ }
}
const sfx = {
  jump() { beep(300, 0.12, "square", 0.05); },
  coin() { beep(880, 0.07, "sine", 0.07); setTimeout(() => beep(1320, 0.1, "sine", 0.06), 60); },
  stomp() { beep(180, 0.12, "triangle", 0.09); },
  hurt() { beep(140, 0.25, "sawtooth", 0.08); },
  win() { [523, 659, 784, 1046].forEach((f, i) => setTimeout(() => beep(f, 0.16, "square", 0.06), i * 90)); },
};

// ---------- level setup ----------
function loadLevel(i) {
  const L = LEVELS[i];
  platforms = L.platforms.map(p => ({ x: p[0], y: p[1], w: p[2], h: p[3] }));
  coins = L.coins.map(c => ({ x: c[0], y: c[1], taken: false }));
  spikes = L.spikes.map(s => ({ x: s[0], y: s[1], w: s[2] }));
  // walker rows are [startX, groundY, minX, maxX]
  walkers = L.walkers.map(w => ({ x: w[0], groundY: w[1], min: w[2], max: w[3], dir: 1, alive: true }));
  flagX = L.flagX;
  player.x = 40; player.y = 440; player.vx = 0; player.vy = 0;
  particles = [];
  updateHud();
}

function updateHud() {
  hudScore.textContent = String(score);
  hudCoins.textContent = String(coinsGot);
  hudLives.textContent = String(Math.max(0, lives));
  hudLevel.textContent = String(levelIndex + 1);
  hudBest.textContent = String(best);
}

function saveBest() {
  if (score > best) { best = score; localStorage.setItem(BEST_KEY, String(best)); }
}

function burst(x, y, color, n) {
  for (let i = 0; i < (n || 14); i++) {
    particles.push({
      x: x, y: y,
      vx: (Math.random() - 0.5) * 6, vy: (Math.random() - 0.7) * 6,
      life: 1, color: color, r: 2 + Math.random() * 3,
    });
  }
}

function die() {
  lives--; sfx.hurt(); shake = 10;
  burst(player.x + player.w / 2, player.y + player.h / 2, "#ff5470", 22);
  updateHud();
  if (lives <= 0) {
    state = "over"; saveBest(); updateHud();
    showOverlay("GAME OVER", "You scored " + score + " and grabbed " + coinsGot + " coins. The neon platforms are still waiting — jump back in!");
    startBtn.textContent = "Try again";
  } else {
    player.x = 40; player.y = 440; player.vx = 0; player.vy = 0;
  }
}

function overlap(a, b) {
  return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
}

function stepPlayer(dt) {
  const left = keys["ArrowLeft"] || keys["a"] || keys["A"];
  const right = keys["ArrowRight"] || keys["d"] || keys["D"];
  player.vx = (right ? MOVE : 0) - (left ? MOVE : 0);
  if (player.vx < 0) player.face = -1;
  if (player.vx > 0) player.face = 1;

  player.vy += GRAV * dt;
  if (player.vy > 16) player.vy = 16;

  // horizontal move, then resolve pushes out of platforms
  player.x += player.vx * dt;
  if (player.x < 0) player.x = 0;
  if (player.x > 2360) player.x = 2360;
  for (const p of platforms) {
    if (overlap(player, p)) {
      if (player.vx > 0) player.x = p.x - player.w;
      else if (player.vx < 0) player.x = p.x + p.w;
    }
  }

  // vertical move, then land / bonk
  player.y += player.vy * dt;
  player.grounded = false;
  for (const p of platforms) {
    if (overlap(player, p)) {
      if (player.vy >= 0 && player.y + player.h - player.vy * dt <= p.y + 2) {
        player.y = p.y - player.h; player.vy = 0; player.grounded = true;
      } else if (player.vy < 0) {
        player.y = p.y + p.h; player.vy = 0;
      }
    }
  }
  if (player.y > H + 80) { die(); return; }

  // coins
  for (const c of coins) {
    if (c.taken) continue;
    const cx = player.x + player.w / 2, cy = player.y + player.h / 2;
    if (Math.hypot(cx - c.x, cy - c.y) < 34) {
      c.taken = true; coinsGot++; score += 50; sfx.coin();
      burst(c.x, c.y, "#ffd75e", 10); updateHud();
    }
  }

  // spikes (hurt box slightly smaller than the drawing, forgiving)
  for (const s of spikes) {
    const box = { x: s.x + 6, y: s.y + 22, w: s.w - 12, h: 18 };
    if (overlap(player, box)) { die(); return; }
  }

  // walkers: stomp wins, side contact hurts
  for (const wk of walkers) {
    if (!wk.alive) continue;
    const box = { x: wk.x, y: wk.groundY - 30, w: 36, h: 30 };
    if (overlap(player, box)) {
      const falling = player.vy > 1;
      const feetNearTop = player.y + player.h - box.y < 22;
      if (falling && feetNearTop) {
        wk.alive = false; score += 100; player.vy = -8.5; sfx.stomp();
        burst(wk.x + 18, wk.groundY - 15, "#ff9f43", 16); updateHud();
      } else { die(); return; }
    }
  }

  // flag: level complete
  if (player.x + player.w >= flagX) {
    score += 250; sfx.win(); saveBest();
    burst(flagX, 440, "#37e0ff", 30);
    if (levelIndex + 1 < LEVELS.length) {
      levelIndex++; lives = Math.min(5, lives + 1);
      loadLevel(levelIndex); updateHud();
    } else {
      state = "win"; saveBest(); updateHud();
      showOverlay("YOU WIN!", "All 3 levels cleared! Final score " + score + " with " + coinsGot + " coins. Best: " + best + ". Think you can beat it?");
      startBtn.textContent = "Play again";
    }
  }
}

function stepWalkers(dt) {
  for (const wk of walkers) {
    if (!wk.alive) continue;
    wk.x += wk.dir * 1.6 * dt;
    if (wk.x < wk.min) { wk.x = wk.min; wk.dir = 1; }
    if (wk.x > wk.max) { wk.x = wk.max; wk.dir = -1; }
  }
}

// ---------- drawing ----------
function drawPlayer(camX) {
  const x = player.x - camX, y = player.y;
  ctx.fillStyle = "#37e0ff";
  ctx.shadowColor = "#37e0ff"; ctx.shadowBlur = 14;
  ctx.fillRect(x, y, player.w, player.h);
  ctx.shadowBlur = 0;
  ctx.fillStyle = "#04121c";
  const eyeX = player.face > 0 ? x + 22 : x + 6;
  ctx.fillRect(eyeX, y + 14, 6, 8);
  // little legs, animated while running on the ground
  ctx.fillStyle = "#1fb6dd";
  const legSwing = player.grounded && Math.abs(player.vx) > 0 ? Math.sin(time * 0.35) * 6 : 0;
  ctx.fillRect(x + 5 + legSwing, y + player.h, 8, 8);
  ctx.fillRect(x + 21 - legSwing, y + player.h, 8, 8);
}

function drawWorld(camX) {
  // sky gradient + parallax dots
  const sky = ctx.createLinearGradient(0, 0, 0, H);
  sky.addColorStop(0, "#0a1428"); sky.addColorStop(1, "#070b14");
  ctx.fillStyle = sky; ctx.fillRect(0, 0, W, H);
  ctx.fillStyle = "rgba(140,200,255,.35)";
  for (let i = 0; i < 40; i++) {
    const sx = ((i * 173 + 60) - camX * 0.3) % (W + 40);
    ctx.fillRect(sx < 0 ? sx + W + 40 : sx, 24 + (i * 47) % 180, 3, 3);
  }

  // platforms
  for (const p of platforms) {
    const x = p.x - camX;
    if (x + p.w < 0 || x > W) continue;
    ctx.fillStyle = "#12233f"; ctx.fillRect(x, p.y, p.w, p.h);
    ctx.fillStyle = "#37e0ff"; ctx.fillRect(x, p.y, p.w, 4);
    ctx.fillStyle = "rgba(55,224,255,.25)";
    for (let gx = 12; gx < p.w; gx += 44) ctx.fillRect(x + gx, p.y + 12, 20, 4);
  }

  // coins
  for (const c of coins) {
    if (c.taken) continue;
    const x = c.x - camX, bob = Math.sin(time * 0.08 + c.x) * 4;
    ctx.strokeStyle = "#ffd75e"; ctx.lineWidth = 3;
    ctx.shadowColor = "#ffd75e"; ctx.shadowBlur = 8;
    ctx.beginPath(); ctx.arc(x, c.y + bob, 10, 0, Math.PI * 2); ctx.stroke();
    ctx.shadowBlur = 0;
    ctx.fillStyle = "#ffd75e"; ctx.font = "bold 11px sans-serif"; ctx.textAlign = "center";
    ctx.fillText("$", x, c.y + bob + 4);
  }

  // spikes
  for (const s of spikes) {
    const x = s.x - camX;
    ctx.fillStyle = "#ff5470";
    const n = Math.max(2, Math.floor(s.w / 18));
    for (let i = 0; i < n; i++) {
      const bx = x + (s.w / n) * i;
      ctx.beginPath();
      ctx.moveTo(bx, s.y + 40); ctx.lineTo(bx + s.w / n / 2, s.y + 18); ctx.lineTo(bx + s.w / n, s.y + 40);
      ctx.closePath(); ctx.fill();
    }
  }

  // walkers
  for (const wk of walkers) {
    if (!wk.alive) continue;
    const x = wk.x - camX, y = wk.groundY - 30;
    ctx.fillStyle = "#ff9f43";
    ctx.shadowColor = "#ff9f43"; ctx.shadowBlur = 10;
    ctx.fillRect(x, y, 36, 30);
    ctx.shadowBlur = 0;
    ctx.fillStyle = "#160b00";
    ctx.fillRect(x + 7, y + 10, 6, 8); ctx.fillRect(x + 23, y + 10, 6, 8);
    ctx.fillStyle = "#c26a1b";
    ctx.fillRect(x + 3, y + 30, 10, 6); ctx.fillRect(x + 23, y + 30, 10, 6);
  }

  // flag
  const fx = flagX - camX;
  ctx.fillStyle = "#cfe8ff"; ctx.fillRect(fx, 380, 5, 120);
  ctx.fillStyle = "#2ee6a8";
  ctx.shadowColor = "#2ee6a8"; ctx.shadowBlur = 10;
  ctx.beginPath(); ctx.moveTo(fx + 5, 384); ctx.lineTo(fx + 42, 398); ctx.lineTo(fx + 5, 414); ctx.closePath(); ctx.fill();
  ctx.shadowBlur = 0;

  // particles
  for (const pt of particles) {
    ctx.globalAlpha = Math.max(0, pt.life);
    ctx.fillStyle = pt.color;
    ctx.beginPath(); ctx.arc(pt.x - camX, pt.y, pt.r, 0, Math.PI * 2); ctx.fill();
  }
  ctx.globalAlpha = 1;
}

// ---------- flow ----------
function showOverlay(title, text) {
  overlayTitle.textContent = title;
  overlayText.textContent = text;
  overlay.style.display = "flex";
}
function hideOverlay() { overlay.style.display = "none"; }

function startGame() {
  levelIndex = 0; score = 0; coinsGot = 0; lives = 3;
  loadLevel(0); updateHud();
  state = "play"; hideOverlay(); sfx.win();
}

function togglePause() {
  if (state === "play") {
    state = "pause";
    showOverlay("PAUSED", "Take a breath. Press P or the button to keep jumping.");
    startBtn.textContent = "Keep jumping";
  } else if (state === "pause") {
    state = "play"; hideOverlay();
  }
}

startBtn.addEventListener("click", function () {
  if (state === "pause") togglePause();
  else startGame();
});

window.addEventListener("keydown", function (e) {
  const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  if (["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", " "].includes(e.key)) e.preventDefault();
  keys[e.key] = true; keys[k] = true;
  if ((e.key === " " || e.key === "ArrowUp" || k === "w") && state === "play" && player.grounded) {
    player.vy = JUMP_V; player.grounded = false; sfx.jump();
  }
  if (k === "p") togglePause();
  if (k === "m") muted = !muted;
  if (e.key === "Enter" && state !== "play" && state !== "pause") startGame();
});
window.addEventListener("keyup", function (e) {
  const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  keys[e.key] = false; keys[k] = false;
  // variable jump height: releasing jump while rising softens the leap
  if ((e.key === " " || e.key === "ArrowUp" || k === "w") && player.vy < -5) player.vy = -5;
});

let lastTs = 0;
function frame(ts) {
  requestAnimationFrame(frame);
  if (!lastTs) lastTs = ts;
  let dt = (ts - lastTs) / 16.666;
  lastTs = ts;
  if (dt > 3) dt = 3; if (dt < 0.2) dt = 0.2;
  time += dt;
  if (state === "play") {
    stepPlayer(dt);
    stepWalkers(dt);
  }
  for (const pt of particles) {
    pt.x += pt.vx * dt; pt.y += pt.vy * dt; pt.vy += 0.18 * dt; pt.life -= 0.02 * dt;
  }
  particles = particles.filter(p => p.life > 0);
  if (shake > 0) shake -= dt;
  const camX = Math.max(0, Math.min(2400 - W, player.x + player.w / 2 - W / 2));
  ctx.save();
  if (shake > 0) ctx.translate((Math.random() - 0.5) * shake, (Math.random() - 0.5) * shake);
  drawWorld(camX);
  if (state !== "menu") drawPlayer(camX);
  ctx.restore();
}

loadLevel(0);
updateHud();
requestAnimationFrame(frame);"##;

fn game(low: &str) -> Option<String> {
    if word_in(low, "fix") || word_in(low, "debug") {
        return None;
    }
    if !word_in(low, "game") && !word_in(low, "games") {
        return None;
    }
    // "open the game" is launching something, not asking to write one.
    if !has(low, &["write", "create", "make", "build", "generate", "develop", "code", "coding", "program"]) {
        return None;
    }
    let (folder, files, done): (&str, [(&str, &str); 3], &str) = if word_in(low, "platformer") || word_in(low, "platform") || has(low, &["jump game"]) {
        (
            "~/Games/Neon Jump",
            [("index.html", PLATFORMER_HTML), ("style.css", PLATFORMER_CSS), ("jump.js", PLATFORMER_JUMP)],
            "Done — I wrote you a complete game, NEON JUMP: a platform adventure across 3 levels with gravity, coins, spikes, walkers you can stomp and a flag at the end of each level. It is saved in Games\\Neon Jump and open in your browser now. Arrows or A/D to move, Space or Up to jump (hold for higher), P to pause, M to mute.",
        )
    } else if word_in(low, "snake") {
        (
            "~/Games/Snake",
            [("index.html", SNAKE_HTML), ("style.css", SNAKE_CSS), ("snake.js", SNAKE_SNAKE)],
            "Done — I wrote you a complete game, NEON SNAKE: eat the glowing fruit, grow longer, and try not to bite yourself. It is saved in Games\\Snake and open in your browser now. Arrows or WASD to steer, Space to pause.",
        )
    } else if word_in(low, "race") || word_in(low, "racing") || word_in(low, "drive") || word_in(low, "car") {
        (
            "~/Games/Neon Rush",
            [("index.html", RACER_HTML), ("style.css", RACER_CSS), ("race.js", RACER_RACE)],
            "Done — I wrote you a complete game, NEON RUSH: a late-night highway racer where near misses pay double. It is saved in Games\\Neon Rush and open in your browser now. Left and Right to steer, Up to boost, Down to brake, P to pause, M to mute.",
        )
    } else {
        (
            "~/Games/Neon Strike",
            [("index.html", SHOOTER_HTML), ("style.css", SHOOTER_CSS), ("game.js", SHOOTER_GAME)],
            "Done — I wrote you a complete game, NEON STRIKE: endless waves, a boss every fifth level, power-ups and sound. It is saved in Games\\Neon Strike and open in your browser now. Arrows or WASD to move, Space to shoot, P to pause, M to mute.",
        )
    };
    let mut out = String::new();
    for (name, body) in files {
        out.push_str(&format!("projectwrite \"{folder}/{name}\" <<<\n{}\n>>>\n", body.trim_matches('\n')));
    }
    out.push_str(&format!("projectopen \"{folder}/index.html\"\ndone {done}\n"));
    Some(out)
}

const SITE_HTML: &str = r##"<!DOCTYPE html>
<html lang="en" data-theme="light">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>[Your Name] — [Your Profession]</title>
  <meta name="description" content="[One sentence about what you do, who you help, and what you are known for.]">
  <link rel="stylesheet" href="style.css">
</head>
<body>
  <header class="site-header">
    <nav class="nav container" aria-label="Main">
      <a class="brand" href="#home">[Your Name]</a>
      <button id="menuBtn" class="menu-btn" aria-label="Open menu" aria-expanded="false">&#9776;</button>
      <ul id="navLinks" class="nav-links">
        <li><a class="nav-link" href="#home">Home</a></li>
        <li><a class="nav-link" href="#about">About</a></li>
        <li><a class="nav-link" href="#work">Work</a></li>
        <li><a class="nav-link" href="#contact">Contact</a></li>
      </ul>
      <button id="themeToggle" class="theme-toggle" aria-label="Switch colour theme">Dark</button>
    </nav>
  </header>

  <main>
    <section id="home" class="hero reveal">
      <div class="container">
        <p class="eyebrow">[Your profession or business, in a few words]</p>
        <h1>I help [who you help] to [the result you get them].</h1>
        <p class="lede">[Two or three sentences about your work: what you make or do, your strongest skill, and one proof point — a number, a customer, or a result.]</p>
        <div class="hero-actions">
          <a class="btn primary" href="#work">See my work</a>
          <a class="btn" href="#contact">Get in touch</a>
        </div>
        <ul class="stats">
          <li><strong>[4]+</strong><span>years of experience</span></li>
          <li><strong>[30]+</strong><span>projects finished</span></li>
          <li><strong>[98]% </strong><span>happy customers</span></li>
        </ul>
      </div>
    </section>

    <section id="about" class="section reveal">
      <div class="container two-col">
        <div>
          <h2>About me</h2>
          <p>[Your story in one short paragraph: where you started, what you do now, and why you do it.]</p>
          <p>[A second paragraph: how you work, what customers can expect, and what sets you apart.]</p>
        </div>
        <ul class="skills">
          <li>[Skill one]</li>
          <li>[Skill two]</li>
          <li>[Skill three]</li>
          <li>[Skill four]</li>
          <li>[Skill five]</li>
          <li>[Skill six]</li>
        </ul>
      </div>
    </section>

    <section id="work" class="section reveal">
      <div class="container">
        <h2>My work</h2>
        <p class="section-intro">Filter by type — every project below opens its details.</p>
        <div class="filters" role="group" aria-label="Filter projects">
          <button class="filter-btn active" data-filter="all">All</button>
          <button class="filter-btn" data-filter="web">Websites</button>
          <button class="filter-btn" data-filter="design">Design</button>
          <button class="filter-btn" data-filter="app">Apps</button>
        </div>
        <div class="cards">
          <article class="card work-card" data-category="web">
            <h3>[Project one name]</h3>
            <p>[What it is, who it was for, and the result it got.]</p>
            <p class="tags">Websites</p>
          </article>
          <article class="card work-card" data-category="design">
            <h3>[Project two name]</h3>
            <p>[What it is, who it was for, and the result it got.]</p>
            <p class="tags">Design</p>
          </article>
          <article class="card work-card" data-category="app">
            <h3>[Project three name]</h3>
            <p>[What it is, who it was for, and the result it got.]</p>
            <p class="tags">Apps</p>
          </article>
          <article class="card work-card" data-category="web">
            <h3>[Project four name]</h3>
            <p>[What it is, who it was for, and the result it got.]</p>
            <p class="tags">Websites</p>
          </article>
          <article class="card work-card" data-category="design">
            <h3>[Project five name]</h3>
            <p>[What it is, who it was for, and the result it got.]</p>
            <p class="tags">Design</p>
          </article>
          <article class="card work-card" data-category="app">
            <h3>[Project six name]</h3>
            <p>[What it is, who it was for, and the result it got.]</p>
            <p class="tags">Apps</p>
          </article>
        </div>
      </div>
    </section>

    <section id="contact" class="section reveal">
      <div class="container two-col">
        <div>
          <h2>Contact</h2>
          <p>[Email address] &middot; [Phone number, optional]</p>
          <p>[City or area you work in, and whether you work remotely.]</p>
          <p>Every message is saved on this device below — reply within [one business day, or your real promise].</p>
        </div>
        <form id="contactForm" novalidate>
          <label for="fieldName">Your name</label>
          <input id="fieldName" name="name" type="text" autocomplete="name" required>
          <label for="fieldEmail">Email</label>
          <input id="fieldEmail" name="email" type="email" autocomplete="email" required>
          <label for="fieldMessage">Message</label>
          <textarea id="fieldMessage" name="message" rows="5" required></textarea>
          <button class="btn primary" type="submit">Send message</button>
          <p id="formNote" class="form-note" role="status"></p>
        </form>
      </div>
    </section>
  </main>

  <footer class="site-footer">
    <div class="container">
      <p>&copy; <span id="year"></span> [Your Name]. Made with plain HTML, CSS and JavaScript.</p>
    </div>
  </footer>

  <button id="toTop" class="to-top" aria-label="Back to top">&#8593;</button>
  <script src="site.js"></script>
</body>
</html>"##;

const SITE_CSS: &str = r##":root {
  --bg: #ffffff;
  --surface: #f4f6fb;
  --ink: #14181f;
  --muted: #5b6572;
  --accent: #2f6fed;
  --accent-ink: #ffffff;
  --border: #dde3ec;
  --radius: 14px;
}

[data-theme="dark"] {
  --bg: #11151c;
  --surface: #1a2029;
  --ink: #eef2f8;
  --muted: #9aa7b8;
  --accent: #6ea3ff;
  --accent-ink: #0b1220;
  --border: #2a3342;
}

* { box-sizing: border-box; }

html { scroll-behavior: smooth; }

body {
  margin: 0;
  font-family: "Segoe UI", system-ui, -apple-system, Arial, sans-serif;
  background: var(--bg);
  color: var(--ink);
  line-height: 1.6;
}

.container { width: min(1080px, 92%); margin: 0 auto; }

/* Header */
.site-header {
  position: sticky;
  top: 0;
  z-index: 10;
  background: var(--bg);
  border-bottom: 1px solid var(--border);
}

.nav { display: flex; align-items: center; gap: 1rem; padding: 0.8rem 0; }

.brand { font-weight: 700; font-size: 1.15rem; color: var(--ink); text-decoration: none; }

.nav-links {
  display: flex;
  gap: 1.25rem;
  list-style: none;
  margin: 0 0 0 auto;
  padding: 0;
}

.nav-links a { color: var(--muted); text-decoration: none; font-weight: 600; }
.nav-links a:hover, .nav-links a:focus { color: var(--accent); }

.menu-btn { display: none; margin-left: auto; }

.theme-toggle, .menu-btn {
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--ink);
  border-radius: 999px;
  padding: 0.35rem 0.9rem;
  font: inherit;
  font-weight: 600;
  cursor: pointer;
}

/* Hero */
.hero { padding: 5rem 0 3.5rem; background: var(--surface); }

.eyebrow {
  color: var(--accent);
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  font-size: 0.85rem;
}

.hero h1 { font-size: clamp(2rem, 5vw, 3.2rem); line-height: 1.15; margin: 0.4rem 0 1rem; max-width: 16ch; }
.lede { font-size: 1.15rem; color: var(--muted); max-width: 58ch; }

.hero-actions { display: flex; gap: 0.75rem; flex-wrap: wrap; margin: 1.5rem 0 2.5rem; }

.btn {
  display: inline-block;
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--ink);
  border-radius: 999px;
  padding: 0.65rem 1.4rem;
  font: inherit;
  font-weight: 700;
  text-decoration: none;
  cursor: pointer;
}

.btn.primary { background: var(--accent); border-color: var(--accent); color: var(--accent-ink); }
.btn:hover, .btn:focus { filter: brightness(1.06); }

.stats { display: flex; gap: 2.5rem; flex-wrap: wrap; list-style: none; margin: 0; padding: 0; }
.stats li { display: flex; flex-direction: column; }
.stats strong { font-size: 1.6rem; }
.stats span { color: var(--muted); font-size: 0.9rem; }

/* Sections */
.section { padding: 4rem 0; }
.section h2 { font-size: 1.9rem; margin-top: 0; }
.section-intro { color: var(--muted); }

.two-col { display: grid; grid-template-columns: 1fr 1fr; gap: 2.5rem; }

.skills { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: 1fr 1fr; gap: 0.6rem; }
.skills li { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 0.8rem 1rem; font-weight: 600; }

/* Work */
.filters { display: flex; gap: 0.5rem; flex-wrap: wrap; margin: 1.25rem 0 1.5rem; }

.filter-btn {
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--muted);
  border-radius: 999px;
  padding: 0.45rem 1.1rem;
  font: inherit;
  font-weight: 700;
  cursor: pointer;
}

.filter-btn.active { background: var(--accent); border-color: var(--accent); color: var(--accent-ink); }

.cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(290px, 1fr)); gap: 1.25rem; }

.card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 1.4rem;
}

.card h3 { margin-top: 0; }
.card p { color: var(--muted); }
.card .tags { color: var(--accent); font-weight: 700; font-size: 0.85rem; text-transform: uppercase; letter-spacing: 0.06em; }
.card.hidden { display: none; }

/* Contact form */
form label { display: block; font-weight: 700; margin: 1rem 0 0.3rem; }
form label:first-child { margin-top: 0; }

form input, form textarea {
  width: 100%;
  font: inherit;
  color: var(--ink);
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 10px;
  padding: 0.65rem 0.8rem;
}

form input:focus, form textarea:focus { outline: 2px solid var(--accent); outline-offset: 1px; }
form button[type="submit"] { margin-top: 1.1rem; }

.form-note { min-height: 1.5em; font-weight: 700; }
.form-note.ok { color: #1d8a4e; }
.form-note.error { color: #c93a3a; }

/* Footer and floating button */
.site-footer { border-top: 1px solid var(--border); padding: 1.5rem 0; color: var(--muted); }

.to-top {
  position: fixed;
  right: 1.2rem;
  bottom: 1.2rem;
  width: 44px;
  height: 44px;
  border-radius: 50%;
  border: 1px solid var(--border);
  background: var(--accent);
  color: var(--accent-ink);
  font-size: 1.2rem;
  cursor: pointer;
  opacity: 0;
  pointer-events: none;
  transition: opacity 0.2s ease;
}

.to-top.show { opacity: 1; pointer-events: auto; }

/* Reveal on scroll */
.reveal { opacity: 0; transform: translateY(18px); transition: opacity 0.5s ease, transform 0.5s ease; }
.reveal.visible { opacity: 1; transform: none; }

@media (prefers-reduced-motion: reduce) {
  html { scroll-behavior: auto; }
  .reveal { opacity: 1; transform: none; transition: none; }
  .to-top { transition: none; }
}

@media (max-width: 760px) {
  .two-col { grid-template-columns: 1fr; }
  .menu-btn { display: block; }
  .nav-links {
    display: none;
    position: absolute;
    top: 100%;
    left: 0;
    right: 0;
    flex-direction: column;
    background: var(--bg);
    border-bottom: 1px solid var(--border);
    padding: 1rem 4%;
  }
  .nav-links.open { display: flex; }
  .nav-links { margin-left: 0; }
}"##;

const SITE_SITE: &str = r##""use strict";

// ---------- Theme (remembered on this device) ----------
const themeToggle = document.getElementById("themeToggle");
const rootEl = document.documentElement;

function applyTheme(theme) {
  rootEl.setAttribute("data-theme", theme);
  themeToggle.textContent = theme === "dark" ? "Light" : "Dark";
}

const savedTheme = localStorage.getItem("siteTheme");
if (savedTheme === "dark" || savedTheme === "light") {
  applyTheme(savedTheme);
} else if (window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches) {
  applyTheme("dark");
} else {
  applyTheme("light");
}

themeToggle.addEventListener("click", function () {
  const next = rootEl.getAttribute("data-theme") === "dark" ? "light" : "dark";
  applyTheme(next);
  localStorage.setItem("siteTheme", next);
});

// ---------- Mobile menu ----------
const menuBtn = document.getElementById("menuBtn");
const navLinks = document.getElementById("navLinks");

menuBtn.addEventListener("click", function () {
  const open = navLinks.classList.toggle("open");
  menuBtn.setAttribute("aria-expanded", open ? "true" : "false");
});

navLinks.querySelectorAll(".nav-link").forEach(function (link) {
  link.addEventListener("click", function () {
    navLinks.classList.remove("open");
    menuBtn.setAttribute("aria-expanded", "false");
  });
});

// ---------- Work filter ----------
const filterBtns = document.querySelectorAll(".filter-btn");
const workCards = document.querySelectorAll(".work-card");

filterBtns.forEach(function (btn) {
  btn.addEventListener("click", function () {
    filterBtns.forEach(function (b) { b.classList.remove("active"); });
    btn.classList.add("active");
    const wanted = btn.getAttribute("data-filter");
    workCards.forEach(function (card) {
      const show = wanted === "all" || card.getAttribute("data-category") === wanted;
      card.classList.toggle("hidden", !show);
    });
  });
});

// ---------- Reveal sections as they scroll into view ----------
const revealObserver = new IntersectionObserver(function (entries) {
  entries.forEach(function (entry) {
    if (entry.isIntersecting) {
      entry.target.classList.add("visible");
      revealObserver.unobserve(entry.target);
    }
  });
}, { threshold: 0.12 });

document.querySelectorAll(".reveal").forEach(function (el) {
  revealObserver.observe(el);
});

// ---------- Back to top ----------
const toTop = document.getElementById("toTop");

window.addEventListener("scroll", function () {
  toTop.classList.toggle("show", window.scrollY > 500);
});

toTop.addEventListener("click", function () {
  window.scrollTo({ top: 0, behavior: "smooth" });
});

// ---------- Contact form (validated locally, saved on this device) ----------
const form = document.getElementById("contactForm");
const formNote = document.getElementById("formNote");

form.addEventListener("submit", function (event) {
  event.preventDefault();
  const name = document.getElementById("fieldName").value.trim();
  const email = document.getElementById("fieldEmail").value.trim();
  const message = document.getElementById("fieldMessage").value.trim();

  formNote.className = "form-note";
  if (!name || !email || !message) {
    formNote.textContent = "Please fill in your name, email and message.";
    formNote.classList.add("error");
    return;
  }
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
    formNote.textContent = "That email address does not look right — please check it.";
    formNote.classList.add("error");
    return;
  }

  const saved = JSON.parse(localStorage.getItem("siteMessages") || "[]");
  saved.push({ name: name, email: email, message: message, when: new Date().toISOString() });
  localStorage.setItem("siteMessages", JSON.stringify(saved));

  form.reset();
  formNote.textContent = "Thank you, " + name + " — your message is saved. [Your Name] will reply soon.";
  formNote.classList.add("ok");
});

// ---------- Footer year ----------
document.getElementById("year").textContent = new Date().getFullYear();"##;

/// A complete website when the user asks for one: real HTML/CSS/JS files under ~/Sites,
/// opened in the browser ready to use. The page has a working dark-mode toggle, mobile
/// menu, filterable work cards and a validated contact form; the bracketed [placeholders]
/// are honestly reported so the user fills in their own name and details.
fn website(low: &str) -> Option<String> {
    if word_in(low, "fix") || word_in(low, "debug") {
        return None;
    }
    let asks_site = word_in(low, "website") || word_in(low, "webpage") || word_in(low, "portfolio") || has(low, &["web page", "landing page"]);
    if !asks_site {
        return None;
    }
    // "open my website" is launching something, not asking to write one.
    if !has(low, &["write", "create", "make", "build", "generate", "develop"]) {
        return None;
    }
    let folder = "~/Sites/My Website";
    let done = "Done — I wrote you a complete website: a personal page with a home section, about, filterable work cards and a working contact form, in a light or dark theme. It is saved in Sites\\My Website and open in your browser now. I left your name and details as [bracketed] blanks — tell me your name and what you do and I can fill them in, or edit index.html yourself.";
    let mut out = String::new();
    for (name, body) in [("index.html", SITE_HTML), ("style.css", SITE_CSS), ("site.js", SITE_SITE)] {
        out.push_str(&format!("projectwrite \"{folder}/{name}\" <<<\n{}\n>>>\n", body.trim_matches('\n')));
    }
    out.push_str(&format!("projectopen \"{folder}/index.html\"\ndone {done}\n"));
    Some(out)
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
    run_script(&low).or_else(|| video(&low)).or_else(|| image(&low)).or_else(|| game(&low)).or_else(|| website(&low)).or_else(|| everyday(&low, text)).or_else(|| project(&low, text)).or_else(|| coding(text, &low))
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
    fn it_writes_complete_games() {
        let strike = reply("write a code for AAA game").unwrap();
        assert!(strike.contains("projectwrite \"~/Games/Neon Strike/game.js\""), "{strike}");
        assert!(strike.contains("projectopen \"~/Games/Neon Strike/index.html\""), "{strike}");
        assert!(strike.contains("requestAnimationFrame"), "{strike}");
        assert!(strike.contains("NEON STRIKE"), "{strike}");
        let snake = reply("write a snake game").unwrap();
        assert!(snake.contains("~/Games/Snake/snake.js"), "{snake}");
        let rush = reply("make a car racing game").unwrap();
        assert!(rush.contains("~/Games/Neon Rush/race.js"), "{rush}");
        // "open the game" must not write our game files (launching is the model's job);
        // fixing a game by guessing stays refused outright.
        assert!(!reply("open the game").unwrap_or_default().contains("Neon Strike"));
        assert_eq!(reply("fix the game"), None);
    }

    #[test]
    fn it_writes_complete_websites() {
        let site = reply("make a website for me").unwrap();
        assert!(site.contains("projectwrite \"~/Sites/My Website/index.html\""), "{site}");
        assert!(site.contains("projectwrite \"~/Sites/My Website/site.js\""), "{site}");
        assert!(site.contains("projectopen \"~/Sites/My Website/index.html\""), "{site}");
        assert!(site.contains("data-filter"), "{site}");
        assert!(site.contains("siteMessages"), "{site}");
        let portfolio = reply("create a portfolio website").unwrap();
        assert!(portfolio.contains("~/Sites/My Website/site.js"), "{portfolio}");
        // Launching or fixing a site must not silently write our template over it.
        assert!(!reply("open my website").unwrap_or_default().contains("~/Sites/My Website"));
        assert_eq!(reply("fix my website"), None);
    }

    #[test]
    fn it_edits_images_does_everyday_jobs_and_writes_platformers() {
        let resized = reply("resize photo.jpg to 800x600").unwrap();
        assert!(resized.contains("scale=800:600") && resized.contains("photo_resized.jpg"), "{resized}");
        let wide = reply("resize photo.jpg to width 800").unwrap();
        assert!(wide.contains("scale=800:-1"), "{wide}");
        let converted = reply("convert photo.png to jpg").unwrap();
        assert!(converted.contains("ffmpeg") && converted.contains("photo.jpg"), "{converted}");
        assert!(reply("rotate photo.jpg 90 degrees").unwrap().contains("transpose=1"));
        assert!(reply("flip photo.jpg horizontally").unwrap().contains("hflip"));
        assert!(reply("make photo.jpg black and white").unwrap().contains("format=gray"));
        assert!(reply("compress photo.jpg").unwrap().contains("photo_compressed.jpg"));
        // No named picture, no guessed edit.
        assert!(!reply("resize this image").unwrap_or_default().contains("scale="));
        let shot = reply("take a screenshot").unwrap();
        assert!(shot.contains("win+shift+s"), "{shot}");
        let note = reply("write a note about buy milk and eggs").unwrap();
        assert!(note.contains("~/Documents/Notes/buy-milk-and-eggs.txt"), "{note}");
        assert!(note.contains("buy milk and eggs"), "{note}");
        let jump = reply("write a platformer game").unwrap();
        assert!(jump.contains("~/Games/Neon Jump/jump.js"), "{jump}");
        assert!(jump.contains("requestAnimationFrame"), "{jump}");
        assert!(reply("write tests for gcd in python").unwrap().contains("def test_gcd"));
        assert!(reply("write tests for binary search in python").unwrap().contains("def test_binary_search"));
        assert!(reply("write tests for merge sort in python").unwrap().contains("def test_merge_sort"));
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
        // A website now goes through the deterministic website skill (real files),
        // not the old editor-typing project path.
        let site = reply("build a website project").unwrap();
        assert!(site.contains("projectwrite \"~/Sites/My Website/style.css\""), "{site}");
        assert!(site.contains("projectwrite \"~/Sites/My Website/site.js\""), "{site}");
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

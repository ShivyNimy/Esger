//! Small ready-made jobs the network does not have to guess at: common beginner coding tasks
//! (write the code, save the file, say how to run it), running a script or the tests, and simple
//! video jobs (trim or convert a named file with ffmpeg when it is installed, otherwise open the
//! video editor). Anything that does not match falls through to the model unchanged.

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
            }
            loop {
                let trimmed = [
                    "please ", "trim ", "cut ", "edit ", "convert ", "create ", "make ", "open ", "run ",
                    "execute ", "start ", "compress ", "resize ", "remove ", "mute ", "the ",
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

/// "run main.py", "run the tests": Terminal commands, confirmed by the usual safety check.
fn run_script(low: &str) -> Option<String> {
    if has(low, &["run", "execute"]) {
        if let Some(file) = file_named(low, &["py"], false) {
            return Some(terminal_script(
                &format!("python \"{file}\""),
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
    None
}

/// Trimming or converting a named video file with ffmpeg, or opening a video editor.
fn video(low: &str) -> Option<String> {
    let input = file_named(low, &["mp4", "mov", "mkv", "avi", "webm", "m4v"], true);
    if let Some(input) = &input {
        let converting = has(low, &["convert", "extract"]);
        let target = if low.contains("mp3") {
            Some("mp3")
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
        Lang::Java => format!("run it with: javac {file} && java {}", file.trim_end_matches(".java")),
        Lang::C => format!("compile and run it from Terminal with: gcc {file} -o program && program"),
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
            } else {
                None
            }
        }
        Lang::Html => {
            let title = quoted(text).unwrap_or_else(|| "My Page".into()).replace('"', "'");
            if low.contains("hello world") {
                Some((
                    "index".into(),
                    code(&format!(
                        "<!DOCTYPE html>\n<html>\n<head><title>{title}</title></head>\n<body>\n  <h1>{message}</h1>\n</body>\n</html>\n"
                    )),
                ))
            } else {
                Some((
                    "index".into(),
                    code(&format!(
                        "<!DOCTYPE html>\n<html>\n<head><title>{title}</title></head>\n<body>\n  <h1>{message}</h1>\n</body>\n</html>\n"
                    )),
                ))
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

fn coding(text: &str, low: &str) -> Option<String> {
    if word_in(low, "fix") || word_in(low, "debug") {
        return None; // fixing unseen code by guessing would be worse than saying so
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
    let (stem, code) = template(lang, low, text)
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
    run_script(&low).or_else(|| video(&low)).or_else(|| coding(text, &low))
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
}

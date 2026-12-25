use esger2::brain::{reply, Turn};
use esger2::commands::shown;
use esger2::data::{Maker, Rng};
use esger2::eyes::{Eyes, Line, Picture, Reader};
use esger2::json::{text, Json};
use esger2::net::Model;
use esger2::screen::Screen;
use esger2::{evaluate, eyes_train, kernel, meaning, meaning_train, train};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const USAGE: &str = "\
Esger-2.5, a small desktop-control model

  esger2 ask \"open notepad and write hello\" [--screen file]   what it understood, and the script it would run
  esger2 serve                                                one JSON request per line in, one JSON reply per line out
  esger2 look                                                 pictures of screens in, the text on them out
  esger2 eyes picture.pgm                                     the text on one picture
  esger2 eval [--test] [-v]                                   score it on the dev requests, or on the held-out ones
  esger2 bench                                                how long a request takes
  esger2 data [count]                                         some made-up training examples
  esger2 train [--steps n] [--batch n] [--rate x] [--seed n] [--threads n] [--from file] [--out file]
  esger2 eyes-train --fonts folder [--steps n] [--out file]   teach the eyes to read, from the fonts in there
  esger2 words-train --wordnet folder --moby file [--out file]  which words go together, from two dictionaries
  esger2 near word                                            the words nearest to one
  esger2 licences                                             of what was used to make it

--weights file uses other weights than the ones built in.";

/// The value after an option, such as --steps 100.
fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn number<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> Result<T, String> {
    option(args, name).map_or(Ok(default), |v| v.parse().map_err(|_| format!("{name} needs a number, not {v:?}")))
}

fn load(args: &[String]) -> Result<Model, String> {
    match option(args, "--weights") {
        Some(path) => Model::from_bytes(&std::fs::read(path).map_err(|e| format!("{path}: {e}"))?),
        None => Ok(Model::built_in()),
    }
}

/// The repository, where the tests are.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().into()
}

/// A grey picture in the simplest format there is: "P5", width, height and 255 as text, then the pixels.
fn pgm(data: &[u8]) -> Result<Picture, String> {
    let (mut at, mut parts) = (0, Vec::new());
    while parts.len() < 4 {
        let end = data[at..].iter().position(u8::is_ascii_whitespace).ok_or("not a .pgm picture")? + at;
        parts.push(String::from_utf8_lossy(&data[at..end]).into_owned());
        at = end + 1;
    }
    let size = |i: usize| parts[i].parse::<usize>().map_err(|_| "not a .pgm picture");
    let (w, h) = (size(1)?, size(2)?);
    let px = data.get(at..at + w * h).filter(|_| parts[0] == "P5").ok_or("not a grey .pgm picture")?;
    Ok(Picture { w, h, px: px.into() })
}

/// One picture after another in, each as for `pgm`; the lines of text on it out, as JSON.
fn look() -> std::io::Result<()> {
    let (mut input, mut out, eyes) = (std::io::stdin().lock(), std::io::stdout().lock(), Eyes::built_in());
    let mut head = String::new();
    while input.read_line(&mut head)? > 0 {
        let bad = || std::io::Error::other("a picture starts with: P5 width height 255");
        let mut parts = head.split_whitespace().skip(1).map(|n| n.parse::<usize>().ok());
        let (w, h) = (parts.next().flatten().ok_or_else(bad)?, parts.next().flatten().ok_or_else(bad)?);
        let mut px = vec![0; w * h];
        input.read_exact(&mut px)?;
        let (lines, icons) = eyes.read_all(&Picture { w, h, px });
        let row = |l: &Line, kind: f64| {
            let p = [l.place.left, l.place.top, l.place.right, l.place.bottom].map(|n| Json::Number(n as f64));
            Json::List([text(l.text.clone())].into_iter().chain(p).chain([Json::Number(kind)]).collect())
        };
        let rows = lines.iter().map(|l| row(l, 0.0)).chain(icons.iter().map(|l| row(l, 1.0)));
        writeln!(out, "{}", Json::List(rows.collect()))?;
        out.flush()?;
        head.clear();
    }
    Ok(())
}

fn serve(model: &Model) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().split(b'\n') {
        let line = line?;
        let line = String::from_utf8_lossy(&line);
        if line.trim().is_empty() {
            continue;
        }
        let answer = match Json::parse(&line) {
            Some(j) => ("reply", reply(model, &Turn::from_json(&j))),
            None => ("error", "that line isn't JSON".into()),
        };
        writeln!(out, "{}", Json::Object(vec![(answer.0.into(), text(answer.1))]))?;
        out.flush()?;
    }
    Ok(())
}

fn bench(model: &Model, args: &[String]) {
    let screen: String = std::iter::once("Active window: \"Busy\" (busy.exe)\nControls:\n".to_string())
        .chain((0..100).map(|i| format!("{i} button \"Item {i} settings\" {},{}\n", 40 + 90 * (i % 10), 40 + 30 * (i / 10))))
        .collect();
    let long = format!("open notepad and type {}then save it as notes.txt", "the quick brown fox jumps over the lazy dog ".repeat(4));
    println!("{:?} instructions, one core; request in, script out", kernel::level());
    for (name, asked, screen) in [
        ("short", "volume up", ""),
        ("typical", "open notepad and write buy milk", ""),
        ("long", long.as_str(), ""),
        ("100 controls", "click item 57 settings", screen.as_str()),
    ] {
        let turn = Turn { asked: asked.into(), screen: screen.into(), ..Default::default() };
        let rounds = number(args, "--rounds", 3000).unwrap_or(3000);
        let mut times: Vec<f64> = (0..rounds).map(|_| {
            let start = Instant::now();
            std::hint::black_box(reply(model, &turn));
            start.elapsed().as_secs_f64() * 1e6
        }).collect();
        times.sort_by(f64::total_cmp);
        println!("{name:>13}: {:>5.0} µs median, {:>5.0} µs at the 95th percentile", times[times.len() / 2], times[times.len() * 95 / 100]);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    match args.first().map(String::as_str) {
        Some("ask") => {
            let asked = args.get(1).ok_or("say what to ask, in quotes")?.clone();
            let screen = option(args, "--screen").map_or(Ok(String::new()), std::fs::read_to_string).map_err(io)?;
            let model = load(args)?;
            let start = Instant::now();
            let u = model.understand(&asked, "none", &Screen::read(&screen));
            let took = start.elapsed().as_secs_f64() * 1e6;
            println!("# {} ({:.0}% sure, {took:.0} µs)", shown(&u.commands), 100.0 * u.sure);
            print!("{}", reply(&model, &Turn { asked, screen, ..Default::default() }));
        }
        Some("serve") => serve(&load(args)?).map_err(io)?,
        Some("eval") => {
            let model = load(args)?;
            // The test sets are only shown when asked for, so that nobody tunes on them by accident.
            let all = args.iter().any(|a| a == "--test");
            for (name, screens) in evaluate::TESTS.into_iter().filter(|t| t.0.contains("dev") != all) {
                let path = root().join(name);
                let s = if screens { evaluate::screens(&model, &path) } else { evaluate::requests(&model, &path) };
                let s = s.map_err(|e| format!("{name}: {e}"))?;
                println!("{name}: {}/{} exactly right ({:.1}%)", s.right, s.total, 100.0 * s.right as f32 / s.total as f32);
                if args.iter().any(|a| a == "-v") {
                    s.misses.iter().for_each(|m| println!("  {m}"));
                }
            }
        }
        Some("bench") => bench(&load(args)?, args),
        Some("data") => {
            let (maker, mut r) = (Maker::new(), Rng(1));
            let count = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(40);
            (0..count).for_each(|_| println!("{}", maker.example(&mut r)));
        }
        Some("train") => {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            let o = train::Options {
                steps: number(args, "--steps", 30_000)?.max(1),
                batch: number(args, "--batch", 64)?.max(1),
                rate: number(args, "--rate", 1.5e-3)?,
                seed: number(args, "--seed", 7)?,
                threads: number(args, "--threads", cores)?.max(1),
                from: option(args, "--from").map(std::fs::read).transpose().map_err(io)?,
            };
            let out = option(args, "--out").map_or_else(|| root().join("esger2/esger-2.5.bin"), PathBuf::from);
            train::train(&o, &out, &root()).map_err(io)?;
        }
        Some("look") => look().map_err(io)?,
        Some("eyes") => {
            // What the picture says, line by line
            let picture = pgm(&std::fs::read(args.get(1).ok_or("which picture? it must be a .pgm file")?).map_err(io)?)?;
            let eyes = match option(args, "--weights") {
                Some(path) => Eyes::new(Reader::from_bytes(&std::fs::read(path).map_err(io)?)?),
                None => Eyes::built_in(),
            };
            for round in ["first look", "second look"] {
                let start = Instant::now();
                let (lines, icons) = eyes.read_all(&picture);
                let took = start.elapsed().as_secs_f64() * 1e3;
                if round == "first look" {
                    lines.iter().for_each(|l| println!("{},{} {}x{} {:.2} {}", l.place.left, l.place.top, l.place.w(), l.place.h(), l.sure, l.text));
                    icons.iter().for_each(|l| println!("{},{} {}x{} {:.2} icon: {}", l.place.left, l.place.top, l.place.w(), l.place.h(), l.sure, l.text));
                }
                eprintln!("{round}: {} lines, {} icons in {took:.1} ms", lines.len(), icons.len());
            }
        }
        Some("eyes-sheet") => {
            let p = eyes_train::sheet(Path::new(option(args, "--fonts").ok_or("--fonts folder?")?), number(args, "--count", 30)?).map_err(io)?;
            let mut out = format!("P5 {} {} 255\n", p.w, p.h).into_bytes();
            out.extend(p.px);
            std::fs::write(option(args, "--out").unwrap_or("sheet.pgm"), out).map_err(io)?;
        }
        Some("words-train") => {
            let need = |name: &str| option(&args, name).map(PathBuf::from).ok_or(format!("{name} is needed"));
            let made = meaning_train::make(&need("--wordnet")?, &need("--moby")?).map_err(|e| e.to_string())?;
            let out = option(&args, "--out").unwrap_or("esger2/esger-2.5-words.bin");
            std::fs::write(out, made).map_err(|e| format!("{out}: {e}"))?;
        }
        Some("near") => {
            let word = args.get(1).ok_or("which word?")?;
            println!("{}", meaning::Words::built_in().neighbours(word, 20_000, 16).join(", "));
        }
        Some("licences") => println!("{}\n\n{}", meaning::LICENCE, esger2::icons::LICENCE),
        Some("eyes-train") => {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            let o = eyes_train::Options {
                steps: number(args, "--steps", 30_000)?.max(1),
                batch: number(args, "--batch", 48)?.max(1),
                rate: number(args, "--rate", 2e-3)?,
                threads: number(args, "--threads", cores)?.max(1),
            };
            let start = option(args, "--weights").map(|p| Reader::from_bytes(&std::fs::read(p).map_err(io)?)).transpose()?;
            let out = option(args, "--out").map_or_else(|| root().join("esger2/esger-2.5-eyes.bin"), PathBuf::from);
            eyes_train::train(&o, Path::new(option(args, "--fonts").ok_or("--fonts folder?")?), &out, start).map_err(io)?;
        }
        _ => println!("{USAGE}"),
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(problem) = run(&args) {
        eprintln!("esger2: {problem}");
        std::process::exit(1);
    }
}

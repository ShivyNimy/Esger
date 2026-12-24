use esger2::brain::{reply, Turn};
use esger2::commands::shown;
use esger2::data::{Maker, Rng};
use esger2::json::{text, Json};
use esger2::net::Model;
use esger2::screen::Screen;
use esger2::{evaluate, kernel, train};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const USAGE: &str = "\
Esger-2.1, a small desktop-control model

  esger2 ask \"open notepad and write hello\" [--screen file]   what it understood, and the script it would run
  esger2 serve                                                one JSON request per line in, one JSON reply per line out
  esger2 eval [--test] [-v]                                   score it on the dev requests, or on the held-out ones
  esger2 bench                                                how long a request takes
  esger2 data [count]                                         some made-up training examples
  esger2 train [--steps n] [--batch n] [--rate x] [--seed n] [--threads n] [--out file]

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
            };
            let out = option(args, "--out").map_or_else(|| root().join("esger2/esger-2.1.bin"), PathBuf::from);
            train::train(&o, &out, &root()).map_err(io)?;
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

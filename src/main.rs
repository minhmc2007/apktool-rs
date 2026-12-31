use apktool_rs::res::decoder::{DecodeConfig, ResolveMode};
use std::path::PathBuf;
use std::process::exit;

const VERSION: &str = "0.0.1-dev";

fn print_usage() {
    println!(
        "Apktool {} - a tool for reengineering Android apk files
with smali and baksmali (Rust port)

Usage: apktool [command] [options]

Commands:
  d|decode [options] <apk-file>   Decode an apk file
  b|build [options] <apk-dir>     Build an apk from a decoded directory",
        VERSION
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        print_usage();
        exit(1);
    }
    let cmd = args[1].as_str();
    let rest: Vec<String> = args[2..].to_vec();

    match cmd {
        "d" | "decode" => cmd_decode(rest),
        "b" | "build" => cmd_build(rest),
        "--version" | "version" => println!("{}", VERSION),
        _ => {
            print_usage();
            exit(1);
        }
    }
}

fn collect_opts(rest: &[String]) -> (Vec<(char, String)>, Vec<PathBuf>) {
    let mut opts = Vec::new();
    let mut positional = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        let a = &rest[i];
        if a.starts_with("--") {
            let name = &a[2..];
            match name {
                "force" => opts.push(('f', String::new())),
                "no-assets" => opts.push(('A', String::new())),
                "no-res" => opts.push(('r', String::new())),
                "no-src" => opts.push(('s', String::new())),
                "only-manifest" => opts.push(('m', String::new())),
                "debug" | "analysis-mode" => opts.push(('D', String::new())),
                "ignore-raw-values" => opts.push(('I', String::new())),
                "keep-broken-res" => opts.push(('K', String::new())),
                _ => {}
            }
            i += 1;
        } else if a.starts_with('-') && a.len() >= 2 {
            let Some(c) = a[1..].chars().next() else {
                i += 1;
                continue;
            };
            match c {
                'o' | 'p' | 't' | 'a' | 'l' | 'R' => {
                    if a.len() > 2 {
                        opts.push((c, a[2..].to_string()));
                        i += 1;
                    } else if i + 1 < rest.len() {
                        opts.push((c, rest[i + 1].clone()));
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                _ => {
                    for ch in a[1..].chars() {
                        opts.push((ch, String::new()));
                    }
                    i += 1;
                }
            }
        } else {
            positional.push(PathBuf::from(a));
            i += 1;
        }
    }
    (opts, positional)
}

fn opt(opts: &[(char, String)], c: char) -> Option<String> {
    opts.iter().find(|(ch, _)| *ch == c).map(|(_, v)| v.clone())
}

fn cmd_decode(rest: Vec<String>) {
    let (opts, positional) = collect_opts(&rest);
    if positional.is_empty() {
        eprintln!("apktool: no apk file given");
        exit(1);
    }
    let apk_file = &positional[0];
    let out_dir = match opt(&opts, 'o') {
        Some(o) => PathBuf::from(o),
        None => PathBuf::from("apk.out"),
    };

    let mut config = DecodeConfig {
        force: opt(&opts, 'f').is_some(),
        frame_path: opt(&opts, 'p'),
        frame_tag: opt(&opts, 't'),
        no_assets: opts.iter().any(|(c, _)| *c == 'A'),
        no_res: opts.iter().any(|(c, _)| *c == 'r'),
        no_src: opts.iter().any(|(c, _)| *c == 's'),
        ignore_raw_values: opts.iter().any(|(c, _)| *c == 'I'),
        keep_broken_res: opts.iter().any(|(c, _)| *c == 'K'),
        only_manifest: opts.iter().any(|(c, _)| *c == 'm'),
        analysis_mode: opts.iter().any(|(c, _)| *c == 'D'),
        resolve_mode: ResolveMode::Default,
        version: VERSION.to_string(),
    };
    if let Some(mode) = opt(&opts, 'R') {
        config.resolve_mode = match mode.as_str() {
            "greedy" => ResolveMode::Greedy,
            "lazy" => ResolveMode::Lazy,
            _ => ResolveMode::Default,
        };
    }

    println!("I: Using Apktool {} on {}", VERSION, apk_file.display());
    match apktool_rs::decode::decode(apk_file, &out_dir, config) {
        Ok(()) => println!("I: Copying assets and libs..."),
        Err(e) => {
            eprintln!(
                "Exception in thread \"main\" brut.androlib.AndrolibException: {}",
                e
            );
            exit(1);
        }
    }
}

fn cmd_build(rest: Vec<String>) {
    let (opts, positional) = collect_opts(&rest);
    if positional.is_empty() {
        eprintln!("apktool: no apk directory given");
        exit(1);
    }
    let apk_dir = &positional[0];
    let out_apk = match opt(&opts, 'o') {
        Some(o) => PathBuf::from(o),
        None => PathBuf::from("out.apk"),
    };
    match apktool_rs::dex::build_dir(apk_dir, &out_apk, opts) {
        Ok(()) => println!("I: Built {}", out_apk.display()),
        Err(e) => {
            eprintln!(
                "Exception in thread \"main\" brut.androlib.AndrolibException: {}",
                e
            );
            exit(1);
        }
    }
}

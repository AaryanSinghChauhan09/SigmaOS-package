//! SigmaOS-package — PKGBUILD inspection CLI.
//!
//! Commands:
//!   sigmaos-package check <PKGBUILD>   parse, validate, print normalized PKGBUILD
//!   sigmaos-package info <PKGBUILD>    print package fields
//!   sigmaos-package deps <PKGBUILD>    print runtime + build dependencies

use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_package::Pkgbuild;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-package: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: sigmaos-package <command> <PKGBUILD>\n\
         \n\
         commands:\n\
         \x20 check <file>   validate and print the normalized PKGBUILD\n\
         \x20 info <file>    print package fields\n\
         \x20 deps <file>    print dependencies";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn load(path: &PathBuf) -> Result<Pkgbuild, ExitCode> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| fail(format!("cannot read {}: {e}", path.display())))?;
    Pkgbuild::parse(&text).map_err(|e| fail(format!("{}: {e}", path.display())))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        help();
    }
    let Some((cmd, rest)) = args.split_first() else {
        usage();
    };
    let Some(f) = rest.first() else {
        usage();
    };
    let file = PathBuf::from(f);
    let pkg = match load(&file) {
        Ok(p) => p,
        Err(c) => return c,
    };

    match cmd.as_str() {
        "check" => match pkg.render() {
            Ok(text) => {
                print!("{text}");
                println!("# {}: OK", file.display());
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        "info" => {
            println!("file: {}", file.display());
            println!("arches: {}", pkg.arches().join(" "));
            println!("sources: {}", pkg.sources().len());
            for (u, s) in pkg.sources() {
                println!("  {u}  sha256:{s}");
            }
            ExitCode::SUCCESS
        }
        "deps" => {
            for d in pkg.deps() {
                println!("dep\t{d}");
            }
            for d in pkg.build_deps() {
                println!("makedep\t{d}");
            }
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}

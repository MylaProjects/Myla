use std::env;
use std::fs;
use std::path::Path;
use std::process::{self, Command};

fn print_help() {
    println!("Calvin — Package Manager for Myla v0.1.0");
    println!();
    println!("USAGE:");
    println!("    calvin init                  Create a new Myla project (calvin.toml + main.myla)");
    println!("    calvin install <path/url>    Install a .myla package into myla_modules/");
    println!("    calvin list                  List installed packages in myla_modules/");
    println!("    calvin run [file.myla]       Run project via Myla");
}

fn cmd_init() {
    if !Path::new("calvin.toml").exists() {
        let manifest = "[package]\nname = \"my-myla-app\"\nversion = \"0.1.0\"\nentry = \"main.myla\"\n\n[dependencies]\n";
        fs::write("calvin.toml", manifest).expect("Failed to write calvin.toml");
        println!("Created calvin.toml");
    }
    if !Path::new("main.myla").exists() {
        let starter = "print(\"Hello from Calvin + Myla!\");\n";
        fs::write("main.myla", starter).expect("Failed to write main.myla");
        println!("Created main.myla");
    }
    fs::create_dir_all("myla_modules").ok();
}

fn cmd_install(source: &str) {
    fs::create_dir_all("myla_modules").expect("Failed to create myla_modules");

    let pkg_name = Path::new(source)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("pkg")
        .trim_end_matches(".git");

    let dest_dir = format!("myla_modules/{}", pkg_name);
    fs::create_dir_all(&dest_dir).expect("Failed to create package directory");

    if source.starts_with("http://") || source.starts_with("https://") {
        // Clone a GitHub package repo straight into `myla_modules/<pkg_name>`
        let status = Command::new("git")
            .args(["clone", "--depth", "1", source, &dest_dir])
            .status()
            .expect("Failed to run git");
        if status.success() {
            println!("Calvin installed '{}' from GitHub into {}/", pkg_name, dest_dir);
        }
    } else if Path::new(source).is_file() {
        // Install a local `.myla` file as `myla_modules/<pkg_name>/index.myla`
        let dest_file = format!("{}/index.myla", dest_dir);
        fs::copy(source, &dest_file).expect("Failed to copy package file");
        println!("Calvin installed '{}' into {}", pkg_name, dest_file);
    } else {
        eprintln!("Error: Package '{}' not found.", source);
        process::exit(1);
    }

    // Record dependency in calvin.toml if present
    if let Ok(mut toml) = fs::read_to_string("calvin.toml") {
        let entry = format!("{} = \"{}\"\n", pkg_name, source);
        if !toml.contains(&format!("{} =", pkg_name)) {
            toml.push_str(&entry);
            fs::write("calvin.toml", toml).ok();
        }
    }
}

fn cmd_list() {
    match fs::read_dir("myla_modules") {
        Ok(entries) => {
            println!("Installed Myla packages:");
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    println!("  - {}", name);
                }
            }
        }
        Err(_) => println!("No packages installed (myla_modules/ not found)."),
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        return;
    }

    match args[0].as_str() {
        "init" => cmd_init(),
        "install" | "add" => {
            if args.len() < 2 {
                eprintln!("Usage: calvin install <local_file.myla | https://github.com>");
                process::exit(1);
            }
            cmd_install(&args[1]);
        }
        "list" => cmd_list(),
        "run" => {
            let entry = args.get(1).map(|s| s.as_str()).unwrap_or("main.myla");
            let status = Command::new("myla")
                .arg(entry)
                .status()
                .expect("Failed to launch myla");
            process::exit(status.code().unwrap_or(0));
        }
        "-h" | "--help" => print_help(),
        other => {
            eprintln!("Unknown calvin command: '{}'\n", other);
            print_help();
            process::exit(1);
        }
    }
}


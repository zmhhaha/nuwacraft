mod protocol;
mod session;
mod tools;

use base64::{engine::general_purpose::STANDARD, Engine};
use nuwacraft::{geometry::Pack, glb, render};
use serde_json::json;
use session::{measurements, Session};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const USAGE: &str = "NuwaCraft 0.1.0
  nuwacraft mcp [--data-dir DIR]                    Start the offline MCP server (default)
  nuwacraft render DIR [SHOULDER NOSE]              Write body.png, head.png, model.glb
  nuwacraft demo FILE.html                          Build a standalone 25-preset viewer
Parameters are absolute values in [-1, 1]. The default shape is 0 0.";

fn demo(pack: &Pack, path: &Path) -> Result<(), String> {
    let mut entries = Vec::new();
    let steps = [-1., -0.5, 0., 0.5, 1.];
    for shoulder in steps {
        for nose in steps {
            let mesh = pack.evaluate(shoulder, nose)?;
            let uri = |name| {
                render::png(&mesh, name)
                    .map(|data| format!("data:image/png;base64,{}", STANDARD.encode(data)))
            };
            entries.push(
                json!({"shoulder":shoulder,"nose":nose,"body":uri("body")?,"head":uri("head")?,
 "span":mesh.shoulder_joint_span,"probe":mesh.nose_probe_span}),
            );
        }
        eprintln!("Rendered {} of 25 presets", entries.len());
    }
    let html = include_str!("demo.html").replace(
        "__NUWA_FRAMES__",
        &serde_json::Value::Array(entries).to_string(),
    );
    fs::write(path, html).map_err(|e| e.to_string())
}

fn data_dir() -> PathBuf {
    env::var_os("NUWACRAFT_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("USERPROFILE")
                .or_else(|| env::var_os("HOME"))
                .map(PathBuf::from)
                .unwrap_or_default()
                .join(".nuwacraft")
        })
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        ["--version" | "-V"] => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [] | ["mcp"] | ["mcp", "--data-dir", _] => {
            let dir = args.get(2).map(PathBuf::from).unwrap_or_else(data_dir);
            protocol::run(Session::new(Pack::load()?, dir)?).map_err(|e| e.to_string())
        }
        ["demo", file] => demo(&Pack::load()?, Path::new(file)),
        ["render", folder] | ["render", folder, _, _] => {
            let number = |i: usize| {
                args.get(i)
                    .unwrap_or(&"0")
                    .parse::<f64>()
                    .map_err(|_| USAGE.to_string())
            };
            let mesh = Pack::load()?.evaluate(number(2)?, number(3)?)?;
            let folder = Path::new(folder);
            fs::create_dir_all(folder).map_err(|e| e.to_string())?;
            for framing in ["body", "head"] {
                fs::write(
                    folder.join(format!("{framing}.png")),
                    render::png(&mesh, framing)?,
                )
                .map_err(|e| e.to_string())?;
            }
            fs::write(folder.join("model.glb"), glb::export(&mesh)).map_err(|e| e.to_string())?;
            println!("{}", measurements(&mesh));
            Ok(())
        }
        _ => Err(USAGE.to_string()),
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}

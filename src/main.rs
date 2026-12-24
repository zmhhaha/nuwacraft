mod protocol;
mod session;
mod tools;

mod studio;
use nuwacraft::{geometry::Pack, glb, params, render};

use session::{measurements, Session};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const USAGE: &str = "NuwaCraft 0.5.0
  nuwacraft mcp [--data-dir DIR]                    Start the offline MCP server (default)
  nuwacraft render DIR [SHOULDER NOSE]              Write body.png, head.png, model.glb
  nuwacraft demo FILE.html                          Build the offline character studio
  nuwacraft render DIR --preset willow [key=value ...]
  nuwacraft render DIR --values height_cm=175 jaw_width=0.4
Use willow, ember, stone or their _face variants. Hair styles 0..3: bald, side part, bun, crop.
Pose 0..6: rest, raise arm, bend elbow, knee lift, punch, crane, side kick.
Outfit 0..2: studio, robe, training. See list_parameters for ranges.";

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
        ["demo", file] => studio::generate(&Pack::load()?, Path::new(file)),
        ["render", folder, tail @ ..] => {
            let mut values = params::defaults();
            let overrides = match tail {
                ["--preset", id, rest @ ..] => {
                    values
                        .extend(params::preset(id).ok_or_else(|| format!("Unknown preset {id}"))?);
                    rest
                }
                ["--values", rest @ ..] => rest,
                [s, n] => {
                    for (k, x) in [("shoulder_width", s), ("nose_width", n)] {
                        values.insert(k.to_owned(), x.parse().map_err(|_| USAGE.to_owned())?);
                    }
                    &[][..]
                }
                [] => &[][..],
                _ => return Err(USAGE.into()),
            };
            for arg in overrides {
                let (key, value) = arg.split_once('=').ok_or(USAGE)?;
                values.insert(
                    key.to_owned(),
                    value
                        .parse()
                        .map_err(|_| format!("Invalid value for {key}"))?,
                );
            }
            let mesh = Pack::load()?.shape(&values)?;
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

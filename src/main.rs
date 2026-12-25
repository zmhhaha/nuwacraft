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

const USAGE: &str = "NuwaCraft 2.0.0
  nuwacraft mcp [--data-dir DIR]                    Start the offline MCP server (default)
  nuwacraft render DIR [SHOULDER NOSE]              Write body.png, head.png, model.glb
  nuwacraft sculpt DIR --preset jade                Inspect a hairless head in six views (clay.png)
  nuwacraft demo FILE.html                          Build the offline character studio
  nuwacraft catalog                                 List parameters and presets as JSON
  nuwacraft render DIR --card FILE.json [key=value ...]
  nuwacraft render DIR --preset willow [key=value ...]
  nuwacraft sequence DIR 4,7,6 --preset willow       Export a sequence of full poses
  nuwacraft render DIR --values height_cm=175 jaw_width=0.4
Use lark, peak, jade, willow, ember, stone or the original three _face variants. Hair styles 0..4: bald, side part, bun, crop, ponytail.
Pose 0..8: rest, raise arm, bend elbow, knee lift, punch, crane, side kick, horse stance, empty stance.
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
    if !matches!(args.as_slice(), ["--help" | "-h" | "--version" | "-V"]) {
        let root = if let ["mcp", "--data-dir", dir] = args.as_slice() {
            PathBuf::from(dir)
        } else {
            data_dir()
        };
        let dir = env::var_os("NUWACRAFT_MORPHS")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("morphs"));
        nuwacraft::morphs::initialize(&dir)?;
    }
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
        ["catalog"] => {
            println!("{}", params::catalog());
            Ok(())
        }
        ["sculpt", folder, tail @ ..]
        | ["render", folder, tail @ ..]
        | ["sequence", folder, tail @ ..] => {
            let (sequence, tail) = if args[0] == "sequence" {
                let (list, tail) = tail.split_first().ok_or(USAGE)?;
                let ids = list
                    .split(',')
                    .map(|v| v.parse::<u8>().map_err(|_| "Invalid sequence"))
                    .collect::<Result<Vec<_>, _>>()?;
                if !(1..=8).contains(&ids.len()) || ids.iter().any(|p| !(1..=8).contains(p)) {
                    return Err("Expected 1..8 poses with IDs 1..8".into());
                }
                (Some(ids), tail)
            } else {
                (None, tail)
            };
            let pack = Pack::load()?;
            let mut locked = vec![];
            let mut values = params::defaults();
            let overrides = match tail {
                ["--card", file, rest @ ..] => {
                    (values, locked) = session::cli_card(Path::new(file), &pack)?;
                    rest
                }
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
                if locked.iter().any(|k| k == key) {
                    return Err(format!("Locked parameter: {key}"));
                }
                if sequence.is_some() && matches!(key, "pose" | "pose_amount") {
                    return Err("The sequence sets pose and amount".into());
                }
                values.insert(
                    key.to_owned(),
                    value
                        .parse()
                        .map_err(|_| format!("Invalid value for {key}"))?,
                );
            }
            if let Some(ids) = &sequence {
                if locked.iter().any(|k| {
                    (k == "pose" && ids.iter().any(|&p| f64::from(p) != values[k]))
                        || (k == "pose_amount" && values[k] != 1.)
                }) {
                    return Err("Sequence conflicts with locked pose or amount".into());
                }
                values.insert("pose".into(), ids[0].into());
                values.insert("pose_amount".into(), 1.);
            }
            let mesh = pack.shape(&values)?;
            if args[0] == "sculpt" {
                let folder = Path::new(folder);
                fs::create_dir_all(folder).map_err(|e| e.to_string())?;
                fs::write(folder.join("clay.png"), render::png(&mesh, "clay")?)
                    .map_err(|e| e.to_string())?;
                return Ok(());
            }
            let bytes = match sequence {
                Some(ids) => glb::sequence(&mesh, &ids)?,
                None => glb::export(&mesh),
            };
            let folder = Path::new(folder);
            fs::create_dir_all(folder).map_err(|e| e.to_string())?;
            for framing in ["body", "head"] {
                fs::write(
                    folder.join(format!("{framing}.png")),
                    render::png(&mesh, framing)?,
                )
                .map_err(|e| e.to_string())?;
            }
            fs::write(folder.join("model.glb"), bytes).map_err(|e| e.to_string())?;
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

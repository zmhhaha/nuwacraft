//! Local synchronous JSON-RPC transport. stdout is reserved for MCP messages.
use crate::{session::Session, tools};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

#[derive(Default, PartialEq)]
enum Phase {
    #[default]
    Start,
    Initializing,
    Ready,
}

fn dispatch(s: &mut Session, phase: &mut Phase, m: &Value) -> Option<Value> {
    let id = &m["id"];
    let err = |code: i32, message: &str| {
        Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}))
    };
    if m["jsonrpc"] != "2.0"
        || !m["method"].is_string()
        || (m.get("id").is_some() && !(id.is_string() || id.is_i64() || id.is_u64()))
    {
        return err(-32600, "Invalid Request");
    }
    let method = m["method"].as_str().unwrap();
    if m.get("id").is_none() {
        if method == "notifications/initialized" && *phase == Phase::Initializing {
            *phase = Phase::Ready
        }
        return None;
    }
    if m.get("params").is_some_and(|p| !p.is_object()) {
        return err(-32602, "Expected an object for params");
    }
    let params = &m["params"];
    let result = match method {
        "ping" => json!({}),
        "initialize" => {
            if *phase != Phase::Start {
                return err(-32600, "Session already initialized");
            }
            let Some(requested) = params["protocolVersion"].as_str() else {
                return err(-32602, "Missing protocolVersion");
            };
            let version = match requested {
                "2025-06-18" | "2025-03-26" | "2024-11-05" => requested,
                _ => "2025-11-25",
            };
            *phase = Phase::Initializing;
            json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},
 "serverInfo":{"name":"nuwacraft","version":env!("CARGO_PKG_VERSION")}})
        }
        _ if *phase != Phase::Ready => return err(-32002, "Complete initialization first"),
        "tools/list" => json!({"tools":tools::list()}),
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return err(-32602, "Missing tool name");
            };
            if !tools::known(name) {
                return err(-32602, "Unknown tool");
            }
            let empty = json!({});
            let (data, image, failed) =
                match s.call(name, params.get("arguments").unwrap_or(&empty)) {
                    Ok((v, img)) => (v, img, false),
                    Err(e) => (e, None, true),
                };
            let mut content = vec![json!({"type":"text","text":data.to_string()})];
            if let Some(bytes) = image {
                content.push(
                    json!({"type":"image","mimeType":"image/png","data":STANDARD.encode(bytes)}),
                )
            }
            json!({"content":content,"structuredContent":data,"isError":failed})
        }
        _ => return err(-32601, "Method not found"),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

pub fn run(mut s: Session) -> io::Result<()> {
    let mut phase = Phase::default();
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().split(b'\n') {
        let raw = line?;
        let reply = match serde_json::from_slice::<Value>(&raw) {
            Ok(m) => dispatch(&mut s, &mut phase, &m),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            ),
        };
        if let Some(r) = reply {
            serde_json::to_writer(&mut out, &r)?;
            out.write_all(b"\n")?;
            out.flush()?
        }
    }
    Ok(())
}

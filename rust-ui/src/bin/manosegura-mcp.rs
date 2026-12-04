use std::{
    env,
    fs,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use rfd::{MessageButtons, MessageDialog, MessageLevel};
use serde_json::{json, Value};

const MAX_IMAGE_BYTES: u64 = 12 * 1024 * 1024;
const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

fn find_script() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("MANOSEGURA_SCRIPT") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
        return Err("MANOSEGURA_SCRIPT no apunta a un archivo existente.".into());
    }

    let exe = env::current_exe().map_err(|_| "No se pudo localizar el ejecutable MCP.".to_string())?;
    let mut candidates = Vec::new();
    if let Some(dir) = exe.parent() {
        candidates.push(dir.join("ManoSegura.ps1"));
        if let Some(parent) = dir.parent() {
            candidates.push(parent.join("ManoSegura.ps1"));
        }
    }
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| "No se encontró ManoSegura.ps1. Configura MANOSEGURA_SCRIPT con su ruta completa.".into())
}

fn ask_screenshot_consent() -> bool {
    MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title("ManoSegura · permiso de captura")
        .set_description(
            "Un asistente de IA solicita ver una captura de la ventana objetivo.\n\n\
             La imagen se devolverá a la IA conectada. Comprueba que no aparezcan datos privados.\n\n\
             ¿Permites esta captura puntual?",
        )
        .set_buttons(MessageButtons::YesNo)
        .show()
}

fn capture_target() -> Result<Vec<u8>, String> {
    if !ask_screenshot_consent() {
        return Err("Captura cancelada por la persona usuaria.".into());
    }

    let script = find_script()?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "No se pudo generar un nombre de captura temporal.".to_string())?;
    let output = env::temp_dir().join(format!(
        "manosegura-mcp-{}-{}.png",
        std::process::id(),
        now.as_nanos()
    ));

    #[cfg(not(windows))]
    return Err("La captura MCP está disponible únicamente en Windows.".into());

    #[cfg(windows)]
    {
        let result = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&script)
            .arg("screenshot")
            .arg(&output)
            .output()
            .map_err(|_| "No se pudo iniciar PowerShell para capturar la ventana objetivo.".to_string());

        let image_result = match result {
            Ok(process) if process.status.success() && output.is_file() => {
                read_valid_png(&output)
            }
            Ok(_) => Err("La captura fue rechazada o falló. Comprueba que haya una ventana objetivo seleccionada y permitida.".into()),
            Err(error) => Err(error),
        };
        let _ = fs::remove_file(&output);
        image_result
    }
}

fn read_valid_png(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|_| "No se pudo leer el archivo temporal de captura.".to_string())?;
    if metadata.len() == 0 || metadata.len() > MAX_IMAGE_BYTES {
        return Err("La captura está vacía o supera el límite de 12 MiB.".into());
    }
    let bytes = fs::read(path).map_err(|_| "No se pudo abrir la captura temporal.".to_string())?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("El archivo de captura no tiene un encabezado PNG válido.".into());
    }
    Ok(bytes)
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "manosegura_capture_target",
            "description": "Solicita una captura puntual de la ventana objetivo de ManoSegura. Siempre abre una confirmación nativa visible; si se acepta, la imagen se devuelve a este asistente. No captura en segundo plano.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }
    ])
}

fn handle_request(request: &Value) -> Option<Value> {
    let id = request.get("id").cloned();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));

    let response = match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": id.clone().unwrap_or(Value::Null),
            "result": {
                "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or("2024-11-05"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "manosegura-mcp", "version": env!("CARGO_PKG_VERSION") }
            }
        })),
        "notifications/initialized" | "notifications/cancelled" => None,
        "ping" => id.map(|id| json!({ "jsonrpc": "2.0", "id": id, "result": {} })),
        "tools/list" => id.map(|id| json!({
            "jsonrpc": "2.0", "id": id, "result": { "tools": tool_definitions() }
        })),
        "tools/call" => id.map(|id| call_tool(id, &params)),
        _ => id.map(|id| json!({
            "jsonrpc": "2.0", "id": id,
            "error": { "code": -32601, "message": "Método MCP no soportado." }
        })),
    };
    response
}

fn call_tool(id: Value, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    if name != "manosegura_capture_target" {
        return json!({
            "jsonrpc": "2.0", "id": id,
            "result": { "isError": true, "content": [{ "type": "text", "text": "Herramienta desconocida." }] }
        });
    }

    match capture_target() {
        Ok(image) => json!({
            "jsonrpc": "2.0", "id": id,
            "result": { "content": [
                { "type": "text", "text": "Captura puntual autorizada por la persona usuaria." },
                { "type": "image", "data": STANDARD.encode(image), "mimeType": "image/png" }
            ] }
        }),
        Err(message) => json!({
            "jsonrpc": "2.0", "id": id,
            "result": { "isError": true, "content": [{ "type": "text", "text": message }] }
        }),
    }
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());

    for line in stdin.lock().lines() {
        let line = line?;
        if line.len() > MAX_MESSAGE_BYTES {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(_) => continue,
        };
        if let Some(response) = handle_request(&request) {
            serde_json::to_writer(&mut stdout, &response)?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

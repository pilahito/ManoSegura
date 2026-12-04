# ManoSegura MCP para asistentes compatibles

Este servidor implementa el protocolo **Model Context Protocol (MCP) por stdio**. Un asistente que admita MCP puede descubrir la herramienta `manosegura_capture_target` —no depende de una API o marca concreta de IA— y solicitar una captura puntual de la ventana objetivo.

## Compilar

Requiere Rust estable y Windows. Desde PowerShell:

```powershell
cd rust-ui
cargo build --release --bin manosegura-mcp
```

La aplicación anfitriona debe iniciar `rust-ui/target/release/manosegura-mcp.exe` como servidor MCP stdio. Ejemplo de configuración para clientes que aceptan JSON:

```json
{
  "mcpServers": {
    "manosegura": {
      "command": "C:\\ruta\\ManoSegura\\rust-ui\\target\\release\\manosegura-mcp.exe",
      "env": {
        "MANOSEGURA_SCRIPT": "C:\\ruta\\ManoSegura\\ManoSegura.ps1"
      }
    }
  }
}
```

Adapta la ubicación de `mcpServers` al cliente de IA. La variable `MANOSEGURA_SCRIPT` es opcional si `ManoSegura.ps1` está junto al ejecutable o en su carpeta padre.

## Flujo y límites de seguridad

1. El asistente pide `manosegura_capture_target` por MCP.
2. ManoSegura muestra un diálogo nativo y visible en el escritorio para cada solicitud.
3. Si la persona cancela, la herramienta devuelve un error y no entrega ninguna imagen.
4. Si se acepta, se usa el comando de captura existente sobre la ventana objetivo ya seleccionada; el PNG se devuelve como contenido `image` al asistente conectado y se elimina el archivo temporal de salida.

El servidor **no** captura continuamente, no transmite en segundo plano y no ofrece herramientas de clic, teclado, ejecución de comandos, lista de ventanas ni acceso remoto. La captura puede contener información privada y se comparte con el proveedor/cliente de IA que ejecuta este servidor: acepta únicamente si confías en ese cliente. El comando existente puede actualizar `shots/latest.png`; revisa la política de capturas configurada en tu instalación. Mantén ManoSegura y sus controles de consentimiento activos.

Este adaptador solo habilita la captura; no convierte automáticamente cualquier modelo en un modelo con visión. El cliente y el modelo conectados deben admitir MCP y entrada de imágenes. MCP no significa que la imagen se quede en el equipo: el cliente puede enviarla a su servicio remoto según sus propios ajustes.

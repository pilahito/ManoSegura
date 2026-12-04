# ManoSegura: prototipo de interfaz Rust

Esta carpeta contiene una primera propuesta de interfaz de escritorio en Rust para ManoSegura. Muestra una mano distinta según el tipo de acción (señalar, clic, escritura o desplazamiento) y hace visible el estado de privacidad.

## Interfaz

Requiere Rust estable y las dependencias nativas de `eframe` de la plataforma:

```powershell
cd rust-ui
cargo run --bin manosegura-ui
```

## Herramienta MCP para asistentes

El binario `manosegura-mcp` permite que clientes de IA compatibles con Model Context Protocol soliciten una captura puntual de la ventana objetivo. En cada solicitud aparece una confirmación nativa en pantalla; la persona puede cancelarla. Consulta [la guía MCP](../integrations/mcp/README.md) para compilar y configurar clientes compatibles.

La interfaz egui es todavía un prototipo separado del servidor MCP. MCP no es compatible con todos los clientes/modelos de forma automática, y el modelo también debe admitir imágenes.

## Alcance y seguridad

- La interfaz egui solo dibuja la propuesta visual; todavía no está conectada al motor.
- El servidor MCP ofrece únicamente una herramienta de captura puntual con confirmación visible por solicitud. No captura en segundo plano ni expone acciones de ratón/teclado.
- La imagen se devuelve al cliente IA configurado, que puede procesarla localmente o enviarla a un proveedor remoto. Acepta solo si confías en ese cliente.
- El script PowerShell puede actualizar `shots/latest.png` al capturar; ten en cuenta esa copia local.
- El consentimiento explícito, el ámbito limitado y la tecla de pánico siguen siendo requisitos para cualquier integración posterior.

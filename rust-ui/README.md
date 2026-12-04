# ManoSegura: prototipo de interfaz Rust

Esta carpeta contiene una primera propuesta de interfaz de escritorio en Rust para ManoSegura. Muestra una mano distinta según el tipo de acción (señalar, clic, escritura o desplazamiento) y hace explícito el estado de privacidad.

## Ejecutar

Requiere Rust estable y las dependencias nativas de `eframe` de la plataforma:

```powershell
cd rust-ui
cargo run
```

## Alcance actual

Este prototipo **solo dibuja la interfaz**: no captura pantalla, no transmite imágenes, no mueve el ratón, no escribe teclas y no está conectado todavía a `ManoSegura.ps1`. Los botones y controles visuales no ejecutan acciones del sistema.

La integración debe ser incremental y preservar las protecciones existentes: consentimiento por acción, una ventana/monitor objetivo, rechazo de campos de contraseña, modo simulación y tecla de pánico. Para que un asistente vea una captura, la app deberá mostrar qué se capturará, pedir permiso y dejar claro si la imagen se guarda o se comparte; nunca debe haber streaming oculto o automático.

## Dirección visual

- Panel oscuro, navegación clara y estado de protección siempre visible.
- Vista previa con un gesto de mano asociado al tipo de acción, sin sustituir el cursor global.
- Estado visible de pantalla compartida/captura y acceso destacado a pánico.
- En producción, sustituir los glifos emoji por ilustraciones propias en SVG para conseguir un estilo coherente en Windows y evitar reutilizar la imagen de referencia con marca de agua.

## Próxima integración

1. Añadir selección explícita de ventana y monitor.
2. Implementar captura puntual con previsualización, confirmación y opción para no guardar.
3. Conectar las acciones existentes mediante una API local tipada; conservar validaciones del lado del motor, no solo en la interfaz.
4. Mostrar un indicador visual de mano únicamente durante una acción aprobada, con cancelación inmediata por pánico.
5. Añadir pruebas Windows para DPI, monitores múltiples, consentimiento, bloqueo y modo simulación.

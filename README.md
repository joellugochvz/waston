# Waston

Terminal nativa para Windows construida **100% en Rust** (`eframe`/`egui` + `wgpu` DX12 + `alacritty_terminal` + `ConPTY` + `SQLite`), con gestión visual de sesiones de agentes IA y panel integrado **Uso de agentes** para monitorear tu consumo de tokens.

## Características principales

- **Ventana oscura sin bordes:** Barra de título personalizada integrada con pestañas, controles nativos de Windows 11, arrastre y redimensionamiento desde los bordes.
- **PowerShell nativo sobre ConPTY:** Detecta automáticamente PowerShell 7 (`pwsh.exe`) con fallback a Windows PowerShell (`powershell.exe`), renderizado GPU TrueColor, selección con ratón, scrollback y copiar/pegar (`Ctrl+Shift+C` / `Ctrl+Shift+V`).
- **Barra lateral de sesiones y agentes:** Agrupación automática por repositorio Git/carpeta, búsqueda (`Ctrl+K`), filtros (`Todos`, `Esperando`, `Trabajando`), sección `Archivadas`, detección en vivo del estado del PTY y **notificaciones Toast de Windows** cuando un agente en segundo plano termina o pide aprobación.
- **Panel overlay `Uso de agentes` (`Ctrl+Shift+U`, `Esc` para cerrar):**
  - Selector temporal: `7 días`, `30 días`, `90 días`, `Todo`.
  - 4 tarjetas KPI con variación `%` y sparklines: **Tokens de entrada** (`% desde caché`), **Tokens de salida** (`por turno`), **Tareas** (`turnos`) y **Tiempo de agente** (`concurrencia máxima`).
  - Gráfico bidireccional **Tokens por día** (entrada hacia arriba en gris, salida hacia abajo en azul).
  - Mapa de calor 7×24 **Cuándo trabajan**.
  - Desglose por **Modelos** (barra por proveedor + tabla) y filtro interactivo por **Agentes**.
- **Librería integrada de comandos rápidos PowerShell (`Ctrl+Shift+K` / `F1`):** Panel lateral acoplable con ejemplos reales por categoría (*Carpetas, Archivos, Instalar con winget, Git, Sistema, IA / Agentes*), buscador instantáneo y botones para **Insertar**, **Ejecutar** (solo comandos seguros) o **Copiar** directo a la terminal.
- **Telemetría modular e incremental en SQLite:** Auto-descubre logs locales de **Gemini CLI** y **Antigravity** en `%USERPROFILE%\.gemini` con `notify` file watcher y modo **Datos de ejemplo** (`--demo` o botón en el overlay) si aún no hay historial local.

## Atajos de teclado

| Atajo | Acción |
| :--- | :--- |
| `Ctrl+T` | Nueva sesión de terminal |
| `Ctrl+W` | Archivar / cerrar pestaña actual |
| `Ctrl+Shift+U` | Abrir / cerrar panel **Uso de agentes** |
| `Ctrl+Shift+K` / `F1` | Abrir / cerrar librería **Comandos rápidos PowerShell** |
| `Esc` | Cerrar panel **Uso de agentes** o **Comandos rápidos** |
| `Ctrl+B` | Mostrar / ocultar barra lateral |
| `Ctrl+K` | Buscar en la barra lateral |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Cambiar de pestaña |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Copiar / Pegar |
| `Ctrl++` / `Ctrl+-` | Aumentar / reducir tamaño de fuente |

## Compilar en Windows

```powershell
cargo build --release --bin waston
.\target\release\waston.exe
# O con datos de ejemplo en el dashboard:
.\target\release\waston.exe --demo
```

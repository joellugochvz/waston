use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandShell {
    PowerShell,
    Cmd,
    Both,
}

impl CommandShell {
    pub fn badge(self) -> &'static str {
        match self {
            CommandShell::PowerShell => "PS",
            CommandShell::Cmd => "CMD",
            CommandShell::Both => "PS·CMD",
        }
    }

    pub fn matches_filter(self, filter: CommandShellFilter) -> bool {
        match filter {
            CommandShellFilter::All => true,
            CommandShellFilter::PowerShell => {
                matches!(self, CommandShell::PowerShell | CommandShell::Both)
            }
            CommandShellFilter::Cmd => matches!(self, CommandShell::Cmd | CommandShell::Both),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CommandShellFilter {
    #[default]
    PowerShell,
    Cmd,
    All,
}

impl CommandShellFilter {
    pub const ALL_FILTERS: [CommandShellFilter; 3] = [
        CommandShellFilter::PowerShell,
        CommandShellFilter::Cmd,
        CommandShellFilter::All,
    ];

    pub fn label_es(self) -> &'static str {
        match self {
            CommandShellFilter::PowerShell => "PowerShell",
            CommandShellFilter::Cmd => "CMD",
            CommandShellFilter::All => "Todos",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BaseFolderPreset {
    #[default]
    Home,
    Desktop,
    Downloads,
    Documents,
}

impl BaseFolderPreset {
    pub const ALL: [BaseFolderPreset; 4] = [
        BaseFolderPreset::Home,
        BaseFolderPreset::Desktop,
        BaseFolderPreset::Downloads,
        BaseFolderPreset::Documents,
    ];

    pub fn label_es(self) -> &'static str {
        match self {
            BaseFolderPreset::Home => "Inicio",
            BaseFolderPreset::Desktop => "Escritorio",
            BaseFolderPreset::Downloads => "Descargas",
            BaseFolderPreset::Documents => "Documentos",
        }
    }

    /// Resuelve la ruta real del sistema (en Windows usa las carpetas conocidas oficiales,
    /// incluyendo si Descargas/Documentos fueron movidas a D:\Users\...).
    pub fn resolve_path(self) -> PathBuf {
        let home = dirs::home_dir()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));

        match self {
            BaseFolderPreset::Home => home,
            BaseFolderPreset::Desktop => dirs::desktop_dir().unwrap_or_else(|| home.join("Desktop")),
            BaseFolderPreset::Downloads => {
                dirs::download_dir().unwrap_or_else(|| home.join("Downloads"))
            }
            BaseFolderPreset::Documents => {
                dirs::document_dir().unwrap_or_else(|| home.join("Documents"))
            }
        }
    }
}

/// Resuelve la ruta de destino combinando `base_dir` con una subcarpeta relativa (o respetando rutas absolutas).
pub fn resolve_target_dir(base_dir: &Path, relative_subpath: &str) -> PathBuf {
    let trimmed = relative_subpath
        .trim()
        .trim_matches('"')
        .trim_matches('\'');

    if trimmed.is_empty() {
        base_dir.to_path_buf()
    } else if looks_like_absolute_path(trimmed) {
        PathBuf::from(trimmed)
    } else {
        let clean = trimmed.trim_start_matches(['\\', '/']);
        if clean.is_empty() {
            base_dir.to_path_buf()
        } else {
            let mut joined = base_dir.to_path_buf();
            for part in clean.split(['\\', '/']).filter(|p| !p.is_empty()) {
                joined.push(part);
            }
            joined
        }
    }
}

/// Construye un comando `cd` (PowerShell) o `cd /d` (CMD) combinando una carpeta base
/// con una subcarpeta relativa, para evitar escribir `C:\Users\TuNombre\...` manualmente.
pub fn build_cd_command(base_dir: &Path, relative_subpath: &str, is_cmd: bool) -> String {
    let target = resolve_target_dir(base_dir, relative_subpath);
    let target_str = target.to_string_lossy();
    let escaped = target_str.replace('"', "");
    if is_cmd {
        format!("cd /d \"{escaped}\"")
    } else {
        format!("cd \"{escaped}\"")
    }
}

fn looks_like_absolute_path(input: &str) -> bool {
    let bytes = input.as_bytes();
    let windows_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let unc_path = input.starts_with("\\\\");
    let unix_root = input.starts_with('/') && !cfg!(windows);
    windows_drive || unc_path || unix_root
}

/// Lista los nombres de subcarpetas directas visibles dentro de `dir` para autocompletado rápido.
pub fn list_subfolders(dir: &Path, max_entries: usize) -> Vec<String> {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut folders: Vec<String> = read_dir
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .collect();
    folders.sort_by_key(|a| a.to_lowercase());
    folders.truncate(max_entries);
    folders
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandCategory {
    All,
    Folders,
    Files,
    Install,
    Git,
    System,
    Agents,
}

impl CommandCategory {
    pub const ALL_FILTERS: [CommandCategory; 7] = [
        CommandCategory::All,
        CommandCategory::Folders,
        CommandCategory::Files,
        CommandCategory::Install,
        CommandCategory::Git,
        CommandCategory::System,
        CommandCategory::Agents,
    ];

    pub fn label_es(self) -> &'static str {
        match self {
            CommandCategory::All => "Todos",
            CommandCategory::Folders => "Carpetas",
            CommandCategory::Files => "Archivos",
            CommandCategory::Install => "Instalar",
            CommandCategory::Git => "Git",
            CommandCategory::System => "Sistema",
            CommandCategory::Agents => "IA / Agentes",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct QuickCommand {
    pub title: &'static str,
    pub category: CommandCategory,
    pub shell: CommandShell,
    pub description: &'static str,
    pub command: &'static str,
    pub example: &'static str,
    pub usage_note: &'static str,
    pub keywords: &'static str,
    /// `true` solo si es seguro ejecutarlo con un clic sin editar placeholders ni borrar datos.
    pub safe_to_run: bool,
}

pub const QUICK_COMMANDS: &[QuickCommand] = &[
    // --- CARPETAS ---
    QuickCommand {
        title: "Ver ruta actual",
        category: CommandCategory::Folders,
        shell: CommandShell::PowerShell,
        description: "Muestra en qué carpeta te encuentras ahora mismo (PowerShell).",
        command: "pwd",
        example: "pwd",
        usage_note: "Úsalo antes de correr comandos para confirmar en qué carpeta estás parado.",
        keywords: "ruta directorio donde estoy path folder carpeta powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver ruta actual",
        category: CommandCategory::Folders,
        shell: CommandShell::Cmd,
        description: "Muestra la carpeta actual donde estás trabajando (CMD).",
        command: "cd",
        example: "cd",
        usage_note: "Imprime la ruta completa actual, por ejemplo D:\\Users\\TuNombre\\Downloads.",
        keywords: "ruta directorio donde estoy path folder carpeta cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Listar contenido",
        category: CommandCategory::Folders,
        shell: CommandShell::PowerShell,
        description: "Muestra todos los archivos y subcarpetas de la carpeta actual.",
        command: "ls",
        example: "ls *.pdf",
        usage_note: "Sin filtro muestra todo; con *.pdf lista solo los documentos PDF.",
        keywords: "dir listar ver archivos carpetas folder powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Listar contenido",
        category: CommandCategory::Folders,
        shell: CommandShell::Cmd,
        description: "Muestra todos los archivos y subcarpetas de la carpeta actual.",
        command: "dir",
        example: "dir *.pdf",
        usage_note: "Con dir ves todo; añade *.pdf o /b para ver solo los nombres limpios.",
        keywords: "dir ls listar ver archivos carpetas folder cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Entrar a una carpeta",
        category: CommandCategory::Folders,
        shell: CommandShell::Both,
        description: "Cambia de directorio (usa comillas si el nombre tiene espacios).",
        command: "cd ",
        example: "cd \"Mis Documentos\\Proyectos\"",
        usage_note: "También puedes pulsar Tab después de escribir 2 letras para autocompletar.",
        keywords: "ir entrar cambiar carpeta directorio folder cd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Cambiar de disco y carpeta",
        category: CommandCategory::Folders,
        shell: CommandShell::Cmd,
        description: "En CMD usa /d para cambiar a otra unidad (por ejemplo de C: a D:).",
        command: "cd /d ",
        example: "cd /d \"D:\\Proyectos\\mi-app\"",
        usage_note: "Sin /d, CMD no cambia de unidad cuando pasas de C: a D:.",
        keywords: "unidad disco letra cambiar carpeta d: c: cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Subir una carpeta atrás",
        category: CommandCategory::Folders,
        shell: CommandShell::Both,
        description: "Regresa a la carpeta padre inmediatamente superior.",
        command: "cd ..",
        example: "cd ..\\..",
        usage_note: "cd .. sube 1 nivel; cd ..\\.. sube 2 carpetas de una sola vez.",
        keywords: "volver atras subir padre carpeta",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ir a tu carpeta de usuario",
        category: CommandCategory::Folders,
        shell: CommandShell::PowerShell,
        description: "Te lleva directo a tu perfil sin escribir C:\\Users\\TuNombre.",
        command: "cd ~",
        example: "cd ~\\Downloads",
        usage_note: "El símbolo ~ reemplaza C:\\Users\\TuNombre en cualquier ruta.",
        keywords: "home inicio usuario perfil carpeta powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ir a tu carpeta de usuario",
        category: CommandCategory::Folders,
        shell: CommandShell::Cmd,
        description: "Te lleva directo a tu perfil usando %USERPROFILE%.",
        command: "cd /d %USERPROFILE%",
        example: "cd /d \"%USERPROFILE%\\Downloads\"",
        usage_note: "%USERPROFILE% evita tener que escribir C:\\Users\\TuNombre a mano.",
        keywords: "home inicio usuario perfil carpeta cmd userprofile",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Volver a la carpeta anterior",
        category: CommandCategory::Folders,
        shell: CommandShell::PowerShell,
        description: "Alterna de vuelta a la última carpeta que visitaste (PowerShell 7).",
        command: "cd -",
        example: "cd -",
        usage_note: "Ideal para saltar ida y vuelta entre dos carpetas de trabajo.",
        keywords: "anterior volver historial carpeta powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver árbol de carpetas",
        category: CommandCategory::Folders,
        shell: CommandShell::Cmd,
        description: "Muestra la estructura visual de subcarpetas y archivos.",
        command: "tree /f",
        example: "tree /f /a",
        usage_note: "Muestra un mapa visual de todo lo que hay dentro del proyecto actual.",
        keywords: "arbol estructura subcarpetas carpetas tree cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Abrir en el Explorador",
        category: CommandCategory::Folders,
        shell: CommandShell::Both,
        description: "Abre la carpeta actual en una ventana del Explorador de Windows.",
        command: "explorer .",
        example: "explorer .",
        usage_note: "El punto (.) significa 'esta carpeta'; útil para ver archivos con íconos.",
        keywords: "ventana explorador windows abrir carpeta",
        safe_to_run: true,
    },
    // --- ARCHIVOS ---
    QuickCommand {
        title: "Crear carpeta nueva",
        category: CommandCategory::Files,
        shell: CommandShell::Both,
        description: "Crea un directorio nuevo en la ubicación actual.",
        command: "mkdir ",
        example: "mkdir mi-proyecto",
        usage_note: "Crea la carpeta 'mi-proyecto' aquí; luego entra con cd mi-proyecto.",
        keywords: "nueva crear carpeta directorio folder md",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Crear archivo vacío",
        category: CommandCategory::Files,
        shell: CommandShell::PowerShell,
        description: "Crea un archivo nuevo usando el alias de New-Item.",
        command: "ni ",
        example: "ni notas.txt",
        usage_note: "Crea un archivo notas.txt vacío listo para editar.",
        keywords: "nuevo crear archivo touch file powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Crear archivo vacío",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Crea un archivo vacío rápidamente desde CMD.",
        command: "type nul > ",
        example: "type nul > notas.txt",
        usage_note: "Genera un archivo notas.txt de 0 bytes en la carpeta actual.",
        keywords: "nuevo crear archivo touch file cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Leer archivo de texto",
        category: CommandCategory::Files,
        shell: CommandShell::PowerShell,
        description: "Imprime el contenido completo de un archivo en la consola.",
        command: "cat ",
        example: "cat README.md",
        usage_note: "Lee archivos .txt, .md, .json o código sin abrir otro editor.",
        keywords: "leer ver mostrar contenido archivo texto powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Leer archivo de texto",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Muestra en pantalla el contenido de un archivo de texto.",
        command: "type ",
        example: "type README.md | more",
        usage_note: "Añade | more si el archivo es largo para leerlo página por página.",
        keywords: "leer ver mostrar contenido archivo texto cat cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Copiar archivo o carpeta",
        category: CommandCategory::Files,
        shell: CommandShell::PowerShell,
        description: "Copia archivos o carpetas completas (añade -r para carpetas).",
        command: "cp -r ",
        example: "cp -r src src_backup",
        usage_note: "Duplica toda la carpeta src dentro de src_backup como respaldo.",
        keywords: "duplicar copiar respaldo backup copy powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Copiar un archivo",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Copia un archivo a otro nombre o carpeta en CMD.",
        command: "copy ",
        example: "copy notas.txt notas_backup.txt",
        usage_note: "Crea una copia exacta de notas.txt llamada notas_backup.txt.",
        keywords: "duplicar copiar respaldo backup archivo cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Copiar carpeta completa",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Copia una carpeta entera con todas sus subcarpetas (/e /i).",
        command: "xcopy /e /i ",
        example: "xcopy /e /i src src_backup",
        usage_note: "/e incluye carpetas vacías y /i crea el destino automáticamente.",
        keywords: "duplicar copiar carpeta recursivo respaldo xcopy cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Mover o renombrar",
        category: CommandCategory::Files,
        shell: CommandShell::PowerShell,
        description: "Cambia de lugar o renombra un archivo o carpeta.",
        command: "mv ",
        example: "mv borrador.txt final.txt",
        usage_note: "Si el destino es un nombre nuevo lo renombra; si es carpeta lo mueve.",
        keywords: "mover renombrar rename move archivo powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Mover archivo o carpeta",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Mueve un archivo o directorio a otra ubicación en CMD.",
        command: "move ",
        example: "move reporte.txt Documentos\\",
        usage_note: "Traslada reporte.txt adentro de la subcarpeta Documentos.",
        keywords: "mover trasladar move archivo carpeta cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Renombrar archivo o carpeta",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Cambia el nombre de un archivo o carpeta en CMD.",
        command: "ren ",
        example: "ren viejo.txt nuevo.txt",
        usage_note: "Cambia el nombre en el mismo lugar sin mover el archivo.",
        keywords: "renombrar rename cambiar nombre archivo cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Borrar un archivo",
        category: CommandCategory::Files,
        shell: CommandShell::PowerShell,
        description: "Elimina un archivo permanentemente (no pasa por la Papelera).",
        command: "rm ",
        example: "rm temp.log",
        usage_note: "Cuidado: borra el archivo de inmediato sin enviarlo a la Papelera.",
        keywords: "eliminar borrar quitar delete remove archivo papelera powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Borrar un archivo",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Elimina un archivo permanentemente (no pasa por la Papelera).",
        command: "del ",
        example: "del temp.log",
        usage_note: "Puedes usar comodines como del *.tmp para limpiar temporales.",
        keywords: "eliminar borrar quitar delete remove archivo papelera cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Borrar carpeta completa",
        category: CommandCategory::Files,
        shell: CommandShell::PowerShell,
        description: "Elimina una carpeta y todo su contenido de forma forzada.",
        command: "rm -r -fo ",
        example: "rm -r -fo dist",
        usage_note: "Útil para limpiar carpetas de compilación como dist o node_modules.",
        keywords: "eliminar borrar carpeta recursivo delete folder powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Borrar carpeta completa",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Elimina una carpeta y todo su contenido sin preguntar (/s /q).",
        command: "rmdir /s /q ",
        example: "rmdir /s /q dist",
        usage_note: "/s borra subcarpetas y /q evita la confirmación (irreversible).",
        keywords: "eliminar borrar carpeta recursivo delete folder rd rmdir cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Buscar archivos por nombre",
        category: CommandCategory::Files,
        shell: CommandShell::PowerShell,
        description: "Busca archivos en la carpeta actual y todas sus subcarpetas.",
        command: "ls -r -Filter *.",
        example: "ls -r -Filter *.json",
        usage_note: "Encuentra todos los archivos .json aunque estén en subcarpetas.",
        keywords: "buscar encontrar filtrar extension find search powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Buscar archivos por nombre",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Busca recursivamente archivos que coincidan con un patrón en CMD.",
        command: "dir /s /b *.",
        example: "dir /s /b *.json",
        usage_note: "Muestra la ruta exacta de cada archivo .json encontrado abajo.",
        keywords: "buscar encontrar filtrar extension find search dir cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Buscar texto dentro de archivos",
        category: CommandCategory::Files,
        shell: CommandShell::PowerShell,
        description: "Encuentra líneas que contengan una palabra (como grep).",
        command: "sls \"texto\" *.*",
        example: "sls \"TODO\" *.rs",
        usage_note: "Muestra archivo, número de línea y texto donde aparece 'TODO'.",
        keywords: "grep texto palabra contenido buscar select-string powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Buscar texto dentro de archivos",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Busca una palabra dentro de archivos y subcarpetas (como grep en CMD).",
        command: "findstr /s /i \"texto\" *.*",
        example: "findstr /s /i \"TODO\" *.txt",
        usage_note: "/s busca en subcarpetas e /i ignora mayúsculas y minúsculas.",
        keywords: "grep texto palabra contenido buscar findstr cmd",
        safe_to_run: false,
    },
    // --- INSTALAR (WINGET — funciona igual en PowerShell y CMD) ---
    QuickCommand {
        title: "Buscar programa con winget",
        category: CommandCategory::Install,
        shell: CommandShell::Both,
        description: "Busca aplicaciones instalables en el catálogo oficial de Windows.",
        command: "winget search ",
        example: "winget search \"visual studio code\"",
        usage_note: "Te muestra el ID exacto del programa para instalarlo con winget install.",
        keywords: "instalar buscar programa app tienda software winget",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Instalar programa con winget",
        category: CommandCategory::Install,
        shell: CommandShell::Both,
        description: "Descarga e instala un programa directamente desde la terminal.",
        command: "winget install ",
        example: "winget install Git.Git",
        usage_note: "Descarga e instala Git automáticamente sin abrir el navegador.",
        keywords: "instalar bajar descargar app programa winget",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Instalar PowerShell 7",
        category: CommandCategory::Install,
        shell: CommandShell::Both,
        description: "Instala la versión moderna y rápida de PowerShell (pwsh).",
        command: "winget install Microsoft.PowerShell",
        example: "winget install Microsoft.PowerShell",
        usage_note: "Recomendado en Windows: añade mejores colores, velocidad y cd -.",
        keywords: "pwsh powershell instalar actualizar",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Instalar Node.js LTS",
        category: CommandCategory::Install,
        shell: CommandShell::Both,
        description: "Instala Node.js y npm (necesario para Gemini CLI y herramientas JS).",
        command: "winget install OpenJS.NodeJS.LTS",
        example: "winget install OpenJS.NodeJS.LTS",
        usage_note: "Tras instalarlo abre una pestaña nueva y verifica con node -v.",
        keywords: "node npm javascript instalar winget",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver programas instalados",
        category: CommandCategory::Install,
        shell: CommandShell::Both,
        description: "Lista las aplicaciones instaladas detectadas por winget.",
        command: "winget list",
        example: "winget list python",
        usage_note: "Añade un nombre al final (ej. python) para ver si ya lo tienes instalado.",
        keywords: "apps programas instalados inventario winget",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver actualizaciones pendientes",
        category: CommandCategory::Install,
        shell: CommandShell::Both,
        description: "Muestra qué programas tienen una versión más nueva disponible.",
        command: "winget upgrade",
        example: "winget upgrade",
        usage_note: "Solo consulta y muestra la lista; no cambia nada hasta que confirmes.",
        keywords: "actualizar update upgrade apps winget",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Actualizar todos los programas",
        category: CommandCategory::Install,
        shell: CommandShell::Both,
        description: "Actualiza de golpe todas las aplicaciones gestionadas por winget.",
        command: "winget upgrade --all",
        example: "winget upgrade --all",
        usage_note: "Mantiene todas tus herramientas de desarrollo al día con un comando.",
        keywords: "actualizar todo upgrade all winget",
        safe_to_run: false,
    },
    // --- GIT (funciona igual en PowerShell y CMD) ---
    QuickCommand {
        title: "Estado del repositorio",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Muestra archivos modificados, nuevos y rama actual en Git.",
        command: "git status",
        example: "git status",
        usage_note: "Úsalo antes de hacer commit para ver qué archivos cambiaron.",
        keywords: "git cambios estado rama status",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Preparar todos los cambios",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Agrega todos los archivos modificados al siguiente commit.",
        command: "git add .",
        example: "git add src\\app.rs",
        usage_note: "Con punto (.) agregas todo; también puedes pasar un solo archivo.",
        keywords: "git stage agregar cambios",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Guardar commit",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Guarda una foto de los cambios preparados con un mensaje.",
        command: "git commit -m \"\"",
        example: "git commit -m \"feat: nueva pantalla\"",
        usage_note: "Escribe un resumen corto dentro de las comillas describiendo tu cambio.",
        keywords: "git guardar confirmar commit mensaje",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Subir cambios a GitHub",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Envía tus commits locales al repositorio remoto.",
        command: "git push",
        example: "git push origin main",
        usage_note: "Publica tus commits locales en la rama main de GitHub.",
        keywords: "git subir publicar github push",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Descargar últimos cambios",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Trae y fusiona los cambios más recientes desde GitHub.",
        command: "git pull",
        example: "git pull origin main",
        usage_note: "Sincroniza tu carpeta local antes de empezar a editar código.",
        keywords: "git bajar actualizar descargar pull",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver últimos 10 commits",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Muestra el historial compacto de commits recientes.",
        command: "git log --oneline -n 10",
        example: "git log --oneline -n 10",
        usage_note: "Cada línea muestra el código corto (hash) y título del commit.",
        keywords: "git historial log commits",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Clonar repositorio",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Descarga un proyecto completo desde GitHub a una carpeta nueva.",
        command: "git clone ",
        example: "git clone https://github.com/usuario/proyecto.git",
        usage_note: "Crea automáticamente la carpeta del proyecto con todo su historial.",
        keywords: "git clonar bajar descargar github repo clone",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Iniciar Git en esta carpeta",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Convierte la carpeta actual en un nuevo repositorio de Git.",
        command: "git init",
        example: "git init",
        usage_note: "Úsalo una vez al comenzar un proyecto nuevo desde cero.",
        keywords: "git iniciar crear nuevo repositorio init",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver ramas disponibles",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Lista tus ramas locales y marca con * la rama actual.",
        command: "git branch",
        example: "git branch -a",
        usage_note: "Añade -a para ver también las ramas remotas de GitHub.",
        keywords: "git ramas branch listar ver",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Crear y entrar a nueva rama",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Crea una rama nueva y cambia a ella inmediatamente.",
        command: "git checkout -b ",
        example: "git checkout -b feat/nueva-vista",
        usage_note: "Ideal para probar mejoras sin tocar la rama principal (main).",
        keywords: "git nueva rama crear cambiar checkout branch",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Cambiar de rama",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Salta a otra rama existente en tu repositorio.",
        command: "git switch ",
        example: "git switch main",
        usage_note: "Es la forma moderna y más segura de moverte entre ramas.",
        keywords: "git cambiar rama moverse switch checkout main",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver cambios línea por línea",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Muestra exactamente qué líneas editaste antes de hacer commit.",
        command: "git diff",
        example: "git diff --stat",
        usage_note: "Con --stat ves el resumen por archivo; sin banderas ves cada línea.",
        keywords: "git diferencias cambios diff revisar codigo",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Guardar cambios temporalmente",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Guarda tus cambios sin commitear en un cajón temporal (stash).",
        command: "git stash",
        example: "git stash push -m \"cambios en menu\"",
        usage_note: "Útil cuando necesitas cambiar de rama rápido sin hacer commit todavía.",
        keywords: "git guardar temporal stash pausar cambios",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Recuperar cambios guardados",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Devuelve a tu carpeta los últimos cambios guardados con stash.",
        command: "git stash pop",
        example: "git stash pop",
        usage_note: "Restaura tu trabajo pendiente y lo saca de la lista de stash.",
        keywords: "git recuperar restaurar stash pop volver",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Descartar cambios de archivo",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Revierte un archivo modificado al estado del último commit.",
        command: "git restore ",
        example: "git restore src\\app.rs",
        usage_note: "Cuidado: borra tus ediciones locales no guardadas en ese archivo.",
        keywords: "git descartar revertir deshacer restore archivo",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Fusionar otra rama aquí",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Integra los commits de otra rama dentro de tu rama actual.",
        command: "git merge ",
        example: "git merge feat/nueva-vista",
        usage_note: "Ponte primero en main (git switch main) y luego fusiona tu rama.",
        keywords: "git fusionar unir combinar ramas merge",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver remotos configurados",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Muestra las URLs de GitHub conectadas (origin) al repositorio.",
        command: "git remote -v",
        example: "git remote -v",
        usage_note: "Confirma a qué repositorio de GitHub apunta git push y git pull.",
        keywords: "git remoto origin url github remote",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Consultar novedades remotas",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Descarga info de ramas y commits nuevos sin tocar tus archivos.",
        command: "git fetch --all",
        example: "git fetch --all",
        usage_note: "A diferencia de git pull, no modifica ni fusiona tu carpeta actual.",
        keywords: "git consultar descargar ramas fetch remoto",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Deshacer último commit",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Anula el último commit pero conserva todos tus cambios editados.",
        command: "git reset --soft HEAD~1",
        example: "git reset --soft HEAD~1",
        usage_note: "Perfecto si te equivocaste de mensaje o faltó agregar un archivo.",
        keywords: "git deshacer anular ultimo commit reset soft",
        safe_to_run: false,
    },
    // --- SISTEMA ---
    QuickCommand {
        title: "Limpiar pantalla",
        category: CommandCategory::System,
        shell: CommandShell::Both,
        description: "Borra el texto visible de la consola para empezar limpio.",
        command: "cls",
        example: "cls",
        usage_note: "También alinea el cursor si un programa dejó la pantalla desordenada.",
        keywords: "limpiar clear borrar pantalla consola",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver procesos activos",
        category: CommandCategory::System,
        shell: CommandShell::PowerShell,
        description: "Muestra los programas en ejecución y su consumo de memoria.",
        command: "ps",
        example: "ps node",
        usage_note: "Escribe ps node o ps chrome para filtrar un programa específico.",
        keywords: "procesos tareas ram cpu get-process powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver procesos activos",
        category: CommandCategory::System,
        shell: CommandShell::Cmd,
        description: "Lista todos los programas en ejecución y su PID en CMD.",
        command: "tasklist",
        example: "tasklist | findstr /i node",
        usage_note: "Combínalo con findstr para ubicar rápido si node o python está corriendo.",
        keywords: "procesos tareas ram cpu tasklist pid cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Cerrar proceso bloqueado",
        category: CommandCategory::System,
        shell: CommandShell::PowerShell,
        description: "Detiene a la fuerza un programa por su nombre.",
        command: "kill -Name ",
        example: "kill -Name node",
        usage_note: "Cierra todos los procesos llamados node si un servidor quedó trabado.",
        keywords: "matar cerrar detener proceso colgado stop-process powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Cerrar proceso bloqueado",
        category: CommandCategory::System,
        shell: CommandShell::Cmd,
        description: "Finaliza a la fuerza un programa por nombre de ejecutable (.exe).",
        command: "taskkill /f /im ",
        example: "taskkill /f /im node.exe",
        usage_note: "Incluye .exe al final; /f fuerza el cierre inmediato.",
        keywords: "matar cerrar detener proceso colgado taskkill cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver dirección IP y red",
        category: CommandCategory::System,
        shell: CommandShell::Both,
        description: "Muestra tus adaptadores de red e IP local en Windows.",
        command: "ipconfig",
        example: "ipconfig /all",
        usage_note: "Busca 'Dirección IPv4' para compartir tu servidor local en tu Wi-Fi.",
        keywords: "red wifi internet ip network",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver variables de entorno",
        category: CommandCategory::System,
        shell: CommandShell::Cmd,
        description: "Muestra PATH y todas las variables activas de tu sesión CMD.",
        command: "set",
        example: "set PATH",
        usage_note: "Útil para confirmar si una herramienta (como agy o node) está en PATH.",
        keywords: "variables entorno path env set cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver historial de comandos",
        category: CommandCategory::System,
        shell: CommandShell::PowerShell,
        description: "Lista los comandos que has ejecutado en esta sesión.",
        command: "history",
        example: "history",
        usage_note: "Muestra todo lo que ejecutaste hoy para reutilizar comandos largos.",
        keywords: "historial anteriores comandos usados powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver historial de comandos",
        category: CommandCategory::System,
        shell: CommandShell::Cmd,
        description: "Muestra los comandos ejecutados en la sesión actual de CMD.",
        command: "doskey /history",
        example: "doskey /history",
        usage_note: "En CMD también puedes pulsar F7 para elegir del historial con flechas.",
        keywords: "historial anteriores comandos usados doskey cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver información del sistema",
        category: CommandCategory::System,
        shell: CommandShell::Cmd,
        description: "Muestra versión de Windows, RAM, procesador y red.",
        command: "systeminfo",
        example: "systeminfo | findstr /B /C:\"OS\"",
        usage_note: "Muestra un resumen técnico completo de tu PC con Windows.",
        keywords: "sistema windows ram pc especificaciones systeminfo cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver ejemplos oficiales de ayuda",
        category: CommandCategory::System,
        shell: CommandShell::PowerShell,
        description: "Muestra ejemplos reales de cualquier comando de PowerShell.",
        command: "Get-Help ",
        example: "Get-Help Copy-Item -Examples",
        usage_note: "Cambia Copy-Item por cualquier comando para ver ejemplos de Microsoft.",
        keywords: "ayuda manual ejemplos documentacion help powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ayuda de un comando CMD",
        category: CommandCategory::System,
        shell: CommandShell::Cmd,
        description: "Muestra la documentación y opciones de cualquier comando CMD.",
        command: "help ",
        example: "help xcopy",
        usage_note: "También funciona escribir el comando seguido de /? (ej. dir /?).",
        keywords: "ayuda manual opciones documentacion help cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Listar alias de PowerShell",
        category: CommandCategory::System,
        shell: CommandShell::PowerShell,
        description: "Muestra todos los atajos cortos (como ls, cp, mv, rm).",
        command: "Get-Alias",
        example: "Get-Alias ls",
        usage_note: "Descubre a qué comando largo equivale cada atajo corto.",
        keywords: "alias atajos equivalencias comandos powershell",
        safe_to_run: true,
    },
    // --- IA / AGENTES ---
    QuickCommand {
        title: "Iniciar Antigravity CLI (agy)",
        category: CommandCategory::Agents,
        shell: CommandShell::Both,
        description: "Abre el agente oficial Antigravity CLI en la carpeta actual.",
        command: "agy",
        example: "agy",
        usage_note: "Entra primero a la carpeta de tu proyecto y corre agy ahí.",
        keywords: "ia agente google antigravity agy cli chat",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver versión de Antigravity CLI",
        category: CommandCategory::Agents,
        shell: CommandShell::Both,
        description: "Comprueba que agy está en tu PATH y muestra su versión.",
        command: "agy --version",
        example: "agy --version",
        usage_note: "Si responde con un número de versión, agy ya quedó listo para usar.",
        keywords: "version agy antigravity verificar comprobar",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ubicar ejecutable de agy",
        category: CommandCategory::Agents,
        shell: CommandShell::Cmd,
        description: "Verifica desde qué carpeta del PATH se está ejecutando agy.",
        command: "where agy",
        example: "where agy",
        usage_note: "Imprime la ruta exacta de agy.exe (ej. AppData\\Local\\agy\\bin\\agy.exe).",
        keywords: "donde ruta path ejecutable where agy cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Instalar / actualizar Antigravity CLI",
        category: CommandCategory::Agents,
        shell: CommandShell::PowerShell,
        description: "Descarga e instala la última versión de agy en PowerShell.",
        command: "irm https://antigravity.google/cli/install.ps1 | iex",
        example: "irm https://antigravity.google/cli/install.ps1 | iex",
        usage_note: "Puede tardar unos segundos descargando; al terminar abre una pestaña nueva.",
        keywords: "instalar actualizar antigravity agy cli powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Instalar / actualizar Antigravity CLI",
        category: CommandCategory::Agents,
        shell: CommandShell::Cmd,
        description: "Descarga y ejecuta el instalador oficial de agy para CMD.",
        command: "curl -fsSL https://antigravity.google/cli/install.cmd -o install.cmd && install.cmd && del install.cmd",
        example: "curl -fsSL https://antigravity.google/cli/install.cmd -o install.cmd && install.cmd && del install.cmd",
        usage_note: "Baja el script, instala agy.exe y borra el instalador temporal al final.",
        keywords: "instalar actualizar antigravity agy cli cmd curl",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Iniciar Gemini CLI",
        category: CommandCategory::Agents,
        shell: CommandShell::Both,
        description: "Abre una sesión interactiva de Gemini CLI en la carpeta actual.",
        command: "gemini",
        example: "gemini",
        usage_note: "Inicia el chat de Gemini con contexto de los archivos de esta carpeta.",
        keywords: "ia agente google gemini cli chat",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Instalar Gemini CLI",
        category: CommandCategory::Agents,
        shell: CommandShell::Both,
        description: "Instala globalmente Gemini CLI usando npm (requiere Node.js).",
        command: "npm install -g @google/gemini-cli",
        example: "npm install -g @google/gemini-cli",
        usage_note: "Solo necesitas correrlo una vez; luego podrás usar 'gemini' en cualquier carpeta.",
        keywords: "instalar gemini cli npm google agente ia",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Actualizar Gemini CLI",
        category: CommandCategory::Agents,
        shell: CommandShell::Both,
        description: "Actualiza Gemini CLI a la última versión publicada en npm.",
        command: "npm update -g @google/gemini-cli",
        example: "npm update -g @google/gemini-cli",
        usage_note: "Trae las últimas funciones y modelos soportados por Gemini CLI.",
        keywords: "actualizar update gemini cli npm",
        safe_to_run: false,
    },
];

pub fn filter_quick_commands(
    shell: CommandShellFilter,
    category: CommandCategory,
    query: &str,
) -> Vec<&'static QuickCommand> {
    let q = query.trim().to_lowercase();
    QUICK_COMMANDS
        .iter()
        .filter(|cmd| cmd.shell.matches_filter(shell))
        .filter(|cmd| category == CommandCategory::All || cmd.category == category)
        .filter(|cmd| {
            if q.is_empty() {
                return true;
            }
            cmd.title.to_lowercase().contains(&q)
                || cmd.description.to_lowercase().contains(&q)
                || cmd.command.to_lowercase().contains(&q)
                || cmd.example.to_lowercase().contains(&q)
                || cmd.usage_note.to_lowercase().contains(&q)
                || cmd.keywords.to_lowercase().contains(&q)
                || cmd.category.label_es().to_lowercase().contains(&q)
                || cmd.shell.badge().to_lowercase().contains(&q)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_commands_by_shell_category_and_spanish_query() {
        let all = filter_quick_commands(CommandShellFilter::All, CommandCategory::All, "");
        assert!(all.len() >= 50);

        let ps_only =
            filter_quick_commands(CommandShellFilter::PowerShell, CommandCategory::All, "");
        assert!(ps_only.iter().any(|c| c.command == "pwd"));
        assert!(!ps_only.iter().any(|c| c.command == "tasklist"));

        let cmd_only = filter_quick_commands(CommandShellFilter::Cmd, CommandCategory::All, "");
        assert!(cmd_only.iter().any(|c| c.command == "dir"));
        assert!(cmd_only.iter().any(|c| c.command == "tasklist"));
        assert!(cmd_only.iter().any(|c| c.command.starts_with("findstr")));
        assert!(!cmd_only.iter().any(|c| c.command == "pwd"));

        let install =
            filter_quick_commands(CommandShellFilter::Cmd, CommandCategory::Install, "winget");
        assert!(!install.is_empty());
        assert!(install.iter().all(|c| c.category == CommandCategory::Install));

        let by_keyword =
            filter_quick_commands(CommandShellFilter::Cmd, CommandCategory::All, "papelera");
        assert!(by_keyword.iter().any(|c| c.command.starts_with("del")));
    }

    #[test]
    fn every_quick_command_has_usage_example_and_note() {
        for cmd in QUICK_COMMANDS {
            assert!(!cmd.example.trim().is_empty(), "falta ejemplo en {}", cmd.title);
            assert!(
                !cmd.usage_note.trim().is_empty(),
                "falta nota de uso en {}",
                cmd.title
            );
        }
    }

    #[test]
    fn builds_cd_command_without_typing_base_user_directory() {
        let base = Path::new("/Users/JOEL LUGO/Downloads");

        // Subcarpeta simple en PowerShell y CMD
        let ps = build_cd_command(base, "waston-windows-x86_64", false);
        assert!(ps.starts_with("cd \""));
        assert!(ps.contains("JOEL LUGO"));
        assert!(ps.contains("waston-windows-x86_64"));

        let cmd = build_cd_command(base, "waston-windows-x86_64", true);
        assert!(cmd.starts_with("cd /d \""));
        assert!(cmd.contains("waston-windows-x86_64"));

        // Subcarpeta vacía salta directo al directorio base
        assert_eq!(
            build_cd_command(base, "", true),
            "cd /d \"/Users/JOEL LUGO/Downloads\""
        );

        // Ruta absoluta explícita con unidad de Windows se respeta sin duplicar base
        assert_eq!(
            build_cd_command(base, "D:\\Proyectos\\app", true),
            "cd /d \"D:\\Proyectos\\app\""
        );
    }

    #[test]
    fn destructive_commands_are_never_marked_safe_to_run() {
        let git_cmds = filter_quick_commands(CommandShellFilter::All, CommandCategory::Git, "");
        assert!(git_cmds.len() >= 18);
        assert!(git_cmds.iter().any(|c| c.command.starts_with("git clone")));
        assert!(git_cmds.iter().any(|c| c.command.starts_with("git branch")));
        assert!(git_cmds.iter().any(|c| c.command.starts_with("git stash")));
        assert!(git_cmds.iter().any(|c| c.command.starts_with("git diff")));

        for cmd in QUICK_COMMANDS {
            let trimmed = cmd.command.trim();
            if trimmed.starts_with("rm")
                || trimmed.starts_with("del")
                || trimmed.starts_with("rmdir")
                || trimmed.starts_with("kill")
                || trimmed.starts_with("taskkill")
                || trimmed.starts_with("git push")
                || trimmed.starts_with("git reset")
                || trimmed.starts_with("git restore")
                || trimmed.starts_with("git merge")
                || trimmed.starts_with("git stash")
                || cmd.command.ends_with(' ')
            {
                assert!(
                    !cmd.safe_to_run,
                    "el comando '{}' no debería ser safe_to_run",
                    cmd.command
                );
            }
        }
    }
}

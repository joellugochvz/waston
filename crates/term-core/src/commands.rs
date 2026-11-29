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
        keywords: "ruta directorio donde estoy path folder carpeta cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Listar contenido",
        category: CommandCategory::Folders,
        shell: CommandShell::PowerShell,
        description: "Muestra todos los archivos y subcarpetas de la carpeta actual.",
        command: "ls",
        example: "ls",
        keywords: "dir listar ver archivos carpetas folder powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Listar contenido",
        category: CommandCategory::Folders,
        shell: CommandShell::Cmd,
        description: "Muestra todos los archivos y subcarpetas de la carpeta actual.",
        command: "dir",
        example: "dir",
        keywords: "dir ls listar ver archivos carpetas folder cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Entrar a una carpeta",
        category: CommandCategory::Folders,
        shell: CommandShell::Both,
        description: "Cambia de directorio (usa comillas si el nombre tiene espacios).",
        command: "cd ",
        example: "cd \"Mis Documentos\"",
        keywords: "ir entrar cambiar carpeta directorio folder cd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Cambiar de disco y carpeta",
        category: CommandCategory::Folders,
        shell: CommandShell::Cmd,
        description: "En CMD usa /d para cambiar a otra unidad (por ejemplo de C: a D:).",
        command: "cd /d ",
        example: "cd /d D:\\Proyectos",
        keywords: "unidad disco letra cambiar carpeta d: c: cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Subir una carpeta atrás",
        category: CommandCategory::Folders,
        shell: CommandShell::Both,
        description: "Regresa a la carpeta padre inmediatamente superior.",
        command: "cd ..",
        example: "cd ..",
        keywords: "volver atras subir padre carpeta",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ir a tu carpeta de usuario",
        category: CommandCategory::Folders,
        shell: CommandShell::PowerShell,
        description: "Te lleva directo a C:\\Users\\TuNombre.",
        command: "cd ~",
        example: "cd ~",
        keywords: "home inicio usuario perfil carpeta powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ir a tu carpeta de usuario",
        category: CommandCategory::Folders,
        shell: CommandShell::Cmd,
        description: "Te lleva directo a C:\\Users\\TuNombre usando %USERPROFILE%.",
        command: "cd /d %USERPROFILE%",
        example: "cd /d %USERPROFILE%",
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
        keywords: "anterior volver historial carpeta powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver árbol de carpetas",
        category: CommandCategory::Folders,
        shell: CommandShell::Cmd,
        description: "Muestra la estructura visual de subcarpetas y archivos.",
        command: "tree /f",
        example: "tree /f",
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
        keywords: "leer ver mostrar contenido archivo texto powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Leer archivo de texto",
        category: CommandCategory::Files,
        shell: CommandShell::Cmd,
        description: "Muestra en pantalla el contenido de un archivo de texto.",
        command: "type ",
        example: "type README.md",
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
        keywords: "duplicar copiar carpeta recursivo respaldo xcopy cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Mover o renombrar",
        category: CommandCategory::Files,
        shell: CommandShell::PowerShell,
        description: "Cambia de lugar o renombra un archivo o carpeta.",
        command: "mv ",
        example: "mv viejo.txt nuevo.txt",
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
        example: "winget search vscode",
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
        keywords: "node npm javascript instalar winget",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver programas instalados",
        category: CommandCategory::Install,
        shell: CommandShell::Both,
        description: "Lista las aplicaciones instaladas detectadas por winget.",
        command: "winget list",
        example: "winget list",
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
        keywords: "git cambios estado rama status",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Preparar todos los cambios",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Agrega todos los archivos modificados al siguiente commit.",
        command: "git add .",
        example: "git add .",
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
        keywords: "git guardar confirmar commit mensaje",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Subir cambios a GitHub",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Envía tus commits locales al repositorio remoto.",
        command: "git push",
        example: "git push",
        keywords: "git subir publicar github push",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Descargar últimos cambios",
        category: CommandCategory::Git,
        shell: CommandShell::Both,
        description: "Trae y fusiona los cambios más recientes desde GitHub.",
        command: "git pull",
        example: "git pull",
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
        keywords: "git historial log commits",
        safe_to_run: true,
    },
    // --- SISTEMA ---
    QuickCommand {
        title: "Limpiar pantalla",
        category: CommandCategory::System,
        shell: CommandShell::Both,
        description: "Borra el texto visible de la consola para empezar limpio.",
        command: "cls",
        example: "cls",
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
        keywords: "procesos tareas ram cpu get-process powershell",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver procesos activos",
        category: CommandCategory::System,
        shell: CommandShell::Cmd,
        description: "Lista todos los programas en ejecución y su PID en CMD.",
        command: "tasklist",
        example: "tasklist",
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
        keywords: "matar cerrar detener proceso colgado taskkill cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver dirección IP y red",
        category: CommandCategory::System,
        shell: CommandShell::Both,
        description: "Muestra tus adaptadores de red e IP local en Windows.",
        command: "ipconfig",
        example: "ipconfig",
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
        keywords: "historial anteriores comandos usados doskey cmd",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver información del sistema",
        category: CommandCategory::System,
        shell: CommandShell::Cmd,
        description: "Muestra versión de Windows, RAM, procesador y red.",
        command: "systeminfo",
        example: "systeminfo",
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
        keywords: "ayuda manual opciones documentacion help cmd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Listar alias de PowerShell",
        category: CommandCategory::System,
        shell: CommandShell::PowerShell,
        description: "Muestra todos los atajos cortos (como ls, cp, mv, rm).",
        command: "Get-Alias",
        example: "Get-Alias",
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
    fn destructive_commands_are_never_marked_safe_to_run() {
        for cmd in QUICK_COMMANDS {
            let trimmed = cmd.command.trim();
            if trimmed.starts_with("rm")
                || trimmed.starts_with("del")
                || trimmed.starts_with("rmdir")
                || trimmed.starts_with("kill")
                || trimmed.starts_with("taskkill")
                || trimmed.starts_with("git push")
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

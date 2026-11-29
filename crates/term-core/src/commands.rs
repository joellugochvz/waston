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
        description: "Muestra en qué carpeta te encuentras ahora mismo.",
        command: "pwd",
        example: "pwd",
        keywords: "ruta directorio donde estoy path folder carpeta",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Listar contenido",
        category: CommandCategory::Folders,
        description: "Muestra todos los archivos y subcarpetas de la carpeta actual.",
        command: "ls",
        example: "ls",
        keywords: "dir listar ver archivos carpetas folder",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Entrar a una carpeta",
        category: CommandCategory::Folders,
        description: "Cambia de directorio (usa comillas si el nombre tiene espacios).",
        command: "cd ",
        example: "cd \"Mis Documentos\"",
        keywords: "ir entrar cambiar carpeta directorio folder cd",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Subir una carpeta atrás",
        category: CommandCategory::Folders,
        description: "Regresa a la carpeta padre inmediatamente superior.",
        command: "cd ..",
        example: "cd ..",
        keywords: "volver atras subir padre carpeta",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ir a tu carpeta de usuario",
        category: CommandCategory::Folders,
        description: "Te lleva directo a C:\\Users\\TuNombre.",
        command: "cd ~",
        example: "cd ~",
        keywords: "home inicio usuario perfil carpeta",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Volver a la carpeta anterior",
        category: CommandCategory::Folders,
        description: "Alterna de vuelta a la última carpeta que visitaste (PowerShell 7).",
        command: "cd -",
        example: "cd -",
        keywords: "anterior volver historial carpeta",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Abrir en el Explorador",
        category: CommandCategory::Folders,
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
        description: "Crea un directorio nuevo en la ubicación actual.",
        command: "mkdir ",
        example: "mkdir mi-proyecto",
        keywords: "nueva crear carpeta directorio folder",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Crear archivo vacío",
        category: CommandCategory::Files,
        description: "Crea un archivo nuevo usando el alias de New-Item.",
        command: "ni ",
        example: "ni notas.txt",
        keywords: "nuevo crear archivo touch file",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Leer archivo de texto",
        category: CommandCategory::Files,
        description: "Imprime el contenido completo de un archivo en la consola.",
        command: "cat ",
        example: "cat README.md",
        keywords: "leer ver mostrar contenido archivo texto",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Copiar archivo o carpeta",
        category: CommandCategory::Files,
        description: "Copia archivos o carpetas completas (añade -r para carpetas).",
        command: "cp -r ",
        example: "cp -r src src_backup",
        keywords: "duplicar copiar respaldo backup copy",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Mover o renombrar",
        category: CommandCategory::Files,
        description: "Cambia de lugar o renombra un archivo o carpeta.",
        command: "mv ",
        example: "mv viejo.txt nuevo.txt",
        keywords: "mover renombrar rename move archivo",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Borrar un archivo",
        category: CommandCategory::Files,
        description: "Elimina un archivo permanentemente (no pasa por la Papelera).",
        command: "rm ",
        example: "rm temp.log",
        keywords: "eliminar borrar quitar delete remove archivo",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Borrar carpeta completa",
        category: CommandCategory::Files,
        description: "Elimina una carpeta y todo su contenido de forma forzada.",
        command: "rm -r -fo ",
        example: "rm -r -fo dist",
        keywords: "eliminar borrar carpeta recursivo delete folder",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Buscar archivos por nombre",
        category: CommandCategory::Files,
        description: "Busca archivos en la carpeta actual y todas sus subcarpetas.",
        command: "ls -r -Filter *.",
        example: "ls -r -Filter *.json",
        keywords: "buscar encontrar filtrar extension find search",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Buscar texto dentro de archivos",
        category: CommandCategory::Files,
        description: "Encuentra líneas que contengan una palabra (como grep).",
        command: "sls \"texto\" *.*",
        example: "sls \"TODO\" *.rs",
        keywords: "grep texto palabra contenido buscar select-string",
        safe_to_run: false,
    },
    // --- INSTALAR (WINGET) ---
    QuickCommand {
        title: "Buscar programa con winget",
        category: CommandCategory::Install,
        description: "Busca aplicaciones instalables en el catálogo oficial de Windows.",
        command: "winget search ",
        example: "winget search vscode",
        keywords: "instalar buscar programa app tienda software winget",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Instalar programa con winget",
        category: CommandCategory::Install,
        description: "Descarga e instala un programa directamente desde la terminal.",
        command: "winget install ",
        example: "winget install Git.Git",
        keywords: "instalar bajar descargar app programa winget",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Instalar PowerShell 7",
        category: CommandCategory::Install,
        description: "Instala la versión moderna y rápida de PowerShell (pwsh).",
        command: "winget install Microsoft.PowerShell",
        example: "winget install Microsoft.PowerShell",
        keywords: "pwsh powershell instalar actualizar",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Instalar Node.js LTS",
        category: CommandCategory::Install,
        description: "Instala Node.js y npm (necesario para Gemini CLI y herramientas JS).",
        command: "winget install OpenJS.NodeJS.LTS",
        example: "winget install OpenJS.NodeJS.LTS",
        keywords: "node npm javascript instalar winget",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver programas instalados",
        category: CommandCategory::Install,
        description: "Lista las aplicaciones instaladas detectadas por winget.",
        command: "winget list",
        example: "winget list",
        keywords: "apps programas instalados inventario winget",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver actualizaciones pendientes",
        category: CommandCategory::Install,
        description: "Muestra qué programas tienen una versión más nueva disponible.",
        command: "winget upgrade",
        example: "winget upgrade",
        keywords: "actualizar update upgrade apps winget",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Actualizar todos los programas",
        category: CommandCategory::Install,
        description: "Actualiza de golpe todas las aplicaciones gestionadas por winget.",
        command: "winget upgrade --all",
        example: "winget upgrade --all",
        keywords: "actualizar todo upgrade all winget",
        safe_to_run: false,
    },
    // --- GIT ---
    QuickCommand {
        title: "Estado del repositorio",
        category: CommandCategory::Git,
        description: "Muestra archivos modificados, nuevos y rama actual en Git.",
        command: "git status",
        example: "git status",
        keywords: "git cambios estado rama status",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Preparar todos los cambios",
        category: CommandCategory::Git,
        description: "Agrega todos los archivos modificados al siguiente commit.",
        command: "git add .",
        example: "git add .",
        keywords: "git stage agregar cambios",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Guardar commit",
        category: CommandCategory::Git,
        description: "Guarda una foto de los cambios preparados con un mensaje.",
        command: "git commit -m \"\"",
        example: "git commit -m \"feat: nueva pantalla\"",
        keywords: "git guardar confirmar commit mensaje",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Subir cambios a GitHub",
        category: CommandCategory::Git,
        description: "Envía tus commits locales al repositorio remoto.",
        command: "git push",
        example: "git push",
        keywords: "git subir publicar github push",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Descargar últimos cambios",
        category: CommandCategory::Git,
        description: "Trae y fusiona los cambios más recientes desde GitHub.",
        command: "git pull",
        example: "git pull",
        keywords: "git bajar actualizar descargar pull",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver últimos 10 commits",
        category: CommandCategory::Git,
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
        description: "Borra el texto visible de la consola para empezar limpio.",
        command: "cls",
        example: "cls",
        keywords: "limpiar clear borrar pantalla consola",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver procesos activos",
        category: CommandCategory::System,
        description: "Muestra los programas en ejecución y su consumo de memoria.",
        command: "ps",
        example: "ps node",
        keywords: "procesos tareas ram cpu get-process",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Cerrar proceso bloqueado",
        category: CommandCategory::System,
        description: "Detiene a la fuerza un programa por su nombre.",
        command: "kill -Name ",
        example: "kill -Name node",
        keywords: "matar cerrar detener proceso colgado stop-process",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Ver dirección IP y red",
        category: CommandCategory::System,
        description: "Muestra tus adaptadores de red e IP local en Windows.",
        command: "ipconfig",
        example: "ipconfig",
        keywords: "red wifi internet ip network",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver historial de comandos",
        category: CommandCategory::System,
        description: "Lista los comandos que has ejecutado en esta sesión.",
        command: "history",
        example: "history",
        keywords: "historial anteriores comandos usados",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver ejemplos oficiales de ayuda",
        category: CommandCategory::System,
        description: "Muestra ejemplos reales de cualquier comando de PowerShell.",
        command: "Get-Help ",
        example: "Get-Help Copy-Item -Examples",
        keywords: "ayuda manual ejemplos documentacion help",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Listar alias de PowerShell",
        category: CommandCategory::System,
        description: "Muestra todos los atajos cortos (como ls, cp, mv, rm).",
        command: "Get-Alias",
        example: "Get-Alias",
        keywords: "alias atajos equivalencias comandos",
        safe_to_run: true,
    },
    // --- IA / AGENTES ---
    QuickCommand {
        title: "Iniciar Antigravity CLI (agy)",
        category: CommandCategory::Agents,
        description: "Abre el agente oficial Antigravity CLI en la carpeta actual.",
        command: "agy",
        example: "agy",
        keywords: "ia agente google antigravity agy cli chat",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Ver versión de Antigravity CLI",
        category: CommandCategory::Agents,
        description: "Comprueba que agy está en tu PATH y muestra su versión.",
        command: "agy --version",
        example: "agy --version",
        keywords: "version agy antigravity verificar comprobar",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Instalar / actualizar Antigravity CLI",
        category: CommandCategory::Agents,
        description: "Descarga e instala la última versión de agy en PowerShell.",
        command: "irm https://antigravity.google/cli/install.ps1 | iex",
        example: "irm https://antigravity.google/cli/install.ps1 | iex",
        keywords: "instalar actualizar antigravity agy cli powershell",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Iniciar Gemini CLI",
        category: CommandCategory::Agents,
        description: "Abre una sesión interactiva de Gemini CLI en la carpeta actual.",
        command: "gemini",
        example: "gemini",
        keywords: "ia agente google gemini cli chat",
        safe_to_run: true,
    },
    QuickCommand {
        title: "Instalar Gemini CLI",
        category: CommandCategory::Agents,
        description: "Instala globalmente Gemini CLI usando npm (requiere Node.js).",
        command: "npm install -g @google/gemini-cli",
        example: "npm install -g @google/gemini-cli",
        keywords: "instalar gemini cli npm google agente ia",
        safe_to_run: false,
    },
    QuickCommand {
        title: "Actualizar Gemini CLI",
        category: CommandCategory::Agents,
        description: "Actualiza Gemini CLI a la última versión publicada en npm.",
        command: "npm update -g @google/gemini-cli",
        example: "npm update -g @google/gemini-cli",
        keywords: "actualizar update gemini cli npm",
        safe_to_run: false,
    },
];

pub fn filter_quick_commands(
    category: CommandCategory,
    query: &str,
) -> Vec<&'static QuickCommand> {
    let q = query.trim().to_lowercase();
    QUICK_COMMANDS
        .iter()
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
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_commands_by_category_and_spanish_query() {
        let all = filter_quick_commands(CommandCategory::All, "");
        assert!(all.len() >= 30);

        let install = filter_quick_commands(CommandCategory::Install, "winget");
        assert!(!install.is_empty());
        assert!(install.iter().all(|c| c.category == CommandCategory::Install));

        let by_keyword = filter_quick_commands(CommandCategory::All, "papelera");
        assert!(by_keyword.iter().any(|c| c.command.starts_with("rm")));
    }

    #[test]
    fn destructive_commands_are_never_marked_safe_to_run() {
        for cmd in QUICK_COMMANDS {
            let trimmed = cmd.command.trim();
            if trimmed.starts_with("rm")
                || trimmed.starts_with("kill")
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

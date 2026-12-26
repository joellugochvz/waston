pub mod commands;
pub mod config;
pub mod detector;
pub mod emulator;
pub mod notify_os;
pub mod pty;
pub mod session;

pub use commands::{
    build_cd_command, filter_quick_commands, list_subfolders, resolve_target_dir, BaseFolderPreset,
    CommandCategory, CommandShell, CommandShellFilter, QuickCommand, QUICK_COMMANDS,
};
pub use config::{
    CustomCommand, CustomCommandShell, SavedTab, WastonConfig, CUSTOM_CATEGORY_PRESETS,
};
pub use detector::{AgentKind, SessionStatus};
pub use emulator::{
    RenderCell, RenderSnapshot, Rgb, SearchMatch, TerminalEmulator, DEFAULT_BG, DEFAULT_FG,
};
pub use pty::{
    available_shells, detect_default_shell, detect_project_name, resolve_shell_option, ShellKind,
    ShellOption,
};
pub use session::{PaneNode, SessionId, SessionManager, SessionSummary, TabItem, TerminalSession};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detector::{infer_session_status, is_idle_shell_prompt, looks_like_waiting_prompt};
    use std::time::Duration;

    #[test]
    fn terminal_emulator_renders_ansi_truecolor_and_title() {
        let mut emu = TerminalEmulator::new(80, 24);
        emu.feed_bytes(b"\x1b]0;Gemini CLI\x07\x1b[38;2;79;140;255mHola Waston\x07\x1b[0m\r\n");

        let (title, _) = emu.events_snapshot();
        assert_eq!(title.as_deref(), Some("Gemini CLI"));

        let snap = emu.snapshot();
        assert_eq!(snap.cells[0].ch, 'H');
        assert_eq!(snap.cells[0].fg, Rgb::new(79, 140, 255));
        assert!(snap.recent_lines.iter().any(|l| l.contains("Hola Waston")));

        // Verificar respuesta DSR (ESC[6n]) requerida por Windows ConPTY / PowerShell PSReadLine
        emu.feed_bytes(b"\x1b[6n");
        let replies = emu.take_pty_writes();
        assert!(
            replies.iter().any(|r| r.starts_with("\x1b[") && r.ends_with('R')),
            "debe responder al DSR ESC[6n] de ConPTY: {:?}",
            replies
        );
        // Verificar modo DECTCEM SHOW_CURSOR (ESC[?25l oculta, ESC[?25h muestra)
        emu.feed_bytes(b"\x1b[?25l");
        assert!(!emu.snapshot().cursor_visible);
        emu.feed_bytes(b"\x1b[?25h");
        assert!(emu.snapshot().cursor_visible);
    }

    #[test]
    fn status_detector_distinguishes_working_waiting_and_done() {
        assert!(looks_like_waiting_prompt("Allow once? [Y/n]"));
        assert!(looks_like_waiting_prompt("Approve tool execution?"));
        assert!(is_idle_shell_prompt("PS C:\\Users\\JOEL LUGO>"));
        assert!(is_idle_shell_prompt("C:\\Users\\JOEL LUGO>"));
        assert!(!is_idle_shell_prompt("PS C:\\Users\\JOEL> irm https://antigravity.google/cli/install.ps1 | iex"));

        assert_eq!(
            crate::detector::extract_cwd_from_prompt("PS D:\\Users\\JOEL LUGO\\Documents>"),
            Some(std::path::PathBuf::from("D:\\Users\\JOEL LUGO\\Documents"))
        );
        assert_eq!(
            crate::detector::extract_cwd_from_prompt("D:\\Users\\JOEL LUGO\\Documents\\Audacity> dir"),
            Some(std::path::PathBuf::from("D:\\Users\\JOEL LUGO\\Documents\\Audacity"))
        );
        assert_eq!(
            crate::detector::extract_cwd_from_prompt("antigravity@devbox:/tmp$ ls"),
            Some(std::path::PathBuf::from("/tmp"))
        );

        // Redibujado pasivo de ConPTY sin comando enviado ni subproceso NO debe disparar Working
        let (st_passive, _) = infer_session_status(
            false,
            false,
            false,
            Duration::from_millis(100),
            &["PS C:\\Users\\JOEL> echo hola".to_string()],
            None,
        );
        assert_eq!(st_passive, SessionStatus::Done);

        let (st_work, _) = infer_session_status(
            true,
            true,
            false,
            Duration::from_millis(500),
            &["Analizando archivos...".to_string()],
            None,
        );
        assert_eq!(st_work, SessionStatus::Working);

        // Comando silencioso sin subproceso hijo (ej. `irm ... | iex` en PowerShell)
        let (st_silent, _) = infer_session_status(
            false,
            true,
            false,
            Duration::from_secs(8),
            &["PS C:\\Users\\JOEL> irm https://antigravity.google/cli/install.ps1 | iex".to_string()],
            None,
        );
        assert_eq!(st_silent, SessionStatus::Working);

        let (st_wait, _) = infer_session_status(
            true,
            true,
            false,
            Duration::from_secs(4),
            &["Allow command `cargo test`? [Y/n]".to_string()],
            None,
        );
        assert_eq!(st_wait, SessionStatus::Waiting);

        let (st_done, _) = infer_session_status(
            false,
            false,
            false,
            Duration::from_secs(5),
            &["PS C:\\dev\\waston>".to_string()],
            None,
        );
        assert_eq!(st_done, SessionStatus::Done);
    }

    #[test]
    fn emulator_search_finds_case_insensitive_matches_and_scrolls() {
        let mut emu = TerminalEmulator::new(40, 6);
        for i in 0..12 {
            emu.feed_bytes(format!("linea {i} hola Waston test\r\n").as_bytes());
        }
        let matches = emu.search_text("waston");
        assert_eq!(matches.len(), 12);
        assert!(matches[0].abs_line < 0);
        emu.scroll_to_abs_line(matches[0].abs_line);
        assert!(emu.snapshot().display_offset > 0);
        emu.scroll_to_bottom();
        assert_eq!(emu.snapshot().display_offset, 0);
    }

    #[test]
    fn pane_node_splits_and_collapses_cleanly() {
        let s1 = SessionId(uuid::Uuid::new_v4());
        let s2 = SessionId(uuid::Uuid::new_v4());
        let s3 = SessionId(uuid::Uuid::new_v4());

        let mut root = PaneNode::Leaf(s1);
        assert_eq!(root.pane_count(), 1);
        assert!(root.split_leaf(s1, s2, true));
        assert_eq!(root.pane_count(), 2);
        assert!(root.contains(s1) && root.contains(s2));

        assert!(root.split_leaf(s2, s3, false));
        assert_eq!(root.pane_count(), 3);

        let collapsed = root.remove_leaf(s2).expect("deben quedar s1 y s3");
        assert_eq!(collapsed.pane_count(), 2);
        assert!(collapsed.contains(s1) && collapsed.contains(s3));
        assert!(!collapsed.contains(s2));
    }
}

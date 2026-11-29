/// Envía una notificación nativa del sistema operativo en Windows (Toast)
/// cuando un agente pasa a estado `Esperando` o `Listo` en segundo plano.
pub fn notify_agent_event(title: &str, body: &str) {
    #[cfg(windows)]
    {
        use winrt_notification::{Duration, Sound, Toast};
        let res = Toast::new(Toast::POWERSHELL_APP_ID)
            .title(title)
            .text1(body)
            .sound(Some(Sound::Default))
            .duration(Duration::Short)
            .show();
        if let Err(err) = res {
            tracing::warn!("no se pudo mostrar notificación Toast en Windows: {err}");
        }
    }

    #[cfg(not(windows))]
    {
        tracing::info!("[notificación] {title}: {body}");
    }
}

/// Envía una notificación nativa del sistema operativo en Windows (WinRT Toast)
/// cuando un agente pasa a estado `Esperando` o `Listo` en segundo plano.
pub fn notify_agent_event(title: &str, body: &str) {
    #[cfg(windows)]
    {
        use windows::core::HSTRING;
        use windows::Data::Xml::Dom::XmlDocument;
        use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

        const POWERSHELL_APP_ID: &str =
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe";

        let escaped_title = escape_xml(title);
        let escaped_body = escape_xml(body);
        let xml_str = format!(
            "<toast duration=\"short\"><visual><binding template=\"ToastGeneric\"><text>{escaped_title}</text><text>{escaped_body}</text></binding></visual></toast>"
        );

        let result: windows::core::Result<()> = (|| {
            let doc = XmlDocument::new()?;
            doc.LoadXml(&HSTRING::from(xml_str))?;
            let toast = ToastNotification::CreateToastNotification(&doc)?;
            let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
                POWERSHELL_APP_ID,
            ))?;
            notifier.Show(&toast)?;
            Ok(())
        })();

        if let Err(err) = result {
            tracing::warn!("no se pudo mostrar notificación Toast en Windows: {err}");
        }
    }

    #[cfg(not(windows))]
    {
        tracing::info!("[notificación] {title}: {body}");
    }
}

#[cfg(any(windows, test))]
fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::escape_xml;

    #[test]
    fn escapes_xml_special_characters_for_toast() {
        assert_eq!(escape_xml("A & B <C>"), "A &amp; B &lt;C&gt;");
    }
}

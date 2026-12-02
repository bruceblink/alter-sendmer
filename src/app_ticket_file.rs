//! Imports a bounded UTF-8 ticket through the native file chooser.

use super::*;
use std::io::Read;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
enum TicketFileError {
    Unreadable,
    TooLong,
}

fn read_ticket_file(path: &Path) -> Result<String, TicketFileError> {
    let metadata = fs::metadata(path).map_err(|_| TicketFileError::Unreadable)?;
    if !metadata.is_file() {
        return Err(TicketFileError::Unreadable);
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| TicketFileError::Unreadable)?
        .take(MAX_TICKET_LEN as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| TicketFileError::Unreadable)?;
    if bytes.len() > MAX_TICKET_LEN {
        return Err(TicketFileError::TooLong);
    }
    let value = String::from_utf8(bytes).map_err(|_| TicketFileError::Unreadable)?;
    let value = value.strip_prefix('\u{feff}').unwrap_or(&value).trim();
    if value.is_empty() {
        return Err(TicketFileError::Unreadable);
    }
    Ok(value.to_owned())
}

impl AlterSendmeApp {
    /// Imports into the input only; the user must still choose Start receiving.
    pub(crate) fn import_ticket(&mut self, cx: &mut Context<Self>) {
        if self.is_transfer_busy() || self.update_installing {
            return;
        }
        let generation = self.generation;
        let request_id = self.nsh_last_request_id;
        let original_ticket = self.ticket_input.clone();
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(self.text("receiver.importTicket").into()),
        });
        let app = cx.entity().downgrade();
        cx.spawn(move |_, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let Ok(Ok(Some(paths))) = prompt.await else {
                    return;
                };
                let Some(path) = paths.into_iter().next() else {
                    return;
                };
                let result = cx
                    .background_spawn(async move { read_ticket_file(&path) })
                    .await;
                let _ = app.update(&mut cx, |app, cx| {
                    if app.generation != generation
                        || app.nsh_last_request_id != request_id
                        || app.ticket_input != original_ticket
                        || app.is_transfer_busy()
                        || app.update_installing
                    {
                        return;
                    }
                    match result {
                        Ok(ticket) => {
                            app.set_nsh_ticket(ticket, cx);
                            app.error = None;
                            app.status = app.text("receiver.importedTicket");
                        }
                        Err(TicketFileError::TooLong) => {
                            app.error = Some(app.ticket_length_error());
                        }
                        Err(TicketFileError::Unreadable) => {
                            app.error = Some(app.text("errors.ticketFile"));
                        }
                    }
                    app.publish_nsh_state();
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_plain_or_bom_ticket_as_utf8_text() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("shared.sendme.ticket");
        for text in ["ticket-payload", "\u{feff}ticket-payload\r\n"] {
            fs::write(&path, text).unwrap();
            assert_eq!(read_ticket_file(&path).unwrap(), "ticket-payload");
        }
    }

    #[test]
    fn import_limit_counts_utf8_bytes_instead_of_characters() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("unicode.sendme.ticket");
        let boundary = format!("{}a", "界".repeat(MAX_TICKET_LEN / 3));
        assert_eq!(boundary.len(), MAX_TICKET_LEN);
        assert!(boundary.chars().count() < MAX_TICKET_LEN);
        fs::write(&path, &boundary).unwrap();
        assert_eq!(read_ticket_file(&path).unwrap(), boundary);

        fs::write(&path, format!("{boundary}b")).unwrap();
        assert_eq!(read_ticket_file(&path), Err(TicketFileError::TooLong));
    }

    #[test]
    fn import_rejects_oversize_invalid_utf8_and_non_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("shared.sendme.ticket");
        fs::write(&path, "x".repeat(MAX_TICKET_LEN)).unwrap();
        assert_eq!(read_ticket_file(&path).unwrap().len(), MAX_TICKET_LEN);
        fs::write(&path, "x".repeat(MAX_TICKET_LEN + 1)).unwrap();
        assert_eq!(read_ticket_file(&path), Err(TicketFileError::TooLong));
        for bytes in [vec![0xff, 0xfe], b" \r\n".to_vec()] {
            fs::write(&path, bytes).unwrap();
            assert_eq!(read_ticket_file(&path), Err(TicketFileError::Unreadable));
        }
        assert_eq!(
            read_ticket_file(directory.path()),
            Err(TicketFileError::Unreadable)
        );
        assert_eq!(
            read_ticket_file(&directory.path().join("missing")),
            Err(TicketFileError::Unreadable)
        );
    }
}

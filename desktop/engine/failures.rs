//! Desktop guidance only. Keep engine codes, HTTP status and stored records intact.
use super::*;
use std::io::ErrorKind;

const FULL: &str = "Free space on the destination drive before trying again.";
const GONE: &str =
    "Reconnect the drive and check that the original folder is accessible before retrying.";
const LARGE: &str = "The file exceeds the filesystem limit. FAT32 allows at most 4 GiB minus one byte per file. Choose another filesystem.";

pub(super) fn storage_hint(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::StorageFull => FULL,
        ErrorKind::FileTooLarge => LARGE,
        ErrorKind::NotFound | ErrorKind::NotADirectory => GONE,
        ErrorKind::AlreadyExists => {
            "Destination already exists. Keep the existing item and choose a different name."
        }
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            "Check write permissions and whether the drive is read-only."
        }
        ErrorKind::Unsupported => "This operation is unsupported on the destination filesystem.",
        _ => "Check the destination and any partial files before retrying.",
    }
}

pub(crate) fn publication_error(e: std::io::Error) -> String {
    // Never forward arbitrary path-bearing error strings to a snapshot.
    let kind = e.kind();
    let mut msg = format!(
        "Checked file publication failed ({kind:?}). {}",
        storage_hint(kind)
    );
    if matches!(kind, ErrorKind::Unsupported | ErrorKind::PermissionDenied) {
        msg.push_str(
            " Checked downloads require hard links. Use a different filesystem for exFAT or FAT32.",
        );
    }
    msg
}

pub(super) fn notice(r: &DlRecord) -> Option<String> {
    match (r.state, r.paused_tag.as_deref()) {
        (State::Paused(_), Some("desktop_queue")) => Some("Held by the HTTP queue. Use Start All or Resume All.".into()),
        (State::Paused(PauseReason::Storage), Some("storage_unavailable")) => Some(GONE.into()),
        (State::Paused(PauseReason::Storage), _) => Some(FULL.into()),
        _ => r.notice.clone(),
    }
}

pub(super) fn error(r: &DlRecord) -> Option<DlErrInfo> {
    let mut e = r.error.clone()?;
    match e.code.as_str() {
        "FILE_TOO_LARGE" => e.message = LARGE.into(),
        "STORAGE_UNAVAILABLE" => e.message = GONE.into(),
        "LINK_EXPIRED" => e.message.push_str(" Obtain a fresh direct link for the same file."),
        "CHECKSUM_MISMATCH" => e.message.push_str(" Do not use the file. Confirm the expected SHA-256 with the source before downloading again."),
        "PERMISSION" if r.verify_pending && e.message == error_message(DlError::Permission, None) => {
            e.message.push_str(" Check the partial file, drive connection, destination conflicts and hard-link support before retrying.");
        }
        "PERMISSION" if !r.verify_pending => e.message.push_str(" Check write access, free space and filename conflicts before retrying."),
        _ => {}
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_guidance_preserves_codes_and_redacts_paths() {
        let msg = publication_error(std::io::Error::new(ErrorKind::Unsupported, "private-name"));
        assert!(msg.contains("hard links") && !msg.contains("private-name"));
        assert!(storage_hint(ErrorKind::AlreadyExists).contains("existing"));
        assert!(storage_hint(ErrorKind::FileTooLarge).contains("FAT32"));
        let mut r = DlRecord {
            state: State::Paused(PauseReason::Storage),
            error: Some(DlErrInfo {
                code: "LINK_EXPIRED".into(),
                message: "Expired.".into(),
                http_status: Some(403),
            }),
            ..Default::default()
        };
        assert_eq!(notice(&r).as_deref(), Some(FULL));
        r.paused_tag = Some("storage_unavailable".into());
        assert_eq!(notice(&r).as_deref(), Some(GONE));
        let e = error(&r).unwrap();
        assert_eq!(e.http_status, Some(403));
        assert_eq!(e.code, "LINK_EXPIRED");
        assert!(e.message.contains("fresh direct link"));
        assert_eq!(r.error.unwrap().message, "Expired.");
    }
}

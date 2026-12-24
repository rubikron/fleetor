//! Saving the receipt card: the webview draws it, this writes it where the operator picks.

use tauri::AppHandle;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
const MAX_BYTES: usize = 20 * 1024 * 1024;

pub fn check_png(bytes: &[u8]) -> Result<(), String> {
    if !bytes.starts_with(&PNG_SIGNATURE) {
        return Err("the card is not a PNG".to_string());
    }
    if bytes.len() > MAX_BYTES {
        return Err("the card is larger than 20 MB".to_string());
    }
    Ok(())
}

pub fn card_file_name(suggested: &str) -> String {
    let lower = suggested.to_ascii_lowercase();
    let stem: String = lower
        .strip_suffix(".png")
        .unwrap_or(&lower)
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    let stem = if stem.is_empty() { "fleetor-card" } else { &stem };
    format!("{stem}.png")
}

/// `Ok(None)` when the dialog was dismissed.
// Off the main thread: a blocking dialog there hangs the app.
#[tauri::command(async)]
pub fn fleet_save_card(
    app: AppHandle,
    png: Vec<u8>,
    suggested_name: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    check_png(&png)?;
    let picked = app
        .dialog()
        .file()
        .set_file_name(card_file_name(&suggested_name))
        .add_filter("PNG image", &["png"])
        .blocking_save_file();
    let Some(picked) = picked else { return Ok(None) };
    let path = picked.into_path().map_err(|e| format!("that file has no usable path: {e}"))?;
    std::fs::write(&path, png).map_err(|e| format!("could not save the card: {e}"))?;
    Ok(Some(path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_png_within_the_size_limit_passes() {
        let mut png = PNG_SIGNATURE.to_vec();
        assert!(check_png(&png).is_ok());
        assert!(check_png(&png[..7]).is_err());
        assert!(check_png(b"GIF89a--").is_err());
        png.resize(MAX_BYTES, 0);
        assert!(check_png(&png).is_ok());
        png.push(0);
        assert!(check_png(&png).is_err());
    }

    #[test]
    fn a_file_name_cannot_leave_the_chosen_folder() {
        assert_eq!(card_file_name("fleetor-task-12"), "fleetor-task-12.png");
        assert_eq!(card_file_name("../Fleetor Task.PNG"), "fleetortask.png");
        assert_eq!(card_file_name("/.."), "fleetor-card.png");
        assert_eq!(card_file_name(""), "fleetor-card.png");
    }
}

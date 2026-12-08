use crate::commands::notes::AppState;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use std::fs;
use std::path::{Component, Path};
use tauri::State;
use uuid::Uuid;

fn validate_note_id(note_id: &str) -> Result<(), String> {
    if note_id.is_empty()
        || note_id == "."
        || note_id.len() > 128
        || note_id.contains('/')
        || note_id.contains('\\')
        || note_id.contains("..")
        || note_id.contains(':')
    {
        return Err("Invalid note identifier".to_string());
    }
    Ok(())
}

fn sanitize_extension(ext: Option<String>) -> String {
    let raw = ext.unwrap_or_else(|| "png".to_string());
    let cleaned: String = raw
        .trim()
        .trim_start_matches('.')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(10)
        .collect();
    if cleaned.is_empty() {
        "png".to_string()
    } else {
        cleaned.to_ascii_lowercase()
    }
}

#[tauri::command]
pub fn paste_image(
    state: State<'_, AppState>,
    note_id: String,
    base64_data: String,
    extension: Option<String>,
) -> Result<String, String> {
    validate_note_id(&note_id)?;
    let db = state.require_db()?;

    let clean_b64 = if let Some(idx) = base64_data.find(',') {
        &base64_data[idx + 1..]
    } else {
        &base64_data
    };

    let bytes = BASE64
        .decode(clean_b64)
        .map_err(|e| format!("Failed to decode base64 image: {}", e))?;

    let ext = sanitize_extension(extension);
    let filename = format!("{}.{}", Uuid::new_v4(), ext);

    let note_asset_dir = db.get_assets_dir().join(&note_id);

    fs::create_dir_all(&note_asset_dir)
        .map_err(|e| format!("Failed to create asset folder: {}", e))?;

    let target_path = note_asset_dir.join(&filename);
    fs::write(&target_path, bytes)
        .map_err(|e| format!("Failed to write image file: {}", e))?;

    let rel_path = format!(".assets/images/{}/{}", note_id, filename);
    Ok(rel_path)
}

#[tauri::command]
pub fn import_image(
    state: State<'_, AppState>,
    note_id: String,
    file_path: String,
) -> Result<String, String> {
    validate_note_id(&note_id)?;
    let db = state.require_db()?;

    let src_path = Path::new(&file_path);
    if !src_path.exists() {
        return Err("Source image file does not exist".to_string());
    }

    let ext = sanitize_extension(
        src_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_string()),
    );

    let filename = format!("{}.{}", Uuid::new_v4(), ext);
    let note_asset_dir = db.get_assets_dir().join(&note_id);
    fs::create_dir_all(&note_asset_dir)
        .map_err(|e| format!("Failed to create asset folder: {}", e))?;

    let target_path = note_asset_dir.join(&filename);
    fs::copy(src_path, &target_path)
        .map_err(|e| format!("Failed to copy image: {}", e))?;

    let rel_path = format!(".assets/images/{}/{}", note_id, filename);
    Ok(rel_path)
}

#[tauri::command]
pub fn get_image_data(state: State<'_, AppState>, relative_path: String) -> Result<String, String> {
    let db = state.require_db()?;
    let clean_rel = relative_path.trim_start_matches('/').trim_start_matches('\\');
    let rel = Path::new(clean_rel);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir))
    {
        return Err("Invalid image path".to_string());
    }

    let vault_root = db.get_vault_path();
    let full_path = vault_root.join(rel);
    if !full_path.exists() {
        return Err("Image not found".to_string());
    }

    let canonical_vault = fs::canonicalize(&vault_root)
        .map_err(|_| "Vault directory unavailable".to_string())?;
    let canonical_full = fs::canonicalize(&full_path)
        .map_err(|_| "Image not found".to_string())?;
    if !canonical_full.starts_with(&canonical_vault) {
        return Err("Invalid image path".to_string());
    }

    let bytes = fs::read(&canonical_full).map_err(|_| "Failed to read image".to_string())?;
    let ext = full_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_lowercase();

    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "image/png",
    };

    let b64 = BASE64.encode(bytes);
    Ok(format!("data:{};base64,{}", mime, b64))
}

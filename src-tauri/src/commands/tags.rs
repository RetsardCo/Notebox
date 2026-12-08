use crate::commands::notes::{extract_preview, extract_tags, AppState};
use crate::db::Database;
use crate::models::Tag;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::sync::Mutex;
use tauri::State;
use uuid::Uuid;

fn collect_unlocked_ids(
    unlocked_keys: Option<&Mutex<HashMap<String, String>>>,
) -> Result<HashSet<String>, String> {
    let Some(keys) = unlocked_keys else {
        return Ok(HashSet::new());
    };
    let guard = keys
        .lock()
        .map_err(|e| format!("Failed to acquire key lock: {}", e))?;
    Ok(guard.keys().cloned().collect())
}

fn is_tag_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '-'
}

fn rewrite_inline_tag_in_line(line: &str, old_tag: &str, new_tag: Option<&str>) -> (String, bool) {
    let mut out = String::with_capacity(line.len());
    let mut changed = false;
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut i = 0;

    while i < chars.len() {
        let (byte_idx, ch) = chars[i];
        let prev_is_ws_or_start = i == 0 || chars[i - 1].1.is_whitespace();

        if ch == '#' && prev_is_ws_or_start && i + 1 < chars.len() && is_tag_char(chars[i + 1].1) {
            let mut j = i + 1;
            while j < chars.len() && is_tag_char(chars[j].1) {
                j += 1;
            }
            let tag_start = chars[i + 1].0;
            let tag_end = if j < chars.len() { chars[j].0 } else { line.len() };
            let token = &line[tag_start..tag_end];

            if token.eq_ignore_ascii_case(old_tag) {
                changed = true;
                if let Some(replacement) = new_tag {
                    out.push('#');
                    out.push_str(replacement);
                } else {
                    // Remove '#tag' and collapse redundant adjacent horizontal space
                    let next_is_space = j < chars.len() && matches!(chars[j].1, ' ' | '\t');
                    if next_is_space && (out.is_empty() || out.ends_with(char::is_whitespace)) {
                        j += 1;
                    } else if j == chars.len() && out.ends_with(' ') {
                        out.pop();
                    }
                }
                i = j;
                continue;
            }
        }

        let next_byte = if i + 1 < chars.len() { chars[i + 1].0 } else { line.len() };
        out.push_str(&line[byte_idx..next_byte]);
        i += 1;
    }

    (out, changed)
}

pub(crate) fn rewrite_inline_tag(content: &str, old_tag: &str, new_tag: Option<&str>) -> (String, bool) {
    let mut out = String::with_capacity(content.len());
    let mut any_changed = false;
    let mut pos = 0;

    while pos < content.len() {
        let rest = &content[pos..];
        let (line, sep) = match rest.find('\n') {
            Some(idx) => {
                if idx > 0 && rest.as_bytes()[idx - 1] == b'\r' {
                    (&rest[..idx - 1], "\r\n")
                } else {
                    (&rest[..idx], "\n")
                }
            }
            None => (rest, ""),
        };

        let (rewritten_line, line_changed) = rewrite_inline_tag_in_line(line, old_tag, new_tag);
        if line_changed {
            any_changed = true;
        }
        out.push_str(&rewritten_line);
        out.push_str(sep);
        pos += line.len() + sep.len();
    }

    (out, any_changed)
}

fn rewrite_notes_inline_tag(
    db: &Database,
    conn: &rusqlite::Connection,
    tag_id: &str,
    old_tag: &str,
    new_tag: Option<&str>,
) -> Result<(), String> {
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT n.id, n.title, n.file_path
             FROM notes n
             LEFT JOIN note_tags nt ON n.id = nt.note_id
             WHERE n.locked = 0 AND (nt.tag_id = ?1 OR LOWER(n.preview) LIKE LOWER(?2))",
        )
        .map_err(|e| e.to_string())?;

    let like_pattern = format!("%#{}%", old_tag);
    let rows = stmt
        .query_map((tag_id, &like_pattern), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    let mut targets = Vec::new();
    for r in rows {
        targets.push(r.map_err(|e| e.to_string())?);
    }

    for (note_id, title, rel_path) in targets {
        let full_path = db.get_vault_path().join(&rel_path);
        if !full_path.exists() {
            continue;
        }
        let content = fs::read_to_string(&full_path)
            .map_err(|e| format!("Failed to read note file during tag update: {}", e))?;
        let (updated_content, changed) = rewrite_inline_tag(&content, old_tag, new_tag);
        if !changed {
            continue;
        }

        fs::write(&full_path, &updated_content)
            .map_err(|e| format!("Failed to write note file during tag update: {}", e))?;

        let preview = extract_preview(&updated_content);
        let word_count = updated_content.split_whitespace().count();
        let char_count = updated_content.chars().count();
        conn.execute(
            "UPDATE notes SET preview = ?1, word_count = ?2, char_count = ?3 WHERE id = ?4",
            (&preview, word_count as i64, char_count as i64, &note_id),
        )
        .map_err(|e| e.to_string())?;

        let updated_tags = extract_tags(&updated_content);
        let tag_str = updated_tags
            .iter()
            .map(|t| format!("#{}", t))
            .collect::<Vec<_>>()
            .join(" ");
        conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", [&note_id])
            .map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO notes_fts (note_id, title, content, tags) VALUES (?1, ?2, ?3, ?4)",
            (&note_id, &title, &updated_content, &tag_str),
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(())
}

pub fn get_tags_core_with_keys(
    db: &Database,
    unlocked_keys: Option<&Mutex<HashMap<String, String>>>,
) -> Result<Vec<Tag>, String> {
    let unlocked_ids = collect_unlocked_ids(unlocked_keys)?;
    let conn = db.try_lock()?;

    let mut tag_stmt = conn
        .prepare("SELECT id, name, color FROM tags ORDER BY name COLLATE NOCASE ASC")
        .map_err(|e| e.to_string())?;
    let tag_rows = tag_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    let mut raw_tags = Vec::new();
    for r in tag_rows {
        raw_tags.push(r.map_err(|e| e.to_string())?);
    }

    let mut link_stmt = conn
        .prepare(
            "SELECT nt.tag_id, n.id, n.locked, n.is_trash
             FROM note_tags nt
             JOIN notes n ON nt.note_id = n.id",
        )
        .map_err(|e| e.to_string())?;
    let link_rows = link_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    let mut stats_by_tag: HashMap<String, (bool, bool, usize)> = HashMap::new();
    for row in link_rows {
        let (tag_id, note_id, locked, is_trash) = row.map_err(|e| e.to_string())?;
        let entry = stats_by_tag.entry(tag_id).or_insert((false, false, 0));
        entry.0 = true; // has_any_link
        let visible_to_session = !locked || unlocked_ids.contains(&note_id);
        if visible_to_session {
            entry.1 = true; // has_visible_link
            if !is_trash {
                entry.2 += 1; // visible_active_count
            }
        }
    }

    let mut tags = Vec::new();
    for (id, name, color) in raw_tags {
        match stats_by_tag.get(&id) {
            None | Some((false, _, _)) => {
                // Manually created or zero-note tag: keep visible
                tags.push(Tag {
                    id,
                    name,
                    color,
                    note_count: 0,
                });
            }
            Some((true, true, active_count)) => {
                // Linked to at least one unlocked or authenticated note
                tags.push(Tag {
                    id,
                    name,
                    color,
                    note_count: *active_count,
                });
            }
            Some((true, false, _)) => {
                // Linked exclusively to unauthenticated locked notes: hide metadata
            }
        }
    }

    Ok(tags)
}

pub fn get_tags_core(db: &Database) -> Result<Vec<Tag>, String> {
    get_tags_core_with_keys(db, None)
}

#[tauri::command]
pub fn get_tags(state: State<'_, AppState>) -> Result<Vec<Tag>, String> {
    let db = state.require_db()?;
    get_tags_core_with_keys(&db, Some(&state.unlocked_keys))
}

pub fn create_tag_core(db: &Database, name: String, color: Option<String>) -> Result<Tag, String> {
    let clean_name = name.trim().trim_start_matches('#').trim().to_string();
    if clean_name.is_empty() {
        return Err("Tag name cannot be empty".to_string());
    }

    let id = Uuid::new_v4().to_string();
    let tag_color = color.unwrap_or_else(|| "#8b5cf6".to_string());
    let conn = db.try_lock()?;

    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM tags WHERE LOWER(name) = LOWER(?1))",
            [&clean_name],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists {
        return Err(format!("A tag named '{}' already exists", clean_name));
    }

    conn.execute(
        "INSERT INTO tags (id, name, color) VALUES (?1, ?2, ?3)",
        (&id, &clean_name, &tag_color),
    ).map_err(|e| e.to_string())?;

    Ok(Tag {
        id,
        name: clean_name,
        color: tag_color,
        note_count: 0,
    })
}

#[tauri::command]
pub fn create_tag(state: State<'_, AppState>, name: String, color: Option<String>) -> Result<Tag, String> {
    let db = state.require_db()?;
    create_tag_core(&db, name, color)
}

pub fn delete_tag_core(db: &Database, id: String) -> Result<(), String> {
    let conn = db.try_lock()?;

    let tag_name: String = conn
        .query_row("SELECT name FROM tags WHERE id = ?1", [&id], |r| r.get(0))
        .map_err(|_| "Tag not found".to_string())?;

    rewrite_notes_inline_tag(db, &conn, &id, &tag_name, None)?;

    conn.execute("DELETE FROM note_tags WHERE tag_id = ?1", [&id])
        .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM tags WHERE id = ?1", [&id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_tag(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.require_db()?;
    delete_tag_core(&db, id)
}

pub fn update_tag_core_with_keys(
    db: &Database,
    unlocked_keys: Option<&Mutex<HashMap<String, String>>>,
    id: String,
    name: Option<String>,
    color: Option<String>,
) -> Result<Tag, String> {
    let unlocked_ids = collect_unlocked_ids(unlocked_keys)?;
    let conn = db.try_lock()?;

    let (current_name, current_color): (String, String) = conn
        .query_row(
            "SELECT name, color FROM tags WHERE id = ?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "Tag not found".to_string())?;

    let final_name = if let Some(n) = name {
        let clean = n.trim().trim_start_matches('#').trim().to_string();
        if clean.is_empty() {
            return Err("Tag name cannot be empty".to_string());
        }
        if !clean.eq_ignore_ascii_case(&current_name) {
            let exists: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM tags WHERE LOWER(name) = LOWER(?1) AND id != ?2)",
                    (&clean, &id),
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if exists {
                return Err(format!("A tag named '{}' already exists", clean));
            }
        }
        clean
    } else {
        current_name.clone()
    };

    let final_color = color.unwrap_or(current_color);

    if final_name != current_name {
        rewrite_notes_inline_tag(db, &conn, &id, &current_name, Some(&final_name))?;
    }

    conn.execute(
        "UPDATE tags SET name = ?1, color = ?2 WHERE id = ?3",
        (&final_name, &final_color, &id),
    )
    .map_err(|e| e.to_string())?;

    let mut count_stmt = conn
        .prepare(
            "SELECT n.id, n.locked FROM note_tags nt
             JOIN notes n ON nt.note_id = n.id
             WHERE nt.tag_id = ?1 AND n.is_trash = 0",
        )
        .map_err(|e| e.to_string())?;
    let count_rows = count_stmt
        .query_map([&id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))
        .map_err(|e| e.to_string())?;
    let mut note_count = 0usize;
    for row in count_rows {
        let (note_id, locked) = row.map_err(|e| e.to_string())?;
        if !locked || unlocked_ids.contains(&note_id) {
            note_count += 1;
        }
    }

    Ok(Tag {
        id,
        name: final_name,
        color: final_color,
        note_count,
    })
}

pub fn update_tag_core(
    db: &Database,
    id: String,
    name: Option<String>,
    color: Option<String>,
) -> Result<Tag, String> {
    update_tag_core_with_keys(db, None, id, name, color)
}

#[tauri::command]
pub fn update_tag(
    state: State<'_, AppState>,
    id: String,
    name: Option<String>,
    color: Option<String>,
) -> Result<Tag, String> {
    let db = state.require_db()?;
    update_tag_core_with_keys(&db, Some(&state.unlocked_keys), id, name, color)
}

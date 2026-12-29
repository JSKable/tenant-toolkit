//! Client-ready Excel workbooks: a summary sheet (title, tenant, date, key figures and
//! notes) and one sheet per table, with frozen headers, filters, sensible column widths
//! and pass/fail cells coloured green, amber or red.

use crate::commands::Res;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Image, Workbook, Worksheet};
use serde::Deserialize;
use serde_json::Value;
use tauri::AppHandle;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    /// The client the report is for, and the date it was made (shown under the title).
    #[serde(default)]
    pub prepared_for: String,
    #[serde(default)]
    pub date: String,
    /// Key figures for the summary sheet: [label, value] pairs.
    #[serde(default)]
    pub summary: Vec<(String, Value)>,
    #[serde(default)]
    pub notes: Vec<String>,
    pub sheets: Vec<Sheet>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub name: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    /// Columns (by index) whose cells are coloured by their result.
    #[serde(default)]
    pub status: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tone {
    Good,
    Warn,
    Bad,
    Plain,
}

/// Colour for a result cell from its wording.
fn tone(text: &str) -> Tone {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return Tone::Plain;
    }
    let bad = ["critical", "needs action", "not compliant", "noncompliant", "fail", "error", "not encrypted", "no ", "blocked", "missing", "at risk", "high", "not supported", "replace", "nearly full", "external", "overdue", "past due", "expired", "suspended", "suspicious", "urgent"];
    let warn = ["no recent data", "out of date", "unknown", "not evaluated", "not checked", "not reported", "grace", "warning", "partial", "medium", "review", "couldn't", "ends soon", "update needed", "plan replacement", "filling up", "nothing ", "to do", "partly"];
    let good = ["good", "supported", "compliant", "pass", "encrypted", "yes", "ok", "on", "enabled", "registered", "low", "none"];
    if bad.iter().any(|w| t.starts_with(w)) && t != "no recent data" {
        Tone::Bad
    } else if warn.iter().any(|w| t.starts_with(w)) {
        Tone::Warn
    } else if good.iter().any(|w| t == *w || t.starts_with(&format!("{w} ")) || t.starts_with(&format!("{w}:")) || t.starts_with(&format!("{w}(")) || (w.len() > 3 && t.starts_with(w))) {
        Tone::Good
    } else {
        Tone::Plain
    }
}

/// A cell's colour and value. Normally the colour comes from the wording, but a cell can be
/// `{ "text": ..., "tone": "good" | "warn" | "bad" | "plain" }` when the wording would mislead.
fn toned_cell(v: &Value) -> (Tone, Value) {
    match (v["text"].as_str(), v["tone"].as_str()) {
        (Some(text), Some(t)) => (
            match t {
                "good" => Tone::Good,
                "warn" => Tone::Warn,
                "bad" => Tone::Bad,
                _ => Tone::Plain,
            },
            Value::String(text.to_string()),
        ),
        _ => (v.as_str().map(tone).unwrap_or(Tone::Plain), v.clone()),
    }
}

/// Excel sheet names: at most 31 characters, none of []:*?/\ and unique.
fn sheet_name(name: &str, used: &mut Vec<String>) -> String {
    let clean: String = name.chars().map(|c| if "[]:*?/\\".contains(c) { '-' } else { c }).collect();
    let base: String = clean.trim().chars().take(31).collect();
    let base = if base.is_empty() { "Sheet".to_string() } else { base };
    let mut out = base.clone();
    let mut n = 2;
    while used.iter().any(|u| u.eq_ignore_ascii_case(&out)) {
        let suffix = format!(" ({n})");
        out = format!("{}{suffix}", base.chars().take(31 - suffix.len()).collect::<String>());
        n += 1;
    }
    used.push(out.clone());
    out
}

fn write_cell(ws: &mut Worksheet, row: u32, col: u16, v: &Value, fmt: &Format) -> Result<(), rust_xlsxwriter::XlsxError> {
    match v {
        Value::Number(n) => {
            ws.write_number_with_format(row, col, n.as_f64().unwrap_or(0.0), fmt)?;
        }
        Value::Bool(b) => {
            ws.write_string_with_format(row, col, if *b { "Yes" } else { "No" }, fmt)?;
        }
        Value::Null => {
            ws.write_blank(row, col, fmt)?;
        }
        Value::String(s) => {
            ws.write_string_with_format(row, col, s, fmt)?;
        }
        other => {
            ws.write_string_with_format(row, col, other.to_string(), fmt)?;
        }
    }
    Ok(())
}

/// Your company's name and logo, from Settings.
#[derive(Default)]
pub struct Brand {
    pub name: String,
    pub logo: Option<Vec<u8>>,
}

/// The line under the title: who it's for, who made it and when.
fn byline(book: &Book, brand: &Brand) -> String {
    if book.prepared_for.is_empty() {
        return book.subtitle.clone();
    }
    let mut s = format!("Prepared for {}", book.prepared_for);
    if !brand.name.is_empty() {
        s.push_str(&format!(" by {}", brand.name));
    }
    if !book.date.is_empty() {
        s.push_str(&format!(" · {}", book.date));
    }
    s
}

pub fn build(book: &Book, brand: &Brand) -> Result<Vec<u8>, String> {
    let e = |e: rust_xlsxwriter::XlsxError| e.to_string();
    let mut wb = Workbook::new();
    let title = Format::new().set_bold().set_font_size(16);
    let sub = Format::new().set_font_color(Color::RGB(0x595959));
    let label = Format::new().set_bold();
    let note = Format::new().set_text_wrap().set_align(FormatAlign::Top);
    let head = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x2F3A56))
        .set_text_wrap()
        .set_align(FormatAlign::Top)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xBFBFBF));
    let cell = Format::new()
        .set_align(FormatAlign::Top)
        .set_align(FormatAlign::Left)
        .set_text_wrap()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xD9D9D9));
    let toned = |fg: u32, bg: u32| cell.clone().set_font_color(Color::RGB(fg)).set_background_color(Color::RGB(bg));
    let (good, warn, bad) = (toned(0x1E6B34, 0xE2F0D9), toned(0x7A5A00, 0xFFF2CC), toned(0x9C1C1C, 0xF8D7DA));
    let mut used = Vec::new();

    // Summary
    let ws = wb.add_worksheet();
    ws.set_name(sheet_name("Summary", &mut used)).map_err(e)?;
    // Wide enough for the longest label (bold); the two columns keep the same total width.
    let label_width = book.summary.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0).clamp(26, 62) as f64 + 2.0;
    ws.set_column_width(0, label_width).map_err(e)?;
    ws.set_column_width(1, 90.0 - label_width).map_err(e)?;
    ws.set_print_fit_to_pages(1, 0);
    // With a logo, it sits in the top rows and the title moves below it.
    let mut r = 0u32;
    if let Some(bytes) = &brand.logo {
        if let Ok(img) = Image::new_from_buffer(bytes) {
            let img = img.set_scale_to_size(220, 56, true).set_alt_text(if brand.name.is_empty() { "Logo" } else { &brand.name });
            ws.set_row_height(0, 46).map_err(e)?;
            ws.insert_image_with_offset(0, 0, &img, 0, 2).map_err(e)?;
            r = 1;
        }
    }
    ws.write_string_with_format(r, 0, &book.title, &title).map_err(e)?;
    ws.write_string_with_format(r + 1, 0, byline(book, brand), &sub).map_err(e)?;
    let mut r = r + 3;
    for (k, v) in &book.summary {
        ws.write_string_with_format(r, 0, k, &label).map_err(e)?;
        let explicit = v.is_object();
        let (t, v) = toned_cell(v);
        let f = match t {
            Tone::Bad => &bad,
            Tone::Warn => &warn,
            Tone::Good if explicit => &good,
            _ => &cell,
        };
        write_cell(ws, r, 1, &v, f).map_err(e)?;
        r += 1;
    }
    if !book.notes.is_empty() {
        r += 1;
        ws.write_string_with_format(r, 0, "Notes", &label).map_err(e)?;
        r += 1;
        for n in &book.notes {
            ws.merge_range(r, 0, r, 1, n, &note).map_err(e)?;
            let lines = (n.chars().count() / 80 + 1) as f64;
            ws.set_row_height(r, 15.0 * lines).map_err(e)?;
            r += 1;
        }
    }

    for sheet in &book.sheets {
        let ws = wb.add_worksheet();
        ws.set_name(sheet_name(&sheet.name, &mut used)).map_err(e)?;
        for (c, name) in sheet.columns.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, name, &head).map_err(e)?;
        }
        let mut widths: Vec<usize> = sheet.columns.iter().map(|c| c.chars().count().clamp(10, 30)).collect();
        for (i, row) in sheet.rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate().take(sheet.columns.len()) {
                let (t, v) = toned_cell(v);
                let f = match t {
                    _ if !sheet.status.contains(&c) => &cell,
                    Tone::Good => &good,
                    Tone::Warn => &warn,
                    Tone::Bad => &bad,
                    Tone::Plain => &cell,
                };
                write_cell(ws, i as u32 + 1, c as u16, &v, f).map_err(e)?;
                let len = match &v {
                    Value::String(s) => s.chars().count(),
                    Value::Null => 0,
                    other => other.to_string().len(),
                };
                widths[c] = widths[c].max(len.min(40));
            }
        }
        for (c, w) in widths.iter().enumerate() {
            ws.set_column_width(c as u16, *w as f64 + 2.0).map_err(e)?;
        }
        ws.set_freeze_panes(1, 0).map_err(e)?;
        // Printing: landscape, one page wide, header row on every page.
        ws.set_landscape();
        ws.set_print_fit_to_pages(1, 0);
        ws.set_repeat_rows(0, 0).map_err(e)?;
        if !sheet.columns.is_empty() {
            ws.autofilter(0, 0, sheet.rows.len() as u32, sheet.columns.len() as u16 - 1).map_err(e)?;
        }
    }
    wb.save_to_buffer().map_err(e)
}

/// Folders chosen this session: only these can be written to without a save dialog.
static FOLDERS: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Asks for a folder to put several files in. Returns the path, or None if cancelled.
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Res<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let Some(fp) = app.dialog().file().blocking_pick_folder() else { return Ok(None) };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    if let Ok(mut v) = FOLDERS.lock() {
        v.push(path.clone());
    }
    Ok(Some(path.display().to_string()))
}

/// A folder the user chose with `pick_folder` this session.
pub(crate) fn chosen_folder(path: &str) -> Res<std::path::PathBuf> {
    let p = std::path::PathBuf::from(path);
    let known = FOLDERS.lock().map(|v| v.contains(&p)).unwrap_or(false);
    known.then_some(p).ok_or_else(|| "Choose the folder again".into())
}

/// A name in `dir` that isn't taken, so nothing is overwritten: "a.xlsx", "a (2).xlsx".
pub(crate) fn free_path(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let name: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).collect();
    let (stem, ext) = name.rsplit_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((name.clone(), String::new()));
    (1..)
        .map(|n| dir.join(if n == 1 { format!("{stem}{ext}") } else { format!("{stem} ({n}){ext}") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(&name))
}

/// Saves a workbook into a folder chosen with `pick_folder`. Returns the path.
#[tauri::command]
pub async fn save_xlsx_to(app: AppHandle, folder: String, file_name: String, book: Book) -> Res<String> {
    let dir = chosen_folder(&folder)?;
    let st = crate::state::load_settings(crate::commands::config_dir(&app));
    let brand = Brand { name: st.brand_name, logo: crate::commands::report_logo(&app) };
    let path = free_path(&dir, &file_name);
    std::fs::write(&path, build(&book, &brand)?).map_err(|e| format!("Could not save file: {e}"))?;
    crate::commands::remember_saved(&path);
    Ok(path.display().to_string())
}

/// Saves a workbook where the user chooses. Returns the path, or None if cancelled.
#[tauri::command]
pub async fn save_xlsx(app: AppHandle, file_name: String, book: Book) -> Res<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let st = crate::state::load_settings(crate::commands::config_dir(&app));
    let brand = Brand { name: st.brand_name, logo: crate::commands::report_logo(&app) };
    let bytes = build(&book, &brand)?;
    let picked = app.dialog().file().set_file_name(&file_name).add_filter("Excel workbook", &["xlsx"]).blocking_save_file();
    let Some(fp) = picked else { return Ok(None) };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("Could not save file: {e}"))?;
    crate::commands::remember_saved(&path);
    Ok(Some(path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tones() {
        assert_eq!(tone("Compliant"), Tone::Good);
        assert_eq!(tone("Not compliant: OS 14.6 is below the minimum 26"), Tone::Bad);
        assert_eq!(tone("Unknown: CP-BYOD-macOS is not compliant"), Tone::Warn);
        assert_eq!(tone("Not evaluated: no Windows or macOS compliance policy"), Tone::Warn);
        assert_eq!(tone("Encrypted"), Tone::Good);
        assert_eq!(tone("Not encrypted"), Tone::Bad);
        assert_eq!(tone("Error checking: Password"), Tone::Bad);
        assert_eq!(tone("Jane Doe"), Tone::Plain);
        assert_eq!(tone("Not supported"), Tone::Bad);
        assert_eq!(tone("Plan replacement"), Tone::Warn);
        assert_eq!(tone("Supported"), Tone::Good);
        assert_eq!(tone("Filling up"), Tone::Warn);
        assert_eq!(tone("Critical"), Tone::Bad);
        assert_eq!(tone("Needs action"), Tone::Bad);
        assert_eq!(tone("No recent data"), Tone::Warn);
        assert_eq!(tone("Out of date"), Tone::Warn);
        assert_eq!(tone("None found"), Tone::Good);
        assert_eq!(tone("Suspicious"), Tone::Bad);
        assert_eq!(tone("To do"), Tone::Warn);
        assert_eq!(tone("Partly checked"), Tone::Warn);
        assert_eq!(tone("Couldn't check"), Tone::Warn);
        // Being blocked is good when it's a supplier: the cell says so.
        assert_eq!(toned_cell(&json!({ "text": "Blocked by policy", "tone": "good" })), (Tone::Good, json!("Blocked by policy")));
        assert_eq!(toned_cell(&json!("Blocked")).0, Tone::Bad);
        assert_eq!(toned_cell(&json!(3)), (Tone::Plain, json!(3)));
    }

    #[test]
    fn sheet_names_are_valid_and_unique() {
        let mut used = vec![];
        assert_eq!(sheet_name("Devices", &mut used), "Devices");
        assert_eq!(sheet_name("devices", &mut used), "devices (2)");
        assert_eq!(sheet_name("A/B: [x]", &mut used), "A-B- -x-");
        assert_eq!(sheet_name(&"x".repeat(40), &mut used).len(), 31);
    }

    #[test]
    fn builds_a_workbook() {
        let book: Book = serde_json::from_value(json!({
            "title": "BYOD compliance checks", "subtitle": "Contoso · 21 Dec 2026",
            "summary": [["Devices", 9], ["Compliant", "4 of 9"]], "notes": ["A note"],
            "sheets": [{ "name": "Devices", "columns": ["Device", "OS updates"], "rows": [["PC1", "Compliant"], ["PC2", null]], "status": [1] }],
        }))
        .unwrap();
        let bytes = build(&book, &Brand::default()).unwrap();
        assert_eq!(&bytes[..2], b"PK");
        // A 1x1 PNG logo.
        let png = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4,
            0x89, 0, 0, 0, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44,
            0xAE, 0x42, 0x60, 0x82,
        ];
        let brand = Brand { name: "Acme IT".into(), logo: Some(png.to_vec()) };
        assert!(build(&book, &brand).unwrap().len() > bytes.len());
    }

    #[test]
    fn byline_names_client_company_and_date() {
        let mut book: Book = serde_json::from_value(json!({ "title": "T", "subtitle": "Contoso · 1 May", "sheets": [] })).unwrap();
        assert_eq!(byline(&book, &Brand::default()), "Contoso · 1 May");
        book.prepared_for = "Contoso".into();
        book.date = "1 May 2026".into();
        assert_eq!(byline(&book, &Brand::default()), "Prepared for Contoso · 1 May 2026");
        assert_eq!(byline(&book, &Brand { name: "Acme IT".into(), logo: None }), "Prepared for Contoso by Acme IT · 1 May 2026");
    }
}

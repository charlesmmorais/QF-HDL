//! QF Studio backend: Tauri commands over `qf-api`.
//!
//! Every command runs on a blocking worker thread so the interface never
//! freezes, and returns either the versioned `qf-api` value or a structured
//! `qf.error.v1` body. File access is limited to what the user picks in a
//! native dialog; the web view has no general file system permission.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use qf_api::{ApiError, BuildOptions, Document, ExportOptions, ExportTarget, RunConfig};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

type Reply = Result<Value, Value>;

/// The most recently analyzed document, reused while the text is unchanged
/// (hover and definition arrive between keystrokes).
#[derive(Default)]
struct Cache(Mutex<Option<Arc<Document>>>);

impl Cache {
    fn get(&self, source: &str) -> Arc<Document> {
        let mut slot = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(doc) = slot.as_ref().filter(|d| d.source() == source) {
            return doc.clone();
        }
        let doc = Arc::new(Document::new("studio.qfhdl", source));
        *slot = Some(doc.clone());
        doc
    }
}

fn ok<T: Serialize>(v: T) -> Reply {
    serde_json::to_value(v).map_err(|e| internal(&e.to_string()))
}

fn api<T: Serialize>(r: Result<T, ApiError>) -> Reply {
    match r {
        Ok(v) => ok(v),
        Err(e) => Err(e.to_json()),
    }
}

fn internal(message: &str) -> Value {
    json!({ "schema": qf_api::schema::ERROR, "kind": "internal", "message": message })
}

/// Run `f` on a blocking worker.
async fn work(f: impl FnOnce() -> Reply + Send + 'static) -> Reply {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .unwrap_or_else(|e| Err(internal(&format!("worker failed: {e}"))))
}

#[tauri::command]
fn engine_info() -> Value {
    json!({ "kind": "native", "version": qf_api::VERSION })
}

#[tauri::command]
async fn analyze(cache: State<'_, Arc<Cache>>, source: String) -> Reply {
    let cache = cache.inner().clone();
    work(move || ok(cache.get(&source).analysis())).await
}

#[tauri::command]
async fn hover(cache: State<'_, Arc<Cache>>, source: String, offset: usize) -> Reply {
    let cache = cache.inner().clone();
    work(move || ok(cache.get(&source).hover_info(offset))).await
}

#[tauri::command]
async fn definition(cache: State<'_, Arc<Cache>>, source: String, offset: usize) -> Reply {
    let cache = cache.inner().clone();
    work(move || ok(cache.get(&source).definition(offset))).await
}

#[tauri::command]
async fn elaborate(
    cache: State<'_, Arc<Cache>>,
    source: String,
    module: String,
    args: Vec<u64>,
) -> Reply {
    let cache = cache.inner().clone();
    work(move || api(cache.get(&source).elaborate(&module, &args))).await
}

#[tauri::command]
async fn simulate(
    cache: State<'_, Arc<Cache>>,
    source: String,
    module: String,
    args: Vec<u64>,
    config: Value,
) -> Reply {
    let cache = cache.inner().clone();
    work(move || {
        let cfg: RunConfig =
            serde_json::from_value(config).map_err(|e| internal(&format!("run config: {e}")))?;
        api(cache.get(&source).run(&module, &args, &cfg))
    })
    .await
}

#[tauri::command]
async fn build(cache: State<'_, Arc<Cache>>, source: String, deploy: Option<String>) -> Reply {
    let cache = cache.inner().clone();
    work(move || {
        api(cache
            .get(&source)
            .build(deploy.as_deref(), &BuildOptions::default()))
    })
    .await
}

#[tauri::command]
async fn fabric(cache: State<'_, Arc<Cache>>, source: String, name: String) -> Reply {
    let cache = cache.inner().clone();
    work(move || api(cache.get(&source).fabric(&name))).await
}

#[tauri::command]
fn explain(code: String) -> Reply {
    api(qf_api::explain(&code))
}

#[tauri::command]
async fn import_openqasm(text: String, module: String) -> Reply {
    work(move || api(qf_api::import_openqasm(&text, &module))).await
}

#[tauri::command]
async fn export_openqasm(cache: State<'_, Arc<Cache>>, source: String, target: Value) -> Reply {
    let cache = cache.inner().clone();
    work(move || {
        let target: ExportTarget =
            serde_json::from_value(target).map_err(|e| internal(&format!("export target: {e}")))?;
        api(cache
            .get(&source)
            .export_openqasm(&target, &ExportOptions::default()))
    })
    .await
}

#[tauri::command]
fn qfc_text(qfc: Value) -> Reply {
    api(qf_api::qfc_text(&qfc))
}

// ── files (native dialogs only) ─────────────────────────────────────────────

#[derive(Serialize)]
struct OpenedFile {
    path: String,
    name: String,
    text: String,
}

fn read_text(path: PathBuf) -> Result<OpenedFile, Value> {
    let text = std::fs::read_to_string(&path)
        .map_err(|e| internal(&format!("cannot read {}: {e}", path.display())))?;
    Ok(OpenedFile {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: path.display().to_string(),
        text,
    })
}

#[tauri::command]
async fn open_file(
    app: AppHandle,
    filters: Vec<(String, Vec<String>)>,
) -> Result<Option<OpenedFile>, Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file();
        for (name, exts) in &filters {
            let exts: Vec<&str> = exts.iter().map(String::as_str).collect();
            dialog = dialog.add_filter(name, &exts);
        }
        match dialog.blocking_pick_file() {
            None => Ok(None),
            Some(p) => {
                let path = p.into_path().map_err(|e| internal(&e.to_string()))?;
                read_text(path).map(Some)
            }
        }
    })
    .await
    .unwrap_or_else(|e| Err(internal(&e.to_string())))
}

/// Save `text`. With `path`, the file the user opened earlier; otherwise ask.
#[tauri::command]
async fn save_file(
    app: AppHandle,
    text: String,
    path: Option<String>,
    suggested_name: String,
) -> Result<Option<String>, Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let target = match path {
            Some(p) => PathBuf::from(p),
            None => match app
                .dialog()
                .file()
                .set_file_name(&suggested_name)
                .blocking_save_file()
            {
                None => return Ok(None),
                Some(p) => p.into_path().map_err(|e| internal(&e.to_string()))?,
            },
        };
        std::fs::write(&target, text)
            .map_err(|e| internal(&format!("cannot write {}: {e}", target.display())))?;
        Ok(Some(target.display().to_string()))
    })
    .await
    .unwrap_or_else(|e| Err(internal(&e.to_string())))
}

/// Engine commands plus any extra ones, as one invoke handler. Tests register
/// the engine commands on the mock runtime; the app adds the dialog-backed
/// file commands.
macro_rules! commands {
    ($($extra:ident),*) => {
        tauri::generate_handler![
            engine_info,
            analyze,
            hover,
            definition,
            elaborate,
            simulate,
            build,
            fabric,
            explain,
            import_openqasm,
            export_openqasm,
            qfc_text
            $(, $extra)*
        ]
    };
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(Cache::default()))
        .invoke_handler(commands![open_file, save_file])
        .run(tauri::generate_context!())
        .expect("error while running QF Studio");
}

#[cfg(test)]
mod tests;

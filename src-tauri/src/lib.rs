mod api;
mod backup_cli;
pub mod db;
pub mod domain;
mod mobile_api;
mod r2_native;
pub mod web_session;
use serde::Serialize;
use std::{env, fs, process::Command};
use std::sync::Mutex;
use tauri::{Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;
use reqwest::blocking::Client as BlockingClient;

// Bytes del instalador descargado, listos para instalar
struct DownloadedUpdate(Mutex<Option<Vec<u8>>>);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_sql::Builder::default().build())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(mobile_api::MobileRuntimeState::default())
        .manage(DownloadedUpdate(Mutex::new(None)))
        .setup(|app| {
            // Resolver la ruta dist-web/ distribuida con el instalador.
            // Candidatos en orden de preferencia:
            //   1. resource_dir()/dist-web  - produccion (bundle.resources)
            //   2. MADPOST_WEB_DIST env var  - override manual para desarrollo
            //   3. <exe_dir>/dist-web         - fallback desarrollo cuando exe esta en src-tauri/
            let candidates: Vec<std::path::PathBuf> = {
                let mut v = vec![];
                if let Ok(r) = app.path().resource_dir() { v.push(r.join("dist-web")); }
                if let Ok(env_path) = std::env::var("MADPOST_WEB_DIST") { v.push(std::path::PathBuf::from(env_path)); }
                if let Ok(exe) = std::env::current_exe() {
                    if let Some(exe_dir) = exe.parent() {
                        // En dev Tauri, el exe esta en src-tauri/target/debug/ -> subir tres niveles
                        v.push(exe_dir.join("dist-web"));
                        v.push(exe_dir.join("../../..").join("dist-web"));
                    }
                }
                v
            };

            let web_dist = candidates.into_iter().find(|p| p.join("index.html").exists());

            if let Some(ref path) = web_dist {
                eprintln!("MadPost Web UI dist: {}", path.display());
            } else {
                eprintln!("MadPost Web UI dist: not found (run 'npm run build:web' first)");
            }

            let state = app.state::<mobile_api::MobileRuntimeState>();
            if let Ok(mut guard) = state.web_dist_path.lock() {
                *guard = web_dist;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_hostname, ensure_scheduled_tasks_registered, start_mobile_api, stop_mobile_api, mobile_api_status, publish_mdns, unpublish_mdns, broadcast_table_updated, broadcast_catalog_changed, list_releases, check_for_update_v2, download_update, install_update_v2, get_build_id, open_help_url, save_export_file, save_and_open_cash_close_pdf, save_and_open_invoice_pdf, open_cash_drawer, print_comanda, list_printers, store_logo, open_backups_folder, r2_configuration, r2_test_connection, r2_list_objects, r2_put_object, r2_delete_object, export_db_backup, restore_db_backup, exit_app])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let state = app.state::<mobile_api::MobileRuntimeState>();
                mobile_api::stop_api_on_exit(&state);
            }
        });
}

pub fn run_backup_cli(args: &[String]) -> Result<(), String> { backup_cli::run(args) }

#[tauri::command]
fn get_hostname() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "unknown-device".to_string())
}

#[tauri::command]
fn start_mobile_api(state: tauri::State<'_, mobile_api::MobileRuntimeState>, tenant_id: String, tenant_name: String, tenant_address: String, db_path: String) -> mobile_api::NativeResult {
    mobile_api::start_api(&state, tenant_id, tenant_name, tenant_address, db_path)
}

#[tauri::command]
fn stop_mobile_api(state: tauri::State<'_, mobile_api::MobileRuntimeState>) -> mobile_api::NativeResult { mobile_api::stop_api(&state) }
#[tauri::command]
fn mobile_api_status(state: tauri::State<'_, mobile_api::MobileRuntimeState>) -> mobile_api::MobileApiStatus { mobile_api::api_status(&state) }

#[tauri::command]
fn publish_mdns(state: tauri::State<'_, mobile_api::MobileRuntimeState>, tenant_id: String, tenant_name: String, tenant_address: String) -> mobile_api::NativeResult {
    mobile_api::publish_mdns(&state, tenant_id, tenant_name, tenant_address)
}

#[tauri::command]
fn unpublish_mdns(state: tauri::State<'_, mobile_api::MobileRuntimeState>) -> mobile_api::NativeResult { mobile_api::unpublish_mdns(&state) }

#[tauri::command]
fn broadcast_table_updated(state: tauri::State<'_, mobile_api::MobileRuntimeState>, table_id: String) {
    mobile_api::broadcast_table_updated(&state, table_id);
}

#[tauri::command]
fn broadcast_catalog_changed(state: tauri::State<'_, mobile_api::MobileRuntimeState>, kind: String) {
    mobile_api::broadcast_catalog_changed(&state, kind);
}

#[derive(Serialize)]
pub struct ReleaseEntry { pub version: String, pub date: String, pub notes: String }

#[tauri::command]
async fn list_releases(prerelease_access: bool) -> Vec<ReleaseEntry> {
    tauri::async_runtime::spawn_blocking(move || {
        let repo = match option_env!("MADPOST_GITHUB_REPO").filter(|r| !r.is_empty()) {
            Some(r) => r,
            None => return vec![],
        };
        let url = format!("https://api.github.com/repos/{repo}/releases?per_page=30");
        let client = match BlockingClient::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build() { Ok(c) => c, Err(_) => return vec![] };
        let mut req = client.get(&url)
            .header("User-Agent", "MadPost-Desktop")
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = option_env!("MADPOST_GITHUB_TOKEN").filter(|t| !t.is_empty()) {
            req = req.header("Authorization", format!("Bearer {token}"));
        }
        let releases: serde_json::Value = match req.send()
            .and_then(|r| r.bytes())
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())) {
            Ok(v) => v, Err(_) => return vec![],
        };
        releases.as_array().unwrap_or(&vec![]).iter().filter_map(|r| {
            if r.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) { return None; }
            let is_prerelease = r.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false);
            if is_prerelease && !prerelease_access { return None; }
            let tag = r.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim_start_matches('v').to_string();
            let version = if is_prerelease { format!("{tag} (Pre-release)") } else { tag };
            let date = r.get("published_at").and_then(|v| v.as_str())
                .map(|s| s.get(..10).unwrap_or(s).to_string()).unwrap_or_default();
            let notes = r.get("body").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            Some(ReleaseEntry { version, date, notes })
        }).collect()
    }).await.unwrap_or_default()
}

/// Resultado del check con el plugin oficial de Tauri Updater v2.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateV2Result {
    pub available: bool,
    pub version: Option<String>,
    pub current_version: String,
    pub release_notes: Option<String>,
    pub pub_date: Option<String>,
    /// build_id del manifiesto remoto, si estaba presente.
    pub remote_build_id: Option<String>,
}

#[tauri::command]
fn get_build_id() -> String {
    option_env!("MADPOST_BUILD_ID").unwrap_or("").to_string()
}

/// Verifica actualizaciones usando tauri-plugin-updater con el endpoint del canal indicado.
/// El token de GitHub se inyecta como header para acceder a los assets del repo privado.
/// "stable" apunta a stable-latest.json; "beta" apunta a beta-latest.json.
/// Ambos manifiestos se sirven como assets del release, accesibles con el token.
#[tauri::command]
async fn check_for_update_v2(app: tauri::AppHandle, channel: String) -> Result<UpdateV2Result, String> {
    if cfg!(debug_assertions) {
        return Ok(UpdateV2Result {
            available: false,
            version: None,
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            release_notes: None,
            pub_date: None,
            remote_build_id: None,
        });
    }

    let repo = option_env!("MADPOST_GITHUB_REPO").unwrap_or("");
    if repo.is_empty() {
        return Err("MADPOST_GITHUB_REPO no configurado en el binario.".to_string());
    }

    let manifest_name = match channel.as_str() {
        "beta" => "beta-latest.json",
        _ => "stable-latest.json",
    };

    // El manifiesto mas reciente siempre se sube como asset del release mas nuevo del canal.
    // Construimos la URL de la API de assets para descargarlo con autenticacion.
    // Formato: https://api.github.com/repos/{repo}/releases/latest para stable,
    // o el primer pre-release para beta. Usamos la URL de raw del asset via
    // releases/download que el plugin puede consumir directamente con el header de auth.
    //
    // Para el plugin de Tauri, el endpoint debe ser una URL que retorne el JSON del manifiesto.
    // Usamos raw.githubusercontent.com de la rama releases-manifest como endpoint primario.
    // Para repo privado esto requiere token — lo pasamos como header personalizado.
    let endpoint = format!(
        "https://raw.githubusercontent.com/{repo}/releases-manifest/{manifest_name}"
    );

    let mut builder = app.updater_builder()
        .endpoints(vec![
            endpoint.parse().map_err(|e| format!("URL de endpoint invalida: {e}"))?
        ])
        .map_err(|e| format!("No se pudo configurar el endpoint: {e}"))?;

    // Inyectar token de GitHub para acceder al repo privado
    if let Some(token) = option_env!("MADPOST_GITHUB_TOKEN").filter(|t| !t.is_empty()) {
        builder = builder.header("Authorization", format!("Bearer {token}"))
            .map_err(|e| format!("No se pudo configurar el header de autenticacion: {e}"))?;
    }

    let updater = builder.build().map_err(|e| format!("No se pudo construir el updater: {e}"))?;

    // Descargar el manifiesto crudo para extraer build_id (campo extra no expuesto por el plugin)
    let manifest_url = format!(
        "https://raw.githubusercontent.com/{repo}/releases-manifest/{manifest_name}"
    );
    let raw_manifest: Option<serde_json::Value> = async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .ok()?;
        let mut req = client.get(&manifest_url).header("User-Agent", "MadPost-Desktop");
        if let Some(token) = option_env!("MADPOST_GITHUB_TOKEN").filter(|t| !t.is_empty()) {
            req = req.header("Authorization", format!("Bearer {token}"));
        }
        let text = req.send().await.ok()?.text().await.ok()?;
        serde_json::from_str(&text).ok()
    }.await;
    let remote_build_id = raw_manifest
        .as_ref()
        .and_then(|m| m.get("build_id"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let local_build_id = option_env!("MADPOST_BUILD_ID").unwrap_or("").to_string();

    match updater.check().await {
        Ok(Some(update)) => Ok(UpdateV2Result {
            available: true,
            version: Some(update.version.clone()),
            current_version: update.current_version.clone(),
            release_notes: update.body.clone(),
            pub_date: update.date.map(|d| d.to_string()),
            remote_build_id,
        }),
        Ok(None) => {
            // Misma version SemVer: verificar si el build_id difiere (recompilacion sin bump de version)
            let build_changed = remote_build_id.as_deref().map(|r| !r.is_empty() && r != local_build_id).unwrap_or(false);
            if build_changed {
                // Hay un build nuevo para la misma version — reportar como disponible
                let current = env!("CARGO_PKG_VERSION").to_string();
                Ok(UpdateV2Result {
                    available: true,
                    version: Some(current.clone()),
                    current_version: current,
                    release_notes: raw_manifest.as_ref().and_then(|m| m.get("notes")).and_then(|v| v.as_str()).map(|s| s.to_string()),
                    pub_date: raw_manifest.as_ref().and_then(|m| m.get("pub_date")).and_then(|v| v.as_str()).map(|s| s.to_string()),
                    remote_build_id,
                })
            } else {
                Ok(UpdateV2Result {
                    available: false,
                    version: None,
                    current_version: env!("CARGO_PKG_VERSION").to_string(),
                    release_notes: None,
                    pub_date: None,
                    remote_build_id,
                })
            }
        },
        Err(e) => Err(format!("Error al verificar actualizaciones: {e}")),
    }
}

#[tauri::command]
async fn download_update(app: tauri::AppHandle, channel: String, force_same_version: bool) -> Result<(), String> {
    let repo = option_env!("MADPOST_GITHUB_REPO").unwrap_or("");
    if repo.is_empty() { return Err("MADPOST_GITHUB_REPO no configurado.".to_string()); }

    let manifest_name = match channel.as_str() { "beta" => "beta-latest.json", _ => "stable-latest.json" };
    let endpoint = format!("https://raw.githubusercontent.com/{repo}/releases-manifest/{manifest_name}");

    let mut builder = app.updater_builder()
        .endpoints(vec![endpoint.parse().map_err(|e| format!("URL invalida: {e}"))?])
        .map_err(|e| format!("No se pudo configurar endpoint: {e}"))?;

    if force_same_version {
        builder = builder.version_comparator(|_current, _update| true);
    }

    if let Some(token) = option_env!("MADPOST_GITHUB_TOKEN").filter(|t| !t.is_empty()) {
        builder = builder.header("Authorization", format!("Bearer {token}"))
            .map_err(|e| format!("Header auth: {e}"))?;
    }

    let updater = builder.build().map_err(|e| format!("No se pudo construir updater: {e}"))?;

    let update = updater.check().await
        .map_err(|e| format!("Error verificando: {e}"))?
        .ok_or_else(|| "No hay actualizacion disponible.".to_string())?;

    let _ = app.emit("update-progress", serde_json::json!({ "event": "started", "totalBytes": null }));

    let app_chunk = app.clone();
    let bytes = update.download(
        move |chunk_len, content_length| {
            let _ = app_chunk.emit("update-progress", serde_json::json!({
                "event": "progress",
                "downloadedBytes": chunk_len,
                "totalBytes": content_length
            }));
        },
        || {},
    ).await.map_err(|e| format!("Error descargando: {e}"))?;

    let _ = app.emit("update-progress", serde_json::json!({ "event": "finished" }));

    // Guardar bytes para que install_update_v2 los use
    let state = app.state::<DownloadedUpdate>();
    *state.0.lock().unwrap() = Some(bytes);

    Ok(())
}

#[tauri::command]
async fn install_update_v2(app: tauri::AppHandle, channel: String, force_same_version: bool) -> Result<(), String> {
    let repo = option_env!("MADPOST_GITHUB_REPO").unwrap_or("");
    if repo.is_empty() { return Err("MADPOST_GITHUB_REPO no configurado.".to_string()); }

    let manifest_name = match channel.as_str() { "beta" => "beta-latest.json", _ => "stable-latest.json" };
    let endpoint = format!("https://raw.githubusercontent.com/{repo}/releases-manifest/{manifest_name}");

    let mut builder = app.updater_builder()
        .endpoints(vec![endpoint.parse().map_err(|e| format!("URL invalida: {e}"))?])
        .map_err(|e| format!("No se pudo configurar endpoint: {e}"))?;

    if force_same_version {
        builder = builder.version_comparator(|_current, _update| true);
    }

    if let Some(token) = option_env!("MADPOST_GITHUB_TOKEN").filter(|t| !t.is_empty()) {
        builder = builder.header("Authorization", format!("Bearer {token}"))
            .map_err(|e| format!("Header auth: {e}"))?;
    }

    let updater = builder.build().map_err(|e| format!("No se pudo construir updater: {e}"))?;

    let update = updater.check().await
        .map_err(|e| format!("Error verificando: {e}"))?
        .ok_or_else(|| "No hay actualizacion disponible.".to_string())?;

    let state = app.state::<DownloadedUpdate>();
    let bytes = state.0.lock().unwrap().take()
        .ok_or_else(|| "No hay descarga lista. Ejecuta download_update primero.".to_string())?;

    update.install(bytes).map_err(|e| format!("Error instalando: {e}"))?;

    Ok(())
}

#[tauri::command]
fn open_help_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) { return Err("La URL de ayuda no es valida".to_string()); }
    Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", &url]).spawn().map(|_| ()).map_err(|error| error.to_string())
}

#[tauri::command]
fn save_export_file(path: String, bytes: Vec<u8>) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("No se selecciono un archivo de destino.".to_string());
    }
    fs::write(&path, bytes).map_err(|error| format!("No fue posible guardar el archivo: {error}"))?;
    Command::new("explorer.exe").arg(&path).spawn().map_err(|error| format!("No fue posible abrir el archivo: {error}"))?;
    Ok(())
}

#[tauri::command]
fn save_and_open_cash_close_pdf(app: tauri::AppHandle, file_name: String, bytes: Vec<u8>) -> Result<String, String> {
    if !file_name.starts_with("cierre-caja-") || !file_name.ends_with(".pdf") || file_name.contains(['/', '\\']) {
        return Err("El nombre del reporte no es valido.".to_string());
    }
    let directory = app.path().app_data_dir().map_err(|error| error.to_string())?.join("cierres");
    fs::create_dir_all(&directory).map_err(|error| format!("No fue posible crear la carpeta de cierres: {error}"))?;
    let target = directory.join(&file_name);
    fs::write(&target, bytes).map_err(|error| format!("No fue posible guardar el PDF: {error}"))?;
    Command::new("explorer.exe").arg(&target).spawn().map_err(|error| format!("No fue posible abrir el PDF: {error}"))?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
fn save_and_open_invoice_pdf(app: tauri::AppHandle, session_number: u32, file_name: String, bytes: Vec<u8>) -> Result<String, String> {
    if !file_name.ends_with(".pdf") || file_name.contains(['/', '\\']) {
        return Err("El nombre de la factura no es valido.".to_string());
    }
    let directory = app.path().app_data_dir().map_err(|e| e.to_string())?.join("facturas").join(format!("caja-{session_number}"));
    fs::create_dir_all(&directory).map_err(|e| format!("No fue posible crear la carpeta de facturas: {e}"))?;
    let target = directory.join(&file_name);
    fs::write(&target, bytes).map_err(|e| format!("No fue posible guardar la factura: {e}"))?;
    Command::new("explorer.exe").arg(&target).spawn().map_err(|e| format!("No fue posible abrir la factura: {e}"))?;
    Ok(target.to_string_lossy().to_string())
}

/// Convierte un string UTF-8 a bytes CP850 usando WideCharToMultiByte de Windows.
fn to_cp850(s: &str) -> Vec<u8> {
    use std::ffi::c_int;
    #[link(name = "kernel32")]
    extern "system" {
        fn WideCharToMultiByte(
            code_page: u32, flags: u32,
            wide_str: *const u16, wide_len: c_int,
            mb_str: *mut u8, mb_len: c_int,
            default_char: *const u8, used_default: *mut i32,
        ) -> c_int;
    }
    let wide: Vec<u16> = s.encode_utf16().collect();
    if wide.is_empty() { return Vec::new(); }
    unsafe {
        let len = WideCharToMultiByte(850, 0, wide.as_ptr(), wide.len() as c_int, std::ptr::null_mut(), 0, b"?".as_ptr(), std::ptr::null_mut());
        if len <= 0 { return s.as_bytes().to_vec(); }
        let mut buf = vec![0u8; len as usize];
        WideCharToMultiByte(850, 0, wide.as_ptr(), wide.len() as c_int, buf.as_mut_ptr(), len, b"?".as_ptr(), std::ptr::null_mut());
        buf
    }
}

#[tauri::command]
fn print_comanda(printer_name: String, lines: Vec<String>) -> Result<(), String> {
    let mut bytes: Vec<u8> = Vec::new();
    // ESC/POS init
    bytes.extend_from_slice(&[0x1B, 0x40]);
    // Center alignment
    bytes.extend_from_slice(&[0x1B, 0x61, 0x01]);
    for (i, line) in lines.iter().enumerate() {
        // Bold on for first 3 lines (header: comanda number, table name, timestamp)
        let bold = i < 3;
        if bold { bytes.extend_from_slice(&[0x1B, 0x45, 0x01]); }
        // Left alignment after header
        if i == 3 { bytes.extend_from_slice(&[0x1B, 0x61, 0x00]); }
        bytes.extend_from_slice(&to_cp850(line));
        bytes.push(b'\n');
        if bold { bytes.extend_from_slice(&[0x1B, 0x45, 0x00]); }
    }
    // Feed and cut
    bytes.extend_from_slice(&[0x1B, 0x64, 0x04]);
    bytes.extend_from_slice(&[0x1D, 0x56, 0x41, 0x00]);
    send_raw_to_printer(&printer_name, &bytes)
}

#[tauri::command]
fn open_cash_drawer(printer_name: String) -> Result<(), String> {
    // ESC/POS pulse drawer pin 2: ESC p m t1 t2
    let pulse: &[u8] = &[0x1B, 0x70, 0x00, 0x19, 0xFA];
    send_raw_to_printer(&printer_name, pulse)
}

fn send_raw_to_printer(printer_name: &str, data: &[u8]) -> Result<(), String> {
    use std::ffi::CString;
    use std::ptr;

    #[allow(non_camel_case_types)]
    type HANDLE = *mut std::ffi::c_void;
    #[allow(non_camel_case_types)]
    type BOOL = i32;
    #[allow(non_camel_case_types)]
    type DWORD = u32;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct DOC_INFO_1A {
        pDocName: *const i8,
        pOutputFile: *const i8,
        pDatatype: *const i8,
    }

    #[link(name = "winspool", kind = "dylib")]
    extern "system" {
        fn OpenPrinterA(name: *const i8, handle: *mut HANDLE, defaults: *mut std::ffi::c_void) -> BOOL;
        fn StartDocPrinterA(handle: HANDLE, level: DWORD, info: *const DOC_INFO_1A) -> DWORD;
        fn StartPagePrinter(handle: HANDLE) -> BOOL;
        fn WritePrinter(handle: HANDLE, buf: *const std::ffi::c_void, count: DWORD, written: *mut DWORD) -> BOOL;
        fn EndPagePrinter(handle: HANDLE) -> BOOL;
        fn EndDocPrinter(handle: HANDLE) -> BOOL;
        fn ClosePrinter(handle: HANDLE) -> BOOL;
    }

    let name_c = CString::new(printer_name).map_err(|e| e.to_string())?;
    let doc_name = CString::new("ESC/POS").unwrap();
    let datatype = CString::new("RAW").unwrap();

    unsafe {
        let mut handle: HANDLE = ptr::null_mut();
        if OpenPrinterA(name_c.as_ptr(), &mut handle, ptr::null_mut()) == 0 {
            return Err(format!("No se pudo abrir la impresora '{printer_name}'"));
        }
        let doc = DOC_INFO_1A { pDocName: doc_name.as_ptr(), pOutputFile: ptr::null(), pDatatype: datatype.as_ptr() };
        if StartDocPrinterA(handle, 1, &doc) == 0 { ClosePrinter(handle); return Err("StartDocPrinter fallo".into()); }
        if StartPagePrinter(handle) == 0 { EndDocPrinter(handle); ClosePrinter(handle); return Err("StartPagePrinter fallo".into()); }
        let mut written: DWORD = 0;
        WritePrinter(handle, data.as_ptr() as *const _, data.len() as DWORD, &mut written);
        EndPagePrinter(handle);
        EndDocPrinter(handle);
        ClosePrinter(handle);
    }
    Ok(())
}

#[tauri::command]
fn list_printers() -> Result<Vec<String>, String> {
    #[cfg(target_os = "windows")]
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", "Get-CimInstance Win32_Printer | Select-Object -ExpandProperty Name"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| format!("No fue posible consultar las impresoras: {error}"))?;
    if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).trim().to_string()); }
    let virtual_printers = ["microsoft print to pdf", "microsoft xps document writer", "onenote", "fax", "adobe pdf", "cutepdf", "bullzip", "dopdf", "pdfcreator", "pdf24", "nitro pdf", "foxit pdf"];
    Ok(String::from_utf8_lossy(&output.stdout).lines().map(str::trim).filter(|name| !name.is_empty()).filter(|name| { let normalized = name.to_lowercase(); !virtual_printers.iter().any(|virtual_name| normalized.contains(virtual_name)) }).map(str::to_string).collect())
}

#[tauri::command]
fn store_logo(app: tauri::AppHandle, source_path: String) -> Result<String, String> {
    let source = std::path::Path::new(&source_path);
    let extension = source.extension().and_then(|value| value.to_str()).unwrap_or("").to_lowercase();
    if !["png", "jpg", "jpeg", "gif"].contains(&extension.as_str()) { return Err("Selecciona una imagen PNG, JPG o GIF.".to_string()); }
    let logos_dir = app.path().app_data_dir().map_err(|error| error.to_string())?.join("logos");
    fs::create_dir_all(&logos_dir).map_err(|error| error.to_string())?;
    let target = logos_dir.join(format!("logo.{extension}"));
    fs::copy(source, &target).map_err(|error| format!("No fue posible copiar el logo: {error}"))?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
fn open_backups_folder(app: tauri::AppHandle) -> Result<(), String> {
    let directory = app.path().app_data_dir().map_err(|error| error.to_string())?.join("backups");
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    Command::new("explorer.exe").arg(directory).spawn().map(|_| ()).map_err(|error| format!("No fue posible abrir la carpeta de copias: {error}"))
}

#[tauri::command]
fn r2_configuration() -> r2_native::R2ConnectionCheck { r2_native::configuration_status() }
#[tauri::command]
fn r2_test_connection() -> r2_native::R2ConnectionCheck { r2_native::configuration_check() }
#[tauri::command]
fn r2_list_objects(prefix: String) -> Result<String, String> { r2_native::list_objects(prefix) }
#[tauri::command]
fn r2_put_object(key: String, body: Vec<u8>) -> Result<(), String> { r2_native::put_object(key, body) }
#[tauri::command]
fn r2_delete_object(key: String) -> Result<(), String> { r2_native::delete_object(key) }

#[derive(Serialize)]
struct TaskRegistrationResult { skipped: bool, messages: Vec<String> }

#[tauri::command]
fn ensure_scheduled_tasks_registered() -> TaskRegistrationResult {
    // Registro de tareas de Windows deshabilitado.
    // El backup se ejecuta en background mientras la app esta abierta (BackupService en JS).
    TaskRegistrationResult { skipped: true, messages: vec!["Task registration disabled: backup runs in-app".to_string()] }
}


#[tauri::command]
fn export_db_backup(dest_path: String) -> Result<(), String> {
    let src = std::path::PathBuf::from(env::var("APPDATA").map_err(|_| "APPDATA no disponible".to_string())?)
        .join("com.madpost.desktop").join("madpost.db");
    fs::copy(&src, &dest_path).map_err(|e| format!("No fue posible exportar la base de datos: {e}"))?;
    Ok(())
}

#[tauri::command]
fn restore_db_backup(src_path: String) -> Result<(), String> {
    let dest = std::path::PathBuf::from(env::var("APPDATA").map_err(|_| "APPDATA no disponible".to_string())?)
        .join("com.madpost.desktop").join("madpost.db");
    fs::copy(&src_path, &dest).map_err(|e| format!("No fue posible restaurar la base de datos: {e}"))?;
    Ok(())
}

#[tauri::command]
fn exit_app(app: tauri::AppHandle) {
    app.restart();
}


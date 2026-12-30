//! Tauri qatlami: UI'dan keladigan chaqiruvlarni mail-core servisiga uzatadi.
//! Barcha mantiq crates/mail-core ichida (u yerda testlar ham bor).

use std::sync::Arc;

use mail_core::app::{NewAccount, Service};
use mail_core::discover::Discovery;
use mail_core::error::ErrorPayload;
use mail_core::message::{FullMessage, Summary};
use mail_core::secrets::Keyring;
use mail_core::smtp::Outgoing;
use mail_core::{Account, Folder};
use tauri::plugin::{Builder as PluginBuilder, TauriPlugin};
use tauri::{Manager, State, Url, Wry};
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, ErrorPayload>;

fn err(e: mail_core::Error) -> ErrorPayload {
    ErrorPayload::from(&e)
}

#[tauri::command]
async fn get_account(svc: State<'_, Service>) -> Res<Option<Account>> {
    svc.account().await.map_err(err)
}

#[tauri::command]
async fn discover(svc: State<'_, Service>, email: String) -> Res<Discovery> {
    svc.discover(&email).await.map_err(err)
}

#[tauri::command]
async fn add_account(svc: State<'_, Service>, input: NewAccount) -> Res<Account> {
    svc.add_account(input).await.map_err(err)
}

#[tauri::command]
async fn remove_account(svc: State<'_, Service>) -> Res<()> {
    svc.remove_account().await.map_err(err)
}

#[tauri::command]
async fn list_messages(svc: State<'_, Service>, folder: Folder) -> Res<Vec<Summary>> {
    svc.list(folder).await.map_err(err)
}

#[tauri::command]
async fn get_message(svc: State<'_, Service>, folder: Folder, uid: u32) -> Res<FullMessage> {
    svc.get(folder, uid).await.map_err(err)
}

#[tauri::command]
async fn set_seen(svc: State<'_, Service>, folder: Folder, uid: u32, seen: bool) -> Res<()> {
    svc.set_seen(folder, uid, seen).await.map_err(err)
}

#[tauri::command]
async fn move_message(svc: State<'_, Service>, folder: Folder, uid: u32, target: Folder) -> Res<()> {
    svc.move_to(folder, uid, target).await.map_err(err)
}

#[tauri::command]
async fn delete_message(svc: State<'_, Service>, folder: Folder, uid: u32) -> Res<()> {
    svc.delete(folder, uid).await.map_err(err)
}

#[tauri::command]
async fn send_message(svc: State<'_, Service>, mail: Outgoing, draft_uid: Option<u32>) -> Res<()> {
    svc.send(mail, draft_uid).await.map_err(err)
}

#[tauri::command]
async fn save_draft(svc: State<'_, Service>, mail: Outgoing, draft_uid: Option<u32>) -> Res<Option<u32>> {
    svc.save_draft(mail, draft_uid).await.map_err(err)
}

/// Ilovaning o'z sahifasi (yoki xat ko'rsatiladigan `about:srcdoc`) ekanini tekshiradi
fn is_app_url(url: &Url, dev_url: Option<&Url>) -> bool {
    matches!(url.scheme(), "tauri" | "about")
        || url.host_str() == Some("tauri.localhost")
        || dev_url.is_some_and(|dev| dev.origin() == url.origin())
}

/// Xatdagi havolalar tashqi brauzerda ochiladi, ilova oynasi esa hech qachon begona saytga o'tmaydi.
/// WebKitGTK sandbox'dagi iframe ichida JS "click" hodisasini bermaydi, shuning uchun shu yerda ushlaymiz.
fn external_links() -> TauriPlugin<Wry> {
    PluginBuilder::new("external-links")
        .on_navigation(|webview, url| {
            let dev_url = if tauri::is_dev() { webview.config().build.dev_url.as_ref() } else { None };
            if is_app_url(url, dev_url) {
                return true;
            }
            if matches!(url.scheme(), "http" | "https" | "mailto") {
                if let Err(e) = webview.opener().open_url(url.as_str(), None::<&str>) {
                    eprintln!("could not open link: {e}");
                }
            }
            false
        })
        .build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(external_links())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            let keyring = Keyring::new(app.config().identifier.clone());
            app.manage(Service::new(dir, Arc::new(keyring)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_account,
            discover,
            add_account,
            remove_account,
            list_messages,
            get_message,
            set_seen,
            move_message,
            delete_message,
            send_message,
            save_draft,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_app_pages_stay_in_window() {
        let dev = Url::parse("http://localhost:1420").unwrap();
        let ok = |u: &str, dev: Option<&Url>| is_app_url(&Url::parse(u).unwrap(), dev);
        assert!(ok("tauri://localhost/index.html", None));
        assert!(ok("about:srcdoc", None));
        assert!(ok("http://localhost:1420/", Some(&dev)));
        assert!(!ok("http://localhost:1420/", None));
        assert!(!ok("https://example.com/", Some(&dev)));
        assert!(!ok("file:///etc/passwd", None));
        assert!(!ok("mailto:a@example.org", None));
    }
}

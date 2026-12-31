//! jdesk in a window of its own. The helper in WSL serves the interface, and this window only shows it.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use jdesk_window::{Destination, Problem, Windows, connect, destination};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_window_state::StateFlags;

const WINDOW: &str = "main";

/// What the window knows of the helper.
#[derive(Default)]
struct Helper {
    /// The port the window is signed in to. The token is not kept.
    port: Mutex<Option<u16>>,
    is_connecting: AtomicBool,
}

impl Helper {
    fn port(&self) -> Option<u16> {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_port(&self, port: u16) {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner) = Some(port);
    }
}

fn main() -> tauri::Result<()> {
    let size_and_place = StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED;
    tauri::Builder::default()
        // It has to be the first plugin, so that a second start ends before anything else runs.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Err(error) = bring_to_front(app) {
                eprintln!("could not bring the window to the front: {error}");
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(size_and_place)
                .build(),
        )
        .manage(Helper::default())
        .setup(|app| {
            open_window(app.handle())?;
            start_connecting(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
}

fn open_window(app: &AppHandle) -> tauri::Result<()> {
    let for_links = app.clone();
    let window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html".into()))
        .title("jdesk")
        .inner_size(1280.0, 800.0)
        .min_inner_size(480.0, 400.0)
        // Shown once its size and place are back.
        .visible(false)
        .zoom_hotkeys_enabled(true)
        // Tauri's own handler keeps dropped files and dragged panels from the page.
        .disable_drag_drop_handler()
        .on_navigation(move |url| may_open_here(&for_links, url))
        .on_new_window(|url, _| {
            // No helper has a page here, so a web address goes to the browser.
            if destination(&url, None) == Destination::Browser {
                open_in_browser(&url);
            }
            NewWindowResponse::Deny
        })
        .on_document_title_changed(|window, title| {
            if let Err(error) = window.set_title(&title) {
                eprintln!("could not change the title: {error}");
            }
        })
        .build()?;
    window.show()
}

fn bring_to_front(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(WINDOW) else {
        return Ok(());
    };
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

/// Whether the window may go to this address. Frames don't come through here.
fn may_open_here(app: &AppHandle, url: &Url) -> bool {
    match destination(url, app.state::<Helper>().port()) {
        Destination::Window => return true,
        Destination::StartPage => {
            // While the window is made, `setup` starts the search itself.
            if app.get_webview_window(WINDOW).is_some() {
                start_connecting(app);
            }
            return true;
        }
        Destination::Browser => open_in_browser(url),
        Destination::Nowhere => {}
    }
    false
}

fn open_in_browser(url: &Url) {
    if let Err(error) = tauri_plugin_opener::open_url(url, None::<&str>) {
        eprintln!("could not open the browser: {error}");
    }
}

/// Looks for the helper on a thread of its own, because it can take a minute. A second call meanwhile does nothing.
fn start_connecting(app: &AppHandle) {
    if app
        .state::<Helper>()
        .is_connecting
        .swap(true, Ordering::SeqCst)
    {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        if let Err(error) = show_helper(&app) {
            eprintln!("could not open the page: {error}");
        }
        app.state::<Helper>()
            .is_connecting
            .store(false, Ordering::SeqCst);
    });
}

/// Opens the helper's start address, or the page that says what is wrong.
fn show_helper(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(WINDOW) else {
        return Ok(());
    };
    match connect(&Windows) {
        Ok(address) => {
            app.state::<Helper>().set_port(address.port());
            window.navigate(address.url().clone())
        }
        Err(problem) => show_problem(&window, &problem),
    }
}

fn show_problem(window: &WebviewWindow, problem: &Problem) -> tauri::Result<()> {
    window.navigate(problem.notice().page().map_err(tauri::Error::InvalidUrl)?)
}

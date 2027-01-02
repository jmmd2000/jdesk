//! jdesk in a window of its own. The helper in WSL serves the interface, and this window only shows it.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Instant;

use jdesk_window::{
    Destination, Need, Place, Problem, Session, Windows, connect, destination, is_interface, log,
    need, new_window_destination, page, set_up, waiting_count,
};
use tauri::image::Image;
use tauri::path::BaseDirectory;
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{
    AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    include_image,
};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_window_state::StateFlags;

/// The helper for WSL, of the same release as the window.
const ARCHIVE: &str = "jdesk-linux-x64.tar.gz";
/// What "Open without updating" adds to the address of the start page.
const KEEP: &str = "keep";
const WINDOW: &str = "main";
/// The pictures for the taskbar icon, for one chat that waits up to ten and more.
const COUNTS: [Image<'_>; 10] = [
    include_image!("icons/count-1.png"),
    include_image!("icons/count-2.png"),
    include_image!("icons/count-3.png"),
    include_image!("icons/count-4.png"),
    include_image!("icons/count-5.png"),
    include_image!("icons/count-6.png"),
    include_image!("icons/count-7.png"),
    include_image!("icons/count-8.png"),
    include_image!("icons/count-9.png"),
    include_image!("icons/count-more.png"),
];

/// What the window knows of the helper.
#[derive(Default)]
struct Helper {
    /// The port the window is signed in to. The token is not kept.
    port: Mutex<Option<u16>>,
    /// The page to open once the window is signed in.
    place: Mutex<Option<Place>>,
    /// Keeps WSL running while the window is open.
    session: Mutex<Option<Session>>,
    is_connecting: AtomicBool,
}

impl Helper {
    fn port(&self) -> Option<u16> {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_port(&self, port: u16) {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner) = Some(port);
    }

    fn set_place(&self, place: Place) {
        *self.place.lock().unwrap_or_else(PoisonError::into_inner) = Some(place);
    }

    /// Opens a WSL session unless one is open. A failure shows when the helper is looked for.
    fn hold_session(&self) {
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        if session.as_mut().is_some_and(Session::is_open) {
            return;
        }
        match Session::open() {
            Ok(opened) => *session = Some(opened),
            Err(error) => log::note(&format!("could not keep WSL running: {error}")),
        }
    }

    fn take_place(&self) -> Option<Place> {
        let mut place = self.place.lock().unwrap_or_else(PoisonError::into_inner);
        place.take()
    }
}

fn main() -> tauri::Result<()> {
    let size_and_place = StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED;
    tauri::Builder::default()
        // It has to be the first plugin, so that a second start ends before anything else runs. It passes the link of
        // that start on to the plugin for links.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Err(error) = bring_to_front(app) {
                log::note(&format!("could not bring the window to the front: {error}"));
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(size_and_place)
                .build(),
        )
        .plugin(tauri_plugin_deep_link::init())
        .manage(Helper::default())
        .setup(|app| {
            // The window works without it.
            let _ = log::open(&app.path().app_log_dir()?);
            log::note(&format!("started: version {}", app.package_info().version));
            open_window(app.handle())?;
            if let Some(place) = app.deep_link().get_current()?.and_then(first_place) {
                app.state::<Helper>().set_place(place);
            }
            let for_links = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                if let Some(place) = first_place(event.urls()) {
                    start_opening(&for_links, place);
                }
            });
            start_connecting(app.handle(), Update::Wanted);
            Ok(())
        })
        .build(tauri::generate_context!())?
        .run(|_, event| {
            if matches!(event, RunEvent::Exit) {
                log::note("stopped");
            }
        });
    Ok(())
}

fn open_window(app: &AppHandle) -> tauri::Result<()> {
    let for_links = app.clone();
    let for_new_windows = app.clone();
    let window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html".into()))
        .title("jdesk")
        .inner_size(1280.0, 800.0)
        .min_inner_size(480.0, 400.0)
        // Shown once its size and place are back.
        .visible(false)
        .zoom_hotkeys_enabled(true)
        // Tauri's own handler keeps dropped files and dragged panels from the page.
        .disable_drag_drop_handler()
        // WebView2 tells only the engine itself why a load failed. One that has no end here did not get through.
        .on_page_load(|_, load| match load.event() {
            PageLoadEvent::Started => log::note("a page starts to load"),
            PageLoadEvent::Finished => log::note("the page has loaded"),
        })
        .on_navigation(move |url| may_open_here(&for_links, url))
        .on_new_window(move |url, _| {
            match new_window_destination(&url, for_new_windows.state::<Helper>().port()) {
                Destination::Window => {
                    if let Some(window) = for_new_windows.get_webview_window(WINDOW)
                        && let Err(error) = window.navigate(url)
                    {
                        log::note(&format!("could not open a page in the window: {error}"));
                    }
                }
                Destination::Browser => open_in_browser(&url),
                Destination::StartPage | Destination::Nowhere => {}
            }
            NewWindowResponse::Deny
        })
        .on_document_title_changed(|window, title| {
            if let Err(error) = window.set_title(&title) {
                log::note(&format!("could not change the title: {error}"));
            }
            if let Err(error) = window.set_overlay_icon(count_picture(waiting_count(&title))) {
                log::note(&format!("could not change the taskbar icon: {error}"));
            }
        })
        .build()?;
    window.show()
}

/// `None` takes the picture off.
fn count_picture(count: usize) -> Option<Image<'static>> {
    let last = COUNTS.len() - 1;
    let index = count.checked_sub(1)?;
    COUNTS.into_iter().nth(index.min(last))
}

fn first_place(links: Vec<Url>) -> Option<Place> {
    links.iter().find_map(|link| Place::read(link.as_str()))
}

/// Opens a page on a thread of its own, because the window's address is asked of the thread that calls this.
fn start_opening(app: &AppHandle, place: Place) {
    let app = app.clone();
    thread::spawn(move || {
        if let Err(error) = open_place(&app, place) {
            log::note(&format!("could not open the page of an alert: {error}"));
        }
    });
}

fn open_place(app: &AppHandle, place: Place) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(WINDOW) else {
        return Ok(());
    };
    let page = window.url()?;
    if is_interface(&page, app.state::<Helper>().port()) {
        return window.navigate(place.asked_of(&page));
    }
    app.state::<Helper>().set_place(place);
    start_connecting(app, Update::Wanted);
    Ok(())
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
                let is_kept = url.query() == Some(KEEP);
                start_connecting(
                    app,
                    if is_kept {
                        Update::NotNow
                    } else {
                        Update::Wanted
                    },
                );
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
        log::note(&format!("could not open the browser: {error}"));
    }
}

/// Looks for the helper on a thread of its own, because it can take a minute. A second call meanwhile does nothing.
fn start_connecting(app: &AppHandle, update: Update) {
    if app
        .state::<Helper>()
        .is_connecting
        .swap(true, Ordering::SeqCst)
    {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        if let Err(error) = show_helper(&app, update) {
            log::note(&format!("could not open the page: {error}"));
        }
        app.state::<Helper>()
            .is_connecting
            .store(false, Ordering::SeqCst);
    });
}

/// Whether an older helper is updated before it is opened.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Update {
    Wanted,
    /// The user has pressed "Open without updating".
    NotNow,
}

/// Opens the helper's start address, or the page that says what is wrong. It first puts the helper in WSL when it is not
/// there, or is older than the window.
fn show_helper(app: &AppHandle, update: Update) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(WINDOW) else {
        return Ok(());
    };
    app.state::<Helper>().hold_session();
    if update == Update::Wanted
        && let Err((problem, can_keep)) = bring_up_to_date(app, &window)
    {
        return show_problem(&window, &problem, can_keep);
    }
    let start = Instant::now();
    let found = connect(&Windows);
    let took = start.elapsed().as_millis();
    match found {
        Ok(address) => {
            log::note(&format!("found the helper in {took} ms"));
            app.state::<Helper>().set_port(address.port());
            let place = app.state::<Helper>().take_place();
            window.navigate(address.url_to(place.as_ref()))
        }
        Err(problem) => {
            log::note(&format!("no helper after {took} ms"));
            show_problem(&window, &problem, false)
        }
    }
}

/// Fails with the problem, and with whether the helper that is there can be opened as it is.
fn bring_up_to_date(app: &AppHandle, window: &WebviewWindow) -> Result<(), (Problem, bool)> {
    let own = app.package_info().version.to_string();
    let need = need(&Windows, &own).map_err(|problem| (problem, false))?;
    if need == Need::Nothing {
        return Ok(());
    }
    log::note(&format!("puts the helper {own} in WSL"));
    let archive = app.path().resolve(ARCHIVE, BaseDirectory::Resource);
    // A window that was built alone has none, and then tells of a missing helper itself.
    let Some(archive) = archive.ok().and_then(|path| fs::read(path).ok()) else {
        return Ok(());
    };
    let show = |step| {
        let shown = page(step, &need, &own)
            .map_err(tauri::Error::InvalidUrl)
            .and_then(|page| window.navigate(page));
        if let Err(error) = shown {
            log::note(&format!("could not show a step of the setup: {error}"));
        }
    };
    set_up(&Windows, &archive, &need, show)
        .map_err(|problem| (problem, matches!(need, Need::Update { .. })))
}

fn show_problem(window: &WebviewWindow, problem: &Problem, can_keep: bool) -> tauri::Result<()> {
    let notice = problem.notice();
    log::note(&format!("shows a problem: {problem}. {}", notice.details));
    window.navigate(notice.page(can_keep).map_err(tauri::Error::InvalidUrl)?)
}

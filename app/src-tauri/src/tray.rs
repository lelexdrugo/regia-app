//! The icon in the notification area (#481, ADR 0002). Closing the window does not stop the controller: the app
//! stays here while the controller is on or paused, and the icon's menu opens the window, pauses or resumes the
//! controller, and quits. «Quit» stops the controller and releases its lock before the app exits. The menu is a
//! native gesture: it asks no confirmation. A smoke run has no icon.

use std::sync::mpsc;

use regia_i18n::Catalog;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Runtime};

use crate::controller::{ControllerHost, Desired, State};
use crate::settings::Store;

/// The icon's id: the app has one.
pub const ID: &str = "main";

/// The icon's menu, kept for an icon made again ([`restore`]).
pub struct TrayMenu<R: Runtime> {
    menu: Menu<R>,
    /// The item that pauses or resumes, whose words follow the controller.
    toggle: MenuItem<R>,
}

fn catalog<R: Runtime>(app: &AppHandle<R>) -> Catalog {
    Catalog::new(app.state::<Store>().load().speaks())
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let words = catalog(app);
    let open_item = MenuItem::with_id(
        app,
        "open",
        words.message("console-tray-open"),
        true,
        None::<&str>,
    )?;
    let toggle_item = MenuItem::with_id(
        app,
        "toggle",
        words.message("console-tray-pause"),
        false,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(
        app,
        "quit",
        words.message("console-tray-quit"),
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&open_item, &toggle_item, &quit_item])?;
    // The app's own listener, not the icon's: Tauri keeps an icon's after the icon is gone, so one for each icon made
    // would do every action twice.
    app.on_menu_event(|app, event| match event.id().as_ref() {
        "open" => show(app),
        "toggle" => toggle_controller(app),
        "quit" => quit(app),
        _ => {}
    });
    icon(app, &menu)?;
    app.manage(TrayMenu {
        menu,
        toggle: toggle_item,
    });
    // A controller that ends by itself, and a start that waited for a round, change the words with no action after them.
    let changed = app.clone();
    app.state::<ControllerHost>()
        .on_change(move || refresh(&changed));
    refresh(app);
    Ok(())
}

fn icon<R: Runtime>(app: &AppHandle<R>, menu: &Menu<R>) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip(regia_identity::PRODUCT_NAME)
        .menu(menu)
        .show_menu_on_left_click(true);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Takes the window and the icon away, before Tauri's own cleanup does: on the main thread, the only one that can destroy
/// the icon's hidden window. Left alive, that window would show a second icon once Explorer starts again. The app's
/// window goes first: closed with no icon, it would end the app instead of hiding ([`crate::close_to_tray`]).
pub fn remove<R: Runtime>(app: &AppHandle<R>) {
    if app.try_state::<TrayMenu<R>>().is_none() {
        return;
    }
    let (removed, wait) = mpsc::channel();
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window("main") {
            let _ = window.hide();
        }
        drop(handle.remove_tray_by_id(ID));
        let _ = removed.send(());
    });
    if asked.is_ok() {
        // An error is a main thread that ended meanwhile, and the icon with it.
        let _ = wait.recv();
    }
}

/// The icon again, with its menu, in an app that had taken it away and stays (#999). Nothing where [`build`] made none.
pub fn restore<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(kept) = handle.try_state::<TrayMenu<R>>() else {
            return;
        };
        if handle.tray_by_id(ID).is_none()
            && let Err(error) = icon(&handle, &kept.menu)
        {
            eprintln!("tray: {error}");
        }
    });
}

/// The main window, shown and in front.
pub fn show<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Pauses a controller that is on, resumes one that is paused or was blocked; an off controller is turned on only
/// from the window, with its confirmation. Off the main thread: both write files, and a resume opens the state.
pub fn toggle_controller<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let host = app.state::<ControllerHost>();
        let status = host.status();
        let outcome = match status.state {
            State::On => host.pause(),
            // On, and stopping for an update that may still not start (#999): the pause holds in either case.
            State::Off if status.desired == Desired::On => host.pause(),
            State::Paused | State::Blocked | State::Failed => host.resume(None, &catalog(&app)),
            State::Off => return,
        };
        if let Err(error) = outcome {
            eprintln!("console: {error}");
        }
        refresh(&app);
    });
}

/// «Quit»: the controller stops and releases its lock, then the app exits. Off the main thread, which the wait
/// would hold.
pub fn quit<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    app.state::<ControllerHost>().quit_asked();
    std::thread::spawn(move || {
        app.state::<ControllerHost>().quit();
        app.exit(0);
    });
}

/// The toggle's words and whether it does anything, after a change of the controller. The state is read on the main
/// thread, where the words change, one refresh after the other: of two changes close together the last one stays.
pub fn refresh<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(kept) = handle.try_state::<TrayMenu<R>>() else {
            return;
        };
        let (id, enabled) = match handle.state::<ControllerHost>().status().state {
            State::On => ("console-tray-pause", true),
            State::Paused | State::Blocked | State::Failed => ("console-tray-resume", true),
            State::Off => ("console-tray-pause", false),
        };
        let _ = kept.toggle.set_text(catalog(&handle).message(id));
        let _ = kept.toggle.set_enabled(enabled);
    });
}

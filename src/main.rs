mod lib;
mod ui;
mod widgets;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gtk::prelude::*;
use gtk::{gdk, glib, Application, ApplicationWindow, CssProvider, StyleContext};

use crate::lib::notification_server::{self, Event, Notification};
use barricade_sdk::widget_manage::parcer::{modified_time, Parser};
use barricade_sdk::window_manage::app::{Anchor, AppType, BarricadeApp};
use gtk_layer_shell::Layer;
use ui::{ui_calendar::UiCalendar, ui_notification::UiNotification};

#[derive(Clone, Default)]
pub struct NotificationStore {
    pub events: Rc<RefCell<Vec<Event>>>,
    pub items: Rc<RefCell<HashMap<u32, Notification>>>,
    pub popup_open_count: Rc<Cell<u64>>,
}

impl NotificationStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&self, ev: Event) {
        match &ev {
            Event::Notify(n) => {
                self.items.borrow_mut().insert(n.id, n.clone());
            }
            Event::Close(id) => {
                self.items.borrow_mut().remove(id);
            }
        }
        self.events.borrow_mut().push(ev);
    }

    pub fn notify_popup_opened(&self) {
        let next = self.popup_open_count.get().wrapping_add(1);
        self.popup_open_count.set(next);
    }
}

fn main() -> anyhow::Result<()> {
    let barricade = BarricadeApp::new(
        "ru.bst.Barricade.notifications",
        AppType::DeadlessPopup,
        Layer::Overlay,
        Anchor::Top,
        15,
    );

    barricade.run_deadless_popup(
        // 1. Запуск бэкенда (один раз при старте демона)
        |_app| {
            let store = NotificationStore::new();
            let (conn, rx) = lib::notification_server::start()?;
            let store_rx = store.clone();

            glib::timeout_add_local(Duration::from_millis(50), move || {
                let _keep_alive = &conn;
                while let Ok(ev) = rx.try_recv() {
                    store_rx.add(ev);
                }
                glib::ControlFlow::Continue
            });

            Ok(store)
        },
        // 3. UI постоянных окон на мониторах (всплывающие тосты уведомлений)
        |win, app, monitor, display_cfg, store| {
            let _ui = ui::ui_notification::UiNotification::new(
                win,
                app,
                store,
                monitor.clone(),
                display_cfg.cloned(),
            );
        },
        // 4. UI интерактивного попапа по клику/команде (календарь/список уведомлений)
        |win, app, store| {
            ui::ui_calendar::UiCalendar::new(win, app, store)
                .map(|_| ())
                .map_err(|e| anyhow::anyhow!("{e}"))
        },
    )
}

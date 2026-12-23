//! ext-idle-notify-v1: lets panels, idle daemons and shells observe user
//! inactivity (with idle inhibitors honored unless `get_input_idle_notification`
//! is used).

use crate::state::locked;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use smithay::reexports::{
    wayland_protocols::ext::idle_notify::v1::server::{
        ext_idle_notification_v1::{self, ExtIdleNotificationV1},
        ext_idle_notifier_v1::{self, ExtIdleNotifierV1},
    },
    wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
        backend::{ClientId, GlobalId},
    },
};

use crate::state::Sora;

const NOTIFIER_VERSION: u32 = 2;

pub struct IdleNotificationData {
    timeout: Duration,
    ignore_inhibitor: bool,
    state: Mutex<IdleState>,
}

struct IdleState {
    last_active: Instant,
    idle: bool,
}

pub struct IdleNotifyState {
    notifications: Vec<ExtIdleNotificationV1>,
}

impl IdleNotifyState {
    pub fn new(dh: &DisplayHandle) -> Self {
        let _global: GlobalId =
            dh.create_global::<Sora, ExtIdleNotifierV1, _>(NOTIFIER_VERSION, ());
        Self {
            notifications: Vec::new(),
        }
    }

    fn push(&mut self, notification: ExtIdleNotificationV1) {
        self.notifications.push(notification);
    }

    fn remove(&mut self, notification: &ExtIdleNotificationV1) {
        let id = notification.id();
        self.notifications.retain(|n| n.id() != id);
    }

    /// Any real user input counts as activity and resumes idle notifications.
    pub fn activity(&mut self) {
        self.notifications.retain(|n| n.is_alive());
        let now = Instant::now();
        for notification in &self.notifications {
            let Some(data) = notification.data::<IdleNotificationData>() else {
                continue;
            };
            let was_idle = {
                let mut state = locked(&data.state);
                state.last_active = now;
                let was_idle = state.idle;
                state.idle = false;
                was_idle
            };
            if was_idle {
                notification.resumed();
            }
        }
    }

    /// Called from the compositor tick to send `idled` events when due.
    pub fn tick(&mut self, inhibited: bool) {
        self.notifications.retain(|n| n.is_alive());
        let now = Instant::now();
        for notification in &self.notifications {
            let Some(data) = notification.data::<IdleNotificationData>() else {
                continue;
            };
            let send_idled = {
                let mut state = locked(&data.state);
                if data.ignore_inhibitor || !inhibited {
                    if !state.idle && now.duration_since(state.last_active) >= data.timeout {
                        state.idle = true;
                        true
                    } else {
                        false
                    }
                } else {
                    if state.idle {
                        state.idle = false;
                        drop(state);
                        notification.resumed();
                    }
                    false
                }
            };
            if send_idled {
                notification.idled();
            }
        }
    }
}

impl GlobalDispatch<ExtIdleNotifierV1, (), Sora> for IdleNotifyState {
    fn bind(
        _state: &mut Sora,
        _dh: &DisplayHandle,
        _client: &Client,
        resource: New<ExtIdleNotifierV1>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Sora>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<ExtIdleNotifierV1, (), Sora> for IdleNotifyState {
    fn request(
        state: &mut Sora,
        _client: &Client,
        _notifier: &ExtIdleNotifierV1,
        request: ext_idle_notifier_v1::Request,
        _data: &(),
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, Sora>,
    ) {
        match request {
            ext_idle_notifier_v1::Request::GetIdleNotification {
                id,
                timeout,
                seat: _,
            } => {
                let notification = data_init.init(
                    id,
                    IdleNotificationData {
                        timeout: Duration::from_millis(timeout as u64),
                        ignore_inhibitor: false,
                        state: Mutex::new(IdleState {
                            last_active: Instant::now(),
                            idle: false,
                        }),
                    },
                );
                state.idle_notify.push(notification);
            }
            ext_idle_notifier_v1::Request::GetInputIdleNotification {
                id,
                timeout,
                seat: _,
            } => {
                let notification = data_init.init(
                    id,
                    IdleNotificationData {
                        timeout: Duration::from_millis(timeout as u64),
                        ignore_inhibitor: true,
                        state: Mutex::new(IdleState {
                            last_active: Instant::now(),
                            idle: false,
                        }),
                    },
                );
                state.idle_notify.push(notification);
            }
            ext_idle_notifier_v1::Request::Destroy => {}
            _ => {}
        }
    }
}

impl Dispatch<ExtIdleNotificationV1, IdleNotificationData, Sora> for IdleNotifyState {
    fn request(
        state: &mut Sora,
        _client: &Client,
        notification: &ExtIdleNotificationV1,
        request: ext_idle_notification_v1::Request,
        _data: &IdleNotificationData,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, Sora>,
    ) {
        if matches!(request, ext_idle_notification_v1::Request::Destroy) {
            state.idle_notify.remove(notification);
        }
    }

    fn destroyed(
        state: &mut Sora,
        _client: ClientId,
        notification: &ExtIdleNotificationV1,
        _data: &IdleNotificationData,
    ) {
        state.idle_notify.remove(notification);
    }
}

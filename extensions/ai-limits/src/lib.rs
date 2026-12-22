// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Example extension: the remaining usage limits of AI services.
//!
//! It asks each service the user has a sign-in or key for, and did not turn
//! off, for the usage of the user's account, on a
//! timer, and shows the answers in two widgets: `summary` for a bar and
//! `details` for a popup. The settings in `[extension.ai-limits]` of the
//! shell's configuration, which Settings > Extensions also changes, choose
//! the services; the buttons of `details` choose what is shown and are
//! remembered.

mod clock;
mod model;
mod view;

use std::cell::RefCell;
use std::mem;

use model::{Obstacle, Provider, refusal};
use view::{Prefs, Slot};

wit_bindgen::generate!({
    world: "extension",
    path: "../../wit",
});

/// Minutes between questions to a service when the settings give none.
const DEFAULT_INTERVAL_MINUTES: u64 = 5;

struct App {
    slots: Vec<Slot>,
    /// The services of the `summary` widget, in order.
    in_summary: Vec<Provider>,
    prefs: Prefs,
    /// Seconds between questions to a service.
    interval: u64,
}

/// What the settings say: the services to ask, those of the `summary`
/// widget, and the seconds between questions to a service.
struct Chosen {
    /// Each with whether the user turned it on.
    enabled: Vec<(Provider, bool)>,
    in_summary: Vec<Provider>,
    interval: u64,
}

impl Chosen {
    fn read() -> Self {
        let listed = |key: &str| {
            let (known, unknown) = view::providers(&setting(key)?);
            for name in unknown {
                log(&format!(
                    "the setting `{key}` names an unknown service `{name}`"
                ));
            }
            Some(known)
        };
        // The list is how the services were chosen before each had a
        // setting; configurations still hold it.
        let enabled = view::services(listed("providers").as_deref(), |provider| {
            setting(provider.id())?.parse().ok()
        });
        let in_summary = listed("summary")
            .filter(|named| !named.is_empty())
            .unwrap_or_else(|| enabled.iter().map(|&(provider, _)| provider).collect());
        let minutes = setting("interval_minutes")
            .and_then(|text| text.trim().parse().ok())
            .unwrap_or(DEFAULT_INTERVAL_MINUTES);
        Self {
            enabled,
            in_summary,
            interval: minutes.clamp(1, 24 * 60) * 60,
        }
    }
}

impl App {
    fn start() -> Self {
        let mut app = Self {
            slots: Vec::new(),
            in_summary: Vec::new(),
            prefs: Prefs::restore(&load_state()),
            interval: 0,
        };
        app.configure();
        app
    }

    /// Takes changed settings. A service still enabled keeps what it
    /// answered, one no longer enabled is dropped with the answer it
    /// awaits, and every service is asked again at once, as a key or the
    /// interval may be what changed.
    fn configure(&mut self) {
        let chosen = Chosen::read();
        let mut slots = mem::take(&mut self.slots);
        self.slots = { chosen.enabled.into_iter() }
            .map(|(provider, turned_on)| {
                let known = slots.iter().position(|slot| slot.provider == provider);
                let slot = known.map_or_else(|| Slot::new(provider), |at| slots.swap_remove(at));
                Slot {
                    turned_on,
                    asked_at: None,
                    ..slot
                }
            })
            .collect();
        self.in_summary = chosen.in_summary;
        self.interval = chosen.interval;
    }

    /// Asks every service that is due.
    fn ask_due(&mut self, now: u64) {
        let interval = self.interval;
        for slot in &mut self.slots {
            let due = slot.asked_at.is_none_or(|asked| now >= asked + interval);
            if slot.pending.is_none() && due {
                slot.asked_at = Some(now);
                let asked = ask(slot, now);
                slot.signed_out = matches!(asked, Err(Obstacle::SignedOut(_)));
                if let Err(Obstacle::SignedOut(error) | Obstacle::Broken(error)) = asked {
                    slot.report = None;
                    slot.error = Some(error);
                }
            }
        }
    }

    fn answered(&mut self, request: u32, outcome: Result<Response, String>) {
        let Some(slot) = self
            .slots
            .iter_mut()
            .find(|slot| slot.pending == Some(request))
        else {
            return;
        };
        slot.pending = None;
        let report = match outcome {
            Ok(response) if (200..300).contains(&response.status) => {
                slot.provider.report(&response.body)
            }
            Ok(response) => Err(refusal(slot.provider, response.status)),
            Err(error) => Err(format!("No answer: {error}")),
        };
        match report {
            Ok(report) => (slot.report, slot.error) = (Some(report), None),
            Err(error) => (slot.report, slot.error) = (None, Some(error)),
        }
    }

    fn pressed(&mut self, action: &str) {
        if action == "refresh" {
            for slot in &mut self.slots {
                slot.asked_at = None;
            }
        } else if self.prefs.toggle(action)
            && let Err(error) = save_state(&self.prefs.store())
        {
            log(&format!("the choice is not remembered: {error}"));
        }
    }
}

/// Starts the request for the usage of the slot's service.
fn ask(slot: &mut Slot, now: u64) -> Result<(), Obstacle> {
    let provider = slot.provider;
    let secret = match (provider.credentials_file(), provider.key_setting()) {
        (Some(file), _) => read_file(file).map_err(|error| Obstacle::unread(file, &error)),
        (None, Some(key)) => setting(key)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| {
                let hint = format!("Set `{key}` in [extension.ai-limits] of config.toml.");
                Obstacle::SignedOut(hint)
            }),
        (None, None) => Err(Obstacle::Broken("There is no way to sign in.".to_owned())),
    }?;
    let call = provider.call(&secret, now)?;
    let headers = call.headers.into_iter();
    let request = Request {
        method: "GET".to_owned(),
        url: call.url.to_owned(),
        headers: headers
            .map(|(name, value)| Header {
                name: name.to_owned(),
                value,
            })
            .collect(),
        body: None,
    };
    slot.pending = Some(fetch(&request).map_err(Obstacle::Broken)?);
    slot.plan = call.plan;
    Ok(())
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<T>(run: impl FnOnce(&mut App) -> T) -> T {
    APP.with_borrow_mut(|app| run(app.get_or_insert_with(App::start)))
}

struct AiLimits;

impl Guest for AiLimits {
    fn render(widget: String) -> Vec<Node> {
        let now = now();
        with_app(|app| {
            app.ask_due(now);
            match widget.as_str() {
                "summary" => view::summary(&app.slots, &app.in_summary, app.prefs),
                _ => view::details(&app.slots, app.prefs, now),
            }
        })
    }

    fn activate(_widget: String, action: String) {
        with_app(|app| app.pressed(&action));
    }

    fn fetched(request: u32, outcome: Result<Response, String>) {
        with_app(|app| app.answered(request, outcome));
    }

    fn settings_changed() {
        with_app(App::configure);
    }

    fn answer(_query: String) -> Vec<Answer> {
        // This extension answers no launcher queries.
        Vec::new()
    }

    fn run_answer(_id: String) {
        // This extension gives no answers to run.
    }

    fn shortcut(_id: String) {
        // This extension declares no shortcuts.
    }
}

export!(AiLimits);

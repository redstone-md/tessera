// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the assistant can do: each tool with what the model is told of it,
//! and what it does in Tessera. None of them deletes anything, runs a
//! command line or reads files, so that a misheard word costs little.

use chrono::Local;
use gpui::App;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::talk::{Call, Outcome, ToolSpec};
use crate::actions::Actions;
use crate::modules::day::add_task;
use crate::modules::media::Player;
use crate::modules::timer::{Timer, written};
use crate::platform::{AudioOutput, Battery, Shortcut};
use crate::runners::rank;

/// Actions of Tessera the model may have done as they stand, each with
/// what it is told of it.
const DEEDS: &[(&str, &str)] = &[
    ("media toggle", "play or pause what plays"),
    ("media next", "next track"),
    ("media previous", "previous track"),
    ("volume mute", "mute the sound or lift the mute"),
    ("volume mute-microphone", "mute the microphone or lift that"),
    ("brightness up", "a brighter display"),
    ("brightness down", "a darker display"),
    ("night-light on", "warm colors for the evening"),
    ("night-light off", "the usual colors"),
    ("quiet on", "do not disturb"),
    ("quiet off", "notifications again"),
    ("timer pause", "pause the timer or go on with it"),
    ("timer stop", "stop the timer"),
    ("screenshot", "save a picture of the displays"),
    ("wallpaper next", "another wallpaper"),
    ("desktop toggle", "show the desktop or the windows again"),
    ("taskview", "show all windows side by side"),
    ("popup settings", "open the settings of Tessera"),
    ("quick-settings", "open the quick settings"),
    ("notch shape", "turn the island into a notch or back"),
];

struct Tool {
    spec: ToolSpec,
    run: fn(&Value, &mut App) -> Result<String, String>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct Address {
    address: String,
}

#[derive(Deserialize)]
struct Percent {
    percent: u8,
}

#[derive(Deserialize)]
struct Minutes {
    minutes: u32,
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

/// The schema of an object with the one property `name`, which is asked
/// for.
fn one(name: &str, property: Value) -> Value {
    json!({
        "type": "object",
        "properties": { name: property },
        "required": [name],
        "additionalProperties": false,
    })
}

fn tools() -> Vec<Tool> {
    let tool = |name, description: String, takes, run| Tool {
        spec: ToolSpec {
            name,
            description,
            takes,
        },
        run,
    };
    let text = |description: &str| json!({ "type": "string", "description": description });
    let names: Vec<&str> = DEEDS.iter().map(|(name, _)| *name).collect();
    let deeds: Vec<String> = { DEEDS.iter() }
        .map(|(name, what)| format!("`{name}`: {what}"))
        .collect();
    vec![
        tool(
            "look_around",
            "Tells the local time and date, the track that plays, the volume, the battery and \
             the timer."
                .to_owned(),
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            |_, cx| Ok(look_around(cx)),
        ),
        tool(
            "open_app",
            "Opens an installed application by its name in the Start menu. Where there is none \
             of that name the error lists those there are."
                .to_owned(),
            one("name", text("The name, such as Firefox")),
            |given, _| open_app(&read::<Named>(given)?.name),
        ),
        tool(
            "open_page",
            "Opens a web page in the browser of the user. To search the web, open the results \
             of a search engine."
                .to_owned(),
            one(
                "address",
                text("The whole address, beginning with https://"),
            ),
            |given, cx| {
                let address = read::<Address>(given)?.address;
                match address.starts_with("https://") {
                    true => act(&format!("open {address}"), cx),
                    false => Err("only addresses with https:// are opened".to_owned()),
                }
            },
        ),
        tool(
            "set_volume",
            "Sets how loud the computer plays.".to_owned(),
            one(
                "percent",
                json!({ "type": "integer", "description": "From 0 to 100" }),
            ),
            |given, _| set_volume(read::<Percent>(given)?.percent),
        ),
        tool(
            "start_timer",
            "Starts a timer in place of the one that runs; it rings when it is over.".to_owned(),
            one(
                "minutes",
                json!({ "type": "integer", "description": "From 1 to 1440" }),
            ),
            |given, cx| act(&format!("timer {}", read::<Minutes>(given)?.minutes), cx),
        ),
        tool(
            "add_task",
            "Writes a task down for today.".to_owned(),
            one("text", text("The task, in the words of the user")),
            |given, cx| {
                add_task(&read::<Text>(given)?.text, cx);
                Ok("written down".to_owned())
            },
        ),
        tool(
            "do",
            format!("Does one of these: {}.", deeds.join("; ")),
            one("name", json!({ "type": "string", "enum": names })),
            |given, cx| {
                let name = read::<Named>(given)?.name;
                match DEEDS.iter().any(|(known, _)| *known == name) {
                    true => act(&name, cx),
                    false => Err(format!("`{name}` is not among what can be done")),
                }
            },
        ),
    ]
}

/// What the model is told there is.
pub fn specs() -> Vec<ToolSpec> {
    tools().into_iter().map(|tool| tool.spec).collect()
}

/// Does what the model asks for.
pub fn run(call: Call, cx: &mut App) -> Outcome {
    let tool = { tools().into_iter() }.find(|tool| tool.spec.name == call.tool);
    let result = match tool {
        Some(tool) => (tool.run)(&call.given, cx),
        None => Err(format!("there is no tool `{}`", call.tool)),
    };
    Outcome {
        id: call.id,
        result,
    }
}

fn read<T: DeserializeOwned>(given: &Value) -> Result<T, String> {
    T::deserialize(given).map_err(|error| error.to_string())
}

/// Does `order`, an action and what it is given, as `tessera do` would.
fn act(order: &str, cx: &mut App) -> Result<String, String> {
    let (action, arg) = match order.split_once(' ') {
        Some((action, arg)) => (action.to_owned(), Some(arg.to_owned())),
        None => (order.to_owned(), None),
    };
    cx.global::<Actions>().check(&action, arg.as_deref())?;
    // It may ask for a window that is being drawn now.
    cx.defer(move |cx| Actions::run(&action, arg.as_deref(), cx));
    Ok("done".to_owned())
}

fn look_around(cx: &mut App) -> String {
    let mut seen = json!({ "now": Local::now().format("%A, %-d %B %Y, %H:%M").to_string() });
    if let Some(now) = &Player::shared(cx).read(cx).now {
        seen["track"] = json!({ "title": now.title, "artist": now.artist, "playing": now.playing });
    }
    if let Ok(output) = AudioOutput::default_device()
        && let (Ok(volume), Ok(muted)) = (output.volume(), output.is_muted())
    {
        seen["volume"] = json!({ "percent": (volume * 100.).round(), "muted": muted });
    }
    if let Some(battery) = Battery::read() {
        seen["battery"] =
            json!({ "percent": battery.percent, "on_mains_power": battery.plugged_in });
    }
    if let Some((left, _)) = Timer::shared(cx).read(cx).left() {
        seen["timer_left"] = written(left).into();
    }
    seen.to_string()
}

fn open_app(name: &str) -> Result<String, String> {
    let (apps, query) = (Shortcut::start_menu(), name.trim().to_lowercase());
    let found = { apps.iter() }
        .filter_map(|app| Some((rank(&app.name, &query)?, app.name.len(), app)))
        .min_by_key(|&(rank, length, _)| (rank, length));
    match found {
        Some((.., app)) if !query.is_empty() => {
            app.launch();
            Ok(format!("opened {}", app.name))
        }
        _ => {
            let names: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
            Err(format!(
                "no such application; there are: {}",
                names.join(", ")
            ))
        }
    }
}

fn set_volume(percent: u8) -> Result<String, String> {
    let set = |percent: u8| {
        let output = AudioOutput::default_device()?;
        output.set_volume(f32::from(percent) / 100.)?;
        output.set_muted(false)
    };
    let percent = percent.min(100);
    set(percent).map_err(|error: anyhow::Error| format!("{error:#}"))?;
    Ok(format!("the volume is {percent}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn every_deed_is_an_action_and_others_are_declined(cx: &mut TestAppContext) {
        let config = toml::from_str("").unwrap();
        cx.update(|cx| {
            Actions::start(&crate::modules::builtin(&config), cx);
            crate::taskview::TaskView::start(cx);
            for (order, _) in DEEDS {
                let (action, arg) = match order.split_once(' ') {
                    Some((action, arg)) => (action, Some(arg)),
                    None => (*order, None),
                };
                let fits = cx.global::<Actions>().check(action, arg);
                assert_eq!(fits, Ok(()), "{order}");
            }
            let call = |tool: &str, given| Call {
                id: "1".to_owned(),
                tool: tool.to_owned(),
                given,
            };
            for declined in [
                call("do", json!({ "name": "trash empty" })),
                call("open_page", json!({ "address": "file:///C:/Windows" })),
                call("set_volume", json!({ "percent": "loud" })),
                call("format_disk", json!({})),
            ] {
                assert!(run(declined, cx).result.is_err());
            }
        });
    }
}

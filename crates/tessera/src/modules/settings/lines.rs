// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What leads from one page of the settings to another: the lines of the
//! topics, the picture of the desktop, and the way back.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::desk_picture::with_cards;
use super::map::Route;
use super::page::{TITLE_SIZE, ground, note};
use super::pictures::{layout_picture, taken};
use super::summary::OWN;
use super::{Control, ICON_BACK, ICON_FORWARD, Settings, gallery};
use crate::config::Config;
use crate::i18n::Language;
use crate::motion::Interaction;
use crate::theme::{BUILTIN_THEME, Theme};
use crate::ui::focus::KeyboardStop;
use crate::ui::{icon, layer_share, one_line, state_layer};

const ROW_HEIGHT: Pixels = px(48.);
/// The field behind the icon of a line.
const ROW_MARK: Pixels = px(30.);
/// How far the arrow of a line moves as the pointer comes on it.
const ARROW_TRAVEL: f32 = 3.;
const HERO_PICTURE: Pixels = px(228.);

impl Settings {
    /// A line that opens the page `route`, with `remark` at its end.
    pub(super) fn topic_row(
        &mut self,
        route: Route,
        remark: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let colors = theme.colors;
        let control = Control::Open(route);
        let state = { self.interactions.entry(control.clone()) }
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        let glyph = { route.topic() }.map_or(route.section.part().glyph, |topic| topic.glyph);
        let mark = div()
            .flex_none()
            .size(ROW_MARK)
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.in_card_radius().min(ROW_MARK / 2.))
            .bg(colors.secondary_container)
            .text_color(colors.primary)
            .child(icon(&theme, glyph));
        let remark = remark.map(|remark| {
            div()
                .flex_none()
                .max_w(gpui::relative(0.5))
                .text_color(colors.on_surface_variant)
                .child(one_line(remark))
        });
        let arrow = div()
            .flex_none()
            .relative()
            .left(px(ARROW_TRAVEL * state.hover))
            .text_color(colors.on_surface_variant)
            .child(icon(&theme, ICON_FORWARD).text_size(theme.typography.label_size));
        let name = Language::of(cx).say(route.title());
        let row = div()
            .id(SharedString::from(format!("{control:?}")))
            .h(ROW_HEIGHT)
            .px(theme.spacing.small)
            .flex()
            .items_center()
            .gap(theme.spacing.small + theme.spacing.tiny)
            .rounded(theme.in_card_radius())
            .bg(colors.on_surface.opacity(layer_share(state).clamp(0., 1.)))
            .child(mark)
            .child(div().flex_1().min_w_0().child(one_line(name)))
            .children(remark)
            .child(arrow)
            .keyboard_stop(&self.stops.of(control.clone(), cx), window, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.act(&Control::Open(route), cx)));
        Interaction::track(row, cx, move |this: &mut Self| {
            this.interactions.get_mut(&Control::Open(route))
        })
        .into_any_element()
    }

    /// The desktop as it is now, which opens the ready-made ones.
    pub(super) fn desktop_now(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let control = Control::Now;
        let state = { self.interactions.entry(control.clone()) }
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        let picture = layout_picture(&theme, &config.surfaces);
        let picture = with_cards(picture, &theme, &config.cards, taken(&config.surfaces));
        let picture = div()
            .flex_none()
            .w(HERO_PICTURE)
            .child(gallery::framed(&theme, picture, true, state));
        let name = self.scene_in_use(config).unwrap_or(OWN);
        let look = config.theme.as_deref().unwrap_or(BUILTIN_THEME);
        let look = self.themes.title(look, language);
        let about = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_center()
            .gap(theme.spacing.tiny)
            .child(note(&theme, language.say("Your desktop now")))
            .child(
                div()
                    .text_size(TITLE_SIZE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(one_line(language.say(name))),
            )
            .child(note(&theme, format!("{}: {look}", language.say("Theme"))));
        let card = ground(&theme)
            .id("now")
            .flex_row()
            .gap(theme.spacing.medium)
            .bg(state_layer(
                &theme,
                theme.colors.surface_container_high,
                state,
            ))
            .child(picture)
            .child(about)
            .keyboard_stop(&self.stops.of(control.clone(), cx), window, cx)
            .on_click(cx.listener(|this, _, _, cx| this.act(&Control::Now, cx)));
        Interaction::track(card, cx, |this: &mut Self| {
            this.interactions.get_mut(&Control::Now)
        })
        .into_any_element()
    }

    /// The button that leads back to the part a topic belongs to.
    pub(super) fn way_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let state = { self.interactions.entry(Control::Back) }
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        let share = layer_share(state);
        let part = Language::of(cx).say(self.route.section.part().title);
        let back = div()
            .id("back")
            .h(px(32.))
            .pl(theme.spacing.small)
            .pr(theme.spacing.medium)
            .flex()
            .flex_none()
            .items_center()
            .gap(theme.spacing.small)
            .rounded(theme.control_radius())
            .bg(theme.colors.on_surface.opacity(share.clamp(0., 1.)))
            .text_color(theme.colors.on_surface_variant)
            .child(
                div()
                    .relative()
                    .left(px(-ARROW_TRAVEL * state.hover))
                    .child(icon(&theme, ICON_BACK)),
            )
            .child(div().text_size(TITLE_SIZE).child(part))
            .keyboard_stop(&self.stops.of(Control::Back, cx), window, cx)
            .on_click(cx.listener(|this, _, _, cx| this.act(&Control::Back, cx)));
        Interaction::track(back, cx, |this: &mut Self| {
            this.interactions.get_mut(&Control::Back)
        })
        .into_any_element()
    }
}

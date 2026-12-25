//! The Recording card's Test shot: how the wall comes out in a film before there is one, in a
//! picture and a sentence, and the one button that sets the camera when it comes out white. The
//! same button stands beside the recording's mark while a film is burnt out.

use super::super::super::record::{Phase, Trouble, View};
use super::super::super::Editor;
use super::super::PanelState;
use eframe::egui::{self, RichText};
use lumap_sources::recorder::exposure::{Exposure, Verdict};

/// What the card asks of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilmAsk {
    /// Look at the wall through the camera, as a film would show it.
    Shot,
    /// Find what the camera must be set to, and hold it whenever it films.
    Set,
    /// Set nothing any more.
    Leave,
    /// Open the settings window of the camera's own driver.
    Window,
    /// Turn Master down.
    Dim,
}

/// What a Test shot saw.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShotSeen {
    /// How the lit wall came out; `None` when nothing was lit.
    pub exposure: Option<Exposure>,
    /// The picture is stuck, or not of the wall.
    pub trouble: Option<Trouble>,
    /// No picture came at all.
    pub nothing: bool,
    /// The picture, cut as a film would be.
    pub picture: Option<egui::ColorImage>,
}

impl ShotSeen {
    /// What a film would be like, in a sentence or two.
    pub fn says(&self) -> String {
        if self.nothing {
            return "The camera sent no picture. Check that it is on and allowed in Rig, then \
                    press Test shot again."
                .into();
        }
        if let Some(trouble) = self.trouble {
            return format!("{}.", trouble.before());
        }
        let Some(seen) = self.exposure else {
            return "Nothing lit is in the camera's picture. Put the brightest part of the show on \
                    the wall, then press Test shot again."
                .into();
        };
        match seen.verdict() {
            Verdict::Good => format!(
                "The wall keeps its colours: {} of what is lit is pure white.",
                seen.percent()
            ),
            Verdict::Burnt => format!(
                "Burnt out: {} of what is lit is pure white, so the film shows white blobs there.",
                seen.percent()
            ),
            Verdict::Dim => "The wall is dim in the camera's picture, and so is a film.".into(),
        }
    }

    /// Whether a film would be good as it is.
    pub fn good(&self) -> bool {
        !self.nothing
            && self.trouble.is_none()
            && self.exposure.is_some_and(|e| e.verdict() == Verdict::Good)
    }

    /// Whether setting the camera can help.
    fn light_is_wrong(&self) -> bool {
        !self.nothing
            && self.trouble.is_none()
            && self.exposure.is_some_and(|e| e.verdict() != Verdict::Good)
    }
}

/// What the card knows of the film's camera, and what it asks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FilmCard {
    /// Something was pressed.
    pub ask: Option<FilmAsk>,
    /// Why no Test shot can be made now.
    pub blocked: Option<&'static str>,
    /// What is being done, while something is.
    pub busy: Option<&'static str>,
    /// Why the camera could not be set.
    pub unset: Option<&'static str>,
    /// The camera is set by lumap whenever it films.
    pub held: bool,
    /// The bigger picture films are made from.
    pub size: Option<(u32, u32)>,
    /// The camera's own settings window can be opened.
    pub window: bool,
    /// What the last Test shot saw, and which one it was.
    seen: Option<(u64, ShotSeen)>,
    shots: u64,
}

impl FilmCard {
    /// Shows what a Test shot saw.
    pub fn show(&mut self, seen: ShotSeen) {
        self.shots += 1;
        self.seen = Some((self.shots, seen));
    }

    /// Takes away what the last one saw.
    pub fn clear(&mut self) {
        self.seen = None;
        self.unset = None;
    }

    /// What the last Test shot saw.
    pub fn seen(&self) -> Option<&ShotSeen> {
        self.seen.as_ref().map(|(_, seen)| seen)
    }
}

/// What helps with a phone, which no computer can set.
const PHONE: &str = "On a phone: press and hold on the wall in the camera app until its light \
                     locks, then slide your finger down until the colours come back.";

fn set_button(ui: &mut egui::Ui, state: &mut PanelState) {
    let film = &mut state.record_card.film;
    let button = ui
        .add_enabled(
            film.busy.is_none(),
            egui::Button::new("Set the camera for the film"),
        )
        .on_hover_text(
            "Takes in less light, a step at a time, until the wall keeps its colours. The camera \
             gets its own settings back whenever it does not film.",
        )
        .on_disabled_hover_text("The camera is being set. That takes a few seconds.");
    if button.clicked() {
        film.ask = Some(FilmAsk::Set);
    }
}

/// The button that sets the camera, while the film being made is burnt out. A camera that could
/// not be set says so instead.
pub fn fix(ui: &mut egui::Ui, state: &mut PanelState, view: &View) {
    if view.phase != Phase::Recording {
        return;
    }
    if let Some(why) = state.record_card.film.unset {
        ui.label(RichText::new("The camera cannot be set").weak().small())
            .on_hover_text(format!("{why} {PHONE}"));
    } else if view.trouble == Some(Trouble::Burnt) || state.record_card.film.busy.is_some() {
        set_button(ui, state);
    }
}

/// The Test shot, on the Recording card while nothing records.
pub fn section(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState, blocked: bool) {
    let film = &mut state.record_card.film;
    ui.horizontal_wrapped(|ui| {
        let why = film
            .blocked
            .unwrap_or("There is no camera to look through.");
        let ready = film.blocked.is_none() && !blocked && film.busy.is_none();
        let button = ui
            .add_enabled(ready, egui::Button::new("Test shot"))
            .on_hover_text(
                "Looks at the wall as a film would show it and says whether its colours come out. \
                 Put the brightest part of the show on the wall first.",
            )
            .on_disabled_hover_text(film.busy.unwrap_or(why));
        if button.clicked() {
            film.ask = Some(FilmAsk::Shot);
        }
        if let Some(busy) = film.busy {
            ui.spinner();
            ui.label(RichText::new(busy).weak().small());
        }
    });
    if let Some((number, seen)) = &film.seen {
        picture(ui, *number, seen);
        let words = RichText::new(seen.says()).small();
        ui.label(if seen.good() {
            words
        } else {
            words.color(crate::theme::WARNING)
        });
    }
    if let Some((w, h)) = film.size {
        let line = format!("Films are made from the camera's bigger picture, {w} by {h}.");
        ui.label(RichText::new(line).weak().small());
    }
    let wrong = film.seen().is_some_and(ShotSeen::light_is_wrong);
    let burnt = wrong
        && film
            .seen()
            .and_then(|s| s.exposure)
            .is_some_and(|e| e.verdict() == Verdict::Burnt);
    let (unset, held) = (film.unset, film.held);
    if let Some(why) = unset {
        ui.label(RichText::new(why).color(crate::theme::WARNING).small());
    } else if wrong {
        // Also when it is held already: at values that suited another day.
        set_button(ui, state);
    }
    if burnt && (unset.is_some() || held) {
        others(ui, editor, state);
    }
    if held {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("lumap sets the camera whenever it films.")
                    .weak()
                    .small(),
            );
            if ui
                .small_button("Leave the camera as it is")
                .on_hover_text("lumap sets nothing on it any more while it films")
                .clicked()
            {
                state.record_card.film.ask = Some(FilmAsk::Leave);
            }
        });
    }
}

/// What else helps when lumap cannot make the camera take in less light.
fn others(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState) {
    let film = &mut state.record_card.film;
    ui.label(RichText::new(PHONE).weak().small());
    ui.horizontal_wrapped(|ui| {
        if film.window
            && ui
                .button("Open the camera's settings")
                .on_hover_text("The window of the camera's own driver: turn exposure and gain down")
                .clicked()
        {
            film.ask = Some(FilmAsk::Window);
        }
        if editor.project.master > 0.8
            && ui
                .button("Turn Master down to 80 %")
                .on_hover_text("Less light on the wall for everybody, not only for the film")
                .clicked()
        {
            film.ask = Some(FilmAsk::Dim);
        }
    });
}

/// The picture a Test shot was made of, uploaded once.
fn picture(ui: &mut egui::Ui, number: u64, seen: &ShotSeen) {
    let Some(image) = &seen.picture else {
        return;
    };
    let id = egui::Id::unique("lumap-test-shot");
    let kept = ui
        .ctx()
        .data(|d| d.get_temp::<(u64, egui::TextureHandle)>(id))
        .filter(|(of, _)| *of == number);
    let tex = if let Some((_, tex)) = kept {
        tex
    } else {
        let tex = ui
            .ctx()
            .load_texture("test-shot", image.clone(), egui::TextureOptions::LINEAR);
        ui.ctx()
            .data_mut(|d| d.insert_temp(id, (number, tex.clone())));
        tex
    };
    let size = tex.size_vec2();
    let w = ui.available_width().min(280.0);
    ui.add(
        egui::Image::new((tex.id(), egui::vec2(w, w * size.y / size.x.max(1.0))))
            .alt_text("What the film would show"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_shot_says_what_a_film_would_be_like() {
        let seen = |white, top| ShotSeen {
            exposure: Some(Exposure { white, top }),
            ..ShotSeen::default()
        };
        let burnt = seen(0.31, 255);
        assert!(burnt.says().starts_with("Burnt out: 31 % of what is lit"));
        assert!(!burnt.good() && burnt.light_is_wrong());
        let good = seen(0.02, 240);
        assert!(good.says().contains("keeps its colours: 2 %"));
        assert!(good.good() && !good.light_is_wrong());
        assert!(seen(0.0, 60).says().contains("dim"));
        assert!(ShotSeen::default().says().contains("Nothing lit"));
        // Of the wrong place, how bright it is says nothing.
        let elsewhere = ShotSeen {
            trouble: Some(Trouble::NotWall),
            ..seen(0.31, 255)
        };
        assert!(elsewhere.says().contains("does not see the wall"));
        assert!(!elsewhere.light_is_wrong());
    }
}

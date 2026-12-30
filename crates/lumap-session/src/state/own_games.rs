//! The games somebody made ([`OwnGame`]), kept with the show: made from a starting point,
//! changed while the wall plays them, and started by their name like the built-in ones.

use super::Editor;
use lumap_core::arcade::{GameKind, OwnGame};

impl Editor {
    /// Adds a game like `rules` to the show, under a name no other has, and returns its place
    /// in the list; nothing during a show.
    pub fn add_own_game(&mut self, mut rules: OwnGame) -> Option<usize> {
        let taken = |name: &str| self.project.game.own.iter().any(|g| g.name == name);
        let first = rules.name.clone();
        let mut n = 2;
        while taken(&rules.name) {
            rules.name = format!("{first} {n}");
            n += 1;
        }
        let place = self.project.game.own.len();
        self.game_settings(|g| g.own.push(rules)).then_some(place)
    }

    /// Takes the game at `place` out of the show, and off the wall when it plays.
    pub fn remove_own_game(&mut self, place: usize) {
        if place >= self.project.game.own.len() {
            return;
        }
        let playing = self.game.own_running;
        let removed = self.game_settings(|g| {
            g.own.remove(place);
        });
        if !removed {
            return;
        }
        match playing {
            Some(p) if p == place => self.stop_builtin_game(),
            Some(p) if p > place => self.game.own_running = Some(p - 1),
            _ => {}
        }
    }

    /// Changes the rules of the game at `place`. When it plays, the wall begins again with the
    /// new ones, unless nobody could win those.
    pub fn change_own_game(&mut self, place: usize, f: impl FnOnce(&mut OwnGame)) -> bool {
        let changed = self.game_settings(|g| {
            if let Some(own) = g.own.get_mut(place) {
                f(own);
            }
        });
        let playing = self.builtin_game_kind() == Some(GameKind::OwnGame)
            && self.game.own_running == Some(place);
        if changed && playing {
            self.start_own_game(place);
        }
        changed
    }

    /// Plays the game at `place` on the wall. False, with the reason in the status line, when
    /// there is none or nobody could win it.
    pub fn start_own_game(&mut self, place: usize) -> bool {
        self.play_own_game(place, false)
    }

    /// [`Self::start_own_game`] with the question who plays on the wall before it.
    pub fn open_own_game(&mut self, place: usize) -> bool {
        self.play_own_game(place, true)
    }

    fn play_own_game(&mut self, place: usize, asks: bool) -> bool {
        let Some(rules) = self.project.game.own.get(place).cloned() else {
            return false;
        };
        if let Some(why) = rules.problem() {
            self.status = format!("{}: {why}", rules.name);
            return false;
        }
        self.start_game_with(GameKind::OwnGame, Some(&rules), asks);
        self.game.own_running = Some(place);
        if !asks {
            self.status = format!("{} live on stage: {}", rules.name, rules.sentence());
        }
        true
    }

    /// Plays the game somebody called `name`, any case.
    pub(super) fn start_own_game_named(&mut self, name: &str) -> bool {
        self.own_game_named(name)
            .is_some_and(|place| self.start_own_game(place))
    }

    /// Where among the show's own games the one called `name` is, any case.
    pub(super) fn own_game_named(&self, name: &str) -> Option<usize> {
        let name = name.trim().to_lowercase();
        let own = &self.project.game.own;
        own.iter().position(|g| g.name.to_lowercase() == name)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::arcade::{Cost, Ends, Goal};
    use lumap_core::project::demo_project;

    #[test]
    fn a_game_is_made_played_by_name_and_changed_while_it_plays() {
        let mut e = Editor::new(demo_project(), None);
        let [whack, ..] = OwnGame::starting_points();
        assert_eq!(e.add_own_game(whack.clone()), Some(0));
        assert_eq!(e.add_own_game(whack), Some(1));
        assert_eq!(e.project.game.own[1].name, "Whack 2");

        assert!(e.start_room_game_named("whack 2"), "{}", e.status);
        assert_eq!(e.builtin_game_kind(), Some(GameKind::OwnGame));
        assert!(e.status.starts_with("Whack 2 live"), "{}", e.status);

        assert!(e.change_own_game(1, |g| g.goal = Goal::StayOff));
        assert!(e.status.contains("stay off"), "{}", e.status);
        assert!(e.change_own_game(0, |g| g.goal = Goal::Hold));
        assert!(!e.status.contains("stay on"), "that one does not play");

        // Rules nobody can win are not started, and the old ones go on.
        assert!(e.change_own_game(1, |g| (g.ends, g.cost) = (Ends::LastStanding, Cost::Point)));
        assert!(e.status.contains("go out"), "{}", e.status);
        assert!(e.builtin_game_active());

        e.remove_own_game(0);
        assert!(e.builtin_game_active());
        assert_eq!(e.game.own_running, Some(0));
        e.remove_own_game(0);
        assert!(!e.builtin_game_active() && e.project.game.own.is_empty());
        assert!(!e.start_own_game(0));
        e.undo();
        assert_eq!(e.project.game.own.len(), 1);
    }
}

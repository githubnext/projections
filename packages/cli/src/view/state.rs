//! The view state the agent viewer's server owns: what every open page shows.
//! Pages render it and report the person's interactions back; the newest
//! report from a page that shows the current generation wins, so several
//! pages mirror one another.

use serde_json::{Value, json};

/// The choices `open_projection` names, besides two revisions.
pub const CHOICES: [&str; 5] = ["branch", "uncommitted", "last-commit", "now", "release"];

/// Who chose the projection a viewer shows: the agent (`open_projection`), or the person, from the page's title menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chooser {
    #[default]
    Agent,
    Person,
}

impl Chooser {
    pub fn name(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Person => "person",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewState {
    /// Bumped on every change, so pages long-poll for the next one.
    pub generation: u64,
    pub projection: Option<String>,
    pub title: Option<String>,
    /// The choice it shows (`branch`, `uncommitted`, …), or none for two named revisions.
    pub choice: Option<String>,
    pub before: Option<String>,
    pub after: Option<String>,
    /// What is compared, in a few words: the choice's name ("Branch changes").
    pub compared: String,
    /// What is shown, described once for every surface ([`crate::history::describe`]): the choice, both sides named,
    /// the commits between them and the definition applied. The page's header renders it.
    pub description: Value,
    pub mode: Option<String>,
    /// The selected entity, relationship or change, by ID.
    pub selection: Option<String>,
    /// A scenario from the projection's `scenarios.json`, shown instead of the pair.
    pub scenario: Option<String>,
    /// Bumped by `refresh`: pages extract the pair again.
    pub refresh: u64,
    /// The revision whose definition extracts every side (`view --definition-revision`); the working tree's when none.
    pub definition_revision: Option<String>,
    /// Who chose the projection shown.
    pub chosen_by: Chooser,
    /// The page whose report made this generation, so that page knows the generation is its own report's echo.
    pub reported_by: Option<String>,
    /// The saved document it shows instead of the repository's revisions: the key its page reads it under
    /// (`TOKEN/documents/KEY/`), new each time it is opened.
    pub document: Option<String>,
}

/// What `open_projection` asks the viewer to show, resolved to revisions and words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub projection: String,
    pub title: String,
    pub choice: Option<String>,
    pub before: Option<String>,
    pub after: String,
    pub compared: String,
    pub description: Value,
    pub mode: Option<String>,
    pub selection: Option<String>,
    pub scenario: Option<String>,
    pub chosen_by: Chooser,
}

impl ViewState {
    pub fn json(&self) -> Value {
        json!({
            "generation": self.generation,
            "projection": self.projection,
            "title": self.title,
            "choice": self.choice,
            "before": self.before,
            "after": self.after,
            "compared": self.compared,
            "description": self.description,
            "mode": self.mode,
            "selection": self.selection,
            "scenario": self.scenario,
            "refresh": self.refresh,
            "definitionRevision": self.definition_revision,
            "chosenBy": self.projection.as_ref().map(|_| self.chosen_by.name()),
            "reportedBy": self.reported_by,
            "document": self.document,
        })
    }

    /// Shows what `open_projection` asked for. A mode or selection it leaves out
    /// stays as it is when the projection stays the same.
    pub fn show(&mut self, shown: Shown) {
        let same = self.projection.as_deref() == Some(shown.projection.as_str());
        self.generation += 1;
        self.reported_by = None;
        self.projection = Some(shown.projection);
        self.title = Some(shown.title);
        self.choice = shown.choice;
        self.before = shown.before;
        self.after = Some(shown.after);
        self.compared = shown.compared;
        self.description = shown.description;
        self.scenario = shown.scenario;
        self.chosen_by = shown.chosen_by;
        let (mode, selection) = (self.mode.take(), self.selection.take());
        self.mode = shown.mode.or(if same { mode } else { None });
        self.selection = shown.selection.or(if same { selection } else { None });
        self.document = None;
    }

    /// Shows a saved document, opened under `key`, as `open_projection` asked; like [`ViewState::show`] otherwise.
    pub fn show_document(&mut self, shown: Shown, key: String) {
        self.show(shown);
        self.document = Some(key);
    }

    /// Extracts the shown pair again.
    pub fn refresh(&mut self) {
        self.generation += 1;
        self.reported_by = None;
        self.refresh += 1;
    }

    /// Whether this view still shows what `other` showed: the same projection, revisions, definition, scenario and
    /// document. A description asked for one of them describes only it; a page's selection or mode doesn't change it.
    pub fn shows_the_same(&self, other: &ViewState) -> bool {
        (&self.projection, &self.choice, &self.before, &self.after) == (&other.projection, &other.choice, &other.before, &other.after)
            && (&self.definition_revision, &self.scenario, &self.document) == (&other.definition_revision, &other.scenario, &other.document)
    }

    /// A page's report of the person's selection and mode. Applied only when the
    /// page shows the current generation, so a page that hasn't caught up with
    /// the agent's last change never undoes it. The generation it makes names
    /// the page (`reportedBy`). Returns whether it changed.
    pub fn report(&mut self, page: &str, generation: u64, selection: Option<&str>, mode: Option<&str>) -> bool {
        if generation != self.generation || self.projection.is_none() {
            return false;
        }
        let selection = selection.map(str::to_owned);
        let mode = mode.filter(|mode| super::modes::known(mode)).map(str::to_owned);
        let changed_mode = mode.is_some() && mode != self.mode;
        if selection == self.selection && !changed_mode {
            return false;
        }
        self.selection = selection;
        if changed_mode {
            self.mode = mode;
        }
        self.generation += 1;
        self.reported_by = Some(page.to_owned());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORKING_TREE: &str = "working-tree";

    fn shown(projection: &str) -> Shown {
        Shown {
            projection: projection.to_owned(),
            title: projection.to_owned(),
            after: WORKING_TREE.to_owned(),
            compared: "Current state".to_owned(),
            ..Shown::default()
        }
    }

    #[test]
    fn showing_keeps_mode_and_selection_only_for_the_same_projection() {
        let mut state = ViewState::default();
        state.show(Shown {
            mode: Some("animated".to_owned()),
            selection: Some("a".to_owned()),
            ..shown("map")
        });
        assert_eq!(state.generation, 1);
        state.show(shown("map"));
        assert_eq!(state.mode.as_deref(), Some("animated"));
        assert_eq!(state.selection.as_deref(), Some("a"));
        state.show(shown("other"));
        assert_eq!((state.mode.as_deref(), state.selection.as_deref()), (None, None));
        assert_eq!(state.generation, 3);
        assert_eq!(state.json()["chosenBy"], "agent");
        state.show(Shown {
            chosen_by: Chooser::Person,
            ..shown("map")
        });
        assert_eq!(state.json()["chosenBy"], "person");
        assert!(ViewState::default().json()["chosenBy"].is_null(), "nothing is shown");
    }

    #[test]
    fn reports_apply_only_at_the_current_generation() {
        let mut state = ViewState::default();
        assert!(!state.report("p", 0, Some("a"), None), "nothing is shown yet");
        state.show(shown("map"));
        assert!(!state.report("p", 0, Some("a"), None), "a page behind the agent");
        assert!(state.report("p", 1, Some("a"), Some("swipe")));
        assert_eq!(state.selection.as_deref(), Some("a"));
        assert_eq!(state.mode.as_deref(), Some("swipe"));
        assert_eq!(state.generation, 2);
        assert!(!state.report("q", 2, Some("a"), Some("swipe")), "unchanged");
        assert!(!state.report("q", 2, Some("a"), Some("sideways")), "not a mode");
        assert!(state.report("q", 2, None, None), "cleared");
        assert_eq!(state.selection, None);
        assert_eq!(state.mode.as_deref(), Some("swipe"));
    }

    #[test]
    fn a_generation_a_report_made_names_its_page_until_the_next_change() {
        let mut state = ViewState::default();
        state.show(shown("map"));
        assert!(state.json()["reportedBy"].is_null(), "the agent's change");
        assert!(state.report("p", 1, Some("a"), None));
        assert_eq!(state.json()["reportedBy"], "p");
        assert!(
            !state.report("q", 1, Some("b"), None),
            "another page's report of the generation before"
        );
        assert_eq!(state.json()["reportedBy"], "p");
        state.refresh();
        assert!(state.json()["reportedBy"].is_null());
    }

    #[test]
    fn refreshing_bumps_the_generation() {
        let mut state = ViewState::default();
        state.refresh();
        assert_eq!((state.generation, state.refresh), (1, 1));
    }

    #[test]
    fn a_view_shows_the_same_only_with_the_same_projection_revisions_and_definition() {
        let mut asked = ViewState::default();
        asked.show(Shown {
            before: Some("main".to_owned()),
            ..shown("map")
        });
        let mut now = asked.clone();
        assert!(now.report("page", now.generation, Some("a"), Some("animated")));
        assert!(now.shows_the_same(&asked), "a page's selection and mode describe the same view");
        for other in [
            ViewState {
                projection: Some("tree".to_owned()),
                ..asked.clone()
            },
            ViewState {
                scenario: Some("empty".to_owned()),
                ..asked.clone()
            },
            ViewState {
                definition_revision: Some("HEAD".to_owned()),
                ..asked.clone()
            },
            ViewState {
                choice: Some("branch".to_owned()),
                ..asked.clone()
            },
        ] {
            assert!(!other.shows_the_same(&asked), "{other:?}");
        }
    }
}

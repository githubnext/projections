//! The typed model a Containerfile is read into: plain data (records and lists, no handles or callbacks), so a stage, a
//! test or a script reads it without the parser.

/// One Containerfile (or Dockerfile), read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Containerfile {
    /// Its path, relative to the project.
    pub path: String,
    /// The `ARG`s before the first `FROM`, which `FROM` lines may use.
    pub global_args: Vec<Variable>,
    /// Its build stages, in order.
    pub stages: Vec<BuildStage>,
    /// What the reader couldn't read, each naming its line: a `RUN` the shell parser rejects, say.
    pub skipped: Vec<String>,
}

/// One build stage: a `FROM` and the instructions up to the next one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildStage {
    /// Its position among the file's stages, from 0.
    pub index: usize,
    /// Its name (`FROM … AS name`), as written.
    pub name: Option<String>,
    /// How it is named in IDs, set by the reader ([`BuildStage::key`]).
    pub key: String,
    /// The image it starts from.
    pub from: FromInstruction,
    /// Its instructions after `FROM`, in order.
    pub instructions: Vec<Instruction>,
}

impl BuildStage {
    /// How the stage is named in IDs: its name in lower case, as the builder matches stage names; else, for a stage
    /// without one, its role (`final`, `for-final`) or the last part of its image's name (`alpine`), as [`set_keys`]
    /// sets them, so neither a stage added above it nor a new base image renames it. One the reader didn't set is its
    /// index.
    pub fn key(&self) -> String {
        if self.key.is_empty() {
            self.index.to_string()
        } else {
            self.key.clone()
        }
    }

    /// Whether `reference`, a `FROM` or `COPY --from`, names this stage: by its name, whatever its case.
    pub fn is_named(&self, reference: &str) -> bool {
        self.name.as_deref().is_some_and(|name| name.eq_ignore_ascii_case(reference))
    }
}

/// Sets each stage's [`BuildStage::key`], by what the stage is rather than where it is or what it starts from, so that
/// neither a stage added above it nor a new base image renames it:
///
/// - a named stage: its name in lower case;
/// - else the file's last stage: `final`;
/// - else a stage one later stage copies from (`COPY --from=0`) whose own key is by name or role: `for-` and that
///   stage's key (`for-final`);
/// - else (several stages copy from it, say): the last part of its image's name (`alpine`).
///
/// Each is made unique among the file's stages with `-2`, `-3`…: the keys by role from the last stage up, then the
/// keys by image from the first stage down.
pub(crate) fn set_keys(stages: &mut [BuildStage]) {
    let mut taken: Vec<String> = stages
        .iter()
        .filter_map(|stage| stage.name.as_deref().map(str::to_ascii_lowercase))
        .collect();
    let unique = |base: String, taken: &mut Vec<String>| {
        let key = (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
            .find(|key| !taken.contains(key))
            .unwrap_or_default();
        taken.push(key.clone());
        key
    };
    for stage in stages.iter_mut() {
        if let Some(name) = &stage.name {
            stage.key = name.to_ascii_lowercase();
        }
    }
    // By role, from the last stage up: a stage only copies from earlier ones, so its own key is set first.
    for index in (0..stages.len()).rev() {
        if stages[index].name.is_some() {
            continue;
        }
        let role = if index + 1 == stages.len() {
            Some("final".to_owned())
        } else {
            match consumers(stages, index).as_slice() {
                [only] if !stages[*only].key.is_empty() => Some(format!("for-{}", stages[*only].key)),
                _ => None,
            }
        };
        if let Some(role) = role {
            stages[index].key = unique(role, &mut taken);
        }
    }
    // By image, from the first stage down.
    for stage in stages.iter_mut().filter(|stage| stage.key.is_empty()) {
        let last = stage.from.image.name.rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
        let base: String = last
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let base = match base.trim_matches('-') {
            "" => "stage".to_owned(),
            trimmed => trimmed.to_owned(),
        };
        stage.key = unique(base, &mut taken);
    }
}

/// The later stages that copy from the unnamed stage `index` (`COPY --from=0`, `ADD --from=0`), each once.
fn consumers(stages: &[BuildStage], index: usize) -> Vec<usize> {
    let reference = index.to_string();
    stages[index + 1..]
        .iter()
        .filter(|stage| {
            stage
                .instructions
                .iter()
                .any(|instruction| instruction.flag("from") == Some(reference.as_str()))
        })
        .map(|stage| stage.index)
        .collect()
}

/// A stage's `FROM`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FromInstruction {
    /// The image reference as written, before expanding variables.
    pub written: String,
    /// The reference with the variables the file declares defaults for expanded.
    pub image: ImageReference,
    /// `--platform`, as written.
    pub platform: Option<String>,
    /// Its 1-based line.
    pub line: usize,
}

/// An image reference split into its parts: `registry/repository:tag@sha256:digest`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImageReference {
    /// The repository with its registry, if it names one (`ghcr.io/acme/base`, `node`).
    pub name: String,
    /// The tag, if it has one.
    pub tag: Option<String>,
    /// The digest (`sha256:…`), if it has one.
    pub digest: Option<String>,
    /// Variables left unexpanded, because the file declares no default for them (`${BASE}`), as written.
    pub unresolved: Vec<String>,
}

impl ImageReference {
    /// The reference read from `text`, which variables were already expanded in, with what stayed `unresolved`.
    pub fn parse(text: &str, unresolved: Vec<String>) -> Self {
        let (rest, digest) = match text.split_once('@') {
            Some((rest, digest)) => (rest, Some(digest.to_owned())),
            None => (text, None),
        };
        // A tag follows the last colon after the last slash: `registry:5000/name` has none.
        let slash = rest.rfind('/').map_or(0, |at| at + 1);
        let (name, tag) = match rest[slash..].rfind(':') {
            Some(at) => (rest[..slash + at].to_owned(), Some(rest[slash + at + 1..].to_owned())),
            None => (rest.to_owned(), None),
        };
        ImageReference {
            name,
            tag,
            digest,
            unresolved,
        }
    }

    /// The registry it names, if its first part is a host (it has a dot or a port, or is `localhost`).
    pub fn registry(&self) -> Option<&str> {
        let (first, rest) = self.name.split_once('/')?;
        let host = first.contains('.') || first.contains(':') || first == "localhost";
        (host && !rest.is_empty()).then_some(first)
    }

    /// Whether a variable the file declares no default for decides its registry: one in its first part (`${REG}/base`,
    /// `${BASE}`), which could name any registry.
    pub fn registry_unresolved(&self) -> bool {
        self.name.split('/').next().is_some_and(|first| first.contains('$'))
    }

    /// The registry and repository it names, as the builder resolves them: Docker Hub (`docker.io`) when it names no
    /// registry or names Hub as `docker.io` or `index.docker.io`, and `library/` before a Hub repository of one part, so
    /// `node`, `docker.io/node`, `index.docker.io/node` and `docker.io/library/node` are all `docker.io/library/node`.
    /// Any other registry's repository is kept as written, one part or more.
    pub fn canonical(&self) -> (String, String) {
        let (registry, repository) = match self.registry() {
            Some(registry) => (registry, &self.name[registry.len() + 1..]),
            None => ("docker.io", self.name.as_str()),
        };
        let hub = ["docker.io", "index.docker.io"]
            .iter()
            .any(|hub| registry.eq_ignore_ascii_case(hub));
        match (hub, repository.contains('/')) {
            (true, true) => ("docker.io".to_owned(), repository.to_owned()),
            (true, false) => ("docker.io".to_owned(), format!("library/{repository}")),
            (false, _) => (registry.to_owned(), repository.to_owned()),
        }
    }
}

/// A variable an `ARG` or `ENV` declares, with its default as written, if it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Variable {
    pub name: String,
    pub value: Option<String>,
}

/// One instruction after a stage's `FROM`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Instruction {
    /// Its keyword, upper case (`RUN`, `ADD`, `COPY`, `ARG`, `ENV`, …).
    pub keyword: String,
    /// Its 1-based line.
    pub line: usize,
    /// Its flags (`--checksum=sha256:…`, `--from=build`), as name and value.
    pub flags: Vec<Flag>,
    /// Its arguments after the flags: the words of its exec form or of its text, or its sources and destination.
    pub arguments: Vec<String>,
    /// The variables an `ARG` or `ENV` declares.
    pub variables: Vec<Variable>,
    /// A `RUN`'s commands, as the shell would run them, with the variables the file declares defaults for expanded.
    pub run: Vec<ShellPipeline>,
    /// Its text as written, after the keyword, with line continuations joined.
    pub text: String,
}

impl Instruction {
    /// The value of its flag `name` (without dashes), if it has one.
    pub fn flag(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .find(|flag| flag.name == name)
            .and_then(|flag| flag.value.as_deref())
    }
}

/// A flag of an instruction (`--checksum=sha256:…`): its name without dashes, and its value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Flag {
    pub name: String,
    pub value: Option<String>,
}

/// Commands joined by `|`, one item of a `RUN`'s `&&`, `||` or `;` list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellPipeline {
    pub commands: Vec<ShellCommand>,
    /// Which subshell (`( … )`) it runs in: 0 for the `RUN`'s own shell, else the subshell's number, from 1 in the
    /// order they start. A `cd` in a subshell doesn't move the commands outside it.
    pub subshell: usize,
}

/// One simple command: its words, unquoted, with its assignments and redirections left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellCommand {
    pub words: Vec<String>,
}

impl ShellCommand {
    /// Its program's name, without the directory a full path names it in (`curl` either way).
    pub fn program(&self) -> Option<&str> {
        self.words.first().map(|word| word.rsplit('/').next().unwrap_or(word))
    }

    /// Its arguments, after the program.
    pub fn arguments(&self) -> &[String] {
        self.words.get(1..).unwrap_or_default()
    }
}

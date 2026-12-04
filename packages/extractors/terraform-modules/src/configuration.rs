//! A repository's Terraform modules: each directory's declarations, read from its `.tf` files.

use crate::expressions::{literal_string, references, text};
use anyhow::{Context as _, Result, bail};
use hcl::edit::Span;
use hcl::edit::expr::Expression;
use hcl::edit::structure::{Block, Body, Structure};
use projections_extractor_sdk::parent;
use std::collections::BTreeMap;

/// What a value Projections never copies reads.
const SENSITIVE: &str = "(sensitive value)";

/// What a module declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Resource,
    DataSource,
    ModuleCall,
    Variable,
    Output,
    Local,
}

impl Kind {
    pub(crate) fn entity_kind(self) -> &'static str {
        match self {
            Kind::Resource => "resource",
            Kind::DataSource => "data-source",
            Kind::ModuleCall => "module",
            Kind::Variable => "variable",
            Kind::Output => "output",
            Kind::Local => "local",
        }
    }
}

/// A reference one declaration makes: from an argument (or nested block), or
/// from `depends_on` (`attribute` is `None`).
#[derive(Debug)]
pub(crate) struct Use {
    pub attribute: Option<String>,
    pub path: Vec<String>,
}

/// One declaration of a module: a resource, data source, module call, variable, output or local.
#[derive(Debug)]
pub(crate) struct Declaration {
    pub kind: Kind,
    /// Its address within the module: `aws_vpc.this`, `data.aws_iam_policy_document.x`,
    /// `module.vpc`, `var.name`, `output.vpc_id`, `local.tags`.
    pub address: String,
    pub name: String,
    /// A resource's or data source's type.
    pub resource_type: Option<String>,
    /// A resource's or data source's provider local name, from `provider` or its type.
    pub provider: Option<String>,
    pub file: String,
    pub line: usize,
    /// Arguments and nested blocks' arguments as written, one line each (`ingress[0].from_port`).
    pub values: BTreeMap<String, String>,
    pub uses: Vec<Use>,
    /// A module call's arguments that set the called module's variables.
    pub arguments: Vec<String>,
}

/// One directory's Terraform module.
#[derive(Debug, Default)]
pub(crate) struct Module {
    /// `.` for the repository's root, else the directory (`modules/flow-log`).
    pub directory: String,
    pub declarations: BTreeMap<String, Declaration>,
    /// Provider local names and the sources `required_providers` gives them.
    pub providers: BTreeMap<String, String>,
    /// `terraform` block settings: `required_version` and each `required_providers` entry.
    pub settings: BTreeMap<String, String>,
    /// `moved` blocks: (to, from) addresses.
    pub moved: Vec<(String, String)>,
}

#[derive(Debug, Default)]
pub(crate) struct Configuration {
    pub modules: BTreeMap<String, Module>,
    /// Override files, which merge into other files' blocks and aren't read.
    pub skipped: Vec<String>,
}

/// Every module the `.tf` `files` hold, read through `read`.
pub(crate) fn read(files: &[&str], read: impl Fn(&str) -> Result<String>) -> Result<Configuration> {
    let mut configuration = Configuration::default();
    for file in files {
        let name = file.rsplit('/').next().unwrap_or(file);
        if name == "override.tf" || name.ends_with("_override.tf") {
            configuration.skipped.push((*file).to_owned());
            continue;
        }
        let directory = parent(file).to_owned();
        let source = read(file)?;
        let body = hcl::edit::parser::parse_body(&source).map_err(|error| anyhow::anyhow!("Cannot parse {file}: {error}"))?;
        let module = configuration.modules.entry(directory.clone()).or_insert_with(|| Module {
            directory,
            ..Module::default()
        });
        module.read(file, &source, &body).with_context(|| format!("Cannot read {file}"))?;
    }
    Ok(configuration)
}

/// Whether a `.tf` file configures a root module a plan runs in: a `backend` or
/// HCP Terraform `cloud` block, or a provider configuration. A reusable module
/// has none of these; its caller configures them. Text that doesn't parse configures nothing.
pub fn configures_root(source: &str) -> bool {
    let Ok(body) = hcl::edit::parser::parse_body(source) else {
        return false;
    };
    body.iter().any(|structure| match structure {
        Structure::Block(block) if block.ident.as_str() == "provider" => true,
        Structure::Block(block) if block.ident.as_str() == "terraform" => block
            .body
            .iter()
            .any(|inner| matches!(inner, Structure::Block(inner) if matches!(inner.ident.as_str(), "backend" | "cloud"))),
        _ => false,
    })
}

impl Module {
    fn read(&mut self, file: &str, source: &str, body: &Body) -> Result<()> {
        let line = |block: &Block| block.span().map_or(1, |span| source[..span.start].matches('\n').count() + 1);
        for structure in body.iter() {
            let Structure::Block(block) = structure else {
                continue;
            };
            let labels: Vec<&str> = block.labels.iter().map(|label| label.as_str()).collect();
            let at = line(block);
            match (block.ident.as_str(), labels.as_slice()) {
                ("resource", [kind, name]) => self.declare(Kind::Resource, file, at, Some(kind), name, &block.body)?,
                ("data", [kind, name]) => self.declare(Kind::DataSource, file, at, Some(kind), name, &block.body)?,
                ("module", [name]) => self.declare(Kind::ModuleCall, file, at, None, name, &block.body)?,
                ("variable", [name]) => self.declare(Kind::Variable, file, at, None, name, &block.body)?,
                ("output", [name]) => self.declare(Kind::Output, file, at, None, name, &block.body)?,
                ("locals", []) => {
                    for inner in block.body.iter() {
                        if let Structure::Attribute(attribute) = inner {
                            let at = attribute.span().map_or(at, |span| source[..span.start].matches('\n').count() + 1);
                            let name = attribute.key.as_str();
                            let mut declaration = Declaration::new(Kind::Local, format!("local.{name}"), name, file, at);
                            declaration.values.insert("value".into(), text(&attribute.value));
                            declaration.uses_of("value", &attribute.value, &[]);
                            self.insert(declaration)?;
                        }
                    }
                }
                ("terraform", []) => self.settings(&block.body),
                ("moved", []) => {
                    let address = |key: &str| block.body.get_attribute(key).map(|attribute| text(&attribute.value));
                    if let (Some(from), Some(to)) = (address("from"), address("to")) {
                        self.moved.push((to, from));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn insert(&mut self, declaration: Declaration) -> Result<()> {
        if let Some(existing) = self.declarations.get(&declaration.address) {
            bail!(
                "{} is declared twice in {} ({}:{} and {}:{})",
                declaration.address,
                self.directory,
                existing.file,
                existing.line,
                declaration.file,
                declaration.line
            );
        }
        self.declarations.insert(declaration.address.clone(), declaration);
        Ok(())
    }

    fn declare(&mut self, kind: Kind, file: &str, line: usize, resource_type: Option<&str>, name: &str, body: &Body) -> Result<()> {
        let address = match kind {
            Kind::Resource => format!("{}.{name}", resource_type.unwrap_or_default()),
            Kind::DataSource => format!("data.{}.{name}", resource_type.unwrap_or_default()),
            Kind::ModuleCall => format!("module.{name}"),
            Kind::Variable => format!("var.{name}"),
            Kind::Output => format!("output.{name}"),
            Kind::Local => format!("local.{name}"),
        };
        let mut declaration = Declaration::new(kind, address, name, file, line);
        declaration.resource_type = resource_type.map(str::to_owned);
        values(body, "", &mut declaration.values);
        // A sensitive variable's default, or a secret-sounding one's that isn't a flag or a number, is never copied.
        if kind == Kind::Variable
            && let Some(default) = body.get_attribute("default")
        {
            let marked = body
                .get_attribute("sensitive")
                .is_some_and(|attribute| matches!(&attribute.value, Expression::Bool(value) if *value.value()));
            let plain = matches!(&default.value, Expression::Null(_) | Expression::Bool(_) | Expression::Number(_));
            if (marked && !matches!(&default.value, Expression::Null(_))) || (sensitive_name(name) && !plain) {
                declaration.values.insert("default".into(), SENSITIVE.into());
            }
        }
        for structure in body.iter() {
            match structure {
                Structure::Attribute(attribute) => {
                    let key = attribute.key.as_str();
                    match (kind, key) {
                        (_, "depends_on") => {
                            for path in references(&attribute.value, &[]) {
                                declaration.uses.push(Use { attribute: None, path });
                            }
                        }
                        (Kind::Resource | Kind::DataSource, "provider") => {
                            declaration.provider = Some(text(&attribute.value).split('.').next().unwrap_or_default().to_owned());
                        }
                        (Kind::ModuleCall, "providers" | "source" | "version") | (Kind::Variable, "type" | "default") => {}
                        (Kind::ModuleCall, "count" | "for_each") => declaration.uses_of(key, &attribute.value, &[]),
                        (Kind::ModuleCall, _) => {
                            declaration.arguments.push(key.to_owned());
                            declaration.uses_of(key, &attribute.value, &[]);
                        }
                        _ => declaration.uses_of(key, &attribute.value, &[]),
                    }
                }
                Structure::Block(block) => declaration.block_uses(block, &[]),
            }
        }
        if matches!(kind, Kind::Resource | Kind::DataSource) && declaration.provider.is_none() {
            let resource_type = resource_type.unwrap_or_default();
            declaration.provider = Some(resource_type.split_once('_').map_or(resource_type, |(prefix, _)| prefix).to_owned());
        }
        self.insert(declaration)
    }

    fn settings(&mut self, body: &Body) {
        for structure in body.iter() {
            match structure {
                Structure::Attribute(attribute) if attribute.key.as_str() == "required_version" => {
                    self.settings.insert("required_version".into(), text(&attribute.value));
                }
                Structure::Block(block) if block.ident.as_str() == "required_providers" => {
                    for inner in block.body.iter() {
                        let Structure::Attribute(attribute) = inner else {
                            continue;
                        };
                        let name = attribute.key.as_str();
                        self.settings.insert(format!("required_providers.{name}"), text(&attribute.value));
                        // `aws = { source = "hashicorp/aws", version = "..." }`, or the legacy `aws = "~> 5.0"`.
                        if let Expression::Object(object) = &attribute.value {
                            for (key, value) in object.iter() {
                                if key.as_ident().is_some_and(|key| key.as_str() == "source")
                                    && let Some(source) = value.expr().as_str()
                                {
                                    self.providers.insert(name.to_owned(), source.to_owned());
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl Declaration {
    fn new(kind: Kind, address: String, name: &str, file: &str, line: usize) -> Self {
        Declaration {
            kind,
            address,
            name: name.to_owned(),
            resource_type: None,
            provider: None,
            file: file.to_owned(),
            line,
            values: BTreeMap::new(),
            uses: vec![],
            arguments: vec![],
        }
    }

    fn uses_of(&mut self, attribute: &str, expression: &Expression, scope: &[String]) {
        for path in references(expression, scope) {
            self.uses.push(Use {
                attribute: Some(attribute.to_owned()),
                path,
            });
        }
    }

    /// The references a nested block makes, under its type (`ingress`, `dynamic.ingress`, `lifecycle`).
    fn block_uses(&mut self, block: &Block, scope: &[String]) {
        let attribute = std::iter::once(block.ident.as_str())
            .chain(block.labels.iter().map(|label| label.as_str()))
            .collect::<Vec<_>>()
            .join(".");
        self.body_uses(&attribute, &block.body, &scoped(block, scope));
    }

    fn body_uses(&mut self, attribute: &str, body: &Body, scope: &[String]) {
        for structure in body.iter() {
            match structure {
                // `ignore_changes` names the resource's own arguments, not other objects.
                Structure::Attribute(inner) if attribute == "lifecycle" && inner.key.as_str() == "ignore_changes" => {}
                Structure::Attribute(inner) => self.uses_of(attribute, &inner.value, scope),
                Structure::Block(block) => self.body_uses(attribute, &block.body, &scoped(block, scope)),
            }
        }
    }
}

/// The names in scope inside `block`: a `dynamic` block adds its iterator
/// (`iterator`, else its label), which is a name, not a reference.
fn scoped(block: &Block, scope: &[String]) -> Vec<String> {
    let mut scope = scope.to_vec();
    if block.ident.as_str() == "dynamic" {
        let iterator = block
            .body
            .get_attribute("iterator")
            .map(|attribute| text(&attribute.value))
            .or_else(|| block.labels.first().map(|label| label.as_str().to_owned()));
        scope.extend(iterator);
    }
    scope
}

/// A body's arguments, one line each, keyed by their path: nested blocks by
/// type and labels (`dynamic.ingress.content.from_port`), numbered when a type
/// repeats (`statement[1].actions`). Strings written out in full under a
/// secret-sounding name (`password`, `token`, …) read `(sensitive value)`.
fn values(body: &Body, prefix: &str, out: &mut BTreeMap<String, String>) {
    let key = |block: &Block| {
        std::iter::once(block.ident.as_str())
            .chain(block.labels.iter().map(|label| label.as_str()))
            .collect::<Vec<_>>()
            .join(".")
    };
    let mut repeats: BTreeMap<String, usize> = BTreeMap::new();
    for structure in body.iter() {
        if let Structure::Block(block) = structure {
            *repeats.entry(key(block)).or_default() += 1;
        }
    }
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for structure in body.iter() {
        match structure {
            Structure::Attribute(attribute) => {
                let name = attribute.key.as_str();
                let value = if literal_string(&attribute.value) && sensitive_name(name) {
                    SENSITIVE.to_owned()
                } else {
                    text(&attribute.value)
                };
                out.insert(format!("{prefix}{name}"), value);
            }
            Structure::Block(block) => {
                let base = key(block);
                let index = seen.entry(base.clone()).or_default();
                let path = if repeats[&base] > 1 {
                    format!("{prefix}{base}[{index}]")
                } else {
                    format!("{prefix}{base}")
                };
                *index += 1;
                if block.body.is_empty() {
                    out.insert(path, "{}".into());
                } else {
                    values(&block.body, &format!("{path}."), out);
                }
            }
        }
    }
}

/// Whether an argument's name says it holds a secret (`password`, `client_secret`,
/// `auth_token`), but not one that only identifies or describes one (`kms_key_id`, `secret_name`).
pub(crate) fn sensitive_name(name: &str) -> bool {
    let key = name.to_lowercase().replace(['_', '-'], "");
    name != "key"
        && ["password", "secret", "token", "connectionstring", "sas", "credential", "key"]
            .iter()
            .any(|word| key.contains(word))
        && ![
            "id",
            "ids",
            "arn",
            "arns",
            "uri",
            "url",
            "name",
            "names",
            "source",
            "type",
            "version",
            "size",
            "length",
            "expiry",
            "vault",
            "policy",
            "policies",
            "permissions",
            "enabled",
            "count",
            "rotation",
            "usage",
            "spec",
            "algorithm",
        ]
        .iter()
        .any(|suffix| key.ends_with(suffix))
}

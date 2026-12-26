//! What stages share ([`Container`]), and how the default stages draw beans: each bean as the dependency-injection
//! model's service, registration and implementation, and each dependency as a `dependsOn` relationship.

use crate::SCHEMA;
use crate::constants::{ORDINAL, PROTOCOL_VERSION};
use crate::model::{Bean, Dependency, Model};
use crate::options::{Include, overridden};
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// The prefix of a service's ID: `service:<bean name>`. Items a team's stage adds use prefixes of their own.
pub const SERVICE_PREFIX: &str = "service:";
/// The prefix of an implementation's ID: `implementation:<bean name>`.
pub const IMPLEMENTATION_PREFIX: &str = "implementation:";
/// The suffix of a registration's ID after its service's: `service:<bean name>:registration`.
pub const REGISTRATION_SUFFIX: &str = ":registration";

/// What [`Origin`] a bean defined in the application's packages has.
const APPLICATION: &str = "application";
/// What [`Origin`] any other bean has.
const FRAMEWORK: &str = "framework";

/// What the extraction always says it leaves out, in `metadata.limitations`, before the beans [`Include`] keeps.
const BUILT_WITHOUT_WEB: &str = "Built without a web server (spring.main.web-application-type=none) and abandoned before runners: web-only auto-configuration is absent.";
const RESOLUTIONS: &str = "Dependencies are the bean factory's own resolutions while the context refreshed; beans it did not create (prototypes never requested, request or session scoped targets, lazy beans) are resolved from their constructors, factory methods and @Autowired members without creating them, and are derived.";
const NOT_DEPENDENCIES: &str = "Resolvable dependencies that are not beans (BeanFactory, ApplicationContext, ResourceLoader, ApplicationEventPublisher) and @Value injections are not dependencies.";
const EVERY_BEAN: &str = "Every bean, including Spring's infrastructure.";
const APPLICATION_BEANS: &str = "Beans defined in the application's packages, plus the beans they inject.";
const WITHOUT_SERVICES: &str = "Started without the services it would start or connect to: Docker Compose support, Hibernate schema management, Kafka topic creation, message listeners, Kafka Streams and the Quartz scheduler are off";
const UNINITIALIZED: &str = "Created without initializing the database (migrations and SQL scripts did not run): ";

/// `service:<name>`.
pub fn service_id(name: &str) -> String {
    format!("{SERVICE_PREFIX}{name}")
}

/// `service:<name>:registration`.
pub fn registration_id(name: &str) -> String {
    format!("{SERVICE_PREFIX}{name}{REGISTRATION_SUFFIX}")
}

/// `implementation:<name>`.
pub fn implementation_id(name: &str) -> String {
    format!("{IMPLEMENTATION_PREFIX}{name}")
}

/// Where a bean comes from: the application's own code, or a library's (Spring's auto-configuration, say).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Application,
    Framework,
}

impl Origin {
    /// Its name in a registration's `origin`.
    pub fn name(self) -> &'static str {
        match self {
            Origin::Application => APPLICATION,
            Origin::Framework => FRAMEWORK,
        }
    }
}

/// `bean`'s service entity: its contract, name and aliases.
pub fn service(bean: &Bean) -> Value {
    let mut data = Map::new();
    if let Some(contract) = &bean.contract {
        data.insert("type".into(), json!(contract));
    }
    data.insert("name".into(), json!(bean.name));
    if !bean.aliases.is_empty() {
        data.insert("aliases".into(), json!(bean.aliases));
    }
    json!({"id": service_id(&bean.name), "kind": "service", "label": bean.name, "data": data})
}

/// `bean`'s registration entity: its lifetime and scope, how it is registered, what produces it, what its definition
/// declares and its `origin`.
pub fn registration(bean: &Bean, origin: Origin) -> Value {
    let scope = bean.scope();
    let mut data = Map::new();
    data.insert("lifetime".into(), json!(bean.lifetime()));
    data.insert("scope".into(), json!(scope));
    data.insert("ordinal".into(), json!(ORDINAL));
    data.insert("registrationKind".into(), json!(bean.registration_kind));
    if let Some(implementation) = &bean.implementation {
        data.insert("implementation".into(), json!(implementation.type_name));
    }
    if let Some(method) = &bean.factory_method {
        data.insert("factory".into(), json!(method.signature()));
    }
    if let Some(definition) = &bean.definition {
        let mut flag = |name: &str, set: bool| {
            if set {
                data.insert(name.into(), json!(true));
            }
        };
        flag("primary", definition.primary);
        flag("fallback", definition.fallback);
        flag("lazy", definition.lazy);
        // A scoped target is never injected itself; its proxy is.
        if !definition.autowire_candidate && !bean.proxied {
            data.insert("autowireCandidate".into(), json!(false));
        }
        for (name, values) in [
            ("qualifiers", &definition.qualifiers),
            ("initializedAfter", &definition.initialized_after),
        ] {
            if !values.is_empty() {
                data.insert(name.into(), json!(values));
            }
        }
        data.insert("role".into(), json!(definition.role));
        if !definition.conditions.is_empty() {
            data.insert("conditions".into(), json!(definition.conditions));
        }
    }
    if bean.proxied {
        data.insert("proxied".into(), json!(true));
    }
    data.insert("origin".into(), json!(origin.name()));
    json!({
        "id": registration_id(&bean.name),
        "kind": "registration",
        "label": format!("{} ({scope})", bean.name),
        "data": data,
    })
}

/// `bean`'s implementation entity, when it has an implementation class.
pub fn implementation(bean: &Bean) -> Option<Value> {
    let implementation = bean.implementation.as_ref()?;
    Some(json!({
        "id": implementation_id(&bean.name),
        "kind": "implementation",
        "label": implementation.label,
        "data": {"type": implementation.type_name},
    }))
}

/// The relationship `kind` from `from` to `to`, identified by `id`.
pub fn relationship(id: &str, kind: &str, from: &str, to: &str) -> Value {
    json!({"id": id, "kind": kind, "from": from, "to": to})
}

/// `bean`'s service's link to its registration.
pub fn binds(bean: &Bean) -> Value {
    let registration = registration_id(&bean.name);
    relationship(
        &format!("{registration}:binds"),
        "registration",
        &service_id(&bean.name),
        &registration,
    )
}

/// `bean`'s registration's link to its implementation, when it has one.
pub fn implements(bean: &Bean) -> Option<Value> {
    bean.implementation.as_ref()?;
    let registration = registration_id(&bean.name);
    Some(relationship(
        &format!("{registration}:implements"),
        "implements",
        &registration,
        &implementation_id(&bean.name),
    ))
}

/// `bean`'s implementation's dependency on the service `target` through `dependency`. A collection's element is its
/// own dependency, so its ID ends with the target's name.
pub fn depends_on(bean: &str, dependency: &Dependency, target: &str) -> Value {
    let mut id = format!("{}:dependsOn:{}", implementation_id(bean), dependency.point);
    if dependency.collection {
        id = format!("{id}:{target}");
    }
    let mut data = Map::new();
    data.insert("injection".into(), json!(dependency.injection));
    if let Some(parameter) = &dependency.parameter {
        data.insert("parameter".into(), json!(parameter));
    }
    data.insert("requestedType".into(), json!(dependency.requested_type));
    if let Some(qualifier) = &dependency.qualifier {
        data.insert("qualifier".into(), json!(qualifier));
    }
    data.insert("optional".into(), json!(dependency.optional));
    data.insert("collection".into(), json!(dependency.collection));
    if dependency.lazy {
        data.insert("lazy".into(), json!(true));
    }
    let mut relationship = relationship(&id, "dependsOn", &implementation_id(bean), &service_id(target));
    if let Some(parameter) = &dependency.parameter {
        relationship["label"] = json!(parameter);
    }
    relationship["data"] = Value::Object(data);
    relationship["confidence"] = json!(dependency.confidence);
    relationship
}

/// What stages share: the bean model and options they start from, which beans the extraction keeps, and the entities,
/// relationships, metadata and limitations they draw.
pub struct Container {
    /// The application's beans, as the helper read them.
    pub model: Model,
    /// The beans the extraction keeps, by name: by [`crate::STAGE_SELECT`].
    pub kept: BTreeSet<String>,
    /// The extraction's entities, by ID; one drawn again with the same ID replaces it.
    pub entities: BTreeMap<String, Value>,
    /// The extraction's relationships, by ID.
    pub relationships: BTreeMap<String, Value>,
    /// The extraction's metadata, beside its limitations: by [`crate::STAGE_METADATA`].
    pub metadata: Map<String, Value>,
    /// What the extraction leaves out, in `metadata.limitations`.
    pub limitations: Vec<String>,
    /// Each bean's place in `model.beans`, by name, when the container was made.
    index: BTreeMap<String, usize>,
}

impl Container {
    /// What stages start from: `model`, and nothing kept or drawn yet.
    pub fn new(model: Model) -> Self {
        let index = model.beans.iter().enumerate().map(|(at, bean)| (bean.name.clone(), at)).collect();
        Container {
            model,
            kept: BTreeSet::new(),
            entities: BTreeMap::new(),
            relationships: BTreeMap::new(),
            metadata: Map::new(),
            limitations: vec![],
            index,
        }
    }

    /// The bean named `name`. A stage may change `model.beans`, so a bean that is no longer where the index built when
    /// the container was made is looked up by name.
    pub fn bean(&self, name: &str) -> Option<&Bean> {
        let indexed = (self.index.get(name))
            .and_then(|at| self.model.beans.get(*at))
            .filter(|bean| bean.name == name);
        indexed.or_else(|| self.model.beans.iter().find(|bean| bean.name == name))
    }

    /// Where `bean` comes from: the application when the class that defines it is in one of the application's
    /// packages.
    pub fn origin(&self, bean: &Bean) -> Origin {
        let application = bean.defining_class.as_deref().is_some_and(|class| {
            self.model
                .application_packages
                .iter()
                .any(|package| class.strip_prefix(package.as_str()).is_some_and(|rest| rest.starts_with('.')))
        });
        if application { Origin::Application } else { Origin::Framework }
    }

    /// Adds `entity`, replacing one with its ID.
    pub fn add_entity(&mut self, entity: Value) {
        let id = entity["id"].as_str().unwrap_or_default().to_owned();
        self.entities.insert(id, entity);
    }

    /// Adds `relationship`, replacing one with its ID.
    pub fn add_relationship(&mut self, relationship: Value) {
        let id = relationship["id"].as_str().unwrap_or_default().to_owned();
        self.relationships.insert(id, relationship);
    }

    /// The select stage: every bean ([`Include::All`]) or the application's, as `include` says
    /// ([`crate::Options::include`]), plus the beans they inject.
    pub fn select(&mut self, include: Include) {
        let all = include == Include::All;
        let selected: Vec<String> = self
            .model
            .beans
            .iter()
            .filter(|bean| all || self.origin(bean) == Origin::Application)
            .map(|bean| bean.name.clone())
            .collect();
        self.kept.extend(selected);
        let injected: Vec<String> = self
            .kept
            .iter()
            .filter_map(|name| self.bean(name))
            .flat_map(|bean| bean.dependencies.iter().flat_map(|dependency| dependency.targets.clone()))
            .collect();
        self.kept.extend(injected);
    }

    /// Draws the bean `name` (when the model has it): its service, registration and implementation.
    pub fn register(&mut self, name: &str) {
        let Some(bean) = self.bean(name) else { return };
        let entities = [
            Some(service(bean)),
            Some(registration(bean, self.origin(bean))),
            implementation(bean),
        ];
        let relationships = [Some(binds(bean)), implements(bean)];
        for entity in entities.into_iter().flatten() {
            self.add_entity(entity);
        }
        for relationship in relationships.into_iter().flatten() {
            self.add_relationship(relationship);
        }
    }

    /// The registrations stage: each kept bean, drawn with [`Container::register`].
    pub fn registrations(&mut self) {
        let names: Vec<String> = (self.model.beans.iter())
            .filter(|bean| self.kept.contains(&bean.name))
            .map(|bean| bean.name.clone())
            .collect();
        for name in names {
            self.register(&name);
        }
    }

    /// The dependencies stage: each kept bean's dependency on each kept bean Spring chose for it.
    pub fn dependencies(&mut self) {
        let mut drawn = Vec::new();
        for name in &self.kept {
            let Some(bean) = self.bean(name) else { continue };
            for dependency in &bean.dependencies {
                for target in dependency.targets.iter().filter(|target| self.kept.contains(*target)) {
                    drawn.push(depends_on(name, dependency, target));
                }
            }
        }
        for relationship in drawn {
            self.add_relationship(relationship);
        }
    }

    /// The metadata stage: Spring's versions, the main class, which beans are kept (`include`), the application's
    /// packages, and the limitations, with what the effective `properties` override ([`crate::Options::include`],
    /// [`crate::Options::effective_properties`]).
    pub fn describe(&mut self, include: Include, properties: &BTreeMap<String, String>) {
        let model = &self.model;
        if let Some(version) = &model.spring_framework {
            self.metadata.insert("springFramework".into(), json!(version));
        }
        if let Some(version) = &model.spring_boot {
            self.metadata.insert("springBoot".into(), json!(version));
        }
        self.metadata.insert("mainClass".into(), json!(model.main_class));
        self.metadata.insert("include".into(), json!(include.name()));
        self.metadata
            .insert("applicationPackages".into(), json!(model.application_packages));
        let overridden = overridden(properties);
        let services = if overridden.is_empty() {
            format!("{WITHOUT_SERVICES}.")
        } else {
            format!("{WITHOUT_SERVICES}, except as inputs.properties sets: {}.", overridden.join(", "))
        };
        let kept = match include {
            Include::All => EVERY_BEAN,
            Include::Application => APPLICATION_BEANS,
        };
        self.limitations
            .extend([BUILT_WITHOUT_WEB, &services, RESOLUTIONS, NOT_DEPENDENCIES, kept].map(str::to_owned));
        if !model.uninitialized.is_empty() {
            self.limitations.push(format!("{UNINITIALIZED}{}.", model.uninitialized.join(", ")));
        }
    }

    /// The extraction: its entities and relationships in ID order (as Java orders text, which the helper's bean
    /// factory uses), and its metadata with the limitations.
    pub fn extraction(self) -> Value {
        let ordered = |items: BTreeMap<String, Value>| -> Vec<Value> {
            let mut items: Vec<(String, Value)> = items.into_iter().collect();
            items.sort_by(|(a, _), (b, _)| java_order(a, b));
            items.into_iter().map(|(_, item)| item).collect()
        };
        let mut metadata = self.metadata;
        metadata.insert("limitations".into(), json!(self.limitations));
        json!({
            "protocolVersion": PROTOCOL_VERSION,
            "schema": SCHEMA,
            "entities": ordered(self.entities),
            "relationships": ordered(self.relationships),
            "metadata": metadata,
        })
    }
}

/// How Java's `String.compareTo` orders `a` and `b`: by UTF-16 code unit.
fn java_order(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

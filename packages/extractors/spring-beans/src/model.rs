//! The bean model: what the helper reads from the application's own bean factory once its context refreshed, as typed
//! facts. Stages decide which beans an extraction keeps and how it draws them; a team's stage reads its conventions
//! from the same facts (a stereotype annotation, a company's `@Bean` factory annotation) without starting the
//! application again.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The application's beans and what Spring reported about it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    /// Spring Framework's version, when its jar says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spring_framework: Option<String>,
    /// Spring Boot's version, when the application runs on Spring Boot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spring_boot: Option<String>,
    /// The main class whose main method built the context.
    pub main_class: String,
    /// The packages whose classes are the application's: Spring Boot's auto-configuration packages, or the main
    /// class's package.
    pub application_packages: Vec<String>,
    /// The beans whose database initialization (migrations, SQL scripts) didn't run, by name.
    #[serde(default)]
    pub uninitialized: Vec<String>,
    /// Every bean, by name, with a scoped proxy and its `scopedTarget.` definition folded into one.
    pub beans: Vec<Bean>,
}

/// One bean: a bean definition, or a singleton registered without one.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bean {
    /// Its bean name, the service's identity.
    pub name: String,
    /// Its other names, sorted.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// The contract it is registered as: a `@Bean` method's return type, or its class.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    /// How it is registered: `component`, `factory-method`, `factory-bean`, `class` or `instance`.
    pub registration_kind: String,
    /// The class an instance of it is, with generated proxies unwrapped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implementation: Option<Implementation>,
    /// The `@Bean` method that creates it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factory_method: Option<FactoryMethod>,
    /// What its bean definition declares; none for a singleton registered without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<Definition>,
    /// Whether it is a scoped proxy, folded with its `scopedTarget.` definition.
    #[serde(default)]
    pub proxied: bool,
    /// The class that defines it, as the application wrote it: its `@Bean` method's class, or its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defining_class: Option<String>,
    /// The annotations on its implementation's class, with theirs ([`Annotation::distance`]).
    #[serde(default)]
    pub annotations: Vec<Annotation>,
    /// What it injects, by injection point.
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

impl Bean {
    /// The annotation of type `name` (a class name, `com.example.UseCase`) on its implementation's class, written there
    /// or on one of its annotations.
    pub fn annotation(&self, name: &str) -> Option<&Annotation> {
        find(&self.annotations, name)
    }

    /// The annotation of type `name` on its `@Bean` method, written there or on one of its annotations.
    pub fn factory_annotation(&self, name: &str) -> Option<&Annotation> {
        self.factory_method.as_ref().and_then(|method| find(&method.annotations, name))
    }

    /// Its scope: its definition's, `singleton` when that names none or it has no definition.
    pub fn scope(&self) -> &str {
        self.definition
            .as_ref()
            .and_then(|definition| definition.scope.as_deref())
            .filter(|scope| !scope.is_empty())
            .unwrap_or(SINGLETON)
    }

    /// The lifetime its scope is in the dependency-injection model: `singleton`, `transient` or `scoped`.
    pub fn lifetime(&self) -> &'static str {
        lifetime(self.scope())
    }
}

/// Spring's default scope.
const SINGLETON: &str = "singleton";

/// The lifetime a Spring `scope` is: one instance (`singleton`, `application`), one per request for it (`prototype`),
/// or one per scope Spring manages (`request`, `session` and custom scopes).
pub fn lifetime(scope: &str) -> &'static str {
    match scope {
        "singleton" | "application" => "singleton",
        "prototype" => "transient",
        _ => "scoped",
    }
}

fn find<'a>(annotations: &'a [Annotation], name: &str) -> Option<&'a Annotation> {
    annotations.iter().find(|annotation| annotation.type_name == name)
}

/// A bean's implementation class.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Implementation {
    /// Its name as Java source spells it (`java.time.Clock.SystemClock`), else its binary name.
    #[serde(rename = "type")]
    pub type_name: String,
    /// Its simple name, or its name when it has none.
    pub label: String,
}

/// A `@Bean` method.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FactoryMethod {
    /// The class that declares it.
    pub declaring_class: String,
    pub name: String,
    /// Its parameters' simple type names.
    #[serde(default)]
    pub parameter_types: Vec<String>,
    /// Its annotations, with theirs.
    #[serde(default)]
    pub annotations: Vec<Annotation>,
}

impl FactoryMethod {
    /// How the extraction names it: `com.example.Config#gateway(Clock,Repository)`.
    pub fn signature(&self) -> String {
        format!("{}#{}({})", self.declaring_class, self.name, self.parameter_types.join(","))
    }
}

/// What a bean definition declares.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Definition {
    /// Its scope as declared; none or empty is `singleton`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub fallback: bool,
    #[serde(default)]
    pub lazy: bool,
    /// Whether it can be injected; a scoped proxy's target can't, though its proxy can.
    #[serde(default = "candidate")]
    pub autowire_candidate: bool,
    /// Its qualifiers, sorted.
    #[serde(default)]
    pub qualifiers: Vec<String>,
    /// The beans it is initialized after (`@DependsOn`), sorted.
    #[serde(default)]
    pub initialized_after: Vec<String>,
    /// `application`, `support` or `infrastructure`.
    #[serde(default = "application")]
    pub role: String,
    /// Why Spring Boot's conditions registered it, as its condition report says.
    #[serde(default)]
    pub conditions: Vec<String>,
}

impl Default for Definition {
    fn default() -> Self {
        Definition {
            scope: None,
            primary: false,
            fallback: false,
            lazy: false,
            autowire_candidate: candidate(),
            qualifiers: vec![],
            initialized_after: vec![],
            role: application(),
            conditions: vec![],
        }
    }
}

fn candidate() -> bool {
    true
}

fn application() -> String {
    "application".into()
}

/// An annotation, as Spring merges it: attributes another annotation aliases (`@AliasFor`) have the value given.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Annotation {
    /// Its class name.
    #[serde(rename = "type")]
    pub type_name: String,
    /// 0 when it is written on the class or method, 1 when it annotates one of those, and so on.
    #[serde(default)]
    pub distance: u32,
    /// Its attributes, defaults included: text, booleans, whole numbers, lists and nested annotations (objects); an
    /// enum is its constant's name, a class its name.
    #[serde(default)]
    pub attributes: Map<String, Value>,
}

impl Annotation {
    /// The attribute `name`'s value.
    pub fn attribute(&self, name: &str) -> Option<&Value> {
        self.attributes.get(name)
    }

    /// The attribute `name`'s value when it is text that isn't empty.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.attribute(name).and_then(Value::as_str).filter(|text| !text.is_empty())
    }
}

/// One injection point of a bean and the beans Spring chose for it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    /// What identifies the point within its bean: `constructor:Clock`, `field:clock`, `method:setClock:Clock`.
    pub point: String,
    /// `constructor`, `field`, `method` or `factory-method`.
    pub injection: String,
    /// The parameter's or field's name, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter: Option<String>,
    /// The type it requests: the element type of a collection, `Optional` or provider.
    pub requested_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<String>,
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub collection: bool,
    #[serde(default)]
    pub lazy: bool,
    /// The beans Spring chose, by name.
    pub targets: Vec<String>,
    /// `authoritative` when the bean factory resolved it while the context refreshed, `derived` when it was resolved
    /// by Spring's rules without creating the bean.
    pub confidence: String,
}

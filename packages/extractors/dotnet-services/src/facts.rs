//! The facts the .NET helper reads from the application's service collection, as typed values: each registration as
//! the container holds it, and the facts of each type it names.

use crate::constants::{ARGUMENT_SEPARATOR, GENERIC_CLOSE, GENERIC_OPEN};
use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The facts of a service collection: its registrations, in the collection's order, and the types they name, by ID.
///
/// A type's ID is its assembly's simple name and full name (`Fixture:Fixture.Message`), with a closed generic type's
/// arguments in brackets (`Fixture:Fixture.Repository`1[Fixture:Fixture.Customer]`).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub registrations: Vec<Registration>,
    pub types: BTreeMap<String, TypeFacts>,
}

impl Facts {
    /// The facts the helper wrote.
    pub fn from_value(value: Value) -> Result<Self> {
        serde_json::from_value(value).context("The .NET helper wrote service facts this library can't read")
    }

    /// The facts of the type `id`, when the helper described it: each service and implementation type is.
    pub fn type_facts(&self, id: &str) -> Option<&TypeFacts> {
        self.types.get(id)
    }
}

/// One registration of the collection.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Registration {
    /// The service type's ID.
    pub service: String,
    pub lifetime: String,
    /// Whether it was registered with a key (`AddKeyedSingleton`), even `null`.
    pub keyed: bool,
    /// The key's identity: `unkeyed`, or a keyed registration's key (`System.Private.CoreLib:System.String:blue`), or
    /// `None` when the key has none that is stable across runs, such as an object compared by reference.
    pub key: Option<String>,
    /// How C# writes a keyed registration's key (`"blue"`, `42L`, `typeof(Gateway)`), when it has an identity.
    pub key_label: Option<String>,
    /// The type of a key without an identity.
    pub key_type: Option<String>,
    /// `type`, `instance` or `factory`, when its key has an identity ([`Registration::binding`]).
    pub kind: Option<String>,
    /// The implementation type of a type registration, or the type of an instance registration's instance.
    pub implementation: Option<String>,
    pub factory: Option<Factory>,
}

/// What a registration binds its service to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding<'a> {
    /// An implementation type the container constructs.
    Type(&'a str),
    /// An instance of a type, which already exists.
    Instance(&'a str),
    /// A factory, which is never invoked.
    Factory(&'a Factory),
}

impl Registration {
    /// A registration of `service` without a key that binds it to the implementation type `implementation`, as an
    /// extension adds one.
    pub fn of_type(service: &str, lifetime: &str, implementation: &str) -> Self {
        Self::unkeyed(service, lifetime, crate::TYPE_REGISTRATION, Some(implementation), None)
    }

    /// A registration of `service` without a key that binds it to `factory`, as an extension adds one.
    pub fn of_factory(service: &str, lifetime: &str, factory: Factory) -> Self {
        Self::unkeyed(service, lifetime, crate::FACTORY_REGISTRATION, None, Some(factory))
    }

    fn unkeyed(service: &str, lifetime: &str, kind: &str, implementation: Option<&str>, factory: Option<Factory>) -> Self {
        Registration {
            service: service.to_owned(),
            lifetime: lifetime.to_owned(),
            keyed: false,
            key: Some(crate::UNKEYED.to_owned()),
            key_label: None,
            key_type: None,
            kind: Some(kind.to_owned()),
            implementation: implementation.map(str::to_owned),
            factory,
        }
    }

    /// This registration with the key whose identity is `id`, which reads as C# writes it, `label`.
    pub fn with_key(mut self, id: &str, label: &str) -> Self {
        self.keyed = true;
        self.key = Some(id.to_owned());
        self.key_label = Some(label.to_owned());
        self
    }

    /// What it binds its service to, when its key has an identity.
    pub fn binding(&self) -> Option<Binding<'_>> {
        match (self.kind.as_deref()?, &self.implementation, &self.factory) {
            (crate::TYPE_REGISTRATION, Some(implementation), _) => Some(Binding::Type(implementation)),
            (crate::INSTANCE_REGISTRATION, Some(implementation), _) => Some(Binding::Instance(implementation)),
            (crate::FACTORY_REGISTRATION, _, Some(factory)) => Some(Binding::Factory(factory)),
            _ => None,
        }
    }

    /// How its service's `key` reads: `unkeyed`, or how C# writes its key.
    pub fn key_shown(&self) -> &str {
        match (&self.key_label, self.keyed) {
            (Some(label), true) => label,
            _ => self.key.as_deref().unwrap_or(crate::UNKEYED),
        }
    }
}

/// A factory registration's factory, named by its source, never by a name the compiler makes up: its identity
/// (`Fixture:Fixture.Composition::Services:lambda`, `Fixture:Fixture.Composition::Build<Fixture:Fixture.Message>(…)`)
/// and how it reads (`lambda in Composition.Services`, `Composition.Build<Message>`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Factory {
    pub binds: String,
    pub shown: String,
}

/// A type the collection names: how it reads, where it is declared, what it derives from and implements, the
/// attributes declared on it, and, for one the container constructs, its public constructors in declaration order.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeFacts {
    /// As .NET writes it (`Fixture.Repository`1[T]`).
    pub label: String,
    /// Its own name (`Repository`1`).
    pub name: String,
    pub namespace: Option<String>,
    /// Its assembly's simple name.
    pub assembly: String,
    /// Whether it has unbound generic parameters, so the container constructs it only once closed.
    pub open_generic: bool,
    /// Its base types, nearest first, without `System.Object`.
    pub base_types: Vec<String>,
    /// The interfaces it implements, in ID order.
    pub interfaces: Vec<String>,
    pub attributes: Vec<Attribute>,
    pub constructors: Option<Vec<Vec<Parameter>>>,
}

impl TypeFacts {
    /// Whether it implements the interface `id`, or a closed type of the generic interface `id` (`Acme:Acme.IHandler`1`).
    pub fn implements(&self, id: &str) -> bool {
        self.interfaces
            .iter()
            .any(|interface| interface == id || interface.strip_prefix(id).is_some_and(|rest| rest.starts_with(GENERIC_OPEN)))
    }

    /// The type arguments of each closed type of the generic interface `id` it implements, as IDs.
    pub fn arguments_of(&self, id: &str) -> Vec<Vec<String>> {
        self.interfaces
            .iter()
            .filter_map(|interface| interface.strip_prefix(id)?.strip_prefix(GENERIC_OPEN)?.strip_suffix(GENERIC_CLOSE))
            .map(type_arguments)
            .collect()
    }

    /// The attribute of type `id` declared on it, if any.
    pub fn attribute(&self, id: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|attribute| attribute.r#type == id)
    }
}

/// The comma-separated type IDs of a closed generic type's arguments, each of which may have arguments of its own.
fn type_arguments(list: &str) -> Vec<String> {
    let mut arguments = vec![];
    let (mut depth, mut start) = (0usize, 0);
    for (at, character) in list.char_indices() {
        match character {
            GENERIC_OPEN => depth += 1,
            GENERIC_CLOSE => depth = depth.saturating_sub(1),
            ARGUMENT_SEPARATOR if depth == 0 => {
                arguments.push(list[start..at].to_owned());
                start = at + 1;
            }
            _ => {}
        }
    }
    arguments.push(list[start..].to_owned());
    arguments
}

/// An attribute declared on a type, as its data: its type's ID, its constructor arguments and its named arguments. A
/// scalar is as it is, an enum by its members' names (`Lifetime.Scoped` writes `Scoped`), a type by its ID, an array
/// by its items, and a number JSON can't write as C# writes it (`double.NaN`, `float.PositiveInfinity`).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attribute {
    pub r#type: String,
    pub arguments: Vec<Value>,
    pub named: BTreeMap<String, Value>,
}

/// A constructor parameter: what it asks the container for.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parameter {
    pub name: Option<String>,
    pub position: usize,
    /// Whether it has a default value, so the container calls the constructor without it.
    pub optional: bool,
    /// The key it asks for (`[FromKeyedServices]`): `unkeyed`, a key's identity, or `None` when it has none.
    pub key: Option<String>,
    /// The type it asks for: a sequence's element type for an `IEnumerable<T>`.
    pub r#type: String,
    /// The generic type definition of a closed generic [`Parameter::type`], which an open generic registration serves.
    pub definition: Option<String>,
    /// Whether it is an `IEnumerable<T>`, which every registration of `T` serves.
    pub collection: bool,
}

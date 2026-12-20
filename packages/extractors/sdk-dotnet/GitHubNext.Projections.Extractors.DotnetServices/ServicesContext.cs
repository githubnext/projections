using System.Text.Json;
using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractor;

namespace GitHubNext.Projections.Extractors.DotnetServices;

/// <summary>
/// What the stages share: the service collection the helper read (<see cref="Model"/>), the registrations drawn so far (<see cref="Registered"/>, in the collection's order), and the extraction's entities,
/// relationships and metadata, with the utilities that draw an item as the built-in does, so an extension's items read
/// alike.
/// </summary>
public sealed class ServicesContext
{
    private readonly List<Entity> _entities = [];
    private readonly List<Relationship> _relationships = [];
    private readonly List<RegisteredService> _registered = [];

    /// <summary>The IDs of the entities, so each is drawn once.</summary>
    private readonly HashSet<string> _drawn = new(StringComparer.Ordinal);

    /// <summary>How many registrations each service has: the next one's ordinal.</summary>
    private readonly Dictionary<string, int> _ordinals = new(StringComparer.Ordinal);

    /// <summary>How many of the drawn registrations register each service, which serve its dependencies while any is drawn.</summary>
    private readonly Dictionary<string, int> _served = new(StringComparer.Ordinal);

    /// <summary>How many times each service binds each binding.</summary>
    private readonly Dictionary<(string Service, string Binds), int> _occurrences = [];

    /// <summary>The registrations whose key has no stable identity.</summary>
    private readonly SortedSet<string> _unidentified = new(StringComparer.Ordinal);

    /// <summary>
    /// A context for <paramref name="model"/>, before any stage runs. It holds data, never settings: a stage that has
    /// settings takes them from the factory that makes it.
    /// </summary>
    /// <param name="model">The application's service collection, as <see cref="DotnetDi.ReadModel"/> reads it.</param>
    public ServicesContext(ServicesModel model)
    {
        ArgumentNullException.ThrowIfNull(model);
        Model = model;
    }

    /// <summary>The application's service collection.</summary>
    public ServicesModel Model { get; }

    /// <summary>The registrations drawn so far, in the order they were drawn.</summary>
    public IReadOnlyList<RegisteredService> Registered => _registered;

    /// <summary>The extraction's metadata, which the built-in's stages write their findings to.</summary>
    public JsonObject Metadata { get; } = [];

    /// <summary>How the type <paramref name="id"/> reads: as .NET writes it, when the helper described it, or its full name.</summary>
    /// <param name="id">The type's ID.</param>
    public string TypeLabel(string id)
    {
        ArgumentNullException.ThrowIfNull(id);
        if (Model.Type(id) is { } described)
        {
            return described.Label;
        }

        var colon = id.IndexOf(':', StringComparison.Ordinal);
        return colon < 0 ? id : id[(colon + 1)..];
    }

    /// <summary>The type <paramref name="id"/>'s own name: as .NET writes it, when the helper described it, or the last part of its full name.</summary>
    /// <param name="id">The type's ID.</param>
    public string TypeName(string id)
    {
        if (Model.Type(id) is { } described)
        {
            return described.Name;
        }

        var label = TypeLabel(id);
        return label[(label.LastIndexOfAny(['.', '+']) + 1)..];
    }

    /// <summary>Whether the entity <paramref name="id"/> is drawn.</summary>
    /// <param name="id">The entity's ID.</param>
    public bool HasEntity(string id) => _drawn.Contains(id);

    /// <summary>
    /// A copy of the entity <paramref name="id"/>, or null when it isn't drawn: changing it changes nothing drawn, and
    /// <see cref="Change"/> changes the drawn one.
    /// </summary>
    /// <param name="id">The entity's ID.</param>
    public Entity? Entity(string id) => _entities.FirstOrDefault(entity => entity.Id == id) is { } entity ? Copy(entity) : null;

    /// <summary>
    /// Changes the drawn entity <paramref name="id"/>'s label, its data, or both, keeping its ID, kind and everything
    /// else, so the relationships to and from it still hold.
    /// </summary>
    /// <param name="id">The entity's ID.</param>
    /// <param name="label">Its new label; unchanged when null.</param>
    /// <param name="data">Its new data (a copy is kept); unchanged when null.</param>
    /// <returns>Whether it is drawn, so changed.</returns>
    public bool Change(string id, string? label = null, JsonObject? data = null)
    {
        if (_entities.FirstOrDefault(entity => entity.Id == id) is not { } entity)
        {
            return false;
        }

        entity.Label = label ?? entity.Label;
        entity.Data = data is null ? entity.Data : (JsonObject)data.DeepClone();
        return true;
    }

    /// <summary>
    /// Draws an entity of <paramref name="kind"/> with the confidence of what the container holds, unless one with its
    /// ID is drawn.
    /// </summary>
    /// <param name="id">Its ID.</param>
    /// <param name="kind">Its kind.</param>
    /// <param name="label">How it reads.</param>
    /// <param name="data">Its data.</param>
    /// <returns>Whether it drew it.</returns>
    public bool AddEntity(string id, string kind, string label, JsonObject data)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        if (!_drawn.Add(id))
        {
            return false;
        }

        _entities.Add(new Entity { Id = id, Kind = kind, Label = label, Data = data, Confidence = Confidence.Authoritative, Evidence = [] });
        return true;
    }

    /// <summary>
    /// Draws a relationship of <paramref name="kind"/> from <paramref name="from"/> to <paramref name="to"/> with the
    /// confidence of what the container holds; its ID is <see cref="DotnetDi.EdgeId"/>'s of both ends.
    /// </summary>
    /// <param name="kind">What it is.</param>
    /// <param name="from">The ID of the entity it starts at.</param>
    /// <param name="to">The ID of the entity it ends at.</param>
    /// <param name="data">Its data.</param>
    public void Link(string kind, string from, string to, JsonObject data) =>
        _relationships.Add(new Relationship { Id = DotnetDi.EdgeId(kind, from, to), Kind = kind, From = from, To = to, Data = data, Confidence = Confidence.Authoritative });

    /// <summary>
    /// Draws a relationship derived by the container's rules; <paramref name="discriminator"/> tells it apart from
    /// another of <paramref name="kind"/> between the same ends (<c>edge:&lt;kind&gt;:["&lt;from&gt;","&lt;to&gt;","&lt;discriminator&gt;"]</c>).
    /// </summary>
    /// <param name="kind">What it is.</param>
    /// <param name="from">The ID of the entity it starts at.</param>
    /// <param name="to">The ID of the entity it ends at.</param>
    /// <param name="discriminator">What tells it apart.</param>
    /// <param name="data">Its data.</param>
    public void Derive(string kind, string from, string to, string discriminator, JsonObject data) =>
        _relationships.Add(new Relationship { Id = DotnetDi.EdgeId(kind, from, to, discriminator), Kind = kind, From = from, To = to, Data = data, Confidence = Confidence.Derived });

    /// <summary>
    /// Removes the entity <paramref name="id"/>, every relationship to or from it, and the registration drawn as it, if
    /// it is one: a service no drawn registration registers any more serves no dependency drawn after. A service is
    /// removed with its registrations, which then feed no later stage, and one registered again starts afresh.
    /// </summary>
    /// <param name="id">The entity's ID.</param>
    public void Remove(string id)
    {
        // The entity, and, for a service, its registrations: each collection is filtered once.
        var removed = new HashSet<string>(StringComparer.Ordinal) { id };
        foreach (var registered in _registered.Where(registered => registered.Service == id))
        {
            removed.Add(registered.Id);
        }

        if (_ordinals.Remove(id))
        {
            foreach (var binding in _occurrences.Keys.Where(key => key.Service == id).ToList())
            {
                _occurrences.Remove(binding);
            }
        }

        _drawn.ExceptWith(removed);
        _entities.RemoveAll(entity => removed.Contains(entity.Id));
        _relationships.RemoveAll(relationship => removed.Contains(relationship.From) || removed.Contains(relationship.To));
        foreach (var registered in _registered.Where(registered => removed.Contains(registered.Id)))
        {
            if (_served.TryGetValue(registered.Service, out var count) && --count == 0)
            {
                _served.Remove(registered.Service);
            }
            else if (count > 0)
            {
                _served[registered.Service] = count;
            }
        }

        _registered.RemoveAll(registered => removed.Contains(registered.Id));
    }

    /// <summary>
    /// Draws <paramref name="registration"/> as the built-in draws each one of the collection: its service, unless it is
    /// drawn; the registration, identified by its service and what it binds it to (and its occurrence, when the service
    /// binds that again); and the service's link to it, whose <c>ordinal</c> is its place among the service's
    /// registrations. A registration whose key has no stable identity is listed in
    /// <c>metadata.unidentifiedKeyedRegistrations</c> instead.
    /// </summary>
    /// <param name="registration">The registration.</param>
    /// <returns>Its ID, when it is drawn.</returns>
    /// <exception cref="InvalidOperationException">Its key has an identity, but it binds its service to nothing.</exception>
    public string? Register(Registration registration)
    {
        ArgumentNullException.ThrowIfNull(registration);
        if (registration.Key is not { } key)
        {
            _unidentified.Add($"{registration.Service} keyed by {registration.KeyType ?? ""}");
            Metadata[DotnetDi.UnidentifiedKeyedRegistrations] = Strings(_unidentified);
            return null;
        }

        // What it binds its service to is checked first: one that binds it to nothing draws nothing, and counts for nothing.
        var (binds, shown) = registration switch
        {
            { Binding: DotnetDi.TypeBinding or DotnetDi.InstanceBinding, Implementation: { } implementation } => (implementation, TypeName(implementation)),
            { Binding: DotnetDi.FactoryBinding, Factory: { } factory } => (DotnetDi.FactoryPrefix + factory.Binds, factory.Shown),
            _ => throw new InvalidOperationException($"Unsupported service descriptor for {registration.Service}"),
        };
        var service = DotnetDi.ServiceId(registration.Service, key);
        var serviceName = TypeName(registration.Service);
        var ordinal = _ordinals.GetValueOrDefault(service);
        if (!HasEntity(service))
        {
            AddEntity(service, DotnetDi.ServiceKind, TypeLabel(registration.Service), new JsonObject { ["type"] = registration.Service, ["key"] = registration.KeyShown });
        }

        _ordinals[service] = ordinal + 1;
        var seen = _occurrences[(service, binds)] = _occurrences.GetValueOrDefault((service, binds)) + 1;
        var suffix = seen < DotnetDi.FirstNumberedOccurrence ? "" : $"{DotnetDi.Occurrence}{seen}";
        var id = $"{service}{DotnetDi.RegistrationInfix}{binds}{suffix}";
        var data = new JsonObject { ["lifetime"] = registration.Lifetime, ["keyed"] = registration.Keyed, ["registrationKind"] = registration.Binding };
        string label;
        if (registration.Binding == DotnetDi.FactoryBinding)
        {
            // A factory reads as its source names it, and the same one registered again by its occurrence, so a
            // service's factory registrations read apart.
            var factory = suffix.Length == 0 ? shown : $"{shown} {suffix}";
            data["factory"] = factory;
            label = $"{serviceName}: {factory}";
        }
        else
        {
            data["implementation"] = binds;
            label = $"{serviceName}: {shown}{suffix}";
        }

        AddEntity(id, DotnetDi.RegistrationKind, label, data);
        Link(DotnetDi.RegistrationRelationship, service, id, new JsonObject { ["ordinal"] = ordinal });
        _served[service] = _served.GetValueOrDefault(service) + 1;
        _registered.Add(new RegisteredService(id, service, registration));
        return id;
    }

    /// <summary>Draws the implementation type <paramref name="implementation"/> (once) and the registration <paramref name="registration"/>'s link to it.</summary>
    /// <param name="registration">The registration's ID.</param>
    /// <param name="implementation">The implementation type's ID.</param>
    public void Implementation(string registration, string implementation)
    {
        var id = DotnetDi.ImplementationId(implementation);
        AddEntity(id, DotnetDi.ImplementationKind, TypeLabel(implementation), new JsonObject { ["type"] = implementation });
        Link(DotnetDi.Implements, registration, id, []);
    }

    /// <summary>
    /// Whether the service <paramref name="id"/> is drawn and a drawn registration registers it, so it serves the
    /// dependencies that ask for it. A service a stage removed serves none.
    /// </summary>
    /// <param name="id">The service's ID.</param>
    public bool Serves(string id) => _served.ContainsKey(id) && HasEntity(id);

    /// <summary>
    /// The service the container resolves for <paramref name="parameter"/> among those drawn: its own type's, or, for a
    /// closed generic type, its generic type definition's. Null when no drawn service serves it, or its key has no
    /// stable identity.
    /// </summary>
    /// <param name="parameter">The constructor parameter.</param>
    public string? Dependency(ConstructorParameter parameter)
    {
        ArgumentNullException.ThrowIfNull(parameter);
        if (parameter.Key is not { } key)
        {
            return null;
        }

        return new[] { parameter.Type, parameter.Definition }
            .OfType<string>()
            .Select(candidate => DotnetDi.ServiceId(candidate, key))
            .FirstOrDefault(Serves);
    }

    /// <summary>
    /// The constructor the container calls to construct the type <paramref name="implementation"/>, by an approximation
    /// of its rule over the services drawn: the greediest public constructor whose every parameter is either served by a
    /// drawn service or has a default. Null when none can be called so, or the helper didn't read the type's
    /// constructors (it reads those of each closed type a type registration binds). It isn't an exact activation check:
    /// the container also injects an empty sequence for an <c>IEnumerable&lt;T&gt;</c> no registration serves, and
    /// resolves services the container itself adds, which this counts as unserved.
    /// </summary>
    /// <param name="implementation">The implementation type's ID.</param>
    public IReadOnlyList<ConstructorParameter>? Constructor(string implementation) =>
        Model.Type(implementation)?.Constructors?
            .OrderByDescending(parameters => parameters.Count)
            .FirstOrDefault(parameters => parameters.All(parameter => parameter.Optional || Dependency(parameter) is not null));

    /// <summary>
    /// Draws each dependency of the implementation <paramref name="id"/> (an <c>implementation:</c> entity) that
    /// <paramref name="parameters"/> ask for: a derived <c>dependsOn</c> relationship to the service the container
    /// resolves for each, identified by the parameter's name, never its position.
    /// </summary>
    /// <param name="id">The implementation's entity ID.</param>
    /// <param name="parameters">The parameters of the constructor the container calls.</param>
    public void Depend(string id, IEnumerable<ConstructorParameter> parameters)
    {
        ArgumentNullException.ThrowIfNull(parameters);
        foreach (var parameter in parameters)
        {
            if (Dependency(parameter) is not { } target)
            {
                continue;
            }

            // A dependency is its parameter's name, never its position, and its position is no part of it either:
            // inserting or reordering parameters adds, removes or changes no other dependency.
            var discriminator = parameter.Name ?? parameter.Position.ToString(System.Globalization.CultureInfo.InvariantCulture);
            var data = new JsonObject { ["parameter"] = parameter.Name, ["collection"] = parameter.Collection, ["optional"] = parameter.Optional };
            Derive(DotnetDi.DependsOn, id, target, discriminator, data);
        }
    }

    /// <summary>
    /// The closed implementation types the container constructs for the drawn type registrations: each type's ID by its
    /// <c>implementation:</c> ID, in ID order.
    /// </summary>
    public IReadOnlyList<KeyValuePair<string, string>> Constructed()
    {
        var constructed = new SortedDictionary<string, string>(StringComparer.Ordinal);
        foreach (var registered in _registered)
        {
            if (registered.Registration.Constructed is { } implementation && Model.Type(implementation) is { OpenGeneric: false })
            {
                constructed.TryAdd(DotnetDi.ImplementationId(implementation), implementation);
            }
        }

        return [.. constructed];
    }

    /// <summary>
    /// The extraction the stages drew: an <c>architecture/v0</c> one, its entities and relationships in ID order, with its
    /// metadata, declaring the <c>dependency-injection/v0</c> vocabulary.
    /// </summary>
    public Extraction ToExtraction() => new()
    {
        ProtocolVersion = Contract.ProtocolVersion,
        Schema = DotnetDi.Schema,
        Vocabularies = [DotnetDi.Vocabulary],
        Entities = [.. _entities.OrderBy(entity => entity.Id, StringComparer.Ordinal).Select(Copy)],
        // A relationship drawn again (an extension's link before the stage that draws the same one) is drawn once: the first.
        Relationships =
        [
            .. _relationships
                .DistinctBy(relationship => relationship.Id, StringComparer.Ordinal)
                .OrderBy(relationship => relationship.Id, StringComparer.Ordinal)
                .Select(Copy),
        ],
        Metadata = (JsonObject)Metadata.DeepClone(),
    };

    /// <summary><paramref name="items"/> as a JSON array of strings.</summary>
    internal static JsonArray Strings(IEnumerable<string> items) => new([.. items.Select(item => JsonValue.Create(item))]);

    private static T Copy<T>(T item) => JsonSerializer.Deserialize<T>(JsonSerializer.SerializeToUtf8Bytes(item))!;
}

/// <summary>A registration drawn into the extraction: its ID, its service's ID and the registration it was drawn from.</summary>
/// <param name="Id">The registration entity's ID.</param>
/// <param name="Service">The service entity's ID.</param>
/// <param name="Registration">What was drawn.</param>
public sealed record RegisteredService(string Id, string Service, Registration Registration);

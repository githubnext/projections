// The fact kinds the .NET helper gathers for the C# libraries (docs/contracts/facts.md): `di.` for dependency
// injection (`dotnet-di`), `efcore.` for EF Core's relational and entity models (`efcore-schema`), and `api.` for a
// C# project's public API (`dotnet-public-api`). Each is published at `facts/<kind>/v0.json` and is experimental until
// its library's Defaults redraw the built-in from it.
import Type from 'typebox'
import {schemaUrl} from '../constants.js'
import {NonEmpty} from './documents.js'
import {annotated, define, Dictionary} from './support.js'
import {FactId, factKind} from './facts.js'

const Text = (description: string) => annotated(NonEmpty, {description})
const Names = (description: string) => Type.Array(NonEmpty, {description})
const Optional = <T extends Parameters<typeof Type.Optional>[0]>(schema: T) => Type.Optional(schema)
const reference = (description: string) => annotated(FactId, {description})

/** An attribute argument as a typed constant: its type's ID and its value. */
export const ConstantSchema = define(
  'facts/di.type',
  'constant',
  Type.Object(
    {
      type: Text("The constant's type, by its ID (`System.Private.CoreLib:System.String`), as the argument declares it."),
      value: Type.Unsafe<unknown>({
        description:
          "The constant's value: a string, number or boolean as it is; an enum by its member's name (`Scoped`); a `System.Type` by its ID; an array as its items, each a constant; `NaN` and the infinities of a floating-point type as .NET writes them (`NaN`, `Infinity`, `-Infinity`); null for null.",
      }),
    },
    {
      additionalProperties: false,
      description: 'A typed constant: an attribute argument as its type and its value, so a convention can match on either.',
    },
  ),
)

/** A constructor parameter of a type the container constructs. */
export const ParameterSchema = define(
  'facts/di.type',
  'parameter',
  Type.Object(
    {
      name: Optional(Text("The parameter's name.")),
      position: Type.Integer({minimum: 0, description: "The parameter's position, from 0."}),
      optional: Type.Boolean({description: 'Whether it has a default value, so the container calls the constructor without it.'}),
      key: Optional(
        Text("The key it asks for (`[FromKeyedServices]`): `unkeyed`, or a key's identity. Absent when its key has no stable identity."),
      ),
      type: Text("The type it asks for, by its ID: a sequence's element type for an `IEnumerable<T>`."),
      definition: Optional(Text('The generic type definition of a closed generic `type`, which an open generic registration serves.')),
      collection: Type.Boolean({description: 'Whether it is an `IEnumerable<T>`, which every registration of `T` serves.'}),
    },
    {additionalProperties: false, description: 'What a constructor parameter asks the container for.'},
  ),
)

/** A factory binding's factory, named by its source. */
export const FactorySchema = define(
  'facts/di.registration',
  'factory',
  Type.Object(
    {
      binds: Text("The factory's identity, from its source (`Fixture:Fixture.Composition::Services:lambda`)."),
      shown: Text('How the factory reads (`lambda in Composition.Services`).'),
    },
    {additionalProperties: false, description: "A factory binding's factory, named by its source, never by a name the compiler makes up."},
  ),
)

/** An attribute declared on a type, as its data. */
export const AttributeSchema = define(
  'facts/di.type',
  'attributeData',
  Type.Object(
    {
      type: Text("The attribute's type, by its ID."),
      arguments: Type.Array(ConstantSchema, {description: "Its constructor's arguments, in order."}),
      named: Dictionary(ConstantSchema, {description: 'Its named arguments, by name.'}),
    },
    {additionalProperties: false, description: 'An attribute declared on the type, as its data: reading it never runs its constructor.'},
  ),
)

/** `di.registration`: one registration of the service collection. */
export const DiRegistrationSchema = factKind(
  'di.registration',
  {
    description:
      "One registration of the application's service collection, as the container holds it: its service, lifetime and key, and what it binds the service to. Its ID (`registration:3`) is its position in the collection, from 0.",
    stability: 'experimental',
    id: true,
  },
  {
    index: Type.Integer({minimum: 0, description: "The registration's position in the collection, from 0."}),
    service: reference("The service type, by its `di.type`'s ID."),
    lifetime: Text('`Singleton`, `Scoped` or `Transient`, as the container names it.'),
    keyed: Type.Boolean({description: 'Whether it was registered with a key (`AddKeyedSingleton`), even `null`.'}),
    key: Optional(
      Text(
        "The key's identity: `unkeyed`, or a keyed registration's (`System.Private.CoreLib:System.String:blue`). Absent when the key has none that is stable across runs, such as an object compared by reference.",
      ),
    ),
    keyLabel: Optional(Text('How C# writes a keyed registration\'s key (`"blue"`, `42L`, `typeof(Gateway)`), when it has an identity.')),
    keyType: Optional(Text('The type of a key without an identity, by its ID.')),
    binding: Optional(
      Type.Enum(['type', 'instance', 'factory'], {
        description: 'What it binds its service to, when its key has an identity: an implementation type, an instance, or a factory.',
      }),
    ),
    implementation: Optional(
      reference("A type binding's implementation type, or an instance binding's instance's type, by its `di.type`'s ID."),
    ),
    factory: Optional(
      annotated(FactorySchema, {description: "A factory binding's factory, named by its source, never by a name the compiler makes up."}),
    ),
  },
)

/** `di.type`: a type the service collection names. */
export const DiTypeSchema = factKind(
  'di.type',
  {
    description:
      "A type the service collection names: how it reads, where it is declared, what it derives from and implements, its attributes and, for one the container constructs, its public constructors. Its ID is its assembly's simple name and full name (`Fixture:Fixture.Message`), a closed generic type's arguments in brackets.",
    stability: 'experimental',
    id: true,
  },
  {
    label: Text('The type as .NET writes it (`Fixture.Repository`1[T]`).'),
    name: Text('Its own name (`Repository`1`).'),
    namespace: Optional(Text('Its namespace.')),
    assembly: Text("Its assembly's simple name."),
    openGeneric: Type.Boolean({description: 'Whether it has unbound generic parameters, so the container constructs it only once closed.'}),
    baseTypes: Names('Its base types, nearest first, without `System.Object`, by their IDs.'),
    interfaces: Names('The interfaces it implements, by their IDs, in ID order.'),
    attributes: Type.Array(AttributeSchema, {description: 'The attributes declared on it.'}),
    constructors: Optional(
      Type.Array(Type.Array(ParameterSchema), {
        description: "Its public constructors' parameters, in declaration order, for a type the container constructs.",
      }),
    ),
  },
)

/** The relational model's kinds share a table and a name. */
const relational = {
  table: reference("The table it belongs to, by its `efcore.table`'s ID."),
  name: Text('Its name in the database.'),
}

/** `efcore.table`: a table of the relational model. */
export const EfCoreTableSchema = factKind(
  'efcore.table',
  {
    description:
      'A table of the application\'s relational model, as EF Core maps it. Its ID is `table:` and its schema and name as JSON (`table:["dbo","Orders"]`).',
    stability: 'experimental',
    id: true,
  },
  {
    name: Text("The table's name."),
    schema: Optional(Type.String({description: "The table's schema, when it has one, as EF Core gives it."})),
    comment: Optional(Type.String({description: "The table's comment."})),
  },
)

/** `efcore.column`: a column of a table. */
export const EfCoreColumnSchema = factKind(
  'efcore.column',
  {
    description: 'A column of a table, with what EF Core knows of its store type, facets, default and computation.',
    stability: 'experimental',
    id: true,
  },
  {
    ...relational,
    storeType: Text("The column's store type, the database's own type name (`nvarchar(100)`)."),
    nullable: Type.Boolean({description: 'Whether it may hold null.'}),
    maxLength: Optional(Type.Integer({description: 'Its maximum length.'})),
    precision: Optional(Type.Integer({description: 'Its precision.'})),
    scale: Optional(Type.Integer({description: 'Its scale.'})),
    unicode: Optional(Type.Boolean({description: 'Whether it holds Unicode text.'})),
    fixedLength: Optional(Type.Boolean({description: 'Whether its length is fixed.'})),
    defaultValue: Optional(Type.String({description: 'Its default value, as invariant text.'})),
    defaultValueSql: Optional(Type.String({description: 'Its default, as SQL.'})),
    computedColumnSql: Optional(Type.String({description: 'Its computation, as SQL.'})),
    stored: Optional(Type.Boolean({description: 'Whether its computed value is stored.'})),
    collation: Optional(Type.String({description: 'Its collation.'})),
    comment: Optional(Type.String({description: 'Its comment.'})),
    valueGeneration: Names('How the properties mapped to it generate values (`Never`, `OnAdd`), in ordinal order, each once.'),
  },
)

/** `efcore.key`: a primary or unique key of a table. */
export const EfCoreKeySchema = factKind(
  'efcore.key',
  {description: "A table's primary key or one of its unique constraints.", stability: 'experimental', id: true},
  {
    ...relational,
    primary: Type.Boolean({description: "Whether it is the table's primary key."}),
    columns: Names('Its columns, by name, in order.'),
  },
)

/** `efcore.index`: an index of a table. */
export const EfCoreIndexSchema = factKind(
  'efcore.index',
  {description: 'An index of a table.', stability: 'experimental', id: true},
  {
    ...relational,
    columns: Names('Its columns, by name, in order.'),
    unique: Type.Boolean({description: 'Whether it is unique.'}),
    filter: Optional(Type.String({description: 'Its filter, as SQL.'})),
    descending: Optional(
      Type.Array(Type.Boolean(), {description: "Each column's sort order, `true` for descending; absent when every column is ascending."}),
    ),
  },
)

/** `efcore.check-constraint`: a check constraint of a table. */
export const EfCoreCheckConstraintSchema = factKind(
  'efcore.check-constraint',
  {description: 'A check constraint of a table.', stability: 'experimental', id: true},
  {...relational, sql: Optional(Type.String({description: 'What it checks, as SQL.'}))},
)

/** `efcore.foreign-key`: a foreign key constraint between tables. */
export const EfCoreForeignKeySchema = factKind(
  'efcore.foreign-key',
  {description: "A foreign key constraint of a table, referring to a principal table's columns.", stability: 'experimental', id: true},
  {
    ...relational,
    principalTable: reference("The table it refers to, by its `efcore.table`'s ID."),
    columns: Names('Its columns, by name, in order.'),
    principalColumns: Names("The principal table's columns it refers to, by name, in order."),
    onDelete: Text('What deleting a principal row does (`Cascade`, `SetNull`, `NoAction`, …), as EF Core names it.'),
  },
)

/** `efcore.entity`: an entity type of the EF Core model. */
export const EfCoreEntitySchema = factKind(
  'efcore.entity',
  {
    description:
      "An entity type of the application's EF Core model, and the tables it maps to. Its ID is `entity:` and its name in the model, which a shared-type entity's CLR type wouldn't make unique.",
    stability: 'experimental',
    id: true,
  },
  {
    clrType: Text("The entity's CLR type, by its full name."),
    name: Text("The entity type's name in the model."),
    tables: Type.Array(reference("A table, by its `efcore.table`'s ID."), {
      description:
        'The tables it maps to, by their IDs, in ID order: more than one when it is split or inherits a table, none when it maps to a view or nothing.',
    }),
  },
)

/** `efcore.property`: a property of an entity type. */
export const EfCorePropertySchema = factKind(
  'efcore.property',
  {
    description:
      'A property of an entity type, and the columns it maps to. Its ID is `property:` and its entity type\'s name and its own as JSON (`property:["Fixture.Order","Total"]`).',
    stability: 'experimental',
    id: true,
  },
  {
    entity: reference("The entity type it belongs to, by its `efcore.entity`'s ID."),
    name: Text("The property's name."),
    clrType: Text("The property's CLR type, by its full name."),
    columns: Type.Array(reference("A column, by its `efcore.column`'s ID."), {
      description: 'The columns it maps to, by their IDs, in ID order: one per table its entity maps to, none when it maps to no column.',
    }),
  },
)

/** `api.assembly`: the assembly whose public API was read. */
export const ApiAssemblySchema = factKind(
  'api.assembly',
  {
    description: 'The assembly a C# project compiles, whose public API was read. Its ID is `api:` and its name.',
    stability: 'experimental',
    id: true,
  },
  {name: Text("The assembly's name.")},
)

/** `api.symbol`: a symbol of the public API. */
export const ApiSymbolSchema = factKind(
  'api.symbol',
  {
    description:
      "A public or protected symbol of the assembly: a type or a member, with its signature and contract. Its ID is `api:`, its assembly's name and its documentation comment ID (`api:Fixture:M:Fixture.Greeter.Greet(System.String)`). Where it is written is its `source.location` facts.",
    stability: 'experimental',
    id: true,
  },
  {
    symbol: Type.Enum(['type', 'method', 'property', 'field', 'event'], {description: 'What kind of symbol it is.'}),
    name: Text('Its metadata name (`PublicApi`1`, `#ctor`).'),
    parent: reference('What contains it: its assembly or its type, by its ID.'),
    signature: Text('Its signature, as C# declares it.'),
    contract: Type.Unsafe<Record<string, unknown>>({
      $ref: `${schemaUrl('api', 0)}#/$defs/contract`,
      description: "Its contract: `api/v0`'s, which the drawn symbol's data holds.",
    }),
  },
)

/** Every .NET fact kind's published document. */
export const dotnetFactsSchemaDocuments = [
  {name: 'facts/di.registration', title: 'Projections fact: di.registration', schema: DiRegistrationSchema},
  {name: 'facts/di.type', title: 'Projections fact: di.type', schema: DiTypeSchema},
  {name: 'facts/efcore.table', title: 'Projections fact: efcore.table', schema: EfCoreTableSchema},
  {name: 'facts/efcore.column', title: 'Projections fact: efcore.column', schema: EfCoreColumnSchema},
  {name: 'facts/efcore.key', title: 'Projections fact: efcore.key', schema: EfCoreKeySchema},
  {name: 'facts/efcore.index', title: 'Projections fact: efcore.index', schema: EfCoreIndexSchema},
  {name: 'facts/efcore.check-constraint', title: 'Projections fact: efcore.check-constraint', schema: EfCoreCheckConstraintSchema},
  {name: 'facts/efcore.foreign-key', title: 'Projections fact: efcore.foreign-key', schema: EfCoreForeignKeySchema},
  {name: 'facts/efcore.entity', title: 'Projections fact: efcore.entity', schema: EfCoreEntitySchema},
  {name: 'facts/efcore.property', title: 'Projections fact: efcore.property', schema: EfCorePropertySchema},
  {name: 'facts/api.assembly', title: 'Projections fact: api.assembly', schema: ApiAssemblySchema},
  {name: 'facts/api.symbol', title: 'Projections fact: api.symbol', schema: ApiSymbolSchema},
]

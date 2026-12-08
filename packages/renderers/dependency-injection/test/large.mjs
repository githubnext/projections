/**
 * A large NestJS-shaped container pair, generated rather than committed: `modules` application modules of
 * `perModule` providers each (a service, its registration and its class, so about three entities a provider), every
 * class injecting up to three providers of the tiers below it and, as real applications do, often one of a few shared
 * core providers (`hubs`: configuration, logging, a database client) that hundreds of classes inject; and `changes`
 * changes spread across the container (lifetimes, implementations swapped, providers added and removed, dependencies
 * added, a shared provider injected where it wasn't). The defaults are about 4,500 entities with about 200 changed
 * registrations, the size of a real application's container that once took the renderer minutes to paint.
 * Deterministic: the same arguments give the same pair.
 */
export function largePair({modules = 30, perModule = 50, changes = 300, hubs = 3, seed = 1} = {}) {
  let state = seed >>> 0
  // A small linear congruential generator, so the pair never depends on Math.random.
  const random = () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0
    return state / 2 ** 32
  }
  const pick = items => items[Math.floor(random() * items.length)]
  const tiers = ['Controller', 'Service', 'Handler', 'Repository', 'Client']

  const providers = []
  for (let module = 0; module < modules; module++) {
    const moduleName = `Feature${String(module).padStart(2, '0')}Module`
    for (let index = 0; index < perModule; index++) {
      const tier = index % tiers.length
      const name = `Feature${String(module).padStart(2, '0')}${tiers[tier]}${String(index).padStart(3, '0')}`
      providers.push({module: moduleName, name, tier, implementation: name, lifetime: 'singleton', dependencies: []})
    }
  }
  const core = Array.from({length: hubs}, (_, index) => ({
    module: 'CoreModule',
    name: `CoreShared${String(index).padStart(2, '0')}`,
    tier: tiers.length,
    implementation: `CoreShared${String(index).padStart(2, '0')}`,
    lifetime: 'singleton',
    dependencies: [],
  }))
  const below = tier => providers.filter(provider => provider.tier > tier)
  const byTier = tiers.map((_, tier) => below(tier))
  for (const provider of providers) {
    for (const hub of core) if (random() < 0.3) provider.dependencies.push(hub.name)
    const candidates = byTier[provider.tier]
    if (!candidates.length) continue
    const count = Math.floor(random() * 4)
    for (let index = 0; index < count; index++) {
      // Mostly its own module's providers, sometimes another's.
      const local = candidates.filter(candidate => candidate.module === provider.module)
      const target = random() < 0.8 && local.length ? pick(local) : pick(candidates)
      if (!provider.dependencies.includes(target.name)) provider.dependencies.push(target.name)
    }
  }

  providers.push(...core)
  const before = providers.map(provider => ({...provider, dependencies: [...provider.dependencies]}))
  const after = before.map(provider => ({...provider, dependencies: [...provider.dependencies]}))
  const kinds = ['lifetime', 'implementation', 'dependency', 'added', 'removed', 'shared', 'shared', 'shared']
  const touched = new Set()
  for (let change = 0; change < changes; change++) {
    const kind = kinds[change % kinds.length]
    if (kind === 'added') {
      const anchor = pick(after)
      after.push({
        ...anchor,
        name: `${anchor.name}Next${change}`,
        implementation: `${anchor.name}Next${change}`,
        dependencies: anchor.dependencies.slice(0, 1),
      })
      continue
    }
    let target = pick(after)
    while (touched.has(target.name) || target.module === 'CoreModule') target = pick(after)
    touched.add(target.name)
    if (kind === 'shared') {
      const hub = core.find(candidate => !target.dependencies.includes(candidate.name))
      if (hub) target.dependencies.push(hub.name)
      else target.lifetime = 'scoped'
    } else if (kind === 'lifetime') target.lifetime = 'scoped'
    else if (kind === 'implementation') target.implementation = `${target.name}V2`
    else if (kind === 'dependency') {
      const candidate = byTier[target.tier]?.length ? pick(byTier[target.tier]) : undefined
      if (candidate && !target.dependencies.includes(candidate.name)) target.dependencies.push(candidate.name)
      else target.lifetime = 'scoped'
    } else after.splice(after.indexOf(target), 1)
  }
  return {before: extraction(before), after: extraction(after)}
}

function extraction(providers) {
  const present = new Map(providers.map(provider => [provider.name, provider]))
  const serviceId = provider => `service:${provider.module}:class:${provider.name}`
  const entities = [],
    relationships = []
  const modules = [...new Set(providers.map(provider => provider.module))]
  entities.push({id: 'module:AppModule', kind: 'module', label: 'AppModule', data: {global: false, origin: 'application', root: true}})
  for (const module of modules) {
    entities.push({id: `module:${module}`, kind: 'module', label: module, data: {global: false, origin: 'application', root: false}})
    relationships.push({id: `module:AppModule:imports:${module}`, kind: 'imports', from: 'module:AppModule', to: `module:${module}`})
  }
  for (const provider of providers) {
    const service = serviceId(provider),
      registration = `${service}:registration`,
      implementation = `implementation:${provider.module}:class:${provider.name}`
    const role = provider.tier === 0 ? 'controller' : 'provider'
    entities.push(
      {
        id: service,
        kind: 'service',
        label: provider.name,
        data: {token: `class:${provider.name}`, tokenKind: 'class', module: provider.module, exported: false},
      },
      {
        id: registration,
        kind: 'registration',
        label: `${provider.name} (${provider.module})`,
        data: {
          lifetime: provider.lifetime,
          scope: provider.lifetime === 'scoped' ? 'REQUEST' : 'DEFAULT',
          ordinal: 0,
          registrationKind: 'class',
          module: provider.module,
          exported: false,
          role,
          origin: 'application',
          implementation: provider.implementation,
        },
      },
      {id: implementation, kind: 'implementation', label: provider.implementation, data: {type: provider.implementation}},
    )
    relationships.push(
      {id: `module:${provider.module}:provides:${registration}`, kind: 'provides', from: `module:${provider.module}`, to: registration},
      {id: `${registration}:binds`, kind: 'registration', from: service, to: registration},
      {id: `${registration}:implements`, kind: 'implements', from: registration, to: implementation},
    )
    provider.dependencies.forEach((name, position) => {
      const target = present.get(name)
      if (!target) return
      relationships.push({
        id: `${implementation}:dependsOn:constructor:${position}:${name}`,
        kind: 'dependsOn',
        from: implementation,
        to: serviceId(target),
        label: name,
        data: {injection: 'constructor', optional: false, collection: false, parameter: name, position, token: `class:${name}`},
        confidence: 'authoritative',
      })
    })
  }
  return {protocolVersion: 0, schema: 'architecture/v0', vocabularies: ['dependency-injection/v0'], entities, relationships}
}

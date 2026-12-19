import ts from 'typescript'
import type {Entity, Json} from '../types.js'
import {child, evidence, id, type Project} from './model.js'
import {apiKind, facts, type Renderer} from './contracts.js'
import {declares, getterOnly, hasModifier, memberName, privateMember} from './symbols.js'
import {signatureDeclaration} from './text.js'
import {annotation} from './written.js'

interface Member {
  symbol: ts.Symbol
  static: boolean
}

/** Where `MemberNodes` draws each member of an export: its entity, and the symbol it is, if it is one. */
export type MemberSink = (exportId: string, member: Entity, symbol: ts.Symbol | undefined) => void

/** The ID of the `contains` relationship from an export to its member. */
export const containsId = (exportId: string, memberId: string): string => `${id('contains')}:${exportId}:${memberId}`

/** The members of an exported class or interface, collected as `contains` children of its export. */
export class MemberNodes {
  private readonly project: Project
  private readonly checker: ts.TypeChecker
  private readonly render: Renderer
  private readonly sink: MemberSink

  constructor(project: Project, checker: ts.TypeChecker, render: Renderer, sink: MemberSink) {
    this.project = project
    this.checker = checker
    this.render = render
    this.sink = sink
  }

  /** Adds every public member of `symbol`'s declared type (and any merged value or constructor side). */
  add(exportId: string, symbol: ts.Symbol, declaration: ts.Declaration, declared: ts.Type): void {
    const isClass = Boolean(symbol.flags & ts.SymbolFlags.Class)
    const isInterface = Boolean(symbol.flags & ts.SymbolFlags.Interface)
    const structuredType = isClass || isInterface
    const members: Member[] = structuredType
      ? declared.getProperties().map(member => ({symbol: member, static: false}))
      : declared.getProperties().map(member => ({symbol: member, static: true}))
    if (isClass || (isInterface && Boolean(symbol.flags & ts.SymbolFlags.Value))) {
      const value = this.checker.getTypeOfSymbolAtLocation(symbol, declaration)
      members.push(
        ...value
          .getProperties()
          .filter(member => !isClass || member.name !== 'prototype')
          .map(member => ({symbol: member, static: true})),
      )
      this.constructors(exportId, declaration, value)
      if (!isClass) {
        const valueCalls = value.getCallSignatures()
        if (valueCalls.length) {
          this.node(exportId, child(exportId, 'static', 'call'), undefined, {
            label: 'call',
            data: {
              signature: valueCalls.map(call => `static ${this.render.signature(call)}`).join('; '),
              contract: facts({
                ...apiKind('call'),
                static: true,
                signatures: valueCalls.map(call => this.render.signatureFact(call)),
              }),
            },
            evidence: evidence(this.project, declaration),
          })
        }
      }
    }
    // Distinct unique symbols may share a name (`key` in two modules); the later ones are numbered in declaration order.
    const named = new Map<string, number>()
    for (const member of members) {
      if (privateMember(member.symbol)) continue
      const name = memberName(member.symbol)
      const side = member.static ? 'static' : 'instance'
      const count = (named.get(`${side} ${name}`) ?? 0) + 1
      named.set(`${side} ${name}`, count)
      const at = member.symbol.valueDeclaration ?? member.symbol.declarations?.[0] ?? declaration
      const memberId = child(exportId, side, count > 1 ? `${name} #${count}` : name)
      this.node(exportId, memberId, member.symbol, {
        label: name,
        data: {
          signature: `${member.static ? 'static ' : ''}${this.render.member(member.symbol)}`,
          contract: this.contract(member, declaration),
        },
        evidence: evidence(this.project, at, declaration),
      })
    }
    for (const index of this.checker.getIndexInfosOfType(declared)) this.index(exportId, declaration, index)
    const signatureGroups = structuredType
      ? ([
          ['call', declared.getCallSignatures()],
          ['construct', declared.getConstructSignatures()],
        ] as const)
      : ([['construct', declared.getConstructSignatures()]] as const)
    for (const [kind, signatures] of signatureGroups) {
      if (!signatures.length) continue
      this.node(exportId, child(exportId, kind), undefined, {
        label: kind,
        data: {
          signature: signatures.map(call => `${kind === 'construct' ? 'new ' : ''}${this.render.signature(call)}`).join('; '),
          contract: {...apiKind(kind), signatures: signatures.map(call => this.render.signatureFact(call))},
        },
        evidence: evidence(this.project, declaration),
      })
    }
  }

  private node(
    exportId: string,
    memberId: string,
    symbol: ts.Symbol | undefined,
    entity: Pick<Entity, 'label' | 'data' | 'evidence'>,
  ): void {
    this.sink(exportId, {id: memberId, kind: 'member', ...entity, confidence: 'authoritative'}, symbol)
  }

  private constructors(exportId: string, declaration: ts.Declaration, constructor: ts.Type): void {
    const constructors = constructor.getConstructSignatures().filter(call => {
      const at = signatureDeclaration(call)
      return !at || !declares(at, ts.SyntaxKind.PrivateKeyword)
    })
    if (!constructors.length) return
    const isProtected = (call: ts.Signature): boolean => {
      const at = signatureDeclaration(call)
      return at !== undefined && declares(at, ts.SyntaxKind.ProtectedKeyword)
    }
    this.node(exportId, child(exportId, 'constructor'), undefined, {
      label: 'constructor',
      data: {
        signature: constructors.map(call => `${isProtected(call) ? 'protected ' : ''}new ${this.render.signature(call)}`).join('; '),
        contract: facts({
          ...apiKind('constructor'),
          visibility: constructors.some(isProtected) ? 'protected' : 'public',
          signatures: constructors.map(call => this.render.signatureFact(call)),
        }),
      },
      evidence: evidence(this.project, declaration),
    })
  }

  private contract(member: Member, declaration: ts.Declaration): Json {
    const at = member.symbol.valueDeclaration ?? member.symbol.declarations?.[0] ?? declaration
    const value = this.checker.getTypeOfSymbolAtLocation(member.symbol, at)
    return this.render.within(at, () => this.facts(member, value))
  }

  private facts(member: Member, value: ts.Type): Json {
    const common = {
      optional: Boolean(member.symbol.flags & ts.SymbolFlags.Optional),
      static: member.static,
      abstract: hasModifier(member.symbol, ts.SyntaxKind.AbstractKeyword),
      visibility: hasModifier(member.symbol, ts.SyntaxKind.ProtectedKeyword) ? 'protected' : 'public',
    }
    return member.symbol.flags & ts.SymbolFlags.Method && value.getCallSignatures().length
      ? facts({...apiKind('method'), ...common, signatures: value.getCallSignatures().map(call => this.render.signatureFact(call))})
      : facts({
          ...apiKind('property'),
          ...common,
          readonly: Boolean(hasModifier(member.symbol, ts.SyntaxKind.ReadonlyKeyword) || getterOnly(member.symbol)),
          type: this.render.fact(value, undefined, annotation(member.symbol.valueDeclaration)),
        })
  }

  private index(exportId: string, declaration: ts.Declaration, index: ts.IndexInfo): void {
    // An inherited index signature is declared in its base, where an unresolved type in it is written.
    this.render.within(index.declaration, () => this.indexNode(exportId, declaration, index))
  }

  private indexNode(exportId: string, declaration: ts.Declaration, index: ts.IndexInfo): void {
    const key = this.render.type(index.keyType)
    this.node(exportId, child(exportId, 'index', key), undefined, {
      label: `[${key}]`,
      data: {
        signature: `${index.isReadonly ? 'readonly ' : ''}[key: ${key}]: ${this.render.type(index.type)}`,
        contract: facts({
          ...apiKind('index'),
          readonly: index.isReadonly,
          type: this.render.fact(index.type),
          // An index signature is read with a key: its one parameter.
          signatures: [
            {
              parameters: [{name: 'key', type: this.render.textFact(key), optional: false, variadic: false, passing: 'value'}],
              returns: this.render.fact(index.type),
            },
          ],
        }),
      },
      evidence: evidence(this.project, declaration),
    })
  }
}

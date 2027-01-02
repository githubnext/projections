/// A named step of an extractor, over a context of the extractor's own type: a built-in's default pipeline is its
/// stages, which a team's extractor can add to, replace or remove by name. A stage may say what it requires of earlier
/// stages and what it promises later ones as ``Guarantee``s (decision 0231): it ``needs(_:)`` one an earlier stage
/// ``gives(_:)``, rather than relying on the order or names of the stages.
public struct Stage<Context> {
    /// The stage's name, unique in its pipeline.
    public let name: String
    private let body: (inout Context) throws -> Void
    /// The guarantees it gives the stages after it, with their checks.
    private(set) var guarantees: [Guarantee<Context>] = []
    /// The values of the guarantees it needs a stage before it to give, in the order it declares them.
    public private(set) var needed: [String] = []

    /// The stage `name`, which runs `body` on the context.
    public init(_ name: String, _ body: @escaping (inout Context) throws -> Void) {
        self.name = name
        self.body = body
    }

    /// The values of the guarantees it gives, in the order it declares them.
    public var given: [String] {
        guarantees.map(\.value)
    }

    /// This stage, giving `guarantees` to the stages after it.
    public func gives(_ guarantees: Guarantee<Context>...) -> Stage {
        var stage = self
        stage.guarantees += guarantees
        return stage
    }

    /// This stage, needing a stage before it to give each of `guarantees`.
    public func needs(_ guarantees: Guarantee<Context>...) -> Stage {
        var stage = self
        stage.needed += guarantees.map(\.value)
        return stage
    }

    /// Runs the stage on `context`, then checks each guarantee it gives that has a check. A library that runs its
    /// stages itself, rather than through ``Pipeline/run(_:)``, runs each with this, so their checks run.
    ///
    /// - Throws: What the stage throws, or ``ProtocolError``, with the SDK contract's words, naming the stage and the
    ///   guarantee, when a check finds a guarantee it gives doesn't hold once it has run.
    public func run(_ context: inout Context) throws {
        try body(&context)
        try gave(context)
    }

    /// Runs the stage's body alone on `context`.
    func runBody(_ context: inout Context) throws {
        try body(&context)
    }

    /// Checks each guarantee it gives that has a check, once it has run over `context`.
    func gave(_ context: Context) throws {
        for guarantee in guarantees where !guarantee.holds(context) {
            throw ProtocolError(
                Words.say(Messages.guaranteeBroken, ["stage": name, "guarantee": guarantee.value])
            )
        }
    }

    /// Whether it gives the guarantee whose value is `value`.
    func gives(value: String) -> Bool {
        guarantees.contains { $0.value == value }
    }

    /// This stage, in place of `replaced`: each guarantee it gives without a check keeps every check `replaced`
    /// declares of it, all of which must hold, so a wrapper that skips the stage it wraps is still found out.
    ///
    /// - Throws: ``ProtocolError`` when it doesn't give each guarantee `replaced` gave.
    func keeping(_ replaced: Stage) throws -> Stage {
        if let dropped = replaced.guarantees.first(where: { !gives(value: $0.value) }) {
            throw ProtocolError(
                Words.say(
                    Messages.guaranteeDropped,
                    ["stage": name, "replaced": replaced.name, "guarantee": dropped.value]
                )
            )
        }
        var stage = self
        stage.guarantees = guarantees.map { given in
            guard given.checks.isEmpty else { return given }
            let kept = replaced.guarantees.filter { $0.value == given.value }.flatMap(\.checks)
            return Guarantee(value: given.value, checks: kept)
        }
        return stage
    }
}

/// Stages run in order over one context, each named once. Composing one (``before(_:_:)``, ``after(_:_:)``,
/// ``replacing(_:with:)``, ``without(_:)``) returns a new pipeline, and one that names a stage it doesn't have, or
/// would have two stages with one name, fails before any stage runs. One in which a stage needs a guarantee no stage
/// before it gives fails when it is checked (``check()``) or run, before any stage runs, so a composition may add the
/// stage that gives it later. A stage's error is a ``StageError`` naming it, which a failure's summary says.
public struct Pipeline<Context> {
    /// The stages, in the order they run.
    public let stages: [Stage<Context>]

    /// The pipeline of `stages`, in order.
    ///
    /// - Throws: ``ProtocolError`` when two stages have one name.
    public init(_ stages: [Stage<Context>]) throws {
        try Pipeline.unique(stages)
        self.stages = stages
    }

    /// Throws ``ProtocolError`` when two of `stages` have one name.
    private static func unique(_ stages: [Stage<Context>]) throws {
        var seen = Set<ExactString>()
        for stage in stages where !seen.insert(ExactString(stage.name)).inserted {
            throw ProtocolError(
                Words.say(
                    Messages.stageDuplicate,
                    ["name": stage.name, "stages": stages.map(\.name).joined(separator: ", ")]
                )
            )
        }
    }

    /// The stages' names, in order.
    public var names: [String] {
        stages.map(\.name)
    }

    /// This pipeline with `added` before the stage `name`.
    ///
    /// - Throws: ``ProtocolError`` when it has no stage `name`, or a stage added has a name it has.
    public func before(_ name: String, _ added: Stage<Context>...) throws -> Pipeline {
        try before(name, added)
    }

    /// This pipeline with `added` before the stage `name`.
    ///
    /// - Throws: ``ProtocolError`` when it has no stage `name`, or a stage added has a name it has.
    public func before(_ name: String, _ added: [Stage<Context>]) throws -> Pipeline {
        var composed = stages
        composed.insert(contentsOf: added, at: try index(of: name, "before"))
        return try Pipeline(composed)
    }

    /// This pipeline with `added` after the stage `name`.
    ///
    /// - Throws: ``ProtocolError`` when it has no stage `name`, or a stage added has a name it has.
    public func after(_ name: String, _ added: Stage<Context>...) throws -> Pipeline {
        try after(name, added)
    }

    /// This pipeline with `added` after the stage `name`.
    ///
    /// - Throws: ``ProtocolError`` when it has no stage `name`, or a stage added has a name it has.
    public func after(_ name: String, _ added: [Stage<Context>]) throws -> Pipeline {
        var composed = stages
        composed.insert(contentsOf: added, at: try index(of: name, "after") + 1)
        return try Pipeline(composed)
    }

    /// This pipeline with `stage` in place of the stage `name`. A guarantee `stage` gives without a check keeps every
    /// check the stage it replaces declares of it, each of which must hold.
    ///
    /// - Throws: ``ProtocolError`` when it has no stage `name`, `stage` has the name of another it has, or `stage`
    ///   doesn't give each guarantee the stage it replaces gave: the composition's own failure first.
    public func replacing(_ name: String, with stage: Stage<Context>) throws -> Pipeline {
        var composed = stages
        let at = try index(of: name, "in place of")
        let replaced = composed[at]
        composed[at] = stage
        try Pipeline.unique(composed)
        composed[at] = try stage.keeping(replaced)
        return try Pipeline(composed)
    }

    /// This pipeline without the stage `name`.
    ///
    /// - Throws: ``ProtocolError`` when it has no stage `name`.
    public func without(_ name: String) throws -> Pipeline {
        var composed = stages
        composed.remove(at: try index(of: name, "without"))
        return try Pipeline(composed)
    }

    /// Checks that each stage's needs are met: an extraction checks it before it reads anything, so no other failure
    /// comes first.
    ///
    /// - Throws: ``ProtocolError`` naming the first stage, in the order the stages run, that needs a guarantee no stage
    ///   before it gives, and the first stage after it that gives it, if one does.
    public func check() throws {
        for (at, stage) in stages.enumerated() {
            let earlier = stages[..<at]
            guard let need = stage.needed.first(where: { need in !earlier.contains { $0.gives(value: need) } }) else {
                continue
            }
            if let giver = stages[(at + 1)...].first(where: { $0.gives(value: need) }) {
                throw ProtocolError(
                    Words.say(
                        Messages.guaranteeGivenLater,
                        ["stage": stage.name, "guarantee": need, "giver": giver.name]
                    )
                )
            } else {
                throw ProtocolError(Words.say(Messages.guaranteeNotGiven, ["stage": stage.name, "guarantee": need]))
            }
        }
    }

    /// Checks the composition (``check()``), then runs each stage on `context`, in order, checking each guarantee a
    /// stage gives that has a check once it has run.
    ///
    /// - Throws: ``ProtocolError`` when a stage needs a guarantee no stage before it gives, or a guarantee's check
    ///   finds it doesn't hold once the stage that gives it has run; ``StageError`` naming the stage that failed,
    ///   wrapping its error.
    public func run(_ context: inout Context) throws {
        try check()
        for stage in stages {
            do {
                try stage.runBody(&context)
            } catch {
                throw StageError(stage: stage.name, error: error)
            }
            try stage.gave(context)
        }
    }

    private func index(of name: String, _ place: String) throws -> Int {
        guard let at = stages.firstIndex(where: { $0.name.isExactly(name) }) else {
            throw ProtocolError(
                Words.say(
                    Messages.stageMissing,
                    ["place": place, "name": name, "stages": names.joined(separator: ", ")]
                )
            )
        }
        return at
    }
}

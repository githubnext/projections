"""A migration module's expressions as they mean outside it: every name through the module's imports, and each call to
one of its simple helpers inlined, within a budget."""

from __future__ import annotations

import copy
from typing import Optional

from .constants import HELPER_BUDGET, HELPER_DEPTH
from .python import Attribute, Call, Dict, Expr, List, Module, Name, Set, Starred, Tuple


def resolve(expr: Expr, module: Module) -> Expr:
    """Every name in `expr` as the dotted path the module's imports give it, so an expression means the same once it
    leaves its module. A call with no arguments to one of the module's own functions that only returns a call
    (`_uuid_id()`) becomes that call, at the call's line."""
    return Resolver(module).resolve(expr)


class Resolver:
    """Resolves a module's expressions, inlining its helpers within one budget: at most `HELPER_DEPTH` helpers inside one
    another and `HELPER_BUDGET` nodes visited, since a migration is untrusted input (helpers that each call the previous
    twice double at every step). Past either limit the call being inlined stays a call, as do the later ones, so each
    reads as a custom field."""

    def __init__(self, module: Module) -> None:
        self.module = module
        self.helpers = module.helpers()
        self.steps = 0
        self.exhausted = False

    def resolve(self, expr: Expr) -> Expr:
        return self._within(expr, ())

    def _within(self, expr: Expr, inlining: tuple[str, ...]) -> Expr:
        """`resolve`, inside the helpers named in `inlining`, which a call inlines no further."""
        self.steps += 1

        def all_of(items: list[Expr]) -> list[Expr]:
            return [self._within(item, inlining) for item in items]

        if isinstance(expr, (Name, Attribute)):
            path = self.module.dotted(expr)
            if path is not None:
                return Name(path)
            if isinstance(expr, Attribute):
                return Attribute(self._within(expr.base, inlining), expr.name)
            return copy.deepcopy(expr)
        if isinstance(expr, Call):
            helper = self._helper(expr, inlining)
            if helper is None:
                return self._call(expr, inlining)
            name, returned = helper
            inlined = self._within(returned, (*inlining, name))
            if self.exhausted:
                return self._call(expr, inlining)
            if isinstance(inlined, Call):
                inlined.line = expr.line
            return inlined
        if isinstance(expr, (List, Tuple, Set)):
            return type(expr)(all_of(expr.elements))
        if isinstance(expr, Starred):
            return Starred(self._within(expr.item, inlining))
        if isinstance(expr, Dict):
            return Dict([(self._within(key, inlining), self._within(value, inlining)) for key, value in expr.pairs])
        return copy.deepcopy(expr)

    def _call(self, call: Call, inlining: tuple[str, ...]) -> Call:
        """A call, not inlined: its function and arguments resolved."""
        return Call(
            self._within(call.function, inlining),
            [self._within(arg, inlining) for arg in call.args],
            [(key, self._within(value, inlining)) for key, value in call.kwargs],
            call.line,
        )

    def _helper(self, call: Call, inlining: tuple[str, ...]) -> Optional[tuple[str, Expr]]:
        """The helper a call with no arguments names, and the call it returns, unless the call is inside that helper
        already or inlining it would pass the budget."""
        if not isinstance(call.function, Name):
            return None
        name = call.function.name
        if call.args or call.kwargs or name in inlining or self.exhausted:
            return None
        function = self.helpers.get(name)
        if function is None or function.line >= call.line:
            return None
        if len(inlining) >= HELPER_DEPTH or self.steps > HELPER_BUDGET:
            self.exhausted = True
            return None
        if function.returns is None:
            return None
        return function.name, function.returns

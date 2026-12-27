"""Swappable models: a reference a setting names (`settings.AUTH_USER_MODEL`) and
[swapper](https://pypi.org/project/swapper/)'s calls, which name a model by its app label and name and read the setting
`APP_MODEL_MODEL`."""

from __future__ import annotations

from typing import TYPE_CHECKING, Callable, Optional

from .python import Call, Expr, Name, NoneValue, Str

if TYPE_CHECKING:
    from .loader import Dependency

#: The model a swappable setting names, if an input names one.
Models = Callable[[str], Optional[str]]


def setting(expr: Expr) -> Optional[str]:
    """The setting a resolved expression reads (`settings.AUTH_USER_MODEL`), if it reads one."""
    prefix = "django.conf.settings."
    if isinstance(expr, Name) and expr.name.startswith(prefix):
        return expr.name[len(prefix) :]
    return None


def path(expr: Expr) -> Optional[str]:
    """The dotted path of a resolved name."""
    return expr.name if isinstance(expr, Name) else None


def model_label(expr: Expr, swappable: Models) -> Optional[str]:
    """The model label a resolved reference names: a `"app.Model"` string, a swappable setting
    (`settings.AUTH_USER_MODEL`) an input names, or `swapper.get_model_name("app", "Model")`, which is its setting's
    model when an input names one, else `app.Model` (as swapper's default)."""
    if isinstance(expr, Str):
        return expr.value
    if isinstance(expr, Call) and path(expr.function) == "swapper.get_model_name":
        return _swapper_label(expr, swappable)
    name = setting(expr)
    return None if name is None else swappable(name)


def swappable_setting(expr: Expr) -> Optional[str]:
    """The swappable setting a resolved reference reads, if it reads one: `settings.AUTH_USER_MODEL`'s, or
    `APP_MODEL_MODEL` for `swapper.get_model_name("app", "Model")` or `swapper.swappable_setting("app", "Model")`."""
    if isinstance(expr, Call) and path(expr.function) in ("swapper.get_model_name", "swapper.swappable_setting"):
        model = _swapper_model(expr)
        return None if model is None else _swapper_setting(*model)
    return setting(expr)


def _swapper_model(call: Call) -> Optional[tuple[str, str]]:
    """The app label and model name a `swapper` call names."""
    app = call.arg(0, "app_label")
    model = call.arg(1, "model")
    if app is None or model is None or app.as_str() is None or model.as_str() is None:
        return None
    return app.as_str(), model.as_str()


def _swapper_label(call: Call, swappable: Models) -> Optional[str]:
    """The model a `swapper` call's app label and model name resolve to: its setting's model when an input names one,
    else `app.Model`."""
    model = _swapper_model(call)
    if model is None:
        return None
    app, name = model
    named = swappable(_swapper_setting(app, name))
    return named if named is not None else f"{app}.{name}"


def _swapper_setting(app: str, model: str) -> str:
    """The setting swapper reads for a model: `<APP>_<MODEL>_MODEL`."""
    return f"{app.upper()}_{model.upper()}_MODEL"


def dependency(call: Call, swappable: Models) -> Optional["Dependency"]:
    """The migration `swapper.dependency("app", "Model", version)` names, as a `Dependency`: the first (or, with a
    version, that) migration of the app of the model it resolves to."""
    from .loader import Dependency  # noqa: PLC0415 - the loader reads swapper's calls with this module

    label = _swapper_label(call, swappable)
    if label is None or "." not in label:
        return None
    app = label.split(".", 1)[0]
    # A version that isn't a string literal names a migration that can't be known statically.
    version = call.arg(2, "version")
    if version is None or isinstance(version, NoneValue):
        written = None
    elif isinstance(version, Str):
        written = version.value
    else:
        return None
    if written == "__latest__":
        return Dependency.latest(app)
    if written and written != "__first__":
        return Dependency.migration(app, written)
    return Dependency.first(app)

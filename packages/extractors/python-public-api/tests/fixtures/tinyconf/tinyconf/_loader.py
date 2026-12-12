import typing as t

T = t.TypeVar("T")
SettingsDict = t.Dict[str, t.Any]


class Loader(t.Protocol):
    """Anything that turns text into settings."""

    def __call__(self, text: str, /) -> SettingsDict: ...


class Settings(t.NamedTuple):
    values: SettingsDict
    origin: str = "<memory>"

    def get(self, key: str, default: T = None) -> t.Union[t.Any, T]:
        return self.values.get(key, default)


class Source(t.NamedTuple):
    name: str
    priority: int


def load(path, /, loader: t.Optional[Loader] = None, *, strict=True, **overrides: t.Any) -> Settings:
    """Loads settings from `path`, with `overrides` on top."""
    return Settings({})

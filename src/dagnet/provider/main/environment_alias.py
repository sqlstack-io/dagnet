"""Read the first environment name from a provider field alias."""

from pydantic import AliasChoices, AliasPath


def environment_alias(alias: object) -> str | None:
    """The first environment variable an alias names: an `AliasChoices` choice or path head."""

    if isinstance(alias, AliasChoices | AliasPath):
        alias = next(iter(alias.convert_to_aliases()), None)
        if isinstance(alias, list):
            alias = next(iter(alias), None)
    return alias if isinstance(alias, str) else None

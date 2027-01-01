"""Errors from artifact publication and resolution."""


class ArtifactError(ValueError):
    """An artifact or its storage configuration is invalid."""


class MissingRebuiltInput(ArtifactError):
    """A group retry lost an input before its consumer could start."""

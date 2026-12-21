"""Snapshot selection and delivery failures."""


class SnapshotError(ValueError):
    """The requested snapshot cannot be published or used."""

"""Versioned asset outputs shared between run processes."""

from dagnet.artifacts.classes.artifact_dir import ArtifactDir as ArtifactDir
from dagnet.artifacts.classes.artifact_file import ArtifactFile as ArtifactFile

__all__ = ("ArtifactDir", "ArtifactFile")

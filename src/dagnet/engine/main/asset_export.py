"""Public asset names are resolved without loading storage on host startup."""

from importlib import import_module


def asset_export(name: str) -> object:
    """Load the asset runtime only when the caller needs an asset export."""
    exports: dict[str, tuple[str, str]] = {
        "ArtifactDir": ("dagnet.artifacts.classes.artifact_dir", "ArtifactDir"),
        "ArtifactFile": ("dagnet.artifacts.classes.artifact_file", "ArtifactFile"),
        "open_artifact_store": (
            "dagnet.artifacts.main.open_artifact_store",
            "open_artifact_store",
        ),
        "run_asset": ("dagnet.engine.main.run_asset", "run_asset"),
        "asset": ("dagnet.python_nodes.main.apply_asset", "apply_asset"),
        "LeaseBinder": ("dagnet.resources.classes.lease_binder", "LeaseBinder"),
        "ResourceProbe": ("dagnet.resources.classes.resource_probe", "ResourceProbe"),
        "GrantedLease": ("dagnet.resources.models", "GrantedLease"),
        "ResourceUnit": ("dagnet.resources.models", "ResourceUnit"),
        "Resources": ("dagnet.resources.models", "Resources"),
    }
    if name not in exports:
        raise AttributeError(f"module 'dagnet' has no attribute {name!r}")
    module, attribute = exports[name]
    return getattr(import_module(module), attribute)

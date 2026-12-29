"""Public decorator and context for DagNet assets."""

from dagnet.engine.classes.asset_context import AssetContext as AssetContext
from dagnet.python_nodes.main.apply_asset import apply_asset as asset
from dagnet.python_nodes.models import Resources as Resources

__all__ = ("AssetContext", "Resources", "asset")

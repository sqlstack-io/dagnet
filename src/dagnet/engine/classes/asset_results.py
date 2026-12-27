"""Build successful results with the host's result class."""

from dagnet.engine.types import AssetResult


class AssetResults[ResultT: AssetResult]:
    _asset_type: type[ResultT]
    _keep_empty_metadata: bool = False

    def result(
        self,
        *,
        payload: object | None = None,
        metadata: dict[str, object] | None = None,
        materialized: bool | None = None,
    ) -> ResultT:
        """Return a successful asset result."""
        return self._asset_type(
            payload=payload,
            metadata=metadata if metadata is not None and (self._keep_empty_metadata or metadata) else {},
            materialized=materialized,
        )

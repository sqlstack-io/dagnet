"""What a build's cached results are keyed on besides their code: the project's configuration and the target."""

import hashlib
import json


def config_fingerprint(*, config: dict, target: str) -> str:
    return hashlib.sha256(
        json.dumps(config, sort_keys=True, default=str).encode() + b"\0" + target.encode()
    ).hexdigest()

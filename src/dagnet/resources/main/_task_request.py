from dagnet.resources.constants import CPU, GPU, SIZE_UNITS, WHOLE
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import Resources


def task_request(*, name: str, request: Resources) -> dict:
    missing: set[str] = request.required_devices() - request.devices()
    if missing:
        raise ResourceError(f"{name} needs an amount for {sorted(missing)}")
    payload: dict = {
        "node": name,
        "resources": {
            CPU: {
                "amount_micros": (request.cpu or 1) * WHOLE,
                "memory_bytes": request.memory_bytes(),
                "attributes": {},
            }
        },
    }
    amounts: dict[str, float] = dict(request.extra)
    if request.gpu is not None:
        amounts[GPU] = request.gpu
    for kind, amount_requested in amounts.items():
        micros: int = round(amount_requested * WHOLE)
        if micros <= 0 or micros / WHOLE != amount_requested:
            raise ResourceError(
                f"Cannot represent {kind} amount for {name}: {amount_requested}"
            )
        payload["resources"][kind] = {
            "amount_micros": micros,
            "memory_bytes": 0,
            "attributes": {},
        }
    if request.gpu_memory:
        size: str = request.gpu_memory
        payload["resources"][GPU]["memory_bytes"] = (
            int(size[:-2]) * SIZE_UNITS[size[-2:]]
        )
    for key, values in request.selector.items():
        device, _, attribute = key.partition(".")
        payload["resources"][device]["attributes"][attribute] = values
    return payload

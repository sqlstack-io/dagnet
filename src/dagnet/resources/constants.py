"""Resource request vocabulary."""

CPU: str = "cpu"
AUTO: str = "auto"
LOCAL: str = "local"
PROBES: str = "dagnet.probes"
BINDERS: str = "dagnet.binders"
EXCLUSIVE: str = "exclusive"
GPU: str = "gpu"
MEMORY: str = "memory"
GPU_MEMORY: str = "gpu_memory"
SELECTOR: str = "selector"
EXTRA: str = "extra"
ASSIGN: str = "="
DOT: str = "."
SIZE_UNITS: dict[str, int] = {"Ki": 1024, "Mi": 1024**2, "Gi": 1024**3}
UNLIMITED: str = "max"
WHOLE: int = 1_000_000
RENEW_SECONDS: int = 10
MAX_PROCESSES: int = 32

from typing import Annotated

from pydantic import Field, StringConstraints

type Size = Annotated[str, StringConstraints(pattern=r"^[1-9][0-9]*(Ki|Mi|Gi)$")]
type Name = Annotated[str, StringConstraints(pattern=r"^[a-zA-Z_][a-zA-Z_0-9-]*$")]
type Amount = Annotated[float, Field(strict=True, gt=0, allow_inf_nan=False)]

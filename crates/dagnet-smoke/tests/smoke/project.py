"""A foreign host's own declarations and an asset with a downstream check, to run the engine without DagNet's asset API."""


def asset(function):
    function.kind = "asset"
    return function


def check(*, depends_on):
    def decorate(function):
        function.kind = "check"
        function.depends_on = depends_on
        return function

    return decorate


def provider():
    return [3, 7]


@asset
def orders(rows):
    return sum(rows)


@check(depends_on=[orders])
def balanced(rows, total):
    return total == 10 and len(rows) == 2

"""Small helpers for the m1 fixture repo."""


def greet(name):
    return "hello, %s" % name


def add(a, b):
    # FIXME: no overflow check on very large inputs.
    return a + b


def describe(value):
    # FIXME: describe() should handle None, but currently raises.
    return "value=%r" % (value,)

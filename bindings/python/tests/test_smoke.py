from importlib.metadata import version

import campion


def test_native_version_matches_distribution():
    assert campion.version() == campion.__version__ == version("campion")

import ast
from pathlib import Path

import pytest
from campion import _campion

STUB_DIR = Path(__file__).parents[1] / "campion/_campion"
STUBS = sorted(STUB_DIR.glob("*.pyi"))


def stub_names(stub: Path) -> set[str]:
    """Returns the public names a stub declares at module level."""
    names = set()
    for statement in ast.parse(stub.read_text()).body:
        match statement:
            case ast.FunctionDef(name=name) | ast.ClassDef(name=name):
                names.add(name)
            case ast.Assign(targets=targets):
                names.update(target.id for target in targets if isinstance(target, ast.Name))
            case ast.AnnAssign(target=ast.Name(id=name)):
                names.add(name)
            case ast.ImportFrom(names=aliases):
                names.update(alias.asname for alias in aliases if alias.asname == alias.name)
    return {name for name in names if not name.startswith("_")}


def module_names(module: object) -> set[str]:
    return {name for name in dir(module) if not name.startswith("_")}


@pytest.mark.parametrize("stub", STUBS, ids=lambda stub: stub.stem)
def test_stub_names_match_the_extension(stub: Path):
    module = _campion if stub.stem == "__init__" else getattr(_campion, stub.stem)

    assert stub_names(stub) == module_names(module)

from context_engine.sources import glob_re


def test_glob_re():
    assert glob_re("**/dist/**").match("a/dist/x") and not glob_re("**/dist/**").match("distx/a")

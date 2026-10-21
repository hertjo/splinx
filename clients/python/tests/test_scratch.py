"""Export scratch folders are named so the app can sweep a killed export's frames, and go in the run's folder."""
import os

from splinx import scratch


def test_scratch_folders_carry_the_prefix_and_process(tmp_path, monkeypatch):
    monkeypatch.delenv("SPLINX_TMP", raising=False)
    with scratch.tempdir() as d:
        assert os.path.basename(d).startswith(f"splinx-export-{os.getpid()}-")
        assert os.path.isdir(d)
    assert not os.path.exists(d)


def test_inside_a_script_panel_run_they_go_in_the_run_folder(tmp_path, monkeypatch):
    run = tmp_path / "splinx-scripts-1" / "0" / "tmp"
    monkeypatch.setenv("SPLINX_TMP", str(run))
    with scratch.tempdir() as d:
        assert os.path.dirname(d) == str(run)
    assert run.is_dir() and not os.listdir(run)

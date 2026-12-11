"""Run inside Blender's Python (blender -b --python pack.py -- TOOLS_DIR MOD_DIR): the developers' tools/mod_build.py on a mod folder, so no separate
Python is needed. It packs every .glb in the folder into the .mesh beside it and refuses, writing nothing, what the game would refuse."""
import contextlib, io, json, runpy, sys, traceback

tools, mod = sys.argv[sys.argv.index("--") + 1:][:2]
buf = io.StringIO()
ok, msg = True, ""
sys.argv = [tools + "/mod_build.py", mod]
try:
    with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(buf):
        runpy.run_path(tools + "/mod_build.py", run_name="__main__")
except SystemExit as e:
    if e.code not in (None, 0):
        ok, msg = False, str(e.code)
except Exception:
    ok, msg = False, traceback.format_exc()
print("DTRESULT " + json.dumps({"ok": ok, "out": buf.getvalue(), "msg": msg}))

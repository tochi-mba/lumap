"""The show-fitting geometry, now the tested module ``lumap_assistant.fit``
(``python/lumap-assistant/lumap_assistant/fit.py``). This file only finds it, so scripts that say
``from showtools import *`` (and ``filmtools.py``) keep working after it is copied into ``$RUN``.

Install the package once (``pip install -e python/lumap-assistant``) or run from inside the
repository: the folder is looked for above the working directory and above this file."""
import os
import sys
from pathlib import Path


def _find():
    try:
        import lumap_assistant.fit  # noqa: F401
        return
    except ImportError:
        pass
    starts = [Path.cwd(), Path(__file__).resolve().parent]
    if os.environ.get("LUMAP_REPO"):
        starts.insert(0, Path(os.environ["LUMAP_REPO"]))
    for start in starts:
        for folder in [start, *start.parents]:
            package = folder / "python" / "lumap-assistant"
            if (package / "lumap_assistant" / "fit.py").exists():
                sys.path.insert(0, str(package))
                return
    raise ImportError("lumap_assistant.fit not found: pip install -e python/lumap-assistant, "
                      "or set LUMAP_REPO to the repository")


_find()
from lumap_assistant.fit import *  # noqa: E402,F403
from lumap_assistant.fit import _bounds, _nrm  # noqa: E402,F401

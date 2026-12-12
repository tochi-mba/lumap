"""HTTP and stdio transports for talking to a running `lumap --lab` instance."""

from __future__ import annotations

import json
import os
from pathlib import Path
import sys
from typing import Any, TextIO
import urllib.error
import urllib.request


def session_path() -> Path:
    """Return `%LOCALAPPDATA%/lumap/lab/session.json` or XDG equivalent."""
    if os.environ.get("LOCALAPPDATA"):
        base = Path(os.environ["LOCALAPPDATA"])
    elif os.environ.get("XDG_DATA_HOME"):
        base = Path(os.environ["XDG_DATA_HOME"])
    else:
        base = Path.home() / ".local" / "share"
    return base / "lumap" / "lab" / "session.json"


class LabTransportError(RuntimeError):
    """Raised when the lumap lab server rejects or fails a request."""

    def __init__(self, status: int, message: str) -> None:
        super().__init__(f"lumap lab error {status}: {message}")
        self.status = status
        self.detail = message


class HttpTransport:
    """HTTP/JSON client with `X-Lumap-Lab` auth and automatic 401 session refresh."""

    def __init__(
        self,
        url: str | None = None,
        token: str | None = None,
        client_name: str = "lumap-assistant",
        session_file: Path | None = None,
        timeout: float = 30.0,
    ) -> None:
        self.client_name = client_name
        self.session_file = session_file
        self.timeout = timeout
        if url is not None and token is not None:
            self.url = url.rstrip("/")
            self.token = token
        else:
            self.url, self.token = self._load_session()

    def _load_session(self) -> tuple[str, str]:
        path = self.session_file or session_path()
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as exc:
            raise LabTransportError(
                0, f"Cannot read {path}; start `lumap --lab` first: {exc}"
            ) from exc
        return str(data["url"]).rstrip("/"), str(data["token"])

    def request(
        self,
        method: str,
        path: str,
        payload: Any = None,
        *,
        retry_auth: bool = True,
    ) -> dict[str, Any] | list[Any] | bytes:
        data = None if payload is None else json.dumps(payload).encode("utf-8")
        headers = {
            "X-Lumap-Lab": self.token,
            "X-Lumap-Lab-Client": self.client_name,
        }
        if data is not None:
            headers["Content-Type"] = "application/json"
        req = urllib.request.Request(
            f"{self.url}{path}",
            data=data,
            headers=headers,
            method=method.upper(),
        )
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                raw = resp.read()
                ctype = resp.headers.get_content_type()
                if ctype == "application/json":
                    return json.loads(raw.decode("utf-8"))
                return raw
        except urllib.error.HTTPError as err:
            detail = err.read().decode("utf-8", "replace")
            if err.code == 401 and retry_auth:
                self.url, self.token = self._load_session()
                return self.request(method, path, payload, retry_auth=False)
            raise LabTransportError(err.code, detail) from err


class StdioTransport:
    """Line-delimited JSON transport over stdio streams (for IPC bridges/tests)."""

    def __init__(
        self,
        reader: TextIO | None = None,
        writer: TextIO | None = None,
    ) -> None:
        self.reader = reader or sys.stdin
        self.writer = writer or sys.stdout

    def request(
        self,
        method: str,
        path: str,
        payload: Any = None,
    ) -> dict[str, Any] | list[Any]:
        frame = {"method": method.upper(), "path": path, "body": payload}
        self.writer.write(json.dumps(frame) + "\n")
        self.writer.flush()
        line = self.reader.readline()
        if not line:
            raise LabTransportError(0, "EOF waiting for stdio transport reply")
        reply = json.loads(line)
        if isinstance(reply, dict) and reply.get("error"):
            raise LabTransportError(
                int(reply.get("status", 500)), str(reply["error"])
            )
        return reply.get("result", reply) if isinstance(reply, dict) else reply

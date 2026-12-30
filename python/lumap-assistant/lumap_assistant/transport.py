"""HTTP and stdio transports for talking to a running `lumap --lab` instance."""

from __future__ import annotations

import json
import os
from pathlib import Path
import sys
from typing import Any, TextIO
import urllib.error
import urllib.parse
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


def _validate_loopback_url(url: str) -> str:
    cleaned = url.rstrip("/")
    parsed = urllib.parse.urlparse(cleaned)
    if parsed.scheme not in ("http", "https"):
        raise LabTransportError(
            0, f"Refusing non-HTTP lab server URL scheme: {parsed.scheme!r}"
        )
    if parsed.username is not None or parsed.password is not None:
        raise LabTransportError(
            0, "Refusing lab server URL with embedded credentials"
        )
    if parsed.hostname not in ("127.0.0.1", "localhost", "::1"):
        raise LabTransportError(
            0, f"Refusing non-loopback lab server host: {parsed.hostname!r}"
        )
    return cleaned


def _validate_request_path(path: str) -> str:
    if (
        not isinstance(path, str)
        or not path.startswith("/")
        or path.startswith("//")
        or any(ch.isspace() for ch in path)
    ):
        raise LabTransportError(
            0,
            f"Refusing invalid lab request path {path!r} "
            "(must start with a single '/' and contain no whitespace)",
        )
    return path


class _NoRedirectHandler(urllib.request.HTTPRedirectHandler):
    """Refuse HTTP redirects so lab tokens never leave the validated loopback host."""

    def redirect_request(self, req: Any, fp: Any, code: int, msg: str, headers: Any, newurl: str) -> None:
        return None


_OPENER = urllib.request.build_opener(
    urllib.request.ProxyHandler({}),
    _NoRedirectHandler(),
)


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
            self.url = _validate_loopback_url(url)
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
        return _validate_loopback_url(str(data["url"])), str(data["token"])

    def request(
        self,
        method: str,
        path: str,
        payload: Any = None,
        *,
        retry_auth: bool = True,
    ) -> dict[str, Any] | list[Any] | bytes:
        path = _validate_request_path(path)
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
            with _OPENER.open(req, timeout=self.timeout) as resp:
                raw = resp.read()
                ctype = resp.headers.get_content_type()
                if ctype == "application/json":
                    return json.loads(raw.decode("utf-8"))
                return raw
        except urllib.error.HTTPError as err:
            with err:
                detail = err.read().decode("utf-8", "replace")
                code = err.code
            if code == 401 and retry_auth:
                self.url, self.token = self._load_session()
                return self.request(method, path, payload, retry_auth=False)
            raise LabTransportError(code, detail) from err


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
        path = _validate_request_path(path)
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

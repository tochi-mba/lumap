//! Drop-in SDK bundle generator for `lumap.companion.v1`.

use super::{CompanionConfig, SafeSpot, PROTOCOL_VERSION};

/// Generates a drop-in Companion SDK bundle (`(filename, contents)`): OpenAPI/schema JSON, Python
/// client, Node.js client, and README so developers can plug any AI/LLM into lumap immediately.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn build_companion_sdk(
    config: &CompanionConfig,
    api_base: &str,
    osc_port: u16,
    safe_spots: &[SafeSpot],
    surfaces: &[String],
) -> Vec<(String, String)> {
    let schema = serde_json::json!({
        "protocol": PROTOCOL_VERSION,
        "name": config.name,
        "api_base": api_base,
        "osc_port": osc_port,
        "auth": {
            "scheme": "Bearer",
            "header": "Authorization: Bearer <token>",
            "env": "LUMAP_TOKEN",
            "note": "Required on every /api/companion/* route (401 without it). Never put the token in a URL query string (?token=)."
        },
        "constraints": {
            "auto_avoid_blur": config.auto_avoid_blur,
            "max_blur_px": config.max_blur_px,
            "auto_avoid_shadows": config.auto_avoid_shadows,
            "min_light": config.min_light,
            "auto_avoid_clutter": config.auto_avoid_clutter,
            "stay_on_mapped_surfaces": config.stay_on_mapped_surfaces,
            "pause_during_show": config.pause_during_show,
            "idle_sleep_seconds": config.idle_sleep_seconds,
            "adaptive_text_scale": config.adaptive_text_scale,
            "allowed_surfaces": config.allowed_surfaces,
            "blocked_surfaces": config.blocked_surfaces,
            "allow_camera_view": config.allow_camera_view,
            "allow_ai_vision_override": config.allow_ai_vision_override,
            "vision": config.vision,
            "dead_zones": config.dead_zones,
        },
        "surfaces": surfaces,
        "safe_spots": safe_spots,
        "endpoints": {
            "GET /api/companion": "Read current position, mood, camera person coordinates, mapped surfaces, safe_spots, vision settings, and dead_zones.",
            "GET /api/companion/view.png": "Fetch rendered simulated wall / clean projector / masked PNG frame showing what lumap exposes to the AI.",
            "GET /api/companion/zones": "Fetch per-surface legibility stats, blurry/shadow rect clusters, and active zone policies.",
            "GET /api/companion/events": "Poll incremental room events (person_entered, person_left, placement_clamped, notification, speech_finished, vision_changed, ambient_changed, user_message) with ?since=<seq>. A user_message is what the person typed to the companion in lumap: data.text, and data.answered_by (outside_ai, copilot or nobody); answer only those marked outside_ai.",
            "GET /api/companion/ambient": "The ambient scene in plain words: pieces (id, surface, shows, zone, visible), surfaces (id, name, nicknames, scanned features, number, position, size), can_put (widgets, looks, illusions such as the globe, soundscapes), may_change / why_not. Needs no camera.",
            "POST /api/companion/vision": "Update granular AI vision simulation, zone masking, fill style, and overlays.",
            "POST /api/companion/surfaces": "{ allow?: string[], block?: string[], clear?: bool }",
            "POST /api/companion/move": "{ x?: 0..1, y?: 0..1, surface?: string, size?: [w, h], instant?: bool }",
            "POST /api/companion/say": "{ text: string, mood?: string, duration?: number, speak?: bool }",
            "POST /api/companion/card": "{ title: string, body?: string, bullets?: string[], progress?: 0..1, clear?: bool }",
            "POST /api/companion/mood": "{ mood: neutral|happy|thinking|listening|speaking|alert|sleepy }",
            "POST /api/companion/avatar": "{ path: string }",
            "POST /api/companion/dead_zones": "{ label?: string, rect?: [x, y, w, h], reason?: string, remove?: string, clear?: bool }",
            "POST /api/companion/ambient": "{ op: put|remove|replace|move|set|show|hide, what?: { widget|look|illusion|soundscape|name: string }, place?: string, piece?: string, shows?: string, to?: string, zone?: string, all?: bool, visible?: bool, day_parts?: string[] } -> 200 { ok, will } | 409 { error, candidates } (unclear: ask the person) | 403 (a show has the room, or not allowed)"
        },
        "osc_addresses": [
            "/companion/enabled",
            "/companion/x",
            "/companion/y",
            "/companion/surface",
            "/companion/say",
            "/companion/mood"
        ]
    });

    let py = format!(
        r#""""Lumap AI Companion Client ({PROTOCOL_VERSION}) - zero external dependencies."""
import json
import os
import urllib.request

class CompanionClient:
    def __init__(self, base_url: str = "{api_base}", token: str | None = None):
        self.base_url = base_url.rstrip("/")
        self.token = token if token is not None else os.environ.get("LUMAP_TOKEN")

    def _request(self, method: str, path: str, payload: dict | None = None) -> urllib.request.Request:
        data = None if payload is None else json.dumps(payload).encode("utf-8")
        headers = {{"Content-Type": "application/json"}} if data is not None else {{}}
        req = urllib.request.Request(f"{{self.base_url}}{{path}}", data=data, headers=headers, method=method)
        if self.token:
            req.add_unredirected_header("Authorization", f"Bearer {{self.token}}")
        return req

    def _req(self, method: str, path: str, payload: dict | None = None) -> dict:
        req = self._request(method, path, payload)
        with urllib.request.urlopen(req, timeout=5) as resp:
            return json.loads(resp.read().decode("utf-8"))

    def state(self) -> dict:
        return self._req("GET", "/api/companion")

    def move(self, x: float | None = None, y: float | None = None, *, surface: str | None = None, size=None, instant: bool = False):
        return self._req("POST", "/api/companion/move", {{k: v for k, v in {{"x": x, "y": y, "surface": surface, "size": size, "instant": instant}}.items() if v is not None}})

    def say(self, text: str, mood: str = "speaking", duration: float | None = None, speak: bool | None = None):
        return self._req("POST", "/api/companion/say", {{k: v for k, v in {{"text": text, "mood": mood, "duration": duration, "speak": speak}}.items() if v is not None}})

    def card(self, title: str, body: str = "", bullets: list[str] | None = None, progress: float | None = None):
        return self._req("POST", "/api/companion/card", {{"title": title, "body": body, "bullets": bullets or [], "progress": progress}})

    def clear_card(self):
        return self._req("POST", "/api/companion/card", {{"clear": True}})

    def mood(self, mood: str):
        return self._req("POST", "/api/companion/mood", {{"mood": mood}})

    def set_avatar(self, path: str):
        return self._req("POST", "/api/companion/avatar", {{"path": path}})

    def add_dead_zone(self, label: str, x: float, y: float, w: float, h: float, reason: str = "user_blocked"):
        return self._req("POST", "/api/companion/dead_zones", {{"label": label, "rect": [x, y, w, h], "reason": reason}})

    def zones(self) -> dict:
        return self._req("GET", "/api/companion/zones")

    def events(self, since: int = 0) -> dict:
        return self._req("GET", f"/api/companion/events?since={{int(since)}}")

    def messages(self, since: int = 0) -> list:
        """What the person typed to the companion in lumap that is yours to answer (user_message events marked outside_ai)."""
        return [e for e in self.events(since).get("events", []) if e.get("kind") == "user_message" and (e.get("data") or {{}}).get("answered_by") == "outside_ai"]

    def set_vision(self, **kwargs) -> dict:
        return self._req("POST", "/api/companion/vision", kwargs)

    def set_surface_policy(self, *, allow: list[str] | None = None, block: list[str] | None = None, clear: bool = False) -> dict:
        return self._req("POST", "/api/companion/surfaces", {{k: v for k, v in {{"allow": allow, "block": block, "clear": clear}}.items() if v is not None}})

    def ambient(self) -> dict:
        return self._req("GET", "/api/companion/ambient")

    def change_ambient(self, op: str, **fields) -> dict:
        """e.g. change_ambient("remove", shows="the clock"), change_ambient("put", what={{"illusion": "globe"}}, place="surface 2").
        An unclear place or piece raises urllib.error.HTTPError 409 whose body lists the candidates."""
        return self._req("POST", "/api/companion/ambient", {{"op": op, **fields}})

    def view_png(self) -> bytes:
        req = self._request("GET", "/api/companion/view.png")
        with urllib.request.urlopen(req, timeout=5) as resp:
            return resp.read()

if __name__ == "__main__":
    ai = CompanionClient()
    info = ai.state()
    print("Connected to Lumap Companion:", info.get("name"), "| safe spots:", len(info.get("safe_spots", [])))
    spots = info.get("safe_spots", [])
    if spots:
        ai.move(spots[0]["x"], spots[0]["y"])
    ai.say("Hello! I can move across sharp walls and avoid shadows automatically.", mood="happy")
"#
    );

    let js = format!(
        r#"// Lumap AI Companion Client ({PROTOCOL_VERSION}) - zero external dependencies.
export class CompanionClient {{
  constructor(baseUrl = "{api_base}", token = (typeof process !== "undefined" && process.env && process.env.LUMAP_TOKEN) || null) {{
    this.baseUrl = baseUrl.replace(/\/+$/, "");
    this.token = token || null;
  }}
  _headers(hasBody) {{
    const headers = {{}};
    if (hasBody) headers["Content-Type"] = "application/json";
    if (this.token) headers["Authorization"] = `Bearer ${{this.token}}`;
    return headers;
  }}
  async _req(method, path, body) {{
    const res = await fetch(`${{this.baseUrl}}${{path}}`, {{
      method,
      headers: this._headers(body !== undefined),
      body: body !== undefined ? JSON.stringify(body) : undefined,
      redirect: "manual",
    }});
    const text = await res.text();
    let data = null;
    try {{ data = text ? JSON.parse(text) : {{}}; }} catch {{ data = {{ error: text }}; }}
    if (!res.ok) {{
      const err = new Error(`HTTP ${{res.status}}: ${{(data && data.error) || text || res.statusText}}`);
      err.status = res.status;
      err.body = data;
      throw err;
    }}
    return data;
  }}
  state() {{ return this._req("GET", "/api/companion"); }}
  move(opts) {{ return this._req("POST", "/api/companion/move", opts); }}
  say(text, mood = "speaking", duration, speak) {{
    return this._req("POST", "/api/companion/say", {{ text, mood, duration, speak }});
  }}
  card(title, body = "", bullets = [], progress = null) {{
    return this._req("POST", "/api/companion/card", {{ title, body, bullets, progress }});
  }}
  clearCard() {{ return this._req("POST", "/api/companion/card", {{ clear: true }}); }}
  mood(mood) {{ return this._req("POST", "/api/companion/mood", {{ mood }}); }}
  setAvatar(path) {{ return this._req("POST", "/api/companion/avatar", {{ path }}); }}
  addDeadZone(label, rect, reason = "user_blocked") {{
    return this._req("POST", "/api/companion/dead_zones", {{ label, rect, reason }});
  }}
  zones() {{ return this._req("GET", "/api/companion/zones"); }}
  events(since = 0) {{ return this._req("GET", `/api/companion/events?since=${{since}}`); }}
  // What the person typed to the companion in lumap that is yours to answer.
  async messages(since = 0) {{
    const feed = await this.events(since);
    return (feed.events || []).filter((e) => e.kind === "user_message" && e.data && e.data.answered_by === "outside_ai");
  }}
  setVision(patch) {{ return this._req("POST", "/api/companion/vision", patch); }}
  setSurfacePolicy(policy) {{ return this._req("POST", "/api/companion/surfaces", policy); }}
  ambient() {{ return this._req("GET", "/api/companion/ambient"); }}
  // e.g. changeAmbient("remove", {{ shows: "the clock" }}); an unclear place answers {{ error, candidates }}.
  changeAmbient(op, fields = {{}}) {{
    return this._req("POST", "/api/companion/ambient", {{ op, ...fields }});
  }}
  async viewPng() {{
    const res = await fetch(`${{this.baseUrl}}/api/companion/view.png`, {{
      headers: this._headers(false),
      redirect: "manual",
    }});
    if (!res.ok) {{
      const text = await res.text();
      const err = new Error(`HTTP ${{res.status}}: ${{text || res.statusText}}`);
      err.status = res.status;
      throw err;
    }}
    return new Uint8Array(await res.arrayBuffer());
  }}
}}
"#
    );

    let talk_box = format!("Talk to {}", config.name);
    let readme = format!(
        "# Lumap AI Companion SDK ({PROTOCOL_VERSION})\n\n\
         Connect any local or cloud AI agent to project an interactive face, speech bubbles, and\n\
         cards onto legible surfaces in your room.\n\n\
         - **Base URL**: `{api_base}`\n\
         - **OSC Port**: `{osc_port}`\n\
         - **Files**: `companion_protocol.json`, `lumap_companion.py`, `lumap_companion.mjs`\n\n\
         ## Token\n\n\
         Every `/api/companion/*` route needs `Authorization: Bearer <token>` (without one, lumap\n\
         answers `401`). Get the token in lumap from **Phone remote** -> **Room remote** ->\n\
         **Copy plain link** (the value after `token=`), and set it in `LUMAP_TOKEN` or pass it\n\
         to `CompanionClient(url, token)`. Never put the token in a URL, and never share it.\n\n\
         ## Quick start (Python)\n\n\
         ```bash\n\
         LUMAP_TOKEN=<your-token> python lumap_companion.py\n\
         ```\n\n\
         ## Changing the ambient scene\n\n\
         `GET /api/companion/ambient` names every piece and surface; `POST` one request:\n\
         `{{\"op\": \"remove\", \"shows\": \"the clock\"}}`,\n\
         `{{\"op\": \"put\", \"what\": {{\"illusion\": \"globe\"}}, \"place\": \"surface 2\"}}`.\n\
         A place may be a surface id, name, nickname, number, a scanned feature on it (\"long ledge, upper left\")\n\
         or a position (\"the wall in front\"); an unclear one comes back (409) with its\n\
         candidates. No camera needed.\n\n\
         ## Being told things\n\n\
         What the person types in lumap's *{talk_box}* box arrives on\n\
         `GET /api/companion/events` as `user_message` events (`data.text`). Answer only those whose\n\
         `data.answered_by` is `outside_ai` (`messages()` in both clients): lumap marks a message\n\
         `outside_ai` while something read the event feed in the last 30 seconds, and otherwise\n\
         hands it to its own Co-Pilot, so nobody answers twice. Say what you did with `say`.\n"
    );

    vec![
        (
            "companion_protocol.json".into(),
            serde_json::to_string_pretty(&schema).unwrap_or_else(|_| "{}".into()),
        ),
        ("lumap_companion.py".into(), py),
        ("lumap_companion.mjs".into(), js),
        ("README.md".into(), readme),
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn sdk_bundle_contains_protocol_events_vision_and_clients() {
        let cfg = CompanionConfig::default();
        let files =
            build_companion_sdk(&cfg, "http://127.0.0.1:42000", 9000, &[], &["wall".into()]);
        assert_eq!(files.len(), 4);
        assert!(files.iter().any(|(n, c)| n == "companion_protocol.json"
            && c.contains(PROTOCOL_VERSION)
            && c.contains("/api/companion/events")
            && c.contains("POST /api/companion/ambient")
            && c.contains("Authorization: Bearer <token>")));
        assert!(files.iter().any(|(n, c)| n == "lumap_companion.py"
            && c.contains("class CompanionClient")
            && c.contains("LUMAP_TOKEN")
            && c.contains("add_unredirected_header")
            && c.contains("def events(")
            && c.contains("def change_ambient(")
            && c.contains("def messages(")));
        assert!(files.iter().any(|(n, c)| n == "lumap_companion.mjs"
            && c.contains("export class CompanionClient")
            && c.contains("LUMAP_TOKEN")
            && c.contains("Authorization")
            && c.contains("if (!res.ok)")
            && c.contains("events(")
            && c.contains("setVision")
            && c.contains("changeAmbient(")
            && c.contains("messages(since")));
        assert!(files.iter().any(|(n, c)| n == "README.md"
            && c.contains("the clock")
            && c.contains("outside_ai")
            && c.contains("LUMAP_TOKEN")
            && c.contains("Talk to ")
            && !c.contains("Tell the companion")));
        assert!(files
            .iter()
            .any(|(n, c)| n == "companion_protocol.json" && c.contains("user_message")));
    }
}

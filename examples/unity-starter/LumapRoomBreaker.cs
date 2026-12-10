using System.Collections.Generic;
using UnityEngine;

namespace Lumap.GameMode
{
    /// <summary>
    /// Complete playable Unity Room Breaker game built on top of <see cref="LumapStage"/> and
    /// <see cref="LumapVisionOsc"/>. Spawns bricks inside non-full-wall mapped surfaces, links
    /// <c>portal</c> surfaces as warp portals, and makes <c>door</c> surfaces an unlockable boss
    /// vault door. Keeps the background pure black so unmapped projector pixels stay dark.
    /// </summary>
    [RequireComponent(typeof(LumapStage))]
    public class LumapRoomBreaker : MonoBehaviour
    {
        [Header("Gameplay")]
        public float paddleSpeed = 12f;
        public float ballSpeed = 8f;
        public float paddleY = -3.8f;
        public float paddleWidth = 2.4f;
        public float paddleHeight = 0.28f;
        public float ballRadius = 0.18f;

        LumapStage _stage;
        LumapVisionOsc _osc;
        Transform _paddle;
        Transform _ball;
        Vector2 _ballVel;
        bool _ballStuck = true;
        float _warpCooldown;
        float _stageWidth = 16f;
        float _stageHeight = 9f;
        float? _visionPointerX;

        readonly List<BrickObj> _bricks = new List<BrickObj>();
        readonly List<ZoneObj> _portals = new List<ZoneObj>();
        readonly List<ZoneObj> _doors = new List<ZoneObj>();

        class BrickObj
        {
            public GameObject go;
            public Rect rect;
            public bool alive = true;
        }

        class ZoneObj
        {
            public Rect rect;
            public Renderer rend;
        }

        void Start()
        {
            _stage = GetComponent<LumapStage>();
            _osc = GetComponent<LumapVisionOsc>();
            if (_stage.stageCamera != null)
            {
                _stage.stageCamera.clearFlags = CameraClearFlags.SolidColor;
                _stage.stageCamera.backgroundColor = Color.black;
                _stage.stageCamera.orthographic = true;
            }

            if (_stage.Kit != null && _stage.Kit.canvas_height > 0)
            {
                _stageWidth = _stage.gizmoWorldWidth;
                _stageHeight = _stageWidth * ((float)_stage.Kit.canvas_height / _stage.Kit.canvas_width);
                if (_stage.stageCamera != null)
                {
                    _stage.stageCamera.orthographicSize = _stageHeight * 0.5f;
                }
            }

            if (_osc != null)
            {
                _osc.onPointMoved.AddListener((pt, _) => _visionPointerX = pt.x);
                _osc.onHandMoved.AddListener((pt, _) => _visionPointerX = pt.x);
            }

            BuildArenaFromStageKit();
        }

        void BuildArenaFromStageKit()
        {
            if (_stage.Kit != null)
            {
                foreach (var surface in _stage.Kit.surfaces)
                {
                    float bw = surface.bounds != null && surface.bounds.Length >= 4 ? surface.bounds[2] : 1f;
                    float bh = surface.bounds != null && surface.bounds.Length >= 4 ? surface.bounds[3] : 1f;
                    if (bw >= 0.92f && bh >= 0.92f)
                    {
                        continue;
                    }
                    Rect r = _stage.SurfaceWorldRect(surface);
                    if (surface.role == "portal")
                    {
                        var go = SpawnQuad("Portal_" + surface.id, r, new Color(0.22f, 0.74f, 0.97f));
                        _portals.Add(new ZoneObj { rect = r, rend = go.GetComponent<Renderer>() });
                    }
                    else if (surface.role == "door")
                    {
                        var go = SpawnQuad("Door_" + surface.id, r, new Color(0.58f, 0.64f, 0.72f));
                        _doors.Add(new ZoneObj { rect = r, rend = go.GetComponent<Renderer>() });
                    }
                    else
                    {
                        SpawnBrickBank(r);
                    }
                }
            }

            if (_bricks.Count == 0)
            {
                SpawnBrickBank(new Rect(-5.5f, 0.8f, 11f, 2.8f));
            }

            _paddle = SpawnQuad("Paddle", new Rect(-paddleWidth * 0.5f, paddleY, paddleWidth, paddleHeight), new Color(0.91f, 0.44f, 0.17f)).transform;
            _ball = GameObject.CreatePrimitive(PrimitiveType.Sphere).transform;
            _ball.name = "Ball";
            _ball.localScale = Vector3.one * (ballRadius * 2f);
            _ball.GetComponent<Renderer>().material.color = Color.white;
            ResetBall();
        }

        void SpawnBrickBank(Rect area)
        {
            int cols = Mathf.Clamp(Mathf.RoundToInt(area.width * 1.4f), 2, 6);
            int rows = Mathf.Clamp(Mathf.RoundToInt(area.height * 1.6f), 2, 4);
            float pad = 0.08f;
            float cw = (area.width - pad * (cols + 1)) / cols;
            float ch = (area.height - pad * (rows + 1)) / rows;
            for (int r = 0; r < rows; r++)
            {
                for (int c = 0; c < cols; c++)
                {
                    Rect br = new Rect(
                        area.xMin + pad + c * (cw + pad),
                        area.yMax - pad - (r + 1) * ch - r * pad,
                        cw,
                        ch
                    );
                    if (br.yMin < paddleY + 1.2f) continue;
                    Color col = Color.HSVToRGB((r * 0.14f + c * 0.05f) % 1f, 0.78f, 0.95f);
                    GameObject go = SpawnQuad("Brick", br, col);
                    _bricks.Add(new BrickObj { go = go, rect = br });
                }
            }
        }

        GameObject SpawnQuad(string objName, Rect r, Color color)
        {
            GameObject go = GameObject.CreatePrimitive(PrimitiveType.Quad);
            go.name = objName;
            go.transform.position = new Vector3(r.center.x, r.center.y, transform.position.z);
            go.transform.localScale = new Vector3(r.width, r.height, 1f);
            go.GetComponent<Renderer>().material.color = color;
            return go;
        }

        void ResetBall()
        {
            _ballStuck = true;
            _ballVel = new Vector2(ballSpeed * 0.35f, ballSpeed * 0.9f);
            _ball.position = _paddle.position + Vector3.up * (paddleHeight * 0.5f + ballRadius + 0.05f);
        }

        void Update()
        {
            float dt = Mathf.Min(Time.deltaTime, 0.05f);
            float halfW = _stageWidth * 0.5f - paddleWidth * 0.5f;
            float move = Input.GetAxisRaw("Horizontal");
            Vector3 pPos = _paddle.position;
            if (Mathf.Abs(move) > 0.01f)
            {
                pPos.x = Mathf.Clamp(pPos.x + move * paddleSpeed * dt, -halfW, halfW);
            }
            else if (_visionPointerX.HasValue)
            {
                float targetX = (_visionPointerX.Value - 0.5f) * _stageWidth;
                pPos.x = Mathf.MoveTowards(pPos.x, Mathf.Clamp(targetX, -halfW, halfW), paddleSpeed * 1.6f * dt);
            }
            _paddle.position = pPos;

            if (Input.GetKeyDown(KeyCode.JoystickButton7) || Input.GetKeyDown(KeyCode.R))
            {
                foreach (var b in _bricks) { b.alive = true; b.go.SetActive(true); }
                ResetBall();
                LumapHaptics.Tap();
                return;
            }

            if (_ballStuck)
            {
                _ball.position = pPos + Vector3.up * (paddleHeight * 0.5f + ballRadius + 0.05f);
                if (Input.GetKeyDown(KeyCode.Space) || Input.GetKeyDown(KeyCode.JoystickButton0))
                {
                    _ballStuck = false;
                    LumapHaptics.Tap();
                }
                return;
            }

            _warpCooldown = Mathf.Max(0f, _warpCooldown - dt);
            Vector3 bPos = _ball.position + (Vector3)(_ballVel * dt);

            float maxX = _stageWidth * 0.5f - ballRadius;
            float maxY = _stageHeight * 0.5f - ballRadius;
            if (bPos.x < -maxX) { bPos.x = -maxX; _ballVel.x = Mathf.Abs(_ballVel.x); }
            if (bPos.x > maxX) { bPos.x = maxX; _ballVel.x = -Mathf.Abs(_ballVel.x); }
            if (bPos.y > maxY) { bPos.y = maxY; _ballVel.y = -Mathf.Abs(_ballVel.y); }

            if (_ballVel.y < 0f && Mathf.Abs(bPos.y - pPos.y) <= paddleHeight * 0.5f + ballRadius && Mathf.Abs(bPos.x - pPos.x) <= paddleWidth * 0.5f + ballRadius)
            {
                float offset = Mathf.Clamp((bPos.x - pPos.x) / (paddleWidth * 0.5f), -1f, 1f);
                float angle = offset * 1.1f;
                _ballVel = new Vector2(Mathf.Sin(angle), Mathf.Cos(angle)) * ballSpeed;
                bPos.y = pPos.y + paddleHeight * 0.5f + ballRadius + 0.02f;
                LumapHaptics.Tap();
            }

            foreach (var brick in _bricks)
            {
                if (!brick.alive) continue;
                if (brick.rect.Contains(new Vector2(bPos.x, bPos.y)))
                {
                    brick.alive = false;
                    brick.go.SetActive(false);
                    _ballVel.y = -_ballVel.y;
                    LumapHaptics.Brick();
                    break;
                }
            }

            if (_warpCooldown <= 0f && _portals.Count >= 2)
            {
                for (int i = 0; i < _portals.Count; i++)
                {
                    if (_portals[i].rect.Contains(new Vector2(bPos.x, bPos.y)))
                    {
                        Rect dest = _portals[(i + 1) % _portals.Count].rect;
                        bPos.x = dest.center.x;
                        bPos.y = dest.center.y;
                        _warpCooldown = 0.5f;
                        LumapHaptics.Portal();
                        break;
                    }
                }
            }

            bool bricksCleared = _bricks.TrueForAll(b => !b.alive);
            foreach (var door in _doors)
            {
                door.rend.material.color = bricksCleared ? new Color(0.98f, 0.8f, 0.08f) : new Color(0.58f, 0.64f, 0.72f);
                if (door.rect.Contains(new Vector2(bPos.x, bPos.y)))
                {
                    if (bricksCleared)
                    {
                        foreach (var b in _bricks) { b.alive = true; b.go.SetActive(true); }
                        LumapHaptics.Door();
                        ResetBall();
                        return;
                    }
                    _ballVel.y = -_ballVel.y;
                    LumapHaptics.Tap();
                }
            }

            if (bPos.y < -_stageHeight * 0.5f - ballRadius)
            {
                LumapHaptics.Heavy();
                ResetBall();
                return;
            }

            _ball.position = bPos;
        }
    }
}

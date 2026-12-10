using System;
using System.Collections.Generic;
using System.IO;
using UnityEngine;
using UnityEngine.Events;

namespace Lumap.GameMode
{
    /// <summary>
    /// Loads a lumap Stage Kit (<c>stage.json</c>), configures a matching <see cref="RenderTexture"/>
    /// for Spout output, keeps Unity running cleanly in the background at a steady frame rate, and
    /// draws physical room surfaces as Scene-view perspective gizmos so you can build levels right onto walls.
    /// </summary>
    [DisallowMultipleComponent]
    public class LumapStage : MonoBehaviour
    {
        [Header("Stage Kit")]
        [Tooltip("Path to stage.json (relative to Assets/StreamingAssets or absolute).")]
        public string stageJsonPath = "stage.json";

        [Header("Output Camera & RenderTexture")]
        [Tooltip("Camera whose output is sent to lumap over Spout. Defaults to Camera.main.")]
        public Camera stageCamera;

        [Tooltip("Target RenderTexture shared with KlakSpout's SpoutSender. Created automatically if null.")]
        public RenderTexture stageTexture;

        [Tooltip("Lock frame rate to match your projector (prevents GPU starvation on 144Hz laptops).")]
        [Range(30, 120)]
        public int targetFrameRate = 60;

        [Header("Scene Gizmos")]
        public bool drawSurfaceGizmos = true;
        public float gizmoWorldWidth = 16f;

        [Header("Live Reload")]
        public UnityEvent onStageReloaded = new UnityEvent();

        LumapVisionOsc _osc;

        public StageKitData Kit { get; private set; }

        [Serializable]
        public class StageKitData
        {
            public int version;
            public string project_name;
            public int canvas_width;
            public int canvas_height;
            public string color_space;
            public string spout_sender;
            public int osc_port;
            public List<StageSurfaceData> surfaces = new List<StageSurfaceData>();
        }

        [Serializable]
        public class StageSurfaceData
        {
            public string id;
            public string name;
            public string output_id;
            public string role;
            public float[] bounds;
            public float aspect_ratio;
            public bool is_backdrop;
            public int z;
            public float[] corners_flat;
        }

        void Awake()
        {
            // Essential when running alongside lumap on the same PC so clicking lumap never pauses the game.
            Application.runInBackground = true;
            if (targetFrameRate > 0)
            {
                Application.targetFrameRate = targetFrameRate;
            }

            LoadStageKit();
            EnsureRenderTexture();
        }

        void OnEnable()
        {
            _osc = GetComponent<LumapVisionOsc>();
            if (_osc != null)
            {
                _osc.onStageReload.AddListener(ReloadStageKit);
            }
        }

        void OnDisable()
        {
            if (_osc != null)
            {
                _osc.onStageReload.RemoveListener(ReloadStageKit);
            }
        }

        /// <summary>Re-reads stage.json on disk and resizes stageTexture if needed when lumap reloads the layout.</summary>
        public void ReloadStageKit()
        {
            LoadStageKit();
            EnsureRenderTexture();
            onStageReloaded?.Invoke();
        }

        public void LoadStageKit()
        {
            string resolved = ResolvePath(stageJsonPath);
            if (!File.Exists(resolved))
            {
                Debug.LogWarning($"[LumapStage] stage.json not found at {resolved}. Using 1920x1080 fallback.");
                Kit = new StageKitData
                {
                    version = 1,
                    project_name = "Fallback",
                    canvas_width = 1920,
                    canvas_height = 1080,
                    color_space = "sRGB",
                    spout_sender = "lumap-game",
                    osc_port = 9001
                };
                return;
            }

            string json = File.ReadAllText(resolved);
            Kit = JsonUtility.FromJson<StageKitData>(json);
            Debug.Log($"[LumapStage] Loaded '{Kit.project_name}' ({Kit.canvas_width}x{Kit.canvas_height}, {Kit.surfaces.Count} surfaces, Spout='{Kit.spout_sender}').");
        }

        void EnsureRenderTexture()
        {
            if (stageCamera == null)
            {
                stageCamera = Camera.main;
            }
            if (Kit == null)
            {
                return;
            }

            int w = Mathf.Max(64, Kit.canvas_width);
            int h = Mathf.Max(64, Kit.canvas_height);

            if (stageTexture == null || stageTexture.width != w || stageTexture.height != h)
            {
                if (stageTexture != null)
                {
                    stageTexture.Release();
                }
                stageTexture = new RenderTexture(w, h, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
                stageTexture.name = string.IsNullOrEmpty(Kit.spout_sender) ? "lumap-game" : Kit.spout_sender;
                stageTexture.Create();
            }

            if (stageCamera != null)
            {
                stageCamera.targetTexture = stageTexture;
                stageCamera.aspect = (float)w / h;
            }
        }

        Vector3 NormToWorld(float nx, float ny)
        {
            float stageAspect = Kit != null && Kit.canvas_height > 0
                ? (float)Kit.canvas_width / Kit.canvas_height
                : 16f / 9f;
            float worldH = gizmoWorldWidth / stageAspect;
            return new Vector3(
                transform.position.x + (nx - 0.5f) * gizmoWorldWidth,
                transform.position.y + (0.5f - ny) * worldH,
                transform.position.z
            );
        }

        /// <summary>
        /// Converts normalised stage coordinates (0..1, top-left origin from stage.json) into a
        /// world-space bounding rectangle centred on this GameObject for 2D/3D level placement.
        /// </summary>
        public Rect SurfaceWorldRect(StageSurfaceData surface)
        {
            float stageAspect = Kit != null && Kit.canvas_height > 0
                ? (float)Kit.canvas_width / Kit.canvas_height
                : 16f / 9f;
            float worldH = gizmoWorldWidth / stageAspect;
            float bx = surface.bounds != null && surface.bounds.Length >= 4 ? surface.bounds[0] : 0f;
            float by = surface.bounds != null && surface.bounds.Length >= 4 ? surface.bounds[1] : 0f;
            float bw = surface.bounds != null && surface.bounds.Length >= 4 ? surface.bounds[2] : 1f;
            float bh = surface.bounds != null && surface.bounds.Length >= 4 ? surface.bounds[3] : 1f;

            float xMin = transform.position.x + (bx - 0.5f) * gizmoWorldWidth;
            float yMax = transform.position.y + (0.5f - by) * worldH;
            float w = bw * gizmoWorldWidth;
            float h = bh * worldH;
            return new Rect(xMin, yMax - h, w, h);
        }

        /// <summary>
        /// Returns the 4 perspective world-space corners [TL, TR, BR, BL] of <paramref name="surface"/>.
        /// </summary>
        public Vector3[] SurfaceWorldCorners(StageSurfaceData surface)
        {
            if (surface.corners_flat != null && surface.corners_flat.Length >= 8)
            {
                return new[]
                {
                    NormToWorld(surface.corners_flat[0], surface.corners_flat[1]),
                    NormToWorld(surface.corners_flat[2], surface.corners_flat[3]),
                    NormToWorld(surface.corners_flat[4], surface.corners_flat[5]),
                    NormToWorld(surface.corners_flat[6], surface.corners_flat[7]),
                };
            }
            Rect r = SurfaceWorldRect(surface);
            float z = transform.position.z;
            return new[]
            {
                new Vector3(r.xMin, r.yMax, z),
                new Vector3(r.xMax, r.yMax, z),
                new Vector3(r.xMax, r.yMin, z),
                new Vector3(r.xMin, r.yMin, z),
            };
        }

        /// <summary>
        /// Bilinearly maps surface-local coordinates (u, v in 0..1, top-left origin) into world space.
        /// </summary>
        public Vector3 SurfacePoint(StageSurfaceData surface, float u, float v)
        {
            Vector3[] c = SurfaceWorldCorners(surface);
            Vector3 top = Vector3.LerpUnclamped(c[0], c[1], u);
            Vector3 bottom = Vector3.LerpUnclamped(c[3], c[2], u);
            return Vector3.LerpUnclamped(top, bottom, v);
        }

        /// <summary>
        /// Builds a perspective-mapped quad <see cref="Mesh"/> spanning sub-rect (u0..u1, v0..v1)
        /// inside <paramref name="surface"/> so sprites and bricks sit flush on angled walls.
        /// </summary>
        public Mesh CreateSurfaceMesh(StageSurfaceData surface, float u0 = 0f, float v0 = 0f, float u1 = 1f, float v1 = 1f)
        {
            Mesh mesh = new Mesh { name = $"LumapSurface_{surface.id}" };
            Vector3[] verts = new[]
            {
                SurfacePoint(surface, u0, v0),
                SurfacePoint(surface, u1, v0),
                SurfacePoint(surface, u1, v1),
                SurfacePoint(surface, u0, v1),
            };
            mesh.vertices = verts;
            mesh.uv = new[]
            {
                new Vector2(0f, 1f),
                new Vector2(1f, 1f),
                new Vector2(1f, 0f),
                new Vector2(0f, 0f),
            };
            mesh.triangles = new[] { 0, 1, 2, 0, 2, 3 };
            mesh.RecalculateNormals();
            mesh.RecalculateBounds();
            return mesh;
        }

        public StageSurfaceData FindSurface(string idOrRole)
        {
            if (Kit == null)
            {
                return null;
            }
            return Kit.surfaces.Find(s => s.id == idOrRole || s.role == idOrRole);
        }

        static string ResolvePath(string path)
        {
            if (Path.IsPathRooted(path))
            {
                return path;
            }
            string streaming = Path.Combine(Application.streamingAssetsPath, path);
            return File.Exists(streaming) ? streaming : Path.Combine(Application.dataPath, path);
        }

        static Color RoleColor(string role, bool isBackdrop)
        {
            if (isBackdrop)
            {
                return new Color(0.39f, 0.45f, 0.55f, 0.45f);
            }
            switch (role)
            {
                case "portal": return new Color(0.22f, 0.74f, 0.97f, 1f);
                case "door": return new Color(0.98f, 0.80f, 0.08f, 1f);
                default: return new Color(0.91f, 0.435f, 0.173f, 1f);
            }
        }

        void OnDrawGizmos()
        {
            if (!drawSurfaceGizmos)
            {
                return;
            }
            if (Kit == null)
            {
                LoadStageKit();
            }
            if (Kit == null)
            {
                return;
            }

            float stageAspect = Kit.canvas_height > 0
                ? (float)Kit.canvas_width / Kit.canvas_height
                : 16f / 9f;
            float worldH = gizmoWorldWidth / stageAspect;

            Gizmos.color = new Color(0.25f, 0.3f, 0.38f, 0.8f);
            Gizmos.DrawWireCube(transform.position, new Vector3(gizmoWorldWidth, worldH, 0.01f));

            foreach (StageSurfaceData surface in Kit.surfaces)
            {
                Color col = RoleColor(surface.role, surface.is_backdrop);
                Gizmos.color = col;
                Vector3[] c = SurfaceWorldCorners(surface);
                for (int i = 0; i < 4; i++)
                {
                    Gizmos.DrawLine(c[i], c[(i + 1) % 4]);
                }
                if (!surface.is_backdrop)
                {
                    Gizmos.color = new Color(col.r, col.g, col.b, 0.45f);
                    Vector3[] safe = new[]
                    {
                        SurfacePoint(surface, 0.08f, 0.08f),
                        SurfacePoint(surface, 0.92f, 0.08f),
                        SurfacePoint(surface, 0.92f, 0.92f),
                        SurfacePoint(surface, 0.08f, 0.92f),
                    };
                    for (int i = 0; i < 4; i++)
                    {
                        Gizmos.DrawLine(safe[i], safe[(i + 1) % 4]);
                    }
                }
            }
        }
    }
}

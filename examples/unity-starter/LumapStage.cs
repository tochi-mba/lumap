using System;
using System.Collections.Generic;
using System.IO;
using UnityEngine;

namespace Lumap.GameMode
{
    /// <summary>
    /// Loads a lumap Stage Kit (<c>stage.json</c>), configures a matching <see cref="RenderTexture"/>
    /// for Spout output, keeps Unity running cleanly in the background at a steady frame rate, and
    /// draws physical room surfaces as Scene-view gizmos so you can build levels right onto walls.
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

        [Tooltip("Reload stage.json whenever lumap rewrites it (lumap: Auto-sync stage.json).")]
        public bool reloadWhenChanged = true;

        [Header("Scene Gizmos")]
        public bool drawSurfaceGizmos = true;
        public float gizmoWorldWidth = 16f;

        [Header("Standalone Baked Warp (Optional)")]
        [Tooltip("Assign a Material using Custom/LumapBakedWarp to fullscreen directly without lumap running.")]
        public Material bakedWarpMaterial;
        public Texture2D warpMap;
        public Texture2D blendMask;

        public StageKitData Kit { get; private set; }

        /// <summary>Raised after stage.json is (re)loaded.</summary>
        public event Action<StageKitData> KitLoaded;

        DateTime _loadedWriteTime;
        float _nextWatch;

        // stage.json version 2. Unity's JsonUtility cannot read nested arrays, so every shape is
        // also written flat (corners_flat, points_flat, outline_flat) and read from there.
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
            public StageControllerData controller = new StageControllerData();
            public List<StageFeatureData> room_features = new List<StageFeatureData>();
            public StageSafeMapData safe_map;
        }

        [Serializable]
        public class StageSurfaceData
        {
            public string id;
            public string name;
            public string output_id;
            public string role;
            public bool role_auto;
            public float[] bounds;
            public float[] corners_flat;
            public List<StageMaskData> masks = new List<StageMaskData>();
            public float aspect_ratio;

            /// <summary>Corner <paramref name="i"/> (0 top-left, 1 top-right, 2 bottom-right,
            /// 3 bottom-left) in normalised stage coordinates, top-left origin.</summary>
            public Vector2 Corner(int i)
            {
                if (corners_flat != null && corners_flat.Length >= 8)
                {
                    return new Vector2(corners_flat[i * 2], corners_flat[i * 2 + 1]);
                }
                float bx = bounds != null && bounds.Length >= 4 ? bounds[0] : 0f;
                float by = bounds != null && bounds.Length >= 4 ? bounds[1] : 0f;
                float bw = bounds != null && bounds.Length >= 4 ? bounds[2] : 1f;
                float bh = bounds != null && bounds.Length >= 4 ? bounds[3] : 1f;
                return new Vector2(bx + (i == 1 || i == 2 ? bw : 0f), by + (i >= 2 ? bh : 0f));
            }
        }

        [Serializable]
        public class StageMaskData
        {
            public float[] points_flat;
            public float feather;
            public bool subtract;
        }

        [Serializable]
        public class StageControllerData
        {
            public bool located;
            public float stage_x;
            public float stage_y;
            public string surface_id;
            public float confidence;
        }

        [Serializable]
        public class StageFeatureData
        {
            public string id;
            public string kind;
            public string output_id;
            public float[] outline_flat;
            public bool keep_dark;
            public float score;
        }

        [Serializable]
        public class StageSafeSpotData
        {
            public float stage_x;
            public float stage_y;
            public string surface;
            public float legibility;
        }

        [Serializable]
        public class StageSafeMapData
        {
            public string output_id;
            public int width;
            public int height;
            public float[] legibility;
            public string[] cells;
            public List<StageSafeSpotData> spots = new List<StageSafeSpotData>();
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
            _loadedWriteTime = File.GetLastWriteTimeUtc(resolved);
            if (Kit.version < 2)
            {
                Debug.LogWarning("[LumapStage] stage.json is version 1: export it again from lumap for corners, masks and room features.");
            }
            KitLoaded?.Invoke(Kit);
            Debug.Log($"[LumapStage] Loaded '{Kit.project_name}' ({Kit.canvas_width}x{Kit.canvas_height}, {Kit.surfaces.Count} surfaces, Spout='{Kit.spout_sender}').");
        }

        void Update()
        {
            if (!reloadWhenChanged || Time.unscaledTime < _nextWatch)
            {
                return;
            }
            _nextWatch = Time.unscaledTime + 1f;
            string resolved = ResolvePath(stageJsonPath);
            if (File.Exists(resolved) && File.GetLastWriteTimeUtc(resolved) != _loadedWriteTime)
            {
                LoadStageKit();
                EnsureRenderTexture();
            }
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

        /// <summary>
        /// Converts normalised stage coordinates (0..1, top-left origin from stage.json) into a
        /// world-space rectangle centred on this GameObject for 2D/3D level placement.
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

        /// <summary>A normalised stage point (0..1, top-left origin) in world space, on the
        /// same plane and scale as the gizmos.</summary>
        public Vector3 StageToWorld(Vector2 stage)
        {
            float stageAspect = Kit != null && Kit.canvas_height > 0
                ? (float)Kit.canvas_width / Kit.canvas_height
                : 16f / 9f;
            float worldH = gizmoWorldWidth / stageAspect;
            return new Vector3(
                transform.position.x + (stage.x - 0.5f) * gizmoWorldWidth,
                transform.position.y + (0.5f - stage.y) * worldH,
                transform.position.z);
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

        void OnRenderImage(RenderTexture src, RenderTexture dst)
        {
            if (bakedWarpMaterial != null && warpMap != null)
            {
                bakedWarpMaterial.SetTexture("_WarpMap", warpMap);
                if (blendMask != null)
                {
                    bakedWarpMaterial.SetTexture("_BlendMask", blendMask);
                }
                Graphics.Blit(src, dst, bakedWarpMaterial);
            }
            else
            {
                Graphics.Blit(src, dst);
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

            Gizmos.color = new Color(0.91f, 0.435f, 0.173f, 1f);
            foreach (StageSurfaceData surface in Kit.surfaces)
            {
                for (int i = 0; i < 4; i++)
                {
                    Gizmos.DrawLine(StageToWorld(surface.Corner(i)), StageToWorld(surface.Corner((i + 1) % 4)));
                }
            }
        }
    }
}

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

        [Header("Scene Gizmos")]
        public bool drawSurfaceGizmos = true;
        public float gizmoWorldWidth = 16f;

        [Header("Standalone Baked Warp (Optional)")]
        [Tooltip("Assign a Material using Custom/LumapBakedWarp to fullscreen directly without lumap running.")]
        public Material bakedWarpMaterial;
        public Texture2D warpMap;
        public Texture2D blendMask;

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
                Rect r = SurfaceWorldRect(surface);
                Vector3 center = new Vector3(r.center.x, r.center.y, transform.position.z);
                Gizmos.DrawWireCube(center, new Vector3(r.width, r.height, 0.01f));
            }
        }
    }
}

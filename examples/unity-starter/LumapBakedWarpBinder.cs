using System;
using System.Collections.Generic;
using System.IO;
using UnityEngine;

namespace Lumap.GameMode
{
    /// <summary>
    /// Feeds a baked warp material (URP "Lumap/BakedWarp URP", HDRP "Lumap/BakedWarp HDRP", or
    /// the Built-in "Custom/LumapBakedWarp") with the stage picture and one projector's maps from
    /// lumap's Complete Game Kit, so a build plays mapped on the wall without lumap running.
    /// Reads <c>baked_warp.json</c>, <c>warp_&lt;output&gt;.png</c> and <c>blend_&lt;output&gt;.png</c>
    /// from StreamingAssets, loaded linear and unfiltered as the 16-bit warp needs.
    /// </summary>
    public class LumapBakedWarpBinder : MonoBehaviour
    {
        [Tooltip("The LumapStage whose stageTexture the game camera renders into.")]
        public LumapStage stage;

        [Tooltip("Material using one of the lumap baked warp shaders (the one your Full Screen Pass or Custom Pass draws).")]
        public Material material;

        [Tooltip("Projector output id from baked_warp.json; empty takes the first.")]
        public string outputId = "";

        [Tooltip("Folder under StreamingAssets holding baked_warp.json and the maps.")]
        public string folder = "";

        [Serializable]
        class Manifest
        {
            public int version;
            public List<Output> outputs = new List<Output>();
        }

        [Serializable]
        class Output
        {
            public string output_id;
            public int width;
            public int height;
            public string warp_file;
            public string blend_file;
        }

        Texture2D _warp;
        Texture2D _blend;

        void Start()
        {
            string dir = Path.Combine(Application.streamingAssetsPath, folder);
            string manifestPath = Path.Combine(dir, "baked_warp.json");
            if (!File.Exists(manifestPath))
            {
                Debug.LogWarning($"[LumapBakedWarpBinder] {manifestPath} not found: export the Complete Game Kit with baked warps.");
                return;
            }
            Manifest manifest = JsonUtility.FromJson<Manifest>(File.ReadAllText(manifestPath));
            Output output = manifest.outputs.Find(o => string.IsNullOrEmpty(outputId) || o.output_id == outputId);
            if (output == null)
            {
                Debug.LogWarning($"[LumapBakedWarpBinder] no projector '{outputId}' in baked_warp.json.");
                return;
            }
            _warp = Load(Path.Combine(dir, output.warp_file), FilterMode.Point);
            _blend = Load(Path.Combine(dir, output.blend_file), FilterMode.Bilinear);
            if (material != null)
            {
                material.SetTexture("_WarpMap", _warp);
                material.SetTexture("_BlendMask", _blend);
            }
            if (stage != null)
            {
                stage.warpMap = _warp;
                stage.blendMask = _blend;
            }
        }

        void LateUpdate()
        {
            // The stage texture is made again when stage.json changes size, so bind it each frame.
            if (material != null && stage != null && stage.stageTexture != null)
            {
                material.SetTexture("_MainTex", stage.stageTexture);
            }
        }

        static Texture2D Load(string path, FilterMode filter)
        {
            var tex = new Texture2D(2, 2, TextureFormat.RGBA32, false, true)
            {
                filterMode = filter,
                wrapMode = TextureWrapMode.Clamp,
                name = Path.GetFileNameWithoutExtension(path),
            };
            if (!File.Exists(path) || !tex.LoadImage(File.ReadAllBytes(path), false))
            {
                Debug.LogWarning($"[LumapBakedWarpBinder] could not load {path}.");
            }
            return tex;
        }

        void OnDestroy()
        {
            if (_warp != null) Destroy(_warp);
            if (_blend != null) Destroy(_blend);
        }
    }
}

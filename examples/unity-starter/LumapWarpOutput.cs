using UnityEngine;

namespace Lumap.GameMode
{
    /// <summary>
    /// Built-in pipeline only: shows <see cref="LumapStage"/>'s picture through a projector's baked
    /// warp, to play mapped without lumap running. Put it on a second camera that draws nothing
    /// (Culling Mask: Nothing) and shows on the projector's display: Unity calls OnRenderImage only
    /// on an object with a camera. The maps and the material are those set on the stage.
    /// </summary>
    [RequireComponent(typeof(Camera))]
    public class LumapWarpOutput : MonoBehaviour
    {
        [Tooltip("The LumapStage whose picture is shown.")]
        public LumapStage stage;

        void OnRenderImage(RenderTexture src, RenderTexture dst)
        {
            if (stage == null || stage.stageTexture == null)
            {
                Graphics.Blit(src, dst);
                return;
            }
            Material warp = stage.bakedWarpMaterial;
            if (warp == null)
            {
                Graphics.Blit(stage.stageTexture, dst);
                return;
            }
            // Without maps of its own, the ones LumapBakedWarpBinder put on the material are used.
            if (stage.warpMap != null)
            {
                warp.SetTexture("_WarpMap", stage.warpMap);
            }
            if (stage.blendMask != null)
            {
                warp.SetTexture("_BlendMask", stage.blendMask);
            }
            Graphics.Blit(stage.stageTexture, dst, warp);
        }
    }
}

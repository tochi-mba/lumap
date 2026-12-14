// lumap baked warp for the High Definition Render Pipeline (HDRP 14 / Unity 2022.3 and later).
//
// Use it in a "Fullscreen Custom Pass" (Custom Pass Volume, injection point After Post Process)
// on an output camera that draws nothing itself. LumapBakedWarpBinder sets _MainTex to the stage
// RenderTexture your game camera renders into (LumapStage.stageTexture), and the warp and blend
// maps lumap exported for this projector. The pass samples that texture, never the camera's own
// colour buffer, so it works at any injection point.
Shader "Lumap/BakedWarp HDRP"
{
    Properties
    {
        _MainTex ("Stage Frame", 2D) = "black" {}
        _WarpMap ("Baked UV Displacement (16-bit RG/BA)", 2D) = "black" {}
        _BlendMask ("Edge Blend & Surface Mask", 2D) = "white" {}
        _FlipY ("Flip Sample V", Float) = 0
    }

    HLSLINCLUDE
    #pragma vertex Vert
    #pragma target 4.5
    #pragma only_renderers d3d11 playstation xboxone xboxseries vulkan metal switch
    #include "Packages/com.unity.render-pipelines.high-definition/Runtime/RenderPipeline/RenderPass/CustomPass/CustomPassCommon.hlsl"

    TEXTURE2D(_MainTex);
    TEXTURE2D(_WarpMap);
    TEXTURE2D(_BlendMask);
    float _FlipY;

    float4 FullScreenPass(Varyings varyings) : SV_Target
    {
        UNITY_SETUP_STEREO_EYE_INDEX_POST_VERTEX(varyings);
        // Pixel position has its origin at the top-left; imported PNGs put UV (0, 0) at the
        // bottom-left, as the Built-in LumapBakedWarp.shader samples them.
        float2 screenUv = varyings.positionCS.xy * _ScreenSize.zw;
        float2 mapUv = float2(screenUv.x, 1.0 - screenUv.y);
        float4 enc = SAMPLE_TEXTURE2D_LOD(_WarpMap, s_point_clamp_sampler, mapUv, 0);
        float mask = SAMPLE_TEXTURE2D_LOD(_BlendMask, s_linear_clamp_sampler, mapUv, 0).r;
        if (mask <= 0.001)
        {
            return float4(0, 0, 0, 1);
        }
        float u = (enc.r * 65280.0 + enc.g * 255.0) / 65535.0;
        float vTop = (enc.b * 65280.0 + enc.a * 255.0) / 65535.0;
        float v = _FlipY > 0.5 ? vTop : (1.0 - vTop);
        float4 col = SAMPLE_TEXTURE2D_LOD(_MainTex, s_linear_clamp_sampler, float2(saturate(u), saturate(v)), 0);
        return float4(col.rgb * mask, 1.0);
    }
    ENDHLSL

    SubShader
    {
        Tags { "RenderPipeline" = "HDRenderPipeline" }
        Pass
        {
            Name "LumapBakedWarp"
            ZWrite Off
            ZTest Always
            Blend Off
            Cull Off

            HLSLPROGRAM
            #pragma fragment FullScreenPass
            ENDHLSL
        }
    }
    Fallback Off
}

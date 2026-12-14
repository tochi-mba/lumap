// lumap baked warp for the Universal Render Pipeline (URP 14 / Unity 2022.3 and later).
//
// Use it with URP's own "Full Screen Pass Renderer Feature" on the renderer of an output camera
// (a camera that draws nothing itself). LumapBakedWarpBinder sets _MainTex to the stage
// RenderTexture your game camera renders into (LumapStage.stageTexture), and the warp and blend
// maps lumap exported for this projector, so the game plays mapped without lumap running.
Shader "Lumap/BakedWarp URP"
{
    Properties
    {
        _MainTex ("Stage Frame", 2D) = "black" {}
        _WarpMap ("Baked UV Displacement (16-bit RG/BA)", 2D) = "black" {}
        _BlendMask ("Edge Blend & Surface Mask", 2D) = "white" {}
        _FlipY ("Flip Sample V", Float) = 0
    }
    SubShader
    {
        Tags { "RenderPipeline" = "UniversalPipeline" }
        Cull Off ZWrite Off ZTest Always

        Pass
        {
            Name "LumapBakedWarp"
            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Frag
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.core/Runtime/Utilities/Blit.hlsl"

            TEXTURE2D(_MainTex);
            SAMPLER(sampler_MainTex);
            TEXTURE2D(_WarpMap);
            SAMPLER(sampler_WarpMap);
            TEXTURE2D(_BlendMask);
            SAMPLER(sampler_BlendMask);
            float _FlipY;

            half4 Frag(Varyings input) : SV_Target
            {
                // Screen and imported PNG both put UV (0, 0) at the bottom-left, as in the
                // Built-in LumapBakedWarp.shader: the maps are sampled where they land.
                float2 outUv = input.texcoord;
                float4 enc = SAMPLE_TEXTURE2D(_WarpMap, sampler_WarpMap, outUv);
                float mask = SAMPLE_TEXTURE2D(_BlendMask, sampler_BlendMask, outUv).r;
                if (mask <= 0.001)
                {
                    return half4(0, 0, 0, 1);
                }
                float u = (enc.r * 65280.0 + enc.g * 255.0) / 65535.0;
                float vTop = (enc.b * 65280.0 + enc.a * 255.0) / 65535.0;
                float v = _FlipY > 0.5 ? vTop : (1.0 - vTop);
                half4 col = SAMPLE_TEXTURE2D(_MainTex, sampler_MainTex, float2(saturate(u), saturate(v)));
                return half4(col.rgb * mask, 1.0);
            }
            ENDHLSL
        }
    }
}

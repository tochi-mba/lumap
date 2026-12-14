Shader "Custom/LumapBakedWarp"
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
        Cull Off ZWrite Off ZTest Always

        Pass
        {
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #include "UnityCG.cginc"

            struct appdata
            {
                float4 vertex : POSITION;
                float2 uv : TEXCOORD0;
            };

            struct v2f
            {
                float4 pos : SV_POSITION;
                float2 uv : TEXCOORD0;
            };

            sampler2D _MainTex;
            sampler2D _WarpMap;
            sampler2D _BlendMask;
            float _FlipY;

            v2f vert(appdata v)
            {
                v2f o;
                o.pos = UnityObjectToClipPos(v.vertex);
                o.uv = v.uv;
                return o;
            }

            fixed4 frag(v2f i) : SV_Target
            {
                float2 outUv = i.uv;
                // Full float: a `fixed` (low precision on mobile GPUs) cannot hold the 16-bit
                // position the two bytes make.
                float4 enc = tex2D(_WarpMap, outUv);
                float mask = tex2D(_BlendMask, outUv).r;
                if (mask <= 0.001)
                {
                    return fixed4(0, 0, 0, 1);
                }

                float u = (enc.r * 65280.0 + enc.g * 255.0) / 65535.0;
                float vTop = (enc.b * 65280.0 + enc.a * 255.0) / 65535.0;
                float v = _FlipY > 0.5 ? vTop : (1.0 - vTop);

                fixed4 col = tex2D(_MainTex, float2(saturate(u), saturate(v)));
                return fixed4(col.rgb * mask, 1.0);
            }
            ENDCG
        }
    }
}

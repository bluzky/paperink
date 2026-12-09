// The e-ink fragment shader, compiled at runtime so SwiftPM needs no Metal build step.
let einkShaderSource = """
#include <metal_stdlib>
using namespace metal;

struct Params {
    float4 paper;   // rgb = paper white (sRGB)
    float4 a;       // x saturation, y black level, z s-curve amount, w levels per channel
    float4 b;       // x dither amount, y grain amount, z coarse color layer (0/1)
};

struct VOut { float4 pos [[position]]; };

vertex VOut eink_vertex(uint vid [[vertex_id]]) {
    float2 p = float2((vid << 1) & 2, vid & 2);   // full-screen triangle
    VOut o;
    o.pos = float4(p * 2.0 - 1.0, 0.0, 1.0);
    return o;
}

static float3 toLinear(float3 c) {
    return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045);
}
static float3 toSRGB(float3 c) {
    c = max(c, 0.0);
    return select(1.055 * pow(c, 1.0 / 2.4) - 0.055, c * 12.92, c <= 0.0031308);
}
static float luma(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }

constant float bayer4[16] = {
     0.0,  8.0,  2.0, 10.0,
    12.0,  4.0, 14.0,  6.0,
     3.0, 11.0,  1.0,  9.0,
    15.0,  7.0, 13.0,  5.0
};

static float hash(float2 p) {
    p = fract(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

// Static paper grain: two octaves of value noise plus fine speckle, fixed in screen space.
static float grainAt(float2 p) {
    float2 i = floor(p / 3.0), f = fract(p / 3.0);
    f = f * f * (3.0 - 2.0 * f);
    float n = mix(mix(hash(i), hash(i + float2(1, 0)), f.x),
                  mix(hash(i + float2(0, 1)), hash(i + float2(1, 1)), f.x), f.y);
    return 0.6 * n + 0.4 * hash(p);
}

fragment float4 eink_fragment(VOut in [[stage_in]],
                              texture2d<float, access::read> src [[texture(0)]],
                              constant Params &P [[buffer(0)]]) {
    uint2 size = uint2(src.get_width(), src.get_height());
    uint2 xy = min(uint2(in.pos.xy), size - 1);
    float3 c = src.read(xy).rgb;

    // 1. Coarse color layer: luma at full resolution, chroma from the 2x2 block.
    if (P.b.z > 0.5) {
        uint2 b0 = xy & ~uint2(1);
        uint2 b1 = min(b0 + 1, size - 1);
        float3 avg = (src.read(b0).rgb + src.read(uint2(b1.x, b0.y)).rgb +
                      src.read(uint2(b0.x, b1.y)).rgb + src.read(b1).rgb) * 0.25;
        c = clamp(luma(c) + (avg - luma(avg)), 0.0, 1.0);
    }

    // 2. Desaturate in linear light.
    float3 lin = toLinear(c);
    lin = mix(float3(luma(lin)), lin, P.a.x);
    c = toSRGB(lin);

    // 3. Tone: soft S-curve, then map 0 -> black level, 1 -> paper white.
    c = mix(c, smoothstep(0.0, 1.0, c), P.a.z);
    c = P.a.y + c * (P.paper.rgb - P.a.y);

    // 4. Quantize with ordered dithering.
    float levels = max(P.a.w, 2.0) - 1.0;
    float t = bayer4[(xy.y & 3) * 4 + (xy.x & 3)] / 16.0 + 1.0 / 32.0;
    t = mix(0.5, t, P.b.x);
    c = floor(c * levels + t) / levels;

    // 5. Paper grain (multiplied, static).
    float g = grainAt(float2(xy));
    c *= 1.0 - P.b.y * g;

    return float4(clamp(c, 0.0, 1.0), 1.0);
}
"""

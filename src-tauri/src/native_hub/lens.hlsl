// The curved rim of a piece of glass, bending what is behind it (see lens.rs).
// After a change: fxc /T ps_4_0 /E bend /O3 /Fo lens.cso lens.hlsl
//                 fxc /T vs_4_0 /E whole /O3 /Fo lens_whole.cso lens.hlsl
//                 fxc /T ps_4_0 /E seen /O3 /Fo lens_seen.cso lens.hlsl
Texture2D wall : register(t0);   // or the live picture of a window
SamplerState smooth : register(s0);

cbuffer Piece : register(b0) {
    float2 size;    // of the piece, in pixels of the screen
    float radius;   // of its corners
    float deep;     // how wide its curved rim is
    float2 at;      // where the picture's corner is, from the piece's own
    float2 per;     // of the whole picture, how much one pixel of the screen covers
    float2 light;   // which way the light comes from (0: none)
    float2 corner;  // where the piece's corner is on what is drawn on
    float4 up[16];  // how far its top edge is raised, at 64 places from left to right
    float4 low[16]; // and its bottom edge
};

float raised(float4 of[16], float x) {
    float i = saturate(x / size.x) * 63;
    uint a = (uint) i, b = min(a + 1, 63);
    return lerp(of[a / 4][a % 4], of[b / 4][b % 4], i - a);
}

// One triangle over all of the piece.
float4 whole(uint i : SV_VertexID) : SV_POSITION {
    return float4(i == 1 ? 3 : -1, i == 2 ? -3 : 1, 0, 1);
}

// How bright it is behind the whole piece, as one pixel: on average, and its square (for how
// much that varies from place to place).
float4 seen(float4 pos : SV_POSITION) : SV_Target {
    float3 sum = 0;
    [loop] for (uint i = 0; i < 288; i++) {
        float2 here = (float2(i % 24, i / 24) + 0.5) / float2(24, 12) * size;
        float4 c = wall.SampleLevel(smooth, (here - at) * per, 0);
        float l = dot(c.rgb, float3(0.3, 0.59, 0.11));
        sum += float3(l, l * l, c.a);
    }
    return float4(sum.xy, 0, sum.z) / 288;
}

float4 bend(float4 pos : SV_POSITION) : SV_Target {
    float2 here = pos.xy - corner;
    // (as if it lay still: only its outline moves)
    float top = raised(up, here.x);
    float2 flat = float2(here.x, (here.y + top) * size.y / max(size.y + top - raised(low, here.x), 1));
    float2 p = flat - size / 2;
    float2 q = abs(p) - (size / 2 - radius);
    float2 side = p < 0 ? float2(1, 1) : float2(-1, -1);
    // how far inside it is, and which way is in
    float2 o = max(q, 0);
    float l = length(o);
    bool round = q.x > 0 && q.y > 0;
    float d = radius - (round ? l : max(q.x, q.y));
    float2 dir = side * (round ? o / max(l, 0.001) : q.x > q.y ? float2(1, 0) : float2(0, 1));
    if (d > deep || d < -0.5) discard;
    // nothing at the rim's end (it joins what is really there), the most at the very edge,
    // where the picture turns over; each colour a little differently, as in a prism
    float k = 1 - saturate(d / deep);
    float2 by = dir * deep * 1.5 * k * k;
    float2 r = wall.SampleLevel(smooth, (here + by * 0.95 - at) * per, 0).ra;
    float2 g = wall.SampleLevel(smooth, (here + by - at) * per, 0).ga;
    float2 b = wall.SampleLevel(smooth, (here + by * 1.05 - at) * per, 0).ba;
    float4 c = float4(r.x, g.x, b.x, max(r.y, max(g.y, b.y)));
    // the edges that face the light, or are right across from it, shine
    float shine = saturate(1 - abs(d - 1.5) / 2) * pow(abs(dot(dir, light)), 4) * 0.9;
    return lerp(c, 1, shine) * saturate(d + 0.5) * saturate(k * 3);
}

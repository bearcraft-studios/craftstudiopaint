// The canvas on the screen: its corners carried by the view (canvas pixels to screen pixels), its
// picture sampled smooth when small and crisp when large. Premultiplied. Where it is clear, a checker
// shows through: 8 screen pixels a square, the light colour at the canvas's corner (measured; white and
// #CCCCCC at first, the preferences' two colours).

struct Display {
    // the view's linear part: a, b, c, d
    m: vec4<f32>,
    // the view's move e, f; the canvas's width and height
    t: vec4<f32>,
    // the screen's width and height; the checker's light and other colours, 0xRRGGBB as whole numbers
    screen: vec4<f32>,
    // x, y: the part of the canvas's texture the canvas fills
    fit: vec4<f32>,
};

@group(0) @binding(0) var canvas: texture_2d<f32>;
@group(0) @binding(1) var canvas_sampler: sampler;
@group(0) @binding(2) var<uniform> d: Display;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_display(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u));
    let p = uv * d.t.zw;
    let s = vec2<f32>(d.m.x * p.x + d.m.z * p.y + d.t.x, d.m.y * p.x + d.m.w * p.y + d.t.y);
    var out: Out;
    out.pos = vec4<f32>(s.x / d.screen.x * 2.0 - 1.0, 1.0 - s.y / d.screen.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

// 0xRRGGBB carried as a whole number (exact in a float), as red, green and blue; rounded, not
// moved by a half first (near 2^24 a float has no halves: 0xFFFFFF + 0.5 is 2^24)
fn unpack(v: f32) -> vec3<f32> {
    let c = u32(round(v));
    return vec3<f32>(f32((c >> 16u) & 255u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.0;
}

@fragment
fn fs_display(in: Out) -> @location(0) vec4<f32> {
    let c = textureSample(canvas, canvas_sampler, in.uv * d.fit.xy);
    // screen pixels from the canvas's corner along its edges
    let zoom = length(d.m.xy);
    let cell = floor(in.uv * d.t.zw * zoom / 8.0);
    let light = (u32(max(cell.x, 0.0)) + u32(max(cell.y, 0.0))) % 2u == 0u;
    let back = select(unpack(d.screen.w), unpack(d.screen.z), light);
    return vec4<f32>(c.rgb + back * (1.0 - c.a), 1.0);
}

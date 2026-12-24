
// The CRT filters' tube: its curve and rounded corners. Appended to
// screen.wgsl, which draws it, and to the player's surround.wgsl, which keeps
// its light off the black outside: one definition for both.
// `curve` is 0 to 1; `corner` the corners' radius as a share of the height
// (`ScreenFilter::curve_and_corner`).

// The place in the flat picture (0 to 1) shown at `d0` from the middle of the
// curved one: further out towards the corners, scaled so the middles of all
// four edges stay where they are.
fn crt_curve(d0: vec2f, curve: f32) -> vec2f {
    let k = 0.25 * curve;
    let q = d0 * vec2f(1.0, 0.75);
    return 0.5 + d0 * (1.0 + k * dot(q, q)) / (1.0 + k * vec2f(0.25, 0.140625));
}

// How far `uv` of the flat picture is outside its rounded rectangle, in
// pixels of a picture `size` big (negative inside).
fn crt_edge(uv: vec2f, size: vec2f, corner: f32) -> f32 {
    let r = corner * size.y;
    let e = abs(uv - 0.5) * size - (size * 0.5 - r);
    return length(max(e, vec2f(0.0))) + min(max(e.x, e.y), 0.0) - r;
}

// `at` (0 to 1 across the picture as drawn) if the tube shows picture there,
// else the nearest place that does: a pixel and a half inside, clear of the
// soft edge.
fn crt_nearest(at: vec2f, size: vec2f, curve: f32, corner: f32) -> vec2f {
    let margin = 1.5;
    let uv = crt_curve(at - 0.5, curve);
    if crt_edge(uv, size, corner) <= -margin {
        return at;
    }
    // The nearest point of the rectangle `margin` smaller, in the flat
    // picture ...
    let r = max(corner * size.y, margin);
    let half_box = size * 0.5 - r;
    let e = (uv - 0.5) * size;
    let c = clamp(e, -half_box, half_box);
    let o = e - c;
    let d = (c + o * min(1.0, (r - margin) / max(length(o), 1e-4))) / size;
    // ... and back through the curve (which is gentle: three steps do).
    let k = 0.25 * curve;
    var p = d;
    for (var i = 0; i < 3; i++) {
        let q = p * vec2f(1.0, 0.75);
        p = d * (1.0 + k * vec2f(0.25, 0.140625)) / (1.0 + k * dot(q, q));
    }
    return 0.5 + p;
}

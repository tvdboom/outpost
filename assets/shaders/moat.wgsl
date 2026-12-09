#import bevy_sprite::mesh2d_vertex_output::VertexOutput

struct Surface {
    tint: vec4<f32>,
    time: f32,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> surface: Surface;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var moat: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var moat_sampler: sampler;

fn hash(cell: vec2<f32>) -> f32 {
    let value = fract(cell.xyx * 0.1031);
    let mixed = value + dot(value, value.yzx + 33.33);
    return fract((mixed.x + mixed.y) * mixed.z);
}

fn noise(position: vec2<f32>) -> f32 {
    let cell = floor(position);
    let fraction = fract(position);
    let weight = fraction * fraction * (3.0 - 2.0 * fraction);
    let low = mix(hash(cell), hash(cell + vec2<f32>(1.0, 0.0)), weight.x);
    let high = mix(hash(cell + vec2<f32>(0.0, 1.0)), hash(cell + vec2<f32>(1.0, 1.0)), weight.x);
    return mix(low, high, weight.y);
}

fn current(position: vec2<f32>, time: f32) -> f32 {
    let drift = noise(position / vec2<f32>(52.0, 19.0) - time * vec2<f32>(0.16, 0.02));
    let waves = noise(position / vec2<f32>(29.0, 4.0)
        - time * vec2<f32>(0.34, 0.26) + vec2<f32>(0.0, drift * 1.9));
    let crest = smoothstep(0.54, 0.85, waves) * mix(0.32, 1.0, drift);
    return 0.26 * (drift - 0.5) + 0.43 * crest - 0.07;
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let base = textureSample(moat, moat_sampler, mesh.uv);
    // The painted blue-green channel is the wet area. Keep the olive banks and rocks still.
    let wet = smoothstep(0.007, 0.036, min(base.g, base.b) - base.r) * base.a;
    var color = base.rgb;
    if wet > 0.0 {
        let p = (mesh.uv - 0.5) * 1024.0;
        let side = abs(p.x) - abs(p.y);
        let mix_sides = smoothstep(-24.0, 24.0, side);
        var waves = 0.0;
        if mix_sides < 1.0 {
            waves = current(vec2<f32>(-sign(p.y) * p.x, p.y), surface.time);
        }
        if mix_sides > 0.0 {
            let vertical = current(vec2<f32>(sign(p.x) * p.y, p.x) + vec2<f32>(140.0), surface.time);
            waves = mix(waves, vertical, mix_sides);
        }
        color += wet * waves * vec3<f32>(0.046, 0.084, 0.078);
    }
    return vec4<f32>(color * surface.tint.rgb, base.a);
}

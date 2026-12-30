// Viewport shaders: the background gradient, the ground grid, coloured
// lines (axes and edges), shaded faces, the overlay, and objects' meshes
// placed in the world.
//
// Colours are written in linear space; the render target is sRGB, so the
// GPU converts them when storing. Z is up; the grid lies on the X-Y plane.

struct Frame {
    // World to clip space. Depth runs from 1 at the near end to 0 at the
    // far one (frame.rs, `turned`): nearer is more, nothing is 0.
    view_proj: mat4x4<f32>,
    // Clip space back to world space, to find each pixel's view direction
    // (of the camera's own depth, 0 near and 1 far).
    inv_view_proj: mat4x4<f32>,
    // Camera position (xyz); w unused.
    camera: vec4<f32>,
    // The point the camera looks at (xyz); w = how far around it the grid
    // reaches before it has faded out.
    focus: vec4<f32>,
    // Grid spacings: minor, major, super; w = half the grid's width.
    grid: vec4<f32>,
    // Opacity of each grid level (minor, major, super; w unused). The
    // minor level is 0 when fine grid lines are switched off.
    grid_strength: vec4<f32>,
    // The two directions the grid's plane spans (xyz; w unused): X and Y
    // for the ground, or an upright plane facing a flat side view.
    grid_u: vec4<f32>,
    grid_v: vec4<f32>,
    // x = 1 for a flat (orthographic) view, 0 for perspective; y and z
    // the image's size in pixels; w its samples a pixel.
    view: vec4<f32>,
    // Background, linear colour: the sky straight up, the sky at the
    // horizon, and the ground just below the horizon.
    sky_top: vec4<f32>,
    sky_horizon: vec4<f32>,
    ground: vec4<f32>,
    // Which way is right and up on screen, in the world (xyz; w unused).
    screen_right: vec4<f32>,
    screen_up: vec4<f32>,
    // The selection's outline (decision 0220): its colour (rgb, linear)
    // and width in pixels (w; 0 draws none).
    selection: vec4<f32>,
    // x: how wide objects' edges are drawn, in pixels (decision 0221);
    // y: how far past its width a strip's triangles reach, in pixels, so
    // that it can fade its own sides (0: it doesn't, the image's samples
    // smooth it alone); z: 1 with cavity on; w unused.
    lines: vec4<f32>,
    // The viewport look (decision 0230): x 1 with a horizon line (0: one
    // smooth gradient), y the key light, z the camera light, w the shine.
    look: vec4<f32>,
    // The grid's colour (rgb, linear) and strength (w, times the standard).
    grid_colour: vec4<f32>,
    // x: how many of `shadows` are used; y: how warm the key light is and
    // how cool the shade (0 to 1); z: 1 for the finer finish (decision
    // 0316): no steps in the backdrop, highlights that roll off.
    shadow_info: vec4<f32>,
    // Soft shadows on the ground under objects: x, y, radius, strength.
    shadows: array<vec4<f32>, 16>,
    // Soft corners (decision 0316): x and y turn a depth into a distance
    // from the camera (`soft_distance`), z is a pixel's size in the world
    // at a distance of one, w how far they reach in pixels (0: off).
    soft: vec4<f32>,
    // How far a level brings a face nearer (`led`): x turns a distance
    // into depth, y is the distance in the world at a distance of one
    // (anywhere, in a flat view), z as much more as the numbers round.
    lead: vec4<f32>,
    // Dark rims (decision 0372), in pixels: x round objects' edges, y
    // round their dots, z outside the selection's outline; w how much of
    // the light behind a rim is left.
    rims: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;

// What the surfaces' pass writes: the colour, and the facing image (an
// Rgba8Unorm picture, `FACING_FORMAT`): which way the surface faces
// across the screen for cavity (rg: right and up, from -1..1 to 0..1),
// and two flags, `SELECTED` (b: a selected object's surface, for its
// outline) and `SURFACE` (a: any surface). Smoothing averages each
// pixel's samples, so a flag reads the share of the pixel it covers: 1
// only where it covers the whole pixel, 0 where there is nothing.
struct SceneOut {
    @location(0) color: vec4<f32>,
    @location(1) facing: vec4<f32>,
};

// The facing image's flags (`FACING_SURFACE`; `FACING_SELECTED` is read
// as a share, `selected_share`).
fn facing_is_surface(f: vec4<f32>) -> bool {
    return f.a > 0.99;
}

// A surface's facing across the screen, for `normal` in the world,
// flagged as selected or not.
fn screen_facing(normal: vec3<f32>, selected: bool) -> vec4<f32> {
    let n = normalize(normal);
    let across = vec2<f32>(dot(n, frame.screen_right.xyz), dot(n, frame.screen_up.xyz));
    return vec4<f32>(across * 0.5 + 0.5, select(0.0, 1.0, selected), 1.0);
}

// The facing across the screen read back from the facing image.
fn facing_across(f: vec4<f32>) -> vec2<f32> {
    return f.rg * 2.0 - 1.0;
}

// ---------------------------------------------------------- background ---

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    // Position on screen, -1 to 1 both ways.
    @location(0) ndc: vec2<f32>,
};

// One triangle that covers the whole view.
@vertex
fn sky_vs(@builtin(vertex_index) index: u32) -> SkyOut {
    var corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0),
    );
    let xy = corners[index];
    var out: SkyOut;
    out.clip = vec4<f32>(xy, 0.0, 1.0);
    out.ndc = xy;
    return out;
}

// A calm studio backdrop with a horizon: the sky lightens gently towards
// the top, and below the horizon lies a slightly darker ground that
// darkens a little more towards your feet. The horizon follows the camera
// as it tilts, so you always know which way is up.
@fragment
fn sky_fs(in: SkyOut) -> SceneOut {
    var out: SceneOut;
    out.color = sky_color(in);
    // Flat views have one plain colour: nothing to smooth.
    if frame.shadow_info.z > 0.5 && frame.view.x < 0.5 {
        out.color = vec4<f32>(unbanded(out.color.rgb, in.clip.xy), 1.0);
    }
    out.facing = vec4<f32>(0.0);
    return out;
}

// `c` nudged by up to half a level of the image's 255, by an amount fixed
// for each pixel. The backdrop's gradient is so slow that a level is many
// pixels wide, and shows as a stripe; nudged, each level gives way to the
// next pixel by pixel instead. The nudge is made in the image's own sRGB
// steps, whose size in linear light is close to 1.85 times the square
// root (within a tenth over the backdrops' range).
fn unbanded(c: vec3<f32>, at: vec2<f32>) -> vec3<f32> {
    return nudged(c, 0.0, at);
}

// The same for light laid on a picture about `under` bright.
fn nudged(c: vec3<f32>, under: f32, at: vec2<f32>) -> vec3<f32> {
    let p = floor(at);
    let noise = fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    let level = 1.85 * sqrt(max(c + vec3<f32>(under), vec3<f32>(0.0)));
    return max(c + level * noise / 255.0, vec3<f32>(0.0));
}

fn sky_color(in: SkyOut) -> vec4<f32> {
    // Flat views have no horizon: a plain, calm backdrop.
    if frame.view.x > 0.5 {
        return vec4<f32>(frame.sky_horizon.rgb, 1.0);
    }
    let far = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let direction = normalize(far.xyz / far.w - frame.camera.xyz);
    let elevation = direction.z;
    let sky = mix(frame.sky_horizon.rgb, frame.sky_top.rgb, smoothstep(0.0, 0.7, elevation));
    // Without a horizon line (decision 0230) the gradient runs on from
    // the horizon's colour down to the ground's, with no edge between.
    if frame.look.x < 0.5 {
        let below = mix(frame.sky_horizon.rgb, frame.ground.rgb, smoothstep(0.0, 0.6, -elevation));
        return vec4<f32>(select(below, sky, elevation >= 0.0), 1.0);
    }
    let ground = frame.ground.rgb * mix(1.0, 0.8, smoothstep(0.0, 0.7, -elevation));
    // Soften the horizon over about one pixel, so it never looks jagged.
    let edge = max(fwidth(elevation), 1e-5);
    let above = smoothstep(-edge, edge, elevation);
    return vec4<f32>(mix(ground, sky, above), 1.0);
}

// ---------------------------------------------------------------- grid ---

struct GridOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec2<f32>,
};

// One large square on the grid's plane (the ground, or an upright plane
// facing a flat side view), drawn as two triangles. The grid lines
// themselves are computed per pixel in the fragment shader.
@vertex
fn grid_vs(@builtin(vertex_index) index: u32) -> GridOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let xy = corners[index] * frame.grid.w;
    let world = frame.grid_u.xyz * xy.x + frame.grid_v.xyz * xy.y;
    var out: GridOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.world = xy;
    return out;
}

// How strongly a pixel lies on a grid line of the given spacing (0 to 1).
// Lines are one pixel wide whatever the distance, and a level fades out
// when its lines would be closer together than a few pixels, which avoids
// shimmering patterns in the distance.
fn grid_line(coord: vec2<f32>, spacing: f32) -> f32 {
    let cell = coord / spacing;
    let per_pixel = max(fwidth(cell), vec2<f32>(1e-6, 1e-6));
    let distance_to_line = abs(fract(cell - 0.5) - 0.5) / per_pixel;
    let on_line = 1.0 - min(min(distance_to_line.x, distance_to_line.y), 1.0);
    let density = max(per_pixel.x, per_pixel.y);
    let level_fade = 1.0 - smoothstep(0.08, 0.25, density);
    return on_line * level_fade;
}

@fragment
fn grid_fs(in: GridOut) -> @location(0) vec4<f32> {
    let minor = grid_line(in.world, frame.grid.x);
    let major = grid_line(in.world, frame.grid.y);
    let super_ = grid_line(in.world, frame.grid.z);

    // A finite grid around the point the camera looks at, fading softly
    // to nothing, so it reads as a work surface rather than an endless
    // floor. Zooming out widens it.
    let reach = frame.focus.w;
    let focus = vec2<f32>(dot(frame.focus.xyz, frame.grid_u.xyz), dot(frame.focus.xyz, frame.grid_v.xyz));
    let distance = length(in.world - focus);
    let distance_fade = 1.0 - smoothstep(reach * 0.25, reach, distance);

    let strength = frame.grid_strength;
    let line = max(max(minor * strength.x, major * strength.y), super_ * strength.z) * distance_fade;
    let alpha = min(line * frame.grid_colour.w, 1.0);
    // Soft shadows under objects (decision 0230), on the ground of a
    // perspective view only.
    var shadow = 0.0;
    if frame.view.x < 0.5 {
        let count = u32(frame.shadow_info.x);
        for (var i = 0u; i < count; i = i + 1u) {
            let s = frame.shadows[i];
            let d = length(in.world - s.xy) / max(s.z, 1.0);
            shadow = max(shadow, s.w * (1.0 - smoothstep(0.25, 1.15, d)));
        }
    }
    // The line over the shadow, as one colour and coverage.
    let total = alpha + shadow * (1.0 - alpha);
    if total <= 0.002 {
        discard;
    }
    return vec4<f32>(frame.grid_colour.rgb * alpha / total, total);
}

// --------------------------------------------------------------- lines ---

struct LineIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) world: vec3<f32>,
};

@vertex
fn line_vs(in: LineIn) -> LineOut {
    var out: LineOut;
    out.clip = frame.view_proj * vec4<f32>(in.position, 1.0);
    out.color = in.color;
    out.world = in.position;
    return out;
}

// The axes. Those on the ground lie exactly where a shape lying on the
// ground (a plane, a disc, the underside of a box) has a face, and faces
// are drawn exactly where they are (decision 0318). So that such a line
// draws cleanly over the face instead of flickering with it, each of its
// points is brought towards the camera by what two pixels of the ground's
// slope come to in depth: too little to pass anything standing on the
// ground.
@vertex
fn axis_vs(in: LineIn) -> LineOut {
    var out: LineOut;
    out.clip = axis_clip(in.position);
    out.color = in.color;
    out.world = in.position;
    return out;
}

fn axis_clip(world: vec3<f32>) -> vec4<f32> {
    var clip = frame.view_proj * vec4<f32>(world, 1.0);
    if abs(world.z) < 0.001 && clip.w > 1e-5 {
        clip.z += ground_slope(world, clip) * clip.w;
    }
    return clip;
}

// What two pixels of the ground's slope come to in depth at `world`, a
// point on the ground drawn at `clip`, and a few of the depth image's
// steps besides (as much as faces are pushed behind their own edges).
fn ground_slope(world: vec3<f32>, clip: vec4<f32>) -> f32 {
    let size = max(frame.view.yz, vec2<f32>(1.0, 1.0));
    // Two points a little way off on the ground: how the depth changes
    // across the screen between them is the ground's slope.
    let step = max(distance(world, frame.camera.xyz), 1.0) * 0.01;
    let a = frame.view_proj * vec4<f32>(world + vec3<f32>(step, 0.0, 0.0), 1.0);
    let b = frame.view_proj * vec4<f32>(world + vec3<f32>(0.0, step, 0.0), 1.0);
    let steps = 5e-7;
    if a.w < 1e-5 || b.w < 1e-5 {
        return steps;
    }
    let here = clip.xyz / clip.w;
    let da = a.xyz / a.w - here;
    let db = b.xyz / b.w - here;
    let pa = da.xy * size * 0.5;
    let pb = db.xy * size * 0.5;
    let det = pa.x * pb.y - pa.y * pb.x;
    // The ground seen edge-on has no slope to speak of: its lines are
    // hardly seen either.
    if abs(det) < 1e-9 {
        return steps;
    }
    let slope = vec2<f32>(da.z * pb.y - db.z * pa.y, pa.x * db.z - pb.x * da.z) / det;
    return min(2.0 * max(abs(slope.x), abs(slope.y)), 1e-3) + steps;
}

// Lines on the ground fade with distance like the grid.
fn ground_fade(world: vec3<f32>) -> f32 {
    let height = abs(frame.camera.z);
    let reach = max(2000.0, height * 6.0);
    let distance = length(world.xy - frame.camera.xy);
    // Flat views show the axes in full.
    let on_ground = select(1.0, 0.0, abs(world.z) > 0.001 || frame.view.x > 0.5);
    return 1.0 - on_ground * smoothstep(reach * 0.35, reach, distance);
}

@fragment
fn line_fs(in: LineOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color.rgb, in.color.a * ground_fade(in.world));
}

// -------------------------------------------------------------- strips ---

// A line a set number of pixels wide: two triangles along it on screen.
// It fades its own sides (decision 0316): each pixel gets as much of the
// line's colour as the line's width covers of it, worked out from the
// line itself in the fragment shader, so it is smooth at every slope
// whether or not the image has several samples a pixel. For that its
// triangles reach `frame.lines.y` pixels further to each side, so they
// cover every pixel (and every sample) that the line touches. With 0
// there it is drawn as before: only its own width, by the samples alone.
struct Strip {
    clip: vec4<f32>,
    // The line on screen, in pixels from the image's middle (y up): the
    // direction across it (xy), how far along that it lies (z), and half
    // its width (w).
    line: vec4<f32>,
    // The end this corner is at, and whether that is `b`.
    here: vec4<f32>,
    at_b: bool,
    // Where the strip starts and ends along its own direction: for lines
    // that fade their ends too.
    ends: vec2<f32>,
};

// An edge shorter than this on screen, in pixels, is smoothed by the
// image's samples alone where it has several: a line that short has no
// slope to see, and the edges of a heavy shape, millions of them a pixel
// or so long, would cost far more to draw three times as wide.
const SHORT_EDGE = 3.0;

// Corner `index` (0 to 5) of the strip from `a` to `b` (in clip space),
// `half` pixels to each side and running `cap` pixels past its ends, and
// `fringe` more where it fades its ends. With `spare_short` a line under
// `SHORT_EDGE` doesn't fade its sides.
fn strip(
    a: vec4<f32>,
    b: vec4<f32>,
    index: u32,
    half: f32,
    cap: f32,
    fringe: f32,
    spare_short: bool,
) -> Strip {
    // Which end and which side each of the six corners is.
    var ends = array<f32, 6>(0.0, 1.0, 1.0, 0.0, 1.0, 0.0);
    var sides = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);
    let at_b = ends[index] > 0.5;
    var ca = a;
    var cb = b;
    var out: Strip;
    out.at_b = at_b;
    // An end behind the camera is brought to just in front of it along
    // the line, so the strip's direction on screen stays right.
    let near = 1e-4;
    if ca.w < near && cb.w < near {
        // Both: nothing to draw.
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 0.0);
        return out;
    }
    if ca.w < near {
        ca = mix(ca, cb, (near - ca.w) / (cb.w - ca.w));
    } else if cb.w < near {
        cb = mix(cb, ca, (near - cb.w) / (ca.w - cb.w));
    }
    let size = max(frame.view.yz, vec2<f32>(1.0, 1.0));
    let pa = ca.xy / max(ca.w, near) * size * 0.5;
    let pb = cb.xy / max(cb.w, near) * size * 0.5;
    let length_px = length(pb - pa);
    var along = vec2<f32>(1.0, 0.0);
    if length_px > 1e-5 {
        along = (pb - pa) / length_px;
    }
    let across = vec2<f32>(-along.y, along.x);
    let here = select(ca, cb, at_b);
    out.here = here;
    let outwards = select(-along, along, at_b);
    let short = spare_short && length_px < SHORT_EDGE && frame.view.w > 1.5;
    let side_fringe = select(frame.lines.y, 0.0, short);
    let push = across * sides[index] * (half + side_fringe) + outwards * (cap + fringe);
    // The fringe goes on along the strip's own slope in depth, so that
    // reaching further changes nothing about the depth in between.
    let slope = (cb.z / max(cb.w, near) - ca.z / max(ca.w, near)) / max(length_px + 2.0 * cap, 1.0);
    let deeper = select(-slope, slope, at_b) * fringe;
    out.clip = vec4<f32>(here.xy + push * 2.0 / size * here.w, here.z + deeper * here.w, here.w);
    // Measured from the end further from the camera: the other can be
    // brought to just in front of it, millions of pixels off the image.
    let from_b = cb.w > ca.w;
    let known = select(pa, pb, from_b);
    // As good as endlessly wide when its sides aren't to fade.
    out.line = vec4<f32>(across, dot(across, known), select(half, 1e9, short));
    let start = dot(along, known) - select(0.0, length_px, from_b);
    out.ends = vec2<f32>(start - cap, start + length_px + cap);
    return out;
}

// The pixel at `position` as strips are measured: from the image's
// middle, y up.
fn strip_place(position: vec2<f32>) -> vec2<f32> {
    let size = max(frame.view.yz, vec2<f32>(1.0, 1.0));
    return vec2<f32>(position.x - size.x * 0.5, size.y * 0.5 - position.y);
}

// How much of the pixel at `position` the line's width covers: the
// overlap of the pixel, half a pixel each way of its middle, with it.
//
// A pixel a line or dot covers nothing of is drawn with nothing of its
// colour, and never left out with `discard`: nothing of a colour laid
// over a pixel leaves it as it is (and no depth is written with it), but
// a shader that may discard has to be run before the pixel's depth can
// be settled, which made a heavy shape's edges a fifth slower and its
// dots up to two thirds on the software driver.
fn strip_cover(position: vec2<f32>, line: vec4<f32>) -> f32 {
    if frame.lines.y <= 0.0 {
        return 1.0;
    }
    let aside = dot(strip_place(position), line.xy) - line.z;
    return clamp(min(aside + 0.5, line.w) - max(aside - 0.5, -line.w), 0.0, 1.0);
}

// The same for its length, for a line that fades its ends too.
fn strip_ends_cover(position: vec2<f32>, line: vec4<f32>, ends: vec2<f32>) -> f32 {
    if frame.lines.y <= 0.0 {
        return 1.0;
    }
    let along = dot(strip_place(position), vec2<f32>(line.y, -line.x));
    return clamp(min(along + 0.5, ends.y) - max(along - 0.5, ends.x), 0.0, 1.0);
}

// --------------------------------------------------------------- faces ---

struct FaceOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world: vec3<f32>,
    // The UV, for the checker and stretch views (objects' meshes only).
    @location(3) uv: vec2<f32>,
    // The vertex colour (decision 0205), sRGB with alpha; white elsewhere.
    @location(4) vertex_colour: vec4<f32>,
};

// Soft studio lighting, tuned to feel calm rather than crisp:
// - a sky-and-ground fill light, so no side is ever dark;
// - one key light from the front, above and to the left, "wrapped" so its
//   light bends gently past the edges and neighbouring sides differ softly;
// - a faint light from the camera, so the shade drifts gently across each
//   face instead of every face being one flat colour;
// - a faint brightening where a surface turns away from view, which
//   rounds off silhouettes;
// - slightly darker shading close to the ground, as if the floor blocks a
//   little light, so shapes sit on the grid instead of floating.
//
// Faces are drawn from both sides; seen from behind (the underside of a
// plane, the inside of an open cylinder) the light treats the back as the
// front, a little darker, so the inside of a shape still reads as inside.
fn shade(in: FaceOut, front: bool) -> vec4<f32> {
    return shade_turned(in, front, 0.0);
}

// The key light turned `turn` radians round the up axis: a painted
// surface's light turn (object.surface.y), so the Material mode's preview
// can turn its light in Lit and Toon as well as Realistic (decision 0291).
fn turned_key(turn: f32) -> vec3<f32> {
    let key = normalize(vec3<f32>(-0.3, -0.35, 0.9));
    return vec3<f32>(
        key.x * cos(turn) - key.y * sin(turn),
        key.x * sin(turn) + key.y * cos(turn),
        key.z,
    );
}

fn shade_turned(in: FaceOut, front: bool, turn: f32) -> vec4<f32> {
    let n = select(-normalize(in.normal), normalize(in.normal), front);
    let back = select(0.8, 1.0, front);
    let to_camera = normalize(frame.camera.xyz - in.world);

    let key = turned_key(turn);
    let wrap = 0.5;
    let diffuse = max((dot(n, key) + wrap) / (1.0 + wrap), 0.0);
    let fill = mix(0.36, 0.50, n.z * 0.5 + 0.5);
    let facing = max(dot(n, to_camera), 0.0);
    // The look's lights (decision 0230): the key light and the light from
    // the camera; the standard look has 0.5 and 0.12.
    let headlight = frame.look.z * facing;
    let rim = 0.06 * pow(1.0 - facing, 3.0);
    let contact = mix(0.80, 1.0, smoothstep(0.0, 80.0, in.world.z));

    // With warmth (decision 0230: the Dusk look) the key light turns warm
    // and the rest of the light, the shade, cool blue.
    let warmth = frame.shadow_info.y;
    let warm = mix(vec3<f32>(1.0), vec3<f32>(1.08, 0.94, 0.78), warmth);
    let cool = mix(vec3<f32>(1.0), vec3<f32>(0.82, 0.9, 1.12), warmth);
    let lit = (cool * (fill + headlight) + warm * frame.look.y * diffuse) * contact + vec3<f32>(rim);
    // The key light's shine: a soft highlight where it reflects towards
    // the camera.
    let shine = frame.look.w * pow(max(dot(reflect(-key, n), to_camera), 0.0), 24.0) * back;
    return vec4<f32>(rolled_off(in.color.rgb * lit * back + warm * shine), in.color.a);
}

// Very bright light rolls off gently towards white instead of flattening
// into it (decision 0316), so white materials keep their form under the
// key light and its shine. Everything up to `knee` is left exactly as it
// is; the curve leaves it without a corner.
fn rolled_off(c: vec3<f32>) -> vec3<f32> {
    if frame.shadow_info.z < 0.5 {
        return c;
    }
    let knee = 0.8;
    let room = 1.0 - knee;
    let over = max(c - vec3<f32>(knee), vec3<f32>(0.0)) / room;
    return min(c, vec3<f32>(knee)) + room * over / sqrt(1.0 + over * over);
}

// ------------------------------------------------------------- overlay ---

// Points and thick lines for the Points, Edges and Polygons modes, a fixed
// number of pixels wide whatever the distance. Each is one record (a point
// has both ends in the same place) drawn as two triangles, six corners
// worked out here and pushed out on screen from the point (or the line's
// ends). Points are cut round in the fragment shader, with a soft
// one-pixel rim. frame.view.yz holds the image's size in pixels.

struct SpriteIn {
    @location(0) a: vec3<f32>,
    @location(1) b: vec3<f32>,
    @location(2) width: f32,
    @location(3) color: vec4<f32>,
    // How far its rim reaches past it, in pixels.
    @location(4) rim: f32,
};

struct SpriteOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    // Where in the square this is (-1 to 1 each way), for cutting points
    // round.
    @location(1) corner: vec2<f32>,
    // 1 for a point (cut round), 0 for a line.
    @location(2) round: f32,
    // One pixel, in corner units.
    @location(3) pixel: f32,
    // For a line, its `Strip`'s.
    @location(4) @interpolate(flat) line: vec4<f32>,
    @location(5) @interpolate(flat) ends: vec2<f32>,
    // For a rim: how far it reaches past what it is round, in pixels, and
    // how much of itself it leaves out under that.
    @location(6) @interpolate(flat) rim: vec2<f32>,
};

@vertex
fn sprite_vs(@builtin(vertex_index) index: u32, in: SpriteIn) -> SpriteOut {
    return sprite(index, in, in.width);
}

// The sprite `in` drawn `width` pixels wide.
fn sprite(index: u32, in: SpriteIn, width: f32) -> SpriteOut {
    let i = index % 6u;
    var out: SpriteOut;
    out.color = in.color;
    out.pixel = 2.0 / max(width, 1.0);
    // Half the width, in pixels.
    let half = width * 0.5;
    let a = frame.view_proj * vec4<f32>(in.a, 1.0);
    if any(in.a != in.b) {
        // A line, running a little past its ends so joined lines meet
        // without gaps, and fading them as it does its sides.
        let b = frame.view_proj * vec4<f32>(in.b, 1.0);
        let s = strip(a, b, i, half, half, frame.lines.y, false);
        out.clip = s.clip;
        out.line = s.line;
        out.ends = s.ends;
        return out;
    }
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let size = max(frame.view.yz, vec2<f32>(1.0, 1.0));
    out.corner = corners[i];
    out.round = 1.0;
    out.clip = vec4<f32>(a.xy + out.corner * half * 2.0 / size * a.w, a.z, a.w);
    return out;
}

// How much of a dot shows at `corner` (-1 to 1 each way), `pixel` being
// one pixel there: cut round, with a soft rim a pixel wide.
fn dot_cover(corner: vec2<f32>, pixel: f32) -> f32 {
    return 1.0 - smoothstep(1.0 - pixel, 1.0, length(corner));
}

@fragment
fn sprite_fs(in: SpriteOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color.rgb, in.color.a * sprite_cover(in));
}

// How much of its pixel the sprite covers.
fn sprite_cover(in: SpriteOut) -> f32 {
    if in.round < 0.5 {
        return strip_cover(in.clip.xy, in.line) * strip_ends_cover(in.clip.xy, in.line, in.ends);
    }
    return dot_cover(in.corner, in.pixel);
}

// Rims (decision 0372): round everything drawn over the model lies a thin
// rim that takes most of the light away, so that it stands out from any
// model, or its rim does. All rims are drawn before any line or dot, so
// none cuts into its neighbour; and where rims cross the darker counts,
// not both, so there are no spots where lines meet. For that each rim is
// drawn twice over the same pixels: first how much light each pixel
// keeps, the least of all of them, in the image's alpha (which is 1
// everywhere otherwise); then every pixel is darkened by it, and its
// alpha put back to 1. How the two are mixed in is in pipelines.rs, `Blend`.
//
// Under a see-through line its own rim is left out: the line would be
// dull if it lay on the dark.
//
// `color.a` is how strong the rim is there.
@vertex
fn sprite_rim_vs(@builtin(vertex_index) index: u32, in: SpriteIn) -> SpriteOut {
    var out = sprite(index, in, in.width + 2.0 * in.rim);
    out.rim = vec2<f32>(in.rim, rim_hole(in.color.a));
    if in.rim <= 0.0 {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }
    out.color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    return out;
}

// How much of a rim is left out under a line this opaque.
fn rim_hole(alpha: f32) -> f32 {
    return clamp((1.0 - alpha) * 5.0, 0.0, 1.0);
}

@fragment
fn rim_fs(in: SpriteOut) -> @location(0) vec4<f32> {
    let past = in.rim.x;
    var own = in;
    own.line.w = max(in.line.w - past, 0.0);
    own.ends = vec2<f32>(in.ends.x + past, in.ends.y - past);
    let size = max(1.0 - past * in.pixel, 0.05);
    own.corner = in.corner / size;
    own.pixel = in.pixel / size;
    let hole = in.rim.y * sprite_cover(own);
    let dark = in.color.a * sprite_cover(in) * (1.0 - hole) * (1.0 - frame.rims.w);
    return vec4<f32>(0.0, 0.0, 0.0, 1.0 - dark);
}

@fragment
fn rim_laid_fs(in: SpriteOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}

// The axes as strips one pixel wide, one instance a piece: where lines
// fade their own sides (`frame.lines.y`), as the GPU's own lines can't.
struct AxisStripOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) world: vec3<f32>,
    // Its `Strip`'s.
    @location(2) @interpolate(flat) line: vec4<f32>,
};

@vertex
fn axis_strip_vs(
    @builtin(vertex_index) index: u32,
    @location(0) a: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) b: vec3<f32>,
) -> AxisStripOut {
    let s = strip(axis_clip(a), axis_clip(b), index % 6u, 0.5, 0.0, 0.0, false);
    var out: AxisStripOut;
    out.clip = s.clip;
    out.color = color;
    out.world = select(a, b, s.at_b);
    out.line = s.line;
    return out;
}

@fragment
fn axis_strip_fs(in: AxisStripOut) -> @location(0) vec4<f32> {
    let cover = strip_cover(in.clip.xy, in.line);
    return vec4<f32>(in.color.rgb, in.color.a * ground_fade(in.world) * cover);
}

// ------------------------------------------------------------- objects ---

// Each object's mesh stays on the GPU in its own space; these say where
// it is and how to draw it this frame (see mesh_draw.rs).
struct Object {
    model: mat4x4<f32>,
    // The model matrix's inverse transposed, for normals.
    normal: mat4x4<f32>,
    edge_color: vec4<f32>,
    point_color: vec4<f32>,
    // x: point size in pixels; y: -1 when the placement mirrors the shape;
    // z: the average edge length in the world; w: how faint a dense
    // wireframe may fade.
    options: vec4<f32>,
    // What the surface shows (decision 0102): x: 6 a matcap (decision
    // 0304; y: which; z: 1 darkened by a mask, decision 0310), 5 vertex colours
    // (decision 0205), 4 painted (decision 0177), 0 its colours, 1 a
    // checker, 2 how its UVs stretch, 3 the numbered checker image
    // (decision 0107); y: checker squares across the
    // texture; z: the texel density (texture widths per world centimetre)
    // the stretch view compares with; w: for painted, the preview
    // (decision 0198): 0 lit, 1 unlit, 2 toon, 3 Godot, 4 values, 5 squint,
    // 6 Godot toon, 7 realistic, 8 roughness, 9 metal (decision 0207);
    // for painted, y: how far the light is turned (radians; the realistic
    // sun, and the Lit and Toon key light, decision 0291).
    surface: vec4<f32>,
    // The outline (decision 0201): colour (rgb, linear) and width in
    // centimetres (w).
    outline: vec4<f32>,
    // x: 1 for a selected object, outlined (decision 0220); y: how bright
    // a painted glow is (1 as painted).
    marks: vec4<f32>,
    // x: its level (leads.rs): how many times over its faces are brought
    // a hair nearer.
    lead: vec4<f32>,
    // The material colours by slot, four to a row, each sRGB bytes (red
    // lowest) with 255 above; 0 for the standard surface colour.
    materials: array<vec4<u32>, 16>,
};

@group(1) @binding(0) var<uniform> object: Object;
// `c` turned `turn` of the way round the colour wheel, its brightness
// kept: a rotation about the grey axis (Rodrigues).
fn hue_turned(c: vec3<f32>, turn: f32) -> vec3<f32> {
    if turn <= 0.0 {
        return c;
    }
    let a = turn * 6.2831853;
    let k = vec3<f32>(0.57735027, 0.57735027, 0.57735027);
    let ca = cos(a);
    let turned = c * ca + cross(k, c) * sin(a) + k * dot(k, c) * (1.0 - ca);
    return clamp(turned, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The numbered checker image (decision 0107), its first row the top of
// the texture square, and how it is read (repeating, smoothed, with
// smaller copies for far away).
@group(1) @binding(1) var grid_image: texture_2d<f32>;
@group(1) @binding(2) var grid_sampler: sampler;
// A painted surface's roughness (red), metal (green) and height (blue),
// linear, and its glow (decision 0207); a single pixel for a texture set
// without them.
@group(1) @binding(3) var surface_image: texture_2d<f32>;
@group(1) @binding(4) var glow_image: texture_2d<f32>;

// The shapes' surface colour, linear space (geometry.rs CUBE_COLOR).
const SHAPE_COLOR = vec4<f32>(0.5, 0.5, 0.51, 1.0);

// A mesh's vertex, read from its two streams side by side: the place and
// shading direction from the hot one, the rest from the cold one.
struct MeshIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) material: u32,
    @location(3) uv: vec2<f32>,
    @location(4) colour: vec4<f32>,
};

// An sRGB colour as linear light.
fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

// The surface colour of material slot `slot` (decision 0074).
fn material_color(slot: u32) -> vec4<f32> {
    let s = slot & 63u;
    let packed = object.materials[s / 4u][s % 4u];
    if packed == 0u {
        return SHAPE_COLOR;
    }
    return vec4<f32>(srgb_to_linear(unpack4x8unorm(packed).rgb), 1.0);
}

fn object_world(position: vec3<f32>) -> vec3<f32> {
    return (object.model * vec4<f32>(position, 1.0)).xyz;
}

// `clip`, where `world` on a face turned to `normal` is drawn, brought
// nearer by the object's level (leads.rs, decision 0365), so that of two
// shapes with faces in one plane the same one always shows.
//
// The face is taken to be moved straight out from itself, by a set part
// of a pixel. In depth that is the same amount all over a flat face,
// however it lies, near and far: `frame.lead` over the distance from the
// camera to the face's plane. So two shapes' faces in one plane never
// cross. Only where a face is seen all but edge-on is it held back, to a
// few pixels.
//
// Inside one shape the same holds for its layers (layers.rs, decision
// 0372): polygons lying over others in one plane bring their own number
// with them, and are that much nearer still. `lie` is a vertex's material:
// above the slot's 6 bits the layer has 2, and the true facing 24, for
// faces whose corners are shaded softly: `shaded` isn't the face's then.
fn led(clip: vec4<f32>, world: vec3<f32>, shaded: vec3<f32>, lie: u32) -> vec4<f32> {
    let level = object.lead.x + f32((lie >> 6u) & 3u);
    let normal = true_facing(lie >> 8u, shaded);
    let size = length(normal);
    if level <= 0.0 || !(size > 0.0) {
        return clip;
    }
    let out = normal / size;
    let edge_on = 1.0 / 256.0;
    var nearer = 0.0;
    if frame.view.x > 0.5 {
        let along = cross(frame.screen_right.xyz, frame.screen_up.xyz);
        nearer = (frame.lead.y + frame.lead.z) / max(abs(dot(out, along)), edge_on);
    } else {
        let away = max(abs(dot(out, world - frame.camera.xyz)), abs(clip.w) * edge_on);
        nearer = (frame.lead.y * clip.w + frame.lead.z) / max(away, 1e-6);
    }
    return vec4<f32>(clip.xy, clip.z + level * frame.lead.x * nearer, clip.w);
}

// The facing packed in `bits` (`packed` in layers.rs), in the world; or
// `shaded` for none.
fn true_facing(bits: u32, shaded: vec3<f32>) -> vec3<f32> {
    if bits == 0u {
        return shaded;
    }
    let halves = vec2<f32>(f32((bits & 0xfffu) - 1u), f32(((bits >> 12u) & 0xfffu) - 1u));
    let flat = halves / 4094.0 * 2.0 - 1.0;
    let z = 1.0 - abs(flat.x) - abs(flat.y);
    let fold = max(-z, 0.0);
    let back = select(flat + fold, flat - fold, flat >= vec2<f32>(0.0));
    return (object.normal * vec4<f32>(back, z, 0.0)).xyz;
}

@vertex
fn mesh_face_vs(in: MeshIn) -> FaceOut {
    var out = mesh_face(in);
    out.clip = led(out.clip, out.world, out.normal, in.material);
    return out;
}

// The faces exactly where they are: for the depth that lines are hidden
// behind.
@vertex
fn mesh_unled_vs(in: MeshIn) -> FaceOut {
    return mesh_face(in);
}

fn mesh_face(in: MeshIn) -> FaceOut {
    let world = object_world(in.position);
    var out: FaceOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.normal = (object.normal * vec4<f32>(in.normal, 0.0)).xyz;
    out.color = material_color(in.material);
    out.world = world;
    out.uv = in.uv;
    out.vertex_colour = in.colour;
    return out;
}

// The stretch view's colours: even, a little off, far off.
const EVEN = vec3<f32>(0.20, 0.55, 0.36);
const SOME = vec3<f32>(0.85, 0.70, 0.18);
const FAR = vec3<f32>(0.80, 0.18, 0.16);
// A surface with no room on the texture (no UVs, or squashed flat).
const NO_ROOM = vec3<f32>(0.55, 0.25, 0.60);

// The colour the surface shows (decision 0102): its own, a checker laid on
// by its UVs (tinted across the square so turns and mirrors show), or how
// much its UVs stretch here. The stretch is read from how the UV and the
// world position change across the pixel: their ratio is the map from the
// surface to the texture, whose two stretches (largest and smallest) say
// how unevenly (their ratio) and how big (their product, against the
// object's texel density) the texture lies.
fn surface_color(in: FaceOut) -> vec4<f32> {
    let dpx = dpdx(in.world);
    let dpy = dpdy(in.world);
    let dux = dpdx(in.uv);
    let duy = dpdy(in.uv);
    let mode = object.surface.x;
    if mode < 0.5 {
        return in.color;
    }
    if mode > 4.5 {
        // Vertex colours (decision 0205), laid over the material's colour
        // by their alpha.
        let v = in.vertex_colour;
        return vec4<f32>(mix(in.color.rgb, srgb_to_linear(v.rgb), v.a), in.color.a);
    }
    if mode > 3.5 {
        // Painted (decision 0177): this material slot's texture, already
        // laid over the material's own colour (decision 0334), or that
        // colour alone where the slot has no paint.
        if textureDimensions(grid_image).x < 2u {
            return in.color;
        }
        // Squinting reads a smaller copy: about 16 times blurrier.
        let blur = select(1.0, 16.0, abs(object.surface.w - 5.0) < 0.5);
        let flip = vec2<f32>(1.0, -1.0) * blur;
        let at = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
        let c = textureSampleGrad(grid_image, grid_sampler, at, dux * flip, duy * flip);
        // An alpha card (decision 0276) hands its alpha on, to be cut out.
        // (Any other's only says what counts in its smaller copies.)
        return vec4<f32>(c.rgb, select(in.color.a, c.a, cut_out()));
    }
    if mode > 2.5 {
        // The image's first row is the top of the square (V = 1).
        let flip = vec2<f32>(1.0, -1.0);
        let at = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
        let c = textureSampleGrad(grid_image, grid_sampler, at, dux * flip, duy * flip);
        // Each object's own colours (decision 0243): turned round the
        // colour wheel by object.surface.y.
        return vec4<f32>(hue_turned(c.rgb, object.surface.y), 1.0);
    }
    if mode < 1.5 {
        let squares = max(object.surface.y, 1.0);
        let cell = vec2<i32>(floor(in.uv * squares));
        let odd = ((cell.x + cell.y) % 2 + 2) % 2;
        let light = select(0.82, 0.30, odd == 1);
        let t = fract(in.uv);
        let tint = vec3<f32>(0.62 + 0.38 * t.x, 0.62 + 0.38 * t.y, 0.78);
        return vec4<f32>(tint * light, 1.0);
    }
    let across = cross(dpx, dpy);
    if length(dpx) < 1e-12 || length(across) < 1e-20 {
        return vec4<f32>(NO_ROOM, 1.0);
    }
    let t = normalize(dpx);
    let b = normalize(cross(normalize(across), t));
    let px = vec2<f32>(length(dpx), 0.0);
    let py = vec2<f32>(dot(dpy, t), dot(dpy, b));
    let det = px.x * py.y - py.x * px.y;
    if abs(det) < 1e-20 {
        return vec4<f32>(NO_ROOM, 1.0);
    }
    let inverse = mat2x2<f32>(vec2<f32>(py.y, -px.y), vec2<f32>(-py.x, px.x)) * (1.0 / det);
    let j = mat2x2<f32>(dux, duy) * inverse;
    let a = transpose(j) * j;
    let trace = a[0][0] + a[1][1];
    let d = a[0][0] * a[1][1] - a[0][1] * a[1][0];
    let spread = sqrt(max(trace * trace / 4.0 - d, 0.0));
    let most = sqrt(max(trace / 2.0 + spread, 0.0));
    let least = sqrt(max(trace / 2.0 - spread, 0.0));
    if most < 1e-12 {
        return vec4<f32>(NO_ROOM, 1.0);
    }
    let uneven = log2(most / max(least, most * 1e-4));
    let size = sqrt(most * least) / max(object.surface.z, 1e-20);
    // Which part is shown (decision 0244): 0 both, 1 the angle (one way
    // more than the other) only, 2 the size only.
    let sized = abs(log2(max(size, 1e-6)));
    var off = max(uneven, sized);
    if abs(object.surface.w - 1.0) < 0.5 {
        off = uneven;
    } else if abs(object.surface.w - 2.0) < 0.5 {
        off = sized;
    }
    // 1.5 times off is SOME; twice off is FAR.
    let half = 0.585;
    var c: vec3<f32>;
    if off < half {
        c = mix(EVEN, SOME, off / half);
    } else {
        c = mix(SOME, FAR, clamp((off - half) / (1.0 - half), 0.0, 1.0));
    }
    return vec4<f32>(c, 1.0);
}

// Whether a painted surface is cut out by its texture's alpha (decision
// 0276): marks.x's second bit.
fn cut_out() -> bool {
    return object.surface.x > 3.5 && object.surface.x < 4.5
        && (u32(object.marks.x + 0.5) & 2u) != 0u;
}

// A mirrored placement turns the faces inside out: what the GPU sees as
// the back is the outside.
@fragment
fn mesh_face_fs(in: FaceOut, @builtin(front_facing) front: bool) -> SceneOut {
    let outside = front == (object.options.y > 0.0);
    var surface = in;
    surface.color = surface_color(in);
    if cut_out() {
        // An alpha card's see-through parts (decision 0276), cut at a
        // half as games cut them (alpha scissor).
        if surface.color.a < 0.5 {
            discard;
        }
        surface.color.a = in.color.a;
    }
    var out: SceneOut;
    if object.surface.x > 3.5 && object.surface.x < 4.5 {
        // The realism channels (decision 0207), where painted.
        let at = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
        let s = textureSample(surface_image, grid_sampler, at);
        let g = textureSample(glow_image, grid_sampler, at);
        let known = textureDimensions(surface_image).x > 1u;
        let h = select(0.5, s.b, known);
        let realism = Realism(select(0.8, s.r, known), select(0.0, s.g, known), g.rgb * object.marks.y, h);
        // The height channel's bumps (decision 0211): the surface turned
        // by how fast the height changes across the pixel (bump mapping
        // from screen-space changes, needing no tangents).
        let dhx = dpdx(h) * object.surface.z;
        let dhy = dpdy(h) * object.surface.z;
        if object.surface.z > 0.0 {
            let dpx = dpdx(in.world);
            let dpy = dpdy(in.world);
            let n0 = normalize(in.normal);
            let r1 = cross(dpy, n0);
            let r2 = cross(n0, dpx);
            let det = dot(dpx, r1);
            let grad = sign(det) * (dhx * r1 + dhy * r2);
            let bumped = abs(det) * n0 - grad;
            if length(bumped) > 1e-12 {
                surface.normal = normalize(bumped);
            }
        }
        if object.surface.w > 0.5 {
            out.color = preview(surface, outside, realism);
        } else {
            out.color = shade_turned(surface, outside, object.surface.y);
        }
    } else if object.surface.x > 5.5 && object.surface.x < 6.5 {
        // A matcap (decision 0304): the sculpt's look in Sculpt mode. With
        // a mask (z, decision 0310), masked parts darker: the mask is in
        // the vertex colour's alpha (1 free, 0 fully masked).
        var shown = matcap(surface, outside, object.surface.y);
        if object.surface.z > 0.5 {
            shown = shown * mix(0.35, 1.0, clamp(in.vertex_colour.a, 0.0, 1.0));
        }
        out.color = vec4<f32>(shown, 1.0);
    } else if object.surface.x > 3.5 && object.surface.w > 0.5 {
        out.color = preview(surface, outside, Realism(0.8, 0.0, vec3<f32>(0.0), 0.5));
    } else {
        out.color = shade(surface, outside);
    }
    // A selected object's surface, for its outline (decision 0220).
    let selected = (u32(object.marks.x + 0.5) & 1u) != 0u;
    out.facing = screen_facing(select(-in.normal, in.normal, outside), selected);
    return out;
}

// The surfaces as depth alone, for the depth that edges, dots and the
// overlay are hidden behind (decision 0318): nothing is coloured, and
// only what `mesh_face_fs` leaves out is left out here, an alpha card's
// see-through parts (decision 0276).
@fragment
fn mesh_depth_fs(in: FaceOut) {
    if cut_out() {
        let at = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
        if textureSample(grid_image, grid_sampler, at).a < 0.5 {
            discard;
        }
    }
}

// The matcaps' pictures, one a layer (decision 0316): each a small ball of
// one material, drawn by the app when it is first needed (matcaps.rs).
@group(1) @binding(5) var matcap_images: texture_2d_array<f32>;

// A matcap (decision 0304): the surface lit as if it were a small ball of
// one material seen from the front, looked up in that ball's picture by
// which way it faces on screen, so forms read clearly whatever the view.
// `kind` is the picture's layer.
fn matcap(in: FaceOut, front: bool, kind: f32) -> vec3<f32> {
    let n = select(-normalize(in.normal), normalize(in.normal), front);
    let right = frame.screen_right.xyz;
    let up = frame.screen_up.xyz;
    // Towards the eye: from the camera's place in a perspective view, the
    // same everywhere in a flat one.
    let eye = select(normalize(frame.camera.xyz - in.world), normalize(cross(right, up)), frame.view.x > 0.5);
    let v = normalize(vec3<f32>(dot(n, right), dot(n, up), dot(n, eye)));
    // Turned away from the eye (at a perspective view's edges, on a
    // smoothly shaded outline): the picture's rim.
    let outside = length(v.xy);
    let on_ball = select(v.xy, v.xy / max(outside, 1e-6), v.z < 0.0);
    let at = vec2<f32>(on_ball.x, -on_ball.y) * MATCAP_BALL + 0.5;
    let colour = textureSampleLevel(matcap_images, grid_sampler, at, i32(kind + 0.5), 0.0).rgb;
    return colour * select(0.8, 1.0, front);
}

// The ball's radius in its picture, as a share of the picture's width
// (`matcaps::BALL`): a little short of half, so that the rim is never
// mixed with the picture's far side.
const MATCAP_BALL = 0.484375;

// A painted surface's realism channels (decision 0207): roughness and
// metal 0 to 1, glow linear light.
struct Realism {
    roughness: f32,
    metal: f32,
    glow: vec3<f32>,
    // The height, 0 to 1, 0.5 flat (decision 0211).
    height: f32,
};

// What surrounds the model in the realistic preview, as light from
// direction `dir` (linear): object.marks.z picks it. Made from a few
// shapes, no picture: 0 a dark studio with big soft lights, 1 outdoors
// (blue sky, bright horizon, ground), 2 a sunset.
fn sky_light(dir: vec3<f32>) -> vec3<f32> {
    let kind = object.marks.z;
    if kind > 1.5 {
        // Sunset: warm near the horizon toward the sun's side, deep blue
        // above, dark ground.
        let warm = vec3<f32>(1.6, 0.75, 0.35);
        let high = vec3<f32>(0.18, 0.22, 0.45);
        let ground = vec3<f32>(0.10, 0.08, 0.08);
        if dir.z < 0.0 {
            return mix(warm * 0.4, ground, smoothstep(0.0, 0.25, -dir.z));
        }
        let toward = max(dot(normalize(vec3<f32>(dir.xy, 0.001)), vec3<f32>(-0.6, -0.8, 0.0)), 0.0);
        let glow = mix(high, warm, pow(1.0 - smoothstep(0.0, 0.5, dir.z), 2.0) * (0.4 + 0.6 * toward));
        return glow;
    }
    if kind > 0.5 {
        // Outdoors: a brighter horizon, blue above, warm ground, and a
        // soft bright patch round where the sun usually stands.
        let ground = vec3<f32>(0.20, 0.18, 0.16);
        let horizon = vec3<f32>(0.85, 0.88, 0.92);
        let zenith = vec3<f32>(0.25, 0.42, 0.80);
        if dir.z < 0.0 {
            return mix(horizon * 0.6, ground, smoothstep(0.0, 0.3, -dir.z));
        }
        let sun = normalize(vec3<f32>(-0.433, -0.25, 0.866));
        let disc = pow(max(dot(dir, sun), 0.0), 256.0) * 20.0;
        return mix(horizon, zenith, smoothstep(0.0, 0.6, dir.z)) + vec3<f32>(disc);
    }
    // Studio: a dark grey room with a big soft light above at the front
    // left, a tall strip light at the right, and a dim fill behind.
    var light = mix(vec3<f32>(0.035), vec3<f32>(0.08), smoothstep(-0.3, 0.6, dir.z));
    let key = normalize(vec3<f32>(-0.55, -0.55, 0.62));
    light += vec3<f32>(4.0, 3.9, 3.7) * smoothstep(0.86, 0.93, dot(dir, key));
    let strip = normalize(vec3<f32>(0.95, -0.2, 0.15));
    let facing = dot(normalize(vec3<f32>(dir.x, dir.y, 0.0001)), normalize(vec3<f32>(strip.x, strip.y, 0.0)));
    light += vec3<f32>(2.2, 2.3, 2.5) * smoothstep(0.97, 0.99, facing) * (1.0 - smoothstep(0.35, 0.6, abs(dir.z)));
    let back = normalize(vec3<f32>(0.3, 0.9, 0.3));
    light += vec3<f32>(0.5, 0.55, 0.65) * smoothstep(0.7, 0.9, dot(dir, back));
    return light;
}

// The average of `sky_light`, what very rough surfaces reflect.
fn sky_average() -> vec3<f32> {
    let kind = object.marks.z;
    if kind > 1.5 {
        return vec3<f32>(0.45, 0.33, 0.30);
    }
    if kind > 0.5 {
        return vec3<f32>(0.45, 0.48, 0.52);
    }
    return vec3<f32>(0.30, 0.30, 0.30);
}

// Realistic light (decision 0207): a sun turned `turn` radians round the
// model and the sky, with the standard microfacet model engines use
// (GGX), then Filmic tone mapping.
fn realistic(in: FaceOut, n: vec3<f32>, c: vec3<f32>, r: Realism) -> vec3<f32> {
    let pi = 3.14159265;
    let turn = object.surface.y;
    let base = vec3<f32>(-0.433, -0.25, 0.866);
    let sun = normalize(vec3<f32>(
        base.x * cos(turn) - base.y * sin(turn),
        base.x * sin(turn) + base.y * cos(turn),
        base.z,
    ));
    let v = normalize(frame.camera.xyz - in.world);
    let rough = clamp(r.roughness, 0.04, 1.0);
    let metal = clamp(r.metal, 0.0, 1.0);
    let f0 = mix(vec3<f32>(0.04), c, metal);
    let n_v = max(dot(n, v), 1e-4);
    // The sun.
    let h = normalize(sun + v);
    let n_l = max(dot(n, sun), 0.0);
    let n_h = max(dot(n, h), 0.0);
    let v_h = max(dot(v, h), 0.0);
    let a2 = pow(rough, 4.0);
    let d = a2 / (pi * pow(n_h * n_h * (a2 - 1.0) + 1.0, 2.0));
    let k = pow(rough + 1.0, 2.0) / 8.0;
    let g = (n_v / (n_v * (1.0 - k) + k)) * (n_l / (n_l * (1.0 - k) + k));
    let f = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - v_h, 5.0);
    let specular = d * g * f / max(4.0 * n_v * n_l, 1e-4);
    let diffuse = (vec3<f32>(1.0) - f) * (1.0 - metal) * c / pi;
    let direct = (diffuse + specular) * n_l * 3.0;
    // The sky: its light from around, and its reflection, blurred toward
    // its average on rough surfaces.
    let ambient = c * (1.0 - metal) * sky_light(n) * 0.9;
    let reflected = reflect(-v, n);
    let env = mix(sky_light(reflected), sky_average(), rough * rough);
    let fr = f0 + (max(vec3<f32>(1.0 - rough), f0) - f0) * pow(1.0 - n_v, 5.0);
    // The exposure, in stops (object.marks.w): light doubles each step.
    let exposure = exp2(clamp(object.marks.w, -4.0, 4.0));
    return (direct + mix(ambient, c * (1.0 - metal) * sky_average(), 0.5) + env * fr) * exposure + r.glow;
}

// The paint previews other than the studio light (decision 0198).
fn preview(in: FaceOut, front: bool, realism: Realism) -> vec4<f32> {
    let n = select(-normalize(in.normal), normalize(in.normal), front);
    let c = in.color.rgb;
    let mode = object.surface.w;
    if mode > 10.5 {
        // Only the glow, on black (decision 0213).
        return vec4<f32>(realism.glow, in.color.a);
    }
    if mode > 9.5 {
        // The height as greys (decision 0213).
        return vec4<f32>(vec3<f32>(realism.height), in.color.a);
    }
    if mode > 7.5 {
        // Roughness or metal as greys (decision 0207).
        let value = select(realism.roughness, realism.metal, mode > 8.5);
        return vec4<f32>(vec3<f32>(value), in.color.a);
    }
    if mode > 6.5 {
        return vec4<f32>(filmic(realistic(in, n, c, realism)), in.color.a);
    }
    // The key light the studio light uses: front, above, left; turned
    // with a painted surface's light turn (decision 0291).
    let painted = object.surface.x > 3.5 && object.surface.x < 4.5;
    let key = turned_key(select(0.0, object.surface.y, painted));
    if mode < 1.5 || abs(mode - 5.0) < 0.5 {
        // Unlit, and squint: the colours as painted.
        return vec4<f32>(c, in.color.a);
    }
    if mode < 2.5 {
        // Toon: lit, or shaded a little cooler, with a hard edge, and a
        // thin rim of light where the surface turns away from view.
        let lit = step(0.15, dot(n, key));
        let shaded = c * vec3<f32>(0.50, 0.53, 0.62);
        let to_camera = normalize(frame.camera.xyz - in.world);
        let rim = smoothstep(0.62, 0.68, 1.0 - max(dot(n, to_camera), 0.0)) * 0.3;
        return vec4<f32>(mix(shaded, c, lit) + vec3<f32>(rim), in.color.a);
    }
    if mode < 3.5 || mode > 5.5 {
        // Godot's standard look: a sun of strength 1, the default sky's
        // light from above and around, then Filmic tone mapping. Its
        // toon diffuse (6) turns the sun's light into a step, softened by
        // a roughness of 0.1.
        let sun = normalize(vec3<f32>(-0.433, -0.25, 0.866));
        var direct = max(dot(n, sun), 0.0);
        if mode > 5.5 {
            direct = smoothstep(-0.1, 0.1, dot(n, sun));
        }
        let sky = mix(vec3<f32>(0.20, 0.19, 0.18), vec3<f32>(0.39, 0.46, 0.55), n.z * 0.5 + 0.5);
        let light = c * (vec3<f32>(direct) + sky) + realism.glow;
        return vec4<f32>(filmic(light), in.color.a);
    }
    // Values: how light each colour is, as a grey.
    let grey = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec4<f32>(vec3<f32>(grey), in.color.a);
}

// Godot's Filmic tone mapping (its `tonemap_filmic`, white 1, exposure
// bias 2): bright light rolls off gently instead of clipping.
fn filmic_curve(x: vec3<f32>) -> vec3<f32> {
    let a = 0.22;
    let b = 0.30;
    let c = 0.10;
    let d = 0.20;
    let e = 0.01;
    let f = 0.30;
    return ((x * (a * x + c * b) + d * e) / (x * (a * x + b) + d * f)) - e / f;
}

fn filmic(color: vec3<f32>) -> vec3<f32> {
    let bias = 2.0;
    let white = filmic_curve(vec3<f32>(bias * 1.0));
    return clamp(filmic_curve(color * bias) / white, vec3<f32>(0.0), vec3<f32>(1.0));
}

// ------------------------------------------------------------ outlines ---

// An object's faces for finding what is under the mouse (see pick.rs):
// depth alone, so only the places are read (the hot stream). The place
// on screen is worked out exactly as `mesh_face_vs` does it.
@vertex
fn mesh_pick_vs(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return frame.view_proj * vec4<f32>(object_world(position), 1.0);
}

// An outline (decision 0201): the object's shell, each point pushed out
// along its smoothed direction by the width, in the world. Only its back
// is drawn, so it shows as a rim round the object.

struct OutlineIn {
    @location(0) position: vec3<f32>,
    @location(1) out: vec3<f32>,
};

struct OutlineOut {
    @builtin(position) clip: vec4<f32>,
};

@vertex
fn outline_vs(in: OutlineIn) -> OutlineOut {
    return outline_at(in, true);
}

// The shell exactly where it is, beside `mesh_unled_vs`.
@vertex
fn outline_unled_vs(in: OutlineIn) -> OutlineOut {
    return outline_at(in, false);
}

fn outline_at(in: OutlineIn, with_lead: bool) -> OutlineOut {
    let out_world = (object.normal * vec4<f32>(in.out, 0.0)).xyz;
    let push = select(vec3<f32>(0.0), normalize(out_world), length(out_world) > 1e-8);
    let world = object_world(in.position) + push * object.outline.w;
    var out: OutlineOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    if with_lead {
        out.clip = led(out.clip, world, push, 0u);
    }
    return out;
}

@fragment
fn outline_fs(in: OutlineOut, @builtin(front_facing) front: bool) -> SceneOut {
    // The shell's outside faces the camera only where it covers the
    // object: leave those out. A mirrored placement turns it inside out.
    let outside = front == (object.options.y > 0.0);
    if outside {
        discard;
    }
    var out: SceneOut;
    out.color = vec4<f32>(object.outline.rgb, 1.0);
    // Not a surface for cavity.
    out.facing = vec4<f32>(0.0);
    return out;
}

// The shell as depth alone, with `mesh_depth_fs`: the same half of it as
// `outline_fs` draws.
@fragment
fn outline_depth_fs(in: OutlineOut, @builtin(front_facing) front: bool) {
    let outside = front == (object.options.y > 0.0);
    if outside {
        discard;
    }
}

// How far apart, in pixels, the object's edges are on screen around
// `world`: its average edge length seen at that distance.
fn edge_spacing(world: vec3<f32>, clip: vec4<f32>) -> f32 {
    let size = max(frame.view.yz, vec2<f32>(1.0, 1.0));
    let to_world = normalize(world - frame.camera.xyz + vec3<f32>(0.0, 0.0, 1e-6));
    var across = cross(to_world, vec3<f32>(0.0, 0.0, 1.0));
    if length(across) < 1e-3 {
        across = cross(to_world, vec3<f32>(1.0, 0.0, 0.0));
    }
    let other = frame.view_proj * vec4<f32>(world + normalize(across) * object.options.z, 1.0);
    let here_px = clip.xy / max(clip.w, 1e-5) * size * 0.5;
    let there_px = other.xy / max(other.w, 1e-5) * size * 0.5;
    return length(there_px - here_px);
}

// A dense wireframe (edges only a few pixels apart, as on a heavy shape
// seen from afar) fades out, so the shape reads as a surface instead of a
// solid block of lines. Zoom in and the edges come back. A selected
// object keeps a faint tint of its colour: with many edges crossing each
// pixel, each one gets a share of it, so together they add up to about
// that much.
fn density_fade(world: vec3<f32>, clip: vec4<f32>) -> f32 {
    let spacing = edge_spacing(world, clip);
    let tint = object.options.w * clamp(spacing * 1.5, 0.0, 1.0);
    return max(smoothstep(1.5, 6.0, spacing), tint);
}

// An object's edges as one-pixel lines: only the places are read (the
// hot stream).
@vertex
fn mesh_line_vs(@location(0) position: vec3<f32>) -> LineOut {
    let world = object_world(position);
    var out: LineOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.color = vec4<f32>(object.edge_color.rgb, object.edge_color.a * density_fade(world, out.clip));
    out.world = world;
    return out;
}

// An object's edges as strips `frame.lines.x` pixels wide (decision
// 0221): one instance an edge, six corners each (two triangles), its ends
// read from the mesh's hot stream (places and shading directions) and
// its edges as storage. The GPU's own lines are always one pixel, too
// thin on a high-density screen.
@group(2) @binding(0) var<storage, read> edge_vertices: array<f32>;
@group(2) @binding(1) var<storage, read> edge_ends: array<u32>;

// A `HotVertex` is six 4-byte numbers, its position first.
const VERTEX_FLOATS: u32 = 6u;

fn stored_position(vertex: u32) -> vec3<f32> {
    let at = vertex * VERTEX_FLOATS;
    return vec3<f32>(edge_vertices[at], edge_vertices[at + 1u], edge_vertices[at + 2u]);
}

// Only its sides fade: its ends stop where the edge does, so that edges
// end to end share the pixels at a joint without covering any twice.

// A heavy shape has millions of edges, so their pixels are handed no
// more than they need: where they are in the world and how strong the
// edge is there (its colour is the object's), and the line, measured in
// the image's own pixels from its top left corner.
struct MeshEdgeOut {
    @builtin(position) clip: vec4<f32>,
    // The place in the world (xyz) and the edge's strength there (w).
    @location(0) at: vec4<f32>,
    // The direction across the line (xy), how far along that it lies
    // (z), and half its width and half a pixel more (w).
    @location(1) @interpolate(flat) line: vec4<f32>,
};

@vertex
fn mesh_wide_line_vs(
    @builtin(vertex_index) index: u32,
    @builtin(instance_index) edge: u32,
) -> MeshEdgeOut {
    let a = object_world(stored_position(edge_ends[edge * 2u]));
    let b = object_world(stored_position(edge_ends[edge * 2u + 1u]));
    let ca = frame.view_proj * vec4<f32>(a, 1.0);
    let cb = frame.view_proj * vec4<f32>(b, 1.0);
    let s = strip(ca, cb, index % 6u, frame.lines.x * 0.5, 0.0, 0.0, true);
    let world = select(a, b, s.at_b);
    var out: MeshEdgeOut;
    out.clip = s.clip;
    out.at = vec4<f32>(world, object.edge_color.a * density_fade(world, s.here));
    let across = vec2<f32>(s.line.x, -s.line.y);
    let middle = max(frame.view.yz, vec2<f32>(1.0, 1.0)) * 0.5;
    // As good as endlessly wide where strips don't fade their sides.
    let half = select(s.line.w + 0.5, 1e9, frame.lines.y <= 0.0);
    out.line = vec4<f32>(across, s.line.z + dot(across, middle), half);
    return out;
}

@fragment
fn mesh_edge_fs(in: MeshEdgeOut) -> @location(0) vec4<f32> {
    // What `strip_cover` works out, for a line at least a pixel wide.
    let aside = dot(in.clip.xy, in.line.xy) - in.line.z;
    let cover = clamp(in.line.w - abs(aside), 0.0, 1.0);
    return vec4<f32>(object.edge_color.rgb, in.at.w * ground_fade(in.at.xyz) * cover);
}

// The rims round those edges (decision 0372). They fade out where edges
// lie close together, before they would run into each other and make the
// shape dark.
@vertex
fn mesh_wide_rim_vs(
    @builtin(vertex_index) index: u32,
    @builtin(instance_index) edge: u32,
) -> SpriteOut {
    let a = object_world(stored_position(edge_ends[edge * 2u]));
    let b = object_world(stored_position(edge_ends[edge * 2u + 1u]));
    let ca = frame.view_proj * vec4<f32>(a, 1.0);
    let cb = frame.view_proj * vec4<f32>(b, 1.0);
    // Not past the edge's ends: there the next one's lies.
    let half = frame.lines.x * 0.5 + frame.rims.x;
    let s = strip(ca, cb, index % 6u, half, 0.0, frame.lines.y, false);
    let world = select(a, b, s.at_b);
    let strength = rim_fade(edge_spacing(world, s.here)) * ground_fade(world);
    var out: SpriteOut;
    out.clip = s.clip;
    out.color = vec4<f32>(0.0, 0.0, 0.0, strength);
    out.line = s.line;
    // (As if it went on past its ends, so that what is left out under the
    // line reaches as far as the line does.)
    out.ends = vec2<f32>(s.ends.x - 1e4, s.ends.y + 1e4);
    out.rim = vec2<f32>(frame.rims.x, rim_hole(object.edge_color.a));
    return out;
}

// How strong rims are round an object's edges and dots where its edges
// are `spacing` pixels apart on screen.
fn rim_fade(spacing: f32) -> f32 {
    let wide = 2.0 * max(frame.rims.x, frame.rims.y) + frame.lines.x;
    return smoothstep(2.0, 5.0, spacing / max(wide, 1.0));
}

// Every point of an object as a small round dot: six corners per point,
// the point itself read once per dot.
struct PointOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    // As a sprite's.
    @location(1) corner: vec2<f32>,
    @location(2) pixel: f32,
    // How big the dot itself is beside the whole with its rim, and how
    // much light the rim takes away.
    @location(3) @interpolate(flat) rim: vec2<f32>,
};

// Dots don't join up as lines do, so each brings its own rim.
@fragment
fn mesh_point_fs(in: PointOut) -> @location(0) vec4<f32> {
    let cover = in.color.a * dot_cover(in.corner, in.pixel);
    if in.rim.y <= 0.0 {
        return vec4<f32>(in.color.rgb, cover);
    }
    let rim = in.rim.y * dot_cover(in.corner * in.rim.x, in.pixel * in.rim.x);
    let all = 1.0 - (1.0 - cover) * (1.0 - rim);
    return vec4<f32>(in.color.rgb * cover / max(all, 1e-4), all);
}

@vertex
fn mesh_point_vs(@builtin(vertex_index) index: u32, @location(0) position: vec3<f32>) -> PointOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[index % 6u];
    let size = max(frame.view.yz, vec2<f32>(1.0, 1.0));
    let world = object_world(position);
    var clip = frame.view_proj * vec4<f32>(world, 1.0);
    let spacing = edge_spacing(world, clip);
    let fade = smoothstep(2.0, 6.0, spacing);
    let dark = select(0.0, rim_fade(spacing), frame.rims.y > 0.0);
    let width = object.options.x + select(0.0, 2.0 * frame.rims.y, dark > 0.0);
    let offset = corner * width * 0.5;
    clip = vec4<f32>(clip.xy + offset * 2.0 / size * clip.w, clip.z, clip.w);
    var out: PointOut;
    out.clip = clip;
    out.color = vec4<f32>(object.point_color.rgb, object.point_color.a * fade);
    // Measured in the dot itself, whose edge is at 1.
    let share = clamp(object.options.x / max(width, 1.0), 0.01, 1.0);
    out.corner = corner / share;
    out.pixel = 2.0 / max(object.options.x, 1.0);
    out.rim = vec2<f32>(share, dark * (1.0 - frame.rims.w));
    return out;
}

// ------------------------------------------------------ screen effects ---

// After the surfaces are drawn and before the grid, edges and overlay, one
// triangle over the part of the view that objects cover lays on what is
// worked out from the facing image: cavity, and over it the selection's
// outline (decision 0316: one pass, reading each pixel's facing once).

@group(1) @binding(0) var facing_image: texture_2d<f32>;

struct EffectsOut {
    @builtin(position) clip: vec4<f32>,
};

@vertex
fn effects_vs(@builtin(vertex_index) index: u32) -> EffectsOut {
    var corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0),
    );
    var out: EffectsOut;
    out.clip = vec4<f32>(corners[index], 0.0, 1.0);
    return out;
}

@fragment
fn effects_fs(in: EffectsOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(in.clip.xy));
    let effect = effects(p, textureLoad(facing_image, p, 0), 0.0);
    if effect.a <= 0.0 {
        discard;
    }
    return effect;
}

// Everything laid on pixel `p`, whose facing is `here`, as one colour and
// how much of it: the soft corners' shade, `soft` strong, then cavity,
// and over both the selection's outline.
fn effects(p: vec2<i32>, here: vec4<f32>, soft: f32) -> vec4<f32> {
    // A colour and how much of it, as if drawn one over the other.
    var under = vec4<f32>(0.0);
    if frame.lines.z > 0.5 && facing_is_surface(here) {
        under = cavity(p, facing_across(here));
    }
    // The outline, and the dark rim outside it.
    var over = 0.0;
    var rim = 0.0;
    if frame.selection.w > 0.0 {
        let outline = outline_cover(p, here.b);
        over = outline.x;
        rim = outline.y * (1.0 - frame.rims.w);
    }
    let cover = 1.0 - (1.0 - soft) * (1.0 - under.a) * (1.0 - rim) * (1.0 - over);
    if cover <= 0.0 {
        return vec4<f32>(0.0);
    }
    let colour = under.rgb * under.a * (1.0 - rim) * (1.0 - over) + frame.selection.rgb * over;
    return vec4<f32>(colour / cover, cover);
}

// Cavity (decision 0065) brightens ridges and darkens creases, from how
// the surfaces' facing changes across the screen. Where it turns away
// from the middle of a spot (a ridge, a box's outer corner) the light
// catches it; where it turns towards it (a crease, an inner corner) it is
// shaded.

// The facing across the screen at pixel `p`, or `fallback` off the image
// or off a surface (so a shape's outline is neither ridge nor crease).
fn facing_at(p: vec2<i32>, fallback: vec2<f32>) -> vec2<f32> {
    let size = vec2<i32>(textureDimensions(facing_image));
    if p.x < 0 || p.y < 0 || p.x >= size.x || p.y >= size.y {
        return fallback;
    }
    let f = textureLoad(facing_image, p, 0);
    return select(fallback, facing_across(f), facing_is_surface(f));
}

// How much the facing spreads apart around `p`, `r` pixels each way:
// above 0 on a ridge, below on a crease.
fn spread(p: vec2<i32>, here: vec2<f32>, r: i32) -> f32 {
    let left = facing_at(p - vec2<i32>(r, 0), here);
    let right = facing_at(p + vec2<i32>(r, 0), here);
    let above = facing_at(p - vec2<i32>(0, r), here);
    let below = facing_at(p + vec2<i32>(0, r), here);
    return (right.x - left.x) + (above.y - below.y);
}

// What cavity lays on the surface at pixel `p`, facing `here`: white or
// black, and how much.
fn cavity(p: vec2<i32>, here: vec2<f32>) -> vec4<f32> {
    // A thin line and a softer one around it.
    let curve = 0.6 * spread(p, here, 1) + 0.4 * spread(p, here, 2);
    let ridge = clamp(curve * 0.5, 0.0, 1.0);
    let crease = clamp(-curve * 0.7, 0.0, 1.0);
    if ridge > crease {
        return vec4<f32>(1.0, 1.0, 1.0, ridge * 0.45);
    }
    return vec4<f32>(0.0, 0.0, 0.0, crease * 0.7);
}

// The selection's outline (decision 0220) colours the pixels just outside
// what a selected object covers on screen, so the selection shows without
// its edges. Only what can be seen is outlined: another object in front
// cuts the outline round it too.

// How much of pixel `p` a selected object's surface covers, 0 to 1: the
// flag's average over the pixel's samples.
fn selected_share(p: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(facing_image));
    if p.x < 0 || p.y < 0 || p.x >= size.x || p.y >= size.y {
        return 0.0;
    }
    return textureLoad(facing_image, p, 0).b;
}

// How much of pixel `p`, a share `here` of it selected, the outline
// covers. The outline is a band `width` pixels wide starting at the
// selection's own edge, and each pixel gets as much of its colour as the
// band covers of it. A pixel the edge runs through knows where: a surface
// covering a share `c` of it has its edge `0.5 - c` pixels from the
// pixel's middle. So the band joins the surface's smoothed edge without a
// step (it used to paint those pixels over whole, leaving stairs), and
// ends as softly. The second number is as much for the rim round it
// (decision 0372), which starts where the band ends.
fn outline_cover(p: vec2<i32>, here: f32) -> vec2<f32> {
    if here > 0.99 {
        return vec2<f32>(0.0);
    }
    // How far this pixel's middle is from the selection's edge: through
    // this pixel, or the nearest pixel with some of the selection in
    // eight directions.
    let width = frame.selection.w;
    var edge = 1e9;
    if here > 0.0 {
        edge = 0.5 - here;
    } else {
        // A surface can't lie nearer than half a pixel before its pixel's
        // middle, and slanting steps are up to a third shorter than `r`.
        let reach = i32(floor(width + frame.rims.z + 1.35));
        if frame.view.w < 1.5 {
            // One sample a pixel: shares are all or nothing, and the band
            // is only as smooth as the distances are true, so every pixel
            // within reach is looked at.
            for (var y = -reach; y <= reach; y = y + 1) {
                for (var x = -reach; x <= reach; x = x + 1) {
                    let d = vec2<i32>(x, y);
                    if selected_share(p + d) > 0.0 {
                        edge = min(edge, length(vec2<f32>(d)) - 0.5);
                    }
                }
            }
        } else {
            for (var r = 1; r <= reach; r = r + 1) {
                // Nothing further out can be nearer than what was found.
                if edge <= f32(r) - 1.1 {
                    break;
                }
                for (var i = 0; i < 8; i = i + 1) {
                    let a = f32(i) * 0.7853982;
                    let d = vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * f32(r)));
                    let share = selected_share(p + d);
                    if share > 0.0 {
                        edge = min(edge, length(vec2<f32>(d)) + 0.5 - share);
                    }
                }
            }
        }
    }
    // The part of the pixel (half a pixel each way of its middle) that
    // lies in the band.
    let band = clamp(min(edge + 0.5, width) - max(edge - 0.5, 0.0), 0.0, 1.0);
    let beyond = width + frame.rims.z;
    return vec2<f32>(band, clamp(min(edge + 0.5, beyond) - max(edge - 0.5, width), 0.0, 1.0));
}

// ------------------------------------------------------- soft corners ---

// Soft corners (decision 0316; elsewhere called ambient occlusion): where
// surfaces meet and in deep folds less of the light from all round gets
// in, so they are shaded a little. Worked out from the depth image after
// the surfaces are drawn, at half the view's width and height, in small
// images of their own (soft.rs):
//
// 1. `soft_places_fs` takes every other pixel's depth;
// 2. `soft_gather_fs` looks round each of those places for surfaces that
//    rise in front of it, at ten spots, turned and moved in and out
//    differently in each pixel of a block of 4 x 4;
// 3. `soft_blur_fs` averages each such block, so nothing is left of its
//    pattern, but never across the edge of a shape;
// 4. `effects_soft_fs` lays the result on the view's own pixels, each
//    taking it from the small image's pixels on the same surface.
//
// How far they reach is measured on screen, so they look the same for a
// coin and a castle; a surface further in front than it is to the side
// (another object, far nearer) shades nothing, so there are no dark halos
// round outlines.

// A pixel's facing is read from `facing_image`; these are beside it.
@group(1) @binding(1) var soft_places: texture_2d<f32>;
@group(1) @binding(2) var soft_shares: texture_2d<f32>;
// The view's depth, with several samples a pixel or one.
@group(1) @binding(3) var depth_image: texture_depth_multisampled_2d;
@group(1) @binding(3) var depth_image_one: texture_depth_2d;

// How many spots each place looks at, and how dark the deepest corner
// gets (0 to 1).
const SOFT_SPOTS = 16;
const SOFT_STRENGTH = 5.0;
const SOFT_DARKEST = 0.6;
// The rounding a depth carries, at the most: a few of the image's steps
// at its near end. (Further off they are far finer.)
const DEPTH_STEPS = 2.5e-7;

// Every other pixel's depth: the first sample's.
@fragment
fn soft_places_fs(in: EffectsOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(in.clip.xy)) * 2;
    return vec4<f32>(textureLoad(depth_image, p, 0), 0.0, 0.0, 1.0);
}

@fragment
fn soft_places_one_fs(in: EffectsOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(in.clip.xy)) * 2;
    return vec4<f32>(textureLoad(depth_image_one, p, 0), 0.0, 0.0, 1.0);
}

// How far a depth is from the camera, along its line of sight.
fn soft_distance(z: f32) -> f32 {
    return select(frame.soft.y / (z - frame.soft.x), z * frame.soft.y, frame.view.x > 0.5);
}

// How fast the depth changes with the distance at depth `z`.
fn soft_depth_slope(z: f32) -> f32 {
    let past = z - frame.soft.x;
    return select(abs(past * past / frame.soft.y), 1.0 / abs(frame.soft.y), frame.view.x > 0.5);
}

// A pixel's size in the world at `distance`.
fn soft_pixel(distance: f32) -> f32 {
    return frame.soft.z * select(distance, 1.0, frame.view.x > 0.5);
}

// The place of the small images' pixel `h`, whose depth is `z`, as the
// camera sees it: right, up and towards it.
fn soft_place(h: vec2<i32>, z: f32) -> vec3<f32> {
    let away = soft_distance(z);
    let pixel = vec2<f32>(h * 2) + 0.5 - frame.view.yz * 0.5;
    return vec3<f32>(vec2<f32>(pixel.x, -pixel.y) * soft_pixel(away), -away);
}

// The depth of the small images' pixel `h`; 0, nothing there, off them.
fn soft_depth(h: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(soft_places));
    if h.x < 0 || h.y < 0 || h.x >= size.x || h.y >= size.y {
        return 0.0;
    }
    return textureLoad(soft_places, h, 0).r;
}

// How the depth changes from `h` to the next pixel along `step`, on the
// surface `h` is on: whichever neighbour is nearer in depth is on it. A
// flat surface's depths change evenly across the screen.
fn soft_change(h: vec2<i32>, z: f32, step: vec2<i32>) -> f32 {
    let after = soft_depth(h + step) - z;
    let before = z - soft_depth(h - step);
    return select(before, after, abs(after) < abs(before));
}

// The pixels of a block of 4 x 4 numbered 0 to 15 so that numbers near
// each other are far apart in it (an ordered dither's pattern).
fn spread_out(cell: vec2<u32>) -> u32 {
    let low = cell & vec2<u32>(1u);
    let high = cell >> vec2<u32>(1u);
    return (((low.x ^ low.y) * 2u + low.y) * 4u) + (high.x ^ high.y) * 2u + high.y;
}

@fragment
fn soft_gather_fs(in: EffectsOut) -> @location(0) vec4<f32> {
    let h = vec2<i32>(floor(in.clip.xy));
    let z = soft_depth(h);
    let facing = textureLoad(facing_image, h * 2, 0);
    // The backdrop, and outline shells, get none.
    if z <= 0.0 || facing.a < 0.05 {
        return vec4<f32>(0.0);
    }
    let here = soft_place(h, z);
    let away = soft_distance(z);
    let reach = frame.soft.w * soft_pixel(away);
    // What rounding in the depth image comes to here, in the world.
    let rough = DEPTH_STEPS / soft_depth_slope(z);
    // Which way the surface faces, as the camera sees it. The facing
    // image says how far to the right and up (averaged with nothing in a
    // pixel only partly covered, so taken as a share of what is).
    let across = clamp((facing.rg / facing.a) * 2.0 - 1.0, vec2<f32>(-1.0), vec2<f32>(1.0));
    var normal = vec3<f32>(across, sqrt(max(1.0 - dot(across, across), 0.0)));
    // And which way the depths round it say it faces.
    let dx = soft_change(h, z, vec2<i32>(1, 0));
    let dy = soft_change(h, z, vec2<i32>(0, 1));
    if max(abs(dx), abs(dy)) < soft_same(z) {
        let right = soft_place(h + vec2<i32>(1, 0), z + dx) - here;
        let down = soft_place(h + vec2<i32>(0, 1), z + dy) - here;
        let side = normalize(cross(down, right));
        // Towards the edges of a perspective view, a surface seen edge-on
        // can face a little away from the way the camera looks.
        if side.z < 0.0 {
            normal.z = -normal.z;
        }
        // Where a shape's outline runs through the pixel, the facing is an
        // average of what is on each side of it, and no use: told by its
        // being further off (14 degrees) than smooth shading ever is on a
        // shape of any detail.
        if dot(normal, side) < 0.97 * length(normal) {
            normal = side;
        }
    }
    normal = normalize(normal);
    // Each pixel of a block of 4 x 4 starts its spiral of spots at its
    // own angle and its own distance.
    let cell = vec2<u32>(h) & vec2<u32>(3u);
    let turn = f32(spread_out(cell)) / 16.0;
    let out = f32((spread_out(cell.yx) * 5u + 3u) % 16u) / 16.0 + 1.0 / 32.0;
    let furthest = max(frame.soft.w * 0.5, 2.0);
    var shaded = 0.0;
    for (var i = 0; i < SOFT_SPOTS; i = i + 1) {
        let along = (f32(i) + out) / f32(SOFT_SPOTS);
        let angle = (turn + f32(i) * 0.381966) * 6.2831853;
        let spot = vec2<i32>(round(vec2<f32>(cos(angle), sin(angle)) * (1.0 + (furthest - 1.0) * along)));
        let spot_z = soft_depth(h + spot);
        if spot_z <= 0.0 {
            continue;
        }
        let to_spot = soft_place(h + spot, spot_z) - here;
        let far = length(to_spot);
        // How steeply it rises over this surface. The first few degrees
        // are left out: a smoothly shaded surface of flat pieces rises
        // that much over itself.
        let rise = (dot(to_spot, normal) - rough) / max(far, 1e-12) - 0.06;
        let near = max(1.0 - (far * far) / (reach * reach), 0.0);
        shaded += near * max(rise, 0.0);
    }
    let share = 1.0 - exp(-SOFT_STRENGTH * shaded / f32(SOFT_SPOTS));
    // Where the depth image is too coarse for the reach (very far away),
    // it fades out instead of guessing.
    let known = 1.0 - smoothstep(0.1, 0.3, rough / reach);
    return vec4<f32>(share * known, 0.0, 0.0, 1.0);
}

// The small image's depths that are taken to be on the same surface as
// depth `z`: within this much of it.
fn soft_same(z: f32) -> f32 {
    let away = soft_distance(z);
    return max(0.3 * frame.soft.w * soft_pixel(away) * soft_depth_slope(z), DEPTH_STEPS);
}

@fragment
fn soft_blur_fs(in: EffectsOut) -> @location(0) vec4<f32> {
    let h = vec2<i32>(floor(in.clip.xy));
    let z = soft_depth(h);
    if z <= 0.0 {
        return vec4<f32>(0.0);
    }
    // Along the surface, however steep: what is off it isn't mixed in.
    let slope = vec2<f32>(
        soft_change(h, z, vec2<i32>(1, 0)),
        soft_change(h, z, vec2<i32>(0, 1)),
    );
    let same = soft_same(z);
    var total = 0.0;
    var weight = 0.0;
    for (var y = -2; y < 2; y = y + 1) {
        for (var x = -2; x < 2; x = x + 1) {
            let step = vec2<i32>(x, y);
            let there = soft_depth(h + step);
            let off = abs(there - z - dot(slope, vec2<f32>(step)));
            let w = max(1.0 - off / same, 0.0);
            if there > 0.0 && w > 0.0 {
                total += textureLoad(soft_shares, h + step, 0).r * w;
                weight += w;
            }
        }
    }
    return vec4<f32>(total / max(weight, 1e-3), 0.0, 0.0, 1.0);
}

// How much the soft corners shade a surface at pixel `p` at depth `z`:
// from the small image's four pixels round it, those on that surface.
fn soft_shade(p: vec2<i32>, z: f32) -> f32 {
    if z <= 0.0 {
        return 0.0;
    }
    let h = p / 2;
    let past = vec2<f32>(p - h * 2) * 0.5;
    let same = soft_same(z);
    var total = 0.0;
    var weight = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let step = vec2<i32>(i & 1, i >> 1u);
        let part = select(1.0 - past.x, past.x, step.x == 1) * select(1.0 - past.y, past.y, step.y == 1);
        if part <= 0.0 {
            continue;
        }
        let there = soft_depth(h + step);
        if there <= 0.0 {
            continue;
        }
        let w = part * (max(1.0 - abs(there - z) / same, 0.0) + 1e-3);
        total += textureLoad(soft_shares, h + step, 0).r * w;
        weight += w;
    }
    return SOFT_DARKEST * total / max(weight, 1e-6);
}

// The screen effects with soft corners: each sample of the pixel's depth
// on its own surface, so a shape's smoothed outline mixes the shade of
// what is on each side of it.
@fragment
fn effects_soft_fs(in: EffectsOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(in.clip.xy));
    let here = textureLoad(facing_image, p, 0);
    let first = textureLoad(depth_image, p, 0);
    var soft = 0.0;
    if here.a > 0.0 {
        var depths = vec4<f32>(
            first,
            textureLoad(depth_image, p, 1),
            textureLoad(depth_image, p, 2),
            textureLoad(depth_image, p, 3),
        );
        soft = soft_shade(p, first);
        let off = abs(depths - vec4<f32>(first));
        // Usually all on one surface: worked out once.
        if first <= 0.0 || max(max(off.y, off.z), off.w) > 0.2 * soft_same(first) {
            soft += soft_shade(p, depths.y) + soft_shade(p, depths.z) + soft_shade(p, depths.w);
            soft *= 0.25;
        }
    }
    return effects(p, here, min(soft, here.a));
}

@fragment
fn effects_soft_one_fs(in: EffectsOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(in.clip.xy));
    let here = textureLoad(facing_image, p, 0);
    let soft = soft_shade(p, textureLoad(depth_image_one, p, 0));
    return effects(p, here, min(soft, here.a));
}

// --------------------------------------------------------------- glow ---

// Painted glow spilling round itself (decision 0316; elsewhere called
// bloom), only in the painted Realistic and Godot previews, whose light
// is an engine's. The glow alone is drawn into a small image of its own,
// hidden behind what is in front of it, spread by halving that image
// again and again and adding the halves back together (glow.rs), and laid
// over the finished surfaces and the backdrop.

@group(1) @binding(0) var glow_from: texture_2d<f32>;
@group(1) @binding(1) var glow_sampler: sampler;

// The brightest a pixel's glow counts for: a glow turned far up spreads
// further, but a few pixels of it don't flood the view.
const GLOW_MOST = 6.0;
// How much of each wider, softer copy is added to the one before, and how
// much of them all is laid on the picture.
const GLOW_WIDER = 0.8;
const GLOW_STRENGTH = 0.22;

// Only what a surface gives off, and nothing of any other surface, which
// still hides what is behind it.
@fragment
fn glow_source_fs(in: FaceOut) -> @location(0) vec4<f32> {
    let at = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    let alpha = textureSample(grid_image, grid_sampler, at).a;
    let glow = textureSample(glow_image, grid_sampler, at);
    if cut_out() && alpha < 0.5 {
        discard;
    }
    let painted = object.surface.x > 3.5 && object.surface.x < 4.5;
    // Godot (3), Godot's toon (6) and Realistic (7).
    let preview = object.surface.w;
    let shows = painted && ((preview > 2.5 && preview < 3.5) || (preview > 5.5 && preview < 7.5));
    // Brought down whole, so that its colour stays.
    let given = glow.rgb * glow.a * clamp(object.marks.y, 0.0, 1000.0);
    let light = given * min(GLOW_MOST / max(max(given.r, max(given.g, given.b)), 1e-6), 1.0);
    return vec4<f32>(select(vec3<f32>(0.0), light, shows), 1.0);
}

struct GlowOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
};

@vertex
fn glow_vs(@builtin(vertex_index) index: u32) -> GlowOut {
    var corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0),
    );
    let xy = corners[index];
    var out: GlowOut;
    out.clip = vec4<f32>(xy, 0.0, 1.0);
    out.at = vec2<f32>(xy.x * 0.5 + 0.5, 0.5 - xy.y * 0.5);
    return out;
}

fn glow_at(at: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(glow_from, glow_sampler, at, 0.0).rgb;
}

// Half the size: the middle and four places round it, each the average of
// four pixels.
@fragment
fn glow_halve_fs(in: GlowOut) -> @location(0) vec4<f32> {
    let one = 1.0 / vec2<f32>(textureDimensions(glow_from));
    var sum = glow_at(in.at) * 4.0;
    sum += glow_at(in.at + one * vec2<f32>(-1.0, -1.0));
    sum += glow_at(in.at + one * vec2<f32>(1.0, -1.0));
    sum += glow_at(in.at + one * vec2<f32>(-1.0, 1.0));
    sum += glow_at(in.at + one * vec2<f32>(1.0, 1.0));
    return vec4<f32>(sum / 8.0, 1.0);
}

// The image read smoothly at a bigger size: eight places in a ring.
fn glow_wide(at: vec2<f32>) -> vec3<f32> {
    let one = 1.0 / vec2<f32>(textureDimensions(glow_from));
    var sum = glow_at(at + one * vec2<f32>(-1.0, 0.0));
    sum += glow_at(at + one * vec2<f32>(1.0, 0.0));
    sum += glow_at(at + one * vec2<f32>(0.0, -1.0));
    sum += glow_at(at + one * vec2<f32>(0.0, 1.0));
    sum += glow_at(at + one * vec2<f32>(-0.5, -0.5)) * 2.0;
    sum += glow_at(at + one * vec2<f32>(0.5, -0.5)) * 2.0;
    sum += glow_at(at + one * vec2<f32>(-0.5, 0.5)) * 2.0;
    sum += glow_at(at + one * vec2<f32>(0.5, 0.5)) * 2.0;
    return sum / 12.0;
}

@fragment
fn glow_widen_fs(in: GlowOut) -> @location(0) vec4<f32> {
    return vec4<f32>(glow_wide(in.at) * GLOW_WIDER, 1.0);
}

// Laid on the picture as light on light, never past white (the pipeline
// adds it to what is left of each colour below white), through the same
// tone mapping as the previews. Its long soft fade would show as rings on
// a dark backdrop, so it is nudged as that is (`unbanded`).
@fragment
fn glow_over_fs(in: GlowOut) -> @location(0) vec4<f32> {
    let spread = filmic(glow_wide(in.at) * GLOW_STRENGTH);
    let most = max(max(spread.r, spread.g), spread.b);
    // Nothing nudged where there is no glow to speak of.
    let shows = smoothstep(0.0, 0.004, most);
    return vec4<f32>(mix(spread, nudged(spread, 0.06, in.clip.xy), shows), 1.0);
}

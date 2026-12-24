#include <metal_stdlib>
#include <simd/simd.h>

using namespace metal;

float4 hsla_to_rgba(Hsla hsla);
float3 srgb_to_linear(float3 color);
float3 linear_to_srgb(float3 color);
float4 srgb_to_oklab(float4 color);
float4 oklab_to_srgb(float4 color);
float4 to_device_position(float2 unit_vertex, Bounds_ScaledPixels bounds,
                          constant Size_DevicePixels *viewport_size);
float4 to_device_position_transformed(float2 unit_vertex, Bounds_ScaledPixels bounds,
                          TransformationMatrix transformation,
                          constant Size_DevicePixels *input_viewport_size);

float2 to_tile_position(float2 unit_vertex, AtlasTile tile,
                        constant Size_DevicePixels *atlas_size);
float4 distance_from_clip_rect(float2 unit_vertex, Bounds_ScaledPixels bounds,
                               Bounds_ScaledPixels clip_bounds);
float4 distance_from_clip_rect_transformed(float2 unit_vertex, Bounds_ScaledPixels bounds,
                               Bounds_ScaledPixels clip_bounds, TransformationMatrix transformation);
float corner_dash_velocity(float dv1, float dv2);
float dash_alpha(float t, float period, float length, float dash_velocity,
                 float antialias_threshold);
float quarter_ellipse_sdf(float2 point, float2 radii);
float pick_corner_radius(float2 center_to_point, Corners_ScaledPixels corner_radii);
float quad_sdf(float2 point, Bounds_ScaledPixels bounds,
               Corners_ScaledPixels corner_radii);
float quad_sdf_impl(float2 center_to_point, float corner_radius);
float gaussian(float x, float sigma);
float2 erf(float2 x);
float blur_along_x(float x, float y, float sigma, float corner,
                   float2 half_size);
float4 over(float4 below, float4 above);
float radians(float degrees);
float4 fill_color(Background background, float2 position, Bounds_ScaledPixels bounds,
  float4 solid_color, float4 color0, float4 color1);

struct GradientColor {
  float4 solid;
  float4 color0;
  float4 color1;
};
GradientColor prepare_fill_color(uint tag, uint color_space, Hsla solid, Hsla color0, Hsla color1);

struct QuadVertexOutput {
  uint quad_id [[flat]];
  float4 position [[position]];
  float4 border_color [[flat]];
  float4 background_solid [[flat]];
  float4 background_color0 [[flat]];
  float4 background_color1 [[flat]];
  float clip_distance [[clip_distance]][4];
};

struct QuadFragmentInput {
  uint quad_id [[flat]];
  float4 position [[position]];
  float4 border_color [[flat]];
  float4 background_solid [[flat]];
  float4 background_color0 [[flat]];
  float4 background_color1 [[flat]];
};

vertex QuadVertexOutput quad_vertex(uint unit_vertex_id [[vertex_id]],
                                    uint quad_id [[instance_id]],
                                    constant float2 *unit_vertices
                                    [[buffer(QuadInputIndex_Vertices)]],
                                    constant Quad *quads
                                    [[buffer(QuadInputIndex_Quads)]],
                                    constant Size_DevicePixels *viewport_size
                                    [[buffer(QuadInputIndex_ViewportSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  Quad quad = quads[quad_id];
  float4 device_position =
      to_device_position(unit_vertex, quad.bounds, viewport_size);
  float4 clip_distance = distance_from_clip_rect(unit_vertex, quad.bounds,
                                                 quad.content_mask.bounds);
  float4 border_color = hsla_to_rgba(quad.border_color);

  GradientColor gradient = prepare_fill_color(
    quad.background.tag,
    quad.background.color_space,
    quad.background.solid,
    quad.background.colors[0].color,
    quad.background.colors[1].color
  );

  return QuadVertexOutput{
      quad_id,
      device_position,
      border_color,
      gradient.solid,
      gradient.color0,
      gradient.color1,
      {clip_distance.x, clip_distance.y, clip_distance.z, clip_distance.w}};
}

fragment float4 quad_fragment(QuadFragmentInput input [[stage_in]],
                              constant Quad *quads
                              [[buffer(QuadInputIndex_Quads)]]) {
  Quad quad = quads[input.quad_id];
  float4 background_color = fill_color(quad.background, input.position.xy, quad.bounds,
    input.background_solid, input.background_color0, input.background_color1);

  bool unrounded = quad.corner_radii.top_left == 0.0 &&
    quad.corner_radii.bottom_left == 0.0 &&
    quad.corner_radii.top_right == 0.0 &&
    quad.corner_radii.bottom_right == 0.0;

  // Fast path when the quad is not rounded and doesn't have any border
  if (quad.border_widths.top == 0.0 &&
      quad.border_widths.left == 0.0 &&
      quad.border_widths.right == 0.0 &&
      quad.border_widths.bottom == 0.0 &&
      unrounded) {
    return background_color;
  }

  float2 size = float2(quad.bounds.size.width, quad.bounds.size.height);
  float2 half_size = size / 2.0;
  float2 point = input.position.xy - float2(quad.bounds.origin.x, quad.bounds.origin.y);
  float2 center_to_point = point - half_size;

  // Signed distance field threshold for inclusion of pixels. 0.5 is the
  // minimum distance between the center of the pixel and the edge.
  const float antialias_threshold = 0.5;

  // Radius of the nearest corner
  float corner_radius = pick_corner_radius(center_to_point, quad.corner_radii);

  // Width of the nearest borders
  float2 border = float2(
    center_to_point.x < 0.0 ? quad.border_widths.left : quad.border_widths.right,
    center_to_point.y < 0.0 ? quad.border_widths.top : quad.border_widths.bottom
  );

  // 0-width borders are reduced so that `inner_sdf >= antialias_threshold`.
  // The purpose of this is to not draw antialiasing pixels in this case.
  float2 reduced_border = float2(
    border.x == 0.0 ? -antialias_threshold : border.x,
    border.y == 0.0 ? -antialias_threshold : border.y);

  // Vector from the corner of the quad bounds to the point, after mirroring
  // the point into the bottom right quadrant. Both components are <= 0.
  float2 corner_to_point = fabs(center_to_point) - half_size;

  // Vector from the point to the center of the rounded corner's circle, also
  // mirrored into bottom right quadrant.
  float2 corner_center_to_point = corner_to_point + corner_radius;

  // Whether the nearest point on the border is rounded
  bool is_near_rounded_corner =
    corner_center_to_point.x >= 0.0 &&
    corner_center_to_point.y >= 0.0;

  // Vector from straight border inner corner to point.
  //
  // 0-width borders are turned into width -1 so that inner_sdf is > 1.0 near
  // the border. Without this, antialiasing pixels would be drawn.
  float2 straight_border_inner_corner_to_point = corner_to_point + reduced_border;

  // Whether the point is beyond the inner edge of the straight border
  bool is_beyond_inner_straight_border =
    straight_border_inner_corner_to_point.x > 0.0 ||
    straight_border_inner_corner_to_point.y > 0.0;


  // Whether the point is far enough inside the quad, such that the pixels are
  // not affected by the straight border.
  bool is_within_inner_straight_border =
    straight_border_inner_corner_to_point.x < -antialias_threshold &&
    straight_border_inner_corner_to_point.y < -antialias_threshold;

  // Fast path for points that must be part of the background
  if (is_within_inner_straight_border && !is_near_rounded_corner) {
    return background_color;
  }

  // Signed distance of the point to the outside edge of the quad's border
  float outer_sdf = quad_sdf_impl(corner_center_to_point, corner_radius);

  // Approximate signed distance of the point to the inside edge of the quad's
  // border. It is negative outside this edge (within the border), and
  // positive inside.
  //
  // This is not always an accurate signed distance:
  // * The rounded portions with varying border width use an approximation of
  //   nearest-point-on-ellipse.
  // * When it is quickly known to be outside the edge, -1.0 is used.
  float inner_sdf = 0.0;
  if (corner_center_to_point.x <= 0.0 || corner_center_to_point.y <= 0.0) {
    // Fast paths for straight borders
    inner_sdf = -max(straight_border_inner_corner_to_point.x,
                     straight_border_inner_corner_to_point.y);
  } else if (is_beyond_inner_straight_border) {
    // Fast path for points that must be outside the inner edge
    inner_sdf = -1.0;
  } else if (reduced_border.x == reduced_border.y) {
    // Fast path for circular inner edge.
    inner_sdf = -(outer_sdf + reduced_border.x);
  } else {
    float2 ellipse_radii = max(float2(0.0), float2(corner_radius) - reduced_border);
    inner_sdf = quarter_ellipse_sdf(corner_center_to_point, ellipse_radii);
  }

  // Negative when inside the border
  float border_sdf = max(inner_sdf, outer_sdf);

  float4 color = background_color;
  if (border_sdf < antialias_threshold) {
    float4 border_color = input.border_color;

    // Dashed border logic when border_style == 1
    if (quad.border_style == 1) {
      // Position along the perimeter in "dash space", where each dash
      // period has length 1
      float t = 0.0;

      // Total number of dash periods, so that the dash spacing can be
      // adjusted to evenly divide it
      float max_t = 0.0;

      // Border width is proportional to dash size. This is the behavior
      // used by browsers, but also avoids dashes from different segments
      // overlapping when dash size is smaller than the border width.
      //
      // Dash pattern: (2 * border width) dash, (1 * border width) gap
      const float dash_length_per_width = 2.0;
      const float dash_gap_per_width = 1.0;
      const float dash_period_per_width = dash_length_per_width + dash_gap_per_width;

      // Since the dash size is determined by border width, the density of
      // dashes varies. Multiplying a pixel distance by this returns a
      // position in dash space - it has units (dash period / pixels). So
      // a dash velocity of (1 / 10) is 1 dash every 10 pixels.
      float dash_velocity = 0.0;

      // Dividing this by the border width gives the dash velocity
      const float dv_numerator = 1.0 / dash_period_per_width;

      if (unrounded) {
        // When corners aren't rounded, the dashes are separately laid
        // out on each straight line, rather than around the whole
        // perimeter. This way each line starts and ends with a dash.
        bool is_horizontal = corner_center_to_point.x < corner_center_to_point.y;

        // Choosing the right border width for dashed borders.
        // TODO: A better solution exists taking a look at the whole file.
        // this does not fix single dashed borders at the corners
        float2 dashed_border = float2(
        fmax(quad.border_widths.bottom, quad.border_widths.top),
        fmax(quad.border_widths.right, quad.border_widths.left));

        float border_width = is_horizontal ? dashed_border.x : dashed_border.y;
        dash_velocity = dv_numerator / border_width;
        t = is_horizontal ? point.x : point.y;
        t *= dash_velocity;
        max_t = is_horizontal ? size.x : size.y;
        max_t *= dash_velocity;
      } else {
        // When corners are rounded, the dashes are laid out clockwise
        // around the whole perimeter.

        float r_tr = quad.corner_radii.top_right;
        float r_br = quad.corner_radii.bottom_right;
        float r_bl = quad.corner_radii.bottom_left;
        float r_tl = quad.corner_radii.top_left;

        float w_t = quad.border_widths.top;
        float w_r = quad.border_widths.right;
        float w_b = quad.border_widths.bottom;
        float w_l = quad.border_widths.left;

        // Straight side dash velocities
        float dv_t = w_t <= 0.0 ? 0.0 : dv_numerator / w_t;
        float dv_r = w_r <= 0.0 ? 0.0 : dv_numerator / w_r;
        float dv_b = w_b <= 0.0 ? 0.0 : dv_numerator / w_b;
        float dv_l = w_l <= 0.0 ? 0.0 : dv_numerator / w_l;

        // Straight side lengths in dash space
        float s_t = (size.x - r_tl - r_tr) * dv_t;
        float s_r = (size.y - r_tr - r_br) * dv_r;
        float s_b = (size.x - r_br - r_bl) * dv_b;
        float s_l = (size.y - r_bl - r_tl) * dv_l;

        float corner_dash_velocity_tr = corner_dash_velocity(dv_t, dv_r);
        float corner_dash_velocity_br = corner_dash_velocity(dv_b, dv_r);
        float corner_dash_velocity_bl = corner_dash_velocity(dv_b, dv_l);
        float corner_dash_velocity_tl = corner_dash_velocity(dv_t, dv_l);

        // Corner lengths in dash space
        float c_tr = r_tr * (M_PI_F / 2.0) * corner_dash_velocity_tr;
        float c_br = r_br * (M_PI_F / 2.0) * corner_dash_velocity_br;
        float c_bl = r_bl * (M_PI_F / 2.0) * corner_dash_velocity_bl;
        float c_tl = r_tl * (M_PI_F / 2.0) * corner_dash_velocity_tl;

        // Cumulative dash space upto each segment
        float upto_tr = s_t;
        float upto_r = upto_tr + c_tr;
        float upto_br = upto_r + s_r;
        float upto_b = upto_br + c_br;
        float upto_bl = upto_b + s_b;
        float upto_l = upto_bl + c_bl;
        float upto_tl = upto_l + s_l;
        max_t = upto_tl + c_tl;

        if (is_near_rounded_corner) {
          float radians = atan2(corner_center_to_point.y, corner_center_to_point.x);
          float corner_t = radians * corner_radius;

          if (center_to_point.x >= 0.0) {
            if (center_to_point.y < 0.0) {
              dash_velocity = corner_dash_velocity_tr;
              // Subtracted because radians is pi/2 to 0 when
              // going clockwise around the top right corner,
              // since the y axis has been flipped
              t = upto_r - corner_t * dash_velocity;
            } else {
              dash_velocity = corner_dash_velocity_br;
              // Added because radians is 0 to pi/2 when going
              // clockwise around the bottom-right corner
              t = upto_br + corner_t * dash_velocity;
            }
          } else {
            if (center_to_point.y >= 0.0) {
              dash_velocity = corner_dash_velocity_bl;
              // Subtracted because radians is pi/1 to 0 when
              // going clockwise around the bottom-left corner,
              // since the x axis has been flipped
              t = upto_l - corner_t * dash_velocity;
            } else {
              dash_velocity = corner_dash_velocity_tl;
              // Added because radians is 0 to pi/2 when going
              // clockwise around the top-left corner, since both
              // axis were flipped
              t = upto_tl + corner_t * dash_velocity;
            }
          }
        } else {
          // Straight borders
          bool is_horizontal = corner_center_to_point.x < corner_center_to_point.y;
          if (is_horizontal) {
            if (center_to_point.y < 0.0) {
              dash_velocity = dv_t;
              t = (point.x - r_tl) * dash_velocity;
            } else {
              dash_velocity = dv_b;
              t = upto_bl - (point.x - r_bl) * dash_velocity;
            }
          } else {
            if (center_to_point.x < 0.0) {
              dash_velocity = dv_l;
              t = upto_tl - (point.y - r_tl) * dash_velocity;
            } else {
              dash_velocity = dv_r;
              t = upto_r + (point.y - r_tr) * dash_velocity;
            }
          }
        }
      }

      float dash_length = dash_length_per_width / dash_period_per_width;
      float desired_dash_gap = dash_gap_per_width / dash_period_per_width;

      // Straight borders should start and end with a dash, so max_t is
      // reduced to cause this.
      max_t -= unrounded ? dash_length : 0.0;
      if (max_t >= 1.0) {
        // Adjust dash gap to evenly divide max_t
        float dash_count = floor(max_t);
        float dash_period = max_t / dash_count;
        border_color.a *= dash_alpha(t, dash_period, dash_length, dash_velocity,
                                     antialias_threshold);
      } else if (unrounded) {
        // When there isn't enough space for the full gap between the
        // two start / end dashes of a straight border, reduce gap to
        // make them fit.
        float dash_gap = max_t - dash_length;
        if (dash_gap > 0.0) {
          float dash_period = dash_length + dash_gap;
          border_color.a *= dash_alpha(t, dash_period, dash_length, dash_velocity,
                                       antialias_threshold);
        }
      }
    }

    // Blend the border on top of the background and then linearly interpolate
    // between the two as we slide inside the background.
    float4 blended_border = over(background_color, border_color);
    color = mix(background_color, blended_border,
                saturate(antialias_threshold - inner_sdf));
  }

  return color * float4(1.0, 1.0, 1.0, saturate(antialias_threshold - outer_sdf));
}

// Returns the dash velocity of a corner given the dash velocity of the two
// sides, by returning the slower velocity (larger dashes).
//
// Since 0 is used for dash velocity when the border width is 0 (instead of
// +inf), this returns the other dash velocity in that case.
//
// An alternative to this might be to appropriately interpolate the dash
// velocity around the corner, but that seems overcomplicated.
float corner_dash_velocity(float dv1, float dv2) {
  if (dv1 == 0.0) {
    return dv2;
  } else if (dv2 == 0.0) {
    return dv1;
  } else {
    return min(dv1, dv2);
  }
}

// Returns alpha used to render antialiased dashes.
// `t` is within the dash when `fmod(t, period) < length`.
float dash_alpha(
    float t, float period, float length, float dash_velocity,
    float antialias_threshold) {
  float half_period = period / 2.0;
  float half_length = length / 2.0;
  // Value in [-half_period, half_period]
  // The dash is in [-half_length, half_length]
  float centered = fmod(t + half_period - half_length, period) - half_period;
  // Signed distance for the dash, negative values are inside the dash
  float signed_distance = abs(centered) - half_length;
  // Antialiased alpha based on the signed distance
  return saturate(antialias_threshold - signed_distance / dash_velocity);
}

// This approximates distance to the nearest point to a quarter ellipse in a way
// that is sufficient for anti-aliasing when the ellipse is not very eccentric.
// The components of `point` are expected to be positive.
//
// Negative on the outside and positive on the inside.
float quarter_ellipse_sdf(float2 point, float2 radii) {
  // Scale the space to treat the ellipse like a unit circle
  float2 circle_vec = point / radii;
  float unit_circle_sdf = length(circle_vec) - 1.0;
  // Approximate up-scaling of the length by using the average of the radii.
  //
  // TODO: A better solution would be to use the gradient of the implicit
  // function for an ellipse to approximate a scaling factor.
  return unit_circle_sdf * (radii.x + radii.y) * -0.5;
}

struct ShadowVertexOutput {
  float4 position [[position]];
  float4 color [[flat]];
  uint shadow_id [[flat]];
  float clip_distance [[clip_distance]][4];
};

struct ShadowFragmentInput {
  float4 position [[position]];
  float4 color [[flat]];
  uint shadow_id [[flat]];
};

vertex ShadowVertexOutput shadow_vertex(
    uint unit_vertex_id [[vertex_id]], uint shadow_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(ShadowInputIndex_Vertices)]],
    constant Shadow *shadows [[buffer(ShadowInputIndex_Shadows)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(ShadowInputIndex_ViewportSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  Shadow shadow = shadows[shadow_id];

  float margin = 3. * shadow.blur_radius;
  // Set the bounds of the shadow and adjust its size based on the shadow's
  // spread radius to achieve the spreading effect
  Bounds_ScaledPixels bounds = shadow.bounds;
  bounds.origin.x -= margin;
  bounds.origin.y -= margin;
  bounds.size.width += 2. * margin;
  bounds.size.height += 2. * margin;

  float4 device_position =
      to_device_position(unit_vertex, bounds, viewport_size);
  float4 clip_distance =
      distance_from_clip_rect(unit_vertex, bounds, shadow.content_mask.bounds);
  float4 color = hsla_to_rgba(shadow.color);

  return ShadowVertexOutput{
      device_position,
      color,
      shadow_id,
      {clip_distance.x, clip_distance.y, clip_distance.z, clip_distance.w}};
}

fragment float4 shadow_fragment(ShadowFragmentInput input [[stage_in]],
                                constant Shadow *shadows
                                [[buffer(ShadowInputIndex_Shadows)]]) {
  Shadow shadow = shadows[input.shadow_id];

  float2 origin = float2(shadow.bounds.origin.x, shadow.bounds.origin.y);
  float2 size = float2(shadow.bounds.size.width, shadow.bounds.size.height);
  float2 half_size = size / 2.;
  float2 center = origin + half_size;
  float2 point = input.position.xy - center;
  float corner_radius;
  if (point.x < 0.) {
    if (point.y < 0.) {
      corner_radius = shadow.corner_radii.top_left;
    } else {
      corner_radius = shadow.corner_radii.bottom_left;
    }
  } else {
    if (point.y < 0.) {
      corner_radius = shadow.corner_radii.top_right;
    } else {
      corner_radius = shadow.corner_radii.bottom_right;
    }
  }

  float alpha;
  if (shadow.blur_radius == 0.) {
    float distance = quad_sdf(input.position.xy, shadow.bounds, shadow.corner_radii);
    alpha = saturate(0.5 - distance);
  } else {
    // The signal is only non-zero in a limited range, so don't waste samples
    float low = point.y - half_size.y;
    float high = point.y + half_size.y;
    float start = clamp(-3. * shadow.blur_radius, low, high);
    float end = clamp(3. * shadow.blur_radius, low, high);

    // Accumulate samples (we can get away with surprisingly few samples)
    float step = (end - start) / 4.;
    float y = start + step * 0.5;
    alpha = 0.;
    for (int i = 0; i < 4; i++) {
      alpha += blur_along_x(point.x, point.y - y, shadow.blur_radius,
                            corner_radius, half_size) *
               gaussian(y, shadow.blur_radius) * step;
      y += step;
    }
  }

  return input.color * float4(1., 1., 1., alpha);
}

struct UnderlineVertexOutput {
  float4 position [[position]];
  float4 color [[flat]];
  uint underline_id [[flat]];
  float clip_distance [[clip_distance]][4];
};

struct UnderlineFragmentInput {
  float4 position [[position]];
  float4 color [[flat]];
  uint underline_id [[flat]];
};

vertex UnderlineVertexOutput underline_vertex(
    uint unit_vertex_id [[vertex_id]], uint underline_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(UnderlineInputIndex_Vertices)]],
    constant Underline *underlines [[buffer(UnderlineInputIndex_Underlines)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(ShadowInputIndex_ViewportSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  Underline underline = underlines[underline_id];
  float4 device_position =
      to_device_position(unit_vertex, underline.bounds, viewport_size);
  float4 clip_distance = distance_from_clip_rect(unit_vertex, underline.bounds,
                                                 underline.content_mask.bounds);
  float4 color = hsla_to_rgba(underline.color);
  return UnderlineVertexOutput{
      device_position,
      color,
      underline_id,
      {clip_distance.x, clip_distance.y, clip_distance.z, clip_distance.w}};
}

fragment float4 underline_fragment(UnderlineFragmentInput input [[stage_in]],
                                   constant Underline *underlines
                                   [[buffer(UnderlineInputIndex_Underlines)]]) {
  const float WAVE_FREQUENCY = 2.0;
  const float WAVE_HEIGHT_RATIO = 0.8;

  Underline underline = underlines[input.underline_id];
  if (underline.wavy) {
    float half_thickness = underline.thickness * 0.5;
    float2 origin =
        float2(underline.bounds.origin.x, underline.bounds.origin.y);

    float2 st = ((input.position.xy - origin) / underline.bounds.size.height) -
                float2(0., 0.5);
    float frequency = (M_PI_F * WAVE_FREQUENCY * underline.thickness) / underline.bounds.size.height;
    float amplitude = (underline.thickness * WAVE_HEIGHT_RATIO) / underline.bounds.size.height;

    float sine = sin(st.x * frequency) * amplitude;
    float dSine = cos(st.x * frequency) * amplitude * frequency;
    float distance = (st.y - sine) / sqrt(1. + dSine * dSine);
    float distance_in_pixels = distance * underline.bounds.size.height;
    float distance_from_top_border = distance_in_pixels - half_thickness;
    float distance_from_bottom_border = distance_in_pixels + half_thickness;
    float alpha = saturate(
        0.5 - max(-distance_from_bottom_border, distance_from_top_border));
    return input.color * float4(1., 1., 1., alpha);
  } else {
    return input.color;
  }
}

struct MonochromeSpriteVertexOutput {
  float4 position [[position]];
  float2 tile_position;
  float4 color [[flat]];
  float4 clip_distance;
};

struct MonochromeSpriteFragmentInput {
  float4 position [[position]];
  float2 tile_position;
  float4 color [[flat]];
  float4 clip_distance;
};

vertex MonochromeSpriteVertexOutput monochrome_sprite_vertex(
    uint unit_vertex_id [[vertex_id]], uint sprite_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(SpriteInputIndex_Vertices)]],
    constant MonochromeSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(SpriteInputIndex_ViewportSize)]],
    constant Size_DevicePixels *atlas_size
    [[buffer(SpriteInputIndex_AtlasTextureSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  MonochromeSprite sprite = sprites[sprite_id];
  float4 device_position =
      to_device_position_transformed(unit_vertex, sprite.bounds, sprite.transformation, viewport_size);
  float4 clip_distance = distance_from_clip_rect_transformed(unit_vertex, sprite.bounds,
                                                 sprite.content_mask.bounds, sprite.transformation);
  float2 tile_position = to_tile_position(unit_vertex, sprite.tile, atlas_size);
  float4 color = hsla_to_rgba(sprite.color);
  return MonochromeSpriteVertexOutput{
      device_position,
      tile_position,
      color,
      {clip_distance.x, clip_distance.y, clip_distance.z, clip_distance.w}};
}

fragment float4 monochrome_sprite_fragment(
    MonochromeSpriteFragmentInput input [[stage_in]],
    constant MonochromeSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
    texture2d<float> atlas_texture [[texture(SpriteInputIndex_AtlasTexture)]]) {
  if (any(input.clip_distance < float4(0.0))) {
    return float4(0.0);
  }

  constexpr sampler atlas_texture_sampler(mag_filter::linear,
                                          min_filter::linear);
  float4 sample =
      atlas_texture.sample(atlas_texture_sampler, input.tile_position);
  float4 color = input.color;
  color.a *= sample.a;
  return color;
}

struct PolychromeSpriteVertexOutput {
  float4 position [[position]];
  float2 tile_position;
  uint sprite_id [[flat]];
  float clip_distance [[clip_distance]][4];
};

struct PolychromeSpriteFragmentInput {
  float4 position [[position]];
  float2 tile_position;
  uint sprite_id [[flat]];
};

vertex PolychromeSpriteVertexOutput polychrome_sprite_vertex(
    uint unit_vertex_id [[vertex_id]], uint sprite_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(SpriteInputIndex_Vertices)]],
    constant PolychromeSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(SpriteInputIndex_ViewportSize)]],
    constant Size_DevicePixels *atlas_size
    [[buffer(SpriteInputIndex_AtlasTextureSize)]]) {

  float2 unit_vertex = unit_vertices[unit_vertex_id];
  PolychromeSprite sprite = sprites[sprite_id];
  float4 device_position =
      to_device_position(unit_vertex, sprite.bounds, viewport_size);
  float4 clip_distance = distance_from_clip_rect(unit_vertex, sprite.bounds,
                                                 sprite.content_mask.bounds);
  float2 tile_position = to_tile_position(unit_vertex, sprite.tile, atlas_size);
  return PolychromeSpriteVertexOutput{
      device_position,
      tile_position,
      sprite_id,
      {clip_distance.x, clip_distance.y, clip_distance.z, clip_distance.w}};
}

fragment float4 polychrome_sprite_fragment(
    PolychromeSpriteFragmentInput input [[stage_in]],
    constant PolychromeSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
    texture2d<float> atlas_texture [[texture(SpriteInputIndex_AtlasTexture)]]) {
  PolychromeSprite sprite = sprites[input.sprite_id];
  constexpr sampler atlas_texture_sampler(mag_filter::linear,
                                          min_filter::linear);
  float4 sample =
      atlas_texture.sample(atlas_texture_sampler, input.tile_position);
  float distance =
      quad_sdf(input.position.xy, sprite.bounds, sprite.corner_radii);

  float4 color = sample;
  if (sprite.grayscale) {
    float grayscale = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
    color.r = grayscale;
    color.g = grayscale;
    color.b = grayscale;
  }
  color.a *= sprite.opacity * saturate(0.5 - distance);
  return color;
}

struct PathRasterizationVertexOutput {
  float4 position [[position]];
  float2 st_position;
  uint vertex_id [[flat]];
  float clip_rect_distance [[clip_distance]][4];
};

struct PathRasterizationFragmentInput {
  float4 position [[position]];
  float2 st_position;
  uint vertex_id [[flat]];
};

vertex PathRasterizationVertexOutput path_rasterization_vertex(
  uint vertex_id [[vertex_id]],
  constant PathRasterizationVertex *vertices [[buffer(PathRasterizationInputIndex_Vertices)]],
  constant Size_DevicePixels *atlas_size [[buffer(PathRasterizationInputIndex_ViewportSize)]]
) {
  PathRasterizationVertex v = vertices[vertex_id];
  float2 vertex_position = float2(v.xy_position.x, v.xy_position.y);
  float4 position = float4(
    vertex_position * float2(2. / atlas_size->width, -2. / atlas_size->height) + float2(-1., 1.),
    0.,
    1.
  );
  return PathRasterizationVertexOutput{
      position,
      float2(v.st_position.x, v.st_position.y),
      vertex_id,
      {
        v.xy_position.x - v.bounds.origin.x,
        v.bounds.origin.x + v.bounds.size.width - v.xy_position.x,
        v.xy_position.y - v.bounds.origin.y,
        v.bounds.origin.y + v.bounds.size.height - v.xy_position.y
      }
  };
}

fragment float4 path_rasterization_fragment(
  PathRasterizationFragmentInput input [[stage_in]],
  constant PathRasterizationVertex *vertices [[buffer(PathRasterizationInputIndex_Vertices)]]
) {
  float2 dx = dfdx(input.st_position);
  float2 dy = dfdy(input.st_position);

  PathRasterizationVertex v = vertices[input.vertex_id];
  Background background = v.color;
  Bounds_ScaledPixels path_bounds = v.bounds;
  float alpha;
  if (length(float2(dx.x, dy.x)) < 0.001) {
    alpha = 1.0;
  } else {
    float2 gradient = float2(
      (2. * input.st_position.x) * dx.x - dx.y,
      (2. * input.st_position.x) * dy.x - dy.y
    );
    float f = (input.st_position.x * input.st_position.x) - input.st_position.y;
    float distance = f / length(gradient);
    alpha = saturate(0.5 - distance);
  }

  GradientColor gradient_color = prepare_fill_color(
    background.tag,
    background.color_space,
    background.solid,
    background.colors[0].color,
    background.colors[1].color
  );

  float4 color = fill_color(
    background,
    input.position.xy,
    path_bounds,
    gradient_color.solid,
    gradient_color.color0,
    gradient_color.color1
  );
  return float4(color.rgb * color.a * alpha, alpha * color.a);
}

struct PathSpriteVertexOutput {
  float4 position [[position]];
  float2 texture_coords;
};

vertex PathSpriteVertexOutput path_sprite_vertex(
  uint unit_vertex_id [[vertex_id]],
  uint sprite_id [[instance_id]],
  constant float2 *unit_vertices [[buffer(SpriteInputIndex_Vertices)]],
  constant PathSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
  constant Size_DevicePixels *viewport_size [[buffer(SpriteInputIndex_ViewportSize)]]
) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  PathSprite sprite = sprites[sprite_id];
  // Don't apply content mask because it was already accounted for when
  // rasterizing the path.
  float4 device_position =
      to_device_position(unit_vertex, sprite.bounds, viewport_size);

  float2 screen_position = float2(sprite.bounds.origin.x, sprite.bounds.origin.y) + unit_vertex * float2(sprite.bounds.size.width, sprite.bounds.size.height);
  float2 texture_coords = screen_position / float2(viewport_size->width, viewport_size->height);

  return PathSpriteVertexOutput{
    device_position,
    texture_coords
  };
}

fragment float4 path_sprite_fragment(
  PathSpriteVertexOutput input [[stage_in]],
  texture2d<float> intermediate_texture [[texture(SpriteInputIndex_AtlasTexture)]]
) {
  constexpr sampler intermediate_texture_sampler(mag_filter::linear, min_filter::linear);
  return intermediate_texture.sample(intermediate_texture_sampler, input.texture_coords);
}

struct SurfaceVertexOutput {
  float4 position [[position]];
  float2 texture_position;
  float clip_distance [[clip_distance]][4];
};

struct SurfaceFragmentInput {
  float4 position [[position]];
  float2 texture_position;
};

vertex SurfaceVertexOutput surface_vertex(
    uint unit_vertex_id [[vertex_id]], uint surface_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(SurfaceInputIndex_Vertices)]],
    constant SurfaceBounds *surfaces [[buffer(SurfaceInputIndex_Surfaces)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(SurfaceInputIndex_ViewportSize)]],
    constant Size_DevicePixels *texture_size
    [[buffer(SurfaceInputIndex_TextureSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  SurfaceBounds surface = surfaces[surface_id];
  float4 device_position =
      to_device_position(unit_vertex, surface.bounds, viewport_size);
  float4 clip_distance = distance_from_clip_rect(unit_vertex, surface.bounds,
                                                 surface.content_mask.bounds);
  // We are going to copy the whole texture, so the texture position corresponds
  // to the current vertex of the unit triangle.
  float2 texture_position = unit_vertex;
  return SurfaceVertexOutput{
      device_position,
      texture_position,
      {clip_distance.x, clip_distance.y, clip_distance.z, clip_distance.w}};
}

fragment float4 surface_fragment(SurfaceFragmentInput input [[stage_in]],
                                 texture2d<float> y_texture
                                 [[texture(SurfaceInputIndex_YTexture)]],
                                 texture2d<float> cb_cr_texture
                                 [[texture(SurfaceInputIndex_CbCrTexture)]]) {
  constexpr sampler texture_sampler(mag_filter::linear, min_filter::linear);
  const float4x4 ycbcrToRGBTransform =
      float4x4(float4(+1.0000f, +1.0000f, +1.0000f, +0.0000f),
               float4(+0.0000f, -0.3441f, +1.7720f, +0.0000f),
               float4(+1.4020f, -0.7141f, +0.0000f, +0.0000f),
               float4(-0.7010f, +0.5291f, -0.8860f, +1.0000f));
  float4 ycbcr = float4(
      y_texture.sample(texture_sampler, input.texture_position).r,
      cb_cr_texture.sample(texture_sampler, input.texture_position).rg, 1.0);

  return ycbcrToRGBTransform * ycbcr;
}

float4 hsla_to_rgba(Hsla hsla) {
  float h = hsla.h * 6.0; // Now, it's an angle but scaled in [0, 6) range
  float s = hsla.s;
  float l = hsla.l;
  float a = hsla.a;

  float c = (1.0 - fabs(2.0 * l - 1.0)) * s;
  float x = c * (1.0 - fabs(fmod(h, 2.0) - 1.0));
  float m = l - c / 2.0;

  float r = 0.0;
  float g = 0.0;
  float b = 0.0;

  if (h >= 0.0 && h < 1.0) {
    r = c;
    g = x;
    b = 0.0;
  } else if (h >= 1.0 && h < 2.0) {
    r = x;
    g = c;
    b = 0.0;
  } else if (h >= 2.0 && h < 3.0) {
    r = 0.0;
    g = c;
    b = x;
  } else if (h >= 3.0 && h < 4.0) {
    r = 0.0;
    g = x;
    b = c;
  } else if (h >= 4.0 && h < 5.0) {
    r = x;
    g = 0.0;
    b = c;
  } else {
    r = c;
    g = 0.0;
    b = x;
  }

  float4 rgba;
  rgba.x = (r + m);
  rgba.y = (g + m);
  rgba.z = (b + m);
  rgba.w = a;
  return rgba;
}

float3 srgb_to_linear(float3 color) {
  return pow(color, float3(2.2));
}

float3 linear_to_srgb(float3 color) {
  return pow(color, float3(1.0 / 2.2));
}

// Converts a sRGB color to the Oklab color space.
// Reference: https://bottosson.github.io/posts/oklab/#converting-from-linear-srgb-to-oklab
float4 srgb_to_oklab(float4 color) {
  // Convert non-linear sRGB to linear sRGB
  color = float4(srgb_to_linear(color.rgb), color.a);

  float l = 0.4122214708 * color.r + 0.5363325363 * color.g + 0.0514459929 * color.b;
  float m = 0.2119034982 * color.r + 0.6806995451 * color.g + 0.1073969566 * color.b;
  float s = 0.0883024619 * color.r + 0.2817188376 * color.g + 0.6299787005 * color.b;

  float l_ = pow(l, 1.0/3.0);
  float m_ = pow(m, 1.0/3.0);
  float s_ = pow(s, 1.0/3.0);

  return float4(
   	0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
   	1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
   	0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
   	color.a
  );
}

// Converts an Oklab color to the sRGB color space.
float4 oklab_to_srgb(float4 color) {
  float l_ = color.r + 0.3963377774 * color.g + 0.2158037573 * color.b;
  float m_ = color.r - 0.1055613458 * color.g - 0.0638541728 * color.b;
  float s_ = color.r - 0.0894841775 * color.g - 1.2914855480 * color.b;

  float l = l_ * l_ * l_;
  float m = m_ * m_ * m_;
  float s = s_ * s_ * s_;

  float3 linear_rgb = float3(
   	4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
   	-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
   	-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s
  );

  // Convert linear sRGB to non-linear sRGB
  return float4(linear_to_srgb(linear_rgb), color.a);
}

float4 to_device_position(float2 unit_vertex, Bounds_ScaledPixels bounds,
                          constant Size_DevicePixels *input_viewport_size) {
  float2 position =
      unit_vertex * float2(bounds.size.width, bounds.size.height) +
      float2(bounds.origin.x, bounds.origin.y);
  float2 viewport_size = float2((float)input_viewport_size->width,
                                (float)input_viewport_size->height);
  float2 device_position =
      position / viewport_size * float2(2., -2.) + float2(-1., 1.);
  return float4(device_position, 0., 1.);
}

float4 to_device_position_transformed(float2 unit_vertex, Bounds_ScaledPixels bounds,
                          TransformationMatrix transformation,
                          constant Size_DevicePixels *input_viewport_size) {
  float2 position =
      unit_vertex * float2(bounds.size.width, bounds.size.height) +
      float2(bounds.origin.x, bounds.origin.y);

  // Apply the transformation matrix to the position via matrix multiplication.
  float2 transformed_position = float2(0, 0);
  transformed_position[0] = position[0] * transformation.rotation_scale[0][0] + position[1] * transformation.rotation_scale[0][1];
  transformed_position[1] = position[0] * transformation.rotation_scale[1][0] + position[1] * transformation.rotation_scale[1][1];

  // Add in the translation component of the transformation matrix.
  transformed_position[0] += transformation.translation[0];
  transformed_position[1] += transformation.translation[1];

  float2 viewport_size = float2((float)input_viewport_size->width,
                                (float)input_viewport_size->height);
  float2 device_position =
      transformed_position / viewport_size * float2(2., -2.) + float2(-1., 1.);
  return float4(device_position, 0., 1.);
}


float2 to_tile_position(float2 unit_vertex, AtlasTile tile,
                        constant Size_DevicePixels *atlas_size) {
  float2 tile_origin = float2(tile.bounds.origin.x, tile.bounds.origin.y);
  float2 tile_size = float2(tile.bounds.size.width, tile.bounds.size.height);
  return (tile_origin + unit_vertex * tile_size) /
         float2((float)atlas_size->width, (float)atlas_size->height);
}

// Selects corner radius based on quadrant.
float pick_corner_radius(float2 center_to_point, Corners_ScaledPixels corner_radii) {
  if (center_to_point.x < 0.) {
    if (center_to_point.y < 0.) {
      return corner_radii.top_left;
    } else {
      return corner_radii.bottom_left;
    }
  } else {
    if (center_to_point.y < 0.) {
      return corner_radii.top_right;
    } else {
      return corner_radii.bottom_right;
    }
  }
}

// Signed distance of the point to the quad's border - positive outside the
// border, and negative inside.
float quad_sdf(float2 point, Bounds_ScaledPixels bounds,
               Corners_ScaledPixels corner_radii) {
    float2 half_size = float2(bounds.size.width, bounds.size.height) / 2.0;
    float2 center = float2(bounds.origin.x, bounds.origin.y) + half_size;
    float2 center_to_point = point - center;
    float corner_radius = pick_corner_radius(center_to_point, corner_radii);
    float2 corner_to_point = fabs(center_to_point) - half_size;
    float2 corner_center_to_point = corner_to_point + corner_radius;
    return quad_sdf_impl(corner_center_to_point, corner_radius);
}

// Implementation of quad signed distance field
float quad_sdf_impl(float2 corner_center_to_point, float corner_radius) {
    if (corner_radius == 0.0) {
        // Fast path for unrounded corners
        return max(corner_center_to_point.x, corner_center_to_point.y);
    } else {
        // Signed distance of the point from a quad that is inset by corner_radius
        // It is negative inside this quad, and positive outside
        float signed_distance_to_inset_quad =
            // 0 inside the inset quad, and positive outside
            length(max(float2(0.0), corner_center_to_point)) +
            // 0 outside the inset quad, and negative inside
            min(0.0, max(corner_center_to_point.x, corner_center_to_point.y));

        return signed_distance_to_inset_quad - corner_radius;
    }
}

// A standard gaussian function, used for weighting samples
float gaussian(float x, float sigma) {
  return exp(-(x * x) / (2. * sigma * sigma)) / (sqrt(2. * M_PI_F) * sigma);
}

// This approximates the error function, needed for the gaussian integral
float2 erf(float2 x) {
  float2 s = sign(x);
  float2 a = abs(x);
  float2 r1 = 1. + (0.278393 + (0.230389 + (0.000972 + 0.078108 * a) * a) * a) * a;
  float2 r2 = r1 * r1;
  return s - s / (r2 * r2);
}

float blur_along_x(float x, float y, float sigma, float corner,
                   float2 half_size) {
  float delta = min(half_size.y - corner - abs(y), 0.);
  float curved =
      half_size.x - corner + sqrt(max(0., corner * corner - delta * delta));
  float2 integral =
      0.5 + 0.5 * erf((x + float2(-curved, curved)) * (sqrt(0.5) / sigma));
  return integral.y - integral.x;
}

float4 distance_from_clip_rect(float2 unit_vertex, Bounds_ScaledPixels bounds,
                               Bounds_ScaledPixels clip_bounds) {
  float2 position =
      unit_vertex * float2(bounds.size.width, bounds.size.height) +
      float2(bounds.origin.x, bounds.origin.y);
  return float4(position.x - clip_bounds.origin.x,
                clip_bounds.origin.x + clip_bounds.size.width - position.x,
                position.y - clip_bounds.origin.y,
                clip_bounds.origin.y + clip_bounds.size.height - position.y);
}

float4 distance_from_clip_rect_transformed(float2 unit_vertex, Bounds_ScaledPixels bounds,
                               Bounds_ScaledPixels clip_bounds, TransformationMatrix transformation) {
  float2 position =
      unit_vertex * float2(bounds.size.width, bounds.size.height) +
      float2(bounds.origin.x, bounds.origin.y);
  float2 transformed_position = float2(0, 0);
  transformed_position[0] = position[0] * transformation.rotation_scale[0][0] + position[1] * transformation.rotation_scale[0][1];
  transformed_position[1] = position[0] * transformation.rotation_scale[1][0] + position[1] * transformation.rotation_scale[1][1];
  transformed_position[0] += transformation.translation[0];
  transformed_position[1] += transformation.translation[1];

  return float4(transformed_position.x - clip_bounds.origin.x,
                clip_bounds.origin.x + clip_bounds.size.width - transformed_position.x,
                transformed_position.y - clip_bounds.origin.y,
                clip_bounds.origin.y + clip_bounds.size.height - transformed_position.y);
}

float4 over(float4 below, float4 above) {
  float4 result;
  float alpha = above.a + below.a * (1.0 - above.a);
  result.rgb =
      (above.rgb * above.a + below.rgb * below.a * (1.0 - above.a)) / alpha;
  result.a = alpha;
  return result;
}

GradientColor prepare_fill_color(uint tag, uint color_space, Hsla solid,
                                     Hsla color0, Hsla color1) {
  GradientColor out;
  if (tag == 0 || tag == 2) {
    out.solid = hsla_to_rgba(solid);
  } else if (tag == 1) {
    out.color0 = hsla_to_rgba(color0);
    out.color1 = hsla_to_rgba(color1);

    // Prepare color space in vertex for avoid conversion
    // in fragment shader for performance reasons
    if (color_space == 1) {
      // Oklab
      out.color0 = srgb_to_oklab(out.color0);
      out.color1 = srgb_to_oklab(out.color1);
    }
  }

  return out;
}

float2x2 rotate2d(float angle) {
    float s = sin(angle);
    float c = cos(angle);
    return float2x2(c, -s, s, c);
}

float4 fill_color(Background background,
                      float2 position,
                      Bounds_ScaledPixels bounds,
                      float4 solid_color, float4 color0, float4 color1) {
  float4 color;

  switch (background.tag) {
    case 0:
      color = solid_color;
      break;
    case 1: {
      // -90 degrees to match the CSS gradient angle.
      float gradient_angle = background.gradient_angle_or_pattern_height;
      float radians = (fmod(gradient_angle, 360.0) - 90.0) * (M_PI_F / 180.0);
      float2 direction = float2(cos(radians), sin(radians));

      // Expand the short side to be the same as the long side
      if (bounds.size.width > bounds.size.height) {
          direction.y *= bounds.size.height / bounds.size.width;
      } else {
          direction.x *=  bounds.size.width / bounds.size.height;
      }

      // Get the t value for the linear gradient with the color stop percentages.
      float2 half_size = float2(bounds.size.width, bounds.size.height) / 2.;
      float2 center = float2(bounds.origin.x, bounds.origin.y) + half_size;
      float2 center_to_point = position - center;
      float t = dot(center_to_point, direction) / length(direction);
      // Check the direction to determine whether to use x or y
      if (abs(direction.x) > abs(direction.y)) {
          t = (t + half_size.x) / bounds.size.width;
      } else {
          t = (t + half_size.y) / bounds.size.height;
      }

      // Adjust t based on the stop percentages
      t = (t - background.colors[0].percentage)
        / (background.colors[1].percentage
        - background.colors[0].percentage);
      t = clamp(t, 0.0, 1.0);

      switch (background.color_space) {
        case 0:
          color = mix(color0, color1, t);
          break;
        case 1: {
          float4 oklab_color = mix(color0, color1, t);
          color = oklab_to_srgb(oklab_color);
          break;
        }
      }
      break;
    }
    case 2: {
        float gradient_angle_or_pattern_height = background.gradient_angle_or_pattern_height;
        float pattern_width = (gradient_angle_or_pattern_height / 65535.0f) / 255.0f;
        float pattern_interval = fmod(gradient_angle_or_pattern_height, 65535.0f) / 255.0f;
        float pattern_height = pattern_width + pattern_interval;
        float stripe_angle = M_PI_F / 4.0;
        float pattern_period = pattern_height * sin(stripe_angle);
        float2x2 rotation = rotate2d(stripe_angle);
        float2 relative_position = position - float2(bounds.origin.x, bounds.origin.y);
        float2 rotated_point = rotation * relative_position;
        float pattern = fmod(rotated_point.x, pattern_period);
        float distance = min(pattern, pattern_period - pattern) - pattern_period * (pattern_width / pattern_height) /  2.0f;
        color = solid_color;
        color.a *= saturate(0.5 - distance);
        break;
    }
  }

  return color;
}

// --- Glass (Symbiote fork) ---------------------------------------------------------

Bounds_ScaledPixels inset_bounds(Bounds_ScaledPixels b, float m) {
  b.origin.x += m;
  b.origin.y += m;
  b.size.width -= 2. * m;
  b.size.height -= 2. * m;
  return b;
}

struct EffectVertexOutput {
  float4 position [[position]];
  uint id [[flat]];
  float clip_distance [[clip_distance]][4];
};

struct EffectFragmentInput {
  float4 position [[position]];
  uint id [[flat]];
};

vertex EffectVertexOutput glass_vertex(
    uint unit_vertex_id [[vertex_id]], uint glass_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(GlassInputIndex_Vertices)]],
    constant Glass *glasses [[buffer(GlassInputIndex_Glasses)]],
    constant Size_DevicePixels *viewport_size [[buffer(GlassInputIndex_ViewportSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  Glass glass = glasses[glass_id];
  float4 device_position = to_device_position(unit_vertex, glass.bounds, viewport_size);
  float4 clip = distance_from_clip_rect(unit_vertex, glass.bounds, glass.content_mask.bounds);
  return EffectVertexOutput{device_position, glass_id, {clip.x, clip.y, clip.z, clip.w}};
}

constexpr sampler backdrop_sampler(filter::linear, mip_filter::linear, address::clamp_to_edge);

// The backdrop at `p` (device pixels), frosted: a mip level of about the blur radius, plus four
// rotated taps a level-width apart to round off the mip's box shape.
float4 frosted(texture2d<float> backdrop, float2 p, float lod, float2 inv_size) {
  if (lod <= 0.0) {
    return backdrop.sample(backdrop_sampler, p * inv_size, level(0.0));
  }
  float r = exp2(lod) * 0.75;
  float4 c = backdrop.sample(backdrop_sampler, p * inv_size, level(lod)) * 0.36;
  c += backdrop.sample(backdrop_sampler, (p + float2(r, r * 0.4)) * inv_size, level(lod)) * 0.16;
  c += backdrop.sample(backdrop_sampler, (p + float2(-r * 0.4, r)) * inv_size, level(lod)) * 0.16;
  c += backdrop.sample(backdrop_sampler, (p + float2(-r, -r * 0.4)) * inv_size, level(lod)) * 0.16;
  c += backdrop.sample(backdrop_sampler, (p + float2(r * 0.4, -r)) * inv_size, level(lod)) * 0.16;
  return c;
}

// Defined with the café scene at the end of this file.
float cafe_sun(float2 uv, float t, float sun);
float cafe_beam(float2 uv, float t, float sun);
float2 cafe_uv(float2 p, float2 res);

fragment float4 glass_fragment(EffectFragmentInput input [[stage_in]],
                               constant Glass *glasses [[buffer(GlassInputIndex_Glasses)]],
                               texture2d<float> backdrop [[texture(GlassInputIndex_Backdrop)]]) {
  Glass glass = glasses[input.id];
  Bounds_ScaledPixels shape = inset_bounds(glass.bounds, glass.margin);
  float2 p = input.position.xy;
  float d = quad_sdf(p, shape, glass.corner_radii);
  float coverage = saturate(0.5 - d) * glass.opacity;
  float2 inv_size = 1.0 / float2(backdrop.get_width(), backdrop.get_height());
  if (coverage <= 0.0) {
    // Outside the pane: `glass_shadow_fragment` has drawn its shadow there.
    discard_fragment();
  }
  float lod = log2(max(glass.blur, 1.0));

  // Outward normal of the rim: the SDF's gradient.
  float2 dx = float2(1.0, 0.0), dy = float2(0.0, 1.0);
  float2 n = float2(quad_sdf(p + dx, shape, glass.corner_radii) - quad_sdf(p - dx, shape, glass.corner_radii),
                    quad_sdf(p + dy, shape, glass.corner_radii) - quad_sdf(p - dy, shape, glass.corner_radii));
  n = length(n) > 1e-4 ? normalize(n) : float2(0.0);

  // A slab with a round rim: flat inside, bending light more and more toward the edge (a
  // circular profile), so the rim magnifies what lies just inside it.
  float depth = max(-d, 0.0);
  float t = glass.bevel > 0.0 ? saturate(1.0 - depth / glass.bevel) : 0.0;
  float bend = 1.0 - sqrt(saturate(1.0 - t * t));
  float2 offset = -n * glass.refraction * bend;

  float4 color;
  if (glass.dispersion > 0.0 && bend > 0.0) {
    float k = glass.dispersion * 0.35;
    float4 r = frosted(backdrop, p + offset * (1.0 + k), lod, inv_size);
    float4 g = frosted(backdrop, p + offset, lod, inv_size);
    float4 b = frosted(backdrop, p + offset * (1.0 - k), lod, inv_size);
    color = float4(r.r, g.g, b.b, g.a);
  } else {
    color = frosted(backdrop, p + offset, lod, inv_size);
  }

  // Legibility: soft-cap how bright the backdrop can be behind the pane, before the tint.
  if (glass.cap > 0.0) {
    float lum = dot(color.rgb, float3(0.2126, 0.7152, 0.0722));
    color.rgb *= glass.cap * (1.0 - exp(-lum / glass.cap)) / max(lum, 1e-4);
  }

  float4 tint = hsla_to_rgba(glass.tint);
  color.rgb = color.rgb * (1.0 - tint.a) + tint.rgb * tint.a;
  color.a = color.a * (1.0 - tint.a) + tint.a;

  // The sun's broad warmth on the glass face after a pass (the beam itself catches the edges).
  if (glass.sun > 0.0) {
    color.rgb += float3(0.5, 0.56, 0.6) * cafe_sun(cafe_uv(p, float2(backdrop.get_width(), backdrop.get_height())), glass.time, glass.sun) * 0.09;
  }

  // Light from the top left: a crisp hairline and sheen on the lit rim, shade on the far rim.
  float facing = dot(n, normalize(float2(-0.6, -1.0)));
  float hairline = exp(-depth * depth / 1.2);
  float rim_light = glass.rim * (hairline * (0.3 + 0.7 * saturate(facing)) +
                                 pow(t, 3.0) * saturate(facing) * 0.3);
  float shade = glass.rim * t * t * saturate(-facing) * 0.2;
  color.rgb = color.rgb * (1.0 - shade) + rim_light;
  color.a = saturate(color.a + rim_light * 0.5);

  // A flat slab's hard edge: a narrow cut face lit from the top left and shaded on the far
  // side, plus a hairline; where the café sunbeam crosses it, the edge catches the light.
  if (glass.edge > 0.0) {
    float face = glass.edge * (1.0 - smoothstep(1.0, 2.5, depth));
    float lit = dot(n, normalize(float2(-0.55, -0.85)));
    color.rgb += face * max(lit, 0.0) * 0.07;
    color.rgb *= 1.0 - face * max(-lit, 0.0) * 0.2;
    color.rgb += glass.edge * hairline * 0.12 * (0.35 + 0.65 * max(lit, 0.0));
    if (glass.sun > 0.0 && (face > 0.001 || hairline > 0.001)) {
      float2 res = float2(backdrop.get_width(), backdrop.get_height());
      float beam = cafe_beam(cafe_uv(p, res), glass.time, glass.sun);
      color.rgb += float3(1.0, 0.62, 0.3) * beam * (face * 0.35 + glass.edge * hairline * 0.5);
    }
  }

  // Written without blending: mix with the unbent backdrop here (it is exactly what is under
  // this pixel), so the antialiased edge and fades stay correct over a translucent window.
  float4 under = backdrop.sample(backdrop_sampler, p * inv_size, level(0.0));
  return mix(under, color, coverage);
}

// A pane's drop shadow, drawn for a whole batch before its panes: it falls on what is around
// the pane (never on a pane: the pane pass replaces those pixels), within the margin the quad
// covers. Blended as a multiplier (dst * src): overlapping shadows compound, alpha is kept.
fragment float4 glass_shadow_fragment(EffectFragmentInput input [[stage_in]],
                                      constant Glass *glasses [[buffer(GlassInputIndex_Glasses)]]) {
  Glass glass = glasses[input.id];
  Bounds_ScaledPixels shape = inset_bounds(glass.bounds, glass.margin);
  float2 p = input.position.xy;
  if (glass.shadow <= 0.0 || saturate(0.5 - quad_sdf(p, shape, glass.corner_radii)) * glass.opacity > 0.0) {
    discard_fragment();
  }
  float sigma = glass.margin * 0.22;
  float sd = max(quad_sdf(p - float2(0.0, glass.margin * 0.2), shape, glass.corner_radii), 0.0);
  float a = glass.shadow * glass.opacity * exp(-sd * sd / (2.0 * sigma * sigma));
  if (a < 0.004) {
    discard_fragment();
  }
  return float4(1.0 - a, 1.0 - a, 1.0 - a, 1.0);
}

// --- Neon text (Symbiote fork) ------------------------------------------------------------
// Light around a glyph: a Gaussian halo of the glyph's own atlas mask, with grain, plus a hot
// core on the glyph itself. The quad is the glyph's raster bounds grown by `margin` device
// pixels, which map 1:1 to atlas texels; taps outside the glyph's own tile read as empty, so a
// neighbouring glyph in the atlas never bleeds in. Drawn additively (light never darkens).

struct GlyphGlowVertexOutput {
  float4 position [[position]];
  float2 texel;
  uint id [[flat]];
  float clip_distance [[clip_distance]][4];
};

struct GlyphGlowFragmentInput {
  float4 position [[position]];
  float2 texel;
  uint id [[flat]];
};

vertex GlyphGlowVertexOutput glyph_glow_vertex(
    uint unit_vertex_id [[vertex_id]], uint glow_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(GlyphGlowInputIndex_Vertices)]],
    constant GlyphGlow *glows [[buffer(GlyphGlowInputIndex_Glows)]],
    constant Size_DevicePixels *viewport_size [[buffer(GlyphGlowInputIndex_ViewportSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  GlyphGlow g = glows[glow_id];
  float4 device_position = to_device_position(unit_vertex, g.bounds, viewport_size);
  float4 clip = distance_from_clip_rect(unit_vertex, g.bounds, g.content_mask.bounds);
  float2 tile_origin = float2(g.tile.bounds.origin.x, g.tile.bounds.origin.y);
  float2 texel = tile_origin - g.margin + unit_vertex * float2(g.bounds.size.width, g.bounds.size.height);
  return GlyphGlowVertexOutput{device_position, texel, glow_id, {clip.x, clip.y, clip.z, clip.w}};
}

float glyph_mask(texture2d<float> atlas, float2 texel, float2 lo, float2 hi) {
  if (any(texel < lo) || any(texel >= hi)) {
    return 0.0;
  }
  return atlas.read(uint2(texel)).a;
}

float neon_hash11(float n) { return fract(sin(n * 127.1) * 43758.5453); }

float neon_hash21(float2 p) { return fract(sin(dot(p, float2(12.9898, 78.233))) * 43758.5453); }

float neon_noise11(float x) {
  float i = floor(x);
  float f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(neon_hash11(i), neon_hash11(i + 1.0), f);
}

// A neon tube's brightness at time t: fast hum, a sizzle that crawls along the sign, and now and
// then a stutter (about one 250 ms window in seven drops out in bursts). `amount` 0 = steady.
float neon_flicker(float t, float seed, float along, float amount) {
  if (amount <= 0.0) {
    return 1.0;
  }
  float hum = 0.9 + 0.1 * neon_noise11(t * 37.0 + seed * 13.0);
  float sizzle = 0.8 + 0.2 * neon_noise11(along - t * 14.0 + seed * 7.0);
  float stutter_on = step(0.86, neon_hash11(floor(t * 4.0) * 1.7 + seed));
  float stutter = mix(1.0, 0.25 + 0.75 * step(0.45, neon_hash11(floor(t * 38.0) + seed)), stutter_on);
  return mix(1.0, hum * sizzle * stutter, amount);
}

fragment float4 glyph_glow_fragment(GlyphGlowFragmentInput input [[stage_in]],
                                    constant GlyphGlow *glows [[buffer(GlyphGlowInputIndex_Glows)]],
                                    texture2d<float> atlas [[texture(GlyphGlowInputIndex_AtlasTexture)]]) {
  GlyphGlow g = glows[input.id];
  float2 lo = float2(g.tile.bounds.origin.x, g.tile.bounds.origin.y);
  float2 hi = lo + float2(g.tile.bounds.size.width, g.tile.bounds.size.height);
  float s = max(g.radius, 0.5);

  // Gaussian-weighted taps on rings out to ~2.5 sigma, each ring turned so the taps interleave.
  float sum = glyph_mask(atlas, input.texel, lo, hi);
  float weight = 1.0;
  for (int ring = 1; ring <= 4; ring++) {
    float r = s * 0.62 * float(ring);
    float w = exp(-r * r / (2.0 * s * s));
    for (int k = 0; k < 12; k++) {
      float a = (float(k) + 0.5 * float(ring)) * 0.5235988;
      sum += glyph_mask(atlas, input.texel + r * float2(cos(a), sin(a)), lo, hi) * w;
      weight += w;
    }
  }
  float halo = saturate(sum / weight * 2.2);
  // A little grain, as in gas-lit glass, fixed to the screen so it doesn't crawl when still.
  halo *= 0.82 + 0.18 * neon_hash21(floor(input.position.xy * 0.5));
  float core = glyph_mask(atlas, input.texel, lo, hi);

  float flick = neon_flicker(g.time, g.seed, input.position.x / 24.0, g.flicker);
  float4 color = hsla_to_rgba(g.color);
  float energy = g.intensity * flick * color.a;
  float3 hot = mix(color.rgb, float3(1.0), 0.5);
  float3 light = (color.rgb * halo + hot * core * 0.45) * energy;
  float alpha = saturate((halo * 0.6 + core * 0.4) * energy) * 0.5;
  if (g.tube > 0.0) {
    // A neon tube: the glyph blurred a little is the glass tube; its middle burns white-hot,
    // the rest glows in the colour, and the wide halo spills onto what's around it.
    float small = 0.0;
    for (int k = 0; k < 12; k++) {
      float a = float(k) * 0.5235988;
      small += glyph_mask(atlas, input.texel + s * 0.3 * float2(cos(a), sin(a)), lo, hi);
    }
    small = (small / 12.0 + core) * 0.5;
    float filament = smoothstep(0.62, 0.95, small);
    float body = core * 0.55 + smoothstep(0.12, 0.55, small) * 0.5;
    float3 tube = (color.rgb * body + mix(color.rgb, float3(1.0), 0.82) * filament * 1.25 + color.rgb * halo * 0.5) * energy;
    light = mix(light, tube, g.tube);
    alpha = mix(alpha, saturate((halo * 0.4 + body * 0.6) * energy) * 0.6, g.tube);
  }
  return float4(light, alpha);
}

// ── The café window ─────────────────────────────────────────────────────────────────────────
// A street at dusk behind the glass, out of focus: lights melt into bokeh discs, smoke drifts
// in front of them, and now and then late sun slants down an alley. Ported from the reference
// mockup docs/design/experiments/2026-12-13-cafe-window.html (GLSL). Conventions kept from it:
// uv = (p - res/2) / res.y with y pointing UP (Metal's position is y-down, so it is flipped).

struct AmbientUniform {
  float time;
  float sun;
  float fail;
  float pad;
  float2 res;
};

struct AmbientVertexOutput {
  float4 position [[position]];
};

// One triangle that covers the target.
vertex AmbientVertexOutput ambient_vertex(uint vid [[vertex_id]]) {
  float2 q = float2(float((vid << 1) & 2), float(vid & 2));
  return AmbientVertexOutput{float4(q * 2.0 - 1.0, 0.0, 1.0)};
}

// GLSL's smoothstep and mod, which the mockup relies on: reversed edges fade the other way, and
// mod of a negative number is positive.
float cafe_ss(float e0, float e1, float x) {
  float t = saturate((x - e0) / (e1 - e0));
  return t * t * (3.0 - 2.0 * t);
}
float3 cafe_ss3(float3 e0, float3 e1, float3 x) {
  float3 t = saturate((x - e0) / (e1 - e0));
  return t * t * (3.0 - 2.0 * t);
}
float cafe_mod(float x, float y) { return x - y * floor(x / y); }

float cafe_h21(float2 p) {
  p = fract(p * float2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}
float2 cafe_h22(float2 p) {
  float n = cafe_h21(p);
  return float2(n, cafe_h21(p + n));
}
// A lattice corner's hash, its cell index wrapped to -128..127 first: the smoke drifts with the
// clock, and after a few hours a raw index times the hash's constants keeps only a couple of
// fractional bits in f32, so the finest grain would coarsen. Each corner wraps alike, so the
// noise stays continuous across a wrap.
float cafe_hc(float2 i) { return cafe_h21(i - 256.0 * floor(i / 256.0 + 0.5)); }
float cafe_noise(float2 p) {
  float2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(cafe_hc(i), cafe_hc(i + float2(1, 0)), f.x), mix(cafe_hc(i + float2(0, 1)), cafe_hc(i + float2(1, 1)), f.x), f.y);
}
float cafe_fbm(float2 p) {
  float v = 0.0, a = 0.5;
  for (int i = 0; i < 5; i++) {
    v += a * cafe_noise(p);
    p = p * 2.03 + 17.1;
    a *= 0.5;
  }
  return v;
}

// One out-of-focus light as a fast lens renders it: nine rounded blades, a soft soap-bubble rim,
// faint onion rings and dust, a red/blue fringe, cat's eye toward the frame edges, and a bigger
// disc is dimmer (the same light spread wider). Its glare goes into `glow`, which lights smoke.
float3 cafe_disc(float2 uv, float2 p, float r, float3 hue, float k, thread float3 &glow) {
  float e = 0.0025 + r * 0.05;
  float2 d = uv - p;
  float dl = length(d);
  if (dl > r * 3.5) {
    return float3(0.0);
  }
  float a = atan2(d.y, d.x) + 0.3;
  float poly = cos(0.349066) / cos(cafe_mod(a, 0.698132) - 0.349066);
  float rr = r * mix(1.0, poly, 0.35);
  float3 edge = rr * float3(1.03, 1.0, 0.97);
  float3 m = cafe_ss3(edge, edge - e, float3(dl));
  m *= cafe_ss(r * 1.08, r * 1.08 - e, length(d + p * r * 0.45));
  float x = dl / rr;
  float body = 0.7 + 0.4 * cafe_ss(0.62, 1.0, x) * cafe_ss(1.02, 0.9, x)
             + 0.018 * sin(x * 55.0 + cafe_h21(p * 13.0) * 6.0)
             + 0.05 * (cafe_noise(d / r * 5.0 + p * 31.0) - 0.5);
  float energy = k * 0.45 * 0.0025 / (r * r + 0.0006);
  glow += hue * k * exp(-dot(d, d) / (r * r * 7.0)) * 0.8;
  return hue * m * body * energy;
}

float3 cafe_street(float2 uv, float t, float fail, thread float3 &glow) {
  float3 acc = float3(0.0);
  // Lights that stay put; each dims and returns on its own slow whim.
  for (int i = 0; i < 16; i++) {
    float fi = float(i);
    float2 r = cafe_h22(float2(fi * 3.1, 7.7));
    float2 p = float2(r.x * 2.4 - 1.2, mix(-0.45, 0.42, r.y));
    float k = cafe_h21(float2(fi, 9.2));
    float3 hue = k < 0.45 ? float3(1.0, 0.62, 0.3) : (k < 0.75 ? float3(0.62, 0.85, 0.9) : (k < 0.88 ? float3(1.0, 0.78, 0.45) : float3(0.95, 0.3, 0.36)));
    float size = mix(0.03, 0.09, cafe_h21(float2(fi, 4.4)));
    float live = 0.35 + 0.65 * cafe_ss(0.25, 0.7, cafe_noise(float2(t * mix(0.02, 0.07, cafe_h21(float2(fi, 2.6))), fi * 5.3)));
    if (i == 0) {
      // The red sign across the street: steady, or buzzing and cutting out while tests fail.
      p = float2(0.62, 0.2);
      hue = float3(0.95, 0.3, 0.36);
      size = 0.05;
      // Hash a wrapped clock: floor(t * 13) times the hash's constants loses all precision after
      // about an hour and a half of f32 seconds, and the buzz would stop.
      float tw = cafe_mod(t, 1000.0);
      float buzz = (0.3 + 0.7 * step(0.35, cafe_h21(float2(floor(tw * 13.0), 3.0)))) * mix(1.0, 0.15, step(0.86, cafe_h21(float2(floor(tw * 1.7), 5.0))));
      live = mix(0.9, buzz, fail);
    }
    acc += cafe_disc(uv, p, size, hue, live * mix(0.55, 1.0, cafe_h21(float2(fi, 6.1))), glow);
  }
  // Now and then a light moves through the street in 3D: screen position is position / depth, so
  // it creeps while far and speeds up, swells and brightens as it nears.
  for (int i = 0; i < 5; i++) {
    float fi = float(i);
    float P = mix(50.0, 140.0, cafe_h21(float2(fi, 5.1)));
    float tt = t + cafe_h21(float2(fi, 8.3)) * P;
    float cyc = floor(tt / P);
    float2 rr = cafe_h22(float2(fi * 7.0, cyc)), r2 = cafe_h22(float2(cyc + fi * 3.0, 11.0));
    float u = fract(tt / P) / mix(0.25, 0.5, rr.x);
    if (u > 1.0) {
      continue;
    }
    float s = rr.y < 0.5 ? u : 1.0 - u;
    float Z = mix(11.0, 1.15, s);
    float side = (r2.x < 0.5 ? -1.0 : 1.0) * mix(0.3, 1.2, r2.y);
    float3 w = float3(side + (cafe_h21(float2(cyc, fi + 4.0)) - 0.5) * 2.0 * (1.0 - s), mix(-0.55, 0.2, cafe_h21(float2(cyc, fi + 2.0))), Z);
    float2 p = w.xy / w.z * 0.9;
    float near = cafe_h21(float2(cyc * 1.3, fi));
    float3 hue = near < 0.4 ? float3(1.0, 0.9, 0.74) : (near < 0.75 ? float3(1.0, 0.24, 0.2) : float3(1.0, 0.68, 0.38));
    float fade = cafe_ss(0.0, 0.1, u) * cafe_ss(1.0, 0.9, u);
    acc += cafe_disc(uv, p, clamp(0.02 + 0.13 / Z, 0.02, 0.13), hue, fade * (0.5 + 0.9 / Z), glow);
  }
  return acc;
}

// Late sun down an alley: a shaft that drifts slowly sideways, broken into parallel rays, strongest
// where it enters. Shared with glass (the sunlit edge), so the two always line up.
float cafe_beam(float2 uv, float t, float sun) {
  if (sun <= 0.0) {
    return 0.0;
  }
  float2 d = normalize(float2(0.75, -0.66));
  float2 n = float2(-d.y, d.x);
  float2 q = uv - float2(sin(t * 0.045) * 0.7, 0.0);
  float across = dot(q, n), along = dot(q, d);
  float shaft = exp(-across * across / 0.09);
  float rays = 0.45 + 0.55 * cafe_ss(0.3, 0.75, cafe_noise(float2(across * 16.0 + t * 0.05, 1.7)))
                          * cafe_ss(0.2, 0.8, cafe_noise(float2(across * 5.0 - t * 0.02, 4.2)));
  float reach = cafe_ss(1.4, -0.6, along);
  return shaft * rays * reach * (0.9 + 0.1 * sin(t * 0.3)) * sun;
}

// The sun's broad glow: a soft band along the beam's slant, drifting with it.
float cafe_sun(float2 uv, float t, float sun) {
  float2 d = normalize(float2(0.75, -0.66));
  float2 n = float2(-d.y, d.x);
  float dist = dot(uv - float2(sin(t * 0.045) * 1.1, 0.0), n);
  return exp(-dist * dist / 0.05) * (0.85 + 0.15 * sin(t * 0.3)) * sun;
}

// uv for a pixel at `p` (y-down) in a target of `res` pixels.
float2 cafe_uv(float2 p, float2 res) {
  float2 uv = (p - 0.5 * res) / res.y;
  return float2(uv.x, -uv.y);
}

// The scene, before the film roll-off (sparkles are added at full resolution in the composite).
fragment float4 ambient_fragment(AmbientVertexOutput input [[stage_in]], constant AmbientUniform &u [[buffer(0)]]) {
  float2 uv = cafe_uv(input.position.xy, u.res);
  float t = u.time;
  float haze = (uv.y + 0.2) / 0.22;
  float3 col = float3(0.018, 0.022, 0.034) + float3(0.05, 0.032, 0.02) * exp(-haze * haze);
  float3 glow = float3(0.0);
  col += cafe_street(uv, t, u.fail, glow);
  // Smoke between us and the street, in one colour family: teal into deep blue.
  float2 q = uv * 1.3;
  float2 w = float2(cafe_fbm(q + float2(t * 0.04, 0.0)), cafe_fbm(q + float2(5.2, 1.3) - t * 0.03));
  float f = cafe_fbm(q + 2.0 * w + t * 0.02);
  float s = cafe_ss(0.28, 0.8, f);
  float3 smoke = mix(float3(0.05, 0.2, 0.24), float3(0.04, 0.09, 0.16), cafe_ss(0.5, 0.85, w.y));
  col = col * (1.0 - s * 0.55) + s * (smoke + glow * mix(float3(1.0), smoke * 4.0, 0.5) * 0.26);
  col += float3(0.9, 0.55, 0.25) * 0.08 * cafe_ss(0.72, 0.95, f);
  // Nearer wisps drift faster, for depth; the sun lights whatever smoke it crosses.
  float s2 = cafe_ss(0.58, 0.92, cafe_fbm(uv * 0.75 + float2(t * 0.028, t * 0.011) + 9.0)) * 0.45;
  col = col * (1.0 - s2 * 0.35) + s2 * float3(0.04, 0.12, 0.15);
  col += float3(1.0, 0.6, 0.28) * cafe_beam(uv, t, u.sun) * (0.05 + s * 1.3 + s2 * 1.1);
  return float4(col, 1.0);
}

constexpr sampler ambient_sampler(filter::linear, address::clamp_to_edge);

// Scale the scene up, add the sparkles sharp at full resolution, then the film roll-off so
// overlapping lights bloom toward white instead of clipping.
fragment float4 ambient_composite_fragment(AmbientVertexOutput input [[stage_in]], constant AmbientUniform &u [[buffer(0)]], texture2d<float> scene [[texture(0)]]) {
  float2 p = input.position.xy;
  float3 col = scene.sample(ambient_sampler, p / u.res).rgb;
  float2 uv = cafe_uv(p, u.res);
  float t = u.time;
  // Now and then a speck catches the light: a sharp point and a tiny four-point glint for about
  // half a second. Most cells stay empty, and a lit one waits 6-14 s between sparkles.
  float2 gi = floor(uv * 6.0);
  float per = mix(6.0, 14.0, cafe_h21(gi + 1.0));
  float tc = t / per + cafe_h21(gi + 2.0);
  float ph = fract(tc);
  float life = cafe_ss(0.0, 0.015, ph) * cafe_ss(0.05, 0.015, ph);
  float2 sp = (gi + 0.15 + 0.7 * cafe_h22(gi + floor(tc))) / 6.0;
  float2 dv = (uv - sp) * u.res.y;
  float spark = (exp(-dot(dv, dv) / 3.0)
               + 0.5 * exp(-dv.y * dv.y / 0.6) * exp(-abs(dv.x) / 9.0) + 0.5 * exp(-dv.x * dv.x / 0.6) * exp(-abs(dv.y) / 9.0))
               * life * step(0.62, cafe_h21(gi + 5.0));
  float B = spark > 0.0 ? cafe_beam(uv, t, u.sun) : 0.0;
  col += mix(float3(0.75, 0.88, 1.0) * 0.35, float3(1.0, 0.82, 0.55) * 1.6, saturate(B * 2.0)) * spark;
  return float4(1.0 - exp(-col * 1.15), 1.0);
}

// ── The holiday window ──────────────────────────────────────────────────────────────────────
// A snowy night seen through a cold pane: strings of coloured lights far out of focus that swing
// when a gust comes, faint snow in layers, and frost that feathers in over the glass and melts
// again. It sits behind text, so everything stays dim, muted and soft. Same uniform and helpers
// as the café. `sun` (tests pass) thaws the pane a little; `fail` makes one red light flicker.
// The scene texture's alpha carries what is ON the glass: above 0 is ice, below 0 is meltwater.

// Mostly still, now and then a gust, 0..1.
float hol_gust(float t) { return cafe_ss(0.42, 0.8, cafe_noise(float2(t * 0.11, 3.3))); }

// The classic colours, faded: bright saturated light behind a pane makes its text hard to read.
float3 hol_hue(float k) {
  return k < 0.24 ? float3(0.80, 0.24, 0.20) : (k < 0.44 ? float3(0.24, 0.56, 0.36) : (k < 0.72 ? float3(0.86, 0.58, 0.30) : (k < 0.84 ? float3(0.28, 0.42, 0.72) : float3(0.84, 0.70, 0.52))));
}

// A string of lights sagging between hooks `span` apart, each light a wide soft disc. The gust
// runs along the string as a wave. `flick` is the light that flickers on `fail` (99 = none).
float3 hol_string(float2 uv, float t, float seed, float y0, float sag, float span, float gap, float r, float gust, float flick, float fail, thread float3 &glow) {
  float3 acc = float3(0.0);
  float c = floor(uv.x / gap);
  for (int j = -1; j <= 1; j++) {
    float i = c + float(j);
    float h = cafe_h21(float2(i + 31.0, seed)), k = cafe_h21(float2(i + 57.0, seed + 2.0));
    float x = (i + 0.5) * gap, w = 2.0 * fract(x / span) - 1.0;
    float a = 0.06 * sin(t * 0.7 + h * 6.28) + gust * (0.25 + 0.40 * sin(t * mix(1.5, 2.0, h) - x * 3.0));
    float2 p = float2(x + 0.05 * sin(a), y0 - sag * (1.0 - w * w) + (k - 0.5) * gap * 0.8 - 0.05 * cos(a));
    float3 hue = hol_hue(cafe_h21(float2(i + 11.0, seed + 5.0)));
    float live = 0.5 + 0.5 * cafe_ss(0.2, 0.75, cafe_noise(float2(t * 0.10 + k * 40.0, i * 5.3 + seed)));
    if (i == flick) {
      // Clock wrapped, as the café sign: a large one has no fractional bits left to hash.
      hue = mix(hue, float3(0.80, 0.24, 0.20), fail);
      live = mix(live, 0.25 + 0.75 * step(0.4, cafe_h21(float2(floor(cafe_mod(t, 1000.0) * 7.0), 3.0))), fail);
    }
    float size = r * mix(0.65, 1.2, k), d = length(uv - p) / size;
    acc += hue * live * (cafe_ss(1.15, 0.55, d) * (0.85 + 0.15 * d * d) + 0.22 * exp(-d * d * 0.7));
    glow += hue * live * exp(-d * d * 0.5);
  }
  return acc;
}

// One depth of snow: a soft flake per cell, each column falling at its own pace. `glow` is the
// light around, so a flake warms a little as it passes a bulb.
float3 hol_snow(float2 uv, float t, float scale, float speed, float r, float bright, float wind, float seed, float3 glow) {
  float2 p = uv * scale;
  p.x += wind * scale;
  float col = floor(p.x);
  float h = cafe_hc(float2(col, seed));
  p.y += t * speed * scale * mix(0.8, 1.25, h) + h * 37.0;
  float2 id = float2(col, floor(p.y));
  float k = cafe_hc(id + float2(seed * 3.0, 7.0)), k2 = cafe_hc(id + float2(19.0, seed * 5.0));
  float2 c = float2(0.5 + (k - 0.5) * 0.45 + 0.12 * sin(t * mix(0.4, 1.0, k2) + k * 6.28), 0.5 + (k2 - 0.5) * 0.4);
  float f = length(fract(p) - c) / (r * mix(0.55, 1.0, k2));
  return (float3(0.60, 0.68, 0.82) + glow * 0.5) * exp(-f * f * 1.6) * bright * mix(0.3, 1.0, k2) * step(0.45, k);
}

// The grain of frost, 0..1: fine ice fibres, one continuous sheet. Each cell lays down a patch of
// fibres running roughly inward from the frame at its own slant; patches blend into each other,
// so the grain turns across the pane without any seam or outline.
float hol_grain(float2 uv, float2 half_size, float scale, float seed) {
  float2 p = uv * scale, g = floor(p);
  float sum = 0.0, total = 1e-4;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      float2 id = g + float2(x, y);
      float k = cafe_h21(id + seed * 17.0 + 200.0), k2 = cafe_h21(id * 1.7 + seed * 5.0 + 300.0);
      float2 c = id + 0.15 + 0.7 * float2(k, k2), d = p - c;
      float w = saturate(1.0 - dot(d, d) / 1.2);
      if (w <= 0.0) {
        continue;
      }
      w = w * w * w * w * (0.3 + k2);
      float2 m = max(half_size - abs(c / scale), 0.0);
      float2 in = -sign(c) * exp(-m * 9.0) + 0.001;
      float lean = (fract(k * 13.0 + k2) - 0.5) * 1.9 + d.x * (k - 0.5) * 0.35;
      float cs = cos(lean), sn = sin(lean);
      float2 dir = normalize(float2(cs * in.x - sn * in.y, sn * in.x + cs * in.y));
      float2 q = float2(dot(d, dir), dot(d, float2(-dir.y, dir.x)));
      float f = 0.6 * cafe_noise(float2(q.x * 2.2 + k * 70.0, q.y * 24.0 + k2 * 50.0)) + 0.4 * cafe_noise(float2(q.x * 6.0 + k2 * 70.0, q.y * 58.0 + k * 50.0));
      sum += w * f;
      total += w;
    }
  }
  return cafe_ss(0.22, 0.78, sum / total);
}

// The pane: (ice, water). Frost creeps in from the frame and draws back over minutes, unevenly;
// the fibres freeze first, so its front is ragged. A few fine beads sit where it is melting.
float2 hol_pane(float2 uv, float2 half_size, float t, float thaw) {
  float2 m = half_size - abs(uv);
  float edge = min(min(m.x, m.y), length(m) * 0.6);
  if (edge > 0.34) {
    return float2(0.0);
  }
  float slow = cafe_ss(0.2, 0.8, cafe_noise(uv * 2.6 + float2(t * 0.008, 5.0)));
  float reach = (0.005 + 0.125 * slow + 0.012 * sin(t * 0.05)) * cafe_ss(-12.0, 32.0, t) * (1.0 - 0.45 * thaw);
  float deep = (reach - edge) / 0.13;
  float coarse = hol_grain(uv, half_size, 6.0, 1.0), fine = hol_grain(uv, half_size, 15.0, 2.0);
  float n = 0.62 * coarse + 0.38 * fine;
  float ice = cafe_ss(-0.15, 1.35, deep + (n - 0.5) * 1.5) * (0.35 + 0.80 * n);
  float2 q = uv * 38.0, id = floor(q);
  float k = cafe_h21(id + 200.0), k2 = cafe_h21(id * 1.7 + 300.0);
  float2 d = (fract(q) - 0.5 - (float2(k2, fract(k * 7.0)) - 0.5) * 0.5) / mix(0.06, 0.14, k2);
  float wet = step(0.90 - 0.16 * thaw, k) * cafe_ss(-1.1, -0.6, deep) * cafe_ss(0.1, -0.3, deep);
  return float2(ice, wet * sqrt(saturate(1.0 - dot(d, d))));
}

fragment float4 holiday_fragment(AmbientVertexOutput input [[stage_in]], constant AmbientUniform &u [[buffer(0)]]) {
  float2 uv = cafe_uv(input.position.xy, u.res);
  float2 half_size = 0.5 * u.res / u.res.y;
  float t = u.time, gust = hol_gust(t);
  float haze = cafe_ss(0.4, -0.5, uv.y) * (0.7 + 0.6 * cafe_noise(uv * 1.7 + float2(t * 0.03, 0.0)));
  float3 col = mix(float3(0.014, 0.020, 0.036), float3(0.036, 0.050, 0.076), haze);
  float3 glow = float3(0.0);
  col += hol_string(uv, t, 21.0, 0.02, 0.10, 0.90, 0.115, 0.030, gust * 0.5, 99.0, 0.0, glow) * 0.15;
  col += hol_string(uv + float2(0.23, 0.0), t, 8.0, 0.44, 0.13, 1.05, 0.170, 0.055, gust * 0.8, 2.0, u.fail, glow) * 0.27;
  col += hol_string(uv + float2(0.41, 0.0), t, 13.0, -0.20, 0.13, 1.30, 0.290, 0.105, gust, 99.0, 0.0, glow) * 0.17;
  float wind = 0.30 * sin(t * 0.10) + 0.10 * sin(t * 0.27 + 1.0);
  col += hol_snow(uv, t, 26.0, 0.030, 0.090, 0.16, wind * 0.4, 1.0, glow);
  col += hol_snow(uv, t, 15.0, 0.050, 0.090, 0.18, wind * 0.6, 2.0, glow);
  col += hol_snow(uv, t, 8.0, 0.080, 0.105, 0.14, wind * 0.8, 3.0, glow);
  col += hol_snow(uv, t, 3.4, 0.130, 0.140, 0.05, wind * 1.2, 5.0, glow);
  float2 pane = hol_pane(uv, half_size, t, u.sun);
  return float4(col, pane.y > 0.0 ? -pane.y : pane.x);
}

fragment float4 holiday_composite_fragment(AmbientVertexOutput input [[stage_in]], constant AmbientUniform &u [[buffer(0)]], texture2d<float> scene [[texture(0)]]) {
  float2 p = input.position.xy, inv = 1.0 / u.res;
  // Four taps around the pixel: their average softens the frost, their differences are its slope.
  float r = scene.sample(ambient_sampler, (p + float2(2.0, 0.0)) * inv).a, l = scene.sample(ambient_sampler, (p - float2(2.0, 0.0)) * inv).a;
  float b = scene.sample(ambient_sampler, (p + float2(0.0, 2.0)) * inv).a, o = scene.sample(ambient_sampler, (p - float2(0.0, 2.0)) * inv).a;
  float a = 0.25 * (r + l + b + o);
  float2 slope = float2(r - l, b - o);
  float3 col = scene.sample(ambient_sampler, (p + slope * 0.010 * u.res.y) * inv).rgb;
  float ice = saturate(a), water = saturate(-a);
  float lit = dot(slope, float2(0.5, 0.85)); // slopes facing the top left are brighter
  if (ice > 0.0) {
    // Ice scatters: it glows with the light of a wide patch behind it, plus a cold sheen.
    float w = 0.035 * u.res.y;
    float3 around = 0.25 * (scene.sample(ambient_sampler, (p + float2(w, w * 0.4)) * inv).rgb + scene.sample(ambient_sampler, (p + float2(-w * 0.4, w)) * inv).rgb
                          + scene.sample(ambient_sampler, (p + float2(-w, -w * 0.4)) * inv).rgb + scene.sample(ambient_sampler, (p + float2(w * 0.4, -w)) * inv).rgb);
    float3 frost = around * 1.1 + float3(0.170, 0.205, 0.255) + float3(0.55, 0.65, 0.78) * lit * 0.10;
    col = mix(col, max(frost, 0.0), ice * 0.58);
  }
  if (water > 0.0) {
    col = col * 1.1 + (float3(0.060, 0.072, 0.090) + float3(0.8, 0.9, 1.0) * 0.12 * cafe_ss(0.10, 0.4, -lit)) * cafe_ss(0.0, 0.4, water);
  }
  return float4(1.0 - exp(-col * 1.15), 1.0);
}

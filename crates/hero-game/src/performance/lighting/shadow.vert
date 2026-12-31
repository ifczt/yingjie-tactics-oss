#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
uniform mat4 Model, Projection;
uniform highp vec4 Plane, Soft;
varying highp vec2 uv;
varying highp float height;
varying lowp vec4 tint;
void main() {
    float above = Plane.y - position.y + Soft.z;
    vec2 ground = vec2(position.x, Plane.y) + Plane.zw * above;
    gl_Position = Projection * Model * vec4(ground, position.z, 1.0);
    uv = texcoord;
    height = above * Soft.w;
    tint = color0 / 255.0;
}

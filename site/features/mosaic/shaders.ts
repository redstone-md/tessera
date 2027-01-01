/** A tile turns over on its horizontal axis; the front shows the picture
 *  before, the back the one after. `delay` makes the turning a wave that
 *  starts at the tile that was chosen. */
export const vertexShader = /* glsl */ `
attribute vec2 cell;

uniform vec2 board;
uniform vec2 origin;
uniform vec2 pointer;
uniform float hover;
uniform float progress;

varying vec2 vBefore;
varying vec2 vAfter;
varying vec2 vCentre;
varying float vFacing;
varying vec3 vNormal;
varying vec3 vView;

const float PI = 3.14159265;
const float WAVE = 0.62;
// A tile shows the whole of its cell, so that the joints hide no text.
const float SPREAD = 1.0 / 0.972;

void main() {
  float delay = distance(cell, origin) / length(board) * WAVE;
  float turn = clamp((progress - delay) / (1.0 - WAVE), 0.0, 1.0);
  turn = turn * turn * (3.0 - 2.0 * turn);
  float angle = PI * turn;

  vec2 away = cell - pointer;
  float bump = exp(-dot(away, away) * 0.55) * hover;

  mat3 tip = mat3(1.0, 0.0, 0.0, 0.0, cos(angle), sin(angle), 0.0, -sin(angle), cos(angle));
  mat3 lean = mat3(1.0, 0.0, bump * away.x * 0.35, 0.0, 1.0, bump * away.y * 0.35,
                   -bump * away.x * 0.35, -bump * away.y * 0.35, 1.0);

  vec3 raised = lean * tip * position;
  raised.xy += cell;
  raised.z += sin(angle) * 0.9 + bump * 0.75;

  vec2 half_ = board * 0.5;
  vBefore = (cell + position.xy * SPREAD + half_) / board;
  vAfter = (cell + vec2(position.x, -position.y) * SPREAD + half_) / board;
  vCentre = (cell + half_) / board;
  vFacing = normal.z;

  vec4 view = modelViewMatrix * vec4(raised, 1.0);
  vNormal = normalize(normalMatrix * (lean * tip * normal));
  vView = -view.xyz;
  gl_Position = projectionMatrix * view;
}
`;

export const fragmentShader = /* glsl */ `
uniform sampler2D before;
uniform sampler2D after;
uniform float progress;

varying vec2 vBefore;
varying vec2 vAfter;
varying vec2 vCentre;
varying float vFacing;
varying vec3 vNormal;
varying vec3 vView;

const vec3 LIGHT = normalize(vec3(-0.35, 0.75, 0.9));

void main() {
  vec3 side = mix(texture2D(before, vCentre).rgb, texture2D(after, vCentre).rgb, step(0.5, progress));
  vec3 face = vFacing > 0.0 ? texture2D(before, vBefore).rgb : texture2D(after, vAfter).rgb;
  vec3 color = mix(side * 0.9 + 0.04, face, smoothstep(0.35, 0.75, abs(vFacing)));

  vec3 normal = normalize(vNormal);
  float light = dot(normal, LIGHT) / dot(vec3(0.0, 0.0, 1.0), LIGHT);
  float shade = clamp(0.48 + 0.6 * light, 0.3, 1.1);
  vec3 halfway = normalize(LIGHT + normalize(vView));
  float glint = pow(max(dot(normal, halfway), 0.0), 60.0) * 0.28;

  gl_FragColor = vec4(color * shade + glint, 1.0);
}
`;

//  _____                                                                  _____
// ( ___ )                                                                ( ___ )
//  |   |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|   |
//  |   |      ***** *     **                                              |   |
//  |   |   ******  **    **** *                                           |   |
//  |   |  **   *  * **    ****                                            |   |
//  |   | *    *  *  **    * *                                             |   |
//  |   |     *  *    **   *           ***    ***  **   ****       ****    |   |
//  |   |    ** **    **   *    ***   * ***  **** * **    ***  *  * **** * |   |
//  |   |    ** **     **  *   * ***     *** *****  **     ****  **  ****  |   |
//  |   |    ** **     **  *  *   ***     ***  **   **      **  ****       |   |
//  |   |    ** **      ** * **    ***     ***      **      **    ***      |   |
//  |   |    ** **      ** * ********     * ***     **      **      ***    |   |
//  |   |    *  **       *** *******     *   ***    **      **        ***  |   |
//  |   |       *        *** **         *     ***   **      **   ****  **  |   |
//  |   |   ****          ** ****    * *       *** * ******* ** * **** *   |   |
//  |   |  *  *****           ******* *         ***   *****   **   ****    |   |
//  |   | *     **             *****                                       |   |
//  |   | *                                                                |   |
//  |   |  **                                                              |   |
//  |___|~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|___|
// (_____)                                                                (_____)
//                                 Put your AIs in the same room

/* A small WebGL viewer: drag to turn, wheel to zoom, right-drag to move. */

import { h } from "../dom.js";

const VERTEX = `#version 300 es
in vec3 position; in vec3 normal; in vec3 color; in vec2 uv;
uniform mat4 view; uniform mat4 lens;
out vec3 vWorld; out vec3 vNormal; out vec3 vColor; out vec2 vUv;
void main() {
  vWorld = position; vNormal = normal; vColor = color; vUv = uv;
  gl_Position = lens * view * vec4(position, 1.0);
}`;

const FRAGMENT = `#version 300 es
precision highp float;
in vec3 vWorld; in vec3 vNormal; in vec3 vColor; in vec2 vUv;
uniform vec4 base; uniform vec3 eye; uniform sampler2D skin;
uniform bool textured; uniform bool smoothed; uniform bool flatColor;
out vec4 result;
void main() {
  if (flatColor) { result = base; return; }
  vec3 toEye = normalize(eye - vWorld);
  vec3 n = smoothed ? normalize(vNormal) : normalize(cross(dFdx(vWorld), dFdy(vWorld)));
  if (dot(n, toEye) < 0.0) n = -n;
  vec3 surface = base.rgb * vColor;
  if (textured) surface *= pow(texture(skin, vUv).rgb, vec3(2.2));
  float key = max(dot(n, normalize(toEye + vec3(0.4, 0.7, 0.2))), 0.0);
  float sky = n.y * 0.5 + 0.5;
  vec3 lit = surface * (0.18 + 0.32 * sky + 0.62 * key);
  result = vec4(pow(lit, vec3(1.0 / 2.2)), 1.0);
}`;

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a) => { const l = Math.hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

function lookAt(eye, target) {
  const z = unit(sub(eye, target)), x = unit(cross([0, 1, 0], z)), y = cross(z, x);
  return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1];
}

function perspective(aspect, near, far) {
  const f = 1 / Math.tan(0.4);
  return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0];
}

function compile(gl) {
  const program = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error("The graphics driver could not start the 3D view.");
  return program;
}

/* Turns Z-up models upright, and returns the box around everything. */
function settle({ parts, zUp }) {
  const low = [Infinity, Infinity, Infinity], high = [-Infinity, -Infinity, -Infinity];
  for (const part of parts) {
    for (const list of zUp ? [part.positions, part.normals] : []) {
      for (let i = 0; list && i < list.length; i += 3) {
        const y = list[i + 1];
        list[i + 1] = list[i + 2];
        list[i + 2] = -y;
      }
    }
    for (let i = 0; i < part.positions.length; i += 3) {
      for (let k = 0; k < 3; k += 1) {
        const value = part.positions[i + k];
        if (value < low[k]) low[k] = value;
        if (value > high[k]) high[k] = value;
      }
    }
  }
  return { low, high };
}

/* A floor to give the model somewhere to stand. */
function floor({ low, high }, radius) {
  const lines = [];
  const step = 10 ** Math.floor(Math.log10(radius));
  const centre = [(low[0] + high[0]) / 2, (low[2] + high[2]) / 2];
  for (let i = -10; i <= 10; i += 1) {
    const a = (i * step) / 2, b = 5 * step;
    lines.push(centre[0] + a, low[1], centre[1] - b, centre[0] + a, low[1], centre[1] + b);
    lines.push(centre[0] - b, low[1], centre[1] + a, centre[0] + b, low[1], centre[1] + a);
  }
  return new Float32Array(lines);
}

function edges(order) {
  const out = new Uint32Array(order.length * 2);
  for (let i = 0; i < order.length; i += 3) {
    const [a, b, c] = [order[i], order[i + 1], order[i + 2]];
    out.set([a, b, b, c, c, a], i * 2);
  }
  return out;
}

/**
 * Returns { element, close }. Throws if the computer can't draw 3D.
 * `close` frees the graphics memory and stops drawing.
 */
export function viewer3d(model) {
  const canvas = h("canvas", { class: "model-canvas", tabindex: 0, "aria-label": "3D model. Drag to turn, scroll to zoom, arrow keys to turn." });
  const gl = canvas.getContext("webgl2", { antialias: true });
  if (!gl) throw new Error("This computer can't draw 3D in the window.");
  const program = compile(gl);
  gl.useProgram(program);
  const place = (name) => gl.getUniformLocation(program, name);
  const at = { view: place("view"), lens: place("lens"), base: place("base"), eye: place("eye"),
    textured: place("textured"), smoothed: place("smoothed"), flatColor: place("flatColor") };
  const slot = (name) => gl.getAttribLocation(program, name);

  const box = settle(model);
  const middle = [0, 1, 2].map((k) => (box.low[k] + box.high[k]) / 2);
  const radius = Math.hypot(...sub(box.high, box.low)) / 2 || 1;

  const buffer = (target, data) => {
    const made = gl.createBuffer();
    gl.bindBuffer(target, made);
    gl.bufferData(target, data, gl.STATIC_DRAW);
    return made;
  };
  const upload = (part) => {
    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    for (const [name, data, size] of [["position", part.positions, 3], ["normal", part.normals, 3], ["color", part.colors, 3], ["uv", part.uvs, 2]]) {
      if (!data || slot(name) < 0) continue;
      buffer(gl.ARRAY_BUFFER, data);
      gl.enableVertexAttribArray(slot(name));
      gl.vertexAttribPointer(slot(name), size, gl.FLOAT, false, 0, 0);
    }
    const order = part.indices ?? Uint32Array.from({ length: part.positions.length / 3 }, (_, i) => i);
    const solid = buffer(gl.ELEMENT_ARRAY_BUFFER, order);
    return { ...part, vao, order, solid, wire: null, count: order.length, texture: null };
  };
  const meshes = model.parts.map(upload);
  const grid = upload({ positions: floor(box, radius) });

  for (const mesh of meshes) {
    if (!mesh.image || !mesh.uvs) continue;
    createImageBitmap(mesh.image).then((picture) => {
      mesh.texture = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, mesh.texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, picture);
      gl.generateMipmap(gl.TEXTURE_2D);
      draw();
    }).catch(() => {});
  }

  const home = () => ({ yaw: 0.6, pitch: 0.35, distance: radius * 2.7, target: [...middle] });
  let camera = home();
  let wire = false, spin = false, frame = 0, open = true;

  function render() {
    frame = 0;
    if (!open) return;
    const ratio = devicePixelRatio || 1;
    const width = Math.round(canvas.clientWidth * ratio), height = Math.round(canvas.clientHeight * ratio);
    if (!width || !height) return;
    if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
    if (spin) camera.yaw += 0.006;
    const { yaw, pitch, distance, target } = camera;
    const eye = [
      target[0] + distance * Math.cos(pitch) * Math.sin(yaw),
      target[1] + distance * Math.sin(pitch),
      target[2] + distance * Math.cos(pitch) * Math.cos(yaw),
    ];
    gl.viewport(0, 0, width, height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.uniformMatrix4fv(at.view, false, lookAt(eye, target));
    gl.uniformMatrix4fv(at.lens, false, perspective(width / height, radius / 100, distance + radius * 40));
    gl.uniform3fv(at.eye, eye);
    const bare = () => {
      gl.vertexAttrib3f(slot("color"), 1, 1, 1);
      gl.vertexAttrib3f(slot("normal"), 0, 1, 0);
    };

    bare();
    gl.uniform1i(at.flatColor, 1);
    gl.uniform4f(at.base, 0.5, 0.52, 0.56, 0.35);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.bindVertexArray(grid.vao);
    gl.drawArrays(gl.LINES, 0, grid.positions.length / 3);
    gl.disable(gl.BLEND);

    gl.uniform1i(at.flatColor, wire ? 1 : 0);
    for (const mesh of meshes) {
      bare();
      gl.bindVertexArray(mesh.vao);
      gl.uniform4fv(at.base, wire ? [0.62, 0.66, 0.74, 1] : mesh.color);
      gl.uniform1i(at.textured, mesh.texture ? 1 : 0);
      gl.uniform1i(at.smoothed, mesh.normals ? 1 : 0);
      if (mesh.texture) gl.bindTexture(gl.TEXTURE_2D, mesh.texture);
      if (wire) {
        mesh.wire ??= buffer(gl.ELEMENT_ARRAY_BUFFER, edges(mesh.order));
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.wire);
        gl.drawElements(gl.LINES, mesh.count * 2, gl.UNSIGNED_INT, 0);
      } else {
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.solid);
        gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_INT, 0);
      }
    }
    if (spin) draw();
  }

  function draw() {
    if (open && !frame) frame = requestAnimationFrame(render);
  }

  const turn = (dx, dy) => {
    camera.yaw -= dx;
    camera.pitch = Math.max(-1.5, Math.min(1.5, camera.pitch + dy));
    draw();
  };
  const zoom = (factor) => {
    camera.distance = Math.max(radius * 0.15, Math.min(radius * 20, camera.distance * factor));
    draw();
  };
  const slide = (dx, dy) => {
    const reach = camera.distance / canvas.clientHeight;
    const right = [Math.cos(camera.yaw), 0, -Math.sin(camera.yaw)];
    camera.target[0] -= right[0] * dx * reach;
    camera.target[1] += dy * reach;
    camera.target[2] -= right[2] * dx * reach;
    draw();
  };

  let drag = null;
  canvas.addEventListener("pointerdown", (e) => {
    drag = { x: e.clientX, y: e.clientY, move: e.button !== 0 || e.shiftKey };
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!drag) return;
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    Object.assign(drag, { x: e.clientX, y: e.clientY });
    if (drag.move) slide(dx, dy);
    else turn(dx * 0.008, dy * 0.008);
  });
  canvas.addEventListener("pointerup", () => { drag = null; });
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  canvas.addEventListener("wheel", (e) => { e.preventDefault(); zoom(Math.exp(e.deltaY * 0.001)); }, { passive: false });
  canvas.addEventListener("dblclick", () => { camera = home(); draw(); });
  canvas.addEventListener("keydown", (e) => {
    const key = { ArrowLeft: () => turn(-0.15, 0), ArrowRight: () => turn(0.15, 0), ArrowUp: () => turn(0, 0.15),
      ArrowDown: () => turn(0, -0.15), "+": () => zoom(0.85), "=": () => zoom(0.85), "-": () => zoom(1.18) }[e.key];
    if (!key) return;
    e.preventDefault();
    key();
  });
  const watch = new ResizeObserver(draw);
  watch.observe(canvas);

  const toggle = (label, set) => h("button", {
    class: "chip together", type: "button", "aria-pressed": "false",
    onclick: (e) => {
      const on = e.currentTarget.getAttribute("aria-pressed") !== "true";
      e.currentTarget.setAttribute("aria-pressed", String(on));
      set(on);
      draw();
    },
  }, label);

  const total = meshes.reduce((sum, m) => sum + m.count / 3, 0);
  const element = h("div", { class: "model" }, canvas,
    h("div", { class: "model-bar" },
      h("span", { class: "hint" }, `${total.toLocaleString()} triangles${meshes.length > 1 ? `, ${meshes.length} parts` : ""}`),
      h("span", { class: "spacer" }),
      toggle("Wireframe", (on) => { wire = on; }),
      toggle("Spin", (on) => { spin = on; }),
      h("button", { class: "chip together", type: "button", onclick: () => { camera = home(); draw(); } }, "Reset view")));

  const close = () => {
    open = false;
    cancelAnimationFrame(frame);
    watch.disconnect();
    gl.getExtension("WEBGL_lose_context")?.loseContext();
  };
  return { element, close };
}

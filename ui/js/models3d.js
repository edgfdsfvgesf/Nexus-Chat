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

/* Reads STL, OBJ, PLY and glTF into the triangles the 3D preview draws.
   Every part comes out in world space: { positions, normals, colors, uvs,
   indices, color, image }, with colours linear. */

const WHITE = [0.72, 0.74, 0.78, 1];

const linear = (c) => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;

const text = (bytes) => new TextDecoder().decode(bytes);

/**
 * `load(name)` fetches a file that sits beside the model, as an ArrayBuffer.
 * Returns { parts, zUp }.
 */
export async function readModel(name, buffer, load) {
  const kind = name.split(".").pop().toLowerCase();
  const read = { stl: readStl, obj: readObj, ply: readPly, glb: readGltf, gltf: readGltf }[kind];
  if (!read) throw new Error("This 3D format can't be previewed here.");
  const parts = (await read(buffer, load)).filter((p) => p.positions.length >= 9);
  if (!parts.length) throw new Error("This file has no surfaces to show.");
  // STL comes from CAD and slicers, which stand things up along Z.
  return { parts, zUp: kind === "stl" };
}

function part(positions, rest = {}) {
  return {
    positions: new Float32Array(positions),
    normals: null, colors: null, uvs: null, indices: null, image: null,
    color: WHITE,
    ...rest,
  };
}

function readStl(buffer) {
  const view = new DataView(buffer);
  const count = buffer.byteLength >= 84 ? view.getUint32(80, true) : 0;
  if (buffer.byteLength === 84 + count * 50) {
    const positions = new Float32Array(count * 9);
    for (let t = 0, at = 84; t < count; t += 1, at += 50) {
      for (let i = 0; i < 9; i += 1) positions[t * 9 + i] = view.getFloat32(at + 12 + i * 4, true);
    }
    return [part(positions)];
  }
  const positions = [];
  for (const found of text(buffer).matchAll(/vertex\s+(\S+)\s+(\S+)\s+(\S+)/g)) {
    positions.push(Number(found[1]), Number(found[2]), Number(found[3]));
  }
  return [part(positions)];
}

async function readObj(buffer, load) {
  const v = [], vc = [], vt = [], vn = [];
  const groups = new Map();
  const materials = new Map();
  let material = "";
  const group = () => {
    if (!groups.has(material)) groups.set(material, { positions: [], normals: [], uvs: [], colors: [] });
    return groups.get(material);
  };
  const at = (list, index, size) => {
    const i = index < 0 ? list.length / size + index : index - 1;
    return list.slice(i * size, i * size + size);
  };
  for (const line of text(buffer).split(/\r?\n/)) {
    const [word, ...rest] = line.trim().split(/\s+/);
    if (word === "v") {
      v.push(+rest[0], +rest[1], +rest[2]);
      if (rest.length >= 6) vc.push(linear(+rest[3]), linear(+rest[4]), linear(+rest[5]));
    } else if (word === "vt") vt.push(+rest[0], 1 - (+rest[1] || 0));
    else if (word === "vn") vn.push(+rest[0], +rest[1], +rest[2]);
    else if (word === "usemtl") material = rest.join(" ");
    else if (word === "mtllib") await readMtl(rest.join(" "), load, materials);
    else if (word === "f" && rest.length >= 3) {
      const into = group();
      const corners = rest.map((c) => c.split("/").map(Number));
      for (let i = 1; i + 1 < corners.length; i += 1) {
        for (const [p, t, n] of [corners[0], corners[i], corners[i + 1]]) {
          into.positions.push(...at(v, p, 3));
          if (vc.length === v.length) into.colors.push(...at(vc, p, 3));
          if (t) into.uvs.push(...at(vt, t, 2));
          if (n) into.normals.push(...at(vn, n, 3));
        }
      }
    }
  }
  return [...groups].map(([named, g]) => {
    const corners = g.positions.length / 3;
    const full = (list, size) => list.length === corners * size ? new Float32Array(list) : null;
    const look = materials.get(named);
    return part(g.positions, {
      normals: full(g.normals, 3),
      uvs: full(g.uvs, 2),
      colors: full(g.colors, 3),
      color: look?.color ?? WHITE,
      image: look?.image ?? null,
    });
  });
}

/* Materials are a bonus: a model without them is still worth seeing. */
async function readMtl(name, load, into) {
  try {
    let current = null;
    for (const line of text(await load(name)).split(/\r?\n/)) {
      const [word, ...rest] = line.trim().split(/\s+/);
      if (word === "newmtl") into.set(rest.join(" "), (current = { color: [...WHITE], image: null }));
      else if (word === "Kd" && current) current.color = [...rest.slice(0, 3).map((c) => linear(+c)), 1];
      else if (word === "map_Kd" && current) {
        current.image = new Blob([await load(rest.at(-1))]);
        current.color = [1, 1, 1, 1];
      }
    }
  } catch {
    // Missing files leave the plain colour.
  }
}

const PLY_SIZES = { char: 1, uchar: 1, short: 2, ushort: 2, int: 4, uint: 4, float: 4, double: 8,
  int8: 1, uint8: 1, int16: 2, uint16: 2, int32: 4, uint32: 4, float32: 4, float64: 8 };
const PLY_GETTERS = { char: "getInt8", int8: "getInt8", uchar: "getUint8", uint8: "getUint8",
  short: "getInt16", int16: "getInt16", ushort: "getUint16", uint16: "getUint16",
  int: "getInt32", int32: "getInt32", uint: "getUint32", uint32: "getUint32",
  float: "getFloat32", float32: "getFloat32", double: "getFloat64", float64: "getFloat64" };

function readPly(buffer) {
  const head = text(buffer.slice(0, 4096));
  const end = head.indexOf("end_header");
  if (!head.startsWith("ply") || end < 0) throw new Error("This PLY file is damaged.");
  const elements = [];
  let format = "ascii";
  for (const line of head.slice(0, end).split(/\r?\n/)) {
    const words = line.trim().split(/\s+/);
    if (words[0] === "format") format = words[1];
    else if (words[0] === "element") elements.push({ name: words[1], count: +words[2], props: [] });
    else if (words[0] === "property" && elements.length) {
      elements.at(-1).props.push(words[1] === "list"
        ? { name: words[4], list: words[2], type: words[3] }
        : { name: words[2], type: words[1] });
    }
  }
  const start = head.indexOf("\n", end) + 1;
  const view = new DataView(buffer);
  const words = format === "ascii" ? text(buffer.slice(start)).split(/\s+/).filter(Boolean) : null;
  const little = format === "binary_little_endian";
  let at = words ? 0 : start;
  const next = (type) => {
    if (words) return Number(words[at++]);
    const value = view[PLY_GETTERS[type]](at, little);
    at += PLY_SIZES[type];
    return value;
  };

  const positions = [], normals = [], colors = [], indices = [];
  for (const element of elements) {
    for (let i = 0; i < element.count; i += 1) {
      const row = {};
      for (const prop of element.props) {
        if (!prop.list) row[prop.name] = next(prop.type);
        else row[prop.name] = Array.from({ length: next(prop.list) }, () => next(prop.type));
      }
      if (element.name === "vertex") {
        positions.push(row.x, row.y, row.z);
        if (row.nx !== undefined) normals.push(row.nx, row.ny, row.nz);
        if (row.red !== undefined) colors.push(linear(row.red / 255), linear(row.green / 255), linear(row.blue / 255));
      } else if (element.name === "face") {
        const face = row.vertex_indices ?? row.vertex_index ?? [];
        for (let k = 1; k + 1 < face.length; k += 1) indices.push(face[0], face[k], face[k + 1]);
      }
    }
  }
  if (!indices.length) throw new Error("This PLY file is a point cloud, which the preview can't draw.");
  return [part(positions, {
    normals: normals.length ? new Float32Array(normals) : null,
    colors: colors.length ? new Float32Array(colors) : null,
    indices: new Uint32Array(indices),
  })];
}

/* glTF, both the text form and the single binary file. */

const WIDTHS = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };
const TYPES = {
  5120: [Int8Array, "getInt8", 127], 5121: [Uint8Array, "getUint8", 255],
  5122: [Int16Array, "getInt16", 32767], 5123: [Uint16Array, "getUint16", 65535],
  5125: [Uint32Array, "getUint32", 4294967295], 5126: [Float32Array, "getFloat32", 1],
};

function unpack(buffer) {
  const view = new DataView(buffer);
  if (buffer.byteLength < 20 || view.getUint32(0, true) !== 0x46546c67) {
    return { gltf: JSON.parse(text(buffer)), bin: null };
  }
  let gltf = null, bin = null;
  for (let at = 12; at + 8 <= buffer.byteLength;) {
    const length = view.getUint32(at, true);
    const type = view.getUint32(at + 4, true);
    const chunk = buffer.slice(at + 8, at + 8 + length);
    if (type === 0x4e4f534a) gltf = JSON.parse(text(chunk));
    else if (type === 0x004e4942) bin = chunk;
    at += 8 + length;
  }
  return { gltf, bin };
}

async function resource(uri, load) {
  if (!uri.startsWith("data:")) return load(decodeURIComponent(uri));
  const data = atob(uri.slice(uri.indexOf(",") + 1));
  return Uint8Array.from(data, (c) => c.charCodeAt(0)).buffer;
}

async function readGltf(source, load) {
  const { gltf, bin } = unpack(source);
  const packed = (gltf.extensionsRequired ?? []).find((e) => /draco|meshopt/i.test(e));
  if (packed) throw new Error("This model is compressed, which the preview can't read yet.");
  const buffers = await Promise.all((gltf.buffers ?? []).map((b) => b.uri ? resource(b.uri, load) : bin));

  const slice = (index) => {
    const bufferView = gltf.bufferViews[index];
    const start = bufferView.byteOffset ?? 0;
    return buffers[bufferView.buffer].slice(start, start + bufferView.byteLength);
  };

  const accessor = (index) => {
    const a = gltf.accessors[index];
    const width = WIDTHS[a.type];
    const [Out, getter, max] = TYPES[a.componentType];
    const out = new Out(a.count * width);
    if (a.bufferView === undefined) return { data: out, width, scale: 1 };
    const view = new DataView(slice(a.bufferView));
    const stride = gltf.bufferViews[a.bufferView].byteStride ?? width * Out.BYTES_PER_ELEMENT;
    for (let i = 0; i < a.count; i += 1) {
      const row = (a.byteOffset ?? 0) + i * stride;
      for (let k = 0; k < width; k += 1) out[i * width + k] = view[getter](row + k * Out.BYTES_PER_ELEMENT, true);
    }
    return { data: out, width, scale: a.normalized ? 1 / max : 1 };
  };

  const floats = (index, size) => {
    if (index === undefined) return null;
    const { data, width, scale } = accessor(index);
    const count = data.length / width;
    const out = new Float32Array(count * size);
    for (let i = 0; i < count; i += 1) {
      for (let k = 0; k < size; k += 1) out[i * size + k] = data[i * width + k] * scale;
    }
    return out;
  };

  const images = new Map();
  const image = async (info) => {
    const texture = gltf.textures?.[info?.index];
    const index = texture?.extensions?.EXT_texture_webp?.source ?? texture?.source;
    const found = gltf.images?.[index];
    if (!found) return null;
    if (!images.has(index)) {
      const bytes = found.bufferView === undefined ? await resource(found.uri, load).catch(() => null) : slice(found.bufferView);
      images.set(index, bytes && new Blob([bytes], { type: found.mimeType ?? "" }));
    }
    return images.get(index);
  };

  const parts = [];
  const visit = async (index, parent, depth) => {
    const node = gltf.nodes[index];
    const world = multiply(parent, local(node));
    for (const primitive of gltf.meshes?.[node.mesh]?.primitives ?? []) {
      const mode = primitive.mode ?? 4;
      const attributes = primitive.attributes;
      if (mode < 4 || attributes.POSITION === undefined) continue;
      const pbr = gltf.materials?.[primitive.material]?.pbrMetallicRoughness ?? {};
      const positions = floats(attributes.POSITION, 3);
      const normals = floats(attributes.NORMAL, 3);
      place(world, positions, 1);
      if (normals) place(world, normals, 0);
      const order = primitive.indices === undefined
        ? Uint32Array.from({ length: positions.length / 3 }, (_, i) => i)
        : Uint32Array.from(accessor(primitive.indices).data);
      parts.push(part(positions, {
        normals,
        uvs: floats(attributes.TEXCOORD_0, 2),
        colors: floats(attributes.COLOR_0, 3),
        indices: mode === 4 ? order : triangles(order, mode),
        color: pbr.baseColorFactor ?? (pbr.baseColorTexture ? [1, 1, 1, 1] : WHITE),
        image: await image(pbr.baseColorTexture),
      }));
    }
    if (depth < 64) for (const child of node.children ?? []) await visit(child, world, depth + 1);
  };

  const scene = gltf.scenes?.[gltf.scene ?? 0];
  const roots = scene?.nodes ?? (gltf.nodes ?? []).map((_, i) => i);
  for (const root of roots) await visit(root, IDENTITY, 0);
  return parts;
}

/* Strips and fans as separate triangles. */
function triangles(order, mode) {
  const out = [];
  for (let i = 0; i + 2 < order.length; i += 1) {
    if (mode === 6) out.push(order[0], order[i + 1], order[i + 2]);
    else out.push(order[i], order[i + 1 + (i & 1)], order[i + 2 - (i & 1)]);
  }
  return new Uint32Array(out);
}

/* Column-major 4x4, as glTF writes them. */

const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

function local(node) {
  if (node.matrix) return node.matrix;
  const [x, y, z, w] = node.rotation ?? [0, 0, 0, 1];
  const [sx, sy, sz] = node.scale ?? [1, 1, 1];
  const [tx, ty, tz] = node.translation ?? [0, 0, 0];
  return [
    (1 - 2 * (y * y + z * z)) * sx, 2 * (x * y + z * w) * sx, 2 * (x * z - y * w) * sx, 0,
    2 * (x * y - z * w) * sy, (1 - 2 * (x * x + z * z)) * sy, 2 * (y * z + x * w) * sy, 0,
    2 * (x * z + y * w) * sz, 2 * (y * z - x * w) * sz, (1 - 2 * (x * x + y * y)) * sz, 0,
    tx, ty, tz, 1,
  ];
}

function multiply(a, b) {
  return Array.from({ length: 16 }, (_, i) => {
    const row = i % 4, column = i - row;
    return a[row] * b[column] + a[row + 4] * b[column + 1] + a[row + 8] * b[column + 2] + a[row + 12] * b[column + 3];
  });
}

/* Moves points (w = 1) or turns directions (w = 0) by a node's matrix. */
function place(m, list, w) {
  for (let i = 0; i < list.length; i += 3) {
    const x = list[i], y = list[i + 1], z = list[i + 2];
    for (let k = 0; k < 3; k += 1) list[i + k] = m[k] * x + m[k + 4] * y + m[k + 8] * z + m[k + 12] * w;
  }
}

import {
  Group,
  InstancedBufferAttribute,
  InstancedMesh,
  LinearFilter,
  LinearMipmapLinearFilter,
  Matrix4,
  PerspectiveCamera,
  Plane,
  Raycaster,
  Scene,
  ShaderMaterial,
  type Texture,
  TextureLoader,
  Vector2,
  Vector3,
  WebGLRenderer,
} from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";

import { fragmentShader, vertexShader } from "./shaders";

/** Square tiles of a picture of 1280 by 800. */
const COLUMNS = 32;
const ROWS = 20;
const TILE = 0.972;
const THICKNESS = 0.34;
const TURN_SECONDS = 2;
const REST = { x: 0.2, y: -0.34 };
const FIELD_OF_VIEW = 24;

/** A desktop made of tiles that turn over to show another one. */
export class MosaicScene {
  private readonly renderer: WebGLRenderer;
  private readonly scene = new Scene();
  private readonly camera = new PerspectiveCamera(FIELD_OF_VIEW, 1, 1, 400);
  private readonly board = new Group();
  private readonly loader = new TextureLoader();
  private readonly raycaster = new Raycaster();
  private readonly uniforms = {
    before: { value: null as Texture | null },
    after: { value: null as Texture | null },
    board: { value: new Vector2(COLUMNS, ROWS) },
    origin: { value: new Vector2() },
    pointer: { value: new Vector2() },
    hover: { value: 0 },
    progress: { value: 0 },
  };
  private readonly tilt = { x: REST.x, y: REST.y };
  private aim = { x: REST.x, y: REST.y, hover: 0 };
  private turning = false;
  private frame = 0;
  private last = 0;
  private wanted = "";
  private disposed = false;
  visible = true;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly still: boolean,
  ) {
    this.renderer = new WebGLRenderer({ canvas, alpha: true, antialias: true });
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    this.board.add(this.tiles());
    this.board.rotation.set(REST.x, REST.y, 0);
    this.scene.add(this.board);
  }

  private tiles() {
    const geometry = new RoundedBoxGeometry(TILE, TILE, THICKNESS, 3, 0.055);
    const material = new ShaderMaterial({ vertexShader, fragmentShader, uniforms: this.uniforms });
    const count = COLUMNS * ROWS;
    const cells = new Float32Array(count * 2);
    const mesh = new InstancedMesh(geometry, material, count);
    const unmoved = new Matrix4();
    for (let index = 0; index < count; index++) {
      cells[index * 2] = (index % COLUMNS) - (COLUMNS - 1) / 2;
      cells[index * 2 + 1] = Math.floor(index / COLUMNS) - (ROWS - 1) / 2;
      mesh.setMatrixAt(index, unmoved);
    }
    geometry.setAttribute("cell", new InstancedBufferAttribute(cells, 2));
    // The shader places the tiles, which the bounds of the mesh do not know.
    mesh.frustumCulled = false;
    return mesh;
  }

  /** Shows the picture at `url`, turning the tiles over from the pointer on. */
  /** Turns the tiles over to the picture at `url`; false where another was
   *  asked for before this one arrived. */
  async show(url: string) {
    this.wanted = url;
    const texture = await this.loader.loadAsync(url);
    if (this.disposed || this.wanted !== url) {
      texture.dispose();
      return false;
    }
    texture.minFilter = LinearMipmapLinearFilter;
    texture.magFilter = LinearFilter;
    texture.anisotropy = this.renderer.capabilities.getMaxAnisotropy();
    if (this.turning) this.settle();
    if (!this.uniforms.before.value || this.still) {
      this.uniforms.before.value?.dispose();
      this.uniforms.before.value = this.uniforms.after.value = texture;
    } else {
      this.uniforms.after.value = texture;
      const { pointer, origin, hover } = this.uniforms;
      if (hover.value > 0.2) origin.value.copy(pointer.value);
      else origin.value.set(-COLUMNS / 2, ROWS / 2);
      this.turning = true;
    }
    this.wake();
    return true;
  }

  private settle() {
    const { before, after, progress } = this.uniforms;
    if (before.value !== after.value) before.value?.dispose();
    before.value = after.value;
    progress.value = 0;
    this.turning = false;
  }

  /** Follows the pointer, in shares of the canvas; `null` when it left. */
  point(at: { x: number; y: number } | null) {
    if (this.still) return;
    if (!at) {
      this.aim = { ...REST, hover: 0 };
    } else {
      const seen = new Vector2(at.x * 2 - 1, 1 - at.y * 2);
      this.raycaster.setFromCamera(seen, this.camera);
      const normal = new Vector3(0, 0, 1).applyQuaternion(this.board.quaternion);
      const hit = this.raycaster.ray.intersectPlane(new Plane(normal), new Vector3());
      if (hit) {
        const local = this.board.worldToLocal(hit);
        this.uniforms.pointer.value.set(local.x, local.y);
      }
      this.aim = { x: REST.x - seen.y * 0.1, y: REST.y + seen.x * 0.16, hover: 1 };
    }
    this.wake();
  }

  resize() {
    const { clientWidth: width, clientHeight: height } = this.canvas;
    if (!width || !height) return;
    this.renderer.setSize(width, height, false);
    this.camera.aspect = width / height;
    const reach = Math.tan((FIELD_OF_VIEW * Math.PI) / 360);
    // Room around the board for the tiles that rise from it.
    this.camera.position.z = Math.max((ROWS * 1.16) / 2 / reach, (COLUMNS * 1.08) / 2 / reach / this.camera.aspect);
    this.camera.updateProjectionMatrix();
    this.wake();
  }

  /** Draws until nothing moves any more. */
  wake() {
    if (this.frame || this.disposed) return;
    this.last = performance.now();
    this.frame = requestAnimationFrame(this.draw);
  }

  private readonly draw = (now: number) => {
    this.frame = 0;
    if (this.disposed || !this.visible || !this.uniforms.before.value) return;
    const seconds = Math.min((now - this.last) / 1000, 0.05);
    this.last = now;
    const { progress, hover } = this.uniforms;
    if (this.turning) {
      progress.value += seconds / TURN_SECONDS;
      if (progress.value >= 1) this.settle();
    }
    const share = 1 - Math.exp(-seconds * 6);
    const step = { x: this.aim.x - this.tilt.x, y: this.aim.y - this.tilt.y, hover: this.aim.hover - hover.value };
    this.tilt.x += step.x * share;
    this.tilt.y += step.y * share;
    hover.value += step.hover * share;
    this.board.rotation.set(this.tilt.x, this.tilt.y, 0);
    this.renderer.render(this.scene, this.camera);
    const moving = Math.abs(step.x) + Math.abs(step.y) + Math.abs(step.hover) > 0.002;
    if (this.turning || moving) this.frame = requestAnimationFrame(this.draw);
  };

  dispose() {
    this.disposed = true;
    cancelAnimationFrame(this.frame);
    this.uniforms.before.value?.dispose();
    this.uniforms.after.value?.dispose();
    this.renderer.dispose();
  }
}

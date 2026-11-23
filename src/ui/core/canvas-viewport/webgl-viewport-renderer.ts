/**
 * ARCcC Pillar 2 - UI Core: Ultra-High-Performance WebGL 2 Viewport Renderer
 * Implements the Figma / Photopea architecture for digital painting:
 * - Fixed screen-resolution canvas (never exceeds screen pixels, e.g. 1920x1080).
 * - GPU 2D affine vertex/fragment shader camera (pan, zoom, rotation, flipX at 144 FPS).
 * - Surgical GPU texture streaming via `gl.texSubImage2D` with row stride offsets.
 * - Procedural transparency checkerboard and sparse 128x128 tile grid in fragment shader.
 * - Hardware acceleration reduces memory traffic from 64 MB to kilobytes per frame.
 */

import { Point2D, Rect } from '../../../engine';
import { ViewportTransform } from '../../infrastructure/bridge-client';

export interface WebGLViewportRenderParams {
  viewport: ViewportTransform;
  viewportCenter: Point2D;
  canvasWidth: number;
  canvasHeight: number;
  hasOpenDocument: boolean;
  showTileGrid: boolean;
  themeWorkspaceBg?: string; // hex or rgb
  dpr?: number;
}

const VS_SOURCE = `#version 300 es
in vec2 a_position;
out vec2 v_screenCoord;
uniform vec2 u_screenSize;

void main() {
  gl_Position = vec4(a_position, 0.0, 1.0);
  // a_position is in [-1, 1], map to screen pixels [0, screenSize] with top-left as (0, 0)
  v_screenCoord = vec2((a_position.x + 1.0) * 0.5 * u_screenSize.x,
                       (1.0 - a_position.y) * 0.5 * u_screenSize.y);
}
`;

const FS_SOURCE = `#version 300 es
precision highp float;

in vec2 v_screenCoord;
out vec4 fragColor;

uniform sampler2D u_docTexture;
uniform vec2 u_docSize;
uniform vec2 u_viewportCenter;
uniform vec2 u_pan;
uniform float u_zoom;
uniform float u_rotationRad;
uniform float u_flipX;
uniform vec3 u_workspaceBg;
uniform float u_hasOpenDoc;
uniform float u_showTileGrid;

void main() {
  if (u_hasOpenDoc < 0.5) {
    fragColor = vec4(u_workspaceBg, 1.0);
    return;
  }

  // Exact 2D invertible affine camera projection:
  // Maps screen coordinate into exact document coordinate (0 to docSize)
  vec2 delta = v_screenCoord - (u_viewportCenter + u_pan);
  vec2 unscaled = vec2(delta.x / (u_flipX * u_zoom), delta.y / u_zoom);

  float cosA = cos(-u_rotationRad);
  float sinA = sin(-u_rotationRad);
  vec2 rotated = vec2(unscaled.x * cosA - unscaled.y * sinA,
                      unscaled.x * sinA + unscaled.y * cosA);

  vec2 docPt = (u_docSize * 0.5) + rotated;

  // Document Boundary (Flat clean boundary, zero dark border, zero drop shadow gradient)
  if (docPt.x < 0.0 || docPt.x >= u_docSize.x || docPt.y < 0.0 || docPt.y >= u_docSize.y) {
    fragColor = vec4(u_workspaceBg, 1.0);
    return;
  }

  // Sample document texture
  vec2 uv = docPt / u_docSize;
  vec4 texColor = texture(u_docTexture, uv);

  // Procedural transparency checkerboard pattern (16px document squares)
  vec3 finalRgb = texColor.rgb;
  if (texColor.a < 0.999) {
    int cx = int(floor(docPt.x / 16.0));
    int cy = int(floor(docPt.y / 16.0));
    bool isLight = ((cx + cy) % 2) == 0;
    vec3 checkColor = isLight ? vec3(0.92, 0.92, 0.92) : vec3(0.78, 0.78, 0.78);
    finalRgb = mix(checkColor, texColor.rgb, texColor.a);
  }

  // Optional Developer Mode 128x128 Tile Grid Overlay (Manifesto §6)
  if (u_showTileGrid > 0.5) {
    vec2 tileFract = fract(docPt / 128.0) * 128.0;
    float lineThickness = max(1.0, 1.0 / u_zoom);
    if (tileFract.x < lineThickness || tileFract.y < lineThickness) {
      finalRgb = mix(finalRgb, vec3(0.23, 0.51, 0.96), 0.55);
    }
  }

  fragColor = vec4(finalRgb, 1.0);
}
`;

function createShader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    console.error('[WebGLViewportRenderer] Shader compile error:', gl.getShaderInfoLog(shader));
    gl.deleteShader(shader);
    return null;
  }
  return shader;
}

function parseHexColor(hex?: string): [number, number, number] {
  if (!hex) {
    return [0.0941, 0.1020, 0.1216]; // #181A1F default graphite dark
  }
  const clean = hex.startsWith('#') ? hex.slice(1) : hex;
  if (clean.length >= 6) {
    const r = parseInt(clean.slice(0, 2), 16) / 255;
    const g = parseInt(clean.slice(2, 4), 16) / 255;
    const b = parseInt(clean.slice(4, 6), 16) / 255;
    return [r, g, b];
  }
  return [0.0941, 0.1020, 0.1216];
}

export class WebGLViewportRenderer {
  private _gl: WebGL2RenderingContext | null = null;
  private _program: WebGLProgram | null = null;
  private _vao: WebGLVertexArrayObject | null = null;
  private _docTexture: WebGLTexture | null = null;
  private _texWidth: number = 0;
  private _texHeight: number = 0;
  private _cachedParams: WebGLViewportRenderParams | null = null;

  // Uniform locations
  private _uScreenSize: WebGLUniformLocation | null = null;
  private _uDocTexture: WebGLUniformLocation | null = null;
  private _uDocSize: WebGLUniformLocation | null = null;
  private _uViewportCenter: WebGLUniformLocation | null = null;
  private _uPan: WebGLUniformLocation | null = null;
  private _uZoom: WebGLUniformLocation | null = null;
  private _uRotationRad: WebGLUniformLocation | null = null;
  private _uFlipX: WebGLUniformLocation | null = null;
  private _uWorkspaceBg: WebGLUniformLocation | null = null;
  private _uHasOpenDoc: WebGLUniformLocation | null = null;
  private _uShowTileGrid: WebGLUniformLocation | null = null;

  constructor(canvas: HTMLCanvasElement) {
    try {
      this._gl = canvas.getContext('webgl2', {
        alpha: false,
        antialias: false,
        depth: false,
        stencil: false,
        preserveDrawingBuffer: false,
        powerPreference: 'high-performance',
      });
    } catch (_) {
      this._gl = null;
    }

    if (this._gl) {
      this._initGL();
    }
  }

  public isSupported(): boolean {
    return this._gl !== null && this._program !== null;
  }

  private _initGL(): void {
    const gl = this._gl!;
    const vs = createShader(gl, gl.VERTEX_SHADER, VS_SOURCE);
    const fs = createShader(gl, gl.FRAGMENT_SHADER, FS_SOURCE);
    if (!vs || !fs) return;

    const prog = gl.createProgram();
    if (!prog) return;
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);

    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.error('[WebGLViewportRenderer] Program link error:', gl.getProgramInfoLog(prog));
      return;
    }
    this._program = prog;

    // Cache Uniform Locations
    this._uScreenSize = gl.getUniformLocation(prog, 'u_screenSize');
    this._uDocTexture = gl.getUniformLocation(prog, 'u_docTexture');
    this._uDocSize = gl.getUniformLocation(prog, 'u_docSize');
    this._uViewportCenter = gl.getUniformLocation(prog, 'u_viewportCenter');
    this._uPan = gl.getUniformLocation(prog, 'u_pan');
    this._uZoom = gl.getUniformLocation(prog, 'u_zoom');
    this._uRotationRad = gl.getUniformLocation(prog, 'u_rotationRad');
    this._uFlipX = gl.getUniformLocation(prog, 'u_flipX');
    this._uWorkspaceBg = gl.getUniformLocation(prog, 'u_workspaceBg');
    this._uHasOpenDoc = gl.getUniformLocation(prog, 'u_hasOpenDoc');
    this._uShowTileGrid = gl.getUniformLocation(prog, 'u_showTileGrid');

    // Quad Geometry: Fullscreen triangle strip
    const positions = new Float32Array([
      -1, -1,
       1, -1,
      -1,  1,
       1,  1,
    ]);

    this._vao = gl.createVertexArray();
    gl.bindVertexArray(this._vao);

    const posBuffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, posBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, positions, gl.STATIC_DRAW);

    const posLoc = gl.getAttribLocation(prog, 'a_position');
    gl.enableVertexAttribArray(posLoc);
    gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);

    gl.bindVertexArray(null);

    // Create Document Texture
    this._docTexture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this._docTexture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  }

  public resize(width: number, height: number): void {
    if (!this._gl) return;
    this._gl.viewport(0, 0, width, height);
  }

  public uploadFullDocument(width: number, height: number, buffer: Uint8ClampedArray): void {
    if (!this._gl || !this._docTexture) return;
    const gl = this._gl;

    gl.bindTexture(gl.TEXTURE_2D, this._docTexture);
    this._texWidth = width;
    this._texHeight = height;

    gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0);
    gl.pixelStorei(gl.UNPACK_SKIP_PIXELS, 0);
    gl.pixelStorei(gl.UNPACK_SKIP_ROWS, 0);
    const view = new Uint8Array(buffer.buffer, buffer.byteOffset, buffer.byteLength);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.RGBA8,
      width,
      height,
      0,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      view
    );
  }

  /**
   * High-Performance Surgical Sub-Rectangle Upload (WebGL 2 Zero-Copy Texture Update).
   * Directly streams only dirty pixels to GPU using row stride offsets without modifying JS heap.
   */
  public uploadDirtyRegion(
    dirtyRect: Rect,
    docWidth: number,
    docHeight: number,
    buffer: Uint8ClampedArray
  ): void {
    if (!this._gl || !this._docTexture) return;
    const gl = this._gl;

    if (this._texWidth !== docWidth || this._texHeight !== docHeight) {
      this.uploadFullDocument(docWidth, docHeight, buffer);
      return;
    }

    const x = Math.max(0, Math.floor(dirtyRect.x));
    const y = Math.max(0, Math.floor(dirtyRect.y));
    const w = Math.min(docWidth - x, Math.ceil(dirtyRect.width));
    const h = Math.min(docHeight - y, Math.ceil(dirtyRect.height));

    if (w <= 0 || h <= 0) return;

    gl.bindTexture(gl.TEXTURE_2D, this._docTexture);
    gl.pixelStorei(gl.UNPACK_ROW_LENGTH, docWidth);
    gl.pixelStorei(gl.UNPACK_SKIP_PIXELS, x);
    gl.pixelStorei(gl.UNPACK_SKIP_ROWS, y);

    const view = new Uint8Array(buffer.buffer, buffer.byteOffset, buffer.byteLength);
    gl.texSubImage2D(
      gl.TEXTURE_2D,
      0,
      x,
      y,
      w,
      h,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      view
    );

    gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0);
    gl.pixelStorei(gl.UNPACK_SKIP_PIXELS, 0);
    gl.pixelStorei(gl.UNPACK_SKIP_ROWS, 0);
  }

  public render(params: WebGLViewportRenderParams): void {
    if (!this._gl || !this._program || !this._vao) return;
    const gl = this._gl;
    this._cachedParams = params;

    gl.useProgram(this._program);
    gl.bindVertexArray(this._vao);

    const canvas = gl.canvas as HTMLCanvasElement;
    gl.uniform2f(this._uScreenSize, canvas.width, canvas.height);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this._docTexture);

    // Switch between Linear and Nearest texture filtering based on zoom factor
    const filter = params.viewport.zoom >= 4.0 ? gl.NEAREST : gl.LINEAR;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);

    const dpr = params.dpr ?? 1.0;
    gl.uniform1i(this._uDocTexture, 0);
    gl.uniform2f(this._uDocSize, params.canvasWidth, params.canvasHeight);
    gl.uniform2f(this._uViewportCenter, params.viewportCenter.x, params.viewportCenter.y);
    gl.uniform2f(this._uPan, params.viewport.panX * dpr, params.viewport.panY * dpr);
    gl.uniform1f(this._uZoom, params.viewport.zoom * dpr);
    gl.uniform1f(this._uRotationRad, (params.viewport.rotationDeg * Math.PI) / 180);
    gl.uniform1f(this._uFlipX, params.viewport.flipX ? -1.0 : 1.0);

    const [bgR, bgG, bgB] = parseHexColor(params.themeWorkspaceBg);
    gl.uniform3f(this._uWorkspaceBg, bgR, bgG, bgB);
    gl.uniform1f(this._uHasOpenDoc, params.hasOpenDocument ? 1.0 : 0.0);
    gl.uniform1f(this._uShowTileGrid, params.showTileGrid ? 1.0 : 0.0);

    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

    gl.bindVertexArray(null);
  }

  public redraw(): void {
    if (this._cachedParams) {
      this.render(this._cachedParams);
    }
  }

  public destroy(): void {
    if (!this._gl) return;
    const gl = this._gl;
    if (this._docTexture) gl.deleteTexture(this._docTexture);
    if (this._program) gl.deleteProgram(this._program);
    if (this._vao) gl.deleteVertexArray(this._vao);
    this._gl = null;
    this._program = null;
    this._vao = null;
  }
}

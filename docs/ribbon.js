/* Ribbon Glow 2 — Originkit, adapted to vanilla JS for the Crosshair Linux site.
   Original component: React + WebGL2. Visuals and shaders are unchanged. */

const MAX_DPR = 2

const LAYERS = 84
const TWIST = 1.25
const DRAG = 0.18

const VERT_SRC = `#version 300 es
const vec2 P[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
void main() { gl_Position = vec4(P[gl_VertexID], 0.0, 1.0); }
`

const FIELD_SRC = `#version 300 es
precision highp float;
uniform vec2 uRes;
uniform float uTime;
uniform vec3 uC1;
uniform vec3 uC2;
uniform float uSize;
uniform float uAngle;
uniform vec2 uMouse;
uniform float uOn;
uniform float uReach;
uniform vec2 uVel;
out vec4 o;

const float TAU = 6.28318530718;
const float LAYERS = ${LAYERS.toFixed(1)};
const float TWIST = ${TWIST.toFixed(3)};
const float DRAG = ${DRAG.toFixed(3)};
const float GAIN = 0.62;
const vec2 CENTRE = vec2(-0.62, 0.24);
const float TILT = 0.6;
const float ZOOM = 1.05;
const float THETA = 2.13;
const float SHEAR = 0.963;
const float SHRINK = 0.953;
const vec2 WARP_FREQ = vec2(0.42, 2.4);
const vec2 WARP_AMP = vec2(0.13, 0.027);
const vec2 ASPECT = vec2(2.1, 0.17);
const float OFFSET = 0.36;
const float GLOW = 0.0021;
const float SOFT = 0.0019;
const float FALLOFF = 0.37;
const float PHASE = 12.0;
const float CYCLE = 0.16;
const float HUE_TRAVEL = 2.0;

mat2 rot(float a) { float c = cos(a), s = sin(a); return mat2(c, s, -s, c); }

void main() {
  vec2 R = uRes;
  vec2 pos = (gl_FragCoord.xy - 0.5 * R) / R.y;

  vec2 d = pos - uMouse;
  float w = uOn * exp(-dot(d, d) / (uReach * uReach));
  if (w > 1e-4) pos = uMouse + rot(w * TWIST) * d * (1.0 - 0.3 * min(w, 1.0)) - uVel * min(w, 1.0) * DRAG;

  pos = rot(uAngle) * pos / uSize;
  float t = uTime * 0.49 + PHASE;
  float breath = (-sin(uTime * 0.735) + sin(uTime * 0.49 + 1.0)) * 0.25 + 0.5;
  vec2 u = rot(TILT) * ((pos - CENTRE) * (ZOOM - breath * 0.085));
  mat2 fold = mat2(cos(THETA), sin(THETA), -SHEAR, cos(THETA));

  vec3 col = vec3(0.0);
  for (float i = 1.0; i <= LAYERS; i += 1.0) {
    u.x -= sin(u.y * WARP_FREQ.x + t + i * 0.007) * WARP_AMP.x;
    u.y -= sin(u.x * WARP_FREQ.y - t + i * 0.02) * WARP_AMP.y;
    u = fold * u * SHRINK;
    vec2 q = (u - vec2(OFFSET + breath * 0.1, 0.0)) * ASPECT;
    float g = GLOW / (dot(q, q) + SOFT) * (0.25 + breath * 0.4);
    float r = length(u);
    float k = sin(i * CYCLE + t * 1.2 + r * HUE_TRAVEL) * 0.5 + 0.5;
    col += g * mix(uC1, uC2, k) * (0.62 + 0.5 * k) * exp2(-r * FALLOFF);
  }
  vec3 x = max(col * GAIN, 0.0);
  col = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
  col = pow(clamp(col, 0.0, 1.0), vec3(0.85, 0.92, 0.98));
  col *= 1.0 - smoothstep(0.5, 1.6, length(pos)) * 0.07;
  o = vec4(col, 1.0);
}
`

const FINISH_SRC = `#version 300 es
precision highp float;
uniform sampler2D uField;
uniform vec2 uRes;
uniform float uTime;
uniform vec3 uBg;
uniform float uPaper;
out vec4 o;

float ign(vec2 p, float f) { p += 5.588238 * mod(f, 64.0); return fract(52.9829189 * fract(0.06711056 * p.x + 0.00583715 * p.y)); }

void main() {
  vec2 frag = gl_FragCoord.xy;
  vec3 L = max(texture(uField, frag / uRes).rgb, 0.0);
  vec3 dark = uBg + L * (1.0 - uBg);
  float strength = clamp(max(L.r, max(L.g, L.b)), 0.0, 1.0);
  vec3 paper = uBg * (1.0 - strength) + L * 0.96;
  vec3 col = mix(dark, paper, uPaper);
  col += (ign(frag, floor(uTime * 24.0)) - 0.5) / 255.0;
  o = vec4(clamp(col, 0.0, 1.0), 1.0);
}
`


const colorCache = new Map()

function parseColor(input) {
  if (!input) return null
  const key = String(input)
  if (colorCache.has(key)) return colorCache.get(key)
  let s = key.trim()
  const v = s.match(/^var\(\s*--[^,]+,\s*(.+)\)$/)
  if (v) s = v[1].trim()
  let out = null
  if (s.charAt(0) === "#") {
    let h = s.slice(1)
    if (h.length === 3 || h.length === 4) h = h[0] + h[0] + h[1] + h[1] + h[2] + h[2]
    if (h.length >= 6) {
      const r = parseInt(h.slice(0, 2), 16)
      const g = parseInt(h.slice(2, 4), 16)
      const b = parseInt(h.slice(4, 6), 16)
      if (Number.isFinite(r) && Number.isFinite(g) && Number.isFinite(b)) out = [r / 255, g / 255, b / 255]
    }
  } else {
    const m = s.match(/^(rgba?|hsla?)\(([^)]*)\)/i)
    if (m) {
      const parts = m[2].split(/[\s,/]+/).filter(Boolean)
      const f = (i) => parseFloat(parts[i])
      if (parts.length >= 3 && [0, 1, 2].every((i) => Number.isFinite(f(i)))) {
        if (m[1].toLowerCase().startsWith("rgb")) {
          const ch = (i) => (parts[i].endsWith("%") ? f(i) / 100 : f(i) / 255)
          out = [ch(0), ch(1), ch(2)]
        } else {
          const hh = (((f(0) % 360) + 360) % 360) / 360
          const ss = f(1) / 100
          const ll = f(2) / 100
          const q = ll < 0.5 ? ll * (1 + ss) : ll + ss - ll * ss
          const p = 2 * ll - q
          const hue = (t) => {
            t = t < 0 ? t + 1 : t > 1 ? t - 1 : t
            if (t < 1 / 6) return p + (q - p) * 6 * t
            if (t < 1 / 2) return q
            if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6
            return p
          }
          out = [hue(hh + 1 / 3), hue(hh), hue(hh - 1 / 3)]
        }
        out = out.map((c) => Math.min(1, Math.max(0, c)))
      }
    }
  }
  colorCache.set(key, out)
  return out
}

function color(input, fallback) {
  return parseColor(input) || parseColor(fallback)
}

function num(v, fb) {
  return typeof v === "number" && isFinite(v) ? v : fb
}

function clampN(v, lo, hi) {
  return v < lo ? lo : v > hi ? hi : v
}

function link(gl, frag, label) {
  const shader = (type, src) => {
    const sh = gl.createShader(type)
    if (!sh) return null
    gl.shaderSource(sh, src)
    gl.compileShader(sh)
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      console.error("RibbonGlow " + label + " shader:", gl.getShaderInfoLog(sh))
      gl.deleteShader(sh)
      return null
    }
    return sh
  }
  const vs = shader(gl.VERTEX_SHADER, VERT_SRC)
  const fs = shader(gl.FRAGMENT_SHADER, frag)
  if (!vs || !fs) return null
  const prog = gl.createProgram()
  if (!prog) return null
  gl.attachShader(prog, vs)
  gl.attachShader(prog, fs)
  gl.linkProgram(prog)
  gl.deleteShader(vs)
  gl.deleteShader(fs)
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    console.error("RibbonGlow " + label + " link:", gl.getProgramInfoLog(prog))
    gl.deleteProgram(prog)
    return null
  }
  return prog
}

function locations(gl, prog, names) {
  const out = {}
  for (const n of names) out[n] = gl.getUniformLocation(prog, n)
  return out
}

function fieldTarget(gl) {
  const fbo = gl.createFramebuffer()
  let tex = null
  let w = 0
  let h = 0
  let half = !!gl.getExtension("EXT_color_buffer_float")
  return {
    fbo,
    texture: () => tex,
    width: () => w,
    height: () => h,
    resize(nw, nh) {
      if (nw === w && nh === h && tex) return
      for (let attempt = 0; attempt < 2; attempt++) {
        if (tex) gl.deleteTexture(tex)
        tex = gl.createTexture()
        gl.bindTexture(gl.TEXTURE_2D, tex)
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
        gl.texImage2D(gl.TEXTURE_2D, 0, half ? gl.RGBA16F : gl.RGBA8, nw, nh, 0, gl.RGBA, half ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE, null)
        gl.bindFramebuffer(gl.FRAMEBUFFER, fbo)
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0)
        const ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE
        gl.bindFramebuffer(gl.FRAMEBUFFER, null)
        if (ok || !half) break
        half = false
      }
      w = nw
      h = nh
    },
    dispose() {
      if (tex) gl.deleteTexture(tex)
      gl.deleteFramebuffer(fbo)
    },
  }
}

function trackPointer(root) {
  const p = { tx: 0, ty: 0, inside: false, seen: false }
  const read = (e) => {
    const r = root.getBoundingClientRect()
    const sx = root.offsetWidth / (r.width || 1)
    const sy = root.offsetHeight / (r.height || 1)
    p.tx = (e.clientX - r.left) * sx
    p.ty = (e.clientY - r.top) * sy
    p.inside = e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom
    p.seen = true
  }
  const out = (e) => {
    if (!e.relatedTarget) p.inside = false
  }
  window.addEventListener("pointermove", read, { passive: true })
  window.addEventListener("pointerdown", read, { passive: true })
  document.addEventListener("pointerout", out)
  return {
    p,
    dispose() {
      window.removeEventListener("pointermove", read)
      window.removeEventListener("pointerdown", read)
      document.removeEventListener("pointerout", out)
    },
  }
}

const DEFAULTS = {
  background: "#0B0A10",
  color1: "#FF8A3D",
  color2: "#FF3D7F",
}

class RibbonGlow {
  constructor(root, options) {
    const opts = { ...DEFAULTS, speed: 50, size: 100, angle: -180, hover: 100, reach: 240, ...options }
    this.root = root
    this.state = {
      background: opts.background,
      color1: opts.color1,
      color2: opts.color2,
      speed: clampN(num(opts.speed, 50), 0, 100) / 50,
      size: clampN(num(opts.size, 100), 50, 200) / 100,
      angle: (clampN(num(opts.angle, 0), -180, 180) * Math.PI) / 180,
      hover: clampN(num(opts.hover, 100), 0, 200) / 100,
      reach: clampN(num(opts.reach, 240), 10, 800),
    }

    this.canvas = document.createElement("canvas")
    this.canvas.className = "ribbon-canvas"
    this.canvas.setAttribute("aria-hidden", "true")

    const gl = this.canvas.getContext("webgl2", { antialias: false, alpha: false, depth: false, stencil: false })
    if (!gl) {
      root.classList.add("ribbon-off")
      console.info("RibbonGlow: WebGL2 unavailable, using the static fallback")
      return
    }
    this.gl = gl

    root.appendChild(this.canvas)
    this.pointer = trackPointer(root)

    const field = link(gl, FIELD_SRC, "field")
    const finish = link(gl, FINISH_SRC, "finish")
    if (!field || !finish) {
      root.classList.add("ribbon-off")
      this.pointer.dispose()
      this.canvas.remove()
      return
    }
    this.field = field
    this.finish = finish
    this.uf = locations(gl, field, ["uRes", "uTime", "uC1", "uC2", "uSize", "uAngle", "uMouse", "uOn", "uReach", "uVel"])
    this.un = locations(gl, finish, ["uField", "uRes", "uTime", "uBg", "uPaper"])
    this.vao = gl.createVertexArray()
    gl.bindVertexArray(this.vao)
    this.target = fieldTarget(gl)

    this.mx = 0
    this.my = 0
    this.vx = 0
    this.vy = 0
    this.on = 0
    this.clock = 0
    this.last = -1
    this.reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches
    this.raf = 0
    this.render = this.render.bind(this)
    this.raf = requestAnimationFrame(this.render)
  }

  render(now) {
    this.raf = requestAnimationFrame(this.render)
    const gl = this.gl
    const canvas = this.canvas
    if (!gl) return

    const dt = this.last < 0 ? 0 : clampN((now - this.last) / 1000, 0, 0.05)
    this.last = now
    const v = this.state
    this.clock = (this.clock + dt * v.speed) % 3600

    const dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR)
    const cw = canvas.clientWidth || 1200
    const ch = canvas.clientHeight || 800
    const bw = Math.max(1, Math.round(cw * dpr))
    const bh = Math.max(1, Math.round(ch * dpr))
    if (canvas.width !== bw || canvas.height !== bh) {
      canvas.width = bw
      canvas.height = bh
    }
    this.target.resize(Math.max(1, Math.round(bw / 2)), Math.max(1, Math.round(bh / 2)))

    const ptr = this.pointer.p
    const present = ptr.inside && !this.reduced ? 1 : 0
    if (present && this.on < 0.02) {
      this.mx = ptr.tx
      this.my = ptr.ty
    }
    this.on += (present - this.on) * (1 - Math.exp(-dt * 5))
    const k = 1 - Math.exp(-dt * 16)
    const nx = this.mx + (ptr.tx - this.mx) * k
    const ny = this.my + (ptr.ty - this.my) * k
    if (dt > 0) {
      const kv = 1 - Math.exp(-dt * 8)
      this.vx += ((nx - this.mx) / dt - this.vx) * kv
      this.vy += ((ny - this.my) / dt - this.vy) * kv
    }
    this.mx = nx
    this.my = ny
    const vLen = Math.hypot(this.vx, this.vy) / ch
    const vCap = vLen > 3 ? 3 / vLen : 1

    const c1 = color(v.color1, DEFAULTS.color1)
    const c2 = color(v.color2, DEFAULTS.color2)
    const bg = color(v.background, DEFAULTS.background)
    const bgLum = 0.2126 * bg[0] + 0.7152 * bg[1] + 0.0722 * bg[2]

    gl.bindFramebuffer(gl.FRAMEBUFFER, this.target.fbo)
    gl.viewport(0, 0, this.target.width(), this.target.height())
    gl.useProgram(this.field)
    gl.uniform2f(this.uf.uRes, this.target.width(), this.target.height())
    gl.uniform1f(this.uf.uTime, this.clock)
    gl.uniform3f(this.uf.uC1, c1[0], c1[1], c1[2])
    gl.uniform3f(this.uf.uC2, c2[0], c2[1], c2[2])
    gl.uniform1f(this.uf.uSize, v.size)
    gl.uniform1f(this.uf.uAngle, v.angle)
    gl.uniform2f(this.uf.uMouse, (this.mx - cw / 2) / ch, (ch / 2 - this.my) / ch)
    gl.uniform1f(this.uf.uOn, this.on * v.hover)
    gl.uniform1f(this.uf.uReach, v.reach / ch)
    gl.uniform2f(this.uf.uVel, (this.vx / ch) * vCap, (-this.vy / ch) * vCap)
    gl.drawArrays(gl.TRIANGLES, 0, 3)

    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.viewport(0, 0, bw, bh)
    gl.useProgram(this.finish)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, this.target.texture())
    gl.uniform1i(this.un.uField, 0)
    gl.uniform2f(this.un.uRes, bw, bh)
    gl.uniform1f(this.un.uTime, this.clock)
    gl.uniform3f(this.un.uBg, bg[0], bg[1], bg[2])
    gl.uniform1f(this.un.uPaper, clampN((bgLum - 0.35) / 0.3, 0, 1))
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }

  dispose() {
    cancelAnimationFrame(this.raf)
    this.pointer.dispose()
    if (!this.gl) return
    this.target.dispose()
    this.gl.deleteVertexArray(this.vao)
    this.gl.deleteProgram(this.field)
    this.gl.deleteProgram(this.finish)
  }
}

window.RibbonGlow = RibbonGlow

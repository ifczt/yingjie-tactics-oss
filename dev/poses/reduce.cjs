// 高分辨率整帧缩到地图尺寸时，单次双线性采样会跳过细线。
// 先按原图透明度预乘，分两次沿各轴做 Lanczos-2 低通采样，最后一次性还原透明度。
const { createCanvas } = require('@napi-rs/canvas')

function taps(src, dst) {
  const step = src / dst
  const sinc = x => Math.abs(x) < 1e-8 ? 1 : Math.sin(x * Math.PI) / (x * Math.PI)
  return Array.from({ length: dst }, (_, i) => {
    const center = (i + 0.5) * step - 0.5
    const weights = []
    let total = 0
    for (let j = Math.max(0, Math.ceil(center - 2 * step)); j <= Math.min(src - 1, center + 2 * step); j++) {
      const r = (j - center) / step
      const w = sinc(r) * sinc(r / 2)
      weights.push([j, w])
      total += w
    }
    return weights.map(([j,w]) => [j, w / total])
  })
}

function reduce(dst, image, x, y, w, h, dx, dy, dw, dh, clip) {
  const crop = createCanvas(w, h).getContext('2d')
  if (clip) {
    // 相邻的剑尖和披风可能落在相交的裁框内，沿两格之间的透明空隙裁切。
    crop.beginPath()
    for (const [u,v] of clip) crop.lineTo(u-x, v-y)
    crop.closePath()
    crop.clip()
  }
  crop.drawImage(image, x, y, w, h, 0, 0, w, h)
  const raw = crop.getImageData(0,0,w,h).data
  const across = taps(w, dw), down = taps(h, dh)
  const tmp = new Float32Array(dw*h*4)
  for (let v = 0; v < h; v++) for (let u = 0; u < dw; u++) {
    const t = (v*dw+u)*4
    for (const [j, weight] of across[u]) {
      const p = (v*w+j)*4
      const a = weight * raw[p+3]
      for (let c = 0; c < 3; c++) tmp[t+c] += a*raw[p+c]
      tmp[t+3] += a
    }
  }
  const frame = dst.createImageData(dw,dh)
  for (let v = 0; v < dh; v++) for (let u = 0; u < dw; u++) {
    const t = (v*dw+u)*4
    let r=0, g=0, b=0, a=0
    for (const [j, weight] of down[v]) {
      const p = (j*dw+u)*4
      r += tmp[p]*weight
      g += tmp[p+1]*weight
      b += tmp[p+2]*weight
      a += tmp[p+3]*weight
    }
    if (a < 9) continue
    frame.data[t] = r/a
    frame.data[t+1] = g/a
    frame.data[t+2] = b/a
    frame.data[t+3] = a
  }
  dst.putImageData(frame, dx, dy)
}
module.exports = reduce

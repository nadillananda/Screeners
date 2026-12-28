// Just enough MessagePack for the load test: encode the subscribe message,
// decode server messages. No dependencies.

export function encode(value) {
  const out = []
  const put = (...b) => out.push(...b)
  const u16 = (n) => put((n >> 8) & 255, n & 255)
  const u32 = (n) => put((n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255)
  const walk = (v) => {
    if (v === null || v === undefined) put(0xc0)
    else if (v === true) put(0xc3)
    else if (v === false) put(0xc2)
    else if (typeof v === 'number') {
      if (Number.isInteger(v) && v >= 0 && v < 128) put(v)
      else if (Number.isInteger(v) && v >= 0 && v < 2 ** 32) {
        put(0xce)
        u32(v)
      } else {
        const b = new DataView(new ArrayBuffer(8))
        b.setFloat64(0, v)
        put(0xcb, ...new Uint8Array(b.buffer))
      }
    } else if (typeof v === 'string') {
      const s = new TextEncoder().encode(v)
      if (s.length < 32) put(0xa0 | s.length)
      else {
        put(0xd9, s.length)
      }
      put(...s)
    } else if (Array.isArray(v)) {
      if (v.length < 16) put(0x90 | v.length)
      else {
        put(0xdc)
        u16(v.length)
      }
      for (const x of v) walk(x)
    } else {
      const keys = Object.keys(v)
      if (keys.length < 16) put(0x80 | keys.length)
      else {
        put(0xde)
        u16(keys.length)
      }
      for (const k of keys) {
        walk(k)
        walk(v[k])
      }
    }
  }
  walk(value)
  return new Uint8Array(out)
}

export function decode(buf) {
  const view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength)
  let i = 0
  const str = (n) => {
    const s = new TextDecoder().decode(buf.subarray(i, i + n))
    i += n
    return s
  }
  const arr = (n) => Array.from({ length: n }, () => read())
  const map = (n) => {
    const o = {}
    for (let k = 0; k < n; k++) o[read()] = read()
    return o
  }
  const read = () => {
    const b = buf[i++]
    if (b < 0x80) return b
    if (b >= 0xe0) return b - 256
    if ((b & 0xf0) === 0x80) return map(b & 15)
    if ((b & 0xf0) === 0x90) return arr(b & 15)
    if ((b & 0xe0) === 0xa0) return str(b & 31)
    const n = (size, get) => {
      const v = get(i)
      i += size
      return v
    }
    switch (b) {
      case 0xc0: return null
      case 0xc2: return false
      case 0xc3: return true
      case 0xcc: return n(1, (p) => view.getUint8(p))
      case 0xcd: return n(2, (p) => view.getUint16(p))
      case 0xce: return n(4, (p) => view.getUint32(p))
      case 0xcf: return Number(n(8, (p) => view.getBigUint64(p)))
      case 0xd0: return n(1, (p) => view.getInt8(p))
      case 0xd1: return n(2, (p) => view.getInt16(p))
      case 0xd2: return n(4, (p) => view.getInt32(p))
      case 0xd3: return Number(n(8, (p) => view.getBigInt64(p)))
      case 0xca: return n(4, (p) => view.getFloat32(p))
      case 0xcb: return n(8, (p) => view.getFloat64(p))
      case 0xd9: return str(n(1, (p) => view.getUint8(p)))
      case 0xda: return str(n(2, (p) => view.getUint16(p)))
      case 0xdb: return str(n(4, (p) => view.getUint32(p)))
      case 0xdc: return arr(n(2, (p) => view.getUint16(p)))
      case 0xdd: return arr(n(4, (p) => view.getUint32(p)))
      case 0xde: return map(n(2, (p) => view.getUint16(p)))
      case 0xdf: return map(n(4, (p) => view.getUint32(p)))
      case 0xc4: { const len = n(1, (p) => view.getUint8(p)); i += len; return null }
      default: throw new Error(`msgpack byte ${b.toString(16)} not supported`)
    }
  }
  return read()
}

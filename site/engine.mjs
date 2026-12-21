// Minimal WASI preview1 host. Each run gets fresh memory and only stdin/stdout.
export function evaluate(module, source) {
  const input = new TextEncoder().encode(source);
  // A leading U+FEFF is part of the source and occupies one selection unit.
  const decoder = new TextDecoder("utf-8", {ignoreBOM:true});
  let cursor = 0, output = "";
  const view = () => new DataView(instance.exports.memory.buffer);
  const put = (ptr, value) => view().setUint32(ptr, value, true);
  function transfer(fd, ptr, count, written) {
    const memory = view();
    let total = 0;
    for (let i = 0; i < count; i++, ptr += 8) {
      const offset = memory.getUint32(ptr, true);
      const size = memory.getUint32(ptr + 4, true);
      const bytes = new Uint8Array(memory.buffer, offset, size);
      if (fd === 0) {
        const data = input.subarray(cursor, cursor + size);
        bytes.set(data);
        cursor += data.length;
        total += data.length;
      } else {
        output += decoder.decode(bytes, {stream: true});
        total += size;
      }
    }
    put(written, total);
    return 0;
  }
  const instance = new WebAssembly.Instance(module, {wasi_snapshot_preview1: {
    random_get(ptr, size) {
      const bytes = new Uint8Array(view().buffer, ptr, size);
      for (let i = 0; i < size; i += 65536) {
        crypto.getRandomValues(bytes.subarray(i, i + 65536));
      }
      return 0;
    },
    environ_get: () => 0,
    environ_sizes_get(count, size) { put(count, 0); put(size, 0); return 0; },
    clock_time_get(id, precision, ptr) {
      view().setBigUint64(ptr, BigInt(Date.now()) * 1000000n, true);
      return 0;
    },
    fd_read: (fd, ...args) => fd === 0 ? transfer(fd, ...args) : 8,
    fd_write: (fd, ...args) => fd === 1 ? transfer(fd, ...args) : 8,
    proc_exit(code) { throw new Error("Exit " + code); },
  }});
  instance.exports._start();
  output += decoder.decode();
  const events = [];
  let offset = 0;
  while (output.startsWith("stdout ", offset) || output.startsWith("stderr ", offset)) {
    const start = output.indexOf("\n", offset) + 1;
    const [channel, size] = output.slice(offset, start - 1).split(" ");
    const end = start + Number(size);
    if (!start || !Number.isSafeInteger(end) || end <= start || end > output.length) {
      throw new Error("Invalid output frame");
    }
    events.push([channel, output.slice(start, end)]);
    offset = end;
  }
  const extra = events.length ? {events} : {};
  const response = output.slice(offset);
  if (response === "NoResult\n") return {noResult:true, ...extra};
  const [header, value] = response.split("\n");
  if (header.startsWith("Error ")) {
    const [, error, a, b] = header.split(" ");
    // Rust spans count bytes. DOM text selections count UTF-16 code units.
    const index = n => decoder.decode(input.subarray(0, Number(n))).length;
    return {error, start: index(a), end: index(b), ...extra};
  }
  if (!header || value === undefined) throw new Error("Invalid evaluator response");
  return {type: header, value, ...extra};
}

// 对照 GU 1.4.0 的原生命中初始化与实际 NRO 的地面超解第三段。
const assert = require('assert/strict');
const fs = require('fs');
const path = require('path');
const { Arm, floatBits, loadPlugin } = require('./arm');
const { nsoHeader, decompressSegment } = require('./nso');

const dump = process.argv[2];
if (!dump) throw Error('用法：node tests/verify-hitdata.js "MHGU dump 目录"');
const nso = fs.readFileSync(path.join(dump, 'exefs/main'));
const header = nsoHeader(nso);
const text = decompressSegment(nso, header.textFileOff, header.textFileSize, header.textSize);
const ro = decompressSegment(nso, header.roFileOff, header.roFileSize, header.roSize);
const mode6 = ro.readUInt32LE(0x01628934 - header.roMemOff);
assert.equal(mode6, 0x87);
const gameRange = (base, start, end) => ({
  base: base + start,
  data: text.subarray(start - header.textMemOff, end - header.textMemOff),
});

const root = path.resolve(__dirname, '../Moveset-to-4G');
const plugin = loadPlugin(root, 'moveset_to_4g');
const third = plugin.symbol('GROUND_SAED_THIRD').value;
const bridge = plugin.symbol('ground_hit_bridge').value;
const gate = plugin.symbol('GROUND_HIT_RETURN').value;
const gameBase = plugin.symbol('GAME_BASE').value;
const elf = fs.readFileSync(path.join(root, 'target/armv7a-none-eabi/release/libmoveset_to_4g.so'));
assert.doesNotMatch(elf.toString('latin1'), /hook_hitdata_load/);
const captured = fs.readFileSync(path.join(__dirname, 'data/saed-hdp50.bin'));
assert.equal(third % 8, 0);
assert.deepEqual(plugin.nro.subarray(third, third + 0x38), captured);

const actor = 0x21000000;
const hit = actor + 0x3020;
const gear = 0x21100000;
const fixture = 0x24000000;
const shared = 0x24100000;
const stack = 0x22001000;
const stop = 0x23100000;
const shape = 0x25000000;
const motion = 0x1405;
const sites = { ground: 0x011DADD4, resume: 0x011DADEC, native: 0x002B72D4 };

function traceNativeCalls(cpu, game, recordPointer, geometry, flags) {
  const trace = [];
  const watch = (rva, label, regs, stackArgs = [], result = 0) => {
    cpu.externalCalls.set(game + rva, state => {
      assert.equal(state.r[13] % 8, 0);
      assert.deepEqual([...state.r.slice(0, regs.length)], regs, label);
      assert.deepEqual(stackArgs.map((_, i) => state.read(state.r[13] + 4 * i)), stackArgs, label);
      trace.push(label);
      state.r[0] = result;
    });
  };
  watch(0x0053A058, 'current motion', [actor], [], motion);
  watch(0x001696C4, 'bind motion', [hit, motion, 0, 0], [0]);
  watch(0x002B76CC, 'native hit corrections', [actor, hit, recordPointer, flags]);
  cpu.externalCalls.set(game + 0x00168960, state => {
    assert.equal(state.r[13] % 8, 0);
    assert.deepEqual([...state.r.slice(0, 4)], [hit, 0, actor, recordPointer]);
    assert.deepEqual([0, 4, 8, 12].map(i => state.read(state.r[13] + i)), [geometry, 2, 15, 1]);
    const record = Buffer.from(Array.from({length: 0x38}, (_, i) => state.read(recordPointer + i, true)));
    assert.deepEqual(record, captured);
    // Read_HDPfile 常规字段写入；这里只隔离需要引擎资源的原生函数。
    state.words.set(hit + 0x38, record.readUInt16LE(4));
    state.words.set(hit + 0x5C, floatBits(record.readInt16LE(0)));
    state.words.set(hit + 0x60, floatBits(record.readInt16LE(2)));
    state.bytes.set(hit + 0x6E, 0);
    state.words.set(hit + 0x70, actor);
    trace.push('read HDP record');
  });
  return trace;
}

let cases = 0;
for (const [game, base] of [[0x60000000, 0x70000000], [0x00200000, 0x03200000]]) {
  for (const count of [80, 81, 86]) for (const attackFlag of [0, 8]) for (const geometry of [0, shape]) {
    const table = Buffer.alloc(0x10 + count * 0x38, 0x5A);
    table.writeUInt32LE(count, 8);
    const bytes = [[actor + 0x2749, attackFlag], [gear + 0x4D4, 14], [actor + 0x10F8, 0]];
    const words = [
      [actor + 0x13C4, gear], [actor + 0x3198, shared], [actor + 0x319C, geometry],
      [actor + 0x31B4, 0xFADECAFE], [actor + 0x4F4, floatBits(0)],
      [hit + 0x30, 0], [hit + 0x38, 0], [hit + 0x5C, 0], [hit + 0x60, 0], [hit + 0x70, 0],
    ];
    const suppliedFlags = mode6 | (attackFlag ? 0x10 : 0);
    const regs = Array(16).fill(0);
    regs[4] = actor;
    regs[13] = stack;
    const oldRegs = [...regs];
    oldRegs[0] = oldRegs[1] = oldRegs[2] = actor;
    oldRegs[14] = stop;
    const common = [{base: shared, data: table}, gameRange(game, 0x002A8A7C, 0x002A8A88)];
    const native = new Arm(oldRegs, [...common, {base: fixture, data: captured},
      gameRange(game, sites.native, 0x002B751C)], [...words,
      [stack, hit], [stack + 4, 1], [stack + 8, 0x50], [stack + 12, suppliedFlags]], bytes);
    native.externalCalls.set(game + 0x002A8A88, state => {
      assert.deepEqual([...state.r.slice(0, 2)], [actor, 0x50]);
      state.r[0] = fixture;
    });

    const actual = new Arm(regs, [...common, {base, data: plugin.nro}], [...words,
      [base + gameBase, game], [base + gate, game + sites.ground + 8],
      [game + sites.ground, 0xE51FF004], [game + sites.ground + 4, base + bridge]], bytes);
    const nativeTrace = traceNativeCalls(native, game, fixture, geometry, suppliedFlags);
    const actualTrace = traceNativeCalls(actual, game, base + third, geometry, suppliedFlags);
    native.run(game + sites.native, stop, 150);
    actual.run(game + sites.ground, game + sites.resume, 150);
    assert.deepEqual(actualTrace, nativeTrace);
    assert.deepEqual(actualTrace, geometry
      ? ['read HDP record', 'current motion', 'bind motion', 'native hit corrections'] : []);
    for (const address of [hit + 0x30, hit + 0x38, hit + 0x5C, hit + 0x60, hit + 0x70, actor + 0x31B4]) {
      assert.equal(actual.read(address), native.read(address), 'hit field 0x' + (address - actor).toString(16));
    }
    assert.equal(actual.read(hit + 0x38), geometry ? 100 : 0);
    assert.equal(actual.r[4], actor);
    assert.equal(actual.r[13], stack);
    assert.equal(actual.r[14], game + sites.resume - 4);
    assert.ok(![...actual.words.keys(), ...actual.bytes.keys()]
      .some(address => address >= shared && address < shared + table.length), 'shared HDP received a write');
    cases++;
  }
}
console.log('PASS: ' + cases + ' private third-hit comparisons against GU ARM, including native flags and calls, no geometry, two load bases and unchanged shared HDP with 80/81/86 rows');

// 解释执行本项目桥接函数使用的 ARM/VFP 指令，读取实际 NRO 的代码与 ELF 符号。
// 不模拟游戏、内核缓存效果或 FPSCR 浮点异常位。
const fs = require('fs');
const path = require('path');
const assert = require('assert/strict');

function loadPlugin(root, name) {
  const nro = fs.readFileSync(path.join(root, '../dist/cb_' + name + '.nro'));
  const elf = fs.readFileSync(path.join(root, 'target/armv7a-none-eabi/release/lib' + name + '.so'));
  assert.equal(nro.toString('ascii', 0x10, 0x14), 'NRO0');
  assert.equal(elf.readUInt16LE(18), 40);
  const offset = elf.readUInt32LE(32), size = elf.readUInt16LE(46), count = elf.readUInt16LE(48);
  const sections = Array.from({ length: count }, (_, i) => {
    const p = offset + i * size;
    return { type: elf.readUInt32LE(p + 4), file: elf.readUInt32LE(p + 16), size: elf.readUInt32LE(p + 20), link: elf.readUInt32LE(p + 24), entry: elf.readUInt32LE(p + 36) };
  });
  const tab = sections.find(s => s.type === 2), strings = sections[tab.link], symbols = [];
  for (let p = tab.file; p < tab.file + tab.size; p += tab.entry) {
    const start = strings.file + elf.readUInt32LE(p);
    symbols.push({ name: elf.toString('utf8', start, elf.indexOf(0, start)), value: elf.readUInt32LE(p + 4), size: elf.readUInt32LE(p + 8) });
  }
  return { nro, symbol(part) {
    const matches = symbols.filter(s => s.name.includes(part));
    assert.equal(matches.length, 1, part);
    return matches[0];
  } };
}
function code(words) {
  const b = Buffer.alloc(words.length * 4);
  words.forEach((w, i) => b.writeUInt32LE(w, i * 4));
  return b;
}
const scratch = Buffer.alloc(4);
function floatBits(n) { scratch.writeFloatLE(n); return scratch.readUInt32LE(); }
function bitsFloat(n) { scratch.writeUInt32LE(n >>> 0); return scratch.readFloatLE(); }
function rotate(value, shift) { return shift ? ((value >>> shift) | (value << (32 - shift))) >>> 0 : value >>> 0; }

class Arm {
  constructor(regs, ranges, words = [], bytes = []) {
    this.r = Uint32Array.from(regs);
    this.s = Uint32Array.from({ length: 32 }, (_, i) => floatBits(i + 0.125));
    this.ranges = ranges;
    this.words = new Map(words);
    this.bytes = new Map(bytes);
    this.flags = { n: false, z: false, c: false, v: true };
    this.floatFlags = { n: false, z: false, c: false, v: false };
    this.svcs = [];
    this.svcResult = 0;
    this.externalCalls = new Map();
    this.exclusiveAddress = null;
  }
  read(addr, byte = false) {
    addr >>>= 0;
    if (byte && this.bytes.has(addr)) return this.bytes.get(addr);
    if (this.words.has(addr)) return byte ? this.words.get(addr) & 255 : this.words.get(addr);
    const range = this.ranges.find(x => addr >= x.base && addr + (byte ? 1 : 4) <= x.base + x.data.length);
    if (!range) throw Error('未映射地址 0x' + addr.toString(16));
    return byte ? range.data.readUInt8(addr - range.base) : range.data.readUInt32LE(addr - range.base);
  }
  run(start, end, maxSteps = 100) {
    this.r[15] = start;
    for (let steps = 0; this.r[15] !== end; steps++) {
      assert.ok(steps < maxSteps, '未返回预定地址');
      const pc = this.r[15], ins = this.read(pc), cond = ins >>> 28;
      this.r[15] = (pc + 4) >>> 0;
      if (ins === 0xF57FF04F || ins === 0xF57FF06F || ins === 0xE320F000) continue;
      if (ins === 0xF57FF01F) { this.exclusiveAddress = null; continue; }
      if ((ins & 0xFFB00F50) >>> 0 === 0xFE300A00) {
        const sd = ((ins >>> 12) & 15) * 2 + ((ins >>> 22) & 1);
        const sn = ((ins >>> 16) & 15) * 2 + ((ins >>> 7) & 1);
        const sm = (ins & 15) * 2 + ((ins >>> 5) & 1);
        this.s[sd] = this.flags.n === this.flags.v && !this.flags.z ? this.s[sn] : this.s[sm];
        continue;
      }
      if (cond === 15) throw Error('不支持的无条件指令 0x' + ins.toString(16));
      const { n, z, c, v } = this.flags;
      const passed = [z, !z, c, !c, n, !n, v, !v, c && !z, !c || z,
        n === v, n !== v, !z && n === v, z || n !== v, true, false];
      if (!passed[cond]) continue;
      const reg = i => i === 15 ? (pc + 8) >>> 0 : this.r[i];
      // ARM Operand2 与寄存器寻址共用移位器；逻辑指令取移位后的进位。
      const shifted = () => {
        const value = reg(ins & 15), kind = (ins >>> 5) & 3;
        const byRegister = !!(ins & 16);
        let amount = byRegister ? reg((ins >>> 8) & 15) & 255 : (ins >>> 7) & 31;
        if (amount === 0 && byRegister) return { value, carry: this.flags.c };
        if (kind === 0) return { value: amount < 32 ? (value << amount) >>> 0 : 0,
          carry: amount === 0 ? this.flags.c : amount <= 32 && !!((value >>> (32 - amount)) & 1) };
        if (kind === 1) {
          if (amount === 0) amount = 32;
          return { value: amount < 32 ? value >>> amount : 0, carry: amount <= 32 && !!((value >>> (amount - 1)) & 1) };
        }
        if (kind === 2) {
          if (amount === 0) amount = 32;
          return { value: (value >> Math.min(amount, 31)) >>> 0, carry: !!((value >>> (Math.min(amount, 32) - 1)) & 1) };
        }
        if (amount === 0) return { value: ((+this.flags.c << 31) | (value >>> 1)) >>> 0, carry: !!(value & 1) };
        const rotated = rotate(value, amount % 32);
        return { value: rotated, carry: !!(rotated >>> 31) };
      };
      const sd = ((ins >>> 12) & 15) * 2 + ((ins >>> 22) & 1);
      const sn = ((ins >>> 16) & 15) * 2 + ((ins >>> 7) & 1);
      const sm = (ins & 15) * 2 + ((ins >>> 5) & 1);
      if ((ins & 0x0FFF0FF0) === 0x016F0F10) {
        this.r[(ins >>> 12) & 15] = Math.clz32(reg(ins & 15));
      } else if ((ins & 0x0FF00FFF) === 0x01900F9F) {
        // 单线程32位LDREX/STREX，用于生产STATE的计数和归属缓存原子访问。
        this.exclusiveAddress = reg((ins >>> 16) & 15);
        this.r[(ins >>> 12) & 15] = this.read(this.exclusiveAddress);
      } else if ((ins & 0x0FF00FF0) === 0x01800F90) {
        const address = reg((ins >>> 16) & 15), success = this.exclusiveAddress === address;
        if (success) this.words.set(address, reg(ins & 15));
        this.r[(ins >>> 12) & 15] = success ? 0 : 1;
        this.exclusiveAddress = null;
      } else if ((ins & 0x0FFF0FFF) === 0x010F0000) {
        // MRS APSR/CPSR：本解释器跟踪 NZCV，其它状态位不参与这些桥接。
        this.r[(ins >>> 12) & 15] = ((+this.flags.n << 31) | (+this.flags.z << 30) | (+this.flags.c << 29) | (+this.flags.v << 28)) >>> 0;
      } else if ((ins & 0x0FFFFFF0) === 0x0128F000) {
        const value = reg(ins & 15);
        this.flags = { n: !!(value & 0x80000000), z: !!(value & 0x40000000), c: !!(value & 0x20000000), v: !!(value & 0x10000000) };
      } else if ((ins & 0x0FFFFFF0) === 0x012FFF10 || (ins & 0x0FFFFFF0) === 0x012FFF30) {
        const target = reg(ins & 15), link = (ins & 0x20) !== 0;
        if (link) this.r[14] = pc + 4;
        if (link && this.externalCalls.has(target)) this.externalCalls.get(target)(this);
        else this.r[15] = target;
      } else if ((ins & 0x0FE00F7F) === 0x0E000A10) {
        const rt = (ins >>> 12) & 15;
        if (ins & (1 << 20)) this.r[rt] = this.s[sn];
        else this.s[sn] = reg(rt);
      } else if ((ins & 0x0FFF0E00) === 0x0D2D0A00 || (ins & 0x0FFF0E00) === 0x0CBD0A00) {
        const count = ins & 255;
        if ((ins & 0x0FFF0E00) === 0x0D2D0A00) {
          this.r[13] -= count * 4;
          for (let i = 0; i < count; i++) this.words.set((this.r[13] + i * 4) >>> 0, this.s[sd + i]);
        } else {
          for (let i = 0; i < count; i++) this.s[sd + i] = this.read(this.r[13] + i * 4);
          this.r[13] += count * 4;
        }
      } else if ((ins & 0x0F300F00) === 0x0D100A00 || (ins & 0x0F300F00) === 0x0D000A00) {
        const addr = (reg((ins >>> 16) & 15) + (ins & (1 << 23) ? 1 : -1) * (ins & 255) * 4) >>> 0;
        if (ins & (1 << 20)) this.s[sd] = this.read(addr);
        else this.words.set(addr, this.s[sd]);
      } else if ((ins & 0x0E000F00) === 0x0C000A00) {
        assert.ok(ins & (1 << 23), '只支持递增 VFP 多寄存器传送');
        const rn = (ins >>> 16) & 15, count = ins & 255, start = reg(rn);
        for (let i = 0; i < count; i++) {
          const addr = (start + i * 4) >>> 0;
          if (ins & (1 << 20)) this.s[sd + i] = this.read(addr);
          else this.words.set(addr, this.s[sd + i]);
        }
        if (ins & (1 << 21)) this.r[rn] = start + count * 4;
      } else if ((ins & 0x0FFFFFFF) === 0x0EF1FA10) {
        this.flags = { ...this.floatFlags };
      } else if ((ins & 0x0FBF0F50) === 0x0EB40A40 || (ins & 0x0FBF0F50) === 0x0EB50A40) {
        const a = bitsFloat(this.s[sd]), b = ins & (1 << 16) ? 0 : bitsFloat(this.s[sm]);
        this.floatFlags = Number.isNaN(a) || Number.isNaN(b)
          ? { n: false, z: false, c: true, v: true }
          : { n: a < b, z: a === b, c: a >= b, v: false };
      } else if ((ins & 0x0FB00FF0) === 0x0EB00A00) {
        const imm = (((ins >>> 16) & 15) << 4) | (ins & 15), b = (imm >>> 6) & 1;
        this.s[sd] = (((imm >>> 7) << 31) | ((1 - b) << 30) | (b ? 0x3E000000 : 0) | ((imm & 63) << 19)) >>> 0;
      } else if ((ins & 0x0FBF0FD0) === 0x0EB00A40) {
        this.s[sd] = this.s[sm];
      } else if ((ins & 0x0FBF0FD0) === 0x0EB10A40) {
        this.s[sd] = this.s[sm] ^ 0x80000000;
      } else if ((ins & 0x0FBF0FD0) === 0x0EB10AC0) {
        this.s[sd] = floatBits(Math.sqrt(bitsFloat(this.s[sm])));
      } else if ((ins & 0x0FB00F50) === 0x0E800A00) {
        this.s[sd] = floatBits(bitsFloat(this.s[sn]) / bitsFloat(this.s[sm]));
      } else if ((ins & 0x0FB00F50) === 0x0E300A40) {
        this.s[sd] = floatBits(bitsFloat(this.s[sn]) - bitsFloat(this.s[sm]));
      } else if ((ins & 0x0FB00F50) === 0x0E200A00 || (ins & 0x0FB00F50) === 0x0E300A00) {
        const a = bitsFloat(this.s[sn]), b = bitsFloat(this.s[sm]);
        this.s[sd] = floatBits((ins & 0x0FB00F50) === 0x0E200A00 ? a * b : a + b);
      } else if ((ins & 0x0FB00F50) === 0x0E000A00 || (ins & 0x0FB00F50) === 0x0E000A40) {
        // VMLA / VMLS 为两个 f32 运算阶段，保留乘法的独立取整。
        const product = Math.fround(bitsFloat(this.s[sn]) * bitsFloat(this.s[sm]));
        this.s[sd] = floatBits(bitsFloat(this.s[sd]) + ((ins & 0x40) ? -product : product));
      } else if ((ins & 0xFFFF0000) >>> 0 === 0xE92D0000) {
        const list = Array.from({ length: 16 }, (_, i) => i).filter(i => ins & (1 << i));
        this.r[13] -= list.length * 4;
        list.forEach((i, n) => this.words.set((this.r[13] + n * 4) >>> 0, reg(i)));
      } else if ((ins & 0xFFFF0000) >>> 0 === 0xE8BD0000) {
        const list = Array.from({ length: 16 }, (_, i) => i).filter(i => ins & (1 << i)), sp = this.r[13];
        list.forEach((i, n) => { this.r[i] = this.read(sp + n * 4); });
        this.r[13] = sp + list.length * 4;
      } else if (((ins >>> 25) & 7) === 4) {
        assert.ok(ins & (1 << 23), '只支持递增 ARM 多寄存器传送');
        const rn = (ins >>> 16) & 15, start = reg(rn), pre = ins & (1 << 24) ? 4 : 0;
        const list = Array.from({ length: 16 }, (_, i) => i).filter(i => ins & (1 << i));
        list.forEach((i, n) => {
          const addr = (start + pre + n * 4) >>> 0;
          if (ins & (1 << 20)) this.r[i] = this.read(addr);
          else this.words.set(addr, reg(i));
        });
        if (ins & (1 << 21)) this.r[rn] = start + list.length * 4;
      } else if ((ins & 0x0FF00000) === 0x03000000 || (ins & 0x0FF00000) === 0x03400000) {
        const rd = (ins >>> 12) & 15, imm = (ins & 0xFFF) | ((ins >>> 4) & 0xF000);
        this.r[rd] = ins & 0x00400000 ? ((this.r[rd] & 0xFFFF) | (imm << 16)) >>> 0 : imm;
      } else if (((ins >>> 25) & 7) === 5) {
        const target = (pc + 8 + ((ins << 8) >> 6)) >>> 0, link = !!(ins & (1 << 24));
        if (link) this.r[14] = pc + 4;
        if (link && this.externalCalls.has(target)) this.externalCalls.get(target)(this);
        else this.r[15] = target;
      } else if (((ins >>> 24) & 15) === 15) {
        this.svcs.push({ number: ins & 0xFFFFFF, regs: Array.from(this.r.slice(0, 5)) });
        this.r[0] = this.svcResult;
      } else if ((ins & 0x0E000090) === 0x00000090 && (ins & 0x60)) {
        const rn = (ins >>> 16) & 15, rd = (ins >>> 12) & 15;
        const offset = ins & (1 << 22) ? ((ins >>> 4) & 0xF0) | (ins & 15) : reg(ins & 15);
        const adjusted = (reg(rn) + (ins & (1 << 23) ? offset : -offset)) >>> 0;
        const pre = !!(ins & (1 << 24)), addr = pre ? adjusted : reg(rn);
        const kind = (ins >>> 5) & 3;
        if (ins & (1 << 20)) {
          const value = this.read(addr, true) | (kind === 2 ? 0 : this.read(addr + 1, true) << 8);
          this.r[rd] = kind === 1 ? value : kind === 2 ? (value << 24) >> 24 : (value << 16) >> 16;
        } else if (kind === 2) {
          this.r[rd] = this.read(addr); this.r[rd + 1] = this.read(addr + 4);
        } else if (kind === 3) {
          this.words.set(addr, reg(rd)); this.words.set(addr + 4, reg(rd + 1));
        } else {
          assert.equal(kind, 1, '只支持 STRH');
          this.bytes.set(addr, reg(rd) & 255); this.bytes.set(addr + 1, (reg(rd) >>> 8) & 255);
        }
        if (!pre || ins & (1 << 21)) this.r[rn] = adjusted;
      } else if ((ins & 0x0FE00070) === 0x07E00050) {
        const rd = (ins >>> 12) & 15, low = (ins >>> 7) & 31, width = ((ins >>> 16) & 31) + 1;
        this.r[rd] = (reg(ins & 15) >>> low) & (0xFFFFFFFF >>> (32 - width));
      } else if ((ins & 0x0FE00070) === 0x07C00010) {
        const rd = (ins >>> 12) & 15, low = (ins >>> 7) & 31, high = (ins >>> 16) & 31;
        const mask = (0xFFFFFFFF >>> (31 - high + low)) << low;
        const value = (ins & 15) === 15 ? 0 : reg(ins & 15) << low;
        this.r[rd] = (this.r[rd] & ~mask) | (value & mask);
      } else if ((ins & 0x0FFF03F0) === 0x06FF0070) {
        const rd = (ins >>> 12) & 15, amount = ((ins >>> 10) & 3) * 8;
        this.r[rd] = rotate(reg(ins & 15), amount) & 0xFFFF;
      } else if (((ins >>> 26) & 3) === 1) {
        const rn = (ins >>> 16) & 15, rd = (ins >>> 12) & 15;
        const offset = ins & (1 << 25) ? shifted().value : ins & 0xFFF;
        const adjusted = (reg(rn) + (ins & (1 << 23) ? offset : -offset)) >>> 0;
        const pre = !!(ins & (1 << 24)), addr = pre ? adjusted : reg(rn);
        if (ins & (1 << 20)) this.r[rd] = this.read(addr, !!(ins & (1 << 22)));
        else if (ins & (1 << 22)) this.bytes.set(addr, reg(rd) & 255);
        else this.words.set(addr, reg(rd));
        if (!pre || ins & (1 << 21)) this.r[rn] = adjusted;
      } else if (((ins >>> 26) & 3) === 0) {
        const op = (ins >>> 21) & 15, rn = (ins >>> 16) & 15, rd = (ins >>> 12) & 15;
        const shift = ((ins >>> 8) & 15) * 2;
        const operand = ins & (1 << 25) ? { value: rotate(ins & 255, shift),
          carry: shift ? !!(rotate(ins & 255, shift) >>> 31) : this.flags.c } : shifted();
        const value = operand.value, a = reg(rn);
        if (op === 10 || op === 2 || op === 3) {
          const left = op === 3 ? value : a, right = op === 3 ? a : value;
          const result = (left - right) >>> 0;
          if (op === 10 || (ins & (1 << 20))) this.flags = { n: !!(result >>> 31), z: result === 0, c: left >= right, v: !!(((left ^ right) & (left ^ result)) >>> 31) };
          if (op !== 10) this.r[rd] = result;
        } else if (op === 0 || op === 8) {
          const result = (a & value) >>> 0;
          if (op === 0) this.r[rd] = result;
          if (op === 8 || ins & (1 << 20)) this.flags = {
            n: !!(result >>> 31), z: result === 0, c: operand.carry, v: this.flags.v,
          };
        } else if (op === 1 || op === 9) {
          const result = (a ^ value) >>> 0;
          if (op === 1) this.r[rd] = result;
          if (op === 9 || ins & (1 << 20)) this.flags = {
            n: !!(result >>> 31), z: result === 0, c: operand.carry, v: this.flags.v,
          };
        } else if (op === 4 || op === 11) {
          const sum = a + value, result = sum >>> 0;
          if (op === 11 || ins & (1 << 20)) this.flags = {
            n: !!(result >>> 31), z: result === 0, c: sum > 0xFFFFFFFF,
            v: !!((~(a ^ value) & (a ^ result)) >>> 31),
          };
          if (op === 4) this.r[rd] = result;
        } else if (op === 14) {
          const result = (a & ~value) >>> 0;
          this.r[rd] = result;
          if (ins & (1 << 20)) this.flags = {
            n: !!(result >>> 31), z: result === 0, c: operand.carry, v: this.flags.v,
          };
        } else if (op === 12) this.r[rd] = a | value;
        else if (op === 13) {
          this.r[rd] = value;
          if (ins & (1 << 20)) this.flags = {
            n: !!(value >>> 31), z: value === 0, c: operand.carry, v: this.flags.v,
          };
        }
        else if (op === 15) this.r[rd] = ~value;
        else throw Error('不支持的 ALU 指令 0x' + ins.toString(16));
      } else throw Error('不支持的指令 0x' + ins.toString(16));
    }
  }
}
module.exports = { Arm, loadPlugin, code, floatBits, bitsFloat };

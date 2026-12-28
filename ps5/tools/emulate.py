#!/usr/bin/env python3
"""Runs functions of the game on a copy of its memory (copy_program.py --all), on the laptop: finds out what a
function takes and gives without calling it in the game. Needs unicorn and capstone (program/tools/venv).
Memory the copy lacks reads as zero and is reported. What a call writes stays in this process and is listed on demand."""
import json, struct, sys
from pathlib import Path
from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_64, UC_HOOK_MEM_UNMAPPED, UC_HOOK_MEM_WRITE, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import *
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_MEM, X86_OP_REG
PROGRAM = Path(__file__).resolve().parent.parent / "program"
BASE, PAGE, STACK, TLS, END = 0x400000, 0x4000, 0x7000_0000_0000, 0x7100_0000_0000, 0x7200_0000_0000
ARGS = [UC_X86_REG_RDI, UC_X86_REG_RSI, UC_X86_REG_RDX, UC_X86_REG_RCX, UC_X86_REG_R8, UC_X86_REG_R9]
class Game:
    def __init__(self, snap, steps=2_000_000):
        self.steps, self.parts, self.missing = steps, [], set()
        self.unreadable = []
        for folder in (PROGRAM / f"snap-{snap}", PROGRAM) if snap else ():  # the older program copy only for what cannot change
            index = json.loads((folder / "index.json").read_text()); prot = {i["file"]: i["prot"] for i in index}
            self.unreadable += [int(at, 16) for i in index for at in i["unreadable"]]
            for f in sorted(folder.glob("[0-9a-f]*-[0-9a-f]*.bin")):
                a, b = (int(x, 16) for x in f.stem.split("-"))
                if f.stat().st_size != b - a: sys.exit(f"{f} is not whole")
                if folder != PROGRAM or not prot[f.name] & 2: self.parts.append((a, b, f.open("rb")))
        self.uc = Uc(UC_ARCH_X86, UC_MODE_64)
        for at in (STACK, TLS): self.uc.mem_map(at, 1 << 20)
        self.uc.mem_map(END, 0x1000); self.uc.mem_write(TLS + 0x80000, struct.pack("<Q", TLS + 0x80000))
        self.uc.reg_write(UC_X86_REG_FS_BASE, TLS + 0x80000)
        self.uc.hook_add(UC_HOOK_MEM_UNMAPPED, self._fault)
        self.uc.hook_add(UC_HOOK_CODE, self._avx)
        self.cs = Cs(CS_ARCH_X86, CS_MODE_64); self.cs.detail = True
    def bytes(self, at, n):
        for a, b, f in self.parts:
            if a <= at and at + n <= b:
                if any(u < at + n and at < u + (1 << 20) for u in self.unreadable): return None
                f.seek(at - a); return f.read(n)
        return None
    def _page(self, at):
        at &= -PAGE; data = self.bytes(at, PAGE)
        try: self.uc.mem_map(at, PAGE, UC_PROT_ALL)
        except UcError: return False
        if data is None: self.missing.add(at)
        else: self.uc.mem_write(at, data)
        return True
    def _fault(self, uc, access, at, size, value, _):
        if at < 0x10000: return False
        ok = self._page(at)
        if (at & (PAGE - 1)) + size > PAGE: ok = ok and self._page(at + size)
        return ok
    def _avx(self, uc, at, size, _):
        """The emulator refuses some AVX and runs the rest as the older two-operand forms: the ones
        the lookups use are done here, any other stops the call."""
        if at in (BASE + 0x1000, BASE + 0x1050):  # the game's lock and unlock: nobody else is here
            sp = uc.reg_read(UC_X86_REG_RSP); uc.reg_write(UC_X86_REG_RAX, uc.reg_read(UC_X86_REG_RDI))
            uc.reg_write(UC_X86_REG_RSP, sp + 8); uc.reg_write(UC_X86_REG_RIP, self.u64(sp)); return
        if uc.mem_read(at, 1)[0] not in (0xc4, 0xc5): return
        i = next(self.cs.disasm(self.read(at, 15), at)); name, ops, size = i.mnemonic, i.operands, i.size  # its own size is wrong for these
        if not name.startswith("v"): return  # shlx and its like are fine
        ymm = lambda k: globals()[f"UC_X86_REG_YMM{k}"]
        low = lambda k: uc.reg_read(ymm(k)) & (1 << 128) - 1
        if name == "vzeroupper":
            for k in range(16): uc.reg_write(ymm(k), low(k))
            uc.reg_write(UC_X86_REG_RIP, at + size); return
        wide = 32 if any(o.size == 32 for o in ops) else 16
        reg = lambda r: globals()["UC_X86_REG_" + i.reg_name(r).upper()]
        def where(o):
            m = o.mem; v = m.disp + (at + size if m.base and i.reg_name(m.base) == "rip" else uc.reg_read(reg(m.base)) if m.base else 0)
            return (v + (uc.reg_read(reg(m.index)) * m.scale if m.index else 0)) & (1 << 64) - 1
        def get(o, n=wide):
            if o.type == X86_OP_MEM: return self.read(where(o), n)
            return (uc.reg_read(reg(o.reg)) & (1 << 8 * n) - 1).to_bytes(n, "little")
        if name == "vpmovmskb": uc.reg_write(reg(ops[0].reg), sum((b >> 7) << k for k, b in enumerate(get(ops[1]))))
        elif name == "vmovmskpd": uc.reg_write(reg(ops[0].reg), sum((b >> 7) << k for k, b in enumerate(get(ops[1])[7::8])))
        elif name == "vptest":
            x, y = (int.from_bytes(get(o), "little") for o in ops[:2]); flags = uc.reg_read(UC_X86_REG_EFLAGS) & ~0x8d5
            uc.reg_write(UC_X86_REG_EFLAGS, flags | (x & y == 0) << 6 | (~x & y == 0))
        elif name in ("vucomiss", "vcomiss"):  # equal: ZF; below: CF; not a number: ZF, PF and CF
            x, y = (struct.unpack("<f", get(o, 4)[:4])[0] for o in ops[:2]); flags = uc.reg_read(UC_X86_REG_EFLAGS) & ~0x8d5
            uc.reg_write(UC_X86_REG_EFLAGS, flags | (0x45 if x != x or y != y else 0x40 if x == y else x < y))
        elif name == "vpinsrw":
            a = bytearray(get(ops[1], 16)); k = ops[3].imm & 7; a[2 * k:2 * k + 2] = get(ops[2], 2 if ops[2].type == X86_OP_MEM else 4)[:2]
            uc.reg_write(reg(ops[0].reg), int.from_bytes(a, "little"))
        elif name in ("vmovd", "vmovq") and ops[0].type == X86_OP_REG:
            n = 4 if name == "vmovd" else 8; v = int.from_bytes(get(ops[1], n), "little"); uc.reg_write(reg(ops[0].reg), v)
        else:
            a = get(ops[1]) if len(ops) > 1 else b""; b = get(ops[2]) if len(ops) > 2 and ops[2].type in (X86_OP_REG, X86_OP_MEM) else b""
            sign = lambda x: x - 256 if x > 127 else x
            do = {"vmovdqu": lambda: a, "vmovdqa": lambda: a, "vmovups": lambda: a, "vmovaps": lambda: a, "vpbroadcastb": lambda: a[:1] * wide, "vpbroadcastd": lambda: a[:4] * (wide // 4), "vpcmpeqd": lambda: b"".join(b"\xff" * 4 if a[k:k + 4] == b[k:k + 4] else bytes(4) for k in range(0, wide, 4)),
                  "vpblendd": lambda: b"".join((b if ops[3].imm >> k & 1 else a)[4 * k:4 * k + 4] for k in range(wide // 4)),
                  "vpmovsxdq": lambda: b"".join(int.from_bytes(a[4 * k:4 * k + 4], "little", signed=True).to_bytes(8, "little", signed=True) for k in range(wide // 8)),
                  "vpandn": lambda: bytes(~x & y & 255 for x, y in zip(a, b)),
                  "vpcmpeqb": lambda: bytes(255 * (x == y) for x, y in zip(a, b)), "vandps": lambda: bytes(x & y for x, y in zip(a, b)), "vpand": lambda: bytes(x & y for x, y in zip(a, b)), "vpor": lambda: bytes(x | y for x, y in zip(a, b)),
                  "vxorps": lambda: bytes(x ^ y for x, y in zip(a, b)),
                  "vpxor": lambda: bytes(x ^ y for x, y in zip(a, b)), "vpsignb": lambda: bytes((x * ((sign(y) > 0) - (sign(y) < 0))) & 255 for x, y in zip(a, b))}.get(name)
            if not do: self.odd = f"{name} {i.op_str}"; uc.emu_stop(); return
            if ops[0].type == X86_OP_MEM: self.read(where(ops[0]), wide); uc.mem_write(where(ops[0]), do())
            else: uc.reg_write(reg(ops[0].reg), int.from_bytes(do(), "little"))
        if ops[0].type == X86_OP_REG and i.reg_name(ops[0].reg).startswith("xmm"):  # these forms clear the upper half
            k = int(i.reg_name(ops[0].reg)[3:]); uc.reg_write(ymm(k), low(k))
        uc.reg_write(UC_X86_REG_RIP, at + size)
    def read(self, at, n):
        for p in range(at & -PAGE, at + n, PAGE):
            try: self.uc.mem_read(p, 1)
            except UcError: self._page(p)
        return bytes(self.uc.mem_read(at, n))
    def u64(self, at): return struct.unpack("<Q", self.read(at, 8))[0]
    def u32(self, at): return struct.unpack("<I", self.read(at, 4))[0]
    def call(self, rva, *args):
        """RAX, or None with the reason printed."""
        self.odd = None
        for r, v in zip(ARGS, args): self.uc.reg_write(r, v & (1 << 64) - 1)
        sp = STACK + 0xf0000 - 8; self.uc.mem_write(sp, struct.pack("<Q", END)); self.uc.reg_write(UC_X86_REG_RSP, sp)
        try: self.uc.emu_start(BASE + rva, END, count=self.steps)
        except UcError as e:
            print(f"  {rva:#x}: {e} at rva {self.uc.reg_read(UC_X86_REG_RIP) - BASE:#x}"); return None
        if self.uc.reg_read(UC_X86_REG_RIP) != END: print(f"  {rva:#x}: did not end at rva {self.uc.reg_read(UC_X86_REG_RIP) - BASE:#x} {self.odd or ''}"); return None
        return self.uc.reg_read(UC_X86_REG_RAX)
def demo():
    """The three-operand compare the emulator gets wrong by itself, and a broadcast it refuses."""
    g = Game(None); g.uc.mem_map(BASE, PAGE)
    # vmovd xmm0,edi; vpbroadcastb xmm0,xmm0; vmovdqu xmm1,[rsi]; vpcmpeqb xmm2,xmm1,xmm0; vpmovmskb eax,xmm2; ret
    g.uc.mem_write(BASE, bytes.fromhex("c5f96ec7 c4e27978c0 c5fa6f0e c5f174d0 c5f9d7c2 c3".replace(" ", "")))
    g.uc.mem_write(BASE + 0x100, bytes([7, 1, 7] + [0] * 13))
    assert g.call(0, 7, BASE + 0x100) == 0b101
    # vmovups ymm0,[rsi]; vmovups [rsi+0x20],ymm0; vzeroupper; mov eax,[rsi+0x3c]; ret
    g.uc.mem_write(BASE, bytes.fromhex("c5fc1006 c5fc114620 c5f877 8b463c c3".replace(" ", ""))); g.uc.mem_write(BASE + 0x11c, b"\x2a\0\0\0")
    assert g.call(0, 0, BASE + 0x100) == 42
    # vpinsrw xmm0,xmm0,[rsi],1; vmovups [rsi+0x20],xmm0; vucomiss xmm0,[rsi+4]; seta al; movzx eax,al; ret
    g = Game(None); g.uc.mem_map(BASE, PAGE)
    g.uc.mem_write(BASE, bytes.fromhex("c5f9ef c0 c5f9c40601 c5f8114620 c5f82e4604 0f97c0 0fb6c0 c3".replace(" ", "")))
    g.uc.mem_write(BASE + 0x100, struct.pack("<If", 0x4000, 1.0)); assert g.call(0, 0, BASE + 0x100) == 1  # 0x40000000 is 2.0
    g.uc.mem_write(BASE + 0x104, struct.pack("<f", 3.0)); assert g.call(0, 0, BASE + 0x100) == 0
    # The upper half goes: vmovups ymm0,[rsi]; vzeroupper (or vmovups xmm0,[rsi]); vmovups [rsi+0x20],ymm0; mov eax,[rsi+0x3c]; ret
    for clears in ("c5f877", "c5f81006"):
        g = Game(None); g.uc.mem_map(BASE, PAGE)
        g.uc.mem_write(BASE, bytes.fromhex("c5fc1006" + clears + "c5fc114620" + "8b463c" + "c3")); g.uc.mem_write(BASE + 0x100, b"\x2a" * 0x40)
        assert g.call(0, 0, BASE + 0x100) == 0
demo()
if __name__ == "__main__":
    # The bank's sums as the mod asks for them; compare with the phone's BuckMe app at the time of the copy.
    import re
    CASH = int(re.search(r"const CASH: u32 = (0x[0-9a-f_]+)", (PROGRAM.parent.parent / "apps/larp/src/shopmoney.rs").read_text())[1].replace("_", ""), 16)
    for bucket in (0x545aa73a, 0x3cc9bcdc):
        g = Game(sys.argv[1])  # a fresh one: a call leaves traces
        handle = g.u32(g.u64(BASE + 0xdcdbcb0) + 0x9c); holder = g.call(0x1adff60, handle)
        if not holder: sys.exit(f"no holder for {handle:#x}, missing: {[hex(m) for m in sorted(g.missing)]}")
        entity = g.u64(holder + 0x18)
        print(f"handle {handle:#x}, entity {entity:#x}, bucket {bucket:#x}: {g.call(0x1addb30, entity, CASH, bucket)}, missing {[hex(m) for m in sorted(g.missing)]}")
    # Every item of the player's inventory by its own id, and the inventory by its number.
    g = Game(sys.argv[1]); holder = g.call(0x1adff60, handle); entity = g.u64(holder + 0x18)
    print("inventory by number:", g.call(0x1c681d0, g.u64(BASE + 0xdcdbca8), g.u32(entity + 8)) == entity)
    items = g.u64(entity + 0x10); groups, table = g.u32(items + 0x60), g.u64(items + 0x68); found = []
    for at in range(table, table + min(groups, 64) * 0x190, 0x190):
        for i, mark in enumerate(g.read(at, 16)):
            if mark < 0x80:
                a, b, item = struct.unpack("<QQQ", g.read(at + 16 + i * 24, 24)); found.append(item != 0 and g.call(0x30d2630, items, a, b) == item)
    print(f"items by id: {sum(found)} of {len(found)} right in {min(groups, 64)} of {groups} groups, missing {[hex(m) for m in sorted(g.missing)]}, an id nobody has: {g.call(0x30d2630, items, 1, 1)}")

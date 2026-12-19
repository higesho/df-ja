"""呼び出し元 RVA をゲームの新しい版へ移すための道具。

`no-translate-callers.txt` と `context-dictionary.csv` の `^xxxx` は
「addst / addst_flag / top_addst / addcoloredst を呼ぶ call 命令の直後の RVA」。
新しい exe でその候補を全部出し、旧の値と突き合わせる。

使い方:
  python callers_move.py list  <exe> [lo hi]        候補を参照文字列つきで並べる（範囲は16進）
  python callers_move.py probe <exe> <rva>[,<rva>]  指定した RVA を調べる
  python callers_move.py match <exe> <旧rva>[,...]  旧 RVA 群を相対間隔の指紋で探す
  python callers_move.py func  <exe> <関数rva>      関数の中で参照している文字列を出す

ADDST などの RVA は data/offsets.txt のパターンで探した値を TARGETS に書く。
"""
import sys, struct, bisect, re, pefile

# data/offsets.txt のパターンが当たった RVA（53.18）
TARGETS = {
    0xaf6470: "ADDST",
    0xaf6380: "ADDST_FLAG",
    0xaf6550: "TOP_ADDST",
    0xaf62a0: "ADDCOLOREDST",
}

# 旧→新のずれ幅の目安。既知の関数 RVA（tools/re/version.json, data/offsets.txt）から作る。
# 53.17→53.18 の実績: -0x70（〜0xeb）→ +0x50（0x1e〜0x23）→ +0x1d0（0x26）
#   → +0x29f0（0x88〜0x89）→ +0x2970（0x90）→ +0x3090（0xb1）→ +0x34a0（0xd6〜0x107）
# おおむね増えていくが、途中で戻ることもある（0x89→0x90 で -0x80）。窓は広めに取る。

MODRM = {0x05, 0x0d, 0x15, 0x1d, 0x25, 0x2d, 0x35, 0x3d}
PRINTABLE = re.compile(rb"^[\x20-\x7e]{1,70}\x00")


class Exe:
    def __init__(self, path):
        pe = pefile.PE(path, fast_load=True)
        pe.parse_data_directories(
            directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_EXCEPTION"]])
        self.funcs = sorted({(e.struct.BeginAddress, e.struct.EndAddress)
                             for e in pe.DIRECTORY_ENTRY_EXCEPTION})
        self.starts = [f[0] for f in self.funcs]
        self.img = pe.get_memory_mapped_image()
        text = next(s for s in pe.sections if s.Name.startswith(b".text"))
        self.t0 = text.VirtualAddress
        self.code = self.img[self.t0:self.t0 + text.Misc_VirtualSize]
        self._sites = None
        self._lea = None

    def func_of(self, rva):
        j = bisect.bisect_right(self.starts, rva) - 1
        if j < 0:
            return None
        b, e = self.funcs[j]
        return b if b <= rva < e else None

    @property
    def sites(self):
        """{call 直後の RVA: {呼んだ関数の名前}}"""
        if self._sites is None:
            out = {}
            i = self.code.find(b"\xe8")
            while i != -1 and i < len(self.code) - 5:
                disp = struct.unpack_from("<i", self.code, i + 1)[0]
                tgt = self.t0 + i + 5 + disp
                if tgt in TARGETS:
                    out.setdefault(self.t0 + i + 5, set()).add(TARGETS[tgt])
                i = self.code.find(b"\xe8", i + 1)
            self._sites = out
        return self._sites

    @property
    def lea(self):
        """{lea 命令の RVA: 指す先の RVA}（rip 相対のみ）"""
        if self._lea is None:
            out = {}
            for rex in (0x48, 0x4c):
                i = self.code.find(bytes([rex, 0x8d]))
                while i != -1 and i < len(self.code) - 7:
                    if self.code[i + 2] in MODRM:
                        disp = struct.unpack_from("<i", self.code, i + 3)[0]
                        out[self.t0 + i] = self.t0 + i + 7 + disp
                    i = self.code.find(bytes([rex, 0x8d]), i + 1)
            self._lea = out
        return self._lea

    def string_at(self, addr):
        if not (0 <= addr < len(self.img)):
            return None
        m = PRINTABLE.match(self.img[addr:addr + 71])
        return m.group(0)[:-1].decode("ascii") if m else None

    def strings_before(self, rva, back=0x80):
        """rva の手前 back バイトで参照している文字列を、近い順に返す"""
        keys = sorted(k for k in self.lea if rva - back <= k < rva)
        out = []
        for k in keys:
            s = self.string_at(self.lea[k])
            if s:
                out.append((rva - k, s))
        out.sort()
        return out

    def show(self, rva, back=0x80):
        f = self.func_of(rva)
        kinds = "/".join(sorted(self.sites.get(rva, {"(描画の呼び出し箇所ではない)"})))
        strs = self.strings_before(rva, back)
        txt = "  ".join(f"[-{d:#x}]{s!r}" for d, s in strs[:6]) or "(文字列参照なし)"
        print(f"{rva:#x}  関数 {f:#x}  {kinds}\n      {txt}" if f else
              f"{rva:#x}  {kinds}\n      {txt}")


def main():
    cmd, path = sys.argv[1], sys.argv[2]
    exe = Exe(path)
    rets = sorted(exe.sites)

    if cmd == "list":
        lo = int(sys.argv[3], 16) if len(sys.argv) > 3 else 0
        hi = int(sys.argv[4], 16) if len(sys.argv) > 4 else 1 << 62
        n = 0
        for r in rets:
            if lo <= r <= hi:
                exe.show(r)
                n += 1
        print(f"\n{n} 箇所")

    elif cmd == "probe":
        back = 0x300
        for a in sys.argv[3].split(","):
            exe.show(int(a, 16), back)

    elif cmd == "match":
        olds = [int(a, 16) for a in sys.argv[3].split(",")]
        base, deltas = olds[0], [o - olds[0] for o in olds[1:]]
        print(f"旧 {base:#x} ほか {len(olds)} 件。相対間隔 {[hex(d) for d in deltas]}")
        hits = [r for r in rets
                if -0x1000 <= r - base <= 0x8000
                and all((r + d) in exe.sites for d in deltas)]
        if not hits:
            print("  候補なし（関数の中身が変わっている。list で範囲を見る）")
        for r in hits:
            print(f"  ずれ {r-base:+#x}")
            exe.show(r)

    elif cmd == "func":
        f = int(sys.argv[3], 16)
        j = bisect.bisect_right(exe.starts, f) - 1
        b, e = exe.funcs[j]
        n = sum(1 for r in rets if b <= r < e)
        print(f"関数 {b:#x}..{e:#x} ({e-b:#x} バイト, 描画呼び出し {n} 件)")
        seen = set()
        for k in sorted(exe.lea):
            if b <= k < e:
                s = exe.string_at(exe.lea[k])
                if s and len(s) >= 2 and s not in seen:
                    seen.add(s)
                    print(f"  {k:#x}  {s!r}")
    else:
        print(__doc__)


if __name__ == "__main__":
    main()

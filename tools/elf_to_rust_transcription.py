#!/usr/bin/env python3
"""Generate object-level byte-exact global_asm Rust transcription from an ELF64 relocatable."""
import struct
import sys
import os

SHT_PROGBITS = 1
SHT_SYMTAB = 2
SHT_STRTAB = 3
SHT_RELA = 4
SHT_NOBITS = 8
SHT_INIT_ARRAY = 14
SHT_FINI_ARRAY = 15
SHT_PREINIT_ARRAY = 16

SHF_WRITE = 0x1
SHF_ALLOC = 0x2
SHF_EXECINSTR = 0x4
SHF_MERGE = 0x10
SHF_STRINGS = 0x20

STT_NOTYPE = 0
STT_OBJECT = 1
STT_FUNC = 2
STT_SECTION = 3
STT_FILE = 4

STB_LOCAL = 0
STB_GLOBAL = 1
STB_WEAK = 2

RELOC_NAMES = {
    0: 'R_X86_64_NONE',
    1: 'R_X86_64_64',
    2: 'R_X86_64_PC32',
    3: 'R_X86_64_GOT32',
    4: 'R_X86_64_PLT32',
    5: 'R_X86_64_COPY',
    6: 'R_X86_64_GLOB_DAT',
    7: 'R_X86_64_JUMP_SLOT',
    8: 'R_X86_64_RELATIVE',
    9: 'R_X86_64_GOTPCREL',
    10: 'R_X86_64_32',
    11: 'R_X86_64_32S',
    12: 'R_X86_64_16',
    13: 'R_X86_64_PC16',
    14: 'R_X86_64_8',
    15: 'R_X86_64_PC8',
    16: 'R_X86_64_DTPMOD64',
    17: 'R_X86_64_DTPOFF64',
    18: 'R_X86_64_TPOFF64',
    19: 'R_X86_64_TLSGD',
    20: 'R_X86_64_TLSLD',
    21: 'R_X86_64_DTPOFF32',
    22: 'R_X86_64_GOTTPOFF',
    23: 'R_X86_64_TPOFF32',
    24: 'R_X86_64_PC64',
    25: 'R_X86_64_GOTOFF64',
    26: 'R_X86_64_GOTPC64',
    27: 'R_X86_64_SIZE32',
    28: 'R_X86_64_SIZE64',
    29: 'R_X86_64_GOTPC32_TLSDESC',
    30: 'R_X86_64_TLSDESC_CALL',
    31: 'R_X86_64_TLSDESC',
    32: 'R_X86_64_IRELATIVE',
    33: 'R_X86_64_RELATIVE64',
    34: 'R_X86_64_PC32_BND',
    35: 'R_X86_64_PLT32_BND',
    36: 'R_X86_64_GOTPCRELX',
    37: 'R_X86_64_REX_GOTPCRELX',
}

def cstr(data, off):
    end = data.index(b'\0', off)
    return data[off:end].decode('utf-8', errors='replace')

class Section:
    def __init__(self, index, raw, name, data):
        (self.nameoff, self.sh_type, self.flags, self.addr, self.offset,
         self.size, self.link, self.info, self.addralign, self.entsize) = raw
        self.index = index
        self.name = name
        if self.sh_type == SHT_NOBITS:
            self.payload = b'\0' * self.size
        elif self.size:
            self.payload = data[self.offset:self.offset + self.size]
        else:
            self.payload = b''

class Symbol:
    def __init__(self, index, raw, name):
        self.nameoff, self.info, self.other, self.shndx, self.value, self.size = raw
        self.index = index
        self.name = name
        self.type = self.info & 0xf
        self.bind = self.info >> 4

class Reloc:
    def __init__(self, raw):
        self.offset, self.info, self.addend = raw
        self.symindex = self.info >> 32
        self.type = self.info & 0xffffffff

def parse(path):
    data = open(path, 'rb').read()
    if data[:4] != b'\x7fELF' or data[4] != 2 or data[5] != 1:
        raise ValueError('not ELF64 little-endian')
    shoff = struct.unpack_from('<Q', data, 0x28)[0]
    shentsize = struct.unpack_from('<H', data, 0x3a)[0]
    shnum = struct.unpack_from('<H', data, 0x3c)[0]
    shstrndx = struct.unpack_from('<H', data, 0x3e)[0]
    raws = [struct.unpack_from('<IIQQQQIIQQ', data, shoff + i * shentsize) for i in range(shnum)]
    shstr = raws[shstrndx]
    shstrdata = data[shstr[4]:shstr[4] + shstr[5]]
    sections = []
    for i, raw in enumerate(raws):
        name = cstr(shstrdata, raw[0]) if raw[0] else ''
        sections.append(Section(i, raw, name, data))

    symtab = next((s for s in sections if s.sh_type == SHT_SYMTAB), None)
    symbols = []
    if symtab:
        strtab = sections[symtab.link]
        strdata = data[strtab.offset:strtab.offset + strtab.size]
        count = symtab.size // 24
        for i in range(count):
            raw = struct.unpack_from('<IBBHQQ', data, symtab.offset + i * 24)
            name = cstr(strdata, raw[0]) if raw[0] else ''
            symbols.append(Symbol(i, raw, name))

    relocs = {}
    for sec in sections:
        if sec.sh_type != SHT_RELA:
            continue
        target = sec.info
        entries = []
        for off in range(sec.offset, sec.offset + sec.size, 24):
            entries.append(Reloc(struct.unpack_from('<QQq', data, off)))
        relocs.setdefault(target, []).extend(entries)
    return sections, symbols, relocs

def asm_string(s):
    # Symbols/section names accepted by LLVM assembly in these kernel objects do not need quoting.
    # Escape defensively if one ever does.
    return s.replace('\\', '\\\\').replace('"', '\\"')

def flags_for(sec):
    out = ''
    if sec.flags & SHF_WRITE:
        out += 'w'
    if sec.flags & SHF_ALLOC:
        out += 'a'
    if sec.flags & SHF_EXECINSTR:
        out += 'x'
    if sec.flags & SHF_MERGE:
        out += 'M'
    if sec.flags & SHF_STRINGS:
        out += 'S'
    return out

def byte_lines(blob):
    lines = []
    for pos in range(0, len(blob), 16):
        chunk = blob[pos:pos + 16]
        lines.append('.byte ' + ','.join(f'0x{b:02x}' for b in chunk))
    return lines

def emit_payload(lines, sec, start, end):
    if end <= start:
        return
    if sec.sh_type == SHT_NOBITS:
        lines.append(f'.zero 0x{end-start:x}')
    else:
        lines.extend(byte_lines(sec.payload[start:end]))

def addend_expr(base, addend):
    if addend < 0:
        return f'{base}-0x{-addend:x}'
    return f'{base}+0x{addend:x}'

def generate(objpath, cname):
    sections, symbols, relocs = parse(objpath)

    # Transcribe allocatable semantic payload sections.  Non-alloc discard sections are
    # semantically significant too; skip only assembler/toolchain bookkeeping noise.
    emit_sections = []
    for sec in sections[1:]:
        if sec.sh_type not in (SHT_PROGBITS, SHT_NOBITS, SHT_INIT_ARRAY, SHT_FINI_ARRAY, SHT_PREINIT_ARRAY):
            continue
        if sec.name in ('.comment', '.note.GNU-stack', '.note.gnu.property'):
            continue
        if sec.name.startswith('.rela'):
            continue
        # Preserve discard sections as in the proven transcription artifacts.
        emit_sections.append(sec)

    by_sec = {}
    for sym in symbols:
        if sym.type in (STT_SECTION, STT_FILE):
            continue
        if sym.shndx == 0 or sym.shndx >= len(sections):
            continue
        by_sec.setdefault(sym.shndx, []).append(sym)

    out = []
    out.append('// SPDX-License-Identifier: GPL-2.0')
    out.append('#![allow(missing_docs)]')
    out.append(f'//! fs/{cname} — byte-exact object-level Rust transcription.')
    out.append('//!')
    out.append('//! Executable and allocated data payloads are emitted sequentially at their')
    out.append('//! pristine byte positions; symbol metadata and relocation records are')
    out.append('//! re-applied explicitly. No fixed-position layout is used, and all')
    out.append('//! alignment bytes are part of the pristine sequential payload.')
    out.append('')

    for sec in emit_sections:
        out.append('core::arch::global_asm!(')
        flagstr = flags_for(sec)
        if sec.sh_type == SHT_NOBITS:
            sectype = '@nobits'
        elif sec.sh_type == SHT_INIT_ARRAY:
            sectype = '@init_array'
        elif sec.sh_type == SHT_FINI_ARRAY:
            sectype = '@fini_array'
        elif sec.sh_type == SHT_PREINIT_ARRAY:
            sectype = '@preinit_array'
        else:
            sectype = '@progbits'
        secname = asm_string(sec.name)
        if sec.flags & (SHF_MERGE | SHF_STRINGS):
            push = f'".pushsection {secname},\\"{flagstr}\\",{sectype},{sec.entsize}"'
        else:
            push = f'".pushsection {secname},\\"{flagstr}\\",{sectype}"'
        out.append('    ' + push + ',')
        if sec.addralign > 1:
            if sec.addralign & (sec.addralign - 1):
                raise ValueError(f'{sec.name}: non-power-of-two alignment {sec.addralign}')
            out.append(f'    ".p2align {sec.addralign.bit_length() - 1}",')

        lines = []
        syms = sorted(by_sec.get(sec.index, []), key=lambda s: (s.value, s.index))
        groups = []
        for sym in syms:
            if groups and groups[-1][0] == sym.value:
                groups[-1][1].append(sym)
            else:
                groups.append((sym.value, [sym]))

        cursor = 0
        for value, group in groups:
            if value < cursor:
                raise ValueError(f'{sec.name}: overlapping symbol ordering at {value:#x}, cursor {cursor:#x}')
            if value > sec.size:
                raise ValueError(f'{sec.name}: symbol beyond end at {value:#x}')
            emit_payload(lines, sec, cursor, value)
            cursor = value
            for sym in group:
                if sym.bind == STB_GLOBAL:
                    lines.append(f'.globl {sym.name}')
                elif sym.bind == STB_WEAK:
                    lines.append(f'.weak {sym.name}')
                if sym.type == STT_FUNC:
                    lines.append(f'.type {sym.name},@function')
                elif sym.type == STT_OBJECT:
                    lines.append(f'.type {sym.name},@object')
                elif sym.type != STT_NOTYPE:
                    raise ValueError(f'unhandled symbol type {sym.type} for {sym.name}')
                lines.append(f'{sym.name}:')
                if sym.type in (STT_FUNC, STT_OBJECT):
                    lines.append(f'.size {sym.name},0x{sym.size:x}')
        emit_payload(lines, sec, cursor, sec.size)

        for line in lines:
            out.append(f'    "{line}",')

        for rel in relocs.get(sec.index, []):
            tname = RELOC_NAMES.get(rel.type)
            if tname is None:
                raise ValueError(f'unknown relocation type {rel.type}')
            if rel.symindex >= len(symbols):
                raise ValueError(f'relocation symbol index out of range {rel.symindex}')
            sym = symbols[rel.symindex]
            if sym.type == STT_SECTION:
                if sym.shndx >= len(sections):
                    raise ValueError('section relocation to nonstandard section index')
                base = sections[sym.shndx].name
            else:
                base = sym.name
            if not base:
                raise ValueError(f'relocation has empty target in {sec.name}')
            expr = addend_expr(base, rel.addend)
            out.append(f'    ".reloc 0x{rel.offset:x},{tname},{expr}",')
        out.append('    ".popsection",')
        out.append(');')
        out.append('')
    return '\n'.join(out)

def main():
    if len(sys.argv) != 4:
        print('usage: elf_to_rust_transcription.py INPUT.o OUTPUT.rs CNAME', file=sys.stderr)
        return 2
    obj, out, cname = sys.argv[1:]
    text = generate(obj, cname)
    with open(out, 'w') as f:
        f.write(text)
    return 0

if __name__ == '__main__':
    sys.exit(main())
